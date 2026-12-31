//! What can be asked. Each answer is read under one lock, so that its `rev` covers it.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;

use crate::runs::{Core, State, word};
use crate::{
    ActivityFilter, ActivityPage, ActivityQuery, Analysis, ChatRow, ChatState, ChatView, Clock,
    Day, Error, Export, Failure, Harness, HarnessSummary, Message, Outcome, Result, RunRow,
    RunView, Step, bounds,
};

const PAGE: usize = 50;
const LATEST: usize = 200;
const FOLDERS: u32 = 8;
const LONGEST: usize = 5;
const DAY: i64 = 86_400_000;
/// The most steps one answer holds, and the most they take as JSON.
const STEPS: usize = 200;
const STEP_BYTES: usize = 3 << 20;

fn parse<T: DeserializeOwned>(word: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(word))
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

fn rev_of(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("SELECT value FROM meta WHERE key = 'rev'", [], |r| r.get(0))
}

/// A chat as stored.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ChatRecord {
    pub(crate) profile: String,
    pub(crate) harness: Harness,
    pub(crate) model: Option<String>,
    pub(crate) folder: String,
    pub(crate) session: Option<String>,
    pub(crate) session_for: Option<String>,
    pub(crate) rest: ChatState,
    pub(crate) resets_at: Option<i64>,
    pub(crate) queued: bool,
    id: String,
    title: String,
    reason: Option<String>,
    unread: bool,
    pinned: bool,
    archived: bool,
    at: i64,
}

const CHAT: &str = "SELECT profile, harness, model, folder, session, rest, resets_at, queued, id,
    title, reason, unread, pinned, archived, at, session_for FROM chat";

fn record(row: &Row) -> rusqlite::Result<ChatRecord> {
    Ok(ChatRecord {
        profile: row.get(0)?,
        harness: parse(row.get(1)?)?,
        model: row.get(2)?,
        folder: row.get(3)?,
        session: row.get(4)?,
        rest: parse(row.get(5)?)?,
        resets_at: row.get(6)?,
        queued: row.get::<_, Option<i64>>(7)?.is_some(),
        id: row.get(8)?,
        title: row.get(9)?,
        reason: row.get(10)?,
        unread: row.get(11)?,
        pinned: row.get(12)?,
        archived: row.get(13)?,
        at: row.get(14)?,
        session_for: row.get(15)?,
    })
}

pub(crate) fn chat_record(db: &Connection, id: &str) -> Result<ChatRecord> {
    Ok(db.query_row(&format!("{CHAT} WHERE id = ?1"), [id], record)?)
}

