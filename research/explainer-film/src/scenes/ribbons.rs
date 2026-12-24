//! Equal neighbours move by one shift, and long runs hold most of the rows.

use crate::kit::act::Act;
use crate::kit::bar::{Bar, Part};
use crate::kit::caption::Cue;
use crate::kit::frame::{REAL, heading, tag, tag_told, thousands};
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, CELL, GOLD, INK, RED, SLATE, hue, letter, rich};
use crate::kit::loom::Frame;
use crate::kit::rails::Rails;
use crate::kit::ribbon::{curve, stroke};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Ribbons(pub Arc<World>);

const SECONDS: f32 = 26.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.9,
        text: "Six equal letters, side by side, land side by side.",
        say: "Six n's start side by side. Keeping their order, they land side by side.",
    },
    Cue {
        from: 5.1,
        to: 9.4,
        text: "One shift moves them all: 12 places to the left.",
        say: "One shift moves all six rows: one ribbon, not six lines.",
    },
    Cue {
        from: 9.7,
        to: 14.1,
        text: "Long runs become ribbons. Rows of short runs are [kept].",
        say: "Every long run is such a ribbon. The rows of short runs are kept, and so is the text's own row.",
    },
    Cue {
        from: 15.2,
        to: 20.7,
        text: "In a real block, 6.7% of the runs hold 90% of the rows.",
        say: "In a real block, seven runs in a hundred are long, and hold ninety per cent of the rows.",
    },
    Cue {
        from: 21.6,
        to: 25.8,
        text: "Can whole ribbons be joined, without walking the rows?",
        say: "Can we work out where whole ribbons lead, without walking a single row?",
    },
];

/// The rows that begin with `n`, and those that end in it.
const FROM: std::ops::Range<usize> = 27..33;
const TO: std::ops::Range<usize> = 15..21;

/// The six letters go straight down from the upper rail, and are shifted along the lower one.
const DROP: (f32, f32) = (5.3, 6.1);
const SLIDE: (f32, f32) = (6.4, 7.9);
/// The other long runs close up. The short ones are outlined where their letters are; each of their
/// rows goes straight up from there, and is kept.
const CLOSE: f32 = 9.7;
const SHORT: (f32, f32) = (11.2, 12.7);
const RISE: (f32, f32) = (11.8, 12.6);
/// When the picture pulls back to the real block, and when it returns.
const OUT: (f32, f32) = (14.2, 15.6);
const BACK: (f32, f32) = (20.8, 22.2);

impl Act for Ribbons {
    const NAME: &'static str = "Ribbons";
    const CHAPTER: Option<&'static str> = Some("Rows that travel together");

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
        fframes::svgr!(<g>{heading(t, "Rows that travel together")}{near}{far}</g>)
    }
}

