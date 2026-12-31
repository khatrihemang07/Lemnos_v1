//! Starts, resumes and stops Claude, Codex and Command Code with full access, and turns what each
//! prints into [`RunEvent`]s. See `docs/chat-contract.md`.

mod adapter;
mod command;
mod drive;
mod prices;
mod search_path;
mod terminal;
mod tree;
mod types;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub use search_path::{LoginShell, login_shell};
pub use terminal::terminal_command;
pub use types::*;

/// Receives a run's events, one at a time, on the run's own thread.
pub type EventSink = Box<dyn Fn(RunEvent) + Send + Sync>;

/// Starts runs. The chat library sees a harness only through this.
pub trait Runner: Send + Sync {
    /// Starts one run and returns at once. A run that cannot start says so in its
    /// [`RunEvent::Ended`].
    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle>;

    /// Ends what a run left behind when whoever started it went without stopping it: each of
    /// `processes` that still started when it says, and their children. The tool comes first.
    /// Returns once they are gone.
    fn end_left_over(&self, processes: &[ProcessId]);
}

/// A started run. Dropping it leaves the run going.
pub trait RunHandle: Send + Sync {
    /// Asks the run to end, with every process it started. Returns at once; `Ended` follows.
    fn stop(&self);
    /// Blocks until `Ended` has been delivered and the processes are gone. Does nothing when
    /// called from the event callback.
    fn wait(&self) {}
    /// Whether the run ended by itself and left processes running, which [`Self::stop`] then
    /// ends.
    fn left(&self) -> bool {
        false
    }
}

#[derive(Debug)]
struct Config {
    /// Asked of the login shell at the first run, unless it was given.
    found: OnceLock<LoginShell>,
    environment: Vec<(OsString, OsString)>,
    home: PathBuf,
    /// How long a tool has to leave after being asked.
    grace: Duration,
}

/// The installed harnesses.
#[derive(Debug, Clone)]
pub struct Harnesses {
    config: Arc<Config>,
}

impl Default for Harnesses {
    fn default() -> Self {
        Self::new()
    }
}

impl Harnesses {
    /// As this process finds them. The login shell is asked for its variables at the first run.
    pub fn new() -> Self {
        let environment: Vec<_> = std::env::vars_os().collect();
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Self::config(OnceLock::new(), environment, home)
    }

    /// With the tools, the inherited variables and the home folder given.
    pub fn with(
        search_path: Vec<PathBuf>,
        environment: Vec<(OsString, OsString)>,
        home: PathBuf,
    ) -> Self {
        let found = LoginShell {
            search_path,
            environment: environment.clone(),
        };
        Self::config(OnceLock::from(found), environment, home)
    }

    fn config(
        found: OnceLock<LoginShell>,
        environment: Vec<(OsString, OsString)>,
        home: PathBuf,
    ) -> Self {
        Self {
            config: Arc::new(Config {
                found,
                environment,
                home,
                grace: Duration::from_secs(3),
            }),
        }
    }

    /// How long a stopped tool has before it is forced. Set before the first run.
    #[must_use]
    pub fn grace(mut self, grace: Duration) -> Self {
        if let Some(config) = Arc::get_mut(&mut self.config) {
            config.grace = grace;
        }
        self
    }
}

impl Runner for Harnesses {
    fn end_left_over(&self, processes: &[ProcessId]) {
        tree::Tree::left_over(processes).end(None, self.config.grace);
    }

    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle> {
        let stop = Arc::new(AtomicBool::new(false));
        let config = self.config.clone();
        let asked = stop.clone();
        let events = Arc::new(events);
        let theirs = events.clone();
        let left = Left::default();
        let keep = left.clone();
        let grace = self.config.grace;
        let thread = thread::Builder::new()
            .spawn(move || drive::run(&config, &request, &asked, &keep, &**theirs));
        if thread.is_err() {
            events(RunEvent::Ended {
                outcome: Ending::Failed,
                reason: Some("The run could not be started.".into()),
            });
        }
        Box::new(Handle {
            stop,
            thread: Mutex::new(thread.ok()),
            left,
            ending: Mutex::new(Vec::new()),
            grace,
        })
    }
}

/// The processes a finished run left running.
type Left = Arc<Mutex<Option<tree::Tree>>>;

struct Handle {
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    left: Left,
    /// Ending what was left.
    ending: Mutex<Vec<JoinHandle<()>>>,
    grace: Duration,
}

impl RunHandle for Handle {
    fn stop(&self) {
        // Under this lock the run cannot leave processes behind after being asked to stop.
        let mut left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        self.stop.store(true, Ordering::SeqCst);
        if let Some(mut tree) = left.take() {
            let grace = self.grace;
            if let Ok(thread) = thread::Builder::new().spawn(move || tree.end(None, grace)) {
                let mut ending = self.ending.lock().unwrap_or_else(PoisonError::into_inner);
                ending.push(thread);
            }
        }
    }

    fn wait(&self) {
        let mut slot = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if slot
            .as_ref()
            .is_some_and(|t| t.thread().id() != thread::current().id())
            && let Some(thread) = slot.take()
        {
            let _ = thread.join();
        }
        let mut ending = self.ending.lock().unwrap_or_else(PoisonError::into_inner);
        for thread in ending.drain(..) {
            let _ = thread.join();
        }
    }

    fn left(&self) -> bool {
        let left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        left.is_some()
    }
}
