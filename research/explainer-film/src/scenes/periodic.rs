//! A text that repeats exactly: the ribbon that ends where it begins.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::{Play, Standing, playing};
use crate::kit::frame::tag;
use crate::kit::look::{Anchor, rich};
use crate::kit::rails::Rails;
use crate::kit::stage::{Stage, World};
use crate::kit::time::{ease, linear, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Loop(pub Arc<World>);

const SECONDS: f32 = 10.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.8,
        to: 5.7,
        text: "If a text repeats exactly, one ribbon ends where it began.",
        say: "In a text that repeats exactly, a ribbon can land just where it started.",
    },
    Cue {
        from: 5.8,
        to: 9.45,
        text: "No walk ever enters it. It is dropped.",
        say: "Nothing leads into it, so it goes. One word remains, written three times.",
    },
];

/// One page moves out as the other moves in, and back.
const IN: (f32, f32) = (0.0, 0.95);
const BACK: (f32, f32) = (9.12, 9.93);
/// The first join, and the time each of the eight takes.
const JOINS: f32 = 1.2;
const EACH: f32 = 0.37;
/// Closer to the last three columns.
const CLOSER: (f32, f32) = (4.15, 4.65);
/// The last ribbon is outlined, both its ends are named, and it falls.
const SEEN: f32 = 4.55;
const ENDS: [f32; 2] = [4.7, 4.95];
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
        let last = Play { start: SEEN, look, wait: FALLS - SEEN - look, guide: 0.0, lead: false, cut: 0.0, go: 0.6, leave: 0.3 };
        quick.chain([last]).collect()
    }

    fn small<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.cycle;
        let long = self.0.trace.cycle.open.limit + 1;
        let (k, now) = playing(&self.plays(), 0, t);
        let rails = Rails::between(whole(s), close(s), ease(t, CLOSER.0, CLOSER.1));
        fframes::svgr!(<g>
            {tag(&format!("Another miniature: {} rows. A long run is {long} or more", s.weave.n), 1.0)}
            {s.line_during(k, now)}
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
            let label = rich(x, y + 12.0, 38.0, Anchor::Start, &format!("{what} rows {first} and {last}"));
            fframes::svgr!(<g opacity={window(t, ENDS[i], FALLS + 0.3, 0.3)}>{label}</g>)
        };
        fframes::svgr!(<g>
            {end(0, r.top, "leaves")}
            {end(1, r.lower_edge(step.into_word.len() / 2), "lands on")}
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
