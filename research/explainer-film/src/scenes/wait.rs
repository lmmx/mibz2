//! What the walk is in memory, why each step waits, and what bzip2 and lbzip2 do about it.

use super::walk::{climb, flying};
use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{BLOCK, SMALL, counter, source, tag};
use crate::kit::lane::waits;
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, CELL, INK, INK2, PAPER, RED, SLATE, mono, rich};
use crate::kit::rails::{Rails, tile};
use crate::kit::ribbon::{Point, curve, stroke};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Wait(pub Arc<World>);

const SECONDS: f32 = 21.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.3,
        to: 5.7,
        text: "In memory, each row holds the next row's number and a letter.",
        say: "In memory, the diagram is one table. An entry packs the next row's number with this row's letter.",
    },
    Cue {
        from: 6.1,
        to: 10.9,
        text: "Each entry names the next row, so every step must wait.",
        say: "The walk jumps all over the table, and each load has to wait for the last.",
    },
    Cue {
        from: 11.2,
        to: 16.5,
        text: "bzip2 works during the wait. lbzip2 does so on many blocks at once.",
        say: "bzip2 expands counts and updates the checksum during that wait. lbzip2 does so on every thread.",
    },
    Cue {
        from: 16.8,
        to: 20.9,
        text: "Still, every row gets a visit of its own.",
        say: "But within each block, every row still gets a visit of its own.",
    },
];

/// The number of the row it leads to goes up each line: first row 14's, then the others'.
const NUMBER: (f32, f32) = (0.3, 0.95);
const OTHERS: (f32, f32) = (0.85, 1.75);
/// The upper cells come down onto the tiles.
const DOWN: (f32, f32) = (1.8, 2.3);

/// A load from the miniature's table: a copy of the word comes up large; then its letter goes to the
/// text, and its number leads to the next word.
#[derive(Debug, Clone, Copy)]
struct Load {
    come: (f32, f32),
    lead: (f32, f32),
}
const FIRST: [Load; 3] = [
    Load { come: (2.4, 2.95), lead: (3.4, 3.8) },
    Load { come: (3.8, 4.2), lead: (4.25, 4.65) },
    Load { come: (4.6, 4.95), lead: (5.0, 5.35) },
];
/// The parts of the large word are named.
const NAMED: f32 = 2.85;

/// The miniature gives way to the real block, and comes back.
const OUT: (f32, f32) = (6.4, 7.2);
const BACK: (f32, f32) = (16.4, 17.4);
/// Loads from the real table: three slowly, then a dozen.
const COUNT: usize = 15;
const SLOW: usize = 3;
const LOADS: (f32, f32, f32) = (7.25, 8.95, 10.1);
/// bzip2: the lane goes up, work fills in, first in one wait and then in all. lbzip2: more lanes join it.
const CLEAR: (f32, f32) = (11.1, 11.4);
const LIFT: (f32, f32) = (11.35, 12.0);
const WORK: f32 = 12.1;
const SPREAD: f32 = 13.8;
/// The visits, and when their marks go.
const VISIT: (f32, f32) = (17.6, 19.6);
const GONE: (f32, f32) = (20.3, 20.8);

/// The large word: its left edge and its middle, and the widths of its parts, 24 to 8.
const WORD: Point = (640.0, 540.0);
const PARTS: (f32, f32) = (480.0, 160.0);
/// The real block's table and the lane of time under it, both from margin to margin.
const LEFT: f32 = 92.0;
const RIGHT: f32 = 1828.0;
const TABLE: f32 = 240.0;
const TABLE_PARTS: (f32, f32) = (48.0, 16.0);
const LANE: f32 = 650.0;
const LANE_HEIGHT: f32 = 56.0;

