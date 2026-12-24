//! One real block, measured: rows kept, words written, and where the time goes.
//!
//! Two bars carry the scene. The lower one is always the whole: the block's rows, the letters of its
//! text, one thread's time. The upper one is the few: the kept rows, their hops, one word.

use crate::kit::act::Act;
use crate::kit::bar::{Bar, Part};
use crate::kit::caption::Cue;
use crate::kit::frame::{BLOCK, REAL, counter, heading, source, tag, thousands};
use crate::kit::look::{Anchor, CELL, GOLD, HAIR, INK, PAPER, RED, SLATE, mono, rich};
use crate::kit::ribbon::{curve, stroke};
use crate::kit::stage::{ONE_BLOCK, World, one_block};
use crate::kit::time::{ease, lerp, linear, window};
use crate::trace::{Bench, Block};
use fframes::Svgr;
use std::fmt::Write;
use std::sync::Arc;

#[derive(Debug)]
pub struct Work(pub Arc<World>);

const SECONDS: f32 = 30.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.2,
        text: "A real block: of 899,931 rows, 89,874 are [kept].",
        say: "In the real block, one row in ten is kept, and the table shrinks with them.",
    },
    Cue {
        from: 5.8,
        to: 11.5,
        text: "Most hops write one letter.\n7.5% of them write 86% of the text.",
        say: "Five hops in six write one letter. But one in thirteen writes a long word: most of the text.",
    },
    Cue {
        from: 12.0,
        to: 16.2,
        text: "These 320 letters are written 161 times.",
        say: "This word of 320 letters is stored once and written 161 times.",
    },
    Cue {
        from: 17.2,
        to: 22.4,
        text: "On one thread, building the map costs more than following it.",
        say: "Building the map takes 29 per cent of one thread's time; following it and writing, 26.",
    },
    Cue {
        from: 22.8,
        to: 29.6,
        text: "Ten times fewer steps is not ten times faster:\nevery byte is still unpacked, written and checked.",
        say: "A tenth of the steps is not a tenth of the time. Every byte is still unpacked, written and checked.",
    },
];

/// The picture pulls back from the miniature to the real block, as in Ribbons.
const BACK: (f32, f32) = (0.3, 1.7);
/// The kept rows' entries leave the table of all rows and close up.
const CLOSE: (f32, f32) = (2.4, 3.9);
/// The short table is seen from near: one hop for each kept row. The other bar is now the text, not yet written.
/// From here on "17 or more" counts letters, so the corner no longer says it of runs.
const HOPS: (f32, f32) = (5.2, 6.1);
/// Each kind of hop writes its part of the text.
const KINDS: [(f32, f32); 3] = [(6.8, 7.9), (8.1, 9.0), (9.2, 10.4)];
/// One of the long words comes out. Its copies go to their places: the first alone, then the others.
const WORD: (f32, f32) = (11.5, 12.6);
const COPIES: (f32, f32) = (13.2, 15.2);
/// The text's bar becomes a bar of time, and one thread's time runs through it.
const TURN: (f32, f32) = (16.2, 17.1);
const RUN: (f32, f32) = (17.3, 19.5);
/// The outline of `follow it and write` is laid over `build the map`.
const COMPARE: (f32, f32) = (20.1, 21.4);
/// The shares have been read, and leave with their source. Following and writing are cut apart.
const READ: f32 = 22.4;
const CUT: (f32, f32) = (23.0, 23.4);
/// What the kept rows changed is lifted out, the rest closes up, and it is set down behind.
const SORT: (f32, f32) = (23.7, 25.3);
/// The bar becomes one piece, and then a small square.
const MERGE: (f32, f32) = (28.7, 29.05);
const FOLD: (f32, f32) = (29.0, 29.8);

/// The few and the whole, from margin to margin; and the whole again, once it is time.
const FEW: Bar = Bar { x: 92.0, y: 250.0, width: 1736.0, height: 84.0 };
const ALL: Bar = Bar { x: 92.0, y: 640.0, width: 1736.0, height: 84.0 };
const TIME: Bar = Bar { x: 92.0, y: 396.0, width: 1736.0, height: 160.0 };

/// The rows run down the block's bar in columns this wide, one column after another. So every
/// stretch of kept rows stands at its true place and covers its true share of the bar.
const GRAIN: f32 = 2.0;

/// Bytes of an entry, in the table of all rows and in that of the kept rows.
const ENTRY: usize = 4;

