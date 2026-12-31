//! The queue and the running runs: starting them, taking their reports and ending them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, params};

use crate::notify::{Bell, GROUP};
use crate::{
    ChatState, Clock, Config, Ending, Error, EventSink, Harness, Outcome, ProcessId, Profile,
    Profiles, Result, Retention, RunEvent, RunHandle, RunRequest, Runner, StepKind, StepReport,
    StepState, Usage, bounds, handover, queries, search,
};

pub(crate) const CARRY_ON: &str = "Carry on from where it stopped.";
const QUIT: &str = "Lemnos quit before this finished.";
const HOUR: i64 = 3_600_000;
/// Steps looked at for trimming, and pages of the file tidied, in one piece.
const TRIMMED_AT_ONCE: i64 = 200;
const PIECE: i64 = 512;
/// The most file names a run's row keeps.
const FILES: usize = 200;
const FILE_PATH: usize = 256;
const DAY: i64 = 24 * HOUR;

/// A limit was reported, with when it resets if that is known.
#[derive(Clone, Copy)]
struct Limit(Option<i64>);

/// A run that is working in this process.
// Separate facts, not one state.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Active {
    pub(crate) chat: String,
    handle: Option<Arc<dyn RunHandle>>,
    stop_asked: bool,
    /// Its chat is gone; it only holds its place until it ends.
    pub(crate) deleted: bool,
    /// Words not yet stored.
    held: String,
    stored: Option<Instant>,
    /// The message being written.
    writing: Option<i64>,
    limit: Option<Limit>,
    harness: Harness,
    /// Whether the tool has said anything: until then its messages are still waiting.
    taken: bool,
    /// Whether messages were left for a later run when this one took its own.
    split: bool,
    /// Which start of this run is working: a second one follows a session that was not there.
    attempt: u8,
    /// Whether it was asked to resume a session, and was told there is none.
    resumed: bool,
    missing: bool,
    /// Whose the session is that it begins: see [`session_of`].
    session_for: String,
}

/// What is not in the database, as it was when a question began.
pub(crate) struct Snapshot {
    pub(crate) working: HashSet<String>,
    pub(crate) default_folder: PathBuf,
}

/// Giving space back, a piece at a time so that no report waits long.
#[derive(Clone, Copy)]
pub(crate) enum Tidy {
    /// The search index drops what was deleted; `true` before its first piece.
    Merge(bool),
    /// Free pages leave the file.
    Vacuum,
}

/// Notes that something was deleted, also for the next launch if this one ends first.
pub(crate) fn untidy(db: &Connection) -> rusqlite::Result<()> {
    db.execute("INSERT OR IGNORE INTO meta VALUES ('untidy', 1)", [])?;
    Ok(())
}

pub(crate) struct State {
    pub(crate) db: Connection,
    pub(crate) config: Config,
    pub(crate) active: HashMap<String, Active>,
    closed: bool,
    /// Finished runs, by chat, that left processes running: only Stop, deleting and quitting end
    /// those.
    left: Vec<(String, Arc<dyn RunHandle>)>,
    trimmed_at: Option<i64>,
    /// The step after which trimming goes on, while it is under way.
    trim_from: Option<i64>,
    /// What is left to do to give deleted space back.
    pub(crate) tidy: Option<Tidy>,
}

impl State {
    /// What every finished run left behind, to be stopped.
    pub(crate) fn take_left(&mut self) -> impl Iterator<Item = Arc<dyn RunHandle>> {
        std::mem::take(&mut self.left)
            .into_iter()
            .map(|(_, handle)| handle)
    }

    pub(crate) fn working(&self, chat: &str) -> bool {
        self.active.values().any(|a| !a.deleted && a.chat == chat)
    }
}

pub(crate) struct Core {
    state: Mutex<State>,
    /// Asked on, so that a long question holds nothing a report waits for.
    reader: Mutex<Connection>,
    pub(crate) bell: Bell,
    runner: Arc<dyn Runner>,
    pub(crate) profiles: Arc<dyn Profiles>,
    pub(crate) clock: Arc<dyn Clock>,
}

/// A run stored as working, to be handed to the runner once the lock is free.
struct Job {
    run: String,
    chat: String,
    attempt: u8,
    request: RunRequest,
}

/// What a session belongs to: another profile, harness or account folder cannot resume it.
fn session_of(profile: &Profile) -> String {
    let access = &profile.access;
    serde_json::json!([profile.id, access.harness, access.home]).to_string()
}

/// Why a run cannot start in `folder`. The default one is made again if it was deleted.
fn missing_folder(folder: &str, default: &Path) -> Option<String> {
    let path = Path::new(folder);
    if path == default {
        // A failure shows as the folder not being there.
        let _ = std::fs::create_dir_all(path);
    }
    (!path.is_dir()).then(|| format!("The folder {folder} is not there."))
}

/// The next number of a counter in `meta`.
pub(crate) fn next(db: &Connection, key: &str) -> rusqlite::Result<i64> {
    db.query_row(
        "UPDATE meta SET value = value + 1 WHERE key = ?1 RETURNING value",
        [key],
        |row| row.get(0),
    )
}

/// The stored word for a unit variant.
pub(crate) fn word(value: impl serde::Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(word)) => word,
        _ => String::new(),
    }
}

/// Stores a message and answers with its number.
#[allow(clippy::too_many_arguments)]
fn insert_message(
    db: &Connection,
    chat: &str,
    sender: &str,
    text: &str,
    at: i64,
    run: Option<&str>,
    harness: Option<Harness>,
    state: &str,
) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO message (seq, chat, rev, sender, text, at, run, harness, state, pending)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            next(db, "id")?,
            chat,
            next(db, "rev")?,
            sender,
            text,
            at,
            run,
            harness.map(word),
            state,
            state == "sent",
        ],
    )?;
    Ok(db.last_insert_rowid())
}

