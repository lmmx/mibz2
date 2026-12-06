#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` OpenCells kernel for `zero-memset-clamped-direct-open`:
//! - **M1 (`monotonic-outbuf-swar-unrle-outq`)**: `OutqMode::MonoOutSwar` keeps `MonotonicOutBuf`
//!   at its high-water mark (`>= 900_016`) across recycled blocks via safe SWAR `u64`
//!   `unrle_swar_into_buf`, eliminating 100% of recycled-slot `OutQ16` `memset(0)` at `0 B` heap.
//! - **M2 (`strided-direct-clamped-chase`)**: `ChaseMode::Stride256Clamped{8,10}` compiles
//!   exact-`m` `edges[jj.min(m1)]` with compile-time `BITS` and stride-256 direct-into-`tape`
//!   stores (`0 B` pow2 `edges` padding, `0 B` `chase_buf`, `0` inner-loop bounds checks).
//! - **M3 (`unified-u128-directp32-header-routed-open`)**: `Aos6`/`Aos4` direct `PackedWord32`
//!   + stack-resident `1 KiB` `u128 PerChFull` (`#2484` + `#2487`) + `#2486` exact `open_cap`
//!     sandwich + `#2483` pre-Huffman header-routed dual-route pool.

#[allow(dead_code)]
pub mod cycle_tape;
#[allow(dead_code)]
mod endpoint;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
mod outq;
#[allow(dead_code, clippy::manual_is_multiple_of)]
mod outq_u16;

use mibz2::{crc, rle, ErrorKind, Kernels};

pub use cycle_tape::{ChaseMode, CycleConfig, OutSink, SpellLeaf};

use crate::rle_swar::{unrle_swar_into_buf, MonotonicOutBuf};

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
/// Smart `NoClearOutq` floor from `#2487` (`460 KiB`).
const SMART_OUTQ_FLOOR: usize = 460 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutqMode {
    /// Control `#2391`: per-block `out.resize(bound + 16, 0)` on every block.
    DeferredOut,
    /// Control `#2483`: recycled-slot `NoClearOutq` (`out.resize(bound+16, 0)` only if `len < need`).
    Slot4OutqNoClear,
    /// Control `#2487`: recycled-slot `NoClearOutqSmart` (`460 KiB` floor + `mibz2::rle::unrle`).
    NoClearSmart460K,
    /// Control `#2485`: persistent `560/608 KiB` `shared_u16` overlaid across `OutQ16` and `tape`.
    OverlayU16Chunk512,
    /// M1 (`monotonic-outbuf-swar-unrle-outq`): `MonotonicOutBuf` + SWAR `u64` `unrle_swar_into_buf`
    /// (`0` recycled-slot `memset`, `0 B` extra worker heap).
    MonoOutSwar,
    /// Control `#2462`: persistent `934 KiB` `outq_buf`.
    PrivateHotOutq,
}

