//! Tools kept open between turns: one thread per tool process, which takes turns, messages and
//! answers for the chats it serves. Claude and Command Code serve one chat each; one Codex
//! server serves every chat of its account.
//!
//! Locks are taken registry first, then a tool's state. Neither is held while a sink or the
//! watcher is called: both call back into the runner.

mod acp;
mod claude;
mod codex;
mod protocol;
mod tool;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use crate::tree::Tree;
use crate::{
    Answers, Config, Ending, EventSink, Harness, ProcessId, ProfileAccess, RunEvent, RunHandle,
    RunRequest,
};

/// How long a tool is kept with nothing to do.
pub(crate) const IDLE: Duration = Duration::from_mins(10);
/// How many chats have a tool open at once.
const MOST: usize = 3;

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waited on until set.
#[derive(Default)]
struct Latch {
    set: Mutex<bool>,
    told: Condvar,
}

impl Latch {
    fn set(&self) {
        *lock(&self.set) = true;
        self.told.notify_all();
    }

    fn is_set(&self) -> bool {
        *lock(&self.set)
    }

    fn wait(&self) {
        let mut set = lock(&self.set);
        while !*set {
            set = self.told.wait(set).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[derive(Default)]
struct Inbox {
    /// Whether the tool takes in messages now.
    accepting: bool,
    /// Messages said, with their ids.
    says: VecDeque<(String, String)>,
    /// Questions waiting for the user.
    asked: Vec<String>,
    answers: VecDeque<(String, Answers)>,
}

/// What a turn's handle and its thread share.
struct Turn {
    stop: AtomicBool,
    inbox: Mutex<Inbox>,
    done: Latch,
    /// What a one-shot fallback left running.
    left: Mutex<Option<Tree>>,
    /// The thread that reports the turn, which must not wait for it.
    thread: Mutex<Option<ThreadId>>,
}

impl Turn {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            stop: AtomicBool::new(false),
            inbox: Mutex::default(),
            done: Latch::default(),
            left: Mutex::default(),
            thread: Mutex::default(),
        })
    }
}

struct Job {
    chat: String,
    request: RunRequest,
    sink: Arc<EventSink>,
    turn: Arc<Turn>,
}

enum Command {
    Turn(Box<Job>),
    Close(String),
}

/// What the runner knows of a chat's place in a tool.
struct Seat {
    chat: String,
    profile: ProfileAccess,
    folder: String,
    model: Option<String>,
    session: Option<String>,
    in_turn: bool,
    /// The latest turn.
    turn: Arc<Turn>,
    /// Something it started still runs.
    busy: bool,
    idle_since: Instant,
}

#[derive(Default)]
struct State {
    commands: VecDeque<Command>,
    seats: Vec<Seat>,
    processes: Vec<ProcessId>,
    /// Takes no new chat: its server stopped answering one.
    retired: bool,
}

struct Tool {
    profile: ProfileAccess,
    state: Mutex<State>,
    gone: Latch,
}

#[derive(Default)]
struct Registry {
    tools: Vec<Arc<Tool>>,
    threads: Vec<JoinHandle<()>>,
    closed: bool,
}

type Watcher = Arc<dyn Fn() + Send + Sync>;

/// Every kept-open tool.
#[derive(Default)]
pub(crate) struct Shelf {
    registry: Mutex<Registry>,
    watcher: Mutex<Option<Watcher>>,
}

impl std::fmt::Debug for Shelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shelf")
    }
}

impl Shelf {
    fn changed(&self) {
        let watcher = lock(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }

    pub(crate) fn watch(&self, watcher: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.watcher) = Some(watcher.into());
    }