/// Stores a message of the user's and gives the chat a place in the queue.
pub(crate) fn enqueue(
    db: &Connection,
    chat: &str,
    text: &str,
    skill: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    let seq = insert_message(db, chat, "user", text, now, None, None, "sent")?;
    if skill.is_some() {
        db.execute(
            "UPDATE message SET skill = ?2 WHERE seq = ?1",
            params![seq, skill],
        )?;
    }
    let place = next(db, "queue")?;
    db.execute(
        "UPDATE chat SET queued = coalesce(queued, ?2), rest = 'idle', reason = NULL,
             resets_at = NULL, unread = 0, at = ?3 WHERE id = ?1",
        params![chat, place, now],
    )?;
    Ok(())
}

/// Gives a chat a place in the queue for the messages it holds.
pub(crate) fn queue(db: &Connection, chat: &str, now: i64) -> rusqlite::Result<()> {
    let place = next(db, "queue")?;
    db.execute(
        "UPDATE chat SET queued = coalesce(queued, ?2), rest = 'idle', reason = NULL,
             resets_at = NULL, unread = 0, at = ?3 WHERE id = ?1",
        params![chat, place, now],
    )?;
    Ok(())
}

/// Whether messages wait that no run has taken up.
pub(crate) fn holds(db: &Connection, chat: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM message WHERE chat = ?1 AND pending = 1)",
        [chat],
        |row| row.get(0),
    )
}

/// Puts work that was left undone back in the queue. Messages still held go with it; when the
/// last run never reached the tool, they are all there is to carry on.
pub(crate) fn requeue(db: &Connection, chat: &str, now: i64) -> rusqlite::Result<()> {
    let reached: Option<bool> = db
        .query_row(
            "SELECT started FROM run WHERE chat = ?1 ORDER BY began DESC, rowid DESC LIMIT 1",
            [chat],
            |row| row.get(0),
        )
        .optional()?;
    if reached != Some(true) && holds(db, chat)? {
        queue(db, chat, now)
    } else {
        enqueue(db, chat, CARRY_ON, None, now)
    }
}

/// The waiting messages the next run takes: a message with a skill goes alone.
fn waiting(db: &Connection, chat: &str) -> rusqlite::Result<Waiting> {
    let mut held = db.prepare(
        "SELECT seq, text, skill FROM message WHERE chat = ?1 AND pending = 1 ORDER BY seq",
    )?;
    let mut rows = held.query([chat])?;
    let mut taken = Waiting::default();
    let mut texts: Vec<String> = Vec::new();
    while let Some(row) = rows.next()? {
        let skill: Option<String> = row.get(2)?;
        if !texts.is_empty() && (skill.is_some() || taken.skill.is_some()) {
            taken.more = true;
            break;
        }
        taken.last = row.get(0)?;
        texts.push(row.get(1)?);
        taken.skill = skill;
    }
    taken.ask = texts.join("\n\n");
    Ok(taken)
}

#[derive(Default)]
struct Waiting {
    ask: String,
    skill: Option<String>,
    /// The number of the last one taken.
    last: i64,
    /// Whether some are left for a later run.
    more: bool,
}

/// `text`, which begins `/skill`, as the harness is called with a skill.
fn called(harness: Harness, text: &str) -> String {
    match (harness, text.strip_prefix('/')) {
        (Harness::Codex, Some(rest)) => format!("${rest}"),
        _ => text.to_owned(),
    }
}

/// The tool has a run's messages now.
fn take_up(db: &Connection, run: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE message SET pending = 0, state = 'done', rev = ?2
         WHERE run = ?1 AND pending = 1",
        params![run, next(db, "rev")?],
    )?;
    db.execute("UPDATE run SET started = 1 WHERE id = ?1", [run])?;
    Ok(())
}

/// A run ended before the tool had its messages: they wait again.
fn put_back(db: &Connection, run: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE message SET run = NULL, harness = NULL, rev = ?2 WHERE run = ?1 AND pending = 1",
        params![run, next(db, "rev")?],
    )?;
    Ok(())
}

/// Takes a chat out of the queue. Its messages are held, and go with whatever runs next.
pub(crate) fn hold_queued(db: &Connection, chat: &str) -> rusqlite::Result<()> {
    db.execute("UPDATE chat SET queued = NULL WHERE id = ?1", [chat])?;
    Ok(())
}

/// Stores the words held back for one run.
fn store_words(
    db: &Connection,
    run: &str,
    active: &mut Active,
    now: i64,
) -> rusqlite::Result<bool> {
    if active.held.is_empty() || active.deleted {
        return Ok(false);
    }
    bounds::ends(&mut active.held, bounds::MESSAGE);
    if let Some(message) = active.writing {
        let length: i64 = db.query_row(
            "UPDATE message SET text = text || ?2, rev = ?3 WHERE seq = ?1
             RETURNING octet_length(text)",
            params![message, active.held, next(db, "rev")?],
            |row| row.get(0),
        )?;
        if usize::try_from(length).unwrap_or(usize::MAX) > bounds::MESSAGE {
            let mut text: String =
                db.query_row("SELECT text FROM message WHERE seq = ?1", [message], |r| {
                    r.get(0)
                })?;
            bounds::ends(&mut text, bounds::MESSAGE);
            db.execute(
                "UPDATE message SET text = ?2 WHERE seq = ?1",
                params![message, text],
            )?;
        }
    } else {
        active.writing = Some(insert_message(
            db,
            &active.chat,
            "ai",
            &active.held,
            now,
            Some(run),
            Some(active.harness),
            "writing",
        )?);
    }
    db.execute(
        "UPDATE chat SET at = ?2 WHERE id = ?1",
        params![active.chat, now],
    )?;
    active.held.clear();
    active.stored = Some(Instant::now());
    Ok(true)
}

