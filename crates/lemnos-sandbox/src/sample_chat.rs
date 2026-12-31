//! A made-up harness and invented chats, so the screens can be tried with no real AI.
//!
//! [`ScriptedRunner`] answers whatever is sent with a few steps. Words in the message choose
//! another ending: `fail` fails, `limit` reaches a limit that resets in two hours (with
//! `no time` also in it, one that does not say when), `slow` works for ten minutes and
//! `a while` for a minute and a half. `ask me` makes it ask two questions and wait for the answers.
//! `wake me` makes it go on by itself a little after its answer, as when a background job ends.
//! A message sent while it works is taken in at its next step, and a chat's tool stays open until
//! it is closed.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lemnos_chat::{
    Answers, ChatLibrary, ChatState, Choice, Config, Ending, EventSink, FileChange, Harness, Link,
    OwnTurn, Profile, ProfileAccess, Profiles, Question, RunEvent, RunHandle, RunRequest, Runner,
    Send as Sending, StepKind, StepReport, StepState, SystemClock, Usage,
};
use lemnos_core::{AiDraft, AiTarget, AiTool, AppError, Caller, Engine, ModuleState};
use serde_json::json;

/// How long one thing takes on screen.
const PACE: Duration = Duration::from_millis(700);
const HOURS: i64 = 2 * 60 * 60 * 1000;
/// Marks a data folder whose chats are invented.
const MARK: &str = "invented";

/// Answers from a script, in real threads, so work is seen happening.
pub struct ScriptedRunner {
    pace: Duration,
    sessions: AtomicU64,
    open: Arc<Open>,
    offered: Arc<Mutex<Option<Offered>>>,
}

/// Where a turn it begins by itself is offered.
type Offered = Box<dyn Fn(OwnTurn) -> Option<EventSink> + std::marker::Send + Sync>;

/// Goes on by itself, as when something left running ends.
fn wake(offered: &Mutex<Option<Offered>>, chat: String, harness: Harness, pace: Duration) {
    thread::sleep(pace * 3);
    let stop = Arc::new(AtomicBool::new(false));
    let heard: Arc<Mutex<Heard>> = Arc::default();
    let handle = Box::new(Handle {
        stop: stop.clone(),
        thread: Mutex::new(None),
        heard: heard.clone(),
        hears: true,
    });
    let why = "A background job ended: Sleep, then say ready".into();
    let events = lock(offered)
        .as_ref()
        .and_then(|offered| offered(OwnTurn { chat, why, handle }));
    let Some(events) = events else {
        return;
    };
    let script = Script {
        pace,
        stop,
        events: Arc::new(events),
        heard,
    };
    let done = || -> Result<(), Stopped> {
        script.step(StepReport {
            command: Some("cat ready.txt".into()),
            output: Some("ready".into()),
            exit_code: Some(0),
            state: StepState::Done,
            ..step("own-1", StepKind::Run, "Read what the job printed")
        })?;
        let mut answer = "The job finished and printed \"ready\".".to_owned();
        script.close_ears(&mut answer);
        script.say(RunEvent::Answer { text: answer });
        script.say(RunEvent::Usage {
            usage: usage(harness, 90),
        });
        Ok(())
    };
    let outcome = match done() {
        Ok(()) => Ending::Done,
        Err(Stopped) => Ending::Stopped,
    };
    script.say(RunEvent::Ended {
        outcome,
        reason: None,
    });
}

/// The chats whose pretend tool is open, and who is told when that changes.
#[derive(Default)]
struct Open {
    chats: Mutex<Vec<String>>,
    watcher: Mutex<Option<Box<dyn Fn() + std::marker::Send + Sync>>>,
}

