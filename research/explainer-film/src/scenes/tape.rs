//! How the shipped decoder stores the words, what the map costs, and which blocks are not worth it.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{MINIATURE, tag};
use crate::kit::look::{Anchor, CELL, GOLD, GOLD_INK, HAIR, INK, INK2, RED, letter, mono, rich};
use crate::kit::rails::{Rails, tile};
use crate::kit::ribbon::{Point, curve, stroke, threads};
use crate::kit::stage::World;
use crate::kit::time::{Beats, ease, lerp, linear, window};
use crate::trace::{Open, StepKind};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tape(pub Arc<World>);

const SECONDS: f32 = 26.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.4,
        text: "A join copies both words to the end of a tape.",
        say: "The decoder stores no towers. A join copies both words to the end of a tape.",
    },
    Cue {
        from: 5.6,
        to: 10.0,
        text: "Then a word is only a start and a length.",
        say: "A word is then two numbers, a start and a length, and rows can share it.",
    },
    Cue {
        from: 10.6,
        to: 14.7,
        text: "A real block: 899,931 rows go in 11,215 joins.",
        say: "On the real block, eleven thousand joins do for nine hundred thousand rows.",
    },
    Cue {
        from: 15.0,
        to: 18.4,
        text: "Joins follow the runs, not the rows.",
        say: "Their number follows the runs. One join can move thousands of rows.",
    },
    Cue {
        from: 18.7,
        to: 24.8,
        text: "This map is not free. With too few long runs,\nmibz2 takes the ordinary walk.",
        say: "Building this map is not free. With too few long runs, as in prose, mibz2 walks the ordinary table.",
    },
];

/// The towers' words go down to the letters that the tape begins with.
const DOWN: (f32, f32) = (0.3, 1.25);
/// Ten copies: two slowly, the others at an even pace.
const COPY: f32 = 1.35;
const EACH: [f32; 10] = [1.05, 0.85, 0.3, 0.3, 0.28, 0.27, 0.27, 0.26, 0.26, 0.26];

/// A stretch of the tape: where it starts, and its length.
type Stretch = (usize, usize);

/// What one join laid down at the end of the tape, and the two words it copied.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Put {
    to: Stretch,
    from: [Stretch; 2],
}

/// The joins that had to copy. A ribbon's word is a stretch of the tape from the beginning: a run's letter is one
/// of the 256 at its head, and a kept row's word is empty. Joined to an empty one, a word stays where it is.
fn puts(o: &Open) -> Vec<Put> {
    let mut word: Vec<Stretch> = o.ribbons.iter().map(|r| r.word.first().map_or((0, 0), |&b| (usize::from(b), 1))).collect();
    let mut all = Vec::new();
    for s in &o.steps {
        let from = [word[s.into], word[s.out]];
        let goes_on = if s.kind == StepKind::CutIn { s.out } else { s.into };
        word[goes_on] = s.tape.unwrap_or(if from[0].1 == 0 { from[1] } else { from[0] });
        all.extend(s.tape.map(|to| Put { to, from }));
    }
    all
}

/// The letters that every tape begins with.
const SINGLE: usize = 256;
/// From one letter to the next, and the two lines the tape is set in.
const PITCH: f32 = 44.0;
const LINES: [f32; 2] = [620.0, 772.0];
/// Copies on the first line.
const FIRST: usize = 6;
/// Where a kept row's own letter waits, under the row's number.
const OWN: f32 = 452.0;

/// Where the tape's letters stand.
#[derive(Debug)]
struct Reel {
    puts: Vec<Put>,
    /// Those of the 256 single letters that a join copies, in order.
    single: Vec<u8>,
    /// The first letter of the second line.
    turn: usize,
}

impl Reel {
    fn new(o: &Open) -> Self {
        let puts = puts(o);
        let mut single: Vec<u8> = puts.iter().flat_map(|p| p.from).filter(|f| f.1 == 1).filter_map(|f| u8::try_from(f.0).ok()).collect();
        single.sort_unstable();
        single.dedup();
        let turn = puts[FIRST].to.0;
        Self { puts, single, turn }
    }

