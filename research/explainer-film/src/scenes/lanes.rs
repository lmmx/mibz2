//! A stream, a file in memory, one large result: what each call waits for.
//!
//! Slate is a compressed block, or the reading of its codes. Teal is its text, or the work of making it.
//! The lanes are a model, not a recording: every block takes the same time, in the measured proportion of
//! reading to working. The curves beside them, the pages and the sizes are measured or counted.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{bracket, heading, source, tag, thousands};
use crate::kit::lane::{busy, waits};
use crate::kit::look::{Anchor, CELL, HAIR, INK, INK2, PAPER, RED, SLATE, TEAL, mono, rich, serif};
use crate::kit::stage::{CALLS, ONE_BLOCK, World, calls, one_block};
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::trace::Bench;
use fframes::Svgr;
use std::f32::consts::PI;
use std::fmt::Write;
use std::sync::Arc;

#[derive(Debug)]
pub struct Lanes(pub Arc<World>);

const SECONDS: f32 = 44.2;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.6,
        text: "One decoder, three calls. Each waits for something different.",
        say: "The same decoder has three calls, and each has its own wait.",
    },
    Cue {
        from: 5.0,
        to: 10.1,
        text: "In this call, one thread finds every block, in order.",
        say: "Here one thread reads the codes in order, to find where each block ends.",
    },
    Cue {
        from: 10.6,
        to: 15.5,
        text: "From eight threads on, the workers wait for that one thread.",
        say: "The workers catch up, and the curve goes flat. This release changed nothing there.",
    },
    Cue {
        from: 16.0,
        to: 21.4,
        text: "In memory, the threads first find every block;\nthen each takes its own.",
        say: "All threads first search the file for the blocks' marks; then each takes its own.",
    },
    Cue {
        from: 21.8,
        to: 25.8,
        text: "With few threads, 0.5.35 still took the stream’s way.",
        say: "With few threads, the previous release still read memory as a stream.",
    },
    Cue {
        from: 26.2,
        to: 30.7,
        text: "One large result also needs new memory, page by page.",
        say: "One large result needs new memory. The first two calls reuse small buffers.",
    },
    Cue {
        from: 31.1,
        to: 36.8,
        text: "×1, ×4, ×8: one file of Wikidata JSON,\nonce, four and eight times over.",
        say: "These are sizes, not thread counts: one, four and eight copies of the same file.",
    },
    Cue {
        from: 37.2,
        to: 43.5,
        text: "Past 1 GiB of result, 0.5.35 had to start again. 0.5.36 does not.",
        say: "Past one gibibyte, the old version started again: three gigabytes a second in all. The new one does six.",
    },
];

/// When each name arrives, and under it what the call is given.
const ARRIVES: [f32; 3] = [0.25, 1.9, 2.95];
/// Then the page belongs to one call after another.
const TURNS: [(f32, f32); 3] = [(-1.0, 15.8), (15.8, 25.6), (25.6, SECONDS)];
/// Blocks go through the decoder: a stream's as they come; a file's in order; a file's into one long piece.
const COME: [f32; 3] = [0.8, 1.22, 1.64];
const IN_ORDER: f32 = 2.3;
const AS_ONE: f32 = 3.35;
const FALLS: f32 = 0.6;
const GIVEN: f32 = 4.5;

/// The stream's pipe lies down in the reader's lane.
const LIE_DOWN: (f32, f32) = (4.7, 5.2);
/// Block 1 goes to a worker, and time waits for it.
const HAND_OVER: (f32, f32) = (5.95, 6.35);
/// Time runs through the lanes three times: with few workers, with more, in memory. In between it goes back.
const RUNS: [(f32, f32); 3] = [(5.3, 8.0), (11.2, 12.85), (18.5, 19.9)];
const MORE: (f32, f32) = (10.45, 11.05);
/// Then the workers' lanes empty, and the blocks are one file. Every thread searches a part of it for the marks
/// where blocks begin; and each block goes to a thread.
const CLEAR: (f32, f32) = (15.6, 15.95);
const SEARCH: (f32, f32) = (16.5, 17.3);
const OWN: (f32, f32) = (17.5, 18.15);
const CLOCK: [(f32, f32); 13] = [
    (RUNS[0].0, 0.0),
    (HAND_OVER.0, 1.0),
    (HAND_OVER.1, 1.0),
    (7.3, 6.5),
    (RUNS[0].1, SPAN),
    (MORE.0, SPAN),
    (MORE.1, 0.0),
    (RUNS[1].0, 0.0),
    (RUNS[1].1, SPAN),
    // Back to nought unseen, while nothing runs
    (CLEAR.1, SPAN),
    (CLEAR.1 + 0.001, 0.0),
    (RUNS[2].0, 0.0),
    (RUNS[2].1, SPAN),
];

/// The chart, and the stream's curve: as far as four threads, and flat from the moment the gaps open.
const CHART: f32 = 9.0;
const CLIMB: (f32, f32) = (9.3, 10.0);
const FLAT: (f32, f32) = (11.92, 12.85);
const CEILING: f32 = 13.05;
const UNCHANGED: f32 = 13.7;
/// What is said about one to three threads: of the stream, and of the file in memory.
const OLDER: (f32, f32) = (10.1, CLEAR.0 + 0.3);
const FASTER: f32 = 21.9;

/// Text goes from the lanes into a reader's few buffers, and they go round.
const HAND_IN: (f32, f32) = (25.4, 26.2);
const ROUND: (f32, f32) = (26.2, 27.4);
/// One large result: pages one by one; then the look widens to all of it, and it fills.
const PAGES: (f32, f32) = (26.8, 27.6);
const WIDER: (f32, f32) = (27.6, 28.7);
const FULL: f32 = 29.1;

/// The result becomes four copies of the file; one copy, eight copies, and the limit.
const COPIES: (f32, f32) = (31.0, 31.75);
const ONE: f32 = 31.9;
const EIGHT: (f32, f32) = (32.5, 33.1);
const LIMIT: (f32, f32) = (36.9, 37.5);
/// Both versions over eight copies, on one clock: how long the new one takes in the film.
const SPLIT: (f32, f32) = (37.4, 37.8);
const RACE: f32 = 38.1;
const NEW_TAKES: f32 = 1.2;
const LEAVE: (f32, f32) = (43.6, 44.05);

/// How strongly something is printed that time has not come to.
const PALE: f32 = 0.45;

impl Act for Lanes {
    const NAME: &'static str = "Lanes";
    const CHAPTER: Option<&'static str> = Some("Three ways to call it");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        fframes::svgr!(<g>
            {heading(t, "Three ways to call it")}{names(t)}
            {tag(&self.data(), window(t, CHART, LEAVE.1, 0.4))}
            {given(t)}{self.lanes(t)}{pipe(t)}{self.marks(t)}{self.chart(t)}
            {self.pages(t)}{self.sizes(t)}{self.sources(t)}
        </g>)
    }
}

/// Nothing if it is not to be seen.
fn at<'a>(opacity: f32, picture: impl FnOnce() -> Svgr<'a>) -> Svgr<'a> {
    if opacity <= 0.0 {
        return Svgr::empty();
    }
    fframes::svgr!(<g opacity={opacity.min(1.0)}>{picture()}</g>)
}

fn slab<'a>(x0: f32, x1: f32, y: f32, height: f32, fill: &'a str) -> Svgr<'a> {
    if x1 - x0 < 0.3 || height < 0.3 {
        return Svgr::empty();
    }
    fframes::svgr!(<rect x={x0} y={y} width={x1 - x0} height={height} rx="3" fill={fill} />)
}

fn between(a: (f32, f32), b: (f32, f32), p: f32) -> (f32, f32) {
    (lerp(a.0, b.0, p), lerp(a.1, b.1, p))
}

/// The value at `t` of a table of times and values: evenly up, and back with a swing.
fn along(table: &[(f32, f32)], t: f32) -> f32 {
    table.windows(2).fold(table[0].1, |now, w| {
        let ((a, from), (b, to)) = (w[0], w[1]);
        let p = if to < from { ease(t, a, b) } else { linear(t, a, b) };
        if t >= a { lerp(from, to, p) } else { now }
    })
}

