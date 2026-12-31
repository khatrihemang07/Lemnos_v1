//! Failures, limits, and how each tool is called.

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{SystemTime, UNIX_EPOCH};

use lemnos_harness::{Ending, Harness, RunEvent};
use support::*;

const ALL: [Harness; 3] = [Harness::Claude, Harness::Codex, Harness::CommandCode];

fn reason(events: &[RunEvent]) -> String {
    let (outcome, reason) = ended(events);
    assert_eq!(outcome, Ending::Failed, "{events:?}");
    reason.unwrap()
}

#[test]
fn a_failure_before_any_output_is_only_an_end() {
    for harness in ALL {
        let world = World::new();
        let missing = world.run(world.request(harness));
        assert_eq!(missing.len(), 1);
        assert!(reason(&missing).contains("not installed"));

        world.tool(program(harness), "echo 'Error: not logged in' >&2; exit 1");
        let signed_out = world.run(world.request(harness));
        assert_eq!(signed_out.len(), 1, "{signed_out:?}");
        assert!(reason(&signed_out).contains("signed out"));

        world.tool(program(harness), "exit 9");
        assert!(reason(&world.run(world.request(harness))).contains("exit code 9"));

        let mut request = world.request(harness);
        request.folder = world.path("nowhere").display().to_string();
        assert!(reason(&world.run(request)).contains("folder"));
    }
}

#[test]
fn a_request_that_cannot_run_is_refused() {
    let world = World::new();
    world.tool("claude", "exit 0");
    let mut address = world.request(Harness::Address);
    address.profile.harness = Harness::Address;
    assert!(reason(&world.run(address)).contains("address"));
    let mut flag = world.request(Harness::Claude);
    flag.session = Some("--help".into());
    assert!(reason(&world.run(flag)).contains("session"));
    let mut token = world.request(Harness::Claude);
    token.profile.token_file = Some("~/none".into());
    assert!(reason(&world.run(token)).contains("token file"));
    let mut folder = world.request(Harness::CommandCode);
    world.tool("command-code", "exit 0");
    folder.profile.home = Some(world.path("home").display().to_string());
    assert!(reason(&world.run(folder)).contains("account folder"));
}

/// Unix milliseconds now.
fn now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

fn claude_limit(status: &str, overage: &str) -> String {
    format!(
        r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"{status}","resetsAt":1800000000,"overageStatus":"{overage}"}}}}
{{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit","usage":{{}},"modelUsage":{{}}}}
"#
    )
}

#[test]
fn claude_limits() {
    let events = World::new().replay(Harness::Claude, &claude_limit("rejected", "rejected"));
    assert_eq!(limits(&events), [Some(1_800_000_000_000)]);
    assert!(reason(&events).contains("plan limit"));
    assert!(answers(&events).is_empty());
    // Extra usage covers it, or it is only a warning: the refusal is something else.
    for (status, overage) in [
        ("rejected", "allowed"),
        ("allowed", "rejected"),
        ("allowed_warning", "rejected"),
    ] {
        let lines =
            claude_limit(status, overage).replace("You've hit your limit", "Something broke");
        assert!(
            limits(&World::new().replay(Harness::Claude, &lines)).is_empty(),
            "{status}"
        );
    }
    // No event, only the words.
    let words = r#"{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"result":"You've hit your session limit"}"#;
    assert_eq!(limits(&World::new().replay(Harness::Claude, words)), [None]);
}

fn codex_failed(message: &str) -> String {
    format!(
        "{{\"type\":\"thread.started\",\"thread_id\":\"thread-1\"}}\n{{\"type\":\"error\",\"message\":\"{message}\"}}\n{{\"type\":\"turn.failed\",\"error\":{{\"message\":\"{message}\"}}}}\n"
    )
}

