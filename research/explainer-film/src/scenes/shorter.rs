//! The list in memory with an entry for every row, and a shorter one: which rows still have an entry of their own.

use super::bundle::{Part, ring};
use super::wait::Wait;
use crate::kit::act::Act;
use crate::kit::entry::Entry;
use crate::kit::frame::{MINIATURE, tag};
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, GOLD, GOLD_INK, INK, PAPER, RED, rich};
use crate::kit::rails::post;
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Shorter(pub Arc<World>, Wait);

impl Shorter {
    pub fn new(world: Arc<World>) -> Self {
        Self(Arc::clone(&world), Wait(world))
    }
}

const SECONDS: f32 = 28.0;

/// The list: the start is marked, nine letters go into one entry, and the entry names its next row.
const START: f32 = 0.3;
const NINE: (f32, f32) = (1.4, 2.6);
const NEXT: f32 = 3.0;
/// The two rows that are still looked up, one after the other, and the eight between them, which are not.
const FIRST: f32 = 4.6;
const SECOND: f32 = 5.6;
const SKIP: (f32, f32) = (6.6, 7.8);
const NAMED: f32 = 8.4;
const GOLDEN: f32 = 9.4;
/// The diagram: rows 2 and 5 from top to bottom; both first letters; then one after the other.
const ROWS: f32 = 11.0;
const TOPS: f32 = 12.2;
const FIVE: f32 = 13.4;
const THREE: f32 = 14.4;
const COMES: f32 = 15.4;
const LEAVES: (f32, f32) = (16.4, 18.0);
const TWO: f32 = 19.0;
const PAIR: f32 = 20.0;
const STAYS: f32 = 21.4;
/// The rule, the start, and all six.
const RULE: f32 = 23.0;
const FROM_HERE: f32 = 24.6;
const SIX: (f32, f32) = (25.8, 26.8);

/// Row 14 leads to row 2; row 5 lies between them.
const ROW: usize = 14;
const LANDS: usize = 2;
const PASSED: usize = 5;

impl Act for Shorter {
    const NAME: &'static str = "Shorter";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < ROWS - 0.3 { self.list(t) } else { self.diagram(t) }
    }
}

/// How many letters are written on the way from the text's own row to the next kept one.
fn steps(world: &World) -> usize {
    let text = &world.stage.text;
    (1..text.len()).find(|&k| text.is_kept(k)).expect("another kept row")
}

