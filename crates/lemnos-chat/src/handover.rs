//! What a profile without the chat's session is told of the work before: the conversation and
//! the reported steps as text, the newest of them up to a bound.

use std::fmt::Write;

use rusqlite::Connection;

use crate::StepReport;
use crate::runs::word;

/// The most one message or step takes.
const ENTRY: usize = 4_000;

fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn step(json: &str) -> Option<String> {
    let step: StepReport = serde_json::from_str(json).ok()?;
    let mut line = format!("Step ({}): {}", word(step.state), step.label);
    if let Some(command) = &step.command {
        let _ = write!(line, "\n  command: {command}");
    }
    if let Some(code) = step.exit_code {
        let _ = write!(line, "\n  exit code: {code}");
    }
    for file in step.files.iter().flatten() {
        let _ = write!(line, "\n  file: {}", file.path);
    }
    Some(line)
}

/// `ask` alone for a chat's first run, else the earlier work followed by it. A call of a skill
/// only works at the very start, so there the earlier work follows it.
pub(crate) fn prompt(
    db: &Connection,
    chat: &str,
    ask: &str,
    skill: bool,
    max: usize,
) -> rusqlite::Result<String> {
    // Newest first, so that reading stops at the bound.
    let mut entries = db.prepare(
        "SELECT at, 0 AS kind, seq, sender, text FROM message WHERE chat = ?1 AND pending = 0
         UNION ALL
         SELECT began, 1, seq, '', report FROM step WHERE chat = ?1
         ORDER BY at DESC, kind DESC, seq DESC",
    )?;
    let mut rows = entries.query([chat])?;
    let mut kept = Vec::new();
    let mut used = 0;
    let mut left_out = false;
    while let Some(row) = rows.next()? {
        let (kind, sender, text): (i64, String, String) = (row.get(1)?, row.get(3)?, row.get(4)?);
        let entry = match (kind, sender.as_str()) {
            (0, "user") => format!("User: {text}"),
            (0, _) => format!("AI: {text}"),
            _ => match step(&text) {
                Some(line) => line,
                None => continue,
            },
        };
        let entry = clip(&entry, ENTRY.min(max));
        used += entry.chars().count();
        if used > max {
            left_out = true;
            break;
        }
        kept.push(entry);
    }
    if kept.is_empty() && !left_out {
        return Ok(ask.to_owned());
    }
    kept.reverse();
    let omitted = if left_out {
        "(Earlier parts are left out.)\n\n"
    } else {
        ""
    };
    let before = format!(
        "You are taking over a chat that began before this session. The conversation and the \
         steps reported so far follow. The steps may be incomplete; check the work folder.\n\n\
         {omitted}{}",
        kept.join("\n\n")
    );
    Ok(if skill {
        format!("{ask}\n\n--- What came before ---\n\n{before}")
    } else {
        format!("{before}\n\n--- The user now says ---\n\n{ask}")
    })
}
