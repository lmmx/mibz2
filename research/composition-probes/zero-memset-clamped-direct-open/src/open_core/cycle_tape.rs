#![forbid(unsafe_code)]
//! Cycle-ordered L1d-hot RLE1+CRC32 `PackedWord32` walk engine uniting:
//! - Control `Plain12` (`#2391` / `#2483`): exact-`m` `edges`, `chase_buf` copy, `K=12`
//! - Control `Pow2Buf8` (`#2485`): pow2-padded `edges`, `chase_batch_const::<8, BITS>`, `chase_buf` copy
//! - Control `Direct12` (`#2487`): exact-`m` `edges`, runtime-`bits` direct-into-`tape` `K=12`
//! - **M2 (`strided-direct-clamped-chase`)**:
//!   - `Stride256Clamped8` / `Stride256Clamped10`: compile-time-`BITS`, compile-time stride-`256`
//!     direct-into-`tape` chase using branchless `edges[jj[i].min(m1) as usize]` on exact-`m`
//!     `edges` (`0 B` pow2 `edges` padding, `0 B` `chase_buf`, `0` inner-loop bounds checks,
//!     1-uop `shr $BITS`, 1 `tape` base register + immediate byte displacements `i * 512`).
//!     Rare (`<5%`) anchor-hit batches compact in-place so `tape` stays exact `m + K * 256`.
//!   - `Stride256Pow2_8`: matched pow2-masked stride-`256` control isolating `jj.min(m1)` vs `jj & mask`.
//! - **M1 (`monotonic-outbuf-swar-unrle-outq`)**:
//!   - `OutSink::MonoSwar(&mut MonotonicOutBuf)` uses `unrle_swar_into_buf` without shrinking
//!     `buf.len()`, eliminating recycled-slot `OutQ16` `memset(0)` at `0 B` extra worker heap.

use mibz2::{crc, rle, ErrorKind, Kernels};

use crate::rle_swar::{unrle_swar_into_buf, MonotonicOutBuf};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 512;
const MAX_ANCHORS: usize = 64;
const MAX_LANES: usize = 12;
const CHASE_BATCH: usize = 256;
const SLAB_PAD: usize = 64;
const MAX_SLAB_BYTES: usize = 16 * 1024;
const NONE_RUN: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChaseMode {
    /// Control `#2391` / `#2483`: exact-`m`, runtime-`bits`, `chase_buf` copy, `K=12`.
    Plain12,
    /// Control `#2485`: pow2-padded `edges`, `chase_batch_const::<8, BITS>`, `chase_buf` copy.
    Pow2Buf8,
    /// Control `#2487`: exact-`m`, runtime-`bits`, direct-into-`tape` `K=12`.
    Direct12,
    /// M2: exact-`m` (`0 B` pow2 padding), compile-time-`BITS`, stride-256 direct-into-`tape`,
    /// branchless `jj.min(m1)`, `K=8`.
    Stride256Clamped8,
    /// M2: same as `Stride256Clamped8` at `K=10` (matching 10 LFBs).
    Stride256Clamped10,
    /// M2 control: pow2-padded `edges`, compile-time-`BITS`, stride-256 direct-into-`tape`, `K=8`.
    Stride256Pow2_8,
}

impl ChaseMode {
    #[inline(always)]
    pub const fn lanes(self) -> u8 {
        match self {
            Self::Plain12 | Self::Direct12 => 12,
            Self::Stride256Clamped10 => 10,
            Self::Pow2Buf8 | Self::Stride256Clamped8 | Self::Stride256Pow2_8 => 8,
        }
    }

    #[inline(always)]
    pub const fn needs_pow2_edges(self) -> bool {
        matches!(self, Self::Pow2Buf8 | Self::Stride256Pow2_8)
    }

    #[inline(always)]
    pub const fn uses_chase_buf(self) -> bool {
        matches!(self, Self::Plain12 | Self::Pow2Buf8)
    }

