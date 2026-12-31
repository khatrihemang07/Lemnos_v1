//! The phone's watching, over a stand-in for the Mac and for Android. All data is invented.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;

use lemnos_core::AppError;
use lemnos_link::{CompanionStatus, Saved};
use serde_json::json;
use tempfile::TempDir;

use super::*;

struct Mac {
    paired: bool,
    settings: Value,
    runs: Mutex<Vec<Value>>,
}

impl Mac {
    fn new(settings: Value) -> Self {
        Self {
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
    fn status(&self) -> CompanionStatus {
        CompanionStatus {
            paired: self.paired,
            engine_name: self.paired.then(|| "Example Mac".into()),
            reachable: true,
            removed: false,
        }
    }
    fn call(&self, method: &str, _: Value) -> Result<Value, AppError> {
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
    folder: TempDir,
}

impl Phone {
    fn new(permission: Permission) -> Self {
        Self {
            permission: Cell::new(permission),
            listening: Cell::new(false),
            posted: RefCell::default(),
            folder: tempfile::tempdir().unwrap(),
        }
    }

    /// The watching as a process that has just started has it.
    fn start(&self) -> Watch {
        Watch::open(self.folder.path().to_owned())
    }

    fn chats(&self) -> Vec<Option<String>> {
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
    fn post(&self, posting: &Posting) {
        self.posted.borrow_mut().push(posting.clone());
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
    watch.look(&mac, &phone, true, &at(100));
    watch.look(&mac, &phone, true, &at(100));
    assert_eq!(phone.chats(), [Some("a".to_owned())]);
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
fn what_ended_while_the_process_was_gone_is_told_as_one() {
    let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
    mac.ends("before", 5);
    phone.start().look(&mac, &phone, true, &at(10));
    mac.ends("a", 20);
    mac.ends("b", 30);
    phone.start().look(&mac, &phone, true, &at(40));
    phone.start().look(&mac, &phone, true, &at(50));
    let posted = phone.posted.borrow();
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].title, "2 chats have news");
    assert_eq!(posted[0].text, "b: Done\na: Done");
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
