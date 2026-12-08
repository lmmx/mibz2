#![forbid(unsafe_code)]
//! Parameterized `#![forbid(unsafe_code)]` 4-lane forward emission walks for `OpenCells`:
//! - Verbatim shipped control (`SLAB = 4096, ANCHORS = 16`, `O(A*f)` chunk ordering)
//! - Static L1-lean slab x high-density anchor grid (`SLAB` in `512..=4096`, `ANCHORS` in `16..=128`)
//!   with `O(A + f)` counting-sort bucket ordering and `O(1)` modular anchor-inverse lookup
//! - Dynamic Absorbing Multi-Anchor walk (`ANCHORS` in `128..=256` tags with bounded `MAX_SEGS` in
//!   `16..=64` emitted segments and per-segment step budgets, preserving `<= 80 KiB` Arena)

use super::{emit, long_word, repeat, INLINE, LONG};

const TAG: u32 = 1 << 31;
const LANES: usize = 4;
const MIN_ROWS: u32 = 256;

/// Walk variant selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkMode {
    /// Verbatim shipped `src/open/lanes.rs` (`SLAB=4096, A=16`, `O(A*f)` scan, `80 KiB` arena).
    ShipS4KA16,
    /// `SLAB=4096, A=16` with `O(A+f)` bucket assembly + `O(1)` inverse.
    BktS4KA16,
    /// `SLAB=2048, A=32`, `O(A+f)` bucket (`72 KiB` arena, `8 KiB` active L1d slabs).
    S2KA32,
    /// `SLAB=1024, A=64`, `O(A+f)` bucket (`68 KiB` arena, `4 KiB` active L1d slabs).
    S1KA64,
    /// `SLAB=512, A=128`, `O(A+f)` bucket (`66 KiB` arena, `2 KiB` active L1d slabs).
    S512A128,
    /// `SLAB=1024, A=32`, `O(A+f)` bucket (`36 KiB` arena, `4 KiB` active L1d slabs).
    S1KA32,
    /// Diagnostic: `SLAB=2048, A=64` (`136 KiB` worst-case / `~64 KiB` avg tails).
    S2KA64Diag,
    /// Absorbing: `SLAB=4096, A=128 tags, MAX_SEGS=16` (`80 KiB` arena).
    AbsS4KA128M16,
    /// Absorbing: `SLAB=2048, A=128 tags, MAX_SEGS=32` (`72 KiB` arena).
    AbsS2KA128M32,
    /// Absorbing: `SLAB=1024, A=256 tags, MAX_SEGS=64` (`68 KiB` arena).
    AbsS1KA256M64,
    /// Stage 2 Rescue R1: `SLAB=4096, A=32`, `O(A+f)` bucket + `O(1)` inverse (0 extra flushes vs C0).
    R1S4KA32,
    /// Stage 2 Rescue R2: `SLAB=4096, A=64`, `O(A+f)` bucket + `O(1)` inverse (0 extra flushes vs C0).
    R2S4KA64,
    /// Stage 2 Rescue R3: Adaptive `SLAB=4096` (`A=32` for `m >= 80_000`, `A=16` for smaller `m`).
    R3S4KAdapt,
    /// Stage 2 Rescue R4: `SLAB=2048, A=32` (`<= 72 KiB` strict arena) with inline-flush fast path.
    R4S2KA32Inl,
}

