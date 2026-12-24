//! How the shipped decoder stores the words, what the map costs, and which blocks are not worth it.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::Moment;
use crate::kit::frame::{MINIATURE, REAL, source, tag, thousands};
use crate::kit::look::{Anchor, CELL, GOLD, GOLD_INK, HAIR, INK, INK2, MONO, PAPER, RED, SERIF, SLATE, mono, rich, serif};
use crate::kit::loom::Frame;
use crate::kit::rails::{PLATE, Rails, tile};
use crate::kit::ribbon::{Point, curve, stroke, threads};
use crate::kit::stage::World;
use crate::kit::time::{Beats, arrive, ease, lerp, linear, window};
use crate::trace::{Open, StepKind};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tape(pub Arc<World>);

const SECONDS: f32 = 26.4;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.3,
        text: "Joining two words copies both to the end of a tape.",
        say: "In memory, joining two words copies both to the end of a tape.",
    },
    Cue {
        from: 5.6,
        to: 10.0,
        text: "Each word is a start, a length and one letter.",
        say: "A word is then two numbers and a letter. Rows can share it.",
    },
    Cue {
        from: 10.6,
        to: 14.7,
        text: "Here 11,215 joins turn 899,931 steps into 89,874 hops.",
        say: "In a real block, eleven thousand joins leave one step in ten.",
    },
    Cue {
        from: 15.0,
        to: 18.7,
        text: "Joins depend on long runs, not on rows.",
        say: "A long run takes about three joins, whatever its length.",
    },
    Cue {
        from: 18.9,
        to: 25.2,
        text: "This map is not free. With short runs, as in prose,\nmibz2 visits every row instead.",
        say: "This map is not free. Where runs are short, as in prose, mibz2 visits every row, in thirty-two places at once.",
    },
];

/// The towers' letters go to the tape's first letters, one kind after another, and the tape unrolls in two lines.
const DOWN: (f32, f32) = (0.25, 1.2);
const KIND: f32 = 0.09;
const UNROLL: [(f32, f32); 2] = [(0.5, 1.15), (1.05, 1.4)];
/// Ten copies: two slowly, the others at an even pace.
const COPY: f32 = 1.4;
const EACH: [f32; 10] = [1.0, 0.8, 0.27, 0.26, 0.25, 0.24, 0.23, 0.23, 0.22, 0.22];
/// The four entries, in the order of the kept rows: when each is made, and how long that takes. The last comes first.
const ENTRY: [(f32, f32); 4] = [(7.75, 0.8), (7.75, 0.8), (6.85, 0.8), (5.7, 1.1)];
/// When the picture pulls back to the real block, and when it returns.
const OUT: (f32, f32) = (10.0, 10.9);
const BACK: (f32, f32) = (25.35, 26.3);
/// All joins of the real block.
const RUN: (f32, f32) = (11.2, 14.3);
/// Joins, runs and rows to one scale. Then the scale is stretched, and the rows are a ruler with three answers.
const BARS: f32 = 15.1;
const RULER: (f32, f32) = (18.8, 19.6);
const ANSWERS: [f32; 3] = [19.5, 20.1, 20.7];
/// What the first copy is worth: it serves every row of its ribbon.
const ONCE: (f32, f32) = (1.9, 5.3);

/// The gate, in runs for every 100 rows: at least 1 in 64, below 10 outright, and below 21 if few enough rows are kept
/// (at most 27 in 100, and at most 256,000). mibz2 0.5.36, `src/open.rs`: `OPEN_OUTRIGHT` and `OPEN_BAND` in lines 2213
/// and 2214, `Cap::dense` in line 2236, and `cap` from line 2276 on.
const GATE: [f32; 3] = [100.0 / 64.0, 10.0, 21.0];
/// The gate counts a run once for every so many rows: `CAP` in `src/runs.rs`, line 30.
const CUT: usize = 127;
/// Where the ruler ends: the miniature is still on it.
const MOST: f32 = 36.0;
/// The walk of a refused block goes on in so many places at once: `FLAGGED_LANES` in `src/bwt.rs`, line 864.
const PLACES: usize = 32;

/// A stretch of the tape: where it starts, and its length.
type Stretch = (usize, usize);

/// What one join laid down at the end of the tape, and the two words it copied.
#[derive(Debug)]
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

/// The word of neighbouring kept rows as it is stored: a stretch of the tape, and the letter that comes after it.
#[derive(Debug)]
struct Entry<'t> {
    /// The rows, by rank: the first, and how many.
    first: usize,
    rows: usize,
    /// The whole word, as it stands in their towers.
    tower: &'t [u8],
    word: Stretch,
}