/// The gold edge of the hops' bar: each hop starts on a kept row.
const EDGE: f32 = 12.0;

/// Slate printed thinner.
const HALF: &str = "#8A9199";
const PALE: &str = "#C2C3BF";

/// The word as a block of text: letters a line, their size, from line to line, and the rim around them.
const LINE: usize = 64;
const TYPE: f32 = 28.0;
const LEAD: f32 = 38.0;
const RIM: f32 = 24.0;

impl Act for Work {
    const NAME: &'static str = "Work";
    const CHAPTER: Option<&'static str> = Some("Where the work goes");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t >= FOLD.1 {
            return one_block();
        }
        fframes::svgr!(<g>
            {heading(t, "Where the work goes")}
            {tag(REAL, window(t, BACK.1 - 0.4, HOPS.0, 0.4))}
            {tag(BLOCK, window(t, HOPS.0, TURN.0 + 0.4, 0.4))}
            {self.miniature(t)}
            {vessel(t)}
            {self.tables(t)}
            {self.hops(t)}
            {self.word(t)}
            {self.time(t)}
        </g>)
    }
}

/// The lower bar while it holds nothing yet: first the text that will be written, then the time that will pass.
/// While one word is looked at, it is the whole text, in one piece.
fn vessel<'a>(t: f32) -> Svgr<'a> {
    if t <= HOPS.0 || t >= RUN.1 {
        return Svgr::empty();
    }
    let turned = ease(t, TURN.0 + 0.3, TURN.1);
    let (y, height) = (lerp(ALL.y, TIME.y, turned), lerp(ALL.height, TIME.height, turned));
    fframes::svgr!(<g opacity={ease(t, HOPS.0, HOPS.1)}>
        <rect x={ALL.x} y={y} width={ALL.width} height={height} fill={CELL} stroke={HAIR} stroke-width="1.5" />
        <rect x={ALL.x} y={y} width={ALL.width} height={height} fill={PALE} opacity={window(t, WORD.0, TURN.1, 0.6)} />
    </g>)
}

impl Work {
    fn block(&self) -> &Block {
        &self.0.trace.block
    }

