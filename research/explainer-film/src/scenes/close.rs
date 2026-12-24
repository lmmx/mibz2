//! The one sentence to keep.

use super::opening::Walks;
use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::source;
use crate::kit::look::PAPER;
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease};
use crate::kit::whole::WholeLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Close(pub Arc<World>);

const SECONDS: f32 = 7.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 7.0,
        text: "A _return word_ is the text from one kept row to the next.",
        say: "A return word: the text from one kept row to the next.",
    },
];

/// The letters come in, and both walks run over them once more, faster than in the opening: two steps a frame.
const LETTERS: (f32, f32) = (0.05, 0.4);
const WALKS: Walks = Walks { steps: (0.45, 1.0), hops: (1.35, 2.6), rest: 0.04 };
/// All but the first word steps back. That picture and its sentence stay: a player stops on the last frame.
const WORD: (f32, f32) = (2.9, 3.5);
const LAST: f32 = 3.5;

impl Act for Close {
    const NAME: &'static str = "Close";
    const CHAPTER: Option<&'static str> = None;
    const STAYS: bool = true;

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
            {text}{self.rest(t)}
            {source("mibz2 0.5.36. Texts, counts and speeds come from recorded runs. The lanes are a model.", arrive(t, LAST, LAST + 0.4))}
        </g>)
    }
}

impl Close {
    /// Paper over everything behind the second post: what is left in ink is the first word, between its two posts.
    fn rest<'a>(&'a self, t: f32) -> Option<Svgr<'a>> {
        let w = &self.0.stage.whole;
        let p = w.middle();
        let gone = 0.74 * ease(t, WORD.0, WORD.1);
        let from = p.at(w.hops[1]) + 4.5;
        (gone > 0.0).then(|| {
            fframes::svgr!(<rect x={from} y={p.y - 140.0} width={1920.0 - from} height="280" fill={PAPER} opacity={gone} />)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::kit::whole::Whole;
    use crate::trace::Trace;

    /// The letters that stay in ink, from the first post to the second, are a return word: the first one of the tour.
    #[test]
    fn the_marked_word_is_the_first_of_the_tour() {
        let t = Trace::load().mini;
        let w = Whole::new(&t);
        let (_, band) = t.open.tour[0];
        assert_eq!(w.letters[w.hops[0]..w.hops[1]], t.open.bands[band].word);
    }
}
