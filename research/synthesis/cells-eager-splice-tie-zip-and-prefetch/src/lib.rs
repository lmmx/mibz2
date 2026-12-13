#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone probe for cross-disjoint 2-tie zipping and linear-offset prefetch (`ahead!` /
//! `ahead_bottom!`) auditing and ablation on unchanged `#2946` eager `induce_cells_splice_geo`
//! (`grothendieckian-synthesis--cells-eager-splice-tie-zip-and-prefetch`, pinned to `cc503b64`).
//!
//! Zero production `src/` edits; leaves `lazy_splice`, T96, packets, and `write_owned` untouched.

const SLOT: usize = 20;
const BSLOT: usize = 8;
const FAR: usize = 12;
const NEAR: usize = 6;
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

#[derive(Clone, Copy, Debug, Default)]
pub struct PrefetchSiteStats {
    pub calls: u64,
    /// `s - k * STRIDE` is inside `[base_start, end)` and equals the true `k`-step `prev` slot.
    pub exact_k_match: u64,
    /// `s - k * STRIDE` equals some true `prev^j(s)` for `1 <= j <= 2 * k`.
    pub within_2k_match: u64,
    /// `s - k * STRIDE` points to a still-live slot (not yet retired), even if not in `1..=2k`.
    pub live_other: u64,
    /// `s - k * STRIDE` points to an already-retired/dead slot or below the table start (padding).
    pub dead_or_pad: u64,
}

