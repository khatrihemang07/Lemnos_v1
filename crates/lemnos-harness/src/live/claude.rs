//! `claude -p --input-format stream-json`: one process for one chat. `command_lifecycle` says
//! when each message is taken up, which is what tells the turn a `result` belongs to.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::protocol::{Out, Protocol, Signal, uuid};
use crate::{Answers, Choice, Question, RunEvent, RunRequest};

/// The id of the request that readies a tool just spawned.
const INIT: &str = "init";

#[derive(Default)]
// Separate facts, not one state.
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Claude {
    ready: bool,
    /// The first prompt, until the tool is ready for it.
    waiting: Option<String>,
    /// The turn's result has come.
    over: bool,
    /// Each request to withdraw a message, by its id: the message's.
    withdrawing: HashMap<String, String>,
    /// The turn's own message, until it is taken up.
    own: Option<String>,
    started: bool,
    /// This version tells what becomes of each message.
    lifecycle: bool,
    /// Messages said and not yet taken up, by their id here.
    said: HashMap<String, String>,
    /// What the tool itself set going, by its id: how to say that it ended.
    tasks: HashMap<String, String>,
    /// Why the tool may now go on by itself.
    why: Option<String>,
    /// What it did by itself before taking up the message it was given, told once it has.
    early: Vec<String>,
    /// Each open question's request id and input.
    asked: HashMap<String, (String, Value)>,
}

impl Claude {
    fn message(out: &mut Out, id: &str, text: &str) {
        out.send(&json!({"type": "user", "uuid": id,
            "message": {"role": "user", "content": text}}));
    }

    fn start(&mut self, out: &mut Out) {
        if !self.started {
            self.started = true;
            self.own = None;
            out.signal(Signal::Started);
            for line in self.early.drain(..) {
                out.signal(Signal::Feed(line));
            }
        }
    }

    /// What becomes of a line when no message of ours is being worked on.
    fn unasked(&mut self, event: &Value, line: &str, out: &mut Out) {
        let kind = event["type"].as_str();
        let own = event["parent_tool_use_id"].is_null();
        if self.over && !self.said.is_empty() {
            // Between two turns of one run: shown where it happens.
            if kind != Some("result") {
                out.signal(Signal::Feed(line.into()));
            }
        } else if self.own.is_some() {
            // Before its message is taken up: held, so that the message is not taken for read.
            if matches!(kind, Some("system" | "stream_event" | "assistant" | "user")) {
                self.early.push(line.into());
            }
        } else if self.lifecycle
            && (own && matches!(kind, Some("stream_event" | "assistant"))
                || event["subtype"] == "init" && self.why.is_some())
        {
            self.started = true;
            self.over = false;
            let why = self.why.take();
            out.signal(Signal::Woke(
                why.unwrap_or_else(|| "Claude went on by itself".into()),
            ));
            out.signal(Signal::Feed(line.into()));
        }
    }

    /// Notes what the tool set going and which of it has ended.
    fn task(&mut self, event: &Value) {
        let id = event["task_id"].as_str().unwrap_or_default();
        match event["subtype"].as_str() {
            Some("task_started") => {
                let ended = if event["task_type"] == "local_agent" {
                    "A helper finished"
                } else {
                    "A background job ended"
                };
                let what = event["description"].as_str().unwrap_or_default();
                let why = match what.lines().next().unwrap_or_default() {
                    "" => ended.into(),
                    what => format!("{ended}: {what}"),
                };
                self.tasks.insert(id.into(), why);
            }
            // One cut off by an earlier close wakes nothing worth showing.
            Some("task_notification") if event["reason"] != "unfinished_at_resume" => {
                let why = self.tasks.remove(id);
                self.why = Some(why.unwrap_or_else(|| "A background job ended".into()));
            }
            _ => {}
        }
    }

    fn prompt(&mut self, text: &str, out: &mut Out) {
        let id = uuid();
        Self::message(out, &id, text);
        self.own = Some(id);
        out.signal(Signal::Handed);
    }

    /// The tool's answer to a request of ours.
    fn responded(&mut self, response: &Value, out: &mut Out) {
        let id = response["request_id"].as_str().unwrap_or_default();
        let failed = response["subtype"] == "error";
        if id == INIT {
            if failed {
                out.signal(Signal::Failed);
            } else if let Some(prompt) = self.waiting.take() {
                self.ready = true;
                self.prompt(&prompt, out);
            }
        } else if let Some(message) = self.withdrawing.remove(id) {
            if failed {
                out.signal(Signal::Stuck);
            } else if response["response"]["cancelled"] == true {
                self.said.remove(&message);
                if self.over && self.said.is_empty() {
                    out.signal(Signal::Done { pending: false });
                }
            }
        }
    }

