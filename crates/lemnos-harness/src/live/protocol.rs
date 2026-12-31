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
    /// The tool has taken the turn up.
    Started,
    /// The turn is over. `pending`: a message given with `say` still waits for a turn of its own.
    Done { pending: bool },
    /// Whether tasks the tool started still run, as the tool says it; a helper in the
    /// background is no process.
    Background(bool),
    /// The turn cannot be begun.
    Failed,
}

#[derive(Default)]
pub(super) struct Out {
    pub lines: Vec<String>,
    /// With the chat each is for.
    pub signals: Vec<(String, Signal)>,
}

impl Out {
    pub fn send(&mut self, line: &Value) {
        self.lines.push(line.to_string());
    }

    pub fn signal(&mut self, chat: &str, signal: Signal) {
        self.signals.push((chat.into(), signal));
    }

    pub fn event(&mut self, chat: &str, event: RunEvent) {
        self.signal(chat, Signal::Event(Box::new(event)));
    }

    pub fn feed(&mut self, chat: &str, line: &Value) {
        self.signal(chat, Signal::Feed(line.to_string()));
    }
}

pub(super) trait Protocol: Send {
    /// Whether a message can be taken in during a turn.
    fn says(&self) -> bool;
    /// What goes to a tool just spawned.
    fn hello(&mut self, _out: &mut Out) {}
    fn turn(&mut self, chat: &str, request: &RunRequest, out: &mut Out);
    fn say(&mut self, chat: &str, text: &str, id: &str, out: &mut Out);
    fn interrupt(&mut self, chat: &str, out: &mut Out);
    fn answer(&mut self, chat: &str, question: &str, answers: &Answers, out: &mut Out);
    fn line(&mut self, line: &str, out: &mut Out);
    /// The chat's place in the tool is given up.
    fn leave(&mut self, _chat: &str, _out: &mut Out) {}
}
