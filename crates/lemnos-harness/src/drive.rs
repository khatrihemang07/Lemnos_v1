//! One run, on its own thread: start the tool, feed it the prompt, read it. A stop ends all it
//! started; a tool that leaves by itself may leave processes running, such as a dev server.

use std::cell::Cell;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::adapter::{Adapter, End};
use crate::tree::Tree;
use crate::{Config, Ending, RunEvent, RunRequest, command};

/// A longer line is dropped, so a runaway tool cannot fill memory.
pub(crate) const LINE_LIMIT: usize = 16 * 1024 * 1024;
/// How much of the end of standard error is kept.
pub(crate) const STDERR_KEPT: usize = 16 * 1024;
/// How long the pipes are read after the tool has left, in case something else holds them open.
pub(crate) const DRAIN: Duration = Duration::from_millis(500);
pub(crate) const TICK: Duration = Duration::from_millis(20);
/// How often new descendants are noted.
pub(crate) const LOOK: Duration = Duration::from_millis(700);

pub(crate) enum Said {
    Line(Vec<u8>),
    Errors(Vec<u8>),
    /// The end of standard output, or of standard error.
    Closed {
        answers: bool,
    },
    /// A command waits for a kept-open tool's thread.
    Ring,
}

/// Ends the processes also when the event callback panics.
struct Running {
    child: Child,
    tree: Option<Tree>,
    grace: Duration,
    ended: bool,
}

impl Running {
    fn end(&mut self) {
        if !self.ended
            && let Some(tree) = &mut self.tree
        {
            self.ended = true;
            tree.end(Some(&mut self.child), self.grace);
        }
    }

    /// Lets go of a tool that has left by itself: what it started goes on. Answers with that,
    /// if there is any.
    fn leave(&mut self) -> Option<Tree> {
        let mut tree = self.tree.take()?;
        self.ended = true;
        let _ = self.child.wait();
        (!tree.look().is_empty()).then_some(tree)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end();
    }
}

struct Reading {
    said: Receiver<Said>,
    open: u8,
    /// Standard output is closed.
    silent: bool,
    errors: Vec<u8>,
}

impl Reading {
    fn take(&mut self, said: Said, adapter: &mut Adapter, events: &dyn Fn(RunEvent)) {
        match said {
            Said::Line(line) => {
                adapter.line(&String::from_utf8_lossy(&line));
                adapter.events().for_each(events);
            }
            Said::Errors(chunk) => {
                self.errors.extend(chunk);
                let extra = self.errors.len().saturating_sub(STDERR_KEPT);
                self.errors.drain(..extra);
            }
            Said::Closed { answers } => {
                self.open = self.open.saturating_sub(1);
                self.silent |= answers;
            }
            Said::Ring => {}
        }
    }

    fn drain(&mut self, adapter: &mut Adapter, events: &dyn Fn(RunEvent)) {
        let end = Instant::now() + DRAIN;
        // By the clock: something that escaped could go on writing.
        while self.open > 0 && Instant::now() < end {
            let left = end.saturating_duration_since(Instant::now());
            match self.said.recv_timeout(left) {
                Ok(said) => self.take(said, adapter, events),
                Err(_) => return,
            }
        }
    }
}

/// Reports exactly one `ended`, whatever goes wrong: a place in the queue is freed only by it.
pub(crate) fn run(
    config: &Config,
    request: &RunRequest,
    stop: &AtomicBool,
    left: &Mutex<Option<Tree>>,
    sink: &dyn Fn(RunEvent),
) {
    let ended = Cell::new(false);
    let events = |event: RunEvent| {
        ended.set(ended.get() || matches!(event, RunEvent::Ended { .. }));
        sink(event);
    };
    let ran = catch_unwind(AssertUnwindSafe(|| {
        let mut adapter = Adapter::new(request);
        let mut stderr = String::new();
        let end = match go(config, request, stop, left, &mut adapter, &events) {
            Ok((end, errors)) => {
                stderr = errors;
                end
            }
            Err(reason) => End::NotStarted(reason),
        };
        adapter.finish(&end, &stderr);
        adapter.events().for_each(&events);
    }));
    // A panic, ours or the listener's. The processes went as it unwound.
    if ran.is_err() && !ended.get() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            events(RunEvent::Ended {
                outcome: Ending::Failed,
                reason: Some("Lemnos could not follow the run.".into()),
            });
        }));
    }
}