impl Act for Wait {
    const NAME: &'static str = "Wait";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        fframes::svgr!(<g>
            {tag(SMALL, (1.0 - ease(t, OUT.0, OUT.0 + 0.3)).max(ease(t, BACK.1 - 0.3, BACK.1)))}
            {tag(BLOCK, window(t, OUT.0 + 0.2, CLEAR.1, 0.3))}
            {(t > OUT.0 && t < CLEAR.1).then(|| self.real(t))}
            {(t < OUT.1).then(|| self.words(t))}
            {(t > FIRST[0].come.0 && t < OUT.0).then(|| self.first_loads(t))}
            {(t > LOADS.0 && t < BACK.0 + 0.3).then(|| self.lanes(t))}
            {(t > BACK.0).then(|| self.visits(t))}
        </g>)
    }
}

/// The miniature: its words in memory, one after the other.
impl Wait {
    /// The diagram becomes a table of 33 words, each a number over a letter; then it is seen from afar.
    fn words<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let w = &s.weave;
        let (down, away) = (ease(t, DOWN.0, DOWN.1), ease(t, OUT.0, OUT.1));
        // From afar the same words are narrow, and the table is flat
        let r = Rails {
            top: lerp(lerp(s.plain.top, joined(&s.plain), down), TABLE + TABLE_PARTS.0 / 2.0, away),
            head: lerp(s.plain.head, TABLE_PARTS.0, away),
            tile: lerp(s.plain.tile, TABLE_PARTS.1, away),
            floor: lerp(s.plain.floor, TABLE + TABLE_PARTS.0 + TABLE_PARTS.1, away),
            col: s.plain.col * 0.02_f32.powf(away),
            ..s.plain
        };
        // The numbers are gone before they would touch
        let (close, seen) = (1.0 - linear(away, 0.0, 0.14), 1.0 - linear(away, 0.4, 0.8));
        let rows: Vec<(f32, Point, f32)> = (0..w.n).map(|row| self.number(t, &r, row)).collect();
        let line = |row: usize| 1.0 - rows[row].2;
        let numbers: Vec<Svgr<'a>> = rows
            .iter()
            .enumerate()
            .filter(|(_, q)| q.0 > 0.0)
            .map(|(row, &(p, (x, y), _))| {
                let there = linear(p, 0.8, 1.0);
                let (wide, high) = ((r.tile_w() - 2.4).max(0.1), r.head - 2.4);
                let left = r.row(row) + (r.col - wide) / 2.0;
                fframes::svgr!(<g>
                    <rect x={left} y={r.top - high / 2.0} width={wide} height={high} fill={CELL} opacity={there} />
                    <g opacity={close}>
                        <rect x={x - 18.0} y={y - 15.0} width="36" height="30" rx="4" fill={PAPER} opacity={1.0 - there} />
                        {mono(x, y + 10.0, 28.0, true, INK, Anchor::Middle, w.psi[row].to_string())}
                    </g>
                </g>)
            })
            .collect();
        fframes::svgr!(<g>
            <g opacity={close}>{s.text.draw(s.pose, LineLook { gold: 0.0, numbers: 0.0, ..LineLook::FULL })}</g>
            <g opacity={seen}>{w.draw(&r, WeaveLook { line: &line, numbers: close, ..WeaveLook::LINES })}{numbers}</g>
        </g>)
    }

    /// The number on its way up the line of `row`: how far it is, where it is, and how much of the line is gone.
    fn number(&self, t: f32, r: &Rails, row: usize) -> (f32, Point, f32) {
        let w = &self.0.stage.weave;
        let (start, end) = if row == w.walk[0] {
            NUMBER
        } else {
            // Lines of one run are so close that their numbers have to go one behind another
            let breaks = |row: usize| row > 0 && w.psi[row] != w.psi[row - 1] + 1;
            let run = (0..=row).filter(|&q| breaks(q)).count();
            let place = (0..row).rev().take_while(|&q| !breaks(q + 1)).count();
            let late = 0.045 * place as f32 + 0.012 * run as f32;
            (OTHERS.0 + late, OTHERS.0 + late + 0.55)
        };
        let p = ease(t, start, end);
        if p >= 1.0 {
            return (p, (r.row(row) + r.col / 2.0, r.top), 1.0);
        }
        let (at, gone) = climb(r, w.ends(r, row, 0.0), p);
        (p, at, gone)
    }

    /// The first loads: the word is outlined, its copy is large, and the copy's two parts go their ways.
    fn first_loads<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let w = &s.weave;
        let r = &s.plain;
        let each: Vec<Svgr<'a>> = FIRST
            .iter()
            .enumerate()
            .filter(|(_, load)| t > load.come.0)
            .map(|(k, load)| {
                let row = w.walk[k];
                let p = ease(t, load.come.0, load.come.1);
                // It is gone before the next one gets there
                let replaced = FIRST.get(k + 1).map_or(1.0, |next| 1.0 - ease(t, next.come.0, lerp(next.come.0, next.come.1, 0.5)));
                let hot = window(t, load.come.0, load.lead.1 + 0.1, 0.2);
                let high = r.head + r.tile + 11.0;
                fframes::svgr!(<g>
                    <rect x={r.row(row) - 3.0} y={joined(r) - r.head / 2.0 - 5.0} width={r.col + 6.0} height={high} rx="7"
                        fill="none" stroke={RED} stroke-width="5" opacity={hot} />
                    <g opacity={replaced}>{self.word(row, p, k > 0)}</g>
                    {self.lead(t, k, load.lead)}
                    {(k > 0).then(|| self.write(t, k - 1, load.lead.0))}
                </g>)
            })
            .collect();
        let named = ease(t, NAMED, NAMED + 0.35);
        // All of this belongs to the table where it stands: it leaves before the table moves
        fframes::svgr!(<g opacity={1.0 - ease(t, OUT.0 - 0.35, OUT.0)}>
            <g opacity={named}>
                {rich(WORD.0 + PARTS.0 / 2.0, WORD.1 - 84.0, 38.0, Anchor::Middle, "next row, 24 bits")}
                {rich(WORD.0 + PARTS.0 + PARTS.1 / 2.0, WORD.1 - 84.0, 38.0, Anchor::Middle, "letter, 8 bits")}
            </g>
            {each}
        </g>)
    }

    /// A copy of a word on its way from the table to the middle of the picture. The first load is for
    /// its number alone: its letter is pale.
    fn word<'a>(&'a self, row: usize, p: f32, letter: bool) -> Svgr<'a> {
        let (w, r) = (&self.0.stage.weave, &self.0.stage.plain);
        let x = r.row(row) + r.col / 2.0;
        let part = |y: f32, h: f32, to: f32, wide: f32| {
            (lerp(x, to, p), lerp(y, WORD.1, p), lerp(r.tile_w(), wide, p), lerp(h, 120.0, p))
        };
        let (nx, ny, nw, nh) = part(joined(r), r.head, WORD.0 + PARTS.0 / 2.0, PARTS.0);
        let (lx, ly, lw, lh) = part(r.floor - r.tile / 2.0, r.tile - 2.0, WORD.0 + PARTS.0 + PARTS.1 / 2.0, PARTS.1);
        let pale = if letter { 1.0 } else { lerp(1.0, 0.3, p) };
        fframes::svgr!(<g>
            <g opacity={pale}>{tile(lx, ly, lw, lh, lerp(r.letter(), 72.0, p), w.last[row])}</g>
            <rect x={nx - nw / 2.0} y={ny - nh / 2.0} width={nw} height={nh} fill={CELL} stroke={INK2}
                stroke-width={lerp(1.2, 2.4, p)} />
            {mono(nx, ny + lerp(10.0, 26.0, p), lerp(28.0, 72.0, p), true, INK, Anchor::Middle, w.psi[row].to_string())}
        </g>)
    }

    /// The walker goes from the number to the word that it names.
    fn lead<'a>(&'a self, t: f32, k: usize, (start, end): (f32, f32)) -> Svgr<'a> {
        let (p, left) = (ease(t, start, end), 1.0 - ease(t, end + 0.25, end + 0.5));
        let stays = k + 1 == FIRST.len();
        if p <= 0.0 || (left <= 0.0 && !stays) {
            return Svgr::empty();
        }
        let r = &self.0.stage.plain;
        let from = (WORD.0 + PARTS.0 / 2.0, WORD.1 + 62.0);
        let to = (r.row(self.0.stage.weave.walk[k + 1]) + r.col / 2.0, joined(r) - r.head / 2.0 - 48.0);
        let (x, y) = curve(from, to, p);
        fframes::svgr!(<g opacity={if stays { 1.0 } else { left }}>
            <path d={stroke(|q| curve(from, to, q), 0.0, p, &[])} fill="none" stroke={INK} stroke-width="4" />
            <circle cx={x} cy={y} r="11" fill={INK} stroke="#FFFFFF" stroke-width="3" />
        </g>)
    }

    /// The word's letter goes to its place in the text.
    fn write<'a>(&'a self, t: f32, at: usize, start: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (p, solid) = (ease(t, start, start + 0.5), 1.0 - ease(t, start + 0.55, start + 0.8));
        if p <= 0.0 || solid <= 0.0 {
            return Svgr::empty();
        }
        let centre = curve((s.pose.at(at) + s.pose.col / 2.0, s.pose.y), (WORD.0 + PARTS.0 + PARTS.1 / 2.0, WORD.1), 1.0 - p);
        let small = ease(p, 0.0, 0.45);
        let (w, h) = (lerp(PARTS.1, s.plain.tile_w(), small), lerp(120.0, s.plain.tile - 2.0, small));
        fframes::svgr!(<g opacity={solid}>{flying(centre, w, h, lerp(72.0, s.plain.letter(), small), s.text.letters[at])}</g>)
    }
}

