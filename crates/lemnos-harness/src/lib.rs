//! Starts, resumes and stops Claude, Codex and Command Code with full access, and turns what each
//! prints into [`RunEvent`]s. See `docs/chat-contract.md`.

mod adapter;
mod command;
mod drive;
mod live;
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

pub use search_path::{
    LoginShell, SHELL_LIMIT, chooses_claude_account, login_shell, session_variable,
};
pub use terminal::terminal_command;
pub use types::*;

/// Receives a run's events, one at a time, on the run's own thread.
pub type EventSink = Box<dyn Fn(RunEvent) + Send + Sync>;

/// A turn a kept-open tool began by itself, as when something it left running ends.
pub struct OwnTurn {
    /// Whose tool it is.
    pub chat: String,
    /// What woke it, in plain words.
    pub why: String,
    /// Stops it, speaks to it and answers it, as any run's.
    pub handle: Box<dyn RunHandle>,
}

impl std::fmt::Debug for OwnTurn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnTurn")
            .field("chat", &self.chat)
            .field("why", &self.why)
            .finish_non_exhaustive()
    }
}

/// Starts runs. The chat library sees a harness only through this.
pub trait Runner: Send + Sync {
    /// Starts one run and returns at once. A run that cannot start says so in its
    /// [`RunEvent::Ended`].
    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle>;

    /// Ends what a run left behind when whoever started it went without stopping it: each of
    /// `processes` that still started when it says, and their children. The tool comes first.
    /// Returns once they are gone.
    fn end_left_over(&self, processes: &[ProcessId]);

    /// The chats whose tool is open.
    fn open(&self) -> Vec<String> {
        Vec::new()
    }

    /// The chats whose open tool has commands of its own still running, and how many.
    fn running(&self) -> Vec<(String, u32)> {
        Vec::new()
    }

    /// Closes a chat's tool, with every process it started. Nothing is done while a turn that
    /// was not asked to stop is under way, so that a late close cannot end a newer turn.
    /// Returns at once.
    fn close(&self, _chat: &str) {}

    /// Closes every open tool and returns when they are gone, for quitting.
    fn close_all(&self) {}

    /// Calls `changed` whenever [`Self::open`], [`Self::running`] or [`Self::open_processes`]
    /// answers differently. It is called on a runner's thread and may ask any of them.
    fn watch_open(&self, _changed: Box<dyn Fn() + Send + Sync>) {}

    /// Offers each turn a tool begins by itself. `offered` answers where its events go, or
    /// nothing when the chat is already at work: then it is not told of on its own.
    fn watch_turns(&self, _offered: Box<dyn Fn(OwnTurn) -> Option<EventSink> + Send + Sync>) {}

    /// The processes of each open tool, the tool first, to be kept and given to
    /// [`Self::end_left_over`] after a crash: an idle tool belongs to no run.
    fn open_processes(&self) -> Vec<Vec<ProcessId>> {
        Vec::new()
    }
}

/// A started run. Dropping it leaves the run going.
pub trait RunHandle: Send + Sync {
    /// Asks the run to end, with every process it started. Returns at once; `Ended` follows.
    fn stop(&self);
    /// Gives a message to the turn under way. True: the tool may take it in, and says so with
    /// [`RunEvent::Took`]; the run does not end before the turn that holds it has. False: not
    /// possible, keep it waiting.
    fn say(&self, _text: &str, _id: &str) -> bool {
        false
    }
    /// Answers what [`RunEvent::Asked`] asked. False: no longer open.
    fn answer(&self, _question_id: &str, _answers: Answers) -> bool {
        false
    }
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
    /// How long a tool is kept open with nothing to do.
    idle: Duration,
    /// How often what runs under an open tool is looked at with no turn at work.
    look: Duration,
    /// The same, once nothing has run for a while.
    rest: Duration,
}

impl Config {
    /// What the login shell says, asked the first time.
    fn shell(&self) -> &LoginShell {
        self.found
            .get_or_init(|| login_shell(None, &self.environment, &self.home, SHELL_LIMIT))
    }
}