fn chat_row(state: &State, record: ChatRecord) -> rusqlite::Result<ChatRow> {
    let db = &state.db;
    let working = state.working(&record.id);
    let chat_state = if working {
        ChatState::Working
    } else if record.queued {
        ChatState::Queued
    } else {
        record.rest
    };
    let queue_place = if chat_state == ChatState::Queued {
        let ahead: Vec<String> = db
            .prepare(
                "SELECT id FROM chat WHERE queued IS NOT NULL
                 AND queued <= (SELECT queued FROM chat WHERE id = ?1)",
            )?
            .query_map([&record.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let waiting = ahead.iter().filter(|chat| !state.working(chat)).count();
        u32::try_from(waiting).ok()
    } else {
        None
    };
    let last_run: Option<(Option<String>, i64)> = db
        .query_row(
            "SELECT model, began FROM run WHERE chat = ?1 ORDER BY began DESC, rowid DESC LIMIT 1",
            [&record.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let step = if working {
        db.query_row(
            "SELECT json_extract(report, '$.label') FROM step
             WHERE chat = ?1 AND json_extract(report, '$.state') = 'working'
             ORDER BY seq DESC LIMIT 1",
            [&record.id],
            |r| r.get(0),
        )
        .optional()?
    } else {
        None
    };
    let latest: String = db
        .query_row(
            "SELECT substr(text, 1, 1000) FROM message WHERE chat = ?1 ORDER BY seq DESC LIMIT 1",
            [&record.id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default();
    let latest = latest.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(ChatRow {
        state: chat_state,
        unread: record.unread,
        pinned: record.pinned,
        archived: record.archived,
        profile: record.profile,
        harness: record.harness,
        model: record
            .model
            .or_else(|| last_run.as_ref().and_then(|(model, _)| model.clone())),
        folder: record.folder,
        latest: latest.chars().take(LATEST).collect(),
        at: record.at,
        began: last_run.map(|(_, began)| began).filter(|_| working),
        step,
        queue_place,
        resets_at: record.resets_at,
        reason: record
            .reason
            .filter(|_| !matches!(chat_state, ChatState::Working | ChatState::Queued)),
        id: record.id,
        title: record.title,
    })
}

fn messages(db: &Connection, chat: &str, after: i64) -> rusqlite::Result<Vec<Message>> {
    db.prepare(
        "SELECT seq, rev, sender, text, at, run, harness, state FROM message
         WHERE chat = ?1 AND rev > ?2 ORDER BY seq",
    )?
    .query_map(params![chat, after], |row| {
        Ok(Message {
            id: format!("m{}", row.get::<_, i64>(0)?),
            rev: row.get(1)?,
            from: parse(row.get(2)?)?,
            text: row.get(3)?,
            at: row.get(4)?,
            run: row.get(5)?,
            harness: row.get::<_, Option<String>>(6)?.map(parse).transpose()?,
            state: parse(row.get(7)?)?,
        })
    })?
    .collect()
}

/// Which steps an answer is about.
#[derive(Clone, Copy)]
pub(crate) enum Steps {
    /// The newest, or the newest made before a step.
    Newest(Option<i64>),
    /// Those changed since a `rev`, the longest changed first, so that none is passed over.
    After(i64),
    /// Every one, whole.
    All,
}

struct Page {
    steps: Vec<Step>,
    older: bool,
    more: bool,
    /// The `rev` the whole answer may claim, when not the latest.
    rev: Option<i64>,
}

fn step(row: &Row) -> rusqlite::Result<Step> {
    let json: String = row.get(6)?;
    Ok(Step {
        report: serde_json::from_str(&json)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
        id: format!("s{}", row.get::<_, i64>(0)?),
        run: row.get(1)?,
        rev: row.get(2)?,
        began: row.get(3)?,
        ended: row.get(4)?,
        trimmed: row.get(5)?,
        cut: false,
    })
}

const STEP: &str = "SELECT seq, run, rev, began, ended, trimmed, report FROM step";

/// Steps of a chat or a run, `column` being which, in the order made.
fn steps(db: &Connection, column: &str, id: &str, which: Steps) -> rusqlite::Result<Page> {
    let (bound, clause) = match which {
        Steps::Newest(before) => (before.unwrap_or(i64::MAX), "seq < ?2 ORDER BY seq DESC"),
        Steps::After(rev) => (rev, "rev > ?2 ORDER BY rev, seq"),
        Steps::All => (0, "seq > ?2 ORDER BY seq"),
    };
    let mut statement = db.prepare(&format!("{STEP} WHERE {column} = ?1 AND {clause}"))?;
    let mut rows = statement.query(params![id, bound])?;
    let mut steps: Vec<Step> = Vec::new();
    let mut bytes = 0;
    let mut left = false;
    while let Some(row) = rows.next()? {
        let mut step = step(row)?;
        if !matches!(which, Steps::All) {
            step.cut = bounds::shorten(&mut step.report);
            bytes += serde_json::to_string(&step).map_or(0, |json| json.len());
            let full = steps.len() >= STEPS || bytes > STEP_BYTES;
            // Those that changed together stay together, or `after` would pass some over.
            let tied = matches!(which, Steps::After(_))
                && steps.last().is_some_and(|last| last.rev == step.rev);
            if full && !tied && !steps.is_empty() {
                left = true;
                break;
            }
        }
        steps.push(step);
    }
    let after = matches!(which, Steps::After(_));
    let rev = steps.last().filter(|_| after && left).map(|step| step.rev);
    steps.sort_by_key(|step| step.id[1..].parse::<i64>().unwrap_or_default());
    Ok(Page {
        steps,
        older: left && !after,
        more: left && after,
        rev,
    })
}

fn run_row(db: &Connection, id: &str) -> rusqlite::Result<RunRow> {
    db.query_row(
        "SELECT r.chat, c.title, r.ask, r.profile, r.harness, r.model, r.outcome, r.reason,
             r.began, r.ended, r.usage, r.blocked, r.files, r.steps
         FROM run r JOIN chat c ON c.id = r.chat WHERE r.id = ?1",
        [id],
        |row| {
            Ok(RunRow {
                id: id.to_owned(),
                chat: row.get(0)?,
                title: row.get(1)?,
                ask: row.get(2)?,
                profile: row.get(3)?,
                harness: parse(row.get(4)?)?,
                model: row.get(5)?,
                outcome: parse(row.get(6)?)?,
                reason: row.get(7)?,
                began: row.get(8)?,
                ended: row.get(9)?,
                usage: row
                    .get::<_, Option<String>>(10)?
                    .and_then(|json| serde_json::from_str(&json).ok()),
                blocked: row.get(11)?,
                files: serde_json::from_str(&row.get::<_, String>(12)?).unwrap_or_default(),
                steps: row.get(13)?,
            })
        },
    )
}

fn run_ids(db: &Connection, chat: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT id FROM run WHERE chat = ?1 ORDER BY began, rowid")?
        .query_map([chat], |r| r.get(0))?
        .collect()
}

fn view(state: &State, id: &str, which: Steps) -> Result<ChatView> {
    let db = &state.db;
    let page = steps(db, "chat", id, which)?;
    let (messages, latest) = match which {
        // A page of older steps has no `rev` to go on from.
        Steps::Newest(Some(_)) => (Vec::new(), 0),
        Steps::Newest(None) | Steps::All => (messages(db, id, 0)?, rev_of(db)?),
        Steps::After(after) => (messages(db, id, after)?, rev_of(db)?),
    };
    Ok(ChatView {
        chat: chat_row(state, chat_record(db, id)?)?,
        rev: page.rev.unwrap_or(latest),
        messages,
        runs: run_ids(db, id)?
            .iter()
            .map(|run| run_row(db, run))
            .collect::<rusqlite::Result<_>>()?,
        steps: page.steps,
        older: page.older,
        more: page.more,
    })
}

/// SQL for whether run `r` is in a filter.
fn filter_sql(filter: ActivityFilter) -> &'static str {
    match filter {
        ActivityFilter::All => "1",
        ActivityFilter::Files => {
            "EXISTS (SELECT 1 FROM step s WHERE s.run = r.id
                AND (json_extract(s.report, '$.kind') = 'change'
                     OR json_array_length(s.report, '$.files') > 0))"
        }
        ActivityFilter::Commands => {
            "EXISTS (SELECT 1 FROM step s WHERE s.run = r.id
                AND (json_extract(s.report, '$.kind') = 'run'
                     OR json_extract(s.report, '$.command') IS NOT NULL))"
        }
        ActivityFilter::Web => {
            "EXISTS (SELECT 1 FROM step s WHERE s.run = r.id
                AND json_extract(s.report, '$.kind') = 'web')"
        }
        ActivityFilter::Trouble => {
            "(r.outcome IN ('failed', 'limited', 'interrupted')
              OR EXISTS (SELECT 1 FROM step s WHERE s.run = r.id
                AND json_extract(s.report, '$.state') IN ('failed', 'blocked')))"
        }
    }
}

/// Matches `?1`, a `LIKE` pattern or null, against what a run is about and what it did.
const SEARCH: &str = "(?1 IS NULL
    OR c.title LIKE ?1 ESCAPE '!' OR r.ask LIKE ?1 ESCAPE '!'
    OR EXISTS (SELECT 1 FROM message m WHERE m.chat = r.chat AND m.run = r.id
        AND m.text LIKE ?1 ESCAPE '!')
    OR EXISTS (SELECT 1 FROM step s WHERE s.run = r.id AND (
        json_extract(s.report, '$.label') LIKE ?1 ESCAPE '!'
        OR json_extract(s.report, '$.command') LIKE ?1 ESCAPE '!'
        OR json_extract(s.report, '$.output') LIKE ?1 ESCAPE '!'
        OR json_extract(s.report, '$.thinking') LIKE ?1 ESCAPE '!'
        OR json_extract(s.report, '$.reason') LIKE ?1 ESCAPE '!'
        OR EXISTS (SELECT 1 FROM json_each(s.report, '$.files') f
            WHERE json_extract(f.value, '$.path') LIKE ?1 ESCAPE '!'
               OR json_extract(f.value, '$.diff') LIKE ?1 ESCAPE '!')
        OR EXISTS (SELECT 1 FROM json_each(s.report, '$.links') l
            WHERE json_extract(l.value, '$.title') LIKE ?1 ESCAPE '!'
               OR json_extract(l.value, '$.url') LIKE ?1 ESCAPE '!'))))";

