//! The animated anatomy of the mibz2 decoder.
//!
//! Every frame is a function of the recorded traces in `fixtures/` and the scene's clock.

pub mod cut;
pub mod figures;
pub mod kit;
pub mod scenes;
pub mod seen;
pub mod trace;
pub mod words;

use cut::Chapter;
use fframes::{AudioMap, Color, Duration, FFramesContext, Frame, Scene, Scenes, Svgr, Video, include_media_dir};
use kit::act::{Entry, Picture};
use kit::look::PAPER;
use kit::stage::World;
use std::sync::Arc;

include_media_dir!(pub struct FilmMedia, "media");

/// The scenes, in the order of [`cut::Which`].
pub fn acts(world: &Arc<World>) -> Vec<Box<dyn Picture>> {
    macro_rules! acts {
        ($($module:ident::$scene:ident),+ $(,)?) => { vec![Box::new(scenes::shorter::Shorter::new(Arc::clone(world))), $(Box::new(scenes::$module::$scene(Arc::clone(world)))),+] };
    }
    acts![
        opening::Opening,
        arrange::Arrange,
        unpack::Unpack,
        walk::Walk,
        wait::Wait,
        bundle::Bundle,
        first_return::Return,
        joins::Joins,
        expand::Expand,
        tape::Tape,
        tour::Tour,
        settle::Settle,
        work::Work,
        lanes::Lanes,
        guide::Guide,
        close::Close,
        shuffle::Shuffle,
        front::Front,
        square::Square,
        groups::Groups,
        words::Words,
        blocks::Blocks,
        large::Large,
        gain::Gain,
    ]
}

/// The chapters in the order they are shown.
#[derive(Debug)]
pub struct Film {
    chapters: Vec<Chapter>,
}

impl Film {
    pub fn new(trace: trace::Trace) -> Self {
        Self { chapters: cut::chapters(&Arc::new(acts(&World::new(trace)))) }
    }

    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    /// Every chapter's name, times and words, for the transcript and the chapter list.
    pub fn entries(&self) -> Vec<Entry> {
        let mut start = 0.0;
        let mut all: Vec<Entry> = self.chapters.iter().map(Chapter::entry).collect();
        for e in &mut all {
            e.start = start;
            start += e.seconds;
        }
        all
    }
}

impl Video for Film {
    const FPS: usize = 30;
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    const BACKGROUND_COLOR: Color = Color::WHITE;

    fn duration(&self) -> Duration<'_> {
        Duration::Auto
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::none()
    }

    fn define_scenes(&self) -> Scenes<'_> {
        Scenes::from(self.chapters.iter().map(|c| c as &dyn Scene).collect::<Vec<_>>())
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">
                <rect width="1920" height="1080" fill={PAPER} />
                {ctx.render_scenes(&frame)}
            </svg>
        )
    }
}
