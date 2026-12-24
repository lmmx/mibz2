//! A text that repeats exactly: the ribbon that ends where it begins.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::{Moment, Play, Standing, playing};
use crate::kit::frame::tag;
use crate::kit::look::{Anchor, rich};
use crate::kit::rails::Rails;
use crate::kit::stage::{Stage, World};
use crate::kit::time::{ease, lerp, linear, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Loop(pub Arc<World>);

const SECONDS: f32 = 10.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.8,
        to: 5.7,
        text: "If a text repeats, a ribbon can end where it began.",
        say: "In a text that repeats exactly, a ribbon can land just where it started.",
    },
    Cue {
        from: 5.8,
        to: 9.45,
        text: "The loop is dropped. One word stays.",
        say: "No walk ever enters that loop, so it goes. One word remains, written three times.",
    },
];

/// One page moves out as the other moves in, and back.
const IN: (f32, f32) = (0.0, 0.85);
const BACK: (f32, f32) = (9.12, 9.93);
/// The first join, and the time each of the eight takes.
const JOINS: f32 = 1.35;
const EACH: f32 = 0.36;
/// Closer to the last three columns.
const CLOSER: (f32, f32) = (4.2, 4.65);
/// The last ribbon is outlined, both its ends are named, and it falls.
const SEEN: f32 = 4.6;
const ENDS: [f32; 2] = [4.75, 5.0];
const FALLS: f32 = 6.0;
/// The word that is left is written, again and again.
const WRITE: f32 = 6.9;
const AGAIN: f32 = 0.45;

impl Act for Loop {
    const NAME: &'static str = "Loop";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        // How far the pages have moved to the left
        let on = ease(t, IN.0, IN.1) - ease(t, BACK.0, BACK.1);
        let page = |x: f32, drawn: Svgr<'a>| fframes::svgr!(<g transform={format!("translate({x:.1} 0)")}>{drawn}</g>);
        fframes::svgr!(<g>
            {(on < 1.0).then(|| page(-1920.0 * on, self.0.stage.six()))}
            {(on > 0.0).then(|| page(1920.0 * (1.0 - on), self.small(t)))}
        </g>)
    }
}

/// The small text's rails, in the middle: its columns are not stretched to the margins.
fn whole(s: &Stage) -> Rails {
    let col = 60.0;
    let width = (s.docked.slots + s.weave.n) as f32 * col + s.docked.gap;
    Rails { x: 960.0 - width / 2.0, col, tile: s.spread.tile, ..s.docked }
}

/// The same from closer by, with the kept row's column under the middle of the text.
fn close(s: &Stage) -> Rails {
    let col = 84.0;
    Rails { x: 960.0 - col / 2.0, col, tile: 46.0, floor: 806.0, ..s.docked }
}

impl Loop {
    /// Eight quick joins, and one that only takes away.
    fn plays(&self) -> Vec<Play> {
        let joins = self.0.cycle.exchange.steps.len() - 1;
        let quick = (0..joins).map(|k| Play::quick(JOINS + EACH * k as f32, EACH));
        let look = 0.4;
        let last = Play { start: SEEN, look, wait: FALLS - SEEN - look, guide: 0.0, lead: false, cut: 0.0, go: 0.6, leave: 0.1 };
        quick.chain([last]).collect()
    }

    fn small<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.cycle;
        let long = self.0.trace.cycle.open.limit + 1;
        let (k, mut now) = playing(&self.plays(), 0, t);
        if k + 1 < s.exchange.steps.len() {
            // One steady picture: at this pace, outlines that come and go would only flicker
            now = Moment { focus: 0.0, cut: 0.0, ..now };
        } else if t >= FALLS {
            // The outline and the two rows go with it, and what stays comes forward
            now.focus *= 1.0 - ease(now.go, 0.0, 0.5);
            now.leave = now.leave.max(ease(now.go, 0.4, 1.0));
        }
        // Stops close in the last fifth of a block's way. At this pace that is one frame, so they start sooner
        let line = Moment { go: lerp(0.8, 1.0, linear(now.go, 0.2, 1.0)), ..now };
        let rails = Rails::between(whole(s), close(s), ease(t, CLOSER.0, CLOSER.1));
        fframes::svgr!(<g>
            {tag(&format!("Another miniature: {} rows. A long run is {long} or more", s.weave.n), 1.0)}
            {s.line_during(k, line)}
            {s.exchange.draw(&rails, k, now)}
            {self.ends(t, &rails)}
            {self.written(t, &rails)}
        </g>)
    }

    /// The last ribbon has both its ends on the same rows.
    fn ends<'a>(&'a self, t: f32, r: &Rails) -> Svgr<'a> {
        let s = &self.0.cycle.exchange;
        let step = s.steps.last().expect("the join that is none");
        let (first, last) = (step.first_row, step.first_row + step.rows as isize - 1);
        let x = r.row(step.rows) + 34.0;
        let end = |i: usize, y: f32, what: &str| {
            let shown = window(t, ENDS[i], FALLS + 0.3, 0.3);
            let label = rich(x, y + 13.0, 40.0, Anchor::Start, &format!("{what} rows {first} and {last}"));
            (shown > 0.0).then(|| fframes::svgr!(<g opacity={shown}>{label}</g>))
        };
        // Every run is long here: the one row that is kept is kept for another reason
        let own = window(t, FALLS + 0.5, BACK.0, 0.3);
        let own = (own > 0.0).then(|| {
            let at = r.slot(0) - 30.0;
            fframes::svgr!(<g opacity={own}>{rich(at, r.top + 13.0, 40.0, Anchor::End, "the text's own row: always kept")}</g>)
        });
        fframes::svgr!(<g>
            {end(0, r.top, "leaves")}
            {end(1, r.lower_edge(step.into_word.len() / 2), "lands on")}
            {own}
        </g>)
    }

    /// Copies of the one word go to the text, one after another.
    fn written<'a>(&'a self, t: f32, r: &Rails) -> Svgr<'a> {
        let s = &self.0.cycle;
        let word = s.exchange.standing(&s.text);
        let copies: Vec<Svgr<'a>> = (0..s.text.len() / word.len())
            .flat_map(|turn| word.iter().map(move |q| (turn, *q)))
            .filter_map(|(turn, q)| {
                let start = WRITE + AGAIN * turn as f32 + 0.03 * q.at as f32;
                let p = linear(t, start, start + 0.55);
                (p > 0.0).then(|| s.copied(r, &Standing { at: q.at + turn * word.len(), ..q }, p))
            })
            .collect();
        fframes::svgr!(<g>{copies}</g>)
    }
}

#[cfg(test)]
mod tests {
    use crate::trace::{StepKind, Trace};

    #[test]
    fn no_walk_enters_the_last_ribbon() {
        let c = Trace::load().cycle;
        let last = c.open.steps.last().expect("nine joins");
        assert_eq!((last.kind, last.into), (StepKind::Loop, last.out));
        let rows = last.first_row..last.first_row + last.rows as isize;
        assert_eq!(c.walk.len(), c.n);
        assert!(!c.walk.iter().any(|&row| rows.contains(&(row as isize))));
    }

    #[test]
    fn the_word_that_is_left_is_the_text_again_and_again() {
        let c = Trace::load().cycle;
        assert_eq!((c.open.m, c.open.bands.len()), (1, 1));
        let word = &c.open.bands[0].word;
        assert_eq!(word.repeat(c.n / word.len()), c.block);
    }
}
