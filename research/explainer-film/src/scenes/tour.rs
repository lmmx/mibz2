//! The links between the kept rows, and the short walk over them.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tour(pub Arc<World>);

const SECONDS: f32 = 22.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.3,
        text: "Match the letters once more, now only six.",
        say: "Each word arrives at a letter. Match the letters to the kept rows.",
    },
    Cue {
        from: 4.8,
        to: 8.6,
        text: "Then take the same walk, word by word.",
        say: "Then the walk is the old one: down, write, straight up, and on.",
    },
    Cue {
        from: 10.0,
        to: 13.4,
        text: "Six hops instead of 33 steps.",
        say: "Six hops, and the text is whole.",
    },
    Cue {
        from: 14.2,
        to: 21.5,
        text: "On the real block, 89,874 hops:\ntwelve walkers take turns on one thread.",
        say: "The real block takes almost ninety thousand hops. They still wait, so twelve walkers take turns on one thread.",
    },
];

impl Act for Tour {
    const NAME: &'static str = "Tour";
    const CHAPTER: Option<&'static str> = Some("Six hops");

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
