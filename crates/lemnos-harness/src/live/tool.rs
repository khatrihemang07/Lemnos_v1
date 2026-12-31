//! One kept-open tool process and the turns it serves.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Child, Command as Process, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::acp::Acp;
use super::claude::Claude;
use super::codex::Codex;
use super::protocol::{Out, Protocol, Signal};
use super::{Command, Job, Shelf, Tool, lock};
use crate::adapter::{Adapter, End};
use crate::drive::{DRAIN, LOOK, STDERR_KEPT, Said, TICK, read_errors, read_lines};
use crate::tree::Tree;
use crate::{Config, Harness, RunEvent, StepKind, command, drive};

/// A turn at work.
struct Working {
    job: Box<Job>,
    adapter: Adapter,
    started: bool,
    /// When the tool was given the turn, then when it was asked to stop.
    since: Instant,
    interrupted: Option<Instant>,
    /// The turn is over but for a message still to be taken up, since when.
    lull: Option<Instant>,
    /// Processes told to the sink.
    told: usize,
    /// A command or helper has begun in this turn.
    ran: bool,
}

#[derive(Default)]
struct Place {
    working: Option<Working>,
    /// Processes first seen while only this chat was at work.
    started: HashSet<i32>,
    /// The tool says tasks of its own still run.
    background: bool,
    idle_since: Option<Instant>,
}

struct Open {
    child: Child,
    tree: Tree,
    stdin: Sender<String>,
    said: Receiver<Said>,
    errors: Vec<u8>,
    silent: Option<Instant>,
}

struct Running<'a> {
    shelf: &'a Arc<Shelf>,
    config: &'a Arc<Config>,
    tool: &'a Arc<Tool>,
    protocol: Box<dyn Protocol>,
    places: HashMap<String, Place>,
    open: Option<Open>,
    /// The tool's own servers: what appeared while no command had been begun.
    own: HashSet<i32>,
    /// Every process looked at before.
    known: HashSet<i32>,
    codex_home: std::path::PathBuf,
    looked: Instant,
    /// The tool is given up once nothing is at work.
    spent: bool,
    /// The tool is to be ended now, before this chat's turn is said to have ended: it still
    /// holds a message that was not taken up, which must never run after `Ended`.
    cut: Option<(String, End)>,
}

fn emit(job: &Job, event: RunEvent) {
    // A listener that panics must not take the other chats of a server with it.
    let _ = catch_unwind(AssertUnwindSafe(|| (job.sink)(event)));
}

/// How long a tool has to take a turn up.
fn patience(config: &Config) -> Duration {
    config.grace * 10
}

/// Today's way, on a thread of its own: the live way could not be begun.
fn one_shot(config: &Arc<Config>, job: Box<Job>) {
    let config = Arc::clone(config);
    let turn = Arc::clone(&job.turn);
    let sink = Arc::clone(&job.sink);
    // One run alone takes no messages: what was held is let go.
    lock(&turn.inbox).accepting = false;
    let spawned = thread::Builder::new().spawn(move || {
        *lock(&job.turn.thread) = Some(thread::current().id());
        drive::run(
            &config,
            &job.request,
            &job.turn.stop,
            &job.turn.left,
            &**job.sink,
        );
        job.turn.done.set();
    });
    if spawned.is_err() {
        sink(RunEvent::Ended {
            outcome: crate::Ending::Failed,
            reason: Some("The run could not be started.".into()),
        });
        turn.done.set();
    }
}

/// Ends a turn that never reached a tool.
fn not_started(job: &Job, end: &End) {
    let mut adapter = Adapter::new(&job.request);
    adapter.finish(end, "");
    for event in adapter.events() {
        emit(job, event);
    }
    job.turn.done.set();
}

