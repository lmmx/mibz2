//! The open kernel: the inverse BWT as the first return to a union of whole LF strips, with
//! one marked row retained (Astra's open-return decoder, #565,
//! `docs/journal/2026-11-18-open-return/`, ported for production by the B5 study, #145
//! CHECKPOINT 7004759994). [`OpenCells`] is the workers' kernel wherever production ran
//! `LazyCells`: the open kernel on the blocks `LazyCells` admits by its record count
//! (`docs/journal/2026-11-19-open-admission.md`) and on the dense band above them within a
//! first-pass cap (`DENSE`, `docs/journal/2026-11-21-open-dense-admission.md`), `LazyCells` as
//! shipped on every other block.
//!
//! **The construction** (`Kernel::construct`, induced and queued, the instance that ships):
//! each byte's maximal runs are split into thin ones (at most `LIMIT` rows, retained) and thick
//! strips (whole LF strips, eliminated). The thick strips and the gaps between them form an
//! interval exchange whose elimination (`endpoint.rs`) gives, for every retained row, the word
//! spelled until the walk next returns to a retained row. Large queued permutations whose
//! codes fit alongside the links store the XOR of each row's neighbors. The emitter reads
//! those cycles from both ends. A short marked cycle is repeated to `n` bytes.
//!
//! **Safety:** all `unsafe` blocks are confined to the B5-verified AVX2 thin-run store
//! (`process_chunk_slot8_avx2`, bounded by `OutQMeta`'s 32-byte guard zone and `out.len() >= 2048`)
//! and `out_tail_tour`'s direct-page speller and bounds-verified chase. The `assert!`s are
//! invariants of the construction for every column, BWT or not: `checks.rs` audits every arrow of
//! every binary column to length 8 and ternary to 5, at every mark and five limits, and the B5
//! tests decode arbitrary columns against the plain inverse. [`OpenCells`] admits only blocks with
//! `0 < n <= 900_000` and `p < n`, the kernel's own entry condition.
use crate::bwt::{InverseBwt, Segmented};
use crate::{runs::Runs, Kernels};

/// A block's construction counts (the journal's; read by the tests and the arrow audit)
#[derive(Default, Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Counts {
    pub open_nodes: usize,
    pub steps: usize,
    pub rules: usize,
    pub n: usize,
    pub runs: usize,
    pub retained: usize,
    pub thick: usize,
    pub bands: usize,
    pub words: usize,
    pub copies: usize,
    pub traced: usize,
    pub thick_area: usize,
    pub unit_work: usize,
    pub longest: usize,
    pub table_bytes: usize,
    /// the elimination contracted its spirals (the width certificate failed)
    pub spirals: bool,
}

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    // 0..255 spells one byte. 256 exits to the retained ranks.
    symbol: u16,
}

/// Absolute source end and destination start each fit in 20 bits (n <= 900,000).
/// The high 24 bits hold the dictionary code.
#[derive(Clone, Copy)]
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    predecessor: Option<u32>,
    spill: outq::Spill,
    tiles: Vec<Tile>,
    directory: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    offsets: Vec<u32>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
    /// the out-tail tour's page list (`out_tail_tour`)
    #[cfg(feature = "out-scratch-flat")]
    tour: out_tail_tour::Arena,
    #[cfg(feature = "split-flatq")]
    flatq: flatq::FlatQ16,
    rle_meta: interval_rle::RleMeta,
    /// The caller's `Kernels::avx2` for this construction (set by `construct_capped`): the
    /// AVX2 elimination (`atlas-elim-bm8`) runs only when it is set and the CPU has AVX2, so
    /// `Kernels::scalar()` gets the scalar elimination
    #[cfg_attr(not(feature = "out-scratch-flat"), allow(dead_code))]
    elim_avx2: bool,
}

// Production records cap a run at 127. Selection is on maximal runs.
fn maximal(records: &[u16], mut visit: impl FnMut(u8, u32, u32)) {
    let mut pos = 0;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        visit(c, pos, width);
        pos += width;
    }
}

// A maximal run of `width` rows from `pos`, classified: thin (kept) or thick. A primary inside
// a thick strip is a retained singleton. The two fragments keep the classification of their
// parent even if they are short.
#[inline(always)]
fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

fn each_run(records: &[u16], p: u32, limit: u32, mut visit: impl FnMut(u8, u32, u32, bool)) {
    maximal(records, |c, pos, width| {
        split(c, pos, width, p, limit, &mut visit)
    });
}

/// The first pass over a block's runs: the queues and the thick strips it writes, and its
/// counts (`512/512` on the shipped path; `FOLD_CHUNK/FOLD_STRIDE` with a 16-rank guard zone
/// under `mtf-fold`)
struct Pass<'a, const CHUNK: usize = { outq::CHUNK }, const STRIDE: usize = { outq::STRIDE }> {
    queues: outq::QueuesOf<'a, CHUNK, STRIDE>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    f: First,
}

impl<const CHUNK: usize, const STRIDE: usize> Pass<'_, CHUNK, STRIDE> {
    /// The first pass on one maximal run of `width` rows of byte `c` from row `pos`: its thin
    /// rows queued (their ranks, as retained rows), its thick strips listed. (`split`'s cases
    /// written out, so that the common two inline into the walk over the records with no call.)
    #[inline(always)]
    fn take<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        self.f.runs += 1;
        if width <= limit {
            self.piece::<QUEUE>(c, pos, width, true, p);
            return;
        }
        if p.wrapping_sub(pos) >= width {
            self.piece::<QUEUE>(c, pos, width, false, p);
        } else {
            self.take_marked::<QUEUE>(c, pos, width, p, limit);
        }
    }

    /// Research only (`fused-interval-cut`): `take` with the kept set restricted to the rows
    /// `[lo, hi)`. The run is split at `lo` and `hi`; a piece outside is a thick strip whatever
    /// its width, a piece inside is retained when at most `limit` rows wide, and the marked row
    /// is a retained singleton inside any thick piece. With `[lo, hi) = [0, n)` this is `take`.
    #[cfg(feature = "ideal-construction")]
    #[allow(clippy::too_many_arguments)]
    fn take_in<const QUEUE: bool>(
        &mut self,
        c: u8,
        pos: u32,
        width: u32,
        p: u32,
        limit: u32,
        lo: u32,
        hi: u32,
    ) {
        self.f.runs += 1;
        let end = pos + width;
        let mut x = pos;
        for cut in [lo, hi] {
            if x < cut && cut < end {
                self.take_piece::<QUEUE>(c, x, cut - x, p, limit, lo <= x && x < hi);
                x = cut;
            }
        }
        self.take_piece::<QUEUE>(c, x, end - x, p, limit, lo <= x && x < hi);
    }

    #[cfg(feature = "ideal-construction")]
    fn take_piece<const QUEUE: bool>(
        &mut self,
        c: u8,
        x: u32,
        w: u32,
        p: u32,
        limit: u32,
        inside: bool,
    ) {
        if inside && w <= limit {
            self.piece::<QUEUE>(c, x, w, true, p);
        } else if p.wrapping_sub(x) >= w {
            self.piece::<QUEUE>(c, x, w, false, p);
        } else {
            if x < p {
                self.piece::<QUEUE>(c, x, p - x, false, p);
            }
            self.piece::<QUEUE>(c, p, 1, true, p);
            if p + 1 < x + w {
                self.piece::<QUEUE>(c, p + 1, x + w - p - 1, false, p);
            }
        }
    }

    /// `take` on the thick run holding the marked row
    #[cold]
    #[inline(never)]
    fn take_marked<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        split(c, pos, width, p, limit, |c, x, w, keep| {
            self.piece::<QUEUE>(c, x, w, keep, p)
        });
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    /// One piece of a run: retained (`keep`) or a thick strip
    #[inline(always)]
    fn piece<const QUEUE: bool>(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            if QUEUE {
                self.queues.push(a, f.m, w, &f.thin);
            }
            f.thin[a] += w;
            f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let f = &self.f;
                #[cfg(feature = "retained-ranks")]
                let to_field = f.thin[a];
                #[cfg(not(feature = "retained-ranks"))]
                let to_field = f.thin[a] + f.thick_rows[a];
                self.edges[at..at + 3].copy_from_slice(&[x, to_field, (w << 8) | u32::from(c)]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }
}

/// The construction's first pass as it goes, run by run: each byte's rows, retained rows and
/// thick strips, the retained rows so far, the marked row's rank, and the maximal runs
#[derive(Clone, Copy)]
struct First {
    thick_rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    m: u32,
    mark: u32,
    mark_byte: u8,
    runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            mark_byte: 0,
            runs: 0,
        }
    }
}

struct StripState<'a> {
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    thick: [u32; 256],
    thick_rows: [u32; 256],
    mark: u32,
    mark_byte: u8,
    merged: usize,
}

impl StripState<'_> {
    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn push_strip(&mut self, c: u8, x: u32, w: u32, thin_a: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                self.grow_edges(at);
            }
            #[cfg(feature = "retained-ranks")]
            let to_field = thin_a;
            #[cfg(not(feature = "retained-ranks"))]
            let to_field = thin_a + self.thick_rows[a];
            self.edges[at..at + 3].copy_from_slice(&[x, to_field, (w << 8) | u32::from(c)]);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
    }
}

/// Outlined thick-run handler (`w > LIMIT`, ~5% of runs): merges any `CAP = 127` continuation
/// records of the same byte, appends the strip (splitting around `p` if present), and returns
/// updated `(i, m, pos)` so the hot thin-run loop keeps zero thick-path state live in registers.
///
/// Always checks `p` rather than inheriting `NO_MARK`, because merging `127`-records can extend
/// past the current `BATCH` end `end_i` and reach `p`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
            st.merged += 1;
        }
    }
    let thin_a = meta.thin_of(slots, a);
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        meta.push_slow(out, slots, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = meta.thin_of(slots, a);
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
        }
    }
    (i, m, pos + width)
}

/// Whether no two adjacent records share a byte unless the first has width 127, the `CAP` at
/// which `runs::front` splits a long run: the precondition of `construct_first_slot8`, whose thin
/// records never merge with their successors (`take_thick` merges only after a 127). Every
/// block whose `seq_to_unseq` entries reached by its symbols are distinct satisfies it; any
/// other record list (a malformed or synthetic block) takes the generic first pass. One
/// branch-free pass over the records, which the first pass reads next.
fn records_injective(records: &[u16]) -> bool {
    let mut bad = false;
    for (&a, &b) in records.iter().zip(&records[records.len().min(1)..]) {
        bad |= ((a ^ b) < 0x100) & ((a & 0xFF) != 127);
    }
    !bad
}

/// Zero-spill safe-Rust hot loop over one batch of injective run records (`w <= LIMIT` never merges).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

/// AVX2-accelerated hot loop over one batch of injective run records: emits one 256-bit
/// `vpbroadcastw + vpaddw + vmovdqu` 32B store per thin run with zero per-run bounds checks.
///
/// # Safety (B5)
/// - Caller verified AVX2 (`k.avx2`) and `2 * outq::STRIDE <= out.len() <= (u32::MAX - 64) as usize`.
/// - `OutQMeta` maintains that for every `a in 0..256`, either `slots[a] == Slot8 { cur: 0, end: 0 }`
///   (so `cur + 32 == 32 <= 2 * outq::STRIDE <= out.len()`) or `slots[a].cur <= slots[a].end <= out.len() - 32`
///   because `CHUNK + 16 <= STRIDE` (32-byte guard zone at the end of every in-`out` chunk).
/// - Because `w <= LIMIT == 16`, `s.cur + (w << 1)` cannot overflow `u32`, and `next_cur <= s.end`
///   implies `s.cur as usize + 32 <= out.len()`.
#[cfg(all(
    feature = "out-scratch-flat",
    any(target_arch = "x86", target_arch = "x86_64")
))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn process_chunk_slot8_avx2<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86 as arch;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64 as arch;

    debug_assert!(out.len() >= 2 * outq::STRIDE && out.len() <= (u32::MAX - 64) as usize);
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
            }
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                debug_assert!(cur + 32 <= out.len());
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(out.as_mut_ptr().add(cur) as *mut arch::__m256i, v);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

const PAGE: usize = 64;
const TERMINAL: u16 = 256;