/// Where the upper cells lie once they have come down onto the tiles.
fn joined(r: &Rails) -> f32 {
    r.lower_edge(1) - r.head / 2.0
}

/// When load `k` from the real table starts; `starts(COUNT)` is the end of the last one.
fn starts(k: usize) -> f32 {
    if k <= SLOW {
        lerp(LOADS.0, LOADS.1, k as f32 / SLOW as f32)
    } else {
        lerp(LOADS.1, LOADS.2, (k - SLOW) as f32 / (COUNT - SLOW) as f32)
    }
}

/// The real block: a table, and time.
impl Wait {
    /// The whole table as one bar, where the walk's first loads land on it, and from when to when each lasts.
    fn real<'a>(&'a self, t: f32) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let away = ease(t, OUT.0, OUT.1);
        // The bar lies under the miniature's words, and is what is left when they are too narrow to see
        let r = &self.0.stage.plain;
        let part = |y: f32, h: f32, to: f32, high: f32| (lerp(y, to, away), lerp(h, high, away));
        let (ny, nh) = part(joined(r) - r.head / 2.0, r.head, TABLE, TABLE_PARTS.0);
        let (ly, lh) = part(r.lower_edge(1), r.tile, TABLE + TABLE_PARTS.0, TABLE_PARTS.1);

        let each: Vec<Svgr<'a>> = (0..COUNT).filter(|&k| t > starts(k)).map(|k| self.landing(t, k)).collect();
        let known = ease(t, OUT.1 - 0.3, OUT.1 + 0.1);
        let size = format!("the table: {:.1} MB", megabytes(b.n));
        fframes::svgr!(<g opacity={1.0 - ease(t, CLEAR.0, CLEAR.1)}>
            <g opacity={linear(away, 0.0, 0.1)}>
                <rect x={LEFT} y={ny} width={RIGHT - LEFT} height={nh} fill={CELL} stroke={INK2} stroke-width="1.6" />
                <rect x={LEFT} y={ly} width={RIGHT - LEFT} height={lh} fill={INK2} opacity="0.6" />
            </g>
            <g opacity={known}>{rich(LEFT, TABLE - 24.0, 38.0, Anchor::Start, &size)}</g>
            {each}
        </g>)
    }

    /// Load `k`: from the moment its row is known a line leads to that row, and the answer comes back
    /// when the wait is over.
    fn landing<'a>(&'a self, t: f32, k: usize) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let (start, end) = (starts(k), starts(k + 1));
        let x = LEFT + (RIGHT - LEFT) * (b.walk_first[k] as f32 + 0.5) / b.n as f32;
        let (foot, top) = ((bar_at(k), LANE), (x, TABLE + TABLE_PARTS.0 + TABLE_PARTS.1));
        let next = (bar_at(k + 1), LANE);
        let slow = k < SLOW;
        let half = lerp(start, end, 0.5);
        let (go, back) = (ease(t, start, half), ease(t, half, end));
        let (landed, hot) = (arrive(t, half - 0.03, half + 0.1), 1.0 - ease(t, end, end + 0.25));
        let reach = 12.0 * hot;
        // Dots need some length to lie on
        let answer = (slow && back > 0.01 && t < end + 0.3).then(|| {
            let (d, left) = (stroke(|q| curve(top, next, q), 0.0, back, &[]), 1.0 - ease(t, end, end + 0.3));
            fframes::svgr!(<path d={d} stroke-dasharray="3 7" opacity={left} />)
        });
        let walker = (slow && t < end).then(|| {
            let (x, y) = if back > 0.0 { curve(top, next, back) } else { curve(foot, top, go) };
            fframes::svgr!(<circle cx={x} cy={y} r="11" fill={INK} stroke="#FFFFFF" stroke-width="3" />)
        });
        let high = TABLE_PARTS.0 + TABLE_PARTS.1;
        fframes::svgr!(<g>
            <g fill="none" stroke={INK} stroke-width="2.6">
                <path d={stroke(|q| curve(foot, top, q), 0.0, go.max(0.001), &[])} opacity="0.8" />
                {answer}
            </g>
            <g opacity={landed}>
                <rect x={x - 2.0} y={TABLE} width="4" height={high} fill={INK} />
                <rect x={x - 3.5} y={TABLE - reach} width="7" height={high + 2.0 * reach} fill={RED} opacity={hot} />
            </g>
            {walker}
        </g>)
    }

    /// The lane of time. Then what decoders make of it: work inside the waits, and in lbzip2 such a lane
    /// on every thread, each with a block of its own.
    fn lanes<'a>(&'a self, t: f32) -> Svgr<'a> {
        let up = ease(t, LIFT.0, LIFT.1);
        let (x0, y0) = (lerp(LEFT, 250.0, up), lerp(LANE, 250.0, up));
        // Each lane comes out from under the one above it
        let out = |i: usize| {
            let start = SPREAD + 0.25 * (i as f32 - 1.0);
            if i == 0 { 1.0 } else { ease(t, start, start + 0.7) }
        };
        let each: Vec<Svgr<'a>> = (0..PHASE.len())
            .rev()
            .filter(|&i| out(i) > 0.0)
            .map(|i| {
                let y = y0 + 112.0 * (1..=i).map(out).sum::<f32>();
                let named = ease(t, SPREAD - 0.45, SPREAD - 0.05) * linear(out(i), 0.4, 1.0);
                let (wide, high) = (RIGHT - x0 + 8.0, LANE_HEIGHT + 6.0);
                fframes::svgr!(<g>
                    <rect x={x0 - 4.0} y={y - 3.0} width={wide} height={high} fill={PAPER} opacity={f32::from(i > 0)} />
                    {lane(t, i, x0, y)}
                    <g opacity={named}>{rich(LEFT, y + 40.0, 38.0, Anchor::Start, &format!("block {}", i + 1))}</g>
                </g>)
            })
            .collect();
        let piece = x0 + (RIGHT - x0) / COUNT as f32 * (1.0 - PHASE[0]) + INSET + PIECE / 2.0;
        fframes::svgr!(<g opacity={1.0 - ease(t, BACK.0, BACK.0 + 0.3)}>{each}{lane_labels(t, piece)}</g>)
    }
}

