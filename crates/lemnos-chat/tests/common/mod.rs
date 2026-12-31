//! A scripted runner, a clock that is set by hand, and invented profiles.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lemnos_chat::{
    Answers, Change, ChatLibrary, ChatState, Clock, Config, Ending, EventSink, Harness, OwnTurn,
    ProcessId, Profile, ProfileAccess, Profiles, RunEvent, RunHandle, RunRequest, Runner, Send,
    StepKind, StepReport, StepState, Usage,
};

/// 2026-03-10 12:00 UTC.
pub const NOW: i64 = 1_773_144_000_000;
pub const DAY: i64 = 86_400_000;

pub struct FakeRun {
    pub request: RunRequest,
    sink: Mutex<EventSink>,
    pub stopped: AtomicBool,
    /// Whether stopping reports the end at once.
    end_on_stop: bool,
    /// Whether it leaves processes running.
    leaves: bool,
    /// Whether it takes messages in mid-work, and what it was given.
    hears: bool,
    pub said: Mutex<Vec<(String, String)>>,
    pub answered: Mutex<Vec<(String, Answers)>>,
}

impl FakeRun {
    pub fn emit(&self, event: RunEvent) {
        (self.sink.lock().unwrap())(event);
    }

    pub fn text(&self, text: &str) {
        self.emit(RunEvent::Text { text: text.into() });
    }

    pub fn end(&self, outcome: Ending) {
        self.emit(RunEvent::Ended {
            outcome,
            reason: None,
        });
    }

    pub fn done(&self) {
        self.end(Ending::Done);
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

struct Handle(Arc<FakeRun>);

impl RunHandle for Handle {
    fn stop(&self) {
        if !self.0.stopped.swap(true, Ordering::SeqCst) && self.0.end_on_stop {
            self.0.end(Ending::Stopped);
        }
    }

    fn left(&self) -> bool {
        self.0.leaves
    }

    fn say(&self, text: &str, id: &str) -> bool {
        if self.0.hears {
            self.0.said.lock().unwrap().push((id.into(), text.into()));
        }
        self.0.hears
    }

    fn answer(&self, question_id: &str, answers: Answers) -> bool {
        self.0
            .answered
            .lock()
            .unwrap()
            .push((question_id.into(), answers));
        true
    }
}

type Offered = Box<dyn Fn(OwnTurn) -> Option<EventSink> + std::marker::Send + Sync>;

#[derive(Default)]
pub struct FakeRunner {
    pub runs: Mutex<Vec<Arc<FakeRun>>>,
    pub hold_stop: AtomicBool,
    pub leaves: AtomicBool,
    /// Whether its runs take messages in mid-work.
    pub hears: AtomicBool,
    /// The chats whose tool is open, those closed, and what each open tool runs.
    pub opened: Mutex<Vec<String>>,
    pub closed: Mutex<Vec<String>>,
    /// How many commands those open left running.
    pub running: Mutex<Vec<(String, u32)>>,
    pub tools: Mutex<Vec<Vec<ProcessId>>>,
    watcher: Mutex<Option<Arc<dyn Fn() + std::marker::Send + Sync>>>,
    own: Mutex<Option<Offered>>,
    /// Holds the next reading of the tools' processes until something is sent.
    pub hold_read: Mutex<Option<Receiver<()>>>,
    /// Whether closing them all takes long.
    pub slow_close: AtomicBool,
    /// What it was asked to end, and how many runs it had started by then.
    pub ended: Mutex<Vec<(Vec<ProcessId>, usize)>>,
}

impl FakeRunner {
    pub fn count(&self) -> usize {
        self.runs.lock().unwrap().len()
    }

    pub fn run(&self, index: usize) -> Arc<FakeRun> {
        Arc::clone(&self.runs.lock().unwrap()[index])
    }

    pub fn last(&self) -> Arc<FakeRun> {
        Arc::clone(self.runs.lock().unwrap().last().unwrap())
    }

    /// A chat's tool begins a turn by itself; nothing when it is not taken as a run.
    pub fn wake(&self, chat: &str, why: &str) -> Option<Arc<FakeRun>> {
        let run = Arc::new(FakeRun {
            request: RunRequest {
                chat: chat.into(),
                ..RunRequest::default()
            },
            sink: Mutex::new(Box::new(|_| {})),
            stopped: AtomicBool::new(false),
            end_on_stop: true,
            leaves: false,
            hears: self.hears.load(Ordering::SeqCst),
            said: Mutex::default(),
            answered: Mutex::default(),
        });
        let sink = self.own.lock().unwrap().as_ref().unwrap()(OwnTurn {
            chat: chat.into(),
            why: why.into(),
            handle: Box::new(Handle(Arc::clone(&run))),
        })?;
        *run.sink.lock().unwrap() = sink;
        Some(run)
    }

    /// Says which chats now have an open tool.
    pub fn keeps(&self, chats: &[&str]) {
        *self.opened.lock().unwrap() = chats.iter().map(|c| (*c).to_owned()).collect();
        // Not held while it is called: two may call at once.
        let watcher = self.watcher.lock().unwrap().clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }
}

impl Runner for FakeRunner {
    fn open(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }

    fn running(&self) -> Vec<(String, u32)> {
        self.running.lock().unwrap().clone()
    }

    fn close(&self, chat: &str) {
        self.closed.lock().unwrap().push(chat.into());
        self.opened.lock().unwrap().retain(|c| c != chat);
        self.running.lock().unwrap().retain(|(c, _)| c != chat);
    }

    fn close_all(&self) {
        if self.slow_close.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(500));
        }
        let open = std::mem::take(&mut *self.opened.lock().unwrap());
        self.closed.lock().unwrap().extend(open);
    }