impl OutqMode {
    pub fn name(self) -> &'static str {
        match self {
            OutqMode::DeferredOut => "defoutq",
            OutqMode::Slot4OutqNoClear => "noclear",
            OutqMode::NoClearSmart460K => "smart460k",
            OutqMode::OverlayU16Chunk512 => "ovl512",
            OutqMode::MonoOutSwar => "monoswar",
            OutqMode::PrivateHotOutq => "priv934",
        }
    }

    #[inline]
    pub const fn is_overlay_u16(self) -> bool {
        matches!(self, OutqMode::OverlayU16Chunk512)
    }

    #[inline]
    pub const fn is_mono_swar(self) -> bool {
        matches!(self, OutqMode::MonoOutSwar)
    }

    #[inline]
    pub const fn skips_slot_clear(self) -> bool {
        matches!(
            self,
            OutqMode::Slot4OutqNoClear | OutqMode::NoClearSmart460K | OutqMode::MonoOutSwar
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointMode {
    /// Control `#2391` / `#2483`: `Aos6` + `Orig24K` -> `inline16/lens` -> post-hoc `words32`.
    Aos6Inline16,
    /// Control `#2485` / `#2487`: `Aos6` + `Orig16K` direct `PackedWord32` (no `pairs`).
    Aos6DirectP32NoPairs,
    /// Control `#2487 V8`: `Aos4` (`16 B/node`) + `Orig16K` direct `PackedWord32` (no `pairs`).
    Aos4DirectP32NoPairs,
    /// M3: `Aos6` + `1 KiB` stack `u128 PerChFull` + direct `PackedWord32` (zero `16 KiB` fill).
    Aos6DirectP32U128,
    /// M3: `Aos4` (`16 B/node`) + `1 KiB` stack `u128 PerChFull` + direct `PackedWord32`.
    Aos4DirectP32U128,
}

impl EndpointMode {
    #[inline]
    pub const fn is_direct_p32(self) -> bool {
        !matches!(self, EndpointMode::Aos6Inline16)
    }

    #[inline]
    pub const fn is_aos4(self) -> bool {
        matches!(
            self,
            EndpointMode::Aos4DirectP32NoPairs | EndpointMode::Aos4DirectP32U128
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenConfig {
    pub limit: u32,
    pub outq_mode: OutqMode,
    pub endpoint: EndpointMode,
    pub cycle: CycleConfig,
    /// M4 (`#2483` `V3_rescue` `32%/21%/210pm` pre-Huffman header router for Non-Open blocks).
    pub header_route: bool,
    /// Exact `#2486` `open_cap` sandwich (`lo <= cap127 <= lo + (n - lo)/127`).
    pub cap_sandwich: bool,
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

/// Exact `#2486` admission sandwich: `lo = maximal.len() <= cap127 <= lo + (n - lo) / 127`.
/// Whenever `open_cap(lo) == open_cap(hi)`, eliminates the `O(|maximal|)` `cap127` scan exactly.
#[inline]
pub fn open_cap_sandwich(maximal: &[u32], n: usize, p: u32, limit: u32) -> Option<Cap> {
    let lo = maximal.len();
    let hi = lo + n.saturating_sub(lo) / 127;
    let c_lo = open_cap(lo, n, p, limit);
    let c_hi = open_cap(hi, n, p, limit);
    if c_lo == c_hi {
        return c_lo;
    }
    let cap127: usize = maximal
        .iter()
        .map(|&r| ((r >> 8) as usize).div_ceil(127))
        .sum();
    open_cap(cap127, n, p, limit)
}

#[derive(Clone, Copy, Debug, Default)]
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
    pub spelling: usize,
    pub long: usize,
    pub wide: bool,
    pub split_thick: usize,
    pub spirals: bool,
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

pub(super) fn long_slot32(start: u32, end: u32) -> [u8; 32] {
    let mut slot = [0u8; 32];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot[31] = LONG;
    slot
}

#[inline(always)]
pub(super) fn long_word32<'a>(slot: &[u8; 32], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

pub(super) fn begin_packed32(words: usize, words32: &mut Vec<[u8; 32]>) {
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
    if words32.capacity() < 256 + words {
        words32.reserve_exact(256 + words - words32.len());
    }
}

/// Control post-hoc `PackedWord32` builder from `inline16 + lens + spelling`.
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
                512 * outq_u16::S512
            } else if limit <= 16 {
                560 * outq_u16::S512
            } else {
                608 * outq_u16::S512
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
            OutqMode::Slot4OutqNoClear | OutqMode::MonoOutSwar => {
                let need = (n_bound as usize) + 16;
                if self.out.len() < need {
                    let room = (n_bound as usize) + (n_bound as usize) / 16 + 64;
                    if self.out.capacity() < room {
                        self.out.reserve_exact(room - self.out.len());
                    }
                    self.out.resize(need, 0);
                }
                let slice = &mut self.out[..need];
                if limit <= 16 {
                    StreamPass::BytesFold(StreamPassBytes::new(
                        slice,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::BytesWide(StreamPassBytes::new(
                        slice,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                }
            }
            OutqMode::NoClearSmart460K => {
                let full = (n_bound as usize) + 16;
                let min_need = full.min(SMART_OUTQ_FLOOR);
                if self.out.len() < min_need {
                    let room = (n_bound as usize) + (n_bound as usize) / 16 + 64;
                    if self.out.capacity() < room {
                        self.out.reserve_exact(room - self.out.len());
                    }
                    self.out.resize(min_need, 0);
                }
                let slice_len = self.out.len().min(full);
                let slice = &mut self.out[..slice_len];
                if limit <= 16 {
                    StreamPass::BytesFold(StreamPassBytes::new(
                        slice,
                        self.spill_bytes,
                        edges,
                        p,
                        n_bound,
                        cap_strips,
                        limit,
                    ))
                } else {
                    StreamPass::BytesWide(StreamPassBytes::new(
                        slice,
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
    out: &mut OutSink<'_>,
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
    match out {
        OutSink::VecRle(v) => {
            v.clear();
            rle::unrle(raw_scratch, v, kernels)?;
            Ok(crc::crc32(v, kernels))
        }
        OutSink::MonoSwar(m) => {
            m.reset_logical();
            unrle_swar_into_buf(raw_scratch, m)?;
            Ok(crc::crc32(m.as_slice(), kernels))
        }
    }
}

/// Snapshot of a block's induced edge graph & word table for exact differential verification.
#[derive(Clone)]
pub struct EdgesSnapshot {
    pub m: usize,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub words32: Vec<[u8; 32]>,
    pub spelling: Vec<u8>,
}

impl EdgesSnapshot {
    pub fn expand_word(&self, code: usize) -> &[u8] {
        let w = &self.words32[code];
        let wl = w[31];
        if wl < 32 {
            &w[..usize::from(wl)]
        } else {
            long_word32(w, &self.spelling)
        }
    }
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
    /// Control `#2485`: persistent zero-memset buffer shared across `OutQ16` and `cycle_tape`.
    shared_u16: Vec<u16>,
    /// Separate exact-`m` tape used by `DeferredOut`, `NoClearOutq`, `NoClearSmart460K`, `MonoOutSwar`.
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

    pub(super) fn pack_inline16_to_words32(&mut self) {
        build_words32_from_inline16(
            &self.inline16,
            &self.lens,
            &self.spelling,
            &mut self.words32,
        );
        self.spelling.extend_from_slice(&[0u8; 32]);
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
    ) -> (usize, u32, u32) {
        let m = f.m;
        let to_base = starts(std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]));
        let mut cursor = starts(f.thick);
        let arena_need = if cfg.endpoint.is_aos4() {
            self.arena_words_aos4(ns, m as usize)
        } else {
            self.arena_words_soa(ns, m as usize)
        };
        if self.edges.len() < arena_need {
            let to = (arena_need + 4095) & !4095;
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

        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 && self.spelling.capacity() < 48 * 1024 {
            self.spelling
                .reserve_exact(48 * 1024 - self.spelling.capacity());
        }

        let cursors = match cfg.endpoint {
            EndpointMode::Aos6Inline16 => self.induced_aos6_overlay(ns, n, m, &f.thin),
            EndpointMode::Aos6DirectP32NoPairs => {
                self.induced_aos6_packed32_nopairs(ns, n, m, &f.thin)
            }
            EndpointMode::Aos4DirectP32NoPairs => {
                self.induced_aos4_packed32::<false>(ns, n, m, &f.thin)
            }
            EndpointMode::Aos6DirectP32U128 => self.induced_aos6_packed32_u128(ns, n, m, &f.thin),
            EndpointMode::Aos4DirectP32U128 => self.induced_aos4_packed32_u128(ns, n, m, &f.thin),
        };

        if !cfg.endpoint.is_direct_p32() {
            build_words32_from_inline16(
                &self.inline16,
                &self.lens,
                &self.spelling,
                &mut self.words32,
            );
            self.spelling.extend_from_slice(&[0u8; 32]);
        }

        let words = self.words32.len();
        let bits = (32 - m.saturating_sub(1).leading_zeros()).max(1);
        let wide = words > (1usize << (31 - bits));
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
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

        (m as usize, f.mark, bits)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_walk_sink(
        &mut self,
        retained: usize,
        mark: u32,
        bits: u32,
        n: usize,
        cfg: OpenConfig,
        out: &mut OutSink<'_>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        let words = self.words32.len();
        if self.extra.is_empty() && cycle_tape::fits(words, retained as u32, bits) {
            let tape_vec = if cfg.outq_mode.is_overlay_u16() {
                &mut self.shared_u16
            } else {
                &mut self.own_tape
            };
            cycle_tape::walk_p32_cycle_rle_crc(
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
            )
        } else {
            emit_p32_scalar_rle_crc(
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
            )
        }
    }

    /// Complete a streamed Open block into `&mut Vec<u8>` (`mibz2::rle::unrle`).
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
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p, cfg.limit) else {
            return Ok(None);
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &out[..], &done.heads, cfg);
        let mut sink = OutSink::VecRle(out);
        let crc = self.finish_walk_sink(retained, mark, bits, n, cfg, &mut sink, kernels)?;
        Ok(Some(crc))
    }

    /// M1 completion: reads `OutQ16` from `mono.buf`, then runs cycle-ordered walk + SWAR RLE1
    /// directly into `mono` without shrinking `mono.buf.len()` (`0` recycled-slot `memset`).
    #[allow(clippy::too_many_arguments)]
    pub fn finish_stream_rle_crc_mono(
        &mut self,
        done: StreamPassDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p, cfg.limit) else {
            return Ok(None);
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &mono.buf[..], &done.heads, cfg);
        let mut sink = OutSink::MonoSwar(mono);
        let crc = self.finish_walk_sink(retained, mark, bits, n, cfg, &mut sink, kernels)?;
        Ok(Some(crc))
    }

    /// Non-streamed Open completion from `v2.maximal` into `&mut Vec<u8>`.
    #[allow(clippy::too_many_arguments)]
    pub fn run_from_maxruns_rle_crc(
        &mut self,
        maximal: &[u32],
        n: usize,
        p: u32,
        cap127_recs: Option<usize>,
        cfg: OpenConfig,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let cap = match cap127_recs {
            Some(c) => open_cap(c, n, p, cfg.limit),
            None if cfg.cap_sandwich => open_cap_sandwich(maximal, n, p, cfg.limit),
            None => {
                let c: usize = maximal
                    .iter()
                    .map(|&r| ((r >> 8) as usize).div_ceil(127))
                    .sum();
                open_cap(c, n, p, cfg.limit)
            }
        };
        let Some(cap) = cap else {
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
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &out[..], &done.heads, cfg);
        let mut sink = OutSink::VecRle(out);
        let crc = self.finish_walk_sink(retained, mark, bits, n, cfg, &mut sink, kernels)?;
        Ok(Some(crc))
    }

    /// Non-streamed Open completion from `v2.maximal` into `&mut MonotonicOutBuf`.
    #[allow(clippy::too_many_arguments)]
    pub fn run_from_maxruns_rle_crc_mono(
        &mut self,
        maximal: &[u32],
        n: usize,
        p: u32,
        cap127_recs: Option<usize>,
        cfg: OpenConfig,
        mono: &mut MonotonicOutBuf,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let cap = match cap127_recs {
            Some(c) => open_cap(c, n, p, cfg.limit),
            None if cfg.cap_sandwich => open_cap_sandwich(maximal, n, p, cfg.limit),
            None => {
                let c: usize = maximal
                    .iter()
                    .map(|&r| ((r >> 8) as usize).div_ceil(127))
                    .sum();
                open_cap(c, n, p, cfg.limit)
            }
        };
        let Some(cap) = cap else {
            return Ok(None);
        };
        let cap_strips = cap.strips.min(n / (cfg.limit as usize + 1) + 2);
        let m_limit = cap.m.min(n as u32);
        let done = {
            let parts = self.prepare_deferred(&mut mono.buf, cfg);
            let mut pass = parts.start_pass(p, m_limit, cap_strips);
            for chunk in maximal.chunks(256) {
                pass.push_batch(chunk, false);
            }
            pass.finish()
        };
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return Ok(None);
        }
        let (retained, mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, &mono.buf[..], &done.heads, cfg);
        let mut sink = OutSink::MonoSwar(mono);
        let crc = self.finish_walk_sink(retained, mark, bits, n, cfg, &mut sink, kernels)?;
        Ok(Some(crc))
    }

    /// Exact edge-level verification helper: runs `finish_induced` and captures `EdgesSnapshot`.
    pub fn snapshot_edges_from_stream(
        &mut self,
        done: StreamPassDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        cfg: OpenConfig,
        out: &[u8],
    ) -> Option<EdgesSnapshot> {
        let cap = open_cap(cap127_recs, n, p, cfg.limit)?;
        if done.over || done.f.m == 0 || done.f.m > cap.m || done.ns > cap.strips {
            return None;
        }
        let (m, _mark, bits) =
            self.finish_induced(&done.f, done.ns, n as u32, out, &done.heads, cfg);
        Some(EdgesSnapshot {
            m,
            bits,
            edges: self.edges[..m].to_vec(),
            extra: self.extra.clone(),
            words32: self.words32.clone(),
            spelling: self.spelling.clone(),
        })
    }
}