fn entries(o: &Open) -> Vec<Entry<'_>> {
    o.bands
        .iter()
        .map(|b| {
            let on_tape = &b.word[..b.word.len() - 1];
            let word = o.steps.iter().rev().filter(|s| s.joined == on_tape).find_map(|s| s.tape);
            Entry { first: b.source, rows: b.width, tower: &b.word, word: word.unwrap_or((0, 0)) }
        })
        .collect()
}

/// The letters that every tape begins with.
const SINGLE: usize = 256;
/// From one letter to the next, and the centres of the two lines.
const PITCH: f32 = 44.0;
const LINES: [f32; 2] = [628.0, 776.0];
/// Copies on the first line.
const FIRST: usize = 6;

/// The tape in two lines. Of the 256 single letters it shows those that a join copies.
#[derive(Debug)]
struct Reel<'t> {
    puts: Vec<Put>,
    /// The letters after the first 256.
    bytes: &'t [u8],
    /// The single letters with their centres, and the middles of the gaps where the others are left out.
    single: Vec<(u8, f32)>,
    gaps: Vec<f32>,
    /// Where the first copy begins, and the first letter of the second line.
    start: f32,
    turn: usize,
}

impl<'t> Reel<'t> {
    fn new(o: &'t Open) -> Self {
        let puts = puts(o);
        let turn = puts[FIRST].to.0;
        let start = 1828.0 - (turn - SINGLE) as f32 * PITCH;
        let mut used: Vec<u8> = puts.iter().flat_map(|p| p.from).filter_map(|w| u8::try_from(w.0).ok()).collect();
        used.sort_unstable();
        used.dedup();
        let skips = |i: usize| i == 0 || used[i] != used[i - 1] + 1;
        let gap = (start - 92.0 - used.len() as f32 * PITCH) / (1 + (0..used.len()).filter(|&i| skips(i)).count()) as f32;
        let (mut single, mut gaps, mut x) = (Vec::new(), Vec::new(), 92.0);
        for (i, &b) in used.iter().enumerate() {
            if skips(i) {
                gaps.push(x + gap / 2.0);
                x += gap;
            }
            single.push((b, x + PITCH / 2.0));
            x += PITCH;
        }
        gaps.push(x + gap / 2.0);
        Self { puts, bytes: &o.tape, single, gaps, start, turn }
    }

    /// Centre of the letter at `at`.
    fn place(&self, at: usize) -> Point {
        let along = |x: f32, from: usize| x + ((at - from) as f32 + 0.5) * PITCH;
        if at >= self.turn {
            (along(92.0, self.turn), LINES[1])
        } else if at >= SINGLE {
            (along(self.start, SINGLE), LINES[0])
        } else {
            let shown = self.single.iter().find(|s| usize::from(s.0) == at).expect("a letter that some join copies");
            (shown.1, LINES[0])
        }
    }

    fn byte(&self, at: usize) -> u8 {
        at.checked_sub(SINGLE).map_or(at as u8, |i| self.bytes[i])
    }

    /// Left and right edge of a stretch, and its line.
    fn span(&self, (at, long): Stretch) -> (f32, f32, f32) {
        let (a, z) = (self.place(at), self.place(at + long - 1));
        (a.0 - PITCH / 2.0, z.0 + PITCH / 2.0, a.1)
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
        let away = ease(t, OUT.0, OUT.1) - ease(t, BACK.0, BACK.1);
        let near = (away < 1.0).then(|| self.miniature(t, away));
        let far = (away > 0.0).then(|| self.real(t, away));
        fframes::svgr!(<g>{near}{far}</g>)
    }
}

/// Which block the corner names: it changes at the middle of each movement, so the corner is never empty.
fn real(t: f32) -> bool {
    ((OUT.0 + OUT.1) / 2.0..(BACK.0 + BACK.1) / 2.0).contains(&t)
}

/// Drawn only while there is something of it to see.
fn seen<'a>(opacity: f32, drawn: impl FnOnce() -> Svgr<'a>) -> Option<Svgr<'a>> {
    (opacity > 0.0).then(|| fframes::svgr!(<g opacity={opacity}>{drawn()}</g>))
}

/// `k` times as wide, as seen from the left margin.
fn widened<'a>(k: f32, drawn: Svgr<'a>) -> Svgr<'a> {
    fframes::svgr!(<g transform={format!("translate(92 0) scale({k:.4} 1) translate(-92 0)")}>{drawn}</g>)
}

/// The miniature from so far away that it is `k` times its size, at the left end of the other block.
fn distant<'a>(k: f32, drawn: Svgr<'a>) -> Svgr<'a> {
    fframes::svgr!(<g transform={format!("translate(92 591) scale({k:.4}) translate(-92 -591)")}>{drawn}</g>)
}

