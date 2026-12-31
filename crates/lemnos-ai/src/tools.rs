//! The three command-line tools: how each is called, asked whether it is signed in, and read.

use std::ffi::OsString;
use std::fs::Permissions;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use lemnos_core::{
    AiAbout, AiAccess, AiAnswer, AiBounds, AiFound, AiListener, AiReport, AiRequest, AiStop,
    AiTool, AiUsage, AppError,
};

use lemnos_harness::chooses_claude_account;

use crate::Config;
use crate::error::Failure;
use crate::prices;
use crate::process::{self, Ended, Lines, Spec};
use crate::transcript::{self, Heard, Transcript};

const ALL: [AiTool; 3] = [AiTool::Claude, AiTool::Codex, AiTool::CommandCode];

/// Set inside a Claude Code session; a tool that inherits them behaves as part of it.
const SESSION_MARKERS: [&str; 16] = [
    "AI_AGENT",
    "CLAUDECODE",
    "CLAUDE_AGENT_SDK_VERSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ACCESS_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SSE_PORT",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "CLAUDE_EFFORT",
    "CLAUDE_PID",
];

const fn name(tool: AiTool) -> &'static str {
    match tool {
        AiTool::Claude => "Claude",
        AiTool::Codex => "Codex",
        AiTool::CommandCode => "Command Code",
    }
}

const fn program(tool: AiTool) -> &'static str {
    match tool {
        AiTool::Claude => "claude",
        AiTool::Codex => "codex",
        AiTool::CommandCode => "cmd",
    }
}

const fn login(tool: AiTool) -> &'static str {
    match tool {
        AiTool::Claude => "claude auth login",
        AiTool::Codex => "codex login",
        AiTool::CommandCode => "cmd login",
    }
}

const fn update(tool: AiTool) -> &'static str {
    match tool {
        AiTool::Claude => "claude update",
        AiTool::Codex => "codex update",
        AiTool::CommandCode => "cmd update",
    }
}

/// The flags that decide what a tool may do, for each level a module can ask for.
/// Text written by someone else is only answered, so that it cannot steer a tool into acting.
/// This is the one place to change.
///
/// What [`AiAccess::Answer`] gives each tool was checked against the real programs with
/// `tests/access.rs`: run it again when one of them changes.
const fn access(tool: AiTool, level: AiAccess) -> &'static [&'static str] {
    match (tool, level) {
        (AiTool::Claude, AiAccess::Full) => &["--permission-mode", "bypassPermissions"],
        // Not `--bare`, which skips the keychain and with it the sign-in.
        (AiTool::Claude, AiAccess::Answer) => &[
            "--tools",
            "",
            "--strict-mcp-config",
            "--safe-mode",
            "--disable-slash-commands",
            "--no-chrome",
            "--permission-mode",
            "dontAsk",
        ],
        (AiTool::Codex, AiAccess::Full) => &["--dangerously-bypass-approvals-and-sandbox"],
        // The sandbox still lets commands read any file, so there must be no commands either.
        (AiTool::Codex, AiAccess::Answer) => &[
            "--sandbox",
            "read-only",
            "--ignore-user-config",
            "--ignore-rules",
            "-c",
            "web_search=\"disabled\"",
            "-c",
            "features.shell_tool=false",
            "-c",
            "features.unified_exec=false",
            "-c",
            "features.view_image=false",
            "-c",
            "features.apps=false",
            "-c",
            "features.plugins=false",
            "-c",
            "features.hooks=false",
            "-c",
            "features.multi_agent=false",
            "-c",
            "features.browser_use=false",
            "-c",
            "features.browser_use_external=false",
            "-c",
            "features.in_app_browser=false",
            "-c",
            "features.computer_use=false",
            "-c",
            "features.image_generation=false",
            "-c",
            "features.code_mode_host=false",
        ],
        (AiTool::CommandCode, AiAccess::Full) => &["--yolo"],
        // Without `--yolo`, which alone lets it write and run commands. It still loads the user's
        // MCP servers, so [`DENY_ALL`] stands beside this.
        (AiTool::CommandCode, AiAccess::Answer) => &[
            "--permission-mode",
            "dont-ask",
            "--no-skills",
            "--no-plugins",
            "--safe-mode",
        ],
    }
}

