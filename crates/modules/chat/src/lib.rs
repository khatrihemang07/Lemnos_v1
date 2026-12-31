//! Chat. It lists no chats yet.

use lemnos_core::{AiPurpose, AppError, Manifest, Module, ModuleContext};
use serde::Serialize;
use serde_json::Value;
use specta::{Type, Types};

mod contracts;

pub use contracts::CHAT as CONTRACT;

/// One chat in the list.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Chat {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
}

/// `query` names, with the TypeScript of their input and result.
pub const QUERIES: [(&str, &str, &str); 1] = [("chats", "null", "Chat[]")];

/// `act` names, with the TypeScript of their input.
pub const ACTS: [(&str, &str); 0] = [];

/// `types` with those of this module.
pub fn types(types: Types) -> Types {
    types.register::<Chat>()
}

/// The module.
#[derive(Debug, Default)]
pub struct ChatModule;

impl Module for ChatModule {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "chat",
            name: "Chat",
            description: "Chats with AI.",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: CONTRACT,
            undo_survives_restart: false,
            ai_purposes: vec![AiPurpose {
                id: "reply",
                label: "Answering in a chat",
                light: false,
            }],
            quiet_acts: &[],
        }
    }

    fn start(&mut self, _ctx: ModuleContext) -> Result<(), AppError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn query(&self, name: &str, _input: Value) -> Result<Value, AppError> {
        match name {
            "chats" => Ok(Value::Array(Vec::new())),
            _ => Err(AppError::not_found(format!(
                "There is nothing called {name} to read."
            ))),
        }
    }
}
