//! Chat: the chat library as an engine module. See `docs/chat-contract.md`.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use lemnos_chat::{ChatLibrary, Config, Harness, Retention, Runner, SystemClock};
use lemnos_core::{
    Ai, AiPurpose, AiTarget, AppError, Change, KeepActivity, Manifest, Module, ModuleContext, Note,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use specta::{Type, Types};

mod contracts;
mod profiles;

pub use contracts::CHAT as CONTRACT;

/// How long quitting waits for runs to end.
const PATIENCE: Duration = Duration::from_secs(6);
/// How often the settings are looked at again.
const LOOK: Duration = Duration::from_secs(2);

/// A connection the `@` picker offers.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Its id, as `ChatRow.profile` has it.
    pub id: String,
    /// What the user calls it.
    pub name: String,
    /// Which AI it is.
    pub harness: Harness,
    /// The models on offer.
    pub models: Vec<String>,
    /// The model Settings names for it; without one the tool's own default answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// Whether a new chat gets it.
    pub is_default: bool,
}

/// Something the chosen AI can be asked to do by name, with `/`.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Skill {
    /// Its bare name.
    pub name: String,
    /// What it is for.
    pub description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfSkills {
    profile: String,
    #[serde(default)]
    folder: Option<String>,
}

/// `query` names, with the TypeScript of their input and result.
pub const QUERIES: [(&str, &str, &str); 11] = [
    ("list", "{ archived?: boolean }", "ChatRow[]"),
    (
        "chat",
        "{ id: string; after?: number; before?: string }",
        "ChatView",
    ),
    ("activity", "ActivityQuery", "ActivityPage"),
    (
        "run",
        "{ id: string; after?: number; before?: string }",
        "RunView",
    ),
    ("step", "{ id: string }", "Step"),
    ("message", "{ id: string }", "Message"),
    (
        "analysis",
        "{ days: 7 | 30; harness?: Harness; day?: string }",
        "Analysis",
    ),
    ("folders", "Record<string, never>", "string[]"),
    ("profiles", "Record<string, never>", "Profile[]"),
    (
        "skills",
        "{ profile: string; folder?: string }",
        "Skill[] | null",
    ),
    ("terminalCommand", "{ chat: string }", "string"),
];

/// `act` names, with the TypeScript of their input. The `message` of `send`'s outcome is the
/// chat's id, and of `export`'s the file written.
pub const ACTS: [(&str, &str); 16] = [
    (
        "send",
        "{ chat?: string; text: string; skill?: string; profile?: string; model?: string; folder?: string }",
    ),
    (
        "answer",
        "{ chat: string; id: string; answers: string[][] }",
    ),
    ("close", "{ chat: string }"),
    ("stop", "{ chat: string }"),
    ("stopAll", "Record<string, never>"),
    ("carryOn", "{ chat: string }"),
    (
        "giveTo",
        "{ chat: string; profile: string; model?: string }",
    ),
    ("wait", "{ chat: string }"),
    ("cancelWait", "{ chat: string }"),
    ("rename", "{ chat: string; title: string }"),
    ("pin", "{ chat: string; on: boolean }"),
    ("archive", "{ chat: string; on: boolean }"),
    ("read", "{ chat: string; on: boolean }"),
    ("delete", "{ chat: string }"),
    ("deleteAll", "Record<string, never>"),
    ("export", "Record<string, never>"),
];

/// What the run list already shows, so Activity need not: no message is kept there.
const QUIET: &[&str] = &[
    "send",
    "answer",
    "close",
    "stop",
    "stopAll",
    "carryOn",
    "giveTo",
    "wait",
    "cancelWait",
    "pin",
    "archive",
    "read",
];

/// `types` with those of this module.
pub fn types(types: Types) -> Types {
    types
        .register::<lemnos_chat::ChatRow>()
        .register::<lemnos_chat::ChatView>()
        .register::<lemnos_chat::RunView>()
        .register::<lemnos_chat::ActivityQuery>()
        .register::<lemnos_chat::ActivityPage>()
        .register::<lemnos_chat::Analysis>()
        .register::<Profile>()
        .register::<Skill>()
}

/// The module.
pub struct ChatModule {
    runner: Arc<dyn Runner>,
    /// What `~` stands for: chats work in `~/Lemnos` and exports go to `~/Downloads`.
    home: PathBuf,
    open: Option<Open>,
}

struct Open {
    library: Arc<ChatLibrary>,
    ai: Ai,
    /// Dropping it ends the ticker.
    tick: Sender<()>,
    ticker: Option<JoinHandle<()>>,
}

fn retention(keep: KeepActivity) -> Retention {
    match keep {
        KeepActivity::Forever => Retention::Forever,
        KeepActivity::Year => Retention::Days365,
        KeepActivity::Days90 => Retention::Days90,
    }
}

fn failed(error: lemnos_chat::Error) -> AppError {
    use lemnos_chat::Error;
    match error {
        Error::NotFound => AppError::not_found(error.to_string()),
        Error::Refused(text) | Error::Invalid(text) => AppError::validation(text),
        Error::Storage(cause) => AppError::io("Chats could not be read or saved.", cause),
    }
}

