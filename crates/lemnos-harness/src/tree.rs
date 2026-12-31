//! The processes of one run. A tool starts commands in groups and sessions of their own, so
//! signalling its group is not enough: every descendant is listed while its parent still links it
//! to the tool, and remembered. A process is told apart from a later one with the same id by when
//! it started. Nothing that is not a descendant is ever signalled.

use std::collections::{HashMap, HashSet};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, kill, killpg};
use nix::unistd::Pid;

use crate::ProcessId;

const TICK: Duration = Duration::from_millis(50);

#[derive(Debug, Clone)]
struct Process {
    pid: i32,
    parent: i32,
    group: i32,
    zombie: bool,
    began: String,
    /// Its program, as `ps` names it.
    program: String,
}

/// Every process on the machine, from `ps`, which needs no `unsafe`.
fn table() -> Vec<Process> {
    let Ok(out) = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid=,stat=,lstart=,comm="])
        .env("LC_ALL", "C")
        // Start times are kept and compared later, so a change of time zone must not move them.
        .env("TZ", "UTC0")
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_ascii_whitespace();
            Some(Process {
                pid: words.next()?.parse().ok()?,
                parent: words.next()?.parse().ok()?,
                group: words.next()?.parse().ok()?,
                zombie: words.next()?.starts_with('Z'),
                began: words.by_ref().take(5).collect::<Vec<_>>().join(" "),
                program: words.collect::<Vec<_>>().join(" "),
            })
        })
        .collect()
}

pub(crate) struct Tree {
    root: i32,
    /// Every descendant seen, the tool included, by id and when it started.
    known: HashMap<i32, String>,
    /// The parent of each descendant at the last look.
    parents: HashMap<i32, i32>,
    /// Long after the fact a group whose leader is gone may have been formed anew, so it says
    /// nothing.
    late: bool,
}

impl Tree {
    /// Of processes noted by an earlier Lemnos, the tool first.
    pub fn left_over(processes: &[ProcessId]) -> Self {
        let ours = std::process::id();
        let usable =
            |p: &&ProcessId| p.pid > 1 && u32::try_from(p.pid).is_ok_and(|pid| pid != ours);
        Self {
            root: processes.first().map_or(0, |p| p.pid),
            known: processes
                .iter()
                .filter(usable)
                .map(|p| (p.pid, p.began.clone()))
                .collect(),
            parents: HashMap::new(),
            late: true,
        }
    }

    /// Every process noted so far, the tool first.
    pub fn seen(&self) -> Vec<ProcessId> {
        let mut seen: Vec<_> = self
            .known
            .iter()
            .map(|(&pid, began)| ProcessId {
                pid,
                began: began.clone(),
            })
            .collect();
        seen.sort_by_key(|p| (p.pid != self.root, p.pid));
        seen
    }

    /// Of a child just spawned as the leader of its own group, and not yet reaped.
    pub fn of(child: &Child) -> Self {
        let root = i32::try_from(child.id()).unwrap_or(i32::MAX);
        let known = table()
            .into_iter()
            .filter(|p| p.pid == root)
            .map(|p| (p.pid, p.began))
            .collect();
        Self {
            root,
            known,
            parents: HashMap::new(),
            late: false,
        }
    }

    /// The descendants alive now that are helpers of Codex itself, by their program's name. It
    /// starts one only with its first command, so when it began does not tell.
    pub fn helpers(&self) -> Vec<i32> {
        table()
            .into_iter()
            .filter(|p| {
                self.known.contains_key(&p.pid) && p.program.ends_with("/codex-code-mode-host")
            })
            .map(|p| p.pid)
            .collect()
    }

