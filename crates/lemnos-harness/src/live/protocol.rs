//! What a kept-open tool speaks. A protocol turns turns, messages and answers into lines for the
//! tool, and its lines into [`Signal`]s. It does no input or output itself.

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::{Answers, RunEvent, RunRequest};

/// An id never given before, in the shape Claude asks for of a message. Questions are named by
/// it too: a tool's own request ids start over with each process.
pub(super) fn uuid() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let low = time & 0xffff_ffff;
    format!(
        "{low:08x}-{:04x}-4000-8000-{n:012x}",
        std::process::id() & 0xffff
    )
}

pub(super) enum Signal {
    /// A line for the turn's adapter.
    Feed(String),
    /// An event as it stands.
    Event(Box<RunEvent>),
    /// The prompt is written to the tool: from now on it is never given to another.
    Handed,
    /// The tool has taken the turn up.
    Started,
    /// The tool began a turn by itself, between ours; why, in plain words.
    Woke(String),
    /// The turn is over. `pending`: a message given with `say` still waits for a turn of its own.
    Done { pending: bool },
    /// A message said cannot be withdrawn from the tool.
    Stuck,
    /// Whether tasks the tool started still run, as the tool says it; a helper in the
    /// background is no process.
    Background(bool),
    /// The turn cannot be begun, and the tool was not given the prompt.
    Failed,
}

#[derive(Default)]
pub(super) struct Out {
    pub lines: Vec<String>,
    pub signals: Vec<Signal>,
}

impl Out {
    pub fn send(&mut self, line: &Value) {
        self.lines.push(line.to_string());
    }

    pub fn signal(&mut self, signal: Signal) {
        self.signals.push(signal);
    }

    pub fn event(&mut self, event: RunEvent) {
        self.signal(Signal::Event(Box::new(event)));
    }

    pub fn feed(&mut self, line: &Value) {
        self.signal(Signal::Feed(line.to_string()));
    }
}

/// One tool process's side of one chat.
pub(super) trait Protocol: Send {
    /// Whether a message can be taken in during a turn.
    fn says(&self) -> bool;
    /// What goes to a tool just spawned.
    fn hello(&mut self, _out: &mut Out) {}
    fn turn(&mut self, request: &RunRequest, out: &mut Out);
    fn say(&mut self, text: &str, id: &str, out: &mut Out);
    fn interrupt(&mut self, out: &mut Out);
    /// Asks the tool to drop what was said and not yet taken up, if it can.
    fn withdraw(&mut self, _out: &mut Out) {}
    fn answer(&mut self, question: &str, answers: &Answers, out: &mut Out);
    fn line(&mut self, line: &str, out: &mut Out);
}
