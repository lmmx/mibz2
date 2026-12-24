//! The miniature's cast, and the pictures at which one scene hands over to the next.
//!
//! A scene that ends on one of these ends on exactly this picture, and the next begins on it, so a
//! cut between scenes changes nothing on screen.

use super::bits::{BitLook, BitPose, Bits};
use super::exchange::{Exchange, Moment, Standing};
use super::frame::{MINIATURE, tag};
use super::line::{LineLook, LinePose, TextLine};
use super::look::{Anchor, INK, SLATE, mono};
use super::rails::{Rails, tile};
use super::time::{ease, lerp};
use super::loom::Loom;
use super::weave::{Weave, WeaveLook};
use super::whole::{Whole, WholeLook};
use crate::trace::{Miniature, Trace};
use fframes::Svgr;
use std::sync::Arc;

/// Everything the scenes share: the traces, the miniature's cast and the real block's exchange.
#[derive(Debug)]
pub struct World {
    pub trace: Trace,
    pub stage: Stage,
    /// The same cast for the text that repeats exactly.
    pub cycle: Stage,
    pub loom: Loom,
}

impl World {
    pub fn new(trace: Trace) -> Arc<Self> {
        let (stage, cycle) = (Stage::new(&trace.mini), Stage::new(&trace.cycle));
        let loom = Loom::new(&trace.block);
        Arc::new(Self { trace, stage, cycle, loom })
    }
}

#[derive(Debug)]
pub struct Stage {
    pub text: TextLine,
    pub weave: Weave,
    pub exchange: Exchange,
    pub bits: Bits,
    pub whole: Whole,
    pub pose: LinePose,
    /// Rows from margin to margin; the same with the dock open; only the dock, spread out.
    pub plain: Rails,
    pub docked: Rails,
    pub spread: Rails,
}

impl Stage {
    pub fn new(t: &Miniature) -> Self {
        Self {
            text: TextLine::new(t),
            weave: Weave::new(t),
            exchange: Exchange::new(t),
            bits: Bits::new(t),
            whole: Whole::new(t),
            pose: LinePose::top(t.n),
            plain: Rails::plain(t.n, t.open.m),
            docked: Rails::docked(t.n, t.open.m),
            spread: Rails::spread(t.open.m),
        }
    }

    /// Opening to Arrange: the 34 letters as they were typed.
    pub fn typed<'a>(&self) -> Svgr<'a> {
        self.whole.draw(self.whole.top(), WholeLook::LETTERS)
    }

    /// The text with every stop alike, as the ordinary walk leaves it.
    pub fn line_plain<'a>(&self) -> Svgr<'a> {
        self.text.draw(self.pose, LineLook { gold: 0.0, numbers: 0.0, ..LineLook::FULL })
    }

    /// The text with its kept stops marked, and nothing gone yet.
    pub fn line_kept<'a>(&self) -> Svgr<'a> {
        self.text.draw(self.pose, LineLook::FULL)
    }

    /// The text during join `k`: the stops that are left, and the walk over them below.
    pub fn line_during<'a>(&self, k: usize, now: Moment) -> Svgr<'a> {
        let look = LineLook {
            stop: &|row| self.exchange.stop(k, now, row),
            mark: &|row| self.exchange.marked(k, now, row),
            below: 1.0,
            ..LineLook::FULL
        };
        self.text.draw(self.pose, look)
    }

    /// Arrange to Unpack: 66 bits.
    pub fn packed<'a>(&self) -> Svgr<'a> {
        self.bits.draw(BitPose::TOP, BitLook::PLAIN)
    }

    /// Unpack to Walk: the last column alone, on the lower rail.
    pub fn column<'a>(&self) -> Svgr<'a> {
        self.weave.draw(&self.plain, WeaveLook { line: &|_| 0.0, upper: 0.0, ..WeaveLook::LINES })
    }

    /// Walk to Wait to Ribbons: the text, both rails, and a line for every row.
    pub fn walked<'a>(&self) -> Svgr<'a> {
        fframes::svgr!(<g>{self.line_plain()}{self.weave.draw(&self.plain, WeaveLook::LINES)}</g>)
    }

    /// Ribbons to Return: long runs as ribbons, the other rows kept.
    pub fn ribbons<'a>(&self) -> Svgr<'a> {
        fframes::svgr!(<g>{tag(MINIATURE, 1.0)}{self.line_kept()}{self.weave.draw(&self.plain, WeaveLook::RIBBONS)}</g>)
    }

    /// Return to Joins: the dock is open, no join done.
    pub fn ready<'a>(&self) -> Svgr<'a> {
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {self.line_during(0, Moment::default())}
            {self.exchange.draw(&self.docked, 0, Moment::default())}
        </g>)
    }

    /// A copy of a tower's tile on its way to its letter in the text: `p` is how far it has come.
    /// The tower itself stays. Words are copied, never used up.
    pub fn copied<'a>(&self, rails: &Rails, s: &Standing, p: f32) -> Svgr<'a> {
        let from = (rails.column(s.slot) + rails.col / 2.0, rails.floor - (s.high as f32 + 0.5) * rails.tile);
        let to = (self.pose.at(s.at) + self.pose.col / 2.0, self.pose.y);
        // Up first, then across
        let at = (lerp(from.0, to.0, ease(p, 0.12, 1.0)), lerp(from.1, to.1, ease(p, 0.0, 0.9)));
        let grown = ease(p, 0.2, 0.9);
        let (w, h) = (lerp(rails.tile_w(), self.pose.col - 7.0, grown), lerp(rails.tile - 2.0, 54.0, grown));
        tile(at.0, at.1, w, h, lerp(rails.letter(), 38.0, grown), self.text.letters[s.at])
    }

    /// Joins to Expand to Loop to Tape to Tour: six words between six stops.
    pub fn six<'a>(&self) -> Svgr<'a> {
        let done = self.exchange.steps.len();
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {self.line_during(done, Moment::default())}
            {self.exchange.draw(&self.spread, done, Moment::default())}
        </g>)
    }

    /// Settle to Work, and in Close: the finished text between its two walks.
    pub fn both<'a>(&self, pose: LinePose) -> Svgr<'a> {
        self.whole.draw(pose, WholeLook::DONE)
    }
}

/// Work to Lanes: a whole block, far away. Left edge, top edge, side.
pub const ONE_BLOCK: (f32, f32, f32) = (92.0, 196.0, 46.0);

pub fn one_block<'a>() -> Svgr<'a> {
    let (x, y, side) = ONE_BLOCK;
    fframes::svgr!(<rect x={x} y={y} width={side} height={side} rx="4" fill={SLATE} />)
}

/// The public calls that the last chapter compares, and where each stands across the top.
pub const CALLS: [(&str, f32); 3] =
    [("BzReader::parallel", 92.0), ("BzReader::parallel_in_memory", 720.0), ("decode_parallel", 1540.0)];

/// Lanes to Guide: the three calls. `shown` is each one's opacity.
pub fn calls<'a>(shown: [f32; 3]) -> Svgr<'a> {
    let each: Vec<Svgr<'a>> = CALLS
        .iter()
        .zip(shown)
        .map(|(&(name, x), o)| {
            let name = mono(x, 156.0, 32.0, true, INK, Anchor::Start, name);
            fframes::svgr!(<g opacity={o}>{name}</g>)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}
