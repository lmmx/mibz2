use fframes::{EncoderOptions, RenderOptions, StaticMediaProvider, cli};
use mibz2_film::{Film, FilmMedia, trace::Trace};
use std::process::ExitCode;

fn main() -> ExitCode {
    let media = FilmMedia::prepare().expect("media");
    let film = Film::new(Trace::load());
    cli::new(
        &film,
        RenderOptions {
            media: Some(&media),
            video_encoder_options: EncoderOptions {
                preferred_encoder: Some("libx264"),
                codec_params: Some(&[("crf", "18"), ("preset", "slow"), ("tune", "animation")]),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .run()
}