/// The miniature: six words on a tape.
impl Tape {
    fn miniature<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let towers = t <= DOWN.0 || t >= BACK.0;
        if towers && away <= 0.0 {
            return s.six();
        }
        let done = s.exchange.steps.len();
        let (read, near) = (1.0 - linear(away, 0.0, 0.25), 1.0 - linear(away, 0.15, 0.45));
        let words = if towers { s.exchange.draw(&s.spread, done, Moment::default()) } else { self.stored(t) };
        fframes::svgr!(<g>
            {(!real(t)).then(|| tag(MINIATURE, 1.0))}
            {seen(read, || s.line_during(done, Moment::default()))}
            {seen(near, || distant(0.02_f32.powf(away), words))}
        </g>)
    }

    /// The kept rows above, and the tape that holds their words.
    fn stored<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (s, open) = (&self.0.stage, &self.0.trace.mini.open);
        let (reel, entries) = (Reel::new(open), entries(open));
        let rows: Vec<Svgr<'a>> = entries.iter().zip(ENTRY).map(|(e, time)| self.rows(t, e, time, &reel)).collect();
        // Only the numbers of the dock: its floor moves with the letters on it. This one is out of sight,
        // even from far away
        let numbers = Rails { floor: 60_000.0, ..s.spread };
        let first = &open.steps[0];
        let once = seen(window(t, ONCE.0, ONCE.1, 0.35), || {
            let (x0, x1, y) = reel.span(reel.puts[0].to);
            let label = rich(x0, y - 92.0, 38.0, Anchor::Start, &format!("one copy, for {} rows", spelled(first.rows)));
            fframes::svgr!(<g>{label}<path d={format!("M{x0:.1} {:.1}V{:.1}H{x1:.1}V{:.1}", y - 66.0, y - 78.0, y - 66.0)}
                fill="none" stroke={INK} stroke-width="3" /></g>)
        });
        fframes::svgr!(<g>{tape(t, &reel, &entries)}{s.exchange.heads(&numbers, 0..s.exchange.m)}{rows}{once}</g>)
    }

    /// Neighbouring kept rows with the same word: first their towers, then the one entry they share.
    fn rows<'a>(&'a self, t: f32, e: &Entry, time: (f32, f32), reel: &Reel) -> Svgr<'a> {
        let r = &self.0.stage.spread;
        let (down, h) = (ease(t, DOWN.0, DOWN.1), e.tower.len());
        // The floor comes up to the numbers, with the last letter of each word
        let rails = Rails { floor: lerp(r.floor, OWN + r.tile / 2.0, down), ..*r };
        let high = lerp(h as f32, 1.0, down);
        let shape = Shape::new(e, time, r);
        let made = shape.part(t, 0.0, 0.4);
        let columns: Vec<Svgr<'a>> = (e.first..e.first + e.rows)
            .map(|k| {
                let mid = r.column(k) + r.col / 2.0;
                let at = lerp(mid, shape.own, made);
                let top = rails.floor - high * r.tile - PLATE;
                let leaving = (t < DOWN.1 + 0.3).then(|| leaving(t, r, mid, &e.tower[..h - 1], reel));
                fframes::svgr!(<g>
                    <g opacity={1.0 - made}>
                        {threads((mid, r.upper_edge()), (mid, top), r.col, r.tile_w(), 1, 1.0, 0.12)}
                        {rails.plate(mid, high)}
                    </g>
                    <rect x={at - r.tile_w() / 2.0} y={rails.floor + 1.0} width={r.tile_w()} height="7" fill={GOLD} />
                    {rails.stand(at, 0.0, e.tower[h - 1])}
                    {leaving}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{(t > time.0).then(|| shape.draw(t, e, reel))}{columns}</g>)
    }
}