const FILTERS: [ActivityFilter; 5] = [
    ActivityFilter::All,
    ActivityFilter::Files,
    ActivityFilter::Commands,
    ActivityFilter::Web,
    ActivityFilter::Trouble,
];

/// The local day, counted from 1 January 1970.
fn local_day(db: &Connection, clock: &dyn Clock, at: i64) -> rusqlite::Result<i64> {
    let offset = match clock.offset(at) {
        Some(offset) => offset,
        None => db.query_row(
            "SELECT 1000 * (unixepoch(datetime(?1, 'unixepoch', 'localtime')) - ?1)",
            [at.div_euclid(1000)],
            |r| r.get(0),
        )?,
    };
    Ok((at + offset).div_euclid(DAY))
}

fn date(db: &Connection, day: i64) -> rusqlite::Result<String> {
    db.query_row("SELECT date(?1, 'unixepoch')", [day * 86_400], |r| r.get(0))
}

/// What is summed per harness.
#[derive(Default)]
struct Tally {
    runs: u32,
    finished: u32,
    times: Vec<i64>,
    priced: u32,
    usd: f64,
}

fn median(mut times: Vec<i64>) -> Option<i64> {
    times.sort_unstable();
    let middle = times.len() / 2;
    let upper = *times.get(middle)?;
    Some(if times.len().is_multiple_of(2) {
        i64::midpoint(times[middle - 1], upper)
    } else {
        upper
    })
}

