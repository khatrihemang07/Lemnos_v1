//! The module through the engine's public API, over a fake runner.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lemnos_chat::{
    Ending, EventSink, RunEvent, RunHandle, RunRequest, Runner, StepKind, StepReport, StepState,
};
use lemnos_chat_module::ChatModule;
use lemnos_core::{Caller, Device, Engine, Now, Platform, api};
use serde_json::{Value, json};
use tempfile::TempDir;

const KEY: &str = "sample-key-never-shown";

struct Run {
    request: RunRequest,
    sink: EventSink,
    stopped: AtomicBool,
}

impl Run {
    fn say(&self, event: RunEvent) {
        (self.sink)(event);
    }

    fn done(&self, answer: &str) {
        self.say(RunEvent::Answer {
            text: answer.into(),
        });
        self.say(RunEvent::Ended {
            outcome: Ending::Done,
            reason: None,
        });
    }
}

struct Handle(Arc<Run>);

impl RunHandle for Handle {
    fn stop(&self) {
        if !self.0.stopped.swap(true, Ordering::SeqCst) {
            self.0.say(RunEvent::Ended {
                outcome: Ending::Stopped,
                reason: None,
            });
        }
    }
}

#[derive(Default)]
struct Fake(Mutex<Vec<Arc<Run>>>);

impl Fake {
    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    fn run(&self, index: usize) -> Arc<Run> {
        self.0.lock().unwrap()[index].clone()
    }
}

impl Runner for Fake {
    fn end_left_over(&self, _: &[lemnos_chat::ProcessId]) {}

    fn start(&self, request: RunRequest, sink: EventSink) -> Box<dyn RunHandle> {
        let run = Arc::new(Run {
            request,
            sink,
            stopped: AtomicBool::new(false),
        });
        self.0.lock().unwrap().push(run.clone());
        Box::new(Handle(run))
    }
}

struct World {
    dir: TempDir,
    runner: Arc<Fake>,
    engine: Engine,
}

fn engine(dir: &Path, runner: &Arc<Fake>) -> Engine {
    let device = Device {
        version: "0.0.1".into(),
        sandbox: false,
        device_name: "Sam's Mac".into(),
        capabilities: BTreeSet::new(),
        platform: Platform::Macos,
        can_be_engine: true,
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-12-26".into(),
            time: "10:20".into(),
        }),
    };
    let ai = lemnos_ai::Runner::new(dir.join("data/ai/keys"))
        .search_path(Vec::new())
        .home(dir.join("home"));
    let module = ChatModule::new(runner.clone(), dir.join("home"));
    let engine = Engine::open_with_ai(
        dir.join("data"),
        vec![Box::new(module)],
        device,
        Arc::new(ai),
    )
    .unwrap();
    engine.enable_unless_chosen("chat").unwrap();
    engine.start_modules();
    engine
}

impl World {
    fn bare() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("home")).unwrap();
        let runner = Arc::new(Fake::default());
        let engine = engine(dir.path(), &runner);
        Self {
            dir,
            runner,
            engine,
        }
    }

    /// With one Claude connection, the default.
    fn new() -> Self {
        let world = Self::bare();
        world.connect(
            "Claude",
            &json!({"kind": "tool", "tool": "claude", "model": "haiku", "token_file": null}),
            None,
        );
        world
    }

    fn connect(&self, name: &str, target: &Value, key: Option<&str>) -> String {
        let draft = json!({"draft": {"id": null, "name": name, "target": target, "key": key}});
        let view = self.call("ai_connection_save", draft).unwrap();
        let all = view["connections"].as_array().unwrap();
        all.last().unwrap()["id"].as_str().unwrap().into()
    }

    fn restart(&mut self) {
        self.engine.shutdown();
        self.runner = Arc::new(Fake::default());
        self.engine = engine(self.dir.path(), &self.runner);
    }

    fn call(&self, method: &str, params: Value) -> Result<Value, lemnos_core::AppError> {
        api::dispatch(&self.engine, &Caller::here(&self.engine), method, params)
    }

    /// As a paired phone, under a request number.
    fn phone(&self, request: &str, name: &str, input: Value) -> Result<String, String> {
        let caller = Caller {
            device_id: Some("phone".into()),
            device: "Sam's phone".into(),
            request: Some(request.into()),
        };
        self.engine
            .act(&caller, "chat", name, input)
            .map(|outcome| outcome.message)
            .map_err(|e| e.message)
    }

    fn act(&self, name: &str, input: Value) -> String {
        let params = json!({"module": "chat", "name": name, "input": input});
        let outcome = self.call("module_act", params).unwrap();
        outcome["message"].as_str().unwrap().into()
    }

    fn query(&self, name: &str, input: Value) -> Value {
        let params = json!({"module": "chat", "name": name, "input": input});
        self.call("module_query", params).unwrap()
    }

    fn row(&self, chat: &str) -> Value {
        self.query("chat", json!({"id": chat}))["chat"].clone()
    }

    fn entries(&self) -> Value {
        self.call("activity_page", Value::Null).unwrap()["entries"].clone()
    }
}

