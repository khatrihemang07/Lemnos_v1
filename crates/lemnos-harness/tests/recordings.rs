//! What each harness printed in real runs (stripped of anything private), replayed.

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use lemnos_harness::{Ending, Harness, RunEvent, StepKind, StepState};
use support::*;

macro_rules! recording {
    ($name:literal) => {
        include_str!(concat!("fixtures/", $name, ".jsonl"))
    };
}

fn near(found: Option<f64>, expected: f64) {
    let found = found.expect("a price");
    assert!((found - expected).abs() < 1e-9, "{found} not {expected}");
}

#[test]
fn claude_reports_steps_answer_and_its_own_bill() {
    let events = World::new().replay(Harness::Claude, recording!("claude_work"));
    assert_eq!(session(&events), Some("session-1"));
    assert!(events.contains(&RunEvent::Model {
        model: "claude-sonnet-5-6".into()
    }));
    assert_eq!(ended(&events), (Ending::Done, None));
    assert!(
        answers(&events)
            .last()
            .unwrap()
            .starts_with("I fixed `price.py`")
    );
    assert!(events.iter().any(|e| matches!(e, RunEvent::Text { .. })));
    let steps = steps(&events);
    assert!(steps.iter().all(|s| s.state != StepState::Working));
    for kind in [
        StepKind::Read,
        StepKind::Change,
        StepKind::Run,
        StepKind::Web,
        StepKind::Plan,
    ] {
        assert!(steps.iter().any(|s| s.kind == kind), "{kind:?}");
    }
    let blocked = steps
        .iter()
        .find(|s| s.state == StepState::Blocked)
        .unwrap();
    assert!(
        blocked
            .reason
            .as_deref()
            .unwrap()
            .contains("requires approval")
    );
    let edit = steps.iter().find(|s| s.label.starts_with("Edit")).unwrap();
    let file = &edit.files.as_ref().unwrap()[0];
    assert_eq!(
        (file.path.as_str(), file.added, file.removed),
        ("/work/price.py", Some(1), Some(1))
    );
    assert!(
        file.diff
            .as_ref()
            .unwrap()
            .contains("+    return round(sum(items) * 1.2, 1)")
    );
    let web = steps.iter().find(|s| s.kind == StepKind::Web).unwrap();
    assert_eq!(
        web.links.as_ref().unwrap()[0].url,
        "https://www.python.org/downloads/"
    );
    let usage = usage(&events).unwrap();
    near(usage.usd, 0.151_165);
    assert!(!usage.estimated);
    assert!(limits(&events).is_empty());
}

#[test]
fn claude_helper_steps_hang_under_the_helper() {
    let events = World::new().replay(Harness::Claude, recording!("claude_helper"));
    let steps = steps(&events);
    let helper = steps.iter().find(|s| s.kind == StepKind::Helper).unwrap();
    assert_eq!(helper.state, StepState::Done);
    let inner: Vec<_> = steps
        .iter()
        .filter(|s| s.parent.as_ref() == Some(&helper.key))
        .collect();
    assert_eq!(inner.len(), 5);
    assert!(inner.iter().any(|s| s.state == StepState::Blocked));
    assert_eq!(answers(&events).len(), 1);
    // The whole session's tokens, the helper's included.
    assert_eq!(usage(&events).unwrap().cache_read, 140_694);
}

#[test]
fn a_resumed_claude_run_counts_only_itself() {
    let world = World::new();
    world.prints("claude", recording!("claude_resume"), 0);
    let mut request = world.request(Harness::Claude);
    request.session = Some("session-1".into());
    let usage = usage(&world.run(request)).unwrap();
    assert_eq!(
        (
            usage.input,
            usage.cache_read,
            usage.cache_write,
            usage.output
        ),
        (2, 25_209, 1_465, 4)
    );
    assert!(usage.estimated);
    assert!(usage.usd.unwrap() < 0.001, "{usage:?}");
}