impl Kernel {
    /// The induced construction (not the redesigned one): with `compact-flat`, the compact
    /// flat spelling, falling back exactly to the shipped construction when its tape overflows
    /// (before anything is written); otherwise the shipped construction
    #[inline]
    fn induced_shipped(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        #[cfg(feature = "out-scratch-flat")] tail: &mut [u8],
    ) -> [usize; 256] {
        // `out-scratch-flat` spells on the dead tail of the block's output and falls back
        // inside itself (`induced_inline_short`), so it never returns to the cases below
        #[cfg(feature = "out-scratch-flat")]
        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);
        #[cfg(all(feature = "compact-flat", not(feature = "out-scratch-flat")))]
        if let Some(cursors) = self.induced_flat(ns, n, thin, stats) {
            return cursors;
        }
        #[cfg(not(feature = "out-scratch-flat"))]
        self.induced(ns, n, thin, stats)
    }

    // Trace the leftmost uncovered row of an interval in f(S). Its least
    // right slack is the entire bundle certified by this itinerary.
    fn trace(&mut self, mut x0: u32, end: u32, c: u8, k: &mut u32, stats: &mut Counts) {
        while x0 < end {
            let mut width = end - x0;
            let mut x = x0;
            let start = self.spelling.len();
            let exit = loop {
                let mut q = self.directory[x as usize / PAGE] as usize;
                while x >= self.tiles[q].end {
                    q += 1;
                }
                let t = self.tiles[q];
                width = width.min(t.end - x);
                x = x.wrapping_add(t.delta);
                if t.symbol == TERMINAL {
                    break x;
                }
                self.spelling.push(t.symbol as u8);
            };
            let height = self.spelling.len() - start;
            let code = if height == 0 {
                u32::from(c)
            } else {
                stats.words += 1;
                stats.copies += width as usize;
                stats.traced += height;
                stats.thick_area += width as usize * height;
                stats.unit_work += usize::from(width == 1) * height;
                stats.longest = stats.longest.max(height);
                self.spelling[start..].reverse();
                self.spelling.push(c);
                self.offsets.push(self.spelling.len() as u32);
                254 + self.offsets.len() as u32
            };
            self.bands.push(Band::new(*k + width, exit, code));
            *k += width;
            x0 += width;
        }
    }

    /// The first pass's state, emptied for a block, its queues in `out` (`outq.rs`) for at
    /// most `limit` retained rows
    fn begin<'a>(&'a mut self, out: &'a mut [u8], limit: u32, cap_strips: usize) -> Pass<'a> {
        Pass {
            queues: outq::Queues::new(out, &mut self.spill, limit),
            edges: &mut self.edges,
            ns: 0,
            cap_strips,
            f: First::default(),
        }
    }

    /// Research only (`mtf-fold`): first pass using `OutQ16`'s guarded chunk (`FOLD_CHUNK` /
    /// `FOLD_STRIDE`)
    #[cfg(feature = "mtf-fold")]
    fn begin_folded<'a>(
        &'a mut self,
        out: &'a mut [u8],
        limit: u32,
        cap_strips: usize,
    ) -> Pass<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }> {
        Pass {
            queues: outq::QueuesOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                out,
                &mut self.spill,
                limit,
            ),
            edges: &mut self.edges,
            ns: 0,
            cap_strips,
            f: First::default(),
        }
    }

    #[cfg(test)]
    fn construct<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (Counts, u32, u32) {
        self.construct_capped::<INDUCE, QUEUE>(records, false, n, p, limit, Cap::NONE, out, false)
            .expect("no cap")
    }

    /// `construct`, or `None` once the first pass finds the block past `cap` (its retained
    /// rows or its thick strips): nothing after the first pass is done, and `out` holds
    /// nothing of the block's
    #[allow(clippy::too_many_arguments)]
    fn construct_capped<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        avx2: bool,
    ) -> Option<(Counts, u32, u32)> {
        self.elim_avx2 = avx2;
        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)
        } else {
            let mut pass = self.begin(&mut out[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<QUEUE>(c, pos, width, p, limit)
            });
            let ns = pass.ns;
            let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
            #[cfg(test)]
            {
                self.spill.taken = pass.queues.chunks();
            }
            (f, ns, heads, over)
        };
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        #[cfg(feature = "out-scratch-flat")]
        let queues = &mut out[..];
        #[cfg(not(feature = "out-scratch-flat"))]
        let queues = &out[..];
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))
    }

    /// Copy the front's strips to where `construct_ranks` reads them, and size the links' storage
    /// for the block. How many strips there are, or `None` where they need wide links.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn seat_strips(&mut self, r: &crate::runs::ranks::Ranks) -> Option<usize> {
        let ns = r.strips.len() / 3;
        if self.wide(ns) {
            return None;
        }
        let need = (5 * ns + 4 * Self::nodes_most(ns)).max(r.m as usize);
        if self.edges.len() < need {
            // A slightly bigger successive block need not double the
            // retained arena. Keep geometric growth past 64K words.
            let cap = self.edges.capacity();
            if cap >= 65_536 && need > cap {
                let target = need.max(cap + cap / 8);
                self.edges.reserve_exact(target - self.edges.len());
            }
            self.edges.resize(need, 0);
        }
        if !self.rle_meta.enabled {
            self.edges[..3 * ns].copy_from_slice(&r.strips);
        }
        Some(ns)
    }

    /// `front-ranks`: a Program's construction where the front has queued the ranks in
    /// `queues` and `seat_strips` has copied its `ns` strips. The words are first spelled in
    /// `tape`, which is free after. `None` where any step declines.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[inline(never)]
    fn construct_ranks<Q: outq::Chunks + ?Sized>(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        ns: usize,
        queues: &Q,
        tape: &mut [u8],
        avx2: bool,
    ) -> Option<(Counts, u32, u32)> {
        let (m, n) = (r.m, r.n);
        let heads = r.queues.heads.as_ref()?;
        self.elim_avx2 = avx2;
        let mut stats = Counts {
            n,
            runs: r.runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        self.tiles.clear();
        self.bands.clear();
        self.spelling.clear();
        self.spelling.reserve(48 * 1024);
        self.offsets.clear();
        self.extra.clear();
        self.predecessor = None;
        self.rle_meta.first = starts(r.rows.0);
        let cursors = if self.rle_meta.enabled {
            self.induced_position_edges(
                &r.strips, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, tape,
            )?
        } else {
            self.induced_rank_edges(ns, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, tape)?
        };
        kernel_hit!(RankBuilt);
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        if self.lens.len() - 1 > (u32::MAX >> bits) as usize
            || !lanes::fits(false, self.lens.len(), m, bits)
        {
            return None;
        }
        stats.table_bytes = 4 * m as usize;
        self.rle_meta.enabled = false;
        wire_fwd_edges::<CHUNK, STRIDE, _>(
            queues,
            &r.queues.spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            false,
            &mut self.edges,
            &mut self.extra,
            &mut self.rle_meta,
        );
        Some((stats, r.mark, bits))
    }

    /// `settled-ranks`: `InverseBwt::invert_ranks`
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn run_ranks(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &mut [u8],
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        settle: bool,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        let n = r.n;
        self.rle_meta.reset();
        let ns = self.seat_strips(r)?;
        // (past the chunks the queues used, their buffer is free)
        let used = r.queues.heads.as_ref()?.free_offset(STRIDE);
        let (queues, tape) = queues.split_at_mut(used);
        let (mut stats, mut mark, mut bits) =
            self.construct_ranks(r, ns, &*queues, tape, k.avx2)?;
        #[cfg(test)]
        crate::settled_ranks_test::count(0);
        let mut out = take(n);
        // the walk's buffer: `n` bytes and its copies' 16
        out.resize(n + INLINE, 0);
        if settle {
            match self.tour.try_walk_settle(
                &mut self.edges[..stats.retained],
                self.predecessor.is_none() && self.extra.is_empty(),
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                &mut out,
                rle_runs,
                k,
            ) {
                out_tail_tour::SettleOutcome::Finished(crc) => return Some((out, Some(crc))),
                out_tail_tour::SettleOutcome::NotApplied => {}
                // The walk gave up part way (an unfinished run at the end, or RLE1 more than doubling
                // the block) with the table spent. The queues are untouched: the same table is
                // built again, for the plain walk.
                out_tail_tour::SettleOutcome::RetryFromRuns => {
                    self.seat_strips(r).expect("seated once");
                    (stats, mark, bits) = self
                        .construct_ranks(r, ns, &*queues, tape, k.avx2)
                        .expect("built once from the same queues");
                    #[cfg(test)]
                    crate::settled_ranks_test::count(1);
                }
            }
        }
        self.walk(n, stats.retained, mark, bits, &mut out);
        Some((out, None))
    }

    /// Like `run_ranks` with `settle = true`, but releases `queues` via `release_queues` as soon
    /// as `construct_ranks` finishes (before borrowing `out` or running `try_walk_settle`), so a
    /// worker never holds both `queues` (`1.36 MiB`) and `out` (`~900 KiB`) simultaneously.
    /// Returns `None` on `NotApplied` or `RetryFromRuns` so the caller can fall back cleanly from
    /// the immutable input segment without re-reading `queues`.
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    fn run_ranks_release(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &mut Option<Vec<u8>>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        release_queues: impl FnOnce(Vec<u8>),
        take: &mut dyn FnMut(usize) -> Vec<u8>,
        recycle_out: impl FnOnce(Vec<u8>),
    ) -> Option<(Vec<u8>, u32)> {
        let n = r.n;
        self.rle_meta.reset();
        let ns = self.seat_strips(r)?;
        let used = r.queues.heads.as_ref()?.free_offset(STRIDE);
        let (stats, mark, bits) = {
            let q = queues.as_mut()?;
            let (q_slice, tape) = q.split_at_mut(used);
            self.construct_ranks(r, ns, &*q_slice, tape, k.avx2)?
        };
        if let Some(q) = queues.take() {
            release_queues(q);
        }
        let mut out = take(n);
        out.resize(n + INLINE, 0);
        match self.tour.try_walk_settle(
            &mut self.edges[..stats.retained],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            &mut out,
            rle_runs,
            k,
        ) {
            out_tail_tour::SettleOutcome::Finished(crc) => Some((out, crc)),
            out_tail_tour::SettleOutcome::NotApplied
            | out_tail_tour::SettleOutcome::RetryFromRuns => {
                recycle_out(out);
                None
            }
        }
    }

    /// Safe `front-ranks` variant of `run_ranks` taking an explicit `words` scratch slice
    /// (`WORDS = (1 << 19) + 32`), keeping `queues` immutable and leaving `b.syms` untouched
    /// if the constructor declines.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    fn run_ranks_with_words(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &[u8],
        words: &mut [u8],
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        settle: bool,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        let n = r.n;
        self.rle_meta.reset();
        let ns = self.seat_strips(r)?;
        let (mut stats, mut mark, mut bits) = self.construct_ranks(r, ns, queues, words, k.avx2)?;
        let mut out = take(n);
        out.resize(n + INLINE, 0);
        if settle {
            match self.tour.try_walk_settle(
                &mut self.edges[..stats.retained],
                self.predecessor.is_none() && self.extra.is_empty(),
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                &mut out,
                rle_runs,
                k,
            ) {
                out_tail_tour::SettleOutcome::Finished(crc) => return Some((out, Some(crc))),
                out_tail_tour::SettleOutcome::NotApplied => {}
                out_tail_tour::SettleOutcome::RetryFromRuns => {
                    self.seat_strips(r).expect("seated once");
                    (stats, mark, bits) = self
                        .construct_ranks(r, ns, queues, words, k.avx2)
                        .expect("built once from the same queues");
                }
            }
        }
        self.walk(n, stats.retained, mark, bits, &mut out);
        Some((out, None))
    }

    /// Research only (`ideal-construction`, `fused-interval-cut`): `construct_capped` with the
    /// kept set restricted to the rows `[lo, hi)` (`Pass::take_in`), on the generic first pass
    /// and with no cap; everything after the first pass is the shipped construction
    #[cfg(feature = "ideal-construction")]
    #[allow(clippy::too_many_arguments)]
    fn construct_in<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        lo: u32,
        hi: u32,
        out: &mut [u8],
    ) -> Option<(Counts, u32, u32)> {
        let cap = Cap::NONE;
        let mut pass = self.begin(out, cap.m, cap.strips);
        maximal(records, |c, pos, width| {
            pass.take_in::<QUEUE>(c, pos, width, p, limit, lo, hi)
        });
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if over {
            return None;
        }
        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, out, &heads))
    }

    /// Fast first pass for injective `Runs` (`limit == LIMIT`, `QUEUE == true`):
    /// packed 8-byte `Slot8 { cur, end }`, split-borrowed `OutQMeta` with lazy `thin[a]`
    /// derivation (zero per-thin-run `thin[a] += w` RMW), 256-record batch-hoisted `NO_MARK`
    /// and `NO_EPOCH` checks, outlined `#[cold] take_thick`, and optional AVX2 32B iota stores.
    #[inline(never)]
    fn construct_first_slot8(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
        avx2: bool,
    ) -> (First, usize, outq::Heads, bool) {
        const BATCH: usize = 256;
        let mut slots = [outq::Slot8::default(); 256];
        let mut meta = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            &mut self.spill,
            cap.m,
        );
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        #[cfg(all(
            feature = "out-scratch-flat",
            any(target_arch = "x86", target_arch = "x86_64")
        ))]
        let use_avx2 =
            avx2 && out.len() >= 2 * outq::STRIDE && out.len() <= (u32::MAX - 64) as usize;
        #[cfg(not(all(
            feature = "out-scratch-flat",
            any(target_arch = "x86", target_arch = "x86_64")
        )))]
        let _ = avx2;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            #[cfg(all(
                feature = "out-scratch-flat",
                any(target_arch = "x86", target_arch = "x86_64")
            ))]
            if use_avx2 {
                // SAFETY: `use_avx2` verified `k.avx2` and `2 * STRIDE <= out.len() <= u32::MAX - 64`.
                (i, m, pos) = unsafe {
                    match (no_mark, no_epoch) {
                        (true, true) => process_chunk_slot8_avx2::<true, true>(
                            records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                        ),
                        (true, false) => process_chunk_slot8_avx2::<true, false>(
                            records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                        ),
                        (false, true) => process_chunk_slot8_avx2::<false, true>(
                            records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                        ),
                        (false, false) => process_chunk_slot8_avx2::<false, false>(
                            records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                        ),
                    }
                };
                continue;
            }
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => process_chunk_slot8::<true, true>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (true, false) => process_chunk_slot8::<true, false>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, true) => process_chunk_slot8::<false, true>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, false) => process_chunk_slot8::<false, false>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
            };
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over();
        #[cfg(test)]
        let taken = meta.chunks();
        #[cfg(test)]
        {
            self.spill.taken = taken;
        }
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        (f, st.ns, heads, over)
    }

    /// The construction after its first pass `f` (`records` read again only without `QUEUE`;
    /// with it, the queues in `out` from `heads`)
    #[allow(clippy::too_many_arguments)]
    fn finish<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        #[cfg(not(feature = "out-scratch-flat"))] out: &[u8],
        #[cfg(feature = "out-scratch-flat")] out: &mut [u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        self.finish_with::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }>(
            f, ns, records, n, p, limit, out, heads,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_with<
        const INDUCE: bool,
        const QUEUE: bool,
        const CHUNK: usize,
        const STRIDE: usize,
    >(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        #[cfg(not(feature = "out-scratch-flat"))] out: &[u8],
        #[cfg(feature = "out-scratch-flat")] out: &mut [u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs,
        } = *f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        stats.retained = m as usize;
        stats.thick = ns;
        #[cfg(feature = "a6b-endpoint-redesign")]
        let use_redesign = INDUCE && !self.wide(ns);
        #[cfg(not(feature = "a6b-endpoint-redesign"))]
        let use_redesign = false;
        #[cfg(feature = "retained-ranks")]
        let try_rank = INDUCE
            && !use_redesign
            && !self.wide(ns)
            && (cfg!(feature = "program-ranks") || !self.rle_meta.enabled);
        if INDUCE {
            kernel_hit!(OpenConstruct);
            if self.rle_meta.enabled && !cfg!(feature = "program-ranks") {
                kernel_hit!(RankSkipProgram);
            } else if self.wide(ns) {
                kernel_hit!(RankSkipWide);
            }
        }
        let need = if INDUCE {
            let base = self.arena_words(ns, m as usize);
            #[cfg(feature = "retained-ranks")]
            let base = if try_rank {
                base.max(5 * ns + 4 * Self::nodes_most(ns))
            } else {
                base
            };
            base
        } else {
            4 * ns
        };
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        self.tiles.clear();
        self.bands.clear();
        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        self.offsets.clear();
        if !INDUCE {
            self.offsets.push(0);
        }
        // every block starts from clean metadata, whichever induction route (including the
        // redesign, which collects none) runs: a stale `valid` must never reach `edited_length`
        self.rle_meta.reset();
        #[cfg(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire"))]
        let mut fused_bands: Option<usize> = None;
        #[cfg(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire"))]
        let try_fused =
            INDUCE && QUEUE && !use_redesign && !self.rle_meta.enabled && !self.wide(ns) && {
                #[cfg(test)]
                {
                    self.endpoint.clobber == endpoint::Clobber::None
                }
                #[cfg(not(test))]
                {
                    true
                }
            };

        #[cfg(all(
            feature = "out-scratch-flat",
            feature = "atlas-fused-seal-wire",
            feature = "retained-ranks"
        ))]
        let fused_rank_res = if try_rank && try_fused {
            let free_off = heads.free_offset(STRIDE);
            let (queues_out, scratch_out) = out.split_at_mut(free_off);
            self.induced_out_scratch_flat_fused::<CHUNK, STRIDE>(
                ns,
                n,
                m,
                &thin,
                Some(&thick),
                &mut stats,
                queues_out,
                heads,
                scratch_out,
            )
            .map(|(c, fb)| {
                fused_bands = fb;
                c
            })
        } else {
            None
        };
        #[cfg(not(all(
            feature = "out-scratch-flat",
            feature = "atlas-fused-seal-wire",
            feature = "retained-ranks"
        )))]
        let fused_rank_res: Option<[usize; 256]> = None;

        #[cfg(feature = "retained-ranks")]
        let rank_cursors = if fused_rank_res.is_none() && try_rank {
            if cfg!(feature = "program-ranks") && self.rle_meta.enabled {
                self.rle_meta.first = starts(all);
            }
            self.induced_rank_edges(
                ns,
                n,
                m,
                &thin,
                &thick,
                &mut stats,
                &mut out[heads.free_offset(STRIDE)..],
            )
        } else {
            None
        };
        #[cfg(not(feature = "retained-ranks"))]
        let rank_cursors: Option<[usize; 256]> = None;

        #[cfg_attr(not(feature = "a6b-endpoint-redesign"), allow(unused_mut))]
        let (first, mut write) = if fused_rank_res.is_some() || rank_cursors.is_some() {
            ([0u32; 256], [0u32; 256])
        } else {
            let first = starts(all);
            let mut write = starts(thick);
            #[cfg(feature = "retained-ranks")]
            if use_redesign {
                let mut thick_seen = [0u32; 256];
                let strips_raw = &mut self.edges[..3 * ns];
                for sw in strips_raw.chunks_exact_mut(3) {
                    let a = (sw[2] & 0xFF) as usize;
                    let width = sw[2] >> 8;
                    sw[1] += thick_seen[a];
                    thick_seen[a] += width;
                }
            }
            if !use_redesign {
                #[cfg(feature = "retained-ranks")]
                let mut thick_seen = [0u32; 256];
                let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
                let image_order = &mut rest_edges[..ns];
                let (mut last_x, mut retained_x) = (0, 0u32);
                for i in 0..ns {
                    let sw = &mut strips_raw[3 * i..3 * i + 3];
                    let byte = (sw[2] & 0xFF) as u8;
                    let width = sw[2] >> 8;
                    let from = sw[0];
                    let a = usize::from(byte);
                    #[cfg(feature = "retained-ranks")]
                    {
                        sw[1] += first[a] + thick_seen[a];
                        thick_seen[a] += width;
                    }
                    #[cfg(not(feature = "retained-ranks"))]
                    {
                        sw[1] += first[a];
                    }
                    let to = sw[1];
                    image_order[write[a] as usize] = i as u32;
                    write[a] += 1;
                    if !INDUCE {
                        if from > last_x {
                            self.tiles.push(Tile {
                                end: from,
                                delta: retained_x.wrapping_sub(last_x),
                                symbol: TERMINAL,
                            });
                            retained_x += from - last_x;
                        }
                        last_x = from + width;
                        self.tiles.push(Tile {
                            end: last_x,
                            delta: to.wrapping_sub(from),
                            symbol: byte.into(),
                        });
                    }
                }
                if !INDUCE {
                    if last_x < n {
                        self.tiles.push(Tile {
                            end: n,
                            delta: retained_x.wrapping_sub(last_x),
                            symbol: TERMINAL,
                        });
                    }
                    self.directory.clear();
                    let mut ti = 0;
                    for x in (0..n).step_by(PAGE) {
                        while self.tiles[ti].end <= x {
                            ti += 1;
                        }
                        self.directory.push(ti as u32);
                    }
                }
            }
            if self.rle_meta.enabled {
                self.rle_meta.first = first;
            }
            (first, write)
        };
        let mut cursors = if INDUCE {
            #[cfg(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire"))]
            let pre_cursors = if let Some(c) = fused_rank_res {
                Some(c)
            } else if let Some(c) = rank_cursors {
                Some(c)
            } else if try_fused {
                let free_off = heads.free_offset(STRIDE);
                let (queues_out, scratch_out) = out.split_at_mut(free_off);
                self.induced_out_scratch_flat_fused::<CHUNK, STRIDE>(
                    ns,
                    n,
                    m,
                    &thin,
                    #[cfg(feature = "retained-ranks")]
                    None,
                    &mut stats,
                    queues_out,
                    heads,
                    scratch_out,
                )
                .map(|(c, fb)| {
                    fused_bands = fb;
                    c
                })
            } else {
                None
            };
            #[cfg(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire"))]
            if let Some(c) = pre_cursors {
                c
            } else {
                #[cfg(feature = "retained-ranks")]
                if try_rank {
                    self.induced_inline_short(ns, n, &thin, &mut stats)
                } else {
                    #[cfg(feature = "a6b-endpoint-redesign")]
                    if use_redesign {
                        self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
                    } else {
                        self.induced_shipped(
                            ns,
                            n,
                            &thin,
                            &mut stats,
                            &mut out[heads.free_offset(STRIDE)..],
                        )
                    }
                    #[cfg(not(feature = "a6b-endpoint-redesign"))]
                    self.induced_shipped(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        &mut out[heads.free_offset(STRIDE)..],
                    )
                }
                #[cfg(not(feature = "retained-ranks"))]
                {
                    #[cfg(feature = "a6b-endpoint-redesign")]
                    if use_redesign {
                        self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
                    } else {
                        self.induced_shipped(
                            ns,
                            n,
                            &thin,
                            &mut stats,
                            &mut out[heads.free_offset(STRIDE)..],
                        )
                    }
                    #[cfg(not(feature = "a6b-endpoint-redesign"))]
                    self.induced_shipped(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        &mut out[heads.free_offset(STRIDE)..],
                    )
                }
            }
            #[cfg(not(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire")))]
            {
                #[cfg(feature = "retained-ranks")]
                if let Some(c) = rank_cursors {
                    kernel_hit!(RankBuilt);
                    c
                } else if try_rank {
                    kernel_hit!(RankFallback);
                    self.induced_inline_short(ns, n, &thin, &mut stats)
                } else {
                    #[cfg(feature = "a6b-endpoint-redesign")]
                    if use_redesign {
                        self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
                    } else {
                        self.induced_shipped(
                            ns,
                            n,
                            &thin,
                            &mut stats,
                            #[cfg(feature = "out-scratch-flat")]
                            &mut out[heads.free_offset(STRIDE)..],
                        )
                    }
                    #[cfg(not(feature = "a6b-endpoint-redesign"))]
                    self.induced_shipped(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        #[cfg(feature = "out-scratch-flat")]
                        &mut out[heads.free_offset(STRIDE)..],
                    )
                }
                #[cfg(not(feature = "retained-ranks"))]
                {
                    #[cfg(feature = "a6b-endpoint-redesign")]
                    if use_redesign {
                        self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
                    } else {
                        self.induced_shipped(
                            ns,
                            n,
                            &thin,
                            &mut stats,
                            #[cfg(feature = "out-scratch-flat")]
                            &mut out[heads.free_offset(STRIDE)..],
                        )
                    }
                    #[cfg(not(feature = "a6b-endpoint-redesign"))]
                    self.induced_shipped(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        #[cfg(feature = "out-scratch-flat")]
                        &mut out[heads.free_offset(STRIDE)..],
                    )
                }
            }
        } else {
            let mut cursors = [0usize; 256];
            let (mut k, mut si) = (0, 0);
            for a in 0..256 {
                cursors[a] = self.bands.len();
                let mut x = first[a];
                while si < write[a] as usize {
                    let i = self.edges[3 * ns + si] as usize;
                    let s = Strip::unpack(&self.edges[3 * i..3 * i + 3]);
                    self.trace(x, s.to, a as u8, &mut k, &mut stats);
                    x = s.to + s.width;
                    si += 1;
                }
                self.trace(x, first[a] + all[a], a as u8, &mut k, &mut stats);
            }
            assert_eq!(k, m);
            inline_words(
                &self.spelling,
                &self.offsets,
                &mut self.inline16,
                &mut self.lens,
            );
            cursors
        };
        stats.bands = self.bands.len();
        #[cfg(all(feature = "out-scratch-flat", feature = "atlas-fused-seal-wire"))]
        if let Some(nbands) = fused_bands {
            stats.bands = nbands;
            self.extra.clear();
            stats.table_bytes = 4 * m as usize;
            self.predecessor = None;
            let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
            return (stats, mark, bits);
        }
        // the image order and the arena are dead from here: `edges` is written over them
        #[cfg(test)]
        if self.endpoint.clobber == endpoint::Clobber::AllBeforeWire {
            self.edges.fill(0xA5A5_A5A5);
        }
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        // (the memory diet) `edges` keeps its length: its rows from `m` are stale, and its
        // first `m` are all written below (the bands partition the retained ranks)
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        // Default open walk: a block the bounded-slab four-lane walk takes keeps forward links
        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if QUEUE && !wide && m >= 65_536 && xor {
            self.predecessor = Some(wire_xor_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                m as usize,
                mark,
                mark_byte,
                bits,
                &mut self.edges,
            ));
        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE, _>(
                #[cfg(feature = "out-scratch-flat")]
                &*out,
                #[cfg(not(feature = "out-scratch-flat"))]
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
                &mut self.rle_meta,
            );
        } else {
            let mut stream = starts(thin);
            let mut j = 0;
            each_run(records, p, limit, |c, _, w, keep| {
                if !keep {
                    return;
                }
                let a = usize::from(c);
                let mut z = stream[a];
                let end = z + w;
                while z < end {
                    let ci = cursors[a];
                    let b = self.bands[ci];
                    let bend = b.end();
                    let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                    let span = (end.min(bend) - z) as usize;
                    let dest = (b.dst() + (z - bstart)) as usize;
                    let bcode = b.code();
                    let pack = if wide { 0 } else { bcode << bits };
                    if wide {
                        self.extra[dest..dest + span].fill(bcode);
                    }
                    let mut value = pack | j;
                    for e in &mut self.edges[dest..dest + span] {
                        *e = value;
                        value = value.wrapping_add(1);
                    }
                    j += span as u32;
                    z += span as u32;
                    cursors[a] += usize::from(z == bend);
                }
                stream[a] = end;
            });
        }
        (stats, mark, bits)
    }

    #[cfg(test)]
    pub fn run<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> Counts {
        self.try_run::<INDUCE, QUEUE>(records, n, p, limit, Cap::NONE, out)
            .expect("no cap")
    }

    /// `run`, or `None` (and `out` left to the caller) if the block is past `cap`
    #[cfg(test)]
    pub(crate) fn try_run<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<Counts> {
        self.try_run_with::<INDUCE, QUEUE>(records, false, n, p, limit, cap, out, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_with<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        avx2: bool,
    ) -> Option<Counts> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        #[cfg(feature = "ideal-construction")]
        {
            use crate::ideal::{construction as ic, Mode};
            if ic::mode() == Mode::Replay {
                std::hint::black_box(records);
                if let Some(idx) = crate::ideal::current_block() {
                    match ic::with_built(idx, n as u32, |b| {
                        let m = b.m as usize;
                        debug_assert_eq!(b.edges.len(), m);
                        if b.predecessor.is_none()
                            && lanes::fits(!b.extra.is_empty(), b.lens.len(), b.m, b.bits)
                        {
                            let t_copy = std::time::Instant::now();
                            if self.edges.len() < m {
                                self.edges.reserve_exact(m - self.edges.len());
                                self.edges.resize(m, 0);
                            }
                            self.edges[..m].copy_from_slice(&b.edges[..m]);
                            let copy_ns = t_copy.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                            let t_walk = std::time::Instant::now();
                            lanes::walk(
                                &mut self.edges[..m],
                                &b.spelling,
                                &b.inline16,
                                &b.lens,
                                n,
                                b.mark,
                                b.bits,
                                &mut self.lanes,
                                out,
                            );
                            let walk_ns = t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                            ic::record_replay_lanes(
                                copy_ns,
                                (m * std::mem::size_of::<u32>()) as u64,
                                walk_ns,
                            );
                        } else {
                            let t_walk = std::time::Instant::now();
                            walk_slices(
                                b.predecessor,
                                &b.edges,
                                &b.extra,
                                &b.spelling,
                                &b.inline16,
                                &b.lens,
                                n,
                                b.mark,
                                b.bits,
                                out,
                            );
                            let walk_ns = t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                            ic::record_replay_fallback(walk_ns);
                        }
                        Counts {
                            n,
                            retained: m,
                            ..Counts::default()
                        }
                    }) {
                        ic::Replay::Built(stats) => return Some(stats),
                        ic::Replay::Refused => return None,
                        ic::Replay::Miss => {}
                    }
                }
            }
        }
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out, avx2,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)
    }

    #[cfg(feature = "out-scratch-flat")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_with_settle<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> Option<(Counts, Option<Result<u32, ()>>)> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out, k.avx2,
        )?;
        match self.tour.try_walk_settle(
            &mut self.edges[..stats.retained],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
            rle_runs,
            k,
        ) {
            out_tail_tour::SettleOutcome::Finished(crc) => Some((stats, Some(Ok(crc)))),
            out_tail_tour::SettleOutcome::RetryFromRuns => Some((stats, Some(Err(())))),
            out_tail_tour::SettleOutcome::NotApplied => {
                self.walk(n, stats.retained, mark, bits, out);
                Some((stats, None))
            }
        }
    }

    /// Research (`split-flatq`): construct directly from `Runs::split` via zero-branch AVX2
    /// `FlatQ16` inside `out`, run unchanged `induced_out_scratch_flat` on the larger dead tail,
    /// wire via contiguous AVX2 `FlatQ16`, and run unchanged `out_tail_tour::try_walk_settle`.
    #[cfg(all(feature = "split-flatq", feature = "out-scratch-flat"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_split_with_settle(
        &mut self,
        sr: &crate::runs::split16::SplitRuns,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> Option<Result<u32, ()>> {
        #[cfg(not(target_arch = "x86_64"))]
        {
            let _ = (sr, n, p, out, rle_runs, k);
            return None;
        }
        #[cfg(target_arch = "x86_64")]
        {
            if !k.avx2
                || n == 0
                || n > 900_000
                || (p as usize) >= n
                || sr.m == 0
                || sr.strips.len() < 3 * sr.ns
            {
                return None;
            }
            out.resize(n + INLINE, 0);
            // SAFETY: `k.avx2` verified above; `pass1_branchless_u16_avx2` checks `used_bytes <= out.len()`.
            if !unsafe { flatq::pass1_branchless_u16_avx2(sr, &mut out[..], &mut self.flatq) } {
                return None;
            }
            #[cfg(feature = "trace")]
            crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);

            let m = sr.m;
            let ns = sr.ns;
            let mut stats = Counts {
                n,
                runs: sr.runs,
                retained: m as usize,
                thick: ns,
                ..Counts::default()
            };
            let all = std::array::from_fn(|a| sr.thin_cnt[a] + sr.thick_rows[a]);
            debug_assert!(m > 0 && all.iter().sum::<u32>() == n as u32);
            let first = starts(all);
            let mut write = starts(sr.thick);
            let need = self.arena_words(ns, m as usize);
            if self.edges.len() < need {
                let add = need - self.edges.len();
                self.edges.reserve_exact(add);
                self.edges.resize(need, 0);
            }
            self.tiles.clear();
            {
                let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
                let image_order = &mut rest_edges[..ns];
                let src = &sr.strips[..3 * ns];
                for i in 0..ns {
                    let s0 = src[3 * i];
                    let s1 = src[3 * i + 1];
                    let s2 = src[3 * i + 2];
                    let a = (s2 & 0xFF) as usize;
                    strips_raw[3 * i] = s0;
                    strips_raw[3 * i + 1] = s1 + first[a];
                    strips_raw[3 * i + 2] = s2;
                    image_order[write[a] as usize] = i as u32;
                    write[a] += 1;
                }
            }
            self.bands.clear();
            self.spelling.clear();
            if n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
            self.offsets.clear();
            self.rle_meta.reset();
            if self.rle_meta.enabled {
                self.rle_meta.first = first;
            }
            let cursors = self.induced_out_scratch_flat(
                ns,
                n as u32,
                &sr.thin_cnt,
                &mut stats,
                &mut out[self.flatq.used_bytes..],
            );
            let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
            let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
            if self.edges.len() < m as usize {
                self.edges.resize(m as usize, 0);
            }
            self.extra.clear();
            if wide {
                self.extra.resize(m as usize, 0);
            }
            self.predecessor = None;
            let mark = sr.mark;
            let xor = !lanes::fits(wide, self.lens.len(), m, bits);
            if !wide && m >= 65_536 && xor {
                let mark_byte = sr.resolve_mark_byte();
                self.predecessor = Some(flatq::wire_xor_flatq_u16(
                    out,
                    &self.flatq,
                    &self.bands,
                    &cursors,
                    m as usize,
                    mark,
                    mark_byte,
                    bits,
                    &mut self.edges,
                ));
            } else {
                // SAFETY: `k.avx2` verified above; bands partition `[0..m)` and each byte's bands
                // sum to `sr.thin_cnt[a]`, staying within `FlatQ16`'s slice inside `out`.
                unsafe {
                    flatq::wire_fwd_flatq_u16_avx2(
                        out,
                        &self.flatq,
                        &self.bands,
                        &cursors,
                        bits,
                        wide,
                        &mut self.edges,
                        &mut self.extra,
                        &mut self.rle_meta,
                    );
                }
            }
            match self.tour.try_walk_settle(
                &mut self.edges[..m as usize],
                self.predecessor.is_none() && self.extra.is_empty(),
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                out,
                rle_runs,
                k,
            ) {
                out_tail_tour::SettleOutcome::Finished(crc) => Some(Ok(crc)),
                out_tail_tour::SettleOutcome::RetryFromRuns => None,
                out_tail_tour::SettleOutcome::NotApplied => {
                    self.walk(n, m as usize, mark, bits, out);
                    Some(Err(()))
                }
            }
        }
    }

    /// Runs `construct_capped` and, under `ideal-construction`, counts and times the real
    /// construction and records Open's built structures (with the 256 literal slots
    /// pre-populated) in `Mode::Record`.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn construct_and_record<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        avx2: bool,
    ) -> Option<(Counts, u32, u32)> {
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::count_constructed();
        #[cfg(feature = "ideal-construction")]
        let t_construct = std::time::Instant::now();
        let res =
            self.construct_capped::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out, avx2);
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_construct(
            res.is_some(),
            t_construct.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
        #[cfg(feature = "ideal-construction")]
        if crate::ideal::construction::mode() == crate::ideal::Mode::Record {
            if let Some(idx) = crate::ideal::current_block() {
                match &res {
                    Some((stats, mark, bits)) => {
                        match crate::ideal::construction::substitute(records, n, p) {
                            Some(s) => crate::ideal::construction::record_built(
                                idx,
                                n,
                                s.m,
                                s.mark,
                                s.bits,
                                None,
                                &s.edges,
                                &[],
                                &s.spelling,
                                &s.inline16,
                                &s.lens,
                            ),
                            None => crate::ideal::construction::record_built(
                                idx,
                                n,
                                stats.retained as u32,
                                *mark,
                                *bits,
                                self.predecessor,
                                &self.edges[..stats.retained],
                                &self.extra,
                                &self.spelling,
                                &self.inline16,
                                &self.lens,
                            ),
                        }
                    }
                    None => crate::ideal::construction::record_refused(idx),
                }
            }
        }
        res
    }

    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        #[cfg(feature = "out-scratch-flat")]
        if self.tour.try_walk(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        #[cfg(feature = "ideal-construction")]
        let t_walk = std::time::Instant::now();
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }
}

