//! What is told, and what is not. All data is invented.
#![allow(clippy::unwrap_used)]

use lemnos_notices::{Moment, Notice, Posting, Rules, Settings, Words};
use serde_json::{Value, json};

const NOON: u16 = 12 * 60;

/// Ends in these tests are small numbers, taken to have been at noon.
fn at(minute: u16) -> Moment<'static> {
    Moment {
        minute,
        minute_of: |_| NOON,
        not_before: 0,
        open: None,
    }
}

fn look(rules: &mut Rules, runs: &[Value], settings: &Settings, now: &Moment) -> Vec<Notice> {
    rules.observe(&page(runs), settings, now)
}

fn run(id: &str, chat: &str, outcome: &str, ended: Option<i64>) -> Value {
    json!({ "id": id, "chat": chat, "title": format!("About {chat}"), "ask": "secret words",
        "reason": "secret output", "outcome": outcome, "ended": ended, "began": 1 })
}

fn page(runs: &[Value]) -> Value {
    json!({ "runs": runs, "more": false, "counts": {} })
}

/// Rules that have had their first look, at these runs.
fn watching(runs: &[Value]) -> Rules {
    let mut rules = Rules::default();
    assert!(look(&mut rules, runs, &Settings::default(), &at(NOON)).is_empty());
    rules
}

fn words(rules: &mut Rules, runs: &[Value], settings: &Settings) -> Vec<Words> {
    let told = look(rules, runs, settings, &at(NOON));
    told.into_iter().map(|notice| notice.words).collect()
}

#[test]
fn each_way_a_run_ends_has_its_words() {
    let mut rules = watching(&[]);
    let runs = [
        run("1", "a", "done", Some(10)),
        run("2", "b", "limited", Some(11)),
        run("3", "c", "interrupted", Some(12)),
        run("4", "d", "failed", Some(13)),
        run("5", "e", "stopped", Some(14)),
        run("6", "f", "working", None),
    ];
    assert_eq!(
        words(&mut rules, &runs, &Settings::default()),
        [
            Words::Done,
            Words::Limited,
            Words::Interrupted,
            Words::Failed
        ]
    );
}

#[test]
fn a_notice_holds_the_title_and_the_state_and_nothing_of_the_work() {
    let mut rules = watching(&[]);
    let runs = [run("1", "a", "failed", Some(5))];
    let told = look(&mut rules, &runs, &Settings::default(), &at(NOON));
    assert_eq!(
        (told[0].chat.as_str(), told[0].title.as_str()),
        ("a", "About a")
    );
    assert_eq!(told[0].words.text(), "Failed");
    assert!(!format!("{told:?}").contains("secret"));
}

#[test]
fn a_run_is_told_once() {
    let mut rules = watching(&[]);
    let runs = [run("1", "a", "done", Some(10))];
    assert_eq!(
        words(&mut rules, &runs, &Settings::default()),
        [Words::Done]
    );
    assert!(words(&mut rules, &runs, &Settings::default()).is_empty());
}

#[test]
fn what_had_ended_before_the_first_look_is_never_told() {
    let old = [
        run("1", "a", "done", Some(10)),
        run("2", "b", "failed", Some(20)),
    ];
    let mut rules = watching(&old[1..]);
    // An older run that only now comes into the page, say after a deletion.
    assert!(words(&mut rules, &old, &Settings::default()).is_empty());
}

#[test]
fn a_run_seen_working_is_told_however_old_its_end_looks() {
    // A run interrupted by the Mac quitting is given the time of its last activity.
    let mut rules = watching(&[
        run("1", "a", "working", None),
        run("2", "b", "done", Some(50)),
    ]);
    let runs = [run("1", "a", "interrupted", Some(30))];
    assert_eq!(
        words(&mut rules, &runs, &Settings::default()),
        [Words::Interrupted]
    );
}

#[test]
fn each_kind_has_its_switch_and_a_dropped_notice_stays_dropped() {
    for (off, outcome) in [
        ("notifyDone", "done"),
        ("notifyNeeds", "limited"),
        ("notifyNeeds", "interrupted"),
        ("notifyFailed", "failed"),
    ] {
        let mut rules = watching(&[]);
        let runs = [run("1", "a", outcome, Some(10))];
        assert!(
            words(&mut rules, &runs, &Settings::read(&json!({ off: false }))).is_empty(),
            "{off}"
        );
        assert!(
            words(&mut rules, &runs, &Settings::default()).is_empty(),
            "{off} later"
        );
    }
}

#[test]
fn the_chat_on_screen_is_not_told_of() {
    let mut rules = watching(&[]);
    let runs = [
        run("1", "a", "done", Some(10)),
        run("2", "b", "done", Some(11)),
    ];
    let looking = Moment {
        open: Some("a"),
        ..at(NOON)
    };
    let told = look(&mut rules, &runs, &Settings::default(), &looking);
    assert_eq!(
        told.iter().map(|n| n.chat.as_str()).collect::<Vec<_>>(),
        ["b"]
    );
    assert!(words(&mut rules, &runs, &Settings::default()).is_empty());
}

