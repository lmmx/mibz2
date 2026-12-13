#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone probe for zero-sentinel branchless `TAG` stream dispatch and settlement in
//! `#2946` `induce_lazy_splice` (`grothendieckian-synthesis--cells-lazy-branchless-tag-stream`).
//!
//! Leaves T95 tie-streak batching, T96 step-outcome lookahead, packets, `write_owned`, and all
//! production files in `src/` completely untouched.

use core::hint::select_unpredictable;

const SLOT: usize = 20;
const BSLOT: usize = 8;
const PAD: usize = 4096;
const BPAD: usize = 128;
const MARK: u32 = 1 << 31;
const SHIFT: usize = 1;
const SMALL: u32 = 16;
const BYTES: u32 = 16;
const NIL: u32 = u32::MAX;
const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

/// Disjoint scratch sinks inside `PAD = 4096` and `BPAD = 128`, strictly separated from the
/// zero sentinels at `base[0..20]` and `bb[0..8]`.
const SCRATCH_BASE: usize = 64;
const SCRATCH_BB: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Default)]
struct Layout {
    tops: usize,
    bots: usize,
    arena: usize,
    rules: usize,
    ends: [usize; 4],
}

#[derive(Clone, Copy)]
struct Lazy {
    tby: usize,
    bend: usize,
    nt: [u32; 256],
    peak: usize,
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

#[derive(Clone, Copy, Debug, Default)]
pub struct TagStreamCensus {
    pub letters: u64,
    pub cells: u64,
    pub fresh_iters: u64,
    pub closed_iters: u64,
    pub fresh_top_slot: u64,
    pub fresh_top_stream: u64,
    pub fresh_top_tagged: u64,
    pub fresh_bot_slot: u64,
    pub fresh_bot_stream: u64,
    pub fresh_bot_tagged: u64,
    pub phase_top_stream: u64,
    pub phase_top_tagged: u64,
    pub phase_bot_stream: u64,
    pub phase_bot_tagged: u64,
    /// Order-1 Markov transitions on `'fresh` stream `e & TAG != 0`:
    /// `[prev=0->cur=0, prev=0->cur=1, prev=1->cur=0, prev=1->cur=1]`.
    pub fresh_top_trans: [u64; 4],
    pub fresh_bot_trans: [u64; 4],
    /// `free == 0` counts at `settle_top` / `settle_bottom` sites (only when unsettled).
    pub settle_top_unsettled: u64,
    pub settle_top_free_zero: u64,
    pub settle_bot_unsettled: u64,
    pub settle_bot_free_zero: u64,
}

impl TagStreamCensus {
    pub fn add_assign(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.fresh_iters += o.fresh_iters;
        self.closed_iters += o.closed_iters;
        self.fresh_top_slot += o.fresh_top_slot;
        self.fresh_top_stream += o.fresh_top_stream;
        self.fresh_top_tagged += o.fresh_top_tagged;
        self.fresh_bot_slot += o.fresh_bot_slot;
        self.fresh_bot_stream += o.fresh_bot_stream;
        self.fresh_bot_tagged += o.fresh_bot_tagged;
        self.phase_top_stream += o.phase_top_stream;
        self.phase_top_tagged += o.phase_top_tagged;
        self.phase_bot_stream += o.phase_bot_stream;
        self.phase_bot_tagged += o.phase_bot_tagged;
        for i in 0..4 {
            self.fresh_top_trans[i] += o.fresh_top_trans[i];
            self.fresh_bot_trans[i] += o.fresh_bot_trans[i];
        }
        self.settle_top_unsettled += o.settle_top_unsettled;
        self.settle_top_free_zero += o.settle_top_free_zero;
        self.settle_bot_unsettled += o.settle_bot_unsettled;
        self.settle_bot_free_zero += o.settle_bot_free_zero;
    }
}

#[inline(always)]
unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

#[inline(always)]
unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    // SAFETY: caller supplies an initialized in-bounds top slot.
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    // SAFETY: caller supplies an in-bounds top slot.
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    // SAFETY: caller supplies an initialized in-bounds bottom slot.
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: caller provides 16 initialized readable/writable bytes.
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}

#[inline(always)]
unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes in distinct allocations.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}

#[inline(always)]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes of output on each side.
    unsafe {
        core::ptr::copy(src, dst, len);
    }
}

