//! Own AI addresses as runs: they answer only, with no steps and nothing to resume.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use lemnos_core::{AiAccess, AiReport, AiRequest, AiStop, AiUsage};
use lemnos_harness::{
    Ending, EventSink, Harness, OwnTurn, ProcessId, RunEvent, RunHandle, RunRequest, Runner, Usage,
};

use crate::{Config, address, endpoint, keys};

/// As long as an answer may take.
const TIME_LIMIT: Duration = Duration::from_mins(10);
const INSTRUCTIONS: &str = "You answer in a chat. You cannot run commands, read or change files, \
    or open web pages here, so say so when asked to. Earlier parts of the chat are given as text.";

/// One runner for chats: own addresses are asked here, everything else goes to `tools`.
pub fn chat_runner(tools: Arc<dyn Runner>) -> Arc<dyn Runner> {
    Arc::new(Chats {
        tools,
        config: Arc::new(crate::Runner::new(std::path::PathBuf::new()).config),
    })
}

struct Chats {
    tools: Arc<dyn Runner>,
    config: Arc<Config>,
}

impl Runner for Chats {
    fn end_left_over(&self, processes: &[ProcessId]) {
        self.tools.end_left_over(processes);
    }

    fn open(&self) -> Vec<String> {
        self.tools.open()
    }

    fn running(&self) -> Vec<(String, u32)> {
        self.tools.running()
    }

    fn close(&self, chat: &str) {
        self.tools.close(chat);
    }

    fn close_all(&self) {
        self.tools.close_all();
    }

    fn watch_open(&self, changed: Box<dyn Fn() + Send + Sync>) {
        self.tools.watch_open(changed);
    }

    fn watch_turns(&self, offered: Box<dyn Fn(OwnTurn) -> Option<EventSink> + Send + Sync>) {
        self.tools.watch_turns(offered);
    }

    fn open_processes(&self) -> Vec<Vec<ProcessId>> {
        self.tools.open_processes()
    }

    fn start(&self, request: RunRequest, events: EventSink) -> Box<dyn RunHandle> {
        if request.profile.harness != Harness::Address {
            return self.tools.start(request, events);
        }
        // An own address never stays open; a tool the chat had before is of no use now.
        self.tools.close(&request.chat);
        let stop = AiStop::default();
        let (config, asked) = (self.config.clone(), stop.clone());
        let events = Arc::new(events);
        let theirs = events.clone();
        let thread =
            thread::Builder::new().spawn(move || answer(&config, &request, &asked, &theirs));
        if thread.is_err() {
            events(failed("The run could not be started."));
        }
        Box::new(Asking {
            stop,
            thread: Mutex::new(thread.ok()),
        })
    }
}

struct Asking {
    stop: AiStop,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl RunHandle for Asking {
    fn stop(&self) {
        self.stop.stop();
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

fn failed(reason: &str) -> RunEvent {
    RunEvent::Ended {
        outcome: Ending::Failed,
        reason: Some(reason.into()),
    }
}

fn answer(config: &Config, request: &RunRequest, stop: &AiStop, events: &EventSink) {
    let profile = &request.profile;
    let url = profile.url.as_deref().unwrap_or_default();
    let checked = address::check(url).and_then(|url| {
        let key = keys::usable(profile.key.as_deref().unwrap_or_default())?;
        Ok((url, key))
    });
    let (url, key) = match checked {
        Ok(checked) => checked,
        Err(e) => return events(failed(&e.message)),
    };
    let mut asked = AiRequest::new(AiAccess::Answer, "reply", INSTRUCTIONS, &request.prompt);
    asked.time_limit = TIME_LIMIT;
    let model = request.model.as_deref().unwrap_or_default();
    let mut report = AiReport::default();
    let answered = endpoint::ask(config, &url, model, key, &asked, stop, &mut report);
    if let Some(model) = report.model.clone() {
        events(RunEvent::Model { model });
    }
    if let Some(usage) = report.usage.as_ref() {
        events(RunEvent::Usage { usage: used(usage) });
    }
    match answered {
        _ if stop.stopped() => events(RunEvent::Ended {
            outcome: Ending::Stopped,
            reason: None,
        }),
        Ok(answer) => {
            events(RunEvent::Answer { text: answer.text });
            events(RunEvent::Ended {
                outcome: Ending::Done,
                reason: None,
            });
        }
        Err(e) => {
            if report.failure == Some(crate::error::Failure::UsageLimit.kind()) {
                events(RunEvent::Limit { resets_at: None });
            }
            events(failed(&e.message));
        }
    }
}

fn used(usage: &AiUsage) -> Usage {
    let cache_read = usage.cache_read_tokens.unwrap_or(0);
    let cache_write = usage.cache_write_tokens.unwrap_or(0);
    let all = usage.input_tokens.unwrap_or(0);
    Usage {
        input: usage
            .fresh_input_tokens
            .unwrap_or_else(|| all.saturating_sub(cache_read + cache_write)),
        cache_read,
        cache_write,
        output: usage.output_tokens.unwrap_or(0),
        usd: usage.usd,
        estimated: usage.estimated,
    }
}
