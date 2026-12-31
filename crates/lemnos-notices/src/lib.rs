//! Which changes of a chat are worth telling the person, by the same rules on the Mac and on a
//! phone. It reads the chat module's `activity` answer (`docs/chat-contract.md`), whose rows are
//! runs, and takes from a row only its ids, title, outcome and end: never what was asked, said or
//! printed.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Value, json};

/// The module and query that answer with the runs, newest first.
pub const MODULE: &str = "chat";

/// The parameters of the `module_query` to ask.
pub fn question() -> Value {
    json!({ "module": MODULE, "name": "activity", "input": {} })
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
            Words::Limited | Words::Interrupted => self.needs,
            Words::Failed => self.failed,
        }
    }
}

/// Whether this `settings_set` turns a kind of notice on.
pub fn turns_on(params: &Value) -> bool {
    ["notifyDone", "notifyNeeds", "notifyFailed"]
        .iter()
        .any(|name| params["patch"][name] == true)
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
}

impl Words {
    /// The state in words.
    pub fn text(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Limited => "Needs you: limit reached",
            Self::Interrupted => "Needs you: interrupted",
            Self::Failed => "Failed",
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

/// What this device has seen since it began to watch. Held in memory only, so that nothing
/// which ended while Lemnos was not running is told of afterwards.
#[derive(Debug, Default)]
pub struct Rules {
    /// The latest end there was at the first look, by the engine's clock.
    old: Option<i64>,
    /// Runs seen working and not yet ended.
    working: HashSet<String>,
    /// Ended runs already settled, told or dropped.
    settled: HashSet<String>,
}

impl Rules {
    /// Takes one look at the runs and answers with what to tell now. What is not told now,
    /// for a switch, quiet hours or the chat being on screen, is never told.
    ///
    /// `minute` is the device's time of day; `open` is the chat now on its screen.
    pub fn observe(
        &mut self,
        page: &Value,
        settings: &Settings,
        minute: u16,
        open: Option<&str>,
    ) -> Vec<Notice> {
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
        let mut told = Vec::new();
        for run in runs {
            if run.outcome == "working" {
                self.working.insert(run.id);
                continue;
            }
            let Some(ended) = run.ended else {
                continue;
            };
            let watched = self.working.remove(&run.id);
            let words = run.words();
            if !self.settled.insert(run.id) || first || (!watched && ended < old) {
                continue;
            }
            let Some(words) = words.filter(|words| settings.wants(*words)) else {
                continue;
            };
            if settings.quiet_at(minute) || open == Some(run.chat.as_str()) {
                continue;
            }
            told.push(Notice {
                title: if run.title.trim().is_empty() {
                    "Chat".to_owned()
                } else {
                    run.title
                },
                chat: run.chat,
                words,
            });
        }
        told
    }
}