#[derive(Default)]
pub struct ProbeKernel {
    buf: Vec<u8>,
    lay: Layout,
    rule_end: usize,
    arena_end: usize,
    letters: usize,
    lz: Lazy,
    pos: Vec<u32>,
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

    /// Parameterized `#2946` `induce_lazy_splice` kernel covering all frozen arms cleanly with
    /// zero duplication of the unchanged strict-phase splice core.
    ///
    /// Const parameters:
    /// - `SPLIT_FRESH`: split `'fresh` reads into `if s != 0 { slot } else { stream }` (removes trailing `if s != 0`).
    /// - `BTAG_TOP`: use zero-sentinel `select_unpredictable` (`cmov`) for `e & TAG` in `'fresh` `read_top`.
    /// - `BTAG_BOT`: use zero-sentinel `select_unpredictable` (`cmov`) for `e & TAG` in `'fresh` `read_bottom`.
    /// - `BSETTLE_TOP`: use disjoint scratch-sink branchless `settle_top`.
    /// - `BSETTLE_BOT`: use disjoint scratch-sink branchless `settle_bottom`.
    /// - `ZERO_SENTINEL`: explicitly zero `base[0..20]` and `bb[0..8]` at entry (always `true` for sound arms;
    ///   `false` only in constructive counterexample test).
    /// - `OVERLAP_SCRATCH`: intentionally point scratch sinks at offset 0 (always `false` for sound arms;
    ///   `true` only in constructive counterexample test).
    #[inline(always)]
    fn induce_lazy_splice_core<
        const SPLIT_FRESH: bool,
        const BTAG_TOP: bool,
        const BTAG_BOT: bool,
        const BSETTLE_TOP: bool,
        const BSETTLE_BOT: bool,
        const BSETTLE_TOP_LEAN: bool,
        const ZERO_SENTINEL: bool,
        const OVERLAP_SCRATCH: bool,
    >(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let scratch_base = if OVERLAP_SCRATCH { 0 } else { SCRATCH_BASE };
        let scratch_bb = if OVERLAP_SCRATCH { 0 } else { SCRATCH_BB };
        // SAFETY:
        // 1. All region bounds match verbatim `#2946` `induce_lazy_splice`: `lay.tops = PAD = 4096`,
        //    `BPAD = 128`, `self.buf.len() >= lay.rules + 16`, `out.len() >= bend + GAP`.
        // 2. When `BTAG_TOP || BTAG_BOT`, `ZERO_SENTINEL` explicitly zeroes `base[0..20]` and
        //    `bb[0..8]` once at entry (inside `PAD`/`BPAD`, never touched by any real slot or
        //    `BPAD + 4*k`), so speculative loads from sentinel address `0` read valid zeroes.
        // 3. When `BSETTLE_TOP || BSETTLE_BOT || BSETTLE_TOP_LEAN`, `!OVERLAP_SCRATCH` places
        //    dummy write targets at `base[64..84]` and `bb[64..72]` — strictly inside
        //    `PAD = 4096` / `BPAD = 128` and disjoint from both zero sentinels and live regions.
        unsafe {
            if (BTAG_TOP || BTAG_BOT) && ZERO_SENTINEL {
                wr64(bb, 0, 0);
                wr64(base, 0, 0);
                wr64(base, 8, 0);
                wr32(base, 16, 0);
            }
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top_phase {
                ($s:expr) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            (fa, bs) = take!();
                            wr32(bb, bs, 0);
                            wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom_phase {
                ($s:expr) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            (ts, fb) = take!();
                            wr32(base, ts, 0);
                            wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }

            'fresh: loop {
                // --- Top fresh read ---
                if BTAG_TOP {
                    let s = na;
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    } else {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        let tagged = (e & TAG) != 0;
                        let s_addr = select_unpredictable(tagged, (e ^ TAG) as usize, 0usize);
                        na = rd32(base, s_addr) as usize;
                        let s_ra = rd32(base, s_addr + 4) as u64;
                        let s_aw = rd64(base, s_addr + 8);
                        let s_bs = rd_other(base, s_addr);
                        let e_ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let e_aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        let e_bs = ENTRY | k;
                        ra = select_unpredictable(tagged, s_ra, e_ra);
                        aw = select_unpredictable(tagged, s_aw, e_aw);
                        bs = select_unpredictable(tagged, s_bs, e_bs);
                        fa = s_addr;
                    }
                } else if SPLIT_FRESH {
                    let s = na;
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    } else {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            let st = (e ^ TAG) as usize;
                            na = rd32(base, st) as usize;
                            ra = rd32(base, st + 4) as u64;
                            aw = rd64(base, st + 8);
                            bs = rd_other(base, st);
                            fa = st;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            bs = ENTRY | k;
                        }
                    }
                } else {
                    let mut s = na;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            bs = ENTRY | k;
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }

