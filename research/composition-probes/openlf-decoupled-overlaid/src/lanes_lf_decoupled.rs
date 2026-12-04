#![forbid(unsafe_code)]

//! Decoupled `K`-lane chase-and-spell backward-LF emission walk (`#![forbid(unsafe_code)]`)
//! plus coupled 4-lane backward baseline and single-lane fallback.
//!
//! Two distinct decoupled Phase-B spelling architectures share the same pure `K`-lane
//! LFB-saturating Phase-A chase (`codes[k][0..cnt]`):
//! - **`BackRa` (`REV_FWD = false`):** single-lane direct right-aligned backward spelling into
//!   `lane.slab` (`o -= len`, zero extra copy, zero cross-lane GPR pressure, `<= 80 KiB` arena).
//! - **`RevFwd` (`REV_FWD = true`):** iterates `codes[k][..cnt]` in reverse and spells words
//!   **forward** using standard left-aligned `inline[code]` into an L1d stack buffer `[u8; 4096]`,
//!   then copies the contiguous forward chunk backward into `lane.slab` (eliminates `inline_ra`
//!   while keeping the exact `<= 80 KiB` in-place assembly).

use crate::endpoint_overlay::{long_word, INLINE, LONG};

const TAG: u32 = 1 << 31;
const MIN_ROWS: u32 = 256;

#[derive(Clone, Copy, Debug, Default)]
pub struct WalkTelemetry {
    pub steps: u64,
    pub chase_iters: u64,
    pub blocks_decoupled: u64,
    pub blocks_fallback: u64,
}

impl WalkTelemetry {
    pub fn eff_k(&self) -> f64 {
        if self.chase_iters == 0 {
            0.0
        } else {
            self.steps as f64 / self.chase_iters as f64
        }
    }
}

#[inline(always)]
pub fn fits(wide: bool, words: usize, m: u32, bits: u32, anchors: usize) -> bool {
    !wide
        && anchors > 0
        && bits < 31
        && words > 0
        && words <= (u16::MAX as usize) + 1
        && m >= MIN_ROWS.max(anchors as u32)
        && words - 1 <= ((u32::MAX >> 1) >> bits) as usize
}

pub fn repeat(n: usize, out: &mut Vec<u8>) {
    let cycle = out.len();
    if cycle == n || cycle == 0 {
        return;
    }
    out.resize(n, 0);
    let mut filled = cycle;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

/// Reusable bounded arena: `K * SLAB + ANCHORS * SLAB <= 80 KiB` for primary configs
/// (e.g. `K=4, S=16, SLAB=4096` = 80 KiB; `K=8, S=32, SLAB=2048` = 80 KiB).
pub struct ArenaLf<const SLAB: usize> {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
    codes: Vec<u16>,
    rev_buf: Vec<u8>,
}

impl<const SLAB: usize> Default for ArenaLf<SLAB> {
    fn default() -> Self {
        Self {
            slabs: Vec::new(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
            codes: Vec::new(),
            rev_buf: Vec::new(),
        }
    }
}

impl<const SLAB: usize> ArenaLf<SLAB> {
    pub fn scratch_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.slabs.capacity() * std::mem::size_of::<Box<[u8; SLAB]>>()
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
            + self.codes.capacity() * 2
            + self.rev_buf.capacity()
    }

    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        self.slabs.push(slab);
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

/// Single-lane backward fallback for small (`m < MIN_ROWS`), wide, or corrupt blocks.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_lf<const RIGHT_ALIGN: bool>(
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
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    out.resize(n, 0);
    let mut pos = n;
    let mut j = mark;
    for _ in 0..m {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let len = lens[code];
        let word: &[u8] = if len == LONG {
            long_word(&inline16[code], spelling)
        } else if RIGHT_ALIGN {
            &inline16[code][INLINE - usize::from(len)..INLINE]
        } else {
            &inline16[code][..usize::from(len)]
        };
        let wlen = word.len();
        if wlen <= pos {
            pos -= wlen;
            out[pos..pos + wlen].copy_from_slice(word);
        } else {
            if pos > 0 {
                out[0..pos].copy_from_slice(&word[wlen - pos..wlen]);
                pos = 0;
            }
            break;
        }
        if j == mark || pos == 0 {
            break;
        }
    }
    if pos > 0 {
        let cycle = n - pos;
        out.copy_within(pos..n, 0);
        out.truncate(cycle);
        repeat(n, out);
    }
}

struct Lane<const SLAB: usize> {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16, // bytes live in slab[off..SLAB]; starts at SLAB, decrements toward 0
    seg: u8,
}

struct WalkLf<'a, const ANCHORS: usize, const SLAB: usize, const RIGHT_ALIGN: bool> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline16: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    arena: &'a mut ArenaLf<SLAB>,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
    chase_iters: u64,
}

