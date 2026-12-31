//! The sample modules, driven through `api::dispatch`.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lemnos_core::{
    AiAccess, AiReport, AiRequest, AiRunner, AiStop, AiTarget, AiTool, Caller, Engine, ErrorCode,
    Platform, api,
};
use lemnos_sandbox::{Chats, SampleAi};
use serde_json::{Value, json};

fn open(dir: &Path) -> Engine {
    let ai = Arc::new(SampleAi::new(Duration::ZERO));
    lemnos_sandbox::engine(
        dir,
        Platform::Macos,
        "0.1.0",
        "Test Mac",
        ai,
        Chats::Invented,
    )
    .unwrap()
}

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

fn each<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v[key].as_str().unwrap())
        .collect()
}

fn chats(engine: &Engine) -> Value {
    call(
        engine,
        "module_query",
        json!({"module": "chat", "name": "list", "input": {}}),
    )
}

fn set_enabled(engine: &Engine, enabled: bool) {
    call(
        engine,
        "module_set_enabled",
        json!({"id": "chat", "enabled": enabled}),
    );
}

#[test]
fn first_launch_turns_on_every_module_and_only_then() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let modules = call(&engine, "modules_list", Value::Null);
    assert_eq!(each(&modules, "id"), ["chat"]);
    assert_eq!(each(&modules, "name"), ["Chat"]);
    assert_eq!(modules[0]["status"]["state"], "on");
    assert_eq!(call(&engine, "engine_info", Value::Null)["sandbox"], true);
    set_enabled(&engine, false);
    let again = open(dir.path());
    assert_eq!(
        call(&again, "modules_list", Value::Null)[0]["status"]["state"],
        "off"
    );
}

fn titled<'a>(list: &'a Value, start: &str) -> &'a Value {
    let rows = list.as_array().unwrap();
    rows.iter()
        .find(|row| row["title"].as_str().unwrap().starts_with(start))
        .unwrap_or_else(|| panic!("no chat {start}: {list}"))
}

fn until(engine: &Engine, ready: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let list = chats(engine);
        if ready(&list) {
            return list;
        }
        assert!(Instant::now() < end, "never: {list}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_invented_chats_show_every_state_and_answer_what_is_sent() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let list = until(&engine, |list| {
        !titled(list, "Watch the sample")["step"].is_null()
    });
    for (start, state) in [
        ("Tidy", "idle"),
        ("Fix the weather", "failed"),
        ("Rename the sample", "limited"),
        ("Draft", "limited"),
        ("Sort", "waiting"),
        ("Index", "stopped"),
        ("Convert", "interrupted"),
        ("Watch the sample", "working"),
        ("Write the invented", "queued"),
    ] {
        assert_eq!(titled(&list, start)["state"], state, "{start}");
    }
    assert!(titled(&list, "Rename the sample")["resetsAt"].is_null());
    assert!(titled(&list, "Draft")["resetsAt"].is_number());
    let send = |input: Value| {
        call(
            &engine,
            "module_act",
            json!({"module": "chat", "name": "send", "input": input}),
        )
    };
    // A working place is freed, so what is sent is answered.
    for start in ["Watch the sample", "Refactor"] {
        let chat = titled(&list, start)["id"].clone();
        call(
            &engine,
            "module_act",
            json!({"module": "chat", "name": "stop", "input": {"chat": chat}}),
        );
    }
    let chat = send(json!({"text": "Say hello"}))["message"].clone();
    until(&engine, |list| {
        let row = titled(list, "Say hello");
        row["id"] == chat && row["state"] == "idle" && row["latest"] != ""
    });
    let home = call(&engine, "home", Value::Null);
    assert_eq!(home["now"], json!({"date": "2026-12-26", "time": "10:20"}));
    engine.shutdown();
}

#[test]
fn bad_input_is_refused_without_failing_the_module() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    for (method, name) in [("module_query", "nothing"), ("module_act", "nothing")] {
        let params = json!({"module": "chat", "name": name, "input": null});
        let error = api::dispatch(&engine, &Caller::here(&engine), method, params).unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound, "{method}");
    }
    assert_eq!(
        call(&engine, "modules_list", Value::Null)[0]["status"]["state"],
        "on"
    );
}

#[test]
fn removing_data_leaves_the_module_able_to_start_again() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    call(&engine, "module_data_remove", json!({"id": "chat"}));
    set_enabled(&engine, true);
    assert_eq!(chats(&engine), json!([]));
}

#[test]
fn sample_activity_starts_afresh_with_the_samples() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    set_enabled(&engine, false);
    let entries = |engine: &Engine| call(engine, "activity_page", Value::Null)["entries"].clone();
    assert_eq!(entries(&engine).as_array().unwrap().len(), 1);
    drop(engine);
    assert_eq!(entries(&open(dir.path())), json!([]));
}

