//! Native `&mut [u16]` `OutQ16` for lifetime-overlaid worker scratch (`M2`).
//!
//! Shares ONE persistent zero-memset `shared_u16: Vec<u16>` across:
//! - Phase 1–2: `OutQ16` thin-rank queues (`&mut [u16]`, zero byte-repacking, direct `u16` Slot4
//!   offsets, supporting `512`-rank [`1 KiB`] and `1024`-rank [`2 KiB`] power-of-2 chunks);
//! - Phase 3–4: `chase_batch` -> `spell_cycle` `u16` code tape (zero separate `arena.tape` heap).
//!
//! 100% `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub(super) const NONE: u32 = u32::MAX;
pub(super) const EPOCH: u32 = 1 << 16;
const OVF_BIT: u32 = 1 << 31;

/// Right-sized 1 KiB chunks (`512` `u16`s) for `LIMIT <= 8` (`8`-rank guard zone).
pub(super) const C512_L8: usize = 504;
/// Right-sized 1 KiB chunks (`512` `u16`s) for `LIMIT <= 16` (`16`-rank guard zone).
pub(super) const C512_L16: usize = 496;
/// Right-sized 1 KiB chunks (`512` `u16`s) for `LIMIT <= 32` (`32`-rank guard zone).
pub(super) const C512_L32: usize = 480;
pub(super) const S512: usize = 512;

/// 2 KiB chunks (`1024` `u16`s) for `LIMIT <= 16` (`16`-rank guard zone).
pub(super) const C1024_L16: usize = 1008;
/// 2 KiB chunks (`1024` `u16`s) for `LIMIT <= 32` (`32`-rank guard zone).
pub(super) const C1024_L32: usize = 992;
pub(super) const S1024: usize = 1024;

/// Overflow & epoch metadata kept across blocks (a few KiB in all).
#[derive(Default)]
pub(super) struct SpillU16 {
    next: Vec<u32>,
    ovf: Vec<u16>,
    cuts: Vec<[u32; 256]>,
    ovf_chunks_last: usize,
}

impl SpillU16 {
    pub(super) fn scratch_bytes(&self) -> usize {
        4 * self.next.capacity() + 2 * self.ovf.capacity() + 1024 * self.cuts.capacity()
    }

    pub(super) fn ovf_chunks_last(&self) -> usize {
        self.ovf_chunks_last
    }
}

pub(super) struct HeadsU16 {
    heads: [u32; 256],
    in_buf: u32,
}

/// Native `&mut [u16]` thin-rank queues with direct `u16` slot offsets (`[u32; 256]`, 1 KiB).
pub(super) struct QueuesU16<'a, const C: usize, const STRIDE: usize> {
    buf: &'a mut [u16],
    spill: &'a mut SpillU16,
    in_buf: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    fill: [u32; 256],
    slots: [u32; 256],
    full_chunks: [u32; 256],
    limit: u32,
    over: bool,
}

impl<'a, const C: usize, const STRIDE: usize> QueuesU16<'a, C, STRIDE> {
    const OFFSET_MASK: u32 = (STRIDE as u32) - 1;
    const HAS_GUARD8: bool = C + 8 <= STRIDE;
    const HAS_GUARD16: bool = C + 16 <= STRIDE;
    const HAS_GUARD32: bool = C + 32 <= STRIDE;

    pub(super) fn new(buf: &'a mut [u16], spill: &'a mut SpillU16, limit: u32) -> Self {
        debug_assert!(STRIDE.is_power_of_two() && C < STRIDE);
        spill.ovf.clear();
        spill.cuts.clear();
        spill.ovf_chunks_last = 0;
        let init_slot = OVF_BIT | (C as u32);
        Self {
            in_buf: (buf.len() / STRIDE) as u32,
            buf,
            spill,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            fill: [init_slot; 256],
            slots: [init_slot; 256],
            full_chunks: [0; 256],
            limit,
            over: false,
        }
    }

    #[inline(always)]
    pub(super) fn over(&self) -> bool {
        self.over
    }

    #[inline(always)]
    pub(super) fn heads(&self) -> HeadsU16 {
        HeadsU16 {
            heads: self.heads,
            in_buf: self.in_buf,
        }
    }

    #[inline(always)]
    pub(super) fn exact_thin_a(&self, a: usize) -> u32 {
        if self.heads[a] == NONE {
            0
        } else {
            self.full_chunks[a] * (C as u32) + (self.slots[a] & Self::OFFSET_MASK)
        }
    }