impl Open {
    fn spawn(call: &command::Call) -> Option<Self> {
        let mut child = Process::new(&call.program)
            .args(&call.args)
            .env_clear()
            .envs(call.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&call.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .ok()?;
        let (stdin, lines) = mpsc::channel::<String>();
        if let Some(mut pipe) = child.stdin.take() {
            // On its own thread: a tool may never read. Dropping the sender closes the pipe.
            thread::spawn(move || {
                for mut line in lines {
                    line.push('\n');
                    if pipe.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                }
            });
        }
        let (say, said) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            read_lines(stdout, say.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            read_errors(stderr, say);
        }
        let tree = Tree::of(&child);
        Some(Self {
            child,
            tree,
            stdin,
            said,
            errors: Vec::new(),
            silent: None,
        })
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        // Also after a panic: no process outlives its thread, and no turn waits for ever.
        if let Some(mut open) = self.open.take() {
            open.tree.look();
            drop(open.stdin);
            open.tree.end(Some(&mut open.child), self.config.grace);
        }
        let chats: Vec<_> = self.places.keys().cloned().collect();
        for chat in chats {
            self.finish(&chat, &End::Exited(None));
        }
        let mut registry = lock(&self.shelf.registry);
        registry.tools.retain(|t| !Arc::ptr_eq(t, self.tool));
        let waiting: Vec<_> = {
            let mut state = lock(&self.tool.state);
            state.seats.clear();
            state.processes.clear();
            state.commands.drain(..).collect()
        };
        drop(registry);
        for command in waiting {
            if let Command::Turn(job) = command {
                one_shot(self.config, job);
            }
        }
        self.tool.gone.set();
        self.shelf.changed();
    }
}

impl Running<'_> {
    /// Applies what the protocol said: lines to the tool, signals to the turns.
    fn apply(&mut self, out: Out) {
        if let Some(open) = &self.open {
            for line in out.lines {
                let _ = open.stdin.send(line);
            }
        }
        for (chat, signal) in out.signals {
            self.signal(&chat, signal);
        }
    }

    fn signal(&mut self, chat: &str, signal: Signal) {
        if let Signal::Background(runs) = signal {
            if let Some(place) = self.places.get_mut(chat) {
                place.background = runs;
            }
            return self.look();
        }
        let Some(working) = self.places.get_mut(chat).and_then(|p| p.working.as_mut()) else {
            return;
        };
        match signal {
            Signal::Feed(line) => {
                working.adapter.line(&line);
                let events: Vec<_> = working.adapter.events().collect();
                for event in events {
                    if let RunEvent::Session { id } = &event {
                        let mut state = lock(&self.tool.state);
                        if let Some(seat) = state.seats.iter_mut().find(|s| s.chat == chat) {
                            seat.session = Some(id.clone());
                        }
                    }
                    working.ran |= matches!(&event, RunEvent::Step { step }
                        if matches!(step.kind, StepKind::Run | StepKind::Helper));
                    emit(&working.job, event);
                }
            }
            Signal::Event(event) => {
                let event = *event;
                let mut inbox = lock(&working.job.turn.inbox);
                match &event {
                    RunEvent::Asked { id, .. } => inbox.asked.push(id.clone()),
                    RunEvent::AskEnded { id } => inbox.asked.retain(|q| q != id),
                    RunEvent::Took { .. } => working.lull = None,
                    _ => {}
                }
                drop(inbox);
                emit(&working.job, event);
            }
            Signal::Started => {
                working.started = true;
                // Claude without `command_lifecycle` cannot tell, so what was held is let go.
                lock(&working.job.turn.inbox).accepting = self.protocol.says();
            }
            Signal::Done { pending } => {
                let stopping = working.job.turn.stop.load(Ordering::SeqCst);
                let more = !lock(&working.job.turn.inbox).says.is_empty();
                if (pending || more) && !stopping {
                    // The run goes on into the turn that holds the message.
                    working.lull = Some(Instant::now());
                } else if pending && self.tool.profile.harness == Harness::Claude {
                    self.cut = Some((chat.into(), End::Stopped));
                } else if !pending {
                    // While a stop waits for Codex to say whether it took a message, the turn
                    // stays open.
                    let end = if stopping {
                        End::Stopped
                    } else {
                        End::Exited(Some(0))
                    };
                    self.finish(chat, &end);
                }
            }
            Signal::Failed => self.failed(chat),
            Signal::Background(_) => {}
        }
    }

    /// Takes no more turns, and goes once nothing is at work.
    fn retire(&mut self) {
        self.spent = true;
        lock(&self.tool.state).retired = true;
    }

    /// The live way cannot begin this turn: the chat leaves, and the turn goes today's way.
    fn failed(&mut self, chat: &str) {
        let working = self.places.get_mut(chat).and_then(|p| p.working.take());
        self.leave(chat);
        if let Some(working) = working {
            if working.job.turn.stop.load(Ordering::SeqCst) {
                not_started(&working.job, &End::Stopped);
            } else {
                one_shot(self.config, working.job);
            }
        }
    }

