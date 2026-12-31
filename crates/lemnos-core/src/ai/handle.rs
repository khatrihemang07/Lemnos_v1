//! How a module asks AI.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::thread;

use super::connections::models;
use super::hub::{Hub, Job, Runs};
use super::known;
use super::runner::{AiAccess, AiAnswer, AiFate, AiPurpose, AiRequest, AiStop};
use super::store::{Book, Saved};
use super::types::{AiProfile, AiSkill, AiTarget};
use crate::AppError;
use crate::engine::{Device, lock, moment};

/// A module's way to AI, from [`crate::ModuleContext::ai`]. Clones share it, and it is good
/// until the module stops.
///
/// Which connection is used follows the user's choice for the module at the moment of asking. A
/// request never moves to another connection when it fails.
#[derive(Clone)]
pub struct Ai {
    pub(crate) hub: Arc<Hub>,
    pub(crate) module: &'static str,
    pub(crate) name: &'static str,
    pub(crate) folder: PathBuf,
    pub(crate) session: u64,
    /// What the module uses AI for.
    pub(crate) purposes: Arc<[AiPurpose]>,
    pub(crate) device: Arc<Device>,
}

impl Ai {
    /// Whether a request would have somewhere to go.
    ///
    /// # Errors
    /// `Prerequisite`, saying what to do, when AI is off for the module or there is no connection;
    /// `Validation` when the module has stopped.
    pub fn ready(&self) -> Result<(), AppError> {
        self.resolve(&self.hub.runs(), false).map(drop)
    }

    /// The connection this module uses unless told otherwise; none while AI is off for it.
    #[must_use]
    pub fn default_profile(&self) -> Option<String> {
        let store = lock(&self.hub.store);
        let book = Book::read(&store);
        book.resolve(self.module, self.name)
            .ok()
            .map(|c| c.id.clone())
    }

    /// The connections a module may use, in the order added, without their keys.
    #[must_use]
    pub fn profiles(&self) -> Vec<AiProfile> {
        if self.default_profile().is_none() {
            return Vec::new();
        }
        let runs = self.hub.runs();
        let store = lock(&self.hub.store);
        Book::read(&store)
            .connections
            .iter()
            .map(|c| AiProfile {
                id: c.id.clone(),
                name: c.name.clone(),
                target: c.target.clone(),
                key: None,
                models: models(
                    &c.target,
                    runs.peek_about(&c.id, &known::service(&c.target)),
                ),
            })
            .collect()
    }

    /// The skills a connection's tool offers in `folder`, as last listed; none while the first
    /// listing is under way. They are listed again behind the answer, and the change signal
    /// follows when the answer would differ.
    #[must_use]
    pub fn skills(&self, connection: &str, folder: &Path) -> Option<Vec<AiSkill>> {
        if self.default_profile().is_none() {
            return Some(Vec::new());
        }
        let target = {
            let store = lock(&self.hub.store);
            Book::read(&store).get(connection).map(|c| c.target.clone())
        };
        let Some(target @ AiTarget::Tool { .. }) = target else {
            return Some(Vec::new());
        };
        let key = serde_json::json!([connection, known::service(&target), folder]).to_string();
        let look = |hub: &Hub| {
            hub.skills
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .ask(&key)
        };
        let (kept, again) = look(&self.hub);
        if again {
            let (hub, folder, asked) = (self.hub.clone(), folder.to_owned(), key.clone());
            let started = thread::Builder::new().spawn(move || {
                let listed = hub.runner.skills(&target, &folder);
                let news = hub
                    .skills
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .learn(&asked, listed);
                if news {
                    hub.signal();
                }
            });
            if started.is_err() {
                self.hub
                    .skills
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .learn(&key, None);
                return Some(kept.unwrap_or_default());
            }
        }
        kept
    }

    /// One connection with its key, for a run the module starts itself. None while AI is off
    /// for the module, or while the connection's address and key are changing.
    #[must_use]
    pub fn profile(&self, id: &str) -> Option<AiProfile> {
        self.default_profile()?;
        // Held so that the address and the key are read as one.
        let runs = self.hub.runs();
        runs.settled(id).ok()?;
        let (name, target) = {
            let store = lock(&self.hub.store);
            let book = Book::read(&store);
            let found = book.get(id)?;
            (found.name.clone(), found.target.clone())
        };
        let key = match &target {
            AiTarget::Endpoint { .. } => self.hub.runner.key(id).ok()?,
            AiTarget::Tool { .. } => None,
        };
        Some(AiProfile {
            id: id.into(),
            name,
            models: models(&target, Vec::new()),
            target,
            key,
        })
    }

    /// Asks, and returns at once. It is safe to call while the module's own lock is held, such as
    /// during [`crate::Module::act`].
    ///
    /// Over the whole of Lemnos at most two requests that may only answer run at a time, and
    /// beside them one with full access, so that a long piece of work neither holds the others up
    /// nor waits behind them. The rest wait their turn, and the time limit starts when it does.
    ///
    /// `done` is called exactly once, on another thread, with no engine lock held: with the answer,
    /// or with the reason there is none, also when the request was stopped. It can therefore be
    /// called after the module has stopped. There it can update state the module shares with it and
    /// call [`crate::ModuleContext::changed`].
    ///
    /// The request is stopped through the returned [`AiStop`], or when the module stops.
    ///
    /// # Errors
    /// As [`Self::ready`], or when the request cannot be started. `done` is then never called.
    pub fn ask(
        &self,
        mut request: AiRequest,
        done: impl FnOnce(Result<AiAnswer, AppError>) + Send + 'static,
    ) -> Result<AiStop, AppError> {
        match request.access {
            AiAccess::Full => {
                request.folder.get_or_insert_with(|| self.folder.clone());
            }
            // A module's folder holds mail and secrets: the runner makes an empty one instead.
            AiAccess::Answer if request.folder.is_some() => {
                return Err(AppError::validation(
                    "A request that may only answer cannot name a folder.",
                ));
            }
            AiAccess::Answer if request.bounds.is_some() => {
                return Err(AppError::validation(
                    "A request that may only answer has nothing to be held to.",
                ));
            }
            AiAccess::Answer => {}
        }
        let Some(purpose) = self.purposes.iter().find(|p| p.id == request.purpose) else {
            return Err(AppError::validation(format!(
                "{} does not use AI for that.",
                self.name
            )));
        };
        let mut runs = self.hub.runs();
        let (connection, name, target) = self.resolve(&runs, purpose.light)?;
        let generation = runs.generation(&connection);
        let (hub, id) = (self.hub.clone(), connection.clone());
        let job = Job {
            module: Some(self.module),
            connection,
            name,
            target,
            request,
            asked: moment(&self.device),
        };
        self.hub.submit(&mut runs, job, move |result, stop| {
            hub.report(&id, generation, &result, stop);
            done(result);
        })
    }

    /// Says what became of an answer, for the record. `record` is [`AiAnswer::record`].
    pub fn fate(&self, record: i64, fate: AiFate) {
        self.hub.record.fate(self.module, record, fate);
    }

    fn resolve(&self, runs: &Runs, light: bool) -> Result<(String, String, AiTarget), AppError> {
        if runs.closed || !runs.runs_module(self.module, self.session) {
            return Err(AppError::validation(format!(
                "{} is turned off.",
                self.name
            )));
        }
        let store = lock(&self.hub.store);
        let book = Book::read(&store);
        let saved @ Saved { id, name, .. } = book.resolve(self.module, self.name)?;
        runs.settled(id)?;
        let target = if light {
            saved.light()
        } else {
            saved.target.clone()
        };
        Ok((id.clone(), name.clone(), target))
    }
}
