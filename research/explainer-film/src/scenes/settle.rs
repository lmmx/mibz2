//! Words become bytes: overlapping copies, the last count, the checksum.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::World;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Settle(pub Arc<World>);

const SECONDS: f32 = 24.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.7,
        text: "Every copy writes 16 bytes. The next one covers the spare ones.",
        say: "Each copy writes sixteen bytes, whatever the word's length. The next copy covers the spare ones.",
    },
    Cue {
        from: 6.2,
        to: 11.7,
        text: "The last word is a count: the run goes on across the seam.",
        say: "The last word is a count, two more of the same. The run crosses a seam.",
    },
    Cue {
        from: 12.0,
        to: 16.0,
        text: "The checksum covers the finished text, and it matches.",
        say: "The stored checksum is that of the finished text. It matches.",
    },
    Cue {
        from: 16.4,
        to: 23.7,
        text: "The same bytes, by another path:\n14 joins and six hops, not 33 steps that wait.",
        say: "Both decoders give the same bytes. One took 33 steps, each waiting for the last; the other, fourteen joins and six hops.",
    },
];

impl Act for Settle {
    const NAME: &'static str = "Settle";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < SECONDS / 2.0 { s.line_kept() } else { s.line_kept() }
    }
}