    /// The finished text of the scene before, further and further away.
    fn miniature<'a>(&'a self, t: f32) -> Svgr<'a> {
        let away = ease(t, BACK.0, BACK.1);
        let seen = 1.0 - linear(away, 0.4, 0.8);
        if seen <= 0.0 {
            return Svgr::empty();
        }
        let y = self.0.stage.whole.middle().y;
        let small = 0.02_f32.powf(away);
        let transform = format!("translate({x} {:.2}) scale({small:.5}) translate(-{x} -{y})", y + self.sunk(away), x = ALL.x);
        fframes::svgr!(<g opacity={seen} transform={transform}>{self.0.stage.both()}</g>)
    }

    /// How far the line has gone down on its way from the miniature's place to the block's bar.
    fn sunk(&self, away: f32) -> f32 {
        away * (ALL.y + ALL.height / 2.0 - self.0.stage.whole.middle().y)
    }

    /// The table with a place for every row and the one with a place for every kept row, to one scale.
    fn tables<'a>(&'a self, t: f32) -> Svgr<'a> {
        let away = ease(t, BACK.0, BACK.1);
        if away <= 0.3 || t >= HOPS.1 {
            return Svgr::empty();
        }
        let b = self.block();
        let flecks = flecks(b);
        let near = 40.0_f32.powf(1.0 - away);
        let sunk = self.sunk(away) - self.sunk(1.0);
        let transform = format!("translate({x} {sunk:.2}) scale({near:.4} 1) translate(-{x} 0)", x = ALL.x);
        let shown = linear(away, 0.3, 0.75) * (1.0 - ease(t, HOPS.0, HOPS.0 + 0.6));
        // The entries of the first rows set out first
        let closing = |f: &Fleck| {
            let start = CLOSE.0 + 0.6 * f.row as f32 / b.n as f32;
            ease(t, start, start + CLOSE.1 - CLOSE.0 - 0.6)
        };
        let kept = if t >= CLOSE.1 {
            gold(lerp(FEW.width * b.open.m as f32 / b.n as f32, FEW.width, ease(t, HOPS.0, HOPS.1)))
        } else if t > CLOSE.0 {
            fframes::svgr!(<path d={scatter(b, &flecks, closing)} fill={GOLD} />)
        } else {
            Svgr::empty()
        };
        let megabytes = |rows: usize| (ENTRY * rows) as f32 / 1e6;
        let all = format!("a table of all rows, four bytes each: `{:.1} MB`", megabytes(b.n));
        let few = format!("a table of the kept rows: `{:.2} MB`", megabytes(b.open.m));
        fframes::svgr!(<g>
            <g opacity={shown} transform={transform}>
                <rect x={ALL.x} y={ALL.y} width={ALL.width} height={ALL.height} fill={SLATE} />
                <path d={scatter(b, &flecks, |_| 0.0)} fill={GOLD} />
            </g>
            {kept}
            {above(&few, 22.0, window(t, CLOSE.1 - 0.1, HOPS.0 + 0.3, 0.4))}
            {below(&all, window(t, BACK.1 - 0.3, HOPS.0 + 0.3, 0.4))}
        </g>)
    }

    /// The hops above, the text below, and what each kind of hop writes of it.
    fn hops<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < HOPS.1 - 0.3 || t >= WORD.1 {
            return Svgr::empty();
        }
        let kinds = kinds(self.block());
        let each: Vec<Svgr<'a>> = (0..kinds.len()).map(|i| kind(t, &kinds, i)).collect();
        let hops = format!("`{}` hops, one for each kept row", thousands(self.block().open.m));
        let named = window(t, HOPS.1 - 0.3, WORD.0 + 0.4, 0.4);
        fframes::svgr!(<g>
            <g opacity={1.0 - ease(t, WORD.0, WORD.0 + 0.35)}>{(t >= HOPS.1).then(|| gold(FEW.width))}{each}</g>
            {above(&hops, 80.0, named)}
            {below("the text they write", named)}
        </g>)
    }

    /// One of the long words, and every place it is written to.
    fn word<'a>(&'a self, t: f32) -> Svgr<'a> {
        let gone = 1.0 - ease(t, TURN.0, TURN.0 + 0.4);
        if t <= WORD.0 || gone <= 0.0 {
            return Svgr::empty();
        }
        let b = self.block();
        let w = &b.words[0];
        let grown = ease(t, WORD.0 + 0.2, WORD.1);
        let (plate, letters) = self.plate(grown);
        let sent = |k: usize| {
            let turn = if k == 0 { 0.0 } else { 0.7 + (COPIES.1 - COPIES.0 - 1.2) * k as f32 / w.links as f32 };
            linear(t, COPIES.0 + turn, COPIES.0 + turn + 0.5)
        };
        let scale = ALL.width / b.n as f32;
        let (mut strands, mut places) = (String::new(), String::new());
        for (k, &at) in w.at.iter().enumerate().filter(|&(k, _)| sent(k) > 0.0) {
            // Down to the text, and then through it
            let (way, high) = (linear(sent(k), 0.0, 0.85), ALL.height * linear(sent(k), 0.85, 1.0));
            let (x, wide) = (ALL.x + at as f32 * scale, w.bytes as f32 * scale);
            let from = (plate.x + plate.width * (k as f32 + 0.5) / w.links as f32, plate.y + plate.height);
            strands.push_str(&stroke(|s| curve(from, (x + wide / 2.0, ALL.y), s), 0.0, way, 24));
            if high > 0.0 {
                let _ = write!(places, "M{x:.2} {}h{wide:.3}v{high:.1}h-{wide:.3}Z", ALL.y);
            }
        }
        let written = (0..w.links).filter(|&k| sent(k) >= 1.0).count();
        let what = if written == 1 { "place" } else { "places" };
        fframes::svgr!(<g opacity={gone}>
            <path d={strands} fill="none" stroke={SLATE} stroke-width="1.7" stroke-opacity="0.65" />
            <path d={places} fill={INK} />
            <rect x={plate.x} y={plate.y} width={plate.width} height={plate.height} rx={6.0 * grown} fill={SLATE} />
            <g opacity={ease(t, WORD.1 - 0.05, WORD.1 + 0.3)}>
                {letters}
                {rich(plate.x + plate.width + 28.0, plate.y + plate.height / 2.0 + 12.0, 38.0, Anchor::Start, "stored once")}
            </g>
            {below("the text, from its first letter to its last", ease(t, WORD.0 + 0.4, WORD.0 + 0.8))}
            {(written > 0).then(|| counter(1752.0, ALL.y + ALL.height + 50.0, &written.to_string(), what, 1.0))}
        </g>)
    }

    /// The word as a block of text, and its letters. It grows out of the hops that write long words: at first
    /// it is as wide as the hops that write this one.
    fn plate<'a>(&'a self, grown: f32) -> (Bar, Svgr<'a>) {
        let b = self.block();
        let w = &b.words[0];
        let long = FEW.mid(&kinds(b).map(Kind::above), 2);
        let thin = FEW.width * w.links as f32 / b.open.m as f32;
        let lines = w.text.len().div_ceil(LINE);
        // Every letter of the type is 0.6 of its size wide
        let (wide, high) = (LINE as f32 * TYPE * 0.6 + 2.0 * RIM, lines as f32 * LEAD + RIM);
        let (x, y) = (960.0 - wide / 2.0, 368.0 - high);
        let set: Vec<Svgr<'a>> = (0..lines)
            .map(|i| {
                let line = &w.text[i * LINE..w.text.len().min((i + 1) * LINE)];
                mono(x + RIM, y + RIM / 2.0 + i as f32 * LEAD + 28.0, TYPE, false, "#FFFFFF", Anchor::Start, line)
            })
            .collect();
        let plate = Bar {
            x: lerp(long - thin / 2.0, x, grown),
            y: lerp(FEW.y + EDGE, y, grown),
            width: lerp(thin, wide, grown),
            height: lerp(FEW.height - EDGE, high, grown),
        };
        (plate, fframes::svgr!(<g>{set}</g>))
    }

    /// One thread's time, in the order in which it is spent; then sorted by what it depends on.
    fn time<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t <= TURN.1 - 0.2 {
            return Svgr::empty();
        }
        if t >= MERGE.1 {
            return folded(ease(t, FOLD.0, FOLD.1));
        }
        let tasks = tasks(&self.0.trace.bench);
        let each: Vec<Svgr<'a>> = pieces(t).iter().map(|&p| piece(t, &tasks, p)).collect();
        let merged = ease(t, MERGE.0, MERGE.1);
        fframes::svgr!(<g>
            <g opacity={window(t, TURN.1 - 0.2, READ + 0.4, 0.4)}>
                {rich(TIME.x, TIME.y - 102.0, 38.0, Anchor::Start, "one thread’s time")}
            </g>
            {each}{shares(t, &tasks)}{now(t, &tasks)}
            <g opacity={1.0 - merged}>{names(t, &tasks)}{groups(t, &tasks)}</g>
            <g opacity={merged}>{folded(0.0)}</g>
            {source(&measured(&self.0.trace.bench), window(t, RUN.0, READ + 0.4, 0.4))}
        </g>)
    }
}