    /// Says how a chat's turn ended. The chat is free before `Ended` is heard, since the
    /// listener may start the next turn at once.
    fn finish(&mut self, chat: &str, end: &End) {
        if self.places.get(chat).is_none_or(|p| p.working.is_none()) {
            return;
        }
        self.look();
        let Some(mut working) = self.places.get_mut(chat).and_then(|p| p.working.take()) else {
            return;
        };
        {
            let mut inbox = lock(&working.job.turn.inbox);
            inbox.accepting = false;
            inbox.says.clear();
            inbox.answers.clear();
            for id in inbox.asked.drain(..).collect::<Vec<_>>() {
                emit(&working.job, RunEvent::AskEnded { id });
            }
        }
        let errors = self
            .open
            .as_ref()
            .map(|o| String::from_utf8_lossy(&o.errors).into_owned())
            .unwrap_or_default();
        working.adapter.finish(end, &errors);
        let events: Vec<_> = working.adapter.events().collect();
        if let Some(place) = self.places.get_mut(chat) {
            place.idle_since = Some(Instant::now());
        }
        if let Some(seat) = lock(&self.tool.state)
            .seats
            .iter_mut()
            .find(|s| s.chat == chat)
        {
            seat.in_turn = false;
            seat.idle_since = Instant::now();
        }
        for event in events {
            emit(&working.job, event);
        }
        working.job.turn.done.set();
    }

    fn take(&mut self, job: Box<Job>) {
        *lock(&job.turn.thread) = Some(thread::current().id());
        let chat = job.chat.clone();
        let mut adapter = Adapter::new(&job.request);
        adapter.before(&self.codex_home);
        let place = self.places.entry(chat.clone()).or_default();
        place.idle_since = None;
        place.working = Some(Working {
            adapter,
            started: false,
            since: Instant::now(),
            interrupted: None,
            lull: None,
            told: 0,
            ran: false,
            job,
        });
        let Some(working) = &place.working else {
            return;
        };
        if working.job.turn.stop.load(Ordering::SeqCst) {
            self.finish(&chat, &End::Stopped);
            return;
        }
        let mut out = Out::default();
        self.protocol.turn(&chat, &working.job.request, &mut out);
        self.apply(out);
    }

    /// Gives up the chat's place, with what only it started.
    fn leave(&mut self, chat: &str) {
        {
            let mut state = lock(&self.tool.state);
            // A new seat for the same chat may wait in the queue: leave that one be.
            let again = state
                .commands
                .iter()
                .any(|c| matches!(c, Command::Turn(job) if job.chat == chat));
            if !again {
                state.seats.retain(|s| s.chat != chat);
            }
        }
        self.closed(chat);
    }

    /// As [`Self::leave`], when the runner has already given up the seat.
    fn closed(&mut self, chat: &str) {
        // A turn under way in a tool of its own: the tool goes before the turn is said to have
        // ended, so that nothing it holds runs after.
        let alone =
            self.places.len() == 1 && self.places.get(chat).is_some_and(|p| p.working.is_some());
        if alone {
            self.retire();
            if let Some(open) = &mut self.open {
                open.tree.end(Some(&mut open.child), self.config.grace);
            }
            self.hear_out();
        }
        self.finish(chat, &End::Stopped);
        let Some(place) = self.places.remove(chat) else {
            return;
        };
        let mut out = Out::default();
        self.protocol.leave(chat, &mut out);
        self.apply(out);
        // With the last chat the whole tool goes; otherwise only what is this one's.
        if !self.places.is_empty()
            && !place.started.is_empty()
            && let Some(open) = &self.open
        {
            let theirs: Vec<_> = open
                .tree
                .seen()
                .into_iter()
                .filter(|p| place.started.contains(&p.pid))
                .collect();
            Tree::left_over(&theirs).end(None, self.config.grace);
        }
        self.shelf.changed();
    }

