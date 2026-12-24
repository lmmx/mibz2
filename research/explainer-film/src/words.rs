//! What the film says, chapter by chapter.

use crate::kit::act::Entry;
use crate::kit::caption::plain;
use std::fmt::Write;

pub const TITLE: &str = "First return: how mibz2 undoes bzip2";

#[derive(Debug, Clone)]
pub struct Chapter<'e> {
    pub name: &'static str,
    pub start: f32,
    pub end: f32,
    pub scenes: &'e [Entry],
}

/// The scenes in groups, each opened by a scene that names a chapter.
pub fn chapters(entries: &[Entry]) -> Vec<Chapter<'_>> {
    let opens: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].chapter.is_some()).collect();
    opens
        .iter()
        .enumerate()
        .map(|(k, &i)| {
            let to = opens.get(k + 1).copied().unwrap_or(entries.len());
            let last = &entries[to - 1];
            let name = entries[i].chapter.expect("chosen for having one");
            Chapter { name, start: entries[i].start, end: last.start + last.seconds, scenes: &entries[i..to] }
        })
        .collect()
}

/// `4:36`
pub fn clock(seconds: f32) -> String {
    let s = seconds.floor() as usize;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The narration script, as Markdown.
pub fn script(entries: &[Entry]) -> String {
    let mut out = String::from(
        "# Narration script\n\nThe film is silent. This is what a narrator would say, with the caption that is on screen at the same time.\n\
         Written by `cargo run --release --bin words script`; a test compares the two.\n",
    );
    for (k, c) in chapters(entries).iter().enumerate() {
        let _ = write!(out, "\n## {}. {} ({} to {})\n\n| time | narrator | on screen |\n|---|---|---|\n", k + 1, c.name, clock(c.start), clock(c.end));
        for e in c.scenes {
            for q in &e.cues {
                let _ = writeln!(out, "| {} | {} | {} |", clock(e.start + q.from), q.say, plain(q.text));
            }
        }
    }
    out
}