/// Outlined bidirectional XOR wiring: keeping this out of `Kernel::finish` / `StreamDecoder`
/// gives the 4× `Cell` scatter loop full register availability with zero stack reloads.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    mark_byte: u8,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let cells = std::cell::Cell::from_mut(edges).as_slice_of_cells();
    let mut predecessor = mark;
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue =
            outq::XorReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a, cells, mark, mark_byte);
        for &band in bslice {
            let bend = band.end();
            queue.wire_xor(
                band.dst() as usize,
                (bend - k) as usize,
                band.code() << bits,
                &mut predecessor,
            );
            k = bend;
        }
    }
    predecessor
}

/// Outlined forward wiring: keeps the register-resident cursor and overlapping `8/4/2/1` SIMD
/// loop isolated from `Kernel::finish` / `StreamDecoder`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize, Q: outq::Chunks + ?Sized>(
    out: &Q,
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
    rle_meta: &mut interval_rle::RleMeta,
) {
    let collect_aa = rle_meta.enabled && rle_meta.valid && !wide;
    #[cfg(feature = "wire-branchless")]
    {
        if !wide && !collect_aa {
            #[cfg(all(target_arch = "x86_64", not(miri)))]
            if crate::Kernels::detect().avx2 {
                // SAFETY: `Kernels::detect().avx2` confirmed AVX2 on the running CPU.
                unsafe {
                    wire_fwd_edges_plain_avx2::<CHUNK, STRIDE, _>(
                        out, spill, heads, bands, cursors, bits, edges,
                    );
                }
                return;
            }
            wire_fwd_edges_plain::<CHUNK, STRIDE, _>(
                out, spill, heads, bands, cursors, bits, edges,
            );
            return;
        }
        if !wide {
            wire_fwd_edges_aa::<CHUNK, STRIDE, _>(
                out, spill, heads, bands, cursors, bits, edges, rle_meta,
            );
            return;
        }
    }
    let mask = (1u32 << bits) - 1;
    let mut k = 0;
    for a in 0..256 {
        if collect_aa {
            rle_meta.aa_band_starts[a] = rle_meta.aa_bands.len() as u32;
        }
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE, _>::new(out, spill, heads, a);
        let lo1 = rle_meta.ret_start[a];
        let hi1 = rle_meta.ret_start[a + 1];
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            if collect_aa && lo1 < hi1 {
                let y_first = edges[dst] & mask;
                let y_last = edges[dst + span - 1] & mask;
                if y_last >= lo1 && y_first < hi1 {
                    rle_meta.aa_bands.push(interval_rle::AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first,
                        y_last,
                    });
                }
            }
            k = bend;
        }
    }
    if collect_aa {
        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;
    }
}