/// The settings Command Code finds in the folder it only answers in. A denial beats every other
/// rule; the names are there beside `*` in case a version does not take that.
const DENY_ALL: &str = r#"{"permissions":{"deny":["*","Read","Shell","Edit","Write","WebFetch","WebSearch","mcp__*"]}}"#;

fn deny_all(folder: &Path) -> std::io::Result<()> {
    let settings = folder.join(".commandcode");
    std::fs::create_dir(&settings)?;
    std::fs::write(settings.join("settings.json"), DENY_ALL)
}

/// Claude reads a file named as `@path` in what it is given, with no tool taking part. These switch
/// that off; [`without_mentions`] does not rely on them.
const NO_MENTIONS: [&str; 2] = [
    "CLAUDE_CODE_DISABLE_ATTACHMENTS",
    "CLAUDE_CODE_DISABLE_FILE_MENTIONS",
];

/// What Claude gets instead of the user's own setup when a request has bounds: none of their
/// instructions, settings, hooks, plugins or MCP servers, and only the tools named.
const BOUNDED: [&str; 4] = [
    "--strict-mcp-config",
    "--disable-slash-commands",
    "--setting-sources",
    "",
];

/// The settings of a bounded run.
fn bounded_settings(bounds: &AiBounds) -> String {
    serde_json::json!({
        "permissions": { "deny": bounds.blocked },
        // The built-in plugin refuses any command that holds the user's email address, which
        // filling a form needs. The other would load an `AGENTS.md` near the folder.
        "enabledPlugins": {
            "cc-plugin-privacy@builtin": false,
            "cc-plugin-agents-md@builtin": false,
        },
    })
    .to_string()
}

/// `text` with a word joiner, which cannot be seen, after each `@` that could start a mention: no
/// file has a name that begins with it. Addresses such as `ada@example.com` are left alone.
fn without_mentions(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    let mut before = None::<char>;
    for letter in text.chars() {
        safe.push(letter);
        if letter == '@' && !before.is_some_and(char::is_alphanumeric) {
            safe.push('\u{2060}');
        }
        before = Some(letter);
    }
    safe
}

pub(crate) fn find(path: &[PathBuf], tool: AiTool) -> Option<PathBuf> {
    path.iter()
        .map(|folder| folder.join(program(tool)))
        .find(|file| {
            file.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// The inherited variables, without session markers, and with the `PATH` the tool was found on,
/// which tools written as Node scripts need.
fn environment(config: &Config, path: &[PathBuf]) -> Vec<(OsString, OsString)> {
    // What the login shell was asked with had no session's variables, so what it says is the
    // user's own.
    let merged = config.merged.get();
    let mut variables: Vec<_> = merged
        .unwrap_or(&config.environment)
        .iter()
        .filter(|(name, _)| {
            name != "PATH" && (merged.is_some() || !SESSION_MARKERS.iter().any(|m| name == m))
        })
        .cloned()
        .collect();
    if let Ok(joined) = std::env::join_paths(path) {
        variables.push(("PATH".into(), joined));
    }
    variables
}

/// What a tool is given to list what one account has: as a run of that account would have it,
/// without a surrounding session's variables or another account's. None when the account's
/// folder or token cannot be used.
pub(crate) fn account_environment(
    config: &Config,
    path: &[PathBuf],
    tool: AiTool,
    token_file: Option<&str>,
    config_folder: Option<&str>,
) -> Option<Vec<(OsString, OsString)>> {
    let mut env = environment(config, path);
    env.retain(|(name, _)| {
        let name = name.to_string_lossy();
        !((config.merged.get().is_none() && lemnos_harness::session_variable(&name))
            || ["CODEX_HOME", "COMMAND_CODE_API_KEY"].contains(&&*name))
    });
    if let Some(typed) = config_folder {
        let account = expand(typed, &config.home).filter(|f| f.is_dir())?;
        use_folder(&mut env, tool, &account);
    }
    if let Some(file) = token_file.filter(|_| tool == AiTool::Claude) {
        let token = read_token(file, &config.home).ok()?;
        leave_to_the_token(&mut env, config_folder.is_some());
        env.push(("CLAUDE_CODE_OAUTH_TOKEN".into(), token.into()));
    }
    Some(env)
}

/// The token in `file`, or what is wrong with it. Names the path as typed, never the content.
pub(crate) fn read_token(file: &str, home: &Path) -> Result<String, String> {
    let path = match file.strip_prefix('~') {
        Some("") => home.to_owned(),
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ if Path::new(file).is_absolute() => PathBuf::from(file),
        _ => return Err("Give the token file's full path, or one starting with ~/.".into()),
    };
    let missing = || {
        format!("There is no token file at {file}. Put the token in that file, or change the path.")
    };
    let unreadable = || format!("The token file at {file} cannot be read. Check its permissions.");
    let metadata = path.metadata().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            missing()
        } else {
            unreadable()
        }
    })?;
    // Only a file: reading anything else could wait for ever.
    if !metadata.is_file() {
        return Err(format!(
            "{file} is not a file. Choose the file that holds the token."
        ));
    }
    let mut token = String::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(64 * 1024).read_to_string(&mut token))
        .map_err(|_| unreadable())?;
    let token = token.trim();
    if token.is_empty() {
        return Err(format!(
            "The token file at {file} is empty. Put the token in it."
        ));
    }
    if token.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(format!("The file at {file} should hold only the token."));
    }
    Ok(token.to_owned())
}