    /// Left edge of the first copy.
    fn start(&self) -> f32 {
        1828.0 - (self.turn - SINGLE) as f32 * PITCH
    }

    /// Centres of the gaps between the single letters, where the other letters are left out.
    fn gaps(&self) -> (f32, Vec<usize>) {
        let before: Vec<usize> = (0..=self.single.len())
            .filter(|&i| i == 0 || i == self.single.len() || self.single[i] != self.single[i - 1] + 1)
            .collect();
        ((self.start() - 92.0 - self.single.len() as f32 * PITCH) / before.len() as f32, before)
    }

    /// Left edge of the letter at `at`, and its line.
    fn place(&self, at: usize) -> Point {
        if at >= self.turn {
            (92.0 + (at - self.turn) as f32 * PITCH, LINES[1])
        } else if at >= SINGLE {
            (self.start() + (at - SINGLE) as f32 * PITCH, LINES[0])
        } else {
            let i = self.single.iter().position(|&b| usize::from(b) == at).expect("a letter that is shown");
            let (gap, before) = self.gaps();
            (92.0 + i as f32 * PITCH + before.iter().filter(|&&g| g <= i).count() as f32 * gap, LINES[0])
        }
    }
}

impl Act for Tape {
    const NAME: &'static str = "Tape";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < DOWN.0 || t > 12.0 { s.six() } else { self.near(t) }
    }
}

/// One tile of the tape.
fn laid<'a>(x: f32, y: f32, byte: u8) -> Svgr<'a> {
    tile(x, y, PITCH - 4.0, 46.0, 34.0, byte)
}

/// Up from its place, along the line, and down at the end of the tape.
fn carried(from: Point, to: Point, p: f32) -> Point {
    let over = to.1 - 62.0;
    let y = lerp(lerp(from.1, over, ease(p, 0.0, 0.35)), to.1, ease(p, 0.65, 1.0));
    (lerp(from.0, to.0, ease(p, 0.1, 0.9)), y)
}