    #[inline(always)]
    pub const fn uses_stride256(self) -> bool {
        matches!(
            self,
            Self::Stride256Clamped8 | Self::Stride256Clamped10 | Self::Stride256Pow2_8
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellLeaf {
    P32Single,
    P32Dual2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CycleConfig {
    pub anchors: u8,
    pub slab_bytes: usize,
    pub leaf: SpellLeaf,
    pub chase: ChaseMode,
}

pub enum OutSink<'a> {
    VecRle(&'a mut Vec<u8>),
    MonoSwar(&'a mut MonotonicOutBuf),
}

impl OutSink<'_> {
    #[inline(always)]
    fn reset(&mut self) {
        match self {
            Self::VecRle(v) => v.clear(),
            Self::MonoSwar(m) => m.reset_logical(),
        }
    }

    #[inline(always)]
    fn cur_len(&self) -> usize {
        match self {
            Self::VecRle(v) => v.len(),
            Self::MonoSwar(m) => m.valid_len,
        }
    }

    #[inline(always)]
    fn push_byte(&mut self, b: u8) {
        match self {
            Self::VecRle(v) => v.push(b),
            Self::MonoSwar(m) => m.push_byte(b),
        }
    }

    #[inline(always)]
    fn fill_extra(&mut self, count: usize, b: u8) {
        if count == 0 {
            return;
        }
        match self {
            Self::VecRle(v) => v.resize(v.len() + count, b),
            Self::MonoSwar(m) => m.fill_bytes(count, b),
        }
    }

    #[inline(always)]
    fn unrle_chunk(&mut self, chunk: &[u8], kernels: Kernels) -> Result<(), ErrorKind> {
        match self {
            Self::VecRle(v) => rle::unrle(chunk, v, kernels),
            Self::MonoSwar(m) => unrle_swar_into_buf(chunk, m),
        }
    }

    #[inline(always)]
    fn slice_from(&self, start: usize) -> &[u8] {
        match self {
            Self::VecRle(v) => &v[start..],
            Self::MonoSwar(m) => &m.buf[start..m.valid_len],
        }
    }
}

#[inline(always)]
pub(super) fn fits(words: usize, m: u32, bits: u32) -> bool {
    m >= MIN_ROWS && words <= (u16::MAX as usize) + 1 && words <= (1usize << (31 - bits))
}

#[derive(Clone, Copy, Default)]
struct SegRun {
    start: u32,
    len: u16,
    next: u32,
}

/// Phase A/B metadata arena. `chase_buf` is allocated lazily ONLY for legacy `Plain12`/`Pow2Buf8`
/// controls, so M2 `Stride256*` and `#2487` `Direct12` pay `0 B` for `chase_buf`.
pub(super) struct TapeMeta {
    seg_head: [u32; MAX_ANCHORS],
    seg_tail: [u32; MAX_ANCHORS],
    run_pool: Vec<SegRun>,
    chase_buf: Option<Box<[[u16; CHASE_BATCH]; MAX_LANES]>>,
    slab: Vec<u8>,
}

impl Default for TapeMeta {
    fn default() -> Self {
        Self {
            seg_head: [NONE_RUN; MAX_ANCHORS],
            seg_tail: [NONE_RUN; MAX_ANCHORS],
            run_pool: Vec::new(),
            chase_buf: None,
            slab: Vec::new(),
        }
    }
}

impl TapeMeta {
    pub(super) fn scratch_bytes(&self) -> usize {
        let cb = if self.chase_buf.is_some() {
            std::mem::size_of::<[[u16; CHASE_BATCH]; MAX_LANES]>()
        } else {
            0
        };
        self.run_pool.capacity() * std::mem::size_of::<SegRun>() + self.slab.capacity() + cb
    }

    fn reset(
        &mut self,
        tape: &mut Vec<u16>,
        m: usize,
        anchors: usize,
        slab_bytes: usize,
        chase: ChaseMode,
    ) {
        // Stride256 writes up to `K * CHASE_BATCH` ahead at `tape_len` before compacting any
        // partial hit batch; allocating `m + K * CHASE_BATCH` (+4..5 KiB) keeps `tape` exact.
        let extra = if chase.uses_stride256() {
            usize::from(chase.lanes()) * CHASE_BATCH
        } else {
            0
        };
        let need_tape = m + extra;
        if tape.len() < need_tape {
            if tape.capacity() < need_tape {
                tape.reserve_exact(need_tape - tape.len());
            }
            tape.resize(need_tape, 0);
        }
        if chase.uses_chase_buf() && self.chase_buf.is_none() {
            self.chase_buf = Some(Box::new([[0u16; CHASE_BATCH]; MAX_LANES]));
        }
        self.run_pool.clear();
        let est_runs = m / CHASE_BATCH + anchors * 3 + 16;
        if self.run_pool.capacity() < est_runs {
            self.run_pool
                .reserve_exact(est_runs - self.run_pool.capacity());
        }
        for s in 0..anchors {
            self.seg_head[s] = NONE_RUN;
            self.seg_tail[s] = NONE_RUN;
        }
        let need_slab = slab_bytes.min(MAX_SLAB_BYTES) + SLAB_PAD;
        if self.slab.len() < need_slab {
            if self.slab.capacity() < need_slab {
                self.slab.reserve_exact(need_slab - self.slab.len());
            }
            self.slab.resize(need_slab, 0);
        }
    }

    #[inline(always)]
    fn append_seg_run(&mut self, seg: usize, start: u32, len: u16) {
        let idx = self.run_pool.len() as u32;
        self.run_pool.push(SegRun {
            start,
            len,
            next: NONE_RUN,
        });
        let tail = self.seg_tail[seg];
        if tail == NONE_RUN {
            self.seg_head[seg] = idx;
        } else {
            self.run_pool[tail as usize].next = idx;
        }
        self.seg_tail[seg] = idx;
    }
}

#[inline(always)]
fn anchor_index_o1(end: u32, mark: u32, m: u32, anchors: &[u32]) -> Option<usize> {
    let a = anchors.len() as u64;
    let d = if end >= mark {
        end - mark
    } else {
        end + m - mark
    } as u64;
    let m64 = m as u64;
    let mut k = (d * a / m64) as usize;
    if k < anchors.len() && anchors[k] == end {
        return Some(k);
    }
    k += 1;
    if k < anchors.len() && anchors[k] == end {
        return Some(k);
    }
    anchors.iter().position(|&x| x == end)
}

#[derive(Clone, Copy)]
struct RleState {
    last: u8,
    run: u8,
}

impl RleState {
    #[inline(always)]
    const fn clean() -> Self {
        Self { last: 0, run: 0 }
    }

    #[inline(always)]
    const fn is_clean(self) -> bool {
        self.run == 0
    }
}

#[inline(always)]
fn find_stateless_cut(slab: &[u8]) -> Option<usize> {
    let fill = slab.len();
    if fill < 3 {
        return None;
    }
    let lo = fill.saturating_sub(64).max(2);
    let mut cut = fill - 1;
    while cut >= lo {
        let mid = slab[cut - 1];
        if slab[cut - 2] != mid && mid != slab[cut] {
            return Some(cut);
        }
        cut -= 1;
    }
    None
}

#[cold]
#[inline(never)]
fn flush_stateful(
    chunk: &[u8],
    state: &mut RleState,
    out: &mut OutSink<'_>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), ErrorKind> {
    let prev_out = out.cur_len();
    let mut i = 0usize;
    let n = chunk.len();
    while i < n && !state.is_clean() {
        let b = chunk[i];
        i += 1;
        if state.run == 4 {
            out.fill_extra(usize::from(b), state.last);
            *state = RleState::clean();
        } else if b == state.last {
            out.push_byte(b);
            state.run += 1;
        } else {
            out.push_byte(b);
            state.last = b;
            state.run = 1;
        }
    }
    if i < n && state.is_clean() && is_last {
        out.unrle_chunk(&chunk[i..], kernels)?;
        *crc = crc::update_with(*crc, out.slice_from(prev_out), kernels);
        return Ok(());
    }
    while i < n {
        let b = chunk[i];
        i += 1;
        if state.run == 4 {
            out.fill_extra(usize::from(b), state.last);
            *state = RleState::clean();
        } else if state.run == 0 {
            out.push_byte(b);
            state.last = b;
            state.run = 1;
        } else if b == state.last {
            out.push_byte(b);
            state.run += 1;
        } else {
            out.push_byte(b);
            state.last = b;
            state.run = 1;
        }
    }
    if is_last && state.run == 4 {
        return Err(ErrorKind::RunUnfinished);
    }
    *crc = crc::update_with(*crc, out.slice_from(prev_out), kernels);
    Ok(())
}

enum PhaseBErr {
    CorruptLen,
    Rle(ErrorKind),
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flush_slab_simd(
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut OutSink<'_>,
    crc: &mut u32,
    kernels: Kernels,
    is_last: bool,
) -> Result<(), PhaseBErr> {
    let f = *fill;
    if *flushed_bwt + f > n {
        return Err(PhaseBErr::CorruptLen);
    }
    if f == 0 {
        if is_last && state.run == 4 {
            return Err(PhaseBErr::Rle(ErrorKind::RunUnfinished));
        }
        return Ok(());
    }
    if state.is_clean() {
        if is_last {
            let prev_out = out.cur_len();
            out.unrle_chunk(&slab[..f], kernels)
                .map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, out.slice_from(prev_out), kernels);
            *flushed_bwt += f;
            *fill = 0;
            return Ok(());
        }
        if let Some(cut) = find_stateless_cut(&slab[..f]) {
            let prev_out = out.cur_len();
            out.unrle_chunk(&slab[..cut], kernels)
                .map_err(PhaseBErr::Rle)?;
            *crc = crc::update_with(*crc, out.slice_from(prev_out), kernels);
            *flushed_bwt += cut;
            let rem = f - cut;
            slab.copy_within(cut..f, 0);
            *fill = rem;
            return Ok(());
        }
    }
    flush_stateful(&slab[..f], state, out, crc, kernels, is_last).map_err(PhaseBErr::Rle)?;
    *flushed_bwt += f;
    *fill = 0;
    Ok(())
}

// =========================================================================
// Chase Leaves: Controls + M2 Strided Direct-Clamped / Direct-Pow2
// =========================================================================

/// Control `#2391` / `#2483`: exact-`m` `edges`, `chase_buf`, runtime `bits`/`mask`.
#[inline(never)]
fn chase_batch_plain<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    let buf = &mut buf[..K];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| edges[jj[i] as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            buf[i][p] = (e[i] >> bits) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

/// Control `#2485`: pow2-padded `edges`, compile-time `BITS`, writes to `chase_buf`.
#[inline(never)]
pub fn chase_batch_pow2_buf<const K: usize, const BITS: u32>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
    batch: usize,
) -> (usize, bool) {
    const {
        assert!(BITS >= 1 && BITS <= 20);
    }
    let mask: u32 = (1u32 << BITS) - 1;
    let table: &[u32] = &edges[..=(mask as usize)];
    let batch = batch.min(CHASE_BATCH);
    let buf = &mut buf[..K];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| table[(jj[i] & mask) as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            buf[i][p] = (e[i] >> BITS) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

/// Control `#2487`: exact-`m` `edges`, runtime `bits`/`mask`, direct-into-`tape` (variable stride).
#[inline(never)]
fn chase_batch_direct_var<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    tape_dst: &mut [u16],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    assert!(tape_dst.len() >= K * batch);
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| edges[jj[i] as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            tape_dst[i * batch + p] = (e[i] >> bits) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

/// M2 (`strided-direct-clamped-chase`): Compile-time-`BITS`, compile-time stride-`256`
/// direct-into-`tape` `K`-lane chase on exact-`m` `edges` under `#![forbid(unsafe_code)]`.
///
/// - `edges.len() == m` (`0 B` power-of-2 padding!).
/// - `jj[i].min(m1)` proves `index < edges.len()` statically (`0` panic bounds checks, branchless
///   `cmp + cmov`).
/// - Compile-time `BITS` yields 1-uop `shr $BITS` and immediate `MASK`.
/// - Compile-time stride `256` yields ONE `tape` base register + immediate byte displacements
///   `0, 512, 1024, ...` (`0 B` `chase_buf`, `0` `copy_from_slice` on non-hit batches).
#[inline(never)]
pub fn chase_batch_stride256_clamped<const K: usize, const BITS: u32>(
    edges: &[u32],
    j: &mut [u32; K],
    tape_dst: &mut [u16],
    batch: usize,
) -> (usize, bool) {
    const {
        assert!(BITS >= 1 && BITS <= 20);
    }
    assert!(!edges.is_empty() && edges.len() <= (1usize << 20));
    let mask: u32 = (1u32 << BITS) - 1;
    let m1: usize = edges.len() - 1;
    let batch = batch.min(CHASE_BATCH);
    let tape_slice: &mut [u16] = &mut tape_dst[..K * CHASE_BATCH];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| edges[(jj[i] as usize).min(m1)]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            tape_slice[i * CHASE_BATCH + p] = (e[i] >> BITS) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

/// M2 control: same stride-`256` direct-into-`tape` chase with power-of-2 masked `edges`.
#[inline(never)]
pub fn chase_batch_stride256_pow2<const K: usize, const BITS: u32>(
    edges: &[u32],
    j: &mut [u32; K],
    tape_dst: &mut [u16],
    batch: usize,
) -> (usize, bool) {
    const {
        assert!(BITS >= 1 && BITS <= 20);
    }
    let mask: u32 = (1u32 << BITS) - 1;
    let table: &[u32] = &edges[..=(mask as usize)];
    let batch = batch.min(CHASE_BATCH);
    let tape_slice: &mut [u16] = &mut tape_dst[..K * CHASE_BATCH];
    let mut jj = *j;
    let mut p = 0usize;
    let mut hit = false;
    while p < batch {
        let e: [u32; K] = std::array::from_fn(|i| table[(jj[i] & mask) as usize]);
        if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
            hit = true;
            break;
        }
        for i in 0..K {
            tape_slice[i * CHASE_BATCH + p] = (e[i] >> BITS) as u16;
            jj[i] = e[i] & mask;
        }
        p += 1;
    }
    *j = jj;
    (p, hit)
}

#[inline(always)]
fn dispatch_pow2_buf<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    buf: &mut [[u16; CHASE_BATCH]],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    match bits {
        15 => chase_batch_pow2_buf::<K, 15>(edges, j, buf, batch),
        16 => chase_batch_pow2_buf::<K, 16>(edges, j, buf, batch),
        17 => chase_batch_pow2_buf::<K, 17>(edges, j, buf, batch),
        18 => chase_batch_pow2_buf::<K, 18>(edges, j, buf, batch),
        19 => chase_batch_pow2_buf::<K, 19>(edges, j, buf, batch),
        _ => chase_batch_plain::<K>(edges, j, buf, bits, mask, batch),
    }
}

#[inline(always)]
fn dispatch_stride256_clamped<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    tape_dst: &mut [u16],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    match bits {
        15 => chase_batch_stride256_clamped::<K, 15>(edges, j, tape_dst, batch),
        16 => chase_batch_stride256_clamped::<K, 16>(edges, j, tape_dst, batch),
        17 => chase_batch_stride256_clamped::<K, 17>(edges, j, tape_dst, batch),
        18 => chase_batch_stride256_clamped::<K, 18>(edges, j, tape_dst, batch),
        19 => chase_batch_stride256_clamped::<K, 19>(edges, j, tape_dst, batch),
        _ => {
            // Fallback for tiny blocks (<32K rows) using stride-256 layout.
            let m1 = (edges.len() - 1) as u32;
            let b = batch.min(CHASE_BATCH);
            let mut jj = *j;
            let mut p = 0usize;
            let mut hit = false;
            while p < b {
                let e: [u32; K] = std::array::from_fn(|i| edges[jj[i].min(m1) as usize]);
                if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                    hit = true;
                    break;
                }
                for i in 0..K {
                    tape_dst[i * CHASE_BATCH + p] = (e[i] >> bits) as u16;
                    jj[i] = e[i] & mask;
                }
                p += 1;
            }
            *j = jj;
            (p, hit)
        }
    }
}

#[inline(always)]
fn dispatch_stride256_pow2<const K: usize>(
    edges: &[u32],
    j: &mut [u32; K],
    tape_dst: &mut [u16],
    bits: u32,
    mask: u32,
    batch: usize,
) -> (usize, bool) {
    match bits {
        15 => chase_batch_stride256_pow2::<K, 15>(edges, j, tape_dst, batch),
        16 => chase_batch_stride256_pow2::<K, 16>(edges, j, tape_dst, batch),
        17 => chase_batch_stride256_pow2::<K, 17>(edges, j, tape_dst, batch),
        18 => chase_batch_stride256_pow2::<K, 18>(edges, j, tape_dst, batch),
        19 => chase_batch_stride256_pow2::<K, 19>(edges, j, tape_dst, batch),
        _ => dispatch_stride256_clamped::<K>(edges, j, tape_dst, bits, mask, batch),
    }
}

#[derive(Clone, Copy)]
struct ChaseLane {
    j: u32,
    seg: u16,
}

struct Chase<'a> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
    m: usize,
    steps: usize,
    num_anchors: usize,
    anchors: &'a [u32],
    ends: &'a mut [u32],
    seg_steps: &'a mut [usize],
    next: usize,
    bad: bool,
    mode: ChaseMode,
    meta: &'a mut TapeMeta,
    tape: &'a mut [u16],
    tape_len: usize,
}

impl Chase<'_> {
    #[inline(always)]
    fn push_seg_code(&mut self, seg: u16, code: u16) {
        let s = usize::from(seg);
        let start = self.tape_len as u32;
        self.tape[self.tape_len] = code;
        self.tape_len += 1;
        self.meta.append_seg_run(s, start, 1);
        self.seg_steps[s] += 1;
    }

    fn start(&mut self, lane: &mut ChaseLane) -> bool {
        loop {
            if self.next == self.num_anchors || self.bad || self.steps >= self.m {
                self.bad |= self.next < self.num_anchors;
                return false;
            }
            let seg = self.next as u16;
            lane.seg = seg;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(seg)] as usize] & !TAG;
            let code = (edge >> self.bits) as u16;
            lane.j = edge & self.mask;
            self.push_seg_code(seg, code);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &ChaseLane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        self.ends[usize::from(lane.seg)] = lane.j;
        true
    }

    #[inline(never)]
    fn run<const K: usize>(&mut self, lanes: &mut [ChaseLane]) -> bool {
        let lanes = &mut lanes[..K];
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut hit = false;

        loop {
            let rem_iters = (self.m - self.steps) / K;
            if rem_iters == 0 {
                break;
            }
            let batch = rem_iters.min(CHASE_BATCH);
            match self.mode {
                ChaseMode::Plain12 | ChaseMode::Pow2Buf8 => {
                    let cb = self
                        .meta
                        .chase_buf
                        .as_deref_mut()
                        .expect("chase_buf initialized");
                    let (p, h) = if self.mode == ChaseMode::Pow2Buf8 {
                        dispatch_pow2_buf::<K>(
                            self.edges,
                            &mut j,
                            &mut cb[..K],
                            self.bits,
                            self.mask,
                            batch,
                        )
                    } else {
                        chase_batch_plain::<K>(
                            self.edges,
                            &mut j,
                            &mut cb[..K],
                            self.bits,
                            self.mask,
                            batch,
                        )
                    };
                    hit = h;
                    if p > 0 {
                        self.steps += K * p;
                        for (i, lane) in lanes.iter().enumerate() {
                            let s = usize::from(lane.seg);
                            let start = self.tape_len;
                            let cb_ref = self.meta.chase_buf.as_deref().unwrap();
                            self.tape[start..start + p].copy_from_slice(&cb_ref[i][..p]);
                            self.tape_len = start + p;
                            self.meta.append_seg_run(s, start as u32, p as u16);
                            self.seg_steps[s] += p;
                        }
                    }
                }
                ChaseMode::Direct12 => {
                    let base = self.tape_len;
                    let (p, h) = chase_batch_direct_var::<K>(
                        self.edges,
                        &mut j,
                        &mut self.tape[base..base + K * batch],
                        self.bits,
                        self.mask,
                        batch,
                    );
                    hit = h;
                    if p > 0 {
                        self.steps += K * p;
                        if p == batch {
                            for (i, lane) in lanes.iter().enumerate() {
                                let s = usize::from(lane.seg);
                                let start = base + i * batch;
                                self.meta.append_seg_run(s, start as u32, p as u16);
                                self.seg_steps[s] += p;
                            }
                            self.tape_len = base + K * batch;
                        } else {
                            // Compact partial hit batch in place so `tape_len` advances by `K * p`.
                            for i in 1..K {
                                let src_s = base + i * batch;
                                let dst_s = base + i * p;
                                self.tape.copy_within(src_s..src_s + p, dst_s);
                            }
                            for (i, lane) in lanes.iter().enumerate() {
                                let s = usize::from(lane.seg);
                                let start = base + i * p;
                                self.meta.append_seg_run(s, start as u32, p as u16);
                                self.seg_steps[s] += p;
                            }
                            self.tape_len = base + K * p;
                        }
                    }
                }
                ChaseMode::Stride256Clamped8
                | ChaseMode::Stride256Clamped10
                | ChaseMode::Stride256Pow2_8 => {
                    let base = self.tape_len;
                    let dst = &mut self.tape[base..base + K * CHASE_BATCH];
                    let (p, h) = if self.mode == ChaseMode::Stride256Pow2_8 {
                        dispatch_stride256_pow2::<K>(
                            self.edges, &mut j, dst, self.bits, self.mask, batch,
                        )
                    } else {
                        dispatch_stride256_clamped::<K>(
                            self.edges, &mut j, dst, self.bits, self.mask, batch,
                        )
                    };
                    hit = h;
                    if p > 0 {
                        self.steps += K * p;
                        if p == CHASE_BATCH {
                            // Common path (~95%+ of batches): zero copy!
                            for (i, lane) in lanes.iter().enumerate() {
                                let s = usize::from(lane.seg);
                                let start = base + i * CHASE_BATCH;
                                self.meta
                                    .append_seg_run(s, start as u32, CHASE_BATCH as u16);
                                self.seg_steps[s] += CHASE_BATCH;
                            }
                            self.tape_len = base + K * CHASE_BATCH;
                        } else {
                            // Rare hit or final tail (<5%): compact `1..K` in-place in L1d.
                            for i in 1..K {
                                let src_s = base + i * CHASE_BATCH;
                                let dst_s = base + i * p;
                                self.tape.copy_within(src_s..src_s + p, dst_s);
                            }
                            for (i, lane) in lanes.iter().enumerate() {
                                let s = usize::from(lane.seg);
                                let start = base + i * p;
                                self.meta.append_seg_run(s, start as u32, p as u16);
                                self.seg_steps[s] += p;
                            }
                            self.tape_len = base + K * p;
                        }
                    }
                }
            }
            if hit {
                break;
            }
        }
        for i in 0..K {
            lanes[i].j = j[i];
        }
        hit || (0..K).any(|i| self.edges[j[i] as usize] & TAG != 0)
    }
}

// =========================================================================
// Phase B: PackedWord32 Slab Spelling + Stateless-Cut RLE1 + CRC32
// =========================================================================

#[inline(never)]
pub fn spell_p32_single_leaf<const SLAB: usize>(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i < clen && f < SLAB {
        let w = &words32[usize::from(codes[i])];
        let wl = w[31];
        if wl < 32 {
            slab[f..f + 32].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

#[inline(never)]
pub fn spell_p32_dual2_leaf<const SLAB: usize>(
    codes: &[u16],
    words32: &[[u8; 32]],
    spelling: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
) -> usize {
    assert!(slab.len() >= SLAB + SLAB_PAD);
    let mut f = *fill;
    let mut i = 0usize;
    let clen = codes.len();
    let sp_len = spelling.len();
    while i + 1 < clen && f < SLAB {
        let w0 = &words32[usize::from(codes[i])];
        let w1 = &words32[usize::from(codes[i + 1])];
        let t0 = w0[31];
        let t1 = w1[31];
        if (t0 | t1) < 32 {
            let dst: &mut [u8; 64] = (&mut slab[f..f + 64]).try_into().unwrap();
            dst[0..32].copy_from_slice(w0);
            let o1 = usize::from(t0 & 31);
            dst[o1..o1 + 32].copy_from_slice(w1);
            f += o1 + usize::from(t1 & 31);
            i += 2;
        } else if t0 < 32 {
            slab[f..f + 32].copy_from_slice(w0);
            f += usize::from(t0);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w0[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w0[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    while i < clen && f < SLAB {
        let w = &words32[usize::from(codes[i])];
        let wl = w[31];
        if wl < 32 {
            slab[f..f + 32].copy_from_slice(w);
            f += usize::from(wl);
            i += 1;
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            let wlen = end.saturating_sub(start);
            if f + wlen < SLAB && end + 32 <= sp_len {
                let mut s = start;
                let mut d = f;
                let target = f + wlen;
                while d < target {
                    slab[d..d + 32].copy_from_slice(&spelling[s..s + 32]);
                    s += 32;
                    d += 32;
                }
                f = target;
                i += 1;
            } else {
                break;
            }
        }
    }
    *fill = f;
    i
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_slice_through_slab<const SLAB: usize>(
    mut bytes: &[u8],
    slab: &mut [u8],
    fill: &mut usize,
    flushed_bwt: &mut usize,
    n: usize,
    state: &mut RleState,
    out: &mut OutSink<'_>,
    crc: &mut u32,
    kernels: Kernels,
) -> Result<(), PhaseBErr> {
    while !bytes.is_empty() {
        let space = SLAB.saturating_sub(*fill);
        if space == 0 {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
            continue;
        }
        let take = bytes.len().min(space);
        slab[*fill..*fill + take].copy_from_slice(&bytes[..take]);
        *fill += take;
        bytes = &bytes[take..];
        if *fill >= SLAB {
            flush_slab_simd(slab, fill, flushed_bwt, n, state, out, crc, kernels, false)?;
        }
    }
    Ok(())
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spell_p32_cycle<const SLAB: usize, const DUAL2: bool>(
    cycle_segs: &[u16],
    is_periodic: bool,
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    meta: &mut TapeMeta,
    tape: &[u16],
    out: &mut OutSink<'_>,
    kernels: Kernels,
) -> Result<u32, PhaseBErr> {
    out.reset();
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let slab = &mut meta.slab[..SLAB + SLAB_PAD];

    if is_periodic {
        let mut period_bytes = 0usize;
        for &seg in cycle_segs {
            let mut ridx = meta.seg_head[usize::from(seg)];
            while ridx != NONE_RUN {
                let run = meta.run_pool[ridx as usize];
                let slice = &tape[run.start as usize..run.start as usize + usize::from(run.len)];
                for &code in slice {
                    let w = &words32[usize::from(code)];
                    let wl = w[31];
                    let bytes: &[u8] = if wl < 32 {
                        &w[..usize::from(wl)]
                    } else {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        &spelling[start..end]
                    };
                    period_bytes += bytes.len();
                    if period_bytes > n {
                        return Err(PhaseBErr::CorruptLen);
                    }
                    spell_slice_through_slab::<SLAB>(
                        bytes,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                }
                ridx = run.next;
            }
        }
        if period_bytes == 0 || !n.is_multiple_of(period_bytes) {
            return Err(PhaseBErr::CorruptLen);
        }
        let reps = n / period_bytes;
        for _ in 1..reps {
            for &seg in cycle_segs {
                let mut ridx = meta.seg_head[usize::from(seg)];
                while ridx != NONE_RUN {
                    let run = meta.run_pool[ridx as usize];
                    let slice =
                        &tape[run.start as usize..run.start as usize + usize::from(run.len)];
                    for &code in slice {
                        let w = &words32[usize::from(code)];
                        let wl = w[31];
                        let bytes: &[u8] = if wl < 32 {
                            &w[..usize::from(wl)]
                        } else {
                            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                            &spelling[start..end]
                        };
                        spell_slice_through_slab::<SLAB>(
                            bytes,
                            slab,
                            &mut fill,
                            &mut flushed_bwt,
                            n,
                            &mut state,
                            out,
                            &mut crc,
                            kernels,
                        )?;
                    }
                    ridx = run.next;
                }
            }
        }
        flush_slab_simd(
            slab,
            &mut fill,
            &mut flushed_bwt,
            n,
            &mut state,
            out,
            &mut crc,
            kernels,
            true,
        )?;
        if flushed_bwt != n {
            return Err(PhaseBErr::CorruptLen);
        }
        return Ok(!crc);
    }

    for &seg in cycle_segs {
        let mut ridx = meta.seg_head[usize::from(seg)];
        while ridx != NONE_RUN {
            let run = meta.run_pool[ridx as usize];
            let slice = &tape[run.start as usize..run.start as usize + usize::from(run.len)];
            let mut off = 0usize;
            while off < slice.len() {
                let rem = &slice[off..];
                let adv = if DUAL2 {
                    spell_p32_dual2_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                } else {
                    spell_p32_single_leaf::<SLAB>(rem, words32, spelling, slab, &mut fill)
                };
                off += adv;
                if fill >= SLAB {
                    flush_slab_simd(
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                        false,
                    )?;
                }
                if off < slice.len() && adv == 0 {
                    let w = &words32[usize::from(slice[off])];
                    let wl = w[31];
                    let bytes: &[u8] = if wl < 32 {
                        &w[..usize::from(wl)]
                    } else {
                        let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
                        let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                        &spelling[start..end]
                    };
                    spell_slice_through_slab::<SLAB>(
                        bytes,
                        slab,
                        &mut fill,
                        &mut flushed_bwt,
                        n,
                        &mut state,
                        out,
                        &mut crc,
                        kernels,
                    )?;
                    off += 1;
                }
            }
            ridx = run.next;
        }
    }
    flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    )?;
    if flushed_bwt != n {
        return Err(PhaseBErr::CorruptLen);
    }
    Ok(!crc)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn fallback_emit_p32_rle_crc(
    edges: &[u32],
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    meta: &mut TapeMeta,
    out: &mut OutSink<'_>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    out.reset();
    let mask = (1u32 << bits) - 1;
    let mut state = RleState::clean();
    let mut crc = !0u32;
    let mut fill = 0usize;
    let mut flushed_bwt = 0usize;
    let need_slab = MAX_SLAB_BYTES + SLAB_PAD;
    if meta.slab.len() < need_slab {
        meta.slab.resize(need_slab, 0);
    }
    let slab = &mut meta.slab[..16 * 1024 + SLAB_PAD];
    let mut j = mark;
    let mut total = 0usize;
    while total < n {
        let edge = edges[j as usize] & !TAG;
        let code = (edge >> bits) as usize;
        j = edge & mask;
        let w = &words32[code];
        let wl = w[31];
        let bytes: &[u8] = if wl < 32 {
            &w[..usize::from(wl)]
        } else {
            let start = u32::from_le_bytes(w[..4].try_into().unwrap()) as usize;
            let end = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
            &spelling[start..end]
        };
        let take = bytes.len().min(n - total);
        if let Err(e) = spell_slice_through_slab::<16384>(
            &bytes[..take],
            slab,
            &mut fill,
            &mut flushed_bwt,
            n,
            &mut state,
            out,
            &mut crc,
            kernels,
        ) {
            return match e {
                PhaseBErr::Rle(err) => Err(err),
                PhaseBErr::CorruptLen => Ok(u32::MAX),
            };
        }
        total += take;
    }
    match flush_slab_simd(
        slab,
        &mut fill,
        &mut flushed_bwt,
        n,
        &mut state,
        out,
        &mut crc,
        kernels,
        true,
    ) {
        Ok(()) => Ok(!crc),
        Err(PhaseBErr::Rle(err)) => Err(err),
        Err(PhaseBErr::CorruptLen) => Ok(u32::MAX),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_p32_cycle_rle_crc(
    cfg: CycleConfig,
    edges: &mut Vec<u32>,
    m: usize,
    spelling: &[u8],
    words32: &[[u8; 32]],
    n: usize,
    mark: u32,
    bits: u32,
    meta: &mut TapeMeta,
    tape: &mut Vec<u16>,
    out: &mut OutSink<'_>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let mask = (1u32 << bits) - 1;
    let pow2 = cfg.chase.needs_pow2_edges();
    if pow2 && edges.len() <= mask as usize {
        let need = mask as usize + 1;
        if edges.capacity() < need {
            edges.reserve_exact(need - edges.len());
        }
        edges.resize(need, 0);
    }

    let num_anchors = usize::from(cfg.anchors).clamp(1, MAX_ANCHORS);
    let mut anchors = [0u32; MAX_ANCHORS];
    for (k, slot) in anchors.iter_mut().take(num_anchors).enumerate() {
        let a = mark as u64 + (k as u64 * m as u64) / num_anchors as u64;
        *slot = (a % m as u64) as u32;
    }
    let anchors_slice = &anchors[..num_anchors];
    for &a in anchors_slice {
        edges[a as usize] |= TAG;
    }
    meta.reset(tape, m, num_anchors, cfg.slab_bytes, cfg.chase);

    let max_lanes = usize::from(cfg.chase.lanes())
        .clamp(1, MAX_LANES)
        .min(num_anchors);
    let mut ends = [u32::MAX; MAX_ANCHORS];
    let mut seg_steps = [0usize; MAX_ANCHORS];

    let edges_view: &[u32] = if pow2 {
        &edges[..=mask as usize]
    } else {
        &edges[..m]
    };

    let bad = {
        let mut c = Chase {
            edges: edges_view,
            bits,
            mask,
            m,
            steps: 0,
            num_anchors,
            anchors: anchors_slice,
            ends: &mut ends[..num_anchors],
            seg_steps: &mut seg_steps[..num_anchors],
            next: 0,
            bad: false,
            mode: cfg.chase,
            meta,
            tape: tape.as_mut_slice(),
            tape_len: 0,
        };
        let mut lanes: Vec<ChaseLane> = Vec::with_capacity(max_lanes);
        for _ in 0..max_lanes {
            let mut lane = ChaseLane { j: 0, seg: 0 };
            if c.start(&mut lane) {
                lanes.push(lane);
            }
        }
        while !lanes.is_empty() && !c.bad {
            let ok = match lanes.len() {
                12 => c.run::<12>(&mut lanes),
                11 => c.run::<11>(&mut lanes),
                10 => c.run::<10>(&mut lanes),
                9 => c.run::<9>(&mut lanes),
                8 => c.run::<8>(&mut lanes),
                7 => c.run::<7>(&mut lanes),
                6 => c.run::<6>(&mut lanes),
                5 => c.run::<5>(&mut lanes),
                4 => c.run::<4>(&mut lanes),
                3 => c.run::<3>(&mut lanes),
                2 => c.run::<2>(&mut lanes),
                _ => c.run::<1>(&mut lanes),
            };
            if !ok {
                c.bad = true;
                break;
            }
            let mut i = 0;
            while i < lanes.len() {
                if c.hit(&lanes[i]) && !c.start(&mut lanes[i]) {
                    lanes.swap_remove(i);
                    continue;
                }
                i += 1;
            }
        }
        c.bad
    };

    for &a in anchors_slice {
        edges[a as usize] &= !TAG;
    }

    if bad {
        return fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
        );
    }

    let mut cycle_segs = [0u16; MAX_ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; MAX_ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    let m_u32 = m as u32;
    for _ in 0..num_anchors {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u16;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match anchor_index_o1(ends[seg], mark, m_u32, anchors_slice) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let cycle_steps: usize = cycle_segs[..num_cycle]
        .iter()
        .map(|&s| seg_steps[usize::from(s)])
        .sum();
    if !closed || cycle_steps == 0 || cycle_steps > m {
        return fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
        );
    }

    let is_periodic = cycle_steps < m;
    let res = match (cfg.slab_bytes, cfg.leaf) {
        (8192, SpellLeaf::P32Single) => spell_p32_cycle::<8192, false>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (8192, SpellLeaf::P32Dual2) => spell_p32_cycle::<8192, true>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (_, SpellLeaf::P32Single) => spell_p32_cycle::<16384, false>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
        (_, SpellLeaf::P32Dual2) => spell_p32_cycle::<16384, true>(
            &cycle_segs[..num_cycle],
            is_periodic,
            spelling,
            words32,
            n,
            meta,
            tape,
            out,
            kernels,
        ),
    };

    match res {
        Ok(c) => Ok(c),
        Err(PhaseBErr::Rle(e)) => Err(e),
        Err(PhaseBErr::CorruptLen) => fallback_emit_p32_rle_crc(
            &edges[..m],
            spelling,
            words32,
            n,
            mark,
            bits,
            meta,
            out,
            kernels,
        ),
    }
}