/// 32-byte-aligned 8-lane `VPMASKMOVD` store masks for `n in 0..=8` (Rank 7a AVX2 path).
#[cfg(all(
    any(feature = "wire-branchless", feature = "atlas-fused-seal-wire"),
    target_arch = "x86_64",
    not(miri)
))]
#[repr(align(32))]
struct WireMask8([[i32; 8]; 9]);

#[cfg(all(
    any(feature = "wire-branchless", feature = "atlas-fused-seal-wire"),
    target_arch = "x86_64",
    not(miri)
))]
static WIRE_MASK8: WireMask8 = WireMask8([
    [0, 0, 0, 0, 0, 0, 0, 0],
    [-1, 0, 0, 0, 0, 0, 0, 0],
    [-1, -1, 0, 0, 0, 0, 0, 0],
    [-1, -1, -1, 0, 0, 0, 0, 0],
    [-1, -1, -1, -1, 0, 0, 0, 0],
    [-1, -1, -1, -1, -1, 0, 0, 0],
    [-1, -1, -1, -1, -1, -1, 0, 0],
    [-1, -1, -1, -1, -1, -1, -1, 0],
    [-1, -1, -1, -1, -1, -1, -1, -1],
]);

/// Branchless AVX2 store of one forward-wiring band (`edges[dst..dst + span] = hi | u16(cur)`).
/// Shared between `wire_fwd_edges_plain_avx2` and `atlas-fused-seal-wire` (`seal_fused_avx2`).
///
/// # Safety (B5)
/// - Caller has verified `avx2` is available on the running x86-64 CPU.
/// - Caller guarantees `cur.len() >= 2 * span`, `dst + span <= edges.len()`, and
///   `edges_len == edges.len()`.
/// - Masked stores (`_mm256_maskstore_epi32`) leave lanes `span..` untouched in memory.
/// - Caller must execute inside `#[target_feature(enable = "avx2")]`.
#[cfg(all(
    any(feature = "wire-branchless", feature = "atlas-fused-seal-wire"),
    target_arch = "x86_64",
    not(miri)
))]
#[inline(always)]
pub(super) unsafe fn wire_band_avx2(
    edges: &mut [u32],
    cur: &[u8],
    dst: usize,
    span: usize,
    hi: u32,
    edges_len: usize,
) {
    use std::arch::x86_64::*;
    let hi_v = _mm256_set1_epi32(hi as i32);
    if span <= 16 {
        if cur.len() >= 32 && dst + 16 <= edges_len {
            let s0 = _mm_loadu_si128(cur.as_ptr() as *const __m128i);
            let s1 = _mm_loadu_si128(cur.as_ptr().add(16) as *const __m128i);
            let v0 = _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v);
            let v1 = _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v);
            let m0 = _mm256_load_si256(WIRE_MASK8.0.as_ptr().add(span.min(8)) as *const __m256i);
            let m1 = _mm256_load_si256(
                WIRE_MASK8.0.as_ptr().add(span.saturating_sub(8)) as *const __m256i
            );
            let dp = edges.as_mut_ptr().add(dst) as *mut i32;
            _mm256_maskstore_epi32(dp, m0, v0);
            _mm256_maskstore_epi32(dp.add(8), m1, v1);
        } else if span >= 8 {
            let dslice = &mut edges[dst..dst + span];
            let dst_ptr = dslice.as_mut_ptr();
            let src_ptr = cur.as_ptr();
            let s0 = _mm_loadu_si128(src_ptr as *const __m128i);
            let s1 = _mm_loadu_si128(src_ptr.add(2 * (span - 8)) as *const __m128i);
            _mm256_storeu_si256(
                dst_ptr as *mut __m256i,
                _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v),
            );
            _mm256_storeu_si256(
                dst_ptr.add(span - 8) as *mut __m256i,
                _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v),
            );
        } else if cur.len() >= 16 && dst + 8 <= edges_len {
            let s = _mm_loadu_si128(cur.as_ptr() as *const __m128i);
            let v = _mm256_or_si256(_mm256_cvtepu16_epi32(s), hi_v);
            let mask = _mm256_load_si256(WIRE_MASK8.0.as_ptr().add(span) as *const __m256i);
            _mm256_maskstore_epi32(edges.as_mut_ptr().add(dst) as *mut i32, mask, v);
        } else {
            outq::fill_fwd_overlap_branchless(&mut edges[dst..dst + span], &cur[..span * 2], hi);
        }
    } else {
        let dslice = &mut edges[dst..dst + span];
        let dst_ptr = dslice.as_mut_ptr();
        let src_ptr = cur.as_ptr();
        let mut i = 0usize;
        let limit = span - 16;
        while i < limit {
            let s0 = _mm_loadu_si128(src_ptr.add(2 * i) as *const __m128i);
            let s1 = _mm_loadu_si128(src_ptr.add(2 * i + 16) as *const __m128i);
            let v0 = _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v);
            let v1 = _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v);
            _mm256_storeu_si256(dst_ptr.add(i) as *mut __m256i, v0);
            _mm256_storeu_si256(dst_ptr.add(i + 8) as *mut __m256i, v1);
            i += 16;
        }
        let s0 = _mm_loadu_si128(src_ptr.add(2 * limit) as *const __m128i);
        let s1 = _mm_loadu_si128(src_ptr.add(2 * limit + 16) as *const __m128i);
        let v0 = _mm256_or_si256(_mm256_cvtepu16_epi32(s0), hi_v);
        let v1 = _mm256_or_si256(_mm256_cvtepu16_epi32(s1), hi_v);
        _mm256_storeu_si256(dst_ptr.add(limit) as *mut __m256i, v0);
        _mm256_storeu_si256(dst_ptr.add(limit + 8) as *mut __m256i, v1);
    }
}

/// Specialized `!wide && !collect_aa` AVX2 forward wiring loop (Rank 7a).
/// Zero `if wide` / `if collect_aa` checks in the band loop, zero `vzeroupper` transitions, and
/// branchless two-`vpmaskmovd` (`1..=16`) / 16-wide `vpmovzxwd` (`> 16`) stores via safe
/// `ReaderOf::wire_with`.
///
/// # Safety (B5)
/// - Caller has verified `avx2` is available on the running x86-64 CPU.
/// - `ReaderOf::wire_with` guarantees `cur.len() >= 2 * span` before invoking the fast closure.
/// - Delegates per-band stores to [`wire_band_avx2`] with exact `edges_len = edges.len()`.
#[cfg(all(feature = "wire-branchless", target_arch = "x86_64", not(miri)))]
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn wire_fwd_edges_plain_avx2<
    const CHUNK: usize,
    const STRIDE: usize,
    Q: outq::Chunks + ?Sized,
>(
    out: &Q,
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let edges_len = edges.len();
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE, _>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let pack = b.code() << bits;
            queue.wire_with(edges, dst, span, pack, |edges, cur, hi| {
                wire_band_avx2(edges, cur, dst, span, hi, edges_len);
            });
            k = bend;
        }
    }
}

/// Specialized `!wide && !collect_aa` portable forward wiring loop (Rank 7a).
#[cfg(feature = "wire-branchless")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges_plain<const CHUNK: usize, const STRIDE: usize, Q: outq::Chunks + ?Sized>(
    out: &Q,
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE, _>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let pack = b.code() << bits;
            queue.wire(&mut edges[dst..dst + span], pack);
            k = bend;
        }
    }
}

/// Specialized `!wide && collect_aa` forward wiring loop (for `10t_direct` `Program::capture`).
#[cfg(feature = "wire-branchless")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges_aa<const CHUNK: usize, const STRIDE: usize, Q: outq::Chunks + ?Sized>(
    out: &Q,
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
    rle_meta: &mut interval_rle::RleMeta,
) {
    let mask = (1u32 << bits) - 1;
    let mut k = 0;
    for a in 0..256 {
        rle_meta.aa_band_starts[a] = rle_meta.aa_bands.len() as u32;
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE, _>::new(out, spill, heads, a);
        let lo1 = rle_meta.ret_start[a];
        let hi1 = rle_meta.ret_start[a + 1];
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let pack = b.code() << bits;
            queue.wire(&mut edges[dst..dst + span], pack);
            if lo1 < hi1 {
                let y_first = edges[dst] & mask;
                let y_last = edges[dst + span - 1] & mask;
                if y_last >= lo1 && y_first < hi1 {
                    rle_meta.aa_bands.push(interval_rle::AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first,
                        y_last,
                    });
                }
            }
            k = bend;
        }
    }
    rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;
}