/// Every file under `dir`, read as bytes and searched.
fn holds(dir: &Path, words: &str) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            holds(&path, words)
        } else {
            let bytes = std::fs::read(path).unwrap_or_default();
            bytes.windows(words.len()).any(|w| w == words.as_bytes())
        }
    })
}

#[test]
fn a_send_asked_again_runs_once_also_after_a_restart() {
    let mut world = World::new();
    let ask = json!({"text": "Count the invented parrots"});
    let chat = world.phone("a1", "send", ask.clone()).unwrap();
    assert_eq!(world.phone("a1", "send", ask.clone()).unwrap(), chat);
    assert_eq!(world.runner.count(), 1);
    let request = &world.runner.run(0).request;
    assert_eq!(request.model.as_deref(), Some("haiku"));
    assert_eq!(
        request.folder,
        world.dir.path().join("home/Lemnos").to_str().unwrap()
    );
    world.runner.run(0).done("Seven.");

    world.restart();
    assert_eq!(world.phone("a1", "send", ask).unwrap(), chat);
    assert_eq!(world.runner.count(), 0, "it ran again");
    let view = world.query("chat", json!({"id": chat}));
    assert_eq!(view["messages"].as_array().unwrap().len(), 2);

    // Another number is another message.
    world
        .phone("a2", "send", json!({"chat": chat, "text": "Again"}))
        .unwrap();
    assert_eq!(world.runner.count(), 1);
}

#[test]
fn activity_holds_no_message_text() {
    let world = World::new();
    let chat = world
        .phone("b1", "send", json!({"text": "Guard the pangolin"}))
        .unwrap();
    world.runner.run(0).done("Guarded.");
    for (request, name, input) in [
        ("b2", "pin", json!({"chat": chat, "on": true})),
        ("b3", "read", json!({"chat": chat, "on": true})),
    ] {
        world.phone(request, name, input).unwrap();
    }
    // Only the connection's own entry.
    assert_eq!(world.entries().as_array().unwrap().len(), 1);
    world.act("rename", json!({"chat": chat, "title": "Armadillo"}));
    world.act("delete", json!({"chat": chat}));
    let entries = world.entries().to_string();
    assert!(entries.contains("Chat deleted"), "{entries}");
    world.engine.shutdown();
    let data = world.dir.path().join("data");
    for words in ["pangolin", "Armadillo"] {
        let activity = std::fs::read(data.join("activity.db")).unwrap();
        assert!(!activity.windows(words.len()).any(|w| w == words.as_bytes()));
        let wal = std::fs::read(data.join("activity.db-wal")).unwrap_or_default();
        assert!(!wal.windows(words.len()).any(|w| w == words.as_bytes()));
    }
}

#[test]
fn a_fourth_chat_waits_for_a_free_place() {
    let world = World::new();
    let chats: Vec<_> = (1..=4)
        .map(|n| world.act("send", json!({"text": format!("Chat {n}")})))
        .collect();
    assert_eq!(world.runner.count(), 3);
    assert_eq!(world.row(&chats[3])["state"], "queued");
    assert_eq!(world.row(&chats[3])["queuePlace"], 1);
    world.runner.run(0).done("Done.");
    assert_eq!(world.runner.count(), 4);
    assert_eq!(world.row(&chats[3])["state"], "working");
}

#[test]
fn quitting_stops_the_runs_and_shows_them_interrupted() {
    let mut world = World::new();
    let chat = world.act("send", json!({"text": "Build the toy"}));
    let run = world.runner.run(0);
    run.say(RunEvent::Step {
        step: StepReport {
            key: "1".into(),
            kind: StepKind::Run,
            label: "Building".into(),
            state: StepState::Working,
            ..StepReport::default()
        },
    });
    assert_eq!(world.row(&chat)["step"], "Building");
    world.restart();
    assert!(run.stopped.load(Ordering::SeqCst), "the run was left going");
    assert_eq!(world.row(&chat)["state"], "interrupted");
    world.act("carryOn", json!({"chat": chat}));
    assert_eq!(world.runner.count(), 1);
}

