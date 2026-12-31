//! Chat between the Mac and two companions, over a fake harness.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use common::proxy::Proxy;
use common::raw::{self, Raw};
use common::{Book, Mac, MacSetup, Phone, pace};
use lemnos_chat::{Ending, EventSink, RunEvent, RunHandle, RunRequest, Runner};
use lemnos_chat_module::ChatModule;
use lemnos_core::{Device, Engine, Now, Platform};
use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(10);

/// Keeps what was started, for the test to speak as the harness.
#[derive(Default)]
struct Fake(Mutex<Vec<Arc<EventSink>>>, Gate);

/// Holds the next start: it tells that it began, then waits to be let go.
type Gate = Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>;

struct Handle;

impl RunHandle for Handle {
    fn stop(&self) {}
}

impl Runner for Fake {
    fn end_left_over(&self, _: &[lemnos_chat::ProcessId]) {}

    fn start(&self, _: RunRequest, sink: EventSink) -> Box<dyn RunHandle> {
        self.0.lock().unwrap().push(Arc::new(sink));
        let held = self.1.lock().unwrap().take();
        if let Some((began, release)) = held {
            let _ = began.send(());
            let _ = release.recv_timeout(PATIENCE);
        }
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

fn engine_on(dir: &Path, runner: &Arc<Fake>) -> Arc<Engine> {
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
    let ai = lemnos_ai::Runner::new(dir.join("ai/keys")).search_path(Vec::new());
    let module = ChatModule::new(runner.clone(), dir.join("home"));
    let engine = Engine::with_ai(dir, vec![Box::new(module)], device, Arc::new(ai));
    let engine = Arc::new(engine.unwrap());
    engine.enable_unless_chosen("chat").unwrap();
    // Off until now: it starts with the choice made.
    engine
        .set_enabled(&lemnos_core::Caller::here(&engine), "chat", true)
        .unwrap();
    engine
}

fn mac(runner: &Arc<Fake>) -> Mac {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine_on(dir.path(), runner);
    let mac = Mac::around(MacSetup::default(), dir, Arc::new(Book::default()), engine);
    connect(&mac, "Claude", "claude");
    mac
}

fn connect(mac: &Mac, name: &str, tool: &str) -> String {
    let target = json!({"kind": "tool", "tool": tool, "model": null, "token_file": null});
    let draft = json!({"id": null, "name": name, "target": target, "key": null});
    let view = mac
        .call("ai_connection_save", json!({ "draft": draft }))
        .unwrap();
    let all = view["connections"].as_array().unwrap();
    all.last().unwrap()["id"].as_str().unwrap().into()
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

/// A paired device that numbers its own requests.
struct Numbered {
    identity: Arc<lemnos_link::net::identity::DeviceIdentity>,
    port: u16,
}

impl Numbered {
    fn paired(mac: &Mac) -> Self {
        let (link, _) = mac.show_code();
        Self {
            identity: raw::pair(&link),
            port: Mac::port(&link),
        }
    }

    /// One act under `number`: 202 while the same one is under way, else its answer.
    fn ask(&self, number: &str, name: &str, input: &Value) -> (u16, Value) {
        let body = json!({
            "request": number, "method": "module_act", "params": act(name, input.clone()),
        });
        let mut connection = Raw::with(self.port, self.identity.clone());
        let answer = connection.ask("POST", "/call", &body.to_string()).unwrap();
        (answer.status, serde_json::from_str(&answer.body).unwrap())
    }

    /// Asks twice and answers with the one answer both got.
    fn twice(&self, number: &str, name: &str, input: &Value) -> Value {
        let first = self.ask(number, name, input);
        assert_eq!(first.0, 200, "{name}: {}", first.1);
        assert_eq!(self.ask(number, name, input), first, "{name}");
        first.1
    }

    /// Asks while the first of the same number is still being made, then after it.
    fn during(&self, runner: &Fake, number: &str, name: &str, input: &Value) -> Value {
        let (began, has_begun) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        *runner.1.lock().unwrap() = Some((began, gate));
        let before = runner.count();
        let first = std::thread::scope(|scope| {
            let first = scope.spawn(|| self.ask(number, name, input));
            has_begun.recv_timeout(PATIENCE).unwrap();
            assert_eq!(self.ask(number, name, input).0, 202, "{name}");
            release.send(()).unwrap();
            first.join().unwrap()
        });
        assert_eq!(first.0, 200, "{name}: {}", first.1);
        assert_eq!(self.ask(number, name, input), first, "{name}");
        assert_eq!(runner.count(), before + 1, "{name}");
        first.1
    }
}

/// Quits Lemnos and opens it again on the same data, with a harness that has started nothing.
fn restarted(mac: Mac, runner: &Arc<Fake>) -> Mac {
    let Mac {
        dir, link, engine, ..
    } = mac;
    link.stop();
    drop(link);
    engine.shutdown();
    let until = Instant::now() + PATIENCE;
    let mut engine = Some(engine);
    while let Some(held) = engine.take() {
        if let Err(held) = Arc::try_unwrap(held).map(drop) {
            assert!(Instant::now() < until, "the old engine is still held");
            engine = Some(held);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let engine = engine_on(dir.path(), runner);
    Mac::around(MacSetup::default(), dir, Arc::new(Book::default()), engine)
}

fn fail(runner: &Fake, run: usize) {
    runner.say(run, RunEvent::Session { id: "s".into() });
    runner.say(
        run,
        RunEvent::Ended {
            outcome: Ending::Failed,
            reason: None,
        },
    );
}

#[test]
fn send_carry_on_and_give_to_repeated_under_one_number_happen_once() {
    let runner = Arc::new(Fake::default());
    let mac = mac(&runner);
    let codex = connect(&mac, "Codex", "codex");
    let device = Numbered::paired(&mac);

    let words = json!({"text": "Water the plants"});
    let sent = device.during(&runner, "a1", "send", &words);
    let chat = sent["message"].as_str().unwrap().to_owned();
    fail(&runner, 0);
    let carry = json!({ "chat": chat });
    let carried = device.during(&runner, "b1", "carryOn", &carry);
    fail(&runner, 1);
    let give = json!({ "chat": chat, "profile": codex });
    let given = device.during(&runner, "c1", "giveTo", &give);
    fail(&runner, 2);

    // Once more each way, without a gate, and all of them again after a restart.
    let again = device.twice("a2", "send", &words);
    assert_ne!(again["message"], sent["message"]);
    assert_eq!(runner.count(), 4);
    fail(&runner, 3);

    let next = Arc::new(Fake::default());
    let mac = restarted(mac, &next);
    let device = Numbered {
        port: Mac::port(&mac.show_code().0),
        ..device
    };
    for (number, name, input, answer) in [
        ("a1", "send", &words, &sent),
        ("b1", "carryOn", &carry, &carried),
        ("c1", "giveTo", &give, &given),
        ("a2", "send", &words, &again),
    ] {
        assert_eq!(
            &device.ask(number, name, input),
            &(200, answer.clone()),
            "{name}"
        );
    }
    assert_eq!(next.count(), 0, "something ran again");
}
