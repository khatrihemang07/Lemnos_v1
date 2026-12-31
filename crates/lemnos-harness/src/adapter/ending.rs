//! How a run ended, why, and whether it was the plan's limit. What is unknown is said as it is.

use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Days, Local, NaiveDate, NaiveDateTime, NaiveTime};

use super::{End, Limit, Log, name};
use crate::{Ending, Harness};

pub(super) struct Closing {
    pub outcome: Ending,
    pub reason: Option<String>,
    pub limit: Option<Limit>,
}

pub(super) fn of(harness: Harness, log: &Log, end: &End, stderr: &str) -> Closing {
    let plain = |outcome, reason| Closing {
        outcome,
        reason,
        limit: None,
    };
    let code = match end {
        End::NotStarted(reason) => return plain(Ending::Failed, Some(reason.clone())),
        End::Stopped => return plain(Ending::Stopped, None),
        End::Exited(code) => *code,
        End::Hung => None,
    };
    if log.done && !log.failed {
        return plain(Ending::Done, None);
    }
    if matches!(end, End::Hung) && log.errors.is_empty() {
        return plain(
            Ending::Failed,
            Some(format!("{} stopped responding.", name(harness))),
        );
    }
    let mut words = log.errors.join("\n");
    // What it wrote to standard error counts only if it left unhappy.
    if code != Some(0) {
        words.push('\n');
        words.push_str(stderr);
    }
    let words = words.replace('’', "'").to_ascii_lowercase();
    let limit = limit_of(harness, log, code, &words);
    let reason = match limit {
        Some(_) => format!("{} reached its plan limit.", name(harness)),
        None => why(harness, log, code, &words),
    };
    Closing {
        outcome: Ending::Failed,
        reason: Some(reason),
        limit,
    }
}

/// Whether the tool's words are its refusal to resume a session it does not have. Claude also
/// says so in a field of its result, which its reader takes.
pub(super) fn missing_session(harness: Harness, log: &Log, stderr: &str) -> bool {
    let said = match harness {
        Harness::Claude => "No conversation found with session ID",
        // 0.167, on standard error.
        Harness::Codex => "no rollout found for thread id",
        // 1.100, the error of its result.
        Harness::CommandCode => "is neither an existing .jsonl transcript nor a known session-id",
        Harness::Address => return false,
    };
    stderr.contains(said) || log.errors.iter().any(|error| error.contains(said))
}

fn has(words: &str, any: &[&str]) -> bool {
    any.iter().any(|w| words.contains(w))
}

fn limit_of(harness: Harness, log: &Log, code: Option<i32>, words: &str) -> Option<Limit> {
    let has = |any: &[&str]| has(words, any);
    let reached = match harness {
        Harness::Claude => {
            (has(&["you've hit your"]) && has(&["limit"]))
                || has(&["monthly spend limit", "usage limit reached"])
        }
        Harness::Codex => has(&[
            "hit your usage limit",
            "usage_limit_exceeded",
            "usage_limit_reached",
            "out of credits",
            "workspace credit limit",
        ]),
        Harness::CommandCode => {
            code == Some(10)
                || has(&["insufficient credits"])
                || (has(&["you've reached"]) && has(&["limit"]))
                // A spend cap leaves as a refused permission.
                || (code == Some(4) && has(&["spend", "usage_exceeded", "limit"]))
        }
        Harness::Address => false,
    };
    let limit = log
        .limit
        .or_else(|| reached.then_some(Limit { resets_at: None }))?;
    Some(Limit {
        resets_at: limit.resets_at.or_else(|| match harness {
            Harness::Codex => try_again_at(words, Local::now().naive_local()),
            Harness::CommandCode => resets_in(words),
            _ => None,
        }),
    })
}