    /// Notes what runs under the tool, and whose it is.
    fn look(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        self.looked = Instant::now();
        let root = i32::try_from(open.child.id()).unwrap_or(i32::MAX);
        let alive = open.tree.look();
        let at_work: Vec<_> = self
            .places
            .iter()
            .filter(|(_, p)| p.working.is_some())
            .map(|(chat, _)| chat.clone())
            .collect();
        let only = (self.places.len() == 1)
            .then(|| self.places.keys().next().cloned())
            .flatten()
            .or_else(|| (at_work.len() == 1).then(|| at_work[0].clone()));
        let running = self
            .places
            .values()
            .any(|p| p.working.as_ref().is_some_and(|w| w.ran));
        for &(pid, _) in &alive {
            if self.known.insert(pid) && !running {
                self.own.insert(pid);
            }
        }
        // A child of its own group is work it started, unless it is a server of the tool's.
        let work: HashSet<i32> = alive
            .iter()
            .filter(|&&(pid, group)| {
                pid != root
                    && group != root
                    && !self.own.contains(&pid)
                    && !self.own.contains(&group)
            })
            .map(|&(pid, _)| pid)
            .collect();
        let claimed: HashSet<i32> = self
            .places
            .values()
            .flat_map(|p| p.started.iter().copied())
            .collect();
        if let Some(place) = only.as_ref().and_then(|chat| self.places.get_mut(chat)) {
            place
                .started
                .extend(work.iter().filter(|pid| !claimed.contains(pid)));
        }
        let processes = open.tree.seen();
        let changed = {
            let mut state = lock(&self.tool.state);
            for seat in &mut state.seats {
                let busy = self.places.get(&seat.chat).is_some_and(|p| {
                    p.background || p.started.iter().any(|pid| work.contains(pid))
                });
                if seat.busy && !busy {
                    // Idle is counted from when its work ended.
                    seat.idle_since = Instant::now();
                    if let Some(place) = self.places.get_mut(&seat.chat) {
                        place.idle_since = place.idle_since.map(|_| Instant::now());
                    }
                }
                seat.busy = busy;
            }
            let changed = state.processes != processes;
            state.processes.clone_from(&processes);
            changed
        };
        for working in self.places.values_mut().filter_map(|p| p.working.as_mut()) {
            if processes.len() > working.told {
                working.told = processes.len();
                emit(
                    &working.job,
                    RunEvent::Processes {
                        processes: processes.clone(),
                    },
                );
            }
        }
        if changed {
            self.shelf.changed();
        }
    }

    /// Stops, messages, answers and time limits of each turn; idle places.
    fn tend(&mut self, idle: Duration) {
        let chats: Vec<_> = self.places.keys().cloned().collect();
        for chat in chats {
            let Some(place) = self.places.get_mut(&chat) else {
                continue;
            };
            let Some(working) = &mut place.working else {
                let expired = place.idle_since.is_some_and(|at| at.elapsed() >= idle);
                let busy = lock(&self.tool.state)
                    .seats
                    .iter()
                    .any(|s| s.chat == chat && s.busy);
                if expired && !busy {
                    self.leave(&chat);
                }
                continue;
            };
            let grace = self.config.grace;
            let mut out = Out::default();
            if working.job.turn.stop.load(Ordering::SeqCst) {
                if !working.started {
                    self.leave(&chat);
                } else if let Some(at) = working.interrupted {
                    // It does not stop when asked: its place goes, and with the last, the tool.
                    if at.elapsed() >= grace {
                        self.retire();
                        if self.places.len() == 1 {
                            self.cut = Some((chat.clone(), End::Stopped));
                        } else {
                            self.leave(&chat);
                        }
                    }
                } else {
                    working.interrupted = Some(Instant::now());
                    self.protocol.interrupt(&chat, &mut out);
                }
            } else if !working.started && working.since.elapsed() >= patience(self.config) {
                self.failed(&chat);
            } else if working.lull.is_some_and(|at| at.elapsed() >= grace * 3) {
                // The message was never taken up, so it is not waited for.
                // The message was never taken up, so it is not waited for.
                self.cut = Some((chat.clone(), End::Exited(Some(0))));
            } else {
                let (says, answers) = {
                    let mut inbox = lock(&working.job.turn.inbox);
                    let says = if working.started && self.protocol.says() {
                        std::mem::take(&mut inbox.says)
                    } else {
                        std::collections::VecDeque::new()
                    };
                    (says, std::mem::take(&mut inbox.answers))
                };
                for (text, id) in says {
                    self.protocol.say(&chat, &text, &id, &mut out);
                }
                for (question, answers) in answers {
                    self.protocol.answer(&chat, &question, &answers, &mut out);
                    emit(&working.job, RunEvent::AskEnded { id: question });
                }
            }
            self.apply(out);
        }
    }

    fn heard(&mut self, said: Said) {
        match said {
            Said::Line(line) => {
                let mut out = Out::default();
                self.protocol
                    .line(&String::from_utf8_lossy(&line), &mut out);
                self.apply(out);
            }
            Said::Errors(chunk) => {
                if let Some(open) = &mut self.open {
                    open.errors.extend(chunk);
                    let extra = open.errors.len().saturating_sub(STDERR_KEPT);
                    open.errors.drain(..extra);
                }
            }
            Said::Closed { answers } => {
                if answers && let Some(open) = &mut self.open {
                    open.silent.get_or_insert_with(Instant::now);
                }
            }
        }
    }