/// A path as typed: full, or starting with `~/`.
pub(crate) fn expand(typed: &str, home: &Path) -> Option<PathBuf> {
    match typed.strip_prefix('~') {
        Some("") => Some(home.to_owned()),
        Some(rest) if rest.starts_with('/') => Some(home.join(rest.trim_start_matches('/'))),
        _ => Path::new(typed).is_absolute().then(|| typed.into()),
    }
}

/// Takes out what Claude would use instead of a token, keeping the settings folder that was
/// chosen with it.
fn leave_to_the_token(env: &mut Vec<(OsString, OsString)>, own_folder: bool) {
    env.retain(|(name, _)| {
        let name = name.to_string_lossy();
        (own_folder && name == "CLAUDE_CONFIG_DIR") || !chooses_claude_account(&name)
    });
}

/// Points a tool at another account's settings folder, so that nothing inherited chooses another.
fn use_folder(env: &mut Vec<(OsString, OsString)>, tool: AiTool, folder: &Path) {
    let variable = if tool == AiTool::Codex {
        "CODEX_HOME"
    } else {
        "CLAUDE_CONFIG_DIR"
    };
    env.retain(|(name, _)| {
        let name = name.to_string_lossy();
        name != variable
            && name != "CLAUDE_CODE_OAUTH_TOKEN"
            && match tool {
                AiTool::Codex => !["CODEX_API_KEY", "OPENAI_API_KEY"].contains(&&*name),
                _ => !chooses_claude_account(&name),
            }
    });
    env.push((variable.into(), folder.into()));
}

pub(crate) struct Call<'a> {
    pub tool: AiTool,
    pub model: Option<String>,
    pub token_file: Option<&'a str>,
    pub config_folder: Option<&'a str>,
    pub request: &'a AiRequest,
    pub stop: &'a AiStop,
}

/// A private file a tool reads instead of taking the text on its command line.
fn private_file(content: &str) -> std::io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::NamedTempFile::new()?;
    std::io::Write::write_all(&mut file, content.as_bytes())?;
    Ok(file)
}

/// A folder only the user can open, removed when this is dropped.
fn empty_folder() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix("lemnos-ai-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
}

/// How a tool is started for one request.
struct Invocation {
    args: Vec<OsString>,
    /// For standard input: the prompt is never an argument, where any process could read it.
    input: String,
    /// Files named in `args`, removed when this is dropped.
    files: Vec<tempfile::NamedTempFile>,
}