/// So that the Usage page, and its "no cost reported", can be tried.
#[test]
fn the_sample_ai_says_what_it_used_and_only_claude_what_it_cost() {
    let ask = |target: AiTarget| {
        let request = AiRequest::new(AiAccess::Answer, "reply", "Be brief.", "word ".repeat(400));
        let mut report = AiReport::default();
        let answer = SampleAi::new(Duration::ZERO)
            .run_reporting("c1", &target, &request, &AiStop::default(), &mut report)
            .unwrap();
        assert_eq!(answer.usage, report.usage);
        report
    };
    let tool = |tool| AiTarget::Tool {
        tool,
        model: None,
        token_file: None,
        config_folder: None,
    };
    for (target, costs) in [(tool(AiTool::Claude), true), (tool(AiTool::Codex), false)] {
        let report = ask(target);
        assert!(report.model.is_some() && report.version.is_some());
        let usage = report.usage.unwrap();
        let read = [
            usage.fresh_input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens,
        ];
        // About four characters to a token.
        let all: u64 = read.iter().map(|part| part.unwrap()).sum();
        assert_eq!(usage.input_tokens, Some(all));
        assert!((500..600).contains(&all), "{all}");
        assert!(usage.output_tokens.unwrap() > 0);
        assert_eq!(usage.usd.is_some(), costs);
    }
    let chosen = ask(AiTarget::Endpoint {
        address: "https://example.com/v1".into(),
        model: "sample-large".into(),
    });
    assert_eq!(chosen.model.as_deref(), Some("sample-large"));
    assert_eq!(chosen.usage.unwrap().usd, None);
}

#[test]
fn there_is_invented_ai_use_for_the_usage_page() {
    let dir = tempfile::tempdir().unwrap();
    let engine = open(dir.path());
    let month = call(&engine, "ai_usage", json!({"period": "month"}));
    let all = call(&engine, "ai_usage", json!({"period": "all"}));
    // Some forty days, so all time reaches into an earlier month.
    let days: std::collections::BTreeSet<&str> = each(&all["days"], "date").into_iter().collect();
    assert_eq!(days.len(), 40);
    assert_eq!(days.first(), Some(&"2026-11-17"));
    assert_eq!(days.last(), Some(&"2026-12-26"));
    let usd = |usage: &Value| usage["total"]["usd"].as_f64().unwrap();
    assert!(usd(&month) < usd(&all));
    assert!(month["total"]["usdWorkedOut"].as_f64().unwrap() > 0.0);
    assert!(month["total"]["noCost"].as_u64().unwrap() > 0);
    assert!(month["models"].as_array().unwrap().len() >= 5);
    assert!(month["connections"].as_array().unwrap().len() >= 4);
    assert_eq!(month["unpriced"], json!(["sample-local"]));
    let names: std::collections::BTreeSet<&str> =
        each(&month["rows"], "name").into_iter().collect();
    assert_eq!(names.into_iter().collect::<Vec<_>>(), ["Chat", "Lemnos"]);
    // Every purpose named is one the module has.
    for row in month["rows"].as_array().unwrap() {
        assert_ne!(row["purpose"], row["label"], "{row}");
    }
    // Opened again it starts afresh, not twice over.
    drop(engine);
    let engine = open(dir.path());
    assert_eq!(
        call(&engine, "ai_usage", json!({"period": "all"}))["total"],
        all["total"]
    );
}

/// Every model and account on show after the connections have been asked about.
fn settled(engine: &Engine) -> Value {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let view = call(engine, "ai_view", Value::Null);
        let accounts = view["connections"].as_array().unwrap();
        let asked = accounts.iter().filter(|c| c["account"].is_string()).count() == 2;
        if asked || Instant::now() > until {
            return view;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_apps_sandbox_shows_only_invented_ai_also_where_tools_cannot_run() {
    for platform in [Platform::Macos, Platform::Android] {
        let dir = tempfile::tempdir().unwrap();
        // As an earlier build left it, with what real tools said.
        std::fs::write(dir.path().join("ai-models.json"), "real-model").unwrap();
        let engine = lemnos_sandbox::invented(dir.path(), platform, "0.1.0", "Test").unwrap();
        lemnos_sandbox::start(&engine).unwrap();
        let view = settled(&engine);
        let of = |name: &str| {
            let all = view["connections"].as_array().unwrap();
            all.iter().find(|c| c["name"] == name).unwrap().clone()
        };
        assert_eq!(of("Claude")["account"], "sam@example.com");
        assert_eq!(of("Claude")["models"].as_array().unwrap().len(), 18);
        assert_eq!(of("Command Code")["models"], json!([]));
        let kept = std::fs::read_to_string(dir.path().join("ai-models.json")).unwrap_or_default();
        assert!(!kept.contains("real-model"));
    }
}
