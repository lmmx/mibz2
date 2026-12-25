//! One entry of the shorter list, large: its row, the row to visit next, and the letters to write.

use super::look::{Anchor, CELL, GOLD, INK, INK2, mono, rich};
use super::rails::tile;
use fframes::Svgr;

/// Left edge, and the middle of the boxes.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub x: f32,
    pub y: f32,
    /// How far its row is marked as kept.
    pub gold: f32,
}

pub const HIGH: f32 = 104.0;
const ROW: f32 = 120.0;
const GAP: f32 = 34.0;
const NEXT: f32 = 330.0;
const LETTER: f32 = 62.0;

impl Entry {
    /// An entry with `letters` letters in the middle of the picture.
    pub fn centred(letters: usize, y: f32) -> Self {
        Self { x: 960.0 - (ROW + GAP + NEXT + LETTER * letters as f32) / 2.0, y, gold: 1.0 }
    }

    /// Where letter `k` stands, its left edge.
    pub fn letter(&self, k: usize) -> f32 {
        self.x + ROW + GAP + NEXT + LETTER * k as f32
    }

    /// `shown` is the opacity of the row, of the row to visit next, and of the letters.
    pub fn draw<'a>(&self, row: usize, next: usize, letters: &[u8], shown: [f32; 3], names: f32) -> Svgr<'a> {
        let (top, foot) = (self.y - HIGH / 2.0, self.y + 24.0);
        let next_at = self.x + ROW + GAP;
        let label =
            |x: f32, words: &str, o: f32| fframes::svgr!(<g opacity={o * names}>{rich(x, top - 18.0, 36.0, Anchor::Middle, words)}</g>);
        let tiles: Vec<Svgr<'a>> =
            letters.iter().enumerate().map(|(k, &b)| tile(self.letter(k) + LETTER / 2.0, self.y, LETTER - 4.0, HIGH, 48.0, b)).collect();
        let what = if letters.len() == 1 { "to write" } else { "the characters to write" };
        fframes::svgr!(<g>
            <g opacity={shown[0]}>
                <rect x={self.x} y={top} width={ROW} height={HIGH} fill={CELL} stroke={INK2} stroke-width="2.4" />
                <rect x={self.x} y={top} width={ROW} height={HIGH} fill={GOLD} opacity={self.gold} />
                {mono(self.x + ROW / 2.0, foot, 64.0, true, INK, Anchor::Middle, row.to_string())}
            </g>
            {label(self.x + ROW / 2.0, "row", shown[0])}
            <g opacity={shown[1]}>
                <rect x={next_at} y={top} width={NEXT} height={HIGH} fill={CELL} stroke={INK2} stroke-width="2.4" />
                {mono(next_at + NEXT / 2.0, foot, 64.0, true, INK, Anchor::Middle, next.to_string())}
            </g>
            {label(next_at + NEXT / 2.0, "the row to visit next", shown[1])}
            <g opacity={shown[2]}>{tiles}</g>
            {label(self.letter(0) + LETTER * letters.len() as f32 / 2.0, what, shown[2])}
        </g>)
    }
}