#[test]
fn codex_limits() {
    use chrono::{Local, TimeZone};
    let dated = codex_failed(
        "You’ve hit your usage limit. Visit https://chatgpt.com/settings/usage to purchase more credits or try again at Jan 5th, 2027 3:45 PM.",
    );
    let events = World::new().replay(Harness::Codex, &dated);
    let expected = Local
        .with_ymd_and_hms(2027, 1, 5, 15, 45, 0)
        .unwrap()
        .timestamp_millis();
    assert_eq!(limits(&events), [Some(expected)]);
    assert!(reason(&events).contains("plan limit"));

    let today = World::new().replay(
        Harness::Codex,
        &codex_failed("You’ve hit your usage limit. Try again at 11:59 PM."),
    );
    let at = limits(&today)[0].unwrap();
    assert!(at + 60_000 > now() && at < now() + 25 * 3_600_000);

    // The session log gives the exact time.
    let world = World::new();
    let logs = world.path("home/.codex/sessions/2026/12/31");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("rollout-x-thread-1.jsonl"),
        r#"{"type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{"primary":{"used_percent":100.0,"resets_at":1800000111},"secondary":{"used_percent":40.0,"resets_at":1900000000}}}}"#,
    )
    .unwrap();
    let events = world.replay(
        Harness::Codex,
        &codex_failed("You’ve hit your usage limit."),
    );
    assert_eq!(limits(&events), [Some(1_800_000_111_000)]);
}

fn command_code_failed(error: &str) -> String {
    format!(
        r#"{{"type":"result","subtype":"error","usage":{{"inputTokens":0,"outputTokens":0}},"finalText":"","error":"{error}"}}"#
    )
}

#[test]
fn command_code_limits() {
    let world = World::new();
    world.prints(
        "command-code",
        &command_code_failed(
            "You've reached your 5-hour usage limit. Resets in 2h 3m (3:00 PM).\\nUpgrade.",
        ),
        5,
    );
    let before = now();
    let events = world.run(world.request(Harness::CommandCode));
    let at = limits(&events)[0].unwrap();
    assert!(at >= before + 123 * 60_000 && at <= now() + 123 * 60_000);
    assert!(reason(&events).contains("plan limit"));

    world.prints(
        "command-code",
        &command_code_failed("Insufficient credits. Add more."),
        10,
    );
    assert_eq!(
        limits(&world.run(world.request(Harness::CommandCode))),
        [None]
    );

    // Too many requests at once is not the plan running out.
    world.prints(
        "command-code",
        &command_code_failed("Rate limit exceeded. Please wait a moment and try again."),
        5,
    );
    let events = world.run(world.request(Harness::CommandCode));
    assert!(limits(&events).is_empty());
    assert!(reason(&events).contains("too many requests"));
}

/// The tool records how it was called.
fn recorder(world: &World, program: &str) {
    let dir = world.dir.path().display();
    world.tool(
        program,
        &format!("printf '%s\\n' \"$@\" >'{dir}/args'\ncat >'{dir}/stdin'\nenv >'{dir}/env'"),
    );
}

#[test]
fn the_prompt_goes_in_on_standard_input_and_sessions_resume() {
    for (harness, resume) in [
        (Harness::Claude, "--resume\nabc-1"),
        (Harness::Codex, "exec\nresume\n"),
        (Harness::CommandCode, "--session\nabc-1"),
    ] {
        let world = World::new();
        recorder(&world, program(harness));
        let mut request = world.request(harness);
        request.prompt = "Secret words $(x) --flag".into();
        request.session = Some("abc-1".into());
        request.model = Some("some-model".into());
        world.run(request);
        let args = read(&world.path("args"));
        assert!(!args.contains("Secret"), "{args}");
        assert!(args.contains(resume), "{args}");
        assert!(args.contains("some-model"));
        assert!(args.contains(match harness {
            Harness::Claude => "--dangerously-skip-permissions",
            Harness::Codex => "--dangerously-bypass-approvals-and-sandbox",
            _ => "--yolo",
        }));
        assert_eq!(read(&world.path("stdin")), "Secret words $(x) --flag");
    }
}

