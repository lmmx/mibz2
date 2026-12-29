//! A scene of the film: a length, and a picture for every instant.

use super::caption::Cue;
use fframes::Svgr;
use std::fmt::Debug;

pub trait Act: Debug + Send + Sync {
    const NAME: &'static str;

    fn seconds(&self) -> f32;
    /// The picture `t` seconds into the scene, without captions.
    fn draw<'a>(&'a self, t: f32) -> Svgr<'a>;
}

/// Any [`Act`], for the cut to choose from.
pub trait Picture: Debug + Send + Sync {
    fn name(&self) -> &'static str;
    fn length(&self) -> f32;
    fn picture(&self, t: f32) -> Svgr<'_>;
}

impl<A: Act> Picture for A {
    fn name(&self) -> &'static str {
        A::NAME
    }

    fn length(&self) -> f32 {
        self.seconds()
    }

    fn picture(&self, t: f32) -> Svgr<'_> {
        self.draw(t)
    }
}

/// What the transcript, the subtitles and the chapter list need to know about a chapter.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: &'static str,
    pub chapter: Option<&'static str>,
    pub start: f32,
    pub seconds: f32,
    pub cues: Vec<Cue>,
}