    pub(crate) fn open(&self) -> Vec<String> {
        let registry = lock(&self.registry);
        let tools = registry.tools.iter();
        tools
            .flat_map(|t| {
                let state = lock(&t.state);
                state
                    .seats
                    .iter()
                    .map(|s| s.chat.clone())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub(crate) fn processes(&self) -> Vec<Vec<ProcessId>> {
        let registry = lock(&self.registry);
        let tools = registry.tools.iter();
        tools
            .map(|t| lock(&t.state).processes.clone())
            .filter(|p| !p.is_empty())
            .collect()
    }

    /// Gives up the chat's seat in whatever tool has it.
    fn remove(registry: &Registry, chat: &str) -> Option<Arc<Tool>> {
        for tool in &registry.tools {
            let mut state = lock(&tool.state);
            if let Some(at) = state.seats.iter().position(|s| s.chat == chat) {
                state.seats.remove(at);
                state.commands.push_back(Command::Close(chat.into()));
                return Some(Arc::clone(tool));
            }
        }
        None
    }

    /// Closes the chat's tool, unless a turn of it that nobody has stopped is under way: a
    /// close that comes late must not end a turn begun after it was meant.
    pub(crate) fn close(&self, chat: &str) {
        let registry = lock(&self.registry);
        let working = registry.tools.iter().any(|tool| {
            lock(&tool.state)
                .seats
                .iter()
                .any(|s| s.chat == chat && s.in_turn && !s.turn.stop.load(Ordering::SeqCst))
        });
        if working {
            return;
        }
        Self::remove(&registry, chat);
    }

    /// Closes every tool and waits for them; no more are opened.
    pub(crate) fn close_all(&self) {
        let threads = {
            let mut registry = lock(&self.registry);
            registry.closed = true;
            let chats: Vec<_> = registry
                .tools
                .iter()
                .flat_map(|t| {
                    let state = lock(&t.state);
                    state
                        .seats
                        .iter()
                        .map(|s| s.chat.clone())
                        .collect::<Vec<_>>()
                })
                .collect();
            for chat in chats {
                Self::remove(&registry, &chat);
            }
            std::mem::take(&mut registry.threads)
        };
        for thread in threads {
            if thread.thread().id() != thread::current().id() {
                let _ = thread.join();
            }
        }
    }

    /// Room for one more: the longest idle goes first.
    fn make_room(registry: &Registry) {
        loop {
            let mut count = 0;
            let mut oldest: Option<(Instant, String)> = None;
            for tool in &registry.tools {
                for seat in &lock(&tool.state).seats {
                    count += 1;
                    if !seat.in_turn
                        && !seat.busy
                        && oldest.as_ref().is_none_or(|(at, _)| seat.idle_since < *at)
                    {
                        oldest = Some((seat.idle_since, seat.chat.clone()));
                    }
                }
            }
            match oldest {
                Some((_, chat)) if count >= MOST => Self::remove(registry, &chat),
                _ => return,
            };
        }
    }

    pub(crate) fn start(
        self: &Arc<Self>,
        config: &Arc<Config>,
        request: RunRequest,
        sink: EventSink,
    ) -> Box<dyn RunHandle> {
        let turn = Turn::new();
        // A message said before the tool is ready is held until it is.
        lock(&turn.inbox).accepting = request.profile.harness != Harness::CommandCode;
        let chat = request.chat.clone();
        let sink = Arc::new(sink);
        let job = Job {
            chat: chat.clone(),
            request,
            sink: Arc::clone(&sink),
            turn: Arc::clone(&turn),
        };
        let placed = self.place(config, job);
        if !placed {
            sink(RunEvent::Ended {
                outcome: Ending::Failed,
                reason: Some("The run could not be started.".into()),
            });
            turn.done.set();
        }
        Box::new(Handle {
            shelf: Arc::clone(self),
            turn,
            chat,
            grace: config.grace,
            closing: Mutex::default(),
            ending: Mutex::default(),
        })
    }

    /// Hands the turn to the chat's open tool, or to a new one.
    fn place(self: &Arc<Self>, config: &Arc<Config>, job: Job) -> bool {
        let mut registry = lock(&self.registry);
        if registry.closed {
            return false;
        }
        let request = &job.request;
        let mut same = None;
        for tool in &registry.tools {
            let mut state = lock(&tool.state);
            let retired = state.retired;
            if let Some(seat) = state.seats.iter_mut().find(|s| s.chat == job.chat) {
                let fits = !retired
                    && !seat.in_turn
                    && seat.profile == request.profile
                    && seat.folder == request.folder
                    && seat.model == request.model
                    && seat.session == request.session;
                if fits {
                    seat.in_turn = true;
                    seat.turn = Arc::clone(&job.turn);
                    same = Some(Arc::clone(tool));
                }
            }
        }
        if let Some(tool) = same {
            lock(&tool.state)
                .commands
                .push_back(Command::Turn(Box::new(job)));
            return true;
        }
        Self::remove(&registry, &job.chat);
        Self::make_room(&registry);
        let seat = Seat {
            chat: job.chat.clone(),
            profile: request.profile.clone(),
            folder: request.folder.clone(),
            model: request.model.clone(),
            session: request.session.clone(),
            in_turn: true,
            turn: Arc::clone(&job.turn),
            busy: false,
            idle_since: Instant::now(),
        };
        let shared = (request.profile.harness == Harness::Codex)
            .then(|| {
                registry
                    .tools
                    .iter()
                    .find(|t| t.profile == request.profile && !lock(&t.state).retired)
            })
            .flatten();
        if let Some(tool) = shared {
            let mut state = lock(&tool.state);
            state.seats.push(seat);
            state.commands.push_back(Command::Turn(Box::new(job)));
            return true;
        }
        let tool = Arc::new(Tool {
            profile: request.profile.clone(),
            state: Mutex::new(State {
                seats: vec![seat],
                ..State::default()
            }),
            gone: Latch::default(),
        });
        let (owner, settings, theirs) = (Arc::clone(self), Arc::clone(config), Arc::clone(&tool));
        let spawned =
            thread::Builder::new().spawn(move || tool::run(&owner, &settings, &theirs, job));
        let Ok(thread) = spawned else {
            return false;
        };
        registry.threads.retain(|t| !t.is_finished());
        registry.threads.push(thread);
        registry.tools.push(tool);
        true
    }
}

struct Handle {
    shelf: Arc<Shelf>,
    turn: Arc<Turn>,
    chat: String,
    grace: Duration,
    /// The tool closed by a stop after the turn.
    closing: Mutex<Option<Arc<Tool>>>,
    ending: Mutex<Vec<JoinHandle<()>>>,
}

impl RunHandle for Handle {
    fn stop(&self) {
        if !self.turn.done.is_set() {
            self.turn.stop.store(true, Ordering::SeqCst);
        }
        // What a one-shot fallback left; under its lock it cannot leave more after this.
        let mut left = lock(&self.turn.left);
        self.turn.stop.store(true, Ordering::SeqCst);
        if let Some(mut tree) = left.take() {
            let grace = self.grace;
            if let Ok(thread) = thread::Builder::new().spawn(move || tree.end(None, grace)) {
                lock(&self.ending).push(thread);
            }
        }
        drop(left);
        if self.turn.done.is_set() {
            // What the turn left running goes with its tool, unless the chat is at work again.
            let registry = lock(&self.shelf.registry);
            let idle = registry.tools.iter().any(|t| {
                lock(&t.state)
                    .seats
                    .iter()
                    .any(|s| s.chat == self.chat && !s.in_turn && s.busy)
            });
            if idle {
                *lock(&self.closing) = Shelf::remove(&registry, &self.chat);
            }
        }
    }

    fn say(&self, text: &str, id: &str) -> bool {
        let mut inbox = lock(&self.turn.inbox);
        let takes = inbox.accepting && !self.turn.stop.load(Ordering::SeqCst);
        if takes {
            inbox.says.push_back((text.into(), id.into()));
        }
        takes
    }

    fn answer(&self, question_id: &str, answers: Answers) -> bool {
        let mut inbox = lock(&self.turn.inbox);
        let Some(at) = inbox.asked.iter().position(|q| q == question_id) else {
            return false;
        };
        inbox.asked.remove(at);
        inbox.answers.push_back((question_id.into(), answers));
        true
    }

    fn wait(&self) {
        if *lock(&self.turn.thread) == Some(thread::current().id()) {
            return;
        }
        self.turn.done.wait();
        for thread in lock(&self.ending).drain(..) {
            let _ = thread.join();
        }
        let closing = lock(&self.closing).clone();
        if let Some(tool) = closing
            && lock(&tool.state).seats.is_empty()
        {
            tool.gone.wait();
        }
    }

    fn left(&self) -> bool {
        if lock(&self.turn.left).is_some() {
            return true;
        }
        let registry = lock(&self.shelf.registry);
        registry.tools.iter().any(|t| {
            lock(&t.state)
                .seats
                .iter()
                .any(|s| s.chat == self.chat && s.busy)
        })
    }
}
