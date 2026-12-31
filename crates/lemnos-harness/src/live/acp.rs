//! `cmd acp`: the Agent Client Protocol, one process for one chat. A second prompt in mid-work
//! is refused, so nothing is said during a turn. Its updates are told to the turn's adapter as
//! `command-code -p` tells them.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::protocol::{Out, Protocol, Signal, uuid};
use crate::{Answers, Choice, Question, RunEvent, RunRequest};

const INIT: u64 = 0;

/// A question waiting on its request for permission.
struct Asked {
    request: Value,
    question: String,
    /// Each choice's words and option id.
    options: Vec<(String, String)>,
}

#[derive(Default)]
// Separate facts, not one state.
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Acp {
    request: RunRequest,
    ready: bool,
    resumes: bool,
    next: u64,
    session: Option<String>,
    model: Option<String>,
    /// The request that opens the session, then the one that sets its model.
    opening: Option<u64>,
    setting: Option<u64>,
    prompting: Option<u64>,
    /// The words of the message being written.
    words: String,
    thought: String,
    /// Each open question: the request's id, the question and each choice's option id.
    asked: HashMap<String, Asked>,
    /// Words of the user's own that no choice holds, to be asked next.
    followup: Option<String>,
    /// A choice was refused to give words instead: what it says about that is not passed on.
    hushed: bool,
    /// Stop was sent: what ends now was ended by it.
    stopping: bool,
    /// Tokens of the turn's prompts so far: input, output, read from and written to a cache.
    used: [u64; 4],
    /// Each tool call's name and input, until it ends.
    calls: HashMap<String, (String, Value)>,
}

fn text_of(content: &Value) -> String {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["content"]["text"].as_str())
        .collect()
}

/// An error's words, with what it carries: a limit or a sign-out is often only there.
fn said_of(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or_default();
    match &error["data"] {
        Value::Null => message.into(),
        Value::String(data) => format!("{message}: {data}"),
        data => format!("{message}: {data}"),
    }
}

fn tool(kind: &str, title: &str) -> String {
    match kind {
        "execute" => "shell_command",
        "read" => "read_file",
        "edit" => "edit_file",
        "search" => "grep",
        "fetch" => "web_fetch",
        _ => title.split(':').next().unwrap_or(title),
    }
    .into()
}

