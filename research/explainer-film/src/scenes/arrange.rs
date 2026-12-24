//! From the text to the bits: counts, rotations, the sort, the last column.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Arrange(pub Arc<World>);

const SECONDS: f32 = 26.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.9,
        text: "First, long repeats: four equal letters, then a count.",
        say: "bzip2 shortens long repeats first: six exclamation marks become four, and a count.",
    },
    Cue {
        from: 5.3,
        to: 9.3,
        text: "Write out every rotation, then sort them.",
        say: "Then it writes out every rotation of the text and sorts them, like words in a dictionary.",
    },
    Cue {
        from: 12.4,
        to: 17.0,
        text: "Rows that begin alike tend to follow the same letter.",
        say: "Rows that begin alike stand together. These six begin with n, and each follows an a.",
    },
    Cue {
        from: 17.6,
        to: 21.9,
        text: "Keep only the last column, and row number 14.",
        say: "Only the last column is kept, and the number of the text's own row: fourteen.",
    },
    Cue {
        from: 22.4,
        to: 25.8,
        text: "Its runs pack into 66 bits.",
        say: "Its runs are cheap to write: sixty-six bits in all.",
    },
];

impl Act for Arrange {
    const NAME: &'static str = "Arrange";
    const CHAPTER: Option<&'static str> = Some("How bzip2 arranges a text");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.line_plain() } else { s.column() }
    }
}