impl WalkMode {
    pub const ALL: &'static [(&'static str, WalkMode)] = &[
        ("C0_S4K_A16", WalkMode::ShipS4KA16),
        ("V0_S4K_A16_BKT", WalkMode::BktS4KA16),
        ("V1a_S2K_A32", WalkMode::S2KA32),
        ("V1b_S1K_A64", WalkMode::S1KA64),
        ("V1c_S512_A128", WalkMode::S512A128),
        ("V1d_S1K_A32", WalkMode::S1KA32),
        ("V1e_S2K_A64_DIAG", WalkMode::S2KA64Diag),
        ("V2a_ABS_S4K_A128_M16", WalkMode::AbsS4KA128M16),
        ("V2b_ABS_S2K_A128_M32", WalkMode::AbsS2KA128M32),
        ("V2c_ABS_S1K_A256_M64", WalkMode::AbsS1KA256M64),
        ("R1_S4K_A32", WalkMode::R1S4KA32),
        ("R2_S4K_A64", WalkMode::R2S4KA64),
        ("R3_S4K_ADAPT", WalkMode::R3S4KAdapt),
        ("R4_S2K_A32_INL", WalkMode::R4S2KA32Inl),
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, m)| *m == self)
            .map(|(n, _)| *n)
            .unwrap_or("unknown")
    }
}

/// Exact step and segment telemetry collected when `stats: Option<&mut WalkStats>` is `Some`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WalkStats {
    pub blocks: u64,
    pub total_m: u64,
    pub steps_k: [u64; 5],
    pub segs_emitted: u64,
    pub anchors_absorbed: u64,
    pub chunks_flushed: u64,
    pub tails_bytes: u64,
    pub max_block_tails: u64,
    pub fallbacks: u64,
}

impl WalkStats {
    pub fn k_lt4_steps(&self) -> u64 {
        self.steps_k[1] + self.steps_k[2] + self.steps_k[3]
    }

    pub fn total_run_steps(&self) -> u64 {
        self.steps_k[1] + self.steps_k[2] + self.steps_k[3] + self.steps_k[4]
    }

    /// Equivalent serial latency units (`sum_k steps_k[k] / k`).
    pub fn latency_units(&self) -> f64 {
        self.steps_k[4] as f64 / 4.0
            + self.steps_k[3] as f64 / 3.0
            + self.steps_k[2] as f64 / 2.0
            + self.steps_k[1] as f64
    }
}

#[inline(always)]
pub(super) fn fits(wide: bool, words: usize, m: u32, bits: u32) -> bool {
    !wide && m >= MIN_ROWS && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

/// Reusable per-worker Arena. Keeps slabs at the active `SLAB` size so `heap_bytes()` reflects
/// the exact bounded working set of the active walk variant.
#[derive(Default)]
#[allow(clippy::vec_box)]
pub struct Arena {
    slabs_4k: Vec<Box<[u8; 4096]>>,
    slabs_2k: Vec<Box<[u8; 2048]>>,
    slabs_2k_pad: Vec<Box<[u8; 2048 + INLINE]>>,
    slabs_1k: Vec<Box<[u8; 1024]>>,
    slabs_512: Vec<Box<[u8; 512]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Arena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    pub fn heap_bytes(&self) -> usize {
        self.slabs_4k.len() * 4096
            + self.slabs_2k.len() * 2048
            + self.slabs_2k_pad.len() * (2048 + INLINE)
            + self.slabs_1k.len() * 1024
            + self.slabs_512.len() * 512
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }

    fn push_tail(&mut self, bytes: &[u8], max_tails: usize) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > max_tails {
            return None;
        }
        if self.tails.capacity() < need {
            let target = (self.tails.capacity().saturating_mul(2))
                .max(need)
                .min(max_tails);
            self.tails.reserve_exact(target - self.tails.len());
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

trait SlabPool<const SLAB: usize> {
    fn take_slab(&mut self) -> Box<[u8; SLAB]>;
    fn return_slab(&mut self, slab: Box<[u8; SLAB]>);
}

impl SlabPool<4096> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 4096]> {
        self.slabs_4k
            .pop()
            .unwrap_or_else(|| vec![0u8; 4096].into_boxed_slice().try_into().unwrap())
    }
    fn return_slab(&mut self, slab: Box<[u8; 4096]>) {
        self.slabs_4k.push(slab);
    }
}

impl SlabPool<2048> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 2048]> {
        self.slabs_2k
            .pop()
            .unwrap_or_else(|| vec![0u8; 2048].into_boxed_slice().try_into().unwrap())
    }
    fn return_slab(&mut self, slab: Box<[u8; 2048]>) {
        self.slabs_2k.push(slab);
    }
}

