//! `claude -p --output-format stream-json --verbose --include-partial-messages`.
//!
//! On a resume, `total_cost_usd` and `modelUsage` count the whole session, so a resumed run is
//! priced from its own tokens.

use std::fmt::Write;
use std::time::SystemTime;

use serde_json::Value;

use super::{Limit, Log, count, label, str_of};
use crate::{FileChange, Link, StepKind, StepReport, StepState, Usage, prices};

/// One message as it streamed, with what it has used.
#[derive(Debug)]
struct Message {
    id: String,
    helper: bool,
    model: String,
    counts: prices::Counts,
}

#[derive(Debug)]
pub(super) struct Claude {
    resumed: bool,
    messages: Vec<Message>,
    /// The run's own message now streaming.
    current: Option<String>,
    /// The run's own tokens, as its results say.
    said: Option<prices::Counts>,
    began: SystemTime,
}

fn counts(usage: &Value) -> prices::Counts {
    let written = count(usage, "cache_creation_input_tokens");
    let long = count(&usage["cache_creation"], "ephemeral_1h_input_tokens");
    prices::Counts {
        input: count(usage, "input_tokens"),
        cache_read: count(usage, "cache_read_input_tokens"),
        write_short: written.saturating_sub(long),
        write_long: long,
        output: count(usage, "output_tokens"),
    }
}

/// Adds up tokens and prices; no dollars if any part has no price.
fn total(parts: impl Iterator<Item = (prices::Counts, Option<f64>)>) -> Usage {
    let mut all = Usage::default();
    let mut usd = Some(0.0);
    for (c, price) in parts {
        all.input += c.input;
        all.cache_read += c.cache_read;
        all.cache_write += c.write_short + c.write_long;
        all.output += c.output;
        usd = usd.zip(price).map(|(a, b)| a + b);
    }
    all.usd = usd;
    all.estimated = usd.is_some();
    all
}

fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| str_of(p, "text"))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn begun(key: &str, parent: Option<&str>, tool: &str, input: &Value) -> StepReport {
    let kind = match tool {
        "Read" | "Glob" | "Grep" | "LS" => StepKind::Read,
        "Edit" | "Write" | "NotebookEdit" | "MultiEdit" => StepKind::Change,
        "Bash" => StepKind::Run,
        "WebSearch" | "WebFetch" => StepKind::Web,
        "Agent" | "Task" => StepKind::Helper,
        "TaskCreate" | "TaskUpdate" | "TodoWrite" => StepKind::Plan,
        _ => StepKind::Other,
    };
    let target = [
        "file_path",
        "description",
        "subject",
        "pattern",
        "query",
        "url",
        "command",
    ]
    .iter()
    .find_map(|name| str_of(input, name));
    let name = if tool == "Bash" { "" } else { tool };
    StepReport {
        key: key.into(),
        parent: parent.map(Into::into),
        kind,
        label: label(name, target),
        command: str_of(input, "command")
            .filter(|_| kind == StepKind::Run)
            .map(Into::into),
        ..StepReport::default()
    }
}

/// The file an edit or write changed, with the diff Claude gave.
fn file_change(result: &Value) -> Option<FileChange> {
    let path = str_of(result, "filePath")?.to_owned();
    let (mut added, mut removed, mut diff) = (0, 0, String::new());
    for hunk in result["structuredPatch"].as_array().into_iter().flatten() {
        let _ = writeln!(
            diff,
            "@@ -{},{} +{},{} @@",
            count(hunk, "oldStart"),
            count(hunk, "oldLines"),
            count(hunk, "newStart"),
            count(hunk, "newLines"),
        );
        for line in hunk["lines"].as_array().into_iter().flatten() {
            let line = line.as_str().unwrap_or_default();
            added += u32::from(line.starts_with('+'));
            removed += u32::from(line.starts_with('-'));
            diff.push_str(line);
            diff.push('\n');
        }
    }
    if diff.is_empty() {
        // A new file comes without a diff.
        let lines =
            str_of(result, "content").map(|c| u32::try_from(c.lines().count()).unwrap_or(u32::MAX));
        return Some(FileChange {
            path,
            added: lines.filter(|_| str_of(result, "type") == Some("create")),
            ..FileChange::default()
        });
    }
    Some(FileChange {
        path,
        added: Some(added),
        removed: Some(removed),
        diff: Some(diff),
    })
}

