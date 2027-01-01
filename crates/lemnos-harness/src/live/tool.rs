//! One kept-open tool process and the turns it serves.

use std::collections::{HashSet, VecDeque};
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
use super::{Command, Job, Shelf, Tool, Turn, lock};
use crate::adapter::{Adapter, End};
use crate::drive::{DRAIN, LOOK, STDERR_KEPT, Said, TICK, read_errors, read_lines};
use crate::tree::Tree;
use crate::{Config, Harness, OwnTurn, ProcessId, RunEvent, RunRequest, StepKind, command, drive};

/// A turn at work.
struct Working {
    job: Box<Job>,
    adapter: Adapter,
    /// The tool has the prompt, so no other is ever given it.
    handed: bool,
    started: bool,
    /// When the tool was given the turn, then when it was asked to stop.
    since: Instant,
    interrupted: Option<Instant>,
    /// The turn is over but for a message still to be taken up, since when.
    lull: Option<Instant>,
    /// A command or helper has begun in this turn.
    ran: bool,
    /// The processes there as the turn began.
    before: HashSet<i32>,
}

struct Open {
    child: Child,
    tree: Tree,
    stdin: Sender<String>,
    said: Receiver<Said>,
    /// How many of its two outputs are still read. The channel itself never closes: the
    /// tool's state holds a sender to ring with.
    readers: u8,
    errors: Vec<u8>,
    silent: Option<Instant>,
}

struct Running<'a> {
    shelf: &'a Arc<Shelf>,
    config: &'a Arc<Config>,
    tool: &'a Arc<Tool>,
    protocol: Box<dyn Protocol>,
    working: Option<Working>,
    open: Option<Open>,
    /// The tool's own servers: what appeared while no command had been begun.
    own: HashSet<i32>,
    /// Every process looked at before.
    known: HashSet<i32>,
    /// The tool says tasks of its own still run.
    background: bool,
    /// Processes told to the sink.
    told: Vec<ProcessId>,
    codex_home: std::path::PathBuf,
    /// What the latest turn was asked.
    last: RunRequest,
    looked: Instant,
    /// Looks in a row, with no turn at work, that found nothing running.
    idle_looks: u8,
    /// The tool is given up.
    spent: bool,
    /// The tool is to be ended now, before the turn is said to have ended: it still holds a
    /// message that was not taken up, which must never run after `Ended`.
    cut: Option<End>,
}

fn emit(job: &Job, event: RunEvent) {
    // A listener that panics must not leave the tool without its thread's care.
    let _ = catch_unwind(AssertUnwindSafe(|| (job.sink)(event)));
}

