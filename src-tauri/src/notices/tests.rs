//! Notices through the host's own pieces: a real engine with the chat module and a scripted
//! runner, its change callback, the watching thread and the Mac's look. A phone watches the
//! same engine through its API. All data is invented.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lemnos_chat::{Ending, EventSink, RunEvent, RunHandle, RunRequest, Runner};
use lemnos_chat_module::ChatModule;
use lemnos_core::{Caller, Device, Engine, Now, Platform, api};
use lemnos_notices::Words;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;

const NOON: u16 = 12 * 60;
/// Long enough for a notice that is coming; only a failing test waits it out.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long silence is listened to.
const SILENCE: Duration = Duration::from_millis(600);

type Sink = Arc<EventSink>;

struct Handle(Sink);

impl RunHandle for Handle {
    fn stop(&self) {
        (self.0)(RunEvent::Ended {
            outcome: Ending::Stopped,
            reason: None,
        });
    }
}

/// Runs do what the test says, when it says.
#[derive(Default)]
struct Script(Mutex<Vec<Sink>>);

impl Script {
    fn say(&self, event: RunEvent) {
        let sink = self.0.lock().unwrap().last().unwrap().clone();
        sink(event);
    }

    fn end(&self, outcome: Ending) {
        self.say(RunEvent::Ended {
            outcome,
            reason: None,
        });
    }
}

impl Runner for Script {
    fn end_left_over(&self, _: &[lemnos_chat::ProcessId]) {}

    fn start(&self, _: RunRequest, sink: EventSink) -> Box<dyn RunHandle> {
        let sink = Arc::new(sink);
        self.0.lock().unwrap().push(Arc::clone(&sink));
        Box::new(Handle(sink))
    }
}

fn engine(folder: &Path, script: &Arc<Script>) -> Arc<Engine> {
    std::fs::create_dir_all(folder.join("home")).unwrap();
    let device = Device {
        version: "0.0.1".into(),
        sandbox: false,
        device_name: "Example Mac".into(),
        capabilities: BTreeSet::new(),
        platform: Platform::Macos,
        can_be_engine: true,
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: "2026-01-02".into(),
            time: "10:20".into(),
        }),
    };
    let ai = lemnos_ai::Runner::new(folder.join("data/ai/keys"))
        .search_path(Vec::new())
        .home(folder.join("home"));
    let module = ChatModule::new(script.clone(), folder.join("home"));
    let data = folder.join("data");
    let engine = Engine::open_with_ai(data, vec![Box::new(module)], device, Arc::new(ai)).unwrap();
    engine.enable_unless_chosen("chat").unwrap();
    Arc::new(engine)
}

fn ask(engine: &Engine, method: &str, params: Value) -> Value {
    api::dispatch(engine, &Caller::here(engine), method, params).unwrap()
}

/// A Mac: the engine watched as `lib.rs` and `desktop/notify.rs` watch it.
struct Mac {
    engine: Arc<Engine>,
    script: Arc<Script>,
    told: Receiver<(String, String, Words)>,
    minute: Arc<AtomicU16>,
    open: Arc<Mutex<Option<String>>>,
    folder: Arc<TempDir>,
}

impl Mac {
    fn new() -> Self {
        let mac = Self::at(Arc::new(tempfile::tempdir().unwrap()));
        let draft = json!({ "draft": { "id": null, "name": "Claude", "key": null,
            "target": { "kind": "tool", "tool": "claude", "model": "haiku", "token_file": null } } });
        ask(&mac.engine, "ai_connection_save", draft);
        mac
    }

    fn at(folder: Arc<TempDir>) -> Self {
        let script = Arc::new(Script::default());
        let engine = engine(folder.path(), &script);
        let (poke, pokes) = mpsc::channel();
        let wake = poke.clone();
        engine.on_change(move |touched| {
            if bears_on(&touched.into()) {
                let _ = wake.send(());
            }
        });
        engine.start_modules();
        let _ = poke.send(());
        let (tell, told) = mpsc::channel();
        let (first, looked) = mpsc::channel();
        let minute = Arc::new(AtomicU16::new(NOON));
        let open = Arc::new(Mutex::new(None::<String>));
        let watched = Arc::clone(&engine);
        let (at, shown) = (Arc::clone(&minute), Arc::clone(&open));
        std::thread::spawn(move || {
            let mut rules = Rules::default();
            watch(&pokes, move || {
                let shown = shown.lock().unwrap().clone();
                let now = Moment {
                    minute: at.load(Ordering::SeqCst),
                    minute_of: |_| NOON,
                    not_before: 0,
                    open: shown.as_deref(),
                };
                if let Some((found, _)) = look_at(&watched, &mut rules, &now) {
                    for notice in found {
                        let _ = tell.send((notice.chat, notice.title, notice.words));
                    }
                }
                let _ = first.send(());
                Duration::from_millis(20)
            });
        });
        looked.recv_timeout(PATIENCE).expect("the first look");
        Self {
            engine,
            script,
            told,
            minute,
            open,
            folder,
        }
    }

