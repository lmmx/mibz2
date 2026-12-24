//! What the walk is in memory, why each step waits, and what lbzip2 does about it.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Wait(pub Arc<World>);

const SECONDS: f32 = 21.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.3,
        to: 5.7,
        text: "In memory, each row is one number: the next row, and its letter.",
        say: "In memory, the diagram is one table. An entry packs the next row's number with this row's letter.",
    },
    Cue {
        from: 6.1,
        to: 10.9,
        text: "The next address is inside the answer, so each step waits.",
        say: "The walk jumps all over the table, and each load has to wait for the last.",
    },
    Cue {
        from: 11.3,
        to: 16.4,
        text: "lbzip2 works during the wait, and decodes many blocks at once.",
        say: "lbzip2 expands counts and updates the checksum during that wait, and decodes a block on every thread.",
    },
    Cue {
        from: 16.8,
        to: 20.9,
        text: "Still, every row gets a visit of its own.",
        say: "But within each block, every row still gets a visit of its own.",
    },
];

impl Act for Wait {
    const NAME: &'static str = "Wait";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.walked() } else { s.walked() }
    }
}
