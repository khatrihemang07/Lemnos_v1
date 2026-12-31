//! `command-code -p --output-format json`.

use std::collections::HashMap;
use std::time::SystemTime;

use serde_json::Value;

use super::{Log, count, label, str_of};
use crate::{FileChange, Link, StepKind, StepReport, StepState, Usage, prices};

#[derive(Debug, Default)]
pub(super) struct CommandCode {
    /// The file each change step names.
    paths: HashMap<String, String>,
    used: Usage,
    thoughts: u32,
    helped: u32,
}

fn begun(key: &str, tool: &str, input: &Value) -> StepReport {
    let kind = match tool {
        "read_file"
        | "read_multiple_files"
        | "read_directory"
        | "list_directory"
        | "grep"
        | "glob" => StepKind::Read,
        "write_file" | "edit_file" => StepKind::Change,
        "shell_command" | "run_command" | "monitor_command" => StepKind::Run,
        "web_search" | "web_fetch" => StepKind::Web,
        "agent" | "task" | "sub_agent" => StepKind::Helper,
        "todo_write" => StepKind::Plan,
        _ => StepKind::Other,
    };
    let target = [
        "file_path",
        "description",
        "query",
        "url",
        "pattern",
        "path",
        "command",
    ]
    .iter()
    .find_map(|name| str_of(input, name));
    let command = str_of(input, "command").filter(|_| kind == StepKind::Run);
    StepReport {
        key: key.into(),
        kind,
        label: label(tool, target),
        command: command.map(Into::into),
        ..StepReport::default()
    }
}

/// `1. **Title**` followed by its address on the next line.
fn links(text: &str) -> Vec<Link> {
    let mut title = None;
    let mut links = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some((_, rest)) = line.split_once(". **") {
            title = rest.strip_suffix("**");
        } else if line.starts_with("http")
            && let Some(title) = title.take()
        {
            links.push(Link {
                title: title.into(),
                url: line.into(),
            });
        }
    }
    links
}

/// Its counts include what came from a cache.
fn tokens(usage: &Value) -> Usage {
    let read = count(usage, "cacheReadTokens");
    let written = count(usage, "cacheWriteTokens");
    Usage {
        input: count(usage, "inputTokens").saturating_sub(read + written),
        cache_read: read,
        cache_write: written,
        output: count(usage, "outputTokens"),
        ..Usage::default()
    }
}

fn priced(mut usage: Usage, model: Option<&str>) -> Usage {
    let counts = prices::Counts {
        input: usage.input,
        cache_read: usage.cache_read,
        write_short: usage.cache_write,
        write_long: 0,
        output: usage.output,
    };
    usage.usd = model.and_then(|m| prices::run_usd(m, counts, SystemTime::now()));
    usage.estimated = usage.usd.is_some();
    usage
}

fn end_step(
    paths: &HashMap<String, String>,
    log: &mut Log,
    event: &Value,
    state: StepState,
    reason: Option<&str>,
) {
    let Some(key) = str_of(event, "toolCallId") else {
        return;
    };
    let output: String = event["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| str_of(p, "text"))
        .collect();
    let path = paths.get(key).cloned();
    log.update(key, |step| {
        step.state = state;
        step.reason = reason.map(Into::into);
        // Listed only once done; the path is in what the step was begun on.
        if state == StepState::Done && step.kind == StepKind::Change {
            step.files = path.map(|path| {
                vec![FileChange {
                    path,
                    ..FileChange::default()
                }]
            });
        }
        if step.kind == StepKind::Web {
            step.links = Some(links(&output)).filter(|l| !l.is_empty());
        }
        step.output = Some(output).filter(|o| !o.is_empty());
    });
}

impl CommandCode {
    pub fn read(&mut self, line: &Value, log: &mut Log) {
        match str_of(line, "type") {
            Some("event") => self.event(&line["event"], log),
            Some("result") => {
                log.session(str_of(line, "sessionId"));
                let subtype = str_of(line, "subtype");
                log.done = subtype == Some("success");
                log.failed = !log.done;
                if subtype == Some("max_turns") {
                    log.errors.push("It reached its turn limit.".into());
                }
                log.errors.extend(str_of(line, "error").map(Into::into));
                let total = tokens(&line["usage"]);
                if total != Usage::default() {
                    log.usage(priced(total, log.model_name()));
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, event: &Value, log: &mut Log) {
        match str_of(event, "type") {
            Some("run_start") => log.session(str_of(event, "sessionId")),
            Some("model_request_start") => log.model(str_of(event, "model")),
            Some("model_request_end") => {
                let more = tokens(&event["usage"]);
                self.used.input += more.input;
                self.used.cache_read += more.cache_read;
                self.used.cache_write += more.cache_write;
                self.used.output += more.output;
                log.usage(priced(self.used, log.model_name()));
            }
            Some("thinking_start") => {
                self.thoughts += 1;
                log.begin(StepReport {
                    key: format!("think-{}", self.thoughts),
                    kind: StepKind::Think,
                    label: "Thinking".into(),
                    ..StepReport::default()
                });
            }
            Some("thinking_end") => {
                log.update(&format!("think-{}", self.thoughts), |step| {
                    step.state = StepState::Done;
                    step.thinking = str_of(event, "text").map(Into::into);
                });
            }
            Some("text_delta") => log.text(str_of(event, "delta").unwrap_or_default()),
            Some("message_end") => {
                let text: String = event["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|b| str_of(b, "type") == Some("text"))
                    .filter_map(|b| str_of(b, "text"))
                    .collect();
                log.answer(&text);
            }
            Some("tool_queued") => {
                if let (Some(key), Some(tool)) =
                    (str_of(event, "toolCallId"), str_of(event, "toolName"))
                {
                    if let Some(path) = str_of(&event["input"], "file_path") {
                        self.paths.insert(key.into(), path.into());
                    }
                    log.begin(begun(key, tool, &event["input"]));
                }
            }
            Some("tool_completed") => end_step(&self.paths, log, event, StepState::Done, None),
            Some("tool_errored") => {
                let error = str_of(event, "error");
                let state = if error.is_some_and(|e| e.starts_with("Blocked:")) {
                    StepState::Blocked
                } else {
                    StepState::Failed
                };
                end_step(&self.paths, log, event, state, error);
            }
            Some("tool_hook_blocked") => {
                end_step(
                    &self.paths,
                    log,
                    event,
                    StepState::Blocked,
                    str_of(event, "hookOutput"),
                );
            }
            Some("tool_denied") => end_step(
                &self.paths,
                log,
                event,
                StepState::Blocked,
                Some("Not allowed."),
            ),
            Some("subagent_start") => {
                if let Some(key) = str_of(event, "toolCallId") {
                    log.update(key, |step| step.kind = StepKind::Helper);
                }
            }
            // A helper's tool use, told only as it starts.
            Some("subagent_progress") => {
                if let (Some(parent), Some(tool)) =
                    (str_of(event, "toolCallId"), str_of(event, "toolName"))
                {
                    self.helped += 1;
                    let key = format!("{parent}-{}", self.helped);
                    let mut step = begun(&key, tool, &event["toolInput"]);
                    step.parent = Some(parent.into());
                    step.state = StepState::Done;
                    log.begin(step);
                }
            }
            Some("run_error") => {
                log.errors
                    .extend(str_of(&event["error"], "message").map(Into::into));
            }
            _ => {}
        }
    }
}