/// Emit from borrowed Open slices (zero copy): called both from `Kernel::walk` and directly on
/// `&ideal::construction::Built`.
#[allow(clippy::too_many_arguments)]
fn walk_slices(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}

/// Rows a thin run may have, as retained ranks (the arm `Open<16, true, true>` measured on the
/// i9: bench-open-return, the moonshot runs)
pub(crate) const LIMIT: u32 = 16;

/// Post-#1080 + #1210 two-tier open-kernel admission
/// (`docs/journal/2026-11-27-explore/route-crossover-post-1080.md`,
/// `docs/journal/2026-11-27-explore/composed-post-0516-stack.md`):
/// - `1/64 <= r/n < 0.10` (`OPEN_OUTRIGHT`): admitted outright (`Cap::NONE`), zero `within_cap`
///   overhead on 194/233 full `wikidata` blocks;
/// - `0.10 <= r/n < 0.21` (`OPEN_BAND`): checked by `within_cap` against `Cap::dense(n)`
///   (`m <= min(256_000, 0.27 * n)`, `strips <= 16_384`), keeping all 233/233 full `wikidata`
///   blocks (including the 5 dense blocks at `r/n = 0.151..0.206`, `m/n = 0.221..0.257`) inside
///   `OpenCells` so 8-worker `OpenCells` workers never allocate `Segmented`'s ~6.5–8.4 MiB/worker
///   scratch (`<= 1.01x` 8W RSS), while catching high-`m/n` `text` blocks (`r/n = 0.142..0.146`,
///   `m/n = 0.42`) and routing them straight to `Segmented`;
/// - `r/n < 1/64` (repeated text): from 65,536 rows, a few retained rows and strips and a short
///   elimination (`Cap::SPARSE`, `sparse.rs`), else `Segmented`, whose table is four bytes a row;
/// - `r/n >= 0.21`: straight to `Segmented` without running `within_cap`, dropping the dead
///   `[0.21, 0.28)` dense tail.
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
pub(crate) const DENSE_STRIPS: usize = 16_384;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) use endpoint::NARROW_STRIPS;
/// A block with a record for every this many rows or fewer is not taken outright: `OpenCells::cap`
/// holds it to `Cap::dense` or refuses it
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) const DENSE_FROM: usize = OPEN_OUTRIGHT.1 / OPEN_OUTRIGHT.0;

/// What the open kernel may take of a block, checked by its first pass
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cap {
    /// retained rows
    pub(crate) m: u32,
    /// thick strips
    pub(crate) strips: usize,
}

impl Cap {
    /// No cap: blocks in `1/64 <= r/n < 0.10` (`OPEN_OUTRIGHT`), and the test route
    pub(crate) const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    /// Blocks in `r/n < 1/64`: a few long runs, whose elimination `within_cap` also holds to a
    /// step budget (`sparse.rs`)
    pub(crate) const SPARSE: Cap = Cap {
        m: sparse::MOST as u32,
        strips: sparse::MOST,
    };

    /// Structural cap for `0.10 <= r/n < 0.21` (`m <= min(256_000, 0.27 * n)`)
    pub(crate) fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

/// The workers' default inverse-BWT kernel: the open kernel outright on run-route blocks in
/// `1/64 <= r/n < 0.10`, and in `0.10 <= r/n < 0.21` when `within_cap` finds `m <= 0.27 * n`
/// and `strips <= 16_384`, and below `1/64` within `Cap::SPARSE`; `Segmented` on every other block
/// (`r/n >= 0.21`, and the column route). The output is the same either way.
pub type OpenCells = OpenCellsOf<false>;
/// Test and fuzz route: the open kernel on every run-route block its entry condition admits,
/// whatever the record count (`OpenCells` otherwise)
#[doc(hidden)]
pub type ForcedOpenCells = OpenCellsOf<true>;

/// `OpenCells`, or with `FORCED` its test and fuzz route
#[doc(hidden)]
#[derive(Default)]
pub struct OpenCellsOf<const FORCED: bool> {
    open: Kernel,
    fallback: Segmented,
    /// The last run-route block used the open kernel, not the fallback T-vector.
    #[cfg(any(test, feature = "trace"))]
    took: bool,
    /// (test only) blocks the open kernel inverted
    #[cfg(test)]
    pub(crate) opened: usize,
    /// (test only) blocks refused by `within_cap` or the open kernel's first pass
    #[cfg(test)]
    pub(crate) capped: usize,
}

impl<const FORCED: bool> OpenCellsOf<FORCED> {
    /// What the open kernel may take of a run-route block of `records` records in `n` rows
    /// with the walk's row `p`, by its record count and the kernel's own entry condition:
    /// `Cap::NONE` for `1/64 <= r/n < 0.10` (and when `FORCED`), `Cap::dense(n)` for
    /// `0.10 <= r/n < 0.21`, `Cap::SPARSE` below `1/64`, and `None` (`Segmented`) elsewhere
    pub(crate) fn cap(records: usize, n: usize, p: u32) -> Option<Cap> {
        if n == 0 || n > 900_000 || p as usize >= n {
            None
        } else if FORCED {
            Some(Cap::NONE)
        } else if crate::cells::lazy_counts_admit(records, n) {
            if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
                Some(Cap::NONE)
            } else {
                Some(Cap::dense(n))
            }
        } else if records * 64 >= n && records * OPEN_BAND.1 < n * OPEN_BAND.0 {
            Some(Cap::dense(n))
        } else if records * 64 < n && n >= sparse::LEAST {
            Some(Cap::SPARSE)
        } else {
            None
        }
    }

    /// (test only) whether the open kernel takes the block outright, by its record count
    /// alone (`cap` with no cap)
    #[cfg(test)]
    pub(crate) fn admits(records: usize, n: usize, p: u32) -> bool {
        Self::cap(records, n, p) == Some(Cap::NONE)
    }

    /// Settled rank inversion that releases `queues` via `release_queues` immediately after
    /// `construct_ranks` (before allocating/borrowing `out` or running `try_walk_settle`).
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn invert_ranks_release(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &mut Option<Vec<u8>>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        release_queues: impl FnOnce(Vec<u8>),
        take: &mut dyn FnMut(usize) -> Vec<u8>,
        recycle_out: impl FnOnce(Vec<u8>),
    ) -> Option<(Vec<u8>, u32)> {
        let done = self.open.run_ranks_release(
            r,
            queues,
            rle_runs,
            k,
            release_queues,
            take,
            recycle_out,
        )?;
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = true;
        }
        #[cfg(test)]
        {
            self.opened += 1;
        }
        Some(done)
    }
}

/// Research only (`mtf-fold`): the open kernel's first pass fed by the decoupled L1d-batched
/// MTF/RLE2 front (`runs::fold`), in place of `maximal` over the run records. On real bzip2
/// blocks (`injective == true`), `flush_batch_direct` processes packed `(c << 24) | width`
/// maximal runs with `m`/`in_out` hoisted in registers and `f.runs` incremented once per batch,
/// writing into `OutQ16`'s guarded `CHUNK = 1008 / STRIDE = 1024` layout; non-injective synthetic
/// blocks fall back to `flush_batch_merging` so `Pass::take` sees identical maximal runs.
#[cfg(feature = "mtf-fold")]
struct FoldSink<'a> {
    pass: Pass<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    p: u32,
    /// pending maximal run (for `run()` and non-injective merging; none while `width` is 0)
    c: u8,
    pos: u32,
    width: u32,
}

#[cfg(feature = "mtf-fold")]
impl FoldSink<'_> {
    /// The maximal run so far to the first pass
    #[inline(always)]
    fn flush(&mut self) {
        if self.width != 0 {
            self.pass
                .take::<true>(self.c, self.pos, self.width, self.p, LIMIT);
            self.pos += self.width;
            self.width = 0;
        }
    }

    /// Fast 100% safe batch consumer (injective `seq_to_unseq`, 100% of real bzip2 blocks):
    /// all 15 GPRs dedicated to `Pass::take + OutQ16`, zero `c == prev_c` check, `m` hoisted in a
    /// register, `f.runs` updated once per batch, and epoch-boundary checks hoisted across the
    /// whole batch whenever `(m & 0xFFFF) + runs.len() * LIMIT < 65536` (~87.5% of 512-run batches).
    #[inline(always)]
    fn flush_batch_direct(&mut self, runs: &[u32]) -> u64 {
        let no_epoch = (self.pass.f.m & 0xFFFF) + (runs.len() as u32) * LIMIT < (1 << 16);
        if no_epoch {
            self.flush_batch_no_epoch(runs)
        } else {
            self.flush_batch_fallback(runs)
        }
    }

    #[inline(never)]
    fn flush_batch_no_epoch(&mut self, runs: &[u32]) -> u64 {
        self.flush_batch_inner::<true>(runs)
    }

    #[cold]
    #[inline(never)]
    fn flush_batch_fallback(&mut self, runs: &[u32]) -> u64 {
        self.flush_batch_inner::<false>(runs)
    }

    #[inline(always)]
    fn flush_batch_inner<const NO_EPOCH: bool>(&mut self, runs: &[u32]) -> u64 {
        let mut cur = self.pos;
        let mut m = self.pass.f.m;
        let p = self.p;
        self.pass.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= LIMIT {
                let a = usize::from(c);
                if p.wrapping_sub(cur) < width {
                    self.pass.f.mark = m + (p - cur);
                    self.pass.f.mark_byte = c;
                }
                self.pass
                    .queues
                    .push_thin_fast::<NO_EPOCH>(a, m, width, &self.pass.f.thin);
                self.pass.f.thin[a] += width;
                m += width;
            } else if p.wrapping_sub(cur) >= width {
                self.pass.piece::<true>(c, cur, width, false, p);
            } else {
                self.pass.f.m = m;
                self.pass.take_marked::<true>(c, cur, width, p, LIMIT);
                m = self.pass.f.m;
            }
            cur += width;
        }
        let delta = cur.wrapping_sub(self.pos);
        self.pass.f.m = m;
        self.pos = cur;
        u64::from(delta)
    }

    /// Safe fallback batch consumer when `seq_to_unseq` is non-injective: merges adjacent
    /// identical output bytes seamlessly across batch boundaries.
    #[cold]
    #[inline(never)]
    fn flush_batch_merging(&mut self, runs: &[u32]) -> u64 {
        let mut sum = 0u64;
        let mut cur = self.pos;
        let mut pc = self.c;
        let mut pw = self.width;
        let p = self.p;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            sum += u64::from(width);
            if c == pc && pw != 0 {
                pw += width;
            } else {
                if pw != 0 {
                    self.pass.take::<true>(pc, cur, pw, p, LIMIT);
                    cur += pw;
                }
                pc = c;
                pw = width;
            }
        }
        self.pos = cur;
        self.c = pc;
        self.width = pw;
        sum
    }
}

#[cfg(feature = "mtf-fold")]
impl crate::runs::fold::Sink for FoldSink<'_> {
    #[inline(always)]
    fn run(&mut self, c: u8, total: u32) {
        // (the rows of all a block's runs are below 2^32 whatever its symbols: the front's
        // runs over 127 rows sum to at most `max_len` < 2^31, the others to at most 127 a
        // symbol, under 2^24 symbols)
        if c == self.c && self.width != 0 {
            self.width += total;
            return;
        }
        self.flush();
        self.c = c;
        self.width = total;
    }

    #[inline(always)]
    fn batch(&mut self, runs: &[u32], injective: bool) -> u64 {
        if injective {
            // Any pending run (e.g. the block's opening run) has a byte distinct from the first
            // literal in `runs` because `seq_to_unseq` over all accessed indices is injective.
            self.flush();
            self.flush_batch_direct(runs)
        } else {
            self.flush_batch_merging(runs)
        }
    }
}

#[cfg(feature = "mtf-fold")]
impl<const FORCED: bool> OpenCellsOf<FORCED> {
    /// Research only (`mtf-fold`): the block `b` (a run-route block of bound at most 900,000)
    /// inverted by the open kernel with its first pass fed straight from the MTF/RLE2 front,
    /// its bytes into `buf` (the worker's scratch: whatever it held). `Done(n)` only where the
    /// shipped path, `runs::front` and then `invert_runs`, would have taken the open kernel to
    /// the same bytes; otherwise nothing is handed over and the caller takes the shipped path.
    ///
    /// **`admitted(n, syms)`** is called once the first pass is done and the block admitted,
    /// before the rest of the construction and the walk: with the block's rows and its symbols'
    /// buffer (taken from `b`, which nothing reads after). That is the point at which the
    /// shipped path's worker hands the symbols back and takes its output buffer
    /// (`decode_owned`'s `take`), as near as a fused pass allows.
    ///
    /// **Its buffer before the rows are known:** `buf` is sized by the block's bound (with
    /// the pool's slack for the RLE1's growth), and the queues laid out over it
    /// (`outq::Queues`, chunks from its start); the walk sizes it to `n` itself (`emit`). The
    /// queues' contents are the shipped pass's: only where their chunks lie can differ, which
    /// the wiring reads through the same `Heads`.
    ///
    /// **Its caps, before the admission's is known:** the retained rows at most the bound
    /// (every block within its bound has at most that many, so no admitted block meets it) and
    /// the thick strips at most `bound / 17 + 2` (a strip is wider than `LIMIT`, but for the
    /// two fragments of the one holding the marked row). They bound what a block past its
    /// bound can take before the front refuses it. Once `n` and the record count are known,
    /// `cap` decides as on the shipped path: a block it refuses, or one past a dense cap, is
    /// `NotOpen`: the blocks the shipped path gives to its fallback (and, unforced, a block
    /// refused by its literals alone, `runs::fold::refused`, before its runs are sent), and every
    /// block below one record in 64 rows, whose step budget only the shipped path can check.
    pub(crate) fn fold(
        &mut self,
        b: &mut crate::block::CompactSymbols,
        scratch: &mut Runs,
        buf: &mut Vec<u8>,
        k: Kernels,
        admitted: &mut dyn FnMut(usize, crate::block::SymBuf),
    ) -> crate::runs::fold::Outcome {
        use crate::runs::fold::{self, Outcome};
        let bound = b.max_len;
        if bound > fold::MAX_LEN {
            return Outcome::Bailed;
        }
        let p = b.orig_ptr;
        let strips = bound / (LIMIT as usize + 1) + 2;
        // (the pool's capacity for a block of this many rows, `parallel.rs`'s worker)
        let room = bound + bound / 16 + 64;
        if buf.capacity() < room {
            buf.reserve_exact(room - buf.len());
        }
        buf.resize(bound + INLINE, 0);
        let mut sink = FoldSink {
            pass: self.open.begin_folded(&mut buf[..], bound as u32, strips),
            p,
            c: 0,
            pos: 0,
            width: 0,
        };
        let refused = if FORCED {
            usize::MAX
        } else {
            fold::refused(bound)
        };
        let (n, records) = match fold::front_compact(b, scratch, k, &mut sink, refused) {
            Ok(x) => x,
            Err(o) => return o,
        };
        sink.flush();
        let pass = sink.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        // (the shipped path's BadOrigPtr, and a block past either of the fold's own caps,
        // which no block within its bound reaches)
        if p as usize >= n || over || ns > strips {
            return Outcome::Bailed;
        }
        let Some(cap) = Self::cap(records, n, p) else {
            return Outcome::NotOpen;
        };
        // (a block below the density floor needs its step budget checked, which reads the records)
        if cap == Cap::SPARSE || f.m > cap.m || ns > cap.strips {
            return Outcome::NotOpen;
        }
        admitted(n, std::mem::take(&mut b.syms));
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        let (stats, mark, bits) = self
            .open
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                &f,
                ns,
                &[],
                n as u32,
                p,
                LIMIT,
                #[cfg(not(feature = "out-scratch-flat"))]
                &buf[..],
                #[cfg(feature = "out-scratch-flat")]
                &mut buf[..],
                &heads,
            );
        self.open.walk(n, stats.retained, mark, bits, buf);
        #[cfg(test)]
        {
            self.opened += 1;
        }
        Outcome::Done(n)
    }
}