impl SlabPool<1024> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 1024]> {
        self.slabs_1k
            .pop()
            .unwrap_or_else(|| vec![0u8; 1024].into_boxed_slice().try_into().unwrap())
    }
    fn return_slab(&mut self, slab: Box<[u8; 1024]>) {
        self.slabs_1k.push(slab);
    }
}

impl SlabPool<512> for Arena {
    fn take_slab(&mut self) -> Box<[u8; 512]> {
        self.slabs_512
            .pop()
            .unwrap_or_else(|| vec![0u8; 512].into_boxed_slice().try_into().unwrap())
    }
    fn return_slab(&mut self, slab: Box<[u8; 512]>) {
        self.slabs_512.push(slab);
    }
}

/// Exact `O(1)` inverse for uniform rank anchors `anchors[k] = (mark + k*m/A) % m` (`m >= A`).
#[inline(always)]
fn find_anchor_o1<const ANCHORS: usize>(
    j: u32,
    mark: u32,
    m: u32,
    anchors: &[u32; ANCHORS],
) -> Option<usize> {
    let d = if j >= mark { j - mark } else { j + m - mark };
    let k_est = ((d as u64 * ANCHORS as u64) / m as u64) as usize;
    if k_est < ANCHORS && anchors[k_est] == j {
        Some(k_est)
    } else if k_est + 1 < ANCHORS && anchors[k_est + 1] == j {
        Some(k_est + 1)
    } else {
        None
    }
}

/// Bit-reversal of `i` in `0..ANCHORS` (power-of-two `ANCHORS`) for maximally spaced barrier order.
#[inline(always)]
fn bit_rev_anchor<const ANCHORS: usize>(i: usize) -> usize {
    debug_assert!(ANCHORS.is_power_of_two());
    let shift = usize::BITS - ANCHORS.trailing_zeros();
    i.reverse_bits() >> shift
}

/// Shared in-place chunk permutation + backward tail stitch (`O(A + f)` bucket or verbatim `O(A*f)`).
#[allow(clippy::too_many_arguments)]
fn permute_and_stitch<const SLAB: usize, const MAX_SEGS: usize, const BUCKET_ORDER: bool>(
    arena: &mut Arena,
    out: &mut Vec<u8>,
    n: usize,
    cycle_segs: &[u8; MAX_SEGS],
    num_cycle: usize,
    in_cycle: &[bool; MAX_SEGS],
    tail_span: &[(u32, u16); MAX_SEGS],
) -> bool
where
    Arena: SlabPool<SLAB>,
{
    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; MAX_SEGS];
    arena.order.clear();

    let on_cycle_chunks = if BUCKET_ORDER {
        // O(MAX_SEGS + f) two-pass counting sort into `arena.order`.
        let mut counts = [0u16; MAX_SEGS];
        for &owner in &arena.chunk_seg {
            counts[usize::from(owner)] += 1;
        }
        let mut pos = [0usize; MAX_SEGS];
        let mut total = 0usize;
        for &s in &cycle_segs[..num_cycle] {
            let si = usize::from(s);
            let c = usize::from(counts[si]);
            seg_chunks[si] = c;
            pos[si] = total;
            total += c;
        }
        let on_cycle = total;
        for si in 0..MAX_SEGS {
            if !in_cycle[si] && counts[si] > 0 {
                pos[si] = total;
                total += usize::from(counts[si]);
            }
        }
        debug_assert_eq!(total, f);
        arena.order.resize(f, 0);
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            let si = usize::from(owner);
            let p = pos[si];
            arena.order[p] = chunk_id as u16;
            pos[si] = p + 1;
        }
        on_cycle
    } else {
        arena.order.reserve(f);
        for &s in &cycle_segs[..num_cycle] {
            let mut count = 0usize;
            for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
                if owner == s {
                    arena.order.push(chunk_id as u16);
                    count += 1;
                }
            }
            seg_chunks[usize::from(s)] = count;
        }
        let on_cycle = arena.order.len();
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if !in_cycle[usize::from(owner)] {
                arena.order.push(chunk_id as u16);
            }
        }
        on_cycle
    };
    debug_assert_eq!(arena.order.len(), f);

    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let mut tmp = arena.take_slab();
        for start in 0..f {
            if arena.visited[start] || usize::from(arena.order[start]) == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(&*tmp);
                    break;
                }
                out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
        arena.return_slab(tmp);
    }

    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        return false;
    }

    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
        let seg_bytes = seg_chunks[usize::from(s)] * SLAB;
        if seg_bytes > 0 {
            src -= seg_bytes;
            dst -= seg_bytes;
            if dst != src {
                out.copy_within(src..src + seg_bytes, dst);
            }
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);
    if cycle_bytes < n {
        repeat(n, out);
    }
    true
}

