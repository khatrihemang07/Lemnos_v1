//! The phone's notices: while paired and wanted, it keeps Lemnos listening to the Mac and tells
//! what the Mac's runs come to.

use lemnos_notices::{Notice, Rules, Settings};
use serde_json::Value;

use super::EngineLink;
use crate::notices::Permission;

/// What the watching asks of Android.
pub trait Android {
    /// Where the permission to show notices stands.
    fn permission(&self) -> Permission;
    /// Asks the person for it.
    fn ask(&self);
    /// Starts or stops listening from behind.
    fn keep(&self, on: bool);
    /// Shows a notice.
    fn post(&self, notice: &Notice);
}

/// What the phone has seen of one Mac.
#[derive(Default)]
pub struct Watch {
    rules: Rules,
    engine: Option<String>,
}

impl Watch {
    /// One look. `open` is the chat on screen while Lemnos is in front.
    pub fn look(
        &mut self,
        link: &impl EngineLink,
        android: &dyn Android,
        front: bool,
        open: Option<&str>,
        minute: u16,
    ) {
        let status = link.status();
        if self.engine != status.engine_name {
            *self = Self {
                rules: Rules::default(),
                engine: status.engine_name,
            };
        }
        if !status.paired {
            self.rules = Rules::default();
            android.keep(false);
            return;
        }
        // The Mac's, as last read while it is away.
        let core = link.call("settings_get", Value::Null).ok().or_else(|| {
            link.saved("settings_get", Value::Null)
                .map(|saved| saved.value)
        });
        let settings = Settings::read(&core.unwrap_or_default());
        let mut permission = android.permission();
        if settings.any() && front && permission == Permission::Prompt {
            android.ask();
            permission = android.permission();
        }
        let wanted = settings.any() && permission == Permission::Granted;
        android.keep(wanted);
        if !wanted {
            // What ends while notices are off is not told when they come back.
            self.rules = Rules::default();
            return;
        }
        let Ok(page) = link.call("module_query", lemnos_notices::question()) else {
            return;
        };
        for notice in self.rules.observe(&page, &settings, minute, open) {
            android.post(&notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::Mutex;

    use lemnos_core::AppError;
    use lemnos_link::{CompanionStatus, Saved};
    use serde_json::json;

    use super::*;

    struct Mac {
        paired: bool,
        settings: Value,
        runs: Mutex<Value>,
    }

    impl Mac {
        fn new(settings: Value) -> Self {
            Self {
                paired: true,
                settings,
                runs: Mutex::new(json!({ "runs": [] })),
            }
        }

        fn ends(&self, chat: &str) {
            *self.runs.lock().unwrap() = json!({ "runs": [
                { "id": chat, "chat": chat, "title": "Invented", "outcome": "done", "ended": 5 }
            ] });
        }
    }

    impl EngineLink for Mac {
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
                self.runs.lock().unwrap().clone()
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
        asked: Cell<u32>,
        listening: Cell<bool>,
        posted: RefCell<Vec<String>>,
    }

    impl Phone {
        fn new(permission: Permission) -> Self {
            Self {
                permission: Cell::new(permission),
                asked: Cell::new(0),
                listening: Cell::new(false),
                posted: RefCell::default(),
            }
        }
    }

    impl Android for Phone {
        fn permission(&self) -> Permission {
            self.permission.get()
        }
        fn ask(&self) {
            self.asked.set(self.asked.get() + 1);
        }
        fn keep(&self, on: bool) {
            self.listening.set(on);
        }
        fn post(&self, notice: &Notice) {
            self.posted.borrow_mut().push(notice.chat.clone());
        }
    }

    #[test]
    fn a_paired_phone_listens_and_tells_what_ends() {
        let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Granted));
        let mut watch = Watch::default();
        watch.look(&mac, &phone, false, None, 600);
        assert!(phone.listening.get());
        mac.ends("a");
        watch.look(&mac, &phone, false, None, 600);
        watch.look(&mac, &phone, false, None, 600);
        assert_eq!(*phone.posted.borrow(), ["a"]);
    }

    #[test]
    fn it_stops_listening_when_unpaired_or_with_notices_off() {
        let off = json!({ "notifyDone": false, "notifyNeeds": false, "notifyFailed": false });
        for mac in [
            Mac::new(off),
            Mac {
                paired: false,
                ..Mac::new(json!({}))
            },
        ] {
            let phone = Phone::new(Permission::Granted);
            phone.listening.set(true);
            Watch::default().look(&mac, &phone, true, None, 600);
            assert!(!phone.listening.get());
        }
    }

    #[test]
    fn permission_is_asked_for_only_in_front_and_nothing_runs_without_it() {
        let (mac, phone) = (Mac::new(json!({})), Phone::new(Permission::Prompt));
        let mut watch = Watch::default();
        watch.look(&mac, &phone, false, None, 600);
        assert_eq!(phone.asked.get(), 0);
        watch.look(&mac, &phone, true, None, 600);
        assert_eq!(phone.asked.get(), 1);
        assert!(!phone.listening.get());
    }
}