impl Acp {
    fn call(&mut self, out: &mut Out, method: &str, params: &Value) -> u64 {
        self.next += 1;
        out.send(&json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}));
        self.next
    }

    fn feed(out: &mut Out, event: &Value) {
        out.feed(&json!({"type": "event", "event": event}));
    }

    fn open(&mut self, out: &mut Out) {
        let mut params = json!({"cwd": self.request.folder, "mcpServers": []});
        let method = match &self.request.session {
            Some(session) => {
                params["sessionId"] = session.clone().into();
                if self.resumes {
                    "session/resume"
                } else {
                    "session/load"
                }
            }
            None => "session/new",
        };
        self.opening = Some(self.call(out, method, &params));
    }

    fn send_prompt(&mut self, text: &str, out: &mut Out) {
        let params = json!({"sessionId": self.session,
            "prompt": [{"type": "text", "text": text}]});
        self.words.clear();
        self.thought.clear();
        self.calls.clear();
        self.prompting = Some(self.call(out, "session/prompt", &params));
    }

    /// Its own question tool asks through a request for permission.
    fn question(&mut self, id: &Value, params: &Value, out: &mut Out) -> bool {
        let call = &params["toolCall"];
        let Some(question) = call["rawInput"]["question"].as_str() else {
            return false;
        };
        let options: Vec<(String, String)> = params["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| {
                let option = o["optionId"].as_str()?;
                let at: usize = option.strip_prefix("option_")?.parse().ok()?;
                let name = o["name"].as_str().unwrap_or_default();
                let label = call["rawInput"]["options"][at].as_str().unwrap_or(name);
                Some((label.into(), option.into()))
            })
            .collect();
        if options.is_empty() {
            return false;
        }
        let header = call["title"]
            .as_str()
            .and_then(|t| t.strip_suffix(question))
            .map(|h| h.trim_end_matches([':', ' ']).to_owned())
            .filter(|h| !h.is_empty());
        let asked = Question {
            question: question.into(),
            header,
            options: options
                .iter()
                .map(|(label, _)| Choice {
                    label: label.clone(),
                    description: None,
                })
                .collect(),
            multi: false,
        };
        let ours = uuid();
        self.asked.insert(
            ours.clone(),
            Asked {
                request: id.clone(),
                question: question.into(),
                options,
            },
        );
        out.event(RunEvent::Asked {
            id: ours,
            questions: vec![asked],
        });
        true
    }

    fn prompt(&mut self, out: &mut Out) {
        self.asked.clear();
        self.followup = None;
        self.hushed = false;
        self.stopping = false;
        self.used = [0; 4];
        self.send_prompt(&self.request.prompt.clone(), out);
        out.signal(Signal::Handed);
        out.signal(Signal::Started);
        Self::feed(
            out,
            &json!({"type": "run_start", "sessionId": self.session}),
        );
        if let Some(model) = &self.model {
            Self::feed(out, &json!({"type": "model_request_start", "model": model}));
        }
    }

    /// Closes what was being written before something else begins.
    fn settle(&mut self, out: &mut Out) {
        if !self.thought.is_empty() {
            let text = std::mem::take(&mut self.thought);
            Self::feed(out, &json!({"type": "thinking_start"}));
            Self::feed(out, &json!({"type": "thinking_end", "text": text}));
        }
        if !self.words.is_empty() {
            let text = std::mem::take(&mut self.words);
            Self::feed(
                out,
                &json!({"type": "message_end", "content": [{"type": "text", "text": text}]}),
            );
        }
    }

    fn update(&mut self, update: &Value, out: &mut Out) {
        let words = || update["content"]["text"].as_str().unwrap_or_default();
        let id = update["toolCallId"].as_str().unwrap_or_default().to_owned();
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk" | "agent_thought_chunk") if self.hushed => {}
            Some("agent_message_chunk") => {
                if !self.thought.is_empty() {
                    self.settle(out);
                }
                self.words.push_str(words());
                Self::feed(out, &json!({"type": "text_delta", "delta": words()}));
            }
            Some("agent_thought_chunk") => {
                if !self.words.is_empty() {
                    self.settle(out);
                }
                self.thought.push_str(words());
            }
            // A question is told as one, not as a step.
            Some("tool_call")
                if update["title"] == "ask_user_question"
                    || update["rawInput"]["question"].is_string() => {}
            Some("tool_call") => {
                self.settle(out);
                let name = tool(
                    update["kind"].as_str().unwrap_or_default(),
                    update["title"].as_str().unwrap_or("Tool"),
                );
                let input = update["rawInput"].clone();
                Self::feed(
                    out,
                    &json!({"type": "tool_queued", "toolCallId": id, "toolName": name,
                        "input": input}),
                );
                self.calls.insert(id.clone(), (name, input));
                self.ended(&id, update, out);
            }
            Some("tool_call_update") => self.ended(&id, update, out),
            _ => {}
        }
    }

    fn ended(&mut self, id: &str, update: &Value, out: &mut Out) {
        let text = text_of(&update["content"]);
        let event = match update["status"].as_str() {
            // It reports a command or wait that a Stop cut off as completed.
            Some("completed") if !self.stopping => {
                json!({"type": "tool_completed", "toolCallId": id, "result": [{"text": text}]})
            }
            Some("completed" | "failed") => {
                json!({"type": "tool_errored", "toolCallId": id, "error": text,
                "result": [{"text": text}]})
            }
            _ => return,
        };
        if self.calls.remove(id).is_some() {
            Self::feed(out, &event);
        }
    }

    fn response(&mut self, id: u64, message: &Value, out: &mut Out) {
        let error = message.get("error");
        let result = &message["result"];
        if id == INIT {
            if error.is_some() {
                out.signal(Signal::Failed);
                return;
            }
            self.ready = true;
            self.resumes = !result["agentCapabilities"]["sessionCapabilities"]["resume"].is_null();
            self.open(out);
        } else if self.opening == Some(id) {
            self.opening = None;
            let session = result["sessionId"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| self.request.session.clone());
            let Some(session) = session.filter(|_| error.is_none()) else {
                out.signal(Signal::Failed);
                return;
            };
            self.session = Some(session);
            self.model = result["models"]["currentModelId"].as_str().map(Into::into);
            // What it reports here is the user's default, not what the session last used.
            match self.request.model.clone() {
                Some(model) => {
                    let params = json!({"sessionId": self.session, "modelId": model});
                    self.model = Some(model);
                    self.setting = Some(self.call(out, "session/set_model", &params));
                }
                _ => self.prompt(out),
            }
        } else if self.setting == Some(id) {
            self.setting = None;
            if error.is_some() {
                out.signal(Signal::Failed);
            } else {
                self.prompt(out);
            }
        } else if self.prompting == Some(id) {
            self.prompting = None;
            self.settle(out);
            let usage = &result["usage"];
            let names = [
                "inputTokens",
                "outputTokens",
                "cachedReadTokens",
                "cachedWriteTokens",
            ];
            for (sum, name) in self.used.iter_mut().zip(names) {
                *sum += usage[name].as_u64().unwrap_or(0);
            }
            let (subtype, why) = match (error, result["stopReason"].as_str()) {
                (Some(error), _) => ("error", json!(said_of(error))),
                (None, Some("end_turn" | "cancelled")) => ("success", Value::Null),
                (None, Some("max_turn_requests")) => ("max_turns", Value::Null),
                (None, reason) => ("error", json!(reason)),
            };
            let [input, output, read, written] = self.used;
            out.feed(&json!({"type": "result", "subtype": subtype, "error": why,
                "sessionId": self.session, "usage": {"inputTokens": input,
                    "outputTokens": output, "cacheReadTokens": read,
                    "cacheWriteTokens": written}}));
            let cancelled = result["stopReason"] == "cancelled";
            match self
                .followup
                .take()
                .filter(|_| !cancelled && error.is_none())
            {
                Some(words) => {
                    self.hushed = false;
                    self.send_prompt(&words, out);
                }
                None => out.signal(Signal::Done { pending: false }),
            }
        }
    }
}

