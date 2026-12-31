//! Chats, their runs and steps in `chat.db`, the queue, waiting at a limit, hand-over, Activity
//! and Analysis, as `docs/chat-contract.md` says. The harness is reached through [`Runner`].
//!
//! One lock guards the database and the running runs. It is never held while the runner or the
//! change callback is called.

mod acts;
mod bounds;
mod db;
mod handover;
mod notify;
mod queries;
mod runs;
mod search;
mod types;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

pub use lemnos_harness::{Answers, Choice, EventSink, OwnTurn, Question, RunHandle, Runner};
pub use notify::Change;
pub use types::*;

/// One account with one harness, or one own AI address.
#[derive(Clone, Debug)]
pub struct Profile {
    /// Its stable id.
    pub id: String,
    /// What the user calls it.
    pub name: String,
    /// The model a chat gets when it names none.
    pub model: Option<String>,
    /// What the runner needs.
    pub access: ProfileAccess,
}

/// The profiles the user has set up. Called while the library's lock is held, so it must not
/// call back into the library.
pub trait Profiles: std::marker::Send + Sync {
    /// The profile with this id.
    fn profile(&self, id: &str) -> Option<Profile>;
    /// The one used when a new chat names none.
    fn default_profile(&self) -> Option<String>;
}

/// The time, injected.
pub trait Clock: std::marker::Send + Sync {
    /// Now, in Unix milliseconds.
    fn now(&self) -> i64;

    /// Milliseconds that local time was ahead of UTC at `at`. `None` asks the system.
    fn offset(&self, _at: i64) -> Option<i64> {
        None
    }
}

/// The system's clock and time zone.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

/// How long the whole of a step is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Retention {
    /// Nothing is trimmed.
    #[default]
    Forever,
    /// A year.
    Days365,
    /// Three months.
    Days90,
}

/// What the library is opened with.
#[derive(Clone, Debug)]
pub struct Config {
    /// Where `chat.db` lives.
    pub data_dir: PathBuf,
    /// The work folder of a chat that picks none, `~/Lemnos`.
    pub default_folder: PathBuf,
    /// Runs that work at once.
    pub max_runs: usize,
    /// How long steps are kept whole.
    pub retention: Retention,
    /// The most characters of earlier work a hand-over carries.
    pub handover_chars: usize,
}

impl Config {
    /// The usual settings: three runs at once, everything kept.
    pub fn new(data_dir: impl Into<PathBuf>, default_folder: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            default_folder: default_folder.into(),
            max_runs: 3,
            retention: Retention::Forever,
            handover_chars: 24_000,
        }
    }
}

/// Why something was not done.
#[derive(Debug)]
pub enum Error {
    /// No such chat or run.
    NotFound,
    /// Not possible as things stand; the text is for the user.
    Refused(String),
    /// The input or the name of a query or act is wrong.
    Invalid(String),
    /// The database failed.
    Storage(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("That is no longer there."),
            Self::Refused(text) | Self::Invalid(text) => f.write_str(text),
            Self::Storage(cause) => write!(f, "Chats could not be read or saved ({cause})."),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => Self::NotFound,
            other => Self::Storage(other.to_string()),
        }
    }
}

/// The result of a query or act.
pub type Result<T> = std::result::Result<T, Error>;

