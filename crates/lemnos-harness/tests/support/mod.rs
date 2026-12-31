//! Fake tools: shell scripts under the harnesses' names, run through the public `Runner`.

#![allow(dead_code, missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use lemnos_harness::{
    Ending, Harness, Harnesses, ProfileAccess, RunEvent, RunHandle, RunRequest, Runner, StepReport,
    Usage,
};

pub struct World {
    pub dir: tempfile::TempDir,
}

impl World {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["bin", "work", "home"] {
            fs::create_dir(dir.path().join(sub)).unwrap();
        }
        Self { dir }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// A tool under `program` that runs `script`.
    pub fn tool(&self, program: &str, script: &str) {
        let file = self.path("bin").join(program);
        fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A tool that prints `lines` and leaves with `code`.
    pub fn prints(&self, program: &str, lines: &str, code: i32) {
        let file = self.path(&format!("{program}.out"));
        fs::write(&file, lines).unwrap();
        self.tool(
            program,
            &format!("cat >/dev/null\ncat '{}'\nexit {code}", file.display()),
        );
    }

    pub fn harnesses(&self) -> Harnesses {
        self.harnesses_with(&[])
    }

    pub fn harnesses_with(&self, inherited: &[(&str, &str)]) -> Harnesses {
        let environment = inherited
            .iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        Harnesses::with(
            vec![self.path("bin"), "/bin".into(), "/usr/bin".into()],
            environment,
            self.path("home"),
        )
        .grace(Duration::from_millis(600))
    }

    pub fn request(&self, harness: Harness) -> RunRequest {
        RunRequest {
            profile: ProfileAccess {
                harness,
                ..ProfileAccess::default()
            },
            folder: self.path("work").display().to_string(),
            prompt: "Do it.".into(),
            ..RunRequest::default()
        }
    }

    pub fn run(&self, request: RunRequest) -> Vec<RunEvent> {
        collect(&self.harnesses(), request)
    }

    /// Replays a recording.
    pub fn replay(&self, harness: Harness, recording: &str) -> Vec<RunEvent> {
        self.prints(program(harness), recording, 0);
        self.run(self.request(harness))
    }
}

pub const fn program(harness: Harness) -> &'static str {
    match harness {
        Harness::Codex => "codex",
        Harness::CommandCode => "command-code",
        _ => "claude",
    }
}

pub fn start(
    runner: &dyn Runner,
    request: RunRequest,
) -> (Box<dyn RunHandle>, mpsc::Receiver<RunEvent>) {
    let (send, events) = mpsc::channel();
    let handle = runner.start(
        request,
        // Which processes there are is its own test's business.
        Box::new(move |event| {
            if !matches!(event, RunEvent::Processes { .. }) {
                let _ = send.send(event);
            }
        }),
    );
    (handle, events)
}

/// Every event of a run, checked to end exactly once, last.
pub fn collect(runner: &dyn Runner, request: RunRequest) -> Vec<RunEvent> {
    let (_handle, events) = start(runner, request);
    drain(&events)
}

pub fn drain(events: &mpsc::Receiver<RunEvent>) -> Vec<RunEvent> {
    let mut all = Vec::new();
    loop {
        match events.recv_timeout(Duration::from_mins(3)) {
            Ok(event) => all.push(event),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("the run did not end: {all:?}"),
        }
    }
    let ends = all
        .iter()
        .filter(|e| matches!(e, RunEvent::Ended { .. }))
        .count();
    assert_eq!(ends, 1, "{all:?}");
    assert!(
        matches!(all.last(), Some(RunEvent::Ended { .. })),
        "{all:?}"
    );
    all
}

pub fn ended(events: &[RunEvent]) -> (Ending, Option<String>) {
    match events.last() {
        Some(RunEvent::Ended { outcome, reason }) => (*outcome, reason.clone()),
        other => panic!("not ended: {other:?}"),
    }
}

/// Each step as it last stood, in the order begun.
pub fn steps(events: &[RunEvent]) -> Vec<StepReport> {
    let mut steps: Vec<StepReport> = Vec::new();
    for event in events {
        if let RunEvent::Step { step } = event {
            match steps.iter_mut().find(|s| s.key == step.key) {
                Some(known) => *known = step.clone(),
                None => steps.push(step.clone()),
            }
        }
    }
    steps
}

pub fn usage(events: &[RunEvent]) -> Option<Usage> {
    events.iter().rev().find_map(|e| match e {
        RunEvent::Usage { usage } => Some(*usage),
        _ => None,
    })
}

pub fn answers(events: &[RunEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|e| match e {
            RunEvent::Answer { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

pub fn limits(events: &[RunEvent]) -> Vec<Option<i64>> {
    events
        .iter()
        .filter_map(|e| match e {
            RunEvent::Limit { resets_at } => Some(*resets_at),
            _ => None,
        })
        .collect()
}

pub fn session(events: &[RunEvent]) -> Option<&str> {
    events.iter().find_map(|e| match e {
        RunEvent::Session { id } => Some(id.as_str()),
        _ => None,
    })
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
