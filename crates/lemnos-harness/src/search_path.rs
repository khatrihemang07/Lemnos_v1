//! Where the tools are. An app opened from the Dock does not have the shell's `PATH`, so it is
//! asked from the login shell, once.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use crate::Config;

/// Printed around the variables, to skip whatever startup files print.
const MARK: &str = "__lemnos_environment__";
/// The same words work in zsh, bash and fish, and `env` joins `PATH` with colons in all three.
const SCRIPT: &str = "echo __lemnos_environment__; /usr/bin/env; echo __lemnos_environment__";
const LIMIT: Duration = Duration::from_secs(10);

pub(crate) fn search_path(config: &Config) -> Vec<PathBuf> {
    let inherited = config
        .environment
        .iter()
        .find(|(name, _)| name == "PATH")
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let shell = from_shell(config).unwrap_or_default();
    let usual = [
        config.home.join(".local/bin"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
    ];
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in std::env::split_paths(&shell)
        .chain(std::env::split_paths(&inherited))
        .chain(usual)
    {
        if folder.is_absolute() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

fn from_shell(config: &Config) -> Option<String> {
    let shell = config
        .environment
        .iter()
        .find(|(name, value)| name == "SHELL" && !value.is_empty())
        .map(|(_, value)| PathBuf::from(value))
        .or_else(|| {
            nix::unistd::User::from_uid(nix::unistd::Uid::current())
                .ok()
                .flatten()
                .map(|user| user.shell)
        })?;
    // Interactive first, since many set the PATH there; then without, if that gives nothing.
    ["-ilc", "-lc"].into_iter().find_map(|flags| {
        let mut child = Command::new(&shell)
            .args([flags, SCRIPT])
            .env_clear()
            .envs(config.environment.iter().map(|(n, v)| (n, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .ok()?;
        let mut pipe = child.stdout.take()?;
        let (done, printed) = mpsc::channel();
        thread::spawn(move || {
            let mut out = Vec::new();
            let _ = pipe.read_to_end(&mut out);
            let _ = done.send(out);
        });
        let out = printed.recv_timeout(LIMIT).ok();
        // Not yet reaped, so the group id is still the shell's.
        if let Ok(group) = i32::try_from(child.id()) {
            let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        }
        let _ = child.wait();
        path_in(&String::from_utf8_lossy(&out?))
    })
}

fn path_in(printed: &str) -> Option<String> {
    printed
        .split(MARK)
        .nth(1)?
        .lines()
        .find_map(|line| line.strip_prefix("PATH="))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_taken_from_between_the_marks() {
        let printed = format!("PATH=/no\nhello {MARK}\nA=1\nPATH=/a:/b\n{MARK}\n");
        assert_eq!(path_in(&printed).as_deref(), Some("/a:/b"));
        assert_eq!(path_in("PATH=/no"), None);
    }
}