fn invocation(call: &Call<'_>, folder: &Path) -> std::io::Result<Invocation> {
    let request = call.request;
    let flags: &[&str] = match call.tool {
        AiTool::Claude => &[
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
        ],
        AiTool::Codex => &["exec", "--json", "--ephemeral", "--skip-git-repo-check"],
        AiTool::CommandCode => &[
            "-p",
            "--output-format",
            "json",
            "--no-session",
            "--skip-onboarding",
            "--no-auto-update",
        ],
    };
    let mut args: Vec<OsString> = flags
        .iter()
        .chain(access(call.tool, request.access))
        .map(Into::into)
        .collect();
    if let Some(model) = &call.model {
        args.extend(["--model".into(), model.into()]);
    }

    let mut files = Vec::new();
    let mut input = Vec::new();
    let instructions = request.instructions.trim();
    match call.tool {
        AiTool::Claude => {
            if let Some(bounds) = &request.bounds {
                args.extend(["--tools".into(), bounds.tools.join(",").into()]);
                args.extend(BOUNDED.map(OsString::from));
                let file = private_file(&bounded_settings(bounds))?;
                args.extend(["--settings".into(), file.path().into()]);
                files.push(file);
            }
            // What each message used, as it grows: only of use to someone who listens.
            if request.listener.is_some() {
                args.push("--include-partial-messages".into());
            }
            // Added to Claude's own system prompt, not in place of it: with full access it needs
            // what that says about using its tools, and the other two keep theirs too.
            if !instructions.is_empty() {
                let file = private_file(instructions)?;
                args.extend(["--append-system-prompt-file".into(), file.path().into()]);
                files.push(file);
            }
            if let Some(schema) = &request.schema {
                args.extend(["--json-schema".into(), schema.to_string().into()]);
            }
        }
        AiTool::Codex => {
            args.extend(["-C".into(), folder.into()]);
            if let Some(schema) = &request.schema {
                let file = private_file(&schema.to_string())?;
                args.extend(["--output-schema".into(), file.path().into()]);
                files.push(file);
            }
            // Read the prompt from standard input.
            args.push("-".into());
            input.push(instructions.to_owned());
        }
        // With `-p` and no query, `cmd` reads the prompt from standard input.
        AiTool::CommandCode => {
            input.push(instructions.to_owned());
            input.extend(request.schema.as_ref().map(transcript::ask_for_json));
        }
    }
    input.push(request.prompt.clone());
    input.retain(|part| !part.is_empty());
    let mut input = input.join("\n\n");
    if call.tool == AiTool::Claude && request.access == AiAccess::Answer {
        input = without_mentions(&input);
    }
    Ok(Invocation { args, input, files })
}

/// Why there is no answer, and the exit code if the tool got as far as leaving.
type Unanswered = (Failure, Option<i32>);

/// Hands a run's words and running total to its listener on a thread of their own, so that
/// reading what the tool prints never waits for whoever listens.
struct Ear {
    words: mpsc::Sender<Heard>,
    heard: mpsc::Receiver<()>,
}

/// How long the listener is waited for once the tool has left.
const HEARD: Duration = Duration::from_millis(500);

impl Ear {
    fn open(listener: AiListener) -> Self {
        let (words, said) = mpsc::channel();
        let (done, heard) = mpsc::channel();
        thread::spawn(move || {
            for said in said {
                match said {
                    Heard::Words(words) => listener.hear(&words),
                    Heard::Usage(usage) => listener.hear_usage(&usage),
                }
            }
            let _ = done.send(());
        });
        Self { words, heard }
    }

    /// Lets the last words be heard before the answer, unless the listener is slow.
    fn close(self) {
        drop(self.words);
        let _ = self.heard.recv_timeout(HEARD);
    }
}

pub(crate) fn run(
    config: &Config,
    path: &[PathBuf],
    call: &Call<'_>,
    report: &mut AiReport,
) -> Result<AiAnswer, AppError> {
    let tool = call.tool;
    asked(config, path, call, report).map_err(|(failure, code)| {
        report.failure = Some(failure.kind());
        report.code = code;
        let details = code.map(|code| format!("exit code {code}"));
        failure.error(name(tool), login(tool), details)
    })
}

