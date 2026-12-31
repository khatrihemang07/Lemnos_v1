//! What AI answered and what steps did, in a trigram index, so that words are found in a long
//! history without reading it. A document's id carries its run's number, so a search joins
//! nothing. Titles, requests and file names are not in it: they are in the runs' rows.

use std::collections::HashSet;
use std::fmt::Write;

use rusqlite::{Connection, params};

use crate::StepReport;

/// Ids below a run's are its number times this.
const RUN: i64 = 1 << 32;
/// Set in the id of an answer, so that it is never a step's.
const ANSWER: i64 = 1 << 31;
/// The index is of three letters together.
const SHORTEST: usize = 3;

/// The number in a run's id.
pub(crate) fn number(run: &str) -> i64 {
    run.trim_start_matches('r').parse().unwrap_or_default()
}

fn replace(db: &Connection, id: i64, text: &str) -> rusqlite::Result<()> {
    db.prepare_cached("DELETE FROM search WHERE rowid = ?1")?
        .execute([id])?;
    db.prepare_cached("INSERT INTO search (rowid, text) VALUES (?1, ?2)")?
        .execute(params![id, text])?;
    Ok(())
}

/// Puts a step as it now is in the index.
pub(crate) fn step(
    db: &Connection,
    run: &str,
    seq: i64,
    report: &StepReport,
) -> rusqlite::Result<()> {
    let mut text = report.label.clone();
    let parts = [
        &report.command,
        &report.output,
        &report.thinking,
        &report.reason,
    ];
    for part in parts.into_iter().flatten() {
        let _ = write!(text, "\n{part}");
    }
    for file in report.files.iter().flatten() {
        let _ = write!(text, "\n{}", file.path);
        if let Some(diff) = &file.diff {
            let _ = write!(text, "\n{diff}");
        }
    }
    for link in report.links.iter().flatten() {
        let _ = write!(text, "\n{}\n{}", link.title, link.url);
    }
    replace(db, number(run) * RUN + (seq & (ANSWER - 1)), &text)
}

/// Puts the finished answers of a run in the index.
pub(crate) fn answers(db: &Connection, run: &str) -> rusqlite::Result<()> {
    let answers: Vec<(i64, String)> = db
        .prepare_cached("SELECT seq, text FROM message WHERE run = ?1 AND sender = 'ai'")?
        .query_map([run], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (seq, text) in answers {
        replace(db, number(run) * RUN + ANSWER + (seq & (ANSWER - 1)), &text)?;
    }
    Ok(())
}

pub(crate) fn forget(db: &Connection, run: &str) -> rusqlite::Result<()> {
    let first = number(run) * RUN;
    db.execute(
        "DELETE FROM search WHERE rowid >= ?1 AND rowid < ?2",
        [first, first + RUN],
    )?;
    Ok(())
}

pub(crate) fn clear(db: &Connection) -> rusqlite::Result<()> {
    db.execute("INSERT INTO search (search) VALUES ('delete-all')", [])?;
    Ok(())
}

/// The numbers of the runs whose answers or steps hold `words`; none for words too short.
pub(crate) fn runs(db: &Connection, words: &str) -> rusqlite::Result<HashSet<i64>> {
    if words.chars().count() < SHORTEST {
        return Ok(HashSet::new());
    }
    let phrase = format!("\"{}\"", words.replace('"', "\"\""));
    db.prepare("SELECT rowid >> 32 FROM search WHERE search MATCH ?1")?
        .query_map([phrase], |row| row.get(0))?
        .collect()
}