    fn request(&mut self, event: &Value, out: &mut Out) {
        let Some(id) = event["request_id"].as_str() else {
            return;
        };
        let request = &event["request"];
        if request["subtype"] != "can_use_tool" {
            out.send(&json!({"type": "control_response", "response":
                {"subtype": "error", "request_id": id, "error": "Not supported."}}));
            return;
        }
        let input = &request["input"];
        // Outside a turn that is shown there is nobody to ask.
        if request["tool_name"] == "AskUserQuestion" && !self.started {
            out.send(
                &json!({"type": "control_response", "response": {"subtype": "success",
                "request_id": id, "response": {"behavior": "deny",
                "message": "The user is not there to answer."}}}),
            );
            return;
        }
        if request["tool_name"] == "AskUserQuestion" {
            let questions = questions(input);
            if !questions.is_empty() {
                let ours = uuid();
                self.asked.insert(ours.clone(), (id.into(), input.clone()));
                out.event(RunEvent::Asked {
                    id: ours,
                    questions,
                });
                return;
            }
        }
        allow(out, id, input);
    }
}

fn allow(out: &mut Out, id: &str, input: &Value) {
    out.send(
        &json!({"type": "control_response", "response": {"subtype": "success",
        "request_id": id, "response": {"behavior": "allow", "updatedInput": input}}}),
    );
}

pub(super) fn questions(input: &Value) -> Vec<Question> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| {
            Some(Question {
                question: text(&q["question"])?,
                header: text(&q["header"]),
                options: q["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|o| {
                        Some(Choice {
                            label: text(&o["label"])?,
                            description: text(&o["description"]),
                        })
                    })
                    .collect(),
                multi: q["multiSelect"] == true,
            })
        })
        .collect()
}

impl Protocol for Claude {
    fn says(&self) -> bool {
        self.lifecycle
    }

    fn turn(&mut self, request: &RunRequest, out: &mut Out) {
        self.started = false;
        self.over = false;
        self.said.clear();
        self.withdrawing.clear();
        self.why = None;
        self.early.clear();
        if self.ready {
            self.prompt(&request.prompt, out);
        } else {
            self.waiting = Some(request.prompt.clone());
        }
    }

    fn hello(&mut self, out: &mut Out) {
        out.send(&json!({"type": "control_request", "request_id": INIT,
            "request": {"subtype": "initialize"}}));
    }

    fn say(&mut self, text: &str, id: &str, out: &mut Out) {
        let uuid = uuid();
        Self::message(out, &uuid, text);
        self.said.insert(uuid, id.into());
    }

    fn withdraw(&mut self, out: &mut Out) {
        for message in self.said.keys() {
            let id = uuid();
            out.send(&json!({"type": "control_request", "request_id": id,
                "request": {"subtype": "cancel_async_message", "message_uuid": message}}));
            self.withdrawing.insert(id, message.clone());
        }
    }

    fn interrupt(&mut self, out: &mut Out) {
        out.send(&json!({"type": "control_request", "request_id": uuid(),
            "request": {"subtype": "interrupt"}}));
    }

    fn answer(&mut self, question: &str, answers: &Answers, out: &mut Out) {
        let Some((request, mut input)) = self.asked.remove(question) else {
            return;
        };
        let by_question: Map<String, Value> = questions(&input)
            .into_iter()
            .zip(answers)
            .map(|(q, a)| (q.question, a.join(", ").into()))
            .collect();
        input["answers"] = by_question.into();
        allow(out, &request, &input);
    }

    fn line(&mut self, line: &str, out: &mut Out) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        match event["type"].as_str() {
            Some("control_request") => self.request(&event, out),
            Some("control_cancel_request") => {
                let cancelled = event["request_id"].as_str();
                let ours = self
                    .asked
                    .iter()
                    .find(|(_, (request, _))| Some(request.as_str()) == cancelled)
                    .map(|(ours, _)| ours.clone());
                if let Some(id) = ours {
                    self.asked.remove(&id);
                    out.event(RunEvent::AskEnded { id });
                }
            }
            Some("control_response") => self.responded(&event["response"], out),
            Some("system") if event["subtype"] == "background_tasks_changed" => {
                let runs = event["tasks"].as_array().is_some_and(|t| !t.is_empty());
                out.signal(Signal::Background(runs));
            }
            Some("command_lifecycle") => {
                self.lifecycle = true;
                let id = event["command_uuid"].as_str().unwrap_or_default();
                let state = event["state"].as_str().unwrap_or_default();
                if state == "queued" {
                    return;
                }
                if self.own.as_deref() == Some(id) {
                    self.start(out);
                } else if let Some(said) = self.said.remove(id) {
                    if matches!(state, "started" | "completed") {
                        self.started = true;
                        self.over = false;
                        out.event(RunEvent::Took { id: said });
                    } else if self.over && self.said.is_empty() {
                        // Dropped by Claude itself after the turn: nothing is left to wait for.
                        out.signal(Signal::Done { pending: false });
                    }
                }
            }
            kind => {
                if !self.lifecycle && matches!(kind, Some("stream_event" | "assistant" | "result"))
                {
                    self.start(out);
                }
                // Before its own message is taken up, what it says belongs to work of its own.
                if kind == Some("system") {
                    self.task(&event);
                }
                if !self.started {
                    return self.unasked(&event, line, out);
                }
                out.signal(Signal::Feed(line.into()));
                if kind == Some("result") {
                    // What follows is its own work until a message of ours is taken up.
                    self.started = false;
                    self.over = true;
                    out.signal(Signal::Done {
                        pending: !self.said.is_empty(),
                    });
                }
            }
        }
    }
}