/// A name over the upper bar, `up` from it; and one under the lower bar.
fn above<'a>(text: &str, up: f32, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={opacity}>{rich(FEW.x, FEW.y - up, 38.0, Anchor::Start, text)}</g>)
}

fn below<'a>(text: &str, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={opacity}>{rich(ALL.x, ALL.y + ALL.height + 50.0, 38.0, Anchor::Start, text)}</g>)
}

/// The kept rows as one bar.
fn gold<'a>(width: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={FEW.x} y={FEW.y} width={width} height={FEW.height} fill={GOLD} />)
}

/// Kept rows that lie side by side in one column of the grain: the first, its rank, how many.
struct Fleck {
    row: usize,
    rank: usize,
    rows: usize,
}

/// The kept rows of the block: whatever lies between the long runs. First row and number.
fn kept(b: &Block) -> Vec<(usize, usize)> {
    let mut at = 0;
    let mut all = Vec::new();
    for (row, width) in b.strips.iter().map(|s| (s.0, s.1)).chain([(b.n, 0)]) {
        if row > at {
            all.push((at, row - at));
        }
        at = row + width;
    }
    all
}

/// Rows in one column of the grain.
fn column(b: &Block) -> f32 {
    b.n as f32 * GRAIN / ALL.width
}

/// The kept rows, divided wherever a column of the grain ends, before or after they have closed up.
fn flecks(b: &Block) -> Vec<Fleck> {
    let column = column(b);
    let left = |at: usize| (((at as f32 / column).floor() + 1.0) * column).ceil() as usize - at;
    let mut all = Vec::new();
    let mut rank = 0;
    for (first, rows) in kept(b) {
        let mut row = first;
        while row < first + rows {
            let rows = (first + rows - row).min(left(row)).min(left(rank)).max(1);
            all.push(Fleck { row, rank, rows });
            row += rows;
            rank += rows;
        }
    }
    all
}

