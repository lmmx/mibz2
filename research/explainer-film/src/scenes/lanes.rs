//! A stream, a file in memory, one large result: what each call waits for.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::{World, calls, one_block};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Lanes(pub Arc<World>);

const SECONDS: f32 = 38.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.6,
        text: "One decoder, three calls. Each waits for something else.",
        say: "The same decoder can be called in three ways. Each has its own wait.",
    },
    Cue {
        from: 5.0,
        to: 10.1,
        text: "A stream has one reader: it must find every block in order.",
        say: "In a stream, one thread reads the codes in order: nothing says where the next block starts.",
    },
    Cue {
        from: 10.6,
        to: 15.6,
        text: "From eight threads on, the workers wait for it.",
        say: "The workers catch up with it, and the curve goes flat. Version 0.5.36 left that reader alone.",
    },
    Cue {
        from: 16.2,
        to: 21.4,
        text: "In memory, every thread can look for a block of its own.",
        say: "If the whole file is in memory, every thread searches for its own block, and the curve climbs.",
    },
    Cue {
        from: 22.0,
        to: 27.2,
        text: "One large result also needs new memory, page by page.",
        say: "One large result needs new memory, touched page by page. A reader reuses a few small buffers.",
    },
    Cue {
        from: 27.8,
        to: 33.0,
        text: "×1, ×4, ×8: the same file, once, four and eight times over.",
        say: "These are sizes, not thread counts: one, four and eight copies of the same file.",
    },
    Cue {
        from: 33.1,
        to: 37.9,
        text: "Past 1 GiB, 0.5.35 had to start again. 0.5.36 does not.",
        say: "Past one gibibyte, the old version started again. The new one does not.",
    },
];

impl Act for Lanes {
    const NAME: &'static str = "Lanes";
    const CHAPTER: Option<&'static str> = Some("Three ways to call it");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let _ = &self.0;
        if t < SECONDS / 2.0 { one_block() } else { calls([1.0; 3]) }
    }
}