/// One pass over the run records checking whether the block fits within `cap` (retained rows
/// `m <= cap.m` and thick strips `ns <= cap.strips`), stopping early once either cap is exceeded.
/// Matches `maximal` + `split` + `Pass::take` identically: consecutive records of one byte merge
/// (cap-127 splits), runs of at most `limit` rows add to `m`, and longer runs add one thick strip
/// (or, when holding the marked row `p`, one retained row plus up to two thick fragments).
fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            ns += 1;
        } else {
            m += 1;
            ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
        }
        if m > cap.m || ns > cap.strips {
            return false;
        }
        pos += width;
    }
    cap != Cap::SPARSE || sparse::admits(records, pos, p)
}

impl<const FORCED: bool> InverseBwt for OpenCellsOf<FORCED> {
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn takes_ranks(&self) -> bool {
        !FORCED
    }

    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn invert_ranks(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &mut [u8],
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        settle: bool,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        let done = self.open.run_ranks(r, queues, rle_runs, k, settle, take)?;
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = true;
        }
        #[cfg(test)]
        {
            self.opened += 1;
        }
        Some(done)
    }

    #[cfg(any(test, feature = "trace"))]
    fn buffers(&self) -> Vec<crate::trace::Buffer> {
        // The worker ledger validates the fallback T-vector and segmented scratch.
        // Keep that retained allocation history visible even after an open block.
        self.fallback.buffers()
    }
    #[cfg(any(test, feature = "trace"))]
    fn took_cells(&self) -> bool {
        self.took
    }
    fn reads_runs(&self) -> bool {
        true
    }
    #[cfg(feature = "mtf-fold")]
    fn folds(&self) -> bool {
        true
    }
    #[cfg(feature = "mtf-fold")]
    #[allow(private_interfaces)]
    fn fold_runs(
        &mut self,
        b: &mut crate::block::CompactSymbols,
        scratch: &mut Runs,
        buf: &mut Vec<u8>,
        k: Kernels,
        admitted: &mut dyn FnMut(usize, crate::block::SymBuf),
    ) -> crate::runs::fold::Outcome {
        let outcome = self.fold(b, scratch, buf, k, admitted);
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = matches!(&outcome, crate::runs::fold::Outcome::Done(_));
        }
        outcome
    }
    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, p, LIMIT, cap)
            {
                #[cfg(test)]
                {
                    self.capped += 1;
                }
                return self.fallback.invert_runs(r, n, p, out, k);
            }
            let inj = r.is_injective() || records_injective(recs);
            let ran = self
                .open
                .try_run_with::<true, true>(recs, inj, n, p, LIMIT, cap, out, k.avx2);
            #[cfg(feature = "census")]
            if let Some(c) = &ran {
                crate::census::record(r.records(), n, p, LIMIT, c);
            }
            if ran.is_some() {
                #[cfg(any(test, feature = "trace"))]
                {
                    self.took = true;
                }
                #[cfg(test)]
                {
                    self.opened += 1;
                }
                return true;
            }
            #[cfg(test)]
            {
                self.capped += 1;
            }
        }
        self.fallback.invert_runs(r, n, p, out, k)
    }

    fn invert_and_unrle_runs(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::RunsInvertResult {
        #[cfg(not(feature = "out-scratch-flat"))]
        #[allow(clippy::needless_return)]
        {
            let _ = (r, n, p, out, rle_runs, k);
            return crate::bwt::RunsInvertResult::NotHandled;
        }
        #[cfg(feature = "out-scratch-flat")]
        {
            #[cfg(any(test, feature = "trace"))]
            {
                self.took = false;
            }
            let recs = r.records();
            if let Some(cap) = Self::cap(recs.len(), n, p) {
                if cap.m != u32::MAX
                    && !crate::cells::lazy_counts_admit(recs.len(), n)
                    && !within_cap(recs, p, LIMIT, cap)
                {
                    #[cfg(test)]
                    {
                        self.capped += 1;
                    }
                    return if self.fallback.invert_runs(r, n, p, out, k) {
                        crate::bwt::RunsInvertResult::Inverted
                    } else {
                        crate::bwt::RunsInvertResult::NotHandled
                    };
                }
                let inj = r.is_injective() || records_injective(recs);
                if let Some((_stats, settled)) = self.open.try_run_with_settle::<true, true>(
                    recs, inj, n, p, LIMIT, cap, out, rle_runs, k,
                ) {
                    #[cfg(feature = "census")]
                    crate::census::record(r.records(), n, p, LIMIT, &_stats);
                    return match settled {
                        Some(Ok(crc)) => {
                            #[cfg(any(test, feature = "trace"))]
                            {
                                self.took = true;
                            }
                            #[cfg(test)]
                            {
                                self.opened += 1;
                            }
                            crate::bwt::RunsInvertResult::FinishedCrc(crc)
                        }
                        Some(Err(())) => {
                            // Short cycle, clamp, >2n expansion, or terminal quartet: clean rebuild from retained `Runs`.
                            crate::bwt::RunsInvertResult::NotHandled
                        }
                        None => {
                            #[cfg(any(test, feature = "trace"))]
                            {
                                self.took = true;
                            }
                            #[cfg(test)]
                            {
                                self.opened += 1;
                            }
                            crate::bwt::RunsInvertResult::Inverted
                        }
                    };
                }
                #[cfg(test)]
                {
                    self.capped += 1;
                }
            }
            if self.fallback.invert_runs(r, n, p, out, k) {
                crate::bwt::RunsInvertResult::Inverted
            } else {
                crate::bwt::RunsInvertResult::NotHandled
            }
        }
    }
    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.fallback.invert(l, c, p, out);
    }
    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        self.fallback.invert_in_place(l, c, p)
    }
    fn wants_checkpoints(&self) -> bool {
        self.fallback.wants_checkpoints()
    }
    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        self.fallback.invert_checkpointed(l, c, checkpoints, p, out);
    }

    #[cfg(feature = "split-flatq")]
    fn supports_split_flatq(&self) -> bool {
        cfg!(feature = "out-scratch-flat")
    }

    #[cfg(feature = "split-flatq")]
    fn invert_and_unrle_split(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::RunsInvertResult {
        #[cfg(not(feature = "out-scratch-flat"))]
        {
            let _ = (r, n, p, out, rle_runs, k);
            crate::bwt::RunsInvertResult::NotHandled
        }
        #[cfg(feature = "out-scratch-flat")]
        {
            #[cfg(any(test, feature = "trace"))]
            {
                self.took = false;
            }
            match self
                .open
                .try_run_split_with_settle(&r.split, n, p, out, rle_runs, k)
            {
                Some(Ok(crc)) => {
                    #[cfg(any(test, feature = "trace"))]
                    {
                        self.took = true;
                    }
                    #[cfg(test)]
                    {
                        self.opened += 1;
                    }
                    crate::bwt::RunsInvertResult::FinishedCrc(crc)
                }
                Some(Err(())) => {
                    #[cfg(any(test, feature = "trace"))]
                    {
                        self.took = true;
                    }
                    #[cfg(test)]
                    {
                        self.opened += 1;
                    }
                    crate::bwt::RunsInvertResult::Inverted
                }
                None => crate::bwt::RunsInvertResult::NotHandled,
            }
        }
    }
}

/// Fast header rule on the block's exact symbol count: a block whose MTF/RLE2 symbols are under
/// 32% of its bound may enter `OpenCells`.
#[cfg(test)]
#[inline]
pub(crate) fn sym_open(b: &crate::block::Symbols) -> bool {
    (b.syms.len() as u64).saturating_mul(100) < (b.max_len as u64).saturating_mul(32)
}

/// [`sym_open`] on compact symbols: the same count, since a `u16` block's symbols end with its
/// end-of-block symbol and the compact bytes leave it implicit
#[inline]
pub(crate) fn sym_open_compact(b: &crate::block::CompactSymbols) -> bool {
    ((b.syms.bytes.len() + 1) as u64).saturating_mul(100) < (b.max_len as u64).saturating_mul(32)
}

/// One-thread per-block routing (`R_rec_sym`): routes each run-route block to `OpenCells` iff
/// `0 < n <= 900_000`, `r/n < 0.21` (below `1/64`, within `Cap::SPARSE`), and its symbol count
/// is under 32% of its bound (`syms.len() * 100 < max_len * 32`); sends every other run-route
/// block and every column-route block to `Cells`.
#[derive(Default)]
pub(crate) struct SeqRouted {
    open: OpenCells,
    cells: crate::cells::Cells,
    sym_open: bool,
    #[cfg(any(test, feature = "trace"))]
    last_cells: bool,
    #[cfg(test)]
    pub(crate) open_blocks: usize,
    #[cfg(test)]
    pub(crate) cells_blocks: usize,
}

impl SeqRouted {
    /// Record the symbol-share pre-route for the block about to be decoded.
    #[cfg(test)]
    #[inline]
    pub(crate) fn route_block(&mut self, b: &crate::block::Symbols) {
        self.sym_open = sym_open(b);
    }

    /// [`Self::route_block`] on compact symbols
    #[inline]
    pub(crate) fn route_block_compact(&mut self, b: &crate::block::CompactSymbols) {
        self.sym_open = sym_open_compact(b);
    }

    /// Whether a run-route block with `sym_open`, `records` records in `n` rows and primary
    /// index `p` routes to `OpenCells` rather than `Cells`.
    #[inline]
    pub(crate) fn takes_open(sym_open: bool, records: usize, n: usize, p: u32) -> bool {
        sym_open && OpenCells::cap(records, n, p).is_some_and(|cap| cap != Cap::SPARSE)
    }

    /// [`Self::takes_open`], or a block below one record in 64 rows that the open kernel will
    /// take. One it would refuse goes to `Cells` as before, so a stream keeps one fallback table.
    #[inline]
    fn routes_open(sym_open: bool, records: &[u16], n: usize, p: u32) -> bool {
        Self::takes_open(sym_open, records.len(), n, p)
            || sym_open
                && OpenCells::cap(records.len(), n, p) == Some(Cap::SPARSE)
                && within_cap(records, p, LIMIT, Cap::SPARSE)
    }

    #[cfg(test)]
    pub(crate) fn cells_counts(&self) -> crate::cells::Counts {
        self.cells.counts()
    }

    #[cfg(test)]
    pub(crate) fn open_opened(&self) -> usize {
        self.open.opened
    }

    #[cfg(test)]
    pub(crate) fn open_capped(&self) -> usize {
        self.open.capped
    }
}

impl InverseBwt for SeqRouted {
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn takes_ranks(&self) -> bool {
        self.sym_open
    }

    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    fn invert_ranks(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &mut [u8],
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        settle: bool,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        let done = self
            .open
            .invert_ranks(r, queues, rle_runs, k, settle, take)?;
        self.sym_open = false;
        #[cfg(any(test, feature = "trace"))]
        {
            self.last_cells = false;
        }
        #[cfg(test)]
        {
            self.open_blocks += 1;
        }
        Some(done)
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let sym = std::mem::take(&mut self.sym_open);
        if Self::routes_open(sym, r.records(), n, p) {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = false;
            }
            #[cfg(test)]
            {
                self.open_blocks += 1;
            }
            self.open.invert_runs(r, n, p, out, k)
        } else {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = true;
            }
            #[cfg(test)]
            {
                self.cells_blocks += 1;
            }
            self.cells.invert_runs(r, n, p, out, k)
        }
    }

    fn invert_and_unrle_runs(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::RunsInvertResult {
        let sym = std::mem::take(&mut self.sym_open);
        if Self::routes_open(sym, r.records(), n, p) {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = false;
            }
            let res = self.open.invert_and_unrle_runs(r, n, p, out, rle_runs, k);
            if matches!(res, crate::bwt::RunsInvertResult::NotHandled) {
                // Restore `sym_open` so fallback `invert_runs` takes the exact same route.
                self.sym_open = sym;
            } else {
                #[cfg(test)]
                {
                    self.open_blocks += 1;
                }
            }
            res
        } else {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = true;
            }
            #[cfg(test)]
            {
                self.cells_blocks += 1;
            }
            if self.cells.invert_runs(r, n, p, out, k) {
                crate::bwt::RunsInvertResult::Inverted
            } else {
                crate::bwt::RunsInvertResult::NotHandled
            }
        }
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.sym_open = false;
        self.cells.invert(l, c, p, out);
    }

    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        self.sym_open = false;
        self.cells.invert_in_place(l, c, p)
    }

    fn wants_checkpoints(&self) -> bool {
        self.cells.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        l: &[u8],
        c: &[u32; 256],
        checkpoints: &[[u32; 256]],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        self.sym_open = false;
        self.cells.invert_checkpointed(l, c, checkpoints, p, out);
    }

    #[cfg(any(test, feature = "trace"))]
    fn took_cells(&self) -> bool {
        self.last_cells && self.cells.took_cells()
    }

    #[cfg(any(test, feature = "trace"))]
    fn buffers(&self) -> Vec<crate::trace::Buffer> {
        let mut v = self.cells.buffers();
        v.extend(self.open.buffers());
        v
    }
}

/// The bytes of a code's word kept inline, and the longest word kept whole there
const INLINE: usize = 16;
/// `lens` of a word longer than `INLINE`: its bytes are read from `spelling` (the cold path)
const LONG: u8 = u8::MAX;

/// Long words use their otherwise unused inline slot for two spelling offsets.
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

/// Keep the literal entries across blocks and reserve exactly the new word count.
fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    // (the memory diet) the table to its exact size, not doubled: 256 literals and the words
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