/// The three names. The one the page belongs to is in full ink, the others at a third.
fn names<'a>(t: f32) -> Svgr<'a> {
    let one_by_one = ease(t, GIVEN, GIVEN + 0.4) * (1.0 - ease(t, LEAVE.0, LEAVE.1));
    let shown = |i: usize| {
        let (from, to) = TURNS[i];
        let now = ease(t, from, from + 0.4) * (1.0 - ease(t, to, to + 0.4));
        arrive(t, ARRIVES[i], ARRIVES[i] + 0.4) * lerp(1.0, 0.34, one_by_one * (1.0 - now))
    };
    calls([shown(0), shown(1), shown(2)])
}

/// Blocks of a file, and from one to the next.
const FILE: usize = 5;
const PITCH: f32 = 60.5;
const SIDE: f32 = ONE_BLOCK.2;
const LONG: f32 = PITCH * (FILE - 1) as f32 + SIDE;
/// The decoder is one line across the page, the same for all three calls. Under it, what comes out.
const DECODER: f32 = 430.0;
const OUT: f32 = 640.0;
/// Between two of the calls: the names of the line's two sides.
const SIDES: f32 = 490.0;

/// Under each name, what the call is given, above the decoder; and what it gives back, below.
fn given<'a>(t: f32) -> Svgr<'a> {
    at(1.0 - ease(t, GIVEN, GIVEN + 0.3), || {
        let (memory, whole) = (CALLS[1].1, CALLS[2].1);
        let in_order: Vec<Svgr<'a>> = (0..FILE)
            .map(|k| {
                let (x, from) = (memory + PITCH * k as f32, IN_ORDER + 0.1 * k as f32);
                small(x, x, linear(t, from, from + FALLS))
            })
            .collect();
        fframes::svgr!(<g>
            {(0..COME.len()).map(|k| comes(t, k)).collect::<Vec<_>>()}
            {file(memory, arrive(t, ARRIVES[1] + 0.1, ARRIVES[1] + 0.4))}{in_order}
            {file(whole, arrive(t, ARRIVES[2] + 0.1, ARRIVES[2] + 0.4))}{as_one(whole, linear(t, AS_ONE, AS_ONE + FALLS))}
            {slab(X0, lerp(X0, 1828.0, ease(t, 0.3, 1.1)), DECODER - 2.0, 4.0, INK)}
            {at(ease(t, 0.7, 1.1), || rich(SIDES, DECODER - 18.0, 34.0, Anchor::Middle, "compressed"))}
            {at(ease(t, 0.9, 1.3), || rich(SIDES, DECODER + 42.0, 34.0, Anchor::Middle, "decoded"))}
        </g>)
    })
}

/// The stream's block `k`: out of the pipe, to the front, and through the decoder.
fn comes<'a>(t: f32, k: usize) -> Svgr<'a> {
    let out = arrive(t, COME[k] - 0.3, COME[k] - 0.05);
    if t > COME[k] {
        small(X0, X0 + PITCH * k as f32, linear(t, COME[k], COME[k] + FALLS))
    } else if k == 0 {
        one_block()
    } else if out > 0.0 {
        square(lerp(X0 + PITCH + 10.0, X0, out), ONE_BLOCK.1)
    } else {
        Svgr::empty()
    }
}

fn square<'a>(x: f32, y: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x} y={y} width={SIDE} height={SIDE} rx="4" fill={SLATE} />)
}

/// The whole file, there at once.
fn file<'a>(x: f32, shown: f32) -> Svgr<'a> {
    at(shown, || {
        let blocks: Vec<Svgr<'a>> = (0..FILE).map(|k| square(x + PITCH * k as f32, ONE_BLOCK.1)).collect();
        fframes::svgr!(<g>{blocks}</g>)
    })
}

/// A block on its way from `x` to `to`, `p` of the way: compressed above the decoder's line, text below it.
fn falling<'a>(x: f32, (to, width): (f32, f32), p: f32) -> Svgr<'a> {
    let (x0, x1) = (lerp(x, to, p), lerp(x + SIDE, to + width, p));
    let (y, h) = (lerp(ONE_BLOCK.1, OUT + 4.0, p), lerp(SIDE, SIDE - 8.0, p));
    let line = DECODER.clamp(y, y + h);
    fframes::svgr!(<g>{slab(x0, x1, y, line - y, SLATE)}{slab(x0, x1, line, y + h - line, TEAL)}</g>)
}

/// Memory for text, empty.
fn buffer<'a>(x: f32, y: f32, width: f32, height: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x} y={y} width={width} height={height} rx="4" fill={CELL} stroke={INK2} stroke-width="2.5" />)
}

/// One block's text into a small buffer of its own.
fn small<'a>(x: f32, to: f32, p: f32) -> Svgr<'a> {
    if p <= 0.0 {
        return Svgr::empty();
    }
    let p = ease(p, 0.0, 1.0);
    fframes::svgr!(<g>{at(linear(p, 0.6, 1.0), || buffer(to, OUT, SIDE, SIDE))}{falling(x, (to + 4.0, SIDE - 8.0), p)}</g>)
}

/// All blocks' text into one long piece.
fn as_one<'a>(x: f32, p: f32) -> Svgr<'a> {
    if p <= 0.0 {
        return Svgr::empty();
    }
    let p = ease(p, 0.0, 1.0);
    let part = (LONG - 8.0) / FILE as f32;
    let parts: Vec<Svgr<'a>> =
        (0..FILE).map(|k| falling(x + PITCH * k as f32, (x + 4.0 + part * k as f32, part), p)).collect();
    fframes::svgr!(<g>
        {at(linear(p, 0.6, 1.0), || buffer(x, OUT, LONG, SIDE))}{parts}
        {(p >= 1.0).then(|| slab(x + 4.0, x + LONG - 4.0, OUT + 4.0, SIDE - 8.0, TEAL))}
    </g>)
}

/// The pipe that a stream comes from; its far end is not seen. When it lies in the reader's lane, its mouth is
/// where the reader is, and it covers what has not been read.
fn pipe<'a>(t: f32) -> Svgr<'a> {
    let now = clock(t);
    let shown = ease(t, 0.35, 0.75) * (1.0 - linear(now, SPAN - 2.0, SPAN));
    if t > RUNS[0].1 {
        return Svgr::empty();
    }
    at(shown, || {
        let lies = ease(t, LIE_DOWN.0, LIE_DOWN.1);
        let (mouth, end) = (lerp(X0 + PITCH, x_at(now), lies), lerp(590.0, x_at(SPAN), lies));
        let (y, h) = between((ONE_BLOCK.1, SIDE), READER, lies);
        let (a, b, on) = (y - 6.0, y + h + 6.0, end + 62.0);
        let solid = format!("M{mouth:.1} {a:.1}H{end:.1}M{mouth:.1} {b:.1}H{end:.1}");
        let dashes = format!("M{:.1} {a:.1}H{on:.1}M{:.1} {b:.1}H{on:.1}", end + 9.0, end + 9.0);
        // The next block looks out of it
        let last = COME[COME.len() - 1];
        let next = arrive(t, last + 0.1, last + 0.5) * (1.0 - lies);
        fframes::svgr!(<g>
            {(next > 0.0).then(|| square(mouth + lerp(10.0, -28.0, next), y + (h - SIDE) / 2.0))}
            {slab(mouth, end, a, b - a, CELL)}
            <path d={solid} fill="none" stroke={INK2} stroke-width="3" />
            <path d={dashes} fill="none" stroke={INK2} stroke-width="3" stroke-dasharray="13 9" />
            <rect x={mouth - 5.0} y={a - 6.0} width="10" height={b - a + 12.0} rx="2" fill={INK2} />
        </g>)
    })
}

/// Time runs from left to right. Its unit is what the reader needs for one block's codes.
const X0: f32 = ONE_BLOCK.0;
const UNIT: f32 = 70.0;
const SPAN: f32 = 15.0;
/// Enough blocks for every lane, whoever works.
const BLOCKS: usize = 30;
/// Workers at first.
const FEW: usize = 3;
/// Top edge and height of the reader's lane.
const READER: (f32, f32) = (284.0, 54.0);