/// Lane `i`, from `x0` to the margin: one wait behind another, and work inside each of them.
fn lane<'a>(t: f32, i: usize, x0: f32, y: f32) -> Svgr<'a> {
    let col = (RIGHT - x0) / COUNT as f32;
    // Lane 1 moves on a little as it goes up: like the others it is then somewhere in its walk
    let phase = PHASE[i] * if i == 0 { ease(t, LIFT.0, LIFT.1) } else { 1.0 };
    let each: Vec<Svgr<'a>> = (0..=COUNT)
        .map(|k| {
            let a = x0 + (k as f32 - phase) * col;
            let grown = if k < COUNT { linear(t, starts(k), starts(k + 1)) } else { 1.0 };
            let wait = waits(a.max(x0), (a + col * grown).min(RIGHT), y, LANE_HEIGHT);
            // Work comes to one wait first, then to all, and only where the whole piece is in the lane
            let start = WORK + if k == 1 { 0.0 } else { 0.55 + 0.05 * k as f32 };
            let side = PIECE * arrive(t, start, start + 0.3);
            let (x, y) = (a + INSET + (PIECE - side) / 2.0, y + (LANE_HEIGHT - side) / 2.0);
            let work = (side > 0.0 && a + INSET > x0 && a + INSET + PIECE + 6.0 < RIGHT)
                .then(|| fframes::svgr!(<rect x={x} y={y} width={side} height={side} rx="3" fill={SLATE} />));
            fframes::svgr!(<g>{wait}{work}</g>)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// What is written at the lanes: how long a wait is, what the pieces are, and that there are more lanes.
fn lane_labels<'a>(t: f32, piece: f32) -> Svgr<'a> {
    let told = window(t, starts(1), CLEAR.1, 0.35);
    let work = ease(t, WORK + 0.1, WORK + 0.5);
    let more = ease(t, SPREAD + 1.4, SPREAD + 1.7);
    let foot = LANE + LANE_HEIGHT + 24.0;
    let (a, b) = (bar_at(0) + 2.0, bar_at(1) - 2.0);
    let (first, arrow) = (
        format!("M{a:.1} {:.1}V{foot:.1}H{b:.1}V{:.1}", foot - 12.0, foot - 12.0),
        format!("M{:.1} {:.1}H{RIGHT}m-13 -9l13 9l-13 9", RIGHT - 60.0, foot + 33.0),
    );
    let dots: Vec<Svgr<'a>> =
        (0..3).map(|i| fframes::svgr!(<circle cx={LEFT + 56.0} cy={800.0 + 22.0 * i as f32} r="4.5" fill={INK} />)).collect();
    fframes::svgr!(<g>
        <g opacity={told}>
            <path d={first} fill="none" stroke={INK} stroke-width="3" />
            {rich(LEFT, foot + 44.0, 38.0, Anchor::Start, "one wait: about 60 cycles")}
            {rich(RIGHT - 74.0, foot + 44.0, 38.0, Anchor::End, "time")}
            <path d={arrow} fill="none" stroke={INK} stroke-width="3" />
        </g>
        {source("Rows: this block's own walk. Cycles: a memory probe, random reads over 4 MiB, i9-10900K", told)}
        <g opacity={work}>
            <path d={format!("M{piece:.1} 258V222H{:.1}", piece + 26.0)} fill="none" stroke={INK} stroke-width="3" />
            {rich(piece + 38.0, 233.0, 38.0, Anchor::Start, "write, expand counts, update the checksum")}
        </g>
        {source("Schematic: the pieces of work are not to scale", work)}
        <g opacity={more}>{dots}</g>
    </g>)
}

/// How much of its first wait each lane has behind it.
const PHASE: [f32; 5] = [0.45, 0.2, 0.72, 0.33, 0.9];
/// A piece of work, and where it lies in its wait. Its size says nothing about time.
const PIECE: f32 = 28.0;
const INSET: f32 = 12.0;

/// Where wait `k` begins in the lane, and the one before it ends.
fn bar_at(k: usize) -> f32 {
    LEFT + (RIGHT - LEFT) * k as f32 / COUNT as f32
}

/// The table's size: four bytes for each row.
fn megabytes(rows: usize) -> f32 {
    4.0 * rows as f32 / 1e6
}

/// When visit `k` of `n` is made: quicker and quicker.
fn visited(k: usize, n: usize) -> f32 {
    lerp(VISIT.0, VISIT.1, (k as f32 / (n - 1) as f32).powf(0.6))
}

impl Wait {
    /// The miniature again: the walk marks each of the 33 rows once.
    fn visits<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let away = 1.0 - ease(t, BACK.0, BACK.1);
        // It comes back the way it went, but is seen only when it is wide enough to be known again
        let r = Rails { col: s.plain.col * 0.3_f32.powf(away), ..s.plain };
        let (close, seen) = (1.0 - linear(away, 0.0, 0.25), 1.0 - linear(away, 0.3, 0.85));
        let left = 1.0 - ease(t, GONE.0, GONE.1);
        let n = s.weave.n;
        let done = (0..n).take_while(|&k| t >= visited(k, n)).count();
        let marks: Vec<Svgr<'a>> = (0..done)
            .map(|k| {
                let at = visited(k, n);
                let (new, hot) = (arrive(t, at - 0.03, at + 0.12), 1.0 - ease(t, at + 0.12, at + 0.37));
                let (wide, high) = (lerp(7.0, 9.0, hot), (new * lerp(20.0, 30.0, hot)).max(0.5));
                let (x, y) = (r.row(s.weave.walk[k]) + (r.col - wide) / 2.0, r.floor + 9.0);
                fframes::svgr!(<g>
                    <rect x={x} y={y} width={wide} height={high} rx="1.5" fill={INK} />
                    <rect x={x} y={y} width={wide} height={high} rx="1.5" fill={RED} opacity={hot} />
                </g>)
            })
            .collect();
        let count = if done == 1 { "visit" } else { "visits" };
        fframes::svgr!(<g>
            <g opacity={close}>{s.text.draw(s.pose, LineLook { gold: 0.0, numbers: 0.0, ..LineLook::FULL })}</g>
            <g opacity={seen}>{s.weave.draw(&r, WeaveLook { numbers: close, ..WeaveLook::LINES })}</g>
            <g opacity={left}>{marks}</g>
            {counter(960.0, 262.0, &done.to_string(), count, left * f32::from(done > 0))}
        </g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    #[test]
    fn each_answer_names_the_next_word_and_a_letter() {
        let t = Trace::load();
        let m = &t.mini;
        let rows: Vec<usize> = (0..=FIRST.len()).map(|k| m.walk[k]).collect();
        assert_eq!(rows, [14, 5, 26, 23]);
        for k in 0..FIRST.len() {
            assert_eq!(m.psi[rows[k]], rows[k + 1]);
        }
        // The first word is loaded for its number; letters come with the second and the third
        assert_eq!([m.last[rows[1]], m.last[rows[2]]], [m.block[0], m.block[1]]);
    }

    #[test]
    fn a_load_starts_when_the_one_before_it_has_ended() {
        let t = Trace::load();
        assert_eq!(t.block.walk_first[0], t.block.primary);
        assert!(t.block.walk_first.len() >= COUNT && t.block.walk_first.iter().all(|&r| r < t.block.n));
        assert!((0..COUNT).all(|k| starts(k) < starts(k + 1)));
        assert_eq!((starts(0), starts(COUNT)), (LOADS.0, LOADS.2));
        assert_eq!((bar_at(0), bar_at(COUNT)), (LEFT, RIGHT));
        assert_eq!(format!("{:.1}", megabytes(t.block.n)), "3.6");
    }

    #[test]
    fn every_row_is_visited_once() {
        let t = Trace::load();
        let mut rows = t.mini.walk.clone();
        rows.sort_unstable();
        assert!(rows.into_iter().eq(0..t.mini.n));
        assert!((1..t.mini.n).all(|k| visited(k - 1, t.mini.n) < visited(k, t.mini.n)));
    }
}
