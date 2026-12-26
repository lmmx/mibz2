//! A block's Huffman tables from its code lengths, in the shipped entry layout or a lean lane's (see `README.md`).
pub mod fast;
#[cfg(feature = "guard")]
pub mod memcheck;
pub mod sets;
pub mod slow;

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
/// A root entry of one to three ordinary symbols is the sum of `literal(0, ..)`, `literal(1, ..)` and `literal(2, ..)`,
/// with no carry between its fields. Its low five bits are the bits used.
///
/// # Safety
/// The fast builder reads a code's length back from what these functions made of it, and writes where these constants say. So:
/// `cell(s, l)` is `s * STEP + l + cell(0, 0)` cut to 16 bits for every `s <= 257` and `1 <= l <= 20`, and its low five bits are `l`;
/// those of `special` are `l` too; `SYMBOL`, `HIGH` and `STEP` have none of these five bits, and no `PLACE` is negative; `PAIRS` lie under
/// `FIRST_CELL`. (What is about constants alone is asserted where a builder is compiled.)
///
/// So a layout cannot be made in safe code:
///
/// ```compile_fail,E0200
/// #[derive(Clone, Copy, Default)]
/// struct Mine;
/// impl cfe_tables::Layout for Mine {
///     const PLACE: [i32; 3] = [0, 8, 16];
///     const HIGH: u32 = 0;
///     fn end(_: u32) -> u32 { 0 }
///     fn s256(_: u32) -> u32 { 0 }
///     const BAD: u32 = 0;
///     const NONE: u32 = 0;
///     fn plain_pointer(_: u32, _: u32) -> u32 { 0 }
///     const SWAP: bool = false;
///     fn cell(s: u16, l: u32) -> u16 { s << 8 | l as u16 }
///     const STEP: u32 = 256;
///     const SYMBOL: u32 = 0xff00;
///     const NO_CELL: u16 = 0;
///     const MARKED: bool = false;
///     fn special(_: bool, l: u32) -> u16 { l as u16 }
///     const FIRST_CELL: usize = 8;
///     const PAIRS: Option<(usize, usize)> = Some((1 << 30, 4));
///     const CELLS: usize = 1024;
///     const ARRAYS: Option<(i32, bool)> = None;
/// }
/// ```
pub unsafe trait Layout: Copy + Default + 'static {
    /// The entry of a symbol `s` below 256 with a code of `l` bits: alone in an entry (`k` = 0), or what it adds as
    /// the second or third
    #[inline(always)]
    fn literal(k: usize, s: u16, l: u32) -> u32 {
        let c = u32::from(Self::cell(s, l));
        (c & Self::SYMBOL) << Self::PLACE[k] | c & !Self::SYMBOL | Self::HIGH
    }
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
    /// Its bytes are reversed if `SWAP`, and before that it is linear in `at`
    fn plain_pointer(d: u32, at: u32) -> u32;
    const SWAP: bool;
    #[inline(always)]
    fn pointer(d: u32, at: u32) -> u32 {
        let x = Self::plain_pointer(d, at);
        if Self::SWAP { x.swap_bytes() } else { x }
    }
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
        if Self::BARE { c & 0xff00 } else { c }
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

/// The layout of `src/huff.rs`: bits used in 0-3, symbols at 6, 14 and 22, their number at 30
#[derive(Clone, Copy, Default)]
pub struct Wide;
// SAFETY: a cell is `s << 6 | l`, `l <= 20 < 64`; no fixed cells
unsafe impl Layout for Wide {
    const PLACE: [i32; 3] = [0, 8, 16];
    const HIGH: u32 = 1 << 30;
    #[inline(always)]
    fn end(l: u32) -> u32 {
        1 << 29 | l
    }
    #[inline(always)]
    fn s256(l: u32) -> u32 {
        1 << 26 | l
    }
    const BAD: u32 = 1 << 28;
    const NONE: u32 = 0;
    #[inline(always)]
    fn plain_pointer(d: u32, at: u32) -> u32 {
        1 << 27 | d << 16 | at
    }
    const SWAP: bool = false;
    #[inline(always)]
    fn cell(s: u16, l: u32) -> u16 {
        s << 6 | l as u16
    }
    const STEP: u32 = 64;
    const SYMBOL: u32 = 0xffc0;
    const NO_CELL: u16 = 0xffff;
    const MARKED: bool = false;
    fn special(_: bool, _: u32) -> u16 {
        unreachable!()
    }
    const FIRST_CELL: usize = 0;
    const PAIRS: Option<(usize, usize)> = None;
    const CELLS: usize = 1024;
    const ARRAYS: Option<(i32, bool)> = Some((0, true));
}

