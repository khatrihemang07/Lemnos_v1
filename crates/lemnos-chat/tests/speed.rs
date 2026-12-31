//! Activity and Analysis over a long history: 2,000 runs of 50 steps. Run in release:
//! `cargo test --release -p lemnos-chat --test speed -- --ignored --nocapture`.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{World, step, usage};
use lemnos_chat::{ActivityFilter, ActivityQuery, FileChange, RunEvent, StepKind, StepState};

const CHATS: usize = 200;
const RUNS: usize = 10;
const STEPS: usize = 50;
/// What each query may take.
const LIMIT: Duration = Duration::from_millis(200);
/// What a live step may take while queries run.
const LIVE: Duration = Duration::from_millis(30);

/// About 1.5 KB of words that differ from step to step.
fn words(seed: usize) -> String {
    const WORDS: [&str; 16] = [
        "ledger", "invoice", "total", "rounded", "passed", "src", "cache", "module", "warning",
        "compiled", "sample", "harbour", "pencil", "orchard", "lantern", "meadow",
    ];
    let mut state = seed as u64 + 1;
    let mut text = String::with_capacity(1600);
    while text.len() < 1500 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        text.push_str(WORDS[(state >> 60) as usize]);
        text.push(if state & 0x100 == 0 { ' ' } else { '\n' });
    }
    text
}

fn fill(world: &World) {
    let mut chats = Vec::new();
    for run in 0..CHATS * RUNS {
        world.advance(60_000);
        let at = run % CHATS;
        if run < CHATS {
            chats.push(world.start(&format!("Invented job {run}")));
        } else {
            world.say(&chats[at], "and again");
        }
        let live = world.runner.last();
        for n in 0..STEPS {
            let kind = [
                StepKind::Run,
                StepKind::Read,
                StepKind::Change,
                StepKind::Think,
            ][n % 4];
            let mut report = step(&n.to_string(), kind, StepState::Done, "Did a thing");
            let noun = words(run + n);
            let noun = noun.split_whitespace().next().unwrap_or_default();
            report.command = (kind == StepKind::Run).then(|| format!("make {noun} part-{n}"));
            report.output = Some(words(run * STEPS + n));
            if kind == StepKind::Change {
                report.files = Some(vec![FileChange {
                    path: format!("src/file-{}.rs", run % 97),
                    ..FileChange::default()
                }]);
            }
            if run == 7 && n == 3 {
                report.command = Some("a needle in the hay".into());
            }
            live.emit(RunEvent::Step { step: report });
        }
        live.emit(usage(Some(0.01), false));
        live.done();
    }
}

/// Where the bytes of the database are.
fn sizes(world: &World) {
    let db = rusqlite::Connection::open(world.dir.path().join("data/chat.db")).unwrap();
    for (what, sql) in [
        ("index", "SELECT sum(length(block)) FROM search_data"),
        ("step reports", "SELECT sum(length(report)) FROM step"),
        (
            "pages in use",
            "SELECT (page_count - freelist_count) * page_size
             FROM pragma_page_count, pragma_freelist_count, pragma_page_size",
        ),
    ] {
        let bytes: i64 = db.query_row(sql, [], |row| row.get(0)).unwrap();
        println!("{what:>16} {} MB", bytes >> 20);
    }
}

fn timed<T>(what: &str, slow: &mut Vec<String>, mut ask: impl FnMut() -> T) -> T {
    let mut best = Duration::MAX;
    let mut answer = None;
    for _ in 0..3 {
        let began = Instant::now();
        answer = Some(ask());
        best = best.min(began.elapsed());
    }
    println!("{what:>16} {best:?}");
    if best > LIMIT {
        slow.push(format!("{what} {best:?}"));
    }
    answer.unwrap()
}

#[test]
#[ignore = "takes a while; run in release"]
fn a_long_history_is_answered_quickly_and_delays_no_step() {
    let world = World::new();
    let began = Instant::now();
    fill(&world);
    println!(
        "filled in {:?}, {} MB",
        began.elapsed(),
        std::fs::metadata(world.dir.path().join("data/chat.db"))
            .unwrap()
            .len()
            >> 20
    );
    sizes(&world);
    let library = world.library.as_ref().unwrap();
    let mut slow = Vec::new();
    let ask = |filter, search: Option<&str>| {
        library
            .activity(&ActivityQuery {
                filter: Some(filter),
                search: search.map(Into::into),
                before: None,
            })
            .unwrap()
    };
    timed("list", &mut slow, || library.list(false).unwrap());
    timed("activity", &mut slow, || ask(ActivityFilter::All, None));
    timed("files", &mut slow, || ask(ActivityFilter::Files, None));
    timed("trouble", &mut slow, || ask(ActivityFilter::Trouble, None));
    let found = timed("search rare", &mut slow, || {
        ask(ActivityFilter::All, Some("needle in"))
    });
    assert_eq!(found.runs.len(), 1);
    timed("search common", &mut slow, || {
        ask(ActivityFilter::Commands, Some("orchard"))
    });
    timed("search nothing", &mut slow, || {
        ask(ActivityFilter::All, Some("zzzzz"))
    });
    timed("search short", &mut slow, || {
        ask(ActivityFilter::All, Some("zz"))
    });
    timed("analysis 7", &mut slow, || {
        library.analysis(7, None, None).unwrap()
    });
    timed("analysis 30", &mut slow, || {
        library.analysis(30, None, None).unwrap()
    });
    timed("chat", &mut slow, || library.chat("c1", None).unwrap());

    // Steps go on arriving while the slowest queries run.
    world.say("c1", "one more");
    let live = world.runner.last();
    let stop = AtomicBool::new(false);
    let worst = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::SeqCst) {
                ask(ActivityFilter::All, Some("zzzzz"));
                ask(ActivityFilter::All, Some("zz"));
                library.analysis(30, None, None).unwrap();
            }
        });
        let mut worst = Duration::ZERO;
        for n in 0..300 {
            let report = step(&n.to_string(), StepKind::Run, StepState::Done, "live");
            let began = Instant::now();
            live.emit(RunEvent::Step { step: report });
            worst = worst.max(began.elapsed());
            std::thread::sleep(Duration::from_millis(2));
        }
        stop.store(true, Ordering::SeqCst);
        worst
    });
    println!("{:>16} {worst:?}", "live step, worst");
    assert!(slow.is_empty(), "too slow: {slow:?}");
    assert!(worst < LIVE, "a step waited {worst:?}");
}
