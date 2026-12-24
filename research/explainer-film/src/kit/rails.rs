//! The two rails the rows stand on.
//!
//! A row is one column of the diagram. Its first letter is on the upper rail, its last letter on
//! the lower one, as a tile. A path goes down a ribbon from a first letter to the same letter on
//! the lower rail, then straight up its new column. Words stand on the lower rail as towers of
//! tiles, read downwards.

use super::look::{Anchor, CELL, GOLD, GOLD_INK, GOLD_PALE, INK, INK2, PAPER, hue, letter, mono};
use super::time::lerp;
use fframes::Svgr;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rails {
    /// Left edge of the first column.
    pub x: f32,
    /// From one column to the next.
    pub col: f32,
    /// Dock slots, and how far the dock is open: 0 closed, 1 open.
    pub slots: usize,
    pub open: f32,
    /// Space between the dock and row 0.
    pub gap: f32,
    /// Centre and height of the upper cells.
    pub top: f32,
    pub head: f32,
    /// The lower rail: what the towers stand on.
    pub floor: f32,
    /// Height of a tile.
    pub tile: f32,
}

impl Rails {
    /// `n` rows from margin to margin, no dock.
    pub fn plain(n: usize, slots: usize) -> Self {
        Self {
            x: 92.0,
            col: 1736.0 / n as f32,
            slots,
            open: 0.0,
            gap: 26.0,
            top: 350.0,
            head: 46.0,
            floor: 866.0,
            tile: 56.0,
        }
    }

    /// The same rows with `slots` dock places before them.
    pub fn docked(n: usize, slots: usize) -> Self {
        Self { col: (1736.0 - 26.0) / (n + slots) as f32, open: 1.0, tile: 34.0, ..Self::plain(n, slots) }
    }

    /// Only the dock, spread over the picture.
    pub fn spread(slots: usize) -> Self {
        let col = 264.0;
        Self { x: 960.0 - col * slots as f32 / 2.0, col, open: 1.0, tile: 36.0, ..Self::plain(1, slots) }
    }

    pub fn between(a: Self, b: Self, p: f32) -> Self {
        Self {
            x: lerp(a.x, b.x, p),
            col: lerp(a.col, b.col, p),
            slots: b.slots,
            open: lerp(a.open, b.open, p),
            gap: lerp(a.gap, b.gap, p),
            top: lerp(a.top, b.top, p),
            head: lerp(a.head, b.head, p),
            floor: lerp(a.floor, b.floor, p),
            tile: lerp(a.tile, b.tile, p),
        }
    }

    /// Left edge of row `r`'s column.
    pub fn row(&self, r: usize) -> f32 {
        self.x + self.open * (self.slots as f32 * self.col + self.gap) + r as f32 * self.col
    }

    /// Left edge of dock slot `k`.
    pub fn slot(&self, k: usize) -> f32 {
        self.x + self.open * k as f32 * self.col
    }

    /// Left edge of column `i` of the exchange, whose first columns are the dock's.
    pub fn column(&self, i: usize) -> f32 {
        if i < self.slots { self.slot(i) } else { self.row(i - self.slots) }
    }

    /// Centre of `width` columns starting at `i`.
    pub fn mid(&self, i: usize, width: usize) -> f32 {
        (self.column(i) + self.column(i + width - 1) + self.col) / 2.0
    }

    /// Where ribbons leave the upper rail.
    pub fn upper_edge(&self) -> f32 {
        self.top + self.head / 2.0
    }

    /// Where ribbons land on a tower of `h` tiles.
    pub fn lower_edge(&self, h: usize) -> f32 {
        self.floor - h as f32 * self.tile
    }

    pub fn tile_w(&self) -> f32 {
        (self.col - 3.6).min(self.tile * 1.35).max(0.5)
    }

    /// Letter size that suits the tiles.
    pub fn letter(&self) -> f32 {
        (self.tile * 0.84).min(self.col * 0.74).clamp(1.0, 38.0)
    }

    /// The tile `h` places above the lower rail, in the column whose centre is `x`.
    pub fn stand<'a>(&self, x: f32, h: f32, byte: u8) -> Svgr<'a> {
        tile(x, self.floor - (h + 0.5) * self.tile, self.tile_w(), self.tile - 2.0, self.letter(), byte)
    }

    /// The mark of a walk that starts here, on top of a tower of `h` tiles.
    pub fn plate<'a>(&self, x: f32, h: f32) -> Svgr<'a> {
        let (w, y) = (self.tile_w(), self.floor - h * self.tile - PLATE);
        fframes::svgr!(<rect x={x - w / 2.0} y={y} width={w} height={PLATE - 2.0} fill={GOLD} />)
    }

    /// An upper cell: where a letter goes when the column is sorted.
    pub fn socket<'a>(&self, x: f32, byte: u8, kept: bool) -> Svgr<'a> {
        let (w, h) = (self.tile_w(), self.head);
        let fill = if kept { GOLD_PALE } else { CELL };
        fframes::svgr!(<g>
            <rect x={x - w / 2.0} y={self.top - h / 2.0} width={w} height={h} fill={fill} stroke={INK2} stroke-width="1.2" />
            {letter(x, self.top, self.letter(), if kept { INK } else { hue(byte) }, byte)}
        </g>)
    }

    /// Where the row numbers stand, clear of an outline around the cells below them.
    pub fn above(&self) -> f32 {
        self.top - self.head / 2.0 - 17.0
    }

    /// Row number `r`, above the column whose centre is `x`.
    pub fn number<'a>(&self, x: f32, r: usize, kept: bool) -> Svgr<'a> {
        number(x, self.above(), 28.0, r, kept, 1.0)
    }
}

/// Height of the start mark.
pub const PLATE: f32 = 11.0;

/// A letter that will be written: solid, wherever it goes.
pub fn tile<'a>(x: f32, y: f32, w: f32, h: f32, size: f32, byte: u8) -> Svgr<'a> {
    fframes::svgr!(<g>
        <rect x={x - w / 2.0} y={y - h / 2.0} width={w} height={h} rx="3" fill={hue(byte)} />
        {letter(x, y, size, "#FFFFFF", byte)}
    </g>)
}

/// A gold post: the mark of a kept row in the text.
pub fn post<'a>(x: f32, y0: f32, y1: f32, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x - 3.5} y={y0} width="7" height={(y1 - y0).max(0.5)} fill={GOLD} stroke={PAPER}
        stroke-width="1" opacity={opacity} />)
}

pub fn number<'a>(x: f32, y: f32, size: f32, r: usize, kept: bool, opacity: f32) -> Svgr<'a> {
    let fill = if kept { GOLD_INK } else { INK2 };
    fframes::svgr!(<g opacity={opacity}>{mono(x, y, size, kept, fill, Anchor::Middle, r.to_string())}</g>)
}