/// The letters of one tower, each on its way to the one letter of its kind at the head of the tape.
fn leaving<'a>(t: f32, r: &Rails, mid: f32, word: &[u8], reel: &Reel) -> Svgr<'a> {
    let each: Vec<Svgr<'a>> = word
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            let kind = reel.single.iter().position(|s| s.0 == b).expect("a letter that some join copies");
            let before = KIND * (reel.single.len() - 1) as f32;
            let start = DOWN.0 + KIND * kind as f32;
            let p = ease(t, start, start + DOWN.1 - DOWN.0 - 0.05 - before);
            let (from, to) = (r.floor - ((word.len() - i) as f32 + 0.5) * r.tile, reel.place(usize::from(b)));
            let (w, tall) = (lerp(r.tile_w(), PITCH - 4.0, p), lerp(r.tile - 2.0, 46.0, p));
            tile(lerp(mid, to.0, p), lerp(from, to.1, p), w, tall, lerp(r.letter(), 34.0, p), b)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// The tape as far as it is written.
fn tape<'a>(t: f32, reel: &Reel, entries: &[Entry]) -> Svgr<'a> {
    // Once words are looked up, everything they were made from steps back
    let quiet = lerp(1.0, 0.3, ease(t, ENTRY[3].0, ENTRY[3].0 + 0.5));
    let ends = [1828.0, reel.span(reel.puts[reel.puts.len() - 1].to).1];
    let strips: Vec<Svgr<'a>> = ends
        .iter()
        .zip(LINES)
        .zip(UNROLL)
        .filter(|(_, (a, _))| t > *a)
        .map(|((&end, y), (a, b))| strip(lerp(92.0, end, ease(t, a, b)), y))
        .collect();
    let single: Vec<Svgr<'a>> = reel.single.iter().map(|s| laid((s.1, LINES[0]), s.0)).collect();
    let dots: Vec<Svgr<'a>> = reel
        .gaps
        .iter()
        .flat_map(|x| [x - 13.0, *x, x + 13.0])
        .map(|x| fframes::svgr!(<circle cx={x} cy={LINES[0] + 9.0} r="3" fill={INK2} />))
        .collect();
    let label = rich((92.0 + reel.start) / 2.0, LINES[0] + 61.0, 32.0, Anchor::Middle, &format!("`0` to `{}`: single letters", SINGLE - 1));

    let turns = Beats::new(&EACH);
    let (mut copies, mut now) = (Vec::new(), Vec::new());
    for (i, put) in reel.puts.iter().enumerate().take_while(|(i, _)| t >= COPY + turns.at(*i)) {
        let (start, long, slow) = (COPY + turns.at(i), EACH[i], i < 2);
        // The first word, and then the second
        let (parts, fade) = if slow { ([(0.28, 0.62), (0.56, 0.9)], 0.18) } else { ([(0.16, 0.62), (0.46, 0.94)], 0.06) };
        let mut at = put.to.0;
        let mut letters: Vec<Svgr<'a>> = Vec::new();
        for (&(from, length), (a, b)) in put.from.iter().zip(parts) {
            let p = linear(t, start + a * long, start + b * long);
            for j in 0..length {
                let to = reel.place(at + j);
                let drawn = laid(if p < 1.0 { carried(reel.place(from + j), to, p) } else { to }, reel.byte(at + j));
                if p >= 1.0 {
                    letters.push(drawn)
                } else if p > 0.0 {
                    now.push(drawn)
                }
            }
            at += length;
            now.push(outline(reel.span((from, length)), window(t, start, start + long, fade)));
        }
        // The start of a word that an entry holds turns gold
        let used = entries.iter().zip(ENTRY).find(|(e, _)| e.word == put.to);
        let (light, gold) = used.map_or((quiet, 0.0), |(_, (a, all))| (1.0, ease(t, a + 0.5 * all, a + 0.75 * all)));
        let (x, _, y) = reel.span(put.to);
        let numbered = ease(t, start + 0.8 * long, start + long);
        copies.push(fframes::svgr!(<g opacity={light}>
            {letters}<g opacity={numbered}>{offset(x, y, put.to.0, INK2, 1.0 - gold)}{offset(x, y, put.to.0, GOLD_INK, gold)}</g>
        </g>));
    }
    fframes::svgr!(<g>
        {strips}
        <g opacity={quiet * ease(t, DOWN.1 - 0.1, DOWN.1 + 0.2)}>{single}{dots}{label}</g>
        {copies}{now}
    </g>)
}

/// One letter of the tape.
fn laid<'a>((x, y): Point, byte: u8) -> Svgr<'a> {
    tile(x, y, PITCH - 4.0, 46.0, 34.0, byte)
}

/// Up from its place, along the line, and down at the end of the tape.
fn carried(from: Point, to: Point, p: f32) -> Point {
    let y = lerp(lerp(from.1, to.1 - 60.0, ease(p, 0.0, 0.35)), to.1, ease(p, 0.65, 1.0));
    (lerp(from.0, to.0, ease(p, 0.1, 0.9)), y)
}

/// One line of the tape as far as `end`: open at both ends, because it goes on.
fn strip<'a>(end: f32, y: f32) -> Svgr<'a> {
    let (x0, x1, top, foot) = (88.0, end + 4.0, y - 30.0, y + 30.0);
    fframes::svgr!(<g>
        <rect x={x0} y={top} width={x1 - x0} height="60" fill={CELL} />
        <path d={format!("M{x0} {top}H{x1:.1}M{x0} {foot}H{x1:.1}")} fill="none" stroke={HAIR} stroke-width="2.4" />
    </g>)
}

/// A stretch of the tape that is being copied.
fn outline<'a>((x0, x1, y): (f32, f32, f32), opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x0 - 3.0} y={y - 32.0} width={x1 - x0 + 6.0} height="64" rx="7" fill="none" stroke={RED}
        stroke-width="4.5" opacity={opacity} />)
}