/// A lean lane's layout, in a `Tab`. Byte 0 = bits used | symbols << 6, bytes 1 to 3 the symbols from the first up.
///
/// An exceptional entry has byte 0 = 0, byte 1 = 64 - d and the upper half = `w`: the next `d` bits (1 to 10) pick one
/// of the `1 << d` half words from `w` on, counted from the table's first byte. There is always such a cell, so one path
/// serves every exceptional entry: `cell = half[w + (bits << 10 >> byte 1)]`, `bits` being the input with its next bit
/// on top.
///
/// A cell is the low half of a root entry of one symbol, the bits used counted from the code's first bit: byte 0 =
/// bits used (11 to 20) | 1 << 6, byte 1 the symbol. A cell of another kind has no symbol (bit 6 clear), the bits
/// used in byte 0 and its kind in byte 1: 1 the end, 2 symbol 256. The cell 0: no code, or none that fitted.
#[derive(Clone, Copy, Default)]
pub struct Lean;
impl Lean {
    const SUB: u32 = (std::mem::offset_of!(Tab<Lean>, sub) / 2) as u32;
}
// SAFETY: a cell is `s << 8 | 64 | l`, `special` is `kind << 8 | l`; the fixed cells are 0 to 7 of `FIRST_CELL` = 8
unsafe impl Layout for Lean {
    const PLACE: [i32; 3] = [0, 8, 16];
    const HIGH: u32 = 0;
    #[inline(always)]
    fn end(_: u32) -> u32 {
        (Self::SUB + 2) << 16 | 63 << 8
    }
    #[inline(always)]
    fn s256(_: u32) -> u32 {
        (Self::SUB + 4) << 16 | 63 << 8
    }
    // cells 0 and 1 are never written: both 0
    const BAD: u32 = Self::SUB << 16 | 63 << 8;
    const NONE: u32 = Self::BAD;
    #[inline(always)]
    fn plain_pointer(d: u32, at: u32) -> u32 {
        (Self::SUB + Self::FIRST_CELL as u32 + at) << 16 | (64 - d) << 8
    }
    const SWAP: bool = false;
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
        if end { 1 << 8 | l as u16 } else { 2 << 8 | l as u16 }
    }
    const FIRST_CELL: usize = 8;
    const PAIRS: Option<(usize, usize)> = Some((2, 4));
    const CELLS: usize = 1024;
    const ARRAYS: Option<(i32, bool)> = None;
}

/// The layout of `../lanes/src/tree.rs` (`with-lanes` tells whether it still is): as `Lean`, but the symbols from byte 3
/// down (a store with reversed bytes writes them); an exceptional entry's reversed bytes `64 - d | at << 8`, `at` counted from
/// the second level's first cell; and the cells of a code without a symbol: 0 for the end as for no code, symbol 256's
/// bits in byte 1. Cells 0 and 1 stay 0, 2 and 3 are a short 256's.
#[derive(Clone, Copy, Default)]
pub struct Flip;
// SAFETY: a cell is `s << 8 | 64 | l`, `special` has `l` in byte 0; the fixed cells are 0 to 3 of `FIRST_CELL` = 4
unsafe impl Layout for Flip {
    const PLACE: [i32; 3] = [16, 8, 0];
    const HIGH: u32 = 0;
    #[inline(always)]
    fn end(_: u32) -> u32 {
        Self::BAD
    }
    #[inline(always)]
    fn s256(_: u32) -> u32 {
        (63u32 | 2 << 8).swap_bytes()
    }
    const BAD: u32 = 63u32.swap_bytes();
    const NONE: u32 = Self::BAD;
    #[inline(always)]
    fn plain_pointer(d: u32, at: u32) -> u32 {
        64 - d | (Self::FIRST_CELL as u32 + at) << 8
    }
    const SWAP: bool = true;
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
        if end { l as u16 } else { (l << 8 | l) as u16 }
    }
    const BARE: bool = true;
    const FIRST_CELL: usize = 4;
    const PAIRS: Option<(usize, usize)> = Some((0, 2));
    const CELLS: usize = 4352 - SPARE;
    const ARRAYS: Option<(i32, bool)> = Some((-1, false));
}

/// Room between the fields that a check fills and looks at (feature `guard`)
pub const GUARD: usize = if cfg!(feature = "guard") { 64 } else { 0 };
/// What fills it
pub const FILL: u32 = 0xa5a5_a5a5;

/// A table
#[repr(C, align(64))]
pub struct Tab<L: Layout> {
    pub root: [u32; ROOT],
    /// where the builder writes past the root's end
    over: [u32; BLOCK],
    guard0: [u32; GUARD],
    /// `FIRST_CELL` cells of fixed use, then those of long codes (`cells`), then `SPARE`
    pub sub: [u16; 1024 + 8 + SPARE],
    guard1: [u32; GUARD],
    /// the code lengths of symbols 0 to 255; 0 past the alphabet. (The end symbol's and 256's lengths, of a full alphabet, are not here.)
    pub lens: [u8; 256],
    /// The last code of each length, what to take from a code for its place in canonical order, and the symbols in that
    /// order, as the shipped arrays (`Wide` only)
    pub limit: [i32; 24],
    pub base: [i32; 24],
    pub perm: [u16; 272],
    guard2: [u32; GUARD],
    pub cells: u32,
    pub min: u32,
    pub alpha: u32,
    layout: L,
}

