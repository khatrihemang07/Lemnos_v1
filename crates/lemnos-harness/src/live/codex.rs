//! `codex app-server`: JSON lines, one server for the chats of one account, one thread each.
//! Its items are told to the turn's adapter as `codex exec --json` tells them.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::protocol::{Out, Protocol, Signal, uuid};
use crate::{Answers, Choice, Question, RunEvent, RunRequest};

/// How often a command's new output is passed on.
const OUTPUT: Duration = Duration::from_millis(500);
/// How much of a command's output is held while it runs.
const HELD: usize = 32 * 1024;

#[derive(Default)]
struct Thread {
    id: Option<String>,
    request: RunRequest,
    /// The turn under way.
    turn: Option<String>,
    /// Said before the turn had an id.
    queued: Vec<(String, String)>,
    /// Messages sent and not yet accepted.
    outstanding: usize,
    /// The turn has ended while something said was still on its way.
    over: bool,
    interrupt: bool,
    /// The session's totals as last reported.
    total: Option<Value>,
    /// Commands at work: the item and when its output was last passed on.
    commands: HashMap<String, (Value, String, Instant)>,
}

enum Asked {
    Start,
    Open,
    Steer { text: String, id: String },
    Said { id: String },
}

#[derive(Default)]
pub(super) struct Codex {
    ready: bool,
    next: u64,
    pending: HashMap<u64, (String, Asked)>,
    chats: HashMap<String, Thread>,
    /// Each open question: the server's request id and its question ids.
    questions: HashMap<String, (String, Value, Vec<String>)>,
}

fn input(text: &str) -> Value {
    json!([{"type": "text", "text": text}])
}