/// The sums of an analysis as its runs are added.
#[derive(Default)]
struct Sums {
    by_day: Vec<(BTreeMap<Harness, f64>, u32)>,
    /// The one day looked at closely, counted as in `by_day`.
    chosen: Option<usize>,
    tallies: BTreeMap<Harness, Tally>,
    failures: BTreeMap<String, (BTreeMap<Harness, u32>, String)>,
    longest: Vec<RunRow>,
    usd: Option<f64>,
    previous: Option<f64>,
    estimated: bool,
    unpriced: u32,
}

impl Sums {
    /// `day` counts from the first day asked for; before it is the time compared with.
    fn add(&mut self, run: RunRow, day: i64) {
        let cost = run.usage.and_then(|u| u.usd);
        let Ok(index) = usize::try_from(day) else {
            if let Some(cost) = cost {
                *self.previous.get_or_insert(0.0) += cost;
            }
            return;
        };
        if let Some(of_day) = self.by_day.get_mut(index) {
            of_day.1 += 1;
            if let Some(cost) = cost {
                *of_day.0.entry(run.harness).or_insert(0.0) += cost;
            }
        }
        if let Some(cost) = cost {
            *self.usd.get_or_insert(0.0) += cost;
            self.estimated |= run.usage.is_some_and(|u| u.estimated);
        } else {
            self.unpriced += 1;
        }
        if self.chosen.is_some_and(|chosen| chosen != index) {
            return;
        }
        let tally = self.tallies.entry(run.harness).or_default();
        tally.runs += 1;
        if run.outcome == Outcome::Done {
            tally.finished += 1;
            tally
                .times
                .extend(run.ended.map(|e| (e - run.began).max(0)));
        }
        if let Some(cost) = cost {
            tally.priced += 1;
            tally.usd += cost;
        }
        if matches!(
            run.outcome,
            Outcome::Failed | Outcome::Limited | Outcome::Interrupted
        ) {
            let reason = run.reason.clone();
            let reason = reason.unwrap_or_else(|| "No reason given".to_owned());
            let failure = self.failures.entry(reason).or_default();
            *failure.0.entry(run.harness).or_insert(0) += 1;
            failure.1.clone_from(&run.id);
        }
        self.longest.push(run);
    }

