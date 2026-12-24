//! One word opened again: exactly the original steps, in their order.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::{Moment, Standing};
use crate::kit::frame::{MINIATURE, source, tag};
use crate::kit::line::LineLook;
use crate::kit::look::RED;
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, linear, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Expand(pub Arc<World>);

const SECONDS: f32 = 20.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.4,
        to: 3.8,
        text: "Open one word, and check it.",
        say: "Is it really the same walk? Open one word, and put it back into the text.",
    },
    Cue {
        from: 7.0,
        to: 11.7,
        text: "Nine steps, one word, no kept row between.",
        say: "The original walk took nine steps here, past eight rows that were not kept.",
    },
    Cue {
        from: 12.1,
        to: 15.9,
        text: "Every letter is back, once, in its place.",
        say: "The other words fill the rest: every letter once, in its own place.",
    },
    Cue {
        from: 16.2,
        to: 19.8,
        text: "This method is called _first-return induction_.",
        say: "This is first-return induction. Proved in Lean, for a model: no join changes a return.",
    },
];

/// The first word leaves its tower, its stops open again, and the original walk retraces it.
const FLY: f32 = 1.0;
const OPEN: f32 = 3.7;
const WALK: (f32, f32) = (6.9, 10.9);
/// The rest of the lap, with the other five words.
const REST: (f32, f32) = (12.0, 15.6);
/// Everything goes back to the six words.
const HOME: (f32, f32) = (18.8, 19.8);

impl Act for Expand {
    const NAME: &'static str = "Expand";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let x = &s.exchange;
        let (n, done) = (s.text.len(), x.steps.len());
        let letters = x.standing(&s.text);
        let word = (1..n).find(|&k| s.text.is_kept(k)).expect("the end of the first word");
        let back = 1.0 - ease(t, HOME.0, HOME.1);

        // How far the original walk has come: the first word, then the rest of the lap
        let steps = lerp(word as f32 * linear(t, WALK.0, WALK.1), n as f32, linear(t, REST.0, REST.1));
        let again = |row: usize| {
            let k = s.text.rows.iter().position(|&r| r == row).expect("a row of the walk");
            let open = if k < word { self.opened(t, row, word) } else { linear(steps, k as f32 - 1.0, k as f32) };
            open * back
        };
        let look = LineLook {
            stop: &|row| x.stop(done, Moment::default(), row),
            below: 1.0,
            small_numbers: 1.0,
            again: &again,
            ..LineLook::FULL
        };
        let copies: Vec<Svgr<'a>> = letters.iter().filter_map(|q| self.copy(t, q, word)).collect();
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.text.draw(s.pose, look)}
            {x.draw(&s.spread, done, Moment::default())}
            {self.chosen(t, letters[0].slot, word)}
            {s.text.walker(s.pose, 0.0, steps, back)}
            {copies}
            {source("Proved in Lean, for a model: no join changes a return. `step_represents` in `research/lean-bwt`", window(t, 16.4, 19.6, 0.4))}
        </g>)
    }
}

impl Expand {
    /// The tower that is opened first.
    fn chosen<'a>(&'a self, t: f32, slot: usize, word: usize) -> Svgr<'a> {
        let r = &self.0.stage.spread;
        let (x, w) = (r.column(slot) + r.col / 2.0, r.tile_w() + 18.0);
        let y = r.lower_edge(word) - 20.0;
        fframes::svgr!(<rect x={x - w / 2.0} y={y} width={w} height={r.floor + 14.0 - y} rx="7" fill="none" stroke={RED}
            stroke-width="5" opacity={window(t, 0.3, 11.6, 0.35)} />)
    }

    /// How far the stop of `row` inside the first word is open again. The last to close is the
    /// first to open.
    fn opened(&self, t: f32, row: usize, word: usize) -> f32 {
        let s = &self.0.stage;
        let closed_by = |r: usize| {
            let column = s.exchange.m + r;
            s.exchange.states.iter().position(|q| column >= q.size).expect("a removable row")
        };
        let mine = closed_by(row);
        let later = s.text.rows[1..word].iter().filter(|&&r| closed_by(r) > mine).count();
        ease(t, OPEN + 0.34 * later as f32, OPEN + 0.34 * later as f32 + 0.4)
    }

    /// A letter's copy: on its way, or on its place in the text.
    fn copy<'a>(&'a self, t: f32, q: &Standing, word: usize) -> Option<Svgr<'a>> {
        let s = &self.0.stage;
        let start = if q.at < word {
            FLY + 0.12 * q.at as f32
        } else {
            // Each word sets out so that its letters land as the walk passes
            REST.0 + (REST.1 - REST.0) * (q.at - word) as f32 / (s.text.len() - word) as f32 - 0.5
        };
        let p = linear(t, start, start + 1.1);
        let gone = ease(t, HOME.0, HOME.1);
        (p > 0.0 && gone < 1.0).then(|| {
            let copy = s.copied(&s.spread, q, p);
            fframes::svgr!(<g opacity={1.0 - gone}>{copy}</g>)
        })
    }
}