/// Why it failed, when it was not the plan's limit.
fn why(harness: Harness, log: &Log, code: Option<i32>, words: &str) -> String {
    let who = name(harness);
    let has = |any: &[&str]| has(words, any);
    let by_code = match (harness, code) {
        (Harness::CommandCode, Some(3)) => Some("is signed out"),
        (Harness::CommandCode, Some(5)) => Some("refused: too many requests"),
        (Harness::CommandCode, Some(6)) => Some("could not reach its service"),
        (Harness::CommandCode, Some(7)) => Some("had a service problem"),
        (Harness::CommandCode, Some(8)) => Some("stopped at its turn limit"),
        (Harness::CommandCode, Some(11)) => Some("needs an update"),
        _ => None,
    };
    let by_words = || {
        if has(&[
            "not logged in",
            "/login",
            "authentication_failed",
            "authentication_error",
            "not authenticated",
            "authentication failed",
            "401 unauthorized",
            "status 401",
            "token has expired",
            "invalid api key",
            "invalid bearer token",
        ]) {
            Some("is signed out")
        } else if has(&["prompt is too long", "context window", "context_length"]) {
            Some("got more than the model can hold")
        } else if has(&["rate limit", "rate_limit", "status 429"]) {
            Some("refused: too many requests")
        } else if has(&[
            "connection error",
            "unable to connect",
            "network error",
            "stream disconnected",
            "error sending request",
            "enotfound",
            "econnrefused",
            "fetch failed",
        ]) {
            Some("could not reach its service")
        } else {
            None
        }
    };
    let said = log
        .errors
        .iter()
        .rev()
        .find_map(|e| e.lines().find(|l| !l.trim().is_empty()));
    match by_code.or_else(by_words) {
        Some("is signed out") => {
            let login = match harness {
                Harness::Claude => "claude auth login",
                Harness::Codex => "codex login",
                _ => "command-code login",
            };
            format!("{who} is signed out. In Terminal, run: {login}")
        }
        Some(what) => format!("{who} {what}."),
        None => match (said, code) {
            (Some(said), _) => format!("{who}: {}", said.chars().take(200).collect::<String>()),
            (None, Some(0)) => format!("{who} ended without finishing."),
            (None, Some(code)) => format!("{who} stopped with an error (exit code {code})."),
            (None, None) => format!("{who} was ended by the system."),
        },
    }
}

/// Command Code's "resets in 2d 3h" or "2h 3m", from now.
fn resets_in(words: &str) -> Option<i64> {
    let after = words.split_once("resets in ")?.1;
    let mut seconds: u64 = 0;
    for part in after.split(' ') {
        let part = part.trim_end_matches(['.', ',']);
        let Some(unit) = part.chars().last() else {
            break;
        };
        let Ok(count) = part[..part.len() - unit.len_utf8()].parse::<u64>() else {
            break;
        };
        seconds += count
            * match unit {
                'd' => 86_400,
                'h' => 3_600,
                'm' => 60,
                _ => break,
            };
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let millis = i64::try_from(now.as_millis()).ok()?;
    let seconds = i64::try_from(seconds).ok()?;
    (seconds > 0).then(|| millis + seconds * 1_000)
}

/// Codex's "try again at 3:45 pm." or "... at jan 5th, 2027 3:45 pm.", in local time.
fn try_again_at(words: &str, now: NaiveDateTime) -> Option<i64> {
    let after = words.split_once("try again at ")?.1;
    let after = after.split_once("m.").map_or(after, |(a, _)| a);
    let after = format!("{}m", after.trim_end_matches(['m', '.', '\n']));
    let parts: Vec<&str> = after.split_whitespace().collect();
    let time = |a: &str, b: &str| {
        NaiveTime::parse_from_str(&format!("{a} {}", b.to_ascii_uppercase()), "%I:%M %p").ok()
    };
    let at = match parts.as_slice() {
        [clock, half, ..] if clock.contains(':') => {
            let today = now.date().and_time(time(clock, half)?);
            if today >= now {
                today
            } else {
                today.checked_add_days(Days::new(1))?
            }
        }
        [month, day, year, clock, half, ..] => {
            let day = day.trim_end_matches(|c: char| !c.is_ascii_digit());
            let date =
                NaiveDate::parse_from_str(&format!("{month} {day} {year}"), "%b %d %Y").ok()?;
            date.and_time(time(clock, half)?)
        }
        _ => return None,
    };
    Some(at.and_local_timezone(Local).earliest()?.timestamp_millis())
}
