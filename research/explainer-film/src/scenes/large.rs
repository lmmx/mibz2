//! A block of a real file: its ribbons, the rows that are kept, and how many steps and hops that makes.

use super::work::{ALL, FEW, flecks, scatter};
use crate::kit::act::Act;
use crate::kit::bar::{Bar, Part};
use crate::kit::frame::{BLOCK, REAL, tag, thousands};
use crate::kit::look::{Anchor, GOLD, INK, PAPER, SLATE, rich};
use crate::kit::loom::Frame;
use crate::kit::rails::tile;
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, linear, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Large(pub Arc<World>);

const SECONDS: f32 = 24.0;

/// The block; its size; and the bar of all its rows, the kept ones in gold.
const COME: (f32, f32) = (0.0, 1.0);
const SIZE: f32 = 1.4;
const GOLDEN: (f32, f32) = (2.4, 3.6);
/// How long a run has to be: in the small text, and in a real file. Then what that means for the small text.
const SMALL: f32 = 5.0;
const LONG: f32 = 7.0;
const NONE: f32 = 9.0;
/// Tenths of the rows, and the tenth that is kept.
const TENTHS: f32 = 11.0;
const CLOSE: (f32, f32) = (12.2, 14.0);
/// The same two bars as steps and hops; the joins; and the widest of them.
const HOPS: f32 = 15.4;
const JOINS: f32 = 17.4;
const WIDEST: f32 = 19.4;

/// The bar for the joins, to the scale of the other two.
const MADE: Bar = Bar { x: 92.0, y: 445.0, width: 1736.0, height: 84.0 };

impl Act for Large {
    const NAME: &'static str = "Large";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let away = ease(t, SMALL - 0.5, SMALL);
        let told = ease(t, LONG, LONG + 0.4);
        let frame = Frame { x: ALL.x, width: ALL.width, top: 120.0, bottom: 540.0 };
        let grown = arrive(t, GOLDEN.0, GOLDEN.1);
        let key = window(t, GOLDEN.0 + 0.6, HOPS + 0.2, 0.4);
        let size = window(t, SIZE, HOPS + 0.2, 0.4);
        let rows = (away < 1.0).then(|| self.0.loom.strips(b, frame, 1.0));
        fframes::svgr!(<g>
            {tag(BLOCK, 1.0 - told)}{tag(REAL, told)}
            <g opacity={ease(t, COME.0, COME.1) * (1.0 - away)}>{rows}</g>
            {self.bars(t, grown)}
            <g opacity={size}>{rich(ALL.x, ALL.y + ALL.height + 52.0, 40.0, Anchor::Start, &format!("`{}` rows", thousands(b.n)))}</g>
            <g opacity={key}>
                <rect x="1254" y={ALL.y + ALL.height + 22.0} width="34" height="34" fill={GOLD} />
                {rich(1828.0, ALL.y + ALL.height + 52.0, 40.0, Anchor::End, "rows that keep their own entries")}
            </g>
            {self.needs(t)}{self.walk(t)}
        </g>)
    }
}