/// Writes `bytes` to a file of its own in `folder`, readable by the user alone.
fn write_new(folder: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    for n in 1.. {
        let name = if n == 1 {
            "Lemnos chats.json".to_owned()
        } else {
            format!("Lemnos chats {n}.json")
        };
        let path = folder.join(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(mut file) => return file.write_all(bytes).map(|()| path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

impl ChatModule {
    /// Runs go to `runner`; `home` is the user's home folder.
    pub fn new(runner: Arc<dyn Runner>, home: impl Into<PathBuf>) -> Self {
        Self {
            runner,
            home: home.into(),
            open: None,
        }
    }

    fn open(&self) -> Result<&Open, AppError> {
        self.open
            .as_ref()
            .ok_or_else(|| AppError::validation("Chat is turned off."))
    }

    /// A folder as typed on a device that has no folder dialog.
    fn expand(&self, input: &mut Value) {
        let Some(folder) = input.get_mut("folder") else {
            return;
        };
        let full = folder.as_str().and_then(|typed| {
            if typed == "~" {
                Some(self.home.clone())
            } else {
                typed.strip_prefix("~/").map(|rest| self.home.join(rest))
            }
        });
        if let Some(full) = full {
            *folder = json!(full.to_string_lossy());
        }
    }

    fn export(&self, library: &ChatLibrary) -> Result<String, AppError> {
        let export = library.export().map_err(failed)?;
        let bytes = serde_json::to_vec_pretty(&export)
            .map_err(|e| AppError::validation(format!("The chats could not be written: {e}.")))?;
        // A refusal, so that a folder that cannot be written does not stop Chat.
        write_new(&self.home.join("Downloads"), &bytes)
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|e| AppError::validation(format!("The export could not be saved: {e}.")))
    }
}

impl Module for ChatModule {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "chat",
            name: "Chat",
            description: "Chats with AI.",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: CONTRACT,
            undo_survives_restart: false,
            ai_purposes: vec![AiPurpose {
                id: "reply",
                label: "Answering in a chat",
                light: false,
            }],
            quiet_acts: QUIET,
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.stop()?;
        let mut kept = ctx.core_settings().keep_activity;
        let mut config = Config::new(ctx.data_dir(), self.home.join("Lemnos"));
        config.retention = retention(kept);
        let ai = ctx.ai();
        let changed = ctx.clone();
        let library = ChatLibrary::open(
            config,
            self.runner.clone(),
            Arc::new(profiles::Connections(ai.clone())),
            Arc::new(SystemClock),
            move |_| changed.changed(),
        )
        .map_err(failed)?;
        let library = Arc::new(library);
        if let Some(notice) = library.notice() {
            ctx.record(Note {
                kind: "chat".into(),
                title: "Chats were started again".into(),
                detail: notice.into(),
                failed: true,
                ..Note::default()
            })?;
        }
        let (tick, stopped) = mpsc::channel();
        let watched = library.clone();
        let ticker = thread::Builder::new()
            .name("lemnos-chat-tick".into())
            .spawn(move || {
                while stopped.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
                    let keep = ctx.core_settings().keep_activity;
                    if keep != kept && watched.set_retention(retention(keep)).is_ok() {
                        kept = keep;
                    }
                }
            })
            .map_err(|e| AppError::io("Chat could not start.", e))?;
        self.open = Some(Open {
            library,
            ai,
            tick,
            ticker: Some(ticker),
        });
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        if let Some(mut open) = self.open.take() {
            drop(open.tick);
            if let Some(ticker) = open.ticker.take() {
                // A ticker that panicked has nothing left to stop.
                let _ = ticker.join();
            }
            open.library.shutdown(PATIENCE);
        }
        Ok(())
    }

    fn query(&self, name: &str, mut input: Value) -> Result<Value, AppError> {
        let open = self.open()?;
        // `ended` is for the hosts' notices: the interface has no types for it.
        if name != "ended" && !QUERIES.iter().any(|(query, ..)| *query == name) {
            return Err(AppError::not_found(format!(
                "There is nothing called {name} to read."
            )));
        }
        if name == "skills" {
            self.expand(&mut input);
            let of: OfSkills = serde_json::from_value(input)
                .map_err(|e| AppError::validation(format!("Not understood: {e}")))?;
            let folder = of
                .folder
                .map_or_else(|| self.home.join("Lemnos"), PathBuf::from);
            let skills: Option<Vec<_>> = open.ai.skills(&of.profile, &folder).map(|found| {
                found
                    .into_iter()
                    .map(|s| Skill {
                        name: s.name,
                        description: s.description,
                    })
                    .collect()
            });
            return Ok(json!(skills));
        }
        if name != "profiles" {
            return open.library.query(name, input).map_err(failed);
        }
        let default = open.ai.default_profile();
        let profiles: Vec<_> = open
            .ai
            .profiles()
            .into_iter()
            .map(|p| Profile {
                is_default: default.as_ref() == Some(&p.id),
                harness: profiles::harness(&p.target),
                default_model: match &p.target {
                    AiTarget::Tool { model, .. } => model.clone(),
                    AiTarget::Endpoint { .. } => None,
                },
                id: p.id,
                name: p.name,
                models: p.models,
            })
            .collect();
        Ok(json!(profiles))
    }

    fn act(&mut self, name: &str, mut input: Value) -> Result<Change, AppError> {
        let library = self.open()?.library.clone();
        if !ACTS.iter().any(|(act, _)| *act == name) {
            return Err(AppError::not_found(format!(
                "There is no action called {name}."
            )));
        }
        let (title, message) = match name {
            "send" => {
                self.expand(&mut input);
                let chat = library.act(name, input).map_err(failed)?;
                ("Sent", chat.as_str().unwrap_or_default().to_owned())
            }
            "export" => ("Chats exported", self.export(&library)?),
            _ => {
                library.act(name, input).map_err(failed)?;
                let title = match name {
                    "rename" => "Chat renamed",
                    "delete" => "Chat deleted",
                    "deleteAll" => "All chats deleted",
                    _ => "Done",
                };
                (title, format!("{title}."))
            }
        };
        Ok(Change {
            message,
            undo: None,
            // Never a chat's title, which is the start of its first message.
            title: title.into(),
            detail: "Chat".into(),
            item: None,
        })
    }
}

impl Drop for ChatModule {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