#[test]
fn quiet_hours_drop_rather_than_delay_also_over_midnight() {
    let night =
        Settings::read(&json!({ "quietHours": true, "quietFrom": "22:30", "quietTo": "07:00" }));
    for (minute, quiet) in [
        (22 * 60 + 29, false),
        (22 * 60 + 30, true),
        (0, true),
        (419, true),
        (420, false),
    ] {
        assert_eq!(night.quiet_at(minute), quiet, "{minute}");
    }
    let day =
        Settings::read(&json!({ "quietHours": true, "quietFrom": "09:00", "quietTo": "17:00" }));
    assert!(day.quiet_at(NOON) && !day.quiet_at(8 * 60) && !day.quiet_at(17 * 60));
    let mut rules = watching(&[]);
    let runs = [run("1", "a", "done", Some(10))];
    assert!(words(&mut rules, &runs, &day).is_empty());
    assert!(words(&mut rules, &runs, &Settings::default()).is_empty());
}

#[test]
fn quiet_hours_that_are_off_or_make_no_sense_quieten_nothing() {
    for said in [
        json!({ "quietHours": false, "quietFrom": "00:00", "quietTo": "23:59" }),
        json!({ "quietHours": true, "quietFrom": "08:00", "quietTo": "08:00" }),
    ] {
        assert!(!Settings::read(&said).quiet_at(NOON));
    }
    // An unreadable time falls back to the usual one.
    let odd = Settings::read(&json!({ "quietHours": true, "quietFrom": "25:00", "quietTo": "x" }));
    assert!(odd.quiet_at(23 * 60) && odd.quiet_at(6 * 60) && !odd.quiet_at(NOON));
}

#[test]
fn settings_not_yet_there_are_the_usual_ones() {
    let usual = Settings::read(&json!({ "theme": "dark" }));
    assert!(usual.done && usual.needs && usual.failed && !usual.quiet && !usual.sound);
    assert!(usual.any());
    let off = json!({ "notifyDone": false, "notifyNeeds": false, "notifyFailed": false });
    assert!(!Settings::read(&off).any());
}

/// Rules as a phone has them after the system ended it and started it again.
fn again(rules: &Rules) -> Rules {
    serde_json::from_value(serde_json::to_value(rules.kept()).unwrap()).unwrap()
}

#[test]
fn rules_kept_over_a_restart_tell_what_ended_since_and_nothing_older() {
    let before = [
        run("1", "a", "done", Some(10)),
        run("2", "b", "working", None),
    ];
    let mut rules = again(&watching(&before));
    let after = [
        run("3", "c", "failed", Some(30)),
        run("2", "b", "done", Some(20)),
        run("1", "a", "done", Some(10)),
        run("0", "z", "done", Some(5)),
    ];
    assert_eq!(
        words(&mut rules, &after, &Settings::default()),
        [Words::Failed, Words::Done]
    );
    assert!(words(&mut again(&rules), &after, &Settings::default()).is_empty());
}

#[test]
fn what_is_too_old_or_ended_in_quiet_hours_is_dropped() {
    let night = Settings::read(&json!({ "quietHours": true }));
    let runs = [run("1", "a", "done", Some(10))];
    let late = Moment {
        not_before: 11,
        ..at(NOON)
    };
    assert!(look(&mut watching(&[]), &runs, &Settings::default(), &late).is_empty());
    let held = Moment {
        minute_of: |_| 23 * 60,
        ..at(NOON)
    };
    assert!(look(&mut watching(&[]), &runs, &night, &held).is_empty());
}

#[test]
fn each_chat_has_a_notice_of_its_own() {
    let mut rules = watching(&[]);
    let runs: Vec<Value> = (0..7)
        .map(|n| run(&n.to_string(), &format!("c{n}"), "done", Some(20 - n)))
        .collect();
    let told = look(&mut rules, &runs, &Settings::default(), &at(NOON));
    assert_eq!(told.len(), 7);
    assert_eq!(told[0].ended, 20);
    let one = Posting::from(told[0].clone());
    assert_eq!((one.chat.as_str(), one.text.as_str()), ("c0", "Done"));
}

#[test]
fn what_a_locked_screen_may_show_says_only_the_state() {
    let mut rules = watching(&[]);
    let runs = [
        run("1", "a", "done", Some(10)),
        run("2", "b", "limited", Some(11)),
        run("3", "c", "interrupted", Some(12)),
        run("4", "d", "failed", Some(13)),
    ];
    let told = look(&mut rules, &runs, &Settings::default(), &at(NOON));
    let shown: Vec<_> = told
        .into_iter()
        .map(|notice| Posting::from(notice).public)
        .collect();
    assert_eq!(
        shown,
        [
            "A chat is done",
            "A chat needs you",
            "A chat needs you",
            "A chat failed"
        ]
    );
}

#[test]
fn a_question_is_told_once_and_again_not_after_a_restart() {
    let mut rules = watching(&[]);
    let asking = json!({ "runs": [], "asking": [
        { "id": "r1:q1", "chat": "a", "title": "About a", "at": 5 },
    ] });
    let told = rules.observe(&asking, &Settings::default(), &at(NOON));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].words.text(), "It has a question");
    assert!(
        rules
            .observe(&asking, &Settings::default(), &at(NOON))
            .is_empty()
    );
    let kept = serde_json::to_string(&rules.kept()).unwrap();
    let mut later: Rules = serde_json::from_str(&kept).unwrap();
    assert!(
        later
            .observe(&asking, &Settings::default(), &at(NOON))
            .is_empty()
    );
}
