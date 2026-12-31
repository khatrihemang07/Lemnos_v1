//! Starting the modules that were on, side by side, and who has to wait for that.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// How far the start has come.
#[derive(Default)]
pub(crate) struct Launch {
    state: Mutex<State>,
    moved: Condvar,
}

#[derive(Default)]
struct State {
    begun: bool,
    /// Nobody waits any more.
    over: bool,
}

impl Launch {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn until(&self, ready: impl Fn(&State) -> bool) {
        let mut state = self.state();
        while !ready(&state) {
            state = self
                .moved
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether this is the first to begin.
    pub(crate) fn begin(&self) -> bool {
        !std::mem::replace(&mut self.state().begun, true)
    }

    pub(crate) fn begun(&self) -> bool {
        self.state().begun
    }

    pub(crate) fn is_over(&self) -> bool {
        self.state().over
    }

    /// Waits until the modules have started.
    pub(crate) fn wait(&self) {
        self.until(|state| state.over);
    }

    /// Says, when dropped, that the whole start has ended.
    pub(crate) fn finishing(&self) -> impl Drop + '_ {
        Ending(self)
    }

    pub(crate) fn finish(&self) {
        self.state().over = true;
        self.moved.notify_all();
    }
}

struct Ending<'a>(&'a Launch);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.0.finish();
    }
}
