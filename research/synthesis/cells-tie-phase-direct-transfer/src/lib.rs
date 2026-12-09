#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone probe for exact tie-streak <-> hoisted-phase direct transfers,
//! loaded-width invariant V (`mem[ts+4] == rb`), and lazy deferred free-pool
//! chain splicing on top of the unchanged #2946 W16 Cells splice baselines
//! (`grothendieckian-synthesis--cells-tie-phase-direct-transfer`, pinned to `181d94677c`).
//!
//! Baselines (`induce_cells_splice_geo`, `induce_lazy_splice`, `slots`, `slots_lazy`,
//! `write_owned`, `write_cells`) are copied verbatim from
//! `research/synthesis/cells-phase-chain-splice/src/lib.rs` at `181d94677c`.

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

const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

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

/// Exact transition and invariant-V census on the unchanged #2946 eager splice baseline.
#[derive(Clone, Copy, Debug, Default)]
pub struct EagerTransitionCensus {
    pub letters: u64,
    pub cells: u64,
    pub ties: u64,
    pub top_cuts: u64,
    pub bot_cuts: u64,
    pub top_phases: u64,
    pub bot_phases: u64,
    pub top_phases_k1: u64,
    pub bot_phases_k1: u64,
    pub closures_mark: u64,
    pub closures_unmarked: u64,
    // Transition matrix between {Entry=0, Tie=1, TopPhase=2, BotPhase=3}
    // -> {Tie=0, TopPhase=1, BotPhase=2, ClosureMark=3, ClosureUnmarked=4}
    pub trans: [[u64; 5]; 4],
    // Phase exits split by normal vs alias break
    pub top_exit_normal_tie: u64,
    pub top_exit_normal_bot: u64,
    pub top_exit_alias_top: u64,
    pub top_exit_alias_tie: u64,
    pub top_exit_alias_bot: u64,
    pub bot_exit_normal_tie: u64,
    pub bot_exit_normal_top: u64,
    pub bot_exit_alias_bot: u64,
    pub bot_exit_alias_tie: u64,
    pub bot_exit_alias_top: u64,
    // Invariant V (`mem[ts+4] == rb`) live-memory verification
    pub tie_v_guaranteed: u64,
    pub tie_v_unguarded_bot_exit: u64,
    pub tie_v_actually_stale: u64,
    pub top_l1_v_guaranteed: u64,
    pub top_l1_v_actually_stale: u64,
    // Tie streaks and lag-1 survivor re-entry (`na == ts_prev` or `nb == bs_prev`)
    pub tie_streaks: u64,
    pub tie_max_streak: u64,
    pub tie_survivor_reentry_lag1: u64,
}

/// Exact transition, invariant-V, and pool-chain census on unchanged #2946 lazy splice baseline.
#[derive(Clone, Copy, Debug, Default)]
pub struct LazyTransitionCensus {
    pub letters: u64,
    pub cells: u64,
    pub ties_total: u64,
    pub ties_v_guaranteed: u64,
    pub ties_v_stale_bot_phase: u64,
    pub ties_v_stale_settle_bot: u64,
    pub ties_v_actually_stale: u64,
    pub top_phases: u64,
    pub bot_phases: u64,
    pub closures_mark: u64,
    pub closures_unmarked: u64,
    // Settled tie-loop exit reasons
    pub settled_tie_steps: u64,
    pub settled_tie_streaks: u64,
    pub settled_tie_pool_prev_saved: u64,
    pub settled_tie_exit_na0_tag: u64,
    pub settled_tie_exit_na0_stream: u64,
    pub settled_tie_exit_nb0_only: u64,
    pub settled_tie_exit_closure_mark: u64,
    pub settled_tie_exit_closure_unmarked: u64,
    pub settled_tie_exit_top: u64,
    pub settled_tie_exit_bot: u64,
    // Phase exits (normal settled, alias, stream)
    pub top_exit_normal_tie_v: u64,
    pub top_exit_normal_bot: u64,
    pub top_exit_alias: u64,
    pub top_exit_stream_tie_v: u64,
    pub top_exit_stream_tie_nov: u64,
    pub top_exit_stream_strict: u64,
    pub bot_exit_normal_tie: u64,
    pub bot_exit_normal_top: u64,
    pub bot_exit_alias: u64,
    pub bot_exit_stream: u64,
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

    /// Verbatim `slots` from `src/cells.rs` / #2946.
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

