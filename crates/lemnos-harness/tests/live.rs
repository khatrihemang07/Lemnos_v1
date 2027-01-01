//! Tools kept open between turns: fake tools that speak each protocol, with invented words.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use lemnos_harness::{
    Ending, Harness, Harnesses, OwnTurn, RunEvent, RunHandle, RunRequest, Runner, StepState,
};
use support::{World, answers, drain, ended, read, session, start, steps, usage};

/// A `claude` that takes lines as they come. Words in a message choose what it does.
const CLAUDE: &str = r#"
case "$*" in *--input-format*) ;; *)
  cat >/dev/null
  echo '{"type":"result","subtype":"success","session_id":"one-shot","usage":{"input_tokens":1,"output_tokens":1}}'
  exit 0;;
esac
here=$(dirname "$0")
[ -e "$here/refuse" ] && exit 1
echo $$ >> "$here/pids"
# A server of its own, in a group of its own, is not work.
set -m; sleep 30 >/dev/null 2>&1 & mine=$!; echo $mine >> "$here/own"; set +m
started() { echo '{"type":"command_lifecycle","command_uuid":"'$1'","state":"started"}'
  echo '{"type":"system","subtype":"init","session_id":"s-1","model":"invented"}'; }
id_of() { printf '%s' "$1" | sed -n 's/.*"uuid":"\([^"]*\)".*/\1/p'; }
say() { echo '{"type":"assistant","session_id":"s-1","message":{"id":"m","content":[{"type":"text","text":"'"$1"'"}]}}'; }
result() { echo '{"type":"result","subtype":"'$1'","session_id":"s-1","usage":{"input_tokens":2,"output_tokens":3},"total_cost_usd":0.01,"modelUsage":{}}'; }
while read -r line; do
  case $line in
  *'"subtype":"initialize"'*) echo '{"type":"control_response","response":{"subtype":"success","request_id":"init","response":{}}}';;
  *'"subtype":"interrupt"'*) [ -n "$deaf" ] || result error_during_execution;;
  *'"type":"user"'*)
    case $line in
    *silent*) continue;;
    *after*) say "of its own"; echo '{"type":"result","subtype":"success","session_id":"s-1","origin":{"kind":"task-notification"},"usage":{"input_tokens":9,"output_tokens":9}}';;
    esac
    started "$(id_of "$line")"
    case $line in
    *hold*) read -r more; echo "$more" > "$here/queued"
      while read -r next; do case $next in
        *cancel_async_message*) rid=$(printf '%s' "$next" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
          gone=false; case $line in *withdraws*) gone=true;; esac
          echo '{"type":"control_response","response":{"subtype":"success","request_id":"'$rid'","response":{"cancelled":'$gone'}}}';;
        *interrupt*) break;;
      esac; done
      result error_during_execution; sleep 1; case $line in *withdraws*) ;; *) echo ran > "$here/ran";; esac;;
    *slow*) set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$here/server"; set +m; read -r more; say first; result success
      case $line in
      *never*) read -r next; rid=$(printf '%s' "$next" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
        echo '{"type":"control_response","response":{"subtype":"success","request_id":"'$rid'","response":{"cancelled":true}}}';;
      *) sleep 4; started "$(id_of "$more")"; say second; result success;;
      esac;;
    *silent*) ;;
    *dropped*) read -r more; say first; result success; sleep 0.3
      echo '{"type":"command_lifecycle","command_uuid":"'$(id_of "$more")'","state":"cancelled"}';;
    *mid-work*) read -r more; started "$(id_of "$more")"; say both; result success;;
    *late*) read -r more; say first; result success; sleep 0.2
      started "$(id_of "$more")"; say second; result success;;
    *question*)
      echo '{"type":"assistant","session_id":"s-1","message":{"id":"q","content":[{"type":"tool_use","id":"t1","name":"AskUserQuestion","input":{}}]}}'
      echo '{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Tea or coffee?","options":[{"label":"Tea"},{"label":"Coffee"}],"multiSelect":false}]}}}'
      read -r reply; printf '%s' "$reply" > "$here/reply"; say thanks; result success;;
    *forever*) ;;
    *deaf*) deaf=1;;
    *helper*) echo '{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"t"}]}'; say later; result success;;
    *grumble*) echo 'Error: not logged in' >&2; say ok; result success;;
    *crash*) kill $mine; exit 7;;
    *wake*) say hello; result success; sleep 0.3
      echo '{"type":"system","subtype":"task_started","task_id":"t1","task_type":"local_bash","description":"Sleep, then say ready"}'
      echo '{"type":"system","subtype":"task_notification","task_id":"t1","status":"completed"}'
      echo '{"type":"system","subtype":"init","session_id":"s-1","model":"invented"}'
      say "it is ready"
      case $line in
      *wakeheld*) read -r more; started "$(id_of "$more")"; say both; result success;;
      *wakeasks*) echo '{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Tea or coffee?","options":[{"label":"Tea"},{"label":"Coffee"}],"multiSelect":false}]}}}'
        read -r reply; result success;;
      *wakelong*) ;;
      *) echo '{"type":"result","subtype":"success","session_id":"s-1","origin":{"kind":"task-notification"},"usage":{"input_tokens":1,"output_tokens":1}}';;
      esac;;
    *leave*) say bye; result success; kill $mine; exit 0;;
    *serve*) echo '{"type":"assistant","session_id":"s-1","message":{"id":"r","content":[{"type":"tool_use","id":"t2","name":"Bash","input":{"command":"serve"}}]}}'
      sleep 0.5; set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$here/server"; set +m; say serving; result success;;
    *grips*) set -m; sleep 30 & echo $! > "$here/server"; set +m; say ok; result success;;
    *lingers*) say ok; result success; sleep 0.2
      set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$here/server"; set +m;;
    *stirs*) say ok; result success; sleep 3
      echo '{"type":"system","subtype":"status"}'
      set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$here/server"; set +m;;
    *) say hello; result success;;
    esac;;
  esac
