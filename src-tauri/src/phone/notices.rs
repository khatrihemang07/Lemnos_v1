//! The phone's notices: while paired, chosen and wanted, it keeps Lemnos listening to the Mac
//! and tells what the Mac's runs come to, also those that ended while Android had ended Lemnos.

use std::path::PathBuf;

use lemnos_core::ErrorCode;
use lemnos_notices::{Moment, Posting, Rules, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::EngineLink;
use crate::notices::Permission;

/// What has been heard, kept from one start of the process to the next.
const HEARD: &str = "notices-heard.json";
/// How far back a run may have ended and still be told of, in milliseconds.
const HOURS: i64 = 6 * 60 * 60 * 1000;
/// A notice this long after its run's end is late, in milliseconds.
const LATE: i64 = 2 * 60 * 1000;

/// What the watching asks of Android.
pub trait Android {
    /// Where the permission to show notices stands.
    fn permission(&self) -> Permission;
    /// Starts or stops listening from behind.
    fn keep(&self, on: bool);
    /// Shows a notice from the Mac `mac`.
    fn post(&self, posting: &Posting, mac: &str);
    /// Takes down every chat's notice.
    fn clear(&self);
    /// The chats whose notices are still up: not opened, swiped or taken down.
    fn shown(&self) -> Vec<String>;
    /// Takes one chat's notice down.
    fn cancel(&self, chat: &str);
    /// Whether a chat is now at work on the Mac, which is when waking the phone is worth it.
    fn working(&self, on: bool);
    /// News is only now told of a run that ended then, in Unix milliseconds.
    fn late(&self, ended: i64);
}

/// The phone as it is at one look.
pub struct Now<'a> {
    /// Unix milliseconds.
    pub at: i64,
    /// The time of day, in minutes after midnight.
    pub minute: u16,
    /// The time of day at a moment.
    pub minute_of: fn(i64) -> u16,
    /// The chat on screen while Lemnos is in front.
    pub open: Option<&'a str>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Heard {
    engine: Option<String>,
    rules: Rules,
}

/// What the phone has seen of one Mac.
pub struct Watch {
    file: PathBuf,
    heard: Heard,
    /// Whether the notices of a forgotten Mac have been taken down.
    cleared: bool,
}

/// The chat that a tapped notice from the Mac `mac` opens, or an empty one for Home: the notice
/// is another Mac's, whose chats have ids of their own, or the chat is not there.
pub fn lands(link: &impl EngineLink, chat: &str, mac: &str) -> String {
    if link.engine_id().as_deref() != Some(mac) {
        return String::new();
    }
    let ask = serde_json::json!({ "module": lemnos_notices::MODULE, "name": "chat", "input": { "id": chat } });
    match link.call("module_query", ask) {
        Err(e) if e.code == ErrorCode::NotFound => String::new(),
        // Away: what was last seen of it may well be there.
        _ => chat.to_owned(),
    }
}

/// Takes down the notices of chats read since, on whichever device, and of those no longer
/// listed: archived or deleted. Nothing is taken down unless the Mac says so.
fn read(link: &impl EngineLink, android: &dyn Android) {
    let shown = android.shown();
    if shown.is_empty() {
        return;
    }
    let ask = serde_json::json!({ "module": lemnos_notices::MODULE, "name": "list", "input": {} });
    let Ok(list) = link.call("module_query", ask) else {
        return;
    };
    let Some(rows) = list.as_array() else {
        return;
    };
    for chat in shown {
        if !rows
            .iter()
            .any(|r| r["id"] == chat.as_str() && r["unread"] == true)
        {
            android.cancel(&chat);
        }
    }
}

impl Watch {
    /// Goes on from what was heard before, if anything was.
    pub fn open(folder: PathBuf) -> Self {
        let file = folder.join(HEARD);
        let heard = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file,
            heard,
            cleared: false,
        }
    }

    /// Nothing that ends from here on until the next look is missed, only never told.
    fn forget(&mut self, android: &dyn Android) {
        android.working(false);
        android.keep(false);
        self.heard = Heard::default();
        let _ = std::fs::remove_file(&self.file);
    }

    /// One look. `on` is this phone's own choice to listen.
    pub fn look(&mut self, link: &impl EngineLink, android: &dyn Android, on: bool, now: &Now) {
        let status = link.status();
        if !status.paired && !self.cleared {
            android.clear();
        }
        self.cleared = !status.paired;
        if status.paired {
            read(link, android);
        }
        if !status.paired || !on {
            self.forget(android);
            return;
        }
        // The Mac's, as last read while it is away.
        let core = link.call("settings_get", Value::Null).ok().or_else(|| {
            link.saved("settings_get", Value::Null)
                .map(|saved| saved.value)
        });
        let settings = Settings::read(&core.unwrap_or_default());
        match android.permission() {
            Permission::Granted if settings.any() => android.keep(true),
            // Android has not said yet.
            Permission::Unavailable => return,
            _ => {
                self.forget(android);
                return;
            }
        }
        let mac = link.engine_id();
        if self.heard.engine != mac {
            if self.heard.engine.is_some() {
                android.clear();
            }
            self.heard = Heard {
                engine: mac.clone(),
                rules: Rules::default(),
            };
        }
        let Ok(page) = link.call("module_query", lemnos_notices::question()) else {
            return;
        };
        let moment = Moment {
            minute: now.minute,
            minute_of: now.minute_of,
            not_before: now.at - HOURS,
            open: now.open,
        };
        let found = self.heard.rules.observe(&page, &settings, &moment);
        // Kept before it is shown: ended in between, the phone says it once at most.
        let kept = Heard {
            engine: self.heard.engine.clone(),
            rules: self.heard.rules.kept(),
        };
        if let Ok(bytes) = serde_json::to_vec(&kept) {
            let _ = std::fs::write(&self.file, bytes);
        }
        if let Some(oldest) = found.iter().map(|notice| notice.ended).min()
            && now.at - oldest >= LATE
        {
            android.late(oldest);
        }
        // Oldest first, so that the newest ends up on top.
        for notice in found.into_iter().rev() {
            android.post(&Posting::from(notice), mac.as_deref().unwrap_or_default());
        }
        let runs = page["runs"].as_array();
        android.working(runs.is_some_and(|runs| runs.iter().any(|r| r["outcome"] == "working")));
    }
}

#[cfg(test)]
mod tests;
