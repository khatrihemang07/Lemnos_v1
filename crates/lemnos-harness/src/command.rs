//! How each tool is called: its arguments, its variables and its account.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::adapter::name;
use crate::{Config, Harness, RunRequest, chooses_claude_account};

/// Variables that choose an account. A run gets only what its profile gives.
const ACCOUNT: [&str; 3] = [
    "CODEX_HOME",
    "COMMAND_CODE_API_KEY",
    "COMMANDCODE_SESSION_ID",
];

/// Credentials and providers Claude would use instead of a profile's own account.
pub(crate) const ACCOUNT_CLAUDE: [&str; 4] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_CUSTOM_HEADERS",
];

/// The same for Codex with a config folder of its own.
pub(crate) const ACCOUNT_CODEX: [&str; 3] =
    ["CODEX_API_KEY", "CODEX_ACCESS_TOKEN", "OPENAI_API_KEY"];

pub(crate) struct Call {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// The whole environment of the child.
    pub env: Vec<(OsString, OsString)>,
    pub folder: PathBuf,
    /// Where Codex keeps its session logs.
    pub codex_home: PathBuf,
}

fn find(folders: &[PathBuf], harness: Harness) -> Option<PathBuf> {
    let names: &[&str] = match harness {
        Harness::Claude => &["claude"],
        Harness::Codex => &["codex"],
        Harness::CommandCode => &["command-code", "cmd"],
        Harness::Address => &[],
    };
    names.iter().find_map(|name| {
        folders.iter().map(|folder| folder.join(name)).find(|file| {
            file.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// A path as typed: full, or starting with `~/`.
pub(crate) fn expand(typed: &str, home: &Path) -> Option<PathBuf> {
    match typed.strip_prefix('~') {
        Some("") => Some(home.to_owned()),
        Some(rest) if rest.starts_with('/') => Some(home.join(rest.trim_start_matches('/'))),
        _ if Path::new(typed).is_absolute() => Some(typed.into()),
        _ => None,
    }
}

/// The token in `file`. Errors name the path as typed, never the content.
fn read_token(file: &str, home: &Path) -> Result<String, String> {
    let bad = |what: &str| format!("The token file at {file} {what}.");
    let path = expand(file, home).ok_or_else(|| bad("needs a full path, or one starting ~/"))?;
    // Only a file: reading anything else could wait for ever.
    if !path.metadata().is_ok_and(|m| m.is_file()) {
        return Err(bad("is missing"));
    }
    let mut token = String::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(64 * 1024).read_to_string(&mut token))
        .map_err(|_| bad("cannot be read"))?;
    let token = token.trim();
    if token.is_empty() || token.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(bad("should hold only the token"));
    }
    Ok(token.to_owned())
}

/// A value that goes on the command line must not read as a flag.
pub(crate) fn usable(value: &str) -> bool {
    !value.is_empty() && !value.starts_with('-') && !value.contains(char::is_whitespace)
}

fn arguments(request: &RunRequest) -> Vec<OsString> {
    let session = request.session.as_deref();
    let model = request.model.as_deref();
    let mut args: Vec<&str> = Vec::new();
    match request.profile.harness {
        Harness::Claude => {
            args.extend([
                "-p",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                "--dangerously-skip-permissions",
            ]);
            args.extend(model.iter().flat_map(|m| ["--model", m]));
            args.extend(session.iter().flat_map(|s| ["--resume", s]));
        }
        Harness::Codex => {
            args.push("exec");
            args.extend(session.map(|_| "resume"));
            args.extend([
                "--json",
                "--dangerously-bypass-approvals-and-sandbox",
                "--skip-git-repo-check",
            ]);
            args.extend(model.iter().flat_map(|m| ["-m", m]));
            args.extend(session);
            // Read the prompt from standard input.
            args.push("-");
        }
        // With `-p` and no query it reads the prompt from standard input.
        Harness::CommandCode => {
            args.extend([
                "-p",
                "--output-format",
                "json",
                "--yolo",
                "--skip-onboarding",
                "--no-auto-update",
            ]);
            args.extend(model.iter().flat_map(|m| ["--model", m]));
            args.extend(session.iter().flat_map(|s| ["--session", s]));
        }
        Harness::Address => {}
    }
    args.into_iter().map(Into::into).collect()
}

/// As [`call`], for a tool kept open: what it is asked goes in as it speaks.
pub(crate) fn live_call(config: &Config, request: &RunRequest) -> Result<Call, String> {
    let mut call = call(config, request)?;
    let mut args: Vec<&str> = Vec::new();
    match request.profile.harness {
        Harness::Claude => {
            args.extend([
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                "--dangerously-skip-permissions",
                "--permission-prompt-tool",
                "stdio",
                "--replay-user-messages",
            ]);
            args.extend(request.model.iter().flat_map(|m| ["--model", m]));
            args.extend(request.session.iter().flat_map(|s| ["--resume", s]));
        }
        Harness::Codex => args.push("app-server"),
        Harness::CommandCode => args.extend(["acp", "--yolo"]),
        Harness::Address => {}
    }
    call.args = args.into_iter().map(Into::into).collect();
    Ok(call)
}

pub(crate) fn call(config: &Config, request: &RunRequest) -> Result<Call, String> {
    let profile = &request.profile;
    let harness = profile.harness;
    if harness == Harness::Address {
        return Err("An own AI address is not a harness.".into());
    }
    if request.prompt.trim().is_empty() {
        return Err("There is nothing to ask.".into());
    }
    if request.session.as_deref().is_some_and(|s| !usable(s)) {
        return Err("The session id is not usable.".into());
    }
    if request.model.as_deref().is_some_and(|m| !usable(m)) {
        return Err("The model name is not usable.".into());
    }
    let folder = PathBuf::from(&request.folder);
    if !folder.is_dir() {
        return Err("The work folder is missing.".into());
    }
    let account_folder = match &profile.home {
        None => None,
        Some(_) if harness == Harness::CommandCode => {
            return Err(
                "Command Code has no separate account folder. Give the profile an API key.".into(),
            );
        }
        Some(typed) => Some(
            expand(typed, &config.home)
                .filter(|path| path.is_dir())
                .ok_or_else(|| format!("The account folder {typed} is missing."))?,
        ),
    };
    // What cannot be honoured is refused: never another account than the one asked for.
    let token = match (&profile.token_file, harness) {
        (None, _) => None,
        (Some(file), Harness::Claude) => Some(read_token(file, &config.home)?),
        (Some(_), _) => return Err("Only Claude takes a token file.".into()),
    };
    let key = match (&profile.key, harness) {
        (None, _) => None,
        (Some(key), Harness::CommandCode) => Some(key.trim()),
        (Some(_), _) => return Err(format!("{} takes no API key here.", name(harness))),
    };

    let shell = config.shell();
    let folders = &shell.search_path;
    let program = find(folders, harness)
        .ok_or_else(|| format!("{} is not installed here.", name(harness)))?;

    let own = token.is_some() || account_folder.is_some();
    let beats = |variable: &str| {
        own && match harness {
            Harness::Claude => chooses_claude_account(variable),
            Harness::Codex => ACCOUNT_CODEX.contains(&variable),
            _ => false,
        }
    };
    let mut env: Vec<(OsString, OsString)> = shell
        .environment
        .iter()
        .filter(|(variable, _)| {
            let name = variable.to_string_lossy();
            !(name == "PATH" || ACCOUNT.contains(&&*name) || beats(&name))
        })
        .cloned()
        .collect();
    // Tools written as Node scripts need the `PATH` they were found on.
    if let Ok(path) = std::env::join_paths(folders) {
        env.push(("PATH".into(), path));
    }
    if let Some(folder) = &account_folder {
        let name = if harness == Harness::Codex {
            "CODEX_HOME"
        } else {
            "CLAUDE_CONFIG_DIR"
        };
        env.push((name.into(), folder.into()));
    }
    if let Some(token) = token {
        env.push(("CLAUDE_CODE_OAUTH_TOKEN".into(), token.into()));
    }
    if let Some(key) = key {
        env.push(("COMMAND_CODE_API_KEY".into(), key.into()));
    }
    let codex_home = env
        .iter()
        .find(|(name, _)| name == "CODEX_HOME")
        .map_or_else(|| config.home.join(".codex"), |(_, value)| value.into());

    Ok(Call {
        program,
        args: arguments(request),
        env,
        folder,
        codex_home,
    })
}