                // --- Bottom fresh read ---
                if BTAG_BOT {
                    let s = nb;
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    } else {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        let tagged = (e & TAG) != 0;
                        let s_addr = select_unpredictable(tagged, (e ^ TAG) as usize, 0usize);
                        let (s_nb, s_ts) = rd_bottom(bb, s_addr);
                        let s_rb = rd32(base, s_ts + 4) as u64;
                        let s_bw = rd64(base, s_ts + 8);
                        let e_rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let e_c = (e >> LEN_BITS & 255) as u64;
                        let e_bw = first1 + (e_c << 32) + (((e & ROW) as u64) << 1);
                        let e_fb = ENTRY | kb;
                        nb = s_nb;
                        ts = s_ts;
                        rb = select_unpredictable(tagged, s_rb, e_rb);
                        bw = select_unpredictable(tagged, s_bw, e_bw);
                        fb = select_unpredictable(tagged, s_addr, e_fb);
                    }
                } else if SPLIT_FRESH {
                    let s = nb;
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    } else {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            let sb = (e ^ TAG) as usize;
                            (nb, ts) = rd_bottom(bb, sb);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            fb = sb;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            fb = ENTRY | kb;
                        }
                    }
                } else {
                    let mut s = nb;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            fb = ENTRY | kb;
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }

                // --- Closed-letter check ---
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }

                // --- Settle top ---
                if BSETTLE_TOP_LEAN {
                    // Exploits the measured invariant that `free != 0` at 99.996% of all
                    // `settle_top` sites (only the very first letter per block has `free == 0`),
                    // keeping `tnew`/`bnew`/`tend`/`bend` out of the hot branchless path.
                    if free != 0 {
                        let unsettled = (bs & ENTRY) != 0;
                        let cand_t = free;
                        let next_free = rd32(base, cand_t) as usize;
                        let cand_b = rd32(base, cand_t + 4) as usize;
                        free = select_unpredictable(unsettled, next_free, cand_t);
                        let k = bs & !ENTRY;
                        let bb_prev_dst = select_unpredictable(unsettled, cand_b, scratch_bb);
                        let bpad_dst = select_unpredictable(unsettled, BPAD + 4 * k, scratch_bb);
                        wr32(bb, bb_prev_dst, 0);
                        wr32(bb, bpad_dst, TAG | cand_b as u32);
                        fa = select_unpredictable(unsettled, cand_t, fa);
                        bs = select_unpredictable(unsettled, cand_b, bs);
                    } else if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (fa, bs) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                } else if BSETTLE_TOP {
                    let unsettled = (bs & ENTRY) != 0;
                    let (cand_t, cand_b, next_free, next_tnew, next_bnew);
                    if free != 0 {
                        cand_t = free;
                        next_free = rd32(base, free) as usize;
                        cand_b = rd32(base, free + 4) as usize;
                        next_tnew = tnew;
                        next_bnew = bnew;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            if unsettled {
                                return Err(Refusal::Invalid);
                            }
                            cand_t = scratch_base;
                            cand_b = scratch_bb;
                        } else {
                            cand_t = tnew;
                            cand_b = bnew;
                        }
                        next_free = 0;
                        next_tnew = tnew + SLOT;
                        next_bnew = bnew + BSLOT;
                    }
                    free = select_unpredictable(unsettled, next_free, free);
                    tnew = select_unpredictable(unsettled, next_tnew, tnew);
                    bnew = select_unpredictable(unsettled, next_bnew, bnew);
                    let k = bs & !ENTRY;
                    let bb_prev_dst = select_unpredictable(unsettled, cand_b, scratch_bb);
                    let bpad_dst = select_unpredictable(unsettled, BPAD + 4 * k, scratch_bb);
                    wr32(bb, bb_prev_dst, 0);
                    wr32(bb, bpad_dst, TAG | cand_b as u32);
                    fa = select_unpredictable(unsettled, cand_t, fa);
                    bs = select_unpredictable(unsettled, cand_b, bs);
                } else if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }

                // --- Settle bottom ---
                if BSETTLE_BOT {
                    let unsettled = (fb & ENTRY) != 0;
                    let (cand_t, cand_b, next_free, next_tnew, next_bnew);
                    if free != 0 {
                        cand_t = free;
                        next_free = rd32(base, free) as usize;
                        cand_b = rd32(base, free + 4) as usize;
                        next_tnew = tnew;
                        next_bnew = bnew;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            if unsettled {
                                return Err(Refusal::Invalid);
                            }
                            cand_t = scratch_base;
                            cand_b = scratch_bb;
                        } else {
                            cand_t = tnew;
                            cand_b = bnew;
                        }
                        next_free = 0;
                        next_tnew = tnew + SLOT;
                        next_bnew = bnew + BSLOT;
                    }
                    free = select_unpredictable(unsettled, next_free, free);
                    tnew = select_unpredictable(unsettled, next_tnew, tnew);
                    bnew = select_unpredictable(unsettled, next_bnew, bnew);
                    let k = fb & !ENTRY;
                    let base_prev_dst = select_unpredictable(unsettled, cand_t, scratch_base);
                    let bpad_dst = select_unpredictable(unsettled, BPAD + 4 * k, scratch_bb);
                    wr32(base, base_prev_dst, 0);
                    wr32(bb, bpad_dst, TAG | cand_t as u32);
                    ts = select_unpredictable(unsettled, cand_t, ts);
                    fb = select_unpredictable(unsettled, cand_b, fb);
                } else if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }

                // --- Unchanged `#2946` `induce_lazy_splice` inner loop ---
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom_phase!(s);
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 || next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                read_bottom_phase!(next_s);
                                break;
                            }
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == 0 || s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            read_top_phase!(s);
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 || next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                read_top_phase!(next_s);
                                break;
                            }
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Arm 0: Verbatim `#2946` `induce_lazy_splice` baseline.
    #[inline(never)]
    pub fn induce_lazy_splice(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<false, false, false, false, false, false, true, false>(
            budget, out,
        )
    }

    /// Arm 1: Pure control splitting `'fresh` into `if s != 0 { slot } else { stream }`
    /// (removes trailing `if s != 0`, keeps `e & TAG` and `settle_*` branched).
    #[inline(never)]
    pub fn induce_lazy_splice_split(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<true, false, false, false, false, false, true, false>(
            budget, out,
        )
    }

    /// Arm 2: Zero-sentinel branchless `e & TAG` in `'fresh` `read_top`/`read_bottom`,
    /// keeping `settle_top`/`settle_bottom` branched (tests misprediction migration).
    #[inline(never)]
    pub fn induce_lazy_splice_btag_read_only(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<true, true, true, false, false, false, true, false>(
            budget, out,
        )
    }

    /// Arm 3: Zero-sentinel branchless `e & TAG` in `'fresh` `read_top`/`read_bottom` PLUS
    /// disjoint scratch-sink branchless `settle_top`/`settle_bottom`.
    #[inline(never)]
    pub fn induce_lazy_splice_btag_full(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<true, true, true, true, true, false, true, false>(
            budget, out,
        )
    }

    /// Arm 4: Zero-sentinel branchless `e & TAG` + branchless `settle_top` on top ONLY,
    /// leaving bottom branched (`read_bottom` + `settle_bottom`).
    #[inline(never)]
    pub fn induce_lazy_splice_btag_top_only(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<true, true, false, true, false, false, true, false>(
            budget, out,
        )
    }

    /// Arm 5 (single frozen lean refinement): Top-only branchless `e & TAG` + lean branchless
    /// `settle_top` with cold-split `free == 0` bump path (`free != 0` at 99.996% of sites).
    #[inline(never)]
    pub fn induce_lazy_splice_btag_top_lean(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_core::<true, true, false, false, false, true, true, false>(
            budget, out,
        )
    }

    /// Census of stream reads, `e & TAG` rates, order-1 Markov transitions, and `free == 0`
    /// frequencies in `#2946` `induce_lazy_splice`.
    #[inline(never)]
    pub fn census_tag_stream(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<TagStreamCensus, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let mut st = TagStreamCensus {
            letters: rr as u64,
            ..Default::default()
        };
        let mut prev_top_tag: Option<usize> = None;
        let mut prev_bot_tag: Option<usize> = None;

        // SAFETY: Identical to `induce_lazy_splice`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top_phase {
                ($s:expr) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        st.phase_top_stream += 1;
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            st.phase_top_tagged += 1;
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            (fa, bs) = take!();
                            wr32(bb, bs, 0);
                            wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom_phase {
                ($s:expr) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        st.phase_bot_stream += 1;
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            st.phase_bot_tagged += 1;
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            (ts, fb) = take!();
                            wr32(base, ts, 0);
                            wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }

            'fresh: loop {
                st.fresh_iters += 1;
                {
                    let mut s = na;
                    if s == 0 {
                        st.fresh_top_stream += 1;
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        let tbit = usize::from(e & TAG != 0);
                        if let Some(p) = prev_top_tag {
                            st.fresh_top_trans[(p << 1) | tbit] += 1;
                        }
                        prev_top_tag = Some(tbit);
                        if tbit != 0 {
                            st.fresh_top_tagged += 1;
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            bs = ENTRY | k;
                        }
                    } else {
                        st.fresh_top_slot += 1;
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }
                {
                    let mut s = nb;
                    if s == 0 {
                        st.fresh_bot_stream += 1;
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        let tbit = usize::from(e & TAG != 0);
                        if let Some(p) = prev_bot_tag {
                            st.fresh_bot_trans[(p << 1) | tbit] += 1;
                        }
                        prev_bot_tag = Some(tbit);
                        if tbit != 0 {
                            st.fresh_bot_tagged += 1;
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            fb = ENTRY | kb;
                        }
                    } else {
                        st.fresh_bot_slot += 1;
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }

                if bs == fb {
                    st.closed_iters += 1;
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.cells = (budget - left) as u64;
                        return Ok(st);
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    st.settle_top_unsettled += 1;
                    if free == 0 {
                        st.settle_top_free_zero += 1;
                    }
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    st.settle_bot_unsettled += 1;
                    if free == 0 {
                        st.settle_bot_free_zero += 1;
                    }
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom_phase!(s);
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 || next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                read_bottom_phase!(next_s);
                                break;
                            }
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == 0 || s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            read_top_phase!(s);
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 || next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                read_top_phase!(next_s);
                                break;
                            }
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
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

    fn verify_all_arms(
        kernels: &mut [ProbeKernel; 6],
        outs: &mut [Vec<u8>; 6],
        ll: &[u8],
        p: u32,
    ) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        // Baseline: Arm 0 (`induce_lazy_splice`).
        kernels[0].slots_lazy(n, &recs, p, n, &mut outs[0]).unwrap();
        let (w0, l0, c0) = kernels[0].induce_lazy_splice(n, &mut outs[0]).unwrap();
        let peak0 = kernels[0].lazy_peak();
        let rules0 = kernels[0].rule_bytes().to_vec();
        let arena0 = kernels[0].arena_bytes().to_vec();
        kernels[0].write_owned(w0, l0, n, &mut outs[0]);
        assert_eq!(outs[0], want, "baseline output mismatch on ll={ll:?} p={p}");

        for arm in 1..6 {
            kernels[arm]
                .slots_lazy(n, &recs, p, n, &mut outs[arm])
                .unwrap();
            let (w, l, c) = match arm {
                1 => kernels[arm]
                    .induce_lazy_splice_split(n, &mut outs[arm])
                    .unwrap(),
                2 => kernels[arm]
                    .induce_lazy_splice_btag_read_only(n, &mut outs[arm])
                    .unwrap(),
                3 => kernels[arm]
                    .induce_lazy_splice_btag_full(n, &mut outs[arm])
                    .unwrap(),
                4 => kernels[arm]
                    .induce_lazy_splice_btag_top_only(n, &mut outs[arm])
                    .unwrap(),
                5 => kernels[arm]
                    .induce_lazy_splice_btag_top_lean(n, &mut outs[arm])
                    .unwrap(),
                _ => unreachable!(),
            };
            assert_eq!(
                (w, l, c, kernels[arm].lazy_peak()),
                (w0, l0, c0, peak0),
                "arm {arm} header/peak mismatch on ll={ll:?} p={p}"
            );
            assert_eq!(
                kernels[arm].rule_bytes(),
                rules0.as_slice(),
                "arm {arm} rule bytes mismatch on ll={ll:?} p={p}"
            );
            assert_eq!(
                kernels[arm].arena_bytes(),
                arena0.as_slice(),
                "arm {arm} arena bytes mismatch on ll={ll:?} p={p}"
            );
            kernels[arm].write_owned(w, l, n, &mut outs[arm]);
            assert_eq!(
                outs[arm], want,
                "arm {arm} decoded output mismatch on ll={ll:?} p={p}"
            );
        }
    }

    #[test]
    fn exhaustive_binary_and_ternary_columns() {
        let mut kernels: [ProbeKernel; 6] = Default::default();
        let mut outs: [Vec<u8>; 6] = Default::default();
        let mut count = 0usize;

        // Every binary column n = 1..=10, every primary p in 0..n (18,434 cases),
        // reusing kernels & output buffers across every case to continuously stress sentinel reuse.
        for n in 1..=10usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, slot) in ll.iter_mut().enumerate() {
                    *slot = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    verify_all_arms(&mut kernels, &mut outs, &ll, p);
                    count += 1;
                }
            }
        }
        assert_eq!(count, 18_434);

        // Every ternary column n = 1..=7, every primary p in 0..n (21,324 cases).
        let mut tcount = 0usize;
        for n in 1..=7usize {
            let total = 3usize.pow(n as u32);
            let mut ll = vec![0u8; n];
            for code in 0..total {
                let mut x = code;
                for slot in &mut ll {
                    *slot = (x % 3) as u8;
                    x /= 3;
                }
                for p in 0..n as u32 {
                    verify_all_arms(&mut kernels, &mut outs, &ll, p);
                    tcount += 1;
                }
            }
        }
        assert_eq!(tcount, 21_324);
    }

    #[test]
    fn counterexample_dirty_reused_out_sentinel_corrupts_without_entry_zero() {
        // Constructive counterexample (Invariant i):
        // Block 1 writes non-zero decoded output bytes into `out[0..8]` via `write_owned`.
        // Block 2 reuses the same `out` buffer (already large enough, so `slots_lazy` does not
        // resize/zero `out[0..8]`). Specifically, `out[0..4]` holds a valid in-bounds non-zero
        // `prev` offset (such as `bots`), and `out[4..8]` holds `0` (in-bounds `ts = 0`),
        // simulating a non-zero prior output prefix without causing UB.
        // Without `wr64(bb, 0, 0)` at entry, `read_bottom_btag` reads dirty `nb != 0` from
        // `bb[0..4]` on an untagged entry and corrupts the bottom-list chain.
        let ll = [2u8, 0, 1, 2, 0, 1, 1, 0];
        let recs = column_to_recs(&ll);
        let n = ll.len();
        let p = 0u32;

        let mut k_good = ProbeKernel::default();
        let mut out_good = Vec::new();
        k_good.slots_lazy(n, &recs, p, n, &mut out_good).unwrap();
        let (wg, lg, cg) = k_good.induce_lazy_splice(n, &mut out_good).unwrap();
        k_good.write_owned(wg, lg, n, &mut out_good);

        let mut k_bug = ProbeKernel::default();
        let mut out_bug = Vec::new();
        k_bug.slots_lazy(n, &recs, p, n, &mut out_bug).unwrap();
        // Simulate prior block's `write_owned` leaving non-zero bytes in `out[0..4]` (pointing
        // to `lay.bots`, in-bounds so memory-safe to read) while `out[4..8] == 0`.
        let bots = k_bug.lay.bots as u32;
        out_bug[0..4].copy_from_slice(&bots.to_le_bytes());
        out_bug[4..8].copy_from_slice(&0u32.to_le_bytes());

        // Safe-guard arm (`ZERO_SENTINEL = true`) zeroes `bb[0..8]` at entry and stays exact.
        let mut k_fixed = ProbeKernel::default();
        let mut out_fixed = out_bug.clone();
        k_fixed
            .slots_lazy(n, &recs, p, n, &mut out_fixed)
            .unwrap();
        out_fixed[0..4].copy_from_slice(&bots.to_le_bytes());
        out_fixed[4..8].copy_from_slice(&0u32.to_le_bytes());
        let (wf, lf, cf) = k_fixed
            .induce_lazy_splice_btag_full(n, &mut out_fixed)
            .unwrap();
        k_fixed.write_owned(wf, lf, n, &mut out_fixed);
        assert_eq!((wf, lf, cf), (wg, lg, cg));
        assert_eq!(out_fixed, out_good);

        // Buggy arm (`ZERO_SENTINEL = false`) reads dirty `nb = bots` from `bb[0..4]` and
        // fails (either Refusal::Budget/Invalid or corrupted output).
        let res = k_bug.induce_lazy_splice_core::<true, true, true, true, true, false, false, false>(
            n,
            &mut out_bug,
        );
        let corrupted = match res {
            Err(_) => true,
            Ok((wb, lb, cb)) => {
                k_bug.write_owned(wb, lb, n, &mut out_bug);
                out_bug != out_good || (wb, lb, cb) != (wg, lg, cg)
            }
        };
        assert!(
            corrupted,
            "omitting entry sentinel zeroing must fail on dirty reused out[0..8]"
        );
    }

    #[test]
    fn counterexample_overlapping_scratch_sink_poisons_zero_sentinel() {
        // Constructive counterexample (Invariant ii):
        // If branchless `settle_top` / `settle_bottom` redirects dummy writes (`TAG | cand`) to
        // `bb[0..4]` instead of disjoint `SCRATCH_BB = 64`, it overwrites the zero sentinel
        // `bb[0..8]` with a non-zero tagged value on the first settled fresh iteration, poisoning
        // the next untagged bottom read.
        // Choose a column that has a settled fresh iteration followed by an untagged bottom read.
        let ll = [0u8, 1, 2, 0, 2, 1, 0, 1, 2, 1, 0, 2];
        let recs = column_to_recs(&ll);
        let n = ll.len();
        let p = 0u32;

        let mut k_good = ProbeKernel::default();
        let mut out_good = Vec::new();
        k_good.slots_lazy(n, &recs, p, n, &mut out_good).unwrap();
        let (wg, lg, cg) = k_good.induce_lazy_splice(n, &mut out_good).unwrap();
        k_good.write_owned(wg, lg, n, &mut out_good);

        let mut k_bug = ProbeKernel::default();
        let mut out_bug = Vec::new();
        k_bug.slots_lazy(n, &recs, p, n, &mut out_bug).unwrap();
        // Run `OVERLAP_SCRATCH = true` ONLY with `BTAG_TOP = true, BTAG_BOT = false, BSETTLE_TOP = true,
        // BSETTLE_BOT = true` so `bb[0..4]` is poisoned without risking OOB `base[ts]` deref,
        // and verify that `bb[0..4]` becomes non-zero!
        let _ = k_bug.induce_lazy_splice_core::<true, true, false, true, true, false, true, true>(
            n,
            &mut out_bug,
        );
        let bb0 = u32::from_le_bytes(out_bug[0..4].try_into().unwrap());
        assert_ne!(
            bb0, 0,
            "overlapping scratch sink at offset 0 poisons bb[0..4] with non-zero TAG|cand={bb0:#x}"
        );
        // Confirm sound arm (`OVERLAP_SCRATCH = false`) preserves both sentinels as strictly zero.
        let mut k_sound = ProbeKernel::default();
        let mut out_sound = Vec::new();
        k_sound.slots_lazy(n, &recs, p, n, &mut out_sound).unwrap();
        let (ws, ls, cs) = k_sound
            .induce_lazy_splice_btag_full(n, &mut out_sound)
            .unwrap();
        assert_eq!(u64::from_le_bytes(out_sound[0..8].try_into().unwrap()), 0);
        assert_eq!(&k_sound.buf[0..20], &[0u8; 20]);
        k_sound.write_owned(ws, ls, n, &mut out_sound);
        assert_eq!((ws, ls, cs), (wg, lg, cg));
        assert_eq!(out_sound, out_good);
    }
}
