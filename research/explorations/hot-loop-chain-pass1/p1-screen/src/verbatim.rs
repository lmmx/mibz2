//! VERBATIM copy of the shipped pass-1 slot8 path at master a3dff72abe (`src/open.rs` lines
//! 339-558 and 766-867, `src/open/outq.rs` lines 25-58, 340-547). Mechanical edits only:
//! `pub(super)`/`super::`/`outq::` paths, `#[cfg(test)]` blocks and `feature` cfgs removed,
//! `Heads`/`First`/`Cap` reduced to the fields pass 1 writes, `construct_first_slot8` made a free
//! function taking `&mut Spill, &mut Vec<u32>`.
#![allow(dead_code, clippy::all)]
pub const LIMIT: u32 = 16;
pub mod outq {
use std::cell::Cell;

/// Usable ranks a chunk holds on the shipped path: leaves 16 guard ranks (32 B) at the end of
/// each `2 * STRIDE` byte chunk so any `w <= 16` thin run with `cur + 2*w <= end` writes 32 B
/// safely inside the chunk without hitting `push_slow` (0 overflow chunks on Wikidata)
pub const CHUNK: usize = 1008;
/// Power-of-2 chunk stride (ranks) on the shipped path
pub const STRIDE: usize = 1024;
/// Usable ranks per chunk on the `mtf-fold` path
pub const FOLD_CHUNK: usize = 1008;
/// Power-of-2 chunk stride (ranks) on the `mtf-fold` path
pub const FOLD_STRIDE: usize = 1024;
/// No chunk
const NONE: u32 = u32::MAX;
/// Ranks an epoch holds
pub const EPOCH: u32 = 1 << 16;
/// High bit of `fill[a]` marking an overflow (or not-yet-allocated) chunk when `HAS_GUARD` is
/// enabled: folds `tail < in_out` into the single `f.wrapping_add(w) <= C` check on the fast path
const OVF_BIT: u32 = 1 << 31;

#[derive(Default)]
pub struct Spill {
    pub next: Vec<u32>,
    pub ovf: Vec<u8>,
    pub cuts: Vec<[u32; 256]>,
}
pub struct Heads {
    pub heads: [u32; 256],
    pub in_out: u32,
    pub used_chunks: u32,
}
/// Packed 8-byte per-byte queue write cursor for the split-borrowed `OutQ16` fast path.
///
/// Keeping `cur` and `end` (byte offsets into `out`) in one 2 KiB stack array lets the hot
/// thin-run loop check chunk allocation, in-`out` placement, and guard-zone capacity in a single
/// `cur + 2*w <= end` compare, and lets `thin[a]` be derived lazily on cold events rather than
/// updated with a random read-modify-write on every thin run.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Slot8 {
    /// Current byte offset inside `out` for the next rank write (`0` when unallocated or overflow)
    pub cur: u32,
    /// Exclusive byte end of usable area in current chunk (`base + 2 * C`; `0` when unallocated or overflow)
    pub end: u32,
}

/// Cold `OutQ16` state split out of the hot thin-run loop so LLVM hoists `out.ptr`/`out.len()`,
/// `slots`, and `m` in registers with zero stack reloads in `#![forbid(unsafe_code)]`.
pub struct OutQMeta<'a, const C: usize, const STRIDE: usize> {
    spill: &'a mut Spill,
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    /// Ranks written in the current overflow chunk (valid only when `slots[a].end == 0 && heads[a] != NONE`)
    ovf_fill: [u32; 256],
    /// Committed `in_out` chunk rank capacity plus exact ranks written into overflow chunks.
    /// Invariant: `thin[a] == cap_thin[a] - ((slots[a].end - slots[a].cur) >> 1)` at every point.
    cap_thin: [u32; 256],
    limit: u32,
    over: bool,
}

