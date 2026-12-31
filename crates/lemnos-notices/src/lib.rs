//! Which changes of a chat are worth telling the person, by the same rules on the Mac and on a
//! phone. It reads the chat module's `ended` answer (`docs/chat-contract.md`), whose rows are
//! runs, and takes from a row only its ids, title, outcome and end: never what was asked, said or
//! printed.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The module that answers with the runs.
pub const MODULE: &str = "chat";
/// Its query for the runs at work and those that ended last, newest end first. Not Activity's,
/// which goes by when runs began: a long one would be far down it by the time it ends.
pub const QUERY: &str = "ended";

/// The parameters of the `module_query` to ask.
pub fn question() -> Value {
    json!({ "module": MODULE, "name": QUERY, "input": {} })
}

/// The settings that bear on notices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Settings {
    /// A run finished.
    pub done: bool,
    /// A chat needs the person: it reached a limit or was interrupted.
    pub needs: bool,
    /// A run failed.
    pub failed: bool,
    /// A notice of a finished run makes a sound.
    pub sound: bool,
    /// Whether quiet hours are on.
    pub quiet: bool,
    /// When they begin, in minutes after midnight.
    from: u16,
    /// When they end; earlier than `from` when they pass midnight.
    to: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            done: true,
            needs: true,
            failed: true,
            sound: false,
            quiet: false,
            from: 22 * 60,
            to: 7 * 60,
        }
    }
}

/// `HH:MM` as minutes after midnight.
fn minutes(clock: &str) -> Option<u16> {
    let (hours, minutes) = clock.split_once(':')?;
    let (hours, minutes): (u16, u16) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then(|| hours * 60 + minutes)
}

impl Settings {
    /// From the engine's settings, as `settings_get` answers. The one place that knows their
    /// names; a setting that is absent or unreadable has its usual value.
    pub fn read(core: &Value) -> Self {
        let usual = Self::default();
        let switch = |name: &str, usual| core[name].as_bool().unwrap_or(usual);
        let time = |name: &str, usual| core[name].as_str().and_then(minutes).unwrap_or(usual);
        Self {
            done: switch("notifyDone", usual.done),
            needs: switch("notifyNeeds", usual.needs),
            failed: switch("notifyFailed", usual.failed),
            sound: switch("soundWhenDone", usual.sound),
            quiet: switch("quietHours", usual.quiet),
            from: time("quietFrom", usual.from),
            to: time("quietTo", usual.to),
        }
    }

    /// Whether any kind of notice is wanted.
    pub fn any(&self) -> bool {
        self.done || self.needs || self.failed
    }

    /// Whether this minute of the day, local to the device, is in quiet hours.
    pub fn quiet_at(&self, minute: u16) -> bool {
        let inside = if self.from <= self.to {
            (self.from..self.to).contains(&minute)
        } else {
            minute >= self.from || minute < self.to
        };
        self.quiet && inside
    }

    fn wants(&self, words: Words) -> bool {
        match words {
            Words::Done => self.done,
            Words::Limited | Words::Interrupted | Words::Asked => self.needs,
            Words::Failed => self.failed,
        }
    }
}

/// How a run ended, of the ways worth telling. A stop by the person is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    /// It finished.
    Done,
    /// The profile's plan allows no more until a reset.
    Limited,
    /// The engine quit while it ran.
    Interrupted,
    /// It failed.
    Failed,
    /// Its tool waits for an answer.
    Asked,
}

impl Words {
    /// The state as a locked screen may show it, of no chat by name.
    pub fn public(self) -> &'static str {
        match self {
            Self::Done => "A chat is done",
            Self::Limited | Self::Interrupted | Self::Asked => "A chat needs you",
            Self::Failed => "A chat failed",
        }
    }

    /// The state in words.
    pub fn text(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Limited => "Needs you: limit reached",
            Self::Interrupted => "Needs you: interrupted",
            Self::Failed => "Failed",
            Self::Asked => "It has a question",
        }
    }
}

/// Something to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The chat to open.
    pub chat: String,
    /// The chat's title.
    pub title: String,
    /// How its run ended.
    pub words: Words,
    /// When it ended, or asked, by the engine's clock.
    pub ended: i64,
}

/// A question that waits for an answer.
#[derive(Deserialize)]
struct Question {
    id: String,
    chat: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    at: i64,
}

fn titled(title: String) -> String {
    if title.trim().is_empty() {
        "Chat".to_owned()
    } else {
        title
    }
}

#[derive(Deserialize)]
struct Run {
    id: String,
    chat: String,
    #[serde(default)]
    title: String,
    outcome: String,
    #[serde(default)]
    ended: Option<i64>,
}

