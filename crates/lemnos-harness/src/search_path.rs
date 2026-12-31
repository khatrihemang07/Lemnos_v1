//! Where the tools are and what they inherit. An app opened from the Dock has neither the shell's
//! `PATH` nor its variables, so the login shell is asked for them, once. Their values are never
//! written anywhere.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

/// Printed around the variables, to skip whatever startup files print.
const MARK: &[u8] = b"__lemnos_environment__";
/// The same words work in zsh, bash and fish, which all join `PATH` with colons. NUL ends each
/// variable, so that one holding line ends stays whole.
const SCRIPT: &str = "echo __lemnos_environment__; /usr/bin/env -0; echo __lemnos_environment__";
/// How long the login shell may take, each of the two ways it is asked. One limit for whoever
/// asks first, since what it says is shared.
pub const SHELL_LIMIT: Duration = Duration::from_secs(10);
/// The most the shell may print.
const MOST: usize = 2 * 1024 * 1024;
/// The shell's own bookkeeping, what is kept apart, and what chooses another account of Codex
/// or Command Code.
const NOT_TAKEN: [&str; 8] = [
    "PATH",
    "PWD",
    "OLDPWD",
    "SHLVL",
    "_",
    "CODEX_HOME",
    "COMMAND_CODE_API_KEY",
    "COMMANDCODE_SESSION_ID",
];

/// Whether a variable of the app's own is one of a surrounding session, which neither the login
/// shell nor a tool may get. What the shell itself sets is the user's own.
#[must_use]
pub fn session_variable(name: &str) -> bool {
    name.starts_with("CLAUDE") || name == "AI_AGENT" || name == "COMMANDCODE_SESSION_ID"
}

/// Whether a variable would choose another account or provider of Claude than a profile's own.
#[must_use]
pub fn chooses_claude_account(name: &str) -> bool {
    name.starts_with("CLAUDE_CODE_USE_")
        || [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "ANTHROPIC_CUSTOM_HEADERS",
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
            "CLAUDE_CODE_OAUTH_REFRESH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
        ]
        .contains(&name)
}

/// `variables` without those of a surrounding session.
pub(crate) fn outside_a_session(variables: &[(OsString, OsString)]) -> Variables {
    variables
        .iter()
        .filter(|(name, _)| !session_variable(&name.to_string_lossy()))
        .cloned()
        .collect()
}

type Variables = Vec<(OsString, OsString)>;

/// What tools are found on and given.
#[derive(Debug, Clone, Default)]
pub struct LoginShell {
    /// Folders to look for tools in.
    pub search_path: Vec<PathBuf>,
    /// The inherited variables with the login shell's over them. `PATH` is the inherited one:
    /// use [`Self::search_path`].
    pub environment: Variables,
}

/// What was asked, and what it said.
type Asked = (PathBuf, Variables, Variables);