/// Build the tracing constructor's dictionary from its contiguous spellings.
fn inline_words(
    spelling: &[u8],
    offsets: &[u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
) {
    begin_inline(offsets.len() - 1, inline16, lens);
    for w in offsets.windows(2) {
        let word = &spelling[w[0] as usize..w[1] as usize];
        let mut v = [0; INLINE];
        if word.len() <= INLINE {
            v[..word.len()].copy_from_slice(word);
        } else {
            v = long_slot(w[0], w[1]);
        }
        inline16.push(v);
        lens.push(if word.len() <= INLINE {
            word.len() as u8
        } else {
            LONG
        });
    }
}

/// The walk over the retained rows from the marked one, each row's word appended; a cycle
/// shorter than the block is repeated to `n` bytes (the journal's code, with Carbon cycle 2's
/// `U16` emit). A word of at most 16 bytes is one unconditional 16-byte copy from `inline16`
/// at the cursor, which then advances by the word's length; a longer one is a slice copy from
/// `spelling`. `out` is sized `n + 16` for the copies' overrun and truncated at the end. Its
/// bytes from an earlier block are not cleared: every byte kept is written first.
#[allow(clippy::too_many_arguments)]
fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    // (the port's one change to the walk) the cycle through the marked row visits each retained
    // row once at most, so a valid construction returns to it within `edges.len()` steps; the
    // bound and the clamp to `n` make every walk end, whatever the construction: a wrong one
    // gives a wrong block, which the block's CRC rejects, never a walk that grows without end
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let len = lens[code];
        if len != LONG {
            // `at < n` here, so the copy ends within `n + 16`
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

/// Consume the marked cycle from both ends. Each packed edge holds the XOR
/// of its neighbors, so either neighbor determines the other. For a short
/// cycle, move the suffix beside the prefix before repeating the period.
#[allow(clippy::too_many_arguments)]
fn emit_bidirectional(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    before: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mask = (1 << bits) - 1;
    let (mut prev, mut front) = (before, mark);
    let (mut back, mut next) = (before, mark);
    let (mut lo, mut hi) = (0, n);
    for pair in 0..=edges.len() / 2 {
        if lo == hi || (pair != 0 && front == next) {
            break;
        }
        let ef = edges[front as usize];
        let cf = (ef >> bits) as usize;
        let single = front == back;
        let lf = lens[cf];
        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }
        if single {
            break;
        }
        let eb = edges[back as usize];
        let cb = (eb >> bits) as usize;
        let lb = lens[cb];
        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }
        (prev, front) = (front, (ef & mask) ^ prev);
        (next, back) = (back, (eb & mask) ^ next);
    }
    if lo < hi {
        out.copy_within(hi..n, lo);
        out.truncate(lo + (n - hi));
        repeat(n, out);
    } else {
        out.truncate(n);
    }
}

/// The walk as shipped before the 16-byte emit, kept as the equivalence tests' reference
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn emit_reference(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    offsets: &[u32],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(n);
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        };
        j = edge & mask;
        append_code(code, spelling, offsets, out);
        if j == mark || out.len() >= n {
            break;
        }
    }
    out.truncate(n);
    repeat(n, out);
}

#[cfg(test)]
#[inline]
fn append_code(code: u32, spelling: &[u8], offsets: &[u32], out: &mut Vec<u8>) {
    if code < 256 {
        out.push(code as u8);
    } else {
        let w = (code - 256) as usize;
        out.extend_from_slice(&spelling[offsets[w] as usize..offsets[w + 1] as usize]);
    }
}
fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

#[cfg(test)]
fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::<u16>::new();
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

mod endpoint;
#[cfg(feature = "split-flatq")]
mod flatq;
pub(crate) mod interval_rle;
mod lanes;
#[cfg(feature = "out-scratch-flat")]
pub mod out_tail_tour;
mod outq;
mod sparse;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) use outq::RankQueues;
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) use outq::{CHUNK, EPOCH, STRIDE};

#[cfg(test)]
mod checks;

#[cfg(test)]
mod b5;

#[cfg(test)]
mod dense;

#[cfg(test)]
mod spirals;

#[cfg(test)]
mod mux;

#[cfg(test)]
mod seq_routed_tests {
    use super::*;
    use crate::block::Symbols;
    use crate::stream::{Event, Scanner, SliceSource};
    use crate::{decode_block, decode_routed_block, decode_with, BzReader, Kernels, Scratch};
    use std::io::{BufRead, Read};

    fn dummy_symbols(syms_len: usize, max_len: usize) -> Symbols {
        Symbols {
            max_len,
            orig_ptr: 0,
            crc: 0,
            seq_to_unseq: [0; 256],
            syms: vec![0u16; syms_len],
            eob: 1,
        }
    }

    fn bz2_compress(data: &[u8], level: u32) -> Vec<u8> {
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        std::io::Write::write_all(&mut enc, data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn sym_open_exact_boundaries() {
        assert!(!sym_open(&dummy_symbols(0, 0)));
        assert!(!sym_open(&dummy_symbols(1, 0)));
        assert!(sym_open(&dummy_symbols(319, 1000)));
        assert!(!sym_open(&dummy_symbols(320, 1000)));
        assert!(!sym_open(&dummy_symbols(321, 1000)));
        assert!(sym_open(&dummy_symbols(287_999, 900_000)));
        assert!(!sym_open(&dummy_symbols(288_000, 900_000)));
    }

    /// The compact pre-route is the `u16` one: a scanned block's `u16` symbols end with its
    /// end-of-block symbol, which the compact bytes leave implicit
    #[test]
    fn sym_open_compact_is_sym_open() {
        for (n, max_len) in [
            (1, 0),
            (1, 1),
            (319, 1000),
            (320, 1000),
            (321, 1000),
            (287_999, 900_000),
            (288_000, 900_000),
            (288_001, 900_000),
        ] {
            // n symbols in all: n - 1 literals, then the end-of-block symbol
            let mut syms = vec![2u16; n - 1];
            syms.push(3);
            let b = Symbols {
                max_len,
                orig_ptr: 0,
                crc: 0,
                seq_to_unseq: [0; 256],
                syms,
                eob: 3,
            };
            let c = crate::block::CompactSymbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: [0; 256],
                syms: crate::block::SymBuf::from_u16_slice(&b.syms, 3),
                eob: 3,
                max_len,
            };
            assert_eq!(
                sym_open_compact(&c),
                sym_open(&b),
                "{n} symbols, bound {max_len}"
            );
        }
    }

    #[test]
    fn takes_open_exact_boundaries() {
        // Out of n / p bounds
        assert!(!SeqRouted::takes_open(true, 1, 0, 0));
        assert!(!SeqRouted::takes_open(true, 50_000, 900_001, 0));
        assert!(!SeqRouted::takes_open(true, 100, 1000, 1000));
        // sym_open = false always routes to Cells
        assert!(!SeqRouted::takes_open(false, 100, 1000, 0));
        assert!(!SeqRouted::takes_open(false, 16, 1000, 0));
        assert!(!SeqRouted::takes_open(false, 209, 1000, 0));
        // Exact lower edge 1/64: 15*64 = 960 < 1000 (false), 16*64 = 1024 >= 1000 (true)
        assert!(!SeqRouted::takes_open(true, 15, 1000, 0));
        assert!(SeqRouted::takes_open(true, 16, 1000, 0));
        assert!(SeqRouted::takes_open(true, 1, 64, 0));
        assert!(!SeqRouted::takes_open(true, 1, 65, 0));
        // Exact upper edge 0.21: 209*100 < 21*1000 (true), 210*100 == 21*1000 (false)
        assert!(SeqRouted::takes_open(true, 209, 1000, 0));
        assert!(!SeqRouted::takes_open(true, 210, 1000, 0));
        assert!(SeqRouted::takes_open(true, 188_999, 900_000, 0));
        assert!(!SeqRouted::takes_open(true, 189_000, 900_000, 0));
    }

    #[test]
    fn mixed_stream_routes_both_and_stays_exact_without_stale_hint() {
        // Construct blocks exercising OpenCells, Cells (r/n < 1/64), high-symbol Cells/column,
        // and repeated reuse across one Scratch<SeqRouted>.
        let open_block = bz2_compress(&b"ab".repeat(64), 9); // r=2, n=128 -> OpenCells
        let cells_sparse = bz2_compress(&b"ab".repeat(120), 9); // r=2, n=240 -> Cells
        let pseudo_text: Vec<u8> = (0..120_000u32)
            .map(|i| {
                b"abcdefghijklmnopqrstuvwxyz ,.\n"
                    [((i.wrapping_mul(2654435761) >> 24) as usize) % 30]
            })
            .collect();
        let text_block = bz2_compress(&pseudo_text, 1); // 100k blocks with high symbol share
        let combined = [
            open_block.clone(),
            cells_sparse.clone(),
            text_block.clone(),
            open_block.clone(),
            cells_sparse.clone(),
        ]
        .concat();

        let ref_cells = decode_with::<crate::cells::Cells>(&combined, Kernels::detect()).unwrap();
        let ref_seg = decode_with::<crate::bwt::Segmented>(&combined, Kernels::detect()).unwrap();
        assert_eq!(ref_cells, ref_seg);

        // Verify public APIs: decode, BzReader::new (read, read_to_end, fill_buf), decode_blocks.
        assert_eq!(crate::decode(&combined).unwrap(), ref_cells);

        let mut out = Vec::new();
        BzReader::new(&combined[..]).read_to_end(&mut out).unwrap();
        assert_eq!(out, ref_cells);

        out.clear();
        let mut r = BzReader::with_kernels(&combined[..], Kernels::scalar());
        loop {
            let chunk = r.fill_buf().unwrap();
            let n = chunk.len();
            if n == 0 {
                break;
            }
            out.extend_from_slice(chunk);
            r.consume(n);
        }
        assert_eq!(out, ref_cells);

        out.clear();
        for span in crate::scan(&combined) {
            let span = span.unwrap();
            crate::decode_blocks(
                &combined,
                span.start_bit,
                span.end_bit,
                span.level,
                Kernels::detect(),
                &mut out,
            )
            .unwrap();
        }
        assert_eq!(out, ref_cells);

        // Verify Scratch<SeqRouted> routing counts and that sym_open never leaks to an unrouted
        // decode_block call.
        let mut sc = Scanner::new(SliceSource(&combined));
        let mut s = Scratch::<SeqRouted>::default();
        let mut syms = Vec::new();
        out.clear();
        while let Event::Block { symbols, .. } = sc.next(syms).unwrap() {
            decode_routed_block(&symbols, Kernels::detect(), &mut s, &mut out).unwrap();
            syms = symbols.syms;
        }
        assert_eq!(out, ref_cells);
        assert!(
            s.open_blocks() >= 2,
            "expected open blocks, got {}",
            s.open_blocks()
        );
        assert!(
            s.cells_blocks() >= 2,
            "expected cells blocks, got {}",
            s.cells_blocks()
        );

        // Direct decode_block without route_block after an Open-routed block must NOT reuse
        // stale sym_open == true; it must safely fall through to Cells.
        let mut sc2 = Scanner::new(SliceSource(&open_block));
        let Event::Block { symbols, .. } = sc2.next(Vec::new()).unwrap() else {
            panic!("expected block");
        };
        let open_before = s.open_blocks();
        let cells_before = s.cells_blocks();
        out.clear();
        decode_block(&symbols, Kernels::detect(), &mut s, &mut out).unwrap();
        assert_eq!(out, b"ab".repeat(64));
        assert_eq!(s.open_blocks(), open_before);
        assert_eq!(s.cells_blocks(), cells_before + 1);
    }

    #[test]
    fn checked_in_text_corpus_never_touches_open_cells() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2");
        if !path.exists() {
            return;
        }
        let data = std::fs::read(&path).unwrap();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut s = Scratch::<SeqRouted>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        while let Event::Block { symbols, .. } = sc.next(syms).unwrap() {
            decode_routed_block(&symbols, Kernels::detect(), &mut s, &mut out).unwrap();
            syms = symbols.syms;
        }
        assert_eq!(s.open_blocks(), 0, "text must never route to OpenCells");
        assert_eq!(s.open_opened(), 0, "OpenCells must not open any text block");
        assert_eq!(
            s.open_capped(),
            0,
            "OpenCells must not even cap-scan any text block"
        );
        assert_eq!(
            out,
            decode_with::<crate::cells::Cells>(&data, Kernels::detect()).unwrap()
        );
    }
}

#[cfg(test)]
mod allocation_tests {
    use super::*;

    /// The words' buffer is a used symbol buffer. Its bytes count as set only while it is the very
    /// allocation that was set, and a tag that names another allocation sets them again.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[test]
    fn miri_words_lie_over_a_symbol_buffer_that_was_set() {
        type K = OpenCellsOf<false>;
        let words = 4096 + 32;
        let (mut syms, mut tag) = (Vec::<u8>::with_capacity(9_000), (0, 0));
        syms.extend_from_slice(&[7; 100]);
        let got = K::prepare_words_overlay(&mut syms, &mut tag, words);
        assert_eq!(got.len(), words);
        assert!(got[..100].iter().all(|&b| b == 7) && got[100..].iter().all(|&b| b == 0));
        assert_eq!(tag, (syms.as_ptr() as usize, syms.capacity()));
        // the next block's symbols, fewer and then more than the words: every byte can be read
        for n in [0, 1, words - 1, words + 1, 9_000] {
            syms.clear();
            syms.extend((0..n).map(|i| i as u8));
            let before = tag;
            let got = K::prepare_words_overlay(&mut syms, &mut tag, words);
            assert!(got[..n.min(words)]
                .iter()
                .enumerate()
                .all(|(i, &b)| b == i as u8));
            std::hint::black_box(got.iter().fold(0, |a, &b| a ^ b));
            assert_eq!((got.len(), tag), (words, before));
        }
        // a buffer that has grown, a new one under an old tag, and one too small
        for mut other in [
            Vec::with_capacity(20_000),
            Vec::with_capacity(9_000),
            Vec::new(),
        ] {
            let mut stale = tag;
            let got = K::prepare_words_overlay(&mut other, &mut stale, words);
            assert!(got.iter().all(|&b| b == 0));
            assert_eq!(stale, (other.as_ptr() as usize, other.capacity()));
        }
    }

    #[test]
    fn open_and_fallback_routes_preserve_the_table_history() {
        let mut kernel = OpenCells::default();
        let mut reference = Segmented::default();
        let mut out = Vec::new();
        let mut expected = Vec::new();
        let mut retained = 0;
        for width in [32, 1, 32, 1] {
            let column: Vec<u8> = (0..4096).map(|i| ((i / width) % 7) as u8).collect();
            let runs = Runs::of_column(&column);
            let before = kernel.opened;
            assert!(kernel.invert_runs(&runs, column.len(), 7, &mut out, Kernels::detect()));
            assert!(reference.invert_runs(
                &runs,
                column.len(),
                7,
                &mut expected,
                Kernels::detect()
            ));
            assert_eq!(out, expected);
            assert_eq!(kernel.took_cells(), width == 32);
            assert_eq!(kernel.took_cells(), kernel.opened > before);
            let buffers = kernel.buffers();
            let table = buffers.iter().find(|b| b.name == "tt").unwrap();
            assert!(table.cap >= retained);
            if width == 1 {
                assert!(table.len >= 4 * column.len());
            } else {
                assert_eq!(
                    table.cap, retained,
                    "open blocks do not grow the fallback table"
                );
            }
            retained = table.cap;
            let inventory = |v: Vec<crate::trace::Buffer>| {
                v.into_iter()
                    .map(|b| (b.name, b.len, b.cap))
                    .collect::<Vec<_>>()
            };
            assert_eq!(inventory(buffers), inventory(kernel.fallback.buffers()));
        }
    }
}

