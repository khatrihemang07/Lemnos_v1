//! The skills each tool offers in a folder, asked of the tool itself. No AI is asked and nothing
//! of a plan is used.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

use lemnos_core::{AiSkill, AiStop, AiTool};
use serde_json::{Value, json};

use crate::Config;
use crate::process::{self, Ended, Lines, Spec};
use crate::tools;

/// Claude's own commands that only mean something at its own screen, or change a session that a
/// chat starts anew for each message. Its answer does not mark them.
const TERMINAL_ONLY: [&str; 29] = [
    "advisor",
    "agents",
    "auto-mode-setup",
    "autocompact",
    "clear",
    "color",
    "config",
    "context",
    "effort",
    "extra-usage",
    "fast",
    "focus",
    "heapdump",
    "import",
    "list-agents",
    "loop",
    "mcp",
    "model",
    "output-style",
    "plugin-authoring",
    "reload-plugins",
    "reload-skills",
    "rename",
    "skill-doctor",
    "usage",
    "usage-credits",
    "workflow-launch-exec",
    "upgrade",
    "vim",
];

/// The most a listing may print.
const MOST: usize = 4 * 1024 * 1024;

fn skill(entry: &Value) -> Option<AiSkill> {
    Some(AiSkill {
        name: entry["name"].as_str()?.to_owned(),
        description: entry["description"].as_str().unwrap_or_default().to_owned(),
    })
}

/// Claude's answer to `initialize`.
fn claude(line: &Value) -> Option<Vec<AiSkill>> {
    let commands = line["response"]["response"]["commands"].as_array()?;
    Some(
        commands
            .iter()
            .filter(|entry| {
                let name = entry["name"].as_str().unwrap_or_default();
                entry["builtin"] != true
                    || !(name.starts_with("__") || TERMINAL_ONLY.contains(&name))
            })
            .filter_map(skill)
            .collect(),
    )
}

/// Codex's answer to `skills/list`.
fn codex(line: &Value) -> Option<Vec<AiSkill>> {
    let folders = line["result"]["data"].as_array()?;
    Some(
        folders
            .iter()
            .flat_map(|folder| folder["skills"].as_array().into_iter().flatten())
            .filter(|entry| entry["enabled"] != false)
            .filter_map(skill)
            .collect(),
    )
}

/// Command Code prints a skill a line, two spaces in, its name and what it is apart by ` · `.
fn command_code(printed: &str) -> Option<Vec<AiSkill>> {
    printed.contains("Skills").then(|| {
        printed
            .lines()
            .filter_map(|line| line.strip_prefix("  ")?.split_once(" · "))
            .filter(|(name, _)| !name.is_empty() && !name.contains(char::is_whitespace))
            .map(|(name, about)| AiSkill {
                name: name.to_owned(),
                description: about.trim().to_owned(),
            })
            .collect()
    })
}

/// Waits for the one line that answers, or keeps everything printed.
#[derive(Default)]
struct Reading {
    tool: Option<AiTool>,
    found: Option<Vec<AiSkill>>,
    text: String,
}

impl Lines for Reading {
    fn line(&mut self, line: &str) {
        match self.tool {
            Some(AiTool::Claude) => {
                if let Ok(value) = serde_json::from_str::<Value>(line)
                    && value["type"] == "control_response"
                {
                    self.found = claude(&value);
                }
            }
            Some(AiTool::Codex) => {
                if let Ok(value) = serde_json::from_str::<Value>(line)
                    && value["id"] == 2
                {
                    self.found = codex(&value);
                }
            }
            _ if self.text.len() < MOST => {
                self.text.push_str(line);
                self.text.push('\n');
            }
            _ => {}
        }
    }

    fn answered(&self) -> bool {
        self.found.is_some()
    }
}

/// The arguments of the listing, and what is written to it.
fn question(tool: AiTool, folder: &Path) -> (&'static [&'static str], String) {
    match tool {
        AiTool::Claude => (
            &[
                "-p",
                "--no-session-persistence",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
            ],
            format!(
                "{}\n",
                json!({"type": "control_request", "request_id": "1",
                       "request": {"subtype": "initialize"}})
            ),
        ),
        AiTool::Codex => (
            &["app-server"],
            [
                json!({"method": "initialize", "id": 1, "params":
                    {"clientInfo": {"name": "lemnos", "title": "Lemnos", "version": "1"}}}),
                json!({"method": "initialized"}),
                json!({"method": "skills/list", "id": 2, "params": {"cwds": [folder]}}),
            ]
            .map(|message| format!("{message}\n"))
            .concat(),
        ),
        AiTool::CommandCode => (&["skills", "list"], String::new()),
    }
}

/// None when the tool cannot say.
pub(crate) fn list(
    config: &Config,
    path: &[PathBuf],
    tool: AiTool,
    token_file: Option<&str>,
    config_folder: Option<&str>,
    folder: &Path,
) -> Option<Vec<AiSkill>> {
    let program = tools::find(path, tool)?;
    let env = tools::account_environment(config, path, tool, token_file, config_folder)?;
    // A folder not made yet has no skills of its own.
    let folder = if folder.is_dir() {
        folder
    } else {
        config.home.as_path()
    };
    let (args, input) = question(tool, folder);
    let spec = Spec {
        program,
        args: args.iter().map(OsString::from).collect(),
        env: &env,
        folder: Some(folder.to_owned()),
        input,
        // Closing it early would end the two that answer on it.
        hold_input: tool != AiTool::CommandCode,
    };
    let reading = Reading {
        tool: Some(tool),
        ..Reading::default()
    };
    // Longer than a status command: a tool may start its servers first.
    let deadline = Instant::now() + config.probe_timeout * 5;
    let finished = process::run(
        spec,
        reading,
        deadline,
        &AiStop::default(),
        config.kill_grace.min(std::time::Duration::from_millis(500)),
    )
    .ok()?;
    match tool {
        AiTool::CommandCode if finished.ended == Ended::Exited(Some(0)) => {
            command_code(&finished.out.text)
        }
        AiTool::CommandCode => None,
        AiTool::Claude | AiTool::Codex => finished.out.found,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn answered(tool: AiTool, printed: &str) -> Vec<String> {
        let mut reading = Reading {
            tool: Some(tool),
            ..Reading::default()
        };
        printed.lines().for_each(|line| reading.line(line));
        reading.found.unwrap().into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn claudes_answer_leaves_out_what_belongs_to_the_terminal() {
        let printed = include_str!("fixtures/skills_claude.jsonl");
        assert_eq!(
            answered(AiTool::Claude, printed),
            ["say-lemon", "pack:sort-shells", "compact", "code-review"]
        );
    }

    #[test]
    fn codexs_answer_leaves_out_what_is_switched_off() {
        let printed = include_str!("fixtures/skills_codex.jsonl");
        assert_eq!(
            answered(AiTool::Codex, printed),
            ["say-lemon", "pack:sort-shells"]
        );
    }

    #[test]
    fn command_codes_list_is_read_line_by_line() {
        let found = command_code(include_str!("fixtures/skills_command_code.txt")).unwrap();
        let names: Vec<_> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["say-lemon", "sort-shells", "tide-table"]);
        assert_eq!(found[2].description, "Read a tide table · slowly");
        assert_eq!(command_code("Unknown command"), None);
    }
}
