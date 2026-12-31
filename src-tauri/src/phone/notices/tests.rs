//! The phone's watching, over a stand-in for the Mac and for Android. All data is invented.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;

use lemnos_core::AppError;
use lemnos_link::{CompanionStatus, Saved};
use serde_json::json;
use tempfile::TempDir;

use super::*;

struct Mac {
    key: &'static str,
    gone: &'static str,
    unread: Mutex<Vec<&'static str>>,
    paired: bool,
    settings: Value,
    runs: Mutex<Vec<Value>>,
}

impl Mac {
    fn new(settings: Value) -> Self {
        Self {
            key: "key-one",
            gone: "",
            unread: Mutex::default(),
            paired: true,
            settings,
            runs: Mutex::default(),
        }
    }

    fn ends(&self, chat: &str, ended: i64) {
        self.runs.lock().unwrap().insert(
            0,
            json!({ "id": chat, "chat": chat, "title": chat, "outcome": "done", "ended": ended }),
        );
    }
}

impl EngineLink for Mac {
    fn heard_at(&self) -> Option<u64> {
        None
    }
    fn engine_id(&self) -> Option<String> {
        self.paired.then(|| self.key.to_owned())
    }
    fn status(&self) -> CompanionStatus {
        CompanionStatus {
            paired: self.paired,
            engine_name: self.paired.then(|| "Example Mac".into()),
            reachable: true,
            removed: false,
        }
    }
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        if params["name"] == "chat" && params["input"]["id"] == self.gone {
            return Err(AppError::not_found("That is no longer there."));
        }
        if params["name"] == "list" {
            let rows: Vec<_> = self
                .unread
                .lock()
                .unwrap()
                .iter()
                .map(|id| json!({ "id": id, "unread": true }))
                .collect();
            return Ok(json!(rows));
        }
        Ok(if method == "settings_get" {
            self.settings.clone()
        } else {
            json!({ "runs": *self.runs.lock().unwrap() })
        })
    }
    fn saved(&self, _: &str, _: Value) -> Option<Saved> {
        None
    }
    fn pair_link(&self, _: &str) -> Result<CompanionStatus, AppError> {
        Ok(self.status())
    }
    fn pair_code(&self, _: &str, _: &str) -> Result<CompanionStatus, AppError> {
        Ok(self.status())
    }
    fn unpair(&self) {}
}

struct Phone {
    permission: Cell<Permission>,
    listening: Cell<bool>,
    posted: RefCell<Vec<Posting>>,
    from: RefCell<Vec<String>>,
    cleared: Cell<usize>,
    working: Cell<bool>,
    late: RefCell<Vec<i64>>,
    folder: TempDir,
}

impl Phone {
    fn new(permission: Permission) -> Self {
        Self {
            permission: Cell::new(permission),
            listening: Cell::new(false),
            posted: RefCell::default(),
            from: RefCell::default(),
            cleared: Cell::new(0),
            working: Cell::new(false),
            late: RefCell::default(),
            folder: tempfile::tempdir().unwrap(),
        }
    }

    /// The watching as a process that has just started has it.
    fn start(&self) -> Watch {
        Watch::open(self.folder.path().to_owned())
    }

    fn chats(&self) -> Vec<String> {
        self.posted
            .borrow()
            .iter()
            .map(|p| p.chat.clone())
            .collect()
    }
}

impl Android for Phone {
    fn permission(&self) -> Permission {
        self.permission.get()
    }
    fn keep(&self, on: bool) {
        self.listening.set(on);
    }
    fn post(&self, posting: &Posting, mac: &str) {
        self.cancel(&posting.chat);
        self.posted.borrow_mut().push(posting.clone());
        self.from.borrow_mut().push(mac.to_owned());
    }
    fn clear(&self) {
        self.cleared.set(self.cleared.get() + 1);
        self.posted.borrow_mut().clear();
    }
    fn shown(&self) -> Vec<String> {
        self.chats()
    }
    fn cancel(&self, chat: &str) {
        self.posted.borrow_mut().retain(|p| p.chat != chat);
    }
    fn working(&self, on: bool) {
        self.working.set(on);
    }
    fn late(&self, ended: i64) {
        self.late.borrow_mut().push(ended);
    }
}

const NOON: u16 = 12 * 60;

fn at(at: i64) -> Now<'static> {
    Now {
        at,
        minute: NOON,
        minute_of: |_| NOON,
        open: None,
    }
}

#[test]
fn a_phone_that_chose_to_listen_tells_what_ends() {
    let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    let mut watch = phone.start();
    watch.look(&mac, &phone, true, &at(100));
    assert!(phone.listening.get());
    mac.ends("a", 5);
    mac.unread.lock().unwrap().push("a");
    watch.look(&mac, &phone, true, &at(100));
    watch.look(&mac, &phone, true, &at(100));
    assert_eq!(phone.chats(), ["a"]);
}