// ============================================================================
// Static Multi-Anchor Walk (Shipped control + L1-lean SLAB x ANCHORS grid)
// ============================================================================

struct StaticLane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct StaticWalk<'a, const SLAB: usize, const ANCHORS: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    max_tails: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
    steps_k: [u64; 5],
}

impl<const SLAB: usize, const ANCHORS: usize> StaticWalk<'_, SLAB, ANCHORS>
where
    Arena: SlabPool<SLAB>,
{
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut StaticLane<SLAB>) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut StaticLane<SLAB>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut StaticLane<SLAB>, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn start(&mut self, lane: &mut StaticLane<SLAB>) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut StaticLane<SLAB>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], self.max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize, const RECORD: bool>(&mut self, lanes: &mut [StaticLane<SLAB>]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        if RECORD {
            self.steps_k[K] += (K * done) as u64;
        }
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_static<
    const SLAB: usize,
    const ANCHORS: usize,
    const BUCKET_ORDER: bool,
    const RECORD: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
    mut stats: Option<&mut WalkStats>,
) where
    Arena: SlabPool<SLAB>,
{
    let m = edges.len();
    debug_assert!(m >= ANCHORS && m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let max_tails = ANCHORS * SLAB;
    let mut w = StaticWalk::<SLAB, ANCHORS> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        max_tails,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
        steps_k: [0; 5],
    };
    let mut lanes: Vec<StaticLane<SLAB>> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = StaticLane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4, RECORD>(&mut lanes),
            3 => w.run::<3, RECORD>(&mut lanes),
            2 => w.run::<2, RECORD>(&mut lanes),
            _ => w.run::<1, RECORD>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span, steps_k) = (w.bad, w.ends, w.tail_span, w.steps_k);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        if let Some(st) = stats.as_deref_mut() {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        let next_opt = if BUCKET_ORDER {
            find_anchor_o1(ends[seg], mark, m as u32, &anchors)
        } else {
            anchors.iter().position(|&a| a == ends[seg])
        };
        match next_opt {
            Some(next) => seg = next,
            None => break,
        }
    }

    let ok = closed
        && permute_and_stitch::<SLAB, ANCHORS, BUCKET_ORDER>(
            arena,
            out,
            n,
            &cycle_segs,
            num_cycle,
            &in_cycle,
            &tail_span,
        );
    if !ok {
        if let Some(st) = stats.as_deref_mut() {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    if RECORD {
        if let Some(st) = stats {
            st.blocks += 1;
            st.total_m += m as u64;
            for (dst, &src) in st.steps_k.iter_mut().zip(steps_k.iter()).skip(1) {
                *dst += src;
            }
            st.segs_emitted += ANCHORS as u64;
            st.chunks_flushed += arena.chunk_seg.len() as u64;
            let tb = arena.tails.len() as u64;
            st.tails_bytes += tb;
            st.max_block_tails = st.max_block_tails.max(tb);
        }
    }
}

// ============================================================================
// Dynamic Absorbing Multi-Anchor Walk (`ANCHORS` tags -> `<= MAX_SEGS` segments)
// ============================================================================

struct AbsLane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
    seg_steps: u32,
}

