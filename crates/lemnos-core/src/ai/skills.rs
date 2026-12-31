//! The skills each connection's tool last listed in a folder, kept in `ai-skills.json` so that
//! they are there at once. A tool is asked only when someone asks here, once at a time for each.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::types::AiSkill;

/// Lists kept, the newest asked first to stay.
const KEPT: usize = 40;
const SKILLS: usize = 500;
const NAME: usize = 120;
const DESCRIPTION: usize = 300;
/// A list just looked at is not looked at again, however often it is asked for.
const REST: Duration = Duration::from_secs(20);

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    /// The connection, what it reaches and the folder.
    key: String,
    skills: Vec<AiSkill>,
}

pub(crate) struct Skills {
    path: PathBuf,
    /// The newest last.
    kept: Vec<Entry>,
    looking: Vec<String>,
    looked: Vec<(String, Instant)>,
}

fn cut(text: &mut String, most: usize) {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
    }
}

impl Skills {
    pub(crate) fn read(path: PathBuf) -> Self {
        // Nothing is known when it cannot be read: it is all asked again.
        let kept = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            kept,
            looking: Vec::new(),
            looked: Vec::new(),
        }
    }

    /// What is kept, and whether to look again; [`Self::learn`] must then follow.
    pub(crate) fn ask(&mut self, key: &str) -> (Vec<AiSkill>, bool) {
        let kept = self.kept.iter().find(|e| e.key == key);
        let kept = kept.map(|e| e.skills.clone()).unwrap_or_default();
        self.looked.retain(|(_, at)| at.elapsed() < REST);
        let look =
            !self.looking.iter().any(|k| k == key) && !self.looked.iter().any(|(k, _)| k == key);
        if look {
            self.looking.push(key.to_owned());
        }
        (kept, look)
    }

    /// Keeps what was listed; a tool that could not say keeps what was known. Whether that
    /// changed anything.
    pub(crate) fn learn(&mut self, key: &str, listed: Option<Vec<AiSkill>>) -> bool {
        self.looking.retain(|k| k != key);
        self.looked.push((key.to_owned(), Instant::now()));
        let Some(mut skills) = listed else {
            return false;
        };
        skills.truncate(SKILLS);
        for skill in &mut skills {
            cut(&mut skill.name, NAME);
            cut(&mut skill.description, DESCRIPTION);
        }
        let at = self.kept.iter().position(|e| e.key == key);
        let before = at.map(|at| self.kept.remove(at).skills);
        let news = before.map_or(!skills.is_empty(), |before| before != skills);
        self.kept.push(Entry {
            key: key.to_owned(),
            skills,
        });
        let over = self.kept.len().saturating_sub(KEPT);
        self.kept.drain(..over);
        if news {
            let beside = self.path.with_extension("new");
            let text = serde_json::to_string(&self.kept).unwrap_or_default();
            if fs::write(&beside, text).is_ok() {
                let _ = fs::rename(beside, &self.path);
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn skill(name: &str) -> AiSkill {
        AiSkill {
            name: name.into(),
            description: "d".repeat(1000),
        }
    }

    #[test]
    fn one_look_at_a_time_and_what_is_listed_is_kept_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ai-skills.json");
        let mut skills = Skills::read(path.clone());
        assert_eq!(skills.ask("a"), (Vec::new(), true));
        assert_eq!(skills.ask("a"), (Vec::new(), false));
        assert!(skills.learn("a", Some(vec![skill("tide")])));
        let (kept, again) = skills.ask("a");
        assert_eq!((kept[0].name.as_str(), again), ("tide", false));
        assert_eq!(kept[0].description.len(), DESCRIPTION);
        assert!(!skills.learn("a", Some(vec![skill("tide")])));
        assert!(!skills.learn("a", None));
        assert_eq!(Skills::read(path).ask("a").0.len(), 1);
        for n in 0..KEPT + 5 {
            skills.learn(&n.to_string(), Some(Vec::new()));
        }
        assert_eq!(skills.kept.len(), KEPT);
    }
}
