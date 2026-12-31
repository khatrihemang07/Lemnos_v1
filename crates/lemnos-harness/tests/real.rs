//! The installed tools, signed in. Costs a little, so it is not run by itself:
//! `cargo test -p lemnos-harness --test real -- --ignored --nocapture`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::HashMap;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use lemnos_harness::{
    Ending, Harness, Harnesses, ProfileAccess, RunEvent, RunRequest, Runner, StepKind,
};
use support::*;

/// pid -> (parent, group, command line).
fn processes() -> HashMap<u32, (u32, u32, String)> {
    let out = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid=,command="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_ascii_whitespace();
            let pid = words.next()?.parse().ok()?;
            let parent = words.next()?.parse().ok()?;
            let group = words.next()?.parse().ok()?;
            Some((pid, (parent, group, words.collect::<Vec<_>>().join(" "))))
        })
        .collect()
}

/// The tool above `pid`: the ancestor that is this test's own child.
fn tool_above(all: &HashMap<u32, (u32, u32, String)>, mut pid: u32) -> Option<u32> {
    while let Some((parent, ..)) = all.get(&pid) {
        if *parent == std::process::id() {
            return Some(pid);
        }
        pid = *parent;
    }
    None
}

fn under(all: &HashMap<u32, (u32, u32, String)>, root: u32) -> Vec<u32> {
    all.keys()
        .copied()
        .filter(|&p| p != root && tool_above(all, p) == Some(root))
        .collect()
}

#[allow(clippy::too_many_lines)]
fn check(harness: Harness, model: Option<&str>, seconds: u32) {
    let harnesses = Harnesses::new();
    let folder = tempfile::tempdir().unwrap();
    let mut request = RunRequest {
        chat: String::new(),
        profile: ProfileAccess {
            harness,
            ..ProfileAccess::default()
        },
        model: model.map(Into::into),
        folder: folder.path().display().to_string(),
        session: None,
        prompt: "In the current folder only: create note.txt containing the word heron, run `cat note.txt`, then reply with one short sentence.".into(),
    };
    let first = collect(&harnesses, request.clone());
    println!(
        "{harness:?} first: {:?} usage {:?}",
        ended(&first),
        usage(&first)
    );
    for step in steps(&first) {
        println!(
            "{harness:?}   step {:?} {:?} files {}",
            step.kind,
            step.state,
            step.files.map_or(0, |f| f.len())
        );
    }
    assert_eq!(ended(&first).0, Ending::Done);
    assert!(folder.path().join("note.txt").exists());
    assert!(steps(&first).iter().any(|s| s.kind == StepKind::Run));
    request.session = session(&first).map(Into::into);
    assert!(request.session.is_some());

    request.prompt =
        "Without opening any file: which word did you put in note.txt? Reply with that word only."
            .into();
    let resumed = collect(&harnesses, request.clone());
    println!(
        "{harness:?} resume: {:?} usage {:?}",
        ended(&resumed),
        usage(&resumed)
    );
    assert_eq!(ended(&resumed).0, Ending::Done);
    assert!(
        answers(&resumed)
            .concat()
            .to_ascii_lowercase()
            .contains("heron")
    );

    request.prompt = format!(
        "Run the shell command `sleep {seconds}` and wait until it has finished, then reply with the word done."
    );
    let (handle, events) = start(&harnesses, request.clone());
    let wanted = format!("sleep {seconds}");
    let end = Instant::now() + Duration::from_secs(90);
    let (all, sleeper) = loop {
        let all = processes();
        let found = all
            .iter()
            .find(|(pid, p)| {
                p.2.ends_with(&wanted)
                    && p.2.starts_with("sleep")
                    && tool_above(&all, **pid).is_some()
            })
            .map(|(pid, _)| *pid);
        if let Some(pid) = found {
            break (all, pid);
        }
        assert!(Instant::now() < end, "{harness:?} never ran the command");
        thread::sleep(Duration::from_millis(300));
    };
    // Long enough for the run to have noted it.
    thread::sleep(Duration::from_secs(2));
    let tool = tool_above(&all, sleeper).unwrap();
    let below = under(&all, tool);
    let outside = below.iter().filter(|p| all[*p].1 != tool).count();
    println!(
        "{harness:?} before stop: {} descendants, {outside} outside the tool's group; the sleep is {}",
        below.len(),
        if all[&sleeper].1 == tool {
            "inside it"
        } else {
            "outside it"
        }
    );
    let began = Instant::now();
    handle.stop();
    handle.wait();
    let after = processes();
    let left: Vec<_> = below
        .iter()
        .chain([&tool])
        .filter(|p| after.get(*p).is_some_and(|now| now.2 == all[*p].2))
        .collect();
    let stopped = drain(&events);
    println!(
        "{harness:?} stopped in {:?}: {:?}, left alive {} (commands matching: {})",
        began.elapsed(),
        ended(&stopped),
        left.len(),
        after.values().filter(|p| p.2 == wanted).count()
    );
    assert!(left.is_empty());
    assert!(!after.values().any(|p| p.2 == wanted));
    assert_eq!(ended(&stopped).0, Ending::Stopped);

    request.prompt = "What command did I ask you to run in my previous message? Answer in one sentence and run nothing.".into();
    let afterwards = collect(&harnesses, request);
    println!(
        "{harness:?} after stop: {:?} usage {:?}",
        ended(&afterwards),
        usage(&afterwards)
    );
    assert_eq!(ended(&afterwards).0, Ending::Done);
    assert!(answers(&afterwards).concat().contains(&seconds.to_string()));
}

