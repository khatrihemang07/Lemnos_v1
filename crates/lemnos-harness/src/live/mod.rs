//! Tools kept open between turns: one tool process and one thread for each chat, which takes
//! its turns, messages and answers.
//!
//! Locks are taken registry first, then a tool's state. Neither is held while a sink or the
//! watcher is called: both call back into the runner.

mod acp;
mod claude;
mod codex;
mod protocol;
mod tool;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use crate::drive::Said;
use crate::tree::Tree;
use crate::{
    Answers, Config, Ending, EventSink, Harness, OwnTurn, ProcessId, ProfileAccess, RunEvent,
    RunHandle, RunRequest,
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
    Close,
}

/// What the runner knows of a chat's place in a tool.
struct Seat {
    profile: ProfileAccess,
    folder: String,
    model: Option<String>,
    session: Option<String>,
    in_turn: bool,
    /// The turn at work is one the tool began by itself.
    unasked: bool,
    /// The latest turn.
    turn: Arc<Turn>,
    /// Something it started still runs.
    busy: bool,
    /// How many commands it started still run.
    commands: u32,
    idle_since: Instant,
}

impl Seat {
    /// How much is left of the time a tool is kept with nothing to do. None while it has
    /// something to do, or a turn has been given to it that its thread has yet to take up.
    fn idle_left(&self, limit: Duration) -> Option<Duration> {
        let idle = !self.in_turn && !self.busy;
        idle.then(|| limit.saturating_sub(self.idle_since.elapsed()))
    }
}

#[derive(Default)]
struct State {
    commands: VecDeque<Command>,
    /// Empty once the tool is being closed.
    seat: Option<Seat>,
    processes: Vec<ProcessId>,
    /// Takes no more turns.
    retired: bool,
    /// Wakes the tool's thread, once there is a tool to hear from.
    ring: Option<Sender<Said>>,
}

impl State {
    /// The one way to give the tool's thread a command: it may be asleep.
    fn push(&mut self, command: Command) {
        self.commands.push_back(command);
        if let Some(ring) = &self.ring {
            let _ = ring.send(Said::Ring);
        }
    }
}

struct Tool {
    chat: String,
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
type Offered = Arc<dyn Fn(OwnTurn) -> Option<EventSink> + Send + Sync>;

/// Every kept-open tool.
#[derive(Default)]
pub(crate) struct Shelf {
    registry: Mutex<Registry>,
    watcher: Mutex<Option<Watcher>>,
    offered: Mutex<Option<Offered>>,
    /// Waits of the tools' threads that have ended.
    woken: AtomicU64,
}

impl std::fmt::Debug for Shelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shelf")
    }
}

impl Shelf {
    pub(crate) fn wake_ups(&self) -> u64 {
        self.woken.load(Ordering::Relaxed)
    }

    fn changed(&self) {
        let watcher = lock(&self.watcher).clone();
        if let Some(watcher) = watcher {
            watcher();
        }
    }