/// The installed harnesses.
#[derive(Debug, Clone)]
pub struct Harnesses {
    config: Arc<Config>,
    shelf: Arc<live::Shelf>,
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
        let harnesses = Self::config(OnceLock::new(), environment, home);
        // A phone runs no tools.
        if !cfg!(target_os = "android") {
            harnesses.read_ahead();
        }
        harnesses
    }

    /// Asks the login shell behind the launch, so that the first run need not wait for it. A run
    /// that comes first waits for this one answer.
    fn read_ahead(&self) {
        let config = self.config.clone();
        // Without a thread the first run asks.
        let _ = thread::Builder::new().spawn(move || {
            config.shell();
        });
    }

    /// With the tools, the inherited variables and the home folder given.
    pub fn with(
        search_path: Vec<PathBuf>,
        environment: Vec<(OsString, OsString)>,
        home: PathBuf,
    ) -> Self {
        let found = LoginShell {
            search_path,
            environment: search_path::outside_a_session(&environment),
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
                idle: live::IDLE,
                look: drive::LOOK * 4,
                rest: Duration::from_secs(30),
            }),
            shelf: Arc::default(),
        }
    }

    /// How long a tool is kept open with nothing to do. Set before the first run.
    #[must_use]
    pub fn idle(mut self, idle: Duration) -> Self {
        if let Some(config) = Arc::get_mut(&mut self.config) {
            config.idle = idle;
        }
        self
    }

    /// How often an open tool with no turn at work is looked at, while something runs under it
    /// and once nothing does. Set before the first run.
    #[doc(hidden)]
    #[must_use]
    pub fn looks(mut self, look: Duration, rest: Duration) -> Self {
        if let Some(config) = Arc::get_mut(&mut self.config) {
            config.look = look;
            config.rest = rest;
        }
        self
    }

    /// How many times the open tools' threads have woken, for tests of what a quiet one costs.
    #[doc(hidden)]
    #[must_use]
    pub fn wake_ups(&self) -> u64 {
        self.shelf.wake_ups()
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

    fn open(&self) -> Vec<String> {
        self.shelf.open()
    }

    fn running(&self) -> Vec<(String, u32)> {
        self.shelf.running()
    }

    fn close(&self, chat: &str) {
        self.shelf.close(chat);
    }

    fn close_all(&self) {
        self.shelf.close_all();
    }

    fn watch_open(&self, changed: Box<dyn Fn() + Send + Sync>) {
        self.shelf.watch(changed);
    }

    fn watch_turns(&self, offered: Box<dyn Fn(OwnTurn) -> Option<EventSink> + Send + Sync>) {
        self.shelf.watch_turns(offered);
    }

    fn open_processes(&self) -> Vec<Vec<ProcessId>> {
        self.shelf.processes()
    }

    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle> {
        if !request.chat.is_empty() && request.profile.harness != Harness::Address {
            return self.shelf.start(&self.config, request, events);
        }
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A shell that says what it was given, then what the user's own files set, and a `claude`.
    fn harnesses(dir: &std::path::Path) -> Harnesses {
        for (name, body) in [
            (
                "shell",
                "echo __lemnos_environment__\n/usr/bin/env -0\n\
                 printf 'CLAUDE_CONFIG_DIR=/mine\\0CLAUDE_CODE_USE_BEDROCK=1\\0'\n\
                 echo __lemnos_environment__",
            ),
            ("claude", "exit 0"),
        ] {
            let file = dir.join(name);
            std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let environment = [
            ("SHELL", dir.join("shell").into_os_string()),
            ("PATH", dir.as_os_str().to_owned()),
            ("CLAUDECODE", "1".into()),
            ("CLAUDE_CODE_SESSION_ID", "outer".into()),
            ("AI_AGENT", "outer".into()),
        ];
        let environment = environment.map(|(n, v)| (n.into(), v)).to_vec();
        Harnesses::config(OnceLock::new(), environment, dir.to_owned())
    }

    fn given(harnesses: &Harnesses, profile: ProfileAccess) -> Vec<String> {
        let request = RunRequest {
            profile,
            folder: harnesses.config.home.to_string_lossy().into_owned(),
            prompt: "Hello".into(),
            ..RunRequest::default()
        };
        let call = command::call(&harnesses.config, &request).unwrap();
        call.env
            .iter()
            .map(|(n, v)| format!("{}={}", n.to_string_lossy(), v.to_string_lossy()))
            .filter(|v| v.starts_with("CLAUDE") || v.starts_with("AI_AGENT"))
            .collect()
    }

    #[test]
    fn the_users_own_claude_variables_go_to_the_macs_sign_in_alone() {
        let dir = tempfile::tempdir().unwrap();
        let harnesses = harnesses(dir.path());
        harnesses.read_ahead();
        let waited = std::time::Instant::now();
        while harnesses.config.found.get().is_none() {
            assert!(waited.elapsed() < Duration::from_secs(5), "never read");
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            given(&harnesses, ProfileAccess::default()),
            ["CLAUDE_CONFIG_DIR=/mine", "CLAUDE_CODE_USE_BEDROCK=1"]
        );
        std::fs::write(dir.path().join("token"), "not-a-real-token").unwrap();
        let token = ProfileAccess {
            token_file: Some("~/token".into()),
            ..ProfileAccess::default()
        };
        assert_eq!(
            given(&harnesses, token),
            ["CLAUDE_CODE_OAUTH_TOKEN=not-a-real-token"]
        );
    }
}