impl Open {
    fn change(&self, change: impl FnOnce(&mut Vec<String>)) {
        change(&mut lock(&self.chats));
        if let Some(watcher) = lock(&self.watcher).as_ref() {
            watcher();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What reaches a script while it works.
#[derive(Default)]
struct Heard {
    said: Vec<(String, String)>,
    /// The words of the messages taken in.
    took: Vec<String>,
    answers: Option<Answers>,
    ended: bool,
}

impl ScriptedRunner {
    /// With `pace` between one report and the next.
    pub fn new(pace: Duration) -> Self {
        Self {
            pace,
            sessions: AtomicU64::new(0),
            open: Arc::default(),
            offered: Arc::default(),
        }
    }
}

impl Default for ScriptedRunner {
    fn default() -> Self {
        Self::new(PACE)
    }
}

struct Script {
    pace: Duration,
    stop: Arc<AtomicBool>,
    events: Arc<EventSink>,
    heard: Arc<Mutex<Heard>>,
}

/// Why a script ended early.
struct Stopped;

impl Script {
    fn say(&self, event: RunEvent) {
        (self.events)(event);
    }

    fn pause(&self, long: Duration) -> Result<(), Stopped> {
        let until = Instant::now() + long;
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err(Stopped);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(Duration::from_millis(20)));
        }
    }

    /// Takes in what was said since the last look.
    fn hear(&self) {
        let said = std::mem::take(&mut lock(&self.heard).said);
        for (id, text) in said {
            lock(&self.heard).took.push(text);
            self.say(RunEvent::Took { id });
        }
    }

    /// Takes in the last of what was said, and names it in the answer. Under one lock, so that
    /// nothing is taken after the last look.
    fn close_ears(&self, answer: &mut String) {
        loop {
            self.hear();
            let mut heard = lock(&self.heard);
            if heard.said.is_empty() {
                heard.ended = true;
                if !heard.took.is_empty() {
                    *answer = format!("{answer}. You then added: {}", heard.took.join("; "));
                }
                return;
            }
        }
    }

    /// Asks, and waits for the answers.
    fn ask(&self) -> Result<Answers, Stopped> {
        let choice = |label: &str, description: &str| Choice {
            label: label.into(),
            description: Some(description.into()),
        };
        self.say(RunEvent::Asked {
            id: "sample-question".into(),
            questions: vec![
                Question {
                    question: "Which bed should be planted first?".into(),
                    header: Some("Bed".into()),
                    options: vec![
                        choice("North", "The shady one"),
                        choice("South", "The sunny one"),
                    ],
                    multi: false,
                },
                Question {
                    question: "What should go in it?".into(),
                    header: Some("Plants".into()),
                    options: vec![
                        choice("Beans", "Climbing"),
                        choice("Basil", "For the kitchen"),
                    ],
                    multi: true,
                },
            ],
        });
        loop {
            if let Some(answers) = lock(&self.heard).answers.take() {
                self.say(RunEvent::AskEnded {
                    id: "sample-question".into(),
                });
                return Ok(answers);
            }
            self.pause(Duration::from_millis(20))?;
        }
    }

    /// A step seen working, then ended as `step` says.
    fn step(&self, step: StepReport) -> Result<(), Stopped> {
        self.say(RunEvent::Step {
            step: StepReport {
                state: StepState::Working,
                output: None,
                exit_code: None,
                ..step.clone()
            },
        });
        self.pause(self.pace)?;
        self.say(RunEvent::Step { step });
        self.hear();
        Ok(())
    }
}

fn step(key: &str, kind: StepKind, label: &str) -> StepReport {
    StepReport {
        key: key.into(),
        kind,
        label: label.into(),
        state: StepState::Done,
        ..StepReport::default()
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// What the user last said: a hand-over puts the earlier work before it.
fn asked(prompt: &str) -> &str {
    prompt
        .rsplit("--- The user now says ---")
        .next()
        .unwrap_or_default()
        .trim()
}

fn usage(harness: Harness, output: u64) -> Usage {
    Usage {
        input: 900,
        cache_read: 4200,
        cache_write: 600,
        output,
        usd: (harness == Harness::Claude).then_some(0.012),
        estimated: false,
    }
}

fn play(script: &Script, request: &RunRequest) -> Result<(Ending, Option<String>), Stopped> {
    let harness = request.profile.harness;
    let words = asked(&request.prompt).to_lowercase();
    let mut answer = format!(
        "This answer was made up by the Sandbox. You asked: {}",
        asked(&request.prompt)
    );
    script.pause(script.pace)?;
    if harness != Harness::Address {
        script.step(StepReport {
            thinking: Some("Looking at what was asked before touching anything.".into()),
            ..step("1", StepKind::Think, "Thought about it")
        })?;
        script.step(StepReport {
            output: Some("# Garden planner\nAn invented project.".into()),
            ..step("2", StepKind::Read, "Read README.md")
        })?;
        script.say(RunEvent::Usage {
            usage: usage(harness, 120),
        });
    }
    let long = if words.contains("slow") {
        Some(Duration::from_mins(10))
    } else if words.contains("a while") {
        Some(Duration::from_secs(90))
    } else {
        None
    };
    if let Some(long) = long {
        let until = Instant::now() + long;
        let mut n = 0;
        while Instant::now() < until {
            n += 1;
            script.step(StepReport {
                command: Some(format!("make check PART={n}")),
                output: Some(format!("part {n} of the invented checks passed")),
                exit_code: Some(0),
                ..step(&format!("long-{n}"), StepKind::Run, "Ran the checks")
            })?;
            script.pause(script.pace * 4)?;
        }
    }
    if words.contains("limit") {
        let resets_at = (!words.contains("no time")).then(|| now() + HOURS);
        script.say(RunEvent::Limit { resets_at });
        return Ok((Ending::Failed, None));
    }
    if words.contains("fail") {
        script.step(StepReport {
            command: Some("make test".into()),
            output: Some("1 invented test failed".into()),
            exit_code: Some(2),
            state: StepState::Failed,
            ..step("3", StepKind::Run, "Ran the tests")
        })?;
        return Ok((Ending::Failed, Some("The tests did not pass.".into())));
    }
    if harness != Harness::Address {
        script.step(StepReport {
            links: Some(vec![Link {
                title: "An example page".into(),
                url: "https://example.com/".into(),
            }]),
            ..step("4", StepKind::Web, "Searched the web")
        })?;
        script.step(StepReport {
            files: Some(vec![FileChange {
                path: "README.md".into(),
                added: Some(2),
                removed: Some(1),
                diff: Some("@@ -1,2 +1,3 @@\n # Garden planner\n-An invented project.\n+An invented project for trying Lemnos.\n+Nothing here is real.\n".into()),
            }]),
            ..step("5", StepKind::Change, "Changed README.md")
        })?;
        script.step(StepReport {
            command: Some("make test".into()),
            output: Some("12 invented tests passed".into()),
            exit_code: Some(0),
            ..step("6", StepKind::Run, "Ran the tests")
        })?;
    }
    if words.contains("ask me") {
        let answers = script.ask()?;
        let picked: Vec<_> = answers.iter().map(|a| a.join(" and ")).collect();
        answer = format!("{answer}. You picked: {}", picked.join("; "));
    }
    script.close_ears(&mut answer);
    for part in answer.split_inclusive(' ') {
        script.say(RunEvent::Text { text: part.into() });
        script.pause(script.pace / 20)?;
    }
    script.say(RunEvent::Answer { text: answer });
    script.say(RunEvent::Usage {
        usage: usage(harness, 420),
    });
    Ok((Ending::Done, None))
}

struct Handle {
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    heard: Arc<Mutex<Heard>>,
    /// Whether it can be spoken to, which an own address cannot.
    hears: bool,
}

impl RunHandle for Handle {
    fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    fn say(&self, text: &str, id: &str) -> bool {
        let mut heard = lock(&self.heard);
        let may = self.hears && !heard.ended && !self.stop.load(Ordering::SeqCst);
        if may {
            heard.said.push((id.into(), text.into()));
        }
        may
    }

    fn answer(&self, question_id: &str, answers: Answers) -> bool {
        let may = question_id == "sample-question" && !self.stop.load(Ordering::SeqCst);
        if may {
            lock(&self.heard).answers = Some(answers);
        }
        may
    }

    fn wait(&self) {
        let mut slot = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if slot
            .as_ref()
            .is_some_and(|t| t.thread().id() != thread::current().id())
            && let Some(thread) = slot.take()
        {
            let _ = thread.join();
        }
    }
}

impl Runner for ScriptedRunner {
    fn end_left_over(&self, _: &[lemnos_chat::ProcessId]) {}

    fn open(&self) -> Vec<String> {
        lock(&self.open.chats).clone()
    }

    fn close(&self, chat: &str) {
        self.open.change(|open| open.retain(|c| c != chat));
    }

    fn close_all(&self) {
        self.open.change(Vec::clear);
    }

    fn watch_open(&self, changed: Box<dyn Fn() + std::marker::Send + Sync>) {
        *lock(&self.open.watcher) = Some(changed);
    }

    fn watch_turns(&self, offered: Offered) {
        *lock(&self.offered) = Some(offered);
    }

    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle> {
        let stop = Arc::new(AtomicBool::new(false));
        let session = request
            .session
            .clone()
            .unwrap_or_else(|| format!("sample-{}", self.sessions.fetch_add(1, Ordering::SeqCst)));
        let script = Script {
            pace: self.pace,
            stop: stop.clone(),
            events: Arc::new(events),
            heard: Arc::default(),
        };
        let heard = script.heard.clone();
        let listens = request.profile.harness != Harness::Address;
        let open = self.open.clone();
        let offered = self.offered.clone();
        let pace = self.pace;
        let sink = script.events.clone();
        let thread = thread::Builder::new().spawn(move || {
            if request.profile.harness != Harness::Address {
                script.say(RunEvent::Session { id: session });
            }
            let model = request
                .model
                .clone()
                .unwrap_or_else(|| "sample-small".into());
            script.say(RunEvent::Model { model });
            let (outcome, reason) = play(&script, &request).unwrap_or((Ending::Stopped, None));
            if listens && !request.chat.is_empty() {
                open.change(|open| {
                    if !open.contains(&request.chat) {
                        open.push(request.chat.clone());
                    }
                });
            }
            script.say(RunEvent::Ended { outcome, reason });
            let wakes = asked(&request.prompt).to_lowercase().contains("wake me");
            if wakes && listens && outcome == Ending::Done {
                wake(&offered, request.chat, request.profile.harness, pace);
            }
        });
        if thread.is_err() {
            sink(RunEvent::Ended {
                outcome: Ending::Failed,
                reason: Some("The run could not be started.".into()),
            });
        }
        Box::new(Handle {
            stop,
            thread: Mutex::new(thread.ok()),
            heard,
            hears: listens,
        })
    }
}

/// The invented connections, as (name, target).
fn connections() -> [(&'static str, AiTarget); 4] {
    let tool = |tool| AiTarget::Tool {
        tool,
        model: None,
        token_file: None,
        config_folder: None,
    };
    [
        ("Claude", tool(AiTool::Claude)),
        ("Codex", tool(AiTool::Codex)),
        ("Command Code", tool(AiTool::CommandCode)),
        (
            "Own server",
            AiTarget::Endpoint {
                address: "http://127.0.0.1:11434/v1".into(),
                model: "sample-small".into(),
            },
        ),
    ]
}

struct Sample(Vec<Profile>);

impl Profiles for Sample {
    fn profile(&self, id: &str) -> Option<Profile> {
        self.0.iter().find(|p| p.id == id).cloned()
    }

    fn default_profile(&self) -> Option<String> {
        self.0.first().map(|p| p.id.clone())
    }
}

/// The connections' ids and harnesses, adding them when there are none.
fn profiles(engine: &Engine) -> Result<Vec<Profile>, AppError> {
    if engine.ai_view().connections.is_empty() {
        let here = Caller::here(engine);
        for (name, target) in connections() {
            let draft = AiDraft {
                id: None,
                name: name.into(),
                target,
                key: None,
                light_model: None,
            };
            engine.ai_connection_save(&here, &draft)?;
        }
    }
    Ok(engine
        .ai_view()
        .connections
        .into_iter()
        .map(|c| Profile {
            access: ProfileAccess {
                harness: match c.target {
                    AiTarget::Endpoint { .. } => Harness::Address,
                    AiTarget::Tool { tool, .. } => match tool {
                        AiTool::Claude => Harness::Claude,
                        AiTool::Codex => Harness::Codex,
                        AiTool::CommandCode => Harness::CommandCode,
                    },
                },
                ..ProfileAccess::default()
            },
            id: c.id,
            name: c.name,
            model: None,
        })
        .collect())
}

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("modules").join("chat")
}

fn broken(error: impl std::fmt::Display) -> AppError {
    AppError::validation(format!("The invented chats could not be made: {error}"))
}

/// Forgets that the chats are invented, so that none are added to them.
pub(crate) fn unmark(data_dir: &Path) {
    // Usually there is none.
    let _ = fs::remove_file(folder(data_dir).join(MARK));
}

/// Writes the chats of the past afresh, before the module opens them: one finished, failed,
/// stopped, waiting and interrupted each, and a limit with and without a time.
pub(crate) fn past(engine: &Engine) -> Result<(), AppError> {
    let profiles = profiles(engine)?;
    let ids: Vec<_> = profiles.iter().map(|p| p.id.clone()).collect();
    let data_dir = engine.data_dir();
    let dir = folder(data_dir);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(broken)?;
    }
    let library = ChatLibrary::open(
        Config::new(&dir, data_dir.join("Lemnos")),
        Arc::new(ScriptedRunner::new(Duration::from_millis(1))),
        Arc::new(Sample(profiles)),
        Arc::new(SystemClock),
        |_| {},
    )
    .map_err(broken)?;
    let send = |ask: &str, profile: usize| -> Result<String, AppError> {
        library
            .send(Sending {
                text: ask.into(),
                profile: ids.get(profile % ids.len().max(1)).cloned(),
                ..Sending::default()
            })
            .map_err(broken)
    };
    let settle = |chat: &str| {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            let state = library.chat(chat, None).map(|view| view.chat.state);
            if !matches!(state, Ok(ChatState::Working | ChatState::Queued)) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    };
    for (ask, profile) in [
        ("Tidy the invented recipe site", 0),
        ("Summarise the sample notes", 3),
        ("Fix the weather sample, then fail", 1),
        ("Rename the sample photos: limit, no time", 2),
        ("Draft the invented release notes: limit", 1),
        ("Sort the made-up invoices: limit", 0),
    ] {
        let chat = send(ask, profile)?;
        settle(&chat);
        if ask.starts_with("Sort") {
            library.wait(&chat).map_err(broken)?;
        }
    }
    let stopped = send("Index the sample library, slow", 1)?;
    library.stop(&stopped).map_err(broken)?;
    settle(&stopped);
    // Left working: closing the library is what a quit is.
    send("Convert the sample data, slow", 0)?;
    library.shutdown(Duration::from_secs(5));
    fs::write(dir.join(MARK), "").map_err(broken)
}

/// Sends the chats that are seen at work: three with live steps, and a fourth that queues.
pub(crate) fn present(engine: &Engine) -> Result<(), AppError> {
    let on = engine
        .modules()
        .iter()
        .any(|m| m.id == "chat" && m.status == ModuleState::On);
    if !on || !folder(engine.data_dir()).join(MARK).exists() {
        return Ok(());
    }
    let here = Caller::here(engine);
    let ids: Vec<_> = engine
        .ai_view()
        .connections
        .into_iter()
        .map(|c| c.id)
        .collect();
    for (ask, profile) in [
        ("Watch the sample build, slow", 0),
        ("Refactor the toy parser, slow", 1),
        ("Check the example links for a while", 2),
        ("Write the invented changelog", 0),
    ] {
        let input = json!({ "text": ask, "profile": ids.get(profile % ids.len().max(1)) });
        engine.act(&here, "chat", "send", input)?;
    }
    Ok(())
}
