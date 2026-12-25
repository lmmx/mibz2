//! What must hold of the finished film, whatever a scene looks like.

use mibz2_film::Film;
use mibz2_film::kit::caption::{FADE, plain};
use mibz2_film::kit::exchange::{Exchange, Moment};
use mibz2_film::kit::loom::{Loom, Tally};
use mibz2_film::trace::{Miniature, Trace};
use mibz2_film::words::{script, srt};

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

#[test]
fn captions_can_be_read() {
    let entries = Film::new(Trace::load()).entries();
    let mut faults = Vec::new();
    for e in &entries {
        for (i, c) in e.cues.iter().enumerate() {
            let shown = plain(c.text);
            let need = if shown.is_empty() { 0.0 } else { 1.0 + words(&shown) as f32 / 3.0 };
            let has = c.to - c.from;
            if has + 0.05 < need {
                faults.push(format!("{} {:.1}: {has:.1} s for {need:.1} s of reading: {shown}", e.name, c.from));
            }
            if c.text.split('\n').any(|l| plain(l).chars().count() > 66) || c.text.lines().count() > 2 {
                faults.push(format!("{} {:.1}: too long: {shown}", e.name, c.from));
            }
            let next = e.cues.get(i + 1).map_or(e.seconds, |n| n.from);
            if c.to > next + 1e-3 {
                faults.push(format!("{} {:.1}: runs into what follows", e.name, c.from));
            }
            assert!(c.spoken.1 <= next + 1e-3, "{} {:.1}: no room for the voice", e.name, c.from);
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
    assert!(FADE < 0.5);
}

#[test]
fn length_and_chapters() {
    let entries = Film::new(Trace::load()).entries();
    let total: f32 = entries.iter().map(|e| e.seconds).sum();
    assert!((1140.0..=1320.0).contains(&total), "{total} s");
    assert_eq!(entries.len(), 17);
    for e in &entries {
        assert!(e.seconds <= 120.0, "{} is {} s long", e.name, e.seconds);
    }
}

/// The picture's exchange, joined step by step, ends in the words and places the trace ends in.
fn replay(t: &Miniature) {
    let x = Exchange::new(t);
    let o = &t.open;
    let last = x.states.last().expect("a state");
    assert_eq!(x.states.len(), o.steps.len() + 1);
    assert_eq!(last.size, o.m);
    let ids: Vec<usize> = last.ribbons.iter().map(|r| r.id).collect();
    assert_eq!(ids, o.final_leaves);
    let mut down = last.ribbons.clone();
    down.sort_by_key(|r| r.down);
    assert_eq!(down.iter().map(|r| r.id).collect::<Vec<_>>(), o.final_lands);
    for r in &last.ribbons {
        assert_eq!((r.width, &r.word), (o.final_width[r.id], &o.final_word[r.id]));
    }
    // Letters are never lost: every state holds each row's last letter once for each path
    let tiles = |k: usize| x.states[k].ribbons.iter().map(|r| r.width * r.word.len()).sum::<usize>();
    let looped: usize = o.steps.iter().filter(|s| s.into == s.out).map(|s| s.rows * s.into_word.len()).sum();
    assert_eq!(tiles(0), tiles(o.steps.len()) + looped);
}

#[test]
fn the_miniatures_replay_to_their_traces() {
    let t = Trace::load();
    replay(&t.mini);
    replay(&t.cycle);
    let x = Exchange::new(&t.mini);
    let left: Vec<usize> = (0..=14).map(|k| x.stops(k, Moment::default())).collect();
    assert_eq!(left, [33, 27, 24, 21, 18, 15, 15, 13, 12, 11, 10, 9, 7, 6, 6]);
}

#[test]
fn the_real_block_replays_to_its_counts() {
    let t = Trace::load();
    let o = &t.block.open;
    let tally = Tally { equal: o.equal, cut_out: o.cut_out, cut_in: o.cut_in, loops: o.loops, left: o.ribbons - o.equal - o.loops };
    assert_eq!(Loom::new(&t.block).tally, tally);
}

#[test]
fn the_written_script_is_the_films() {
    let entries = Film::new(Trace::load()).entries();
    let again = "is out of date: cargo run --release --bin words";
    assert!(script(&entries) == include_str!("../SCRIPT.md"), "SCRIPT.md {again} script > SCRIPT.md");
    assert!(srt(&entries) == include_str!("../narration.srt"), "narration.srt {again} srt > narration.srt");
}

/// A place that is not a number is not drawn: the thing that has it vanishes without an error.
#[test]
fn everything_has_a_place() {
    let film = Film::new(Trace::load());
    let mut faults = Vec::new();
    std::thread::scope(|s| {
        let runs: Vec<_> = film
            .chapters()
            .iter()
            .map(|c| {
                s.spawn(move || {
                    let frames = (c.seconds() * 30.0).round() as usize;
                    let lost = |f: &usize| {
                        let tree = c.drawn(*f as f32 / 30.0).1.to_string();
                        tree.contains("NaN") || tree.contains("inf ") || tree.contains("inf\"")
                    };
                    (c.entry().name, (0..frames).filter(lost).collect::<Vec<_>>())
                })
            })
            .collect();
        for run in runs {
            let (name, lost) = run.join().expect("a chapter");
            if let (Some(a), Some(b)) = (lost.first(), lost.last()) {
                faults.push(format!("{name}: {} frames from {:.2} s to {:.2} s", lost.len(), *a as f32 / 30.0, *b as f32 / 30.0));
            }
        }
    });
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}