/// The lane of a worker behind the reader, and of a thread that reads for itself.
fn worker(i: usize) -> (f32, f32) {
    (414.0 + 64.0 * i as f32, 54.0)
}

fn own(i: usize) -> (f32, f32) {
    (284.0 + 58.0 * i as f32, 48.0)
}

fn x_at(units: f32) -> f32 {
    X0 + UNIT * units
}

/// How far time has run in the lanes.
fn clock(t: f32) -> f32 {
    along(&CLOCK, t)
}

/// One block's turn: whose lane, since when that is busy with it, and when its reading and the work on it start.
#[derive(Debug, Clone, Copy)]
struct Turn {
    lane: usize,
    from: f32,
    read: f32,
    work: f32,
}

/// Blocks are taken in order, each as soon as it is ready and somebody is free. Returns who takes it, and when.
fn taken(crew: usize, blocks: usize, ready: impl Fn(usize) -> f32, takes: f32) -> Vec<(usize, f32)> {
    let mut free = vec![0.0_f32; crew];
    (0..blocks)
        .map(|k| {
            let lane = (0..crew).min_by(|&a, &b| free[a].total_cmp(&free[b])).expect("somebody works");
            let from = free[lane].max(ready(k));
            free[lane] = from + takes;
            (lane, from)
        })
        .collect()
}

/// One reader reads block after block, `workers` work on them. A block's work takes `work` units.
fn stream(workers: usize, blocks: usize, work: f32) -> Vec<Turn> {
    let turns = taken(workers, blocks, |k| (k + 1) as f32, work);
    turns.into_iter().enumerate().map(|(k, (lane, from))| Turn { lane, from, read: k as f32, work: from }).collect()
}

/// Every thread reads a block's codes and works on it, then takes the next.
fn in_memory(threads: usize, blocks: usize, work: f32) -> Vec<Turn> {
    let turns = taken(threads, blocks, |_| 0.0, 1.0 + work);
    turns.into_iter().map(|(lane, from)| Turn { lane, from, read: from, work: from + 1.0 }).collect()
}

/// When lane `lane` has nothing to do, up to the edge of the picture.
fn gaps(turns: &[Turn], lane: usize, work: f32) -> Vec<(f32, f32)> {
    let mut free = 0.0;
    let mut out = Vec::new();
    for q in turns.iter().filter(|q| q.lane == lane) {
        if q.from > free && free < SPAN {
            out.push((free, q.from.min(SPAN)));
        }
        free = q.work + work;
    }
    out
}

const COUNT: [&str; 11] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

impl Lanes {
    /// Work on a block, in units of reading it.
    fn work(&self) -> f32 {
        let s = &self.0.trace.bench.scanner;
        s.work_cpu_s / s.scan_cpu_s
    }

    /// What all the speeds were measured on.
    fn data(&self) -> String {
        let b = &self.0.trace.bench;
        format!("Speeds: Wikidata JSON, packed {:.0} to 1", b.copy_bytes as f32 / b.copy_compressed as f32)
    }

    /// How many lanes beside the reader's there are at `t`, and who takes which block in them.
    fn crew(&self, t: f32) -> (usize, Vec<Turn>) {
        let bench = &self.0.trace.bench;
        let (many, threads, work) = (bench.scanner.workers, bench.whole.threads, self.work());
        let lanes = if t < MORE.0 { FEW } else if t < OWN.0 { many } else { threads };
        // The blocks are given out anew while time stands at nought
        let turns = if t < MORE.1 {
            stream(FEW, BLOCKS, work)
        } else if t < CLEAR.1 {
            stream(many, BLOCKS, work)
        } else {
            in_memory(threads, BLOCKS, work)
        };
        (lanes, turns)
    }

    /// Top edge and height of a lane. The first ones open out of the decoder's line, later ones out of the last.
    fn lane(&self, i: usize, t: f32) -> (f32, f32) {
        let many = self.0.trace.bench.scanner.workers;
        let there = if i < FEW {
            worker(i)
        } else if i < many {
            between(worker(FEW - 1), worker(i), ease(t, MORE.0, MORE.1))
        } else {
            worker(many - 1)
        };
        between(opened(there, t), own(i), ease(t, OWN.0, OWN.1))
    }

    /// Who works on which block, and who waits, as far as time has run.
    fn lanes<'a>(&'a self, t: f32) -> Svgr<'a> {
        at(ease(t, LIE_DOWN.0, LIE_DOWN.1) * (1.0 - ease(t, HAND_IN.0 - 0.15, HAND_IN.0 + 0.15)), || {
            let (lanes, turns) = self.crew(t);
            let (work, now) = (self.work(), clock(t));
            let empty: Vec<Svgr<'a>> = (0..lanes)
                .map(|i| {
                    let (y, h) = self.lane(i, t);
                    slab(X0, x_at(SPAN), y, h, CELL)
                })
                .collect();
            let waiting: Vec<Svgr<'a>> = (0..lanes)
                .flat_map(|i| gaps(&turns, i, work).into_iter().map(move |gap| (i, gap)))
                .map(|(i, (from, to))| {
                    let (y, h) = self.lane(i, t);
                    waits(x_at(from), x_at(to.min(now)), y, h)
                })
                .collect();
            // Where every lane reads for itself, the block's number is right before the work on it
            let streams = t < CLEAR.1;
            let worked: Vec<Svgr<'a>> = turns
                .iter()
                .enumerate()
                .map(|(k, q)| numbered((q.work, q.work + work), now, self.lane(q.lane, t), TEAL, k, f32::from(streams)))
                .collect();
            let (y, h) = opened(READER, t);
            fframes::svgr!(<g>
                {at(1.0 - ease(t, OWN.0, OWN.0 + 0.3), || slab(X0, x_at(SPAN), y, h, CELL))}
                {empty}
                {at(if streams { 1.0 - ease(t, CLEAR.0, CLEAR.1) } else { 1.0 }, || fframes::svgr!(<g>{waiting}{worked}</g>))}
                {if streams { queue(t, &turns) } else { self.shared(t, &turns) }}
                {self.titles(t)}
            </g>)
        })
    }

    /// In memory the blocks are one file, and every thread searches its part of it for the marks where blocks
    /// begin. Then each block goes to the lane of the thread that will take it, and time comes to it there.
    fn shared<'a>(&'a self, t: f32, turns: &[Turn]) -> Svgr<'a> {
        let (goes, now) = (ease(t, OWN.0, OWN.1), clock(t));
        let blocks: Vec<Svgr<'a>> = turns
            .iter()
            .enumerate()
            .map(|(k, q)| {
                // The picture has the file's first blocks. The ones after them join in at their places.
                let here = (k as f32) < SPAN;
                let from = if here { lerp(k as f32, q.read, goes) } else { q.read };
                let lane = if here { between(READER, self.lane(q.lane, t), goes) } else { self.lane(q.lane, t) };
                let seen = if here { lerp(1.0, PALE, goes) } else { PALE * ease(t, OWN.1 - 0.1, OWN.1 + 0.2) };
                fframes::svgr!(<g>
                    {at(seen, || numbered((from, from + 1.0), SPAN, lane, SLATE, k, 1.0))}
                    {numbered((q.read, q.read + 1.0), now, lane, SLATE, k, 1.0)}
                </g>)
            })
            .collect();
        // Where no thread has looked yet, the file is all of a piece
        let threads = self.0.trace.bench.whole.threads;
        let (y, h) = READER;
        let part = |i: usize, p: f32| x_at(SPAN * (i as f32 + p) / threads as f32);
        let looked = linear(t, SEARCH.0, SEARCH.1);
        let plain: String =
            (0..threads).map(|i| format!("M{:.1} {y}H{:.1}v{h}H{:.1}Z", part(i, looked), part(i, 1.0), part(i, looked))).collect();
        let looks: Vec<Svgr<'a>> = (0..threads)
            .map(|i| fframes::svgr!(<rect x={part(i, looked) - 1.8} y={y - 9.0} width="3.6" height={h + 18.0} fill={RED} />))
            .collect();
        fframes::svgr!(<g>
            {blocks}
            {at(if looked < 1.0 { ease(t, CLEAR.1, CLEAR.1 + 0.3) } else { 0.0 }, || fframes::svgr!(<path d={plain} fill={SLATE} />))}
            {at(window(t, SEARCH.0 - 0.2, SEARCH.1 + 0.2, 0.2), || fframes::svgr!(<g>{looks}</g>))}
        </g>)
    }

    /// Who the lanes belong to.
    fn titles<'a>(&'a self, t: f32) -> Svgr<'a> {
        let bench = &self.0.trace.bench;
        let title = |y: f32, from: f32, to: f32, text: String| {
            at(window(t, from, to, 0.3), || rich(X0, y, 36.0, Anchor::Start, &text))
        };
        // How many threads were asked for, and how many workers the decoder starts for them
        let r = &bench.readers;
        let (few, many) = ((COUNT[r.threads[2]], COUNT[r.stream_workers[2]]), (COUNT[r.threads[4]], COUNT[r.stream_workers[4]]));
        fframes::svgr!(<g>
            {title(262.0, LIE_DOWN.1 - 0.1, CLEAR.1, "one thread reads".to_owned())}
            {title(396.0, HAND_OVER.1, MORE.0 + 0.2, format!("{} threads asked for: {} workers", few.0, few.1))}
            {title(396.0, MORE.0 + 0.2, CLEAR.1, format!("{} threads asked for: mibz2 starts {} workers", many.0, many.1))}
            {title(262.0, CLEAR.1 + 0.05, OWN.0 + 0.1, "the whole file, in memory".to_owned())}
            {title(262.0, OWN.1 - 0.2, SECONDS, format!("{} threads", COUNT[bench.whole.threads]))}
        </g>)
    }

    /// The moment that time has come to, cut across the lanes; block 1, read in one unit and worked on for five
    /// and a half; and the blocks that wait because the reader is far ahead.
    fn marks<'a>(&'a self, t: f32) -> Svgr<'a> {
        let runs = [(RUNS[0].0, RUNS[0].1), (MORE.0, RUNS[1].1), RUNS[2]];
        let shown = runs.iter().map(|&(a, b)| window(t, a - 0.1, b + 0.25, 0.2)).fold(0.0, f32::max);
        let x = x_at(clock(t));
        let cut = |top: f32, bottom: f32| {
            fframes::svgr!(<rect x={x - 1.8} y={top - 9.0} width="3.6" height={bottom - top + 18.0} fill={RED} />)
        };
        let (lanes, _) = self.crew(t);
        let (first, last) = (self.lane(0, t), self.lane(lanes - 1, t));
        let slide = ease(t, HAND_OVER.0, HAND_OVER.1);
        let (y, h) = between(READER, worker(0), slide);
        let (from, to) = (x_at(slide), x_at(1.0 + self.work() * slide));
        fframes::svgr!(<g>
            {at(shown, || cut(first.0, last.0 + last.1))}
            {at(if t < CLEAR.0 { shown } else { 0.0 }, || cut(READER.0, READER.0 + READER.1))}
            {at(window(t, RUNS[0].0 - 0.1, CLOCK[3].0 + 0.35, 0.3), || fframes::svgr!(
                <rect x={from - 2.0} y={y - 4.0} width={to - from + 4.0} height={h + 8.0} rx="7"
                    fill="none" stroke={RED} stroke-width="5" />
            ))}
            {at(window(t, RUNS[0].1 + 0.2, MORE.0 + 0.1, 0.3), || self.ahead())}
        </g>)
    }

    /// With few workers the reader is far ahead: these blocks have been read, and nobody is free.
    fn ahead<'a>(&'a self) -> Svgr<'a> {
        let turns = stream(FEW, SPAN as usize, self.work());
        let first = turns.iter().position(|q| q.work >= SPAN).expect("the reader is ahead");
        bracket(x_at(first as f32) + 3.0, x_at(SPAN) - 3.0, READER.0 - 18.0, "waiting for a worker", 1.0)
    }
}