    fn send(&self, text: &str) -> String {
        let params = json!({ "module": "chat", "name": "send", "input": { "text": text } });
        ask(&self.engine, "module_act", params)["message"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn act(&self, name: &str, chat: &str) {
        let params = json!({ "module": "chat", "name": name, "input": { "chat": chat } });
        ask(&self.engine, "module_act", params);
    }

    fn set(&self, patch: Value) {
        ask(&self.engine, "settings_set", json!({ "patch": patch }));
    }

    fn hears(&self) -> Words {
        self.told.recv_timeout(PATIENCE).expect("a notice").2
    }

    fn hears_nothing(&self) {
        let told = self.told.recv_timeout(SILENCE);
        assert!(told.is_err(), "told {told:?}");
    }

    fn restart(self) -> Self {
        self.engine.shutdown();
        Self::at(self.folder)
    }
}

fn limit(mac: &Mac) {
    mac.script.say(RunEvent::Limit { resets_at: None });
    mac.script.end(Ending::Failed);
}

#[test]
fn done_limited_and_failed_are_told_with_the_chats_title_and_a_stop_is_not() {
    let mac = Mac::new();
    let chat = mac.send("Count the invented parrots");
    mac.script.end(Ending::Done);
    let (told, title, words) = mac.told.recv_timeout(PATIENCE).unwrap();
    assert_eq!((told, words), (chat, Words::Done));
    assert_eq!(title, "Count the invented parrots");

    mac.send("Again");
    limit(&mac);
    assert_eq!(mac.hears(), Words::Limited);

    mac.send("And again");
    mac.script.end(Ending::Failed);
    assert_eq!(mac.hears(), Words::Failed);

    let stopped = mac.send("One more");
    mac.act("stop", &stopped);
    mac.hears_nothing();
}

#[test]
fn switches_quiet_hours_over_midnight_and_the_open_chat_silence_it() {
    let mac = Mac::new();
    mac.set(json!({ "notifyDone": false }));
    mac.send("Unwanted");
    mac.script.end(Ending::Done);
    mac.hears_nothing();

    mac.set(
        json!({ "notifyDone": true, "quietHours": true, "quietFrom": "22:00", "quietTo": "07:00" }),
    );
    for minute in [23 * 60, 3 * 60] {
        mac.minute.store(minute, Ordering::SeqCst);
        mac.send("At night");
        mac.script.end(Ending::Done);
        mac.hears_nothing();
    }
    mac.minute.store(NOON, Ordering::SeqCst);
    // Dropped, not held over.
    mac.hears_nothing();

    let chat = mac.send("On screen");
    *mac.open.lock().unwrap() = Some(chat);
    // A look that read the screen before this is over.
    std::thread::sleep(SILENCE);
    mac.script.end(Ending::Done);
    mac.hears_nothing();
}

#[test]
fn a_restarted_mac_tells_nothing_of_before() {
    let mac = Mac::new();
    mac.send("Finished");
    mac.script.end(Ending::Done);
    assert_eq!(mac.hears(), Words::Done);
    mac.send("Cut off by quitting");
    let mac = mac.restart();
    mac.hears_nothing();
}

/// The phone's link, answered by the engine itself.
struct Linked(Arc<Engine>);

impl crate::phone::EngineLink for Linked {
    fn engine_id(&self) -> Option<String> {
        None
    }
    fn heard_at(&self) -> Option<u64> {
        None
    }
    fn status(&self) -> lemnos_link::CompanionStatus {
        lemnos_link::CompanionStatus {
            paired: true,
            engine_name: Some("Example Mac".into()),
            reachable: true,
            removed: false,
        }
    }
    fn call(&self, method: &str, params: Value) -> Result<Value, lemnos_core::AppError> {
        api::dispatch(&self.0, &Caller::here(&self.0), method, params)
    }
    fn saved(&self, _: &str, _: Value) -> Option<lemnos_link::Saved> {
        None
    }
    fn pair_link(&self, _: &str) -> Result<lemnos_link::CompanionStatus, lemnos_core::AppError> {
        Ok(self.status())
    }
    fn pair_code(
        &self,
        _: &str,
        _: &str,
    ) -> Result<lemnos_link::CompanionStatus, lemnos_core::AppError> {
        Ok(self.status())
    }
    fn unpair(&self) {}
}

#[derive(Default)]
struct Android(std::cell::RefCell<Vec<String>>);

impl crate::phone::notices::Android for Android {
    fn permission(&self) -> Permission {
        Permission::Granted
    }
    fn keep(&self, _: bool) {}
    fn clear(&self) {}
    fn shown(&self) -> Vec<String> {
        Vec::new()
    }
    fn cancel(&self, _: &str) {}
    fn working(&self, _: bool) {}
    fn late(&self, _: i64) {}
    fn post(&self, posting: &lemnos_notices::Posting, _: &str) {
        self.0.borrow_mut().push(posting.text.clone());
    }
}

#[test]
fn a_phone_hears_of_a_run_the_mac_was_quit_in_the_middle_of() {
    let mac = Mac::new();
    let folder = tempfile::tempdir().unwrap();
    let android = Android::default();
    let look = |engine: &Arc<Engine>| {
        let now = crate::phone::notices::Now {
            at: 0,
            minute: NOON,
            minute_of: |_| NOON,
            open: None,
        };
        crate::phone::notices::Watch::open(folder.path().to_owned()).look(
            &Linked(Arc::clone(engine)),
            &android,
            true,
            &now,
        );
    };
    mac.send("Cut off by quitting");
    look(&mac.engine);
    let mac = mac.restart();
    look(&mac.engine);
    look(&mac.engine);
    assert_eq!(*android.0.borrow(), ["Needs you: interrupted"]);
}

#[test]
fn a_long_run_is_told_however_many_began_after_it() {
    let mac = Mac::new();
    let long = mac.send("The long one");
    // So that it began first by the clock too.
    std::thread::sleep(Duration::from_millis(5));
    for n in 0..51 {
        mac.send(&format!("Short {n}"));
        mac.script.end(Ending::Done);
        assert_eq!(mac.hears(), Words::Done);
    }
    let first = mac.script.0.lock().unwrap()[0].clone();
    first(RunEvent::Ended {
        outcome: Ending::Failed,
        reason: None,
    });
    let (chat, _, words) = mac.told.recv_timeout(PATIENCE).expect("the long one");
    assert_eq!((chat, words), (long, Words::Failed));
}

#[test]
fn a_clicked_notice_of_a_chat_that_is_gone_leads_home() {
    let mac = Mac::new();
    let chat = mac.send("Soon deleted");
    mac.script.end(Ending::Done);
    assert_eq!(lands(&mac.engine, chat.clone()), chat);
    mac.act("delete", &chat);
    assert_eq!(lands(&mac.engine, chat), "");
}

#[test]
fn a_device_tells_nothing_until_it_chooses_to() {
    let folder = tempfile::tempdir().unwrap();
    assert!(!chosen(folder.path()));
    choose(folder.path(), true).unwrap();
    assert!(chosen(folder.path()));
    choose(folder.path(), false).unwrap();
    assert!(!chosen(folder.path()));
}

#[test]
fn a_notice_opened_before_the_interface_is_there_waits_for_it() {
    tapped(None, "c1".into());
    assert_eq!(take_tapped().as_deref(), Some("c1"));
    assert_eq!(take_tapped(), None);
}

#[test]
fn the_mac_settings_page_is_at_this_app() {
    assert_eq!(
        mac_settings_page("com.example.app"),
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.example.app"
    );
}

#[test]
fn a_stream_of_changes_behind_costs_a_look_every_few_seconds() {
    assert!(PACE.1 >= Duration::from_secs(5));
    let (poke, pokes) = mpsc::channel();
    let (looked, looks) = mpsc::channel();
    let rest = Duration::from_millis(300);
    let watching = std::thread::spawn(move || {
        watch(&pokes, move || {
            let _ = looked.send(());
            rest
        });
    });
    poke.send(()).unwrap();
    looks.recv_timeout(PATIENCE).expect("the first look");
    // Changes without end while it rests: one more look takes them all.
    for _ in 0..1000 {
        poke.send(()).unwrap();
    }
    drop(poke);
    watching.join().unwrap();
    assert_eq!(looks.try_iter().count(), 1);
}