impl Ribbons {
    fn miniature<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        // Seen from further away the same columns are narrower; the text stays behind
        let rails = &Rails { col: s.plain.col * 0.02_f32.powf(away), ..s.plain };
        // Its numbers are gone before they would touch, and all of it before the other block comes
        let (close, seen) = (1.0 - linear(away, 0.0, 0.14), 1.0 - linear(away, 0.15, 0.45));
        // Only the six lines of n, until all long runs close up
        let alone = ease(t, 0.3, 1.1) * (1.0 - ease(t, CLOSE - 0.3, CLOSE + 0.6));
        let light = |row: usize| if FROM.contains(&row) { 1.0 } else { lerp(1.0, 0.13, alone) };
        let order = |row: usize| s.weave.strips.iter().position(|q| (q.3..q.3 + q.1).contains(&row)).unwrap_or(0) as f32;
        let fuse = |row: usize| {
            let start = CLOSE + 0.12 * order(row);
            if FROM.contains(&row) { ease(t, 3.5, 4.9) } else { ease(t, start, start + 1.1) }
        };
        let gold = ease(t, RISE.1 - 0.3, RISE.1 + 0.5);
        let look = WeaveLook { light: &light, fuse: &fuse, gold, ..WeaveLook::LINES };
        let text = s.text.draw(s.pose, LineLook { gold, numbers: gold, ..LineLook::FULL });
        let look = WeaveLook { numbers: close, ..look };
        fframes::svgr!(<g>
            {tag_told(ease(t, CLOSE, CLOSE + 0.7), 1.0 - linear(away, 0.0, 0.3))}
            <g opacity={close}>{text}</g>
            <g opacity={seen}>{s.weave.draw(rails, look)}</g>
            {self.shift(t)}{self.short(t)}
        </g>)
    }

    /// The short runs, outlined among the last letters. A row is one column: each goes straight up from
    /// its last letter to its first, and to its number.
    fn short<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, SHORT.0, SHORT.1 + 0.4, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (r, w) = (&self.0.stage.plain, &self.0.stage.weave);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for row in (0..w.n).filter(|&row| w.is_kept(row)) {
            match runs.last_mut() {
                Some((from, wide)) if *from + *wide == row && w.last[row] == w.last[*from] => *wide += 1,
                _ => runs.push((row, 1)),
            }
        }
        let rings: Vec<Svgr<'a>> = runs
            .iter()
            .map(|&(from, wide)| {
                let (x, wide) = (r.row(from) - 2.0, wide as f32 * r.col + 4.0);
                fframes::svgr!(<rect x={x} y={r.lower_edge(1) - 6.0} width={wide} height={r.tile + 12.0} rx="7" fill="none"
                    stroke={RED} stroke-width="4.5" />)
            })
            .collect();
        let up = ease(t, RISE.0, RISE.1);
        let (foot, top) = (r.lower_edge(1) - 6.0, r.upper_edge());
        let columns: Vec<Svgr<'a>> = (0..w.n)
            .filter(|&row| up > 0.0 && w.is_kept(row))
            .map(|row| {
                let (x, y) = (r.row(row) + r.col / 2.0, lerp(foot, top, up));
                fframes::svgr!(<rect x={x - 3.5} y={y} width="7" height={(foot - y).max(0.5)} fill={GOLD} />)
            })
            .collect();
        fframes::svgr!(<g opacity={shown}>{columns}{rings}</g>)
    }

    /// The two places outlined, and the one distance between them.
    fn shift<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, 0.9, CLOSE - 0.1, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let r = &self.0.stage.plain;
        let (from, to, width) = (r.row(FROM.start), r.row(TO.start), 6.0 * r.col);
        let above = (r.top - r.head / 2.0 - 7.0, r.head + 14.0);
        let below = (r.lower_edge(1) - 6.0, r.tile + 12.0);
        let seen = ease(t, 1.7, 2.7);
        // The six letters: straight down to the lower rail, and then along it
        let (drop, slide) = (ease(t, DROP.0, DROP.1), ease(t, SLIDE.0, SLIDE.1));
        let ghost = window(t, DROP.0 - 0.2, CLOSE - 0.1, 0.3);
        let x = lerp(from, to, slide);
        let middle = lerp(r.top, r.floor - r.tile / 2.0, drop);
        let (wide, high) = (r.tile_w(), lerp(r.head, r.tile - 2.0, drop));
        let six: Vec<Svgr<'a>> = FROM
            .map(|row| {
                let (b, at) = (self.0.stage.weave.first[row], x + (row - FROM.start) as f32 * r.col + r.col / 2.0);
                fframes::svgr!(<g>
                    <rect x={at - wide / 2.0} y={middle - high / 2.0} width={wide} height={high} fill={CELL} />
                    {letter(at, middle, r.letter(), hue(b), b)}
                </g>)
            })
            .collect();
        let moved = 1.0 - ease(t, SLIDE.1 - 0.1, SLIDE.1 + 0.2);
        let line = stroke(|s| curve((from + width / 2.0, r.upper_edge()), (to + width / 2.0, r.lower_edge(1)), s), 0.0, seen, &[]);
        let (y, tail, tip) = (r.floor + 36.0, from + width / 2.0, x + width / 2.0);
        let arrow = format!("M{tail:.1} {y}H{tip:.1}M{:.1} {:.1}L{tip:.1} {y}L{:.1} {:.1}", tip + 14.0, y - 9.0, tip + 14.0, y + 9.0);
        fframes::svgr!(<g opacity={shown}>
            <rect x={from - 3.0} y={above.0} width={width + 6.0} height={above.1} rx="7" fill="none" stroke={RED} stroke-width="5" />
            {(seen > 0.01).then(|| fframes::svgr!(<path d={line} fill="none" stroke={RED} stroke-width="3" stroke-dasharray="3 10" opacity={1.0 - ease(t, 3.3, 3.9)} />))}
            <rect x={to - 3.0} y={below.0} width={width + 6.0} height={below.1} rx="7" fill="none" stroke={RED} stroke-width="5" opacity={ease(t, 2.5, 3.0)} />
            <g opacity={ghost}>
                <g opacity={moved}>{six}
                    <rect x={x - 3.0} y={middle - high / 2.0 - 7.0} width={width + 6.0} height={high + 14.0} rx="7" fill="none"
                        stroke={INK} stroke-width="3" stroke-dasharray="9 7" />
                </g>
                <path d={arrow} fill="none" stroke={INK} stroke-width="3.5" opacity={linear(slide, 0.05, 0.2)} />
            </g>
        </g>)
    }

    fn real<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let frame = Frame { x: 92.0, width: 1736.0, top: 330.0, bottom: 852.0 };
        let sx = 40.0_f32.powf(1.0 - away);
        let runs = Bar { x: 412.0, y: 112.0, width: 1416.0, height: 44.0 };
        let rows = Bar { y: 206.0, ..runs };
        let long = b.runs.thick as f32 / b.runs.all as f32;
        let held = b.runs.thick_rows as f32 / b.n as f32;
        let (a, z) = (OUT.1 - 0.2, BACK.0 + 0.3);
        let shown = window(t, a, z, 0.4);
        let inside = |x: f32, y: f32, words: &str| rich(x, y + 30.0, 36.0, Anchor::Middle, words);
        let grown = (arrive(t, a, a + 0.9), arrive(t, a + 1.5, a + 2.6));
        let parts = |share: f32| [Part { share, fill: SLATE }, Part { share: 1.0 - share, fill: GOLD }];
        fframes::svgr!(<g>
            <g opacity={linear(away, 0.45, 0.85)} transform={format!("translate(92 0) scale({sx:.4} 1) translate(-92 0)")}>
                {self.0.loom.strips(b, frame, 1.0)}
            </g>
            {tag(REAL, linear(away, 0.3, 0.6))}
            <g opacity={shown}>
                {rich(388.0, 147.0, 36.0, Anchor::End, &format!("`{}` runs", thousands(b.runs.all)))}
                {runs.draw(&parts(long), grown.0)}
                {rich(runs.x, runs.y - 13.0, 36.0, Anchor::Start, &format!("{:.1}% are long", long * 100.0))}
                <g opacity={ease(t, a + 0.7, a + 1.1)}>{inside(runs.x + runs.width * (1.0 + long) / 2.0, runs.y, "short")}</g>
                <g opacity={ease(t, a + 1.4, a + 1.8)}>
                    {rich(388.0, 241.0, 36.0, Anchor::End, &format!("`{}` rows", thousands(b.n)))}
                    {rows.draw(&parts(held), grown.1)}
                    <g opacity={ease(t, a + 2.4, a + 2.8)}>
                        {rows_label(rows, held)}{inside(rows.x + rows.width * (1.0 + held) / 2.0, rows.y, "kept")}
                    </g>
                </g>
            </g>
        </g>)
    }
}

fn rows_label<'a>(bar: Bar, held: f32) -> Svgr<'a> {
    let words = format!("{:.0}% are in long runs", held * 100.0);
    fframes::svgr!(<g>
        <text x={bar.x + bar.width * held / 2.0} y={bar.y + 30.0} font-family={crate::kit::look::SERIF} font-size="36" font-weight="600"
            fill="#FFFFFF" text-anchor="middle">{words}</text>
    </g>)
}
