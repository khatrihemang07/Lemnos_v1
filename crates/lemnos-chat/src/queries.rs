//! What can be asked. Each answer is read under one lock, so that its `rev` covers it.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;

use crate::runs::{Core, Snapshot, word};
use crate::{
    ActivityFilter, ActivityPage, ActivityQuery, Analysis, Ask, ChatRow, ChatState, ChatView,
    Clock, Day, Error, Export, Failure, Harness, HarnessSummary, Message, Outcome, Result, RunRow,
    RunView, Step, Waits, bounds, search,
};

const PAGE: usize = 50;
const LATEST: usize = 200;
const FOLDERS: u32 = 8;
const LONGEST: usize = 5;
const DAY: i64 = 86_400_000;
/// The most of a message, of a request and of file names that a list carries.
const LONG: usize = 16 * 1024;
const ASK: usize = 2 * 1024;
const FILES: usize = 50;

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
    pub(crate) reason: Option<String>,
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

fn chat_row(db: &Connection, now: &Snapshot, record: ChatRecord) -> rusqlite::Result<ChatRow> {
    let working = now.working.contains(&record.id);
    let chat_state = if working {
        ChatState::Working
    } else if record.queued {
        ChatState::Queued
    } else {
        record.rest
    };
    let queue_place = if chat_state == ChatState::Queued {
        let ahead: Vec<String> = db
            .prepare_cached(
                "SELECT id FROM chat WHERE queued IS NOT NULL
                 AND queued <= (SELECT queued FROM chat WHERE id = ?1)",
            )?
            .query_map([&record.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let waiting = ahead.iter().filter(|chat| !now.working.contains(*chat));
        u32::try_from(waiting.count()).ok()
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
    // Those at work, the first begun first.
    let at_work: Vec<String> = if working {
        db.prepare_cached(
            "SELECT json_extract(report, '$.label') FROM step
             WHERE chat = ?1 AND json_extract(report, '$.state') = 'working'
             ORDER BY began, seq",
        )?
        .query_map([&record.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?
    } else {
        Vec::new()
    };
    let asks = if working {
        let json: Option<String> = db
            .prepare_cached(
                "SELECT asks FROM run WHERE chat = ?1 AND asks IS NOT NULL
                 AND outcome = 'working'",
            )?
            .query_row([&record.id], |r| r.get(0))
            .optional()?;
        json.and_then(|json| serde_json::from_str::<Vec<Ask>>(&json).ok())
            .and_then(|asks| asks.into_iter().next())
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
        chosen: record.model.clone(),
        model: record
            .model
            .or_else(|| last_run.as_ref().and_then(|(model, _)| model.clone())),
        folder: record.folder,
        latest: latest.chars().take(LATEST).collect(),
        at: record.at,
        began: last_run.map(|(_, began)| began).filter(|_| working),
        steps_working: u32::try_from(at_work.len()).unwrap_or(u32::MAX),
        step: at_work.into_iter().next(),
        queue_place,
        resets_at: record.resets_at.filter(|_| !working),
        reason: record
            .reason
            .filter(|_| !matches!(chat_state, ChatState::Working | ChatState::Queued)),
        open: now.open.contains(&record.id),
        running: now
            .running
            .get(&record.id)
            .copied()
            .filter(|_| !working)
            .unwrap_or(0),
        asks,
        id: record.id,
        title: record.title,
    })
}

/// Which messages and steps an answer is about.
#[derive(Clone, Copy)]
pub(crate) enum Which {
    /// The newest of both.
    Newest,
    /// Steps made before one.
    StepsBefore(i64),
    /// Messages before one.
    MessagesBefore(i64),
    /// What changed since a `rev`, the longest changed first, so that none is passed over.
    After(i64),
    /// Every one, whole.
    All,
}

/// Part of a chat's messages or steps.
struct Page<T> {
    items: Vec<T>,
    /// Some did not fit: earlier ones, or with `After` later changes.
    left: bool,
    /// The `rev` up to which a page of changes is complete.
    upto: Option<i64>,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            left: false,
            upto: None,
        }
    }
}

/// What a page is made of.
trait Item: serde::Serialize + Sized {
    const SELECT: &str;
    /// The most one answer holds, and the most they take as JSON.
    const MOST: usize;
    const BYTES: usize;
    fn read(row: &Row) -> rusqlite::Result<Self>;
    fn shorten(&mut self);
    fn rev(&self) -> i64;
    fn id(&self) -> &str;
}

impl Item for Step {
    const SELECT: &str = STEP;
    const MOST: usize = 200;
    const BYTES: usize = 3 << 20;

    fn read(row: &Row) -> rusqlite::Result<Self> {
        let json: String = row.get(6)?;
        Ok(Self {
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

    fn shorten(&mut self) {
        self.cut = bounds::shorten(&mut self.report);
    }

    fn rev(&self) -> i64 {
        self.rev
    }

    fn id(&self) -> &str {
        &self.id
    }
}

impl Item for Message {
    const SELECT: &str = MESSAGE;
    const MOST: usize = 100;
    const BYTES: usize = 3 << 19;

    fn read(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: format!("m{}", row.get::<_, i64>(0)?),
            rev: row.get(1)?,
            from: parse(row.get(2)?)?,
            text: row.get(3)?,
            at: row.get(4)?,
            run: row.get(5)?,
            harness: row.get::<_, Option<String>>(6)?.map(parse).transpose()?,
            state: parse(row.get(7)?)?,
            cut: false,
        })
    }

    fn shorten(&mut self) {
        self.cut = self.text.len() > LONG;
        bounds::ends(&mut self.text, LONG);
    }

    fn rev(&self) -> i64 {
        self.rev
    }

    fn id(&self) -> &str {
        &self.id
    }
}

const STEP: &str = "SELECT seq, run, rev, began, ended, trimmed, report FROM step";
const MESSAGE: &str = "SELECT seq, rev, sender, text, at, run, harness, state FROM message";

/// The messages or steps of a chat or a run, `column` being which, in the order made.
fn page<T: Item>(
    db: &Connection,
    column: &str,
    id: &str,
    which: Which,
) -> rusqlite::Result<Page<T>> {
    let (bound, clause) = match which {
        Which::Newest => (i64::MAX, "seq < ?2 ORDER BY seq DESC"),
        Which::StepsBefore(seq) | Which::MessagesBefore(seq) => (seq, "seq < ?2 ORDER BY seq DESC"),
        Which::After(rev) => (rev, "rev > ?2 ORDER BY rev, seq"),
        Which::All => (0, "seq > ?2 ORDER BY seq"),
    };
    let after = matches!(which, Which::After(_));
    let sql = format!("{} WHERE {column} = ?1 AND {clause}", T::SELECT);
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query(params![id, bound])?;
    let mut items: Vec<T> = Vec::new();
    let mut bytes = 0;
    let mut left = false;
    while let Some(row) = rows.next()? {
        let mut item = T::read(row)?;
        if !matches!(which, Which::All) {
            item.shorten();
            bytes += serde_json::to_string(&item).map_or(0, |json| json.len());
            let full = items.len() >= T::MOST || bytes > T::BYTES;
            // Those that changed together stay together, or `after` would pass some over.
            let tied = after && items.last().is_some_and(|last| last.rev() == item.rev());
            if full && !tied && !items.is_empty() {
                left = true;
                break;
            }
        }
        items.push(item);
    }
    let upto = items.last().filter(|_| after && left).map(Item::rev);
    items.sort_by_key(|item| item.id()[1..].parse::<i64>().unwrap_or_default());
    Ok(Page { items, left, upto })
}

fn run_row(db: &Connection, id: &str) -> rusqlite::Result<RunRow> {
    db.prepare_cached(
        "SELECT r.chat, c.title, r.ask, r.profile, r.harness, r.model, r.outcome, r.reason,
             r.began, r.ended, r.usage, r.blocked, r.files, r.steps, r.why
         FROM run r JOIN chat c ON c.id = r.chat WHERE r.id = ?1",
    )?
    .query_row([id], |row| {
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
            why: row.get(14)?,
        })
    })
}

/// A run as a list carries it.
fn listed(db: &Connection, id: &str) -> rusqlite::Result<RunRow> {
    let mut run = run_row(db, id)?;
    bounds::ends(&mut run.ask, ASK);
    run.files.truncate(FILES);
    Ok(run)
}

/// The runs of what an answer holds and the chat's latest; for a page of the chat as it was,
/// also those begun within its span, which may have left nothing in it.
fn runs_of(
    db: &Connection,
    chat: &str,
    messages: &[Message],
    steps: &[Step],
    which: Which,
) -> rusqlite::Result<Vec<RunRow>> {
    let all = matches!(which, Which::All);
    let runs: Vec<(String, i64)> = db
        .prepare_cached("SELECT id, began FROM run WHERE chat = ?1 ORDER BY began, rowid")?
        .query_map([chat], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut named: HashSet<&str> = steps.iter().map(|step| step.run.as_str()).collect();
    named.extend(messages.iter().filter_map(|message| message.run.as_deref()));
    named.extend(runs.last().map(|(id, _)| id.as_str()));
    let times = || {
        let steps = steps.iter().map(|step| step.began);
        messages.iter().map(|message| message.at).chain(steps)
    };
    let span = match which {
        Which::Newest => times().min().map(|first| first..=i64::MAX),
        Which::StepsBefore(_) | Which::MessagesBefore(_) => {
            times().min().zip(times().max()).map(|(a, b)| a..=b)
        }
        Which::After(_) | Which::All => None,
    };
    runs.iter()
        .filter(|(id, began)| {
            all || named.contains(id.as_str())
                || span.as_ref().is_some_and(|span| span.contains(began))
        })
        .map(|(id, _)| if all { run_row(db, id) } else { listed(db, id) })
        .collect()
}

fn view(db: &Connection, now: &Snapshot, id: &str, which: Which) -> Result<ChatView> {
    let record = chat_record(db, id)?;
    let messages: Page<Message> = match which {
        Which::StepsBefore(_) => Page::default(),
        _ => page(db, "chat", id, which)?,
    };
    let steps: Page<Step> = match which {
        Which::MessagesBefore(_) => Page::default(),
        _ => page(db, "chat", id, which)?,
    };
    let rev = match which {
        // A page of older ones has no `rev` to go on from.
        Which::StepsBefore(_) | Which::MessagesBefore(_) => 0,
        _ => match messages.upto.into_iter().chain(steps.upto).min() {
            Some(upto) => upto,
            None => rev_of(db)?,
        },
    };
    let after = matches!(which, Which::After(_));
    Ok(ChatView {
        chat: chat_row(db, now, record)?,
        rev,
        runs: runs_of(db, id, &messages.items, &steps.items, which)?,
        older: steps.left && !after,
        older_messages: messages.left && !after,
        more: after && (messages.left || steps.left),
        messages: messages.items,
        steps: steps.items,
    })
}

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

/// What is summed per account.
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
    /// Without their dates, which `finish` gives them.
    by_day: Vec<Day>,
    /// The one day looked at closely, counted as in `by_day`.
    chosen: Option<usize>,
    tallies: BTreeMap<(Harness, String), Tally>,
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
            of_day.runs += 1;
            *of_day.runs_by.entry(run.harness).or_insert(0) += 1;
            if let Some(cost) = cost {
                *of_day.by_harness.entry(run.harness).or_insert(0.0) += cost;
            } else {
                *of_day.unpriced_by.entry(run.harness).or_insert(0) += 1;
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
        let tally = self
            .tallies
            .entry((run.harness, run.profile.clone()))
            .or_default();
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
            .map(|(day, sums)| {
                Ok(Day {
                    day: date(db, day)?,
                    ..sums
                })
            })
            .collect::<rusqlite::Result<_>>()?;
        let harnesses = self
            .tallies
            .into_iter()
            .map(|((harness, profile), t)| HarnessSummary {
                harness,
                profile,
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

/// A run's id and when it began, with whether it is in each of [`FILTERS`].
type Found = (String, i64, [bool; 5]);

/// Every run that holds `words`, newest first, from one reading of the runs' rows.
fn found(db: &Connection, words: Option<&str>) -> rusqlite::Result<Vec<Found>> {
    let inside = match words {
        Some(words) => search::runs(db, words)?,
        None => HashSet::new(),
    };
    let needle = words.map(str::to_lowercase);
    let mut statement = db.prepare(
        "SELECT r.id, r.began, r.changed, r.commands, r.web,
             r.outcome IN ('failed', 'limited', 'interrupted') OR r.blocked + r.failed > 0,
             c.title, r.ask, r.files
         FROM run r JOIN chat c ON c.id = r.chat ORDER BY r.began DESC, r.rowid DESC",
    )?;
    let mut rows = statement.query([])?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if let Some(needle) = &needle
            && !inside.contains(&search::number(&id))
        {
            let holds = |text: &str| text.to_lowercase().contains(needle.as_str());
            let files: Vec<String> =
                serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default();
            if !holds(&row.get::<_, String>(6)?)
                && !holds(&row.get::<_, String>(7)?)
                && !files.iter().any(|path| holds(path))
            {
                continue;
            }
        }
        let flags = [true, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?];
        found.push((id, row.get(1)?, flags));
    }
    Ok(found)
}

impl Core {
    pub(crate) fn list(&self, archived: bool) -> Result<Vec<ChatRow>> {
        self.ask(|db, now| {
            let records: Vec<ChatRecord> = db
                .prepare(&format!(
                    "{CHAT} WHERE archived = ?1 ORDER BY at DESC, rowid DESC"
                ))?
                .query_map([archived], record)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(records
                .into_iter()
                .map(|record| chat_row(db, now, record))
                .collect::<rusqlite::Result<_>>()?)
        })
    }

    pub(crate) fn chat(&self, id: &str, which: Which) -> Result<ChatView> {
        self.ask(|db, now| view(db, now, id, which))
    }

    pub(crate) fn message(&self, id: &str) -> Result<Message> {
        let seq: i64 = id
            .strip_prefix('m')
            .and_then(|seq| seq.parse().ok())
            .ok_or(Error::NotFound)?;
        self.ask(|db, _| {
            Ok(db.query_row(&format!("{MESSAGE} WHERE seq = ?1"), [seq], Message::read)?)
        })
    }

    pub(crate) fn step(&self, id: &str) -> Result<Step> {
        let seq: i64 = id
            .strip_prefix('s')
            .and_then(|seq| seq.parse().ok())
            .ok_or(Error::NotFound)?;
        self.ask(|db, _| {
            let mut found = db.query_row(&format!("{STEP} WHERE seq = ?1"), [seq], Step::read)?;
            bounds::keep(&mut found.report);
            Ok(found)
        })
    }

    pub(crate) fn run(&self, id: &str, which: Which) -> Result<RunView> {
        if matches!(which, Which::MessagesBefore(_)) {
            return Err(Error::Invalid("That is not a step.".to_owned()));
        }
        self.ask(|db, _| {
            let run = run_row(db, id)?;
            let answer: Vec<String> = db
                .prepare("SELECT text FROM message WHERE run = ?1 AND sender = 'ai' ORDER BY seq")?
                .query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut answer = answer.join("\n\n");
            bounds::ends(&mut answer, bounds::MESSAGE);
            let steps: Page<Step> = page(db, "run", id, which)?;
            let after = matches!(which, Which::After(_));
            let rev = match (which, steps.upto) {
                (Which::StepsBefore(_), _) => 0,
                (_, Some(upto)) => upto,
                _ => rev_of(db)?,
            };
            Ok(RunView {
                run,
                answer,
                rev,
                older: steps.left && !after,
                more: steps.left && after,
                steps: steps.items,
            })
        })
    }

    /// The runs at work, then those that ended last, newest end first.
    /// The open questions of the chats at work, the longest asked first.
    pub(crate) fn asking(&self) -> Result<Vec<Waits>> {
        self.ask(|db, now| {
            let mut found = Vec::new();
            let mut rows = db.prepare(
                "SELECT r.id, r.chat, c.title, r.asks FROM run r JOIN chat c ON c.id = r.chat
                 WHERE r.asks IS NOT NULL AND r.outcome = 'working'",
            )?;
            let mut rows = rows.query([])?;
            while let Some(row) = rows.next()? {
                let (run, chat, title, json): (String, String, String, String) =
                    (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
                if !now.working.contains(&chat) {
                    continue;
                }
                let asks: Vec<Ask> = serde_json::from_str(&json).unwrap_or_default();
                found.extend(asks.into_iter().map(|ask| Waits {
                    id: format!("{run}:{}", ask.id),
                    chat: chat.clone(),
                    title: title.clone(),
                    at: ask.at,
                }));
            }
            found.sort_by_key(|waits| waits.at);
            Ok(found)
        })
    }

    pub(crate) fn ended(&self) -> Result<Vec<RunRow>> {
        self.ask(|db, _| {
            let ids: Vec<String> = db
                .prepare_cached(
                    "SELECT id FROM (SELECT id FROM run WHERE outcome = 'working')
                     UNION ALL SELECT id FROM (SELECT id FROM run
                         WHERE outcome != 'working' AND ended IS NOT NULL
                         ORDER BY ended DESC, rowid DESC LIMIT ?1)",
                )?
                .query_map([i64::try_from(PAGE).unwrap_or(i64::MAX)], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(ids
                .iter()
                .map(|id| listed(db, id))
                .collect::<rusqlite::Result<_>>()?)
        })
    }

    /// `before` is the `began` of the last run held. Runs that began together share a page.
    pub(crate) fn activity(&self, query: &ActivityQuery) -> Result<ActivityPage> {
        let words = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|words| !words.is_empty());
        let filter = query.filter.unwrap_or(ActivityFilter::All);
        let chosen = FILTERS.iter().position(|f| *f == filter).unwrap_or(0);
        self.ask(|db, _| {
            let mut counts = [0_u32; 5];
            let mut shown: Vec<(String, i64)> = Vec::new();
            let mut more = false;
            for (id, began, flags) in found(db, words)? {
                for (count, holds) in counts.iter_mut().zip(flags) {
                    *count += u32::from(holds);
                }
                if !flags[chosen] || query.before.is_some_and(|before| began >= before) {
                    continue;
                }
                if shown.len() >= PAGE && shown.last().is_some_and(|last| last.1 != began) {
                    more = true;
                } else if !more {
                    shown.push((id, began));
                }
            }
            Ok(ActivityPage {
                runs: shown
                    .iter()
                    .map(|(id, _)| listed(db, id))
                    .collect::<rusqlite::Result<_>>()?,
                counts: FILTERS.into_iter().zip(counts).collect(),
                more,
            })
        })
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
        self.ask(|db, _| self.sum(db, days, harness, chosen))
    }

    fn sum(
        &self,
        db: &Connection,
        days: u32,
        harness: Option<Harness>,
        chosen: Option<&str>,
    ) -> Result<Analysis> {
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
            by_day: (0..days).map(|_| Day::default()).collect(),
            chosen,
            ..Sums::default()
        };
        for (id, began) in ids {
            let day = local_day(db, clock, began)?;
            if day >= first - span && day <= today {
                sums.add(listed(db, &id)?, day - first);
            }
        }
        sums.finish(db, first)
    }

    pub(crate) fn folders(&self) -> Result<Vec<String>> {
        self.ask(|db, now| {
            let default = now.default_folder.to_string_lossy().into_owned();
            let used: Vec<String> = db
                .prepare("SELECT folder FROM chat GROUP BY folder ORDER BY max(at) DESC LIMIT ?1")?
                .query_map([FOLDERS], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut seen = BTreeSet::new();
            Ok(std::iter::once(default)
                .chain(used)
                .filter(|folder| seen.insert(folder.clone()))
                .collect())
        })
    }

    pub(crate) fn export(&self) -> Result<Export> {
        self.ask(|db, now| {
            let ids: Vec<String> = db
                .prepare("SELECT id FROM chat ORDER BY rowid")?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let chats = ids
                .iter()
                .map(|id| view(db, now, id, Which::All))
                .collect::<Result<_>>()?;
            Ok(Export {
                version: 1,
                exported_at: self.clock.now(),
                chats,
            })
        })
    }
}