#[test]
fn codex_reports_steps_and_an_estimate() {
    let world = World::new();
    world.prints("codex", recording!("codex_work"), 0);
    let mut request = world.request(Harness::Codex);
    request.model = Some("gpt-6-luna".into());
    let events = world.run(request);
    assert_eq!(session(&events), Some("thread-1"));
    assert_eq!(ended(&events).0, Ending::Done);
    assert_eq!(answers(&events).len(), 8);
    let steps = steps(&events);
    assert_eq!(steps.len(), 7);
    let run = steps.iter().find(|s| s.kind == StepKind::Run).unwrap();
    assert_eq!(run.exit_code, Some(0));
    assert!(run.output.as_ref().unwrap().contains("20% tax"));
    assert!(
        steps
            .iter()
            .any(|s| s.state == StepState::Failed && s.exit_code == Some(1))
            || steps.iter().all(|s| s.state == StepState::Done)
    );
    let change = steps.iter().find(|s| s.kind == StepKind::Change).unwrap();
    assert_eq!(change.files.as_ref().unwrap()[0].path, "/work/price.py");
    let web = steps.iter().find(|s| s.kind == StepKind::Web).unwrap();
    assert_eq!(web.links.as_ref().unwrap().len(), 1);
    let usage = usage(&events).unwrap();
    assert_eq!(
        (usage.input, usage.cache_read, usage.output),
        (11_131, 135_662, 902)
    );
    near(
        usage.usd,
        (11_131.0 * 0.1 + 135_662.0 * 0.01 + 902.0 * 0.5) / 1e6,
    );
    assert!(usage.estimated);
}

#[test]
fn an_unknown_model_has_no_dollars() {
    let world = World::new();
    world.prints("codex", recording!("codex_first"), 0);
    let mut request = world.request(Harness::Codex);
    request.model = Some("made-up-9".into());
    let usage = usage(&world.run(request)).unwrap();
    assert_eq!((usage.usd, usage.estimated), (None, false));
}

/// A line of Codex's session log with the thread's totals so far.
fn totals(input: u64, cached: u64, output: u64) -> String {
    format!(
        r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":0,"output_tokens":{output}}}}},"rate_limits":null}}}}"#
    )
}

/// Codex counts a whole session; its log says where the run began.
#[test]
fn a_resumed_codex_run_counts_only_itself() {
    let world = World::new();
    let logs = world.path("home/.codex/sessions/2026/12/31");
    std::fs::create_dir_all(&logs).unwrap();
    let log = logs.join("rollout-2026-12-31T00-00-00-thread-1.jsonl");
    let context = r#"{"type":"turn_context","payload":{"model":"gpt-6-luna"}}"#;
    std::fs::write(
        &log,
        format!("{context}\n{}\n", totals(66_771, 61_111, 132)),
    )
    .unwrap();
    let out = world.path("out");
    std::fs::write(&out, recording!("codex_resume")).unwrap();
    world.tool(
        "codex",
        &format!(
            "cat >/dev/null\necho '{}' >> '{}'\ncat '{}'",
            totals(83_609, 77_895, 138),
            log.display(),
            out.display()
        ),
    );
    let mut request = world.request(Harness::Codex);
    request.session = Some("thread-1".into());
    let events = world.run(request.clone());
    let used = usage(&events).unwrap();
    assert_eq!((used.input, used.cache_read, used.output), (54, 16_784, 6));
    assert!(used.usd.is_some());
    assert!(events.contains(&RunEvent::Model {
        model: "gpt-6-luna".into()
    }));

    // Without the log there is no telling what this run used.
    std::fs::remove_file(&log).unwrap();
    world.prints("codex", recording!("codex_resume"), 0);
    assert_eq!(usage(&world.run(request)), None);
}

