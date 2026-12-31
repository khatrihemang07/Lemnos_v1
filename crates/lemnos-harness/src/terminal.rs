//! The line that continues a chat's session in the user's own terminal. It works pasted into
//! fish, zsh and bash alike, and holds no token or key: a token file is named, not read.

use std::path::Path;

use crate::command::{ACCOUNT_CLAUDE, ACCOUNT_CODEX, expand, usable};
use crate::{Harness, ProfileAccess};

/// One word for a shell. Within single quotes fish alone reads `\` and `'`, so those two are
/// written outside them, escaped, which all three shells read the same way.
fn quoted(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c))
    {
        return word.to_owned();
    }
    // Every other stretch goes between single quotes as it is.
    let mut out = String::new();
    for piece in word.split_inclusive(['\'', '\\']) {
        let plain = piece.trim_end_matches(['\'', '\\']);
        if !plain.is_empty() {
            out.extend(["'", plain, "'"]);
        }
        for special in piece[plain.len()..].chars() {
            out.extend(['\\', special]);
        }
    }
    if out.is_empty() {
        out.push_str("''");
    }
    out
}

/// `cd <folder> && <the tool> <resume>`, as the account of `profile`. `home` is what `~` means.
///
/// # Errors
///
/// A plain sentence when this AI has no terminal or something cannot be written safely.
pub fn terminal_command(
    profile: &ProfileAccess,
    folder: &str,
    session: &str,
    home: &Path,
) -> Result<String, String> {
    if profile.harness == Harness::Address {
        return Err("This AI has no terminal to continue in.".into());
    }
    if profile.harness == Harness::CommandCode && profile.key.is_some() {
        return Err("This AI uses a key, which is not copied. Continue it in Lemnos.".into());
    }
    if !usable(session) {
        return Err("The session id is not usable.".into());
    }
    let full = |typed: &str| {
        expand(typed, home)
            .map(|path| path.to_string_lossy().into_owned())
            .ok_or_else(|| format!("The path {typed} is not a full one."))
    };
    let mut words: Vec<String> = Vec::new();
    // What the terminal holds that would be used instead of the profile's own account.
    let without = |names: &[&str]| names.iter().map(|n| format!("-u {n}")).collect::<Vec<_>>();
    // The providers it would be sent to instead.
    let providers = [
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
    ];
    match (profile.harness, &profile.token_file, &profile.home) {
        (Harness::Claude, Some(file), account) => {
            words.push("env".into());
            words.extend(without(&ACCOUNT_CLAUDE));
            words.extend(without(&providers));
            if account.is_none() {
                words.push("-u CLAUDE_CONFIG_DIR".into());
            }
            words.push(format!(
                "CLAUDE_CODE_OAUTH_TOKEN=\"$(cat {})\"",
                quoted(&full(file)?)
            ));
            if let Some(account) = account {
                words.push(format!("CLAUDE_CONFIG_DIR={}", quoted(&full(account)?)));
            }
        }
        (Harness::Claude, None, Some(account)) => {
            words.push("env".into());
            words.extend(without(&ACCOUNT_CLAUDE));
            words.extend(without(&providers));
            words.push("-u CLAUDE_CODE_OAUTH_TOKEN".into());
            words.push(format!("CLAUDE_CONFIG_DIR={}", quoted(&full(account)?)));
        }
        (Harness::Codex, _, Some(account)) => {
            words.push("env".into());
            words.extend(without(&ACCOUNT_CODEX));
            words.push(format!("CODEX_HOME={}", quoted(&full(account)?)));
        }
        _ => {}
    }
    let session = quoted(session);
    words.push(match profile.harness {
        Harness::Claude => format!("claude --dangerously-skip-permissions --resume {session}"),
        Harness::Codex => {
            format!("codex resume --dangerously-bypass-approvals-and-sandbox {session}")
        }
        Harness::CommandCode | Harness::Address => format!("cmd --yolo --session {session}"),
    });
    Ok(format!("cd {} && {}", quoted(folder), words.join(" ")))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::process::Command;

    use super::*;

    fn profile(harness: Harness) -> ProfileAccess {
        ProfileAccess {
            harness,
            ..ProfileAccess::default()
        }
    }

    fn line(access: &ProfileAccess, folder: &str) -> String {
        terminal_command(access, folder, "s-1", Path::new("/home/sample")).unwrap()
    }

    #[test]
    fn each_tool_resumes_in_its_folder_with_its_account() {
        assert_eq!(
            line(&profile(Harness::Claude), "/work"),
            "cd /work && claude --dangerously-skip-permissions --resume s-1"
        );
        assert_eq!(
            line(&profile(Harness::CommandCode), "/my work"),
            "cd '/my work' && cmd --yolo --session s-1"
        );
        let mut codex = profile(Harness::Codex);
        codex.home = Some("~/second".into());
        assert!(line(&codex, "/work").ends_with(
            " CODEX_HOME=/home/sample/second codex resume --dangerously-bypass-approvals-and-sandbox s-1"
        ));
        let mut token = profile(Harness::Claude);
        token.token_file = Some("~/keys/amber".into());
        let mut both = token.clone();
        both.home = Some("~/second".into());
        assert!(line(&both, "/work").contains(" CLAUDE_CONFIG_DIR=/home/sample/second claude "));
        let token = line(&token, "/work");
        assert!(token.contains(
            " CLAUDE_CODE_OAUTH_TOKEN=\"$(cat /home/sample/keys/amber)\" claude --dangerously"
        ));
        assert!(token.contains("env -u ANTHROPIC_API_KEY "));
        assert!(token.contains(" -u CLAUDE_CONFIG_DIR "));
        assert!(token.contains(" -u CLAUDE_CODE_USE_BEDROCK "));
        let mut keyed = profile(Harness::CommandCode);
        keyed.key = Some("not-a-real-key".into());
        assert!(terminal_command(&keyed, "/w", "s", Path::new("/")).is_err());
        assert!(terminal_command(&profile(Harness::Address), "/w", "s", Path::new("/")).is_err());
        assert!(terminal_command(&profile(Harness::Claude), "/w", "-x y", Path::new("/")).is_err());
    }

    #[test]
    fn odd_folders_and_token_paths_arrive_whole_in_every_shell() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("it's a \\ $HOME `x` \"y\"; !z");
        std::fs::create_dir(&folder).unwrap();
        let token = folder.join("to'ken");
        std::fs::write(&token, "not-a-real-token").unwrap();
        let line = format!(
            "cd {} && env V=\"$(cat {})\" /bin/sh -c 'pwd; echo \"$V\"'",
            quoted(folder.to_str().unwrap()),
            quoted(token.to_str().unwrap())
        );
        let shells = ["/bin/sh", "/bin/bash", "/bin/zsh", "/opt/homebrew/bin/fish"];
        for shell in shells.into_iter().filter(|s| Path::new(s).exists()) {
            let out = Command::new(shell)
                .args(["-c", &line])
                .env("HOME", dir.path())
                .env("XDG_CONFIG_HOME", dir.path())
                .output()
                .unwrap();
            let out = String::from_utf8_lossy(&out.stdout).into_owned();
            let mut said = out.lines();
            assert!(
                said.next().unwrap_or_default().ends_with("\"y\"; !z"),
                "{shell}: {out}"
            );
            assert_eq!(said.next(), Some("not-a-real-token"), "{shell}: {out}");
        }
    }
}
