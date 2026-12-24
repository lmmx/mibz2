//! What the film is about: the same text, in 33 steps and in six hops.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Opening(pub Arc<World>);

const SECONDS: f32 = 9.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.5,
        text: "An ordinary decoder walks this text in 33 steps.",
        say: "Undoing bzip2's sort is a walk through the text, step by step.",
    },
    Cue {
        from: 4.6,
        to: 8.9,
        text: "mibz2 needs [six hops]. This is how it finds them.",
        say: "mibz2 makes the same journey in six hops. Here is how.",
    },
];

impl Act for Opening {
    const NAME: &'static str = "Opening";
    const CHAPTER: Option<&'static str> = Some("Two ways through a text");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.both() } else { s.typed() }
    }
}
