//! What a run has said so far, and how it ends. Each harness has one reader of its lines; a line
//! that is unknown or damaged is passed over.

mod claude;
mod codex;
mod codex_log;
mod command_code;
mod ending;

use std::path::Path;

use serde_json::Value;

use crate::{Ending, Harness, RunEvent, RunRequest, StepKind, StepReport, StepState, Usage};

/// The longest text a step keeps of one thing; the end is what matters.
const KEPT: usize = 32 * 1024;

pub(crate) const fn name(harness: Harness) -> &'static str {
    match harness {
        Harness::Claude => "Claude",
        Harness::Codex => "Codex",
        Harness::CommandCode => "Command Code",
        Harness::Address => "The address",
    }
}

/// How the process went.
pub(crate) enum End {
    NotStarted(String),
    Stopped,
    /// It closed its output and would not leave.
    Hung,
    /// The code is absent when a signal ended it.
    Exited(Option<i32>),
}

/// The plan allows no more.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limit {
    /// When it does again, in Unix milliseconds, if the tool said.
    pub resets_at: Option<i64>,
}

/// What every harness's reader adds to.
#[derive(Debug, Default)]
// Four separate facts, not one state.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Log {
    out: Vec<RunEvent>,
    steps: Vec<StepReport>,
    usage: Option<Usage>,
    /// The model asked for, then the one the harness named.
    model: Option<String>,
    said_session: bool,
    said_model: bool,
    /// The harness said the session to resume is not there.
    pub missing: bool,
    /// The harness said it finished well.
    pub done: bool,
    pub failed: bool,
    pub limit: Option<Limit>,
    /// The words of its errors.
    pub errors: Vec<String>,
}

impl Log {
    pub fn session(&mut self, id: Option<&str>) {
        if let Some(id) = id.filter(|_| !self.said_session) {
            self.said_session = true;
            self.out.push(RunEvent::Session { id: id.into() });
        }
    }

    pub fn model(&mut self, model: Option<&str>) {
        let Some(model) = model.filter(|m| !m.is_empty() && !m.starts_with('<')) else {
            return;
        };
        if !self.said_model || self.model.as_deref() != Some(model) {
            self.said_model = true;
            self.model = Some(model.into());
            self.out.push(RunEvent::Model {
                model: model.into(),
            });
        }
    }

    pub fn model_name(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub fn text(&mut self, text: &str) {
        if !text.is_empty() {
            self.out.push(RunEvent::Text { text: text.into() });
        }
    }

    pub fn answer(&mut self, text: &str) {
        if !text.trim().is_empty() {
            self.out.push(RunEvent::Answer { text: text.into() });
        }
    }

    pub fn begin(&mut self, mut step: StepReport) {
        clip_step(&mut step);
        match self.steps.iter_mut().find(|s| s.key == step.key) {
            Some(known) if *known == step => return,
            Some(known) => *known = step.clone(),
            None => self.steps.push(step.clone()),
        }
        self.out.push(RunEvent::Step { step });
    }

    pub fn step(&self, key: &str) -> Option<StepReport> {
        self.steps.iter().find(|s| s.key == key).cloned()
    }

    /// Changes a step that was begun.
    pub fn update(&mut self, key: &str, change: impl FnOnce(&mut StepReport)) {
        if let Some(mut step) = self.step(key) {
            change(&mut step);
            self.begin(step);
        }
    }

    pub fn usage(&mut self, usage: Usage) {
        if self.usage != Some(usage) {
            self.usage = Some(usage);
            self.out.push(RunEvent::Usage { usage });
        }
    }
}

/// The end of a long text.
fn clip(text: &mut String) {
    if text.len() > KEPT {
        let mut from = text.len() - KEPT;
        while !text.is_char_boundary(from) {
            from += 1;
        }
        *text = format!("…{}", &text[from..]);
    }
}

fn clip_step(step: &mut StepReport) {
    let diffs = step
        .files
        .iter_mut()
        .flatten()
        .filter_map(|f| f.diff.as_mut());
    [&mut step.output, &mut step.thinking, &mut step.command]
        .into_iter()
        .flatten()
        .chain(diffs)
        .for_each(clip);
}

/// A step's short name: the tool and what it was used on.
fn label(tool: &str, target: Option<&str>) -> String {
    let target = target.and_then(|t| t.lines().next()).unwrap_or_default();
    let target: String = target.chars().take(120).collect();
    if target.is_empty() {
        tool.into()
    } else if tool.is_empty() {
        target
    } else {
        format!("{tool} {target}")
    }
}

fn str_of<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value[name].as_str()
}

