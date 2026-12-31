//! `claude -p --input-format stream-json`: one process for one chat. `command_lifecycle` says
//! when each message is taken up, which is what tells the turn a `result` belongs to.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::protocol::{Out, Protocol, Signal, uuid};
use crate::{Answers, Choice, Question, RunEvent, RunRequest};

#[derive(Default)]
pub(super) struct Claude {
    chat: String,
    /// The turn's own message, until it is taken up.
    own: Option<String>,
    started: bool,
    /// This version tells what becomes of each message.
    lifecycle: bool,
    /// Messages said and not yet taken up, by their id here.
    said: HashMap<String, String>,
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
            out.signal(&self.chat, Signal::Started);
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
        // In work of its own, between turns, there is nobody to ask.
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
                out.event(
                    &self.chat,
                    RunEvent::Asked {
                        id: ours,
                        questions,
                    },
                );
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

    fn turn(&mut self, chat: &str, request: &RunRequest, out: &mut Out) {
        self.chat = chat.into();
        self.started = false;
        self.said.clear();
        let id = uuid();
        Self::message(out, &id, &request.prompt);
        self.own = Some(id);
    }

    fn say(&mut self, _: &str, text: &str, id: &str, out: &mut Out) {
        let uuid = uuid();
        Self::message(out, &uuid, text);
        self.said.insert(uuid, id.into());
    }

    fn interrupt(&mut self, _: &str, out: &mut Out) {
        out.send(&json!({"type": "control_request", "request_id": uuid(),
            "request": {"subtype": "interrupt"}}));
    }

    fn answer(&mut self, _: &str, question: &str, answers: &Answers, out: &mut Out) {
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
                    out.event(&self.chat, RunEvent::AskEnded { id });
                }
            }
            Some("control_response") => {}
            Some("system") if event["subtype"] == "background_tasks_changed" => {
                let runs = event["tasks"].as_array().is_some_and(|t| !t.is_empty());
                out.signal(&self.chat, Signal::Background(runs));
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
                } else if let Some(said) = self.said.remove(id)
                    && matches!(state, "started" | "completed")
                {
                    self.started = true;
                    out.event(&self.chat, RunEvent::Took { id: said });
                }
            }
            kind => {
                if !self.lifecycle && matches!(kind, Some("stream_event" | "assistant" | "result"))
                {
                    self.start(out);
                }
                // Before its own message is taken up, what it says belongs to work of its own.
                if !self.started {
                    return;
                }
                out.signal(&self.chat, Signal::Feed(line.into()));
                if kind == Some("result") {
                    // What follows is its own work until a message of ours is taken up.
                    self.started = false;
                    out.signal(
                        &self.chat,
                        Signal::Done {
                            pending: !self.said.is_empty(),
                        },
                    );
                }
            }
        }
    }
}
