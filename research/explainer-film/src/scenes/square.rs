//! The whole sorted table: why the next letter stands at the front of the row that ends in this one, and how
//! equal letters are told apart when only two columns are left.

use super::arrange::Plate;
use crate::kit::act::Act;
use crate::kit::frame::{SMALL, numbered, tag};
use crate::kit::look::{Anchor, INK, INK2, RED, hue, letter, mono, rich};
use crate::kit::rails::tile;
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::f32::consts::{FRAC_PI_2, PI};
use std::ops::Range;
use std::sync::Arc;

#[derive(Debug)]
pub struct Square(pub Arc<World>);

const SECONDS: f32 = 53.0;

/// The plate: 33 cells by 33, and the enlarged row above it.
const PLATE: Plate = Plate { x: 597.0, y: 196.0, cell: 22.0 };
const STRIP: f32 = 128.0;
/// How present the rows are that step back.
const QUIET: f32 = 0.2;

/// The text's own row comes out; its first letter goes round; the new row goes to its place.
const OWN: f32 = 1.0;
const LIFT: (f32, f32) = (1.3, 2.5);
const FIRST: f32 = 2.8;
const ROUND: (f32, f32) = (4.4, 6.2);
const FRONT: f32 = 6.4;
const DOWN: (f32, f32) = (8.2, 9.6);
const BACK_RING: f32 = 10.2;
const FRONT_RING: f32 = 11.2;
const SECOND: f32 = 12.4;
const RULE: (f32, f32) = (13.6, 16.8);
/// The middle goes; the sorted column comes; which of the twelve?
const LOSE: (f32, f32) = (17.0, 18.0);
const SORTED: (f32, f32) = (18.4, 20.2);
const NOTHING: f32 = 20.4;
const WHICH: (f32, f32) = (21.4, 24.0);

/// Everything is back, and twelve rows are looked at.
const TWELVE: f32 = 24.5;
const REST: f32 = 26.0;
const TURN: (f32, f32) = (27.5, 29.3);
const TRAVEL: (f32, f32) = (29.6, 31.8);
const COUNTED: f32 = 32.0;
const THIRD: f32 = 34.0;
const FOUND: f32 = 35.2;
const UNSEEN: (f32, f32) = (36.4, 37.2);
const LEAVES: f32 = 38.4;
const FIFTH: f32 = 39.0;
const ASK: f32 = 40.4;
const TOLD: f32 = 43.0;
const NEXT: f32 = 44.6;
const CLEAR: f32 = 46.6;
const FALL: (f32, f32) = (47.0, 50.5);

impl Act for Square {
    const NAME: &'static str = "Square";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        fframes::svgr!(<g>
            {tag(SMALL, 1.0)}
            {self.table(t)}{self.strip(t)}{self.twelve(t)}{self.marks(t)}{self.so_far(t)}
        </g>)
    }
}

/// An outline around some cells of one column.
fn ring<'a>(column: usize, rows: Range<usize>, opacity: f32) -> Svgr<'a> {
    if opacity <= 0.0 {
        return Svgr::empty();
    }
    PLATE.frame(column as f32..column as f32 + 1.0, rows.start as f32..rows.end as f32, opacity)
}

/// Words beside a row, on its left or on its right, with a line to it.
fn beside<'a>(row: f32, right: bool, text: &str, opacity: f32) -> Svgr<'a> {
    if opacity <= 0.0 {
        return Svgr::empty();
    }
    let (_, y) = PLATE.mid(0.0, row);
    let (edge, far) = if right { (PLATE.x + 33.0 * PLATE.cell, 1.0) } else { (PLATE.x, -1.0) };
    let anchor = if right { Anchor::Start } else { Anchor::End };
    let (a, b) = (edge + far * 38.0, edge + far * 64.0);
    fframes::svgr!(<g opacity={opacity}>
        <path d={format!("M{a:.1} {y:.1}H{b:.1}")} stroke={INK} stroke-width="3" fill="none" />
        {rich(edge + far * 74.0, y + 12.0, 38.0, anchor, text)}
    </g>)
}

/// The rows of `column` that hold `b`.
fn places(column: &[u8], b: u8) -> Vec<usize> {
    (0..column.len()).filter(|&r| column[r] == b).collect()
}

/// Neighbouring rows, together.
fn groups(rows: &[usize]) -> Vec<Range<usize>> {
    rows.chunk_by(|a, b| a + 1 == *b).map(|g| g[0]..g[g.len() - 1] + 1).collect()
}