fn asked(
    config: &Config,
    path: &[PathBuf],
    call: &Call<'_>,
    report: &mut AiReport,
) -> Result<AiAnswer, Unanswered> {
    let tool = call.tool;
    let fail = |failure: Failure| (failure, None);
    let request = call.request;
    let deadline = Instant::now() + request.time_limit;
    if request.bounds.is_some() && tool != AiTool::Claude {
        return Err(fail(Failure::CannotBeBounded));
    }
    let program = find(path, tool).ok_or_else(|| fail(Failure::NotInstalled))?;
    // To only answer, a tool gets an empty folder of its own, never one that holds anything.
    let empty = match request.access {
        AiAccess::Answer => Some(empty_folder().map_err(|_| fail(Failure::Folder))?),
        AiAccess::Full => None,
    };
    let folder = match &empty {
        Some(empty) => empty.path().to_owned(),
        None => request.folder.clone().unwrap_or_else(std::env::temp_dir),
    };
    if !folder.is_dir() {
        return Err(fail(Failure::Folder));
    }
    if tool == AiTool::CommandCode && request.access == AiAccess::Answer {
        deny_all(&folder).map_err(|_| fail(Failure::Folder))?;
    }
    let mut env = environment(config, path);
    if tool == AiTool::Claude && request.access == AiAccess::Answer {
        env.extend(NO_MENTIONS.map(|name| (name.into(), "1".into())));
    }
    // What it would remember of the user's other work belongs to their own setup too.
    if tool == AiTool::Claude && request.bounds.is_some() {
        env.push(("CLAUDE_CODE_DISABLE_AUTO_MEMORY".into(), "1".into()));
    }
    if let Some(typed) = call.config_folder {
        let account = expand(typed, &config.home)
            .filter(|f| f.is_dir())
            .ok_or_else(|| fail(Failure::Folder))?;
        use_folder(&mut env, tool, &account);
    }
    let token_file = call.token_file.filter(|_| tool == AiTool::Claude);
    if let Some(file) = token_file {
        let token =
            read_token(file, &config.home).map_err(|message| fail(Failure::TokenFile(message)))?;
        leave_to_the_token(&mut env, call.config_folder.is_some());
        env.push(("CLAUDE_CODE_OAUTH_TOKEN".into(), token.into()));
    }

    let not_started = |_: std::io::Error| fail(Failure::Crashed);
    let Invocation { args, input, files } = invocation(call, &folder).map_err(not_started)?;

    if call.stop.stopped() {
        return Err(fail(Failure::Stopped));
    }
    let spec = Spec {
        program,
        args,
        env: &env,
        folder: Some(folder),
        input,
        hold_input: false,
    };
    let mut transcript = Transcript::of(tool);
    let ear = request.listener.clone().map(Ear::open);
    transcript.ear = ear.as_ref().map(|ear| ear.words.clone());
    let finished = process::run(spec, transcript, deadline, call.stop, config.kill_grace)
        .map_err(not_started)?;
    drop(files);

    // Also of a run that was cut short.
    let mut said = finished.out;
    said.ear = None;
    if let Some(ear) = ear {
        ear.close();
    }
    report.version.clone_from(&said.version);
    report.model.clone_from(&said.model);
    report.first_output = said.first_output;
    if let Some(usage) = &mut said.usage {
        let model = said.model.as_deref().or(call.model.as_deref());
        price(usage, model, said.began);
    }
    // A run that was cut short never says its bill: what it streamed tells about what it was.
    report.usage = said.usage.clone().or_else(|| said.estimate());

    let code = match finished.ended {
        Ended::Stopped => return Err(fail(Failure::Stopped)),
        Ended::TimedOut => return Err(fail(Failure::TimedOut)),
        Ended::Exited(code) => code,
    };
    answer(said, request).map_err(|(said, unreadable)| {
        let failure = cause(tool, code, &said, &finished.stderr).unwrap_or(
            if unreadable || code == Some(0) {
                Failure::Unreadable
            } else {
                Failure::Crashed
            },
        );
        let failure = match (failure, token_file) {
            (Failure::SignedOut, Some(file)) => Failure::TokenRefused(file.to_owned()),
            (Failure::UnknownModel, _) if call.model.is_none() => Failure::OwnModel,
            (failure, _) => failure,
        };
        (failure, code)
    })
}