/// An item as `exec` names it.
fn item(item: &Value) -> Value {
    let kind = match item["type"].as_str().unwrap_or_default() {
        "agentMessage" => "agent_message",
        "commandExecution" => "command_execution",
        "fileChange" => "file_change",
        "webSearch" => "web_search",
        "mcpToolCall" => "mcp_tool_call",
        "collabAgentToolCall" => "collab_tool_call",
        other => other,
    };
    let mut out = item.clone();
    out["type"] = kind.into();
    if item["status"] == "inProgress" {
        out["status"] = "in_progress".into();
    }
    out["aggregated_output"] = item["aggregatedOutput"].clone();
    out["exit_code"] = item["exitCode"].clone();
    if kind == "reasoning" {
        let parts = |name: &str| {
            item[name]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let summary = parts("summary");
        out["text"] = if summary.is_empty() {
            parts("content")
        } else {
            summary
        }
        .into();
    }
    out
}

impl Codex {
    fn call(&mut self, out: &mut Out, chat: &str, asked: Asked, method: &str, params: &Value) {
        self.next += 1;
        self.pending.insert(self.next, (chat.into(), asked));
        out.send(&json!({"id": self.next, "method": method, "params": params}));
    }

    fn open_thread(&mut self, chat: &str, out: &mut Out) {
        let Some(thread) = self.chats.get(chat) else {
            return;
        };
        let request = &thread.request;
        // Without the feature it cannot ask the user outside its plan mode.
        let mut params = json!({"cwd": request.folder, "approvalPolicy": "never",
            "sandbox": "danger-full-access",
            "config": {"features.default_mode_request_user_input": true}});
        if let Some(model) = &request.model {
            params["model"] = model.clone().into();
        }
        let method = if let Some(session) = &request.session {
            params["threadId"] = session.clone().into();
            params["excludeTurns"] = true.into();
            "thread/resume"
        } else {
            "thread/start"
        };
        self.call(out, chat, Asked::Open, method, &params);
    }

    fn begin(&mut self, chat: &str, text: &str, asked: Asked, out: &mut Out) {
        let Some(id) = self.chats.get(chat).and_then(|t| t.id.clone()) else {
            return;
        };
        let params = json!({"threadId": id, "input": input(text)});
        self.call(out, chat, asked, "turn/start", &params);
    }

    fn steer(&mut self, chat: &str, text: String, id: String, out: &mut Out) {
        let Some(thread) = self.chats.get(chat) else {
            return;
        };
        let (Some(of), Some(turn)) = (&thread.id, &thread.turn) else {
            return;
        };
        let params = json!({"threadId": of, "expectedTurnId": turn, "input": input(&text)});
        self.call(out, chat, Asked::Steer { text, id }, "turn/steer", &params);
    }

    fn response(&mut self, id: u64, message: &Value, out: &mut Out) {
        if id == 0 {
            if message.get("error").is_some() {
                for chat in self.chats.keys() {
                    out.signal(chat, Signal::Failed);
                }
                return;
            }
            self.ready = true;
            out.send(&json!({"method": "initialized"}));
            let chats: Vec<_> = self.chats.keys().cloned().collect();
            for chat in chats {
                self.open_thread(&chat, out);
            }
            return;
        }
        let Some((chat, asked)) = self.pending.remove(&id) else {
            return;
        };
        let failed = message.get("error").is_some();
        let result = &message["result"];
        let Some(thread) = self.chats.get_mut(&chat) else {
            return;
        };
        match asked {
            Asked::Open => {
                let Some(id) = result["thread"]["id"].as_str().filter(|_| !failed) else {
                    out.signal(&chat, Signal::Failed);
                    return;
                };
                thread.id = Some(id.into());
                if let Some(model) = result["model"].as_str() {
                    thread.request.model = Some(model.into());
                }
                let prompt = thread.request.prompt.clone();
                self.begin(&chat, &prompt, Asked::Start, out);
            }
            Asked::Start => {
                let Some(turn) = result["turn"]["id"].as_str().filter(|_| !failed) else {
                    out.signal(&chat, Signal::Failed);
                    return;
                };
                thread.turn = Some(turn.into());
                out.signal(&chat, Signal::Started);
                out.feed(
                    &chat,
                    &json!({"type": "thread.started", "thread_id": thread.id}),
                );
                if let Some(model) = &thread.request.model {
                    out.event(
                        &chat,
                        RunEvent::Model {
                            model: model.clone(),
                        },
                    );
                }
                let interrupt = thread.interrupt;
                for (text, id) in std::mem::take(&mut thread.queued) {
                    self.steer(&chat, text, id, out);
                }
                if interrupt {
                    self.interrupt(&chat, out);
                }
            }
            Asked::Steer { text, id } => {
                if failed && thread.interrupt {
                    // Stopped: it is not begun anew, and was not taken.
                    thread.outstanding = thread.outstanding.saturating_sub(1);
                    if thread.over && thread.outstanding == 0 {
                        out.signal(&chat, Signal::Done { pending: false });
                    }
                } else if failed {
                    // The turn had ended: another one takes it.
                    self.begin(&chat, &text, Asked::Said { id }, out);
                } else {
                    self.took(&chat, id, out);
                }
            }
            Asked::Said { id } => {
                if let Some(turn) = result["turn"]["id"].as_str().filter(|_| !failed) {
                    thread.turn = Some(turn.into());
                    thread.over = false;
                    let interrupt = thread.interrupt;
                    self.took(&chat, id, out);
                    if interrupt {
                        self.interrupt(&chat, out);
                    }
                } else {
                    thread.outstanding = thread.outstanding.saturating_sub(1);
                    if thread.over && thread.outstanding == 0 {
                        out.signal(&chat, Signal::Done { pending: false });
                    }
                }
            }
        }
    }

    fn took(&mut self, chat: &str, id: String, out: &mut Out) {
        let Some(thread) = self.chats.get_mut(chat) else {
            return;
        };
        thread.outstanding = thread.outstanding.saturating_sub(1);
        out.event(chat, RunEvent::Took { id });
        if thread.over && thread.outstanding == 0 {
            out.signal(chat, Signal::Done { pending: false });
        }
    }

    /// A request of the server's own.
    fn asked(&mut self, id: &Value, method: &str, params: &Value, out: &mut Out) {
        let chat = self.chat_of(params);
        let reply = match (method, chat) {
            ("item/tool/requestUserInput", Some(chat)) => {
                let text = |v: &Value| v.as_str().map(str::to_owned);
                let mut ids = Vec::new();
                let questions: Vec<Question> = params["questions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|q| {
                        let question = text(&q["question"])?;
                        ids.push(text(&q["id"])?);
                        Some(Question {
                            question,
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
                            multi: false,
                        })
                    })
                    .collect();
                let key = uuid();
                self.questions
                    .insert(key.clone(), (chat.clone(), id.clone(), ids));
                out.event(&chat, RunEvent::Asked { id: key, questions });
                return;
            }
            ("item/commandExecution/requestApproval" | "item/fileChange/requestApproval", _) => {
                json!({"id": id, "result": {"decision": "accept"}})
            }
            ("applyPatchApproval" | "execCommandApproval", _) => {
                json!({"id": id, "result": {"decision": "approved"}})
            }
            _ => json!({"id": id, "error": {"code": -32601, "message": "Not supported."}}),
        };
        out.send(&reply);
    }

    fn chat_of(&self, params: &Value) -> Option<String> {
        let id = params["threadId"].as_str()?;
        self.chats
            .iter()
            .find(|(_, t)| t.id.as_deref() == Some(id))
            .map(|(chat, _)| chat.clone())
    }

    // One arm for each notification.
    #[allow(clippy::too_many_lines)]
    fn told(&mut self, method: &str, params: &Value, out: &mut Out) {
        if method == "serverRequest/resolved" {
            let id = &params["requestId"];
            let resolved = self
                .questions
                .iter()
                .find(|(_, (_, request, _))| request == id)
                .map(|(key, _)| key.clone());
            if let Some(key) = resolved
                && let Some((chat, ..)) = self.questions.remove(&key)
            {
                out.event(&chat, RunEvent::AskEnded { id: key });
            }
            return;
        }
        let Some(chat) = self.chat_of(params) else {
            return;
        };
        let Some(thread) = self.chats.get_mut(&chat) else {
            return;
        };
        match method {
            "item/started" | "item/completed" => {
                let item = item(&params["item"]);
                let kind = if method == "item/started" {
                    "item.started"
                } else {
                    "item.completed"
                };
                if item["type"] == "command_execution"
                    && let Some(id) = item["id"].as_str()
                {
                    if method == "item/started" {
                        thread
                            .commands
                            .insert(id.into(), (item.clone(), String::new(), Instant::now()));
                    } else {
                        thread.commands.remove(id);
                    }
                }
                out.feed(&chat, &json!({"type": kind, "item": item}));
            }
            "item/agentMessage/delta" => {
                if let Some(text) = params["delta"].as_str() {
                    out.event(&chat, RunEvent::Text { text: text.into() });
                }
            }
            "item/commandExecution/outputDelta" => {
                let Some(id) = params["itemId"].as_str() else {
                    return;
                };
                let Some((item, output, told)) = thread.commands.get_mut(id) else {
                    return;
                };
                output.push_str(params["delta"].as_str().unwrap_or_default());
                let mut from = output.len().saturating_sub(HELD);
                while !output.is_char_boundary(from) {
                    from += 1;
                }
                output.drain(..from);
                if told.elapsed() >= OUTPUT {
                    *told = Instant::now();
                    item["aggregated_output"] = output.clone().into();
                    out.feed(&chat, &json!({"type": "item.updated", "item": item}));
                }
            }
            "thread/tokenUsage/updated" => {
                let total = &params["tokenUsage"]["total"];
                thread.total = Some(json!({
                    "input_tokens": total["inputTokens"],
                    "cached_input_tokens": total["cachedInputTokens"],
                    "cache_write_input_tokens": total["cacheWriteInputTokens"],
                    "output_tokens": total["outputTokens"],
                }));
            }
            "error" => {
                if params["willRetry"] != true {
                    out.feed(
                        &chat,
                        &json!({"type": "error", "message": params["error"]["message"]}),
                    );
                }
            }
            "turn/completed" => {
                let turn = &params["turn"];
                if thread.turn.as_deref() != turn["id"].as_str() {
                    return;
                }
                thread.turn = None;
                thread.commands.clear();
                let line = if turn["status"] == "completed" {
                    json!({"type": "turn.completed", "usage": thread.total})
                } else {
                    json!({"type": "turn.failed", "error": {"message": turn["error"]["message"]}})
                };
                out.feed(&chat, &line);
                thread.over = true;
                out.signal(
                    &chat,
                    Signal::Done {
                        pending: thread.outstanding > 0,
                    },
                );
            }
            _ => {}
        }
    }
}