#[cfg(all(test, feature = "out-scratch-flat"))]
mod direct_spell_tests;

#[cfg(all(test, feature = "out-scratch-flat"))]
pub(crate) use out_tail_tour::program::witness;
#[cfg(feature = "out-scratch-flat")]
pub(crate) use out_tail_tour::program::Program;

impl OpenCellsOf<false> {
    /// The links' storage, for a caller that lends it by the block
    pub(crate) fn links(&mut self) -> &mut Vec<u32> {
        &mut self.open.edges
    }

    /// Safe `front-ranks` direct-settle entry point using an explicit `words` scratch slice
    /// so `queues` remains read-only and caller symbols stay intact on constructor refusal.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn invert_ranks_with_words(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        queues: &[u8],
        words: &mut [u8],
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
        settle: bool,
        take: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Option<(Vec<u8>, Option<u32>)> {
        let done = self
            .open
            .run_ranks_with_words(r, queues, words, rle_runs, k, settle, take)?;
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = true;
        }
        #[cfg(test)]
        {
            self.opened += 1;
        }
        Some(done)
    }
}

#[cfg(feature = "out-scratch-flat")]
impl OpenCellsOf<false> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
    ) -> Option<usize> {
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        // The page tape goes to `scratch`; construction uses `work`.
        self.open.rle_meta.enabled = true;
        let built = self.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            work,
            k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        let captured =
            plan.capture::<false>(&mut self.open, n, stats.retained, root, bits, scratch, None);
        if captured.is_some() {
            kernel_hit!(ProgramCaptured);
        }
        captured
    }
}

/// Outcome of the rank-front program step: either finished directly into a claimed `dst`
/// slice (skipping `Frames` and `st.pending`), captured into a pending `Program` tape,
/// failed after claiming `dst` (caller must cancel pool), or refused before claiming `dst`.
#[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
pub(crate) enum RanksPlan {
    Direct(u32),
    Pending(usize),
    DirectFailed,
    Refused,
}

impl<const FORCED: bool> OpenCellsOf<FORCED> {
    /// Overlay `FlatSlice` word tape (`words` bytes) onto dead `syms` buffer without per-block
    /// zeroing when `syms` retains the same allocation previously initialized to `words` bytes.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    fn prepare_words_overlay<'a>(
        syms: &'a mut Vec<u8>,
        tag: &mut (usize, usize),
        words: usize,
    ) -> &'a mut [u8] {
        let cur = (syms.as_ptr() as usize, syms.capacity());
        if cur.1 >= words && *tag == cur && cur.0 != 0 {
            // SAFETY (B5): `tag` travels with `syms`, is written only below, once `[0..words]`
            // of that allocation has been set by `syms.resize(words, 0)`, and `words` is the
            // same for every call on a buffer (`contiguous::WORDS`). So a tag that matches
            // names an allocation whose `[0..words]` was set, unless the buffer was replaced
            // and the new one has the old address and capacity. That cannot happen: where a
            // `SymBuf` is dropped or handed over its tag is cleared, and the one replacement
            // that leaves the tag alone (`joined::head::read`, which frees the old buffer
            // first, so the address can come back) happens only to get a strictly larger
            // capacity. A change there that can keep or lower the capacity must clear the tag.
            // Every writer between that resize and here
            // (`joined::head::read`, `joined::lanes::run`, `block::read_item_compact_with_scratch`,
            // `FlatSlice`) writes only initialized `u8`/`u64` bytes or calls `Vec::clear()`,
            // which leaves `u8` storage initialized. Therefore `[0..words]` is initialized.
            unsafe {
                syms.set_len(words);
            }
        } else {
            if syms.capacity() < words {
                syms.reserve_exact(words - syms.len());
            }
            syms.resize(words, 0);
            *tag = (syms.as_ptr() as usize, syms.capacity());
        }
        &mut syms[..words]
    }
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program_ranks<'a, 'f>(
        &mut self,
        ranks: &mut crate::runs::ranks::Ranks,
        n: usize,
        overlay_words: bool,
        syms: &mut Vec<u8>,
        syms_tag: &mut (usize, usize),
        lent: &mut crate::placed::contiguous::Lent<'f>,
        tape: &mut Vec<&'f mut crate::placed::contiguous::frames::Frame>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        shelf: &crate::placed::contiguous::Shelf<'f>,
        mut claim_dst: impl FnMut(usize) -> Option<&'a mut [u8]>,
    ) -> RanksPlan {
        shelf.build(&mut self.open.edges);
        self.open.rle_meta.enabled = true;
        let built = self.open.seat_strips(ranks).and_then(|ns| {
            let words = if overlay_words {
                Self::prepare_words_overlay(syms, syms_tag, crate::placed::contiguous::WORDS)
            } else {
                shelf.spell(&mut lent.words);
                &mut lent.words[..]
            };
            self.open
                .construct_ranks(ranks, ns, &lent.used[..], words, k.avx2)
        });
        shelf.release_words(overlay_words, syms, syms_tag, &mut lent.words);
        self.open.rle_meta.enabled = false;
        let Some((stats, root, bits)) = built else {
            return RanksPlan::Refused;
        };
        // (the strips are read where the front left them)
        shelf.seated(&mut ranks.strips);
        let m = stats.retained;
        let Some(heads) = ranks.queues.heads.as_ref() else {
            return RanksPlan::Refused;
        };
        let queues = outq::PrefixQueues {
            out: &lent.used[..],
            spill: &ranks.queues.spill,
            heads,
            thin: &ranks.thin.0,
        };
        // (a refused capture starts again from the block's symbols, with no queues)
        let Some(end) = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))
        else {
            return RanksPlan::Refused;
        };
        if out_tail_tour::Arena::can_direct_into(m, end) {
            if let Some(dst) = claim_dst(end) {
                shelf.release_direct(lent);
                let Some(crc) = self.open.tour.try_direct_crc(
                    &mut self.open.edges[..m],
                    root,
                    bits,
                    &self.open.inline16,
                    &self.open.lens,
                    &self.open.spelling,
                    dst,
                    k,
                ) else {
                    return RanksPlan::DirectFailed;
                };
                Program::record_accepted();
                kernel_hit!(ProgramCaptured);
                return RanksPlan::Direct(crc);
            }
        }
        let captured = if shelf.wired(lent, tape, Program::pages(m)) {
            let captured = plan.tape_in(&mut self.open, m, root, bits, end, &mut tape[..]);
            shelf.taped(lent, tape, plan.framed());
            captured
        } else {
            plan.tape_back(&mut self.open, n, m, root, bits, end, scratch)
        };
        match captured {
            Some(len) => {
                kernel_hit!(ProgramCaptured);
                RanksPlan::Pending(len)
            }
            None => RanksPlan::Refused,
        }
    }

    /// `try_program` where `joined::Front` queued the ranks in the contiguous `queues_buf`
    /// buffer (`front-ranks`). Returns `queues_buf` to `shelf` as soon as `Program::edit`
    /// finishes, before direct-claim or `tape_in` runs.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program_ranks_slice<'a, 'f>(
        &mut self,
        ranks: &mut crate::runs::ranks::Ranks,
        n: usize,
        queues_buf: &mut Vec<u8>,
        overlay_words: bool,
        syms: &mut Vec<u8>,
        syms_tag: &mut (usize, usize),
        lent: &mut crate::placed::contiguous::Lent<'f>,
        tape: &mut Vec<&'f mut crate::placed::contiguous::frames::Frame>,
        scratch: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        shelf: &crate::placed::contiguous::Shelf<'f>,
        mut claim_dst: impl FnMut(usize) -> Option<&'a mut [u8]>,
    ) -> RanksPlan {
        shelf.build(&mut self.open.edges);
        self.open.rle_meta.enabled = true;
        let built = self.open.seat_strips(ranks).and_then(|ns| {
            let words = if overlay_words {
                Self::prepare_words_overlay(syms, syms_tag, crate::placed::contiguous::WORDS)
            } else {
                shelf.spell(&mut lent.words);
                &mut lent.words[..]
            };
            self.open
                .construct_ranks(ranks, ns, &queues_buf[..], words, k.avx2)
        });
        shelf.release_words(overlay_words, syms, syms_tag, &mut lent.words);
        self.open.rle_meta.enabled = false;
        let Some((stats, root, bits)) = built else {
            return RanksPlan::Refused;
        };
        // (the strips are read where the front left them)
        shelf.seated(&mut ranks.strips);
        let m = stats.retained;
        let Some(heads) = ranks.queues.heads.as_ref() else {
            return RanksPlan::Refused;
        };
        let queues = outq::PrefixQueues {
            out: &queues_buf[..],
            spill: &ranks.queues.spill,
            heads,
            thin: &ranks.thin.0,
        };
        // (a refused capture starts again from the block's symbols, with no queues)
        let Some(end) = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))
        else {
            return RanksPlan::Refused;
        };
        shelf.queues_done(queues_buf);
        if out_tail_tour::Arena::can_direct_into(m, end) {
            if let Some(dst) = claim_dst(end) {
                shelf.release_direct(lent);
                let Some(crc) = self.open.tour.try_direct_crc(
                    &mut self.open.edges[..m],
                    root,
                    bits,
                    &self.open.inline16,
                    &self.open.lens,
                    &self.open.spelling,
                    dst,
                    k,
                ) else {
                    return RanksPlan::DirectFailed;
                };
                Program::record_accepted();
                kernel_hit!(ProgramCaptured);
                return RanksPlan::Direct(crc);
            }
        }
        let captured = if shelf.wired(lent, tape, Program::pages(m)) {
            let captured = plan.tape_in(&mut self.open, m, root, bits, end, &mut tape[..]);
            shelf.taped(lent, tape, plan.framed());
            captured
        } else {
            plan.tape_back(&mut self.open, n, m, root, bits, end, scratch)
        };
        match captured {
            Some(len) => {
                kernel_hit!(ProgramCaptured);
                RanksPlan::Pending(len)
            }
            None => RanksPlan::Refused,
        }
    }
}

#[cfg(all(test, feature = "retained-ranks"))]
mod retained_e2e_tests {
    use super::*;

    fn pack_records(runs: &[(u8, u32)]) -> (Vec<u16>, Vec<u8>) {
        let mut recs = Vec::new();
        let mut l = Vec::new();
        for &(c, mut w) in runs {
            l.extend(std::iter::repeat(c).take(w as usize));
            while w > 0 {
                let take = w.min(127);
                recs.push((u16::from(c) << 8) | (take as u16));
                w -= take;
            }
        }
        (recs, l)
    }

    type Case = (&'static [(u8, u32)], &'static [u32]);

    #[test]
    fn retained_ranks_end_to_end_matches_plain() {
        let cases: &[Case] = &[
            // thin-only (ns == 0)
            (
                &[(b'a', 5), (b'b', 3), (b'c', 16), (b'a', 2)],
                &[0, 5, 12, 25],
            ),
            // thick run holding primary at start, middle, end
            (
                &[(b'z', 1), (b'a', 40), (b'b', 20), (b'a', 17)],
                &[0, 1, 20, 40, 61, 77],
            ),
            // multi-127 merged thick runs with interleaved thin runs
            (
                &[
                    (0, 130),
                    (1, 3),
                    (2, 260),
                    (1, 16),
                    (0, 18),
                    (255, 45),
                    (1, 1),
                    (0, 127),
                ],
                &[0, 65, 130, 200, 392, 412, 500],
            ),
            // small block forcing short-tape fallback
            (&[(b'x', 20), (b'y', 25)], &[0, 10, 44]),
        ];
        let mut k = Kernel::default();
        let mut out = Vec::new();
        for &(runs, ps) in cases {
            let (recs, l) = pack_records(runs);
            let n = l.len();
            let inj = records_injective(&recs);
            for &p in ps {
                let want = b5::plain(&l, p);
                out.clear();
                let stats = k
                    .try_run_with::<true, true>(&recs, inj, n, p, LIMIT, Cap::NONE, &mut out, false)
                    .expect("no cap");
                assert_eq!(stats.n, n);
                assert_eq!(&out[..n], &want[..], "mismatch for n={n} p={p}");
                // Also verify Wide fallback path
                k.endpoint.force_wide = true;
                out.clear();
                k.try_run_with::<true, true>(&recs, inj, n, p, LIMIT, Cap::NONE, &mut out, false)
                    .expect("no cap wide");
                k.endpoint.force_wide = false;
                assert_eq!(&out[..n], &want[..], "wide mismatch for n={n} p={p}");
            }
        }
    }

    #[cfg(all(
        feature = "retained-ranks",
        any(feature = "atlas-stack", feature = "atlas-fused-seal-wire")
    ))]
    #[test]
    fn composed_retained_and_atlas_matches_plain() {
        // Includes thin-only, thick-run, multi-127, short-tape fallback, and a large block
        // exercising composed `retained-ranks` + `atlas-fused-seal-wire` (and any enabled B/D9/P/S/X/M).
        let mut big = Vec::new();
        for i in 0..400u32 {
            let b = (i % 13) as u8;
            big.push((b, 1 + (i % 15)));
            if i % 10 == 0 {
                big.push(((i % 7) as u8, 25 + (i % 140)));
            }
        }
        type DynCase<'a> = (&'a [(u8, u32)], &'a [u32]);
        let cases: &[DynCase<'_>] = &[
            (
                &[(b'a', 5), (b'b', 3), (b'c', 16), (b'a', 2)],
                &[0, 5, 12, 25],
            ),
            (
                &[(b'z', 1), (b'a', 40), (b'b', 20), (b'a', 17)],
                &[0, 1, 20, 40, 61, 77],
            ),
            (
                &[
                    (0, 130),
                    (1, 3),
                    (2, 260),
                    (1, 16),
                    (0, 18),
                    (255, 45),
                    (1, 1),
                    (0, 127),
                ],
                &[0, 65, 130, 200, 392, 412, 500],
            ),
            (&[(b'x', 20), (b'y', 25)], &[0, 10, 44]),
            (&big, &[0, 123, 1024]),
        ];
        let mut k = Kernel::default();
        let mut out = Vec::new();
        for &(runs, ps) in cases {
            let (recs, l) = pack_records(runs);
            let n = l.len();
            let inj = records_injective(&recs);
            for &p in ps {
                let want = b5::plain(&l, p);
                out.clear();
                let stats = k
                    .try_run_with::<true, true>(&recs, inj, n, p, LIMIT, Cap::NONE, &mut out, false)
                    .expect("no cap");
                assert_eq!(stats.n, n);
                assert_eq!(&out[..n], &want[..], "composed mismatch for n={n} p={p}");
                k.endpoint.force_wide = true;
                out.clear();
                k.try_run_with::<true, true>(&recs, inj, n, p, LIMIT, Cap::NONE, &mut out, false)
                    .expect("no cap wide");
                k.endpoint.force_wide = false;
                assert_eq!(
                    &out[..n],
                    &want[..],
                    "composed wide mismatch for n={n} p={p}"
                );
            }
        }
    }
}
