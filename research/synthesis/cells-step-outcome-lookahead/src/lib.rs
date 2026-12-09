#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone T96 investigation crate: step-outcome lookahead and branchless selection
//! on the unchanged `#2946` W16 Cells in-place phase-chain splice baselines
//! (`induce_cells_splice_geo` and `induce_lazy_splice`).
//!
//! Zero modifications to production `src/`. All candidate arms preserve joins, rule IDs,
//! arena bytes, `lz.peak` (on lazy), and unmodified `write_owned` bit-for-bit.

pub mod census;
pub mod eager;
pub mod lazy;

pub(crate) const SLOT: usize = 20;
pub(crate) const BSLOT: usize = 8;
pub(crate) const FAR: usize = 12;
pub(crate) const NEAR: usize = 6;
pub(crate) const PAD: usize = 4096;
pub(crate) const BPAD: usize = 128;
pub(crate) const MARK: u32 = 1 << 31;
pub(crate) const SHIFT: usize = 1;
pub(crate) const SMALL: u32 = 16;
pub(crate) const BYTES: u32 = 16;
pub(crate) const NIL: u32 = u32::MAX;
pub(crate) const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

pub(crate) const TAG: u32 = 1 << 31;
pub(crate) const ROW: u32 = 1 << 30;
pub(crate) const LEN_BITS: u32 = 22;

/// Unused scratch offset in `base` (`[0..4)` inside `PAD = 4096`; `ahead!` reads down to `3856`).
pub(crate) const SCRATCH_T: usize = 0;
/// Unused scratch offset in `bb` (`[0..4)` inside `BPAD = 128`; `ahead_bottom!` reads down to `32`).
pub(crate) const SCRATCH_B: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Layout {
    pub(crate) tops: usize,
    pub(crate) bots: usize,
    pub(crate) arena: usize,
    pub(crate) rules: usize,
    pub(crate) ends: [usize; 4],
}

#[derive(Clone, Copy)]
pub(crate) struct Lazy {
    pub(crate) tby: usize,
    pub(crate) bend: usize,
    pub(crate) nt: [u32; 256],
    pub(crate) peak: usize,
}

impl Default for Lazy {
    fn default() -> Self {
        Self {
            tby: 0,
            bend: 0,
            nt: [0; 256],
            peak: 0,
        }
    }
}

#[inline(always)]
pub(crate) fn prefetch(p: *const u8) {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    // SAFETY: prefetch is only a non-faulting hint; no pointed-to value is accessed.
    unsafe {
        core::arch::x86_64::_mm_prefetch(p.cast(), core::arch::x86_64::_MM_HINT_T0);
    }
    let _ = p;
}

#[inline(always)]
pub(crate) unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

#[inline(always)]
pub(crate) unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

#[inline(always)]
pub(crate) unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

#[inline(always)]
pub(crate) unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
pub(crate) unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    // SAFETY: caller supplies an initialized in-bounds top slot.
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
pub(crate) unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    // SAFETY: caller supplies an in-bounds top slot.
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
pub(crate) unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    // SAFETY: caller supplies an initialized in-bounds bottom slot.
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
pub(crate) unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: caller provides 16 initialized readable/writable bytes.
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}

#[inline(always)]
pub(crate) unsafe fn rd128(src: *const u8) -> [u8; 16] {
    // SAFETY: caller provides 16 initialized readable bytes.
    unsafe { src.cast::<[u8; 16]>().read_unaligned() }
}

#[inline(always)]
pub(crate) unsafe fn wr128(dst: *mut u8, val: [u8; 16]) {
    // SAFETY: caller provides 16 writable bytes.
    unsafe { dst.cast::<[u8; 16]>().write_unaligned(val) }
}

#[inline(always)]
pub(crate) unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes in distinct allocations.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}

#[inline(always)]
pub(crate) unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes of output on each side.
    unsafe {
        core::ptr::copy(src, dst, len);
    }
}

#[derive(Default)]
pub struct ProbeKernel {
    pub(crate) buf: Vec<u8>,
    pub(crate) lay: Layout,
    pub(crate) rule_end: usize,
    pub(crate) arena_end: usize,
    pub(crate) letters: usize,
    pub(crate) lz: Lazy,
    pub(crate) pos: Vec<u32>,
}

