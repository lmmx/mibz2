//! Join 3, before the cut: the ribbon that leaves stands for six places in the text, and three of them belong here.

use super::joins::{Joins, MET};
use crate::kit::act::Act;
use crate::kit::stage::World;
use crate::kit::time::{lerp, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Pairs(pub Arc<World>, Joins);

impl Pairs {
    pub fn new(world: Arc<World>) -> Self {
        Self(Arc::clone(&world), Joins(world))
    }
}

const SECONDS: f32 = 9.0;
/// All six; those after a `b`; those after an `n`; and only the first three stay marked.
const ALL: f32 = 0.6;
const AFTER_B: f32 = 3.0;
const AFTER_N: f32 = 4.6;
const BELONG: f32 = 6.6;

impl Act for Pairs {
    const NAME: &'static str = "Pairs";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for (i, at) in s.text.find(b"an").into_iter().enumerate() {
            let here = s.text.letters[at - 1] == b'b';
            let from = if here { AFTER_B } else { AFTER_N };
            let end = SECONDS;
            let shown =
                window(t, ALL + 0.15 * i as f32, end, 0.3) * if here { 1.0 } else { lerp(1.0, 0.35, window(t, BELONG, end + 1.0, 0.4)) };
            each.push(s.text.tiles(s.pose, at - 1, at, window(t, from, end, 0.3) * if here { 1.0 } else { shown }));
            each.push(s.text.frame(s.pose, at, at + 2, !here && t >= from, shown));
        }
        fframes::svgr!(<g>{self.1.still(MET)}{each}</g>)
    }
}