    pub(super) fn exact_thin_all(&self) -> [u32; 256] {
        std::array::from_fn(|a| self.exact_thin_a(a))
    }

    /// Direct-offset push for `1 <= w <= 8` (`16 B` overwriting store).
    #[inline(always)]
    pub(super) fn push_slot8_w8<const NO_EPOCH: bool>(&mut self, a: usize, m: u32, w: u32) {
        debug_assert!(Self::HAS_GUARD8 && w <= 8);
        let s = self.slots[a];
        let rem = s & (OVF_BIT | Self::OFFSET_MASK);
        let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
        if rem + w <= C as u32 && epoch_ok {
            let at = s as usize;
            let lo = m as u16;
            let iota: [u16; 8] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
            self.buf[at..at + 8].copy_from_slice(&iota);
            self.slots[a] = s + w;
        } else {
            self.push_slow_lazy(a, m, w);
        }
    }

    /// Direct-offset push for `1 <= w <= 16` (`32 B` overwriting store).
    #[inline(always)]
    pub(super) fn push_slot8_w16<const NO_EPOCH: bool>(&mut self, a: usize, m: u32, w: u32) {
        debug_assert!(Self::HAS_GUARD16 && w <= 16);
        let s = self.slots[a];
        let rem = s & (OVF_BIT | Self::OFFSET_MASK);
        let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
        if rem + w <= C as u32 && epoch_ok {
            let at = s as usize;
            let lo = m as u16;
            let iota: [u16; 16] = std::array::from_fn(|i| lo.wrapping_add(i as u16));
            self.buf[at..at + 16].copy_from_slice(&iota);
            self.slots[a] = s + w;
        } else {
            self.push_slow_lazy(a, m, w);
        }
    }

    /// Direct-offset push for `1 <= w <= 32` (`1` or `2` 32 B overwriting stores).
    #[inline(always)]
    pub(super) fn push_slot8_w32<const NO_EPOCH: bool>(&mut self, a: usize, m: u32, w: u32) {
        debug_assert!(Self::HAS_GUARD32 && w <= 32);
        let s = self.slots[a];
        let rem = s & (OVF_BIT | Self::OFFSET_MASK);
        let epoch_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
        if rem + w <= C as u32 && epoch_ok {
            let at = s as usize;
            let lo0 = m as u16;
            let iota0: [u16; 16] = std::array::from_fn(|i| lo0.wrapping_add(i as u16));
            self.buf[at..at + 16].copy_from_slice(&iota0);
            if w > 16 {
                let lo1 = lo0.wrapping_add(16);
                let iota1: [u16; 16] = std::array::from_fn(|i| lo1.wrapping_add(i as u16));
                self.buf[at + 16..at + 32].copy_from_slice(&iota1);
            }
            self.slots[a] = s + w;
        } else {
            self.push_slow_lazy(a, m, w);
        }
    }

    #[inline(always)]
    pub(super) fn push_slot8(&mut self, a: usize, m: u32, w: u32) {
        if Self::HAS_GUARD8 && !Self::HAS_GUARD16 && w <= 8 {
            self.push_slot8_w8::<false>(a, m, w);
        } else if Self::HAS_GUARD16 && w <= 16 {
            self.push_slot8_w16::<false>(a, m, w);
        } else if Self::HAS_GUARD32 && w <= 32 {
            self.push_slot8_w32::<false>(a, m, w);
        } else {
            self.push_slow_lazy(a, m, w);
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow_lazy(&mut self, a: usize, mut m: u32, w: u32) {
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let s0 = self.slots[a];
        self.fill[a] = (s0 & OVF_BIT) | (s0 & Self::OFFSET_MASK);
        let mut left = w;
        while left > 0 {
            let f_cur = (self.fill[a] & !OVF_BIT) as usize;
            if f_cur == C {
                self.take_chunk(a);
            }
            let f = (self.fill[a] & !OVF_BIT) as usize;
            let lo = m & (EPOCH - 1);
            let take = left.min((C - f) as u32).min(EPOCH - lo).min(4);
            let chunk = self.chunk_mut(self.tails[a]);
            let dst = &mut chunk[f..f + take as usize];
            let mut v = lo as u16;
            for slot in dst.iter_mut() {
                *slot = v;
                v = v.wrapping_add(1);
            }
            self.fill[a] += take;
            self.slots[a] += take;
            m += take;
            left -= take;
            if m.is_multiple_of(EPOCH) {
                let cut: [u32; 256] = std::array::from_fn(|i| self.exact_thin_a(i));
                self.spill.cuts.push(cut);
            }
        }
    }

    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_buf {
            let ovf_idx = (id - self.in_buf) as usize + 1;
            let need = ovf_idx * STRIDE;
            if self.spill.ovf.len() < need {
                self.spill.ovf.resize(need, 0);
            }
            self.spill.ovf_chunks_last = self.spill.ovf_chunks_last.max(ovf_idx);
        }
        if self.spill.next.len() <= id as usize {
            self.spill.next.resize(id as usize + 1, NONE);
        }
        self.spill.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.spill.next[self.tails[a] as usize] = id;
            self.full_chunks[a] += 1;
        }
        self.tails[a] = id;
        if id < self.in_buf {
            self.fill[a] = 0;
            self.slots[a] = id * (STRIDE as u32);
        } else {
            self.fill[a] = OVF_BIT;
            self.slots[a] = OVF_BIT;
        }
    }