/// The open library. Dropping it stops the running runs; they read as interrupted next time.
pub struct ChatLibrary {
    core: Arc<runs::Core>,
    worker: Option<std::thread::JoinHandle<()>>,
    notice: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfChat {
    chat: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfAnswer {
    chat: String,
    id: String,
    answers: Answers,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GiveTo {
    chat: String,
    profile: String,
    #[serde(default)]
    model: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rename {
    chat: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Flag {
    chat: String,
    on: bool,
}

#[derive(Deserialize)]
struct List {
    #[serde(default)]
    archived: bool,
}

#[derive(Deserialize)]
struct Since {
    id: String,
    #[serde(default)]
    after: Option<i64>,
    #[serde(default)]
    before: Option<String>,
}

impl Since {
    fn page(&self) -> Result<queries::Which> {
        let number = |id: &str, kind: char| id.strip_prefix(kind).and_then(|n| n.parse().ok());
        match (&self.before, self.after) {
            (Some(before), _) => number(before, 's')
                .map(queries::Which::StepsBefore)
                .or_else(|| number(before, 'm').map(queries::Which::MessagesBefore))
                .ok_or_else(|| Error::Invalid("That is not a step or a message.".to_owned())),
            (None, Some(after)) => Ok(queries::Which::After(after)),
            (None, None) => Ok(queries::Which::Newest),
        }
    }
}

#[derive(Deserialize)]
struct OfStep {
    id: String,
}

fn since(after: Option<i64>) -> queries::Which {
    after.map_or(queries::Which::Newest, queries::Which::After)
}

#[derive(Deserialize)]
struct Span {
    days: u32,
    #[serde(default)]
    harness: Option<Harness>,
    #[serde(default)]
    day: Option<String>,
}

fn input<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| Error::Invalid(format!("Not understood: {e}")))
}

fn answer(value: impl serde::Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error::Storage(e.to_string()))
}

impl ChatLibrary {
    /// Opens `chat.db`, marks what was running as interrupted and starts what was queued.
    /// `changed` is called from the library's own thread.
    pub fn open(
        config: Config,
        runner: Arc<dyn Runner>,
        profiles: Arc<dyn Profiles>,
        clock: Arc<dyn Clock>,
        changed: impl Fn(Change) + std::marker::Send + 'static,
    ) -> Result<Self> {
        let (db, notice) = db::open(&config.data_dir)?;
        let reader = db::reader(&config.data_dir)?;
        let core = runs::Core::new(db, reader, config, runner, profiles, clock);
        core.recover()?;
        core.watch_tools();
        core.watch_turns();
        let worker = notify::spawn(&core, Box::new(changed))?;
        core.tick()?;
        Ok(Self {
            core,
            worker: Some(worker),
            notice,
        })
    }

    /// What the user should be told about opening, if anything.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Stores written words still held, runs waits that are due, trims and fills free places.
    /// The library does this itself about once a second.
    pub fn tick(&self) -> Result<()> {
        self.core.tick()
    }

    /// For quitting: stops every run and whatever finished runs left behind, and waits for them
    /// at most `patience`. Nothing is stored after this; what was working reads as interrupted
    /// when the library is next opened.
    pub fn shutdown(&self, patience: Duration) {
        self.core.shutdown(patience);
    }

    /// Changes how long steps are kept whole, and trims at once.
    pub fn set_retention(&self, retention: Retention) -> Result<()> {
        self.core.set_retention(retention)
    }

    /// Changes how many runs work at once.
    pub fn set_max_runs(&self, max: usize) -> Result<()> {
        self.core.set_max_runs(max)
    }

    /// `list`: newest first.
    pub fn list(&self, archived: bool) -> Result<Vec<ChatRow>> {
        self.core.list(archived)
    }

    /// `chat`: the newest messages and steps, or with `after` the messages and steps with a greater `rev`.
    pub fn chat(&self, id: &str, after: Option<i64>) -> Result<ChatView> {
        self.core.chat(id, since(after))
    }

    /// `message`: one message whole.
    pub fn message(&self, id: &str) -> Result<Message> {
        self.core.message(id)
    }

    /// `step`: one step whole.
    pub fn step(&self, id: &str) -> Result<Step> {
        self.core.step(id)
    }

    /// `activity`.
    pub fn activity(&self, query: &ActivityQuery) -> Result<ActivityPage> {
        self.core.activity(query)
    }

    /// `ended`: the runs at work, then the last to end, for notices.
    pub fn ended(&self) -> Result<Vec<RunRow>> {
        self.core.ended()
    }

    /// `run`.
    pub fn run(&self, id: &str, after: Option<i64>) -> Result<RunView> {
        self.core.run(id, since(after))
    }

    /// `analysis` of the last `days` local days, today included. With a `day`, the
    /// harnesses, failures and longest runs are that day's alone.
    pub fn analysis(
        &self,
        days: u32,
        harness: Option<Harness>,
        day: Option<&str>,
    ) -> Result<Analysis> {
        self.core.analysis(days, harness, day)
    }

    /// `folders`: the default first, then those used lately.
    pub fn folders(&self) -> Result<Vec<String>> {
        self.core.folders()
    }

    /// `terminalCommand`: the line for the user's shell that continues the chat there.
    pub fn terminal_command(&self, chat: &str) -> Result<String> {
        self.core.terminal_command(chat)
    }

    /// `asking`: the questions that wait for an answer, for notices.
    pub fn asking(&self) -> Result<Vec<Waits>> {
        self.core.asking()
    }

    /// `answer`: once, the open question `id` of a chat, one list for each of its questions.
    pub fn answer(&self, chat: &str, id: &str, answers: Answers) -> Result<()> {
        self.core.answer(chat, id, answers)
    }

    /// `close`: the chat's open tool. Refused while it works.
    pub fn close(&self, chat: &str) -> Result<()> {
        self.core.close_chat(chat)
    }

    /// `send`: answers with the chat's id.
    pub fn send(&self, send: Send) -> Result<String> {
        self.core.send(send)
    }

    /// `stop`: the run, what is queued behind it and any wait.
    pub fn stop(&self, chat: &str) -> Result<()> {
        self.core.stop(chat)
    }

    /// `stopAll`.
    pub fn stop_all(&self) -> Result<()> {
        self.core.stop_all()
    }

    /// `carryOn`.
    pub fn carry_on(&self, chat: &str) -> Result<()> {
        self.core.carry_on(chat)
    }

    /// `giveTo`: a chat that ran into a limit or failed also carries on there.
    pub fn give_to(&self, chat: &str, profile: &str, model: Option<&str>) -> Result<()> {
        self.core.give_to(chat, profile, model)
    }

    /// `wait` until the limit resets.
    pub fn wait(&self, chat: &str) -> Result<()> {
        self.core.wait(chat)
    }

    /// `cancelWait`.
    pub fn cancel_wait(&self, chat: &str) -> Result<()> {
        self.core.cancel_wait(chat)
    }

    /// `rename`.
    pub fn rename(&self, chat: &str, title: &str) -> Result<()> {
        self.core.rename(chat, title)
    }

    /// `pin`.
    pub fn pin(&self, chat: &str, on: bool) -> Result<()> {
        self.core.pin(chat, on)
    }

    /// `archive`.
    pub fn archive(&self, chat: &str, on: bool) -> Result<()> {
        self.core.archive(chat, on)
    }

    /// `read`: `on` marks it read, off marks it unread.
    pub fn read(&self, chat: &str, on: bool) -> Result<()> {
        self.core.read(chat, on)
    }

    /// `delete`.
    pub fn delete(&self, chat: &str) -> Result<()> {
        self.core.delete(chat)
    }

    /// `deleteAll`.
    pub fn delete_all(&self) -> Result<()> {
        self.core.delete_all()
    }

    /// `export`: everything, without session ids or anything of a profile but its id.
    pub fn export(&self) -> Result<Export> {
        self.core.export()
    }

    /// The contract's `module_query('chat', name, input)`.
    pub fn query(&self, name: &str, value: Value) -> Result<Value> {
        match name {
            "list" => answer(self.list(input::<List>(value)?.archived)?),
            "chat" => {
                let of: Since = input(value)?;
                answer(self.core.chat(&of.id, of.page()?)?)
            }
            "activity" => answer(self.activity(&input(value)?)?),
            "ended" => Ok(json!({ "runs": self.ended()?, "asking": self.asking()? })),
            "run" => {
                let of: Since = input(value)?;
                answer(self.core.run(&of.id, of.page()?)?)
            }
            "analysis" => {
                let of: Span = input(value)?;
                answer(self.analysis(of.days, of.harness, of.day.as_deref())?)
            }
            "message" => answer(self.message(&input::<OfStep>(value)?.id)?),
            "step" => answer(self.step(&input::<OfStep>(value)?.id)?),
            "folders" => answer(self.folders()?),
            "terminalCommand" => {
                let of: OfChat = input(value)?;
                answer(self.terminal_command(&of.chat)?)
            }
            _ => Err(Error::Invalid(format!("No query is called {name}."))),
        }
    }

    /// The contract's `module_act('chat', name, input)`.
    pub fn act(&self, name: &str, value: Value) -> Result<Value> {
        let done = |()| json!(null);
        let chat = |value| input::<OfChat>(value).map(|of| of.chat);
        match name {
            "send" => answer(self.send(input(value)?)?),
            "stop" => self.stop(&chat(value)?).map(done),
            "stopAll" => self.stop_all().map(done),
            "answer" => {
                let to: OfAnswer = input(value)?;
                self.answer(&to.chat, &to.id, to.answers).map(done)
            }
            "close" => self.close(&chat(value)?).map(done),
            "carryOn" => self.carry_on(&chat(value)?).map(done),
            "giveTo" => {
                let to: GiveTo = input(value)?;
                self.give_to(&to.chat, &to.profile, to.model.as_deref())
                    .map(done)
            }
            "wait" => self.wait(&chat(value)?).map(done),
            "cancelWait" => self.cancel_wait(&chat(value)?).map(done),
            "rename" => {
                let to: Rename = input(value)?;
                self.rename(&to.chat, &to.title).map(done)
            }
            "pin" => {
                let flag: Flag = input(value)?;
                self.pin(&flag.chat, flag.on).map(done)
            }
            "archive" => {
                let flag: Flag = input(value)?;
                self.archive(&flag.chat, flag.on).map(done)
            }
            "read" => {
                let flag: Flag = input(value)?;
                self.read(&flag.chat, flag.on).map(done)
            }
            "delete" => self.delete(&chat(value)?).map(done),
            "deleteAll" => self.delete_all().map(done),
            "export" => answer(self.export()?),
            _ => Err(Error::Invalid(format!("No act is called {name}."))),
        }
    }
}

impl Drop for ChatLibrary {
    fn drop(&mut self) {
        self.core.close();
        // The callback may own the last reference and drop the library on its own thread.
        if let Some(worker) = self.worker.take()
            && worker.thread().id() != std::thread::current().id()
        {
            let _ = worker.join();
        }
    }
}