impl Protocol for Codex {
    fn says(&self) -> bool {
        true
    }

    fn hello(&mut self, out: &mut Out) {
        out.send(&json!({"id": 0, "method": "initialize", "params":
            {"clientInfo": {"name": "lemnos", "version": env!("CARGO_PKG_VERSION")}}}));
    }

    fn turn(&mut self, chat: &str, request: &RunRequest, out: &mut Out) {
        let thread = self.chats.entry(chat.into()).or_default();
        thread.request = request.clone();
        thread.queued.clear();
        thread.outstanding = 0;
        thread.over = false;
        thread.interrupt = false;
        thread.turn = None;
        if thread.id.is_some() {
            let prompt = request.prompt.clone();
            self.begin(chat, &prompt, Asked::Start, out);
        } else if self.ready {
            self.open_thread(chat, out);
        }
    }

    fn say(&mut self, chat: &str, text: &str, id: &str, out: &mut Out) {
        let Some(thread) = self.chats.get_mut(chat) else {
            return;
        };
        thread.outstanding += 1;
        if thread.turn.is_some() {
            self.steer(chat, text.into(), id.into(), out);
        } else if thread.over {
            self.begin(chat, text, Asked::Said { id: id.into() }, out);
        } else {
            thread.queued.push((text.into(), id.into()));
        }
    }