/// The lane of the one thread that reads. A block that has been read is hatched until a worker takes it: it waits.
fn queue<'a>(t: f32, turns: &[Turn]) -> Svgr<'a> {
    let now = clock(t);
    // With more workers the one thread is no faster: its lane stays, pale where it has not come to again
    let again = (MORE.0..RUNS[1].1).contains(&t);
    let each: Vec<Svgr<'a>> = turns
        .iter()
        .enumerate()
        .take_while(|(_, q)| q.read < SPAN)
        .map(|(k, q)| {
            let (y, h) = READER;
            if t < MORE.0 && now >= q.read + 1.0 && now < q.work {
                let x = x_at(q.read) + UNIT / 2.0;
                return fframes::svgr!(<g>
                    {waits(x_at(q.read), x_at(q.read + 1.0), y, h)}
                    <rect x={x - 21.0} y={y + 9.0} width="42" height={h - 18.0} rx="3" fill={CELL} />
                    {mono(x, y + h / 2.0 + 10.8, 30.0, true, INK, Anchor::Middle, (k + 1).to_string())}
                </g>);
            }
            let bar = |now: f32| numbered((q.read, q.read + 1.0), now, READER, SLATE, k, 1.0);
            fframes::svgr!(<g>{again.then(|| at(PALE, || bar(SPAN)))}{bar(now)}</g>)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// A lane as it opens out of the decoder's line.
fn opened(lane: (f32, f32), t: f32) -> (f32, f32) {
    between((DECODER - 2.0, 4.0), lane, ease(t, LIE_DOWN.0, LIE_DOWN.1))
}

/// A bar for block `k` from one moment to another, as far as `now` and the edge of the picture. The block's
/// number is at its left end, where one can follow it.
fn numbered<'a>((from, to): (f32, f32), now: f32, (y, h): (f32, f32), fill: &'a str, k: usize, named: f32) -> Svgr<'a> {
    let (from, end) = (x_at(from), x_at(to.min(now).min(SPAN)));
    if end - from < 2.5 {
        return Svgr::empty();
    }
    let x = from + UNIT / 2.0;
    fframes::svgr!(<g>
        {busy(from, end, y, h, fill, "")}
        {at(named * linear(end, x + 2.0, x + 20.0), || {
            mono(x, y + h / 2.0 + 10.8, 30.0, true, "#FFFFFF", Anchor::Middle, (k + 1).to_string())
        })}
    </g>)
}

/// The chart beside the lanes: threads to the right, GB/s upwards.
fn plot(threads: f32, rate: f32) -> (f32, f32) {
    (1262.0 + 29.0 * (threads - 1.0), 816.0 - 66.0 * rate)
}

/// A measured curve as far as `threads`, straight from point to point, and where it has come to.
fn curve(points: &[(f32, f32)], threads: f32) -> (String, (f32, f32)) {
    let mut d = String::new();
    let mut head = plot(points[0].0, points[0].1);
    let _ = write!(d, "M{:.1} {:.1}", head.0, head.1);
    for w in points.windows(2).filter(|w| w[0].0 < threads) {
        let p = linear(threads, w[0].0, w[1].0);
        head = plot(lerp(w[0].0, w[1].0, p), lerp(w[0].1, w[1].1, p));
        let _ = write!(d, "L{:.1} {:.1}", head.0, head.1);
    }
    (d, head)
}

impl Lanes {
    /// The two readers' measured rates by thread count. Each run of the lanes draws its part.
    fn chart<'a>(&'a self, t: f32) -> Svgr<'a> {
        at(ease(t, CHART, CHART + 0.3) * (1.0 - ease(t, HAND_IN.0 - 0.15, HAND_IN.0 + 0.15)), || {
            let r = &self.0.trace.bench.readers;
            let points = |rates: &[f32]| -> Vec<(f32, f32)> {
                r.threads.iter().zip(rates).map(|(&n, &rate)| (n as f32, rate)).collect()
            };
            let (stream, memory) = (points(&r.stream), points(&r.in_memory));
            let (most, last) = (stream[stream.len() - 1], memory[memory.len() - 1]);
            let far = lerp(lerp(1.0, 4.0, linear(t, CLIMB.0, CLIMB.1)), most.0, linear(t, FLAT.0, FLAT.1));
            let second = lerp(1.0, last.0, linear(t, RUNS[2].0, RUNS[2].1));
            // The stream's curve steps back for the other's; its name less, to stay readable
            let behind = ease(t, CLEAR.0, CLEAR.0 + 0.5);
            // Names stand at the flat ends, over and under them
            let name = |(threads, rate): (f32, f32), down: f32, text: &str| {
                let (x, y) = plot(threads, rate);
                rich(x + 8.0, y + down, 32.0, Anchor::End, text)
            };
            fframes::svgr!(<g>
                {axes(&r.threads)}
                <g opacity={lerp(1.0, 0.42, behind)}>
                    {self.ceiling(t)}
                    {at(ease(t, CLIMB.0 - 0.15, CLIMB.0), || line(&stream, far))}
                </g>
                {at(ease(t, UNCHANGED, UNCHANGED + 0.3) * lerp(1.0, 0.72, behind), || name(most, 44.0, "a stream"))}
                {at(window(t, UNCHANGED, CLEAR.1, 0.3), || name(most, 86.0, "0.5.36: unchanged"))}
                {at(window(t, OLDER.0, OLDER.1, 0.3), || few_threads(INK2, "up to three threads:", "an older method, without the map"))}
                {at(ease(t, RUNS[2].0 - 0.15, RUNS[2].0), || line(&memory, second))}
                {at(ease(t, RUNS[2].1 + 0.1, RUNS[2].1 + 0.4), || fframes::svgr!(<g>
                    {name(last, -22.0, "in memory")}{name(last, 44.0, "all ten cores busy")}
                </g>))}
                {at(ease(t, FASTER, FASTER + 0.3), || {
                    let times = format!("0.5.36: {} as fast", times(&self.0.trace.bench));
                    few_threads(INK, &times, "as 0.5.35, up to three threads")
                })}
            </g>)
        })
    }

    /// The rate that one reader allows, however many work behind it.
    fn ceiling<'a>(&'a self, t: f32) -> Svgr<'a> {
        let rate = self.0.trace.bench.scanner.ceiling;
        let (from, y) = plot(0.3, rate);
        let end = plot(20.0, rate).0 + 8.0;
        let to = lerp(from, end, ease(t, CEILING, CEILING + 0.4));
        at(ease(t, CEILING, CEILING + 0.1), || fframes::svgr!(<g>
            <path d={format!("M{from:.1} {y:.1}H{to:.1}")} fill="none" stroke={SLATE} stroke-width="2.6"
                stroke-dasharray="11 8" />
            {at(window(t, CEILING + 0.2, CLEAR.1, 0.3), || fframes::svgr!(<g>
                {rich(end, y - 60.0, 34.0, Anchor::End, "one thread reads:")}
                {rich(end, y - 22.0, 34.0, Anchor::End, &format!("at most {rate:.1} GB/s"))}
            </g>))}
        </g>))
    }
}