/// Where a copy starts, counted from the beginning of the tape.
fn offset<'a>(x: f32, y: f32, at: usize, fill: &'a str, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={opacity}>
        <rect x={x - 1.5} y={y - 26.0} width="3" height="87" fill={fill} />
        {mono(x + 8.0, y + 60.0, 28.0, true, fill, Anchor::Start, at.to_string())}
    </g>)
}

/// Where a kept row's own letter stands, and with it the row's entry.
const OWN: f32 = 450.0;
/// Size of an entry's two numbers, and the width of a digit.
const DIGITS: f32 = 40.0;
const DIGIT: f32 = 24.0;

/// Where the parts of an entry stand, and when they come.
#[derive(Debug)]
struct Shape {
    /// One bracket for the rows that share it.
    bracket: String,
    /// Left edge of the start, and of the length; centres of the plus sign and of the word's last letter.
    start: f32,
    length: f32,
    plus: f32,
    own: f32,
    time: (f32, f32),
}

impl Shape {
    fn new(e: &Entry, time: (f32, f32), r: &Rails) -> Self {
        let centre = |k: usize| r.column(k) + r.col / 2.0;
        let (a, z) = (centre(e.first), centre(e.first + e.rows - 1));
        let (top, bar) = (r.upper_edge(), r.upper_edge() + 24.0);
        let bracket = format!("M{a:.1} {top}V{bar}H{z:.1}V{top}M{:.1} {bar}V{}", (a + z) / 2.0, bar + 22.0);
        // `304, 8`, or in words for an empty one
        let digits = |n: usize| n.to_string().len() as f32 * DIGIT;
        let (before, width) = if e.word.1 == 0 { (0.0, 122.0) } else { (digits(e.word.0) + 2.0 * DIGIT, digits(e.word.1)) };
        let start = (a + z - before - width - 50.0 - r.tile_w()) / 2.0;
        let plus = start + before + width + 25.0;
        Self { bracket, start, length: start + before, plus, own: plus + 25.0 + r.tile_w() / 2.0, time }
    }

    /// The part from `a` to `b` of its making, 0 to 1.
    fn part(&self, t: f32, a: f32, b: f32) -> f32 {
        ease(t, self.time.0 + a * self.time.1, self.time.0 + b * self.time.1)
    }

    /// Bracket and numbers, and a line that leads to the word on the tape.
    fn draw<'a>(&self, t: f32, e: &Entry, reel: &Reel) -> Svgr<'a> {
        let digits = |x: f32, text: String| mono(x, OWN + 14.5, DIGITS, true, INK, Anchor::Start, text);
        let (at, long) = e.word;
        let numbers = if long == 0 {
            let none = || rich(self.start, OWN + 14.5, 38.0, Anchor::Start, &format!("length `{long}`"));
            fframes::svgr!(<g>{seen(self.part(t, 0.4, 0.75), none)}</g>)
        } else {
            // The numbers are named once
            let name = |x: f32, n: usize, text: &'a str| {
                self.named().then(|| serif(x + n.to_string().len() as f32 * DIGIT / 2.0, OWN + 53.0, 32.0, INK2, Anchor::Middle, text))
            };
            let start = || fframes::svgr!(<g>{digits(self.start, format!("{at},"))}{name(self.start, at, "start")}</g>);
            let length = || fframes::svgr!(<g>{digits(self.length, long.to_string())}{name(self.length, long, "length")}</g>);
            fframes::svgr!(<g>
                {seen(self.part(t, 0.3, 0.5), start)}{self.lead(t, e, reel)}{seen(self.part(t, 0.8, 1.0), length)}
            </g>)
        };
        fframes::svgr!(<g>
            <path d={self.bracket.clone()} fill="none" stroke={GOLD} stroke-width="3" opacity={self.part(t, 0.0, 0.4)} />
            {numbers}
            <g opacity={self.part(t, 0.4, 0.75)}>{mono(self.plus, OWN + 14.5, DIGITS, false, INK2, Anchor::Middle, "+")}</g>
        </g>)
    }

    /// The first entry says what its two numbers are.
    fn named(&self) -> bool {
        ENTRY.iter().all(|other| self.time.0 <= other.0)
    }

    /// From the start to that place on the tape, and on along the word.
    fn lead<'a>(&self, t: f32, e: &Entry, reel: &Reel) -> Svgr<'a> {
        let (x0, x1, y) = reel.span(e.word);
        let under = OWN + if self.named() { 68.0 } else { 30.0 };
        let (from, to) = ((self.start + 1.5 * DIGIT, under), (x0 + 5.0, y - 34.0));
        let line = stroke(|q| curve(from, to, q), 0.0, self.part(t, 0.4, 0.75), &[]);
        let long = (x1 - x0 - 10.0) * self.part(t, 0.72, 0.95);
        let along = |w: f32| fframes::svgr!(<rect x={x0 + 3.0} y={y - 38.0} width={w} height="8" fill={GOLD} />);
        fframes::svgr!(<g opacity={self.part(t, 0.38, 0.42)}>
            <path d={line.clone()} fill="none" stroke={PAPER} stroke-width="10" opacity="0.8" />
            <path d={line} fill="none" stroke={GOLD} stroke-width="4" />
            {(long > 0.5).then(|| along(long + 2.0))}
        </g>)
    }
}

