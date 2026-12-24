//! Which call to use, and what it costs in memory and waiting.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::stage::{World, calls};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Guide(pub Arc<World>);

const SECONDS: f32 = 22.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 21.5,
        text: "",
        say: "A pipe, a socket or a file: BzReader parallel. The whole file in memory: parallel in memory. One contiguous result: decode parallel, with memory for all of it, and nothing to read until it is done. One thread: BzReader new. And if your program pushes the data in: StreamDecoder.",
    },
];

impl Act for Guide {
    const NAME: &'static str = "Guide";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let _ = &self.0;
        if t < SECONDS / 2.0 { calls([1.0; 3]) } else { Svgr::empty() }
    }
}