struct AbsWalk<'a, const SLAB: usize, const ANCHORS: usize, const MAX_SEGS: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    mark: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    max_tails: usize,
    budget: u32,
    anchors: [u32; ANCHORS],
    /// Bitset of anchors already started as a segment OR absorbed by a walk.
    claimed: [u64; 4],
    /// `0xFF` if unclaimed or absorbed; otherwise the segment ID (`0..MAX_SEGS`) starting here.
    anchor_to_seg: [u8; ANCHORS],
    /// Segment ID whose starting anchor `seg` stopped at (`0xFF` unset).
    end_seg: [u8; MAX_SEGS],
    tail_span: [(u32, u16); MAX_SEGS],
    /// Reserved `(seg_id, anchor_idx)` pairs waiting to be walked.
    ready: [(u8, u16); MAX_SEGS],
    rq_head: usize,
    rq_tail: usize,
    num_segs: usize,
    /// Cursor over bit-reversed indices `0..ANCHORS` for planting fresh barriers.
    unclaimed_pos: usize,
    bad: bool,
    steps_k: [u64; 5],
    absorbed_count: u64,
}

impl<const SLAB: usize, const ANCHORS: usize, const MAX_SEGS: usize>
    AbsWalk<'_, SLAB, ANCHORS, MAX_SEGS>