/// Left edge of the bars, the length of the one that stands for all rows, and the space before a label.
const BAR: (f32, f32) = (412.0, 1416.0);
const APART: f32 = 20.0;
/// Top edges of joins, runs and rows; and of runs and rows once the rows are a ruler.
const TOPS: [f32; 3] = [404.0, 488.0, 572.0];
const RULED: [f32; 2] = [400.0, 478.0];

/// What is written at the bars goes before they are stretched.
fn labelled(t: f32) -> f32 {
    1.0 - ease(t, RULER.0 - 0.25, RULER.0 + 0.05)
}

/// Width of a figure in a count.
const FIGURE: f32 = 18.6;

/// A number with what it counts, set like the kit's counters, from `x` on.
fn count<'a>(x: f32, y: f32, n: usize, what: &str, fills: [&'a str; 2], opacity: f32) -> Option<Svgr<'a>> {
    let (value, what) = (thousands(n), format!(" {what}"));
    seen(opacity, || {
        fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size="34" font-weight="600" fill={fills[1]}><tspan
            font-family={MONO} font-size="31" font-weight="700" fill={fills[0]}>{value}</tspan><tspan>{what}</tspan></text>)
    })
}

/// The first join's rows, in words.
fn spelled(n: usize) -> &'static str {
    ["no", "one", "two", "three", "four", "five", "six"][n]
}

