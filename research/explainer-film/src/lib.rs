//! The animated anatomy of the mibz2 decoder.
//!
//! Every frame is a function of the recorded traces in `fixtures/` and the scene's clock.

pub mod figures;
pub mod kit;
pub mod scenes;
pub mod seen;
pub mod trace;
pub mod words;

use fframes::{AudioMap, Color, Duration, FFramesContext, Frame, Scene, Scenes, Svgr, Video, include_media_dir};
use kit::act::{Act, Entry, Shot};
use kit::look::PAPER;
use kit::stage::World;
use std::sync::Arc;

include_media_dir!(pub struct FilmMedia, "media");

macro_rules! film {
    ($($field:ident: $module:ident::$scene:ident),+ $(,)?) => {
        /// The scenes in the order they are shown.
        #[derive(Debug)]
        pub struct Film {
            $($field: Shot<scenes::$module::$scene>,)+
        }

        impl Film {
            pub fn new(trace: trace::Trace) -> Self {
                let world = World::new(trace);
                Self { $($field: Shot(scenes::$module::$scene(Arc::clone(&world))),)+ }
            }

            fn shots(&self) -> Vec<&dyn Scene> {
                vec![$(&self.$field),+]
            }

            /// The pictures at `t` seconds into each scene, without the captions; none past a scene's end.
            pub fn drawn(&self, t: f32) -> Vec<Option<Svgr<'_>>> {
                vec![$((t < self.$field.0.seconds()).then(|| self.$field.0.draw(t))),+]
            }

            /// Every scene's name, times and words, for the transcript and the chapter list.
            pub fn entries(&self) -> Vec<Entry> {
                let mut start = 0.0;
                let mut all = vec![$(self.$field.entry()),+];
                for e in &mut all {
                    e.start = start;
                    start += e.seconds;
                }
                all
            }
        }
    };
}

film! {
    opening: opening::Opening,
    arrange: arrange::Arrange,
    unpack: unpack::Unpack,
    walk: walk::Walk,
    wait: wait::Wait,
    ribbons: ribbons::Ribbons,
    first_return: first_return::Return,
    joins: joins::Joins,
    expand: expand::Expand,
    periodic: periodic::Loop,
    tape: tape::Tape,
    tour: tour::Tour,
    settle: settle::Settle,
    work: work::Work,
    lanes: lanes::Lanes,
    guide: guide::Guide,
    close: close::Close,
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
        Scenes::from(self.shots())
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