/// A run cut off in the middle of a command: the step is closed and the run did not finish.
#[test]
fn a_cut_off_codex_run_closes_its_steps() {
    let events = World::new().replay(Harness::Codex, recording!("codex_stop"));
    assert_eq!(ended(&events).0, Ending::Failed);
    let steps = steps(&events);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].state, StepState::Failed);
    assert_eq!(steps[0].command.as_deref(), Some("/bin/zsh -lc 'sleep 41'"));
}

#[test]
fn command_code_reports_blocked_steps_and_an_estimate() {
    let events = World::new().replay(Harness::CommandCode, recording!("command_code_work"));
    assert_eq!(session(&events), Some("session-1"));
    assert!(events.contains(&RunEvent::Model {
        model: "deepseek/deepseek-v4.1-flash".into()
    }));
    let steps = steps(&events);
    let blocked: Vec<_> = steps
        .iter()
        .filter(|s| s.state == StepState::Blocked)
        .collect();
    assert_eq!(blocked.len(), 5);
    assert!(
        blocked[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("requires permissions")
    );
    assert!(blocked.iter().all(|s| s.files.is_none()));
    assert!(
        steps
            .iter()
            .any(|s| s.kind == StepKind::Think && s.thinking.is_some())
    );
    assert!(
        steps
            .iter()
            .any(|s| s.kind == StepKind::Web && s.links.is_some())
    );
    assert!(steps.iter().all(|s| s.state != StepState::Working));
    let usage = usage(&events).unwrap();
    assert!(usage.estimated && usage.usd.unwrap() > 0.0);
}

#[test]
fn command_code_names_the_files_it_wrote() {
    let events = World::new().replay(Harness::CommandCode, recording!("command_code_first"));
    assert_eq!(ended(&events).0, Ending::Done);
    let change = steps(&events)
        .into_iter()
        .find(|s| s.kind == StepKind::Change)
        .unwrap();
    assert_eq!(change.files.unwrap()[0].path, "/work/note.txt");
    let usage = usage(&events).unwrap();
    assert_eq!(
        (usage.input, usage.cache_read, usage.output),
        (20_726, 40_704, 291)
    );
}

/// Its own "Blocked:" refusal, then a run that was cut off with a command in the background.
#[test]
fn a_cut_off_command_code_run_keeps_what_it_used() {
    let events = World::new().replay(Harness::CommandCode, recording!("command_code_stop"));
    assert_eq!(ended(&events).0, Ending::Failed);
    assert!(steps(&events).iter().any(|s| s.state == StepState::Blocked));
    assert!(steps(&events).iter().all(|s| s.state != StepState::Working));
    assert!(usage(&events).unwrap().input > 0);
}

#[test]
fn every_first_resume_and_stopped_recording_ends_once() {
    for (harness, recording) in [
        (Harness::Claude, recording!("claude_first")),
        (Harness::Claude, recording!("claude_stop")),
        (Harness::Codex, recording!("codex_resume")),
        (Harness::CommandCode, recording!("command_code_resume")),
    ] {
        let events = World::new().replay(harness, recording);
        assert!(session(&events).is_some());
    }
}

/// Damaged, unknown and half-written lines are passed over.
#[test]
fn what_cannot_be_read_is_skipped() {
    for (harness, recording) in [
        (Harness::Claude, recording!("claude_first")),
        (Harness::Codex, recording!("codex_first")),
        (Harness::CommandCode, recording!("command_code_first")),
    ] {
        let clean = World::new().replay(harness, recording);
        let mut noisy = String::from(
            "not json\n\n[1,2]\n7\n{\"type\":\"new_thing\",\"event\":{\"type\":\"new\"},\"item\":{}}\n",
        );
        for line in recording.lines() {
            noisy.push_str(&line[..line.len() / 2]);
            noisy.push('\n');
            noisy.push_str(line);
            noisy.push('\n');
        }
        noisy.push_str("{\"type\":\"resu");
        let read = World::new().replay(harness, &noisy);
        assert_eq!(ended(&read), ended(&clean));
        assert_eq!(steps(&read), steps(&clean));
    }
}
