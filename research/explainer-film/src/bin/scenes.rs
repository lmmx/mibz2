//! Any scene on its own clock, before the cut takes stretches of it: `scenes frame Joins@12.3s -o OUT`.

use fframes::{AudioMap, Color, Duration, FFramesContext, Frame, RenderOptions, Scene, Scenes, StaticMediaProvider, Svgr, Video, cli};
use mibz2_film::kit::{act::Picture, look::PAPER};
use mibz2_film::{FilmMedia, acts, kit::stage::World, trace::Trace};
use std::process::ExitCode;

#[derive(Debug)]
struct One(Box<dyn Picture>);

impl Scene for One {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames((self.0.length() * 30.0) as usize)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        self.0.picture(frame.seconds())
    }

    fn name(&self) -> &'static str {
        self.0.name()
    }
}

#[derive(Debug)]
struct All(Vec<One>);

impl Video for All {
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
        Scenes::from(self.0.iter().map(|s| s as &dyn Scene).collect::<Vec<_>>())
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

fn main() -> ExitCode {
    let media = FilmMedia::prepare().expect("media");
    let all = All(acts(&World::new(Trace::load())).into_iter().map(One).collect());
    cli::new(&all, RenderOptions { media: Some(&media), ..Default::default() }).run()
}