    /// Unchanged #2946 eager baseline: verbatim `induce_cells_splice_geo`.
    #[inline(never)]
    pub fn induce_cells_splice_geo(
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
        // SAFETY: Verbatim #2946 `induce_cells_splice_geo`.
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
            macro_rules! ahead_top_word_only {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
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
                            ahead_bottom!(s);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            continue;
                        }
                        ahead_bottom!(s);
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
                                ahead_bottom!(next_s);
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                break;
                            }
                            ahead_bottom!(next_s);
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
                            ahead!(s);
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            continue;
                        }
                        ahead_top_word_only!(s);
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
                                ahead!(next_s);
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                break;
                            }
                            ahead_top_word_only!(next_s);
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

    /// Eager candidate arm: two specialized loops (`TIE_LOOP` <-> hoisted `TOP_PHASE`/`BOT_PHASE`)
    /// joined by exact direct transfers + V-valid (`mem[ts+4] == rb`) width-store elision.
    /// Emits bit-for-bit identical arena bytes and rule records to `induce_cells_splice_geo`.
    #[inline(never)]
    pub fn induce_cells_direct_transfer(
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
        // SAFETY: Same bounds as `induce_cells_splice_geo`.
        // Invariant V (`rd32(base, ts + 4) as u64 == rb`) holds at `'fresh` entry, inside `TIE_LOOP`,
        // and on every `TOP_PHASE` exit (freshly loaded `cur_ts`/`next_ts`, or alias cell 1 whose
        // `ts + 4` was just written `rb`). It does NOT hold on any `BOT_PHASE` exit (`ts = fa1` is
        // a promised slot with stale width), so `BOT_PHASE -> tie` writes `wr32(base, ts + 4, ra)`
        // and `TOP_PHASE` loser 1 writes `wr32(base, ts + 4, rb)`.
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
            macro_rules! ahead_top_word_only {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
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
                ahead!(sa);
                ahead_bottom!(sb);
                if bs == fb {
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

                // Invariant on entry to `'settled`: bs != fb, and if `ra == rb` then V holds.
                'settled: loop {
                    if ra == rb {
                        // Tight V-valid tie loop: zero `ts+4` width stores!
                        loop {
                            debug_assert_eq!(rd32(base, ts + 4) as u64, rb);
                            let cw = make_word!(aw, bw);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            sa = na;
                            sb = nb;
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
                            if bs == fb {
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
                            if ra != rb {
                                break;
                            }
                        }
                    }

                    // Here `bs != fb` AND `ra != rb`: single branch directly selects the phase.
                    let mut top_wins = ra > rb;
                    loop {
                        if top_wins {
                            // TOP_PHASE (`ra > rb`)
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
                                ahead_bottom!(s);
                                (nb, ts) = rd_bottom(bb, s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                if ra == rb {
                                    continue 'settled;
                                }
                                top_wins = ra > rb;
                                continue;
                            }
                            ahead_bottom!(s);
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
                                // Normal exit: `ra <= rb` and V holds!
                                if ra == rb {
                                    continue 'settled;
                                }
                                top_wins = false;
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
                                    ahead_bottom!(next_s);
                                    (nb, ts) = rd_bottom(bb, next_s);
                                    rb = rd32(base, ts + 4) as u64;
                                    bw = rd64(base, ts + 8);
                                    if ra == rb {
                                        continue 'settled;
                                    }
                                    top_wins = ra > rb;
                                    break;
                                }
                                ahead_bottom!(next_s);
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
                                    // Normal exit: `ra <= rb` and V holds!
                                    if ra == rb {
                                        continue 'settled;
                                    }
                                    top_wins = false;
                                    break;
                                }
                            }
                        } else {
                            // BOT_PHASE (`rb > ra`)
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
                                ahead!(s);
                                na = rd32(base, s) as usize;
                                ra = rd32(base, s + 4) as u64;
                                aw = rd64(base, s + 8);
                                bs = rd_other(base, s);
                                if ra == rb {
                                    // V FAILS (`ts = fa1` stale): full tie write required!
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    (sa, sb) = (na, nb);
                                    continue 'fresh;
                                }
                                top_wins = ra > rb;
                                continue;
                            }
                            ahead_top_word_only!(s);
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
                                // Normal exit: `ra >= rb`, V FAILS!
                                if ra == rb {
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    (sa, sb) = (na, nb);
                                    continue 'fresh;
                                }
                                top_wins = true;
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
                                    ahead!(next_s);
                                    na = rd32(base, next_s) as usize;
                                    ra = rd32(base, next_s + 4) as u64;
                                    aw = rd64(base, next_s + 8);
                                    bs = rd_other(base, next_s);
                                    if ra == rb {
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        (sa, sb) = (na, nb);
                                        continue 'fresh;
                                    }
                                    top_wins = ra > rb;
                                    break;
                                }
                                ahead_top_word_only!(next_s);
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
                                    // Normal exit: `ra >= rb`, V FAILS!
                                    if ra == rb {
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        (sa, sb) = (na, nb);
                                        continue 'fresh;
                                    }
                                    top_wins = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Eager rescue arm (compact, zero-duplication): same exact direct-transfer + V-valid
    /// width-store elision as `induce_cells_direct_transfer`, sharing ONE `full_tie` block across
    /// all 4 `BOT_PHASE -> tie` exits (6 `make_word!` sites vs 9).
    #[inline(never)]
    pub fn induce_cells_compact_transfer(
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
        // SAFETY: Identical invariants to `induce_cells_direct_transfer`.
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
            macro_rules! ahead_top_word_only {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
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
                ahead!(sa);
                ahead_bottom!(sb);
                if bs == fb {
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

                'settled: loop {
                    if ra == rb {
                        loop {
                            debug_assert_eq!(rd32(base, ts + 4) as u64, rb);
                            let cw = make_word!(aw, bw);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            sa = na;
                            sb = nb;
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
                            if bs == fb {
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
                            if ra != rb {
                                break;
                            }
                        }
                    }

                    let mut top_wins = ra > rb;
                    'strict: loop {
                        if top_wins {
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
                                ahead_bottom!(s);
                                (nb, ts) = rd_bottom(bb, s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                if ra == rb {
                                    continue 'settled;
                                }
                                top_wins = ra > rb;
                                continue 'strict;
                            }
                            ahead_bottom!(s);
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
                                if ra == rb {
                                    continue 'settled;
                                }
                                top_wins = false;
                                continue 'strict;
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
                                    ahead_bottom!(next_s);
                                    (nb, ts) = rd_bottom(bb, next_s);
                                    rb = rd32(base, ts + 4) as u64;
                                    bw = rd64(base, ts + 8);
                                    if ra == rb {
                                        continue 'settled;
                                    }
                                    top_wins = ra > rb;
                                    continue 'strict;
                                }
                                ahead_bottom!(next_s);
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
                                    if ra == rb {
                                        continue 'settled;
                                    }
                                    top_wins = false;
                                    continue 'strict;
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
                            if s == ts0 {
                                wr32(base, fa1, q_ts);
                                wr32(base, ts0, fa1 as u32);
                                ts = fa1;
                                fa = s;
                                ahead!(s);
                                na = rd32(base, s) as usize;
                                ra = rd32(base, s + 4) as u64;
                                aw = rd64(base, s + 8);
                                bs = rd_other(base, s);
                                if ra == rb {
                                    break 'strict;
                                }
                                top_wins = ra > rb;
                                continue 'strict;
                            }
                            ahead_top_word_only!(s);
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
                                if ra == rb {
                                    break 'strict;
                                }
                                top_wins = true;
                                continue 'strict;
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
                                    ahead!(next_s);
                                    na = rd32(base, next_s) as usize;
                                    ra = rd32(base, next_s + 4) as u64;
                                    aw = rd64(base, next_s + 8);
                                    bs = rd_other(base, next_s);
                                    if ra == rb {
                                        break 'strict;
                                    }
                                    top_wins = ra > rb;
                                    continue 'strict;
                                }
                                ahead_top_word_only!(next_s);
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
                                    if ra == rb {
                                        break 'strict;
                                    }
                                    top_wins = true;
                                    continue 'strict;
                                }
                            }
                        }
                    }

                    // Single shared full tie write for all `BOT_PHASE -> tie` exits (V FAILS).
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
            }
        }
    }

    /// Verbatim `slots_lazy` from `src/cells_lazy.rs` / #2946.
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

    /// Unchanged #2946 lazy baseline: verbatim `induce_lazy_splice`.
    #[inline(never)]
    pub fn induce_lazy_splice(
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
        // SAFETY: Verbatim #2946 `induce_lazy_splice`.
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
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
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
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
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
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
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
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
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
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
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
                settle_top!();
                settle_bottom!();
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
                            read_bottom!(s, true);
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
                                read_bottom!(next_s, true);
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
                            read_top!(s, true);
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
                                read_top!(next_s, true);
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

    /// Lazy candidate arm 1 (ablation without deferred pool splice): dedicated settled tie loop
    /// with V-valid `ts+4` width-store elision and direct `TIE_LOOP <-> TOP_PHASE/BOT_PHASE`
    /// transfers, keeping scalar `give!(fa, fb)` per tie.
    #[inline(never)]
    pub fn induce_lazy_direct_transfer(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_direct_transfer_impl::<false>(budget, out)
    }

    /// Lazy candidate arm 2: `induce_lazy_direct_transfer` + 09:20Z deferred free-pool chain
    /// splicing (`m+1` vs `2m` pool stores across contiguous settled tie streaks where `na != 0`).
    #[inline(never)]
    pub fn induce_lazy_direct_transfer_pool(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_direct_transfer_impl::<true>(budget, out)
    }

    #[inline(always)]
    fn induce_lazy_direct_transfer_impl<const POOL_SPLICE: bool>(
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
        // SAFETY: Same bounds and pool invariants as `induce_lazy_splice`.
        // Invariant V (`rd32(base, ts + 4) as u64 == rb`) holds whenever the bottom operand came
        // from an existing settled slot (`nb != 0`, or `e & TAG != 0`, or `TOP_PHASE` alias cell 1),
        // and FAILS after `settle_bottom!()` or any `BOT_PHASE` exit (`ts = fa1`).
        // Deferred pool splicing (`POOL_SPLICE == true`) preserves the physical chain
        // `a_1.prev == a_2 -> ... -> a_m` across contiguous settled ties (`na != 0 && nb != 0`),
        // writing only `a_i + 4 = fb_i` per tie and closing `a_m.prev = free; free = a_1` before
        // any stream read (`na == 0 || nb == 0`), closure (`bs == fb`), or strict phase entry.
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
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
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
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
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
            // Returns `true` iff the bottom operand came from an already-settled slot (V holds).
            macro_rules! read_bottom_v {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    let mut v_holds = true;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            v_holds = false;
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                    v_holds
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }

            'fresh: loop {
                read_top!(na, false);
                let bot_v = read_bottom_v!(nb, false);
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
                settle_top!();
                settle_bottom!();
                if ra == rb && !bot_v {
                    // Bottom slot was freshly allocated by `settle_bottom!()`: V FAILS.
                    // Must write `ts + 4`; `nb` is already 0 so return to `'fresh`.
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    give!(fa, fb);
                    continue 'fresh;
                }

                // Invariant on entry to `'settled`: both operands are settled slots, `bs != fb`,
                // and if `ra == rb` then V (`mem[ts+4] == rb`) HOLDS.
                'settled: loop {
                    if ra == rb {
                        // Tight settled-tie loop: zero `ts+4` writes, zero stream/ENTRY checks
                        // while `na != 0 && nb != 0`, and optional deferred pool-chain splicing.
                        let first = fa;
                        let mut last;
                        loop {
                            debug_assert_eq!(rd32(base, ts + 4) as u64, rb);
                            let cw = make_word!(aw, bw);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            if POOL_SPLICE {
                                debug_assert_eq!(rd32(base, fa) as usize, na);
                                wr32(base, fa + 4, fb as u32);
                                last = fa;
                            } else {
                                give!(fa, fb);
                                last = 0;
                            }
                            if na == 0 || nb == 0 {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                continue 'fresh;
                            }
                            // Both next fronts are already settled slots!
                            fa = na;
                            na = rd32(base, fa) as usize;
                            ra = rd32(base, fa + 4) as u64;
                            aw = rd64(base, fa + 8);
                            bs = rd_other(base, fa);
                            fb = nb;
                            (nb, ts) = rd_bottom(bb, fb);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            if bs == fb {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                if aw as u32 & MARK != 0 {
                                    if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                        return Err(Refusal::Invalid);
                                    }
                                    self.arena_end = top;
                                    self.rule_end = rp;
                                    self.lz.peak = (tnew - lay.tops) / SLOT;
                                    return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                                }
                                give!(fa, fb);
                                continue 'fresh;
                            }
                            if ra != rb {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                break;
                            }
                        }
                    }

                    // Here `bs != fb` AND `ra != rb`: single branch directly selects the phase.
                    let mut top_wins = ra > rb;
                    loop {
                        if top_wins {
                            // TOP_PHASE (`ra > rb`)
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
                                let v_ok = read_bottom_v!(s, true);
                                if ra == rb {
                                    if v_ok {
                                        continue 'settled;
                                    }
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                top_wins = ra > rb;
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
                                if ra == rb {
                                    continue 'settled;
                                }
                                top_wins = false;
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
                                    let v_ok = read_bottom_v!(next_s, true);
                                    if ra == rb {
                                        if v_ok {
                                            continue 'settled;
                                        }
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    top_wins = ra > rb;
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
                                    if ra == rb {
                                        continue 'settled;
                                    }
                                    top_wins = false;
                                    break;
                                }
                            }
                        } else {
                            // BOT_PHASE (`rb > ra`)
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
                                read_top!(s, true);
                                if ra == rb {
                                    // V FAILS (`ts = fa1` stale): full tie write required!
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                top_wins = ra > rb;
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
                                if ra == rb {
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                top_wins = true;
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
                                    read_top!(next_s, true);
                                    if ra == rb {
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    top_wins = ra > rb;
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
                                    if ra == rb {
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    top_wins = true;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Lazy rescue arm 1 (compact, zero-duplication): shares ONE `full_tie` block across all
    /// V-stale tie entries (`settle_bottom!()`, `TOP_PHASE` stream `!v_ok`, and all 4 `BOT_PHASE`
    /// exits), cutting `make_word!` sites from 12 down to 6 (only 1 more than baseline's 5).
    #[inline(never)]
    pub fn induce_lazy_compact_transfer(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_compact_transfer_impl::<false>(budget, out)
    }

    /// Lazy rescue arm 2 (compact + 09:20Z deferred free-pool chain splice).
    #[inline(never)]
    pub fn induce_lazy_compact_transfer_pool(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_compact_transfer_impl::<true>(budget, out)
    }

    #[inline(always)]
    fn induce_lazy_compact_transfer_impl<const POOL_SPLICE: bool>(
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
        // SAFETY: Identical invariants to `induce_lazy_direct_transfer_impl`.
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
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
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
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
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
            macro_rules! read_bottom_v {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    let mut v_holds = true;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            v_holds = false;
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                    v_holds
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }

            'fresh: loop {
                read_top!(na, false);
                let bot_v = read_bottom_v!(nb, false);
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
                settle_top!();
                settle_bottom!();

                // Single shared entry/exit structure: any V-stale tie breaks out of `'settled`
                // directly to the ONE shared `full_tie` block at the bottom of `'fresh`!
                let mut v_known = bot_v;
                'settled: loop {
                    if ra == rb {
                        if !v_known {
                            break 'settled;
                        }
                        let first = fa;
                        let mut last;
                        loop {
                            debug_assert_eq!(rd32(base, ts + 4) as u64, rb);
                            let cw = make_word!(aw, bw);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            if POOL_SPLICE {
                                wr32(base, fa + 4, fb as u32);
                                last = fa;
                            } else {
                                give!(fa, fb);
                                last = 0;
                            }
                            if na == 0 || nb == 0 {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                continue 'fresh;
                            }
                            fa = na;
                            na = rd32(base, fa) as usize;
                            ra = rd32(base, fa + 4) as u64;
                            aw = rd64(base, fa + 8);
                            bs = rd_other(base, fa);
                            fb = nb;
                            (nb, ts) = rd_bottom(bb, fb);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            if bs == fb {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                if aw as u32 & MARK != 0 {
                                    if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                        return Err(Refusal::Invalid);
                                    }
                                    self.arena_end = top;
                                    self.rule_end = rp;
                                    self.lz.peak = (tnew - lay.tops) / SLOT;
                                    return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                                }
                                give!(fa, fb);
                                continue 'fresh;
                            }
                            if ra != rb {
                                if POOL_SPLICE {
                                    wr32(base, last, free as u32);
                                    free = first;
                                }
                                break;
                            }
                        }
                    }

                    let mut top_wins = ra > rb;
                    'strict: loop {
                        if top_wins {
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
                                let v_ok = read_bottom_v!(s, true);
                                if ra == rb {
                                    if v_ok {
                                        v_known = true;
                                        continue 'settled;
                                    }
                                    break 'settled;
                                }
                                top_wins = ra > rb;
                                continue 'strict;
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
                                if ra == rb {
                                    v_known = true;
                                    continue 'settled;
                                }
                                top_wins = false;
                                continue 'strict;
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
                                    let v_ok = read_bottom_v!(next_s, true);
                                    if ra == rb {
                                        if v_ok {
                                            v_known = true;
                                            continue 'settled;
                                        }
                                        break 'settled;
                                    }
                                    top_wins = ra > rb;
                                    continue 'strict;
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
                                    if ra == rb {
                                        v_known = true;
                                        continue 'settled;
                                    }
                                    top_wins = false;
                                    continue 'strict;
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
                                read_top!(s, true);
                                if ra == rb {
                                    break 'settled;
                                }
                                top_wins = ra > rb;
                                continue 'strict;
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
                                if ra == rb {
                                    break 'settled;
                                }
                                top_wins = true;
                                continue 'strict;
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
                                    read_top!(next_s, true);
                                    if ra == rb {
                                        break 'settled;
                                    }
                                    top_wins = ra > rb;
                                    continue 'strict;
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
                                    if ra == rb {
                                        break 'settled;
                                    }
                                    top_wins = true;
                                    continue 'strict;
                                }
                            }
                        }
                    }
                }

                // ONE shared full tie handler for all V-stale entries (`settle_bottom!()`,
                // `TOP_PHASE` stream `!v_ok`, and all `BOT_PHASE -> tie` exits).
                let cw = make_word!(aw, bw);
                wr32(base, ts + 4, ra as u32);
                wr64(base, ts + 8, cw);
                wr_other(base, ts, bs);
                wr32(bb, bs + 4, ts as u32);
                give!(fa, fb);
                continue 'fresh;
            }
        }
    }

    /// Exact eager transition and invariant-V census on the unchanged #2946 splice baseline.
    #[inline(never)]
    pub fn census_eager_transitions(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<EagerTransitionCensus, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let mut st = EagerTransitionCensus {
            letters: rr as u64,
            ..Default::default()
        };
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same bounds as `induce_cells_splice_geo`.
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
            // Prev state: 0 = Entry/AfterUnmarkedClosure, 1 = Tie, 2 = TopPhase, 3 = BotPhase
            let mut prev_state = 0usize;
            let mut cur_tie_streak = 0u64;
            let mut prev_tie_ts = usize::MAX;
            let mut prev_tie_bs = usize::MAX;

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

                if bs == sb {
                    if cur_tie_streak > 0 {
                        st.tie_streaks += 1;
                        st.tie_max_streak = st.tie_max_streak.max(cur_tie_streak);
                        cur_tie_streak = 0;
                    }
                    if aw as u32 & MARK != 0 {
                        st.closures_mark += 1;
                        st.trans[prev_state][3] += 1;
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        st.cells = cells as u64;
                        return Ok(st);
                    }
                    st.closures_unmarked += 1;
                    st.trans[prev_state][4] += 1;
                    prev_state = 0;
                    prev_tie_ts = usize::MAX;
                    prev_tie_bs = usize::MAX;
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        st.ties += 1;
                        st.trans[prev_state][0] += 1;
                        if prev_state == 1 && (fa == prev_tie_ts || fb == prev_tie_bs) {
                            st.tie_survivor_reentry_lag1 += 1;
                        }
                        let mem_w = rd32(base, ts + 4) as u64;
                        if prev_state == 3 {
                            st.tie_v_unguarded_bot_exit += 1;
                            if mem_w != rb {
                                st.tie_v_actually_stale += 1;
                            }
                        } else {
                            st.tie_v_guaranteed += 1;
                            assert_eq!(
                                mem_w, rb,
                                "invariant V violated on eager tie from state {prev_state}"
                            );
                        }
                        cur_tie_streak += 1;
                        prev_tie_ts = ts;
                        prev_tie_bs = bs;
                        prev_state = 1;

                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        if cur_tie_streak > 0 {
                            st.tie_streaks += 1;
                            st.tie_max_streak = st.tie_max_streak.max(cur_tie_streak);
                            cur_tie_streak = 0;
                        }
                        st.top_phases += 1;
                        st.trans[prev_state][1] += 1;
                        let mem_w = rd32(base, ts + 4) as u64;
                        if prev_state == 3 {
                            if mem_w != rb {
                                st.top_l1_v_actually_stale += 1;
                            }
                        } else {
                            st.top_l1_v_guaranteed += 1;
                            assert_eq!(
                                mem_w, rb,
                                "invariant V violated on top loser 1 from state {prev_state}"
                            );
                        }

                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        st.top_cuts += 1;
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        let alias_exit;
                        if s == bs0 {
                            st.top_phases_k1 += 1;
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            alias_exit = true;
                        } else {
                            let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                            let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                            let mut cur_bw = rd64(base, cur_ts + 8);
                            if ra <= cur_rb {
                                st.top_phases_k1 += 1;
                                wr32(bb, fb1, p_bs);
                                wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                                bs = fb1;
                                fb = s;
                                nb = cur_nb;
                                ts = cur_ts;
                                rb = cur_rb;
                                bw = cur_bw;
                                alias_exit = false;
                            } else {
                                wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                                wr32(bb, fb1, p_bs);
                                let mut cur_fb = s;
                                loop {
                                    let cw = make_word!(aw, cur_bw);
                                    st.top_cuts += 1;
                                    wr64(base, cur_ts + 8, cw);
                                    ra -= cur_rb;
                                    let next_s = cur_nb;
                                    if next_s == bs0 {
                                        wr32(bb, cur_fb, fb1 as u32);
                                        bs = fb1;
                                        fb = next_s;
                                        (nb, ts) = rd_bottom(bb, next_s);
                                        rb = rd32(base, ts + 4) as u64;
                                        bw = rd64(base, ts + 8);
                                        alias_exit = true;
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
                                        alias_exit = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if alias_exit {
                            if ra > rb {
                                st.top_exit_alias_top += 1;
                            } else if ra == rb {
                                st.top_exit_alias_tie += 1;
                            } else {
                                st.top_exit_alias_bot += 1;
                            }
                        } else if ra == rb {
                            st.top_exit_normal_tie += 1;
                        } else {
                            assert!(ra < rb);
                            st.top_exit_normal_bot += 1;
                        }
                        prev_state = 2;
                    } else {
                        if cur_tie_streak > 0 {
                            st.tie_streaks += 1;
                            st.tie_max_streak = st.tie_max_streak.max(cur_tie_streak);
                            cur_tie_streak = 0;
                        }
                        st.bot_phases += 1;
                        st.trans[prev_state][2] += 1;

                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        st.bot_cuts += 1;
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        let alias_exit;
                        if s == ts0 {
                            st.bot_phases_k1 += 1;
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            alias_exit = true;
                        } else {
                            let mut cur_na = rd32(base, s) as usize;
                            let mut cur_ra = rd32(base, s + 4) as u64;
                            let mut cur_aw = rd64(base, s + 8);
                            if rb <= cur_ra {
                                st.bot_phases_k1 += 1;
                                wr32(base, fa1, q_ts);
                                wr32(base, ts0, fa1 as u32);
                                ts = fa1;
                                fa = s;
                                na = cur_na;
                                ra = cur_ra;
                                aw = cur_aw;
                                bs = rd_other(base, s);
                                alias_exit = false;
                            } else {
                                wr32(base, ts0, s as u32);
                                wr32(base, fa1, q_ts);
                                let mut cur_fa = s;
                                loop {
                                    let cw = make_word!(cur_aw, bw);
                                    st.bot_cuts += 1;
                                    wr64(base, cur_fa + 8, cw);
                                    rb -= cur_ra;
                                    let next_s = cur_na;
                                    if next_s == ts0 {
                                        wr32(base, cur_fa, fa1 as u32);
                                        ts = fa1;
                                        fa = next_s;
                                        na = rd32(base, next_s) as usize;
                                        ra = rd32(base, next_s + 4) as u64;
                                        aw = rd64(base, next_s + 8);
                                        bs = rd_other(base, next_s);
                                        alias_exit = true;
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
                                        alias_exit = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if alias_exit {
                            if rb > ra {
                                st.bot_exit_alias_bot += 1;
                            } else if ra == rb {
                                st.bot_exit_alias_tie += 1;
                            } else {
                                st.bot_exit_alias_top += 1;
                            }
                        } else if ra == rb {
                            st.bot_exit_normal_tie += 1;
                        } else {
                            assert!(ra > rb);
                            st.bot_exit_normal_top += 1;
                        }
                        prev_state = 3;
                    }
                }
            }
        }
    }

    /// Exact lazy transition, invariant-V, and pool-chain census on unchanged #2946 lazy splice.
    #[inline(never)]
    pub fn census_lazy_transitions(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<LazyTransitionCensus, Refusal> {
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
        let mut st = LazyTransitionCensus {
            letters: rr as u64,
            ..Default::default()
        };
        // SAFETY: Same bounds as `induce_lazy_direct_transfer_pool`.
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
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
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
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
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
            macro_rules! read_bottom_v {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    let mut v_holds = true;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            v_holds = false;
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                    v_holds
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }

            'fresh: loop {
                read_top!(na, false);
                let bot_v = read_bottom_v!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        st.closures_mark += 1;
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.cells = (budget - left) as u64;
                        return Ok(st);
                    }
                    st.closures_unmarked += 1;
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                if ra == rb && !bot_v {
                    st.ties_total += 1;
                    st.ties_v_stale_settle_bot += 1;
                    if rd32(base, ts + 4) as u64 != rb {
                        st.ties_v_actually_stale += 1;
                    }
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    give!(fa, fb);
                    continue 'fresh;
                }

                'settled: loop {
                    if ra == rb {
                        st.settled_tie_streaks += 1;
                        let first = fa;
                        let mut last;
                        let mut streak_len = 0u64;
                        loop {
                            st.ties_total += 1;
                            st.ties_v_guaranteed += 1;
                            st.settled_tie_steps += 1;
                            streak_len += 1;
                            assert_eq!(rd32(base, ts + 4) as u64, rb, "lazy V invariant broken");
                            let cw = make_word!(aw, bw);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            wr32(base, fa + 4, fb as u32);
                            last = fa;
                            if na == 0 || nb == 0 {
                                st.settled_tie_pool_prev_saved += streak_len - 1;
                                if na == 0 {
                                    // Peek whether the next top stream entry is TAG-bridged or raw.
                                    if ti > 0 {
                                        let c = *bb.add(tby + ti - 1) as usize;
                                        let k = *nt.get_unchecked(c) as usize;
                                        let e = rd32(bb, BPAD + 4 * k);
                                        if e & TAG != 0 {
                                            st.settled_tie_exit_na0_tag += 1;
                                        } else {
                                            st.settled_tie_exit_na0_stream += 1;
                                        }
                                    }
                                } else {
                                    st.settled_tie_exit_nb0_only += 1;
                                }
                                wr32(base, last, free as u32);
                                free = first;
                                continue 'fresh;
                            }
                            fa = na;
                            na = rd32(base, fa) as usize;
                            ra = rd32(base, fa + 4) as u64;
                            aw = rd64(base, fa + 8);
                            bs = rd_other(base, fa);
                            fb = nb;
                            (nb, ts) = rd_bottom(bb, fb);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            if bs == fb {
                                st.settled_tie_pool_prev_saved += streak_len - 1;
                                wr32(base, last, free as u32);
                                free = first;
                                if aw as u32 & MARK != 0 {
                                    st.closures_mark += 1;
                                    st.settled_tie_exit_closure_mark += 1;
                                    if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                        return Err(Refusal::Invalid);
                                    }
                                    self.arena_end = top;
                                    self.rule_end = rp;
                                    self.lz.peak = (tnew - lay.tops) / SLOT;
                                    st.cells = (budget - left) as u64;
                                    return Ok(st);
                                }
                                st.closures_unmarked += 1;
                                st.settled_tie_exit_closure_unmarked += 1;
                                give!(fa, fb);
                                continue 'fresh;
                            }
                            if ra != rb {
                                st.settled_tie_pool_prev_saved += streak_len - 1;
                                if ra > rb {
                                    st.settled_tie_exit_top += 1;
                                } else {
                                    st.settled_tie_exit_bot += 1;
                                }
                                wr32(base, last, free as u32);
                                free = first;
                                break;
                            }
                        }
                    }

                    let mut top_wins = ra > rb;
                    loop {
                        if top_wins {
                            st.top_phases += 1;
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
                                let is_alias = s == bs0;
                                wr32(bb, fb1, p_bs);
                                wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                                bs = fb1;
                                let v_ok = read_bottom_v!(s, true);
                                if is_alias {
                                    st.top_exit_alias += 1;
                                } else if ra == rb {
                                    if v_ok {
                                        st.top_exit_stream_tie_v += 1;
                                    } else {
                                        st.top_exit_stream_tie_nov += 1;
                                    }
                                } else {
                                    st.top_exit_stream_strict += 1;
                                }
                                if ra == rb {
                                    if v_ok {
                                        continue 'settled;
                                    }
                                    st.ties_total += 1;
                                    st.ties_v_stale_settle_bot += 1;
                                    if rd32(base, ts + 4) as u64 != rb {
                                        st.ties_v_actually_stale += 1;
                                    }
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                top_wins = ra > rb;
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
                                if ra == rb {
                                    st.top_exit_normal_tie_v += 1;
                                    continue 'settled;
                                }
                                st.top_exit_normal_bot += 1;
                                top_wins = false;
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
                                    let is_alias = next_s == bs0;
                                    wr32(bb, cur_fb, fb1 as u32);
                                    bs = fb1;
                                    let v_ok = read_bottom_v!(next_s, true);
                                    if is_alias {
                                        st.top_exit_alias += 1;
                                    } else if ra == rb {
                                        if v_ok {
                                            st.top_exit_stream_tie_v += 1;
                                        } else {
                                            st.top_exit_stream_tie_nov += 1;
                                        }
                                    } else {
                                        st.top_exit_stream_strict += 1;
                                    }
                                    if ra == rb {
                                        if v_ok {
                                            continue 'settled;
                                        }
                                        st.ties_total += 1;
                                        st.ties_v_stale_settle_bot += 1;
                                        if rd32(base, ts + 4) as u64 != rb {
                                            st.ties_v_actually_stale += 1;
                                        }
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    top_wins = ra > rb;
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
                                    if ra == rb {
                                        st.top_exit_normal_tie_v += 1;
                                        continue 'settled;
                                    }
                                    st.top_exit_normal_bot += 1;
                                    top_wins = false;
                                    break;
                                }
                            }
                        } else {
                            st.bot_phases += 1;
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
                                if s == ts0 {
                                    st.bot_exit_alias += 1;
                                } else {
                                    st.bot_exit_stream += 1;
                                }
                                wr32(base, fa1, q_ts);
                                wr32(base, ts0, fa1 as u32);
                                ts = fa1;
                                read_top!(s, true);
                                if ra == rb {
                                    st.ties_total += 1;
                                    st.ties_v_stale_bot_phase += 1;
                                    if rd32(base, ts + 4) as u64 != rb {
                                        st.ties_v_actually_stale += 1;
                                    }
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                top_wins = ra > rb;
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
                                if ra == rb {
                                    st.bot_exit_normal_tie += 1;
                                    st.ties_total += 1;
                                    st.ties_v_stale_bot_phase += 1;
                                    if rd32(base, ts + 4) as u64 != rb {
                                        st.ties_v_actually_stale += 1;
                                    }
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                st.bot_exit_normal_top += 1;
                                top_wins = true;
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
                                    if next_s == ts0 {
                                        st.bot_exit_alias += 1;
                                    } else {
                                        st.bot_exit_stream += 1;
                                    }
                                    wr32(base, cur_fa, fa1 as u32);
                                    ts = fa1;
                                    read_top!(next_s, true);
                                    if ra == rb {
                                        st.ties_total += 1;
                                        st.ties_v_stale_bot_phase += 1;
                                        if rd32(base, ts + 4) as u64 != rb {
                                            st.ties_v_actually_stale += 1;
                                        }
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    top_wins = ra > rb;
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
                                    if ra == rb {
                                        st.bot_exit_normal_tie += 1;
                                        st.ties_total += 1;
                                        st.ties_v_stale_bot_phase += 1;
                                        if rd32(base, ts + 4) as u64 != rb {
                                            st.ties_v_actually_stale += 1;
                                        }
                                        let cw = make_word!(aw, bw);
                                        wr32(base, ts + 4, ra as u32);
                                        wr64(base, ts + 8, cw);
                                        wr_other(base, ts, bs);
                                        wr32(bb, bs + 4, ts as u32);
                                        give!(fa, fb);
                                        continue 'fresh;
                                    }
                                    st.bot_exit_normal_top += 1;
                                    top_wins = true;
                                    break;
                                }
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

    fn verify_column_three_way(k_base: &mut ProbeKernel, k_cand: &mut ProbeKernel, ll: &[u8], p: u32) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        // 1. Eager #2946 baseline vs eager_direct_transfer
        let mut out_eb: Vec<u8> = want.iter().map(|b| !b).collect();
        k_base.slots(n, &recs, p, n, &mut out_eb).unwrap();
        let (w0, l0, c0) = k_base.induce_cells_splice_geo(n, &mut out_eb).unwrap();
        let rules_eb = k_base.rule_bytes().to_vec();
        let arena_eb = k_base.arena_bytes().to_vec();
        k_base.write_owned(w0, l0, n, &mut out_eb);
        assert_eq!(out_eb, want, "eager_splice_base LF mismatch on {ll:?} p={p}");

        let mut out_ed: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots(n, &recs, p, n, &mut out_ed).unwrap();
        let (w1, l1, c1) = k_cand.induce_cells_direct_transfer(n, &mut out_ed).unwrap();
        assert_eq!((w1, l1, c1), (w0, l0, c0), "eager_direct_transfer header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_eb.as_slice(), "eager_direct_transfer rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_eb.as_slice(), "eager_direct_transfer arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w1, l1, n, &mut out_ed);
        assert_eq!(out_ed, want, "eager_direct_transfer bytes mismatch on {ll:?} p={p}");

        let mut out_ec: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots(n, &recs, p, n, &mut out_ec).unwrap();
        let (w1c, l1c, c1c) = k_cand.induce_cells_compact_transfer(n, &mut out_ec).unwrap();
        assert_eq!((w1c, l1c, c1c), (w0, l0, c0), "eager_compact_transfer header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_eb.as_slice(), "eager_compact_transfer rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_eb.as_slice(), "eager_compact_transfer arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w1c, l1c, n, &mut out_ec);
        assert_eq!(out_ec, want, "eager_compact_transfer bytes mismatch on {ll:?} p={p}");

        // 2. Lazy #2946 baseline vs lazy_direct_transfer / pool and compact variants
        let mut out_lb: Vec<u8> = want.iter().map(|b| !b).collect();
        k_base.slots_lazy(n, &recs, p, n, &mut out_lb).unwrap();
        let (w2, l2, c2) = k_base.induce_lazy_splice(n, &mut out_lb).unwrap();
        let rules_lb = k_base.rule_bytes().to_vec();
        let arena_lb = k_base.arena_bytes().to_vec();
        let peak_lb = k_base.lazy_peak();
        k_base.write_owned(w2, l2, n, &mut out_lb);
        assert_eq!(out_lb, want, "lazy_splice_base LF mismatch on {ll:?} p={p}");

        let mut out_ld: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots_lazy(n, &recs, p, n, &mut out_ld).unwrap();
        let (w3, l3, c3) = k_cand.induce_lazy_direct_transfer(n, &mut out_ld).unwrap();
        assert_eq!((w3, l3, c3), (w2, l2, c2), "lazy_direct_transfer header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.lazy_peak(), peak_lb, "lazy_direct_transfer peak mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "lazy_direct_transfer rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "lazy_direct_transfer arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w3, l3, n, &mut out_ld);
        assert_eq!(out_ld, want, "lazy_direct_transfer bytes mismatch on {ll:?} p={p}");

        let mut out_lp: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots_lazy(n, &recs, p, n, &mut out_lp).unwrap();
        let (w4, l4, c4) = k_cand.induce_lazy_direct_transfer_pool(n, &mut out_lp).unwrap();
        assert_eq!((w4, l4, c4), (w2, l2, c2), "lazy_direct_transfer_pool header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.lazy_peak(), peak_lb, "lazy_direct_transfer_pool peak mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "lazy_direct_transfer_pool rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "lazy_direct_transfer_pool arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w4, l4, n, &mut out_lp);
        assert_eq!(out_lp, want, "lazy_direct_transfer_pool bytes mismatch on {ll:?} p={p}");

        let mut out_lc: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots_lazy(n, &recs, p, n, &mut out_lc).unwrap();
        let (w5, l5, c5) = k_cand.induce_lazy_compact_transfer(n, &mut out_lc).unwrap();
        assert_eq!((w5, l5, c5), (w2, l2, c2), "lazy_compact_transfer header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.lazy_peak(), peak_lb, "lazy_compact_transfer peak mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "lazy_compact_transfer rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "lazy_compact_transfer arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w5, l5, n, &mut out_lc);
        assert_eq!(out_lc, want, "lazy_compact_transfer bytes mismatch on {ll:?} p={p}");

        let mut out_lcp: Vec<u8> = want.iter().map(|b| !b).collect();
        k_cand.slots_lazy(n, &recs, p, n, &mut out_lcp).unwrap();
        let (w6, l6, c6) = k_cand.induce_lazy_compact_transfer_pool(n, &mut out_lcp).unwrap();
        assert_eq!((w6, l6, c6), (w2, l2, c2), "lazy_compact_transfer_pool header mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.lazy_peak(), peak_lb, "lazy_compact_transfer_pool peak mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "lazy_compact_transfer_pool rules mismatch on {ll:?} p={p}");
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "lazy_compact_transfer_pool arena mismatch on {ll:?} p={p}");
        k_cand.write_owned(w6, l6, n, &mut out_lcp);
        assert_eq!(out_lcp, want, "lazy_compact_transfer_pool bytes mismatch on {ll:?} p={p}");

        // 3. Also assert live invariant-V census checks pass on every column!
        let mut out_c = Vec::new();
        k_base.slots(n, &recs, p, n, &mut out_c).unwrap();
        let ce = k_base.census_eager_transitions(n, &mut out_c).unwrap();
        assert_eq!(ce.cells, c0 as u64);
        k_base.slots_lazy(n, &recs, p, n, &mut out_c).unwrap();
        let cl = k_base.census_lazy_transitions(n, &mut out_c).unwrap();
        assert_eq!(cl.cells, c2 as u64);
    }

    #[test]
    fn exhaustive_binary_through_10() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=10 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    verify_column_three_way(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18434);
    }

    #[test]
    fn exhaustive_ternary_through_7() {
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
                    verify_column_three_way(&mut k0, &mut k1, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 21324);
    }

    /// Deliberately weaker eager kernel that omits `wr32(base, ts + 4, ra)` on ALL ties
    /// (including `BOT_PHASE -> tie` where `ts = fa1` is a stale promised slot).
    unsafe fn induce_eager_buggy_omit_v_on_bot_tie(
        k: &mut ProbeKernel,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = k.letters;
        let lay = k.lay;
        let base = k.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Test-only reproduction of omitting `ts+4` write on `BOT_PHASE -> tie`.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            'fresh: loop {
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
                        k.arena_end = top;
                        k.rule_end = rp;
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
                        copy16(base.add(top + la.min(16) as usize), base.add((bw >> 32) as usize));
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        // BUG: omits `wr32(base, ts + 4, ra as u32)` even after `rb > ra`!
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
                        fb = nb;
                        (nb, ts) = rd_bottom(bb, fb);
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
                        fa = na;
                        na = rd32(base, fa) as usize;
                        ra = rd32(base, fa + 4) as u64;
                        aw = rd64(base, fa + 8);
                        bs = rd_other(base, fa);
                    }
                }
            }
        }
    }

    /// Deliberately weaker lazy kernel that omits `wr32(base, ts + 4, ra)` even when `ts` was
    /// freshly allocated by `settle_bottom!()`.
    unsafe fn induce_lazy_buggy_omit_v_on_settle_bot(
        k: &mut ProbeKernel,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = k.letters;
        let lay = k.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = k.lz;
        let tend = lay.ends[0];
        let base = k.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Test-only reproduction of omitting `ts+4` write after `settle_bottom!()`.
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
            'fresh: loop {
                let mut s = na;
                if s == 0 {
                    if ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    ti -= 1;
                    let c = *bb.add(tby + ti) as usize;
                    let idx = *nt.get_unchecked(c) as usize;
                    *nt.get_unchecked_mut(c) = (idx as u32).wrapping_sub(1);
                    let e = rd32(bb, BPAD + 4 * idx);
                    if e & TAG != 0 {
                        s = (e ^ TAG) as usize;
                    } else {
                        na = 0;
                        ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                        aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        bs = ENTRY | idx;
                    }
                }
                if s != 0 {
                    na = rd32(base, s) as usize;
                    ra = rd32(base, s + 4) as u64;
                    aw = rd64(base, s + 8);
                    bs = rd_other(base, s);
                    fa = s;
                }
                let mut sb = nb;
                if sb == 0 {
                    if kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    kb -= 1;
                    let e = rd32(bb, BPAD + 4 * kb);
                    if e & TAG != 0 {
                        sb = (e ^ TAG) as usize;
                    } else {
                        nb = 0;
                        rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let c = (e >> LEN_BITS & 255) as u64;
                        bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                        fb = ENTRY | kb;
                    }
                }
                if sb != 0 {
                    (nb, ts) = rd_bottom(bb, sb);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = sb;
                }
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        k.arena_end = top;
                        k.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    let idx = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * idx, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let idx = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * idx, TAG | ts as u32);
                }
                loop {
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(base.add(top + la.min(16) as usize), base.add((bw >> 32) as usize));
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        // BUG: omits `wr32(base, ts + 4, ra as u32)` even after `settle_bottom!()`!
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        let mut sb2 = nb;
                        if sb2 == 0 {
                            if kb == 0 {
                                return Err(Refusal::Invalid);
                            }
                            kb -= 1;
                            let e = rd32(bb, BPAD + 4 * kb);
                            if e & TAG != 0 {
                                sb2 = (e ^ TAG) as usize;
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
                        if sb2 != 0 {
                            (nb, ts) = rd_bottom(bb, sb2);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            fb = sb2;
                        }
                    } else {
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        let mut s2 = na;
                        if s2 == 0 {
                            if ti == 0 {
                                return Err(Refusal::Invalid);
                            }
                            ti -= 1;
                            let c = *bb.add(tby + ti) as usize;
                            let idx = *nt.get_unchecked(c) as usize;
                            *nt.get_unchecked_mut(c) = (idx as u32).wrapping_sub(1);
                            let e = rd32(bb, BPAD + 4 * idx);
                            if e & TAG != 0 {
                                s2 = (e ^ TAG) as usize;
                            } else {
                                na = 0;
                                ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                                aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * idx, TAG | bs as u32);
                            }
                        }
                        if s2 != 0 {
                            na = rd32(base, s2) as usize;
                            ra = rd32(base, s2 + 4) as u64;
                            aw = rd64(base, s2 + 8);
                            bs = rd_other(base, s2);
                            fa = s2;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn constructive_counterexamples_and_minimal_witnesses() {
        let mut k = ProbeKernel::default();
        let mut out = Vec::new();

        // 1. Minimal witness where BOT_PHASE -> tie violates invariant V (`mem[ts+4] != rb`)
        //    AND omitting `wr32(base, ts + 4, ra)` corrupts output!
        //    Search smallest binary column with `tie_v_actually_stale > 0` and buggy failure.
        let mut w1_found = None;
        'search1: for n in 2..=8 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    k.slots(n, &recs, p, n, &mut out).unwrap();
                    let st = k.census_eager_transitions(n, &mut out).unwrap();
                    if st.tie_v_actually_stale > 0 {
                        let want = lf_walk_oracle(&ll, p);
                        k.slots(n, &recs, p, n, &mut out).unwrap();
                        // SAFETY: `slots` initialized regions for `n`.
                        let res = unsafe { induce_eager_buggy_omit_v_on_bot_tie(&mut k, n, &mut out) };
                        let failed = match res {
                            Err(_) => true,
                            Ok((w, l, _)) => {
                                k.write_owned(w, l, n, &mut out);
                                out != want
                            }
                        };
                        if failed {
                            w1_found = Some((ll, p, st.tie_v_actually_stale));
                            break 'search1;
                        }
                    }
                }
            }
        }
        let (w1_ll, w1_p, w1_cnt) = w1_found.expect("must find minimal BOT_PHASE->tie V failure witness");
        eprintln!(
            "Counterexample 1 (BOT_PHASE->tie V failure): ll={w1_ll:?} p={w1_p} stale={w1_cnt}"
        );
        assert!(w1_ll.len() <= 7);

        // 2. Minimal witness where lazy `settle_bottom!()` -> tie violates V and omitting `ts+4` corrupts output!
        let mut w2_found = None;
        'search2: for n in 2..=8 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
                    let st = k.census_lazy_transitions(n, &mut out).unwrap();
                    if st.ties_v_stale_settle_bot > 0 {
                        let want = lf_walk_oracle(&ll, p);
                        k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
                        // SAFETY: `slots_lazy` initialized regions for `n`.
                        let res = unsafe { induce_lazy_buggy_omit_v_on_settle_bot(&mut k, n, &mut out) };
                        let failed = match res {
                            Err(_) => true,
                            Ok((w, l, _)) => {
                                k.write_owned(w, l, n, &mut out);
                                out != want
                            }
                        };
                        if failed {
                            w2_found = Some((ll, p, st.ties_v_stale_settle_bot));
                            break 'search2;
                        }
                    }
                }
            }
        }
        let (w2_ll, w2_p, w2_cnt) = w2_found.expect("must find minimal settle_bottom->tie V failure witness");
        eprintln!(
            "Counterexample 2 (lazy settle_bottom->tie V failure): ll={w2_ll:?} p={w2_p} count={w2_cnt}"
        );
        assert!(w2_ll.len() <= 5);

        // 3. Minimal witness where a tie streak exits on an UNMARKED multi-cycle closure (`bs == fb`, `MARK == 0`)!
        let mut w3_found = None;
        'search3: for n in 2..=8 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    k.slots(n, &recs, p, n, &mut out).unwrap();
                    let st = k.census_eager_transitions(n, &mut out).unwrap();
                    if st.trans[1][4] > 0 {
                        // Tie -> ClosureUnmarked!
                        w3_found = Some((ll, p, st.trans[1][4]));
                        break 'search3;
                    }
                }
            }
        }
        let (w3_ll, w3_p, w3_cnt) = w3_found.expect("must find minimal Tie->UnmarkedClosure witness");
        eprintln!(
            "Counterexample 3 (Tie->UnmarkedClosure): ll={w3_ll:?} p={w3_p} count={w3_cnt}"
        );

        // 4. Minimal alias-exit repeating same strict direction (`nb == bs0` / `na == ts0`).
        let ll_top_alias = vec![1, 0, 0, 0, 0, 0];
        let recs_ta = column_to_recs(&ll_top_alias);
        k.slots(6, &recs_ta, 0, 6, &mut out).unwrap();
        let st_ta = k.census_eager_transitions(6, &mut out).unwrap();
        assert_eq!(st_ta.top_exit_alias_top, 3, "top alias repeats top-winner: {st_ta:?}");
        assert_eq!(st_ta.top_exit_alias_tie, 1, "final top alias ties: {st_ta:?}");

        let ll_bot_alias = vec![1, 1, 1, 1, 1, 0];
        let recs_ba = column_to_recs(&ll_bot_alias);
        k.slots(6, &recs_ba, 5, 6, &mut out).unwrap();
        let st_ba = k.census_eager_transitions(6, &mut out).unwrap();
        assert_eq!(st_ba.bot_exit_alias_bot, 3, "bot alias repeats bot-winner: {st_ba:?}");
        assert_eq!(st_ba.bot_exit_alias_tie, 1, "final bot alias ties: {st_ba:?}");

        // 5. Minimal witness where a settled tie streak hits `na == 0` yet next top entry is TAG-bridged!
        let mut w5_found = None;
        'search5: for n in 3..=10 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
                    let st = k.census_lazy_transitions(n, &mut out).unwrap();
                    if st.settled_tie_exit_na0_tag > 0 {
                        w5_found = Some((ll, p, st.settled_tie_exit_na0_tag));
                        break 'search5;
                    }
                }
            }
        }
        let (w5_ll, w5_p, w5_cnt) = w5_found.expect("must find minimal lazy na==0 TAG-bridge witness");
        eprintln!(
            "Counterexample 5 (lazy na==0 TAG-bridge pool break): ll={w5_ll:?} p={w5_p} count={w5_cnt}"
        );

        // 6. Minimal witness with lag-1 tie survivor re-entry inside a streak, verified exact on all 5 arms.
        let mut w6_found = None;
        'search6: for n in 3..=9 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                let recs = column_to_recs(&ll);
                for p in 0..n as u32 {
                    k.slots(n, &recs, p, n, &mut out).unwrap();
                    let st = k.census_eager_transitions(n, &mut out).unwrap();
                    if st.tie_survivor_reentry_lag1 > 0 {
                        let mut k2 = ProbeKernel::default();
                        verify_column_three_way(&mut k, &mut k2, &ll, p);
                        w6_found = Some((ll, p, st.tie_survivor_reentry_lag1));
                        break 'search6;
                    }
                }
            }
        }
        let (w6_ll, w6_p, w6_cnt) = w6_found.expect("must find minimal lag-1 tie survivor re-entry witness");
        eprintln!(
            "Witness 6 (lag-1 tie survivor re-entry, exact across all arms): ll={w6_ll:?} p={w6_p} count={w6_cnt}"
        );
    }
}
