//! How a lane's Huffman table looks to the builder (`fast`).

/// Entries of a root table: patterns of 10 bits
pub const ROOT: usize = 1024;
/// The most entries written at once: what a root needs behind its last
pub const BLOCK: usize = 64;
/// The most second-level cells written past the last one in use: what a second level needs behind it
pub const SPARE: usize = 64;
/// The longest code
pub const LONGEST: usize = 20;

/// Code lengths with room for whole vectors. What stands past the alphabet does not matter.
#[repr(C, align(32))]
#[derive(Clone)]
pub struct Lens(pub [u8; 288]);
impl Default for Lens {
    fn default() -> Self {
        Lens([0; 288])
    }
}

/// What a table looks like: root entries for the next ten bits, and cells for what follows them in longer codes.
///
/// A root entry of one to three ordinary symbols is the sum of what each adds: its cell, the symbol `PLACE[k]` higher
/// for the `k`th, and `HIGH`; with no carry between its fields. Its low five bits are the bits used.
///
/// # Safety
/// The fast builder reads a code's length back from what these functions made of it, and writes where these constants say. So:
/// `cell(s, l)` is `s * STEP + l + cell(0, 0)` cut to 16 bits for every `s <= 257` and `1 <= l <= 20`, and its low five bits are `l`;
/// those of `special` are `l` too, if the layout is `MARKED`; `SYMBOL`, `HIGH` and `STEP` have none of these five bits, and no `PLACE` is negative; `PAIRS` lie under
/// `FIRST_CELL`. (What is about constants alone is asserted where a builder is compiled.)
pub unsafe trait Layout: Copy + Default + 'static {
    /// How far above its place in a cell the symbol stands as an entry's first, second and third
    const PLACE: [i32; 3];
    /// Entry bits outside a cell's 16
    const HIGH: u32;
    /// The end symbol, a code of `l <= 10` bits
    fn end(l: u32) -> u32;
    /// Symbol 256, a code of `l <= 10` bits
    fn s256(l: u32) -> u32;
    /// No code begins so (where all codes have at most 10 bits)
    const BAD: u32;
    /// No code begins so, or its codes' cells did not fit
    const NONE: u32;
    /// The root entry whose codes go on in the `1 << d` cells from cell `at` on; `at` counts from `FIRST_CELL`.
    /// It is linear in `at`
    fn pointer(d: u32, at: u32) -> u32;
    /// A cell: symbol `s` of a code of `l` bits in all, `s * STEP + l + cell(0, 0)` cut to 16 bits. Its low five bits are `l`
    fn cell(s: u16, l: u32) -> u16;
    const STEP: u32;
    /// The bits of a cell that hold its symbol
    const SYMBOL: u32;
    /// A cell that no code reaches
    const NO_CELL: u16;
    /// Whether the end symbol and 256 have cells of a kind of their own, `special`
    const MARKED: bool;
    /// Its low five bits are `l`; if `BARE`, that is only so while the table is built, and byte 0 is 0 in the end
    fn special(end: bool, l: u32) -> u16;
    const BARE: bool = false;
    #[inline(always)]
    fn bare(c: u16) -> u16 {
        if Self::BARE {
            c & 0xff00
        } else {
            c
        }
    }
    /// Where the cells of long codes start, and the pairs of cells of a short end symbol and 256 (if any)
    const FIRST_CELL: usize;
    const PAIRS: Option<(usize, usize)>;
    /// The cells long codes may take
    const CELLS: usize;
    /// `limit`, `base` and `perm` are wanted: `limit` outside the lengths in use, and whether `base` past them is the
    /// number of codes (else 0)
    const ARRAYS: Option<(i32, bool)>;
}

/// The layout of `tree`, which says it too. Byte 0 = bits used | symbols << 6, bytes 1 to 3 the symbols from the first up. An exceptional
/// entry has byte 0 = 0, byte 1 = 64 - d for the next `d` bits, and `w`, in its upper half, is counted from the second level's first cell; and the cells of a code without a symbol are 0 for the end as for no code, and
/// symbol 256's bits in byte 1. Cells 0 and 1 stay 0, 2 and 3 are a short 256's.
#[derive(Clone, Copy, Default)]
pub struct Lane;
// SAFETY: a cell is `s << 8 | 64 | l`, `special` has `l` in byte 0; the fixed cells are 0 to 3 of `FIRST_CELL` = 4
unsafe impl Layout for Lane {
    const PLACE: [i32; 3] = [0, 8, 16];
    const HIGH: u32 = 0;
    #[inline(always)]
    fn end(_: u32) -> u32 {
        Self::BAD
    }
    #[inline(always)]
    fn s256(_: u32) -> u32 {
        2 << 16 | 63 << 8
    }
    const BAD: u32 = 63 << 8;
    const NONE: u32 = Self::BAD;
    #[inline(always)]
    fn pointer(d: u32, at: u32) -> u32 {
        (Self::FIRST_CELL as u32 + at) << 16 | (64 - d) << 8
    }
    #[inline(always)]
    fn cell(s: u16, l: u32) -> u16 {
        s << 8 | 1 << 6 | l as u16
    }
    const STEP: u32 = 256;
    const SYMBOL: u32 = 0xff00;
    const NO_CELL: u16 = 0;
    const MARKED: bool = true;
    #[inline(always)]
    fn special(end: bool, l: u32) -> u16 {
        if end {
            l as u16
        } else {
            (l << 8 | l) as u16
        }
    }
    const BARE: bool = true;
    const FIRST_CELL: usize = 4;
    const PAIRS: Option<(usize, usize)> = Some((0, 2));
    const CELLS: usize = 2294;
    const ARRAYS: Option<(i32, bool)> = None;
}
