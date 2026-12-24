//! The film's words and times, from the same cues that the pictures use.
//!
//! `words script` prints the narration script, `words chapters` the chapter list as FFmpeg reads it,
//! and `words json` both for a web page.

use mibz2_film::Film;
use mibz2_film::kit::act::Entry;
use mibz2_film::kit::caption::plain;
use mibz2_film::trace::Trace;
use mibz2_film::words::{TITLE, chapters, script};
use std::process::ExitCode;

fn main() -> ExitCode {
    let entries = Film::new(Trace::load()).entries();
    let kind = std::env::args().nth(1).unwrap_or_default();
    match kind.as_str() {
        "script" => print!("{}", script(&entries)),
        "chapters" => print!("{}", metadata(&entries)),
        "json" => println!("{}", json(&entries)),
        _ => {
            eprintln!("usage: words script|chapters|json");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// Chapter markers in FFmpeg's metadata format.
fn metadata(entries: &[Entry]) -> String {
    let mut out = format!(";FFMETADATA1\ntitle={TITLE}\n");
    for c in chapters(entries) {
        let (a, b) = ((c.start * 1000.0).round(), (c.end * 1000.0).round());
        out.push_str(&format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={a}\nEND={b}\ntitle={}\n", c.name));
    }
    out
}

fn json(entries: &[Entry]) -> String {
    let chapters: Vec<serde_json::Value> = chapters(entries)
        .iter()
        .map(|c| {
            let cues: Vec<serde_json::Value> = c
                .scenes
                .iter()
                .flat_map(|e| e.cues.iter().map(move |q| (e, q)))
                .map(|(e, q)| serde_json::json!({ "from": e.start + q.from, "to": e.start + q.to, "text": plain(q.text), "say": q.say }))
                .collect();
            serde_json::json!({ "name": c.name, "start": c.start, "end": c.end, "cues": cues })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "title": TITLE, "chapters": chapters })).expect("plain values")
}