/// How long a tool has to be ready for a turn's prompt.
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
    /// Answers with what rings the one who listens to the tool, too.
    fn spawn(call: &command::Call) -> Option<(Self, Sender<Said>)> {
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
        let mut readers = 0;
        if let Some(stdout) = child.stdout.take() {
            readers += 1;
            read_lines(stdout, say.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            readers += 1;
            read_errors(stderr, say.clone());
        }
        let tree = Tree::of(&child);
        let open = Self {
            child,
            tree,
            stdin,
            said,
            readers,
            errors: Vec::new(),
            silent: None,
        };
        Some((open, say))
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
        self.finish(&End::Exited(None));
        let mut registry = lock(&self.shelf.registry);
        registry.tools.retain(|t| !Arc::ptr_eq(t, self.tool));
        let waiting: Vec<_> = {
            let mut state = lock(&self.tool.state);
            state.seat = None;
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
    /// Applies what the protocol said: lines to the tool, signals to the turn.
    fn apply(&mut self, out: Out) {
        if let Some(open) = &self.open {
            for line in out.lines {
                let _ = open.stdin.send(line);
            }
        }
        for signal in out.signals {
            self.signal(signal);
        }
    }

    fn signal(&mut self, signal: Signal) {
        let signal = match signal {
            Signal::Background(runs) => {
                self.background = runs;
                return self.look();
            }
            Signal::Woke(why) => return self.woke(why),
            other => other,
        };
        let Some(working) = &mut self.working else {
            return;
        };
        match signal {
            Signal::Feed(line) => {
                working.adapter.line(&line);
                let events: Vec<_> = working.adapter.events().collect();
                for event in events {
                    if let RunEvent::Session { id } = &event
                        && let Some(seat) = &mut lock(&self.tool.state).seat
                    {
                        seat.session = Some(id.clone());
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
            Signal::Handed => working.handed = true,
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
                    self.cut = Some(End::Stopped);
                } else if !pending {
                    // While a stop waits for Codex to say whether it took a message, the turn
                    // stays open.
                    let end = if stopping {
                        End::Stopped
                    } else {
                        End::Exited(Some(0))
                    };
                    self.finish(&end);
                }
            }
            Signal::Stuck => {
                // It cannot be withdrawn: the tool goes once the turn is over, which it is
                // unless a stop is still on its way.
                self.spent = true;
                if working.lull.is_none() && !working.job.turn.stop.load(Ordering::SeqCst) {
                    self.cut = Some(End::Exited(Some(0)));
                }
            }
            Signal::Failed => self.failed(),
            Signal::Background(_) | Signal::Woke(_) => {}
        }
    }

    /// The tool began a turn by itself: it is offered, and followed like any other.
    fn woke(&mut self, why: String) {
        if self.working.is_some() {
            return;
        }
        let offered = lock(&self.shelf.offered).clone();
        let Some(offered) = offered else {
            return;
        };
        let turn = Turn::new();
        lock(&turn.inbox).accepting = self.protocol.says();
        *lock(&turn.thread) = Some(thread::current().id());
        {
            let mut state = lock(&self.tool.state);
            let waiting = !state.commands.is_empty();
            let Some(seat) = &mut state.seat else { return };
            // One of ours is on its way: what the tool does goes into that one.
            if waiting || seat.in_turn {
                return;
            }
            seat.in_turn = true;
            seat.unasked = true;
            seat.turn = Arc::clone(&turn);
            self.last.session.clone_from(&seat.session);
        }
        let chat = self.tool.chat.clone();
        let handle = self
            .shelf
            .handle(self.config, Arc::clone(&turn), chat.clone());
        let Some(sink) = offered(OwnTurn { chat, why, handle }) else {
            let mut state = lock(&self.tool.state);
            if let Some(seat) = &mut state.seat
                && seat.unasked
            {
                seat.in_turn = false;
                seat.unasked = false;
            }
            return;
        };
        let request = RunRequest {
            prompt: String::new(),
            ..self.last.clone()
        };
        let mut adapter = Adapter::new(&request);
        adapter.before(&self.codex_home);
        self.look();
        // Its processes are told again, to the run that is there now.
        self.told.clear();
        self.working = Some(Working {
            adapter,
            handed: true,
            started: true,
            since: Instant::now(),
            interrupted: None,
            lull: None,
            ran: false,
            before: self.known.clone(),
            job: Box::new(Job {
                chat: self.tool.chat.clone(),
                request,
                sink: Arc::new(sink),
                turn,
            }),
        });
        self.look();
        self.shelf.changed();
    }

    /// Takes no more turns, and goes.
    fn retire(&mut self) {
        self.spent = true;
        lock(&self.tool.state).retired = true;
    }

    /// Ends the tool and everything under it.
    fn end_tool(&mut self) {
        self.retire();
        if let Some(open) = &mut self.open {
            open.tree.end(Some(&mut open.child), self.config.grace);
        }
    }

    /// The chat has no open tool from here on; a turn waiting for this one keeps its seat.
    fn give_up_seat(&self) {
        let mut state = lock(&self.tool.state);
        if state.commands.is_empty() {
            state.seat = None;
        }
    }

    /// The live way cannot begin this turn, and the tool has not been given its prompt: the
    /// turn goes today's way.
    fn failed(&mut self) {
        let Some(working) = self.working.take() else {
            return;
        };
        self.end_tool();
        self.give_up_seat();
        if working.job.turn.stop.load(Ordering::SeqCst) {
            not_started(&working.job, &End::Stopped);
        } else {
            one_shot(self.config, working.job);
        }
    }

    /// Says how the turn ended. The chat is free before `Ended` is heard, since the listener
    /// may start the next turn at once.
    fn finish(&mut self, end: &End) {
        if self.working.is_none() {
            return;
        }
        self.look();
        // Codex leaves a command running when its turn is interrupted.
        if matches!(end, End::Stopped) && self.tool.profile.harness == Harness::Codex {
            self.end_started();
            self.look();
        }
        let Some(mut working) = self.working.take() else {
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
        if let Some(seat) = &mut lock(&self.tool.state).seat {
            // A turn already waiting for this one keeps the seat taken.
            if Arc::ptr_eq(&seat.turn, &working.job.turn) {
                seat.in_turn = false;
                seat.unasked = false;
            }
            seat.idle_since = Instant::now();
        }
        if self.tool.profile.harness == Harness::Codex {
            self.shelf.spare_codex();
        }
        for event in events {
            emit(&working.job, event);
        }
        working.job.turn.done.set();
    }

    /// Ends what the turn at work started, and no more: not the tool's own servers, nor what
    /// earlier turns left running.
    fn end_started(&mut self) {
        let (Some(working), Some(open)) = (&self.working, &mut self.open) else {
            return;
        };
        let root = i32::try_from(open.child.id()).unwrap_or(i32::MAX);
        let new: HashSet<i32> = open
            .tree
            .look()
            .into_iter()
            .filter(|&(pid, group)| {
                pid != root
                    && group != root
                    && !working.before.contains(&pid)
                    && !self.own.contains(&pid)
                    && !self.own.contains(&group)
            })
            .map(|(pid, _)| pid)
            .collect();
        let mut theirs = open.tree.seen();
        theirs.retain(|p| new.contains(&p.pid));
        if !theirs.is_empty() {
            Tree::left_over(&theirs).end(None, self.config.grace);
        }
    }

    fn take(&mut self, job: Box<Job>) {
        *lock(&job.turn.thread) = Some(thread::current().id());
        let mut adapter = Adapter::new(&job.request);
        adapter.before(&self.codex_home);
        self.look();
        let before = self.known.clone();
        if let Some(open) = &mut self.open {
            // What an earlier turn's tool wrote says nothing of this one.
            open.errors.clear();
            // It may have left since it was last looked at: then it is given nothing.
            if !matches!(open.child.try_wait(), Ok(None)) {
                self.retire();
                self.give_up_seat();
                return one_shot(self.config, job);
            }
        }
        let turn = Arc::clone(&job.turn);
        let request = job.request.clone();
        self.last = request.clone();
        self.working = Some(Working {
            adapter,
            handed: false,
            started: false,
            since: Instant::now(),
            interrupted: None,
            lull: None,
            ran: false,
            before,
            job,
        });
        if turn.stop.load(Ordering::SeqCst) {
            return self.finish(&End::Stopped);
        }
        let mut out = Out::default();
        self.protocol.turn(&request, &mut out);
        self.apply(out);
    }

    /// Closes the tool; a turn under way ends as stopped, once nothing of it can still run.
    fn close(&mut self) {
        self.retire();
        if self.working.is_some() {
            self.end_tool();
            self.hear_out();
            self.finish(&End::Stopped);
        }
    }

    /// Notes what runs under the tool.
    fn look(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        self.looked = Instant::now();
        let root = i32::try_from(open.child.id()).unwrap_or(i32::MAX);
        let alive = open.tree.look();
        let running = self.working.as_ref().is_some_and(|w| w.ran);
        let pids: HashSet<i32> = alive.iter().map(|&(pid, _)| pid).collect();
        // An id that is gone may be given to another.
        self.known.retain(|pid| pids.contains(pid));
        for &pid in &pids {
            if self.known.insert(pid) && !running {
                self.own.insert(pid);
            }
        }
        if self.tool.profile.harness == Harness::Codex {
            self.own.extend(open.tree.helpers());
        }
        self.own.retain(|pid| pids.contains(pid));
        // A child of its own group is work it started, unless it is a server of the tool's.
        let mut work = alive;
        work.retain(|&(pid, group)| {
            pid != root && group != root && !self.own.contains(&pid) && !self.own.contains(&group)
        });
        let commands = u32::try_from(open.tree.commands(&work)).unwrap_or(u32::MAX);
        let processes = open.tree.seen();
        self.idle_looks = if self.working.is_some() || self.background || !work.is_empty() {
            0
        } else {
            self.idle_looks.saturating_add(1)
        };
        let changed = {
            let mut state = lock(&self.tool.state);
            let mut freed = false;
            let mut counted = false;
            if let Some(seat) = &mut state.seat {
                let busy = self.background || !work.is_empty();
                if seat.busy && !busy {
                    // Idle is counted from when its work ended.
                    seat.idle_since = Instant::now();
                    freed = !seat.in_turn;
                }
                seat.busy = busy;
                counted = seat.commands != commands;
                seat.commands = commands;
            }
            let changed = counted || state.processes != processes;
            state.processes.clone_from(&processes);
            (changed, freed)
        };
        if let Some(working) = &self.working
            && processes.iter().any(|p| !self.told.contains(p))
        {
            self.told.clone_from(&processes);
            emit(&working.job, RunEvent::Processes { processes });
        }
        if changed.1 && self.tool.profile.harness == Harness::Codex {
            self.shelf.spare_codex();
        }
        if changed.0 {
            self.shelf.changed();
        }
    }

    /// Stops, messages, answers and time limits of the turn; idleness.
    fn tend(&mut self) {
        let grace = self.config.grace;
        let Some(working) = &mut self.working else {
            return self.expire();
        };
        let mut out = Out::default();
        if working.job.turn.stop.load(Ordering::SeqCst) {
            if !working.started {
                // Nothing can be interrupted yet, so the process goes.
                self.cut = Some(End::Stopped);
            } else if let Some(at) = working.interrupted {
                // It does not stop when asked.
                if at.elapsed() >= grace {
                    self.cut = Some(End::Stopped);
                }
            } else {
                working.interrupted = Some(Instant::now());
                self.protocol.withdraw(&mut out);
                self.protocol.interrupt(&mut out);
            }
        } else if !working.handed && working.since.elapsed() >= patience(self.config) {
            return self.failed();
        } else {
            if working.lull.is_some_and(|at| at.elapsed() >= grace * 3) {
                // Once: if the tool has it after all, its own sign is waited for.
                working.lull = None;
                self.protocol.withdraw(&mut out);
            }
            let (says, answers) = {
                let mut inbox = lock(&working.job.turn.inbox);
                let says = if working.started && self.protocol.says() {
                    std::mem::take(&mut inbox.says)
                } else {
                    VecDeque::new()
                };
                (says, std::mem::take(&mut inbox.answers))
            };
            for (text, id) in says {
                self.protocol.say(&text, &id, &mut out);
            }
            for (question, answers) in answers {
                self.protocol.answer(&question, &answers, &mut out);
                emit(&working.job, RunEvent::AskEnded { id: question });
            }
        }
        self.apply(out);
    }

    /// Gives the tool up when it has had nothing to do for long enough.
    fn expire(&mut self) {
        let mut state = lock(&self.tool.state);
        let expired = state.commands.is_empty()
            && state
                .seat
                .as_ref()
                .is_some_and(|s| !s.busy && s.idle_since.elapsed() >= self.config.idle);
        if expired {
            state.seat = None;
            state.retired = true;
            drop(state);
            self.spent = true;
            self.shelf.changed();
        }
    }

    fn heard(&mut self, said: Said) {
        // What the tool says may be the start of something: it is looked at often again.
        if matches!(said, Said::Line(_) | Said::Errors(_)) {
            self.idle_looks = 0;
        }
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
                if let Some(open) = &mut self.open {
                    open.readers = open.readers.saturating_sub(1);
                    if answers {
                        open.silent.get_or_insert_with(Instant::now);
                    }
                }
            }
            // It only ends a wait.
            Said::Ring => {}
        }
    }

    fn hear_out(&mut self) {
        let until = Instant::now() + DRAIN;
        while Instant::now() < until {
            let Some(open) = &self.open else { break };
            if open.readers == 0 {
                break;
            }
            if let Ok(said) = open.said.recv_timeout(TICK) {
                self.heard(said);
            }
        }
    }

    /// Ends the tool, hears what it had still said (a `Took` among it), then ends the turn.
    fn cut_off(&mut self, end: &End) {
        self.end_tool();
        self.hear_out();
        self.finish(end);
    }

    /// The tool left by itself, or closed its output and would not leave.
    fn gone(&mut self, end: &End) {
        // What it said last.
        self.hear_out();
        self.retire();
        match &self.working {
            Some(w) if !w.handed && !w.job.turn.stop.load(Ordering::SeqCst) => self.failed(),
            Some(_) => self.finish(end),
            None => {}
        }
    }

    /// How long from one look to the next.
    fn between_looks(&self) -> Duration {
        if self.working.is_some() {
            LOOK
        } else if self.idle_looks < 2 {
            self.config.look
        } else {
            self.config.rest
        }
    }

    /// How long the thread may sleep unless it hears something.
    fn nap(&self) -> Duration {
        let silent = self.open.as_ref().is_some_and(|o| o.silent.is_some());
        // A stop, a message and an answer are not told of, and a tool that has closed its
        // output is watched until it leaves.
        if self.working.is_some() || self.spent || silent {
            return TICK;
        }
        let state = lock(&self.tool.state);
        // Its ring may have been heard already.
        if !state.commands.is_empty() {
            return Duration::ZERO;
        }
        let look = self.between_looks().saturating_sub(self.looked.elapsed());
        let seat = state.seat.as_ref().filter(|s| !s.busy);
        let idle = seat.map(|s| self.config.idle.saturating_sub(s.idle_since.elapsed()));
        idle.map_or(look, |idle| look.min(idle))
    }

    fn follow(&mut self) {
        loop {
            let commands: Vec<_> = lock(&self.tool.state).commands.drain(..).collect();
            for command in commands {
                match command {
                    Command::Turn(job) => self.take(job),
                    Command::Close => self.close(),
                }
            }
            let nap = self.nap();
            let Some(open) = &mut self.open else { return };
            match open.said.recv_timeout(nap) {
                Ok(said) => self.heard(said),
                Err(RecvTimeoutError::Disconnected) => thread::sleep(TICK),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.shelf.woken.fetch_add(1, Ordering::Relaxed);
            self.tend();
            if let Some(end) = self.cut.take() {
                return self.cut_off(&end);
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
            if self.looked.elapsed() >= self.between_looks() {
                self.look();
            }
            if self.spent && self.working.is_none() {
                // Under the registry's lock no turn can arrive unseen.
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
        working: None,
        open: None,
        background: false,
        told: Vec::new(),
        own: HashSet::new(),
        known: HashSet::new(),
        codex_home: std::path::PathBuf::new(),
        last: RunRequest::default(),
        looked: Instant::now(),
        idle_looks: 0,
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
    let Some((open, ring)) = Open::spawn(&call) else {
        return one_shot(config, job);
    };
    running.open = Some(open);
    // What was pushed before this is found before the first wait.
    lock(&tool.state).ring = Some(ring);
    let mut out = Out::default();
    running.protocol.hello(&mut out);
    running.apply(out);
    running.look();
    running.take(job);
    shelf.changed();
    running.follow();
}
