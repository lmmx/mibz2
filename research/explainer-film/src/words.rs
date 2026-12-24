//! What the film says, chapter by chapter.

use crate::Film;
use crate::kit::act::Entry;
use crate::kit::caption::plain;
use fframes::Video;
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

/// The first frame at or after a time.
pub fn frame(seconds: f32) -> usize {
    (seconds * Film::FPS as f32 - 1e-2).ceil() as usize
}

/// `4:36.50`, when a frame comes up.
fn stamp(frame: usize) -> String {
    let hundredths = (frame * 100 + Film::FPS / 2) / Film::FPS;
    format!("{}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
}

/// `00:04:36,500`, the same in a subtitle file.
fn subtitle(frame: usize) -> String {
    let ms = (frame * 1000 + Film::FPS / 2) / Film::FPS;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// One line of the narrator, in frames of the film.
#[derive(Debug, Clone)]
pub struct Line {
    pub scene: &'static str,
    pub from: usize,
    /// Where the next line starts, or the film ends.
    pub to: usize,
    pub say: &'static str,
    /// The caption on screen, without its marks.
    pub caption: String,
}

pub fn lines(entries: &[Entry]) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for e in entries {
        for q in &e.cues {
            let from = frame(e.start + q.from);
            if let Some(before) = out.last_mut() {
                before.to = from;
            }
            out.push(Line { scene: e.name, from, to: from, say: q.say, caption: plain(q.text) });
        }
    }
    if let (Some(line), Some(e)) = (out.last_mut(), entries.last()) {
        line.to = frame(e.start + e.seconds);
    }
    out
}

/// The narration script, as Markdown.
pub fn script(entries: &[Entry]) -> String {
    let lines = lines(entries);
    let end = lines.last().map_or(0, |l| l.to);
    let mut out = format!(
        "# Narration script\n\n\
         The film is silent, {} long: {end} frames at {} a second. This is what a narrator would say, with the caption that is on\n\
         screen at the same time. A line starts at its time and has its room, in seconds, until the next one starts. Times are\n\
         minutes, seconds and hundredths, each the time of a frame, and frames count from 0.\n\n\
         [`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film\n\
         itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.\n",
        stamp(end),
        Film::FPS
    );
    for (k, c) in chapters(entries).iter().enumerate() {
        let _ = write!(out, "\n## {}. {} ({} to {})\n", k + 1, c.name, stamp(frame(c.start)), stamp(frame(c.end)));
        for e in c.scenes {
            let (a, b) = (frame(e.start), frame(e.start + e.seconds));
            let _ = write!(out, "\n### {}: {} to {}, frames {a} to {}\n\n", e.name, stamp(a), stamp(b), b - 1);
            out.push_str("| starts | frame | room | narrator | on screen |\n|---|---|---|---|---|\n");
            for l in lines.iter().filter(|l| l.scene == e.name) {
                let room = (l.to - l.from) as f32 / Film::FPS as f32;
                let _ = writeln!(out, "| {} | {} | {room:.2} | {} | {} |", stamp(l.from), l.from, l.say, l.caption);
            }
        }
    }
    out
}

/// The narrator's lines as a subtitle file, each up to where the next one starts.
pub fn srt(entries: &[Entry]) -> String {
    lines(entries).iter().enumerate().fold(String::new(), |mut out, (k, l)| {
        let _ = write!(out, "{}\n{} --> {}\n{}\n\n", k + 1, subtitle(l.from), subtitle(l.to), l.say);
        out
    })
}