    /// The descendants alive now, noting new ones.
    pub fn look(&mut self) -> Vec<(i32, i32)> {
        let mut all = table();
        if all.is_empty() {
            all = table();
        }
        // A list that could not be read says nothing: what is known stays known.
        if all.is_empty() {
            return Vec::new();
        }
        let by_pid: HashMap<i32, &Process> = all.iter().map(|p| (p.pid, p)).collect();
        let same = |known: &HashMap<i32, String>, p: &Process| {
            known.get(&p.pid).is_some_and(|began| *began == p.began)
        };
        let mut found: HashSet<i32> = all
            .iter()
            .filter(|p| same(&self.known, p))
            .map(|p| p.pid)
            .collect();
        loop {
            let before = found.len();
            for p in &all {
                if p.pid <= 1 || found.contains(&p.pid) {
                    continue;
                }
                // A group led by a descendant holds only descendants. Its id stays taken while
                // it has members, unless it emptied and another process got the id since.
                let in_group = self.known.get(&p.group).is_some_and(|began| {
                    by_pid
                        .get(&p.group)
                        .map_or(!self.late, |leader| leader.began == *began)
                });
                if in_group || found.contains(&p.parent) {
                    found.insert(p.pid);
                    self.known.insert(p.pid, p.began.clone());
                }
            }
            if found.len() == before {
                break;
            }
        }
        // What is gone is forgotten: its id, also as a group's, may be given to another. A dead
        // leader is remembered only while its group still has members of ours.
        let led: HashSet<i32> = all
            .iter()
            .filter(|p| found.contains(&p.pid))
            .map(|p| p.group)
            .collect();
        self.known.retain(|&pid, began| match by_pid.get(&pid) {
            Some(p) => p.began == *began,
            None => led.contains(&pid),
        });
        self.parents = all
            .iter()
            .filter(|p| found.contains(&p.pid))
            .map(|p| (p.pid, p.parent))
            .collect();
        all.iter()
            .filter(|p| found.contains(&p.pid) && !p.zombie)
            .map(|p| (p.pid, p.group))
            .collect()
    }

    /// How many commands `work` is, as of the last look: one is a process and all it started.
    /// Those of one group whose parent has gone are one, too.
    pub fn commands(&self, work: &[(i32, i32)]) -> usize {
        let pids: HashSet<i32> = work.iter().map(|&(pid, _)| pid).collect();
        work.iter()
            .filter(|(pid, _)| self.parents.get(pid).is_none_or(|p| !pids.contains(p)))
            .map(|&(_, group)| group)
            .collect::<HashSet<_>>()
            .len()
    }

    /// Each process, and the whole group of each that leads one.
    fn signal(members: &[(i32, i32)], signal: Signal) {
        for &(pid, group) in members {
            if pid == group {
                let _ = killpg(Pid::from_raw(group), signal);
            }
            let _ = kill(Pid::from_raw(pid), signal);
        }
    }

    /// Waits until `gone` holds of the living, reaping the tool meanwhile.
    fn wait(
        &mut self,
        child: &mut Option<&mut Child>,
        limit: Duration,
        gone: impl Fn(&[(i32, i32)]) -> bool,
    ) {
        let end = Instant::now() + limit;
        loop {
            if let Some(child) = child {
                let _ = child.try_wait();
            }
            if gone(&self.look()) || Instant::now() >= end {
                return;
            }
            thread::sleep(TICK);
        }
    }

    /// Ends the tool and every descendant: asked first, forced after a short wait.
    /// Without a `child` the tool has already left and been reaped.
    pub fn end(&mut self, mut child: Option<&mut Child>, grace: Duration) {
        // Listed before the first signal: a child whose parent is gone can no longer be found.
        let members = self.look();
        let root = self.root;
        if members.iter().any(|&(pid, _)| pid == root) {
            // The tool first, so that it can end its own commands and save its session.
            Self::signal(&[(root, root)], Signal::SIGTERM);
            self.wait(&mut child, grace, |alive| {
                alive.iter().all(|&(pid, _)| pid != root)
            });
        }
        let short = grace.min(Duration::from_secs(1));
        let left = self.look();
        if !left.is_empty() {
            Self::signal(&left, Signal::SIGTERM);
            self.wait(&mut child, short, <[_]>::is_empty);
        }
        for _ in 0..3 {
            let left = self.look();
            if left.is_empty() {
                break;
            }
            Self::signal(&left, Signal::SIGKILL);
            self.wait(&mut child, short, <[_]>::is_empty);
        }
        if let Some(child) = child {
            // Also when `ps` could not be asked. Unreaped, so the group id is still the tool's.
            if matches!(child.try_wait(), Ok(None)) {
                let _ = killpg(Pid::from_raw(root), Signal::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::process::CommandExt;

    use super::*;

    #[test]
    fn what_is_gone_is_forgotten_so_that_its_id_means_nothing_later() {
        let mut child = Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap();
        let mut tree = Tree::of(&child);
        assert_eq!(tree.look().len(), 1);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(tree.look().is_empty());
        assert!(tree.seen().is_empty(), "{:?}", tree.seen());
    }
}