/// A bracket over one, two and three threads, and what is said about them.
fn few_threads<'a>(ink: &'a str, first: &str, second: &str) -> Svgr<'a> {
    let (x0, x1, y) = (plot(1.0, 0.0).0 - 9.0, plot(3.0, 0.0).0 + 9.0, 793.0);
    let d = format!("M{x0:.1} {:.1}V{y}H{:.1}M{x1:.1} {:.1}V{y}", y - 9.0, x1 + 22.0, y - 9.0);
    fframes::svgr!(<g>
        <path d={d} fill="none" stroke={ink} stroke-width="2.6" />
        {serif(x1 + 32.0, y - 32.0, 32.0, ink, Anchor::Start, first)}
        {serif(x1 + 32.0, y + 8.0, 32.0, ink, Anchor::Start, second)}
    </g>)
}

/// Three quiet marks, and the thread counts that were measured, at their true distances.
fn axes<'a>(threads: &[usize]) -> Svgr<'a> {
    let (left, right) = (plot(0.3, 0.0).0, plot(20.4, 0.0).0);
    let marks: Vec<Svgr<'a>> = [(4.0, "4"), (8.0, "8 GB/s")]
        .into_iter()
        .map(|(rate, text)| {
            let y = plot(1.0, rate).1;
            fframes::svgr!(<g>
                <rect x={left} y={y - 0.8} width={right - left} height="1.6" fill={HAIR} />
                {mono(left, y - 9.0, 28.0, false, INK2, Anchor::Start, text)}
            </g>)
        })
        .collect();
    let counts: Vec<Svgr<'a>> = threads
        .iter()
        .map(|&n| {
            let (x, y) = plot(n as f32, 0.0);
            fframes::svgr!(<g>
                <rect x={x - 1.2} y={y} width="2.4" height="9" fill={INK2} />
                {mono(x, y + 40.0, 28.0, false, INK2, Anchor::Middle, n.to_string())}
            </g>)
        })
        .collect();
    let y = plot(1.0, 0.0).1;
    fframes::svgr!(<g>
        {marks}{counts}
        <rect x={left} y={y - 1.2} width={right - left} height="2.4" fill={INK2} />
        {rich(right - 4.0, y + 76.0, 32.0, Anchor::End, "threads")}
    </g>)
}

/// A curve in ink, a point at every measurement it has passed, and a dot at its head.
fn line<'a>(points: &[(f32, f32)], threads: f32) -> Svgr<'a> {
    let (d, head) = curve(points, threads);
    let passed: Vec<Svgr<'a>> = points
        .iter()
        .filter(|p| p.0 <= threads)
        .map(|p| {
            let (x, y) = plot(p.0, p.1);
            fframes::svgr!(<circle cx={x} cy={y} r="6.5" fill={INK} stroke={PAPER} stroke-width="2" />)
        })
        .collect();
    fframes::svgr!(<g>
        <path d={d} fill="none" stroke={INK} stroke-width="5" stroke-linejoin="round" />
        {passed}
        <circle cx={head.0} cy={head.1} r="9" fill={INK} stroke={PAPER} stroke-width="2.5" />
    </g>)
}

/// The reader's buffers go round this track: its middle, half its straight length, its radius.
const TRACK: (f32, f32, f32, f32) = (440.0, 358.0, 240.0, 80.0);
const BUFFERS: usize = 5;
const BOX: (f32, f32) = (72.0, 54.0);
/// The first buffers filled, and the blocks whose text goes into them: the first block is the furthest on.
const FIRST: [usize; 3] = [2, 1, 0];

/// The result: one long piece of memory, from margin to margin; and under its few buffers a reader's, to the same
/// scale.
const RESULT: (f32, f32, f32, f32) = (92.0, 1736.0, 680.0, 64.0);
const REUSED: f32 = 492.0;
/// Pages one by one at first, and how wide they are then.
const ONE_BY_ONE: f32 = 3.0;
const PAGE: f32 = 62.0;

/// Where on the track a buffer is, and which part of it is full: it fills on the left and empties on the right.
fn on_track(lap: f32) -> ((f32, f32), (f32, f32)) {
    let (cx, cy, half, r) = TRACK;
    let (arc, straight) = (PI * r, 2.0 * half);
    let mut s = lap.rem_euclid(1.0) * 2.0 * (arc + straight);
    if s < arc {
        let a = s / r;
        return ((cx - half - r * a.sin(), cy + r * a.cos()), (0.0, s / arc));
    }
    s -= arc;
    if s < straight {
        return ((cx - half + s, cy - r), (0.0, 1.0));
    }
    s -= straight;
    if s < arc {
        let a = s / r;
        return ((cx + half + r * a.sin(), cy - r * a.cos()), (s / arc, 1.0));
    }
    ((cx + half - (s - arc), cy + r), (1.0, 1.0))
}

/// How a result is written: so many threads, each at a block of its own, one round of blocks after another.
#[derive(Debug, Clone, Copy)]
struct Written {
    /// Pages in a block.
    block: f32,
    blocks: usize,
    threads: usize,
}

impl Written {
    /// Pages that a thread has written when all is done.
    fn each(&self) -> f32 {
        self.blocks.div_ceil(self.threads) as f32 * self.block
    }

    /// Pages of block `b` that are written once every thread has written `each`.
    fn of_block(&self, b: usize, each: f32) -> f32 {
        (each - (b / self.threads) as f32 * self.block).clamp(0.0, self.block)
    }