done
"#;

fn world() -> World {
    let world = World::new();
    world.tool("claude", CLAUDE);
    world
}

fn ask(world: &World, chat: &str, prompt: &str) -> RunRequest {
    RunRequest {
        chat: chat.into(),
        prompt: prompt.into(),
        ..world.request(Harness::Claude)
    }
}

fn run(runner: &Harnesses, request: RunRequest) -> Vec<RunEvent> {
    let (_handle, events) = start(runner, request);
    drain(&events)
}

fn resume(world: &World, chat: &str, prompt: &str) -> RunRequest {
    RunRequest {
        session: Some("s-1".into()),
        ..ask(world, chat, prompt)
    }
}

fn pids(world: &World) -> usize {
    read(&world.path("bin/pids")).lines().count()
}

fn until(what: &str, holds: impl Fn() -> bool) {
    let from = Instant::now();
    while !holds() {
        assert!(from.elapsed() < Duration::from_secs(20), "never: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn wait_for(events: &Receiver<RunEvent>, wanted: impl Fn(&RunEvent) -> bool) -> RunEvent {
    loop {
        let event = events.recv_timeout(Duration::from_secs(20)).unwrap();
        if wanted(&event) {
            return event;
        }
    }
}

/// Says a message once the tool can take it.
fn say(handle: &dyn RunHandle, text: &str) {
    until("it takes messages", || handle.say(text, "m1"));
}

#[test]
fn a_chats_tool_serves_its_next_turn_and_is_begun_anew_for_another_folder_or_model() {
    let world = world();
    let runner = world.harnesses();
    let first = run(&runner, ask(&world, "a", "Hi"));
    assert_eq!(ended(&first).0, Ending::Done);
    assert_eq!(session(&first), Some("s-1"));
    assert_eq!(answers(&first), ["hello"]);
    assert!(usage(&first).is_some());
    let second = run(&runner, resume(&world, "a", "Hi again"));
    assert_eq!(ended(&second).0, Ending::Done);
    assert_eq!(pids(&world), 1);
    assert_eq!(runner.open(), ["a"]);
    assert!(!runner.open_processes().is_empty());
    let other = RunRequest {
        model: Some("another".into()),
        ..resume(&world, "a", "Hi")
    };
    assert_eq!(ended(&run(&runner, other)).0, Ending::Done);
    assert_eq!(pids(&world), 2);
    runner.close_all();
    assert!(runner.open().is_empty());
    for pid in read(&world.path("bin/pids")).lines() {
        assert!(!alive(pid), "{pid} survived");
    }
}

#[test]
fn a_message_in_mid_work_is_taken_in_and_a_late_one_keeps_the_run_for_its_turn() {
    for (prompt, said) in [
        ("mid-work", vec!["both"]),
        ("late", vec!["first", "second"]),
    ] {
        let world = world();
        let runner = world.harnesses();
        let (handle, events) = start(&runner, ask(&world, "a", prompt));
        say(&*handle, "And this.");
        let all = drain(&events);
        assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
        assert_eq!(answers(&all), said);
        assert!(all.contains(&RunEvent::Took { id: "m1".into() }), "{all:?}");
        assert!(!handle.say("Too late.", "m2"));
        runner.close_all();
    }
}

#[test]
fn a_message_the_tool_drops_by_itself_after_the_turn_does_not_keep_the_run() {
    let world = world();
    let (handle, events) = start(&world.harnesses(), ask(&world, "a", "dropped"));
    wait_for(&events, |e| matches!(e, RunEvent::Session { .. }));
    let began = Instant::now();
    say(&*handle, "more");
    let last = wait_for(&events, |e| matches!(e, RunEvent::Ended { .. }));
    assert!(matches!(
        last,
        RunEvent::Ended {
            outcome: Ending::Done,
            ..
        }
    ));
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_stop_drops_a_message_the_tool_had_not_taken_in() {
    let world = world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, ask(&world, "a", "hold"));
    say(&*handle, "And this.");
    until("queued", || world.path("bin/queued").exists());
    handle.stop();
    let all = drain(&events);
    assert_eq!(ended(&all).0, Ending::Stopped);
    assert!(
        !all.iter().any(|e| matches!(e, RunEvent::Took { .. })),
        "{all:?}"
    );
    thread::sleep(Duration::from_millis(1500));
    assert!(!world.path("bin/ran").exists(), "the tool went on");
    assert_eq!(
        ended(&run(&runner, resume(&world, "a", "Hi"))).0,
        Ending::Done
    );
    assert_eq!(pids(&world), 2);
    runner.close_all();
}

#[test]
fn a_question_is_asked_and_answered_and_is_no_step() {
    let world = world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, ask(&world, "a", "question"));
    let asked = wait_for(&events, |e| matches!(e, RunEvent::Asked { .. }));
    let RunEvent::Asked { id, questions } = asked else {
        unreachable!()
    };
    assert_eq!(questions[0].question, "Tea or coffee?");
    assert!(handle.answer(&id, vec![vec!["Coffee".into()]]));
    assert!(!handle.answer(&id, vec![vec!["Tea".into()]]));
    let all = drain(&events);
    assert_eq!(ended(&all).0, Ending::Done);
    assert!(all.contains(&RunEvent::AskEnded { id: id.clone() }));
    assert!(steps(&all).is_empty(), "{all:?}");
    assert!(read(&world.path("bin/reply")).contains(r#""Tea or coffee?":"Coffee""#));
    // The tool's own request id comes again from a new process; ours does not.
    runner.close("a");
    let (handle, events) = start(&runner, resume(&world, "a", "question"));
    let again = wait_for(&events, |e| matches!(e, RunEvent::Asked { .. }));
    assert!(
        matches!(&again, RunEvent::Asked { id: other, .. } if *other != id),
        "{again:?}"
    );
    // A close that comes late leaves a turn nobody stopped.
    runner.close("a");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(runner.open(), ["a"]);
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    runner.close_all();
}

#[test]
fn stop_interrupts_and_the_tool_stays_but_a_deaf_one_is_ended() {
    let world = world();
    let runner = world.harnesses();
    for (prompt, left) in [("forever", 1), ("deaf", 0)] {
        let (handle, events) = start(&runner, ask(&world, "a", prompt));
        until("started", || pids(&world) == 1);
        thread::sleep(Duration::from_millis(300));
        handle.stop();
        assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
        handle.wait();
        until("settled", || runner.open().len() == left);
    }
    until("gone", || {
        !alive(read(&world.path("bin/pids")).lines().next().unwrap())
    });
}

#[test]
fn a_tool_that_dies_fails_its_turn_and_the_next_one_begins_another() {
    let world = world();
    let runner = world.harnesses();
    assert_eq!(
        ended(&run(&runner, ask(&world, "a", "leave"))).0,
        Ending::Done
    );
    until("closed", || runner.open().is_empty());
    let (outcome, reason) = ended(&run(&runner, resume(&world, "a", "crash")));
    assert_eq!(outcome, Ending::Failed, "{reason:?}");
    until("closed", || runner.open().is_empty());
    assert_eq!(
        ended(&run(&runner, resume(&world, "a", "Hi"))).0,
        Ending::Done
    );
    assert_eq!(pids(&world), 3);
    runner.close_all();
}

#[test]
fn a_live_tool_that_cannot_begin_leaves_the_turn_to_one_run() {
    let world = world();
    std::fs::write(world.path("bin/refuse"), "").unwrap();
    let runner = world.harnesses();
    let all = run(&runner, ask(&world, "a", "Hi"));
    assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
    assert_eq!(session(&all), Some("one-shot"));
    assert!(runner.open().is_empty());
}

#[test]
fn no_more_than_three_are_open_and_an_idle_one_closes() {
    let world = world();
    let runner = world.harnesses();
    for chat in ["a", "b", "c", "d"] {
        assert_eq!(
            ended(&run(&runner, ask(&world, chat, "Hi"))).0,
            Ending::Done
        );
    }
    until("three", || runner.open().len() == 3);
    assert!(!runner.open().contains(&"a".into()));
    runner.close_all();

    let runner = world.harnesses().idle(Duration::from_millis(300));
    run(&runner, ask(&world, "a", "Hi"));
    until("idle", || runner.open().is_empty());
    for pid in read(&world.path("bin/own")).lines() {
        until("its servers go with it", || !alive(pid));
    }
}

#[test]
fn what_a_turn_left_running_keeps_the_tool_and_goes_with_a_stop() {
    let world = world();
    let runner = world.harnesses().idle(Duration::from_millis(300));
    // A first turn with no command, so that the fake tool's own server is known as its own.
    run(&runner, ask(&world, "a", "Hi"));
    let (handle, events) = start(&runner, resume(&world, "a", "serve"));
    assert_eq!(ended(&drain(&events)).0, Ending::Done);
    assert!(handle.left());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(runner.open(), ["a"], "a child at work is not idle");
    assert_eq!(runner.running(), [("a".to_owned(), 1)]);
    handle.stop();
    handle.wait();
    let server = read(&world.path("bin/server"));
    until("the server is gone", || !alive(&server));
    assert!(runner.open().is_empty() && runner.running().is_empty());
}

#[test]
fn a_task_in_the_background_without_a_process_is_not_idle() {
    let world = world();
    let runner = world.harnesses().idle(Duration::from_millis(300));
    let (handle, events) = start(&runner, ask(&world, "a", "helper"));
    assert_eq!(ended(&drain(&events)).0, Ending::Done);
    assert!(handle.left());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(runner.open(), ["a"]);
    runner.close_all();
}

#[test]
fn a_silent_tool_is_waited_for_and_never_given_the_prompt_again() {
    let world = world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, ask(&world, "a", "silent"));
    thread::sleep(Duration::from_secs(8));
    assert!(
        events
            .try_iter()
            .all(|e| !matches!(e, RunEvent::Ended { .. }))
    );
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert_eq!(pids(&world), 1);
}

#[test]
fn a_message_slow_to_be_taken_up_ends_neither_the_tool_nor_what_it_runs() {
    for (prompt, took) in [("slow", true), ("slow never", false)] {
        let world = world();
        let runner = world.harnesses();
        let (handle, events) = start(&runner, ask(&world, "a", prompt));
        say(&*handle, "And this.");
        let all = drain(&events);
        assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
        assert_eq!(all.contains(&RunEvent::Took { id: "m1".into() }), took);
        assert!(alive(&read(&world.path("bin/server"))), "its server");
        assert_eq!(runner.open(), ["a"]);
        runner.close_all();
    }
}

#[test]
fn a_message_the_tool_withdraws_leaves_it_open_after_a_stop() {
    let world = world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, ask(&world, "a", "hold withdraws"));
    say(&*handle, "And this.");
    until("queued", || world.path("bin/queued").exists());
    handle.stop();
    let all = drain(&events);
    assert_eq!(ended(&all).0, Ending::Stopped);
    assert!(!all.iter().any(|e| matches!(e, RunEvent::Took { .. })));
    assert_eq!(
        ended(&run(&runner, resume(&world, "a", "Hi"))).0,
        Ending::Done
    );
    assert_eq!(pids(&world), 1);
    runner.close_all();
}

#[test]
fn work_of_its_own_before_a_turn_is_not_the_turns() {
    let world = world();
    let runner = world.harnesses();
    run(&runner, ask(&world, "a", "Hi"));
    let all = run(&runner, resume(&world, "a", "after"));
    // It was at work for this message's run, so what it did is shown there: nothing is lost.
    assert_eq!(answers(&all), ["of its own", "hello"], "{all:?}");
    assert_eq!(usage(&all).unwrap().output, 3);
    runner.close_all();
}

/// Every turn the tools begin by themselves, as (why, its handle, its events).
type Woken = Receiver<(String, Box<dyn RunHandle>, Receiver<RunEvent>)>;

fn woken(runner: &Harnesses) -> Woken {
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    runner.watch_turns(Box::new(move |turn: OwnTurn| {
        let (say, events) = channel();
        let say = Mutex::new(say);
        let _ = tell.lock().unwrap().send((turn.why, turn.handle, events));
        Some(Box::new(move |event| {
            let _ = say.lock().unwrap().send(event);
        }))
    }));
    told
}

fn next_turn(told: &Woken) -> (String, Box<dyn RunHandle>, Receiver<RunEvent>) {
    told.recv_timeout(Duration::from_secs(20)).unwrap()
}

#[test]
fn a_turn_the_tool_begins_by_itself_is_offered_with_why_and_reported() {
    let world = world();
    let runner = world.harnesses();
    let told = woken(&runner);
    let first = run(&runner, ask(&world, "a", "wake"));
    assert_eq!(answers(&first), ["hello"]);
    let (why, _handle, events) = next_turn(&told);
    assert_eq!(why, "A background job ended: Sleep, then say ready");
    let own = drain(&events);
    assert_eq!(ended(&own).0, Ending::Done, "{own:?}");
    assert_eq!(answers(&own), ["it is ready"]);
    assert!(usage(&own).is_some());
    assert_eq!(
        ended(&run(&runner, resume(&world, "a", "Hi"))).0,
        Ending::Done
    );
    assert_eq!(pids(&world), 1);
    runner.close_all();
}

#[test]
fn a_turn_of_its_own_takes_messages_asks_and_stops() {
    let world = world();
    let runner = world.harnesses();
    let told = woken(&runner);
    run(&runner, ask(&world, "a", "wakeheld"));
    let (_, handle, events) = next_turn(&told);
    say(&*handle, "And this.");
    let own = drain(&events);
    assert!(own.contains(&RunEvent::Took { id: "m1".into() }), "{own:?}");
    assert_eq!(answers(&own), ["it is ready", "both"]);
    assert_eq!(ended(&own).0, Ending::Done);

    run(&runner, ask(&world, "b", "wakeasks"));
    let (_, handle, events) = next_turn(&told);
    let RunEvent::Asked { id, .. } = wait_for(&events, |e| matches!(e, RunEvent::Asked { .. }))
    else {
        unreachable!()
    };
    assert!(handle.answer(&id, vec![vec!["Tea".into()]]));
    assert_eq!(ended(&drain(&events)).0, Ending::Done);

    run(&runner, ask(&world, "c", "wakelong"));
    let (_, handle, events) = next_turn(&told);
    wait_for(&events, |e| matches!(e, RunEvent::Answer { .. }));
    runner.close("c");
    assert!(runner.open().contains(&"c".to_owned()));
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    runner.close_all();
}

#[test]
fn what_a_tool_wrote_before_a_turn_says_nothing_of_it() {
    let world = world();
    let runner = world.harnesses();
    run(&runner, ask(&world, "a", "grumble"));
    let (_, reason) = ended(&run(&runner, resume(&world, "a", "crash")));
    assert!(
        !reason.clone().unwrap().contains("signed out"),
        "{reason:?}"
    );
}

#[test]
fn what_a_crash_left_of_an_idle_tool_is_ended() {
    let world = world();
    let runner = world.harnesses();
    run(&runner, ask(&world, "a", "Hi"));
    let kept = runner.open_processes();
    for processes in &kept {
        world.harnesses().end_left_over(processes);
    }
    assert!(!alive(read(&world.path("bin/pids")).trim()));
    until("noticed", || runner.open().is_empty());
}

/// Waits until the tools' threads have stopped waking: every open one is at rest.
fn at_rest(runner: &Harnesses) {
    until("at rest", || {
        let before = runner.wake_ups();
        thread::sleep(Duration::from_millis(500));
        runner.wake_ups() == before
    });
}

/// A runner that looks often at what is at work, and far too seldom for a test at what is not.
fn resting(world: &World) -> Harnesses {
    world
        .harnesses()
        .looks(Duration::from_millis(200), Duration::from_mins(1))
}

#[test]
fn a_quiet_tool_is_left_to_sleep() {
    let world = world();
    let runner = resting(&world);
    run(&runner, ask(&world, "a", "Hi"));
    // Past the two looks at every 200 ms.
    thread::sleep(Duration::from_secs(1));
    let before = runner.wake_ups();
    thread::sleep(Duration::from_secs(2));
    let woken = runner.wake_ups() - before;
    assert!(woken <= 2, "woken {woken} times in 2 s");
    assert_eq!(runner.open(), ["a"]);
    runner.close_all();
}

#[test]
fn a_tool_at_rest_takes_its_next_turn_and_closes_at_once() {
    let world = world();
    let runner = resting(&world);
    run(&runner, ask(&world, "a", "Hi"));
    at_rest(&runner);
    let began = Instant::now();
    assert_eq!(
        ended(&run(&runner, resume(&world, "a", "Hi again"))).0,
        Ending::Done
    );
    assert!(began.elapsed() < Duration::from_secs(5), "the turn waited");
    assert_eq!(pids(&world), 1);
    at_rest(&runner);
    let tool = read(&world.path("bin/pids"));
    let began = Instant::now();
    runner.close("a");
    until("the tool is gone", || !alive(&tool));
    assert!(began.elapsed() < Duration::from_secs(5), "the close waited");
}

#[test]
fn a_tool_at_rest_still_closes_at_its_idle_limit_and_a_dead_one_is_noticed() {
    let world = world();
    let runner = resting(&world).idle(Duration::from_secs(3));
    run(&runner, ask(&world, "a", "Hi"));
    let done = Instant::now();
    at_rest(&runner);
    assert_eq!(runner.open(), ["a"], "not before its limit");
    until("closed", || runner.open().is_empty());
    assert!(
        done.elapsed() < Duration::from_secs(10),
        "{:?}",
        done.elapsed()
    );

    let runner = resting(&world);
    run(&runner, ask(&world, "b", "Hi"));
    at_rest(&runner);
    let tool = read(&world.path("bin/pids"));
    let tool = tool.lines().last().unwrap();
    let killed = std::process::Command::new("/bin/kill")
        .args(["-9", tool])
        .status();
    assert!(killed.unwrap().success());
    let began = Instant::now();
    until("noticed", || runner.open().is_empty());
    assert!(began.elapsed() < Duration::from_secs(5), "noticed late");
    let next = run(&runner, resume(&world, "b", "Hi again"));
    assert_eq!(ended(&next).0, Ending::Done, "{next:?}");
    assert_eq!(pids(&world), 3);
    runner.close_all();
}

#[test]
fn a_tool_that_died_unnoticed_does_not_cost_the_next_turn() {
    let world = world();
    let runner = resting(&world);
    // What it leaves holds its output open, so its end is not heard.
    run(&runner, ask(&world, "a", "grips"));
    at_rest(&runner);
    let tool = read(&world.path("bin/pids"));
    let killed = std::process::Command::new("/bin/kill")
        .args(["-9", tool.trim()])
        .status();
    assert!(killed.unwrap().success());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(runner.open(), ["a"], "its end was heard after all");
    let began = Instant::now();
    let next = run(&runner, resume(&world, "a", "Hi again"));
    assert_eq!(ended(&next).0, Ending::Done, "{next:?}");
    assert!(began.elapsed() < Duration::from_secs(10), "the turn waited");
    runner.close_all();
}

#[test]
fn what_a_turn_left_running_is_counted_and_its_end_noticed() {
    let world = world();
    let runner = resting(&world);
    // A first turn with no command, so that the fake tool's own server is known as its own.
    run(&runner, ask(&world, "a", "Hi"));
    let (_handle, events) = start(&runner, resume(&world, "a", "serve"));
    assert_eq!(ended(&drain(&events)).0, Ending::Done);
    let counted = || runner.running() == [("a".to_owned(), 1)];
    until("the server counted", counted);
    // Still looked at often, though the tool says nothing.
    thread::sleep(Duration::from_secs(1));
    let server = read(&world.path("bin/server"));
    let began = Instant::now();
    assert!(
        std::process::Command::new("/bin/kill")
            .arg(server.trim())
            .status()
            .unwrap()
            .success()
    );
    until("its end noticed", || runner.running().is_empty());
    assert!(began.elapsed() < Duration::from_secs(5), "noticed late");

    runner.close_all();
}

/// Whether the process a fake tool wrote down is among those to be ended after a crash.
fn noted(world: &World, runner: &Harnesses) -> bool {
    let pid = read(&world.path("bin/server"));
    let mut processes = runner.open_processes().into_iter().flatten();
    processes.any(|p| pid.trim() == p.pid.to_string())
}

#[test]
fn what_begins_with_no_turn_at_work_is_soon_among_the_tools_processes() {
    // Just after a turn with nothing to say, and long after it with a word from the tool.
    for prompt in ["lingers", "stirs"] {
        let world = world();
        let runner = world
            .harnesses()
            .looks(Duration::from_millis(500), Duration::from_mins(1));
        run(&runner, ask(&world, "a", prompt));
        until("begun", || !read(&world.path("bin/server")).is_empty());
        let began = Instant::now();
        until("noted", || noted(&world, &runner));
        assert!(began.elapsed() < Duration::from_secs(5), "noted late");
        runner.close_all();
    }
}

const CODEX: &str = r#"
echo $$ >> "$(dirname "$0")/pids"
n=0
id_of() { printf '%s' "$1" | sed -n 's/.*"id":\([0-9]*\).*/\1/p'; }
thread_of() { printf '%s' "$1" | sed -n 's/.*"threadId":"\([^"]*\)".*/\1/p'; }
done_() { echo '{"method":"item/completed","params":{"threadId":"'$1'","item":{"id":"i","type":"agentMessage","text":"'$2'"}}}'
  echo '{"method":"thread/tokenUsage/updated","params":{"threadId":"'$1'","tokenUsage":{"total":{"inputTokens":9,"cachedInputTokens":1,"outputTokens":2}}}}'
  echo '{"method":"turn/completed","params":{"threadId":"'$1'","turn":{"id":"u-'$1'","status":"'$3'"}}}'; }
while read -r line; do
  id=$(id_of "$line"); t=$(thread_of "$line")
  case $line in
  *'"method":"initialize"'*) echo '{"id":'$id',"result":{}}';;
  *thread/start*) n=$((n+1)); echo '{"id":'$id',"result":{"model":"invented","thread":{"id":"th'$n'"}}}';;
  *turn/start*) case $line in *unanswered*) continue;; esac
    echo '{"id":'$id',"result":{"turn":{"id":"u-'$t'"}}}'
    case $line in
    *earlier*) set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$(dirname "$0")/kept"; set +m
      echo '{"method":"item/started","params":{"threadId":"'$t'","item":{"id":"bg","type":"commandExecution","command":"serve","status":"inProgress"}}}'
      sleep 1; done_ $t started completed;;
    *hosted*) echo '{"method":"item/started","params":{"threadId":"'$t'","item":{"id":"h","type":"commandExecution","command":"echo","status":"inProgress"}}}'
      sleep 0.5; host="$(dirname "$0")/codex-code-mode-host"; ln -sf /bin/sleep "$host"
      set -m; "$host" 30 >/dev/null 2>&1 & set +m; sleep 1; done_ $t hosted completed;;
    *sleeps*) echo '{"method":"item/started","params":{"threadId":"'$t'","item":{"id":"c","type":"commandExecution","command":"sleep 92","status":"inProgress"}}}'
      sleep 0.5; set -m; sleep 30 >/dev/null 2>&1 & echo $! > "$(dirname "$0")/slept"; set +m;;
    *forever*) ;;
    *mid-work*) echo '{"method":"item/agentMessage/delta","params":{"threadId":"'$t'","delta":"Work"}}';;
    *question*) echo '{"id":"q1","method":"item/tool/requestUserInput","params":{"threadId":"'$t'","questions":[{"id":"k","header":"Drink","question":"Tea?","options":[{"label":"Yes","description":"tea"}]}]}}'
      read -r reply; printf '%s' "$reply" > "$(dirname "$0")/reply"; done_ $t thanks completed;;
    *) done_ $t hello completed;;
    esac;;
  *turn/steer*) echo '{"id":'$id',"result":{}}'; done_ $t steered completed;;
  *turn/interrupt*) echo '{"id":'$id',"result":{}}'; done_ $t stopped interrupted;;
  esac
