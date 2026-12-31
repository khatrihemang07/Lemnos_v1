//! Chat between the Mac and two companions, over a fake harness.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use common::proxy::Proxy;
use common::{Book, Mac, MacSetup, Phone, pace};
use lemnos_chat::{Ending, EventSink, RunEvent, RunHandle, RunRequest, Runner};
use lemnos_chat_module::ChatModule;
use lemnos_core::{Device, Engine, Now, Platform};
use serde_json::{Value, json};

/// Keeps what was started, for the test to speak as the harness.
#[derive(Default)]
struct Fake(Mutex<Vec<Arc<EventSink>>>);

struct Handle;

impl RunHandle for Handle {
    fn stop(&self) {}
}

impl Runner for Fake {
    fn end_left_over(&self, _: &[lemnos_chat::ProcessId]) {}

    fn start(&self, _: RunRequest, sink: EventSink) -> Box<dyn RunHandle> {
        self.0.lock().unwrap().push(Arc::new(sink));
        Box::new(Handle)
    }
}

impl Fake {
    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    fn say(&self, run: usize, event: RunEvent) {
        let sink = self.0.lock().unwrap()[run].clone();
        sink(event);
    }
}

fn mac(runner: &Arc<Fake>) -> Mac {
    let dir = tempfile::tempdir().unwrap();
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
    let ai = lemnos_ai::Runner::new(dir.path().join("ai/keys")).search_path(Vec::new());
    let module = ChatModule::new(runner.clone(), dir.path().join("home"));
    let engine = Engine::with_ai(dir.path(), vec![Box::new(module)], device, Arc::new(ai));
    let engine = Arc::new(engine.unwrap());
    engine.enable_unless_chosen("chat").unwrap();
    // Off until now: it starts with the choice made.
    engine
        .set_enabled(&lemnos_core::Caller::here(&engine), "chat", true)
        .unwrap();
    let mac = Mac::around(MacSetup::default(), dir, Arc::new(Book::default()), engine);
    let claude = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Claude", "target": claude, "key": null});
    mac.call("ai_connection_save", json!({ "draft": draft }))
        .unwrap();
    mac
}

fn act(name: &str, input: Value) -> Value {
    json!({ "module": "chat", "name": name, "input": input })
}

fn view(phone: &Phone, chat: &str) -> Value {
    let query = json!({ "module": "chat", "name": "chat", "input": { "id": chat } });
    phone.call("module_query", query).unwrap()
}

#[test]
fn two_companions_see_one_run() {
    let runner = Arc::new(Fake::default());
    let mac = mac(&runner);
    let one = Phone::paired(&mac);
    let other = Phone::paired(&mac);
    let sent = one
        .call(
            "module_act",
            act("send", json!({"text": "Water the plants"})),
        )
        .unwrap();
    let chat = sent["message"].as_str().unwrap();
    assert_eq!(view(&other, chat)["chat"]["state"], "working");

    other.drain();
    runner.say(
        0,
        RunEvent::Text {
            text: "Watered.".into(),
        },
    );
    runner.say(
        0,
        RunEvent::Ended {
            outcome: Ending::Done,
            reason: None,
        },
    );
    assert!(other.heard(), "the run never reached the other companion");
    for phone in [&one, &other] {
        let seen = view(phone, chat);
        assert_eq!(seen["chat"]["state"], "idle");
        assert_eq!(seen["messages"][1]["text"], "Watered.");
    }
    assert_eq!(runner.count(), 1);
}

#[test]
fn a_send_whose_answer_was_lost_runs_once() {
    let runner = Arc::new(Fake::default());
    let mac = mac(&runner);
    let (link, _) = mac.show_code();
    let proxy = Proxy::new(Mac::port(&link));
    // Given out from now on, so the phone learns no other way in.
    *mac.given.0.lock().unwrap() = vec![proxy.address()];
    let phone = Phone::with(false, pace());
    let (start, secret) = link.split_once("&a=").unwrap();
    let secret = secret.split_once("&t=").unwrap().1;
    let start = start.split_once("&p=").unwrap().0;
    let link = format!("{start}&p={}&a=127.0.0.1&t={secret}", proxy.port);
    phone.companion.pair_link(&link).unwrap();
    phone.wait_reachable();
    let list = json!({ "module": "chat", "name": "list", "input": {} });
    phone.call("module_query", list).unwrap();

    proxy.cut_replies();
    let sent = phone
        .call("module_act", act("send", json!({"text": "Feed the cat"})))
        .unwrap();
    assert!(proxy.cut() >= 1, "no answer was lost");
    assert_eq!(runner.count(), 1);
    let chat = sent["message"].as_str().unwrap();
    assert_eq!(view(&phone, chat)["messages"].as_array().unwrap().len(), 1);
}