    /// Pages of the result that have been touched by then.
    fn touched(&self, each: f32) -> usize {
        (0..self.blocks).map(|b| f64::from(self.of_block(b, each))).sum::<f64>().ceil() as usize
    }
}

impl Lanes {
    /// Four copies hold nothing but blocks of full size, and one page is 4 KiB.
    fn written(&self) -> Written {
        let bench = &self.0.trace.bench;
        let block = self.0.trace.block.out_bytes as f32 / 4096.0;
        let blocks = (bench.touch.output_pages as f32 / block).round() as usize;
        Written { block, blocks, threads: bench.whole.threads }
    }

    /// A reader's few buffers, used again and again; below, one large result, and every page of it is new.
    fn pages<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < HAND_IN.0 - 0.15 {
            return Svgr::empty();
        }
        let touch = &self.0.trace.bench.touch;
        let (x, width, y, h) = RESULT;
        let few = width * touch.pool_page_faults as f32 / touch.output_pages as f32;
        let written = self.written();
        fframes::svgr!(<g>
            // At the end the result itself goes on: it is four copies of the file
            {at(if t < COPIES.0 { ease(t, ROUND.0, ROUND.0 + 0.3) } else { 0.0 }, || self.result(t))}
            {at(1.0 - ease(t, COPIES.0 - 0.15, COPIES.0 + 0.1), || fframes::svgr!(<g>
                {self.round(t)}
                {at(ease(t, ROUND.0, ROUND.0 + 0.3), || rich(x, y - 18.0, 36.0, Anchor::Start, "one large result"))}
                {at(ease(t, WIDER.0 + 0.3, WIDER.0 + 0.6), || {
                    let (pages, by) = (thousands(written.touched(self.each(t))), COUNT[written.threads]);
                    rich(x + width, y - 18.0, 36.0, Anchor::End, &format!("`{pages}` new pages, by {by} threads"))
                })}
                {at(ease(t, FULL + 0.05, FULL + 0.35), || fframes::svgr!(<g>
                    {slab(x, x + few, REUSED, h, TEAL)}
                    {rich(x + few + 20.0, REUSED + h / 2.0 + 12.0, 36.0, Anchor::Start, "a few thousand new pages")}
                </g>))}
            </g>))}
        </g>)
    }

    /// Filled, handed over, emptied, given back. The first text comes out of the lanes.
    fn round<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (cx, cy, half, r) = TRACK;
        let (left, right, top, bottom) = (cx - half, cx + half, cy - r, cy + r);
        let track = format!("M{left} {top}H{right}A{r} {r} 0 0 1 {right} {bottom}H{left}A{r} {r} 0 0 1 {left} {top}Z");
        let (come, turned) = (ease(t, HAND_IN.0, HAND_IN.1), 0.05 + 0.6 * ease(t, ROUND.0, ROUND.1));
        let work = self.work();
        let turns = in_memory(self.0.trace.bench.whole.threads, BLOCKS, work);
        let each: Vec<Svgr<'a>> = (0..BUFFERS)
            .map(|k| {
                let ((x, y), (a, b)) = on_track(turned + k as f32 / BUFFERS as f32);
                let (w, h) = BOX;
                let (x, y) = (x - w / 2.0, y - h / 2.0);
                let (x0, x1) = (x + 5.0 + (w - 10.0) * a, x + 5.0 + (w - 10.0) * b);
                let text = FIRST.get(k).filter(|_| come < 1.0).map_or_else(
                    || slab(x0, x1, y + 5.0, h - 10.0, TEAL),
                    |&block| {
                        let q = turns[block];
                        let (from, to) = (x_at(q.work) + 1.0, x_at(q.work + work) - 1.0);
                        let (top, high) = between(own(q.lane), (y + 5.0, h - 10.0), come);
                        slab(lerp(from, x0, come), lerp(to, x1, come), top, high, TEAL)
                    },
                );
                fframes::svgr!(<g>{at(ease(come, 0.5, 1.0), || buffer(x, y, w, h))}{text}</g>)
            })
            .collect();
        let label = |k: usize| ["the first two calls:", "the same few buffers"][k];
        fframes::svgr!(<g>
            <path d={track} fill="none" stroke={HAIR} stroke-width="3" opacity={ease(come, 0.5, 1.0)} />
            {at(ease(t, ROUND.0, ROUND.0 + 0.3), || fframes::svgr!(<g>
                {rich(cx, cy - 7.0, 32.0, Anchor::Middle, label(0))}{rich(cx, cy + 29.0, 32.0, Anchor::Middle, label(1))}
            </g>))}
            {each}
        </g>)
    }

    /// How wide a page is on screen: the look widens from a few of them to all.
    fn page(&self, t: f32) -> f32 {
        let end = RESULT.1 / self.0.trace.bench.touch.output_pages as f32;
        PAGE * (end / PAGE).powf(ease(t, WIDER.0, WIDER.1))
    }

    /// Pages written so far. While the look widens, the part of the picture that is written grows evenly.
    fn done(&self, t: f32) -> f32 {
        let shown = |t: f32| lerp(ONE_BY_ONE * PAGE, 0.4 * RESULT.1, linear(t, WIDER.0, WIDER.1)) / self.page(t);
        if t < WIDER.0 {
            along(&[(PAGES.0, 0.0), (PAGES.1, ONE_BY_ONE)], t)
        } else if t < WIDER.1 {
            shown(t)
        } else {
            along(&[(WIDER.1, shown(WIDER.1)), (FULL, self.0.trace.bench.touch.output_pages as f32)], t)
        }
    }

    /// Pages that every thread has written by then.
    fn each(&self, t: f32) -> f32 {
        self.done(t) / self.0.trace.bench.touch.output_pages as f32 * self.written().each()
    }

    /// The result: pages one by one; and from far, all of it, where ten threads write, each at a block of its own.
    fn result<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (x, width, y, h) = RESULT;
        let (w, each, page, done) = (self.written(), self.each(t), self.page(t), self.done(t));
        let block = w.block * page;
        let here = |pages: f32| (x + pages * page).min(x + width);
        // One by one, a page is brought in when it is touched for the first time; then it is written
        let slowly = t < PAGES.1;
        let near = if slowly { done.floor() + linear(done.fract(), 0.5, 1.0) } else { done };
        let full = (each / w.block + 1e-3) as usize * w.threads;
        let far = 1.0 - linear(block, 25.0, 60.0);
        let writing: Vec<Svgr<'a>> = (full..(full + w.threads).min(w.blocks))
            .map(|b| {
                let from = b as f32 * w.block;
                slab(here(from), here(from + w.of_block(b, each)), y, h, TEAL)
            })
            .collect();
        let grid = |step: f32| {
            let d: String = (1..=(width / step) as usize).map(|k| format!("M{:.1} {y}v{h}", x + k as f32 * step)).collect();
            fframes::svgr!(<path d={d} fill="none" stroke={HAIR} stroke-width="2" />)
        };
        fframes::svgr!(<g>
            {slab(x, x + width, y, h, CELL)}
            {(slowly && done > 0.0).then(|| waits(here(done.floor()), here(done.floor() + 1.0), y, h))}
            {at(1.0 - far, || slab(x, here(near), y, h, TEAL))}
            {at(far, || fframes::svgr!(<g>{slab(x, here(full as f32 * w.block), y, h, TEAL)}{writing}</g>))}
            {at(linear(page, 5.0, 14.0), || grid(page))}
            <rect x={x} y={y} width={width} height={h} rx="3" fill="none" stroke={INK2} stroke-width="2.5" />
        </g>)
    }
}

/// The three sizes: left edge and width of a copy, and the top of each row. The last one is for 0.5.36.
const COPY: (f32, f32) = (284.0, 150.0);
const ROWS: [f32; 4] = [290.0, 420.0, 550.0, 680.0];
const TALL: f32 = 60.0;
/// The limit's line starts here, under its name.
const TOP: f32 = 268.0;
/// What is said about a row stands to the right of the longest one.
const BESIDE: f32 = 1512.0;

fn copy_at(copies: f32) -> f32 {
    COPY.0 + COPY.1 * copies
}