    pub(crate) fn watch(&self, watcher: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.watcher) = Some(watcher.into());
    }

    pub(crate) fn watch_turns(
        &self,
        offered: Box<dyn Fn(OwnTurn) -> Option<EventSink> + Send + Sync>,
    ) {
        *lock(&self.offered) = Some(offered.into());
    }

    pub(crate) fn open(&self) -> Vec<String> {
        let registry = lock(&self.registry);
        let tools = registry.tools.iter();
        tools
            .filter(|t| lock(&t.state).seat.is_some())
            .map(|t| t.chat.clone())
            .collect()
    }

    pub(crate) fn running(&self) -> Vec<(String, u32)> {
        let registry = lock(&self.registry);
        let tools = registry.tools.iter();
        tools
            .filter_map(|t| {
                let commands = lock(&t.state).seat.as_ref()?.commands;
                (commands > 0).then(|| (t.chat.clone(), commands))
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

    /// Gives up the chat's tool.
    fn remove(registry: &Registry, chat: &str) -> Option<Arc<Tool>> {
        for tool in registry.tools.iter().filter(|t| t.chat == chat) {
            let mut state = lock(&tool.state);
            if state.seat.take().is_some() {
                state.push(Command::Close);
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
            tool.chat == chat
                && lock(&tool.state)
                    .seat
                    .as_ref()
                    .is_some_and(|s| s.in_turn && !s.turn.stop.load(Ordering::SeqCst))
        });
        if !working {
            Self::remove(&registry, chat);
        }
    }

    /// Closes every tool and waits for them; no more are opened.
    pub(crate) fn close_all(&self) {
        let threads = {
            let mut registry = lock(&self.registry);
            registry.closed = true;
            let chats: Vec<_> = registry.tools.iter().map(|t| t.chat.clone()).collect();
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

    /// The tools with nothing to do, the longest idle first.
    fn idle(registry: &Registry, of: Option<Harness>) -> Vec<String> {
        let mut idle: Vec<_> = registry
            .tools
            .iter()
            .filter(|t| of.is_none_or(|harness| t.profile.harness == harness))
            .filter_map(|t| {
                let state = lock(&t.state);
                let seat = state.seat.as_ref().filter(|s| !s.in_turn && !s.busy)?;
                Some((seat.idle_since, t.chat.clone()))
            })
            .collect();
        idle.sort();
        idle.into_iter().map(|(_, chat)| chat).collect()
    }

    /// Room for one more: the longest idle goes first.
    fn make_room(registry: &Registry) {
        let open = registry
            .tools
            .iter()
            .filter(|t| lock(&t.state).seat.is_some())
            .count();
        let over = (open + 1).saturating_sub(MOST);
        for chat in Self::idle(registry, None).iter().take(over) {
            Self::remove(registry, chat);
        }
    }

    /// A Codex server holds much memory, so one idle one is kept: the latest.
    fn spare_codex(&self) {
        let registry = lock(&self.registry);
        let idle = Self::idle(&registry, Some(Harness::Codex));
        for chat in idle.iter().take(idle.len().saturating_sub(1)) {
            Self::remove(&registry, chat);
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
        self.handle(config, turn, chat)
    }

    fn handle(
        self: &Arc<Self>,
        config: &Config,
        turn: Arc<Turn>,
        chat: String,
    ) -> Box<dyn RunHandle> {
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
        for tool in registry.tools.iter().filter(|t| t.chat == job.chat) {
            let mut state = lock(&tool.state);
            let retired = state.retired;
            if let Some(seat) = &mut state.seat {
                // A turn of its own takes this one after it: the tool is not closed for it.
                let fits = !retired
                    && (!seat.in_turn || seat.unasked)
                    && seat.profile == request.profile
                    && seat.folder == request.folder
                    && seat.model == request.model
                    && seat.session == request.session;
                if fits {
                    seat.in_turn = true;
                    seat.unasked = false;
                    seat.turn = Arc::clone(&job.turn);
                    same = Some(Arc::clone(tool));
                }
            }
        }
        if let Some(tool) = same {
            lock(&tool.state).push(Command::Turn(Box::new(job)));
            return true;
        }
        Self::remove(&registry, &job.chat);
        Self::make_room(&registry);
        let seat = Seat {
            profile: request.profile.clone(),
            folder: request.folder.clone(),
            model: request.model.clone(),
            session: request.session.clone(),
            in_turn: true,
            unasked: false,
            turn: Arc::clone(&job.turn),
            busy: false,
            commands: 0,
            idle_since: Instant::now(),
        };
        let tool = Arc::new(Tool {
            chat: job.chat.clone(),
            profile: request.profile.clone(),
            state: Mutex::new(State {
                seat: Some(seat),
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
                t.chat == self.chat
                    && lock(&t.state)
                        .seat
                        .as_ref()
                        .is_some_and(|s| !s.in_turn && s.busy)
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
            && lock(&tool.state).seat.is_none()
        {
            tool.gone.wait();
        }
    }

    fn left(&self) -> bool {
        if lock(&self.turn.left).is_some() {
            return true;
        }
        let registry = lock(&self.shelf.registry);
        registry
            .tools
            .iter()
            .any(|t| t.chat == self.chat && lock(&t.state).seat.as_ref().is_some_and(|s| s.busy))
    }
}