impl<const ANCHORS: usize, const SLAB: usize, const RIGHT_ALIGN: bool>
    WalkLf<'_, ANCHORS, SLAB, RIGHT_ALIGN>
{
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = SLAB as u16;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = SLAB as u16;
        true
    }

    #[inline(always)]
    fn append_bytes_back(&mut self, lane: &mut Lane<SLAB>, mut bytes: &[u8]) {
        let mut o = usize::from(lane.off);
        if bytes.len() <= o {
            o -= bytes.len();
            lane.slab[o..o + bytes.len()].copy_from_slice(bytes);
            lane.off = o as u16;
            if o == 0 {
                self.flush_full_chunk(lane);
            }
            return;
        }
        while !bytes.is_empty() {
            let take = bytes.len().min(o);
            let split = bytes.len() - take;
            o -= take;
            lane.slab[o..o + take].copy_from_slice(&bytes[split..]);
            lane.off = o as u16;
            bytes = &bytes[..split];
            if o == 0 {
                if !self.flush_full_chunk(lane) {
                    return;
                }
                o = SLAB;
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_word_back(&mut self, lane: &mut Lane<SLAB>, code: usize, len: u8) {
        let word: &[u8] = if len == LONG {
            long_word(&self.inline16[code], self.spelling)
        } else if RIGHT_ALIGN {
            &self.inline16[code][INLINE - usize::from(len)..INLINE]
        } else {
            &self.inline16[code][..usize::from(len)]
        };
        self.append_bytes_back(lane, word);
    }

    #[inline(always)]
    fn word_back(&mut self, lane: &mut Lane<SLAB>, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = self.lens[code];
        let o = usize::from(lane.off);
        if RIGHT_ALIGN && len != LONG && o >= INLINE {
            lane.slab[o - INLINE..o].copy_from_slice(&self.inline16[code]);
            lane.off = (o - usize::from(len)) as u16;
        } else {
            self.spill_word_back(lane, code, len);
        }
    }

    fn start(&mut self, lane: &mut Lane<SLAB>) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = SLAB as u16;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word_back(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }

    fn hit(&mut self, lane: &mut Lane<SLAB>) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == 0 {
            self.flush_full_chunk(lane);
        } else if off < SLAB {
            let max_tails = ANCHORS * SLAB;
            match self.arena.push_tail(&lane.slab[off..SLAB], max_tails) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = SLAB as u16;
        }
        true
    }

    /// Phase B (`BackRa`): direct single-lane right-aligned backward spelling into `lane.slab`.
    /// Uses `o_lo = o.wrapping_sub(INLINE)` with single unsigned check `o_lo <= SLAB - INLINE`
    /// so LLVM eliminates all slice bounds checks in the hot loop.
    #[inline(never)]
    fn spell_batch_back_ra<const LIT_FAST: bool>(&mut self, lane: &mut Lane<SLAB>, codes: &[u16]) {
        debug_assert!(RIGHT_ALIGN);
        let nw = self.lens.len().min(self.inline16.len());
        let lens = &self.lens[..nw];
        let inline_ra = &self.inline16[..nw];
        let spelling = self.spelling;
        let mut o = usize::from(lane.off).min(SLAB);
        for &c16 in codes {
            let code = usize::from(c16);
            if LIT_FAST && code < 256 {
                let prev = o.wrapping_sub(1);
                if prev < SLAB {
                    lane.slab[prev] = code as u8;
                    o = prev;
                    continue;
                }
            }
            let len = lens[code];
            let o_lo = o.wrapping_sub(INLINE);
            if len != LONG && o_lo <= SLAB - INLINE {
                lane.slab[o_lo..o_lo + INLINE].copy_from_slice(&inline_ra[code]);
                o -= usize::from(len);
            } else if len == LONG {
                let word = long_word(&inline_ra[code], spelling);
                let wlen = word.len();
                if wlen <= o && o <= SLAB {
                    o -= wlen;
                    lane.slab[o..o + wlen].copy_from_slice(word);
                } else {
                    lane.off = o as u16;
                    self.append_bytes_back(lane, word);
                    o = usize::from(lane.off).min(SLAB);
                    if self.bad {
                        return;
                    }
                }
            } else {
                lane.off = o as u16;
                self.spill_word_back(lane, code, len);
                o = usize::from(lane.off).min(SLAB);
                if self.bad {
                    return;
                }
            }
        }
        lane.off = o as u16;
        if o == 0 {
            self.flush_full_chunk(lane);
        }
    }

    /// Phase B (`RevFwd_ArenaBuf`): iterate `codes` in reverse and spell words FORWARD using
    /// standard left-aligned `inline[code]` into reusable `rev_buf` (zero per-batch `memset`),
    /// then copy contiguous chunks backward into `lane.slab`.
    #[inline(never)]
    fn spell_batch_rev_fwd<const LIT_FAST: bool>(
        &mut self,
        lane: &mut Lane<SLAB>,
        codes: &[u16],
        buf: &mut [u8],
    ) {
        debug_assert!(!RIGHT_ALIGN);
        let cap = buf.len();
        let nw = self.lens.len().min(self.inline16.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline16[..nw];
        let spelling = self.spelling;
        let mut idx = 0usize;
        while idx < codes.len() {
            let mut end = idx;
            let mut est = 0usize;
            while end < codes.len() {
                let code = usize::from(codes[end]);
                let len = lens[code];
                if len == LONG || est + INLINE > cap {
                    break;
                }
                est += usize::from(len);
                end += 1;
            }
            if end > idx {
                let mut bo = 0usize;
                for &c16 in codes[idx..end].iter().rev() {
                    let code = usize::from(c16);
                    if LIT_FAST && code < 256 {
                        buf[bo] = code as u8;
                        bo += 1;
                    } else {
                        let len = lens[code];
                        buf[bo..bo + INLINE].copy_from_slice(&inline[code]);
                        bo += usize::from(len);
                    }
                }
                self.append_bytes_back(lane, &buf[..bo]);
                if self.bad {
                    return;
                }
                idx = end;
            } else {
                let code = usize::from(codes[idx]);
                let word = long_word(&inline[code], spelling);
                self.append_bytes_back(lane, word);
                if self.bad {
                    return;
                }
                idx += 1;
            }
        }
    }

    /// Decoupled `K`-lane chase (`B` steps/batch, `SPEC_BREAK`) + single-lane Phase-B spelling.
    #[inline(never)]
    fn run_decoupled<const K: usize, const B: usize, const LIT_FAST: bool, const REV_FWD: bool>(
        &mut self,
        lanes: &mut [Lane<SLAB>],
        codes_buf: &mut [u16],
        rev_buf: &mut [u8],
    ) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
        let mut extra_steps = 0usize;
        let mut hit = false;
        let codes = &mut codes_buf[..K * B];

        while done < iters {
            let lim = B.min(iters - done);
            let mut t = 0usize;
            let mut hit_lane = K;
            'chase: while t < lim {
                for i in 0..K {
                    let e = edges[j[i] as usize];
                    if (e as i32) < 0 {
                        hit = true;
                        hit_lane = i;
                        break 'chase;
                    }
                    j[i] = e & mask;
                    codes[i * B + t] = (e >> bits) as u16;
                }
                t += 1;
            }
            if t > 0 || hit_lane < K {
                done += t;
                self.chase_iters += t as u64 + u64::from(hit_lane < K);
                if hit_lane < K {
                    extra_steps += hit_lane;
                }
                for i in 0..K {
                    let cnt = if i < hit_lane && hit_lane < K {
                        t + 1
                    } else {
                        t
                    };
                    if cnt > 0 {
                        if REV_FWD {
                            self.spell_batch_rev_fwd::<LIT_FAST>(
                                &mut lanes[i],
                                &codes[i * B..i * B + cnt],
                                rev_buf,
                            );
                        } else {
                            self.spell_batch_back_ra::<LIT_FAST>(
                                &mut lanes[i],
                                &codes[i * B..i * B + cnt],
                            );
                        }
                        if self.bad {
                            break;
                        }
                    }
                }
                if self.bad {
                    break;
                }
            }
            if hit {
                break;
            }
        }

        self.steps += K * done + extra_steps;
        for i in 0..K {
            lanes[i].j = j[i];
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    /// Coupled 4-lane backward baseline (`#2360` `WalkLf::run_4`) for exact ablation.
    #[inline(never)]
    fn run_coupled_4(&mut self, lanes: &mut [Lane<SLAB>]) -> bool {
        debug_assert!(RIGHT_ALIGN);
        let lanes = &mut lanes[..4];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline16.len());
        let lens = &self.lens[..nw];
        let inline_ra = &self.inline16[..nw];
        let (bits, mask) = (self.bits, self.mask);
        let mut j = [lanes[0].j, lanes[1].j, lanes[2].j, lanes[3].j];
        let mut lo = [
            usize::from(lanes[0].off).wrapping_sub(INLINE),
            usize::from(lanes[1].off).wrapping_sub(INLINE),
            usize::from(lanes[2].off).wrapping_sub(INLINE),
            usize::from(lanes[3].off).wrapping_sub(INLINE),
        ];
        let iters = (self.m - self.steps) / 4;
        let mut done = 0usize;
        let mut hit = false;
        'walk: while done < iters {
            let e = [
                edges[j[0] as usize],
                edges[j[1] as usize],
                edges[j[2] as usize],
                edges[j[3] as usize],
            ];
            if ((e[0] | e[1] | e[2] | e[3]) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            self.chase_iters += 1;
            for i in 0..4 {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o_lo = lo[i];
                if len != LONG && o_lo <= SLAB - INLINE {
                    lanes[i].slab[o_lo..o_lo + INLINE].copy_from_slice(&inline_ra[code]);
                    lo[i] = o_lo.wrapping_sub(usize::from(len));
                } else if len == LONG {
                    let word = long_word(&inline_ra[code], self.spelling);
                    let wlen = word.len();
                    let o = o_lo.wrapping_add(INLINE);
                    if wlen <= o {
                        let start = o - wlen;
                        lanes[i].slab[start..o].copy_from_slice(word);
                        lo[i] = start.wrapping_sub(INLINE);
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.append_bytes_back(&mut lanes[i], word);
                        lo[i] = usize::from(lanes[i].off).wrapping_sub(INLINE);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o_lo.wrapping_add(INLINE) as u16;
                    self.spill_word_back(&mut lanes[i], code, len);
                    lo[i] = usize::from(lanes[i].off).wrapping_sub(INLINE);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += 4 * done;
        for i in 0..4 {
            lanes[i].j = j[i];
            lanes[i].off = lo[i].wrapping_add(INLINE) as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..4).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    #[inline(never)]
    fn run_coupled_k<const K: usize>(&mut self, lanes: &mut [Lane<SLAB>]) -> bool {
        debug_assert!(RIGHT_ALIGN);
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline16.len());
        let lens = &self.lens[..nw];
        let inline_ra = &self.inline16[..nw];
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0usize;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0u32, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            self.chase_iters += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o >= INLINE {
                    lanes[i].slab[o - INLINE..o].copy_from_slice(&inline_ra[code]);
                    off[i] = o - usize::from(len);
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word_back(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    #[inline(never)]
    fn run_one(&mut self, lane: &mut Lane<SLAB>) -> bool {
        while self.steps < self.m {
            let edge = self.edges[lane.j as usize];
            if (edge as i32) < 0 {
                return true;
            }
            self.word_back(lane, edge);
            self.steps += 1;
            self.chase_iters += 1;
            if self.bad {
                return false;
            }
        }
        (self.edges[lane.j as usize] & TAG) != 0
    }
}

/// Linear `O(f + ANCHORS)` in-place chunk permutation + backward head insertion.
#[allow(clippy::too_many_arguments)]
fn assemble_back<const ANCHORS: usize, const SLAB: usize, const RIGHT_ALIGN: bool>(
    edges: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    anchors: &[u32; ANCHORS],
    ends: &[u32; ANCHORS],
    tail_span: &[(u32, u16); ANCHORS],
    arena: &mut ArenaLf<SLAB>,
    out: &mut Vec<u8>,
) -> bool {
    let mut back_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    let mut closed = false;
    for _ in 0..ANCHORS {
        if in_cycle[seg] {
            break;
        }
        in_cycle[seg] = true;
        back_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == mark {
            closed = true;
            break;
        }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    if !closed {
        emit_lf::<RIGHT_ALIGN>(edges, &[], spelling, inline16, lens, n, mark, bits, out);
        return false;
    }

    let mut fwd_segs = [0u8; ANCHORS];
    for idx in 0..num_cycle {
        fwd_segs[idx] = back_segs[num_cycle - 1 - idx];
    }

    // O(f + ANCHORS) chunk ordering: count per segment, assign slots, fill in reverse flush order!
    let f = arena.chunk_seg.len();
    debug_assert_eq!(out.len(), f * SLAB);
    let mut seg_chunks = [0usize; ANCHORS];
    for &owner in &arena.chunk_seg {
        seg_chunks[usize::from(owner)] += 1;
    }
    let mut seg_write = [0usize; ANCHORS];
    let mut on_cycle_chunks = 0usize;
    for &s in &fwd_segs[..num_cycle] {
        let su = usize::from(s);
        seg_write[su] = on_cycle_chunks;
        on_cycle_chunks += seg_chunks[su];
    }
    let mut off_write = on_cycle_chunks;
    arena.order.clear();
    arena.order.resize(f, 0);
    // Reverse flush order for on-cycle segments (last flushed = leftmost chunk in segment)
    for chunk_id in (0..f).rev() {
        let owner = usize::from(arena.chunk_seg[chunk_id]);
        if in_cycle[owner] {
            let pos = seg_write[owner];
            arena.order[pos] = chunk_id as u16;
            seg_write[owner] = pos + 1;
        } else {
            arena.order[off_write] = chunk_id as u16;
            off_write += 1;
        }
    }
    debug_assert_eq!(off_write, f);

    // Permute full SLAB-byte chunks in place inside out[0..f * SLAB]
    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = arena.slabs[0].as_mut_slice();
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
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }

    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &fwd_segs[..num_cycle] {
        cycle_bytes = cycle_bytes.saturating_add(usize::from(tail_span[usize::from(s)].1));
    }
    if cycle_bytes == 0 || cycle_bytes > n {
        emit_lf::<RIGHT_ALIGN>(edges, &[], spelling, inline16, lens, n, mark, bits, out);
        return false;
    }

    // Single backward pass (`dst >= src` invariant)
    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in fwd_segs[..num_cycle].iter().rev() {
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
    }
    debug_assert_eq!(src, 0);
    debug_assert_eq!(dst, 0);
    repeat(n, out);
    true
}

/// Decoupled `K`-lane backward-LF walk (`BackRa` when `REV_FWD = false, RIGHT_ALIGN = true`;
/// `RevFwd_L1Buf` when `REV_FWD = true, RIGHT_ALIGN = false`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_decoupled<
    const K: usize,
    const ANCHORS: usize,
    const SLAB: usize,
    const B: usize,
    const LIT_FAST: bool,
    const REV_FWD: bool,
    const RIGHT_ALIGN: bool,
>(
    edges: &mut [u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaLf<SLAB>,
    out: &mut Vec<u8>,
    tel: Option<&mut WalkTelemetry>,
) {
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS.max(ANCHORS as u32) as usize && (mark as usize) < m);
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    arena.reset();
    let need_codes = K * B;
    if arena.codes.len() < need_codes {
        arena.codes.resize(need_codes, 0);
    }
    let mut codes_buf = std::mem::take(&mut arena.codes);
    if REV_FWD && arena.rev_buf.len() < 4096 {
        arena.rev_buf.resize(4096, 0);
    }
    let mut rev_buf = std::mem::take(&mut arena.rev_buf);

    out.clear();
    if out.capacity() < n {
        out.reserve_exact(n - out.capacity());
    }
    let mut w = WalkLf::<ANCHORS, SLAB, RIGHT_ALIGN> {
        edges,
        spelling,
        inline16,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
        chase_iters: 0,
    };

    let mut lanes: Vec<Lane<SLAB>> = Vec::with_capacity(K);
    for _ in 0..K {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: SLAB as u16,
            seg: 0,
        };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }

    while !lanes.is_empty() && !w.bad {
        let active = lanes.len();
        let ok = if w.m - w.steps < active {
            w.run_one(&mut lanes[0])
        } else {
            match active {
                12 => w.run_decoupled::<12, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                11 => w.run_decoupled::<11, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                10 => w.run_decoupled::<10, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                9 => w.run_decoupled::<9, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                8 => w.run_decoupled::<8, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                7 => w.run_decoupled::<7, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                6 => w.run_decoupled::<6, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                5 => w.run_decoupled::<5, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                4 => w.run_decoupled::<4, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                3 => w.run_decoupled::<3, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                2 => w.run_decoupled::<2, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
                _ => w.run_decoupled::<1, B, LIT_FAST, REV_FWD>(
                    &mut lanes,
                    &mut codes_buf,
                    &mut rev_buf,
                ),
            }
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
    let (bad, ends, tail_span, steps, chase_iters) =
        (w.bad, w.ends, w.tail_span, w.steps, w.chase_iters);
    arena.codes = codes_buf;
    arena.rev_buf = rev_buf;
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if let Some(t) = tel {
        t.steps += steps as u64;
        t.chase_iters += chase_iters;
        if bad {
            t.blocks_fallback += 1;
        } else {
            t.blocks_decoupled += 1;
        }
    }
    if bad {
        emit_lf::<RIGHT_ALIGN>(edges, &[], spelling, inline16, lens, n, mark, bits, out);
        return;
    }
    assemble_back::<ANCHORS, SLAB, RIGHT_ALIGN>(
        edges, spelling, inline16, lens, n, mark, bits, &anchors, &ends, &tail_span, arena, out,
    );
}

/// Coupled 4-lane backward baseline (`K=4, S=16, SLAB=4096`) matching `#2360` `lanes_lf::walk`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn walk_coupled4(
    edges: &mut [u32],
    spelling: &[u8],
    inline_ra: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut ArenaLf<4096>,
    out: &mut Vec<u8>,
    tel: Option<&mut WalkTelemetry>,
) {
    const ANCHORS: usize = 16;
    const SLAB: usize = 4096;
    let m = edges.len();
    debug_assert!(m >= MIN_ROWS as usize && (mark as usize) < m);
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
        out.reserve_exact(n - out.capacity());
    }
    let mut w = WalkLf::<ANCHORS, SLAB, true> {
        edges,
        spelling,
        inline16: inline_ra,
        lens,
        bits,
        mask: (1 << bits) - 1,
        arena,
        out,
        n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
        chase_iters: 0,
    };
    let mut lanes: Vec<Lane<SLAB>> = Vec::with_capacity(4);
    for _ in 0..4 {
        let slab = w.arena.take_slab();
        let mut lane = Lane {
            slab,
            j: 0,
            off: SLAB as u16,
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
            4 => w.run_coupled_4(&mut lanes),
            3 => w.run_coupled_k::<3>(&mut lanes),
            2 => w.run_coupled_k::<2>(&mut lanes),
            _ => w.run_coupled_k::<1>(&mut lanes),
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
    let (bad, ends, tail_span, steps, chase_iters) =
        (w.bad, w.ends, w.tail_span, w.steps, w.chase_iters);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    if let Some(t) = tel {
        t.steps += steps as u64;
        t.chase_iters += chase_iters;
        if bad {
            t.blocks_fallback += 1;
        } else {
            t.blocks_decoupled += 1;
        }
    }
    if bad {
        emit_lf::<true>(edges, &[], spelling, inline_ra, lens, n, mark, bits, out);
        return;
    }
    assemble_back::<ANCHORS, SLAB, true>(
        edges, spelling, inline_ra, lens, n, mark, bits, &anchors, &ends, &tail_span, arena, out,
    );
}
