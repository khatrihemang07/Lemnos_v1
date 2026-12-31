//! Real processes: starting, stopping, and what is left behind.

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use lemnos_harness::{Ending, Harness, RunEvent, Runner};
use support::*;

fn alive(pid: &str) -> bool {
    let out = Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

/// The process ids the fake tool wrote down, once there are `count`.
fn pids(world: &World, count: usize) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let found: Vec<String> = read(&world.path("pids"))
            .split_whitespace()
            .map(Into::into)
            .collect();
        if found.len() >= count {
            return found;
        }
        assert!(Instant::now() < end, "{found:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Children in the tool's group, in a session of their own, and ones that ignore being asked.
fn litter(world: &World) -> String {
    let pids = world.path("pids");
    let pids = pids.display();
    let own = "/usr/bin/perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV'";
    format!(
        "cat >/dev/null
sleep 30 & echo $! >>'{pids}'
{own} sleep 30 & echo $! >>'{pids}'
{own} /bin/sh -c 'trap \"\" TERM; sleep 30' & echo $! >>'{pids}'
# A shell in its own session whose child is in yet another.
{own} /bin/sh -c '{own_inner} sleep 30 & echo $! >>\"{pids}\"; wait' &
/bin/sh -c 'trap \"\" TERM; sleep 30' & echo $! >>'{pids}'",
        own_inner = "/usr/bin/perl -MPOSIX -e \"POSIX::setsid(); exec @ARGV\""
    )
}

fn gone(pids: &[String]) {
    for pid in pids {
        assert!(!alive(pid), "{pid} is still alive");
    }
}

#[test]
fn stop_ends_every_descendant_and_nothing_else() {
    let world = World::new();
    let mut bystander = Command::new("/bin/sleep")
        .arg("30")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    world.tool(
        "claude",
        &format!(
            "{}\necho '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s\"}}'\nwait",
            litter(&world)
        ),
    );
    let (handle, events) = start(&world.harnesses(), world.request(Harness::Claude));
    let pids = pids(&world, 5);
    assert!(pids.iter().all(|p| alive(p)));
    handle.stop();
    handle.wait();
    gone(&pids);
    let events = drain(&events);
    assert_eq!(ended(&events).0, Ending::Stopped);
    assert_eq!(session(&events), Some("s"));
    assert!(
        bystander.try_wait().unwrap().is_none(),
        "a stranger was signalled"
    );
    bystander.kill().unwrap();
    bystander.wait().unwrap();
}

/// A child whose parent is gone by the time of the stop was still seen while it had one.
#[test]
fn an_orphan_in_its_own_session_is_remembered() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "codex",
        &format!(
            "cat >/dev/null
/bin/sh -c '/usr/bin/perl -MPOSIX -e \"POSIX::setsid(); exec @ARGV\" sleep 30 & echo $! >>\"{}\"; sleep 3'
sleep 30",
            file.display()
        ),
    );
    let (handle, events) = start(&world.harnesses(), world.request(Harness::Codex));
    let pids = pids(&world, 1);
    thread::sleep(Duration::from_secs(4));
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    gone(&pids);
}

#[test]
fn what_a_finished_tool_leaves_goes_on_until_stopped() {
    let world = World::new();
    world.tool("claude", &format!("{}\nsleep 2", litter(&world)));
    let (handle, events) = start(&world.harnesses(), world.request(Harness::Claude));
    assert_eq!(ended(&drain(&events)).0, Ending::Failed);
    handle.wait();
    let pids = pids(&world, 5);
    assert!(pids.iter().all(|p| alive(p)), "a left process was ended");
    assert!(handle.left());
    handle.stop();
    handle.wait();
    gone(&pids);
    assert!(!handle.left());
}

/// Such as a dev server: it holds the output open and goes on writing to it.
#[test]
fn a_left_process_holding_the_output_delays_nothing_and_can_still_write() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "claude",
        &format!(
            "cat >/dev/null
(while :; do echo noise || exit; echo noise >&2 || exit; sleep 0.1; done) & echo $! >>'{}'",
            file.display()
        ),
    );
    let began = Instant::now();
    let (handle, events) = start(&world.harnesses(), world.request(Harness::Claude));
    drain(&events);
    assert!(began.elapsed() < Duration::from_secs(5), "ended came late");
    let pids = pids(&world, 1);
    thread::sleep(Duration::from_secs(1));
    assert!(alive(&pids[0]), "it was ended, or its pipe closed on it");
    handle.stop();
    handle.wait();
    gone(&pids);
}