impl<L: Layout> Default for Tab<L> {
    fn default() -> Self {
        Tab {
            root: [0; ROOT],
            over: [0; BLOCK],
            guard0: [FILL; GUARD],
            sub: [0; 1024 + 8 + SPARE],
            guard1: [FILL; GUARD],
            lens: [0; 256],
            limit: [0; 24],
            base: [0; 24],
            perm: [0; 272],
            guard2: [FILL; GUARD],
            cells: 0,
            min: 0,
            alpha: 0,
            layout: L::default(),
        }
    }
}

impl<L: Layout> Tab<L> {
    /// Whether nothing was written between the fields
    pub fn sound(&self) -> bool {
        [&self.guard0, &self.guard1, &self.guard2].iter().all(|g| g.iter().all(|&x| x == FILL))
    }

    /// Where the fast builder writes: pointers to the whole table, as the root's is written through past the root's end, into `over`
    pub fn parts(&mut self) -> fast::Parts {
        const { assert!(L::FIRST_CELL + L::CELLS + SPARE <= 1024 + 8 + SPARE) };
        const { assert!(std::mem::offset_of!(Tab<L>, over) == std::mem::offset_of!(Tab<L>, root) + 4 * ROOT) };
        let t: *mut Tab<L> = self;
        // SAFETY: places in `t`, not read or written here
        unsafe {
            fast::Parts {
                root: t.cast::<u8>().add(std::mem::offset_of!(Tab<L>, root)).cast(),
                sub: (&raw mut (*t).sub).cast(),
                lens: (&raw mut (*t).lens).cast(),
                limit: (&raw mut (*t).limit).cast(),
                base: (&raw mut (*t).base).cast(),
                perm: (&raw mut (*t).perm).cast(),
            }
        }
    }
}

pub trait Builder {
    /// `most`: symbols an entry may hold, 1 to 3
    fn build(&mut self, g: usize, lens: &Lens, alpha: usize, most: usize);
    fn root(&self, g: usize) -> &[u32];
}

#[derive(Default)]
struct Shipped([mibz2::cfe::Table; 6]);
impl Builder for Shipped {
    #[inline(never)]
    fn build(&mut self, g: usize, lens: &Lens, alpha: usize, most: usize) {
        self.0[g].build(&lens.0[..alpha], most > 1, most > 2);
    }
    fn root(&self, g: usize) -> &[u32] {
        self.0[g].root()
    }
}

/// `LEVELS`: the narrow levels of the two-symbol table from the suffix tables too, not by halving
struct Fast<L: Layout, const LEVELS: bool>(Box<[Tab<L>; 6]>, fast::Maker);
impl<L: Layout, const LEVELS: bool> Builder for Fast<L, LEVELS> {
    #[inline(never)]
    fn build(&mut self, g: usize, lens: &Lens, alpha: usize, most: usize) {
        self.1.build_by::<L, LEVELS>(&mut self.0[g], lens, alpha, most > 1, most > 2);
    }
    fn root(&self, g: usize) -> &[u32] {
        &self.0[g].root
    }
}

/// `../lanes/src/tree.rs`'s `Tree`, for a price (`with-lanes` checks the real one)
#[repr(C, align(256))]
struct Room {
    root: [u32; ROOT],
    len: [u8; 256],
    sub: [u16; 4356],
    limit: [i32; 24],
    base: [i32; 24],
    perm: [u16; 272],
}
struct Lanes(Vec<Room>, fast::Maker);
impl Builder for Lanes {
    #[inline(never)]
    fn build(&mut self, g: usize, lens: &Lens, alpha: usize, most: usize) {
        let r: *mut Room = &mut self.0[g];
        // SAFETY: a `Room` has what `Parts` asks for: `BLOCK` entries past the root are `len`, and the cells' spare is in `sub`
        unsafe {
            let p = fast::Parts {
                root: r.cast(),
                sub: (&raw mut (*r).sub).cast(),
                lens: (&raw mut (*r).len).cast(),
                limit: (&raw mut (*r).limit).cast(),
                base: (&raw mut (*r).base).cast(),
                perm: (&raw mut (*r).perm).cast(),
            };
            self.1.parts::<Flip>(p, lens, alpha, most > 1, most > 2).expect("a sound set");
        }
    }
    fn root(&self, g: usize) -> &[u32] {
        &self.0[g].root
    }
}

pub fn by_name(n: &str) -> Box<dyn Builder> {
    let maker = || fast::Maker::new().expect("AVX2, BMI1, BMI2 and LZCNT");
    match n {
        "shipped" => Box::new(Shipped::default()),
        "wide" => Box::new(Fast::<Wide, false>(Default::default(), maker())),
        "lean" => Box::new(Fast::<Lean, false>(Default::default(), maker())),
        "flip" => Box::new(Lanes((0..6).map(|_| Room { root: [0; ROOT], len: [0; 256], sub: [0; 4356], limit: [0; 24], base: [0; 24], perm: [0; 272] }).collect(), maker())),
        "levels" => Box::new(Fast::<Wide, true>(Default::default(), maker())),
        _ => panic!("no builder {n}"),
    }
}
