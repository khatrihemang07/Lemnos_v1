//! How much of a step is kept, and how much of it one answer of many steps carries.

use crate::{FileChange, StepReport};

const MARK: &str = "\n…\n";
const KIB: usize = 1024;
/// The most kept of one message.
pub(crate) const MESSAGE: usize = KIB * KIB;

/// The most of each part of a step.
struct Limits {
    command: usize,
    reason: usize,
    /// Output and thinking, each.
    long: usize,
    /// All diffs of a step.
    diffs: usize,
    files: usize,
    path: usize,
    links: usize,
    url: usize,
}

/// Stored: even with every character escaped, far under what the link to a phone takes.
const KEPT: Limits = Limits {
    command: 8 * KIB,
    reason: 4 * KIB,
    long: 32 * KIB,
    diffs: 64 * KIB,
    files: 200,
    path: KIB,
    links: 50,
    url: 2 * KIB,
};

/// Output, thinking and diffs of a step in a list, together.
const SHORT: usize = 4 * KIB;

/// The beginning and the end of `text`, `max` bytes at most.
pub(crate) fn ends(text: &mut String, max: usize) {
    if text.len() <= max {
        return;
    }
    let half = max.saturating_sub(MARK.len()) / 2;
    let mut head = half;
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = text.len() - half;
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    *text = format!("{}{MARK}{}", &text[..head], &text[tail..]);
}

fn bound(report: &mut StepReport, limits: &Limits) {
    ends(&mut report.label, KIB);
    for (text, max) in [
        (&mut report.command, limits.command),
        (&mut report.reason, limits.reason),
        (&mut report.output, limits.long),
        (&mut report.thinking, limits.long),
    ] {
        if let Some(text) = text {
            ends(text, max);
        }
    }
    if let Some(files) = &mut report.files {
        files.truncate(limits.files);
        let diffs = files.iter().filter(|f| f.diff.is_some()).count();
        let each = limits.diffs / diffs.max(1);
        for FileChange { path, diff, .. } in files {
            ends(path, limits.path);
            if let Some(diff) = diff {
                ends(diff, each);
            }
        }
    }
    if let Some(links) = &mut report.links {
        links.truncate(limits.links);
        for link in links {
            ends(&mut link.title, KIB);
            ends(&mut link.url, limits.url);
        }
    }
}

/// What is stored of a report.
pub(crate) fn keep(report: &mut StepReport) {
    ends(&mut report.key, KIB);
    if let Some(parent) = &mut report.parent {
        ends(parent, KIB);
    }
    bound(report, &KEPT);
}

/// A step as a list carries it. Answers with whether anything was left out.
pub(crate) fn shorten(report: &mut StepReport) -> bool {
    let whole = report.clone();
    let diffs = report.files.iter().flatten().any(|f| f.diff.is_some());
    let parts = usize::from(report.output.is_some())
        + usize::from(report.thinking.is_some())
        + usize::from(diffs);
    let each = SHORT / parts.max(1);
    bound(
        report,
        &Limits {
            command: KIB,
            reason: KIB,
            long: each,
            diffs: each,
            files: 50,
            path: 256,
            links: 10,
            url: 512,
        },
    );
    *report != whole
}
