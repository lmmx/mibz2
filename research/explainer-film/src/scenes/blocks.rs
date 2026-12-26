//! A large file is cut into blocks. Our text is one small block of its own.

use crate::kit::act::Act;
use crate::kit::look::{Anchor, INK, SLATE, rich};
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Blocks(pub Arc<World>);

/// The cuts; every piece shrinks, for itself; the pieces go, and the text comes.
const CUT: (f32, f32) = (1.0, 2.4);
const PACK: (f32, f32) = (3.0, 4.8);
const GONE: (f32, f32) = (5.6, 6.2);
const TEXT: (f32, f32) = (6.0, 6.8);
const PIECES: usize = 9;

impl Act for Blocks {
    const NAME: &'static str = "Blocks";

    fn seconds(&self) -> f32 {
        9.0
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let wide = 1736.0 / PIECES as f32;
        let there = 1.0 - ease(t, GONE.0, GONE.1);
        let part = ease(t, CUT.0, CUT.1);
        let each: Vec<Svgr<'a>> = (0..PIECES)
            .map(|k| {
                let small = ease(t, PACK.0 + 0.08 * k as f32, PACK.1 - 0.7 + 0.08 * k as f32);
                let (w, x) = (wide - 26.0 * part, 92.0 + k as f32 * wide + 13.0 * part);
                let h = lerp(220.0, 70.0, small);
                fframes::svgr!(<g>
                    <rect x={x} y={620.0 - h} width={w + 1.0 - part} height={h} rx={6.0 * part} fill={SLATE} />
                    <g opacity={part}>{rich(x + w / 2.0, 676.0, 36.0, Anchor::Middle, "block")}</g>
                </g>)
            })
            .collect();
        let text = ease(t, TEXT.0, TEXT.1);
        let s = &self.0.stage;
        let (a, b) = (s.whole.top().at(0), s.whole.top().at(s.whole.letters.len()));
        let y = s.whole.top().y + 62.0;
        let label = text * (1.0 - ease(t, 8.3, 8.8));
        fframes::svgr!(<g>
            <g opacity={there}>{rich(92.0, 360.0, 44.0, Anchor::Start, "a large file")}{each}</g>
            <g opacity={text}>{s.typed()}</g>
            <g opacity={label}>
                <path d={format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 12.0, y - 12.0)} fill="none" stroke={INK} stroke-width="3" />
                {rich((a + b) / 2.0, y + 54.0, 44.0, Anchor::Middle, "our text: one small block")}
            </g>
        </g>)
    }
}
