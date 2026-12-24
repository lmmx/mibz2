//! How the shipped decoder stores the words, what the map costs, and which blocks are not worth it.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tape(pub Arc<World>);

const SECONDS: f32 = 26.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.2,
        text: "A join copies both words to the end of a tape.",
        say: "The decoder stores no towers. A join copies both words to the end of a tape.",
    },
    Cue {
        from: 5.5,
        to: 9.9,
        text: "Then a word is only a start and a length.",
        say: "A word is then two numbers, a start and a length, and rows can share it.",
    },
    Cue {
        from: 10.6,
        to: 14.7,
        text: "A real block: 899,931 rows go in 11,215 joins.",
        say: "On the real block, eleven thousand joins do for nine hundred thousand rows.",
    },
    Cue {
        from: 15.0,
        to: 18.4,
        text: "Joins follow the runs, not the rows.",
        say: "Their number follows the runs. One join can move thousands of rows.",
    },
    Cue {
        from: 18.7,
        to: 24.8,
        text: "This map is not free. With too few long runs,\nmibz2 takes the ordinary walk.",
        say: "Building this map is not free. With too few long runs, as in prose, mibz2 walks the ordinary table.",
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
