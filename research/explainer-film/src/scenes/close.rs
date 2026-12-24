//! The one sentence to keep.

use super::opening::Walks;
use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::source;
use crate::kit::look::GOLD_PALE;
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease};
use crate::kit::whole::WholeLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Close(pub Arc<World>);

const SECONDS: f32 = 6.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.8,
        text: "A [return word] is the text between two kept rows.",
        say: "A return word: the text between two kept rows.",
    },
];

/// The letters come in, and both walks run over them once more, faster than in the opening: two steps a frame.
const LETTERS: (f32, f32) = (0.05, 0.4);
const WALKS: Walks = Walks { steps: (0.45, 1.0), hops: (1.35, 2.6), rest: 0.04 };
/// One word is marked while the sentence stands. The last line comes when it is still again.
const WORD: (f32, f32) = (3.2, 5.6);
const LAST: f32 = 3.8;

impl Act for Close {
    const NAME: &'static str = "Close";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let w = &s.whole;
        let text = if t >= WORD.0 {
            s.both(w.middle())
        } else {
            let letters = WholeLook { letters: arrive(t, LETTERS.0, LETTERS.1), ..WholeLook::LETTERS };
            fframes::svgr!(<g>{WALKS.draw(w, w.middle(), t)}{w.draw(w.middle(), letters)}</g>)
        };
        fframes::svgr!(<g>
            {self.word(t)}{text}
            {source("mibz2 0.5.36. Every diagram is drawn from recorded data.", arrive(t, LAST, LAST + 0.4))}
        </g>)
    }
}

impl Close {
    /// A wash behind the first word, from its post to the next one.
    fn word<'a>(&'a self, t: f32) -> Option<Svgr<'a>> {
        let w = &self.0.stage.whole;
        let p = w.middle();
        let grown = ease(t, WORD.0, WORD.0 + 0.5);
        let (x0, x1) = (p.at(w.hops[0]) + 5.0, p.at(w.hops[1]) - 5.0);
        (grown > 0.0).then(|| {
            fframes::svgr!(<rect x={x0} y={p.y - 33.0} width={(x1 - x0) * grown} height="66" rx="4" fill={GOLD_PALE}
                opacity={1.0 - ease(t, WORD.1 - 0.4, WORD.1)} />)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::kit::whole::Whole;
    use crate::trace::Trace;

    /// The marked letters, from the first post to the second, are a return word: the first one of the tour.
    #[test]
    fn the_marked_word_is_the_first_of_the_tour() {
        let t = Trace::load().mini;
        let w = Whole::new(&t);
        let (_, band) = t.open.tour[0];
        assert_eq!(w.letters[w.hops[0]..w.hops[1]], t.open.bands[band].word);
    }
}