impl Run {
    fn words(&self) -> Option<Words> {
        match self.outcome.as_str() {
            "done" => Some(Words::Done),
            "limited" => Some(Words::Limited),
            "interrupted" => Some(Words::Interrupted),
            "failed" => Some(Words::Failed),
            _ => None,
        }
    }
}

/// When and where a look is taken.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// The device's time of day, in minutes after midnight.
    pub minute: u16,
    /// The device's time of day at a moment in Unix milliseconds.
    pub minute_of: fn(i64) -> u16,
    /// Runs that ended before this, by the engine's clock, are too old to tell of.
    pub not_before: i64,
    /// The chat now on the screen.
    pub open: Option<&'a str>,
}

/// What goes on a phone's screen: one for each chat, which its next one replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting {
    /// The chat to open.
    pub chat: String,
    /// The first line.
    pub title: String,
    /// The rest.
    pub text: String,
    /// All that a locked screen may show: no title, which is the start of what was asked.
    pub public: String,
}

impl From<Notice> for Posting {
    fn from(notice: Notice) -> Self {
        Self {
            chat: notice.chat,
            title: notice.title,
            text: notice.words.text().to_owned(),
            public: notice.words.public().to_owned(),
        }
    }
}

/// What a device has seen since it began to watch. A phone keeps it, so that after being ended
/// by the system it can tell what it missed; the Mac does not, and so tells nothing that ended
/// while Lemnos was not running.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// The latest end there was at the first look, by the engine's clock.
    old: Option<i64>,
    /// Runs seen working and not yet ended.
    working: HashSet<String>,
    /// Ended runs already settled, told or dropped.
    settled: HashSet<String>,
    /// The latest end seen so far.
    heard: i64,
    /// The runs of the last look.
    #[serde(skip)]
    page: Vec<String>,
}

impl Rules {
    /// What to keep so that a later start goes on from here.
    #[must_use]
    pub fn kept(&self) -> Self {
        Self {
            old: self.old.map(|old| old.max(self.heard)),
            working: self.working.clone(),
            settled: self
                .page
                .iter()
                .filter(|id| self.settled.contains(*id))
                .cloned()
                .collect(),
            heard: self.heard,
            page: self.page.clone(),
        }
    }

    /// Takes one look at the runs and answers with what to tell now, newest first. What is not
    /// told now, for a switch, quiet hours, age or the chat being on screen, is never told.
    pub fn observe(&mut self, page: &Value, settings: &Settings, now: &Moment) -> Vec<Notice> {
        let Some(rows) = page["runs"].as_array() else {
            return Vec::new();
        };
        let runs: Vec<Run> = rows
            .iter()
            .filter_map(|row| Run::deserialize(row).ok())
            .collect();
        let first = self.old.is_none();
        if first {
            self.old = Some(runs.iter().filter_map(|run| run.ended).max().unwrap_or(0));
        }
        let old = self.old.unwrap_or_default();
        self.page = runs.iter().map(|run| run.id.clone()).collect();
        let mut told = Vec::new();
        let questions = page["asking"].as_array().into_iter().flatten();
        for question in questions.filter_map(|row| Question::deserialize(row).ok()) {
            // Beside the runs' ids, which have no such mark.
            let id = format!("?{}", question.id);
            self.page.push(id.clone());
            let quiet = settings.quiet_at(now.minute);
            if !self.settled.insert(id)
                || first
                || !settings.wants(Words::Asked)
                || quiet
                || now.open == Some(question.chat.as_str())
            {
                continue;
            }
            told.push(Notice {
                title: titled(question.title),
                chat: question.chat,
                words: Words::Asked,
                ended: question.at,
            });
        }
        for run in runs {
            if run.outcome == "working" {
                self.working.insert(run.id);
                continue;
            }
            let Some(ended) = run.ended else {
                continue;
            };
            self.heard = self.heard.max(ended);
            let watched = self.working.remove(&run.id);
            let words = run.words();
            if !self.settled.insert(run.id) || first || (!watched && ended < old) {
                continue;
            }
            let Some(words) = words.filter(|words| settings.wants(*words)) else {
                continue;
            };
            // Neither shown in quiet hours nor held over from them.
            let quiet = settings.quiet_at(now.minute) || settings.quiet_at((now.minute_of)(ended));
            if quiet || ended < now.not_before || now.open == Some(run.chat.as_str()) {
                continue;
            }
            told.push(Notice {
                title: titled(run.title),
                chat: run.chat,
                words,
                ended,
            });
        }
        told
    }
}