done
"#;

fn codex(world: &World, chat: &str, prompt: &str) -> RunRequest {
    RunRequest {
        chat: chat.into(),
        prompt: prompt.into(),
        ..world.request(Harness::Codex)
    }
}

fn codex_world() -> World {
    let world = World::new();
    world.tool("codex", CODEX);
    world
}

#[test]
fn each_chat_has_a_codex_server_of_its_own_and_one_idle_one_stays() {
    let world = codex_world();
    let runner = world.harnesses();
    let (stopped, first) = start(&runner, codex(&world, "a", "forever"));
    until("begun", || pids(&world) == 1);
    thread::sleep(Duration::from_millis(300));
    let (handle, second) = start(&runner, codex(&world, "b", "mid-work"));
    wait_for(&second, |e| matches!(e, RunEvent::Text { .. }));
    stopped.stop();
    assert_eq!(ended(&drain(&first)).0, Ending::Stopped);
    say(&*handle, "And this.");
    let all = drain(&second);
    assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
    assert_eq!(answers(&all), ["steered"]);
    assert!(all.contains(&RunEvent::Took { id: "m1".into() }));
    assert_eq!(usage(&all).unwrap().output, 2);
    assert_eq!(pids(&world), 2);
    until("one idle server", || runner.open() == ["b"]);

    let (handle, events) = start(&runner, codex(&world, "c", "question"));
    let asked = wait_for(&events, |e| matches!(e, RunEvent::Asked { .. }));
    let RunEvent::Asked { id, .. } = asked else {
        unreachable!()
    };
    assert_eq!(runner.open().len(), 2, "a working one is not touched");
    assert!(handle.answer(&id, vec![vec!["Yes".into()]]));
    assert_eq!(ended(&drain(&events)).0, Ending::Done);
    assert!(read(&world.path("bin/reply")).contains(r#""answers":["Yes"]"#));
    until("the longer idle one closed", || runner.open() == ["c"]);
    runner.close_all();
}

#[test]
fn the_helper_codex_starts_with_its_first_command_is_not_work() {
    let world = codex_world();
    let runner = world.harnesses();
    for chat in ["a", "b"] {
        let (_handle, events) = start(&runner, codex(&world, chat, "hosted"));
        assert_eq!(ended(&drain(&events)).0, Ending::Done);
    }
    until("one idle server", || runner.open() == ["b"]);
    runner.close_all();
}

#[test]
fn a_stop_before_the_turn_is_answered_ends_the_process() {
    let world = codex_world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, codex(&world, "a", "unanswered"));
    until("begun", || pids(&world) == 1);
    thread::sleep(Duration::from_millis(500));
    handle.stop();
    runner.close("a");
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert!(!alive(&read(&world.path("bin/pids"))), "still there");
    assert!(runner.open().is_empty());
}

#[test]
fn a_silent_codex_is_waited_for_and_never_given_the_prompt_again() {
    let world = codex_world();
    let runner = world.harnesses();
    let (handle, events) = start(&runner, codex(&world, "a", "unanswered"));
    thread::sleep(Duration::from_secs(8));
    assert!(
        events
            .try_iter()
            .all(|e| !matches!(e, RunEvent::Ended { .. }))
    );
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert_eq!(pids(&world), 1);
}

#[test]
fn a_stop_ends_what_the_turn_started_and_leaves_what_earlier_ones_did() {
    let world = codex_world();
    let runner = world.harnesses();
    let all = run(&runner, codex(&world, "a", "earlier"));
    assert_eq!(steps(&all)[0].state, StepState::Done, "{all:?}");
    assert_eq!(steps(&all)[0].reason.as_deref(), Some("Still running"));
    let session = session(&all).unwrap().to_owned();
    let (handle, events) = start(
        &runner,
        RunRequest {
            session: Some(session),
            ..codex(&world, "a", "sleeps")
        },
    );
    until("slept", || world.path("bin/slept").exists());
    thread::sleep(Duration::from_secs(1));
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert!(
        !alive(&read(&world.path("bin/slept"))),
        "the turn's command"
    );
    assert!(alive(&read(&world.path("bin/kept"))), "the earlier one");
    assert_eq!(runner.running(), [("a".to_owned(), 1)]);
    runner.close_all();
    assert!(!alive(&read(&world.path("bin/kept"))));
}

const ACP: &str = r#"
echo $$ >> "$(dirname "$0")/pids"
id_of() { printf '%s' "$1" | sed -n 's/.*"id":\([0-9]*\).*/\1/p'; }
up() { echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":'"$1"'}}'; }
while read -r line; do
  id=$(id_of "$line")
  case $line in
  *'"method":"initialize"'*) echo '{"jsonrpc":"2.0","id":'$id',"result":{"agentCapabilities":{}}}';;
  *session/new*) echo '{"jsonrpc":"2.0","id":'$id',"result":{"sessionId":"s-9","models":{"currentModelId":"invented"}}}';;
  *session/prompt*)
    case $line in *forever*) asked=$id; continue;;
    *waits*) asked=$id; held=1
      up '{"sessionUpdate":"tool_call","toolCallId":"w0","title":"Shell: ls","kind":"execute","status":"completed","rawInput":{"command":"ls"}}'
      set -m; /bin/sh -c 'sleep 60; echo over' >/dev/null 2>&1 & echo $! > "$(dirname "$0")/kept"; set +m
      up '{"sessionUpdate":"tool_call","toolCallId":"w1","title":"Shell: sleep 60","kind":"execute","status":"pending","rawInput":{"command":"sleep 60"}}'
      continue;;
    *answer*) up '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Noted."}}'
      echo '{"jsonrpc":"2.0","id":'$id',"result":{"stopReason":"end_turn","usage":{"inputTokens":5,"outputTokens":2}}}'; continue;;
    *broke*) echo '{"jsonrpc":"2.0","id":'$id',"error":{"code":-32603,"message":"Internal error","data":{"message":"insufficient credits"}}}'; continue;;
    *drink*)
      up '{"sessionUpdate":"tool_call","toolCallId":"q","title":"ask_user_question","kind":"other","status":"pending"}'
      echo '{"jsonrpc":"2.0","id":78,"method":"session/request_permission","params":{"toolCall":{"title":"Drink: Tea or coffee?","rawInput":{"question":"Tea or coffee?","options":["Tea","Coffee"]}},"options":[{"optionId":"option_0","name":"Tea","kind":"allow_once"},{"optionId":"option_1","name":"Coffee","kind":"allow_once"}]}}'
      read -r reply; printf '%s' "$reply" > "$(dirname "$0")/chosen"
      up '{"sessionUpdate":"tool_call_update","toolCallId":"q","status":"completed"}'
      case $reply in *cancelled*) up '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"You declined."}}';; esac
      echo '{"jsonrpc":"2.0","id":'$id',"result":{"stopReason":"end_turn","usage":{"inputTokens":10,"outputTokens":4}}}'; continue;;
    esac
    up '{"sessionUpdate":"tool_call","toolCallId":"c1","title":"Shell: ls","kind":"execute","status":"pending","rawInput":{"command":"ls"}}'
    echo '{"jsonrpc":"2.0","id":77,"method":"session/request_permission","params":{"options":[{"optionId":"no","kind":"reject_once"},{"optionId":"yes","kind":"allow_once"}]}}'
    read -r reply; printf '%s' "$reply" > "$(dirname "$0")/reply"
    up '{"sessionUpdate":"tool_call_update","toolCallId":"c1","status":"completed","content":[{"type":"content","content":{"type":"text","text":"a.txt"}}]}'
    up '{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"One file."}}'
    echo '{"jsonrpc":"2.0","id":'$id',"result":{"stopReason":"end_turn","usage":{"inputTokens":10,"outputTokens":4,"cachedReadTokens":2}}}';;
  *session/cancel*) [ -z "$held" ] || up '{"sessionUpdate":"tool_call_update","toolCallId":"w1","status":"completed","content":[{"type":"content","content":{"type":"text","text":"[wait interrupted by the user]"}}]}'
    echo '{"jsonrpc":"2.0","id":'$asked',"result":{"stopReason":"cancelled"}}';;
  esac