impl Large {
    /// All rows with the kept ones at their places; then these close up into a bar of their own.
    fn bars<'a>(&'a self, t: f32, grown: f32) -> Svgr<'a> {
        if grown <= 0.0 {
            return Svgr::empty();
        }
        let b = &self.0.trace.block;
        let share = b.open.m as f32 / b.n as f32;
        let flecks = flecks(b);
        let closing = |row: usize| {
            let start = CLOSE.0 + 0.6 * row as f32 / b.n as f32;
            ease(t, start, start + CLOSE.1 - CLOSE.0 - 0.6)
        };
        let few = if t >= CLOSE.1 {
            fframes::svgr!(<rect x={FEW.x} y={FEW.y} width={FEW.width * share} height={FEW.height} fill={GOLD} />)
        } else if t > CLOSE.0 {
            fframes::svgr!(<path d={scatter(b, &flecks, |f| closing(f.row))} fill={GOLD} />)
        } else {
            Svgr::empty()
        };
        let tenths = ease(t, TENTHS, TENTHS + 0.5);
        let marks: Vec<Svgr<'a>> = (1..10)
            .map(|i| fframes::svgr!(<rect x={ALL.x + ALL.width * i as f32 / 10.0 - 2.5} y={ALL.y - 14.0} width="5" height={ALL.height + 28.0} fill={PAPER} />))
            .collect();
        let bare = 1.0 - ease(t, HOPS, HOPS + 0.4);
        fframes::svgr!(<g>
            <g opacity={grown}>
                <rect x={ALL.x} y={ALL.y} width={ALL.width} height={ALL.height} fill={SLATE} />
                <path d={scatter(b, &flecks, |_| 0.0)} fill={GOLD} />
            </g>
            <g opacity={tenths}>{marks}</g>
            {few}
            <g opacity={ease(t, CLOSE.1 - 0.2, CLOSE.1 + 0.2) * bare}>
                {rich(FEW.x + FEW.width * share + 26.0, FEW.y + 57.0, 44.0, Anchor::Start, "one row in ten keeps its own entry")}
            </g>
            <g opacity={window(t, TENTHS + 0.2, HOPS + 0.2, 0.4)}>
                {rich(960.0, ALL.y + ALL.height + 122.0, 44.0, Anchor::Middle, "nine rows in ten belong to ribbons")}
            </g>
        </g>)
    }

    /// How many equal letters a ribbon takes, as tiles side by side.
    fn needs<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, SMALL, TENTHS - 0.1, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (mini, block) = (&self.0.trace.mini, &self.0.trace.block);
        let longest = mini.open.strips.iter().map(|s| s.width).max().expect("a run");
        let line = |y: f32, name: &str, count: usize, words: &str, from: f32| {
            let tiles: Vec<Svgr<'a>> = (0..count)
                .map(|i| {
                    let p = arrive(t, from + 0.3 + 0.05 * i as f32, from + 0.6 + 0.05 * i as f32);
                    fframes::svgr!(<g opacity={p}>{tile(520.0 + 50.0 * i as f32, y - 12.0, 46.0, 62.0, 38.0, b'n')}</g>)
                })
                .collect();
            fframes::svgr!(<g opacity={ease(t, from, from + 0.4)}>
                {rich(ALL.x, y, 44.0, Anchor::Start, name)}{tiles}
                {rich(520.0 + 50.0 * count as f32 + 6.0, y, 44.0, Anchor::Start, words)}
            </g>)
        };
        let few = mini.open.limit + 1;
        let gone = 1.0 - 0.6 * ease(t, NONE, NONE + 0.4);
        fframes::svgr!(<g opacity={shown}>
            {rich(ALL.x, 150.0, 44.0, Anchor::Start, "A ribbon takes")}
            <g opacity={gone}>{line(260.0, "in our small text", few, &format!("`{few}` or more"), SMALL)}</g>
            {line(390.0, "in a real file", block.open.limit + 1, &format!("`{}` or more", block.open.limit + 1), LONG)}
            <g opacity={ease(t, NONE, NONE + 0.4)}>
                {rich(ALL.x, 520.0, 44.0, Anchor::Start, &format!("The longest run in our small text is `{longest}`, so it would have none."))}
            </g>
        </g>)
    }

    /// Steps and hops, and the joins that come first.
    fn walk<'a>(&'a self, t: f32) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let shown = ease(t, HOPS, HOPS + 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let edge = |rows: usize| ALL.x + ALL.width * rows as f32 / b.n as f32;
        let joins = arrive(t, JOINS, JOINS + 0.5);
        let made = Bar { width: edge(b.open.steps) - ALL.x, ..MADE };
        let named = |x: f32, y: f32, words: &str| rich(x + 26.0, y + 57.0, 44.0, Anchor::Start, words);
        let widest = format!("the widest one passes over `{}` rows at once", thousands(b.open.removed_max));
        fframes::svgr!(<g opacity={shown}>
            {rich(ALL.x, FEW.y - 26.0, 44.0, Anchor::Start, "the shorter walk")}
            {named(edge(b.open.m), FEW.y, &format!("`{}` hops", thousands(b.open.hops)))}
            {rich(ALL.x, ALL.y - 30.0, 44.0, Anchor::Start, "the ordinary walk")}
            {rich(ALL.x, ALL.y + ALL.height + 52.0, 44.0, Anchor::Start, &format!("`{}` steps", thousands(b.n)))}
            <g opacity={joins}>
                {rich(ALL.x, MADE.y - 26.0, 44.0, Anchor::Start, "preparation")}
                {made.draw(&[Part { share: 1.0, fill: INK }], 1.0)}
                {named(edge(b.open.steps), MADE.y, &format!("`{}` joins", thousands(b.open.steps)))}
            </g>
            <g opacity={linear(t, WIDEST, WIDEST + 0.4)}>{rich(430.0, MADE.y + 57.0, 44.0, Anchor::Start, &widest)}</g>
        </g>)
    }
}