    #[inline(always)]
    fn chunk_mut(&mut self, id: u32) -> &mut [u16] {
        if id < self.in_buf {
            let at = id as usize * STRIDE;
            &mut self.buf[at..at + STRIDE]
        } else {
            let at = (id - self.in_buf) as usize * STRIDE;
            &mut self.spill.ovf[at..at + STRIDE]
        }
    }
}

#[inline(always)]
fn fill_fwd_u16_8(dst: &mut [u32], src: &[u16], hi: u32) {
    let d: &mut [u32; 8] = dst.try_into().unwrap();
    let s: &[u16; 8] = src.try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(s[i]);
    }
}

#[inline(always)]
fn fill_fwd_u16_4(dst: &mut [u32], src: &[u16], hi: u32) {
    let d: &mut [u32; 4] = dst.try_into().unwrap();
    let s: &[u16; 4] = src.try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(s[i]);
    }
}

#[inline(always)]
fn fill_fwd_u16_overlap(dst: &mut [u32], src: &[u16], hi: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_u16_8(&mut dst[i..i + 8], &src[i..i + 8], hi);
            i += 8;
        }
        fill_fwd_u16_8(&mut dst[limit..n], &src[limit..n], hi);
    } else if n >= 4 {
        fill_fwd_u16_4(&mut dst[0..4], &src[0..4], hi);
        let tail = n - 4;
        fill_fwd_u16_4(&mut dst[tail..n], &src[tail..n], hi);
    } else if n >= 2 {
        dst[0] = hi | u32::from(src[0]);
        dst[1] = hi | u32::from(src[1]);
        if n == 3 {
            dst[2] = hi | u32::from(src[2]);
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(src[0]);
    }
}

/// Forward reader draining `&[u16]` directly into `&mut [u32]` (`edges`) via 8-wide SIMD,
/// holding a pre-capped hot slice `cur` (up to next chunk or epoch boundary) so the hot band
/// loop executes a single `dst.len() <= self.cur.len()` check with zero per-band chunk/epoch math.
pub(super) struct ReaderU16<'a, const C: usize, const STRIDE: usize> {
    buf: &'a [u16],
    spill: &'a SpillU16,
    in_buf: u32,
    byte: usize,
    cur: &'a [u16],
    chunk: u32,
    at: usize,
    seen: u32,
    epoch: usize,
    next_cut: u32,
}

impl<'a, const C: usize, const STRIDE: usize> ReaderU16<'a, C, STRIDE> {
    #[inline(always)]
    pub(super) fn new(buf: &'a [u16], spill: &'a SpillU16, heads: &HeadsU16, byte: usize) -> Self {
        let mut epoch = 0;
        while epoch < spill.cuts.len() && spill.cuts[epoch][byte] == 0 {
            epoch += 1;
        }
        let next_cut = if epoch < spill.cuts.len() {
            spill.cuts[epoch][byte]
        } else {
            u32::MAX
        };
        let chunk = heads.heads[byte];
        let mut r = Self {
            buf,
            spill,
            in_buf: heads.in_buf,
            byte,
            cur: &[],
            chunk,
            at: 0,
            seen: 0,
            epoch,
            next_cut,
        };
        if chunk != NONE {
            r.refill_cur();
        }
        r
    }

