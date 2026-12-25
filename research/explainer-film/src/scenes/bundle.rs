//! Six lines that run side by side become one ribbon, then all runs of three or more, and six lines are left.

use crate::kit::act::Act;
use crate::kit::frame::{MINIATURE, SMALL, tag};
use crate::kit::look::{Anchor, INK, RED, hue, mono, rich};
use crate::kit::rails::Rails;
use crate::kit::ribbon::{curve, stroke};
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Bundle(pub Arc<World>);

const SECONDS: f32 = 16.0;

/// The rows that begin with `n`, and those that end in it.
const FROM: std::ops::Range<usize> = 27..33;
const TO: std::ops::Range<usize> = 15..21;

/// The last column is outlined, and then the six letters in it.
const COLUMN: (f32, f32) = (0.3, 2.6);
const SIX: f32 = 3.0;
/// One line is followed up, then the other five; the letters above are outlined, and counted.
const ONE: (f32, f32) = (4.0, 5.2);
const FIVE: (f32, f32) = (5.2, 6.0);
const ORDER: f32 = 6.2;
const FUSE: (f32, f32) = (7.2, 8.6);
/// The other runs close up, after the letters `a` have.
const CLOSE: f32 = 10.4;
/// The lines that are left, and the rows they lead to.
const LEFT: f32 = 12.8;
const ROWS: f32 = 14.2;

/// An outline around `wide` rows from `from`: the whole columns, their first letters, or their last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Row,
    First,
    Last,
}

pub fn ring<'a>(r: &Rails, part: Part, from: usize, wide: usize, colour: &'a str, opacity: f32) -> Svgr<'a> {
    let (top, foot) = (r.top - r.head / 2.0 - 6.0, r.floor + 7.0);
    let (y, end) = match part {
        Part::Row => (top, foot),
        Part::First => (top, r.upper_edge() + 6.0),
        Part::Last => (r.lower_edge(1) - 6.0, foot),
    };
    fframes::svgr!(<rect x={r.row(from) - 2.0} y={y} width={wide as f32 * r.col + 4.0} height={end - y} rx="7" fill="none"
        stroke={colour} stroke-width="5" opacity={opacity} />)
}

impl Act for Bundle {
    const NAME: &'static str = "Bundle";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (r, w) = (&s.plain, &s.weave);
        // Only the six lines of n, until all long runs close up
        let alone = ease(t, SIX, SIX + 0.7) * (1.0 - ease(t, CLOSE - 0.4, CLOSE + 0.4));
        let rest = 0.75 * ease(t, LEFT, LEFT + 0.6);
        let kept = |row: usize| w.is_kept(w.psi[row]);
        let light = |row: usize| if FROM.contains(&row) || kept(row) { 1.0 } else { 1.0 - rest };
        let light = |row: usize| light(row) * if FROM.contains(&row) { 1.0 - rest } else { lerp(1.0, 0.13, alone) };
        let order = |row: usize| w.strips.iter().position(|q| (q.3..q.3 + q.1).contains(&row)).unwrap_or(0) as f32;
        let fuse = |row: usize| {
            let start = CLOSE + 0.15 * order(row);
            if FROM.contains(&row) {
                ease(t, FUSE.0, FUSE.1)
            } else if w.first[row] == b'a' && t > FUSE.1 + 0.5 {
                1.0
            } else {
                ease(t, start, start + 0.9)
            }
        };
        let told = ease(t, CLOSE, CLOSE + 0.6);
        fframes::svgr!(<g>
            {tag(SMALL, 1.0 - told)}{tag(MINIATURE, told)}
            {s.line_plain()}
            {w.draw(r, WeaveLook { light: &light, fuse: &fuse, ..WeaveLook::LINES })}
            {ring(r, Part::Last, 0, w.n, RED, window(t, COLUMN.0, COLUMN.1, 0.4))}
            <g opacity={window(t, COLUMN.0 + 0.6, COLUMN.1, 0.4)}>{rich(960.0, r.floor + 58.0, 40.0, Anchor::Middle, "the last column")}</g>
            {self.six(t)}{self.left(t)}
        </g>)
    }
}

impl Bundle {
    /// The six letters below and above, and their lines followed from one to the other.
    fn six<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (r, w) = (&self.0.stage.plain, &self.0.stage.weave);
        let shown = window(t, SIX, CLOSE - 0.3, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let gone = 1.0 - ease(t, FUSE.0, FUSE.0 + 0.6);
        let lines: Vec<Svgr<'a>> = FROM
            .map(|row| {
                let (a, b) = w.ends(r, row, 0.0);
                let p = if row == FROM.start { linear(t, ONE.0, ONE.1) } else { linear(t, FIVE.0, FIVE.1) };
                // From the lower end up
                let d = stroke(|q| curve(a, b, 1.0 - q), 0.0, p.max(0.001), &[]);
                fframes::svgr!(<path d={d} fill="none" stroke={INK} stroke-width="4.5" opacity={if p > 0.0 { gone } else { 0.0 }} />)
            })
            .collect();
        let counted: Vec<Svgr<'a>> = (0..FROM.len())
            .map(|i| {
                let o = window(t, ORDER + 0.12 * i as f32, FUSE.0 + 0.4, 0.3);
                let at = |row: usize| r.row(row) + r.col / 2.0;
                let number = |x: f32, y: f32| mono(x, y, 34.0, true, INK, Anchor::Middle, (i + 1).to_string());
                fframes::svgr!(<g opacity={o}>{number(at(FROM.start + i), r.above() - 40.0)}{number(at(TO.start + i), r.floor + 50.0)}</g>)
            })
            .collect();
        fframes::svgr!(<g opacity={shown}>
            {lines}{counted}
            {ring(r, Part::Last, TO.start, TO.len(), RED, 1.0)}
            {ring(r, Part::First, FROM.start, FROM.len(), RED, ease(t, FIVE.1, FIVE.1 + 0.3))}
        </g>)
    }

    /// The six lines that found no company, heavier; and the rows they lead to.
    fn left<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (r, w) = (&self.0.stage.plain, &self.0.stage.weave);
        let shown = ease(t, LEFT, LEFT + 0.6);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let lines: Vec<Svgr<'a>> = (0..w.n)
            .filter(|&row| w.is_kept(w.psi[row]))
            .map(|row| {
                let (a, b) = w.ends(r, row, 0.0);
                fframes::svgr!(<path d={stroke(|q| curve(a, b, q), 0.0, 1.0, &[])} fill="none" stroke={hue(w.first[row])} stroke-width="7" />)
            })
            .collect();
        let rows = ease(t, ROWS, ROWS + 0.5);
        fframes::svgr!(<g opacity={shown}>
            {lines}
            {ring(r, Part::Row, 0, 3, RED, rows)}{ring(r, Part::Row, 12, 3, RED, rows)}
        </g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    #[test]
    fn the_rows_that_are_outlined_are_the_kept_ones() {
        assert_eq!(World::new(Trace::load()).stage.weave.kept, [0, 1, 2, 12, 13, 14]);
    }
}