impl PrefetchSiteStats {
    pub fn add_assign(&mut self, other: &Self) {
        self.calls += other.calls;
        self.exact_k_match += other.exact_k_match;
        self.within_2k_match += other.within_2k_match;
        self.live_other += other.live_other;
        self.dead_or_pad += other.dead_or_pad;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CensusStats {
    pub letters: u64,
    pub cells: u64,
    pub equal_cuts: u64,
    pub width1_ties: u64,
    pub fresh_ties: u64,
    pub phase_exit_ties_top: u64,
    pub phase_exit_ties_bot: u64,
    /// Cross-disjoint 2-tie hits entered from `'fresh` (each hit consumes 2 ties).
    pub tie2_hits: u64,
    /// Fresh tie followed by a lag-1 survivor re-entry (`fa2 == ts1` or `fb2 == bs1`).
    pub fresh_tie_lag1_top: u64,
    pub fresh_tie_lag1_bot: u64,
    /// Fresh tie where pair 2 is cross-disjoint but closes (`bs2 == fb2`) or is strict (`ra2 != rb2`).
    pub fresh_tie_next_close: u64,
    pub fresh_tie_next_strict: u64,
    /// All-streak survivor reuse lag histogram: [lag==1, lag==2, lag==3, lag==4, lag>=5]
    pub streak_reuse_lag: [u64; 5],
    pub streak_reuse_top: u64,
    pub streak_reuse_bot: u64,
    pub tie_streaks: u64,
    /// Linear-offset prefetch accuracy across all sites of `induce_cells_splice_geo`.
    pub top_fresh_far: PrefetchSiteStats,
    pub bot_fresh_far: PrefetchSiteStats,
    pub bot_fresh_near: PrefetchSiteStats,
    pub bot_phase_far: PrefetchSiteStats,
    pub bot_phase_near: PrefetchSiteStats,
    pub top_phase_far: PrefetchSiteStats,
}

impl CensusStats {
    pub fn add_assign(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.equal_cuts += o.equal_cuts;
        self.width1_ties += o.width1_ties;
        self.fresh_ties += o.fresh_ties;
        self.phase_exit_ties_top += o.phase_exit_ties_top;
        self.phase_exit_ties_bot += o.phase_exit_ties_bot;
        self.tie2_hits += o.tie2_hits;
        self.fresh_tie_lag1_top += o.fresh_tie_lag1_top;
        self.fresh_tie_lag1_bot += o.fresh_tie_lag1_bot;
        self.fresh_tie_next_close += o.fresh_tie_next_close;
        self.fresh_tie_next_strict += o.fresh_tie_next_strict;
        for i in 0..5 {
            self.streak_reuse_lag[i] += o.streak_reuse_lag[i];
        }
        self.streak_reuse_top += o.streak_reuse_top;
        self.streak_reuse_bot += o.streak_reuse_bot;
        self.tie_streaks += o.tie_streaks;
        self.top_fresh_far.add_assign(&o.top_fresh_far);
        self.bot_fresh_far.add_assign(&o.bot_fresh_far);
        self.bot_fresh_near.add_assign(&o.bot_fresh_near);
        self.bot_phase_far.add_assign(&o.bot_phase_far);
        self.bot_phase_near.add_assign(&o.bot_phase_near);
        self.top_phase_far.add_assign(&o.top_phase_far);
    }
}

#[inline(always)]
fn prefetch(p: *const u8) {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    // SAFETY: prefetch is only a non-faulting hint; no pointed-to value is accessed.
    unsafe {
        core::arch::x86_64::_mm_prefetch(p.cast(), core::arch::x86_64::_MM_HINT_T0);
    }
    let _ = p;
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

    /// Verbatim `slots` from `src/cells.rs`.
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

    /// Arm 0: Verbatim `induce_cells` from `src/cells.rs` (reference anchor).
    #[inline(never)]
    pub fn induce_cells_control(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: `slots` sized all regions for `budget` cells and laid out all `rr` slots.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            let last_top = ft0 - SLOT;
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }
            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add((bw >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        debug_assert!(fb != bs && fb != nb);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        let s = nb;
                        fb = s;
                        ahead_bottom!(s);
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                    } else {
                        debug_assert!(fa != ts && fa != na);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        let s = na;
                        fa = s;
                        ahead!(s);
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                    }
                }
            }
        }
    }

    /// Core parameterized implementation of `#2946` `induce_cells_splice_geo` with compile-time
    /// prefetch mode and tie-handling mode so every ablated arm compiles to a standalone
    /// `#[inline(never)]` function with zero runtime dispatch overhead.
    ///
    /// `PREFETCH_MODE`:
    /// - 0: verbatim `#2946` `ahead!` + `ahead_bottom!` + `ahead_top_word_only!`
    /// - 1: zero prefetches (`no_ahead`)
    /// - 2: `'fresh`-only linear prefetches (zero prefetches inside strict phases)
    /// - 3: word-offset-only prefetches on `'fresh` & phases (drops slot/other linear prefetches)
    /// - 4: true linked-predecessor 1-step prefetch on `'fresh` (`base[na]`, `bb[nb]`)
    ///
    /// `TIE_MODE`:
    /// - 0: verbatim `#2946` scalar tie handler
    /// - 1: scalar fresh-tie with loaded-width elision `V` (omits `wr32(base, ts+4, ra)` on `'fresh`)
    /// - 2: cross-disjoint 2-tie independent zip (`tie2_zip`) with exact guard `na != ts && nb != bs`
    #[inline(always)]
    fn induce_cells_splice_impl<const PREFETCH_MODE: u8, const TIE_MODE: u8>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Identical region bounds and slot-chain invariants to `#2946`
        // `induce_cells_splice_geo`. In `TIE_MODE == 2`, pair 2 `(na, nb)` is read before pair 1
        // commits ONLY when `bs != sb && ra == rb && na != ts && nb != bs`, which guarantees
        // pair 2's top slot (`na`), bottom slot (`nb`), and bottom's top mate (`bb[nb].top`)
        // are disjoint from pair 1's mutated slots (`ts` and `bs`). All `make_word!` calls run
        // in strict scalar order (pair 1 then pair 2).
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            let last_top = ft0 - SLOT;

            macro_rules! do_ahead_fresh {
                ($sa:expr, $sb:expr, $na:expr, $nb:expr) => {{
                    if PREFETCH_MODE == 0 || PREFETCH_MODE == 2 {
                        let far_t = $sa - FAR * SLOT;
                        prefetch(bb.wrapping_add(rd32(base, far_t + 16) as usize));
                        prefetch(base.wrapping_add(rd32(base, far_t + 12) as usize));
                        let far_b = $sb - FAR * BSLOT;
                        prefetch(base.wrapping_add(rd32(bb, far_b + 4) as usize));
                        let near = (rd32(bb, $sb - NEAR * BSLOT + 4) as usize).min(last_top);
                        prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                    } else if PREFETCH_MODE == 3 {
                        let far_t = $sa - FAR * SLOT;
                        prefetch(base.wrapping_add(rd32(base, far_t + 12) as usize));
                        let near = (rd32(bb, $sb - NEAR * BSLOT + 4) as usize).min(last_top);
                        prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                    } else if PREFETCH_MODE == 4 {
                        prefetch(base.add($na));
                        prefetch(bb.add($nb));
                    }
                }};
            }
            macro_rules! do_ahead_top_alias {
                ($s:expr) => {{
                    if PREFETCH_MODE == 0 {
                        let far = $s - FAR * SLOT;
                        prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                        prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                    } else if PREFETCH_MODE == 3 {
                        let far = $s - FAR * SLOT;
                        prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                    }
                }};
            }
            macro_rules! do_ahead_top_word {
                ($s:expr) => {{
                    if PREFETCH_MODE == 0 || PREFETCH_MODE == 3 {
                        let far = $s - FAR * SLOT;
                        prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                    }
                }};
            }
            macro_rules! do_ahead_bottom {
                ($s:expr) => {{
                    if PREFETCH_MODE == 0 {
                        let far = $s - FAR * BSLOT;
                        prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                        let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                        prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                    } else if PREFETCH_MODE == 3 {
                        let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                        prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                    }
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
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

            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                do_ahead_fresh!(sa, sb, na, nb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }

                if TIE_MODE == 1 && ra == rb {
                    // Fresh tie with loaded-width invariant V: base[ts+4] == rb == ra already.
                    let cw = make_word!(aw, bw);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }

                if TIE_MODE == 2 && ra == rb {
                    debug_assert!(na != fa && nb != fb);
                    if na != ts && nb != bs {
                        // Exact 2-tie cross-disjointness holds: pair 2 `(na, nb)` cannot read
                        // either slot (`ts` or `bs`) mutated by pair 1. Overlap pair 2 loads
                        // before pair 1's word/slot stores.
                        let fa2 = na;
                        let fb2 = nb;
                        let na2 = rd32(base, fa2) as usize;
                        let ra2 = rd32(base, fa2 + 4) as u64;
                        let aw2 = rd64(base, fa2 + 8);
                        let bs2 = rd_other(base, fa2);
                        let (nb2, ts2) = rd_bottom(bb, fb2);
                        let rb2 = rd32(base, ts2 + 4) as u64;
                        let bw2 = rd64(base, ts2 + 8);

                        if bs2 != fb2 && ra2 == rb2 {
                            // Cross-disjoint 2-tie hit: emit both joins in scalar birth order,
                            // eliding both redundant fresh width stores (invariant V).
                            let cw1 = make_word!(aw, bw);
                            let cw2 = make_word!(aw2, bw2);
                            wr64(base, ts + 8, cw1);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            wr64(base, ts2 + 8, cw2);
                            wr_other(base, ts2, bs2);
                            wr32(bb, bs2 + 4, ts2 as u32);
                            (sa, sb) = (na2, nb2);
                            continue 'fresh;
                        }

                        // Commit pair 1 normally (invariant V: base[ts+4] == ra already).
                        let cw1 = make_word!(aw, bw);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);

                        if bs2 == fb2 {
                            if aw2 as u32 & MARK != 0 {
                                if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                    return Err(Refusal::Invalid);
                                }
                                self.arena_end = top;
                                self.rule_end = rp;
                                return Ok(((aw2 >> 32) as u32, aw2 as u32, cells));
                            }
                            (sa, sb) = (na2, nb2);
                            continue 'fresh;
                        }

                        // Pair 2 is strict (`ra2 != rb2`) and already loaded in registers.
                        do_ahead_fresh!(fa2, fb2, na2, nb2);
                        fa = fa2;
                        na = na2;
                        ra = ra2;
                        aw = aw2;
                        bs = bs2;
                        fb = fb2;
                        nb = nb2;
                        ts = ts2;
                        rb = rb2;
                        bw = bw2;
                    } else {
                        // Lag-1 survivor re-entry (`na == ts` or `nb == bs`): commit pair 1
                        // and reload pair 2 so it sees the updated survivor.
                        let cw1 = make_word!(aw, bw);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    }
                }

                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        debug_assert!(fb != bs && fb != nb);
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            do_ahead_bottom!(s);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            continue;
                        }
                        do_ahead_bottom!(s);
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
                            if next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                do_ahead_bottom!(next_s);
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                break;
                            }
                            do_ahead_bottom!(next_s);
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
                        debug_assert!(fa != ts && fa != na);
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
                        if s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            do_ahead_top_alias!(s);
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            continue;
                        }
                        do_ahead_top_word!(s);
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
                            if next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                do_ahead_top_alias!(next_s);
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                break;
                            }
                            do_ahead_top_word!(next_s);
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

    /// Arm 1: Verbatim `#2946` `induce_cells_splice_geo` (primary baseline).
    #[inline(never)]
    pub fn induce_cells_splice_geo(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<0, 0>(budget, out)
    }

    /// Arm 2: `splice_geo` with all linear-offset prefetches removed.
    #[inline(never)]
    pub fn induce_cells_splice_geo_no_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<1, 0>(budget, out)
    }

    /// Arm 3: `splice_geo` with linear-offset prefetches kept on `'fresh` only.
    #[inline(never)]
    pub fn induce_cells_splice_geo_fresh_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<2, 0>(budget, out)
    }

    /// Arm 4: `splice_geo` with word-offset prefetches only (drops slot/other linear prefetches).
    #[inline(never)]
    pub fn induce_cells_splice_geo_word_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<3, 0>(budget, out)
    }

    /// Arm 5: `splice_geo` with true linked-predecessor 1-step prefetch (`base[na]`, `bb[nb]`) on `'fresh`.
    #[inline(never)]
    pub fn induce_cells_splice_geo_ptr_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<4, 0>(budget, out)
    }

    /// Arm 6: `splice_geo` + scalar fresh-tie loaded-width elision `V` (control isolating `V`).
    #[inline(never)]
    pub fn induce_cells_splice_geo_tie_v(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<0, 1>(budget, out)
    }

    /// Arm 7: `splice_geo` + cross-disjoint 2-tie independent overlapped zip (`tie2_zip`).
    #[inline(never)]
    pub fn induce_cells_splice_geo_tie2_zip(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<0, 2>(budget, out)
    }

    /// Arm 8: `tie2_zip` + `no_ahead` (composition of 2-tie overlap and prefetch removal).
    #[inline(never)]
    pub fn induce_cells_splice_geo_tie2_zip_no_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<1, 2>(budget, out)
    }

    /// Arm 9: `tie2_zip` + `fresh_ahead` (composition of 2-tie overlap and `'fresh`-only prefetch).
    #[inline(never)]
    pub fn induce_cells_splice_geo_tie2_zip_fresh_ahead(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<2, 2>(budget, out)
    }

    /// Arm 10: `fresh_ahead` + `tie_v` (composition of `'fresh`-only prefetch and loaded-width elision).
    #[inline(never)]
    pub fn induce_cells_splice_geo_fresh_ahead_tie_v(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<2, 1>(budget, out)
    }

    /// Arm 11: `ptr_ahead` + `tie_v` (composition of 1-step linked prefetch and loaded-width elision).
    #[inline(never)]
    pub fn induce_cells_splice_geo_ptr_ahead_tie_v(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_cells_splice_impl::<4, 1>(budget, out)
    }

    /// Exact census on eager `induce_cells_splice_geo`:
    /// 1. Tie cross-disjointness (`tie2_zip` hit rate, lag-1 top/bot re-entry, full lag histogram).
    /// 2. Exact `ahead!` / `ahead_bottom!` linear-offset accuracy against the true linked-list
    ///    predecessors `prev^k(s)` and exact live-slot bitset.
    pub fn census_tie_and_prefetch(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<CensusStats, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let mut st = CensusStats {
            letters: rr as u64,
            ..Default::default()
        };
        let mut live_top = vec![true; rr];
        let mut live_bot = vec![true; rr];

        // Track streak-local survivors (maps top slot index -> step index within current streak,
        // and bottom slot index -> step index within current streak).
        let mut streak_gen: u32 = 1;
        let mut streak_step: u32 = 0;
        let mut in_streak = false;
        let mut surv_top_gen = vec![0u32; rr];
        let mut surv_top_step = vec![0u32; rr];
        let mut surv_bot_gen = vec![0u32; rr];
        let mut surv_bot_step = vec![0u32; rr];

        // SAFETY: Identical memory bounds to `induce_cells_splice_geo`; read-only census walks
        // follow valid `prev` pointers within `[tops, ends[0])` and `[bots, ends[1])`.
        unsafe {
            let audit_top_far = |s: usize, live: &[bool], stats: &mut PrefetchSiteStats| {
                stats.calls += 1;
                let guess = s.wrapping_sub(FAR * SLOT);
                if guess < lay.tops || guess >= lay.ends[0] {
                    stats.dead_or_pad += 1;
                    return;
                }
                let mut cur = s;
                let mut hit = 0usize;
                for j in 1..=(2 * FAR) {
                    let nxt = rd32(base, cur) as usize;
                    if nxt == cur {
                        break;
                    }
                    cur = nxt;
                    if cur == guess {
                        hit = j;
                        break;
                    }
                }
                if hit == FAR {
                    stats.exact_k_match += 1;
                    stats.within_2k_match += 1;
                } else if hit != 0 {
                    stats.within_2k_match += 1;
                } else {
                    let idx = (guess - lay.tops) / SLOT;
                    if live[idx] {
                        stats.live_other += 1;
                    } else {
                        stats.dead_or_pad += 1;
                    }
                }
            };
            let audit_bot_k = |s: usize, k: usize, live: &[bool], stats: &mut PrefetchSiteStats| {
                stats.calls += 1;
                let guess = s.wrapping_sub(k * BSLOT);
                if guess < lay.bots || guess >= lay.ends[1] {
                    stats.dead_or_pad += 1;
                    return;
                }
                let mut cur = s;
                let mut hit = 0usize;
                for j in 1..=(2 * k) {
                    let nxt = rd32(bb, cur) as usize;
                    if nxt == cur {
                        break;
                    }
                    cur = nxt;
                    if cur == guess {
                        hit = j;
                        break;
                    }
                }
                if hit == k {
                    stats.exact_k_match += 1;
                    stats.within_2k_match += 1;
                } else if hit != 0 {
                    stats.within_2k_match += 1;
                } else {
                    let idx = (guess - lay.bots) / BSLOT;
                    if live[idx] {
                        stats.live_other += 1;
                    } else {
                        stats.dead_or_pad += 1;
                    }
                }
            };

            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            let mut skip_tie2_pair = false;

            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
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

            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                audit_top_far(sa, &live_top, &mut st.top_fresh_far);
                audit_bot_k(sb, FAR, &live_bot, &mut st.bot_fresh_far);
                audit_bot_k(sb, NEAR, &live_bot, &mut st.bot_fresh_near);

                if bs == sb {
                    if in_streak {
                        in_streak = false;
                        streak_gen = streak_gen.wrapping_add(1);
                        if streak_gen == 0 {
                            surv_top_gen.fill(0);
                            surv_bot_gen.fill(0);
                            streak_gen = 1;
                        }
                    }
                    skip_tie2_pair = false;
                    if aw as u32 & MARK != 0 {
                        st.cells = cells as u64;
                        return Ok(st);
                    }
                    live_top[(sa - lay.tops) / SLOT] = false;
                    live_bot[(sb - lay.bots) / BSLOT] = false;
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }

                let mut entry_kind: u8 = 0; // 0 = fresh, 1 = after top phase, 2 = after bot phase
                loop {
                    if ra == rb {
                        st.equal_cuts += 1;
                        if ra == 1 {
                            st.width1_ties += 1;
                        }
                        if entry_kind == 0 {
                            st.fresh_ties += 1;
                            if skip_tie2_pair {
                                skip_tie2_pair = false;
                            } else if na == ts {
                                st.fresh_tie_lag1_top += 1;
                            } else if nb == bs {
                                st.fresh_tie_lag1_bot += 1;
                            } else {
                                let ra2 = rd32(base, na + 4) as u64;
                                let bs2 = rd_other(base, na);
                                let (_, ts2) = rd_bottom(bb, nb);
                                let rb2 = rd32(base, ts2 + 4) as u64;
                                if bs2 == nb {
                                    st.fresh_tie_next_close += 1;
                                } else if ra2 == rb2 {
                                    st.tie2_hits += 1;
                                    skip_tie2_pair = true;
                                } else {
                                    st.fresh_tie_next_strict += 1;
                                }
                            }
                        } else if entry_kind == 1 {
                            st.phase_exit_ties_top += 1;
                            skip_tie2_pair = false;
                        } else {
                            st.phase_exit_ties_bot += 1;
                            skip_tie2_pair = false;
                        }

                        if !in_streak {
                            in_streak = true;
                            st.tie_streaks += 1;
                            streak_step = 0;
                            streak_gen = streak_gen.wrapping_add(1);
                            if streak_gen == 0 {
                                surv_top_gen.fill(0);
                                surv_bot_gen.fill(0);
                                streak_gen = 1;
                            }
                        }
                        let fa_idx = (fa - lay.tops) / SLOT;
                        let fb_idx = (fb - lay.bots) / BSLOT;
                        let mut min_lag: Option<u32> = None;
                        if surv_top_gen[fa_idx] == streak_gen {
                            let lag = streak_step - surv_top_step[fa_idx];
                            st.streak_reuse_top += 1;
                            min_lag = Some(lag);
                        }
                        if surv_bot_gen[fb_idx] == streak_gen {
                            let lag = streak_step - surv_bot_step[fb_idx];
                            st.streak_reuse_bot += 1;
                            min_lag = Some(min_lag.map_or(lag, |m| m.min(lag)));
                        }
                        if let Some(lag) = min_lag {
                            let bucket = ((lag as usize).saturating_sub(1)).min(4);
                            st.streak_reuse_lag[bucket] += 1;
                        }
                        let ts_idx = (ts - lay.tops) / SLOT;
                        let bs_idx = (bs - lay.bots) / BSLOT;
                        surv_top_gen[ts_idx] = streak_gen;
                        surv_top_step[ts_idx] = streak_step;
                        surv_bot_gen[bs_idx] = streak_gen;
                        surv_bot_step[bs_idx] = streak_step;
                        streak_step += 1;

                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        live_top[fa_idx] = false;
                        live_bot[fb_idx] = false;
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        in_streak = false;
                        skip_tie2_pair = false;
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            audit_bot_k(s, FAR, &live_bot, &mut st.bot_phase_far);
                            audit_bot_k(s, NEAR, &live_bot, &mut st.bot_phase_near);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            entry_kind = 1;
                            continue;
                        }
                        audit_bot_k(s, FAR, &live_bot, &mut st.bot_phase_far);
                        audit_bot_k(s, NEAR, &live_bot, &mut st.bot_phase_near);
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
                            entry_kind = 1;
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
                            if next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                audit_bot_k(next_s, FAR, &live_bot, &mut st.bot_phase_far);
                                audit_bot_k(next_s, NEAR, &live_bot, &mut st.bot_phase_near);
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                entry_kind = 1;
                                break;
                            }
                            audit_bot_k(next_s, FAR, &live_bot, &mut st.bot_phase_far);
                            audit_bot_k(next_s, NEAR, &live_bot, &mut st.bot_phase_near);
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
                                entry_kind = 1;
                                break;
                            }
                        }
                    } else {
                        in_streak = false;
                        skip_tie2_pair = false;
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
                        if s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            audit_top_far(s, &live_top, &mut st.top_phase_far);
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            entry_kind = 2;
                            continue;
                        }
                        audit_top_far(s, &live_top, &mut st.top_phase_far);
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
                            entry_kind = 2;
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
                            if next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                audit_top_far(next_s, &live_top, &mut st.top_phase_far);
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                entry_kind = 2;
                                break;
                            }
                            audit_top_far(next_s, &live_top, &mut st.top_phase_far);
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
                                entry_kind = 2;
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

    /// Deliberately unguarded buggy 2-tie/3-tie variants used solely in constructive
    /// counterexample tests to prove every guard clause is load-bearing.
    #[cfg(test)]
    fn induce_unguarded_tie_bug<const BUG: u8>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        // BUG == 1: omits `na != ts` (lag-1 top re-entry)
        // BUG == 2: omits `nb != bs` (lag-1 bottom re-entry)
        // BUG == 3: naive 3-tie batch checking only adjacent lag-1 pairs
        //           (`fa2 != ts1 && fb2 != bs1 && fa3 != ts2 && fb3 != bs2`), omitting lag-2
        //           (`fa3 != ts1 && fb3 != bs1`).
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let mut iters = 0usize;
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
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
            'fresh: loop {
                iters += 1;
                if iters > budget * 4 + 64 {
                    return Err(Refusal::Budget);
                }
                let mut na = rd32(base, sa) as usize;
                let mut ra = rd32(base, sa + 4) as u64;
                let mut aw = rd64(base, sa + 8);
                let mut bs = rd_other(base, sa);
                let (mut nb, mut ts) = rd_bottom(bb, sb);
                let mut rb = rd32(base, ts + 4) as u64;
                let mut bw = rd64(base, ts + 8);
                let (mut fa, mut fb) = (sa, sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                if ra == rb {
                    let allow_pair2 = match BUG {
                        1 => nb != bs,
                        2 => na != ts,
                        _ => na != ts && nb != bs,
                    };
                    if allow_pair2 {
                        let fa2 = na;
                        let fb2 = nb;
                        let na2 = rd32(base, fa2) as usize;
                        let ra2 = rd32(base, fa2 + 4) as u64;
                        let aw2 = rd64(base, fa2 + 8);
                        let bs2 = rd_other(base, fa2);
                        let (nb2, ts2) = rd_bottom(bb, fb2);
                        let rb2 = rd32(base, ts2 + 4) as u64;
                        let bw2 = rd64(base, ts2 + 8);
                        if BUG == 3 && bs2 != fb2 && ra2 == rb2 && na2 != ts2 && nb2 != bs2 {
                            let fa3 = na2;
                            let fb3 = nb2;
                            let na3 = rd32(base, fa3) as usize;
                            let ra3 = rd32(base, fa3 + 4) as u64;
                            let aw3 = rd64(base, fa3 + 8);
                            let bs3 = rd_other(base, fa3);
                            let (nb3, ts3) = rd_bottom(bb, fb3);
                            let rb3 = rd32(base, ts3 + 4) as u64;
                            let bw3 = rd64(base, ts3 + 8);
                            if bs3 != fb3 && ra3 == rb3 {
                                // Buggy 3-tie batch: reads pair 3 before pair 1 commits,
                                // ignoring `fa3 == ts` or `fb3 == bs`!
                                let cw1 = make_word!(aw, bw);
                                let cw2 = make_word!(aw2, bw2);
                                let cw3 = make_word!(aw3, bw3);
                                wr64(base, ts + 8, cw1);
                                wr_other(base, ts, bs);
                                wr32(bb, bs + 4, ts as u32);
                                wr64(base, ts2 + 8, cw2);
                                wr_other(base, ts2, bs2);
                                wr32(bb, bs2 + 4, ts2 as u32);
                                wr64(base, ts3 + 8, cw3);
                                wr_other(base, ts3, bs3);
                                wr32(bb, bs3 + 4, ts3 as u32);
                                (sa, sb) = (na3, nb3);
                                continue 'fresh;
                            }
                        }
                        if BUG != 3 && bs2 != fb2 && ra2 == rb2 {
                            let cw1 = make_word!(aw, bw);
                            let cw2 = make_word!(aw2, bw2);
                            wr64(base, ts + 8, cw1);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            wr64(base, ts2 + 8, cw2);
                            wr_other(base, ts2, bs2);
                            wr32(bb, bs2 + 4, ts2 as u32);
                            (sa, sb) = (na2, nb2);
                            continue 'fresh;
                        }
                    }
                }
                loop {
                    let cw = make_word!(aw, bw);
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        let s = nb;
                        fb = s;
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                    } else {
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        let s = na;
                        fa = s;
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                    }
                }
            }
        }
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

