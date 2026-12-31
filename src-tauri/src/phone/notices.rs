//! The phone's notices: while paired, chosen and wanted, it keeps Lemnos listening to the Mac
//! and tells what the Mac's runs come to, also those that ended while Android had ended Lemnos.

use std::path::PathBuf;

use lemnos_notices::{Moment, Posting, Rules, Settings, together};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::EngineLink;
use crate::notices::Permission;

/// What has been heard, kept from one start of the process to the next.
const HEARD: &str = "notices-heard.json";
/// How far back a run may have ended and still be told of, in milliseconds.
const HOURS: i64 = 6 * 60 * 60 * 1000;

/// What the watching asks of Android.
pub trait Android {
    /// Where the permission to show notices stands.
    fn permission(&self) -> Permission;
    /// Starts or stops listening from behind.
    fn keep(&self, on: bool);
    /// Shows a notice.
    fn post(&self, posting: &Posting);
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
}

impl Watch {
    /// Goes on from what was heard before, if anything was.
    pub fn open(folder: PathBuf) -> Self {
        let file = folder.join(HEARD);
        let heard = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { file, heard }
    }

    /// Nothing that ends from here on until the next look is missed, only never told.
    fn forget(&mut self, android: &dyn Android) {
        android.keep(false);
        self.heard = Heard::default();
        let _ = std::fs::remove_file(&self.file);
    }

    /// One look. `on` is this phone's own choice to listen.
    pub fn look(&mut self, link: &impl EngineLink, android: &dyn Android, on: bool, now: &Now) {
        let status = link.status();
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
        if self.heard.engine != status.engine_name {
            self.heard = Heard {
                engine: status.engine_name,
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
        if let Some(posting) = together(found) {
            android.post(&posting);
        }
    }
}

#[cfg(test)]
mod tests;
