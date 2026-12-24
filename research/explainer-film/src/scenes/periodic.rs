//! A text that repeats exactly, and the blocks that are walked the ordinary way.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Loop(pub Arc<World>);

const SECONDS: f32 = 14.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.2,
        text: "If a text repeats exactly, one ribbon ends where it began.",
        say: "In a text that repeats exactly, a ribbon can land just where it started.",
    },
    Cue {
        from: 5.5,
        to: 9.2,
        text: "No walk ever enters it. It is dropped.",
        say: "Nothing leads into it, so it goes. One word remains, written three times.",
    },
    Cue {
        from: 9.5,
        to: 13.9,
        text: "Too few long runs, and mibz2 takes the ordinary walk.",
        say: "With too few long runs, as in most prose, mibz2 walks the ordinary table.",
    },
];

impl Act for Loop {
    const NAME: &'static str = "Loop";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.six() } else { s.six() }
    }
}