#[test]
fn it_does_not_listen_unless_chosen_allowed_wanted_and_paired() {
    let off = json!({ "notifyDone": false, "notifyNeeds": false, "notifyFailed": false });
    let unpaired = Mac {
        paired: false,
        ..Mac::new(json!({}))
    };
    for (mac, permission, on) in [
        (Mac::new(json!({})), Permission::Granted, false),
        (Mac::new(json!({})), Permission::Denied, true),
        (Mac::new(json!({})), Permission::Prompt, true),
        (Mac::new(off), Permission::Granted, true),
        (unpaired, Permission::Granted, true),
    ] {
        let phone = Phone::new(permission);
        phone.listening.set(true);
        phone.start().look(&mac, &phone, on, &at(100));
        assert!(!phone.listening.get());
    }
}

#[test]
fn what_has_not_been_seen_stays_however_often_the_phone_wakes() {
    let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    mac.ends("before", 5);
    phone.start().look(&mac, &phone, true, &at(10));
    mac.unread.lock().unwrap().extend(["a", "b", "c"]);
    mac.ends("a", 20);
    mac.ends("b", 30);
    phone.start().look(&mac, &phone, true, &at(40));
    // A later wake, by another process: only its own are posted, and the others are still up.
    mac.ends("c", 50);
    phone.start().look(&mac, &phone, true, &at(60));
    assert_eq!(phone.chats(), ["a", "b", "c"]);
    // Opened on the Mac or here: it leaves, the rest stay.
    mac.unread.lock().unwrap().retain(|id| *id != "b");
    phone.start().look(&mac, &phone, true, &at(70));
    assert_eq!(phone.chats(), ["a", "c"]);
}

#[test]
fn it_knows_when_a_chat_is_at_work_and_when_news_is_late() {
    let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    let mut watch = phone.start();
    watch.look(&mac, &phone, true, &at(10));
    mac.runs
        .lock()
        .unwrap()
        .insert(0, json!({ "id": "w", "chat": "w", "outcome": "working" }));
    watch.look(&mac, &phone, true, &at(20));
    assert!(phone.working.get());
    mac.ends("a", 30);
    watch.look(&mac, &phone, true, &at(40));
    assert!(phone.late.borrow().is_empty());
    mac.runs.lock().unwrap().retain(|run| run["id"] != "w");
    mac.ends("b", 50);
    watch.look(&mac, &phone, true, &at(50 + LATE));
    assert!(!phone.working.get());
    assert_eq!(*phone.late.borrow(), [50]);
}

#[test]
fn hours_later_or_in_quiet_hours_it_is_not_told() {
    let quiet = json!({ "quietHours": true });
    for (settings, now) in [
        (json!({}), at(HOURS + 100)),
        (
            quiet,
            Now {
                minute: 23 * 60,
                ..at(50)
            },
        ),
    ] {
        let (mac, phone) = (Mac::new(settings), Phone::new(Permission::Granted));
        phone.start().look(&mac, &phone, true, &at(10));
        mac.ends("a", 20);
        phone.start().look(&mac, &phone, true, &now);
        phone.start().look(&mac, &phone, true, &at(60));
        assert!(phone.posted.borrow().is_empty());
    }
}

#[test]
fn what_ended_while_listening_was_off_is_never_told() {
    let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    phone.start().look(&mac, &phone, true, &at(10));
    phone.start().look(&mac, &phone, false, &at(10));
    mac.ends("a", 20);
    phone.start().look(&mac, &phone, true, &at(30));
    assert!(phone.posted.borrow().is_empty());
}

#[test]
fn forgetting_the_mac_takes_its_notices_down_and_turning_them_off_does_not() {
    let (mut mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    let mut watch = phone.start();
    watch.look(&mac, &phone, true, &at(10));
    mac.unread.lock().unwrap().push("a");
    mac.ends("a", 20);
    watch.look(&mac, &phone, true, &at(30));
    watch.look(&mac, &phone, false, &at(30));
    assert_eq!((phone.cleared.get(), phone.chats().len()), (0, 1));
    mac.paired = false;
    watch.look(&mac, &phone, false, &at(40));
    watch.look(&mac, &phone, false, &at(50));
    assert_eq!((phone.cleared.get(), phone.chats().len()), (1, 0));
    // Also by a process that starts after the Mac was forgotten.
    phone.start().look(&mac, &phone, true, &at(60));
    assert_eq!(phone.cleared.get(), 2);
}

#[test]
fn another_mac_takes_the_old_ones_notices_down() {
    let (mut mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    phone.start().look(&mac, &phone, true, &at(10));
    mac.key = "key-two";
    phone.start().look(&mac, &phone, true, &at(20));
    assert_eq!(phone.cleared.get(), 1);
}

#[test]
fn a_tapped_notice_opens_its_chat_only_on_the_mac_it_came_from() {
    let (mut mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    let mut watch = phone.start();
    watch.look(&mac, &phone, true, &at(10));
    mac.ends("c1", 20);
    watch.look(&mac, &phone, true, &at(30));
    assert_eq!(*phone.from.borrow(), ["key-one"]);
    assert_eq!(lands(&mac, "c1", "key-one"), "c1");
    // Home: no such chat any more, another Mac's notice, or no Mac at all.
    mac.gone = "c2";
    assert_eq!(lands(&mac, "c2", "key-one"), "");
    assert_eq!(lands(&mac, "c1", "key-two"), "");
    mac.paired = false;
    assert_eq!(lands(&mac, "c1", "key-one"), "");
}