/// The flecks as one path: at 0 in the table of all rows, at 1 closed up in their own.
fn scatter(b: &Block, flecks: &[Fleck], closed: impl Fn(&Fleck) -> f32) -> String {
    let column = column(b);
    let place = |bar: Bar, at: usize| {
        let k = at as f32 / column;
        (bar.x + k.floor() * GRAIN, bar.y + k.fract() * bar.height)
    };
    let mut d = String::with_capacity(flecks.len() * 40);
    for f in flecks {
        let p = closed(f);
        let (a, z) = (place(ALL, f.row), place(FEW, f.rank));
        let high = f.rows as f32 / column * ALL.height;
        let _ = write!(d, "M{:.2} {:.2}h{GRAIN}v{high:.2}h-{GRAIN}Z", lerp(a.0, z.0, p), lerp(a.1, z.1, p));
    }
    d
}

/// Hops that write words of one kind: how many, and how many letters they write.
#[derive(Clone, Copy)]
struct Kind {
    name: &'static str,
    /// How far the name stands to the left of its part's middle, to keep clear of its neighbour.
    aside: f32,
    hops: usize,
    letters: usize,
    fill: &'static str,
    ink: &'static str,
    /// Opacity of its ribbon.
    sash: f32,
}

impl Kind {
    fn above(self) -> Part<'static> {
        Part { share: self.hops as f32, fill: self.fill }
    }

    fn below(self) -> Part<'static> {
        Part { share: self.letters as f32, fill: self.fill }
    }
}

/// The longer the words, the darker.
fn kinds(b: &Block) -> [Kind; 3] {
    let (c, w) = (&b.codes, &b.code_bytes);
    [
        Kind { name: "one letter", aside: 0.0, hops: c.letter, letters: w.letter, fill: PALE, ink: INK, sash: 0.16 },
        Kind { name: "2 to 16", aside: 26.0, hops: c.short, letters: w.short, fill: HALF, ink: INK, sash: 0.32 },
        Kind { name: "17 or more", aside: 14.0, hops: c.long, letters: w.long, fill: SLATE, ink: "#FFFFFF", sash: 0.5 },
    ]
}

/// One kind of hop writes: down from the kept rows' edge, along a ribbon, into its part of the text.
fn kind<'a>(t: f32, kinds: &[Kind; 3], i: usize) -> Svgr<'a> {
    let down = linear(t, KINDS[i].0, KINDS[i].1);
    if down <= 0.0 {
        return Svgr::empty();
    }
    let k = kinds[i];
    let (a, z) = (FEW.span(&kinds.map(Kind::above), i), ALL.span(&kinds.map(Kind::below), i));
    let (top, foot, end) = (FEW.y + EDGE, FEW.y + FEW.height, ALL.y + ALL.height);
    let share = |of: fn(&Kind) -> usize| format!("{:.1}%", 100.0 * of(&k) as f32 / kinds.iter().map(of).sum::<usize>() as f32);
    // Once the long words are written, they are what the caption speaks of
    let quiet = if i < 2 { 1.0 - 0.4 * ease(t, KINDS[2].0, KINDS[2].0 + 0.5) } else { 1.0 };
    let (over, under) = ((a.0 + a.1) / 2.0, (z.0 + z.1) / 2.0);
    fframes::svgr!(<g>
        {slab(a, (top, lerp(top, foot, linear(down, 0.0, 0.16))), k.fill, 1.0)}
        {fan((a, foot), (z, ALL.y), linear(down, 0.16, 0.84), k.sash)}
        {slab(z, (ALL.y, lerp(ALL.y, end, linear(down, 0.84, 1.0))), k.fill, 1.0)}
        <g opacity={linear(down, 0.05, 0.3) * quiet}>
            {rich(over - k.aside, FEW.y - 18.0, 36.0, Anchor::Middle, k.name)}
            {mono(over, (top + foot) / 2.0 + 12.0, 34.0, true, k.ink, Anchor::Middle, share(|k| k.hops))}
        </g>
        <g opacity={linear(down, 0.86, 1.0) * quiet}>
            {mono(under, (ALL.y + end) / 2.0 + 12.0, 34.0, true, k.ink, Anchor::Middle, share(|k| k.letters))}
        </g>
    </g>)
}