impl ProbeKernel {
    pub fn rule_bytes(&self) -> &[u8] {
        &self.buf[self.lay.rules..self.rule_end]
    }

    pub fn arena_bytes(&self) -> &[u8] {
        let start = self.lay.arena + BYTES as usize + 256 + 16;
        &self.buf[start..self.arena_end]
    }

    pub fn letters(&self) -> usize {
        self.letters
    }

    pub fn lazy_peak(&self) -> usize {
        self.lz.peak
    }

    /// Verbatim `slots` from `src/cells.rs` / `#2946`.
    #[inline(never)]
    pub fn slots(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << 24 || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        let mut empty = false;
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            empty |= len == 0 || len > 127;
            row = row.checked_add(len).ok_or(Refusal::Invalid)?;
        }
        if row as usize != n || empty {
            return Err(Refusal::Invalid);
        }
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();
        let cap = letters * SLOT;
        let bcap = letters * BSLOT;
        let tops = PAD;
        let bots = BPAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        if allocation >= u32::MAX as usize {
            return Err(Refusal::Invalid);
        }
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bots + bcap + GAP {
            out.resize(bots + bcap + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
            cnt[k] = (lay.bots + cnt[k] as usize * BSLOT) as u32;
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let first = lay.arena as u64 + BYTES as u64;
        let mut t = PAD;
        // SAFETY: `letters` fits inside [tops, tops+cap) and [bots, bots+bcap).
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr) => {{
                    let (lam, c): (u64, usize) = ($lam as u64, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = (k + BSLOT) as u32;
                    let lw = 1 | (first + c as u64) << 32;
                    wr64(base, t, t.wrapping_sub(SLOT) as u32 as u64 | lam << 32);
                    wr64(base, t + 8, lw);
                    wr_other(base, t, k);
                    wr64(
                        bb,
                        k,
                        k.wrapping_sub(BSLOT) as u32 as u64 | (t as u64) << 32,
                    );
                    t += SLOT;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz);
                    }
                    let tz = t;
                    letter!(1u32, cz);
                    wr32(base, tz + 8, 1 | MARK);
                    if total - off > 1 {
                        letter!(total - off - 1, cz);
                    }
                    i = ib;
                    continue;
                }
                let rec = *recs.get_unchecked(i);
                let c = (rec >> 8) as usize;
                let mut lam = (rec & 0xFF) as u32;
                i += 1;
                while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                    lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                    i += 1;
                }
                letter!(lam, c);
            }
            wr32(base, PAD, PAD as u32);
            wr32(bb, lay.bots, lay.bots as u32);
        }
        Ok(())
    }

    /// Verbatim `slots_lazy` from `src/cells_lazy.rs` / `#2946`.
    #[inline(never)]
    pub fn slots_lazy(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << LEN_BITS || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        let mut empty = false;
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            empty |= len == 0 || len > 127;
            row = row.checked_add(len).ok_or(Refusal::Invalid)?;
        }
        if row as usize != n || empty {
            return Err(Refusal::Invalid);
        }
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();
        let cap = letters * SLOT;
        let tops = PAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        let tby = BPAD + 4 * letters;
        let streams = tby + letters;
        let bots = streams + GAP;
        let bend = bots + letters * BSLOT;
        if allocation >= 1 << 31 || bend + GAP >= 1 << 31 {
            return Err(Refusal::Invalid);
        }
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, streams, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend + GAP {
            out.resize(bend + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let bb = out.as_mut_ptr();
        let mut t = 0usize;
        // SAFETY: Identical to `src/cells_lazy.rs`.
        unsafe {
            // Keep dummy zero slot `[0..20)` in `base` and `[0..8)` in `bb` strictly zeroed.
            let base = self.buf.as_mut_ptr();
            wr64(base, 0, 0);
            wr64(base, 8, 0);
            wr32(base, 16, 0);
            wr64(bb, 0, 0);
            macro_rules! letter {
                ($lam:expr, $c:expr, $row:expr) => {{
                    let (lam, c): (u32, usize) = ($lam, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = k as u32 + 1;
                    wr32(bb, BPAD + 4 * k, lam | (c as u32) << LEN_BITS | $row);
                    *bb.add(tby + t) = c as u8;
                    t += 1;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz, 0);
                    }
                    letter!(1u32, cz, ROW);
                    if total - off > 1 {
                        letter!(total - off - 1, cz, 0);
                    }
                    i = ib;
                    continue;
                }
                let rec = *recs.get_unchecked(i);
                let c = (rec >> 8) as usize;
                let mut lam = (rec & 0xFF) as u32;
                i += 1;
                while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                    lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                    i += 1;
                }
                letter!(lam, c, 0);
            }
        }
        let mut nt = [0u32; 256];
        for (c, last) in nt.iter_mut().enumerate() {
            *last = cnt[c].wrapping_sub(1);
        }
        self.lz = Lazy {
            tby,
            bend,
            nt,
            peak: 0,
        };
        Ok(())
    }

    /// Verbatim one-scan writer (`src/cells_owned.rs`), with `write_cells` fallback on short cycles.
    #[inline(never)]
    pub fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells(word, len, n, out);
        }
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells_owned.rs`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            *pos.add(nr - 1) = ((p - start) % p) as u32;
            let mut tail = nr;
            let (mut na, mut nb) = (u64::MAX, u64::MAX);
            for idx in (0..nr).rev() {
                let at = ro + 16 * idx;
                let (a, b) = (rd64(base, at), rd64(base, at + 8));
                let q = *pos.add(idx);
                if q < p as u32 {
                    let mut right = q + (a as u32 & !MARK);
                    if right >= p as u32 {
                        right -= p as u32;
                    }
                    for (cw, later, d) in [(a, na, q), (b, nb, right)] {
                        let r = (cw >> 32) as usize;
                        if r < ro {
                            copy_small(
                                dst.add(d as usize),
                                base.add(r),
                                (cw as u32 & !MARK) as usize,
                            );
                        } else if cw == later {
                            if tail > idx {
                                tail -= 1;
                                wr64(base, ro + 16 * tail, cw);
                                wr64(base, ro + 16 * tail + 8, d as u64);
                            }
                        } else {
                            *pos.add((r - ro) / 16) = d;
                        }
                    }
                }
                (na, nb) = (a, b);
            }
            for i in tail..nr {
                let at = ro + 16 * i;
                let (cw, d) = (rd64(base, at), rd64(base, at + 8) as usize);
                let f = *pos.add(((cw >> 32) as usize - ro) / 16) as usize;
                let l = cw as u32 as usize;
                if f <= p && l <= p - f && d <= p && l <= p - d {
                    copy_long(dst.add(d), dst.add(f), l);
                }
            }
        }
        out.truncate(n);
    }

    fn positions_table(&mut self, nr: usize) -> *mut u32 {
        let base = self.buf.as_mut_ptr();
        // SAFETY: Same top-slot reuse as `src/cells_owned.rs`.
        unsafe {
            let skip = base.add(self.lay.tops).align_offset(4);
            let in_tops = skip < 4 && skip + 4 * nr <= self.lay.ends[0] - self.lay.tops;
            if in_tops {
                let pos = base.add(self.lay.tops + skip) as *mut u32;
                core::ptr::write_bytes(pos, 0xFF, nr);
                pos
            } else {
                if self.pos.capacity() < nr {
                    self.pos = Vec::new();
                    self.pos = vec![NIL; nr];
                } else {
                    self.pos.resize(nr, NIL);
                    self.pos.fill(NIL);
                }
                self.pos.as_mut_ptr()
            }
        }
    }

    /// Verbatim fallback writer (`write_cells` from `src/cells.rs`).
    #[inline(never)]
    pub fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(p + 32, 0);
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells.rs::write_cells`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx <= SMALL as usize {
                    copy_small(dst.add(d), base.add((plain >> 32) as usize), lx);
                } else {
                    let slot = pos.add(((plain >> 32) as usize - ro) / 16);
                    if (d as u32) < *slot {
                        *slot = d as u32;
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
            if word as usize >= ro {
                *dst.add((j + p - start) % p) = *base.add(w);
            } else {
                *dst.add((p - start) % p) = *base.add(word as usize);
            }
            for idx in (0..nr).rev() {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let la = a as u32;
                if la > SMALL {
                    let slot = pos.add(((a >> 32) as usize - ro) / 16);
                    if q < *slot {
                        *slot = q;
                    }
                }
                if b as u32 > SMALL {
                    let slot = pos.add(((b >> 32) as usize - ro) / 16);
                    if q + la < *slot {
                        *slot = q + la;
                    }
                }
            }
            for idx in 0..nr {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let d = dst.add(q as usize);
                let (ll, rr) = (a as u32 as usize, b as u32 as usize);
                if ll <= SMALL as usize {
                    copy_small(d, base.add((a >> 32) as usize), ll);
                } else {
                    let f = *pos.add(((a >> 32) as usize - ro) / 16);
                    if f != q {
                        copy_long(d, dst.add(f as usize), ll);
                    }
                }
                let d = d.add(ll);
                if rr <= SMALL as usize {
                    copy_small(d, base.add((b >> 32) as usize), rr);
                } else {
                    let f = *pos.add(((b >> 32) as usize - ro) / 16);
                    if f != q + ll as u32 {
                        copy_long(d, dst.add(f as usize), rr);
                    }
                }
            }
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx > SMALL as usize {
                    let f = *pos.add(((plain >> 32) as usize - ro) / 16) as usize;
                    if f != d {
                        copy_long(dst.add(d), dst.add(f), lx);
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
        }
        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(..more, have);
            have += more;
        }
        out.truncate(n);
    }
}

