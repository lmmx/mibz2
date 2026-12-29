//! Not every letter moves as one: the twelve `a`s stand together above and in three groups below.

use crate::kit::act::Act;
use crate::kit::frame::{SMALL, tag};
use crate::kit::look::{Anchor, INK, RED, rich};
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Groups(pub Arc<World>);

const SECONDS: f32 = 9.0;
const TOGETHER: f32 = 1.2;
/// The three groups are found one after another, and then their lines close up.
const FOUND: f32 = 3.2;
const EACH: f32 = 0.7;
const FUSE: f32 = 6.2;

impl Act for Groups {
    const NAME: &'static str = "Groups";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (r, w) = (&s.plain, &s.weave);
        let mut strips: Vec<_> = w.strips.iter().filter(|q| q.2 == b'a').collect();
        strips.sort_by_key(|q| q.0);
        let (from, wide) = (strips.iter().map(|q| q.3).min().expect("a run"), strips.iter().map(|q| q.1).sum::<usize>());
        let alone = ease(t, 0.2, 0.9);
        let light = |row: usize| if (from..from + wide).contains(&row) { 1.0 } else { lerp(1.0, 0.13, alone) };
        let fuse = |row: usize| {
            let k = strips.iter().position(|q| (q.3..q.3 + q.1).contains(&row));
            k.map_or(0.0, |k| ease(t, FUSE + 0.4 * k as f32, FUSE + 1.4 + 0.4 * k as f32))
        };
        let frame = |x: f32, y: f32, w: f32, h: f32, o: f32| {
            fframes::svgr!(<rect x={x - 3.0} y={y - 6.0} width={w + 6.0} height={h + 12.0} rx="7" fill="none" stroke={RED}
                stroke-width="5" opacity={o} />)
        };
        let below: Vec<Svgr<'a>> = strips
            .iter()
            .enumerate()
            .map(|(k, q)| {
                let (x, width) = (r.row(q.0), q.1 as f32 * r.col);
                let shown = ease(t, FOUND + EACH * k as f32, FOUND + EACH * k as f32 + 0.35);
                fframes::svgr!(<g opacity={shown}>
                    {frame(x, r.lower_edge(1), width, r.tile, 1.0)}
                    {rich(x + width / 2.0, r.floor + 52.0, 40.0, Anchor::Middle, &format!("`{}`", q.1))}
                </g>)
            })
            .collect();
        let above = ease(t, TOGETHER, TOGETHER + 0.4);
        let (x, width) = (r.row(from), wide as f32 * r.col);
        fframes::svgr!(<g>
            {tag(SMALL, 1.0)}
            {s.line_plain()}
            {w.draw(r, WeaveLook { light: &light, fuse: &fuse, ..WeaveLook::LINES })}
            {frame(x, r.top - r.head / 2.0, width, r.head, above)}
            <g opacity={window(t, TOGETHER, SECONDS + 1.0, 0.4)}>
                <rect x={x + width / 2.0 - 90.0} y={r.above() - 82.0} width="180" height="46" rx="6" fill={crate::kit::look::PAPER} />
                {rich(x + width / 2.0, r.above() - 46.0, 40.0, Anchor::Middle, &format!("`{wide}` together"))}
                <path d={format!("M{:.1} {:.1}V{:.1}", x + width / 2.0, r.above() - 38.0, r.above() - 26.0)} stroke={INK} stroke-width="0" />
            </g>
            {below}
        </g>)
    }
}