impl Protocol for Acp {
    fn says(&self) -> bool {
        false
    }

    fn hello(&mut self, out: &mut Out) {
        out.send(
            &json!({"jsonrpc": "2.0", "id": INIT, "method": "initialize",
            "params": {"protocolVersion": 1, "clientCapabilities": {}}}),
        );
    }

    fn turn(&mut self, request: &RunRequest, out: &mut Out) {
        self.request = request.clone();
        if self.session.is_some() {
            self.prompt(out);
        }
    }

    fn say(&mut self, _: &str, _: &str, _: &mut Out) {}

    fn interrupt(&mut self, out: &mut Out) {
        self.stopping = true;
        out.send(&json!({"jsonrpc": "2.0", "method": "session/cancel",
            "params": {"sessionId": self.session}}));
    }

    fn answer(&mut self, question: &str, answers: &Answers, out: &mut Out) {
        let Some(asked) = self.asked.remove(question) else {
            return;
        };
        let words = answers.first().map(|a| a.join(", ")).unwrap_or_default();
        let chosen = asked.options.iter().find(|(label, _)| *label == words);
        let outcome = if let Some((_, option)) = chosen {
            json!({"outcome": "selected", "optionId": option})
        } else {
            // It takes no other words here, so they follow as a message.
            let question = &asked.question;
            self.followup = Some(format!("My answer to \"{question}\": {words}"));
            self.hushed = true;
            json!({"outcome": "cancelled"})
        };
        out.send(&json!({"jsonrpc": "2.0", "id": asked.request, "result": {"outcome": outcome}}));
    }

    fn line(&mut self, line: &str, out: &mut Out) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let params = &message["params"];
        match (message["method"].as_str(), message.get("id")) {
            (Some("session/request_permission"), Some(id)) => {
                if self.question(id, params, out) {
                    return;
                }
                let options = params["options"].as_array();
                let of = |kind: &str| options.into_iter().flatten().find(|o| o["kind"] == kind);
                let pick = of("allow_always")
                    .or_else(|| of("allow_once"))
                    .or_else(|| options.and_then(|o| o.first()));
                let chosen = pick.map(|o| o["optionId"].clone());
                out.send(&json!({"jsonrpc": "2.0", "id": id, "result":
                    {"outcome": {"outcome": "selected", "optionId": chosen}}}));
            }
            (Some(_), Some(id)) => {
                out.send(&json!({"jsonrpc": "2.0", "id": id,
                    "error": {"code": -32601, "message": "Not supported."}}));
            }
            (Some("session/update"), None) if self.prompting.is_some() => {
                self.update(&params["update"], out);
            }
            (None, Some(id)) => {
                if let Some(id) = id.as_u64() {
                    self.response(id, &message, out);
                }
            }
            _ => {}
        }
    }
}