/// Encode a BWT column `ll` into `runs::front` u16 records (`byte << 8 | len`, len in 1..=127).
pub fn column_to_recs(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        let mut rem = j - i;
        while rem > 0 {
            let chunk = rem.min(127);
            recs.push(((c as u16) << 8) | chunk as u16);
            rem -= chunk;
        }
        i = j;
    }
    recs
}

/// Direct LF walk oracle for exact byte verification.
pub fn lf_walk_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let n = ll.len();
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        base[c] = sum;
        sum += counts[c];
    }
    let mut lf = vec![0u32; n];
    for (i, &c) in ll.iter().enumerate() {
        let idx = base[c as usize] as usize;
        base[c as usize] += 1;
        lf[idx] = i as u32;
    }
    let mut out = Vec::with_capacity(n);
    let mut row = lf[p as usize] as usize;
    for _ in 0..n {
        out.push(ll[row]);
        row = lf[row] as usize;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::census::find_smallest_witnesses;
    use crate::eager::EagerArm;
    use crate::lazy::LazyArm;

    fn verify_column_all_arms(
        k_base: &mut ProbeKernel,
        k_arm: &mut ProbeKernel,
        ll: &[u8],
        p: u32,
    ) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        // Eager baseline (#2946 induce_cells_splice_geo)
        let mut out_e0: Vec<u8> = want.iter().map(|b| !b).collect();
        k_base.slots(n, &recs, p, n, &mut out_e0).unwrap();
        let hdr_e0 = k_base
            .run_eager(EagerArm::SpliceBase, n, &mut out_e0)
            .unwrap();
        let rules_e0 = k_base.rule_bytes().to_vec();
        let arena_e0 = k_base.arena_bytes().to_vec();
        k_base.write_owned(hdr_e0.0, hdr_e0.1, n, &mut out_e0);
        assert_eq!(out_e0, want, "eager_splice_base failed on {ll:?} p={p}");

        for &arm in EagerArm::CANDIDATES {
            let mut out_e: Vec<u8> = want.iter().map(|b| !b).collect();
            k_arm.slots(n, &recs, p, n, &mut out_e).unwrap();
            let hdr_e = k_arm.run_eager(arm, n, &mut out_e).unwrap();
            assert_eq!(hdr_e, hdr_e0, "{arm:?} header mismatch on {ll:?} p={p}");
            assert_eq!(
                k_arm.rule_bytes(),
                rules_e0.as_slice(),
                "{arm:?} rules mismatch on {ll:?} p={p}"
            );
            assert_eq!(
                k_arm.arena_bytes(),
                arena_e0.as_slice(),
                "{arm:?} arena mismatch on {ll:?} p={p}"
            );
            k_arm.write_owned(hdr_e.0, hdr_e.1, n, &mut out_e);
            assert_eq!(out_e, want, "{arm:?} bytes failed on {ll:?} p={p}");
        }

        // Lazy baseline (#2946 induce_lazy_splice)
        let mut out_l0: Vec<u8> = want.iter().map(|b| !b).collect();
        k_base.slots_lazy(n, &recs, p, n, &mut out_l0).unwrap();
        let hdr_l0 = k_base
            .run_lazy(LazyArm::SpliceBase, n, &mut out_l0)
            .unwrap();
        let rules_l0 = k_base.rule_bytes().to_vec();
        let arena_l0 = k_base.arena_bytes().to_vec();
        let peak_l0 = k_base.lazy_peak();
        k_base.write_owned(hdr_l0.0, hdr_l0.1, n, &mut out_l0);
        assert_eq!(out_l0, want, "lazy_splice_base failed on {ll:?} p={p}");

        for &arm in LazyArm::CANDIDATES {
            let mut out_l: Vec<u8> = want.iter().map(|b| !b).collect();
            k_arm.slots_lazy(n, &recs, p, n, &mut out_l).unwrap();
            let hdr_l = k_arm.run_lazy(arm, n, &mut out_l).unwrap();
            assert_eq!(hdr_l, hdr_l0, "{arm:?} header mismatch on {ll:?} p={p}");
            assert_eq!(
                k_arm.lazy_peak(),
                peak_l0,
                "{arm:?} lz.peak mismatch on {ll:?} p={p}"
            );
            assert_eq!(
                k_arm.rule_bytes(),
                rules_l0.as_slice(),
                "{arm:?} rules mismatch on {ll:?} p={p}"
            );
            assert_eq!(
                k_arm.arena_bytes(),
                arena_l0.as_slice(),
                "{arm:?} arena mismatch on {ll:?} p={p}"
            );
            k_arm.write_owned(hdr_l.0, hdr_l.1, n, &mut out_l);
            assert_eq!(out_l, want, "{arm:?} bytes failed on {ll:?} p={p}");
        }
    }

    #[test]
    fn exhaustive_binary_through_10_three_way() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=10 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    verify_column_all_arms(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18434);
    }

    #[test]
    fn exhaustive_ternary_through_7_three_way() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=7 {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                for p in 0..n as u32 {
                    verify_column_all_arms(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 21324);
    }

    #[test]
    fn smallest_missing_load_and_alias_witnesses() {
        let w = find_smallest_witnesses();
        // Every single transition class and missing-load divergence pair must exist and be minimal.
        assert!(w.tie_no_alias_pair.is_some(), "missing T-NO divergence pair");
        assert!(w.tie_top_alias_pair.is_some(), "missing T-TA divergence pair");
        assert!(w.tie_bot_alias_pair.is_some(), "missing T-BA divergence pair");
        assert!(w.top_no_alias_pair.is_some(), "missing A-NO divergence pair");
        assert!(w.bot_no_alias_pair.is_some(), "missing B-NO divergence pair");
        assert!(w.tie_double_alias_terminal.is_some(), "missing T-DD terminal witness");
        assert!(w.top_self_alias_k1.is_some(), "missing A-AL k=1 witness");
        assert!(w.top_self_alias_kge2.is_some(), "missing A-AL k>=2 witness");
        assert!(w.bot_self_alias_k1.is_some(), "missing B-AL k=1 witness");
        assert!(w.bot_self_alias_kge2.is_some(), "missing B-AL k>=2 witness");
        assert!(w.tie_top_alias_stale.is_some(), "missing T-TA stale-slot witness");
        assert!(w.tie_bot_alias_stale.is_some(), "missing T-BA stale-slot witness");
        assert!(w.non_marked_self_match.is_some(), "missing non-marked self-match witness");
        assert_eq!(w.mark_width_violations, 0, "marked band width must be invariantly 1");
    }
}