where
    Arena: SlabPool<SLAB>,
{
    #[inline(always)]
    fn is_claimed(&self, k: usize) -> bool {
        (self.claimed[k >> 6] & (1u64 << (k & 63))) != 0
    }

    #[inline(always)]
    fn set_claimed(&mut self, k: usize) {
        self.claimed[k >> 6] |= 1u64 << (k & 63);
    }

    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut AbsLane<SLAB>) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut AbsLane<SLAB>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut AbsLane<SLAB>, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    fn flush_segment_tail(&mut self, lane: &mut AbsLane<SLAB>) {
        let seg = usize::from(lane.seg);
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], self.max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
    }

    /// Pop next `(seg_id, anchor_idx)` to walk: plants fresh bit-reversed barriers while
    /// `num_segs < MAX_SEGS` (maximizing parallel splits), then drains `ready`.
    fn next_work(&mut self) -> Option<(u8, usize)> {
        if self.num_segs < MAX_SEGS {
            while self.unclaimed_pos < ANCHORS {
                let k = bit_rev_anchor::<ANCHORS>(self.unclaimed_pos);
                self.unclaimed_pos += 1;
                if !self.is_claimed(k) {
                    let seg = self.num_segs as u8;
                    self.num_segs += 1;
                    self.set_claimed(k);
                    self.anchor_to_seg[k] = seg;
                    return Some((seg, k));
                }
            }
        }
        if self.rq_head < self.rq_tail {
            let (seg, k) = self.ready[self.rq_head];
            self.rq_head += 1;
            return Some((seg, usize::from(k)));
        }
        None
    }

    /// Handle landing on a tagged row (`edges[lane.j] & TAG != 0`).
    /// Returns `true` if `lane`'s current segment ended (either cleanly or via `self.bad`),
    /// or `false` if one or more unclaimed anchors were absorbed and `lane` continues walking.
    fn resolve_hit(&mut self, lane: &mut AbsLane<SLAB>) -> bool {
        while self.edges[lane.j as usize] & TAG != 0 {
            let Some(k) = find_anchor_o1(lane.j, self.mark, self.m as u32, &self.anchors) else {
                self.bad = true;
                return true;
            };
            if self.is_claimed(k) {
                let target_seg = self.anchor_to_seg[k];
                if target_seg == 0xFF {
                    // Hit an already-absorbed anchor -> corrupt non-bijective edges.
                    self.bad = true;
                    return true;
                }
                self.end_seg[usize::from(lane.seg)] = target_seg;
                self.flush_segment_tail(lane);
                return true;
            }
            // Anchor `k` is unclaimed: decide ABSORB vs STOP+RESERVE.
            if lane.seg_steps < self.budget || self.num_segs >= MAX_SEGS {
                // Absorb `k` in-place in the same slab (zero tail flush, zero new segment).
                if self.steps >= self.m {
                    self.bad = true;
                    return true;
                }
                self.set_claimed(k);
                self.absorbed_count += 1;
                let edge = self.edges[lane.j as usize] & !TAG;
                self.word(lane, edge);
                self.steps += 1;
                lane.seg_steps += 1;
                if self.bad {
                    return true;
                }
            } else {
                // Segment reached budget and we have a segment slot: stop at `k` and reserve it.
                let next_seg = self.num_segs as u8;
                self.num_segs += 1;
                self.set_claimed(k);
                self.anchor_to_seg[k] = next_seg;
                self.ready[self.rq_tail] = (next_seg, k as u16);
                self.rq_tail += 1;
                self.end_seg[usize::from(lane.seg)] = next_seg;
                self.flush_segment_tail(lane);
                return true;
            }
        }
        false
    }

    fn start(&mut self, lane: &mut AbsLane<SLAB>) -> bool {
        loop {
            if self.bad {
                return false;
            }
            let Some((seg, k)) = self.next_work() else {
                return false;
            };
            if self.steps >= self.m {
                self.bad = true;
                return false;
            }
            lane.seg = seg;
            lane.off = 0;
            lane.seg_steps = 1;
            let edge = self.edges[self.anchors[k] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if self.bad {
                return false;
            }
            if !self.resolve_hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(never)]
    fn run<const K: usize, const RECORD: bool>(&mut self, lanes: &mut [AbsLane<SLAB>]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        if RECORD {
            self.steps_k[K] += (K * done) as u64;
        }
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
            lanes[i].seg_steps += done as u32;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_absorbing<
    const SLAB: usize,
    const ANCHORS: usize,
    const MAX_SEGS: usize,
    const RECORD: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
    mut stats: Option<&mut WalkStats>,
) where
    Arena: SlabPool<SLAB>,
{
    let m = edges.len();
    debug_assert!(m >= ANCHORS && m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let max_tails = MAX_SEGS * SLAB;
    // Target ~0.75 * m / MAX_SEGS minimum steps before splitting at an unclaimed anchor,
    // merging tiny segments while keeping long gaps bounded.
    let budget = ((m * 3) / (4 * MAX_SEGS)).max(1) as u32;
    let mut w = AbsWalk::<SLAB, ANCHORS, MAX_SEGS> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        mark,
        arena,
        out,
        n,
        steps: 0,
        m,
        max_tails,
        budget,
        anchors,
        claimed: [0u64; 4],
        anchor_to_seg: [0xFF; ANCHORS],
        end_seg: [0xFF; MAX_SEGS],
        tail_span: [(0, 0); MAX_SEGS],
        ready: [(0, 0); MAX_SEGS],
        rq_head: 0,
        rq_tail: 0,
        num_segs: 0,
        unclaimed_pos: 0,
        bad: false,
        steps_k: [0; 5],
        absorbed_count: 0,
    };
    let mut lanes: Vec<AbsLane<SLAB>> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = AbsLane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
            seg_steps: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4, RECORD>(&mut lanes),
            3 => w.run::<3, RECORD>(&mut lanes),
            2 => w.run::<2, RECORD>(&mut lanes),
            _ => w.run::<1, RECORD>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.edges[lanes[i].j as usize] & TAG != 0
                && w.resolve_hit(&mut lanes[i])
                && !w.start(&mut lanes[i])
            {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, end_seg, tail_span, num_segs, steps_k, absorbed_count) = (
        w.bad,
        w.end_seg,
        w.tail_span,
        w.num_segs,
        w.steps_k,
        w.absorbed_count,
    );
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad || num_segs == 0 {
        if let Some(st) = stats.as_deref_mut() {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    let mut cycle_segs = [0u8; MAX_SEGS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; MAX_SEGS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..num_segs {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        let next = end_seg[seg];
        if next == 0 {
            closed = true;
            break;
        }
        if usize::from(next) >= num_segs {
            break;
        }
        seg = usize::from(next);
    }

    if !closed
        || !permute_and_stitch::<SLAB, MAX_SEGS, true>(
            arena,
            out,
            n,
            &cycle_segs,
            num_cycle,
            &in_cycle,
            &tail_span,
        )
    {
        if let Some(st) = stats.as_deref_mut() {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }

    if RECORD {
        if let Some(st) = stats {
            st.blocks += 1;
            st.total_m += m as u64;
            for (dst, &src) in st.steps_k.iter_mut().zip(steps_k.iter()).skip(1) {
                *dst += src;
            }
            st.segs_emitted += num_segs as u64;
            st.anchors_absorbed += absorbed_count;
            st.chunks_flushed += arena.chunk_seg.len() as u64;
            let tb = arena.tails.len() as u64;
            st.tails_bytes += tb;
            st.max_block_tails = st.max_block_tails.max(tb);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn walk(
    mode: WalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    walk_impl::<false>(mode, edges, spelling, inline, lens, n, mark, bits, arena, out, None);
}

#[allow(clippy::too_many_arguments)]
pub fn walk_with_stats(
    mode: WalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
    stats: &mut WalkStats,
) {
    walk_impl::<true>(
        mode,
        edges,
        spelling,
        inline,
        lens,
        n,
        mark,
        bits,
        arena,
        out,
        Some(stats),
    );
}

// ============================================================================
// Stage 2 Rescue R4: Overrun-Padded Slab Walk (`SLAB + INLINE` eliminates
// `o <= SLAB - INLINE` check and `spill_word` calls on all short words!)
// ============================================================================

struct PadLane {
    slab: Box<[u8; 2048 + INLINE]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct PadWalk<'a, const ANCHORS: usize> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    max_tails: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
    steps_k: [u64; 5],
}

impl<const ANCHORS: usize> PadWalk<'_, ANCHORS> {
    #[cold]
    #[inline(never)]
    fn flush_overrun(&mut self, lane: &mut PadLane, over_off: usize) -> bool {
        if self.out.len() + 2048 > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&lane.slab[..2048]);
        self.arena.chunk_seg.push(lane.seg);
        let rem = over_off - 2048;
        if rem > 0 {
            lane.slab.copy_within(2048..2048 + rem, 0);
        }
        lane.off = rem as u16;
        true
    }

    #[cold]
    #[inline(never)]
    fn spill_long(&mut self, lane: &mut PadLane, code: usize) {
        let mut word = long_word(&self.inline[code], self.spelling);
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(2048usize.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == 2048 && !self.flush_overrun(lane, 2048) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }

    #[inline(always)]
    fn word(&mut self, lane: &mut PadLane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        if len != LONG {
            let o = usize::from(lane.off);
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            let next_o = o + usize::from(len);
            if next_o < 2048 {
                lane.off = next_o as u16;
            } else {
                self.flush_overrun(lane, next_o);
            }
        } else {
            self.spill_long(lane, code);
        }
    }

    fn start(&mut self, lane: &mut PadLane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    #[inline(always)]
    fn hit(&mut self, lane: &mut PadLane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off > 0 {
            match self.arena.push_tail(&lane.slab[..off], self.max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    #[inline(never)]
    fn run<const K: usize, const RECORD: bool>(&mut self, lanes: &mut [PadLane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    let next_o = o + usize::from(len);
                    if next_o < 2048 {
                        off[i] = next_o;
                    } else {
                        lanes[i].j = j[i];
                        if !self.flush_overrun(&mut lanes[i], next_o) {
                            break 'walk;
                        }
                        off[i] = usize::from(lanes[i].off);
                    }
                } else {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen < 2048 - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_long(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                }
            }
        }
        self.steps += K * done;
        if RECORD {
            self.steps_k[K] += (K * done) as u64;
        }
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_padded_2k<const ANCHORS: usize, const RECORD: bool>(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
    stats: Option<&mut WalkStats>,
) {
    let m = edges.len();
    debug_assert!(m >= ANCHORS && m >= MIN_ROWS as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n);
    }
    let max_tails = ANCHORS * 2048;
    let mut w = PadWalk::<ANCHORS> {
        edges,
        spelling,
        inline,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        max_tails,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
        steps_k: [0; 5],
    };
    let mut lanes: Vec<PadLane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w
            .arena
            .slabs_2k_pad
            .pop()
            .unwrap_or_else(|| vec![0u8; 2048 + INLINE].into_boxed_slice().try_into().unwrap());
        let mut lane = PadLane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.slabs_2k_pad.push(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match lanes.len() {
            4 => w.run::<4, RECORD>(&mut lanes),
            3 => w.run::<3, RECORD>(&mut lanes),
            2 => w.run::<2, RECORD>(&mut lanes),
            _ => w.run::<1, RECORD>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.slabs_2k_pad.push(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.slabs_2k_pad.push(lane.slab);
    }
    let (bad, ends, tail_span, steps_k) = (w.bad, w.ends, w.tail_span, w.steps_k);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if bad {
        if let Some(st) = stats {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match find_anchor_o1(ends[seg], mark, m as u32, &anchors) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let ok = closed
        && permute_and_stitch::<2048, ANCHORS, true>(
            arena,
            out,
            n,
            &cycle_segs,
            num_cycle,
            &in_cycle,
            &tail_span,
        );
    if !ok {
        if let Some(st) = stats {
            st.blocks += 1;
            st.total_m += m as u64;
            st.fallbacks += 1;
        }
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }
    if RECORD {
        if let Some(st) = stats {
            st.blocks += 1;
            st.total_m += m as u64;
            for (dst, &src) in st.steps_k.iter_mut().zip(steps_k.iter()).skip(1) {
                *dst += src;
            }
            st.segs_emitted += ANCHORS as u64;
            st.chunks_flushed += arena.chunk_seg.len() as u64;
            let tb = arena.tails.len() as u64;
            st.tails_bytes += tb;
            st.max_block_tails = st.max_block_tails.max(tb);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_impl<const RECORD: bool>(
    mode: WalkMode,
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
    stats: Option<&mut WalkStats>,
) {
    match mode {
        WalkMode::ShipS4KA16 => {
            walk_static::<4096, 16, false, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::BktS4KA16 => {
            walk_static::<4096, 16, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::S2KA32 => {
            walk_static::<2048, 32, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::S1KA64 => {
            walk_static::<1024, 64, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::S512A128 => {
            walk_static::<512, 128, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::S1KA32 => {
            walk_static::<1024, 32, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::S2KA64Diag => {
            walk_static::<2048, 64, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::AbsS4KA128M16 => {
            walk_absorbing::<4096, 128, 16, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::AbsS2KA128M32 => {
            walk_absorbing::<2048, 128, 32, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::AbsS1KA256M64 => {
            walk_absorbing::<1024, 256, 64, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::R1S4KA32 => {
            walk_static::<4096, 32, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::R2S4KA64 => {
            walk_static::<4096, 64, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
        WalkMode::R3S4KAdapt => {
            if edges.len() >= 80_000 {
                walk_static::<4096, 32, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
            } else {
                walk_static::<4096, 16, true, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
            }
        }
        WalkMode::R4S2KA32Inl => {
            walk_padded_2k::<32, RECORD>(edges, spelling, inline, lens, n, mark, bits, arena, out, stats)
        }
    }
}