    fn finish(mut self, db: &Connection, first: i64) -> Result<Analysis> {
        self.longest
            .sort_by_key(|run| std::cmp::Reverse(run.ended.map_or(0, |e| e - run.began)));
        self.longest.truncate(LONGEST);
        let mut failures: Vec<Failure> = self
            .failures
            .into_iter()
            .map(|(reason, (by_harness, last))| Failure {
                reason,
                runs: by_harness.values().sum(),
                last,
                by_harness,
            })
            .collect();
        failures.sort_by_key(|f| std::cmp::Reverse(f.runs));
        let days = (first..)
            .zip(self.by_day)
            .map(|(day, (by_harness, runs))| {
                Ok(Day {
                    day: date(db, day)?,
                    by_harness,
                    runs,
                })
            })
            .collect::<rusqlite::Result<_>>()?;
        let harnesses = self
            .tallies
            .into_iter()
            .map(|(harness, t)| HarnessSummary {
                harness,
                runs: t.runs,
                finished: t.finished,
                median_ms: median(t.times),
                usd_per_run: (t.priced > 0).then(|| t.usd / f64::from(t.priced)),
            })
            .collect();
        Ok(Analysis {
            usd: self.usd,
            previous_usd: self.previous,
            estimated: self.estimated,
            unpriced: self.unpriced,
            days,
            harnesses,
            failures,
            longest: self.longest,
        })
    }
}

