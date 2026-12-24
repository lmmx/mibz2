//! How the shipped decoder stores the words, and what building them takes on a real block.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tape(pub Arc<World>);

const SECONDS: f32 = 21.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.2,
        text: "A join copies both words to the end of a tape.",
        say: "The decoder stores no towers. A join copies both words to the end of a tape.",
    },
    Cue {
        from: 5.6,
        to: 10.0,
        text: "Then a word is only a start and a length.",
        say: "A word is then two numbers, a start and a length, and rows can share it.",
    },
    Cue {
        from: 11.0,
        to: 15.4,
        text: "On a real block: 11,215 joins, 150,255 bytes copied.",
        say: "On the real block that takes 11,215 joins. The largest moves nearly twelve thousand rows.",
    },
    Cue {
        from: 16.0,
        to: 20.7,
        text: "This map is not free. It has to earn its cost.",
        say: "None of it is free: all this happens before the first letter is written.",
    },
];

impl Act for Tape {
    const NAME: &'static str = "Tape";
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