/// A finished message replaces the words added for it.
fn store_answer(
    db: &Connection,
    run: &str,
    active: &mut Active,
    text: &str,
    now: i64,
) -> rusqlite::Result<()> {
    active.held.clear();
    let mut text = text.to_owned();
    bounds::ends(&mut text, bounds::MESSAGE);
    let text = text.as_str();
    if let Some(message) = active.writing.take() {
        db.execute(
            "UPDATE message SET text = ?2, state = 'done', rev = ?3 WHERE seq = ?1",
            params![message, text, next(db, "rev")?],
        )?;
    } else {
        let harness = Some(active.harness);
        insert_message(
            db,
            &active.chat,
            "ai",
            text,
            now,
            Some(run),
            harness,
            "done",
        )?;
    }
    Ok(())
}

/// A later report of a key keeps what it does not repeat.
fn merge(old: StepReport, new: StepReport) -> StepReport {
    StepReport {
        parent: new.parent.or(old.parent),
        command: new.command.or(old.command),
        output: new.output.or(old.output),
        exit_code: new.exit_code.or(old.exit_code),
        files: new.files.or(old.files),
        links: new.links.or(old.links),
        thinking: new.thinking.or(old.thinking),
        reason: new.reason.or(old.reason),
        ..new
    }
}

fn store_step(
    db: &Connection,
    run: &str,
    chat: &str,
    mut report: StepReport,
    now: i64,
) -> Result<()> {
    bounds::keep(&mut report);
    let old: Option<StepReport> = db
        .query_row(
            "SELECT report FROM step WHERE run = ?1 AND key = ?2",
            [run, &report.key],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .and_then(|json| serde_json::from_str(&json).ok());
    add_to_totals(db, run, old.as_ref(), &report)?;
    let report = match old {
        Some(old) => merge(old, report),
        None => report,
    };
    let ended = (report.state != StepState::Working).then_some(now);
    let json = serde_json::to_string(&report).map_err(|e| Error::Storage(e.to_string()))?;
    let seq = db.query_row(
        "INSERT INTO step (run, chat, key, rev, began, ended, report)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (run, key) DO UPDATE SET rev = excluded.rev, report = excluded.report,
             trimmed = 0,
             ended = CASE WHEN excluded.ended IS NULL THEN NULL
                          ELSE coalesce(step.ended, excluded.ended) END
         RETURNING seq",
        params![run, chat, report.key, next(db, "rev")?, now, ended, json],
        |row| row.get(0),
    )?;
    search::step(db, run, seq, &report)?;
    db.execute("UPDATE chat SET at = ?2 WHERE id = ?1", params![chat, now])?;
    Ok(())
}

/// Keeps what a run's row says of its steps, so that no list has to read them.
fn add_to_totals(
    db: &Connection,
    run: &str,
    old: Option<&StepReport>,
    new: &StepReport,
) -> Result<()> {
    let blocked = |report: &StepReport| i64::from(report.state == StepState::Blocked);
    let failed = |report: &StepReport| i64::from(report.state == StepState::Failed);
    db.execute(
        "UPDATE run SET steps = steps + ?2, blocked = blocked + ?3, failed = failed + ?4,
             changed = changed OR ?5, commands = commands OR ?6, web = web OR ?7
         WHERE id = ?1",
        params![
            run,
            i64::from(old.is_none()),
            blocked(new) - old.map_or(0, blocked),
            failed(new) - old.map_or(0, failed),
            new.kind == StepKind::Change || new.files.as_ref().is_some_and(|f| !f.is_empty()),
            new.kind == StepKind::Run || new.command.is_some(),
            new.kind == StepKind::Web,
        ],
    )?;
    if new.files.iter().flatten().next().is_none() {
        return Ok(());
    }
    let json: String = db.query_row("SELECT files FROM run WHERE id = ?1", [run], |r| r.get(0))?;
    let mut files: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
    for file in new.files.iter().flatten() {
        let mut path = file.path.clone();
        bounds::ends(&mut path, FILE_PATH);
        if files.len() < FILES && !files.contains(&path) {
            files.push(path);
        }
    }
    let json = serde_json::to_string(&files).map_err(|e| Error::Storage(e.to_string()))?;
    db.execute("UPDATE run SET files = ?2 WHERE id = ?1", [run, &json])?;
    Ok(())
}

/// Closes the steps of a run that ended without saying how they did.
fn close_steps(
    db: &Connection,
    run: &str,
    now: i64,
    state: &str,
    reason: Option<&str>,
) -> rusqlite::Result<()> {
    let working: Vec<i64> = db
        .prepare(
            "SELECT seq FROM step WHERE run = ?1 AND json_extract(report, '$.state') = 'working'
             ORDER BY seq",
        )?
        .query_map([run], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if state == "failed" {
        db.execute(
            "UPDATE run SET failed = failed + ?2 WHERE id = ?1",
            params![run, i64::try_from(working.len()).unwrap_or(i64::MAX)],
        )?;
    }
    // A `rev` each, so that a page of changes can end between any two.
    for seq in working {
        db.execute(
            "UPDATE step SET rev = ?2, ended = ?3,
                 report = CASE WHEN ?5 IS NULL THEN json_set(report, '$.state', ?4)
                          ELSE json_set(report, '$.state', ?4, '$.reason', ?5) END
             WHERE seq = ?1",
            params![seq, next(db, "rev")?, now, state, reason],
        )?;
    }
    Ok(())
}

impl Core {
    pub(crate) fn new(
        db: Connection,
        reader: Connection,
        config: Config,
        runner: Arc<dyn Runner>,
        profiles: Arc<dyn Profiles>,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        let untidy = db
            .query_row("SELECT 1 FROM meta WHERE key = 'untidy'", [], |_| Ok(()))
            .is_ok();
        Arc::new(Self {
            state: Mutex::new(State {
                db,
                config,
                active: HashMap::new(),
                closed: false,
                left: Vec::new(),
                trimmed_at: None,
                trim_from: None,
                tidy: untidy.then_some(Tidy::Merge(true)),
            }),
            reader: Mutex::new(reader),
            bell: Bell::default(),
            runner,
            profiles,
            clock,
        })
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks on the reading connection, which sees one moment: that of the running runs it is
    /// given. Writing goes on meanwhile.
    pub(crate) fn ask<T>(
        &self,
        ask: impl FnOnce(&Connection, &Snapshot) -> Result<T>,
    ) -> Result<T> {
        // Never taken while the state is locked, so the state never waits for a question.
        let reader = self.reader.lock().unwrap_or_else(PoisonError::into_inner);
        let db = reader.unchecked_transaction()?;
        let now = {
            let state = self.state();
            // The first read fixes what all the others see.
            db.query_row("SELECT count(*) FROM meta", [], |_| Ok(()))?;
            Snapshot {
                working: state
                    .active
                    .values()
                    .filter(|a| !a.deleted)
                    .map(|a| a.chat.clone())
                    .collect(),
                default_folder: state.config.default_folder.clone(),
            }
        };
        ask(&db, &now)
    }

    /// Runs `work` as one change: all of it or nothing.
    pub(crate) fn change<T>(db: &Connection, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let transaction = db.unchecked_transaction()?;
        let done = work()?;
        transaction.commit()?;
        Ok(done)
    }

    /// Ends what runs cut off by a crash left running: a tool still alive would otherwise share
    /// its session with the next one.
    fn end_left_over(&self) -> Result<()> {
        let left: Vec<String> = self
            .state()
            .db
            .prepare(
                "SELECT processes FROM run WHERE outcome = 'working' AND processes IS NOT NULL",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for json in left {
            if let Ok(processes) = serde_json::from_str::<Vec<ProcessId>>(&json) {
                self.runner.end_left_over(&processes);
            }
        }
        Ok(())
    }

    /// What was working when the engine last stopped is interrupted.
    pub(crate) fn recover(&self) -> Result<()> {
        // Before anything is changed, so that another quit here leaves them to be ended.
        self.end_left_over()?;
        let state = self.state();
        let db = &state.db;
        Self::change(db, || {
            let open: Vec<(String, String, i64)> = db
                .prepare(
                    "SELECT r.id, r.chat, c.at FROM run r JOIN chat c ON c.id = r.chat
                     WHERE r.outcome = 'working'",
                )?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (run, chat, last) in open {
                put_back(db, &run)?;
                close_steps(db, &run, last, "failed", Some(QUIT))?;
                db.execute(
                    "UPDATE run SET outcome = 'interrupted', reason = ?2, ended = max(began, ?3)
                     WHERE id = ?1",
                    params![run, QUIT, last],
                )?;
                db.execute(
                    "UPDATE message SET state = 'done', rev = ?2
                     WHERE run = ?1 AND state = 'writing'",
                    params![run, next(db, "rev")?],
                )?;
                search::answers(db, &run)?;
                db.execute(
                    "UPDATE chat SET rest = 'interrupted', reason = ?2, queued = NULL, unread = 1
                     WHERE id = ?1",
                    params![chat, QUIT],
                )?;
            }
            Ok(())
        })
    }

    pub(crate) fn close(&self) {
        for handle in self.stop_everything() {
            handle.stop();
        }
        self.bell.close();
    }

    /// Takes no more reports and answers with every run there is to stop.
    fn stop_everything(&self) -> Vec<Arc<dyn RunHandle>> {
        let mut state = self.state();
        // Words held back are part of what was done. A failure is met again at the next open.
        let _ = self.flush(&mut state, true);
        state.closed = true;
        let left = state.left.iter().map(|(_, handle)| Arc::clone(handle));
        let active = state.active.values().filter_map(|a| a.handle.clone());
        active.chain(left).collect()
    }

    pub(crate) fn shutdown(&self, patience: Duration) {
        let handles = self.stop_everything();
        for handle in &handles {
            handle.stop();
        }
        let (gone, waited) = mpsc::channel::<()>();
        let waiting = std::thread::Builder::new().spawn(move || {
            for handle in handles {
                handle.wait();
            }
            drop(gone);
        });
        if waiting.is_ok() {
            // Disconnected once all are gone; a timeout leaves the rest to their own stop.
            let _ = waited.recv_timeout(patience);
        }
    }

    /// Fills the free places, first come first served.
    pub(crate) fn dispatch(self: &Arc<Self>) -> Result<()> {
        loop {
            let job = {
                let mut state = self.state();
                if state.closed || state.active.len() >= state.config.max_runs {
                    return Ok(());
                }
                match self.take_next(&mut state)? {
                    Next::None => return Ok(()),
                    Next::Settled => continue,
                    Next::Start(job) => job,
                }
            };
            self.start(*job);
        }
    }

    /// Hands a stored run to the runner. Called without the lock.
    fn start(self: &Arc<Self>, job: Job) {
        let sink = Self::sink(Arc::downgrade(self), job.run.clone(), job.attempt);
        let handle: Arc<dyn RunHandle> = Arc::from(self.runner.start(job.request, sink));
        let stop = {
            let mut state = self.state();
            let closed = state.closed;
            if let Some(active) = state.active.get_mut(&job.run) {
                // A later start of the same run has its own handle.
                if active.attempt == job.attempt {
                    active.handle = Some(Arc::clone(&handle));
                    active.stop_asked || closed
                } else {
                    false
                }
            } else if handle.left() {
                // It ended before its handle got here.
                let gone = queries::chat_record(&state.db, &job.chat).is_err();
                if !gone {
                    state.left.push((job.chat.clone(), Arc::clone(&handle)));
                }
                gone || closed
            } else {
                false
            }
        };
        if stop {
            handle.stop();
        }
    }

    /// Takes the longest-waiting chat off the queue and stores its run.
    fn take_next(&self, state: &mut State) -> Result<Next> {
        let queued: Vec<String> = state
            .db
            .prepare("SELECT id FROM chat WHERE queued IS NOT NULL ORDER BY queued")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        // A chat has at most one run, even one that is being stopped.
        let Some(chat) = queued
            .into_iter()
            .find(|chat| state.active.values().all(|a| &a.chat != chat))
        else {
            return Ok(Next::None);
        };
        let db = &state.db;
        let now = self.clock.now();
        let limit = state.config.handover_chars;
        let (run, request, harness, session_for, split) = Self::change(db, || {
            let mut row = queries::chat_record(db, &chat)?;
            let profile = self.profiles.profile(&row.profile);
            // A profile edited to another harness cannot keep its model, and a session is
            // resumed only by what began it.
            if let Some(profile) = &profile {
                let harness = profile.access.harness;
                if harness != row.harness {
                    db.execute(
                        "UPDATE chat SET harness = ?2, model = NULL WHERE id = ?1",
                        params![chat, word(harness)],
                    )?;
                    (row.harness, row.model) = (harness, None);
                }
                // A session from before this was noted is tried: a harness that does not
                // have it says so.
                let began_it = row.session_for.as_deref();
                if began_it.is_some_and(|by| by != session_of(profile)) {
                    db.execute("UPDATE chat SET session = NULL WHERE id = ?1", [&chat])?;
                }
            }
            let taken = waiting(db, &chat)?;
            let ask = taken.ask.clone();
            let run = format!("r{}", next(db, "id")?);
            db.execute(
                "INSERT INTO run (id, chat, profile, harness, model, ask, outcome, began)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'working', ?7)",
                params![
                    run,
                    chat,
                    row.profile,
                    word(row.harness),
                    row.model,
                    ask,
                    now
                ],
            )?;
            let request = profile
                .as_ref()
                .map(|profile| {
                    let skill = taken.skill.is_some();
                    Self::request(db, &chat, profile, &ask, skill, limit)
                })
                .transpose()?;
            db.execute(
                "UPDATE message SET run = ?2, harness = ?3, rev = ?4
                 WHERE chat = ?1 AND pending = 1 AND seq <= ?5",
                params![chat, run, word(row.harness), next(db, "rev")?, taken.last],
            )?;
            // With messages left over the chat keeps its place, and runs them after this.
            db.execute(
                "UPDATE chat SET queued = CASE WHEN ?3 THEN queued END, rest = 'idle',
                     reason = NULL, resets_at = NULL, at = ?2 WHERE id = ?1",
                params![chat, now, taken.more],
            )?;
            let session_for = profile.as_ref().map(session_of).unwrap_or_default();
            Ok((run, request, row.harness, session_for, taken.more))
        })?;
        state.active.insert(
            run.clone(),
            Active {
                chat: chat.clone(),
                handle: None,
                stop_asked: false,
                deleted: false,
                held: String::new(),
                stored: None,
                writing: None,
                limit: None,
                harness,
                taken: false,
                split,
                attempt: 0,
                resumed: request.as_ref().is_some_and(|r| r.session.is_some()),
                missing: false,
                session_for,
            },
        );
        self.bell.ring(&chat, true);
        self.startable(state, run, chat, request)
    }

    /// A run just stored goes to the runner, unless it cannot.
    fn startable(
        &self,
        state: &mut State,
        run: String,
        chat: String,
        request: Option<RunRequest>,
    ) -> Result<Next> {
        let reason = match request {
            Some(request) => match missing_folder(&request.folder, &state.config.default_folder) {
                None => {
                    return Ok(Next::Start(Box::new(Job {
                        run,
                        chat,
                        attempt: 0,
                        request,
                    })));
                }
                Some(reason) => reason,
            },
            None => "That AI profile is no longer set up.".to_owned(),
        };
        self.finish(state, &run, Ending::Failed, Some(reason))?;
        Ok(Next::Settled)
    }

    /// What the runner is asked: without a session the profile knows nothing of what came
    /// before, so the earlier work goes along as text.
    fn request(
        db: &Connection,
        chat: &str,
        profile: &Profile,
        ask: &str,
        skill: bool,
        handover_chars: usize,
    ) -> Result<RunRequest> {
        let row = queries::chat_record(db, chat)?;
        let ask = if skill {
            called(profile.access.harness, ask)
        } else {
            ask.to_owned()
        };
        let prompt = match &row.session {
            Some(_) => ask,
            None => handover::prompt(db, chat, &ask, skill, handover_chars)?,
        };
        Ok(RunRequest {
            chat: String::new(),
            profile: profile.access.clone(),
            model: row.model.or_else(|| profile.model.clone()),
            folder: row.folder,
            session: row.session,
            prompt,
        })
    }

    /// The chat's session resumed in the user's own terminal.
    pub(crate) fn terminal_command(&self, chat: &str) -> Result<String> {
        let row = queries::chat_record(&self.state().db, chat)?;
        let profile = self
            .profiles
            .profile(&row.profile)
            .ok_or_else(|| Error::Refused("That AI profile is no longer set up.".into()))?;
        if profile.access.harness == Harness::Address {
            return Err(Error::Refused(
                "This AI has no terminal to continue in.".into(),
            ));
        }
        // Another account or harness than began it cannot resume it.
        let began_it = row.session_for.as_deref();
        let session = row
            .session
            .filter(|_| began_it.is_none_or(|by| by == session_of(&profile)))
            .ok_or_else(|| Error::Refused("This chat has no session yet.".into()))?;
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        lemnos_harness::terminal_command(&profile.access, &row.folder, &session, &home)
            .map_err(Error::Refused)
    }

    /// The same run once more, without the session the tool does not have.
    fn start_again(&self, state: &mut State, run: &str) -> Result<Option<Job>> {
        let limit = state.config.handover_chars;
        let State { db, active, .. } = state;
        let Some(active) = active.get_mut(run) else {
            return Ok(None);
        };
        let chat = active.chat.clone();
        let request = Self::change(db, || {
            db.execute("UPDATE chat SET session = NULL WHERE id = ?1", [&chat])?;
            let (ask, id): (String, String) =
                db.query_row("SELECT ask, profile FROM run WHERE id = ?1", [run], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
            self.profiles
                .profile(&id)
                .map(|profile| {
                    let skill: bool = db.query_row(
                        "SELECT EXISTS (SELECT 1 FROM message
                             WHERE run = ?1 AND skill IS NOT NULL)",
                        [run],
                        |r| r.get(0),
                    )?;
                    Self::request(db, &chat, &profile, &ask, skill, limit)
                })
                .transpose()
        })?;
        (active.resumed, active.missing) = (false, false);
        active.attempt += 1;
        active.handle = None;
        Ok(request.map(|request| Job {
            run: run.to_owned(),
            chat,
            attempt: active.attempt,
            request,
        }))
    }

    fn sink(core: Weak<Self>, run: String, attempt: u8) -> EventSink {
        Box::new(move |event| {
            if let Some(core) = core.upgrade() {
                // A report that cannot be stored is lost; the next query says what is wrong.
                let _ = core.event(&run, attempt, event);
            }
        })
    }

    fn event(self: &Arc<Self>, run: &str, attempt: u8, event: RunEvent) -> Result<()> {
        let ended = matches!(event, RunEvent::Ended { .. });
        let again = {
            let mut state = self.state();
            if state.closed || state.active.get(run).is_none_or(|a| a.attempt != attempt) {
                return Ok(());
            }
            match event {
                RunEvent::Ended { outcome, reason } => {
                    let retry = state
                        .active
                        .get(run)
                        .is_some_and(|a| a.missing && a.resumed && !a.stop_asked && !a.deleted);
                    let again = if retry {
                        self.start_again(&mut state, run)?
                    } else {
                        None
                    };
                    if again.is_none() {
                        self.finish(&mut state, run, outcome, reason)?;
                    }
                    again
                }
                other => {
                    self.report(&mut state, run, other)?;
                    None
                }
            }
        };
        if let Some(job) = again {
            self.start(job);
        } else if ended {
            self.dispatch()?;
        }
        Ok(())
    }

    /// Stores anything a run says before it ends.
    fn report(&self, state: &mut State, run: &str, event: RunEvent) -> Result<()> {
        let State { db, active, .. } = state;
        let Some(active) = active.get_mut(run).filter(|a| !a.deleted) else {
            return Ok(());
        };
        let chat = active.chat.clone();
        let now = self.clock.now();
        let takes = !active.taken
            && !matches!(
                event,
                RunEvent::Processes { .. } | RunEvent::Limit { .. } | RunEvent::SessionMissing
            );
        let session_for = active.session_for.clone();
        let told = Self::change(db, || {
            if takes {
                take_up(db, run)?;
            }
            Ok(match event {
                RunEvent::Session { id } => {
                    db.execute(
                        "UPDATE chat SET session = ?2, session_for = ?3 WHERE id = ?1",
                        [&chat, &id, &session_for],
                    )?;
                    false
                }
                RunEvent::Model { model } => {
                    db.execute("UPDATE run SET model = ?2 WHERE id = ?1", [run, &model])?;
                    true
                }
                RunEvent::Text { text } => {
                    active.held.push_str(&text);
                    active.stored.is_none_or(|at| at.elapsed() >= GROUP)
                        && store_words(db, run, active, now)?
                }
                RunEvent::Answer { text } => {
                    store_answer(db, run, active, &text, now)?;
                    true
                }
                RunEvent::Step { step } => {
                    store_words(db, run, active, now)?;
                    store_step(db, run, &chat, step, now)?;
                    true
                }
                RunEvent::Usage { usage } => {
                    store_usage(db, run, usage)?;
                    true
                }
                RunEvent::Limit { resets_at } => {
                    active.limit = Some(Limit(resets_at));
                    false
                }
                RunEvent::Processes { processes } => {
                    let json = serde_json::to_string(&processes)
                        .map_err(|e| Error::Storage(e.to_string()))?;
                    db.execute("UPDATE run SET processes = ?2 WHERE id = ?1", [run, &json])?;
                    false
                }
                RunEvent::SessionMissing => {
                    active.missing = true;
                    false
                }
                RunEvent::Took { .. } | RunEvent::Asked { .. } | RunEvent::AskEnded { .. } => false,
                RunEvent::Ended { .. } => false,
            })
        })?;
        active.taken |= takes;
        if told || takes {
            self.bell.ring(&chat, takes);
        }
        Ok(())
    }

    fn finish(
        &self,
        state: &mut State,
        run: &str,
        ending: Ending,
        reason: Option<String>,
    ) -> Result<()> {
        let Some(mut active) = state.active.remove(run) else {
            return Ok(());
        };
        if active.deleted {
            return Ok(());
        }
        if let Some(handle) = active.handle.as_ref().filter(|handle| handle.left()) {
            state.left.push((active.chat.clone(), Arc::clone(handle)));
        }
        let db = &state.db;
        let now = self.clock.now();
        let chat = active.chat.clone();
        let outcome = match ending {
            Ending::Done => Outcome::Done,
            _ if active.stop_asked => Outcome::Stopped,
            _ if active.limit.is_some() => Outcome::Limited,
            Ending::Failed => Outcome::Failed,
            Ending::Stopped => Outcome::Stopped,
        };
        let resets_at = active
            .limit
            .and_then(|limit| limit.0)
            .filter(|_| outcome == Outcome::Limited);
        let rest = match outcome {
            Outcome::Failed => ChatState::Failed,
            Outcome::Stopped => ChatState::Stopped,
            Outcome::Limited => ChatState::Limited,
            _ => ChatState::Idle,
        };
        Self::change(db, || {
            let reason = reason.or_else(|| {
                (outcome == Outcome::Limited).then(|| {
                    let profile: String = db
                        .query_row("SELECT profile FROM run WHERE id = ?1", [run], |r| r.get(0))
                        .unwrap_or_default();
                    let name = self.profiles.profile(&profile).map_or(profile, |p| p.name);
                    format!("{name} reached its limit.")
                })
            });
            store_words(db, run, &mut active, now)?;
            if !active.taken {
                if outcome == Outcome::Done {
                    take_up(db, run)?;
                } else {
                    put_back(db, run)?;
                }
            }
            db.execute(
                "UPDATE message SET state = 'done', rev = ?2 WHERE run = ?1 AND state = 'writing'",
                params![run, next(db, "rev")?],
            )?;
            search::answers(db, run)?;
            if outcome == Outcome::Done {
                close_steps(db, run, now, "done", None)?;
            } else {
                close_steps(db, run, now, "failed", Some("The run ended first."))?;
            }
            db.execute(
                "UPDATE run SET outcome = ?2, reason = ?3, ended = ?4 WHERE id = ?1",
                params![run, word(outcome), reason, now],
            )?;
            // A message queued behind this run waits for another AI or a reset.
            db.execute(
                "UPDATE chat SET rest = ?2, reason = ?3, resets_at = ?4, at = ?5,
                     unread = CASE WHEN ?6 THEN unread ELSE 1 END,
                     queued = CASE WHEN ?7 THEN NULL ELSE queued END
                 WHERE id = ?1",
                params![
                    chat,
                    word(rest),
                    reason,
                    resets_at,
                    now,
                    outcome == Outcome::Stopped,
                    // Messages left for a later run would otherwise start the same one for ever.
                    outcome == Outcome::Limited
                        || (active.split && !active.taken && outcome != Outcome::Done),
                ],
            )?;
            Ok(())
        })?;
        self.bell.ring(&chat, true);
        Ok(())
    }

    /// Asks a run to end. The handle is stopped by the caller, without the lock.
    pub(crate) fn ask_stop(state: &mut State, chat: &str, delete: bool) -> Vec<Arc<dyn RunHandle>> {
        let mut handles: Vec<_> = state
            .active
            .values_mut()
            .filter(|a| a.chat == chat)
            .filter_map(|a| {
                a.stop_asked = true;
                a.deleted |= delete;
                a.handle.clone()
            })
            .collect();
        state.left.retain(|(of, handle)| {
            let this = of == chat;
            if this {
                handles.push(Arc::clone(handle));
            }
            !this
        });
        handles
    }

    /// Stores words held for longer than the grouping time.
    pub(crate) fn flush_old(&self) -> Result<()> {
        self.flush(&mut self.state(), false)
    }

    fn flush(&self, state: &mut State, all: bool) -> Result<()> {
        let State {
            db, active, closed, ..
        } = state;
        if *closed {
            return Ok(());
        }
        let now = self.clock.now();
        for (run, active) in active.iter_mut() {
            if !active.held.is_empty()
                && (all || active.stored.is_none_or(|at| at.elapsed() >= GROUP))
                && Self::change(db, || Ok(store_words(db, run, active, now)?))?
            {
                self.bell.ring(&active.chat, false);
            }
        }
        Ok(())
    }

    pub(crate) fn tick(self: &Arc<Self>) -> Result<()> {
        {
            let mut state = self.state();
            if state.closed {
                return Ok(());
            }
            self.flush(&mut state, true)?;
            let db = &state.db;
            let now = self.clock.now();
            let due: Vec<String> = db
                .prepare(
                    "SELECT id FROM chat WHERE rest = 'waiting' AND resets_at <= ?1
                     ORDER BY resets_at",
                )?
                .query_map([now], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for chat in due {
                Self::change(db, || Ok(requeue(db, &chat, now)?))?;
                self.bell.ring(&chat, true);
            }
        }
        self.housekeep()?;
        self.dispatch()
    }

    /// One small piece of what is left to do: trimming, then giving space back.
    pub(crate) fn housekeep(&self) -> Result<()> {
        let mut state = self.state();
        if state.closed {
            return Ok(());
        }
        let now = self.clock.now();
        if state.trim_from.is_none() && state.trimmed_at.is_none_or(|at| now - at >= HOUR) {
            state.trimmed_at = Some(now);
            state.trim_from = Some(0);
        }
        if let Some(from) = state.trim_from {
            return self.trim(&mut state, from, now);
        }
        let Some(tidy) = state.tidy else {
            return Ok(());
        };
        state.tidy = Self::tidy(&state.db, tidy)?;
        Ok(())
    }

    fn tidy(db: &Connection, tidy: Tidy) -> Result<Option<Tidy>> {
        match tidy {
            Tidy::Merge(first) => {
                let changes = || db.query_row("SELECT total_changes()", [], |r| r.get::<_, i64>(0));
                let before = changes()?;
                // In pages. A negative number also brings all the index together.
                let pages: i64 = if first { -PIECE } else { PIECE };
                db.execute(
                    "INSERT INTO search (search, rank) VALUES ('merge', ?1)",
                    [pages],
                )?;
                // Fewer than two changes: there was nothing left to merge.
                Ok(Some(if changes()? - before < 2 {
                    Tidy::Vacuum
                } else {
                    Tidy::Merge(false)
                }))
            }
            Tidy::Vacuum => {
                // Each row stepped over frees one page.
                let mut vacuum = db.prepare(&format!("PRAGMA incremental_vacuum({PIECE})"))?;
                let mut rows = vacuum.query([])?;
                while rows.next()?.is_some() {}
                drop(rows);
                let free: i64 = db.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
                if free > 0 {
                    return Ok(Some(Tidy::Vacuum));
                }
                // The file is cut when the log has been written back, which a question being
                // answered can put off.
                let whole: bool = db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| {
                    Ok(r.get::<_, i64>(1)? == r.get::<_, i64>(2)?)
                })?;
                if !whole {
                    return Ok(Some(Tidy::Vacuum));
                }
                db.execute("DELETE FROM meta WHERE key = 'untidy'", [])?;
                Ok(None)
            }
        }
    }

    /// Drops output, thinking and diffs of the next few steps older than the retention.
    fn trim(&self, state: &mut State, from: i64, now: i64) -> Result<()> {
        let days = match state.config.retention {
            Retention::Forever => {
                state.trim_from = None;
                return Ok(());
            }
            Retention::Days365 => 365,
            Retention::Days90 => 90,
        };
        let State { db, active, .. } = state;
        let cutoff = now - days * DAY;
        let (chats, next_from) = Self::change(db, || {
            let steps: Vec<(i64, String, String, i64, String)> = db
                .prepare_cached(
                    "SELECT seq, chat, report, began, run FROM step WHERE seq > ?1
                     ORDER BY seq LIMIT ?2",
                )?
                .query_map([from, TRIMMED_AT_ONCE], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            // Steps are numbered as they begin: past the first young one there are no old ones.
            let next_from = steps
                .last()
                .filter(|_| i64::try_from(steps.len()) == Ok(TRIMMED_AT_ONCE))
                .filter(|last| last.3 < cutoff)
                .map(|last| last.0);
            let mut chats = Vec::new();
            for (seq, chat, json, began, run) in steps {
                if began >= cutoff || active.contains_key(&run) {
                    continue;
                }
                let Ok(mut report) = serde_json::from_str::<StepReport>(&json) else {
                    continue;
                };
                let diffs = report.files.iter().flatten().any(|f| f.diff.is_some());
                if report.output.is_none() && report.thinking.is_none() && !diffs {
                    continue;
                }
                report.output = None;
                report.thinking = None;
                for file in report.files.iter_mut().flatten() {
                    file.diff = None;
                }
                let json =
                    serde_json::to_string(&report).map_err(|e| Error::Storage(e.to_string()))?;
                db.execute(
                    "UPDATE step SET report = ?2, trimmed = 1, rev = ?3 WHERE seq = ?1",
                    params![seq, json, next(db, "rev")?],
                )?;
                chats.push(chat);
            }
            if !chats.is_empty() {
                untidy(db)?;
            }
            Ok((chats, next_from))
        })?;
        state.trim_from = next_from;
        if !chats.is_empty() {
            state.tidy = Some(Tidy::Merge(true));
        }
        for chat in chats {
            self.bell.ring(&chat, false);
        }
        Ok(())
    }

    pub(crate) fn set_retention(&self, retention: Retention) -> Result<()> {
        {
            let mut state = self.state();
            state.config.retention = retention;
            state.trimmed_at = Some(self.clock.now());
            state.trim_from = Some(0);
        }
        // Trimmed before this returns, with the lock let go between pieces.
        while self.state().trim_from.is_some() {
            self.housekeep()?;
        }
        Ok(())
    }

    pub(crate) fn set_max_runs(self: &Arc<Self>, max: usize) -> Result<()> {
        self.state().config.max_runs = max.max(1);
        self.dispatch()
    }
}

enum Next {
    None,
    /// Ended without being started.
    Settled,
    Start(Box<Job>),
}

fn store_usage(db: &Connection, run: &str, usage: Usage) -> Result<()> {
    let json = serde_json::to_string(&usage).map_err(|e| Error::Storage(e.to_string()))?;
    db.execute("UPDATE run SET usage = ?2 WHERE id = ?1", [run, &json])?;
    Ok(())
}