#[test]
fn a_parent_session_does_not_leak_and_profiles_set_their_own() {
    let inherited = [
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_SESSION_ID", "parent"),
        ("CLAUDE_CONFIG_DIR", "/parent"),
        ("AI_AGENT", "x"),
        ("CLAUDE_CODE_OAUTH_TOKEN", "parent-token"),
        ("ANTHROPIC_API_KEY", "parent-key"),
        ("CODEX_HOME", "/parent"),
        ("COMMAND_CODE_API_KEY", "parent-key"),
        ("KEPT", "yes"),
    ];
    let world = World::new();
    std::fs::write(world.path("home/token"), "made-up-token\n").unwrap();
    std::fs::create_dir(world.path("home/second")).unwrap();
    recorder(&world, "claude");
    let mut request = world.request(Harness::Claude);
    request.profile.token_file = Some("~/token".into());
    collect(&world.harnesses_with(&inherited), request);
    let env = read(&world.path("env"));
    for gone in [
        "CLAUDECODE=",
        "SESSION_ID",
        "/parent",
        "AI_AGENT",
        "parent-token",
        "parent-key",
    ] {
        assert!(!env.contains(gone), "{gone}");
    }
    for kept in ["KEPT=yes", "CLAUDE_CODE_OAUTH_TOKEN=made-up-token"] {
        assert!(env.contains(kept), "{kept}");
    }

    for (harness, variable) in [
        (Harness::Claude, "CLAUDE_CONFIG_DIR"),
        (Harness::Codex, "CODEX_HOME"),
    ] {
        recorder(&world, program(harness));
        let mut request = world.request(harness);
        request.profile.home = Some("~/second".into());
        collect(&world.harnesses_with(&inherited), request);
        let env = read(&world.path("env"));
        assert!(env.contains(&format!(
            "{variable}={}",
            world.path("home/second").display()
        )));
    }

    recorder(&world, "command-code");
    let mut request = world.request(Harness::CommandCode);
    request.profile.key = Some("made-up-key".into());
    assert!(!format!("{request:?}").contains("made-up-key"));
    collect(&world.harnesses_with(&inherited), request);
    let env = read(&world.path("env"));
    assert!(env.contains("COMMAND_CODE_API_KEY=made-up-key"), "{env}");
    recorder(&world, "codex");
    collect(
        &world.harnesses_with(&inherited),
        world.request(Harness::Codex),
    );
    let env = read(&world.path("env"));
    assert!(!env.contains("CODEX_HOME") && !env.contains("COMMAND_CODE_API_KEY"));
}

/// An account that cannot be honoured is never swapped for the main one.
#[test]
fn a_credential_the_harness_cannot_take_is_refused() {
    let world = World::new();
    std::fs::write(world.path("home/token"), "made-up-token").unwrap();
    for harness in [Harness::Codex, Harness::CommandCode] {
        let mut request = world.request(harness);
        request.profile.token_file = Some("~/token".into());
        assert!(reason(&world.run(request)).contains("token file"));
    }
    for harness in [Harness::Claude, Harness::Codex] {
        let mut request = world.request(harness);
        request.profile.key = Some("made-up-key".into());
        assert!(reason(&world.run(request)).contains("key"));
    }
}

#[test]
fn a_session_the_tool_no_longer_has_is_said_to_be_missing() {
    let claude = concat!(
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"s1","#,
        r#""errors":["No conversation found with session ID: s1"],"#,
        r#""startup_failure_reason":"resume_target_not_found","usage":{},"modelUsage":{}}"#,
    );
    let codex = "echo 'Error: thread/resume: thread/resume failed: no rollout found for thread id s1 \
                 (code -32600)' >&2; exit 1";
    let command_code = concat!(
        r#"{"type":"result","subtype":"error","usage":{},"#,
        r#""error":"Error: --session \"s1\" is neither an existing .jsonl transcript nor a known session-id prefix."}"#,
    );
    for harness in ALL {
        let world = World::new();
        match harness {
            Harness::Codex => world.tool("codex", codex),
            Harness::CommandCode => world.prints("command-code", command_code, 1),
            _ => world.prints("claude", claude, 1),
        }
        let mut request = world.request(harness);
        request.session = Some("s1".into());
        let events = world.run(request);
        assert!(events.contains(&RunEvent::SessionMissing), "{events:?}");
        assert_eq!(session(&events), None);
        assert_eq!(ended(&events).0, Ending::Failed);
        // A run that resumed nothing has no session to miss.
        let fresh = world.run(world.request(harness));
        assert!(!fresh.contains(&RunEvent::SessionMissing), "{fresh:?}");
    }
}