fn links(result: &Value) -> Vec<Link> {
    result["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["content"].as_array())
        .flatten()
        .filter_map(|l| {
            Some(Link {
                title: str_of(l, "title")?.into(),
                url: str_of(l, "url")?.into(),
            })
        })
        .collect()
}

/// `Exit code 137` at the start of a failed command's words.
fn exit_code(text: &str) -> Option<i32> {
    text.strip_prefix("Exit code ")?
        .lines()
        .next()?
        .parse()
        .ok()
}

impl Claude {
    pub fn new(resumed: bool) -> Self {
        Self {
            resumed,
            messages: Vec::new(),
            current: None,
            said: None,
            began: SystemTime::now(),
        }
    }

    pub fn read(&mut self, event: &Value, log: &mut Log) {
        // A refused resume still names the session that was asked for.
        if str_of(event, "startup_failure_reason") == Some("resume_target_not_found") {
            log.missing = true;
        } else {
            log.session(str_of(event, "session_id"));
        }
        let parent = str_of(event, "parent_tool_use_id");
        match str_of(event, "type") {
            Some("system") => match str_of(event, "subtype") {
                Some("init") => log.model(str_of(event, "model")),
                Some("permission_denied") => {
                    if let Some(key) = str_of(event, "tool_use_id") {
                        log.update(key, |step| {
                            step.state = StepState::Blocked;
                            step.reason = str_of(event, "message").map(Into::into);
                        });
                    }
                }
                _ => {}
            },
            Some("stream_event") => self.stream(&event["event"], parent, log),
            Some("assistant") => self.assistant(event, parent, log),
            Some("user") => Self::results(event, log),
            Some("rate_limit_event") => {
                let info = &event["rate_limit_info"];
                let covered = info["isUsingOverage"] == true
                    || str_of(info, "overageStatus").is_some_and(|s| s.starts_with("allowed"));
                if str_of(info, "status") == Some("rejected") && !covered {
                    let at = info["resetsAt"].as_i64().map(|s| s.saturating_mul(1_000));
                    log.limit = Some(Limit { resets_at: at });
                }
            }
            Some("result") => self.result(event, log),
            _ => {}
        }
    }

    /// Keeps the most a message was said to use: its first telling is partial.
    fn used(&mut self, id: &str, helper: bool, model: &str, usage: &Value) {
        let new = counts(usage);
        match self.messages.iter_mut().find(|m| m.id == id) {
            Some(message) if new.output >= message.counts.output => message.counts = new,
            Some(_) => {}
            None => self.messages.push(Message {
                id: id.into(),
                helper,
                model: model.into(),
                counts: new,
            }),
        }
    }

    fn streamed(&self, helpers_only: bool) -> impl Iterator<Item = (prices::Counts, Option<f64>)> {
        self.messages
            .iter()
            .filter(move |m| !helpers_only || m.helper)
            .map(|m| (m.counts, prices::usd(&m.model, m.counts, self.began)))
    }

    fn stream(&mut self, event: &Value, parent: Option<&str>, log: &mut Log) {
        if parent.is_some() {
            return;
        }
        match str_of(event, "type") {
            Some("message_start") => {
                let message = &event["message"];
                log.model(str_of(message, "model"));
                self.current = str_of(message, "id").map(Into::into);
                if let (Some(id), Some(model)) = (str_of(message, "id"), str_of(message, "model")) {
                    self.used(id, false, model, &message["usage"]);
                }
            }
            Some("content_block_delta") => {
                if str_of(&event["delta"], "type") == Some("text_delta") {
                    log.text(str_of(&event["delta"], "text").unwrap_or_default());
                }
            }
            Some("message_delta") => {
                if let Some(message) = self
                    .messages
                    .iter_mut()
                    .find(|m| Some(&m.id) == self.current.as_ref())
                {
                    message.counts = counts(&event["usage"]);
                    let so_far = total(self.streamed(false));
                    log.usage(so_far);
                }
            }
            _ => {}
        }
    }

    fn assistant(&mut self, event: &Value, parent: Option<&str>, log: &mut Log) {
        let message = &event["message"];
        let content = message["content"].as_array();
        // An error of the service comes dressed as a message.
        if event["error"].is_string() {
            let text = content
                .into_iter()
                .flatten()
                .filter_map(|b| str_of(b, "text"));
            log.errors.extend(text.map(Into::into));
            log.errors.extend(str_of(event, "error").map(Into::into));
            return;
        }
        let id = str_of(message, "id").unwrap_or_default();
        if let Some(model) = str_of(message, "model") {
            self.used(id, parent.is_some(), model, &message["usage"]);
        }
        for block in content.into_iter().flatten() {
            match str_of(block, "type") {
                Some("text") if parent.is_none() => {
                    log.answer(str_of(block, "text").unwrap_or_default());
                }
                Some("thinking") => {
                    if let Some(thought) = str_of(block, "thinking").filter(|t| !t.is_empty()) {
                        log.begin(StepReport {
                            key: format!("think-{id}"),
                            parent: parent.map(Into::into),
                            kind: StepKind::Think,
                            label: "Thinking".into(),
                            state: StepState::Done,
                            thinking: Some(thought.into()),
                            ..StepReport::default()
                        });
                    }
                }
                // A question is told as one, not as a step.
                Some("tool_use") if str_of(block, "name") != Some("AskUserQuestion") => {
                    if let (Some(key), Some(tool)) = (str_of(block, "id"), str_of(block, "name")) {
                        log.begin(begun(key, parent, tool, &block["input"]));
                    }
                }
                _ => {}
            }
        }
    }

    fn results(event: &Value, log: &mut Log) {
        let result = &event["tool_use_result"];
        let meta = event["tool_result_meta"].as_array();
        for block in event["message"]["content"].as_array().into_iter().flatten() {
            let Some(key) = str_of(block, "tool_use_id") else {
                continue;
            };
            let failed = block["is_error"] == true;
            let refused = meta
                .into_iter()
                .flatten()
                .filter(|m| str_of(m, "id") == Some(key))
                .any(|m| str_of(&m["permission_decision"], "decision") == Some("reject"));
            let text = words(&block["content"]);
            log.update(key, |step| {
                if step.state == StepState::Blocked {
                    return;
                }
                if failed && refused {
                    step.state = StepState::Blocked;
                    step.reason = Some(text);
                    return;
                }
                step.state = if failed {
                    StepState::Failed
                } else {
                    StepState::Done
                };
                if step.kind == StepKind::Run {
                    step.exit_code = exit_code(&text);
                }
                let printed: String = ["stdout", "stderr"]
                    .iter()
                    .filter_map(|name| str_of(result, name))
                    .collect();
                step.output =
                    Some(if printed.is_empty() { text } else { printed }).filter(|o| !o.is_empty());
                if !failed && step.kind == StepKind::Change {
                    step.files = file_change(result).map(|file| vec![file]);
                }
                if step.kind == StepKind::Web {
                    step.links = Some(links(result)).filter(|l| !l.is_empty());
                }
            });
        }
    }

    fn result(&mut self, event: &Value, log: &mut Log) {
        let good = str_of(event, "subtype") == Some("success") && event["is_error"] != true;
        log.done = good;
        log.failed = !good;
        if !good {
            log.errors.extend(str_of(event, "result").map(Into::into));
            let more = event["errors"].as_array().into_iter().flatten();
            log.errors
                .extend(more.filter_map(Value::as_str).map(Into::into));
            if str_of(event, "subtype") == Some("error_max_turns") {
                log.errors.push("It reached its turn limit.".into());
            }
            // Also said of a passing overload, which is not the plan's.
            let busy = str_of(event, "result").is_some_and(|r| r.contains("not your usage limit"));
            if event["api_error_status"] == 429 && !busy {
                log.limit.get_or_insert(Limit { resets_at: None });
            }
        }
        let own = counts(&event["usage"]);
        let said = self.said.get_or_insert_with(Default::default);
        said.input += own.input;
        said.cache_read += own.cache_read;
        said.write_short += own.write_short;
        said.write_long += own.write_long;
        said.output += own.output;
        let said = *said;

        let models = event["modelUsage"].as_object().filter(|m| !m.is_empty());
        let usage = if let Some(models) = models.filter(|_| !self.resumed) {
            // A new session's totals are the run's: helpers included, priced by Claude.
            let mut usage = total(models.values().map(|m| {
                let counts = prices::Counts {
                    input: count(m, "inputTokens"),
                    cache_read: count(m, "cacheReadInputTokens"),
                    write_short: count(m, "cacheCreationInputTokens"),
                    write_long: 0,
                    output: count(m, "outputTokens"),
                };
                (counts, None)
            }));
            usage.usd = event["total_cost_usd"].as_f64();
            usage.estimated = false;
            usage
        } else {
            let price = log
                .model_name()
                .and_then(|m| prices::run_usd(m, said, self.began));
            total(std::iter::once((said, price)).chain(self.streamed(true)))
        };
        if usage != Usage::default() {
            log.usage(usage);
        }
    }
}