    /// Ends the tool, hears what it had still said (a `Took` among it), then ends the turns.
    fn cut_off(&mut self, chat: &str, end: &End) {
        self.retire();
        if let Some(open) = &mut self.open {
            open.tree.end(Some(&mut open.child), self.config.grace);
        }
        self.hear_out();
        self.finish(chat, end);
        self.gone(&End::Exited(None));
    }

    fn hear_out(&mut self) {
        let until = Instant::now() + DRAIN;
        while Instant::now() < until {
            let Some(open) = &self.open else { break };
            match open.said.recv_timeout(TICK) {
                Ok(said) => self.heard(said),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// The tool left by itself, or closed its output and would not leave.
    fn gone(&mut self, end: &End) {
        // What it said last.
        self.hear_out();
        lock(&self.tool.state).retired = true;
        let chats: Vec<_> = self.places.keys().cloned().collect();
        for chat in chats {
            let working = self.places.get(&chat).and_then(|p| p.working.as_ref());
            match working {
                Some(w) if !w.started && !w.job.turn.stop.load(Ordering::SeqCst) => {
                    self.failed(&chat);
                }
                Some(_) => self.finish(&chat, end),
                None => {}
            }
        }
    }

    fn follow(&mut self) {
        let idle = self.config.idle;
        loop {
            let commands: Vec<_> = lock(&self.tool.state).commands.drain(..).collect();
            for command in commands {
                match command {
                    Command::Turn(job) => self.take(job),
                    Command::Close(chat) => self.closed(&chat),
                }
            }
            let Some(open) = &mut self.open else { return };
            match open.said.recv_timeout(TICK) {
                Ok(said) => self.heard(said),
                Err(RecvTimeoutError::Disconnected) => thread::sleep(TICK),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tend(idle);
            if let Some((chat, end)) = self.cut.take() {
                return self.cut_off(&chat, &end);
            }
            let Some(open) = &mut self.open else { return };
            match open.child.try_wait() {
                Ok(Some(status)) => return self.gone(&End::Exited(status.code())),
                Ok(None) => {}
                Err(_) => return self.gone(&End::Exited(None)),
            }
            if open
                .silent
                .is_some_and(|at| at.elapsed() > self.config.grace * 3)
            {
                return self.gone(&End::Hung);
            }
            let working = self.places.values().any(|p| p.working.is_some());
            let every = if working { LOOK } else { LOOK * 4 };
            if self.looked.elapsed() >= every {
                self.look();
            }
            // Under the registry's lock no turn can arrive unseen.
            let empty = self.places.is_empty() || (self.spent && !working);
            if empty {
                let _registry = lock(&self.shelf.registry);
                let mut state = lock(&self.tool.state);
                if state.commands.is_empty() {
                    state.retired = true;
                    return;
                }
            }
        }
    }
}

/// The life of one tool, from its first turn.
pub(super) fn run(shelf: &Arc<Shelf>, config: &Arc<Config>, tool: &Arc<Tool>, job: Job) {
    let harness = tool.profile.harness;
    let protocol: Box<dyn Protocol> = match harness {
        Harness::Codex => Box::<Codex>::default(),
        Harness::CommandCode => Box::<Acp>::default(),
        Harness::Claude | Harness::Address => Box::<Claude>::default(),
    };
    let mut running = Running {
        shelf,
        config,
        tool,
        protocol,
        places: HashMap::new(),
        open: None,
        own: HashSet::new(),
        known: HashSet::new(),
        codex_home: std::path::PathBuf::new(),
        looked: Instant::now(),
        spent: false,
        cut: None,
    };
    let job = Box::new(job);
    *lock(&job.turn.thread) = Some(thread::current().id());
    let call = match command::live_call(config, &job.request) {
        Ok(call) => call,
        Err(reason) => return not_started(&job, &End::NotStarted(reason)),
    };
    if job.turn.stop.load(Ordering::SeqCst) {
        return not_started(&job, &End::Stopped);
    }
    running.codex_home.clone_from(&call.codex_home);
    running.open = Open::spawn(&call);
    if running.open.is_none() {
        return one_shot(config, job);
    }
    let mut out = Out::default();
    running.protocol.hello(&mut out);
    running.apply(out);
    running.look();
    running.take(job);
    shelf.changed();
    running.follow();
}
