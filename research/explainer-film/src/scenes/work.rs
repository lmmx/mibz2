//! One real block, measured: rows kept, words written, and where the time goes.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::{World, one_block};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Work(pub Arc<World>);

const SECONDS: f32 = 30.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.2,
        text: "A real block: of 899,931 rows, 89,874 are [kept].",
        say: "In the real block, one row in ten is kept, and the table shrinks with them.",
    },
    Cue {
        from: 5.8,
        to: 11.5,
        text: "Most hops write one letter.\n7.5% of them write 86% of the text.",
        say: "Five hops in six write one letter. But one in thirteen writes a long word: most of the text.",
    },
    Cue {
        from: 12.0,
        to: 16.2,
        text: "These 320 letters are written 161 times.",
        say: "This word of 320 letters is stored once and written 161 times.",
    },
    Cue {
        from: 17.2,
        to: 22.4,
        text: "On one thread, building the map costs more than following it.",
        say: "On one thread, building the map takes 29 per cent of the time; following it, 26.",
    },
    Cue {
        from: 22.8,
        to: 29.6,
        text: "Ten times fewer steps is not ten times faster:\nevery byte is still unpacked, written and checked.",
        say: "A tenth of the steps is not a tenth of the time. Every byte is still unpacked, written and checked.",
    },
];

impl Act for Work {
    const NAME: &'static str = "Work";
    const CHAPTER: Option<&'static str> = Some("Where the work goes");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.both() } else { one_block() }
    }
}