done
"#;

#[test]
fn command_code_is_kept_over_acp_and_takes_no_message_in_mid_work() {
    let world = World::new();
    world.tool("command-code", ACP);
    let runner = world.harnesses();
    let request = |prompt: &str, session: Option<&str>| RunRequest {
        chat: "a".into(),
        prompt: prompt.into(),
        session: session.map(Into::into),
        ..world.request(Harness::CommandCode)
    };
    let all = run(&runner, request("List.", None));
    assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
    assert_eq!(session(&all), Some("s-9"));
    assert_eq!(answers(&all), ["One file."]);
    assert_eq!(steps(&all)[0].output.as_deref(), Some("a.txt"));
    assert_eq!(usage(&all).unwrap().input, 8);
    assert!(read(&world.path("bin/reply")).contains(r#""optionId":"yes""#));
    let (handle, events) = start(&runner, request("forever", Some("s-9")));
    assert!(!handle.say("More.", "m1"));
    thread::sleep(Duration::from_millis(300));
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert_eq!(runner.open(), ["a"]);
    assert_eq!(pids(&world), 1);
    for (words, sent) in [
        ("Coffee", r#""optionId":"option_1""#),
        ("Water", "cancelled"),
    ] {
        let (handle, events) = start(&runner, request("drink", Some("s-9")));
        let asked = wait_for(&events, |e| matches!(e, RunEvent::Asked { .. }));
        let RunEvent::Asked { id, questions } = asked else {
            unreachable!()
        };
        assert_eq!(questions[0].header.as_deref(), Some("Drink"));
        assert!(handle.answer(&id, vec![vec![words.into()]]));
        let all = drain(&events);
        assert_eq!(ended(&all).0, Ending::Done, "{all:?}");
        assert!(steps(&all).is_empty(), "{all:?}");
        assert!(read(&world.path("bin/chosen")).contains(sent));
        assert_eq!(
            answers(&all),
            if words == "Water" {
                vec!["Noted."]
            } else {
                Vec::new()
            }
        );
        let used = usage(&all).unwrap();
        assert_eq!(
            (used.input, used.output),
            if words == "Water" { (15, 6) } else { (10, 4) }
        );
    }
    let all = run(&runner, request("broke", Some("s-9")));
    assert_eq!(ended(&all).0, Ending::Failed);
    assert!(
        all.iter().any(|e| matches!(e, RunEvent::Limit { .. })),
        "{all:?}"
    );
    runner.close_all();
}

#[test]
fn a_step_a_stop_ended_did_not_finish() {
    let world = World::new();
    world.tool("command-code", ACP);
    let runner = world.harnesses();
    let request = RunRequest {
        chat: "a".into(),
        prompt: "waits".into(),
        ..world.request(Harness::CommandCode)
    };
    let (handle, events) = start(&runner, request);
    wait_for(
        &events,
        |e| matches!(e, RunEvent::Step { step } if step.key == "w0" && step.state == StepState::Done),
    );
    wait_for(
        &events,
        |e| matches!(e, RunEvent::Step { step } if step.key == "w1"),
    );
    handle.stop();
    let all = drain(&events);
    assert_eq!(ended(&all).0, Ending::Stopped);
    let steps = steps(&all);
    let of = |key: &str| steps.iter().rfind(|s| s.key == key).unwrap().state;
    assert!(steps.iter().all(|s| s.key != "w0"), "{all:?}");
    assert_eq!(of("w1"), StepState::Failed, "{all:?}");
    // As in its terminal, a command in the background goes on: a shell and its child are one.
    let kept = read(&world.path("bin/kept"));
    assert!(alive(&kept));
    until("it is counted", || {
        runner.running() == [("a".to_owned(), 1)]
    });
    runner.close("a");
    until("it is ended", || !alive(&kept));
    assert!(runner.running().is_empty());
}