/// Works out what a run cost from its tokens, if the tool did not say and the model has a price.
fn price(usage: &mut AiUsage, model: Option<&str>, began: SystemTime) {
    let (None, Some(model), Some(all), Some(output)) =
        (usage.usd, model, usage.input_tokens, usage.output_tokens)
    else {
        return;
    };
    let cache_read = usage.cache_read_tokens.unwrap_or(0);
    let written = usage.cache_write_tokens.unwrap_or(0);
    let counts = prices::Counts {
        input: usage
            .fresh_input_tokens
            .unwrap_or_else(|| all.saturating_sub(cache_read + written)),
        cache_read,
        write_short: written,
        write_long: 0,
        output,
    };
    usage.usd = prices::run_usd(model, counts, began);
    usage.estimated = usage.usd.is_some();
}

/// The answer, or the transcript and whether it claimed to succeed.
fn answer(said: Transcript, request: &AiRequest) -> Result<AiAnswer, (Box<Transcript>, bool)> {
    if !said.done || said.failed {
        return Err((Box::new(said), false));
    }
    let text = said.text.clone().unwrap_or_default();
    let value = match &request.schema {
        None => None,
        Some(_) => said.value.clone().or_else(|| transcript::json(&text)),
    };
    let missing = match &request.schema {
        None => text.trim().is_empty(),
        Some(_) => value.is_none(),
    };
    if missing {
        return Err((Box::new(said), true));
    }
    let text = match &value {
        Some(value) if text.trim().is_empty() => value.to_string(),
        _ => text,
    };
    Ok(AiAnswer {
        record: None,
        text,
        value,
        usage: said.usage,
    })
}

/// Why it failed, from what the tool said, how it left and what it wrote to standard error.
fn cause(tool: AiTool, code: Option<i32>, said: &Transcript, stderr: &str) -> Option<Failure> {
    if said.done && !said.failed {
        return None;
    }
    // Command Code's documented exit codes.
    let by_code = match (tool, code) {
        (AiTool::CommandCode, Some(3)) => Some(Failure::SignedOut),
        (AiTool::CommandCode, Some(5 | 10)) => Some(Failure::UsageLimit),
        (AiTool::CommandCode, Some(6)) => Some(Failure::Unreachable),
        (AiTool::CommandCode, Some(7)) => Some(Failure::ServiceProblem),
        _ => None,
    };
    // Before anything else: the same words can look like a refused model or sign-in.
    let old = |text: &str| {
        let text = text.to_ascii_lowercase();
        text.contains("version") && text.contains("no longer supported")
    };
    if old(&said.errors) || old(stderr) {
        return Some(Failure::OutOfDate(update(tool)));
    }
    said.cause
        .clone()
        .or(by_code)
        .or_else(|| Failure::from_words(&said.errors))
        .or_else(|| Failure::from_words(stderr).filter(|_| code != Some(0)))
}

/// Everything a status command printed.
#[derive(Default)]
struct All(String);

impl Lines for All {
    fn line(&mut self, line: &str) {
        if self.0.len() < 64 * 1024 {
            self.0.push_str(line);
            self.0.push('\n');
        }
    }
}

/// What a command of the tool's own printed, if it left well.
fn printed(
    config: &Config,
    env: &[(OsString, OsString)],
    program: PathBuf,
    args: &[&str],
) -> Option<String> {
    let spec = Spec {
        program,
        args: args.iter().map(Into::into).collect(),
        env,
        folder: Some(config.home.clone()).filter(|home| home.is_dir()),
        input: String::new(),
        hold_input: false,
    };
    let deadline = Instant::now() + config.probe_timeout;
    let grace = config.kill_grace.min(Duration::from_millis(500));
    let finished = process::run(spec, All::default(), deadline, &AiStop::default(), grace).ok()?;
    matches!(finished.ended, Ended::Exited(Some(0))).then_some(finished.out.0)
}