    #[inline(always)]
    fn chunk_slice(&self, id: u32) -> &'a [u16] {
        if id < self.in_buf {
            let at = id as usize * STRIDE;
            &self.buf[at..at + STRIDE]
        } else {
            let at = (id - self.in_buf) as usize * STRIDE;
            &self.spill.ovf[at..at + STRIDE]
        }
    }

    #[inline(always)]
    fn refill_cur(&mut self) {
        let in_chunk = C - self.at;
        let in_epoch = (self.next_cut - self.seen) as usize;
        let avail = in_chunk.min(in_epoch);
        self.cur = &self.chunk_slice(self.chunk)[self.at..self.at + avail];
    }

    #[inline(always)]
    pub(super) fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let n = dst.len();
        if n <= self.cur.len() {
            let (src, rest) = self.cur.split_at(n);
            self.cur = rest;
            fill_fwd_u16_overlap(dst, src, pack | ((self.epoch as u32) << 16));
        } else {
            self.wire_slow(dst, pack);
        }
    }

    #[cold]
    #[inline(never)]
    fn wire_slow(&mut self, mut dst: &mut [u32], pack: u32) {
        while !dst.is_empty() {
            if !self.cur.is_empty() {
                let take = dst.len().min(self.cur.len());
                let (src, rest) = self.cur.split_at(take);
                self.cur = rest;
                fill_fwd_u16_overlap(&mut dst[..take], src, pack | ((self.epoch as u32) << 16));
                dst = &mut dst[take..];
                if dst.is_empty() {
                    return;
                }
            }
            // `self.cur` is now exhausted: advance `at` and `seen` by the consumed span.
            let in_chunk = C - self.at;
            let in_epoch = (self.next_cut - self.seen) as usize;
            let span = in_chunk.min(in_epoch);
            self.at += span;
            self.seen += span as u32;
            if self.at == C {
                self.chunk = self.spill.next[self.chunk as usize];
                self.at = 0;
            }
            if self.seen == self.next_cut {
                self.epoch += 1;
                while self.epoch < self.spill.cuts.len()
                    && self.spill.cuts[self.epoch][self.byte] == self.seen
                {
                    self.epoch += 1;
                }
                self.next_cut = if self.epoch < self.spill.cuts.len() {
                    self.spill.cuts[self.epoch][self.byte]
                } else {
                    u32::MAX
                };
            }
            self.refill_cur();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<const C: usize, const S: usize>(m: u32, buf_len: usize) {
        let mut buf = vec![0u16; buf_len];
        let mut spill = SpillU16::default();
        let mut q = QueuesU16::<C, S>::new(&mut buf, &mut spill, m);
        let mut expected: Vec<Vec<u32>> = vec![Vec::new(); 256];
        let mut pos = 0u32;
        let mut state = 0x1234_5678u64;
        while pos < m {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let a = ((state >> 32) & 0xFF) as usize;
            let max_w = if C + 32 <= S {
                32
            } else if C + 16 <= S {
                16
            } else {
                8
            };
            let w = ((((state >> 40) as u32) % max_w) + 1).min(m - pos);
            q.push_slot8(a, pos, w);
            for k in 0..w {
                expected[a].push(pos + k);
            }
            pos += w;
        }
        assert!(!q.over());
        let thin = q.exact_thin_all();
        for a in 0..256 {
            assert_eq!(thin[a] as usize, expected[a].len());
        }
        let heads = q.heads();
        for (a, exp) in expected.iter().enumerate() {
            if exp.is_empty() {
                continue;
            }
            let mut r = ReaderU16::<C, S>::new(&buf, &spill, &heads, a);
            let mut got = vec![0u32; exp.len()];
            let mut off = 0usize;
            while off < exp.len() {
                let step = ((off * 7 + 13) % 29 + 1).min(exp.len() - off);
                let pack = (a as u32) << 20;
                r.wire(&mut got[off..off + step], pack);
                for (i, &v) in exp[off..off + step].iter().enumerate() {
                    assert_eq!(got[off + i], pack | v);
                }
                off += step;
            }
        }
    }

    #[test]
    fn u16_outq_all_layouts_and_epochs() {
        for &m in &[0u32, 1, 17, 513, 2500, 65_535, 65_536, 70_000, 140_000] {
            roundtrip::<C512_L8, S512>(m, 256 * S512);
            roundtrip::<C512_L16, S512>(m, 256 * S512);
            roundtrip::<C512_L32, S512>(m, 256 * S512);
            roundtrip::<C1024_L16, S1024>(m, 300 * S1024);
            roundtrip::<C1024_L32, S1024>(m, 300 * S1024);
        }
        // Heavy overflow test (only 1 chunk in buf).
        roundtrip::<C512_L8, S512>(66_000, S512);
        roundtrip::<C512_L16, S512>(66_000, S512);
        roundtrip::<C1024_L16, S1024>(66_000, S1024);
    }
}