/// One copy of the file, number `k` of a row, as far as `to`.
fn copy<'a>(k: f32, to: f32, y: f32) -> Svgr<'a> {
    slab(copy_at(k) + 1.5, (copy_at(k + 1.0) - 1.5).min(copy_at(to)), y, TALL, TEAL)
}

impl Lanes {
    /// One copy, four, eight; and the length at which 0.5.35 had to start again.
    fn sizes<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < COPIES.0 {
            return Svgr::empty();
        }
        at(1.0 - ease(t, LEAVE.0, LEAVE.1), || {
            let split = ease(t, SPLIT.0, SPLIT.1);
            let one = ease(t, ONE, ONE + 0.5);
            // Four copies come down as one, and four more slide out from behind them
            let (down, out) = (ease(t, EIGHT.0, EIGHT.0 + 0.5), ease(t, EIGHT.1, EIGHT.1 + 0.55));
            let eight = || {
                let y = lerp(ROWS[1], ROWS[2], down);
                let first: Vec<Svgr<'a>> = (0..4).map(|k| copy(k as f32, 8.0, y)).collect();
                let more: Vec<Svgr<'a>> = (0..4)
                    .map(|k| {
                        let (x0, x1) = (copy_at(k as f32 + 4.0 * out) + 1.5, copy_at(k as f32 + 1.0 + 4.0 * out) - 1.5);
                        slab(x0.max(copy_at(4.0) + 1.5), x1, y, TALL, TEAL)
                    })
                    .collect();
                fframes::svgr!(<g>{first}{more}</g>)
            };
            fframes::svgr!(<g>
                {at(if down > 0.0 { 1.0 - split } else { 0.0 }, eight)}
                // They come out from under the row of four, which a rim of paper sets off from them
                {(one > 0.0).then(|| fframes::svgr!(<g>
                    {copy(0.0, 1.0, lerp(ROWS[1], ROWS[0], one))}
                    {slab(copy_at(0.0) - 2.5, copy_at(4.0) + 2.5, ROWS[1] - 4.0, TALL + 8.0, PAPER)}
                </g>))}
                {four_copies(ease(t, COPIES.0, COPIES.1))}
                {self.size(0, ease(t, ONE + 0.4, ONE + 0.7), split)}
                {self.size(1, ease(t, COPIES.1 - 0.05, COPIES.1 + 0.25), split)}
                {self.size(2, ease(t, EIGHT.1 + 0.5, EIGHT.1 + 0.8), split)}
                {self.race(t, split)}{self.limit(t, split)}{self.figures(t)}
            </g>)
        })
    }

    /// How many copies row `i` has, and how much text that is.
    fn size<'a>(&'a self, i: usize, shown: f32, split: f32) -> Svgr<'a> {
        at(shown, || {
            let size = &self.0.trace.bench.whole.sizes[i];
            let y = ROWS[i] + TALL / 2.0;
            // Two versions need room, and eight copies two rows
            let middle = if i == 2 { lerp(y, (ROWS[2] + ROWS[3] + TALL) / 2.0, split) } else { y };
            let name = format!("×{}", size.copies);
            // What is counted is the result, not the file: said once
            let amount = format!("`{}`{}", amount(size.bytes), if i == 0 { " decoded" } else { "" });
            fframes::svgr!(<g>
                {mono(lerp(COPY.0 - 18.0, 140.0, split), middle + 14.0, 40.0, true, INK, Anchor::End, name)}
                {at(1.0 - split, || rich(copy_at(size.copies as f32) + 20.0, y + 11.0, 36.0, Anchor::Start, &amount))}
            </g>)
        })
    }

    /// The length up to which 0.5.35 wrote its result directly.
    fn limit<'a>(&'a self, t: f32, split: f32) -> Svgr<'a> {
        at(ease(t, LIMIT.0, LIMIT.0 + 0.2), || {
            let bytes = self.0.trace.bench.whole.limit_bytes;
            let x = copy_at(self.limit_copies());
            let bottom = lerp(ROWS[2], ROWS[3], split) + TALL + 22.0;
            let d = format!("M{x:.1} {TOP}V{:.1}", lerp(TOP, bottom, ease(t, LIMIT.0, LIMIT.1)));
            fframes::svgr!(<g>
                <path d={d.clone()} fill="none" stroke={PAPER} stroke-width="9" />
                <path d={d} fill="none" stroke={INK} stroke-width="3.5" stroke-dasharray="11 8" />
                {rich(x, TOP - 14.0, 36.0, Anchor::Middle, &format!("{} GiB of result", bytes >> 30))}
            </g>)
        })
    }

    fn limit_copies(&self) -> f32 {
        let bench = &self.0.trace.bench;
        bench.whole.limit_bytes as f32 / bench.copy_bytes as f32
    }

    /// Eight copies in 0.5.35: seconds of the film until it drops what it has, and until it is done. The first
    /// attempt goes at the pace of four copies, which it finished in one go; the rest of the measured time is the
    /// second.
    fn old_takes(&self) -> (f32, f32) {
        let [_, four, eight] = &self.0.trace.bench.whole.sizes[..] else { panic!("three sizes") };
        // Seconds of the film for one copy at one GB/s
        let scale = NEW_TAKES * eight.after / eight.copies as f32;
        (self.limit_copies() * scale / four.before, eight.copies as f32 * scale / eight.before)
    }

    /// Eight copies in both versions, on one clock. 0.5.35 goes the same way up to the limit, drops that, and
    /// decodes all of it again as a stream.
    fn race<'a>(&'a self, t: f32, split: f32) -> Svgr<'a> {
        at(split, || {
            let (dropped, done) = self.old_takes();
            let (dropped, done, limit) = (RACE + dropped, RACE + done, self.limit_copies());
            let new = 8.0 * linear(t, RACE, RACE + NEW_TAKES);
            let old = if t < dropped { limit * linear(t, RACE, dropped) } else { 8.0 * linear(t, dropped, done) };
            let falls = ease(t, dropped, dropped + 0.55);
            let filled = |y: f32, to: f32| -> Vec<Svgr<'a>> { (0..8).map(|k| copy(k as f32, to, y)).collect() };
            let row = |y: f32, to: f32| {
                let empty: Vec<Svgr<'a>> = (0..8)
                    .map(|k| {
                        let x = copy_at(k as f32) + 2.5;
                        fframes::svgr!(<rect x={x} y={y + 1.0} width={COPY.1 - 5.0} height={TALL - 2.0} rx="3"
                            fill={CELL} stroke={HAIR} stroke-width="2" />)
                    })
                    .collect();
                fframes::svgr!(<g>{empty}{filled(y, to)}</g>)
            };
            fframes::svgr!(<g>
                {row(lerp(ROWS[2], ROWS[3], split), new)}{row(ROWS[2], old)}
                // What it drops stays below, thin and pale: the reason for its speed
                {at(if t < dropped { 0.0 } else { lerp(1.0, 0.4, falls) }, || {
                    let (y, high) = between((ROWS[2], TALL), (ROWS[2] + TALL + 26.0, 14.0), falls);
                    slab(copy_at(0.0) + 1.5, copy_at(limit) - 4.0, y, high, TEAL)
                })}
                {at(ease(t, dropped + 0.4, dropped + 0.7), || {
                    rich(copy_at(limit) + 16.0, ROWS[2] + TALL + 43.0, 34.0, Anchor::Start, "thrown away")
                })}
                {at(ease(t, SPLIT.1 - 0.1, SPLIT.1 + 0.15), || fframes::svgr!(<g>
                    {mono(COPY.0 - 14.0, ROWS[2] + TALL / 2.0 + 12.0, 34.0, false, INK, Anchor::End, "0.5.35")}
                    {mono(COPY.0 - 14.0, ROWS[3] + TALL / 2.0 + 12.0, 34.0, true, INK, Anchor::End, "0.5.36")}
                </g>))}
                {at(window(t, dropped + 0.1, done, 0.25), || {
                    rich(BESIDE, ROWS[2] + TALL / 2.0 + 12.0, 36.0, Anchor::Start, "again, as a stream")
                })}
            </g>)
        })
    }

    /// The speeds: of eight copies as each version is done, at the end of its row; of the others when both are.
    fn figures<'a>(&'a self, t: f32) -> Svgr<'a> {
        let done = RACE + self.old_takes().1;
        let set = |row: f32, from: f32, text: String| {
            at(ease(t, from, from + 0.3), || rich(BESIDE, row + TALL / 2.0 + 12.0, 36.0, Anchor::Start, &text))
        };
        let [one, four, eight] = &self.0.trace.bench.whole.sizes[..] else { panic!("three sizes") };
        fframes::svgr!(<g>
            {set(ROWS[3], RACE + NEW_TAKES, speed(eight.after))}{set(ROWS[2], done + 0.1, speed(eight.before))}
            {set(ROWS[0], done + 0.5, as_before(one.before, one.after))}
            {set(ROWS[1], done + 0.7, as_before(four.before, four.after))}
        </g>)
    }

    /// Where the figures come from.
    fn sources<'a>(&'a self, t: f32) -> Svgr<'a> {
        let line = |text: &str, shown: f32| (shown > 0.0).then(|| source(text, shown));
        let [curves, limit, faster, pages, call] = sources(&self.0.trace.bench);
        fframes::svgr!(<g>
            {line(&curves, window(t, CHART, CEILING, 0.3))}
            {line(&limit, window(t, CEILING, FASTER, 0.3))}
            {line(&faster, window(t, FASTER, HAND_IN.0 + 0.15, 0.3))}
            {line(&pages, window(t, WIDER.1 - 0.1, COPIES.0 + 0.1, 0.3))}
            {line(&call, window(t, RACE - 0.3, LEAVE.1, 0.4))}
        </g>)
    }
}