fn go(
    config: &Config,
    request: &RunRequest,
    stop: &AtomicBool,
    left: &Mutex<Option<Tree>>,
    adapter: &mut Adapter,
    events: &dyn Fn(RunEvent),
) -> Result<(End, String), String> {
    let call = command::call(config, request)?;
    // What the session had used before this run is read before the tool adds to it.
    adapter.before(&call.codex_home);
    if stop.load(Ordering::SeqCst) {
        return Ok((End::Stopped, String::new()));
    }
    let mut child = Command::new(&call.program)
        .args(&call.args)
        .env_clear()
        .envs(call.env.iter().map(|(name, value)| (name, value)))
        .current_dir(&call.folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|_| "The tool could not be started.".to_owned())?;

    let (say, said) = mpsc::channel();
    if let Some(mut stdin) = child.stdin.take() {
        let prompt = request.prompt.clone();
        // On its own thread: a tool may print a lot before it reads, or never read.
        thread::spawn(move || stdin.write_all(prompt.as_bytes()));
    }
    let mut open = 0;
    if let Some(stdout) = child.stdout.take() {
        open += 1;
        read_lines(stdout, say.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        open += 1;
        read_errors(stderr, say);
    }
    let mut reading = Reading {
        said,
        open,
        silent: false,
        errors: Vec::new(),
    };
    let tree = Tree::of(&child);
    let mut told = 0;
    let mut tell = |tree: &Tree| {
        let processes = tree.seen();
        if processes.len() > told {
            told = processes.len();
            events(RunEvent::Processes { processes });
        }
    };
    let mut running = Running {
        child,
        tree: Some(tree),
        grace: config.grace,
        ended: false,
    };
    if let Some(tree) = &running.tree {
        tell(tree);
    }

    let mut looked = Instant::now();
    let mut silent_since = None;
    let end = loop {
        match reading.said.recv_timeout(TICK) {
            Ok(said) => reading.take(said, adapter, events),
            Err(RecvTimeoutError::Disconnected) => thread::sleep(TICK),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if stop.load(Ordering::SeqCst) {
            break End::Stopped;
        }
        match running.child.try_wait() {
            Ok(Some(status)) => break End::Exited(status.code()),
            Ok(None) => {}
            Err(_) => break End::Exited(None),
        }
        // Nothing more can come from it, and it does not leave.
        if reading.silent
            && silent_since.get_or_insert_with(Instant::now).elapsed() > config.grace * 3
        {
            break End::Hung;
        }
        if looked.elapsed() >= LOOK {
            if let Some(tree) = &mut running.tree {
                tree.look();
                tell(tree);
            }
            looked = Instant::now();
        }
    };
    if matches!(end, End::Exited(_)) {
        // By the clock: what it left may hold the pipes open for good.
        reading.drain(adapter, events);
        if let Some(mut tree) = running.leave() {
            let mut left = left.lock().unwrap_or_else(PoisonError::into_inner);
            if stop.load(Ordering::SeqCst) {
                tree.end(None, config.grace);
            } else {
                *left = Some(tree);
            }
        }
    } else {
        // Stopped or hung: everything it started goes.
        running.end();
        // Something may still hold a pipe; its reader is left behind.
        reading.drain(adapter, events);
    }
    let errors = String::from_utf8_lossy(&reading.errors).into_owned();
    Ok((end, errors))
}

/// Reads to the end even when nobody listens any more: a process left running must not be hit
/// by a closed pipe.
pub(crate) fn read_lines(mut pipe: impl Read + Send + 'static, say: Sender<Said>) {
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        let mut line = Vec::new();
        let mut too_long = false;
        let mut heard = true;
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            if !heard {
                continue;
            }
            for part in chunk[..read].split_inclusive(|byte| *byte == b'\n') {
                let (text, ends) = match part.strip_suffix(b"\n") {
                    Some(text) => (text, true),
                    None => (part, false),
                };
                if too_long || line.len() + text.len() > LINE_LIMIT {
                    too_long = true;
                    line.clear();
                } else {
                    line.extend_from_slice(text);
                }
                if ends {
                    too_long = false;
                    heard &= say.send(Said::Line(std::mem::take(&mut line))).is_ok();
                }
            }
        }
        if !line.is_empty() {
            let _ = say.send(Said::Line(line));
        }
        let _ = say.send(Said::Closed { answers: true });
    });
}

pub(crate) fn read_errors(mut pipe: impl Read + Send + 'static, say: Sender<Said>) {
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        let mut heard = true;
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            heard = heard && say.send(Said::Errors(chunk[..read].to_vec())).is_ok();
        }
        let _ = say.send(Said::Closed { answers: false });
    });
}