    fn interrupt(&mut self, chat: &str, out: &mut Out) {
        let Some(thread) = self.chats.get_mut(chat) else {
            return;
        };
        thread.interrupt = true;
        let (Some(id), Some(turn)) = (thread.id.clone(), thread.turn.clone()) else {
            return;
        };
        self.next += 1;
        out.send(&json!({"id": self.next, "method": "turn/interrupt",
            "params": {"threadId": id, "turnId": turn}}));
    }

    fn answer(&mut self, _: &str, question: &str, answers: &Answers, out: &mut Out) {
        let Some((_, id, ids)) = self.questions.remove(question) else {
            return;
        };
        let by_id: serde_json::Map<String, Value> = ids
            .into_iter()
            .zip(answers)
            .map(|(id, a)| (id, json!({"answers": a})))
            .collect();
        out.send(&json!({"id": id, "result": {"answers": by_id}}));
    }

    fn line(&mut self, line: &str, out: &mut Out) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let params = &message["params"];
        match (message["method"].as_str(), message.get("id")) {
            (Some(method), Some(id)) => self.asked(id, method, params, out),
            (Some(method), None) => self.told(method, params, out),
            (None, Some(id)) => {
                if let Some(id) = id.as_u64() {
                    self.response(id, &message, out);
                }
            }
            (None, None) => {}
        }
    }

    fn leave(&mut self, chat: &str, out: &mut Out) {
        self.questions.retain(|_, (of, ..)| of != chat);
        if let Some(id) = self.chats.remove(chat).and_then(|t| t.id) {
            self.next += 1;
            out.send(&json!({"id": self.next, "method": "thread/unsubscribe",
                "params": {"threadId": id}}));
        }
    }
}
