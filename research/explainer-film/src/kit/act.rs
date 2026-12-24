//! A scene of the film: a length, what it says, and a picture for every instant.

use super::caption::{Cue, captions};
use fframes::{Duration, FFramesContext, Frame, Scene, Svgr};
use std::fmt::Debug;

pub trait Act: Debug + Send + Sync {
    /// How the command line addresses the scene: `film frame Splice@12s`.
    const NAME: &'static str;
    /// Set on the scene that opens a chapter.
    const CHAPTER: Option<&'static str> = None;
    /// The last caption stays up to the last frame: only the film's end does that.
    const STAYS: bool = false;

    fn seconds(&self) -> f32;
    fn cues(&self) -> &[Cue];
    /// The picture `t` seconds into the scene, without its captions.
    fn draw<'a>(&'a self, t: f32) -> Svgr<'a>;
}

/// An [`Act`] as the framework's scene.
#[derive(Debug)]
pub struct Shot<A>(pub A);

impl<A: Act> Scene for Shot<A> {
    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(self.0.seconds())
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        fframes::svgr!(<g>{self.0.draw(t)}{captions(self.0.cues(), t, A::STAYS)}</g>)
    }

    fn name(&self) -> &'static str {
        A::NAME
    }
}

/// What the transcript, the subtitles and the chapter list need to know about a scene.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: &'static str,
    pub chapter: Option<&'static str>,
    pub start: f32,
    pub seconds: f32,
    pub cues: Vec<Cue>,
}

impl<A: Act> Shot<A> {
    pub fn entry(&self) -> Entry {
        Entry { name: A::NAME, chapter: A::CHAPTER, start: 0.0, seconds: self.0.seconds(), cues: self.0.cues().to_vec() }
    }
}
