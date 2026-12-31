//! Codex's own log of a session (`$CODEX_HOME/sessions/…/rollout-…-<id>.jsonl`). What it prints
//! counts the whole session and names neither the model nor when a limit lifts; the log does.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{count, str_of};

/// Totals of a session: read at all, from a cache, written to one, and output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tokens {
    pub input: u64,
    pub cached: u64,
    pub written: u64,
    pub output: u64,
}

impl Tokens {
    pub fn of(usage: &Value) -> Self {
        Self {
            input: count(usage, "input_tokens"),
            cached: count(usage, "cached_input_tokens"),
            written: count(usage, "cache_write_input_tokens"),
            output: count(usage, "output_tokens"),
        }
    }

    pub fn since(self, before: Self) -> Self {
        Self {
            input: self.input.saturating_sub(before.input),
            cached: self.cached.saturating_sub(before.cached),
            written: self.written.saturating_sub(before.written),
            output: self.output.saturating_sub(before.output),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Session {
    pub total: Option<Tokens>,
    pub model: Option<String>,
    /// When the used-up window lifts, in Unix milliseconds.
    pub resets_at: Option<i64>,
}

/// `sessions/<year>/<month>/<day>/…<id>.jsonl`.
fn find(folder: &Path, end: &str, depth: u8) -> Option<PathBuf> {
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0
                && let Some(found) = find(&path, end, depth - 1)
            {
                return Some(found);
            }
        } else if path.to_str().is_some_and(|p| p.ends_with(end)) {
            return Some(path);
        }
    }
    None
}

pub(super) fn read(codex_home: &Path, id: &str) -> Option<Session> {
    let file = find(&codex_home.join("sessions"), &format!("-{id}.jsonl"), 3)?;
    let mut session = Session::default();
    for line in BufReader::new(File::open(file).ok()?).split(b'\n') {
        let Ok(line) = line else { break };
        let line = String::from_utf8_lossy(&line);
        if !line.contains("token_count") && !line.contains("turn_context") {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let payload = &event["payload"];
        if str_of(&event, "type") == Some("turn_context") {
            session.model = str_of(payload, "model").map(Into::into);
        } else if str_of(payload, "type") == Some("token_count") {
            let total = &payload["info"]["total_token_usage"];
            if total.is_object() {
                session.total = Some(Tokens::of(total));
            }
            let limits = &payload["rate_limits"];
            if limits.is_object() {
                // The latest of the windows that are full.
                session.resets_at = ["primary", "secondary"]
                    .iter()
                    .filter(|w| limits[**w]["used_percent"].as_f64() >= Some(100.0))
                    .filter_map(|w| limits[*w]["resets_at"].as_i64())
                    .max()
                    .map(|s| s.saturating_mul(1_000));
            }
        }
    }
    Some(session)
}
