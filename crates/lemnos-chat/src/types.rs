//! The shapes of `docs/chat-contract.md`. Times are Unix milliseconds.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A command-line AI tool, or an own AI address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Harness {
    /// Claude.
    Claude,
    /// Codex.
    Codex,
    /// `CommandCode`.
    CommandCode,
    /// Address.
    Address,
}

/// What a runner needs to work as one profile. Holds a secret: never stored or exported here.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProfileAccess {
    /// `harness`.
    pub harness: Harness,
    /// `home`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    /// `tokenFile`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_file: Option<String>,
    /// `url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// `key`.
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

/// One run to be started.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    /// `profile`.
    pub profile: ProfileAccess,
    /// `model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `folder`.
    pub folder: String,
    /// `session`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// `prompt`.
    pub prompt: String,
}

/// What a runner reports about one run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RunEvent {
    /// The session to resume later.
    Session {
        /// The harness's own id.
        id: String,
    },
    /// The model that works.
    Model {
        /// Its name.
        model: String,
    },
    /// Added words of the answer.
    Text {
        /// The words.
        text: String,
    },
    /// A finished message, replacing its added words.
    Answer {
        /// The whole message.
        text: String,
    },
    /// A step begun; the same key again updates or ends it.
    Step {
        /// The report.
        step: StepReport,
    },
    /// The run's use so far.
    Usage {
        /// The totals.
        usage: Usage,
    },
    /// The plan allows no more work.
    Limit {
        /// When it allows more again, if known.
        #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resets_at: Option<i64>,
    },
    /// Exactly once, last.
    Ended {
        /// How it ended.
        outcome: Ending,
        /// Why, if the runner says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// How a runner says a run ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    /// Done.
    Done,
    /// Failed.
    Failed,
    /// Stopped.
    Stopped,
}

/// One thing a harness reported doing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StepReport {
    /// `key`.
    pub key: String,
    /// `parent`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// `kind`.
    pub kind: StepKind,
    /// `label`.
    pub label: String,
    /// `state`.
    pub state: StepState,
    /// `command`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// `output`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// `exit_code`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// `files`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileChange>>,
    /// `links`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Vec<Link>>,
    /// `thinking`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    /// `reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What sort of step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum StepKind {
    /// Think.
    Think,
    /// Read.
    Read,
    /// Change.
    Change,
    /// Run.
    Run,
    /// Web.
    Web,
    /// Helper.
    Helper,
    /// Plan.
    Plan,
    /// Other.
    Other,
}

/// Where a step stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    /// Working.
    Working,
    /// Done.
    Done,
    /// Failed.
    Failed,
    /// Blocked.
    Blocked,
}

/// A file the harness named.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// `path`.
    pub path: String,
    /// `added`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    /// `removed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    /// `diff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// A page a step used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// `title`.
    pub title: String,
    /// `url`.
    pub url: String,
}

/// Tokens and cost of a run.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// `input`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub input: u64,
    /// `cache_read`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub cache_read: u64,
    /// `cache_write`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub cache_write: u64,
    /// `output`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub output: u64,
    /// `usd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    /// `estimated`.
    pub estimated: bool,
}

/// Where a chat stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum ChatState {
    /// Idle.
    Idle,
    /// Queued.
    Queued,
    /// Working.
    Working,
    /// Limited.
    Limited,
    /// Waiting.
    Waiting,
    /// Failed.
    Failed,
    /// Stopped.
    Stopped,
    /// Interrupted.
    Interrupted,
}

/// A chat in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChatRow {
    /// `id`.
    pub id: String,
    /// `title`.
    pub title: String,
    /// `state`.
    pub state: ChatState,
    /// `unread`.
    pub unread: bool,
    /// `pinned`.
    pub pinned: bool,
    /// `archived`.
    pub archived: bool,
    /// `profile`.
    pub profile: String,
    /// `harness`.
    pub harness: Harness,
    /// `model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `folder`.
    pub folder: String,
    /// `latest`.
    pub latest: String,
    /// `at`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub at: i64,
    /// `began`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began: Option<i64>,
    /// `step`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// `queue_place`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_place: Option<u32>,
    /// `resets_at`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<i64>,
    /// `reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// One chat, whole or since a `rev`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChatView {
    /// `chat`.
    pub chat: ChatRow,
    /// `rev`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub rev: i64,
    /// `messages`.
    pub messages: Vec<Message>,
    /// `runs`.
    pub runs: Vec<RunRow>,
    /// `steps`.
    pub steps: Vec<Step>,
}

/// Who said a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Sender {
    /// User.
    User,
    /// Ai.
    Ai,
}