#[test]
fn a_tool_that_ignores_the_stop_is_forced() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "claude",
        &format!("trap '' TERM INT\necho $$ >'{}'\nsleep 30", file.display()),
    );
    let (handle, events) = start(&world.harnesses(), world.request(Harness::Claude));
    let pids = pids(&world, 1);
    let began = Instant::now();
    handle.stop();
    handle.stop();
    assert_eq!(ended(&drain(&events)).0, Ending::Stopped);
    assert!(began.elapsed() < Duration::from_secs(5));
    gone(&pids);
}

#[test]
fn a_stopped_run_closes_its_steps() {
    let world = World::new();
    world.tool(
        "codex",
        "cat >/dev/null\necho '{\"type\":\"item.started\",\"item\":{\"id\":\"item_1\",\"type\":\"command_execution\",\"command\":\"x\",\"status\":\"in_progress\"}}'\nsleep 30",
    );
    let harnesses = world.harnesses();
    let (handle, events) = start(&harnesses, world.request(Harness::Codex));
    let first = events.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(first, RunEvent::Step { .. }), "{first:?}");
    handle.stop();
    let rest = drain(&events);
    assert_eq!(steps(&rest)[0].reason.as_deref(), Some("Stopped."));
}

#[test]
fn a_tool_that_hangs_after_closing_its_output_still_ends() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "claude",
        &format!(
            "cat >/dev/null\necho $$ >'{}'\nexec sleep 30 >/dev/null 2>&1",
            file.display()
        ),
    );
    let events = world.run(world.request(Harness::Claude));
    assert_eq!(ended(&events).0, Ending::Failed);
    assert!(ended(&events).1.unwrap().contains("stopped responding"));
    gone(&pids(&world, 1));
}

#[test]
fn a_tool_that_cannot_start_still_ends() {
    let world = World::new();
    world.tool("claude", "");
    std::fs::write(world.path("bin/claude"), "#!/nowhere/sh\n").unwrap();
    let events = world.run(world.request(Harness::Claude));
    assert_eq!(events.len(), 1);
    assert!(ended(&events).1.unwrap().contains("could not be started"));
}

/// Whoever listens may panic; the run still ends, once, and leaves nothing.
#[test]
fn a_listener_that_panics_still_hears_the_end() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "claude",
        &format!(
            "cat >/dev/null\necho $$ >'{}'\necho '{{\"type\":\"system\",\"session_id\":\"s\"}}'\nsleep 30",
            file.display()
        ),
    );
    let (send, events) = std::sync::mpsc::channel();
    let handle = world.harnesses().start(
        world.request(Harness::Claude),
        Box::new(move |event| {
            let _ = send.send(event.clone());
            assert!(
                !matches!(event, RunEvent::Session { .. }),
                "the listener gives up"
            );
        }),
    );
    handle.wait();
    drop(handle);
    assert_eq!(ended(&drain(&events)).0, Ending::Failed);
    gone(&pids(&world, 1));
}

/// What a run that was never stopped tells of its processes, once `count` are named.
fn told(
    world: &World,
    count: usize,
) -> (
    Box<dyn lemnos_harness::RunHandle>,
    Vec<lemnos_harness::ProcessId>,
) {
    let (send, events) = std::sync::mpsc::channel();
    let handle = world.harnesses().start(
        world.request(Harness::Claude),
        Box::new(move |event| {
            let _ = send.send(event);
        }),
    );
    loop {
        match events.recv_timeout(Duration::from_secs(20)).unwrap() {
            RunEvent::Processes { processes } if processes.len() >= count => {
                return (handle, processes);
            }
            _ => {}
        }
    }
}

/// After a crash, the processes a run named are ended with their children; one that only has the
/// same id is not touched.
#[test]
fn what_is_left_over_is_ended_only_where_the_start_time_matches() {
    let world = World::new();
    let file = world.path("pids");
    world.tool(
        "claude",
        &format!(
            "cat >/dev/null\necho $$ >'{0}'\nsleep 30 & echo $! >>'{0}'\nwait",
            file.display()
        ),
    );
    let (handle, processes) = told(&world, 2);
    let pids = pids(&world, 2);

    let others: Vec<_> = processes
        .iter()
        .map(|p| lemnos_harness::ProcessId {
            began: "Thu Jan  1 00:00:00 1970".into(),
            ..p.clone()
        })
        .collect();
    world.harnesses().end_left_over(&others);
    assert!(pids.iter().all(|pid| alive(pid)));

    // The tool alone is enough: its children are found under it.
    world.harnesses().end_left_over(&processes[..1]);
    gone(&pids);
    handle.stop();
    handle.wait();
}