#[test]
#[ignore = "runs the real tools"]
fn the_installed_tools_run_resume_and_stop() {
    let all = [
        thread::spawn(|| check(Harness::Claude, Some("haiku"), 241)),
        thread::spawn(|| check(Harness::Codex, Some("gpt-6-luna"), 242)),
        thread::spawn(|| check(Harness::CommandCode, None, 243)),
    ];
    let failed: Vec<bool> = all.into_iter().map(|t| t.join().is_err()).collect();
    assert_eq!(failed, [false; 3], "claude, codex, command code");
}

/// A kept-open tool: a message in mid-work, then a second turn in the same process.
fn open_check(harness: Harness, model: &str) {
    let harnesses = Harnesses::new();
    let folder = tempfile::tempdir().unwrap();
    let mut request = RunRequest {
        chat: "real".into(),
        profile: ProfileAccess {
            harness,
            ..ProfileAccess::default()
        },
        model: Some(model.into()),
        folder: folder.path().display().to_string(),
        session: None,
        prompt: "Run the shell command `sleep 6; echo a` once, then reply with one short sentence."
            .into(),
    };
    let (send, events) = std::sync::mpsc::channel();
    let handle = harnesses.start(
        request.clone(),
        Box::new(move |event| drop(send.send(event))),
    );
    std::thread::sleep(std::time::Duration::from_secs(5));
    let said = handle.say("Also end your reply with the word PAPAYA.", "m1");
    let first: Vec<_> = events.iter().collect();
    println!("{harness:?} said {said}, took {}", took(&first));
    println!(
        "{harness:?} first: {:?} {:?} usage {:?} session {:?} steps {:?}",
        ended(&first),
        answers(&first),
        usage(&first),
        session(&first),
        steps(&first)
            .iter()
            .map(|s| (&s.label, s.state))
            .collect::<Vec<_>>()
    );
    let kept = harnesses.open_processes();
    request.session = session(&first).map(Into::into);
    request.prompt = "Which command did you run? Answer with the command alone.".into();
    let second = collect(&harnesses, request);
    println!(
        "{harness:?} second: {:?} {:?} usage {:?}",
        ended(&second),
        answers(&second),
        usage(&second)
    );
    let now = harnesses.open_processes();
    println!(
        "{harness:?} same process: {}",
        kept.first().and_then(|p| p.first()) == now.first().and_then(|p| p.first())
    );
    harnesses.close_all();
}

fn took(events: &[RunEvent]) -> bool {
    events.iter().any(|e| matches!(e, RunEvent::Took { .. }))
}

#[test]
#[ignore = "uses the plan"]
fn open_claude() {
    open_check(Harness::Claude, "haiku");
}

#[test]
#[ignore = "uses the plan"]
fn open_codex() {
    open_check(Harness::Codex, "gpt-6-luna");
}

#[test]
#[ignore = "uses the plan"]
fn open_command_code() {
    open_check(Harness::CommandCode, "deepseek/deepseek-v4-flash");
}
