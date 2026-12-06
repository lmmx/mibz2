#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` OpenCells kernel for `packed32-limit-l2-overlay-open`:
//! - **M1 (`direct-packed32-adaptive-limit-open`)**: Direct `PackedWord32` emission inside
//!   `endpoint::induced_aos6_p32` (`INLINE_P32 = 31`, zero `inline16`, zero `lens`, zero
//!   post-hoc `build_words32`) parameterized across `LIMIT ∈ 4..=32`.
//! - **M2 (`lifetime-overlaid-zero-memset-open-arena`)**: Native `&mut [u16]` `OutQ16`
//!   (`outq_u16`, `512`-rank or `1024`-rank chunks) sharing ONE persistent zero-memset
//!   `shared_u16: Vec<u16>` with Phase 3–4 `cycle_tape` (zero `outq_buf`, zero separate
//!   `own_tape`, zero per-block `memset(0)`).
//! - **M3 (`bounds-free-padded-chase-composed-open`)**: Power-of-2-safe masked `chase_batch`
//!   (`edges[(jj[i] & mask) as usize]`) with configurable `K`, `A`, `SLAB`, and `Single`/`Dual2`
//!   `PackedWord32` leaf.

pub mod cycle_tape;
mod endpoint;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
mod outq;
#[allow(dead_code, clippy::manual_is_multiple_of)]
mod outq_u16;

use std::time::Instant;

use mibz2::{crc, rle, ErrorKind, Kernels};

pub use cycle_tape::{CycleConfig, PhaseTiming, SpellLeaf};

pub const INLINE: usize = 16;
pub(super) const LONG: u8 = u8::MAX;

const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M_16: u32 = 256_000;
const DENSE_M_WIDE: u32 = 285_000;
const DENSE_STRIPS_16: usize = 16_384;
const DENSE_STRIPS_LOW: usize = 65_536;

/// Persistent private `OutQ16` buffer size for matched `#2462 V6` control (`934 KiB`).
const PRIV_HOT_OUTQ_BYTES: usize = 934 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutqMode {
    /// Control `C2_defoutq_p32`: deferred `out.resize(bound+16, 0)` on Open promotion,
    /// `outq::QueuesOf` inside `out`, separate `own_tape`.
    DeferredOut,
    /// Control `C3_v6_priv_p32`: persistent `934 KiB` `outq_buf` + `outq::QueuesOf`,
    /// separate `own_tape` (exact `#2462 V6` + `#2434 V3B` control).
    PrivateHotOutq,
    /// M2 (`512`-rank / `1 KiB` chunks): ONE persistent zero-memset `shared_u16` overlaid across
    /// Phase 1–2 `QueuesU16<C512_*, S512>` and Phase 3–4 `cycle_tape`.
    OverlayU16Chunk512,
    /// M2 (`1024`-rank / `2 KiB` chunks): ONE persistent zero-memset `shared_u16` overlaid across
    /// Phase 1–2 `QueuesU16<C1024_*, S1024>` and Phase 3–4 `cycle_tape`.
    OverlayU16Chunk1024,
    /// M2 `0 B` extra OutQ heap ablation (`#2462 V6c`): `outq::QueuesOf` inside `out` retaining
    /// initialized `out` length across reuse (zero per-block `memset(0)`), separate `own_tape`.
    Slot4OutqNoClear,
}