/// A stretch of the thread's work: its share in per cent, and whether it is there for every byte, whatever the walk.
#[derive(Clone, Copy)]
struct Task {
    name: &'static str,
    share: f32,
    bytes: bool,
}

/// In the order in which one thread does them.
fn tasks(b: &Bench) -> [Task; 6] {
    let s = &b.costs.share;
    [
        Task { name: "unpack", share: s.huffman + s.mtf, bytes: true },
        Task { name: "build the map", share: s.pass1 + s.induction + s.wiring, bytes: false },
        Task { name: "follow it", share: s.chase, bytes: false },
        Task { name: "write", share: s.spelling, bytes: true },
        Task { name: "expand and check", share: s.settle, bytes: true },
        Task { name: "other", share: s.other, bytes: false },
    ]
}

/// What was measured, and where.
fn measured(b: &Bench) -> String {
    const NUMBER: [&str; 5] = ["no", "one", "two", "three", "four"];
    let chip = b.machine.split([' ', ',']).find(|w| w.starts_with("i9")).expect("the processor's name");
    format!("One thread, {} copies, {chip}, {}", NUMBER[b.costs.copies], b.costs.version)
}

/// Left edge of the first and right edge of the last of these tasks, in the order of the work.
fn span(tasks: &[Task; 6], first: usize, last: usize) -> (f32, f32) {
    let parts = tasks.map(|k| Part { share: k.share, fill: SLATE });
    (TIME.span(&parts, first).0, TIME.span(&parts, last).1)
}

/// How far the time has run, and when it comes to `x`.
fn front(t: f32) -> f32 {
    TIME.x + TIME.width * linear(t, RUN.0, RUN.1)
}

fn reached(x: f32) -> f32 {
    lerp(RUN.0, RUN.1, (x - TIME.x) / TIME.width)
}

/// How far task `i` has moved from its first place, right and up: over the others, and down behind them.
fn moved(t: f32, tasks: &[Task; 6], i: usize) -> (f32, f32) {
    let width = |first, last| span(tasks, first, last).1 - span(tasks, first, last).0;
    let across = ease(t, SORT.0 + 0.4, SORT.1 - 0.4);
    match i {
        1 | 2 => (across * width(3, 4), 240.0 * (ease(t, SORT.0, SORT.0 + 0.5) - ease(t, SORT.1 - 0.5, SORT.1))),
        3 | 4 => (-across * width(1, 2), 0.0),
        _ => (0.0, 0.0),
    }
}

/// How dark task `i` is printed: first those that are compared stand out, then those that no walk can shorten.
fn tone(t: f32, tasks: &[Task; 6], i: usize) -> f32 {
    let compared = lerp(1.0, f32::from((1..4).contains(&i)), ease(t, COMPARE.0 - 0.3, COMPARE.0 + 0.2));
    lerp(compared, f32::from(tasks[i].bytes), ease(t, SORT.0, SORT.1))
}

/// The pieces of the bar, each with its first and its last task. Following and writing are one until they are cut.
fn pieces(t: f32) -> &'static [(usize, usize)] {
    if t < CUT.0 { &[(0, 0), (1, 1), (2, 3), (4, 4), (5, 5)] } else { &[(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5)] }
}

/// One piece, as far as the time has run.
fn piece<'a>(t: f32, tasks: &[Task; 6], (first, last): (usize, usize)) -> Svgr<'a> {
    let (a, z) = span(tasks, first, last);
    let (dx, up) = moved(t, tasks, first);
    let (x, y) = ((a + dx, z.min(front(t)) + dx), (TIME.y - up, TIME.y - up + TIME.height));
    fframes::svgr!(<g>{slab(x, y, PALE, 1.0)}{slab(x, y, SLATE, tone(t, tasks, first))}</g>)
}