#[test]
fn own_addresses_reach_the_runner_with_their_key_and_nothing_else_shows_it() {
    let world = World::bare();
    let none = world.phone("c0", "send", json!({"text": "Hello"}));
    assert_eq!(none.unwrap_err(), "No AI profile is set up.");
    let id = world.connect(
        "Own",
        &json!({"kind": "endpoint", "address": "http://127.0.0.1:9/v1", "model": ""}),
        Some(KEY),
    );
    let chat = world.act("send", json!({"text": "Hello", "folder": "~"}));
    let request = world.runner.run(0).request.clone();
    assert_eq!(request.profile.key.as_deref(), Some(KEY));
    assert_eq!(
        request.profile.url.as_deref(),
        Some("http://127.0.0.1:9/v1")
    );
    assert_eq!(request.model, None);
    assert_eq!(
        request.folder,
        world.dir.path().join("home").to_str().unwrap()
    );
    world.runner.run(0).done("Hello.");
    let answers = [
        world.query("chat", json!({"id": chat})),
        world.query("profiles", json!({})),
        world.call("ai_view", Value::Null).unwrap(),
        world.entries(),
    ];
    for answer in answers {
        assert!(!answer.to_string().contains(KEY), "{answer}");
    }
    assert_eq!(world.query("profiles", json!({}))[0]["id"], id);
    let file = world.act("export", json!({}));
    assert!(file.ends_with("home/Downloads/Lemnos chats.json"), "{file}");
    let exported = std::fs::read_to_string(&file).unwrap();
    assert!(exported.contains("Hello.") && !exported.contains(KEY));
    let data = world.dir.path().join("data/modules");
    assert!(!holds(&data, KEY), "the key was stored with the chats");
}

#[test]
fn retention_follows_the_settings_and_storage_is_counted() {
    let world = World::new();
    world.act("send", json!({"text": "Hello"}));
    let patch = json!({"patch": {"keepActivity": "days90", "navigation": "rail"}});
    let settings = world.call("settings_set", patch).unwrap();
    assert_eq!(settings["keepActivity"], "days90");
    assert_eq!(settings["quietFrom"], "22:00");
    let bad = json!({"patch": {"quietFrom": "25:00"}});
    assert!(world.call("settings_set", bad).is_err());
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let kept = world.call("storage_info", Value::Null).unwrap();
        if ["chats", "activity", "settings"]
            .iter()
            .all(|part| kept[part].as_u64() > Some(0))
        {
            break;
        }
        assert!(Instant::now() < end, "{kept}");
    }
}

#[test]
fn the_default_folder_can_be_named_before_it_exists_and_after_it_is_deleted() {
    let world = World::new();
    let first = world.query("folders", json!({}))[0]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!Path::new(&first).exists());
    let chat = world.act("send", json!({"text": "Hello", "folder": first}));
    assert!(Path::new(&first).is_dir());
    assert_eq!(world.runner.run(0).request.folder, first);
    world.runner.run(0).done("Hi.");

    for (at, typed) in [format!("{first}/"), "~/Lemnos".into(), "~/Lemnos/".into()]
        .into_iter()
        .enumerate()
    {
        std::fs::remove_dir_all(&first).unwrap();
        world.act("send", json!({"text": "Again", "folder": typed}));
        assert!(Path::new(&first).is_dir(), "{typed}");
        assert_eq!(world.runner.run(at + 1).request.folder, first, "{typed}");
        world.runner.run(at + 1).done("Hi.");
    }

    // Deleted later, it is made again for a chat that uses it.
    std::fs::remove_dir_all(&first).unwrap();
    world.act("send", json!({"chat": chat, "text": "Still there?"}));
    assert!(Path::new(&first).is_dir());
    assert_eq!(world.runner.count(), 5);
}

#[test]
fn another_folder_that_is_gone_fails_the_run_and_keeps_the_message() {
    let world = World::new();
    let work = world.dir.path().join("home/ledger");
    let typed = json!({"text": "Hello", "folder": "~/ledger"});
    let refused = json!({"module": "chat", "name": "send", "input": typed});
    let error = world.call("module_act", refused).unwrap_err();
    assert_eq!(error.message, "That folder is not there.");

    std::fs::create_dir(&work).unwrap();
    let chat = world.act("send", typed);
    world.runner.run(0).done("Hi.");
    std::fs::remove_dir(&work).unwrap();
    world.act("send", json!({"chat": chat, "text": "And now?"}));
    assert_eq!(world.runner.count(), 1);
    assert!(!work.exists());
    let row = world.row(&chat);
    assert_eq!(row["state"], "failed");
    let reason = format!("The folder {} is not there.", work.display());
    assert_eq!(row["reason"], reason.as_str());
    let view = world.query("chat", json!({"id": chat}));
    assert_eq!(
        view["messages"].as_array().unwrap().last().unwrap()["state"],
        "sent"
    );

    std::fs::create_dir(&work).unwrap();
    world.act("carryOn", json!({"chat": chat}));
    assert!(world.runner.run(1).request.prompt.ends_with("And now?"));
}