    fn watch_open(&self, changed: Box<dyn Fn() + std::marker::Send + Sync>) {
        *self.watcher.lock().unwrap() = Some(Arc::from(changed));
    }

    fn watch_turns(&self, offered: Offered) {
        *self.own.lock().unwrap() = Some(offered);
    }

    fn open_processes(&self) -> Vec<Vec<ProcessId>> {
        let tools = self.tools.lock().unwrap().clone();
        let held = self.hold_read.lock().unwrap().take();
        if let Some(held) = held {
            let _ = held.recv_timeout(Duration::from_secs(5));
        }
        tools
    }

    fn end_left_over(&self, processes: &[ProcessId]) {
        let started = self.count();
        self.ended
            .lock()
            .unwrap()
            .push((processes.to_vec(), started));
    }

    fn start(&self, request: RunRequest, sink: EventSink) -> Box<dyn RunHandle> {
        let run = Arc::new(FakeRun {
            request,
            sink: Mutex::new(sink),
            stopped: AtomicBool::new(false),
            end_on_stop: !self.hold_stop.load(Ordering::SeqCst),
            leaves: self.leaves.load(Ordering::SeqCst),
            hears: self.hears.load(Ordering::SeqCst),
            said: Mutex::default(),
            answered: Mutex::default(),
        });
        self.runs.lock().unwrap().push(Arc::clone(&run));
        Box::new(Handle(run))
    }
}

pub struct FakeClock {
    pub now: AtomicI64,
    pub offset: AtomicI64,
}

impl Clock for FakeClock {
    fn now(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> Option<i64> {
        Some(self.offset.load(Ordering::SeqCst))
    }
}

/// Profiles whose account folder a test can change.
#[derive(Default)]
pub struct FakeProfiles {
    pub home: Arc<Mutex<Option<String>>>,
}

impl Profiles for FakeProfiles {
    fn profile(&self, id: &str) -> Option<Profile> {
        let (name, harness) = match id {
            "amber" => ("Amber", Harness::Claude),
            "aspen" => ("Aspen", Harness::Claude),
            "birch" => ("Birch", Harness::Codex),
            "cedar" => ("Cedar", Harness::CommandCode),
            _ => return None,
        };
        Some(Profile {
            id: id.into(),
            name: name.into(),
            model: None,
            access: ProfileAccess {
                harness,
                home: self.home.lock().unwrap().clone(),
                token_file: None,
                url: None,
                key: None,
            },
        })
    }

    fn default_profile(&self) -> Option<String> {
        Some("amber".into())
    }
}

pub struct World {
    pub dir: tempfile::TempDir,
    pub runner: Arc<FakeRunner>,
    pub clock: Arc<FakeClock>,
    pub home: Arc<Mutex<Option<String>>>,
    pub changes: Arc<Mutex<Vec<Change>>>,
    pub library: Option<Arc<ChatLibrary>>,
}

impl World {
    pub fn new() -> Self {
        let mut world = Self {
            dir: tempfile::tempdir().unwrap(),
            runner: Arc::default(),
            clock: Arc::new(FakeClock {
                now: AtomicI64::new(NOW),
                offset: AtomicI64::new(0),
            }),
            home: Arc::default(),
            changes: Arc::default(),
            library: None,
        };
        world.open();
        world
    }

    pub fn config(dir: &Path) -> Config {
        Config::new(dir.join("data"), dir.join("Lemnos"))
    }

    /// Opens, after closing what was open: the engine quitting and starting again.
    pub fn open(&mut self) {
        self.library = None;
        self.runner = Arc::default();
        let changes = Arc::clone(&self.changes);
        let library = ChatLibrary::open(
            Self::config(self.dir.path()),
            self.runner.clone(),
            Arc::new(FakeProfiles {
                home: self.home.clone(),
            }),
            self.clock.clone(),
            move |change| changes.lock().unwrap().push(change),
        )
        .unwrap();
        self.library = Some(Arc::new(library));
    }

    pub fn lib(&self) -> &ChatLibrary {
        self.library.as_ref().unwrap()
    }

    pub fn advance(&self, ms: i64) {
        self.clock.now.fetch_add(ms, Ordering::SeqCst);
    }

    /// A new chat.
    pub fn start(&self, text: &str) -> String {
        self.lib().send(message(None, text)).unwrap()
    }

    pub fn say(&self, chat: &str, text: &str) {
        self.lib().send(message(Some(chat), text)).unwrap();
    }

    pub fn state(&self, chat: &str) -> ChatState {
        self.lib().chat(chat, None).unwrap().chat.state
    }
}

pub fn message(chat: Option<&str>, text: &str) -> Send {
    Send {
        chat: chat.map(Into::into),
        text: text.into(),
        ..Send::default()
    }
}

pub fn step(key: &str, kind: StepKind, state: StepState, label: &str) -> StepReport {
    StepReport {
        key: key.into(),
        parent: None,
        kind,
        label: label.into(),
        state,
        command: None,
        output: None,
        exit_code: None,
        files: None,
        links: None,
        thinking: None,
        reason: None,
    }
}

pub fn usage(usd: Option<f64>, estimated: bool) -> RunEvent {
    RunEvent::Usage {
        usage: Usage {
            input: 10,
            cache_read: 0,
            cache_write: 0,
            output: 5,
            usd,
            estimated,
        },
    }
}

pub fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let began = Instant::now();
    while !ready() {
        assert!(began.elapsed() < Duration::from_secs(5), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
