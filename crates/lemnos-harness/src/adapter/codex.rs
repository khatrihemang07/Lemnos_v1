//! `codex exec --json`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use super::codex_log::{self, Tokens};
use super::{Limit, Log, label, str_of};
use crate::{FileChange, Link, StepKind, StepReport, StepState, Usage, prices};

#[derive(Debug)]
pub(super) struct Codex {
    /// The session resumed, then the one that runs.
    session: Option<String>,
    home: PathBuf,
    /// What the session had used before this run; absent when that cannot be told.
    before: Option<Tokens>,
    /// Its totals as last printed.
    printed: Option<Tokens>,
    began: SystemTime,
}

fn usage(used: Tokens, model: Option<&str>, began: SystemTime) -> Usage {
    let input = used.input.saturating_sub(used.cached + used.written);
    let counts = prices::Counts {
        input,
        cache_read: used.cached,
        write_short: used.written,
        write_long: 0,
        output: used.output,
    };
    let dollars = model.and_then(|m| prices::run_usd(m, counts, began));
    Usage {
        input,
        cache_read: used.cached,
        cache_write: used.written,
        output: used.output,
        usd: dollars,
        estimated: dollars.is_some(),
    }
}

fn step(event: &str, item: &Value) -> Option<StepReport> {
    let key = str_of(item, "id")?;
    let kind_of = str_of(item, "type")?;
    let state = match (event, str_of(item, "status")) {
        (_, Some("failed")) => StepState::Failed,
        (_, Some("declined")) => StepState::Blocked,
        ("item.completed", _) => StepState::Done,
        _ => StepState::Working,
    };
    let text = |name| str_of(item, name).map(str::to_owned);
    let mut step = StepReport {
        key: key.into(),
        state,
        ..StepReport::default()
    };
    match kind_of {
        "reasoning" => {
            step.kind = StepKind::Think;
            step.label = "Thinking".into();
            step.thinking = text("text");
        }
        "command_execution" => {
            step.kind = StepKind::Run;
            step.label = label("", str_of(item, "command"));
            step.command = text("command");
            step.output = text("aggregated_output").filter(|o| !o.is_empty());
            step.exit_code = item["exit_code"].as_i64().and_then(|c| c.try_into().ok());
        }
        "file_change" => {
            step.kind = StepKind::Change;
            let paths: Vec<&str> = item["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| str_of(c, "path"))
                .collect();
            step.label = label("Change", paths.first().copied());
            if state == StepState::Done {
                let changes = item["changes"].as_array().into_iter().flatten();
                let files = changes.filter_map(|change| {
                    let diff = str_of(change, "diff").filter(|d| !d.is_empty());
                    let count = |sign: char| {
                        let lines = diff?.lines().filter(|l| l.starts_with(sign));
                        u32::try_from(lines.count()).ok()
                    };
                    Some(FileChange {
                        path: str_of(change, "path")?.into(),
                        added: count('+'),
                        removed: count('-'),
                        diff: diff.map(Into::into),
                    })
                });
                step.files = Some(files.collect());
            }
        }
        "web_search" => {
            step.kind = StepKind::Web;
            step.label = label("Search", str_of(item, "query"));
            let links: Vec<Link> = item["results"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| {
                    Some(Link {
                        title: str_of(r, "title")?.into(),
                        url: str_of(r, "url")?.into(),
                    })
                })
                .collect();
            step.links = Some(links).filter(|l| !l.is_empty());
        }
        "todo_list" => {
            step.kind = StepKind::Plan;
            step.label = "Plan".into();
        }
        "collab_tool_call" => {
            step.kind = StepKind::Helper;
            step.label = label("Helper", str_of(item, "tool"));
        }
        "mcp_tool_call" => {
            step.label = label(
                str_of(item, "server").unwrap_or("Tool"),
                str_of(item, "tool"),
            );
        }
        _ => return None,
    }
    Some(step)
}

impl Codex {
    pub fn new(session: Option<String>) -> Self {
        Self {
            before: session.is_none().then(Tokens::default),
            session,
            home: PathBuf::new(),
            printed: None,
            began: SystemTime::now(),
        }
    }

    pub fn before(&mut self, codex_home: &Path) {
        self.home = codex_home.into();
        if let Some(id) = &self.session {
            self.before = codex_log::read(codex_home, id).and_then(|s| s.total);
        }
    }

    pub fn read(&mut self, event: &Value, log: &mut Log) {
        let Some(kind) = str_of(event, "type") else {
            return;
        };
        match kind {
            "thread.started" => {
                let id = str_of(event, "thread_id");
                self.session = id.map(Into::into).or(self.session.take());
                log.session(id);
                let asked = log.model_name().map(str::to_owned);
                log.model(asked.as_deref());
            }
            "item.started" | "item.updated" | "item.completed" => {
                let item = &event["item"];
                match str_of(item, "type") {
                    Some("agent_message") if kind == "item.completed" => {
                        log.answer(str_of(item, "text").unwrap_or_default());
                    }
                    // A warning; the turn goes on.
                    Some("error") => log.errors.extend(str_of(item, "message").map(Into::into)),
                    _ => {
                        if let Some(step) = step(kind, item) {
                            log.begin(step);
                        }
                    }
                }
            }
            "turn.completed" => {
                log.done = true;
                log.failed = false;
                let total = Tokens::of(&event["usage"]);
                self.printed = Some(total);
                if let Some(before) = self.before {
                    log.usage(usage(total.since(before), log.model_name(), self.began));
                }
            }
            "turn.failed" => {
                log.failed = true;
                log.errors
                    .extend(str_of(&event["error"], "message").map(Into::into));
            }
            "error" => log.errors.extend(str_of(event, "message").map(Into::into)),
            _ => {}
        }
    }

    /// The log knows the model, what a cut-off run used and when a limit lifts.
    pub fn finish(&mut self, log: &mut Log) {
        let Some(session) = self
            .session
            .as_deref()
            .and_then(|id| codex_log::read(&self.home, id))
        else {
            return;
        };
        log.model(session.model.as_deref());
        if let (Some(total), Some(before)) = (session.total.or(self.printed), self.before)
            && total != before
        {
            log.usage(usage(total.since(before), log.model_name(), self.began));
        }
        if let Some(at) = session.resets_at
            && !log.done
        {
            log.limit = Some(Limit {
                resets_at: Some(at),
            });
        }
    }
}
