//! The miniature's coded symbols: 66 bits, to scale, and the codes they divide into.

use super::look::{Anchor, CELL, HAIR, INK, RED, hue, mono};
use crate::trace::{Miniature, Symbol};
use fframes::Svgr;

#[derive(Debug)]
pub struct Bits {
    pub symbols: Vec<Symbol>,
}

/// Where the first bit starts, the line the digits are centred on, and the width of a bit.
#[derive(Debug, Clone, Copy)]
pub struct BitPose {
    pub x: f32,
    pub y: f32,
    pub bit: f32,
}

impl BitPose {
    /// Across the top, under the same letters' columns as the text line.
    pub const TOP: Self = Self { x: 102.0, y: 170.0, bit: 26.0 };

    pub fn at(&self, bit: usize) -> f32 {
        self.x + bit as f32 * self.bit
    }
}

/// How each code is shown, by its number: 0 to 1.
#[derive(Clone, Copy)]
pub struct BitLook<'f> {
    pub shown: &'f dyn Fn(usize) -> f32,
    /// How far its cell has the colour of the letter it stands for.
    pub tint: &'f dyn Fn(usize) -> f32,
    /// How far it has stepped back, once it has been read.
    pub read: &'f dyn Fn(usize) -> f32,
    /// The code that is being read: an outline.
    pub now: &'f dyn Fn(usize) -> f32,
}

impl BitLook<'_> {
    pub const PLAIN: BitLook<'static> = BitLook { shown: &|_| 1.0, tint: &|_| 0.0, read: &|_| 0.0, now: &|_| 0.0 };
}

pub const CODE_HEIGHT: f32 = 52.0;

impl Bits {
    pub fn new(t: &Miniature) -> Self {
        Self { symbols: t.symbols.clone() }
    }

    /// Left and right edge of code `k`.
    pub fn span(&self, pose: BitPose, k: usize) -> (f32, f32) {
        let s = &self.symbols[k];
        (pose.at(s.at), pose.at(s.at + s.code.len()))
    }

    pub fn mid(&self, pose: BitPose, k: usize) -> f32 {
        let (a, b) = self.span(pose, k);
        (a + b) / 2.0
    }

    pub fn draw<'a>(&self, pose: BitPose, look: BitLook) -> Svgr<'a> {
        let each: Vec<Svgr<'a>> = (0..self.symbols.len())
            .filter(|&k| (look.shown)(k) > 0.0)
            .map(|k| {
                let (a, b) = self.span(pose, k);
                let s = &self.symbols[k];
                code_cell(
                    a,
                    b,
                    pose.y,
                    &s.code,
                    s.byte,
                    CodeLook { tint: (look.tint)(k), now: (look.now)(k), opacity: (look.shown)(k) * (1.0 - 0.66 * (look.read)(k)) },
                )
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CodeLook {
    pub tint: f32,
    pub now: f32,
    pub opacity: f32,
}

/// One code: its digits, evenly spaced between `a` and `b`, in a cell.
pub fn code_cell<'a>(a: f32, b: f32, y: f32, code: &str, byte: Option<u8>, look: CodeLook) -> Svgr<'a> {
    let (h, bit) = (CODE_HEIGHT, (b - a) / code.len() as f32);
    let digits: Vec<Svgr<'a>> = code
        .chars()
        .enumerate()
        .map(|(i, c)| mono(a + (i as f32 + 0.5) * bit, y + 11.0, 30.0_f32.min(bit * 1.25), true, INK, Anchor::Middle, c.to_string()))
        .collect();
    let colour = byte.map_or(INK, hue);
    fframes::svgr!(<g opacity={look.opacity}>
        <rect x={a + 2.0} y={y - h / 2.0} width={b - a - 4.0} height={h} rx="4" fill={CELL} stroke={HAIR} stroke-width="1.6" />
        <rect x={a + 2.0} y={y - h / 2.0} width={b - a - 4.0} height={h} rx="4" fill={colour} opacity={0.34 * look.tint} />
        {digits}
        <rect x={a - 1.0} y={y - h / 2.0 - 3.0} width={b - a + 2.0} height={h + 6.0} rx="7" fill="none" stroke={RED}
            stroke-width="4.5" opacity={look.now} />
    </g>)
}