/// What each piece is called. `follow it and write` is one name until the two are cut apart.
fn names<'a>(t: f32, tasks: &[Task; 6]) -> Svgr<'a> {
    let apart = ease(t, CUT.0, CUT.1);
    let pair = span(tasks, 2, 3);
    let set = |x: f32, up: f32, since: f32, text: &str| {
        let shown = ease(t, reached(since), reached(since) + 0.35);
        fframes::svgr!(<g opacity={shown}>{rich(x, TIME.y - 34.0 - up, 40.0, Anchor::Middle, text)}</g>)
    };
    let middle = (pair.0 + pair.1) / 2.0;
    let each: Vec<Svgr<'a>> = (0..5)
        .map(|i| {
            let (a, z) = span(tasks, i, i);
            let (dx, up) = moved(t, tasks, i);
            let own = (a + z) / 2.0 + dx;
            match i {
                2 => set(lerp(middle - 80.0, own, apart), up, pair.0, tasks[i].name),
                3 => set(lerp(middle + 108.0, own, apart), up, pair.0, tasks[i].name),
                _ => set(own, up, a, tasks[i].name),
            }
        })
        .collect();
    fframes::svgr!(<g>{each}<g opacity={1.0 - ease(t, CUT.0, CUT.0 + 0.25)}>{set(middle + 28.0, 0.0, pair.0, "and")}</g></g>)
}

/// The share of each part, inside it, while nothing moves.
fn shares<'a>(t: f32, tasks: &[Task; 6]) -> Svgr<'a> {
    let gone = 1.0 - ease(t, READ, READ + 0.4);
    if gone <= 0.0 {
        return Svgr::empty();
    }
    let each: Vec<Svgr<'a>> = pieces(t)[..4]
        .iter()
        .map(|&(first, last)| {
            let (a, z) = span(tasks, first, last);
            let dark = linear(tone(t, tasks, first), 0.4, 0.8);
            let share: f32 = tasks[first..=last].iter().map(|k| k.share).sum();
            let (x, y) = ((a + z) / 2.0, TIME.y + TIME.height / 2.0 + 15.0);
            let set = |ink| mono(x, y, 42.0, true, ink, Anchor::Middle, format!("{share:.1}%"));
            fframes::svgr!(<g opacity={ease(t, reached(z) - 0.1, reached(z) + 0.2)}>
                <g opacity={1.0 - dark}>{set(INK)}</g><g opacity={dark}>{set("#FFFFFF")}</g>
            </g>)
        })
        .collect();
    // The last part is too narrow for its figure
    let (right, y) = (TIME.x + TIME.width, TIME.y + TIME.height + 44.0);
    fframes::svgr!(<g opacity={gone}>
        {each}
        <g opacity={ease(t, RUN.1, RUN.1 + 0.3)}>
            {rich(right - 82.0, y, 34.0, Anchor::End, tasks[5].name)}
            {mono(right, y, 30.0, true, INK, Anchor::End, format!("{:.1}%", tasks[5].share))}
        </g>
    </g>)
}

/// In red, what happens now: the time that runs, the outline of one part laid over another, the cut.
fn now<'a>(t: f32, tasks: &[Task; 6]) -> Svgr<'a> {
    let (map, pair, write) = (span(tasks, 1, 1), span(tasks, 2, 3), span(tasks, 3, 3));
    let line = |x: f32, shown: f32| {
        let (y, height) = (TIME.y - 14.0, TIME.height + 28.0);
        fframes::svgr!(<rect x={x - 2.5} y={y} width="5" height={height} fill={RED} opacity={shown} />)
    };
    let x = lerp(pair.0, map.0, ease(t, COMPARE.0 + 0.5, COMPARE.1));
    fframes::svgr!(<g>
        {line(front(t), window(t, RUN.0 - 0.3, RUN.1 + 0.3, 0.25))}
        <rect x={x} y={TIME.y - 7.0} width={pair.1 - pair.0} height={TIME.height + 14.0} rx="7" fill="none" stroke={RED}
            stroke-width="5" opacity={window(t, COMPARE.0, READ + 0.3, 0.3)} />
        {line(write.0, window(t, CUT.0 - 0.2, CUT.1 + 0.3, 0.2))}
    </g>)
}

