//! What is known of each connection: what its tool or address said when last asked, kept in
//! `ai-models.json` so that the models are there as soon as Lemnos starts. Who is signed in is
//! not written down.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::types::{AiAbout, AiTarget};

/// What a connection reaches. What was learned of one is true of the same service only.
pub(crate) fn service(target: &AiTarget) -> String {
    let parts = match target {
        AiTarget::Endpoint { address, .. } => serde_json::json!([address]),
        AiTarget::Tool {
            tool,
            token_file,
            config_folder,
            ..
        } => serde_json::json!([tool, token_file, config_folder]),
    };
    parts.to_string()
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    service: String,
    models: Vec<String>,
    #[serde(skip)]
    account: Option<String>,
}

#[derive(Default)]
pub(crate) struct Known(BTreeMap<String, Entry>);

impl Known {
    pub(crate) fn about(&self, connection: &str, service: &str) -> AiAbout {
        self.0
            .get(connection)
            .filter(|e| e.service == service)
            .map(|e| AiAbout {
                account: e.account.clone(),
                models: e.models.clone(),
            })
            .unwrap_or_default()
    }

    /// Keeps what was said. A tool that is slow or fails says nothing, which keeps what was
    /// known. Whether that changed anything.
    pub(crate) fn learn(&mut self, connection: &str, service: String, said: AiAbout) -> bool {
        let before = self.about(connection, &service);
        let now = AiAbout {
            account: said.account.or_else(|| before.account.clone()),
            models: if said.models.is_empty() {
                before.models.clone()
            } else {
                said.models
            },
        };
        if now == before {
            return false;
        }
        let entry = Entry {
            service,
            models: now.models,
            account: now.account,
        };
        self.0.insert(connection.into(), entry);
        true
    }
}

/// The file, and the one writer of it at a time.
pub(crate) struct KnownFile {
    path: PathBuf,
    pub(crate) writing: Mutex<()>,
}

impl KnownFile {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self {
            path,
            writing: Mutex::default(),
        }
    }

    /// Nothing is known when it cannot be read: it is all asked again.
    pub(crate) fn read(&self) -> Known {
        let entries = fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Known(entries.unwrap_or_default())
    }

    /// Called with `writing` held. A list that cannot be written is only asked for again.
    pub(crate) fn write(&self, known: &str) {
        let beside = self.path.with_extension("new");
        if fs::write(&beside, known).is_ok() {
            let _ = fs::rename(beside, &self.path);
        }
    }
}

impl Known {
    pub(crate) fn text(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_default()
    }
}
