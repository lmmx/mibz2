//! The one sentence to keep.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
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
        if t < SECONDS / 2.0 { s.line_plain() } else { s.line_plain() }
    }
}
