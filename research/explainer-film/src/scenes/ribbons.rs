//! Equal neighbours move by one shift, and long runs hold most of the rows.

use crate::kit::act::Act;
use crate::kit::bar::{Bar, Part};
use crate::kit::caption::Cue;
use crate::kit::frame::{MINIATURE, REAL, heading, tag, thousands};
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, GOLD, INK, PAPER, RED, SLATE, rich};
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

const SECONDS: f32 = 25.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.9,
        text: "Six equal letters, side by side, land side by side.",
        say: "Six n's start side by side. Keeping their order, they land side by side.",
    },
    Cue {
        from: 5.2,
        to: 8.4,
        text: "One shift moves them all.",
        say: "One shift moves all six rows: one ribbon, not six lines.",
    },
    Cue {
        from: 8.8,
        to: 13.0,
        text: "Long runs become ribbons. Short runs are [kept].",
        say: "Every long run is such a ribbon. The rows of short runs are kept as they are.",
    },
    Cue {
        from: 14.2,
        to: 19.7,
        text: "In a real block, 6.7% of the runs hold 90% of the rows.",
        say: "In a real block, seven runs in a hundred are long, and hold ninety per cent of the rows.",
    },
    Cue {
        from: 20.6,
        to: 24.8,
        text: "Can whole ribbons be joined, without walking the rows?",
        say: "Can we work out where whole ribbons lead, without walking a single row?",
    },
];

/// The rows that begin with `n`, and those that end in it.
const FROM: std::ops::Range<usize> = 27..33;
const TO: std::ops::Range<usize> = 15..21;

/// When the picture pulls back to the real block, and when it returns.
const OUT: (f32, f32) = (13.3, 14.7);
const BACK: (f32, f32) = (19.8, 21.2);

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
        let (close, seen) = (1.0 - linear(away, 0.0, 0.25), 1.0 - linear(away, 0.4, 0.8));
        // Only the six lines of n, until all long runs close up
        let alone = ease(t, 0.3, 1.1) * (1.0 - ease(t, 8.7, 9.6));
        let light = |row: usize| if FROM.contains(&row) { 1.0 } else { lerp(1.0, 0.13, alone) };
        let order = |row: usize| s.weave.strips.iter().position(|q| (q.3..q.3 + q.1).contains(&row)).unwrap_or(0) as f32;
        let fuse = |row: usize| {
            if FROM.contains(&row) { ease(t, 3.5, 4.9) } else { ease(t, 9.0 + 0.16 * order(row), 10.1 + 0.16 * order(row)) }
        };
        let gold = ease(t, 10.6, 11.8);
        let look = WeaveLook { light: &light, fuse: &fuse, gold, ..WeaveLook::LINES };
        let text = s.text.draw(s.pose, LineLook { gold, numbers: gold, ..LineLook::FULL });
        let look = WeaveLook { numbers: close, ..look };
        fframes::svgr!(<g>
            <g opacity={close}>{tag(MINIATURE, ease(t, 8.8, 9.6))}{text}</g>
            <g opacity={seen}>{s.weave.draw(rails, look)}</g>
            {self.shift(t)}
        </g>)
    }

    /// The two places outlined, and the one distance between them.
    fn shift<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, 0.9, 8.7, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let r = &self.0.stage.plain;
        let (from, to, width) = (r.row(FROM.start), r.row(TO.start), 6.0 * r.col);
        let above = (r.top - r.head / 2.0 - 7.0, r.head + 14.0);
        let below = (r.lower_edge(1) - 6.0, r.tile + 12.0);
        let seen = ease(t, 1.7, 2.7);
        // The same six columns, slid along the lower rail
        let slide = ease(t, 5.5, 7.1);
        let ghost = window(t, 5.1, 8.7, 0.35);
        let x = lerp(from, to, slide);
        let line = stroke(|s| curve((from + width / 2.0, r.upper_edge()), (to + width / 2.0, r.lower_edge(1)), s), 0.0, seen, 40);
        let (y, tail, tip) = (r.floor + 36.0, from + width / 2.0, x + width / 2.0);
        let arrow = format!("M{tail:.1} {y}H{tip:.1}M{:.1} {:.1}L{tip:.1} {y}L{:.1} {:.1}", tip + 14.0, y - 9.0, tip + 14.0, y + 9.0);
        let (label, middle) = (ease(t, 6.9, 7.4), (from + to + width) / 2.0);
        fframes::svgr!(<g opacity={shown}>
            <rect x={from - 3.0} y={above.0} width={width + 6.0} height={above.1} rx="7" fill="none" stroke={RED} stroke-width="5" />
            {(seen > 0.01).then(|| fframes::svgr!(<path d={line} fill="none" stroke={RED} stroke-width="3" stroke-dasharray="3 10" opacity={1.0 - ease(t, 3.3, 3.9)} />))}
            <rect x={to - 3.0} y={below.0} width={width + 6.0} height={below.1} rx="7" fill="none" stroke={RED} stroke-width="5" opacity={ease(t, 2.5, 3.0)} />
            <g opacity={ghost}>
                <rect x={x - 3.0} y={below.0} width={width + 6.0} height={below.1} rx="7" fill="none" stroke={INK} stroke-width="3"
                    stroke-dasharray="9 7" opacity={1.0 - ease(t, 7.0, 7.3)} />
                <path d={arrow} fill="none" stroke={INK} stroke-width="3.5" opacity={linear(slide, 0.05, 0.2)} />
                <g opacity={label}>
                    <rect x={middle - 162.0} y={y - 20.0} width="324" height="40" fill={PAPER} />
                    {rich(middle, y + 11.0, 36.0, Anchor::Middle, "12 places to the left")}
                </g>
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
        let grown = (arrive(t, a, a + 0.9), arrive(t, a + 1.5, a + 2.6));
        let parts = |share: f32| [Part { share, fill: SLATE }, Part { share: 1.0 - share, fill: GOLD }];
        fframes::svgr!(<g>
            <g opacity={linear(away, 0.3, 0.75)} transform={format!("translate(92 0) scale({sx:.4} 1) translate(-92 0)")}>
                {self.0.loom.strips(b, frame, 1.0)}
            </g>
            <g opacity={shown}>
                {tag(REAL, 1.0)}
                {rich(388.0, 147.0, 36.0, Anchor::End, &format!("`{}` runs", thousands(b.runs.all)))}
                {runs.draw(&parts(long), grown.0)}
                {rich(runs.x + 1416.0 * long + 16.0, 147.0, 36.0, Anchor::Start, &format!("{:.1}% long", long * 100.0))}
                <g opacity={ease(t, a + 1.4, a + 1.8)}>
                    {rich(388.0, 241.0, 36.0, Anchor::End, &format!("`{}` rows", thousands(b.n)))}
                    {rows.draw(&parts(held), grown.1)}
                    <g opacity={ease(t, a + 2.4, a + 2.8)}>{rows_label(rows, held)}</g>
                </g>
            </g>
        </g>)
    }
}

fn rows_label<'a>(bar: Bar, held: f32) -> Svgr<'a> {
    let words = format!("{:.0}% of the rows are in long runs", held * 100.0);
    fframes::svgr!(<g>
        <text x={bar.x + bar.width * held / 2.0} y={bar.y + 34.0} font-family={crate::kit::look::SERIF} font-size="36" font-weight="600"
            fill="#FFFFFF" text-anchor="middle">{words}</text>
    </g>)
}