/// What was measured, and how: the curves; with the one thread's limit; with what 0.5.36 gained at few threads; the
/// pages; the call for one result.
pub(crate) fn sources(b: &Bench) -> [String; 5] {
    let on = b.machine.split([' ', ',']).find(|w| w.contains('-')).unwrap_or(&b.machine);
    let capital = |n: usize| COUNT[n][..1].to_uppercase() + &COUNT[n][1..];
    let curves = format!(
        "Lanes: a model, every block alike. Curves: {} copies in memory, blocks lent, {on}, pinned up to {} threads",
        COUNT[b.readers.copies], COUNT[b.readers.pinned]
    );
    let limit = format!("{curves}. One thread’s limit: {}", b.scanner.version.trim_start_matches('v'));
    // The curves are of four copies; at one to three threads both versions were timed on one copy alone
    let faster = format!("{curves}. {}: {} copy", times(b), COUNT[b.changed.copies]);
    let pages = format!("{} copies, 4 KiB a page, {on}. The small buffers with four threads", capital(b.touch.copies));
    let call = format!("The call alone, {} threads, not pinned, {on}. Not the clock of the curves", COUNT[b.whole.threads]);
    [curves, limit, faster, pages, call]
}

/// A speed, and one that both versions have, but for noise.
pub(crate) fn speed(rate: f32) -> String {
    format!("`{rate:.1}` GB/s")
}

pub(crate) fn as_before(before: f32, after: f32) -> String {
    assert!((after / before - 1.0).abs() < 0.02, "{before} and {after} are not the same speed");
    format!("{}, as before", speed(after))
}

/// How many times as fast 0.5.36 is in memory at one to three threads, least to most.
pub(crate) fn times(b: &Bench) -> String {
    let times = b.changed.in_memory[..3].iter().map(|r| 1.0 / r);
    let (least, most) = times.fold((f32::MAX, 0.0_f32), |(a, b), x| (a.min(x), b.max(x)));
    format!("{least:.1} to {most:.1} times")
}

/// The result, four copies long, becomes the row of four copies.
fn four_copies<'a>(p: f32) -> Svgr<'a> {
    let (x, width, y, h) = RESULT;
    let part = width / 4.0;
    let each: Vec<Svgr<'a>> = (0..4)
        .map(|k| {
            let k = k as f32;
            let (from, to) = (lerp(x + part * k, copy_at(k) + 1.5, p), lerp(x + part * (k + 1.0), copy_at(k + 1.0) - 1.5, p));
            slab(from, to, lerp(y, ROWS[1], p), lerp(h, TALL, p), TEAL)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// Decoded bytes as MB or GB.
fn amount(bytes: usize) -> String {
    let mega = bytes as f64 / 1e6;
    if mega < 1000.0 { format!("{mega:.0} MB") } else { format!("{:.2} GB", mega / 1000.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    fn scene() -> Lanes {
        Lanes(World::new(Trace::load()))
    }

    /// The lanes' model against the stream's measured curve: three workers at four threads, seven at ten.
    #[test]
    fn the_queue_gives_the_measured_rates() {
        let s = scene();
        let (b, blocks) = (&s.0.trace.bench, s.written().blocks);
        assert_eq!((b.readers.stream_workers[2], b.readers.stream_workers[4]), (FEW, b.scanner.workers));
        let rate = |workers: usize| {
            let last = *stream(workers, blocks, s.work()).last().expect("blocks");
            b.scanner.ceiling * blocks as f32 / (last.work + s.work())
        };
        assert!((rate(FEW) / b.readers.stream[2] - 1.0).abs() < 0.05, "{}", rate(FEW));
        assert!((rate(b.scanner.workers) / b.readers.stream[4] - 1.0).abs() < 0.02, "{}", rate(b.scanner.workers));
        assert!(rate(b.scanner.workers) < b.scanner.ceiling);
    }

    /// After its first block, three workers never wait, and each of seven does: for the seventh block after it.
    #[test]
    fn seven_workers_wait_and_ten_threads_in_memory_do_not() {
        let s = scene();
        let (b, work) = (&s.0.trace.bench, s.work());
        let first = |turns: &[Turn], lane: usize| {
            gaps(turns, lane, work).into_iter().find(|g| g.0 > 0.0).map(|(from, to)| to - from)
        };
        let (many, threads) = (b.scanner.workers, b.whole.threads);
        let (few, more) = (stream(FEW, BLOCKS, work), stream(many, BLOCKS, work));
        assert!((0..FEW).all(|i| first(&few, i).is_none()));
        assert!((0..many).all(|i| (first(&more, i).expect("a wait") - (many as f32 - work)).abs() < 1e-3));
        let own = in_memory(threads, BLOCKS, work);
        assert!((0..threads).all(|i| gaps(&own, i, work).is_empty()));
    }

    #[test]
    fn every_page_is_written_once() {
        let s = scene();
        let w = s.written();
        assert_eq!(w.touched(w.each()), s.0.trace.bench.touch.output_pages);
        assert_eq!(w.touched(0.0), 0);
        assert_eq!(w.blocks * s.0.trace.block.out_bytes / 1_000_000, s.0.trace.bench.whole.sizes[1].bytes / 1_000_000);
    }

    #[test]
    fn what_is_said_about_the_new_version() {
        let s = scene();
        let changed = &s.0.trace.bench.changed;
        assert!((changed.stream_10 - 1.0).abs() < 0.01);
        assert_eq!(times(&s.0.trace.bench), "1.7 to 1.9 times");
        assert_eq!(s.data(), "Speeds: Wikidata JSON, packed 18 to 1");
    }

    /// Both curves have gone flat before the axis ends: one at the one thread's limit, one with every core busy.
    #[test]
    fn both_curves_end_flat() {
        let r = &scene().0.trace.bench.readers;
        let ten = r.threads.iter().position(|&n| n == r.pinned).expect("ten threads");
        let flat = |rates: &[f32], from: usize| rates[from..].iter().all(|x| (x / rates[ten] - 1.0).abs() < 0.025);
        assert!(flat(&r.stream, ten - 1) && flat(&r.in_memory, ten) && !flat(&r.in_memory, ten - 1));
        assert!(r.in_memory_cores_busy > 9.5);
    }

    #[test]
    fn both_versions_run_at_their_measured_rates() {
        let s = scene();
        let eight = &s.0.trace.bench.whole.sizes[2];
        let (dropped, done) = s.old_takes();
        assert!((done / NEW_TAKES - eight.after / eight.before).abs() < 1e-3);
        assert!(dropped < done && RACE + done < LEAVE.0);
    }
}
