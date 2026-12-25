//! The first-return words in the text: one hop for nine steps, a word that is a single space, and all six.

use crate::kit::act::Act;
use crate::kit::frame::{MINIATURE, tag};
use crate::kit::look::{Anchor, INK, PAPER, RED, rich};
use crate::kit::stage::World;
use crate::kit::time::{ease, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Words(pub Arc<World>);

/// When each word is written. The first two stand alone for a while.
const AT: [f32; 6] = [0.8, 4.4, 7.0, 7.8, 8.6, 9.4];
const TAKES: f32 = 0.9;
/// Steps and hops of the first word are compared; the second word's rows are named.
const COMPARED: (f32, f32) = (1.9, 3.6);
const HUNG: f32 = 102.0;

impl Act for Words {
    const NAME: &'static str = "Words";

    fn seconds(&self) -> f32 {
        11.0
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let stops: Vec<usize> = (0..s.text.len()).filter(|&k| s.text.is_kept(k)).chain([s.text.len()]).collect();
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for (k, &at) in AT.iter().enumerate() {
            let p = ease(t, at, at + TAKES);
            if p <= 0.0 {
                continue;
            }
            // All of a word's letters at once
            each.push(s.text.tiles(s.pose, stops[k], stops[k + 1], ease(p, 0.3, 0.8)));
            each.push(s.text.span(s.pose, stops[k], stops[k + 1], p, 1.0));
        }
        let half = |k: usize| (s.pose.at(stops[k]) + s.pose.at(stops[k + 1])) / 2.0;
        let compared = window(t, COMPARED.0, COMPARED.1 + 0.4, 0.35);
        // The numbers of the gold rows hang under their stops: those that are named are outlined
        let gold = |k: usize, shown: f32| {
            let (x, y) = (s.pose.at(stops[k]), s.pose.y + HUNG);
            fframes::svgr!(<rect x={x - 25.0} y={y - 23.0} width="50" height="46" rx="7" fill="none" stroke={RED} stroke-width="4" opacity={shown} />)
        };
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.line_kept()}
            <g opacity="0.16">{s.weave.draw(&s.plain, WeaveLook::RIBBONS)}</g>
            {each}
            {self.told(half(0), compared)}
            {gold(0, window(t, 0.0, AT[2], 0.4))}{gold(1, window(t, AT[0] + TAKES, AT[2], 0.4))}{gold(2, window(t, AT[1] + TAKES, AT[2], 0.4))}
        </g>)
    }
}

impl Words {
    fn told<'a>(&'a self, x: f32, shown: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let steps = (1..s.text.len()).find(|&k| s.text.is_kept(k)).expect("another kept row");
        fframes::svgr!(<g opacity={shown}>
            <rect x={x - 190.0} y="500" width="380" height="66" rx="8" fill={PAPER} stroke={INK} stroke-width="2.5" />
            {rich(x, 545.0, 40.0, Anchor::Middle, &format!("`{steps}` steps, `1` hop"))}
        </g>)
    }
}
