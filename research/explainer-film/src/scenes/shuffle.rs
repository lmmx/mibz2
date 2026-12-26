//! What bzip2 does to the letters, and what a decoder has to undo: into the stored order, and back.

use super::opening::title;
use crate::kit::act::Act;
use crate::kit::look::{INK2, hue, letter};
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp};
use fframes::Svgr;
use std::f32::consts::PI;
use std::sync::Arc;

#[derive(Debug)]
pub struct Shuffle(pub Arc<World>);

/// Into the stored order; and back into the text.
const OUT: (f32, f32) = (1.0, 4.0);
const RUNS: (f32, f32) = (3.9, 4.5);
const BACK: (f32, f32) = (7.0, 10.0);

impl Shuffle {
    /// The place of every letter of the text in the stored order. The two letters that the count stands for
    /// take the count's place.
    fn places(&self) -> Vec<usize> {
        let m = &self.0.trace.mini;
        // Letter `k` of the block is the last letter of the row that starts one letter later
        let row = |k: usize| m.walk[(k + 1) % m.n];
        let extra = m.rle1[0].count as usize - 1;
        let count = row(m.n - 1);
        let shifted = |r: usize| if r > count { r + extra } else { r };
        (0..m.n - 1).map(|k| shifted(row(k))).chain(count..=count + extra).collect()
    }
}

impl Act for Shuffle {
    const NAME: &'static str = "Shuffle";

    fn seconds(&self) -> f32 {
        10.5
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let w = &self.0.stage.whole;
        let (pose, places) = (w.middle(), self.places());
        let n = places.len() as f32;
        let part = |(from, to): (f32, f32), k: usize| {
            let start = lerp(from, to - 1.6, k as f32 / n);
            ease(t, start, start + 1.6)
        };
        let letters: Vec<Svgr<'a>> = places
            .iter()
            .enumerate()
            .map(|(k, &to)| {
                let (out, back) = (part(OUT, k), part(BACK, k));
                let p = out - back;
                let far = (to as f32 - k as f32) / n;
                let x = lerp(pose.at(k), pose.at(to), p) + pose.col / 2.0;
                // Those that go right pass above, clear of the title, the others below
                let y = pose.y - if far > 0.0 { 150.0 } else { 330.0 } * far * (PI * p).sin();
                letter(x, y, 40.0, hue(w.letters[k]), w.letters[k])
            })
            .collect();
        // Equal letters that stand side by side now
        let mut stored: Vec<(usize, u8)> = places.iter().zip(&w.letters).map(|(&p, &b)| (p, b)).collect();
        stored.sort_unstable();
        let marks: Vec<Svgr<'a>> = stored
            .chunk_by(|a, b| a.1 == b.1)
            .filter(|run| run.len() > 1)
            .map(|run| {
                let (a, b) = (pose.at(run[0].0) + 6.0, pose.at(run[run.len() - 1].0) + pose.col - 6.0);
                fframes::svgr!(<rect x={a} y={pose.y + 38.0} width={b - a} height="5" fill={INK2} />)
            })
            .collect();
        let shown = ease(t, RUNS.0, RUNS.1) - ease(t, BACK.0 - 0.3, BACK.0 + 0.1);
        fframes::svgr!(<g>{title()}{letters}<g opacity={shown}>{marks}</g></g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// The stored order is the last column, with the count written out.
    #[test]
    fn the_stored_order_is_the_last_column() {
        let scene = Shuffle(World::new(Trace::load()));
        let m = &scene.0.trace.mini;
        let mut stored = vec![0; m.text.len()];
        for (&to, b) in scene.places().iter().zip(m.text.bytes()) {
            stored[to] = b;
        }
        let expected: Vec<u8> = m.last.iter().flat_map(|&b| if b == 2 { vec![b'!'; 2] } else { vec![b] }).collect();
        assert_eq!(stored, expected);
    }
}