impl Tape {
    fn near<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let reel = Reel::new(&self.0.trace.mini.open);
        let done = s.exchange.steps.len();
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.line_during(done, Default::default())}
            {self.tape(t, &reel)}
            {self.kept(t, &reel)}
        </g>)
    }

    /// The kept rows' numbers and own letters, and their words on the way to the tape.
    fn kept<'a>(&'a self, t: f32, reel: &Reel) -> Svgr<'a> {
        let (s, x) = (&self.0.stage, &self.0.stage.exchange);
        let r = &s.spread;
        let down = ease(t, DOWN.0, DOWN.1);
        // The dock's floor comes up to the numbers, with the letters that stand on it
        let floor = lerp(r.floor, OWN + r.tile / 2.0, down);
        let rails = Rails { floor, ..*r };
        let words = &self.0.trace.mini.open;
        let each: Vec<Svgr<'a>> = (0..x.m)
            .map(|k| {
                let band = words.bands.iter().find(|b| (b.source..b.source + b.width).contains(&k)).expect("a word for every kept row");
                let (mid, h) = (r.column(k) + r.col / 2.0, band.word.len());
                let high = lerp(h as f32, 1.0, down);
                let letters: Vec<Svgr<'a>> = band.word[..h - 1]
                    .iter()
                    .enumerate()
                    .map(|(i, &b)| {
                        let start = DOWN.0 + 0.012 * i as f32;
                        let p = linear(t, start, DOWN.1 - 0.012 * (h - i) as f32);
                        let to = reel.place(usize::from(b));
                        let from = r.floor - ((h - 1 - i) as f32 + 0.5) * r.tile;
                        let at = (lerp(mid, to.0 + PITCH / 2.0, ease(p, 0.15, 1.0)), lerp(from, to.1, ease(p, 0.0, 0.85)));
                        let (w, tall) = (lerp(r.tile_w(), PITCH - 4.0, p), lerp(r.tile - 2.0, 46.0, p));
                        if p < 1.0 { tile(at.0, at.1, w, tall, lerp(r.letter(), 34.0, p), b) } else { Svgr::empty() }
                    })
                    .collect();
                let top = floor - high * r.tile - 11.0;
                fframes::svgr!(<g>
                    {threads((mid, r.upper_edge()), (mid, top), r.col, r.tile_w(), 1, 1.0, 0.12)}
                    {rails.stand(mid, 0.0, band.letter)}
                    {rails.plate(mid, high)}
                    {letters}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{x.heads(&rails, 0..x.m)}{each}</g>)
    }

    /// The tape as far as it is written.
    fn tape<'a>(&'a self, t: f32, reel: &Reel) -> Svgr<'a> {
        let bytes = |at: usize| if at < SINGLE { at as u8 } else { self.0.trace.mini.open.tape[at - SINGLE] };
        let turns = Beats::new(&EACH);
        let shown = ease(t, DOWN.0, DOWN.0 + 0.4);
        let end = reel.puts.last().map_or(SINGLE, |p| p.to.0 + p.to.1);
        let strip = |x0: f32, x1: f32, y: f32| {
            fframes::svgr!(<rect x={x0 - 3.0} y={y - 29.0} width={x1 - x0 + 6.0} height="58" fill={CELL} stroke={HAIR} stroke-width="1.6" />)
        };
        let single: Vec<Svgr<'a>> = reel
            .single
            .iter()
            .map(|&b| {
                let (x, y) = reel.place(usize::from(b));
                laid(x + PITCH / 2.0, y, b)
            })
            .collect();
        let (gap, before) = reel.gaps();
        let dots: Vec<Svgr<'a>> = before
            .iter()
            .enumerate()
            .flat_map(|(g, &i)| (0..3).map(move |d| 92.0 + i as f32 * PITCH + (g as f32 + 0.5) * gap + (d as f32 - 1.0) * 13.0))
            .map(|x| fframes::svgr!(<circle cx={x} cy={LINES[0] + 9.0} r="3" fill={INK2} />))
            .collect();
        let mut copies: Vec<Svgr<'a>> = Vec::new();
        let mut flying: Vec<Svgr<'a>> = Vec::new();
        for (i, put) in reel.puts.iter().enumerate() {
            let (start, long) = (COPY + turns.at(i), EACH[i]);
            if t < start {
                break;
            }
            let landed = start + 0.92 * long;
            // The first word, then the second; at speed, both at once
            let slow = i < 2;
            let parts = if slow { [(0.36, 0.72), (0.54, 0.92)] } else { [(0.25, 0.92); 2] };
            let mut at = put.to.0;
            for (&(from, len), (a, b)) in put.from.iter().zip(parts) {
                let p = linear(t, start + a * long, start + b * long);
                for j in 0..len {
                    let (x0, y0) = reel.place(from + j);
                    let (x1, y1) = reel.place(at + j);
                    let (x, y) = carried((x0, y0), (x1, y1), p);
                    let drawn = laid(x + PITCH / 2.0, y, bytes(from + j));
                    if p >= 1.0 { copies.push(drawn) } else if p > 0.0 { flying.push(drawn) }
                }
                let (x, y) = reel.place(from);
                let seen = if slow { window(t, start, start + long, 0.18) } else { window(t, start, start + long, 0.06) };
                flying.push(fframes::svgr!(<rect x={x - 3.0} y={y - 32.0} width={len as f32 * PITCH + 6.0} height="64" rx="7" fill="none"
                    stroke={RED} stroke-width="4.5" opacity={seen} />));
                at += len;
            }
            let (x, y) = reel.place(put.to.0);
            let number = mono(x + 7.0, y + 58.0, 28.0, false, INK2, Anchor::Start, put.to.0.to_string());
            copies.push(fframes::svgr!(<g opacity={ease(t, landed - 0.1, landed + 0.1)}>
                <rect x={x - 1.5} y={y - 29.0} width="3" height="88" fill={INK2} />{number}
            </g>));
        }
        fframes::svgr!(<g opacity={shown}>
            {strip(92.0, 1828.0, LINES[0])}
            {strip(92.0, 92.0 + (end - reel.turn) as f32 * PITCH, LINES[1])}
            {dots}{single}
            {rich((92.0 + reel.start()) / 2.0, LINES[0] + 60.0, 32.0, Anchor::Middle, "256 single letters")}
            {copies}{flying}
        </g>)
    }
}
