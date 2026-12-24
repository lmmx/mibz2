//! What a return word is, and the dock where the words will be collected.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{MINIATURE, heading, tag};
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, GOLD_PALE, INK, rich};
use crate::kit::rails::Rails;
use crate::kit::ribbon::stroke;
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Return(pub Arc<World>);

const SECONDS: f32 = 13.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.0,
        text: "From one kept row to the next: a [return word].",
        say: "Read from one kept row until the next. What you read is its return word.",
    },
    Cue {
        from: 5.3,
        to: 9.1,
        text: "mibz2 finds all six words without this walk.",
        say: "Six kept rows, six words. mibz2 finds them all without this walk.",
    },
    Cue {
        from: 9.6,
        to: 12.8,
        text: "They will be collected here.",
        say: "They will be collected here, one place for each kept row.",
    },
];

/// The walker's nine steps from row 14 to the next kept row.
const WALK: (f32, f32) = (0.8, 3.8);
const OPEN: (f32, f32) = (9.3, 11.9);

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
        let there = 1.0 - ease(t, 5.6, 6.6);

        let open = ease(t, OPEN.0, OPEN.1);
        let rails = Rails::between(s.plain, s.docked, open);
        let light = |_: usize| 1.0 - 0.6 * ease(t, 0.3, 0.9) * (1.0 - ease(t, 5.4, 6.2));
        let look = WeaveLook { light: &light, dock: open, ..WeaveLook::RIBBONS };
        let dock = (open > 0.0).then(|| s.exchange.heads(&rails, 0..s.exchange.m));
        let line = LineLook { below: ease(t, 11.6, 12.6), ..LineLook::FULL };

        fframes::svgr!(<g>
            {heading(t, "First return")}
            {tag(MINIATURE, 1.0)}
            {for_us(t)}
            {self.words(t)}
            {s.text.draw(s.pose, line)}
            {s.text.tiles(s.pose, 0, steps.floor() as usize, there)}
            {s.text.walker(s.pose, 0.0, steps, there)}
            {s.weave.draw(&rails, look)}{dock}
            {s.weave.trail(&rails, 0.0, steps, there)}
            {self.span(t, word)}
        </g>)
    }
}

/// The decoder has no such line: it is what it is about to find.
fn for_us<'a>(t: f32) -> Svgr<'a> {
    let shown = window(t, 5.0, 12.7, 0.4);
    fframes::svgr!(<g opacity={0.92 * shown}>
        {rich(92.0, 60.0, 30.0, Anchor::Start, "The text is shown for us. The decoder does not have it yet")}
    </g>)
}

impl Return {
    /// The arc over the first word, drawn once the walker has arrived.
    fn span<'a>(&'a self, t: f32, word: usize) -> Svgr<'a> {
        let (a, b) = (ease(t, WALK.1, WALK.1 + 0.6), window(t, WALK.1, 9.4, 0.3));
        if b <= 0.0 {
            return Svgr::empty();
        }
        let p = self.0.stage.pose;
        let (x0, x1, y) = (p.at(0), p.at(word), p.y + 42.0);
        // The same sag that the present walk will have over these letters
        let arc = |s: f32| (lerp(x0, x1, s), y + 160.0 * s * (1.0 - s));
        fframes::svgr!(<path d={stroke(arc, 0.0, a, &[])} fill="none" stroke={INK} stroke-width="4" opacity={b} />)
    }

    /// A wash behind each of the six words, one after another.
    fn words<'a>(&'a self, t: f32) -> Svgr<'a> {
        let text = &self.0.stage.text;
        let p = self.0.stage.pose;
        let stops: Vec<usize> = (0..text.len()).filter(|&k| text.is_kept(k)).chain([text.len()]).collect();
        let each: Vec<Svgr<'a>> = stops
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let shown = window(t, 6.0 + 0.3 * i as f32, 9.6, 0.35);
                let (x0, x1) = (p.at(w[0]) + 5.0, p.at(w[1]) - 5.0);
                fframes::svgr!(<rect x={x0} y={p.y - 33.0} width={x1 - x0} height="66" rx="4" fill={GOLD_PALE} opacity={shown} />)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }
}
