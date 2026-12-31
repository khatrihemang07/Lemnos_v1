//! The shapes of `docs/chat-contract.md`. Times are Unix milliseconds.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use lemnos_harness::{
    Ending, FileChange, Harness, Link, ProcessId, ProfileAccess, RunEvent, RunRequest, StepKind,
    StepReport, StepState, Usage,
};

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
// Separate facts, not one state.
#[allow(clippy::struct_excessive_bools)]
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
    /// The model to show: the one picked, else the one the last run reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The model the person picked for the chat; none leaves it to the tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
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
    /// Steps now at work; `step` names the one of them that began first.
    pub steps_working: u32,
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
    /// Whether the chat's tool is open.
    pub open: bool,
    /// How many commands the tool started still run; none is said while the chat is at work.
    pub running: u32,
    /// What it asks. The state stays working; the chat needs the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<Ask>,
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
    /// There are steps made before these: ask with `before` the first one's id.
    pub older: bool,
    /// More has changed than fitted: ask again with `after` this `rev`.
    pub more: bool,
    /// There are messages before these: ask with `before` the first one's id.
    pub older_messages: bool,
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
    /// Whether only the beginning and end are here; the query `message` gives it whole.
    pub cut: bool,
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
    /// Whether parts are left out here; the query `step` gives it whole.
    pub cut: bool,
}

/// What a chat's tool asks, waiting for an answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    /// What to answer with.
    pub id: String,
    /// What is asked, in order.
    pub questions: Vec<crate::Question>,
    /// When it was asked. Kept, not told.
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(skip))]
    pub at: i64,
}

/// A question as it is reported.
pub(crate) struct Asking {
    pub(crate) id: String,
    pub(crate) questions: Vec<crate::Question>,
}

/// A question that waits, for notices.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Waits {
    /// The run and the question, told of once.
    pub id: String,
    /// The chat to open.
    pub chat: String,
    /// Its title.
    pub title: String,
    /// When it was asked.
    pub at: i64,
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
    /// What woke the tool, when it began this run by itself: no message of ours started it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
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
    /// There are steps made before these: ask with `before` the first one's id.
    pub older: bool,
    /// More has changed than fitted: ask again with `after` this `rev`.
    pub more: bool,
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
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// `day`.
    pub day: String,
    /// `by_harness`.
    pub by_harness: BTreeMap<Harness, f64>,
    /// `runs`.
    pub runs: u32,
    /// The day's runs by harness.
    pub runs_by: BTreeMap<Harness, u32>,
    /// Those of them that gave no cost.
    pub unpriced_by: BTreeMap<Harness, u32>,
}

/// One account with a harness, compared.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HarnessSummary {
    /// `harness`.
    pub harness: Harness,
    /// `profile`.
    pub profile: String,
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
    /// The bare name of the skill the message begins with, as `/name`.
    #[serde(default)]
    pub skill: Option<String>,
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
