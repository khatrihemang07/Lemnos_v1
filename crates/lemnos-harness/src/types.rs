//! The "Runs" types of `docs/chat-contract.md`, shaped as the chat library has them. TypeScript is
//! generated from them (feature `specta`).

use serde::{Deserialize, Serialize};

/// Which kind of AI a profile reaches.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Harness {
    /// Claude.
    #[default]
    Claude,
    /// Codex.
    Codex,
    /// Command Code.
    CommandCode,
    /// An own AI address. This crate does not run it.
    Address,
}

/// What it takes to run as one profile.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProfileAccess {
    /// The harness.
    pub harness: Harness,
    /// Another account's config folder: `CLAUDE_CONFIG_DIR` or `CODEX_HOME`, full or starting
    /// `~/`. A session can only be resumed with the folder that began it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    /// A file holding only a Claude token (`CLAUDE_CODE_OAUTH_TOKEN`), read at each start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_file: Option<String>,
    /// An own AI address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The key of an own AI address, or a Command Code API key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

impl std::fmt::Debug for ProfileAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileAccess")
            .field("harness", &self.harness)
            .field("home", &self.home)
            .field("token_file", &self.token_file)
            .field("url", &self.url)
            .field("key", &self.key.as_ref().map(|_| "(hidden)"))
            .finish()
    }
}

/// One run to start.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    /// The chat whose tool stays open for its next turn. Empty: the tool is started for this
    /// run alone and leaves with it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chat: String,
    /// Who runs it.
    pub profile: ProfileAccess,
    /// The harness's own choice when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The work folder.
    pub folder: String,
    /// The session to resume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Goes to standard input, never the command line.
    pub prompt: String,
}

/// A process, told apart from a later one with the same id by when it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProcessId {
    /// Its id.
    pub pid: i32,
    /// When it started, as `ps` says it in UTC.
    pub began: String,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    /// The harness said it finished.
    Done,
    /// It did not finish.
    Failed,
    /// Stopped on request.
    Stopped,
}

/// What a run reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunEvent {
    /// The processes of the run, the tool first, to be kept in case Lemnos quits without
    /// ending them; told again when there are more. Says nothing of what the tool has done.
    Processes {
        /// Every one seen.
        processes: Vec<ProcessId>,
    },
    /// The session, to resume it later.
    Session {
        /// The harness's id.
        id: String,
    },
    /// The session to resume is not there, so nothing was done; `Ended` follows.
    SessionMissing,
    /// The model in use.
    Model {
        /// Its name.
        model: String,
    },
    /// Added words of the answer.
    Text {
        /// The words.
        text: String,
    },
    /// A finished message; replaces its added words.
    Answer {
        /// The message.
        text: String,
    },
    /// A step begun; the same key again updates or ends it.
    Step {
        /// The whole step as it now stands.
        step: StepReport,
    },
    /// The run so far, not what was added.
    Usage {
        /// The totals.
        usage: Usage,
    },
    /// A message given with `say` was taken in by the tool.
    Took {
        /// The id it was given with.
        id: String,
    },
    /// The tool asks the user and waits for `answer`.
    Asked {
        /// The id to answer with.
        id: String,
        /// What it asks.
        questions: Vec<Question>,
    },
    /// The question is no longer open: answered, withdrawn or cut off.
    AskEnded {
        /// Its id.
        id: String,
    },
    /// The plan allows no more work.
    Limit {
        /// Unix milliseconds, when known.
        #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resets_at: Option<i64>,
    },
    /// Exactly once, last.
    Ended {
        /// How.
        outcome: Ending,
        /// Why, when not done.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// One thing a tool asks the user. A free answer is always possible.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Question {
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub options: Vec<Choice>,
    /// Whether more than one choice may be picked.
    pub multi: bool,
}

/// A choice offered with a question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[allow(missing_docs)]
pub struct Choice {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// One list for each question, in their order.
pub type Answers = Vec<Vec<String>>;

/// What kind of thing a step is.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum StepKind {
    Think,
    Read,
    Change,
    Run,
    Web,
    Helper,
    Plan,
    #[default]
    Other,
}

/// Where a step stands.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub enum StepState {
    #[default]
    Working,
    Done,
    Failed,
    Blocked,
}

/// One thing a harness reported doing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct StepReport {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub kind: StepKind,
    pub label: String,
    pub state: StepState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Vec<Link>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A file the harness named as changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[allow(missing_docs)]
pub struct FileChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// A page a step found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[allow(missing_docs)]
pub struct Link {
    pub title: String,
    pub url: String,
}

/// Tokens and dollars of a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Input read at the full price.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub input: u64,
    /// Input read from a cache.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub cache_read: u64,
    /// Input written to a cache.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub cache_write: u64,
    /// Output.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub output: u64,
    /// Absent when the model has no price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    /// The dollars were worked out from the price list, not said by the harness.
    pub estimated: bool,
}