impl OutqMode {
    pub fn name(self) -> &'static str {
        match self {
            OutqMode::DeferredOut => "defoutq",
            OutqMode::PrivateHotOutq => "priv934",
            OutqMode::OverlayU16Chunk512 => "ovl512",
            OutqMode::OverlayU16Chunk1024 => "ovl1024",
            OutqMode::Slot4OutqNoClear => "noclear",
        }
    }

    #[inline]
    pub fn is_overlay_u16(self) -> bool {
        matches!(
            self,
            OutqMode::OverlayU16Chunk512 | OutqMode::OverlayU16Chunk1024
        )
    }

    #[inline]
    pub fn uses_out_for_outq(self) -> bool {
        matches!(self, OutqMode::DeferredOut | OutqMode::Slot4OutqNoClear)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenConfig {
    pub limit: u32,
    pub direct_p32: bool,
    pub outq_mode: OutqMode,
    pub cycle: CycleConfig,
    pub collect_anatomy: bool,
}

impl OpenConfig {
    pub const C2_DEFOUTQ_P32: Self = Self {
        limit: 16,
        direct_p32: false,
        outq_mode: OutqMode::DeferredOut,
        cycle: CycleConfig::DEFAULT_A32_K12_S16,
        collect_anatomy: false,
    };

    pub const C3_V6_PRIV_P32: Self = Self {
        limit: 16,
        direct_p32: false,
        outq_mode: OutqMode::PrivateHotOutq,
        cycle: CycleConfig::DEFAULT_A32_K12_S16,
        collect_anatomy: false,
    };

    pub fn label(self) -> String {
        let p = if self.direct_p32 { "dp32" } else { "post32" };
        let m = if self.cycle.masked_chase {
            "msk"
        } else {
            "chk"
        };
        let l = match self.cycle.leaf {
            SpellLeaf::P32Single => "s1",
            SpellLeaf::P32Dual2 => "d2",
        };
        format!(
            "L{}_{}_{}_a{}k{}s{}_{}_{}",
            self.limit,
            p,
            self.outq_mode.name(),
            self.cycle.anchors,
            self.cycle.lanes,
            self.cycle.slab_bytes / 1024,
            l,
            m
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenAnatomy {
    pub blocks: usize,
    pub sum_n: u64,
    pub sum_m: u64,
    pub sum_ns: u64,
    pub sum_words: u64,
    pub sum_long_words: u64,
    pub sum_edges_bytes: u64,
    pub sum_words32_bytes: u64,
    pub sum_spelling_bytes: u64,
    pub ovf_chunks: usize,
    pub induced_ns: u64,
    pub build_p32_ns: u64,
    pub pass2_wire_ns: u64,
    pub phase_a_ns: u64,
    pub phase_b_ns: u64,
}

impl OpenAnatomy {
    pub fn merge(&mut self, other: &Self) {
        self.blocks += other.blocks;
        self.sum_n += other.sum_n;
        self.sum_m += other.sum_m;
        self.sum_ns += other.sum_ns;
        self.sum_words += other.sum_words;
        self.sum_long_words += other.sum_long_words;
        self.sum_edges_bytes += other.sum_edges_bytes;
        self.sum_words32_bytes += other.sum_words32_bytes;
        self.sum_spelling_bytes += other.sum_spelling_bytes;
        self.ovf_chunks += other.ovf_chunks;
        self.induced_ns += other.induced_ns;
        self.build_p32_ns += other.build_p32_ns;
        self.pass2_wire_ns += other.pass2_wire_ns;
        self.phase_a_ns += other.phase_a_ns;
        self.phase_b_ns += other.phase_b_ns;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenHeapBreakdown {
    pub edges_bytes: usize,
    pub shared_u16_bytes: usize,
    pub own_tape_bytes: usize,
    pub outq_buf_bytes: usize,
    pub spill_bytes: usize,
    pub words32_bytes: usize,
    pub inline16_lens_bytes: usize,
    pub spelling_bytes: usize,
    pub bands_bytes: usize,
    pub endpoint_bytes: usize,
    pub tape_meta_bytes: usize,
    pub total_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    #[inline]
    pub fn dense(n: usize, limit: u32) -> Cap {
        if limit < 16 {
            Cap {
                m: DENSE_M_16.min((n as u64 * 27 / 100) as u32),
                strips: DENSE_STRIPS_LOW,
            }
        } else if limit == 16 {
            Cap {
                m: DENSE_M_16.min((n as u64 * 27 / 100) as u32),
                strips: DENSE_STRIPS_16,
            }
        } else {
            Cap {
                m: DENSE_M_WIDE.min((n as u64 * 32 / 100) as u32),
                strips: DENSE_STRIPS_16,
            }
        }
    }
}

#[inline]
pub fn open_cap(cap127_recs: usize, n: usize, p: u32, limit: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        None
    } else if cap127_recs * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if cap127_recs * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n, limit))
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub(super) struct Strip {
    pub(super) from: u32,
    pub(super) to: u32,
    pub(super) width: u32,
    pub(super) byte: u8,
}

impl Strip {
    #[inline(always)]
    pub(super) fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Band(u64);

impl Band {
    #[inline(always)]
    pub(super) fn new(end: u32, dst: u32, code: u32) -> Self {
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

#[derive(Clone, Copy)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
}

impl Default for First {
    fn default() -> Self {
        Self {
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

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[inline(always)]
fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut take: impl FnMut(u8, u32, u32, bool),
) {
    if p < pos || p >= pos + width || width <= limit {
        take(c, pos, width, width <= limit);
        return;
    }
    if p > pos {
        let before = p - pos;
        take(c, pos, before, before <= limit);
    }
    take(c, p, 1, true);
    if p + 1 < pos + width {
        let after = pos + width - (p + 1);
        take(c, p + 1, after, after <= limit);
    }
}

pub(super) fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0u8; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

pub(super) fn long_slot_8(start: u32, end: u32) -> [u8; 8] {
    let mut slot = [0u8; 8];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

pub(super) fn long_word<'a>(slot: &[u8], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

pub(super) fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 || lens.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0u8; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

pub(super) fn begin_words32(words: usize, words32: &mut Vec<[u8; 32]>) {
    if words32.len() < 256 || words32[0][31] != 1 {
        words32.clear();
        words32.extend((0..=255u8).map(|c| {
            let mut v = [0u8; 32];
            v[0] = c;
            v[31] = 1;
            v
        }));
    }
    words32.truncate(256);
    words32.reserve_exact(words);
}

/// Control post-hoc `PackedWord32` builder from `inline16 + lens + spelling` (matched `#2434 V3B`).
#[inline(never)]
fn build_words32_from_inline16(
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    words32: &mut Vec<[u8; 32]>,
) {
    let nw = lens.len();
    words32.clear();
    if words32.capacity() < nw {
        words32.reserve(nw - words32.capacity());
    }
    for (w16, &wl) in inline16.iter().zip(lens.iter()) {
        let mut w32 = [0u8; 32];
        if wl != LONG {
            w32[..INLINE].copy_from_slice(w16);
            w32[31] = wl;
        } else {
            let start = u32::from_le_bytes(w16[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w16[4..8].try_into().unwrap()) as usize;
            let wlen = end - start;
            if wlen < 32 {
                w32[..wlen].copy_from_slice(&spelling[start..end]);
                w32[31] = wlen as u8;
            } else {
                w32[..8].copy_from_slice(&w16[..8]);
                w32[31] = LONG;
            }
        }
        words32.push(w32);
    }
}

#[inline]
fn shared_u16_target_len(mode: OutqMode, limit: u32) -> usize {
    match mode {
        OutqMode::OverlayU16Chunk512 => {
            if limit <= 8 {
                // 512 chunks * 512 u16 = 262,144 u16 = 512 KiB
                512 * outq_u16::S512
            } else if limit <= 16 {
                // 560 chunks * 512 u16 = 286,720 u16 = 560 KiB
                560 * outq_u16::S512
            } else {
                // 608 chunks * 512 u16 = 311,296 u16 = 608 KiB
                608 * outq_u16::S512
            }
        }
        OutqMode::OverlayU16Chunk1024 => {
            if limit <= 16 {
                // 448 chunks * 1024 u16 = 458,752 u16 = 896 KiB
                448 * outq_u16::S1024
            } else {
                // 480 chunks * 1024 u16 = 491,520 u16 = 960 KiB
                480 * outq_u16::S1024
            }
        }
        _ => 0,
    }
}

/// Deferred Open stream parts handed to `StreamOpenSink`. Nothing is allocated or touched
/// until prefix admission actually promotes the block to `DirectOpenPass1`.
pub struct DeferredStreamParts<'a> {
    out: &'a mut Vec<u8>,
    outq_buf: &'a mut Vec<u8>,
    shared_u16: &'a mut Vec<u16>,
    spill_bytes: &'a mut outq::Spill,
    spill_u16: &'a mut outq_u16::SpillU16,
    edges: &'a mut Vec<u32>,
    outq_mode: OutqMode,
    limit: u32,
}

impl<'a> DeferredStreamParts<'a> {
    pub fn start_pass(self, p: u32, n_bound: u32, cap_strips: usize) -> StreamPass<'a> {
        let edges = self.edges;
        let mode = self.outq_mode;
        let limit = self.limit;
        match mode {
            OutqMode::DeferredOut => {
                let need = (n_bound as usize) + 16;
                self.out.resize(need, 0);
                if limit <= 16 {
                    StreamPass::BytesFold(StreamPassBytes::new(
                        self.out,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::BytesWide(StreamPassBytes::new(
                        self.out,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
            OutqMode::Slot4OutqNoClear => {
                let need = (n_bound as usize) + 16;
                if self.out.len() < need {
                    self.out.resize(need, 0);
                }
                if limit <= 16 {
                    StreamPass::BytesFold(StreamPassBytes::new(
                        self.out,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::BytesWide(StreamPassBytes::new(
                        self.out,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
            OutqMode::PrivateHotOutq => {
                if self.outq_buf.len() < PRIV_HOT_OUTQ_BYTES {
                    if self.outq_buf.capacity() < PRIV_HOT_OUTQ_BYTES {
                        self.outq_buf
                            .reserve_exact(PRIV_HOT_OUTQ_BYTES - self.outq_buf.len());
                    }
                    self.outq_buf.resize(PRIV_HOT_OUTQ_BYTES, 0);
                }
                if limit <= 16 {
                    StreamPass::BytesFold(StreamPassBytes::new(
                        self.outq_buf,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::BytesWide(StreamPassBytes::new(
                        self.outq_buf,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
            OutqMode::OverlayU16Chunk512 => {
                let target = shared_u16_target_len(mode, limit);
                if self.shared_u16.len() < target {
                    if self.shared_u16.capacity() < target {
                        self.shared_u16
                            .reserve_exact(target - self.shared_u16.len());
                    }
                    self.shared_u16.resize(target, 0);
                }
                if limit <= 8 {
                    StreamPass::U16C512L8(StreamPassU16::new(
                        self.shared_u16,
                        self.spill_u16,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else if limit <= 16 {
                    StreamPass::U16C512L16(StreamPassU16::new(
                        self.shared_u16,
                        self.spill_u16,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::U16C512L32(StreamPassU16::new(
                        self.shared_u16,
                        self.spill_u16,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
            OutqMode::OverlayU16Chunk1024 => {
                let target = shared_u16_target_len(mode, limit);
                if self.shared_u16.len() < target {
                    if self.shared_u16.capacity() < target {
                        self.shared_u16
                            .reserve_exact(target - self.shared_u16.len());
                    }
                    self.shared_u16.resize(target, 0);
                }
                if limit <= 16 {
                    StreamPass::U16C1024L16(StreamPassU16::new(
                        self.shared_u16,
                        self.spill_u16,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::U16C1024L32(StreamPassU16::new(
                        self.shared_u16,
                        self.spill_u16,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
        }
    }
}

enum StreamHeads {
    BytesFold(outq::Heads),
    BytesWide(outq::Heads),
    U16C512L8(outq_u16::HeadsU16),
    U16C512L16(outq_u16::HeadsU16),
    U16C512L32(outq_u16::HeadsU16),
    U16C1024L16(outq_u16::HeadsU16),
    U16C1024L32(outq_u16::HeadsU16),
}

pub struct StreamPassDone {
    pub f: First,
    pub ns: usize,
    pub over: bool,
    heads: StreamHeads,
}

struct StreamPassBytes<'a, const C: usize, const STRIDE: usize> {
    queues: outq::QueuesOf<'a, C, STRIDE>,
    edges: &'a mut Vec<u32>,
    f: First,
    ns: usize,
    cap_strips: usize,
    limit: u32,
    p: u32,
    pos: u32,
    c: u8,
    width: u32,
}

impl<'a, const C: usize, const STRIDE: usize> StreamPassBytes<'a, C, STRIDE> {
    fn new(
        buf: &'a mut [u8],
        spill: &'a mut outq::Spill,
        edges: &'a mut Vec<u32>,
        p: u32,
        m_limit: u32,
        cap_strips: usize,
        limit: u32,
    ) -> Self {
        Self {
            queues: outq::QueuesOf::new(buf, spill, m_limit),
            edges,
            f: First::default(),
            ns: 0,
            cap_strips,
            limit,
            p,
            pos: 0,
            c: 0,
            width: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let to = (self.edges.len() * 3 / 2).max(at + 3).max(4096);
        self.edges.resize(to, 0);
    }

    #[inline(always)]
    fn piece_slot8(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            if p.wrapping_sub(x) < w {
                self.f.mark = self.f.m + (p - x);
                self.f.mark_byte = c;
            }
            self.queues.push_slot8(a, self.f.m, w);
            self.f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let thin_a = self.queues.exact_thin_a(a);
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    thin_a + self.f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[inline(always)]
    fn piece_wide(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            if p.wrapping_sub(x) < w {
                self.f.mark = self.f.m + (p - x);
                self.f.mark_byte = c;
            }
            self.queues.push(a, self.f.m, w, &self.f.thin);
            self.f.thin[a] += w;
            self.f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    self.f.thin[a] + self.f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked_slot8(&mut self, c: u8, pos: u32, width: u32, p: u32) {
        let lim = self.limit;
        split(c, pos, width, p, lim, |c, x, w, keep| {
            self.piece_slot8(c, x, w, keep, p)
        });
    }

    #[cold]
    #[inline(never)]
    fn take_marked_wide(&mut self, c: u8, pos: u32, width: u32, p: u32) {
        let lim = self.limit;
        split(c, pos, width, p, lim, |c, x, w, keep| {
            self.piece_wide(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn take_slot8(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= self.limit {
            self.piece_slot8(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece_slot8(c, pos, width, false, self.p);
        } else {
            self.take_marked_slot8(c, pos, width, self.p);
        }
    }

    #[inline(always)]
    fn take_wide(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= self.limit {
            self.piece_wide(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece_wide(c, pos, width, false, self.p);
        } else {
            self.take_marked_wide(c, pos, width, self.p);
        }
    }

    fn push_batch_slot8(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if !injective {
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if self.width == 0 {
                    self.c = c;
                    self.width = w;
                } else if c == self.c {
                    self.width += w;
                } else {
                    let (pc, pp, pw) = (self.c, self.pos, self.width);
                    self.pos += pw;
                    self.c = c;
                    self.width = w;
                    self.take_slot8(pc, pp, pw);
                }
            }
            return;
        }
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take_slot8(pc, pp, pw);
        }
        let no_epoch = (self.f.m & 0xFFFF) + (runs.len() as u32) * self.limit < (1 << 16);
        let no_mark = if self.p < self.pos {
            true
        } else {
            let mut span = 0u32;
            for &pk in runs {
                span = span.wrapping_add(pk & 0x00FF_FFFF);
            }
            self.p.wrapping_sub(self.pos) >= span
        };
        match (no_mark, no_epoch) {
            (true, true) => self.push_slot8_inner::<true, true>(runs),
            (true, false) => self.push_slot8_inner::<true, false>(runs),
            (false, true) => self.push_slot8_inner::<false, true>(runs),
            (false, false) => self.push_slot8_inner::<false, false>(runs),
        }
    }

    #[inline(never)]
    fn push_slot8_inner<const NO_MARK: bool, const NO_EPOCH: bool>(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        let lim = self.limit;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= lim {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues.push_thin_slot8::<NO_EPOCH>(a, m, width);
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece_slot8(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked_slot8(c, cur, width, p);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    fn push_batch_wide(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if !injective {
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if self.width == 0 {
                    self.c = c;
                    self.width = w;
                } else if c == self.c {
                    self.width += w;
                } else {
                    let (pc, pp, pw) = (self.c, self.pos, self.width);
                    self.pos += pw;
                    self.c = c;
                    self.width = w;
                    self.take_wide(pc, pp, pw);
                }
            }
            return;
        }
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take_wide(pc, pp, pw);
        }
        let no_epoch = (self.f.m & 0xFFFF) + (runs.len() as u32) * self.limit < (1 << 16);
        let no_mark = if self.p < self.pos {
            true
        } else {
            let mut span = 0u32;
            for &pk in runs {
                span = span.wrapping_add(pk & 0x00FF_FFFF);
            }
            self.p.wrapping_sub(self.pos) >= span
        };
        match (no_mark, no_epoch) {
            (true, true) => self.push_wide_inner::<true, true>(runs),
            (true, false) => self.push_wide_inner::<true, false>(runs),
            (false, true) => self.push_wide_inner::<false, true>(runs),
            (false, false) => self.push_wide_inner::<false, false>(runs),
        }
    }

    #[inline(never)]
    fn push_wide_inner<const NO_MARK: bool, const NO_EPOCH: bool>(&mut self, runs: &[u32]) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        let lim = self.limit;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= lim {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                self.queues
                    .push_thin_wide::<NO_EPOCH>(a, m, width, &self.f.thin);
                self.f.thin[a] += width;
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece_wide(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked_wide(c, cur, width, p);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    fn finish_slot8(mut self) -> (First, usize, bool, outq::Heads) {
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take_slot8(pc, pp, pw);
        }
        for a in 0..256 {
            self.f.thin[a] = self.queues.exact_thin_a(a);
        }
        let over = self.queues.over();
        let heads = self.queues.heads();
        (self.f, self.ns, over, heads)
    }

    fn finish_wide(mut self) -> (First, usize, bool, outq::Heads) {
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take_wide(pc, pp, pw);
        }
        let over = self.queues.over();
        let heads = self.queues.heads();
        (self.f, self.ns, over, heads)
    }
}

struct StreamPassU16<'a, const C: usize, const STRIDE: usize> {
    queues: outq_u16::QueuesU16<'a, C, STRIDE>,
    edges: &'a mut Vec<u32>,
    f: First,
    ns: usize,
    cap_strips: usize,
    limit: u32,
    p: u32,
    pos: u32,
    c: u8,
    width: u32,
}

impl<'a, const C: usize, const STRIDE: usize> StreamPassU16<'a, C, STRIDE> {
    fn new(
        buf: &'a mut [u16],
        spill: &'a mut outq_u16::SpillU16,
        edges: &'a mut Vec<u32>,
        p: u32,
        m_limit: u32,
        cap_strips: usize,
        limit: u32,
    ) -> Self {
        Self {
            queues: outq_u16::QueuesU16::new(buf, spill, m_limit),
            edges,
            f: First::default(),
            ns: 0,
            cap_strips,
            limit,
            p,
            pos: 0,
            c: 0,
            width: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let to = (self.edges.len() * 3 / 2).max(at + 3).max(4096);
        self.edges.resize(to, 0);
    }

    #[inline(always)]
    fn piece(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            if p.wrapping_sub(x) < w {
                self.f.mark = self.f.m + (p - x);
                self.f.mark_byte = c;
            }
            self.queues.push_slot8(a, self.f.m, w);
            self.f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let thin_a = self.queues.exact_thin_a(a);
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    thin_a + self.f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked(&mut self, c: u8, pos: u32, width: u32, p: u32) {
        let lim = self.limit;
        split(c, pos, width, p, lim, |c, x, w, keep| {
            self.piece(c, x, w, keep, p)
        });
    }

    #[inline(always)]
    fn take(&mut self, c: u8, pos: u32, width: u32) {
        self.f.runs += 1;
        if width <= self.limit {
            self.piece(c, pos, width, true, self.p);
            return;
        }
        if self.p.wrapping_sub(pos) >= width {
            self.piece(c, pos, width, false, self.p);
        } else {
            self.take_marked(c, pos, width, self.p);
        }
    }

    fn push_batch<const WMAX: u32>(&mut self, runs: &[u32], injective: bool) {
        if runs.is_empty() {
            return;
        }
        if !injective {
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if self.width == 0 {
                    self.c = c;
                    self.width = w;
                } else if c == self.c {
                    self.width += w;
                } else {
                    let (pc, pp, pw) = (self.c, self.pos, self.width);
                    self.pos += pw;
                    self.c = c;
                    self.width = w;
                    self.take(pc, pp, pw);
                }
            }
            return;
        }
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take(pc, pp, pw);
        }
        let no_epoch = (self.f.m & 0xFFFF) + (runs.len() as u32) * self.limit < (1 << 16);
        let no_mark = if self.p < self.pos {
            true
        } else {
            let mut span = 0u32;
            for &pk in runs {
                span = span.wrapping_add(pk & 0x00FF_FFFF);
            }
            self.p.wrapping_sub(self.pos) >= span
        };
        match (no_mark, no_epoch) {
            (true, true) => self.push_inner::<WMAX, true, true>(runs),
            (true, false) => self.push_inner::<WMAX, true, false>(runs),
            (false, true) => self.push_inner::<WMAX, false, true>(runs),
            (false, false) => self.push_inner::<WMAX, false, false>(runs),
        }
    }

    #[inline(never)]
    fn push_inner<const WMAX: u32, const NO_MARK: bool, const NO_EPOCH: bool>(
        &mut self,
        runs: &[u32],
    ) {
        let mut cur = self.pos;
        let mut m = self.f.m;
        let p = self.p;
        let lim = self.limit;
        self.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= lim {
                let a = usize::from(c);
                if !NO_MARK && p.wrapping_sub(cur) < width {
                    self.f.mark = m + (p - cur);
                    self.f.mark_byte = c;
                }
                if WMAX == 8 {
                    self.queues.push_slot8_w8::<NO_EPOCH>(a, m, width);
                } else if WMAX == 16 {
                    self.queues.push_slot8_w16::<NO_EPOCH>(a, m, width);
                } else {
                    self.queues.push_slot8_w32::<NO_EPOCH>(a, m, width);
                }
                m += width;
            } else if NO_MARK || p.wrapping_sub(cur) >= width {
                self.piece(c, cur, width, false, p);
            } else {
                self.f.m = m;
                self.take_marked(c, cur, width, p);
                m = self.f.m;
            }
            cur += width;
        }
        self.f.m = m;
        self.pos = cur;
    }

    fn finish(mut self) -> (First, usize, bool, outq_u16::HeadsU16) {
        if self.width != 0 {
            let (pc, pp, pw) = (self.c, self.pos, self.width);
            self.pos += pw;
            self.width = 0;
            self.take(pc, pp, pw);
        }
        self.f.thin = self.queues.exact_thin_all();
        let over = self.queues.over();
        let heads = self.queues.heads();
        (self.f, self.ns, over, heads)
    }
}

#[allow(private_interfaces)]
pub enum StreamPass<'a> {
    BytesFold(StreamPassBytes<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>),
    BytesWide(StreamPassBytes<'a, { outq::WIDE_CHUNK }, { outq::WIDE_STRIDE }>),
    U16C512L8(StreamPassU16<'a, { outq_u16::C512_L8 }, { outq_u16::S512 }>),
    U16C512L16(StreamPassU16<'a, { outq_u16::C512_L16 }, { outq_u16::S512 }>),
    U16C512L32(StreamPassU16<'a, { outq_u16::C512_L32 }, { outq_u16::S512 }>),
    U16C1024L16(StreamPassU16<'a, { outq_u16::C1024_L16 }, { outq_u16::S1024 }>),
    U16C1024L32(StreamPassU16<'a, { outq_u16::C1024_L32 }, { outq_u16::S1024 }>),
}

impl StreamPass<'_> {
    #[inline]
    pub fn push_batch(&mut self, runs: &[u32], injective: bool) {
        match self {
            StreamPass::BytesFold(p) => p.push_batch_slot8(runs, injective),
            StreamPass::BytesWide(p) => p.push_batch_wide(runs, injective),
            StreamPass::U16C512L8(p) => p.push_batch::<8>(runs, injective),
            StreamPass::U16C512L16(p) => p.push_batch::<16>(runs, injective),
            StreamPass::U16C512L32(p) => p.push_batch::<32>(runs, injective),
            StreamPass::U16C1024L16(p) => p.push_batch::<16>(runs, injective),
            StreamPass::U16C1024L32(p) => p.push_batch::<32>(runs, injective),
        }
    }

    pub fn finish(self) -> StreamPassDone {
        match self {
            StreamPass::BytesFold(p) => {
                let (f, ns, over, heads) = p.finish_slot8();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::BytesFold(heads),
                }
            }
            StreamPass::BytesWide(p) => {
                let (f, ns, over, heads) = p.finish_wide();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::BytesWide(heads),
                }
            }
            StreamPass::U16C512L8(p) => {
                let (f, ns, over, heads) = p.finish();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::U16C512L8(heads),
                }
            }
            StreamPass::U16C512L16(p) => {
                let (f, ns, over, heads) = p.finish();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::U16C512L16(heads),
                }
            }
            StreamPass::U16C512L32(p) => {
                let (f, ns, over, heads) = p.finish();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::U16C512L32(heads),
                }
            }
            StreamPass::U16C1024L16(p) => {
                let (f, ns, over, heads) = p.finish();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::U16C1024L16(heads),
                }
            }
            StreamPass::U16C1024L32(p) => {
                let (f, ns, over, heads) = p.finish();
                StreamPassDone {
                    f,
                    ns,
                    over,
                    heads: StreamHeads::U16C1024L32(heads),
                }
            }
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_bytes<const CHUNK: usize, const STRIDE: usize>(
    buf: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(buf, spill, heads, a);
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
            k = bend;
        }
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_u16<const CHUNK: usize, const STRIDE: usize>(
    buf: &[u16],
    spill: &outq_u16::SpillU16,
    heads: &outq_u16::HeadsU16,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq_u16::ReaderU16::<CHUNK, STRIDE>::new(buf, spill, heads, a);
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
            k = bend;
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn emit_p32_scalar_rle_crc(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    raw_scratch: &mut Vec<u8>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    raw_scratch.clear();
    if raw_scratch.capacity() < n {
        raw_scratch.reserve(n - raw_scratch.capacity());
    }
    let mask = (1u32 << bits) - 1;
    let mut j = mark;
    while raw_scratch.len() < n {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            (edge >> bits) as usize
        } else {
            extra[j as usize] as usize
        };
        j = edge & mask;
        let w = &words32[code];
        let wl = w[31];
        let bytes = if wl < 32 {
            &w[..usize::from(wl)]
        } else {
            long_word(&w[..8], spelling)
        };
        let take = bytes.len().min(n - raw_scratch.len());
        raw_scratch.extend_from_slice(&bytes[..take]);
    }
    out.clear();
    rle::unrle(raw_scratch, out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    words32: Vec<[u8; 32]>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spill_bytes: outq::Spill,
    spill_u16: outq_u16::SpillU16,
    outq_buf: Vec<u8>,
    /// M2 lifetime-overlaid persistent zero-memset buffer shared across `OutQ16` (Phase 1–2)
    /// and `cycle_tape` (Phase 3–4).
    shared_u16: Vec<u16>,
    /// Separate tape used ONLY in non-overlay controls (`DeferredOut`, `PrivateHotOutq`, `Slot4OutqNoClear`).
    own_tape: Vec<u16>,
    tape_meta: cycle_tape::TapeMeta,
    scalar_raw: Vec<u8>,
}

impl Kernel {
    pub fn heap_breakdown(&self) -> OpenHeapBreakdown {
        let edges_bytes = self.edges.capacity() * 4 + self.extra.capacity() * 4;
        let shared_u16_bytes = self.shared_u16.capacity() * 2;
        let own_tape_bytes = self.own_tape.capacity() * 2;
        let outq_buf_bytes = self.outq_buf.capacity();
        let spill_bytes = self.spill_bytes.scratch_bytes() + self.spill_u16.scratch_bytes();
        let words32_bytes = self.words32.capacity() * 32;
        let inline16_lens_bytes = self.inline16.capacity() * INLINE + self.lens.capacity();
        let spelling_bytes = self.spelling.capacity();
        let bands_bytes = self.bands.capacity() * std::mem::size_of::<Band>();
        let endpoint_bytes = self.endpoint.scratch_bytes();
        let tape_meta_bytes = self.tape_meta.scratch_bytes() + self.scalar_raw.capacity();
        let total_bytes = edges_bytes
            + shared_u16_bytes
            + own_tape_bytes
            + outq_buf_bytes
            + spill_bytes
            + words32_bytes
            + inline16_lens_bytes
            + spelling_bytes
            + bands_bytes
            + endpoint_bytes
            + tape_meta_bytes;
        OpenHeapBreakdown {
            edges_bytes,
            shared_u16_bytes,
            own_tape_bytes,
            outq_buf_bytes,
            spill_bytes,
            words32_bytes,
            inline16_lens_bytes,
            spelling_bytes,
            bands_bytes,
            endpoint_bytes,
            tape_meta_bytes,
            total_bytes,
        }
    }

    pub fn prepare_deferred<'a>(
        &'a mut self,
        out: &'a mut Vec<u8>,
        cfg: OpenConfig,
    ) -> DeferredStreamParts<'a> {
        DeferredStreamParts {
            out,
            outq_buf: &mut self.outq_buf,
            shared_u16: &mut self.shared_u16,
            spill_bytes: &mut self.spill_bytes,
            spill_u16: &mut self.spill_u16,
            edges: &mut self.edges,
            outq_mode: cfg.outq_mode,
            limit: cfg.limit,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_induced(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        out: &[u8],
        heads: &StreamHeads,
        cfg: OpenConfig,
        anatomy: Option<&mut OpenAnatomy>,
    ) -> (usize, u32, u32) {
        let m = f.m;
        let mut to_base = starts(std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]));
        let mut cursor = starts(f.thick);
        let arena_need = Self::arena_words_aos6(ns, m as usize);
        if self.edges.len() < arena_need {
            let to = (arena_need + 16_383) & !16_383;
            if self.edges.capacity() < to {
                self.edges.reserve_exact(to - self.edges.len());
            }
            self.edges.resize(to, 0);
        }
        let (strips_raw, rest) = self.edges.split_at_mut(3 * ns);
        let image_order = &mut rest[..ns];
        for i in 0..ns {
            let s = &mut strips_raw[3 * i..3 * i + 3];
            let a = (s[2] & 0xFF) as usize;
            s[1] += to_base[a];
            image_order[cursor[a] as usize] = i as u32;
            cursor[a] += 1;
        }
        let _ = &mut to_base;

        self.bands.clear();
        self.spelling.clear();

        let t0 = if cfg.collect_anatomy {
            Some(Instant::now())
        } else {
            None
        };
        let cursors = if cfg.direct_p32 {
            self.induced_aos6_p32(ns, n, m, &f.thin)
        } else {
            self.induced_aos6_inline16(ns, n, m, &f.thin)
        };
        let t1 = t0.map(|s| (Instant::now(), s));

        let words = if cfg.direct_p32 {
            self.words32.len()
        } else {
            self.lens.len()
        };

        let raw_spelling_len = self.spelling.len();
        if !cfg.direct_p32 {
            build_words32_from_inline16(
                &self.inline16,
                &self.lens,
                &self.spelling,
                &mut self.words32,
            );
        }
        let t2 = t1.map(|(now1, s0)| (Instant::now(), now1, s0));

        // Pad `spelling` with 32 trailing zero bytes so `spell_p32_*_leaf` takes the zero-memcpy
        // 32B-chunk fast path for every LONG word.
        self.spelling.resize(raw_spelling_len + 32, 0);

        let bits = (32 - m.saturating_sub(1).leading_zeros()).max(1);
        let wide = words > (1usize << (31 - bits));
        if wide {
            self.extra.resize(m as usize, 0);
        } else {
            self.extra.clear();
        }

        let buf_bytes: &[u8] = if cfg.outq_mode == OutqMode::PrivateHotOutq {
            &self.outq_buf
        } else {
            out
        };

        match heads {
            StreamHeads::BytesFold(h) => {
                wire_fwd_bytes::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                    buf_bytes,
                    &self.spill_bytes,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
            StreamHeads::BytesWide(h) => {
                wire_fwd_bytes::<{ outq::WIDE_CHUNK }, { outq::WIDE_STRIDE }>(
                    buf_bytes,
                    &self.spill_bytes,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
            StreamHeads::U16C512L8(h) => wire_fwd_u16::<{ outq_u16::C512_L8 }, { outq_u16::S512 }>(
                &self.shared_u16,
                &self.spill_u16,
                h,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            ),
            StreamHeads::U16C512L16(h) => {
                wire_fwd_u16::<{ outq_u16::C512_L16 }, { outq_u16::S512 }>(
                    &self.shared_u16,
                    &self.spill_u16,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
            StreamHeads::U16C512L32(h) => {
                wire_fwd_u16::<{ outq_u16::C512_L32 }, { outq_u16::S512 }>(
                    &self.shared_u16,
                    &self.spill_u16,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
            StreamHeads::U16C1024L16(h) => {
                wire_fwd_u16::<{ outq_u16::C1024_L16 }, { outq_u16::S1024 }>(
                    &self.shared_u16,
                    &self.spill_u16,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
            StreamHeads::U16C1024L32(h) => {
                wire_fwd_u16::<{ outq_u16::C1024_L32 }, { outq_u16::S1024 }>(
                    &self.shared_u16,
                    &self.spill_u16,
                    h,
                    &self.bands,
                    &cursors,
                    bits,
                    wide,
                    &mut self.edges,
                    &mut self.extra,
                )
            }
        }

        if let (Some((now2, now1, s0)), Some(an)) = (t2, anatomy) {
            let now3 = Instant::now();
            an.blocks += 1;
            an.sum_n += u64::from(n);
            an.sum_m += u64::from(m);
            an.sum_ns += ns as u64;
            an.sum_words += self.words32.len() as u64;
            an.sum_long_words += self.words32.iter().filter(|w| w[31] == LONG).count() as u64;
            an.sum_edges_bytes += (m as u64) * 4;
            an.sum_words32_bytes += (self.words32.len() as u64) * 32;
            an.sum_spelling_bytes += raw_spelling_len as u64;
            an.ovf_chunks += if cfg.outq_mode.is_overlay_u16() {
                self.spill_u16.ovf_chunks_last()
            } else {
                self.spill_bytes.overflow()
            };
            an.induced_ns += now1.duration_since(s0).as_nanos() as u64;
            an.build_p32_ns += now2.duration_since(now1).as_nanos() as u64;
            an.pass2_wire_ns += now3.duration_since(now2).as_nanos() as u64;
        }

        (m as usize, f.mark, bits)
    }

    /// Complete a streamed Open block through Phase 2 (induced + wire) and Phase 3–4
    /// (`cycle_tape` + stateless-cut RLE1 + PCLMULQDQ CRC32).
    /// Returns `Ok(Some(crc))` if Open accepted, `Ok(None)` if cap-rejected (caller runs
    /// chimeric fallback), or `Err(e)` on RLE1 malformed input.
    #[allow(clippy::too_many_arguments)]
    pub fn finish_stream_rle_crc(
        &mut self,
        done: StreamPassDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        kernels: Kernels,
        mut anatomy: Option<&mut OpenAnatomy>,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p, cfg.limit) else {
            return Ok(None);
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) = self.finish_induced(
            &done.f,
            done.ns,
            n as u32,
            &out[..],
            &done.heads,
            cfg,
            anatomy.as_deref_mut(),
        );
        // Phase 2 is finished reading `OutQ16` from `out` (if applicable) or `shared_u16`.
        // Phase 3–4 now writes final RLE1-decoded bytes directly into `out`, and overlays `tape`
        // onto `shared_u16` when `cfg.outq_mode.is_overlay_u16()`.
        out.clear();
        let words = self.words32.len();
        if self.extra.is_empty() && cycle_tape::fits(words, retained as u32, bits) {
            let mut ptiming = PhaseTiming::default();
            let tape_vec = if cfg.outq_mode.is_overlay_u16() {
                &mut self.shared_u16
            } else {
                &mut self.own_tape
            };
            let crc = cycle_tape::walk_p32_cycle_rle_crc(
                cfg.cycle,
                &mut self.edges,
                retained,
                &self.spelling,
                &self.words32,
                n,
                mark,
                bits,
                &mut self.tape_meta,
                tape_vec,
                out,
                kernels,
                if cfg.collect_anatomy {
                    Some(&mut ptiming)
                } else {
                    None
                },
            )?;
            if let Some(an) = anatomy {
                an.phase_a_ns += ptiming.phase_a_ns;
                an.phase_b_ns += ptiming.phase_b_ns;
            }
            Ok(Some(crc))
        } else {
            let crc = emit_p32_scalar_rle_crc(
                &self.edges[..retained],
                &self.extra,
                &self.spelling,
                &self.words32,
                n,
                mark,
                bits,
                &mut self.scalar_raw,
                out,
                kernels,
            )?;
            Ok(Some(crc))
        }
    }

    /// Non-streamed Open completion from `v2.maximal` (for `KeepMaxRuns` blocks that pass `open_cap`,
    /// e.g., single-chunk `runs`/`pattern`/`onebyte` or dense blocks with `32% <= est_syms < 42%`).
    #[allow(clippy::too_many_arguments)]
    pub fn run_from_maxruns_rle_crc(
        &mut self,
        maximal: &[u32],
        n: usize,
        p: u32,
        cap127_recs: usize,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        kernels: Kernels,
        anatomy: Option<&mut OpenAnatomy>,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p, cfg.limit) else {
            return Ok(None);
        };
        let cap_strips = cap.strips.min(n / (cfg.limit as usize + 1) + 2);
        let m_limit = cap.m.min(n as u32);
        let done = {
            let parts = self.prepare_deferred(out, cfg);
            let mut pass = parts.start_pass(p, m_limit, cap_strips);
            for chunk in maximal.chunks(256) {
                pass.push_batch(chunk, false);
            }
            pass.finish()
        };
        self.finish_stream_rle_crc(done, n, p, cap127_recs, cfg, out, kernels, anatomy)
    }
}
