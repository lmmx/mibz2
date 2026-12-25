//! What the film is about: the same text, in 33 steps and in six hops.

use crate::kit::act::Act;
use crate::kit::line::LinePose;
use crate::kit::look::{Anchor, INK, INK2, MONO, RED, SERIF, serif};
use crate::kit::rails::post;
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::kit::whole::{Whole, WholeLook};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Opening(pub Arc<World>);

const SECONDS: f32 = 9.0;

/// The two walks, one after the other, and the time in which both stand complete.
const WALKS: Walks = Walks { steps: (0.7, 4.2), hops: (4.8, 7.0), rest: 0.1 };
/// Everything but the letters leaves; then the letters go up to their place.
const GONE: (f32, f32) = (7.7, 8.1);
const UP: (f32, f32) = (7.95, 8.85);

impl Act for Opening {
    const NAME: &'static str = "Opening";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let w = &self.0.stage.whole;
        let (from, to, up) = (w.middle(), w.top(), ease(t, UP.0, UP.1));
        let pose = LinePose { x: lerp(from.x, to.x, up), col: lerp(from.col, to.col, up), y: lerp(from.y, to.y, up) };
        let there = 1.0 - ease(t, GONE.0, GONE.1);
        let around = (there > 0.0)
            .then(|| fframes::svgr!(<g opacity={there}>{title()}{WALKS.draw(w, from, t)}{counts(w, from, t)}{alike(w, from, t)}</g>));
        fframes::svgr!(<g>{around}{w.draw(pose, WholeLook::LETTERS)}</g>)
    }
}

/// The film's name, and what it explains.
pub(super) fn title<'a>() -> Svgr<'a> {
    fframes::svgr!(<g>
        <text x="960" y="272" font-family={SERIF} font-size="112" font-weight="600" font-style="italic" fill={INK}
            text-anchor="middle">{"How mibz2 undoes bzip2"}</text>
        {serif(960.0, 356.0, 50.0, INK2, Anchor::Middle, "What a decoder waits for, and how to wait less")}
    </g>)
}

/// Steps that always go the same way: an `n` follows here wherever an `a` stands before it.
fn alike<'a>(w: &Whole, pose: LinePose, t: f32) -> Svgr<'a> {
    let shown = ease(t, 4.22, 4.32) - ease(t, 4.4, 4.5);
    let each: Vec<Svgr<'a>> = (0..w.letters.len() - 1)
        .filter(|&k| shown > 0.0 && w.letters[k..].starts_with(b"an"))
        .map(|k| {
            let x = pose.at(k) + 1.0;
            fframes::svgr!(<rect x={x} y={pose.y - 36.0} width={2.0 * pose.col - 2.0} height="72" rx="8" fill="none" stroke={RED} stroke-width="4.5" />)
        })
        .collect();
    fframes::svgr!(<g opacity={shown}>{each}</g>)
}

/// Steps and hops made so far, at the right end of the line, each in the ink of its walk and on its side.
fn counts<'a>(w: &Whole, pose: LinePose, t: f32) -> Svgr<'a> {
    let x = pose.at(w.letters.len());
    let label = |y: f32, done: f32, what: &str, ink: &'a str, from: f32| {
        let done = done.floor() as usize;
        let words = format!(" {what}{}", if done == 1 { "" } else { "s" });
        (done > 0).then(|| {
            fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size="44" font-weight="600" fill={ink}
                text-anchor="end" opacity={ease(t, from, from + 0.3)}>
                <tspan font-family={MONO} font-size="38" font-weight="700">{done.to_string()}</tspan>
                <tspan>{words}</tspan></text>)
        })
    };
    fframes::svgr!(<g>
        {label(pose.y - 108.0, WALKS.stepped(w, t), "step", INK2, WALKS.steps.0)}
        {label(pose.y + 136.0, WALKS.hopped(w, t), "hop", INK, WALKS.hop(w, 0).1)}
    </g>)
}

/// When the text is walked: step by step above the letters, then from kept stop to kept stop below
/// them. The last scene runs the same two walks once more.
#[derive(Debug, Clone, Copy)]
pub struct Walks {
    pub steps: (f32, f32),
    /// Every hop takes the same time, however many letters it passes.
    pub hops: (f32, f32),
    /// From a landing to the next hop.
    pub rest: f32,
}

impl Walks {
    /// The dot is there this long before it sets out.
    const READY: f32 = 0.3;

    /// Steps made by `t`. A fraction is the next one under way.
    fn stepped(&self, w: &Whole, t: f32) -> f32 {
        (w.steps.len() - 1) as f32 * linear(t, self.steps.0, self.steps.1)
    }

    fn hopped(&self, w: &Whole, t: f32) -> f32 {
        (1..w.hops.len()).map(|k| self.hop(w, k - 1)).map(|(a, b)| ease(t, a, b)).sum()
    }

    /// When hop `k` sets out, and when it lands.
    fn hop(&self, w: &Whole, k: usize) -> (f32, f32) {
        let each = (self.hops.1 - self.hops.0 + self.rest) / (w.hops.len() - 1) as f32;
        let from = self.hops.0 + k as f32 * each;
        (from, from + each - self.rest)
    }

    /// Both walks as far as they have come, and a post on every kept stop that has been reached.
    pub fn draw<'a>(&self, w: &Whole, pose: LinePose, t: f32) -> Svgr<'a> {
        let none = WholeLook { letters: 0.0, ..WholeLook::LETTERS };
        let dots = |(from, to): (f32, f32)| window(t, from - Self::READY, to + Self::READY, 0.25);
        // A dot that is ready stands at the start of its first arc
        let ready = |done: f32| done.max(0.001);
        let above = (t > self.steps.0 - Self::READY)
            .then(|| w.draw(pose, WholeLook { above: ready(self.stepped(w, t)), dots: dots(self.steps), ..none }));
        let below = (t > self.hops.0 - Self::READY)
            .then(|| w.draw(pose, WholeLook { below: ready(self.hopped(w, t)), dots: dots(self.hops), ..none }));
        let posts: Vec<Svgr<'a>> = (0..w.hops.len() - 1)
            .filter_map(|k| {
                let from = if k == 0 { self.hops.0 - Self::READY } else { self.hop(w, k - 1).1 };
                let up = 72.0 * arrive(t, from, from + 0.25);
                (up > 0.0).then(|| post(pose.at(w.hops[k]), pose.y + 36.0 - up, pose.y + 36.0, 1.0))
            })
            .collect();
        fframes::svgr!(<g>{above}{posts}{below}</g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// One step for every row of the walk, one hop for every word of the tour, and each hop passes the
    /// letters its word stands for.
    #[test]
    fn the_walks_are_the_recorded_ones() {
        let t = Trace::load().mini;
        let w = Whole::new(&t);
        assert_eq!(WALKS.stepped(&w, SECONDS), t.walk.len() as f32);
        assert_eq!(WALKS.hopped(&w, SECONDS), t.open.tour.len() as f32);
        for (span, &(_, band)) in w.hops.windows(2).zip(&t.open.tour) {
            let word = &t.open.bands[band].word;
            let passed = &w.letters[span[0]..span[1]];
            match word[..] {
                // A count stands for so many more of the letter before it
                [count @ 0..=9] => assert_eq!(passed, vec![w.letters[span[0] - 1]; usize::from(count)]),
                _ => assert_eq!(passed, word),
            }
        }
    }
}
