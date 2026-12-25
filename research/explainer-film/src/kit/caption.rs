//! What the film says, with its times: on screen, and in the narration script.

use super::look::{Anchor, CAPTION, rich};
use super::time::{arrive, window};
use fframes::Svgr;

/// One thing said. `text` is on screen (see [`rich`] for its marks, `\n` breaks the line) and
/// `say` is the narrator's line. Either may be empty.
#[derive(Debug, Clone, Copy)]
pub struct Cue {
    pub from: f32,
    pub to: f32,
    pub text: &'static str,
    pub say: &'static str,
    /// When the narrator speaks: the first word, and the end of the last.
    pub spoken: (f32, f32),
}

pub const FADE: f32 = 0.3;

/// The captions of a scene at time `t`, centred under the diagram. The last one leaves too, unless it `stays`.
pub fn captions<'a>(cues: &[Cue], t: f32, stays: bool) -> Svgr<'a> {
    let last = cues.last().map_or(0.0, |c| c.from);
    let now: Vec<Svgr<'a>> = cues
        .iter()
        .filter(|c| !c.text.is_empty() && t >= c.from && t < c.to)
        .map(|c| {
            let lines: Vec<&str> = c.text.split('\n').collect();
            let first = 964.0 - (lines.len() - 1) as f32 * 36.0;
            let set: Vec<Svgr<'a>> =
                lines.iter().enumerate().map(|(i, l)| rich(960.0, first + i as f32 * 60.0, CAPTION, Anchor::Middle, l)).collect();
            let shown = if stays && c.from >= last { arrive(t, c.from, c.from + FADE) } else { window(t, c.from, c.to, FADE) };
            fframes::svgr!(<g opacity={shown}>{set}</g>)
        })
        .collect();
    fframes::svgr!(<g>{now}</g>)
}

/// A caption without its marks, for transcripts.
pub fn plain(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '_' | '[' | ']' | '{' | '}' | '`')).collect::<String>().replace('\n', " ")
}