/// Codex's catalogue, without the models it keeps out of its own list.
fn codex_models(printed: &str) -> Vec<String> {
    let catalogue = transcript::json(printed).unwrap_or_default();
    catalogue["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|model| model["visibility"] == "list")
        .filter_map(|model| model["slug"].as_str().map(str::to_owned))
        .collect()
}

/// Command Code lists a model a line, its name and then what it is, apart by two spaces or more.
fn command_code_models(printed: &str) -> Vec<String> {
    printed
        .lines()
        // What follows the list is help.
        .take_while(|line| !line.starts_with("Pass "))
        .filter_map(|line| line.split_once("  "))
        .filter(|(name, about)| {
            !name.is_empty()
                && !name.contains(char::is_whitespace)
                && !name.starts_with('-')
                && !about.trim().is_empty()
        })
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// Who the tool says is signed in, and the models it lists. Claude alone says the first, in its
/// status; no credential is read. A token file's account it cannot name.
pub(crate) fn about(
    config: &Config,
    path: &[PathBuf],
    tool: AiTool,
    token: bool,
    folder: Option<&str>,
) -> AiAbout {
    let mut about = AiAbout::default();
    let Some(program) = find(path, tool) else {
        return about;
    };
    let mut env = environment(config, path);
    if let Some(typed) = folder {
        match expand(typed, &config.home).filter(|f| f.is_dir()) {
            Some(folder) => use_folder(&mut env, tool, &folder),
            None => return about,
        }
    }
    match tool {
        AiTool::Claude if !token => {
            about.account = printed(config, &env, program, &["auth", "status"])
                .and_then(|p| transcript::json(&p))
                .and_then(|status| status["email"].as_str().map(str::to_owned));
        }
        AiTool::Claude => {}
        AiTool::Codex => {
            about.models = printed(config, &env, program, &["debug", "models"])
                .map(|p| codex_models(&p))
                .unwrap_or_default();
        }
        AiTool::CommandCode => {
            about.models = printed(config, &env, program, &["--list-models"])
                .map(|p| command_code_models(&p))
                .unwrap_or_default();
        }
    }
    about
}

/// Whether a tool is signed in, from its status command; none when it cannot tell. What the
/// command prints names the account, so it goes no further than this.
fn signed_in(config: &Config, path: &[PathBuf], tool: AiTool, program: PathBuf) -> Option<bool> {
    let args: &[&str] = match tool {
        AiTool::Claude => &["auth", "status"],
        AiTool::Codex => &["login", "status"],
        AiTool::CommandCode => &["status", "--json"],
    };
    let env = environment(config, path);
    let spec = Spec {
        program,
        args: args.iter().map(Into::into).collect(),
        env: &env,
        folder: Some(config.home.clone()).filter(|home| home.is_dir()),
        input: String::new(),
        hold_input: false,
    };
    let deadline = Instant::now() + config.probe_timeout;
    let grace = config.kill_grace.min(std::time::Duration::from_millis(500));
    let finished = process::run(spec, All::default(), deadline, &AiStop::default(), grace).ok()?;
    let Ended::Exited(code) = finished.ended else {
        return None;
    };
    let printed = finished.out.0;
    match tool {
        AiTool::Claude => transcript::json(&printed)?["loggedIn"].as_bool(),
        AiTool::Codex => {
            let words = format!("{printed}{}", finished.stderr).to_ascii_lowercase();
            if words.contains("not logged in") {
                Some(false)
            } else {
                (code == Some(0) && words.contains("logged in")).then_some(true)
            }
        }
        AiTool::CommandCode => {
            let status = transcript::json(&printed)?;
            // A check that failed says nothing about the sign-in.
            status["error"]
                .is_null()
                .then(|| status["authenticated"].as_bool())
                .flatten()
        }
    }
}

/// The installed tools, each asked at the same time as the others.
pub(crate) fn found(config: &Config, path: &[PathBuf]) -> Vec<AiFound> {
    thread::scope(|scope| {
        let asked: Vec<_> = ALL
            .into_iter()
            .filter_map(|tool| {
                let program = find(path, tool)?;
                Some((
                    tool,
                    scope.spawn(move || signed_in(config, path, tool, program)),
                ))
            })
            .collect();
        asked
            .into_iter()
            .map(|(tool, answer)| AiFound {
                tool,
                signed_in: answer.join().ok().flatten(),
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_models_the_tools_list_are_read() {
        let codex = r#"{"models":[{"slug":"sample-a","visibility":"list"},{"slug":"sample-b","visibility":"hide"}]}"#;
        assert_eq!(codex_models(codex), ["sample-a"]);
        let listed = "Available models  ·  2 models\n\nOpen Source\n\nsample/one      fast\nsample-two  slow (default)\n\nPass the full id:\nDocs:  https://example.com\n";
        assert_eq!(command_code_models(listed), ["sample/one", "sample-two"]);
    }
}