/// The real block: all its joins, their number, and what it says about other blocks.
impl Tape {
    fn real<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let frame = Frame { x: 92.0, width: 1736.0, top: 330.0, bottom: 852.0 };
        let progress = linear(t, RUN.0, RUN.1);
        let ((joins, left), b) = (self.0.loom.counts(progress), &self.0.trace.block);
        let come = ease(t, OUT.1 - 0.2, OUT.1 + 0.2);
        let (own, others) = (come * labelled(t), come * (1.0 - ease(t, BARS, BARS + 0.3)));
        let block = 1.0 - ease(t, RULER.0 - 0.1, RULER.0 + 0.35);
        // The count of the joins goes to the bar that stands for it
        let (go, foot) = (ease(t, BARS, BARS + 0.5), BAR.0 + BAR.1 * self.share(joins) + APART);
        let (x, y) = (lerp(242.0, foot, go), lerp(270.0, TOPS[0] + 31.0, go));
        // The words stand still while the figures before them change
        let wait = |most: usize, now: usize| (thousands(most).len() as f32 - thousands(now).len() as f32) * FIGURE;
        let drawn = fframes::svgr!(<g>
            {seen(block, || self.0.loom.draw(frame, progress))}
            {(t > BARS).then(|| self.bars(t))}
        </g>);
        fframes::svgr!(<g>
            {real(t).then(|| tag(REAL, 1.0))}
            {seen(linear(away, 0.45, 0.85), || widened(40.0_f32.powf(1.0 - away), drawn))}
            {count(x + wait(b.open.steps, joins), y, joins, "joins", [INK, INK2], own)}
            {count(560.0 + wait(b.n, left), 270.0, left, "steps left", [INK, INK2], others)}
        </g>)
    }

    /// So many out of all rows.
    fn share(&self, count: usize) -> f32 {
        count as f32 / self.0.trace.block.n as f32
    }

    /// Joins, runs and rows to one scale. Then the scale is stretched, and the rows are a ruler.
    fn bars<'a>(&'a self, t: f32) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let zoom = ease(t, RULER.0, RULER.1);
        let (x0, all) = BAR;
        // The length that stands for all rows, as far as there is room for it
        let whole = all * (100.0 / MOST).powf(zoom);
        let edge = |share: f32| x0 + (whole * share).min(all);
        let piece = |y: f32, h: f32, from: f32, to: f32, fill: &'a str| {
            (to - from > 0.3).then(|| fframes::svgr!(<rect x={from} y={y} width={to - from} height={h} fill={fill} />))
        };
        let bar = |y: f32, h: f32, share: f32, shown: f32, fill: &'a str| piece(y, h, x0, lerp(x0, edge(share), shown), fill);
        // What belongs to long runs, and then what belongs to short ones: the rows of those are kept
        let split = |y: f32, h: f32, long: f32, share: f32, shown: f32| {
            let end = lerp(x0, edge(share), shown);
            let turn = edge(long).min(end);
            fframes::svgr!(<g>{piece(y, h, x0, turn, SLATE)}{piece(y, h, turn, end, GOLD)}</g>)
        };
        let from = |s: f32, long: f32| arrive(t, BARS + s, BARS + s + long);
        let label = |s: f32| ease(t, BARS + s, BARS + s + 0.3) * labelled(t);
        // All runs, and then as the gate counts them: only a long one can count more than once
        let runs = lerp(self.share(b.runs.all), self.share(b.runs.records), zoom);
        let long = runs - self.share(b.runs.thin);
        let (above, rows, tall) = (lerp(TOPS[1], RULED[0], zoom), lerp(TOPS[2], RULED[1], zoom), lerp(56.0, 108.0, zoom));
        let tenths: Vec<Svgr<'a>> = (1..10)
            .map(|i| edge(0.1 * i as f32))
            .filter(|&x| x < x0 + all - 2.0)
            .map(|x| fframes::svgr!(<rect x={x - 1.5} y={rows} width="3" height={tall} fill={PAPER} />))
            .collect();
        let largest = format!("the largest takes `{}` rows at once", thousands(b.open.removed_max));
        fframes::svgr!(<g>
            <g opacity={label(0.0)}>{bar(TOPS[0], 40.0, self.share(b.open.steps), from(0.4, 0.15), INK)}</g>
            {split(above, 40.0, long, runs, from(0.7, 0.25))}
            {count(edge(runs) + APART, above + 31.0, b.runs.all, &format!("runs, {} of them long", thousands(b.runs.thick)), [INK, INK2], label(0.75))}
            {(zoom < 1.0).then(|| split(rows, tall, self.share(b.runs.thick_rows), 1.0, from(1.1, 0.6)))}
            <g opacity={zoom}>{bar(rows, tall, 1.0, 1.0, HAIR)}</g>
            {count(x0 + APART, rows + 39.0, b.n, "rows", ["#FFFFFF"; 2], label(1.35))}
            {seen(label(1.85), || rich(690.0, TOPS[0] + 31.0, 36.0, Anchor::Start, &largest))}
            <g opacity={window(t, RULER.0, RULER.1 + 0.4, 0.3)}>{tenths}</g>
            {(t > RULER.0).then(|| fframes::svgr!(<g>
                {ruler(t, whole / 100.0, (rows, tall), [100.0 * runs, self.runs_of_the_miniature()], above)}
                {source(&self.counted(), window(t, ANSWERS[0], BACK.0 + 0.1, 0.3))}
            </g>))}
        </g>)
    }

    /// How the gate counts runs, and what that makes of this block's.
    fn counted(&self) -> String {
        let runs = &self.0.trace.block.runs;
        let (records, all) = (thousands(runs.records), thousands(runs.all));
        format!("mibz2 0.5.36, `src/open.rs`. A run counts once for every {CUT} rows: {records} here, not {all}")
    }

    /// For every hundred of its rows, counted as the gate counts them. None is long enough to count twice.
    fn runs_of_the_miniature(&self) -> f32 {
        let last = &self.0.trace.mini.last;
        100.0 * (1 + last.windows(2).filter(|w| w[0] != w[1]).count()) as f32 / last.len() as f32
    }
}