/// Check if a BWT column is primitive (single full cycle of length `n`).
pub fn is_single_cycle(ll: &[u8]) -> bool {
    let n = ll.len();
    if n == 0 {
        return false;
    }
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
    let mut cur = lf[0] as usize;
    let mut len = 1usize;
    while cur != 0 {
        cur = lf[cur] as usize;
        len += 1;
    }
    len == n
}

/// Simulate the abstract right-end induction on the odd-`d` rotation family
/// (top = `0..d`, bottom = `2..d, 0, 1`, all widths 1) and return `(ties, lag1_reuses, dag_depth)`.
pub fn simulate_odd_rotation_family(d: usize) -> (usize, usize, usize) {
    assert!(d >= 3 && d % 2 == 1);
    let mut top: Vec<usize> = (0..d).collect();
    let mut bot: Vec<usize> = (2..d).chain(0..2).collect();
    let mut depth = vec![0usize; d];
    let mut ties = 0usize;
    let mut lag1 = 0usize;
    let mut prev_surv: Option<usize> = None;
    loop {
        let a = *top.last().unwrap();
        let z = *bot.last().unwrap();
        if a == z {
            return (ties, lag1, depth[a]);
        }
        if prev_surv == Some(a) || prev_surv == Some(z) {
            lag1 += 1;
        }
        ties += 1;
        top.pop();
        bot.pop();
        let new_depth = depth[a].max(depth[z]) + 1;
        // Survivor z takes a's position in bottom, keeps z's position in top.
        let pos_a_in_bot = bot.iter().position(|&x| x == a).unwrap();
        bot[pos_a_in_bot] = z;
        depth[z] = new_depth;
        prev_surv = Some(z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_column_all_arms(k0: &mut ProbeKernel, k1: &mut ProbeKernel, ll: &[u8], p: u32) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        let mut out0: Vec<u8> = want.iter().map(|b| !b).collect();
        k0.slots(n, &recs, p, n, &mut out0).unwrap();
        let (w0, l0, c0) = k0.induce_cells_control(n, &mut out0).unwrap();
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        k0.write_owned(w0, l0, n, &mut out0);
        assert_eq!(out0, want, "control failed on {ll:?} p={p}");

        type ArmFn = fn(&mut ProbeKernel, usize, &mut Vec<u8>) -> Result<(u32, u32, usize), Refusal>;
        let arms: [(&str, ArmFn); 11] = [
            ("splice_geo", ProbeKernel::induce_cells_splice_geo),
            ("splice_geo_no_ahead", ProbeKernel::induce_cells_splice_geo_no_ahead),
            ("splice_geo_fresh_ahead", ProbeKernel::induce_cells_splice_geo_fresh_ahead),
            ("splice_geo_word_ahead", ProbeKernel::induce_cells_splice_geo_word_ahead),
            ("splice_geo_ptr_ahead", ProbeKernel::induce_cells_splice_geo_ptr_ahead),
            ("splice_geo_tie_v", ProbeKernel::induce_cells_splice_geo_tie_v),
            ("splice_geo_tie2_zip", ProbeKernel::induce_cells_splice_geo_tie2_zip),
            ("splice_geo_tie2_zip_no_ahead", ProbeKernel::induce_cells_splice_geo_tie2_zip_no_ahead),
            ("splice_geo_tie2_zip_fresh_ahead", ProbeKernel::induce_cells_splice_geo_tie2_zip_fresh_ahead),
            ("splice_geo_fresh_ahead_tie_v", ProbeKernel::induce_cells_splice_geo_fresh_ahead_tie_v),
            ("splice_geo_ptr_ahead_tie_v", ProbeKernel::induce_cells_splice_geo_ptr_ahead_tie_v),
        ];

        let mut out1 = Vec::new();
        for (name, f) in arms {
            out1.clear();
            out1.extend(want.iter().map(|b| !b));
            k1.slots(n, &recs, p, n, &mut out1).unwrap();
            let (w1, l1, c1) = f(k1, n, &mut out1).unwrap();
            assert_eq!((w1, l1, c1), (w0, l0, c0), "{name} header mismatch on {ll:?} p={p}");
            assert_eq!(k1.rule_bytes(), rules0.as_slice(), "{name} rules mismatch on {ll:?} p={p}");
            assert_eq!(k1.arena_bytes(), arena0.as_slice(), "{name} arena mismatch on {ll:?} p={p}");
            k1.write_owned(w1, l1, n, &mut out1);
            assert_eq!(out1, want, "{name} bytes mismatch on {ll:?} p={p}");
        }
    }

    #[test]
    fn exhaustive_binary_through_10() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=10usize {
            for mask in 0..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    verify_column_all_arms(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18_434);
    }

    #[test]
    fn exhaustive_ternary_through_7() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=7usize {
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
        assert_eq!(cases, 21_324);
    }

    #[test]
    fn constructive_counterexamples_and_minimal_witnesses() {
        let mut k = ProbeKernel::default();
        let mut out = Vec::new();
        let mut found_bug1: Option<(Vec<u8>, u32, &'static str)> = None;
        let mut found_bug2: Option<(Vec<u8>, u32, &'static str)> = None;
        let mut found_bug3_any: Option<(Vec<u8>, u32, &'static str)> = None;
        let mut found_bug3_prim: Option<(Vec<u8>, u32, &'static str)> = None;

        let check_bug = |k: &mut ProbeKernel,
                         out: &mut Vec<u8>,
                         n: usize,
                         recs: &[u16],
                         p: u32,
                         want: &[u8],
                         bug: u8|
         -> Option<&'static str> {
            k.slots(n, recs, p, n, out).unwrap();
            let res = match bug {
                1 => k.induce_unguarded_tie_bug::<1>(n, out),
                2 => k.induce_unguarded_tie_bug::<2>(n, out),
                _ => k.induce_unguarded_tie_bug::<3>(n, out),
            };
            match res {
                Err(_) => Some("Budget/divergence"),
                Ok((w, l, _)) => {
                    k.write_owned(w, l, n, out);
                    if out.as_slice() != want {
                        Some("silent byte corruption")
                    } else {
                        None
                    }
                }
            }
        };

        for n in 2..=10usize {
            for mask in 0..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                let prim = is_single_cycle(&ll);
                for p in 0..n as u32 {
                    let want = lf_walk_oracle(&ll, p);
                    if found_bug1.is_none() && prim {
                        if let Some(mode) = check_bug(&mut k, &mut out, n, &recs, p, &want, 1) {
                            found_bug1 = Some((ll.clone(), p, mode));
                        }
                    }
                    if found_bug2.is_none() && prim {
                        if let Some(mode) = check_bug(&mut k, &mut out, n, &recs, p, &want, 2) {
                            found_bug2 = Some((ll.clone(), p, mode));
                        }
                    }
                    if found_bug3_any.is_none() || (prim && found_bug3_prim.is_none()) {
                        if let Some(mode) = check_bug(&mut k, &mut out, n, &recs, p, &want, 3) {
                            if found_bug3_any.is_none() {
                                found_bug3_any = Some((ll.clone(), p, mode));
                            }
                            if prim && found_bug3_prim.is_none() {
                                found_bug3_prim = Some((ll.clone(), p, mode));
                            }
                        }
                    }
                }
            }
            if found_bug1.is_some() && found_bug2.is_some() && found_bug3_prim.is_some() {
                break;
            }
        }

        let b1 = found_bug1.expect("expected minimal primitive lag-1 top witness");
        let b2 = found_bug2.expect("expected minimal primitive lag-1 bot witness");
        let b3a = found_bug3_any.expect("expected minimal lag-2 witness");
        let b3p = found_bug3_prim.expect("expected minimal primitive lag-2 witness");
        println!(
            "MINIMAL PRIMITIVE LAG-1 TOP WITNESS (omitting na!=ts): L={:?} p={} (n={}, word={:?}) -> {}",
            b1.0, b1.1, b1.0.len(), lf_walk_oracle(&b1.0, b1.1), b1.2
        );
        println!(
            "MINIMAL PRIMITIVE LAG-1 BOT WITNESS (omitting nb!=bs): L={:?} p={} (n={}, word={:?}) -> {}",
            b2.0, b2.1, b2.0.len(), lf_walk_oracle(&b2.0, b2.1), b2.2
        );
        println!(
            "MINIMAL ANY LAG-2 WITNESS (omitting lag-2 in 3-tie batch): L={:?} p={} (n={}, word={:?}) -> {}",
            b3a.0, b3a.1, b3a.0.len(), lf_walk_oracle(&b3a.0, b3a.1), b3a.2
        );
        println!(
            "MINIMAL PRIMITIVE LAG-2 WITNESS (omitting lag-2 in 3-tie batch): L={:?} p={} (n={}, word={:?}) -> {}",
            b3p.0, b3p.1, b3p.0.len(), lf_walk_oracle(&b3p.0, b3p.1), b3p.2
        );

        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        for (ll, p, _) in [&b1, &b2, &b3a, &b3p] {
            verify_column_all_arms(&mut k0, &mut k1, ll, *p);
        }
        // Compute exact BWT (L, p) of the primitive word `001001110` from 0920-chatgpt.md.
        let word_0920 = [0u8, 0, 1, 0, 0, 1, 1, 1, 0];
        let mut rots: Vec<(Vec<u8>, usize)> = (0..word_0920.len())
            .map(|i| {
                let mut r = Vec::with_capacity(word_0920.len());
                r.extend_from_slice(&word_0920[i..]);
                r.extend_from_slice(&word_0920[..i]);
                (r, i)
            })
            .collect();
        rots.sort();
        let l_0920: Vec<u8> = rots.iter().map(|(r, _)| *r.last().unwrap()).collect();
        let p_0920 = rots.iter().position(|(_, i)| *i == 0).unwrap() as u32;
        assert!(is_single_cycle(&l_0920), "BWT of 001001110 must be single-cycle");
        let recs = column_to_recs(&l_0920);
        verify_column_all_arms(&mut k0, &mut k1, &l_0920, p_0920);
        let want = lf_walk_oracle(&l_0920, p_0920);
        assert_eq!(want, word_0920);
        let mode = check_bug(&mut k, &mut out, 9, &recs, p_0920, &want, 3);
        let mut failed_0920 = 0usize;
        for p in 0..9u32 {
            verify_column_all_arms(&mut k0, &mut k1, &l_0920, p);
            let want_p = lf_walk_oracle(&l_0920, p);
            if check_bug(&mut k, &mut out, 9, &recs, p, &want_p, 3).is_some() {
                failed_0920 += 1;
            }
        }
        println!(
            "BWT(001001110): L={:?} p={} -> lag1-only 3-tie at p={}: {:?} (fails {}/9 primaries)",
            l_0920, p_0920, p_0920, mode, failed_0920
        );
        assert!(mode.is_some() || failed_0920 > 0);
    }

    #[test]
    fn odd_rotation_family_dag_depth() {
        for d in [3usize, 5, 7, 9, 11, 21] {
            let (ties, lag1, depth) = simulate_odd_rotation_family(d);
            assert_eq!(ties, d - 1, "d={d} should perform d-1 ties");
            assert_eq!(lag1, 1, "d={d} should have exactly 1 lag-1 survivor reuse");
            assert_eq!(depth, d.div_ceil(2), "d={d} should have join-DAG depth (d+1)/2");
        }
    }
}
