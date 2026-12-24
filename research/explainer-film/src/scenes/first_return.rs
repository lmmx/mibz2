//! What a return word is, and the dock where the words will be collected.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{MINIATURE, heading, tag};
use crate::kit::line::LineLook;
use crate::kit::rails::Rails;
use crate::kit::stage::World;
use crate::kit::time::{ease, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Return(pub Arc<World>);

const SECONDS: f32 = 17.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.4,
        to: 5.1,
        text: "Read until you return to a kept row: one _return word_.",
        say: "Start on a kept row, and read until you return to one: a return word.",
    },
    Cue {
        from: 5.4,
        to: 9.1,
        text: "The decoder does not have this text yet.",
        say: "The text is shown for us. The decoder does not have it yet.",
    },
    Cue {
        from: 9.4,
        to: 13.0,
        text: "mibz2 finds all six words without this walk.",
        say: "Six kept rows, six words. mibz2 finds them all without this walk.",
    },
    Cue {
        from: 13.2,
        to: 16.8,
        text: "Six places open, one for each kept row.",
        say: "They will be collected here, one place for each kept row.",
    },
];

/// The walker's nine steps from row 14 to the next kept row; then the word gets its arc.
const WALK: (f32, f32) = (0.8, 3.8);
/// The text is what the decoder is after: it goes, and comes back for us.
const UNKNOWN: (f32, f32) = (5.5, 9.0);
/// The six words, one after another.
const WORDS: f32 = 9.5;
/// Six places open; the letters on the kept rows go there; and each place gets a line to its own row.
const OPEN: (f32, f32) = (13.1, 14.2);
const ARRIVE: (f32, f32) = (14.2, 15.3);
const START: (f32, f32) = (15.3, 16.2);

impl Act for Return {
    const NAME: &'static str = "Return";
    const CHAPTER: Option<&'static str> = Some("First return");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        // The first return: how many letters the walker reads before it meets a kept row again
        let word = (1..s.text.len()).find(|&k| s.text.is_kept(k)).expect("another kept row");
        let steps = word as f32 * linear(t, WALK.0, WALK.1);
        let there = 1.0 - ease(t, 5.1, 5.7);

        let open = ease(t, OPEN.0, OPEN.1);
        let rails = Rails::between(s.plain, s.docked, open);
        let light = |_: usize| 1.0 - 0.6 * ease(t, 0.3, 0.9) * (1.0 - ease(t, 5.1, 5.7));
        let look = WeaveLook {
            light: &light,
            dock: ease(t, ARRIVE.0, ARRIVE.1),
            starts: linear(t, START.0, START.1),
            ..WeaveLook::RIBBONS
        };
        let dock = (open > 0.0).then(|| s.exchange.heads(&rails, 0..s.exchange.m));
        let line = LineLook { below: ease(t, START.0, START.1 + 0.3), ..LineLook::FULL };
        let known = 1.0 - 0.8 * ease(t, UNKNOWN.0, UNKNOWN.0 + 0.7) * (1.0 - ease(t, UNKNOWN.1 - 0.6, UNKNOWN.1));

        fframes::svgr!(<g>
            {heading(t, "First return")}
            {tag(MINIATURE, 1.0)}
            <g opacity={known}>{s.text.draw(s.pose, line)}</g>
            {s.text.tiles(s.pose, 0, steps.floor() as usize, there)}
            {s.text.walker(s.pose, 0.0, steps, there)}
            {s.weave.draw(&rails, look)}{dock}
            {s.weave.trail(&rails, 0.0, steps, there)}
            {self.words(t)}
        </g>)
    }
}

impl Return {
    /// The arcs that the words will have in the present walk: the first once the walker has arrived, and
    /// then all six, one after another.
    fn words<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let stops: Vec<usize> = (0..s.text.len()).filter(|&k| s.text.is_kept(k)).chain([s.text.len()]).collect();
        let first = s.text.span(s.pose, stops[0], stops[1], ease(t, WALK.1, WALK.1 + 0.6), window(t, WALK.1, 5.7, 0.4));
        let each: Vec<Svgr<'a>> = stops
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let from = WORDS + 0.35 * i as f32;
                s.text.span(s.pose, w[0], w[1], ease(t, from, from + 0.4), 1.0 - ease(t, OPEN.0 - 0.1, OPEN.0 + 0.4))
            })
            .collect();
        fframes::svgr!(<g>{first}{each}</g>)
    }
}