/// Which blocks get a map, by their runs for every hundred rows. One of them is `unit` long.
fn ruler<'a>(t: f32, unit: f32, (y, tall): (f32, f32), [runs, small]: [f32; 2], above: f32) -> Svgr<'a> {
    let x = |u: f32| (BAR.0 + unit * u).min(1828.0);
    let mid = |a: f32, b: f32| (x(a) + x(b)) / 2.0;
    let [few, some, many] = GATE;
    let shown = ANSWERS.map(|at| ease(t, at, at + 0.4));
    // What is written on it goes before the picture comes nearer
    let read = shown.map(|o| o * (1.0 - ease(t, BACK.0 - 0.2, BACK.0 + 0.1)));
    let zone = |a: f32, b: f32, fill: &'a str, o: f32| {
        (o > 0.0).then(|| fframes::svgr!(<rect x={x(a)} y={y} width={x(b) - x(a)} height={tall} fill={fill} opacity={o} />))
    };
    let number = |u: f32, o: f32| {
        let text = if u.fract() == 0.0 { format!("{u:.0}") } else { format!("{u:.1}") };
        let label = mono(x(u), y + tall + 46.0, 32.0, true, INK, Anchor::Middle, text);
        seen(o, || fframes::svgr!(<g><rect x={x(u) - 1.5} y={y + tall} width="3" height="13" fill={INK} />{label}</g>))
    };
    let two = |x: f32, a: &str, b: &str| fframes::svgr!(<g>{rich(x, y + 46.0, 38.0, Anchor::Middle, a)}{rich(x, y + 87.0, 38.0, Anchor::Middle, b)}</g>);
    let foot = y + tall + 100.0;
    let here = format!("this block: `{runs:.1}` runs for every 100 rows");
    let there = format!("the miniature: `{small:.1}`");
    fframes::svgr!(<g>
        {zone(few, some, SLATE, shown[0])}{zone(some, many, PAPER, shown[1])}{zone(some, many, SLATE, 0.45 * shown[1])}
        {number(0.0, read[0])}{number(few, read[0])}{number(some, read[0])}{number(many, read[1])}
        {seen(read[0], || fframes::svgr!(<g>
            {serif(mid(few, some), y + 67.0, 42.0, "#FFFFFF", Anchor::Middle, "the map")}
            <rect x={x(runs) - 3.0} y={above} width="3" height={y - above} fill={INK} />
            {rich(x(runs) + APART, above + 32.0, 38.0, Anchor::Start, &here)}
            <rect x={x(small) - 1.5} y={above} width="3" height={y - above} fill={INK} />
            {rich(x(small) - APART, above + 32.0, 38.0, Anchor::End, &there)}
            {serif(BAR.0, foot, 36.0, INK2, Anchor::Start, "longer runs")}
            {serif(1828.0, foot, 36.0, INK2, Anchor::End, "shorter runs")}
        </g>))}
        {seen(read[1], || two(mid(some, many), "the map, if it keeps", "few enough rows"))}
        {seen(read[2], || fframes::svgr!(<g>
            {two(mid(many, MOST), "every row,", &format!("in {PLACES} places at once"))}
            {rich(BAR.0 - APART, y + 46.0, 38.0, Anchor::End, "mere repeats:")}
            {rich(BAR.0 - APART, y + 87.0, 38.0, Anchor::End, "every row")}
        </g>))}
    </g>)
}

#[cfg(test)]
mod tests {
    use super::{EACH, GATE, SINGLE, Stretch, entries, puts};
    use crate::trace::{Open, Trace};

    /// The tape from its beginning, with the 256 single letters.
    fn read(o: &Open, (at, long): Stretch) -> Vec<u8> {
        (0..=255).chain(o.tape.iter().copied()).skip(at).take(long).collect()
    }

    #[test]
    fn copies_are_made_of_the_two_words() {
        let t = Trace::load();
        assert_eq!(puts(&t.mini.open).len(), EACH.len());
        for o in [&t.mini.open, &t.cycle.open] {
            let copying: Vec<_> = o.steps.iter().filter(|s| s.tape.is_some()).collect();
            let all = puts(o);
            assert_eq!(all.len(), copying.len());
            let mut end = SINGLE;
            for (put, step) in all.iter().zip(copying) {
                assert_eq!(put.to, (end, step.joined.len()), "laid down at the end");
                assert_eq!(put.from.map(|w| read(o, w)), [step.into_word.clone(), step.out_word.clone()]);
                assert_eq!(read(o, put.to), step.joined);
                end += put.to.1;
            }
            assert_eq!(end, SINGLE + o.tape.len());
        }
    }

    #[test]
    fn entries_give_back_the_words() {
        let t = Trace::load();
        let o = &t.mini.open;
        let rows: usize = entries(o).iter().map(|e| e.rows).sum();
        assert_eq!(rows, o.m);
        for (e, b) in entries(o).iter().zip(&o.bands) {
            let mut word = read(o, e.word);
            word.push(b.letter);
            assert_eq!(word, b.word);
        }
    }

    #[test]
    fn the_real_block_gets_its_map_outright() {
        let b = Trace::load().block;
        let runs = 100.0 * b.runs.records as f32 / b.n as f32;
        assert!((GATE[0]..GATE[1]).contains(&runs), "{runs}");
    }
}
