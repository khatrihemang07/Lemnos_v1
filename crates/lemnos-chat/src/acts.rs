//! What the user can do.

use std::path::Path;
use std::sync::Arc;

use rusqlite::params;

use crate::runs::{
    Core, State, Tidy, end_asks, enqueue, hold_queued, holds, next, queue, requeue, untidy, word,
};
use crate::{ChatState, Error, Profile, Result, Send, bounds, queries, search};

const TITLE: usize = 80;
const BUSY: &str = "Still working. Stop it first, or wait.";

/// The first message, shortened.
fn title(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE {
        return line;
    }
    let cut: String = line.chars().take(TITLE - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Whether `text` calls `skill`: begins with `/name`, then ends or goes on after a space.
fn calls(text: &str, skill: &str) -> bool {
    !skill.is_empty()
        && !skill.starts_with('-')
        && !skill.contains(|c: char| c.is_whitespace() || c.is_control())
        && text
            .strip_prefix('/')
            .and_then(|rest| rest.strip_prefix(skill))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

fn refused(text: &str) -> Error {
    Error::Refused(text.to_owned())
}

impl Core {
    fn known_profile(&self, id: &str) -> Result<Profile> {
        self.profiles
            .profile(id)
            .ok_or_else(|| refused("That AI profile is not set up."))
    }

    /// Writes a chat's new profile or model; another profile starts a new session.
    fn hand_to(
        state: &State,
        chat: &str,
        profile: Option<&Profile>,
        model: Option<&str>,
    ) -> Result<bool> {
        let row = queries::chat_record(&state.db, chat)?;
        let other = profile.filter(|p| p.id != row.profile);
        if let Some(profile) = other {
            if state.working(chat) {
                return Err(refused(BUSY));
            }
            state.db.execute(
                "UPDATE chat SET profile = ?2, harness = ?3, session = NULL, model = ?4
                 WHERE id = ?1",
                params![chat, profile.id, word(profile.access.harness), model],
            )?;
        } else if profile.is_some() || model.is_some() {
            // Naming the AI without a model leaves the model to its tool.
            state.db.execute(
                "UPDATE chat SET model = ?2 WHERE id = ?1",
                params![chat, model],
            )?;
        }
        Ok(other.is_some())
    }

    pub(crate) fn send(self: &Arc<Self>, send: Send) -> Result<String> {
        let text = send.text.trim();
        if text.is_empty() {
            return Err(refused("There is nothing to send."));
        }
        // What is typed is never cut.
        if text.len() > bounds::MESSAGE {
            return Err(refused("That message is too long."));
        }
        let skill = send.skill.as_deref();
        if skill.is_some_and(|skill| !calls(text, skill)) {
            return Err(refused("The message does not begin with that skill."));
        }
        let profile = send
            .profile
            .as_deref()
            .map(|id| self.known_profile(id))
            .transpose()?;
        let (chat, seq, other) = {
            let state = self.state();
            let db = &state.db;
            let now = self.clock.now();
            Self::change(db, || {
                let mut other = false;
                let chat = if let Some(chat) = &send.chat {
                    if send.folder.is_some() {
                        return Err(refused("A chat keeps the folder it began in."));
                    }
                    other = Self::hand_to(&state, chat, profile.as_ref(), send.model.as_deref())?;
                    chat.clone()
                } else {
                    let profile = match &profile {
                        Some(profile) => profile.clone(),
                        None => self
                            .profiles
                            .default_profile()
                            .and_then(|id| self.profiles.profile(&id))
                            .ok_or_else(|| refused("No AI profile is set up."))?,
                    };
                    let default = &state.config.default_folder;
                    // The default one is named by the interface before it exists.
                    let folder = match &send.folder {
                        Some(folder) if Path::new(folder) != default => {
                            if !Path::new(folder).is_dir() {
                                return Err(refused("That folder is not there."));
                            }
                            folder.clone()
                        }
                        _ => {
                            std::fs::create_dir_all(default)
                                .map_err(|e| Error::Refused(format!("No work folder: {e}.")))?;
                            default.to_string_lossy().into_owned()
                        }
                    };
                    let chat = format!("c{}", next(db, "id")?);
                    db.execute(
                        "INSERT INTO chat (id, title, profile, harness, model, folder, rest, at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'idle', ?7)",
                        params![
                            chat,
                            title(text),
                            profile.id,
                            word(profile.access.harness),
                            send.model,
                            folder,
                            now
                        ],
                    )?;
                    chat
                };
                let seq = enqueue(db, &chat, text, skill, now)?;
                Ok((chat, seq, other))
            })?
        };
        self.bell.ring(&chat, true);
        if other {
            self.close_tool(&chat);
        }
        if skill.is_none() {
            self.say(&chat, seq, text);
        }
        self.dispatch()?;
        Ok(chat)
    }

    /// Stopping ends the chat's questions at once, before the tool has left its turn.
    fn end_open_asks(&self, state: &State, chat: &str) -> Result<()> {
        for (run, active) in &state.active {
            if !active.deleted && active.chat == chat {
                end_asks(&state.db, run, chat, self.clock.now())?;
            }
        }
        Ok(())
    }

    pub(crate) fn stop(self: &Arc<Self>, chat: &str) -> Result<()> {
        let handles = {
            let mut state = self.state();
            let row = queries::chat_record(&state.db, chat)?;
            let working = state.working(chat);
            let held = row.queued || matches!(row.rest, ChatState::Limited | ChatState::Waiting);
            let db = &state.db;
            Self::change(db, || {
                hold_queued(db, chat)?;
                self.end_open_asks(&state, chat)?;
                if !working && held {
                    db.execute(
                        "UPDATE chat SET rest = 'stopped', reason = NULL, resets_at = NULL
                         WHERE id = ?1",
                        [chat],
                    )?;
                }
                Ok(())
            })?;
            Self::ask_stop(&mut state, chat, false)
        };
        self.bell.ring(chat, true);
        for handle in handles {
            handle.stop();
        }
        self.dispatch()
    }

    pub(crate) fn stop_all(self: &Arc<Self>) -> Result<()> {
        // One lock for all of it, so that no place freed here is filled from the queue.
        let (chats, handles) = {
            let mut state = self.state();
            let mut chats: Vec<String> = state
                .db
                .prepare("SELECT id FROM chat WHERE queued IS NOT NULL OR rest = 'waiting'")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for active in state.active.values().filter(|a| !a.deleted) {
                if !chats.contains(&active.chat) {
                    chats.push(active.chat.clone());
                }
            }
            let db = &state.db;
            Self::change(db, || {
                for chat in &chats {
                    hold_queued(db, chat)?;
                    self.end_open_asks(&state, chat)?;
                    if !state.working(chat) {
                        db.execute(
                            "UPDATE chat SET rest = 'stopped', reason = NULL, resets_at = NULL
                             WHERE id = ?1",
                            [chat],
                        )?;
                    }
                }
                Ok(())
            })?;
            let mut handles: Vec<_> = chats
                .iter()
                .flat_map(|chat| Self::ask_stop(&mut state, chat, false))
                .collect();
            handles.extend(state.take_left());
            (chats, handles)
        };
        for chat in &chats {
            self.bell.ring(chat, true);
        }
        for handle in handles {
            handle.stop();
        }
        Ok(())
    }

    /// Whether a chat is at rest after a run that left work undone.
    fn unfinished(state: &State, chat: &str) -> Result<Option<ChatState>> {
        let row = queries::chat_record(&state.db, chat)?;
        let at_rest = !row.queued && !state.working(chat);
        // A run that finished as it was being stopped leaves messages held.
        let left_over = row.rest != ChatState::Idle || holds(&state.db, chat)?;
        Ok((at_rest && left_over).then_some(row.rest))
    }

    pub(crate) fn carry_on(self: &Arc<Self>, chat: &str) -> Result<()> {
        {
            let state = self.state();
            if Self::unfinished(&state, chat)?.is_none() {
                return Err(refused("There is nothing to carry on."));
            }
            let db = &state.db;
            Self::change(db, || Ok(requeue(db, chat, self.clock.now())?))?;
        }
        self.bell.ring(chat, true);
        self.dispatch()
    }

    pub(crate) fn give_to(
        self: &Arc<Self>,
        chat: &str,
        profile: &str,
        model: Option<&str>,
    ) -> Result<()> {
        let profile = self.known_profile(profile)?;
        let other = {
            let state = self.state();
            if state.working(chat) {
                return Err(refused(BUSY));
            }
            let rest = Self::unfinished(&state, chat)?;
            let db = &state.db;
            Self::change(db, || {
                let other = Self::hand_to(&state, chat, Some(&profile), model)?;
                let stuck = matches!(
                    rest,
                    Some(ChatState::Limited | ChatState::Waiting | ChatState::Failed)
                );
                if other && stuck {
                    requeue(db, chat, self.clock.now())?;
                } else if rest.is_some() && holds(db, chat)? {
                    queue(db, chat, self.clock.now())?;
                }
                Ok(other)
            })?
        };
        if other {
            self.close_tool(chat);
        }
        self.bell.ring(chat, true);
        self.dispatch()
    }

    /// One change to one chat's row, told at once.
    fn set(&self, chat: &str, sql: &str, value: impl rusqlite::ToSql) -> Result<()> {
        let found = self.state().db.execute(sql, params![chat, value])?;
        if found == 0 {
            return Err(Error::NotFound);
        }
        self.bell.ring(chat, true);
        Ok(())
    }

    pub(crate) fn wait(self: &Arc<Self>, chat: &str) -> Result<()> {
        {
            let state = self.state();
            let row = queries::chat_record(&state.db, chat)?;
            if Self::unfinished(&state, chat)? != Some(ChatState::Limited) {
                return Err(refused("This chat is not at a limit."));
            }
            if row.resets_at.is_none() {
                return Err(refused("It is not known when the limit resets."));
            }
            state
                .db
                .execute("UPDATE chat SET rest = 'waiting' WHERE id = ?1", [chat])?;
        }
        self.bell.ring(chat, true);
        // The time may have passed already.
        self.tick()
    }

    pub(crate) fn cancel_wait(&self, chat: &str) -> Result<()> {
        self.set(
            chat,
            "UPDATE chat SET rest = CASE WHEN rest = ?2 THEN 'limited' ELSE rest END
             WHERE id = ?1",
            "waiting",
        )
    }

    pub(crate) fn rename(&self, chat: &str, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(refused("A chat needs a title."));
        }
        self.set(chat, "UPDATE chat SET title = ?2 WHERE id = ?1", title)
    }

    pub(crate) fn pin(&self, chat: &str, on: bool) -> Result<()> {
        self.set(chat, "UPDATE chat SET pinned = ?2 WHERE id = ?1", on)
    }

    pub(crate) fn archive(&self, chat: &str, on: bool) -> Result<()> {
        {
            let state = self.state();
            let row = queries::chat_record(&state.db, chat)?;
            // As the interface has it: one at work, also one that asks, would be out of sight.
            if on && (row.queued || state.working(chat)) {
                return Err(refused(BUSY));
            }
            state.db.execute(
                "UPDATE chat SET archived = ?2 WHERE id = ?1",
                params![chat, on],
            )?;
        }
        self.bell.ring(chat, true);
        if on {
            self.close_tool(chat);
        }
        Ok(())
    }

    pub(crate) fn close_chat(&self, chat: &str) -> Result<()> {
        {
            let state = self.state();
            queries::chat_record(&state.db, chat)?;
            if state.working(chat) {
                return Err(refused(BUSY));
            }
        }
        self.close_tool(chat);
        Ok(())
    }

    pub(crate) fn read(&self, chat: &str, on: bool) -> Result<()> {
        self.set(chat, "UPDATE chat SET unread = ?2 WHERE id = ?1", !on)
    }

    pub(crate) fn delete(self: &Arc<Self>, chat: &str) -> Result<()> {
        let handles = {
            let mut state = self.state();
            queries::chat_record(&state.db, chat)?;
            let db = &state.db;
            Self::change(db, || {
                let runs: Vec<String> = db
                    .prepare("SELECT id FROM run WHERE chat = ?1")?
                    .query_map([chat], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                for run in runs {
                    search::forget(db, &run)?;
                }
                for table in ["step", "run", "message"] {
                    db.execute(&format!("DELETE FROM {table} WHERE chat = ?1"), [chat])?;
                }
                db.execute("DELETE FROM chat WHERE id = ?1", [chat])?;
                untidy(db)?;
                Ok(())
            })?;
            state.tidy = Some(Tidy::Merge(true));
            Self::ask_stop(&mut state, chat, true)
        };
        self.bell.ring(chat, true);
        for handle in handles {
            handle.stop();
        }
        self.close_tool(chat);
        self.dispatch()
    }

    pub(crate) fn delete_all(&self) -> Result<()> {
        let (chats, handles) = {
            let mut state = self.state();
            let db = &state.db;
            let chats: Vec<String> = db
                .prepare("SELECT id FROM chat")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Self::change(db, || {
                // The counters stay: a `rev` or an id is never given twice.
                db.execute_batch(
                    "DELETE FROM step; DELETE FROM run; DELETE FROM message; DELETE FROM chat",
                )?;
                search::clear(db)?;
                untidy(db)?;
                Ok(())
            })?;
            state.tidy = Some(Tidy::Merge(true));
            let mut handles: Vec<_> = chats
                .iter()
                .flat_map(|chat| Self::ask_stop(&mut state, chat, true))
                .collect();
            handles.extend(state.take_left());
            (chats, handles)
        };
        for handle in handles {
            handle.stop();
        }
        for chat in &chats {
            self.close_tool(chat);
        }
        Ok(())
    }
}
