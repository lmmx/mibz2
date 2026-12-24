//! The conventional inverse: sort the column again, then follow it from row 14.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Walk(pub Arc<World>);

const SECONDS: f32 = 33.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.0,
        text: "Sort the same letters again. Equal letters keep their order.",
        say: "Sort the column's letters once more and you have the first letter of every row. Equal letters keep their order.",
    },
    Cue {
        from: 7.0,
        to: 12.0,
        text: "Move each `b` to the front: the rows are still in order.",
        say: "These three rows end in b and are in order. Move the b to the front: they still are.",
    },
    Cue {
        from: 13.2,
        to: 18.2,
        text: "Start at row 14. Follow the line down, and write the letter.",
        say: "Start at row fourteen, the text's own row. Follow its line down to the same letter.",
    },
    Cue {
        from: 18.7,
        to: 22.4,
        text: "Then straight up, and down the next line.",
        say: "That letter belongs to the next row. Go straight up, and follow the next line. Every step writes one letter.",
    },
    Cue {
        from: 28.6,
        to: 32.8,
        text: "33 steps write the 33 letters, in order.",
        say: "Thirty-three steps visit every row once, and write the text in reading order.",
    },
];

impl Act for Walk {
    const NAME: &'static str = "Walk";
    const CHAPTER: Option<&'static str> = Some("The ordinary way back");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.column() } else { s.walked() }
    }
}