#[inline(always)]
fn write_up_to_4(dst: &mut [u8], mut v: u16) {
    let mut it = dst.chunks_exact_mut(2);
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
        v = v.wrapping_add(1);
    }
    if let Some(d) = it.next() {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

/// Write 16 consecutive `u16` low ranks starting at `lo` into a 32-byte slice (branchless SSE2).
#[inline(always)]
pub fn write_iota16(dst: &mut [u8], lo: u16) {
    let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
    for (d, v) in dst.chunks_exact_mut(2).zip(iota) {
        d.copy_from_slice(&v.to_le_bytes());
    }
}

impl<'a, const C: usize, const STRIDE: usize> OutQMeta<'a, C, STRIDE> {
    const BYTES: usize = 2 * STRIDE;

    pub fn new(out_len: usize, spill: &'a mut Spill, limit: u32) -> Self {
        const { assert!(C + 16 <= STRIDE) };
        spill.ovf.clear();
        spill.cuts.clear();
        OutQMeta {
            in_out: (out_len / Self::BYTES) as u32,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    pub fn thin_of(&self, slots: &[Slot8; 256], a: usize) -> u32 {
        let s = slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    pub fn all_thin(&self, slots: &[Slot8; 256]) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(slots, a))
    }

    pub fn over(&self) -> bool {
        self.over
    }

    pub fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
            used_chunks: self.chunks,
        }
    }

    fn take_chunk(&mut self, slots: &mut [Slot8; 256], a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * Self::BYTES;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * Self::BYTES) as u32;
            slots[a] = Slot8 {
                cur: base,
                end: base + (2 * C) as u32,
            };
            self.cap_thin[a] += C as u32;
        } else {
            slots[a] = Slot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }

    #[cold]
    #[inline(never)]
    pub fn push_slow(
        &mut self,
        out: &mut [u8],
        slots: &mut [Slot8; 256],
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == NONE {
                    C
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                C - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == C {
                self.take_chunk(slots, a);
            }
            let s = slots[a];
            let lo = m & (EPOCH - 1);
            if s.end != 0 {
                let rem = (s.end - s.cur) >> 1;
                let take = left.min(rem).min(EPOCH - lo).min(4);
                let cur = s.cur as usize;
                let dst = &mut out[cur..cur + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                slots[a].cur = s.cur + 2 * take;
                m += take;
                left -= take;
            } else {
                let f = self.ovf_fill[a] as usize;
                let take = left.min((C - f) as u32).min(EPOCH - lo).min(4);
                let id = self.tails[a];
                let base = (id - self.in_out) as usize * Self::BYTES + 2 * f;
                let dst = &mut self.spill.ovf[base..base + 2 * (take as usize)];
                write_up_to_4(dst, lo as u16);
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
                m += take;
                left -= take;
            }
            if m % EPOCH == 0 {
                let cut = self.all_thin(slots);
                self.spill.cuts.push(cut);
            }
        }
    }
}
}
use outq::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
}
#[derive(Clone, Copy)]
pub struct Cap { pub m: u32, pub strips: usize }
pub struct StripState<'a> {
    pub edges: &'a mut Vec<u32>,
    pub ns: usize,
    pub cap_strips: usize,
    pub thick: [u32; 256],
    pub thick_rows: [u32; 256],
    pub mark: u32,
    pub mark_byte: u8,
    pub merged: usize,
}

impl StripState<'_> {
    #[cold]
    #[inline(never)]
    pub fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    pub fn push_strip(&mut self, c: u8, x: u32, w: u32, thin_a: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                self.grow_edges(at);
            }
            self.edges[at..at + 3].copy_from_slice(&[
                x,
                thin_a + self.thick_rows[a],
                (w << 8) | u32::from(c),
            ]);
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
pub fn take_thick(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, { CHUNK }, { STRIDE }>,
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
pub fn records_injective(records: &[u16]) -> bool {
    let mut bad = false;
    for (&a, &b) in records.iter().zip(&records[records.len().min(1)..]) {
        bad |= ((a ^ b) < 0x100) & ((a & 0xFF) != 127);
    }
    !bad
}

/// Zero-spill safe-Rust hot loop over one batch of injective run records (`w <= LIMIT` never merges).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn process_chunk_slot8<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, { CHUNK }, { STRIDE }>,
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
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                write_iota16(&mut out[cur..cur + 32], m as u16);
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
/// - Caller verified AVX2 (`k.avx2`) and `2 * STRIDE <= out.len() <= (u32::MAX - 64) as usize`.
/// - `OutQMeta` maintains that for every `a in 0..256`, either `slots[a] == Slot8 { cur: 0, end: 0 }`
///   (so `cur + 32 == 32 <= 2 * STRIDE <= out.len()`) or `slots[a].cur <= slots[a].end <= out.len() - 32`
///   because `CHUNK + 16 <= STRIDE` (32-byte guard zone at the end of every in-`out` chunk).
/// - Because `w <= LIMIT == 16`, `s.cur + (w << 1)` cannot overflow `u32`, and `next_cur <= s.end`
///   implies `s.cur as usize + 32 <= out.len()`.
#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub unsafe fn process_chunk_slot8_avx2<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [Slot8; 256],
    meta: &mut OutQMeta<'_, { CHUNK }, { STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86 as arch;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64 as arch;

    debug_assert!(out.len() >= 2 * STRIDE && out.len() <= (u32::MAX - 64) as usize);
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
            let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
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
    pub fn construct_first_slot8(
        spill: &mut Spill,
        edges: &mut Vec<u32>,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
        avx2: bool,
    ) -> (First, usize, Heads, bool) {
        const BATCH: usize = 256;
        let mut slots = [Slot8::default(); 256];
        let mut meta = OutQMeta::<{ CHUNK }, { STRIDE }>::new(
            out.len(),
            spill,
            cap.m,
        );
        let mut st = StripState {
            edges,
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
                let use_avx2 =
            avx2 && out.len() >= 2 * STRIDE && out.len() <= (u32::MAX - 64) as usize;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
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