/// Sent and not yet taken up, being written, or done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum MessageState {
    /// Sent.
    Sent,
    /// Writing.
    Writing,
    /// Done.
    Done,
}

/// What the user or the AI said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// `id`.
    pub id: String,
    /// `rev`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub rev: i64,
    /// `from`.
    pub from: Sender,
    /// `text`.
    pub text: String,
    /// `at`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub at: i64,
    /// `run`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// `harness`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<Harness>,
    /// `state`.
    pub state: MessageState,
}

/// A stored step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// What was reported.
    #[serde(flatten)]
    pub report: StepReport,
    /// `id`.
    pub id: String,
    /// `run`.
    pub run: String,
    /// `rev`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub rev: i64,
    /// `began`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub began: i64,
    /// `ended`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// Whether output, thinking and diffs were dropped for age.
    pub trimmed: bool,
}

/// How a run went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Working.
    Working,
    /// Done.
    Done,
    /// Failed.
    Failed,
    /// Stopped.
    Stopped,
    /// Limited.
    Limited,
    /// Interrupted.
    Interrupted,
}

/// A run in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RunRow {
    /// `id`.
    pub id: String,
    /// `chat`.
    pub chat: String,
    /// `title`.
    pub title: String,
    /// `ask`.
    pub ask: String,
    /// `profile`.
    pub profile: String,
    /// `harness`.
    pub harness: Harness,
    /// `model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `outcome`.
    pub outcome: Outcome,
    /// `reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// `began`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub began: i64,
    /// `ended`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// `usage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// `blocked`.
    pub blocked: u32,
    /// `files`.
    pub files: Vec<String>,
    /// `steps`.
    pub steps: u32,
}

/// One run in full.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    /// `run`.
    pub run: RunRow,
    /// `answer`.
    pub answer: String,
    /// `rev`.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub rev: i64,
    /// `steps`.
    pub steps: Vec<Step>,
}

/// Which runs Activity shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Copy, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum ActivityFilter {
    /// All.
    All,
    /// Files.
    Files,
    /// Commands.
    Commands,
    /// Web.
    Web,
    /// Trouble.
    Trouble,
}

/// What Activity is asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ActivityQuery {
    /// `filter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<ActivityFilter>,
    /// `search`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// `before`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
}

/// One page of Activity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ActivityPage {
    /// `runs`.
    pub runs: Vec<RunRow>,
    /// `counts`.
    pub counts: BTreeMap<ActivityFilter, u32>,
    /// `more`.
    pub more: bool,
}

/// Cost, which AI, and what went wrong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// `usd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    /// `previous_usd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_usd: Option<f64>,
    /// `estimated`.
    pub estimated: bool,
    /// `unpriced`.
    pub unpriced: u32,
    /// `days`.
    pub days: Vec<Day>,
    /// `harnesses`.
    pub harnesses: Vec<HarnessSummary>,
    /// `failures`.
    pub failures: Vec<Failure>,
    /// `longest`.
    pub longest: Vec<RunRow>,
}

/// One local day and its cost by harness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// `day`.
    pub day: String,
    /// `by_harness`.
    pub by_harness: BTreeMap<Harness, f64>,
    /// `runs`.
    pub runs: u32,
}

/// One harness compared.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HarnessSummary {
    /// `harness`.
    pub harness: Harness,
    /// `runs`.
    pub runs: u32,
    /// `finished`.
    pub finished: u32,
    /// `median_ms`.
    #[cfg_attr(feature = "specta", specta(type = Option<f64>))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub median_ms: Option<i64>,
    /// `usd_per_run`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd_per_run: Option<f64>,
}

/// A reason runs went wrong; `last` is the newest such run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// `reason`.
    pub reason: String,
    /// `runs`.
    pub runs: u32,
    /// `last`.
    pub last: String,
    /// `by_harness`.
    pub by_harness: BTreeMap<Harness, u32>,
}

/// `send`: no `chat` begins one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Send {
    /// The chat written to.
    #[serde(default)]
    pub chat: Option<String>,
    /// The message.
    pub text: String,
    /// Another profile hands the chat over.
    #[serde(default)]
    pub profile: Option<String>,
    /// The model to use from now on.
    #[serde(default)]
    pub model: Option<String>,
    /// The work folder of a new chat.
    #[serde(default)]
    pub folder: Option<String>,
}

/// What an export holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Export {
    /// The shape's version.
    pub version: u32,
    /// When it was made.
    #[cfg_attr(feature = "specta", specta(type = f64))]
    pub exported_at: i64,
    /// Every chat, in full.
    pub chats: Vec<ChatView>,
}
