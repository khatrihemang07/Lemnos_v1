//! One chat with the real Claude, through the engine. It costs money and needs a sign-in, so it
//! runs only when asked: `cargo test -p lemnos-chat-module --test real -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use lemnos_chat_module::ChatModule;
use lemnos_core::{Caller, Device, Engine, Now, Platform, api};
use serde_json::{Value, json};

const ASK: &str = "Run `echo pelican > note.txt` and then, as a second command, `sleep 45`. \
    Then tell me the word in note.txt. Run the commands one at a time, in the foreground.";

fn call(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

fn chat(engine: &Engine, id: &str) -> Value {
    let query = json!({"module": "chat", "name": "chat", "input": {"id": id}});
    call(engine, "module_query", query)
}

/// Prints each step as it changes until `ready`.
fn watch(engine: &Engine, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let began = Instant::now();
    let mut seen = BTreeSet::new();
    loop {
        let view = chat(engine, id);
        for step in view["steps"].as_array().unwrap() {
            let line = format!("{} {} {}", step["state"], step["label"], step["command"]);
            if seen.insert(line.clone()) {
                println!("{:>5} ms  step {line}", began.elapsed().as_millis());
            }
        }
        if ready(&view) {
            println!(
                "{:>5} ms  chat {}",
                began.elapsed().as_millis(),
                view["chat"]["state"]
            );
            return view;
        }
        assert!(began.elapsed() < Duration::from_mins(3), "never: {view}");
        thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "runs the real Claude"]
fn send_live_steps_stop_and_carry_on() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let device = Device {
        version: "0.0.1".into(),
        sandbox: false,
        device_name: "Test Mac".into(),
        capabilities: BTreeSet::new(),
        platform: Platform::Macos,
        can_be_engine: true,
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let ai = lemnos_ai::Runner::new(dir.path().join("data/ai/keys"));
    let runner = lemnos_ai::chat_runner(Arc::new(lemnos_harness::Harnesses::new()));
    let module = ChatModule::new(runner, home.clone());
    let data = dir.path().join("data");
    let engine = Engine::open_with_ai(data, vec![Box::new(module)], device, Arc::new(ai)).unwrap();
    engine.enable_unless_chosen("chat").unwrap();
    engine.start_modules();
    let claude = json!({"kind": "tool", "tool": "claude", "model": "haiku", "token_file": null});
    let draft = json!({"id": null, "name": "Claude", "target": claude, "key": null});
    call(&engine, "ai_connection_save", json!({ "draft": draft }));

    let act = |name: &str, input: Value| {
        let params = json!({"module": "chat", "name": name, "input": input});
        call(&engine, "module_act", params)["message"].clone()
    };
    let id = act("send", json!({ "text": ASK }));
    let id = id.as_str().unwrap();
    watch(&engine, id, |view| {
        view["steps"].as_array().unwrap().iter().any(|step| {
            step["state"] == "working"
                && step["command"]
                    .as_str()
                    .is_some_and(|c| c.contains("sleep"))
        })
    });
    act("stop", json!({ "chat": id }));
    let view = watch(&engine, id, |view| view["chat"]["state"] == "stopped");
    println!("run outcome {}", view["runs"][0]["outcome"]);
    assert_eq!(
        std::fs::read_to_string(home.join("Lemnos/note.txt"))
            .unwrap()
            .trim(),
        "pelican"
    );

    act("carryOn", json!({ "chat": id }));
    let view = watch(&engine, id, |view| view["chat"]["state"] == "idle");
    let run = view["runs"].as_array().unwrap().last().unwrap();
    println!(
        "carried on: {} model {} usage {}",
        run["outcome"], run["model"], run["usage"]
    );
    let answer = view["messages"].as_array().unwrap().last().unwrap()["text"].clone();
    println!("answer: {answer}");
    assert_eq!(run["outcome"], "done");
    assert!(answer.as_str().unwrap().to_lowercase().contains("pelican"));
    let analysis = json!({"module": "chat", "name": "analysis", "input": {"days": 7}});
    println!(
        "cost this week {}",
        call(&engine, "module_query", analysis)["usd"]
    );
    engine.shutdown();
    println!("work folder was {}", home.join("Lemnos").display());
}