impl Square {
    /// The letter in a column of sorted row `r`.
    fn cell(&self, r: usize, j: usize) -> u8 {
        let m = &self.0.trace.mini;
        let k = m.walk.iter().position(|&q| q == r).expect("a row of the walk");
        m.block[(k + j) % m.n]
    }

    fn next(&self, r: usize) -> usize {
        self.0.stage.weave.psi[r]
    }

    fn table<'a>(&'a self, t: f32) -> Svgr<'a> {
        let m = &self.0.trace.mini;
        let own = m.primary;
        let (found, last) = (self.next(own), m.n - 1);
        if t >= FALL.1 {
            return self.lines(t);
        }
        if t >= FALL.0 {
            return self.fall(t);
        }
        let back = ease(t, TWELVE - 0.4, TWELVE);
        // The middle, the first column and the last are there or gone on their own
        let middle = 1.0 - ease(t, LOSE.0, LOSE.1) + back - ease(t, UNSEEN.0, UNSEEN.1);
        let front = 1.0 - ease(t, LOSE.0, LOSE.1) + ease(t, SORTED.1 - 0.3, SORTED.1).max(back);
        let front = front.min(1.0);
        // Which rows are meant: one, the one it leads to, twelve of them, or all
        let quiet = window(t, OWN, LOSE.0 + 0.3, 0.5);
        let dozen = window(t, TWELVE + 0.2, COUNTED + 0.6, 0.5);
        let twelve = places(&m.first, b'a');
        let rows: Vec<Svgr<'a>> = (0..m.n)
            .map(|r| {
                let mut light = lerp(1.0, QUIET, quiet);
                if r == own {
                    light = light.max(1.0 - ease(t, DOWN.0, DOWN.1));
                }
                if r == found {
                    light = light.max(ease(t, DOWN.1 - 0.2, DOWN.1));
                }
                // The twelve themselves are drawn on their own while they move
                let there = if twelve.contains(&r) && t < TURN.0 { 1.0 } else { QUIET };
                light = light.min(lerp(1.0, there, dozen));
                fframes::svgr!(<g>
                    {PLATE.cells(std::iter::once(((0.0, r as f32), self.cell(r, 0))), light * front)}
                    {PLATE.cells((1..last).map(|j| ((j as f32, r as f32), self.cell(r, j))), light * middle)}
                    {PLATE.cells(std::iter::once(((last as f32, r as f32), self.cell(r, last))), light)}
                </g>)
            })
            .collect();
        // The first column is the last one, sorted: every letter goes over to its place
        let sorting = window(t, SORTED.0, SORTED.1, 0.15);
        let going: Vec<Svgr<'a>> = (0..m.n)
            .filter(|_| sorting > 0.0)
            .map(|r| {
                let late = 0.6 * r as f32 / m.n as f32;
                let p = ease(t, SORTED.0 + late, SORTED.0 + late + SORTED.1 - SORTED.0 - 0.6);
                let at = (lerp(last as f32, 0.0, p), lerp(self.next(r) as f32, r as f32, p));
                PLATE.cells(std::iter::once((at, m.first[r])), sorting)
            })
            .collect();
        let gone = window(t, NOTHING, TWELVE, 0.4).max(window(t, UNSEEN.1, FALL.0, 0.4));
        let (x, y) = (PLATE.x + 1.6 * PLATE.cell, PLATE.y);
        let empty = fframes::svgr!(<rect x={x} y={y} width={(last as f32 - 2.2) * PLATE.cell} height={m.n as f32 * PLATE.cell} rx="6"
            fill="none" stroke={INK2} stroke-width="2.5" stroke-dasharray="4 12" opacity={0.7 * gone} />);
        let (_, y) = PLATE.mid(0.0, own as f32);
        let number = window(t, 0.0, OWN + 0.3, 0.3);
        fframes::svgr!(<g>{empty}{rows}{going}
            <g opacity={number}>{numbered(PLATE.x - 40.0, y + 11.0, 30.0, 1.0)}{mono(PLATE.x - 40.0, y + 11.0, 30.0, true, INK, Anchor::Middle, own.to_string())}</g>
        </g>)
    }

    /// Row 14 in large; its first letter goes to the back; and what this makes is row 5.
    fn strip<'a>(&'a self, t: f32) -> Svgr<'a> {
        if !(LIFT.0..DOWN.1).contains(&t) {
            return Svgr::empty();
        }
        let (m, line) = (&self.0.trace.mini, self.0.stage.pose);
        let (own, found) = (m.primary, self.next(m.primary));
        let (up, down) = (ease(t, LIFT.0, LIFT.1), ease(t, DOWN.0, DOWN.1));
        let large = up - down;
        let from = if t < ROUND.1 { own } else { found };
        let round = linear(t, ROUND.0, ROUND.1);
        let shift = ease(round, 0.25, 0.85);
        let each: Vec<Svgr<'a>> = (0..m.n)
            .map(|j| {
                let b = m.block[j];
                // The first letter goes below the others to the back. At the end the sine is a hair below zero,
                // which has no power
                let (slot, dip) = match j {
                    0 => (ease(round, 0.0, 1.0) * (m.n - 1) as f32, 66.0 * (PI * ease(round, 0.0, 1.0)).sin().max(0.0).powf(0.4)),
                    _ => (j as f32 - shift, 0.0),
                };
                let small = PLATE.mid(slot, from as f32);
                let (x, y) = (lerp(small.0, line.at(0) + (slot + 0.5) * line.col, large), lerp(small.1, STRIP + dip, large));
                let grown = |a: f32, b: f32| lerp(a * PLATE.cell, b, large);
                let (w, h) = (grown(0.93, line.col - 7.0), grown(0.93, 54.0));
                let ringed = if j == 0 {
                    window(t, FIRST, DOWN.0, 0.3)
                } else if j == 1 {
                    window(t, FRONT, DOWN.0, 0.3)
                } else {
                    0.0
                };
                fframes::svgr!(<g>
                    {tile(x, y, w, h, grown(0.73, 38.0), b)}
                    <rect x={x - w / 2.0 - 3.0} y={y - h / 2.0 - 3.0} width={w + 6.0} height={h + 6.0} rx="6" fill="none" stroke={RED}
                        stroke-width="4.5" opacity={ringed} />
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// The twelve rows that begin with `a`: the letter goes to the back of each, and the rows go to where
    /// they stand in the table, none passing another.
    fn twelve<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = (t >= TURN.0) as u8 as f32 * (1.0 - ease(t, COUNTED, COUNTED + 0.6));
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let m = &self.0.trace.mini;
        let (turn, last) = (ease(t, TURN.0, TURN.1), (m.n - 1) as f32);
        let shift = ease(turn, 0.3, 0.9);
        let rows = places(&m.first, b'a');
        let y = |r: usize| lerp(r as f32, self.next(r) as f32, ease(t, TRAVEL.0, TRAVEL.1));
        let rest: Vec<Svgr<'a>> =
            rows.iter().map(|&r| PLATE.cells((1..m.n).map(|j| ((j as f32 - shift, y(r)), self.cell(r, j))), shown)).collect();
        // The letters pass over the rows, all twelve as one
        let going = PLATE.cells(rows.iter().map(|&r| ((last * turn, y(r)), b'a')), shown);
        let around = window(t, TURN.0, TURN.1 + 0.2, 0.2);
        let frame = PLATE.frame(last * turn..last * turn + 1.0, rows[0] as f32..(rows[rows.len() - 1] + 1) as f32, around);
        fframes::svgr!(<g>{rest}{going}{frame}</g>)
    }

    /// `1`, `2`, `3` beside equal letters, from the top, on the left of the first column or the right of the last.
    fn counted<'a>(&self, b: u8, right: bool, strong: usize, shown: f32, only: f32) -> Svgr<'a> {
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let m = &self.0.trace.mini;
        let column = if right { &m.last } else { &m.first };
        let x = if right { PLATE.x + m.n as f32 * PLATE.cell + 21.0 } else { PLATE.x - 21.0 };
        let each: Vec<Svgr<'a>> = places(column, b)
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let (_, y) = PLATE.mid(0.0, r as f32);
                let light = if i < strong { 1.0 } else { lerp(1.0, 0.25, only) };
                fframes::svgr!(<g opacity={shown * light}>{mono(x, y + 8.0, 23.0, true, INK, Anchor::Middle, (i + 1).to_string())}</g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    fn marks<'a>(&'a self, t: f32) -> Svgr<'a> {
        let m = &self.0.trace.mini;
        let (own, last) = (m.primary, m.n - 1);
        let found = self.next(own);
        let third = self.next(found);
        let (a, space) = (places(&m.first, b'a'), places(&m.first, b' '));
        let rings = |rows: &[usize], opacity: f32| groups(rows).into_iter().map(|g| ring(last, g, opacity)).collect::<Vec<Svgr<'a>>>();
        let (dozen, which) = (window(t, TWELVE + 0.4, TURN.0 + 0.1, 0.35), window(t, WHICH.0, WHICH.1 + 0.4, 0.4));
        let rule = window(t, RULE.0, RULE.1, 0.4);
        let mine = window(t, THIRD, LEAVES, 0.35);
        let (y, h) = (PLATE.y + a[0] as f32 * PLATE.cell, a.len() as f32 * PLATE.cell);
        fframes::svgr!(<g>
            // Row 14, and the row it turns into
            {beside(own as f32, false, "row number 14", window(t, OWN, ROUND.0 + 0.3, 0.3))}
            {beside(found as f32, false, "row number 5", window(t, DOWN.1 + 0.05, RULE.0, 0.2))}
            {ring(last, found..found + 1, window(t, BACK_RING, LOSE.0, 0.3))}
            {ring(0, found..found + 1, window(t, FRONT_RING, LOSE.0, 0.3))}
            {beside(found as f32, true, "our letter is at the back", rule)}
            {beside(found as f32, false, "the next letter is at the front", rule * ease(t, RULE.0 + 1.2, RULE.0 + 1.6))}
            // Twelve letters, and one is meant
            {rich(PLATE.x + 40.0, PLATE.y - 26.0, 38.0, Anchor::End, "first column").at_opacity(window(t, SORTED.1 - 0.4, TWELVE, 0.3))}
            {rich(PLATE.x + 32.0 * PLATE.cell - 18.0, PLATE.y - 26.0, 38.0, Anchor::Start, "last column").at_opacity(window(t, LOSE.1 - 0.4, TWELVE, 0.3))}
            {ring(0, own..own + 1, which)}
            {beside(own as f32, false, "our letter", which)}
            {rings(&places(&m.last, b'a'), which)}
            {beside(18.0, true, "12 of them: which one is ours?", window(t, WHICH.0 + 0.8, WHICH.1 + 0.4, 0.4))}
            // The rest of the row decides
            {ring(0, a[0]..a[0] + a.len(), dozen)}
            {beside(17.5, false, "the same first letter", dozen)}
            <rect x={PLATE.x + PLATE.cell + 3.0} y={y - 3.0} width={last as f32 * PLATE.cell} height={h + 6.0} rx="5" fill="none" stroke={INK}
                stroke-width="4" stroke-dasharray="12 7" opacity={window(t, REST, TURN.0 + 0.1, 0.35)} />
            {beside(17.5, true, "the rest decides the order", window(t, REST, TURN.0 + 0.1, 0.35))}
            // The third is the third
            {self.counted(b'a', false, 3, window(t, COUNTED, LEAVES, 0.4), ease(t, THIRD, THIRD + 0.4))}
            {self.counted(b'a', true, 3, window(t, COUNTED, LEAVES, 0.4), ease(t, THIRD, THIRD + 0.4))}
            {ring(0, own..own + 1, mine)}
            {beside(own as f32, false, "row number 14", mine)}
            {ring(last, found..found + 1, window(t, FOUND, LEAVES, 0.35))}
            {beside(found as f32, true, "row number 5", window(t, FOUND, LEAVES, 0.35))}
            // The fifth is the fifth
            {self.counted(b' ', false, 5, window(t, FIFTH, CLEAR, 0.4), 0.0)}
            {ring(0, found..found + 1, window(t, FIFTH, CLEAR, 0.35))}
            {beside(found as f32, false, "row number 5", window(t, FIFTH, CLEAR, 0.35))}
            {rings(&places(&m.last, b' '), window(t, ASK, TOLD + 0.2, 0.35))}
            {beside(19.0, true, "which one is ours?", window(t, ASK, TOLD + 0.2, 0.35))}
            {self.counted(b' ', true, space.len(), window(t, TOLD, CLEAR, 0.4), 0.0)}
            {ring(last, third..third + 1, window(t, TOLD + 0.3, CLEAR, 0.35))}
            {beside(third as f32, true, "row number 26", window(t, TOLD + 0.3, CLEAR, 0.35))}
            {ring(0, third..third + 1, window(t, NEXT, CLEAR, 0.35))}
        </g>)
    }

    /// The letters of the text that are known by now.
    fn so_far<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, FIRST + 0.5, CLEAR + 0.2, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let each: Vec<Svgr<'a>> = [FIRST + 0.5, SECOND, NEXT + 0.8]
            .into_iter()
            .zip(&self.0.trace.mini.block)
            .enumerate()
            .map(|(k, (from, &b))| {
                let drawn = letter(122.0 + 56.0 * k as f32, 884.0, 64.0, hue(b), b);
                fframes::svgr!(<g opacity={ease(t, from, from + 0.4)}>{drawn}</g>)
            })
            .collect();
        fframes::svgr!(<g opacity={shown}>{rich(92.0, 826.0, 36.0, Anchor::Start, "the text so far")}{each}</g>)
    }

    /// A line from every letter of the first column to the same letter in the last one.
    fn lines<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let line = |row: usize| {
            let from = FALL.1 + 0.2 + 1.2 * row as f32 / s.weave.n as f32;
            ease(t, from, from + 0.9)
        };
        s.weave.draw(&s.plain, WeaveLook { line: &line, ..WeaveLook::LINES })
    }

    /// The table turns on its side: the first column becomes the upper rail, the last one the lower.
    fn fall<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (m, r) = (&self.0.trace.mini, &self.0.stage.plain);
        let last = (m.n - 1) as f32;
        let late = 1.0;
        let each: Vec<Svgr<'a>> = (0..m.n)
            .map(|row| {
                let start = FALL.0 + late * row as f32 / m.n as f32;
                let p = ease(t, start, start + FALL.1 - FALL.0 - late);
                let (sin, cos) = (p * FRAC_PI_2).sin_cos();
                let x = r.row(row) + r.col / 2.0;
                let (from, to) = (PLATE.mid(0.0, row as f32), PLATE.mid(last, row as f32));
                let grown = |small: f32, large: f32| lerp(small * PLATE.cell, large, p);
                let up = (lerp(from.0, x, sin), lerp(r.top, from.1, cos));
                let down = (lerp(to.0, x, sin), lerp(r.floor - r.tile / 2.0, to.1, cos));
                let arrived = ease(p, 0.8, 1.0);
                fframes::svgr!(<g>
                    <g opacity={arrived}>{r.number(x, row, false)}{r.socket(x, m.first[row], false)}</g>
                    <g opacity={1.0 - arrived}>{tile(up.0, up.1, grown(0.93, r.tile_w()), grown(0.93, r.head), grown(0.73, r.letter()), m.first[row])}</g>
                    {tile(down.0, down.1, grown(0.93, r.tile_w()), grown(0.93, r.tile - 2.0), grown(0.73, r.letter()), m.last[row])}
                </g>)
            })
            .collect();
        let foot = fframes::svgr!(<rect x={r.x} y={r.floor + 2.0} width={m.n as f32 * r.col} height="2" fill={INK}
            opacity={0.55 * ease(t, FALL.1 - 0.4, FALL.1)} />);
        fframes::svgr!(<g>{foot}{each}</g>)
    }
}

