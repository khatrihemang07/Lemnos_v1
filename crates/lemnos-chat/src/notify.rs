//! The library's own thread: it stores written words held back, looks at waits, and calls the
//! change callback, never while a lock is held.

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::runs::Core;
use crate::{Error, Result};

/// The most often a stream of steps or words is told of, and how long words are held.
pub(crate) const GROUP: Duration = Duration::from_millis(250);
const TICK: Duration = Duration::from_secs(1);

/// Something changed: ask again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The chats that changed or went.
    pub chats: Vec<String>,
}

#[derive(Default)]
struct Waiting {
    chats: BTreeSet<String>,
    urgent: bool,
    closed: bool,
}

#[derive(Default)]
pub(crate) struct Bell {
    waiting: Mutex<Waiting>,
    rung: Condvar,
}

impl Bell {
    /// A change of state is `urgent`; a stream of steps and words is not.
    pub(crate) fn ring(&self, chat: &str, urgent: bool) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.chats.insert(chat.to_owned());
        waiting.urgent |= urgent;
        self.rung.notify_one();
    }

    pub(crate) fn close(&self) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.closed = true;
        self.rung.notify_one();
    }

    /// Sleeps until there may be something to do.
    fn sleep(&self, told: Option<Instant>) {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.closed || waiting.urgent {
            return;
        }
        let pause = match told {
            Some(at) if !waiting.chats.is_empty() => GROUP.saturating_sub(at.elapsed()),
            None if !waiting.chats.is_empty() => Duration::ZERO,
            _ => GROUP,
        };
        drop(
            self.rung
                .wait_timeout(waiting, pause)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    /// What is due to be told, and whether the library is closing.
    fn take(&self, told: Option<Instant>) -> (Option<Change>, bool) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let due = !waiting.chats.is_empty()
            && (waiting.urgent || waiting.closed || told.is_none_or(|at| at.elapsed() >= GROUP));
        let change = due.then(|| {
            waiting.urgent = false;
            Change {
                chats: std::mem::take(&mut waiting.chats).into_iter().collect(),
            }
        });
        (change, waiting.closed)
    }
}

pub(crate) fn spawn(
    core: &Arc<Core>,
    changed: Box<dyn Fn(Change) + Send>,
) -> Result<JoinHandle<()>> {
    let core = Arc::clone(core);
    std::thread::Builder::new()
        .name("lemnos-chat".to_owned())
        .spawn(move || {
            let mut told = None;
            let mut ticked = Instant::now();
            loop {
                core.bell.sleep(told);
                // A failure here is met again by the next query, which reports it. Each turn also
                // does one small piece of housekeeping.
                if ticked.elapsed() >= TICK {
                    ticked = Instant::now();
                    let _ = core.tick();
                } else {
                    let _ = core.flush_old();
                    let _ = core.housekeep();
                }
                let (change, closed) = core.bell.take(told);
                if let Some(change) = change {
                    told = Some(Instant::now());
                    changed(change);
                }
                if closed {
                    break;
                }
            }
        })
        .map_err(|e| Error::Storage(e.to_string()))
}