fn count(value: &Value, name: &str) -> u64 {
    value[name].as_u64().unwrap_or(0)
}

#[derive(Debug)]
enum Reader {
    Claude(claude::Claude),
    Codex(codex::Codex),
    CommandCode(command_code::CommandCode),
    None,
}

#[derive(Debug)]
pub(crate) struct Adapter {
    harness: Harness,
    resumed: bool,
    reader: Reader,
    log: Log,
}

impl Adapter {
    pub fn new(request: &RunRequest) -> Self {
        let harness = request.profile.harness;
        let resumed = request.session.is_some();
        let reader = match harness {
            Harness::Claude => Reader::Claude(claude::Claude::new(resumed)),
            Harness::Codex => Reader::Codex(codex::Codex::new(request.session.clone())),
            Harness::CommandCode => Reader::CommandCode(command_code::CommandCode::default()),
            Harness::Address => Reader::None,
        };
        let log = Log {
            model: request.model.clone(),
            ..Log::default()
        };
        Self {
            harness,
            resumed,
            reader,
            log,
        }
    }

    pub fn before(&mut self, codex_home: &Path) {
        if let Reader::Codex(codex) = &mut self.reader {
            codex.before(codex_home);
        }
    }

    pub fn line(&mut self, line: &str) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        match &mut self.reader {
            Reader::Claude(reader) => reader.read(&event, &mut self.log),
            Reader::Codex(reader) => reader.read(&event, &mut self.log),
            Reader::CommandCode(reader) => reader.read(&event, &mut self.log),
            Reader::None => {}
        }
    }

    pub fn events(&mut self) -> impl Iterator<Item = RunEvent> {
        std::mem::take(&mut self.log.out).into_iter()
    }

    /// Closes what is open and says, once, how the run ended.
    pub fn finish(&mut self, end: &End, stderr: &str) {
        // Only a tool that began a session has added to it: the log of a resumed one says
        // nothing about a run that did not.
        if let Reader::Codex(codex) = &mut self.reader
            && self.log.said_session
        {
            codex.finish(&mut self.log);
        }
        let ending = ending::of(self.harness, &self.log, end, stderr);
        let open: Vec<_> = self
            .log
            .steps
            .iter()
            .filter(|s| s.state == StepState::Working)
            .map(|s| s.key.clone())
            .collect();
        let why = if matches!(end, End::Stopped) {
            "Stopped."
        } else {
            "The run ended first."
        };
        // Codex leaves a command in the background at work when its turn ends.
        let runs_on = self.harness == Harness::Codex && ending.outcome == Ending::Done;
        for key in open {
            self.log.update(&key, |step| {
                if runs_on && step.kind == StepKind::Run {
                    step.state = StepState::Done;
                    step.reason = Some("Still running".into());
                    return;
                }
                step.state = StepState::Failed;
                step.reason = Some(why.into());
            });
        }
        if self.resumed
            && !self.log.said_session
            && ending.outcome == Ending::Failed
            && (self.log.missing || ending::missing_session(self.harness, &self.log, stderr))
        {
            self.log.out.push(RunEvent::SessionMissing);
        }
        if let Some(Limit { resets_at }) = ending.limit {
            self.log.out.push(RunEvent::Limit { resets_at });
        }
        self.log.out.push(RunEvent::Ended {
            outcome: ending.outcome,
            reason: ending.reason,
        });
    }
}