/// A picture at an opacity.
trait Shown<'a> {
    fn at_opacity(self, opacity: f32) -> Svgr<'a>;
}

impl<'a> Shown<'a> for Svgr<'a> {
    fn at_opacity(self, opacity: f32) -> Svgr<'a> {
        fframes::svgr!(<g opacity={opacity}>{self}</g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// What the narrator says about these rows is what the trace holds.
    #[test]
    fn the_third_is_the_third() {
        let scene = Square(World::new(Trace::load()));
        let m = &scene.0.trace.mini;
        let nth = |column: &[u8], r: usize| places(column, column[r]).iter().position(|&q| q == r).expect("itself") + 1;
        let (own, five, last) = (m.primary, scene.next(m.primary), scene.next(scene.next(m.primary)));
        assert_eq!((own, five, last), (14, 5, 26));
        assert_eq!((nth(&m.first, own), nth(&m.last, five), places(&m.last, b'a').len()), (3, 3, 12));
        assert_eq!((nth(&m.first, five), nth(&m.last, last), places(&m.last, b' ').len()), (5, 5, 5));
        assert_eq!((m.first[own], m.first[five], m.first[last]), (b'a', b' ', b'b'));
        assert_eq!(groups(&places(&m.last, b'a')), [3..6, 9..12, 27..33]);
        // The rest of a row after its first letter is the start of the row it turns into, and no row passes another
        for r in 0..m.n {
            assert!((1..m.n).all(|j| scene.cell(r, j) == scene.cell(scene.next(r), j - 1)));
            assert_eq!(nth(&m.first, r), nth(&m.last, scene.next(r)));
        }
    }
}