impl Shorter {
    fn list<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (r, nine) = (&s.plain, steps(&self.0));
        let at = |row: usize| r.row(row) + r.col / 2.0;
        // The entries as they lie in memory, their numbers included
        let (top, foot) = (r.lower_edge(1) - r.head - 48.0, r.floor + 6.0);
        let around = |row: usize, colour: &'a str, o: f32| {
            fframes::svgr!(<rect x={r.row(row) - 3.0} y={top + 32.0} width={r.col + 6.0} height={foot - top - 30.0} rx="7" fill="none"
                stroke={colour} stroke-width="6" opacity={o} />)
        };
        let above =
            |row: usize, words: &str, o: f32| fframes::svgr!(<g opacity={o}>{rich(at(row), top - 14.0, 38.0, Anchor::Middle, words)}</g>);
        let passed: Vec<Svgr<'a>> = (1..nine)
            .map(|k| {
                let o = 0.84 * ease(t, SKIP.0 + 0.1 * k as f32, SKIP.0 + 0.1 * k as f32 + 0.4);
                fframes::svgr!(<g opacity={o}>
                    <rect x={r.row(s.text.rows[k])} y={top} width={r.col} height={foot - top} fill={PAPER} />
                    <rect x={s.pose.at(k) - 4.0} y={s.pose.y - 30.0} width="8" height="60" fill={PAPER} />
                </g>)
            })
            .collect();
        let card = Entry { gold: ease(t, GOLDEN, GOLDEN + 0.4), ..Entry::centred(nine, 520.0) };
        let written = ease(t, NINE.0, NINE.1);
        let gold = ease(t, GOLDEN, GOLDEN + 0.4);
        let named = ease(t, NAMED, NAMED + 0.4);
        fframes::svgr!(<g>
            {self.1.still(2.35)}
            {s.text.tiles(s.pose, 0, nine, written)}
            {passed}
            {s.text.span(s.pose, 0, nine, ease(t, NEXT, NEXT + 0.7), 1.0)}
            {card.draw(ROW, s.text.rows[nine], &s.text.letters[..nine], [written, ease(t, NEXT + 0.4, NEXT + 0.8), written], 1.0)}
            {around(ROW, RED, ease(t, START, START + 0.3) * (1.0 - ease(t, SECOND, SECOND + 0.3)))}
            {around(ROW, RED, window(t, NAMED - 0.2, GOLDEN + 0.2, 0.3))}
            {around(LANDS, RED, ease(t, NEXT + 0.4, NEXT + 0.7) * (1.0 - ease(t, FIRST - 0.2, FIRST + 0.1)))}
            {around(LANDS, RED, window(t, SECOND, GOLDEN + 0.2, 0.3))}
            {around(ROW, GOLD, gold)}{around(LANDS, GOLD, gold)}
            <g opacity={gold}>
                {post(s.pose.at(0), s.pose.y - 38.0, s.pose.y + 38.0, 1.0)}{post(s.pose.at(nine), s.pose.y - 38.0, s.pose.y + 38.0, 1.0)}
            </g>
            {above(ROW, "start", window(t, START, FIRST, 0.3))}
            {above(ROW, "look up", window(t, FIRST, SKIP.0, 0.3))}
            {above(LANDS, "look up", window(t, SECOND, SKIP.0, 0.3))}
            {above(ROW, "[kept row]", named)}{above(LANDS, "[kept row]", named)}
        </g>)
    }

    /// Which rows can be passed over: those that a ribbon leads into.
    fn diagram<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (r, w) = (&s.plain, &s.weave);
        let at = |row: usize| r.row(row) + r.col / 2.0;
        let all = ease(t, RULE - 0.3, RULE + 0.4);
        // The ribbon into row 5, and the one that leaves it
        let into = w.strips.iter().find(|q| (q.0..q.0 + q.1).contains(&PASSED)).expect("a ribbon into row 5");
        let out = w.strips.iter().find(|q| (q.3..q.3 + q.1).contains(&PASSED)).expect("a ribbon from row 5");
        let light = |row: usize| {
            let own = if row == into.3 {
                window(t, COMES, TWO, 0.5)
            } else if row == out.3 {
                window(t, LEAVES.0, TWO, 0.5)
            } else if w.psi[row] == LANDS || w.psi[row] + 1 == LANDS {
                ease(t, PAIR, PAIR + 0.5)
            } else {
                0.0
            };
            lerp(lerp(0.16, 1.0, own), 1.0, all)
        };
        let gold = ease(t, SIX.0, SIX.1);
        let look = WeaveLook { light: &light, fuse: &|_| 1.0, gold, ..WeaveLook::LINES };
        let line = LineLook { gold, numbers: gold, ..LineLook::FULL };
        let both = window(t, ROWS - 0.3, TOPS, 0.3);
        let foot = |from: usize, wide: usize, words: &str, o: f32| fframes::svgr!(<g opacity={o}>{rich(r.row(from) + wide as f32 * r.col / 2.0, r.floor + 58.0, 40.0, Anchor::Middle, words)}</g>);
        // A row that stays: gold from its last letter to its first
        let column = |row: usize, up: f32| {
            let (y0, y1) = (r.lower_edge(1) - 6.0, r.upper_edge());
            let y = lerp(y0, y1, up);
            fframes::svgr!(<rect x={at(row) - 4.0} y={y} width="8" height={(y0 - y).max(0.5)} fill={GOLD} opacity={f32::from(up > 0.0)} />)
        };
        let stays = window(t, STAYS, RULE, 0.3);
        let rise = ease(t, SIX.0 - 0.5, SIX.1 - 0.5) * (1.0 - ease(t, SIX.1, SIX.1 + 0.6));
        let six: Vec<Svgr<'a>> = w.kept.iter().filter(|_| rise > 0.0).map(|&row| column(row, rise)).collect();
        let short = window(t, RULE + 0.2, SIX.1, 0.4);
        let here = ease(t, FROM_HERE, FROM_HERE + 0.4);
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.text.draw(s.pose, line)}
            {w.draw(r, look)}
            {s.weave.trail(r, 0.0, lerp(0.0, 1.98, ease(t, LEAVES.0, LEAVES.1)), window(t, LEAVES.0, TWO, 0.4))}
            {ring(r, Part::Row, LANDS, 1, INK, both)}{ring(r, Part::Row, PASSED, 1, INK, both)}
            {ring(r, Part::First, LANDS, 1, RED, window(t, TOPS, FIVE, 0.3))}{ring(r, Part::First, PASSED, 1, RED, window(t, TOPS, FIVE, 0.3))}
            {ring(r, Part::Last, PASSED, 1, RED, window(t, FIVE, THREE, 0.3))}
            {ring(r, Part::Last, into.0, into.1, RED, window(t, THREE, TWO, 0.3))}
            {foot(into.0, into.1, &format!("{} together", into.1), window(t, THREE, TWO, 0.3))}
            {ring(r, Part::Last, LANDS, 1, RED, window(t, TWO, PAIR, 0.3))}
            {ring(r, Part::Last, LANDS - 1, 2, RED, window(t, PAIR, RULE, 0.3))}
            {foot(LANDS - 1, 2, "only 2", window(t, PAIR, STAYS, 0.3))}
            <g opacity={stays}>{column(LANDS, ease(t, STAYS, STAYS + 0.7))}{ring(r, Part::Row, LANDS, 1, GOLD, 1.0)}{foot(LANDS, 1, "[kept row]", 1.0)}</g>
            {[(0, 1), (1, 2), (12, 2), (14, 1)].map(|(from, wide)| ring(r, Part::Last, from, wide, RED, short)).to_vec()}
            {six}
            <g opacity={here}>
                {rich(at(ROW), r.floor + 58.0, 40.0, Anchor::Start, "the count")}
                <path d={format!("M{:.1} {:.1}V{:.1}", at(ROW), r.floor + 12.0, r.floor + 26.0)} stroke={GOLD_INK} stroke-width="4" />
                {rich(at(ROW), r.above() - 34.0, 38.0, Anchor::Middle, "start")}
            </g>
        </g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// The two rows that are compared, as the narrator describes them.
    #[test]
    fn rows_two_and_five() {
        let m = Trace::load().mini;
        assert_eq!((m.first[LANDS], m.first[PASSED]), (b' ', b' '));
        assert_eq!((m.last[LANDS], m.last[PASSED]), (b',', b'a'));
        assert_eq!(m.walk[0], ROW);
        assert_eq!((m.walk[1], m.walk[9]), (PASSED, LANDS));
    }
}
