//! The engine's AI connections as the chat library's profiles.

use lemnos_chat::{Harness, Profile, ProfileAccess, Profiles};
use lemnos_core::{Ai, AiProfile, AiTarget, AiTool};

pub(crate) struct Connections(pub(crate) Ai);

pub(crate) const fn harness(target: &AiTarget) -> Harness {
    match target {
        AiTarget::Endpoint { .. } => Harness::Address,
        AiTarget::Tool { tool, .. } => match tool {
            AiTool::Claude => Harness::Claude,
            AiTool::Codex => Harness::Codex,
            AiTool::CommandCode => Harness::CommandCode,
        },
    }
}

fn profile(connection: AiProfile) -> Profile {
    let harness = harness(&connection.target);
    let mut access = ProfileAccess {
        harness,
        ..ProfileAccess::default()
    };
    let model = match connection.target {
        AiTarget::Endpoint { address, model } => {
            access.url = Some(address);
            access.key = connection.key;
            Some(model).filter(|m| !m.is_empty())
        }
        AiTarget::Tool {
            model,
            token_file,
            config_folder,
            ..
        } => {
            access.home = config_folder;
            access.token_file = token_file;
            model
        }
    };
    Profile {
        id: connection.id,
        name: connection.name,
        model,
        access,
    }
}

impl Profiles for Connections {
    fn profile(&self, id: &str) -> Option<Profile> {
        self.0.profile(id).map(profile)
    }

    fn default_profile(&self) -> Option<String> {
        self.0.default_profile()
    }
}
