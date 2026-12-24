//! From the bits back to the last column.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Unpack(pub Arc<World>);

const SECONDS: f32 = 28.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.5,
        text: "To decode, read one code at a time.",
        say: "Decoding begins with those bits. A table says where each code ends.",
    },
    Cue {
        from: 5.0,
        to: 10.8,
        text: "A code picks a letter from the list.\nThe letter moves to the front.",
        say: "Most codes pick a letter by its place in a list. It is written, and moves to the front.",
    },
    Cue {
        from: 11.2,
        to: 15.2,
        text: "Codes `A` and `B` repeat the front letter.",
        say: "Two codes, A and B, are digits of a count: write the front letter again, that many times.",
    },
    Cue {
        from: 18.3,
        to: 23.3,
        text: "In a real block, the code table can change every 50 codes.",
        say: "A real block has several code tables. A list says which one serves each fifty codes.",
    },
    Cue {
        from: 23.5,
        to: 27.9,
        text: "This is the last column again, not yet the text.",
        say: "And here is the last column again. It is not the text yet.",
    },
];

impl Act for Unpack {
    const NAME: &'static str = "Unpack";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.packed() } else { s.column() }
    }
}
