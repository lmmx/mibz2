//! What the shorter walk was worth when it was new: the release that brought it, against the one before.

use crate::kit::act::Act;
use crate::kit::frame::{source, tag};
use crate::kit::look::{Anchor, INK, INK2, SLATE, mono, rich};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Gain(pub Arc<World>);

const FLOOR: f32 = 730.0;
/// Pixels for each percent.
const HIGH: f32 = 38.0;

impl Act for Gain {
    const NAME: &'static str = "Gain";

    fn seconds(&self) -> f32 {
        6.0
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let f = &self.0.trace.bench.first;
        let bare = |v: &str| v.trim_start_matches('v').to_owned();
        let (x0, step) = (440.0, 320.0);
        let bars: Vec<Svgr<'a>> = f
            .threads
            .iter()
            .zip(&f.ratio)
            .enumerate()
            .map(|(i, (threads, ratio))| {
                let x = x0 + step * i as f32;
                let gain = 100.0 * (ratio - 1.0);
                let grown = arrive(t, 0.5 + 0.18 * i as f32, 1.1 + 0.18 * i as f32);
                let high = gain * HIGH * grown;
                fframes::svgr!(<g>
                    <rect x={x - 70.0} y={FLOOR - high} width="140" height={high.max(0.5)} fill={SLATE} />
                    <g opacity={ease(grown, 0.7, 1.0)}>{mono(x, FLOOR - high - 20.0, 44.0, true, INK, Anchor::Middle, format!("{gain:.0}%"))}</g>
                    {mono(x, FLOOR + 52.0, 40.0, true, INK, Anchor::Middle, threads.to_string())}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>
            {tag("The whole Wikidata file", 1.0)}
            {rich(92.0, 180.0, 48.0, Anchor::Start, "how much faster mibz2 became with the shorter walk")}
            {bars}
            <rect x="92" y={FLOOR} width="1736" height="3" fill={INK2} />
            {rich(92.0, FLOOR + 52.0, 40.0, Anchor::Start, "threads")}
            {source(&format!("mibz2 {} against {}, i9-10900K. Whole decode, ten paired rounds", bare(&f.version), bare(&f.before)), 1.0)}
        </g>)
    }
}