/// Under the sorted bar, what each of its two groups depends on.
fn groups<'a>(t: f32, tasks: &[Task; 6]) -> Svgr<'a> {
    if t < SORT.1 {
        return Svgr::empty();
    }
    let (first, last) = span(tasks, 0, 4);
    let middle = first + (span(tasks, 0, 0).1 - span(tasks, 0, 0).0) + (span(tasks, 3, 4).1 - span(tasks, 3, 4).0);
    let group = |x0: f32, x1: f32, start: f32, fill: &'static str, text: &str| {
        let y = TIME.y + TIME.height + 24.0;
        let width = (x1 - x0 - 2.0) * ease(t, start, start + 0.6);
        fframes::svgr!(<g>
            {(width > 0.5).then(|| fframes::svgr!(<rect x={x0 + 1.0} y={y} width={width} height="8" fill={fill} />))}
            <g opacity={ease(t, start + 0.2, start + 0.6)}>{rich((x0 + x1) / 2.0, y + 58.0, 40.0, Anchor::Middle, text)}</g>
        </g>)
    };
    fframes::svgr!(<g>
        {group(first, middle, SORT.1 + 0.1, SLATE, "every byte, whatever the walk")}
        {group(middle, last, SORT.1 + 0.9, GOLD, "a map, and a tenth of the steps")}
    </g>)
}

/// The whole bar in one piece, and at 1 the small square: one job among many.
fn folded<'a>(p: f32) -> Svgr<'a> {
    let (x, y, side) = ONE_BLOCK;
    let (width, height) = (lerp(TIME.width, side, p), lerp(TIME.height, side, p));
    fframes::svgr!(<rect x={x} y={lerp(TIME.y, y, p)} width={width} height={height} rx={4.0 * p} fill={SLATE} />)
}

/// A piece of a bar, set off from its neighbours by a line of paper.
fn slab<'a>((x0, x1): (f32, f32), (y0, y1): (f32, f32), fill: &'a str, opacity: f32) -> Svgr<'a> {
    if x1 - x0 < 0.5 || y1 - y0 < 0.5 || opacity <= 0.0 {
        return Svgr::empty();
    }
    fframes::svgr!(<rect x={x0} y={y0} width={x1 - x0} height={y1 - y0} fill={fill} stroke={PAPER} stroke-width="2"
        opacity={opacity} />)
}

/// The same thing measured twice: from its part of the bar above down to its part of the bar below.
fn fan<'a>(from: ((f32, f32), f32), to: ((f32, f32), f32), shown: f32, opacity: f32) -> Svgr<'a> {
    if shown <= 0.0 {
        return Svgr::empty();
    }
    let edge = |a: f32, b: f32, i: usize| curve((a, from.1), (b, to.1), shown * i as f32 / 40.0);
    let left = (0..=40).map(|i| edge(from.0.0, to.0.0, i));
    let right = (0..=40).rev().map(|i| edge(from.0.1, to.0.1, i));
    let mut d = String::new();
    for (x, y) in left.chain(right) {
        let _ = write!(d, "{}{x:.1} {y:.1}", if d.is_empty() { 'M' } else { 'L' });
    }
    d.push('Z');
    fframes::svgr!(<path d={d} fill={SLATE} fill-opacity={opacity} stroke={PAPER} stroke-width="2" />)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    #[test]
    fn what_lies_between_the_long_runs_is_what_is_kept() {
        let b = Trace::load().block;
        assert_eq!(kept(&b).iter().map(|k| k.1).sum::<usize>(), b.open.m);
        let flecks = flecks(&b);
        assert_eq!(flecks.iter().map(|f| f.rows).sum::<usize>(), b.open.m);
        assert!(flecks.len() < 4000, "{}", flecks.len());
    }

    #[test]
    fn every_hop_and_every_letter_has_one_kind() {
        let b = Trace::load().block;
        let kinds = kinds(&b);
        assert_eq!(kinds.iter().map(|k| k.hops).sum::<usize>(), b.open.hops);
        assert_eq!(kinds.iter().map(|k| k.letters).sum::<usize>(), b.n);
    }

    #[test]
    fn the_word_is_as_long_and_as_frequent_as_the_caption_says() {
        let b = Trace::load().block;
        let w = &b.words[0];
        assert_eq!((w.bytes, w.links), (w.text.len(), w.at.len()));
        assert!(w.at.windows(2).all(|p| p[0] + w.bytes <= p[1]) && w.at.iter().all(|at| at + w.bytes <= b.n));
        assert!(CUES[2].text.contains(&format!("{} letters are written {} times", w.bytes, w.links)));
    }

    #[test]
    fn the_shares_are_those_of_one_thread_and_make_a_whole() {
        let b = Trace::load().bench;
        assert_eq!(b.costs.threads, 1);
        assert!((tasks(&b).iter().map(|k| k.share).sum::<f32>() - 100.0).abs() < 0.05);
        assert_eq!(measured(&b), "One thread, four copies, i9-10900K, v0.5.33");
    }
}