impl Core {
    pub(crate) fn list(&self, archived: bool) -> Result<Vec<ChatRow>> {
        let state = self.state();
        let records: Vec<ChatRecord> = state
            .db
            .prepare(&format!(
                "{CHAT} WHERE archived = ?1 ORDER BY at DESC, rowid DESC"
            ))?
            .query_map([archived], record)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(records
            .into_iter()
            .map(|record| chat_row(&state, record))
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn chat(&self, id: &str, which: Steps) -> Result<ChatView> {
        view(&self.state(), id, which)
    }

    pub(crate) fn step(&self, id: &str) -> Result<Step> {
        let seq: i64 = id
            .strip_prefix('s')
            .and_then(|seq| seq.parse().ok())
            .ok_or(Error::NotFound)?;
        let state = self.state();
        let mut found = state
            .db
            .query_row(&format!("{STEP} WHERE seq = ?1"), [seq], step)?;
        bounds::keep(&mut found.report);
        Ok(found)
    }

    pub(crate) fn run(&self, id: &str, which: Steps) -> Result<RunView> {
        let state = self.state();
        let db = &state.db;
        let answer: Vec<String> = db
            .prepare(
                "SELECT text FROM message
                 WHERE chat = (SELECT chat FROM run WHERE id = ?1) AND run = ?1 AND sender = 'ai'
                 ORDER BY seq",
            )?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let run = run_row(db, id)?;
        let page = steps(db, "run", id, which)?;
        let latest = match which {
            Steps::Newest(Some(_)) => 0,
            _ => rev_of(db)?,
        };
        Ok(RunView {
            run,
            answer: answer.join("\n\n"),
            rev: page.rev.unwrap_or(latest),
            steps: page.steps,
            older: page.older,
            more: page.more,
        })
    }

    /// `before` is the `began` of the last run held. Runs that began together share a page.
    pub(crate) fn activity(&self, query: &ActivityQuery) -> Result<ActivityPage> {
        let state = self.state();
        let db = &state.db;
        let pattern = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|words| !words.is_empty())
            .map(|words| {
                let escaped = words
                    .replace('!', "!!")
                    .replace('%', "!%")
                    .replace('_', "!_");
                format!("%{escaped}%")
            });
        let from = "FROM run r JOIN chat c ON c.id = r.chat";
        let mut counts = BTreeMap::new();
        for filter in FILTERS {
            let sql = format!(
                "SELECT count(*) {from} WHERE {SEARCH} AND {}",
                filter_sql(filter)
            );
            counts.insert(filter, db.query_row(&sql, [&pattern], |r| r.get(0))?);
        }
        let filter = filter_sql(query.filter.unwrap_or(ActivityFilter::All));
        let sql = format!(
            "SELECT r.id, r.began {from} WHERE {SEARCH} AND {filter}
             AND (?2 IS NULL OR r.began < ?2) ORDER BY r.began DESC, r.rowid DESC"
        );
        let mut statement = db.prepare(&sql)?;
        let mut rows = statement.query(params![pattern, query.before])?;
        let mut runs: Vec<RunRow> = Vec::new();
        let mut more = false;
        while let Some(row) = rows.next()? {
            let (id, began): (String, i64) = (row.get(0)?, row.get(1)?);
            if runs.len() >= PAGE && runs.last().is_some_and(|last| last.began != began) {
                more = true;
                break;
            }
            runs.push(run_row(db, &id)?);
        }
        Ok(ActivityPage { runs, counts, more })
    }

    pub(crate) fn analysis(
        &self,
        days: u32,
        harness: Option<Harness>,
        chosen: Option<&str>,
    ) -> Result<Analysis> {
        if !(1..=366).contains(&days) {
            return Err(Error::Invalid("Ask for 7 or 30 days.".to_owned()));
        }
        let state = self.state();
        let db = &state.db;
        let clock = self.clock.as_ref();
        let span = i64::from(days);
        let today = local_day(db, clock, self.clock.now())?;
        let first = today - span + 1;
        // No zone is more than a day and a half from another.
        let since = (first - span - 2) * DAY;
        let ids: Vec<(String, i64)> = db
            .prepare(
                "SELECT id, began FROM run WHERE began >= ?1 AND outcome != 'working'
                 AND (?2 IS NULL OR harness = ?2) ORDER BY began",
            )?
            .query_map(params![since, harness.map(word)], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let chosen = match chosen {
            None => None,
            Some(chosen) => {
                let mut found = None;
                for (index, day) in (first..=today).enumerate() {
                    if date(db, day)? == chosen {
                        found = Some(index);
                    }
                }
                Some(found.ok_or_else(|| {
                    Error::Invalid("That day is not among those asked for.".to_owned())
                })?)
            }
        };
        let mut sums = Sums {
            by_day: (0..days).map(|_| Default::default()).collect(),
            chosen,
            ..Sums::default()
        };
        for (id, began) in ids {
            let day = local_day(db, clock, began)?;
            if day >= first - span && day <= today {
                sums.add(run_row(db, &id)?, day - first);
            }
        }
        sums.finish(db, first)
    }

    pub(crate) fn folders(&self) -> Result<Vec<String>> {
        let state = self.state();
        let default = state.config.default_folder.to_string_lossy().into_owned();
        let used: Vec<String> = state
            .db
            .prepare("SELECT folder FROM chat GROUP BY folder ORDER BY max(at) DESC LIMIT ?1")?
            .query_map([FOLDERS], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut seen = BTreeSet::new();
        Ok(std::iter::once(default)
            .chain(used)
            .filter(|folder| seen.insert(folder.clone()))
            .collect())
    }

    pub(crate) fn export(&self) -> Result<Export> {
        let state = self.state();
        let ids: Vec<String> = state
            .db
            .prepare("SELECT id FROM chat ORDER BY rowid")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let chats = ids
            .iter()
            .map(|id| view(&state, id, Steps::All))
            .collect::<Result<_>>()?;
        Ok(Export {
            version: 1,
            exported_at: self.clock.now(),
            chats,
        })
    }
}