/// Asks `shell`, or the user's own, at most once while it answers. A shell that hangs or fails
/// is given up on after twice `limit`, leaving what was inherited.
pub fn login_shell(
    shell: Option<&Path>,
    inherited: &[(OsString, OsString)],
    home: &Path,
    limit: Duration,
) -> LoginShell {
    static ASKED: Mutex<Vec<Arc<Asked>>> = Mutex::new(Vec::new());
    let inherited = outside_a_session(inherited);
    let inherited = inherited.as_slice();
    let value = |variables: &[(OsString, OsString)], name: &str| {
        variables
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    let shell = shell
        .map(Path::to_owned)
        .or_else(|| {
            value(inherited, "SHELL")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| {
            nix::unistd::User::from_uid(nix::unistd::Uid::current())
                .ok()
                .flatten()
                .map(|user| user.shell)
        });
    let said = shell.and_then(|shell| {
        // Held while asking, so that two who want it at once ask once.
        let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = asked.iter().find(|a| a.0 == shell && a.1 == inherited) {
            return Some(found.2.clone());
        }
        // Interactive first, since many set their variables there; then without.
        let said = ["-ilc", "-lc"]
            .into_iter()
            .find_map(|flags| ask(&shell, flags, inherited, home, limit))?;
        asked.push(Arc::new((shell, inherited.to_vec(), said.clone())));
        Some(said)
    });
    let said = said.unwrap_or_default();

    let usual = [
        home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
    ];
    let mut search_path: Vec<PathBuf> = Vec::new();
    let paths = [value(&said, "PATH"), value(inherited, "PATH")];
    for folder in paths
        .iter()
        .flatten()
        .flat_map(|p| std::env::split_paths(p).collect::<Vec<_>>())
        .chain(usual)
    {
        if folder.is_absolute() && !search_path.contains(&folder) {
            search_path.push(folder);
        }
    }

    let mut environment = inherited.to_vec();
    for (name, value) in said {
        let text = name.to_string_lossy();
        if NOT_TAKEN.contains(&&*text) {
            continue;
        }
        environment.retain(|(n, _)| *n != name);
        environment.push((name, value));
    }
    LoginShell {
        search_path,
        environment,
    }
}

fn position(printed: &[u8], mark: &[u8]) -> Option<usize> {
    printed.windows(mark.len()).position(|w| w == mark)
}

/// The variables between the two marks, once both are there.
fn variables(printed: &[u8]) -> Option<Variables> {
    let start = position(printed, MARK)? + MARK.len();
    let inside = printed[start..].strip_prefix(b"\n")?;
    let inside = &inside[..position(inside, MARK)?];
    Some(
        inside
            .split(|b| *b == 0)
            .filter_map(|one| {
                let at = one.iter().position(|b| *b == b'=').filter(|at| *at > 0)?;
                Some((
                    OsString::from_vec(one[..at].to_vec()),
                    OsString::from_vec(one[at + 1..].to_vec()),
                ))
            })
            .collect(),
    )
}

fn ask(
    shell: &Path,
    flags: &str,
    inherited: &[(OsString, OsString)],
    home: &Path,
    limit: Duration,
) -> Option<Variables> {
    let mut command = Command::new(shell);
    command
        .args([flags, SCRIPT])
        .env_clear()
        .envs(inherited.iter().map(|(n, v)| (n, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    if home.is_dir() {
        command.current_dir(home);
    }
    let mut child = command.spawn().ok()?;
    let mut pipe = child.stdout.take()?;
    let (send, printed) = mpsc::channel();
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            if send.send(chunk[..read].to_vec()).is_err() {
                return;
            }
        }
    });
    // Done at the second mark: what startup files leave running may hold the pipe open.
    let end = Instant::now() + limit;
    let mut out = Vec::new();
    let mut said = None;
    while said.is_none() && out.len() < MOST {
        let Ok(more) = printed.recv_timeout(end.saturating_duration_since(Instant::now())) else {
            break;
        };
        out.extend(more);
        said = variables(&out);
    }
    // Not yet reaped, so the group id is still the shell's.
    if let Ok(group) = i32::try_from(child.id()) {
        let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
    }
    let _ = child.wait();
    said.filter(|said| !said.is_empty())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn variables_are_taken_whole_from_between_the_marks() {
        let printed = b"NO=1\0hi __lemnos_environment__\nA=two\nlines\0PATH=/a:/b\0__lemnos_environment__\nbye";
        let said = variables(printed).unwrap();
        assert_eq!(said[0], ("A".into(), "two\nlines".into()));
        assert_eq!(said[1], ("PATH".into(), "/a:/b".into()));
        assert_eq!(said.len(), 2);
        assert_eq!(variables(b"__lemnos_environment__\nA=1\0"), None);
    }

    fn shell(dir: &Path, body: &str) -> PathBuf {
        let shell = dir.join("shell");
        std::fs::write(&shell, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        shell
    }

    #[test]
    fn the_shells_variables_lie_over_the_inherited_ones_but_not_another_account() {
        let dir = tempfile::tempdir().unwrap();
        let shell = shell(
            dir.path(),
            "echo run >> \"$HOME/asked\"\necho __lemnos_environment__\n\
             printf 'A=new\\0B=b\\0CLAUDE_X=1\\0CODEX_HOME=/c\\0PATH=/from/shell\\0'\n\
             echo __lemnos_environment__",
        );
        let inherited: Variables = vec![
            ("HOME".into(), dir.path().into()),
            ("A".into(), "old".into()),
            ("PATH".into(), "/inherited".into()),
        ];
        let limit = Duration::from_secs(5);
        let found = login_shell(Some(&shell), &inherited, dir.path(), limit);
        let again = login_shell(Some(&shell), &inherited, dir.path(), limit);
        assert_eq!(found.environment, again.environment);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("asked")).unwrap(),
            "run\n"
        );
        let names: Vec<_> = found
            .environment
            .iter()
            .map(|(n, v)| format!("{}={}", n.to_string_lossy(), v.to_string_lossy()))
            .filter(|v| !v.starts_with("HOME="))
            .collect();
        assert_eq!(names, ["PATH=/inherited", "A=new", "B=b", "CLAUDE_X=1"]);
        assert_eq!(found.search_path[0], Path::new("/from/shell"));
        assert_eq!(found.search_path[1], Path::new("/inherited"));
    }

    #[test]
    fn a_shell_that_hangs_is_given_up_on() {
        let dir = tempfile::tempdir().unwrap();
        let shell = shell(dir.path(), "sleep 30");
        let began = Instant::now();
        let found = login_shell(Some(&shell), &[], dir.path(), Duration::from_millis(300));
        assert!(began.elapsed() < Duration::from_secs(5));
        assert!(found.environment.is_empty());
        assert!(found.search_path.contains(&"/usr/local/bin".into()));
    }
}
