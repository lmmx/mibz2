//! Exact Lazy Tie-Slot Conservation (`induce_lazy_tie_fresh` and `induce_lazy_tie_conserve`),
//! census of tie-settlement churn on W16 `LazyCells`, and constructive counterexamples to
//! weaker phase-exit store-elision invariants.

use crate::base::{
    copy16, rd32, rd64, rd_bottom, rd_other, wr32, wr64, wr_other, Lazy, ProbeKernel, Refusal,
    BPAD, BSLOT, BYTES, GAP, LEN_BITS, MARK, ROW, SLOT, SMALL, TAG,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct TieConservationCensus {
    pub letters: u64,
    pub cells: u64,
    pub ties_total: u64,
    /// Ties occurring at `'fresh` (both A and B whole, freshly popped)
    pub fresh_ties_ss: u64,
    pub fresh_ties_sl: u64,
    pub fresh_ties_ls: u64,
    pub fresh_ties_ll: u64,
    /// Ties ending a top-winner strict phase (`ra > rb` -> `ra == rb`)
    pub phase_top_exit_ties_ls: u64,
    pub phase_top_exit_ties_ll: u64,
    /// Top-winner phase-exit `LS` ties where `base[fa].ra != ra` or `other != bs` or `bb[bs].top != fa`
    pub phase_top_exit_stale_ls: u64,
    /// Ties ending a bottom-winner strict phase (`rb > ra` -> `ra == rb`)
    pub phase_bot_exit_ties_sl: u64,
    pub phase_bot_exit_ties_ll: u64,
    /// Bottom-winner phase-exit `SL` ties where `base[ts].ra != ra` or `other != fb` or `bb[fb].top != ts`
    pub phase_bot_exit_stale_sl: u64,
    /// Self-loops (`bs == fb`) closed at `'fresh`
    pub self_loops_entry: u64,
    pub self_loops_slot: u64,
    /// Pool operations in baseline `lazy_splice` vs `tie_fresh` vs `tie_conserve` (full)
    pub baseline_takes: u64,
    pub baseline_gives: u64,
    pub baseline_peak: u64,
    pub fresh_takes: u64,
    pub fresh_gives: u64,
    pub fresh_peak: u64,
    pub full_takes: u64,
    pub full_gives: u64,
    pub full_peak: u64,
}

impl ProbeKernel {
    /// Exact census of tie-settlement churn (`SS`/`SL`/`LS`/`LL`, `'fresh` vs phase-exit),
    /// stale phase-exit winner slots, and `take!`/`give!`/`lz.peak` counts.
    #[inline(never)]
    pub fn census_lazy_ties(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<TieConservationCensus, Refusal> {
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
        let mut st = TieConservationCensus {
            letters: rr as u64,
            ..Default::default()
        };

        // Track exact simulated pool occupancy & peak for baseline, tie_fresh, and tie_full
        // alongside the actual execution (using tie_full's exact slot conservation).
        let mut base_live: i64 = 0;
        let mut base_peak: i64 = 0;
        let mut fresh_live: i64 = 0;
        let mut fresh_peak: i64 = 0;

        // SAFETY: Same region, pool, and stream bounds as `induce_lazy_control`.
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
                    st.full_takes += 1;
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
                    st.full_gives += 1;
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
                    st.cells += 1;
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
                }};
            }
            macro_rules! read_bottom {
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
                            fb = ENTRY | kb;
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
                read_top!(na);
                read_bottom!(nb);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.full_peak = self.lz.peak as u64;
                        st.baseline_peak = base_peak as u64;
                        st.fresh_peak = fresh_peak as u64;
                        return Ok(st);
                    }
                    if bs & ENTRY == 0 {
                        st.self_loops_slot += 1;
                        st.baseline_gives += 1;
                        base_live -= 1;
                        st.fresh_gives += 1;
                        fresh_live -= 1;
                        give!(fa, fb);
                    } else {
                        st.self_loops_entry += 1;
                    }
                    continue 'fresh;
                }

                let a_entry = bs & ENTRY != 0;
                let b_entry = fb & ENTRY != 0;

                // Baseline settles both BEFORE tie check
                let settles_here = (a_entry as u64) + (b_entry as u64);
                st.baseline_takes += settles_here;
                base_live += settles_here as i64;
                if base_live > base_peak {
                    base_peak = base_live;
                }

                if ra == rb {
                    st.ties_total += 1;
                    st.baseline_gives += 1;
                    base_live -= 1;
                    let cw = make_word!(aw, bw);
                    match (a_entry, b_entry) {
                        (false, false) => {
                            st.fresh_ties_ll += 1;
                            st.fresh_gives += 1;
                            fresh_live -= 1;
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                        }
                        (true, false) => {
                            st.fresh_ties_sl += 1;
                            let k_a = bs ^ ENTRY;
                            wr64(base, ts + 8, cw);
                            wr32(bb, fb, 0);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        }
                        (false, true) => {
                            st.fresh_ties_ls += 1;
                            let k_b = fb ^ ENTRY;
                            wr32(base, fa, 0);
                            wr64(base, fa + 8, cw);
                            wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                        }
                        (true, true) => {
                            st.fresh_ties_ss += 1;
                            st.fresh_takes += 1;
                            fresh_live += 1;
                            if fresh_live > fresh_peak {
                                fresh_peak = fresh_live;
                            }
                            let k_a = bs ^ ENTRY;
                            let k_b = fb ^ ENTRY;
                            let (nt_s, nb_s) = take!();
                            wr32(base, nt_s, 0);
                            wr32(base, nt_s + 4, ra as u32);
                            wr64(base, nt_s + 8, cw);
                            wr_other(base, nt_s, nb_s);
                            wr64(bb, nb_s, (nt_s as u64) << 32);
                            wr32(bb, BPAD + 4 * k_a, TAG | nb_s as u32);
                            wr32(bb, BPAD + 4 * k_b, TAG | nt_s as u32);
                        }
                    }
                    continue 'fresh;
                }

                // Non-tie at 'fresh: fresh-only and full both settle now
                st.fresh_takes += settles_here;
                fresh_live += settles_here as i64;
                if fresh_live > fresh_peak {
                    fresh_peak = fresh_live;
                }
                settle_top!();
                settle_bottom!();

                // Track which direction produced the next step: 1 = top-winner, 2 = bot-winner
                let mut last_dir = 0u8;
                loop {
                    if ra == rb {
                        st.ties_total += 1;
                        st.baseline_gives += 1;
                        base_live -= 1;
                        st.fresh_gives += 1;
                        fresh_live -= 1;
                        let cw = make_word!(aw, bw);
                        if fb & ENTRY != 0 {
                            debug_assert_eq!(last_dir, 1);
                            st.phase_top_exit_ties_ls += 1;
                            let stale = rd32(base, fa + 4) as u64 != ra
                                || rd_other(base, fa) != bs
                                || rd32(bb, bs + 4) as usize != fa;
                            if stale {
                                st.phase_top_exit_stale_ls += 1;
                            }
                            let k_b = fb ^ ENTRY;
                            wr32(base, fa, 0);
                            wr32(base, fa + 4, ra as u32);
                            wr64(base, fa + 8, cw);
                            wr_other(base, fa, bs);
                            wr32(bb, bs + 4, fa as u32);
                            wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                        } else if bs & ENTRY != 0 {
                            debug_assert_eq!(last_dir, 2);
                            st.phase_bot_exit_ties_sl += 1;
                            let stale = rd32(base, ts + 4) as u64 != ra
                                || rd_other(base, ts) != fb
                                || rd32(bb, fb + 4) as usize != ts;
                            if stale {
                                st.phase_bot_exit_stale_sl += 1;
                            }
                            let k_a = bs ^ ENTRY;
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, fb);
                            wr64(bb, fb, (ts as u64) << 32);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        } else {
                            if last_dir == 1 {
                                st.phase_top_exit_ties_ll += 1;
                            } else {
                                st.phase_bot_exit_ties_ll += 1;
                            }
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                        }
                        continue 'fresh;
                    }
                    if (bs | fb) & ENTRY != 0 {
                        settle_top!();
                        settle_bottom!();
                    }
                    if ra > rb {
                        last_dir = 1;
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb);
                        if fb & ENTRY != 0 {
                            st.baseline_takes += 1;
                            base_live += 1;
                            if base_live > base_peak {
                                base_peak = base_live;
                            }
                            st.fresh_takes += 1;
                            fresh_live += 1;
                            if fresh_live > fresh_peak {
                                fresh_peak = fresh_live;
                            }
                        }
                    } else {
                        last_dir = 2;
                        let cw = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        read_top!(na);
                        if bs & ENTRY != 0 {
                            st.baseline_takes += 1;
                            base_live += 1;
                            if base_live > base_peak {
                                base_peak = base_live;
                            }
                            st.fresh_takes += 1;
                            fresh_live += 1;
                            if fresh_live > fresh_peak {
                                fresh_peak = fresh_live;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Arm 3a (`lazy_tie_fresh`): Unchanged `#2946` `induce_lazy_splice` plus exact zero-churn
    /// tie-slot conservation at `'fresh` ties ONLY (zero extra `ENTRY` checks inside the strict
    /// inner loop).
    #[inline(never)]
    pub fn induce_lazy_tie_fresh(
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
        // SAFETY: Identical memory and bounds invariants to `induce_lazy_splice`. On a `'fresh`
        // tie (`ra == rb`, `bs != fb`), both operands are whole, so dead-slot reuse (`fb` for `SL`,
        // `fa` for `LS`) preserves the slot bijection and `BPAD` tag invariants with zero extra
        // pool allocations.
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
                if ra == rb {
                    let cw = make_word!(aw, bw);
                    let a_entry = bs & ENTRY != 0;
                    let b_entry = fb & ENTRY != 0;
                    if !a_entry && !b_entry {
                        // LL ('fresh): base[ts].ra already == rb == ra
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                    } else if a_entry && !b_entry {
                        // SL ('fresh): reuse dead fb as bs; base[ts].{ra,other} & bb[fb].top already match
                        let k_a = bs ^ ENTRY;
                        wr64(base, ts + 8, cw);
                        wr32(bb, fb, 0);
                        wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                    } else if !a_entry {
                        // LS ('fresh): reuse dead fa as ts; base[fa].{ra,other} & bb[bs].top already match
                        let k_b = fb ^ ENTRY;
                        wr32(base, fa, 0);
                        wr64(base, fa + 8, cw);
                        wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                    } else {
                        // SS ('fresh): 1 take!(), 0 give!()
                        let k_a = bs ^ ENTRY;
                        let k_b = fb ^ ENTRY;
                        let (nt_s, nb_s) = take!();
                        wr32(base, nt_s, 0);
                        wr32(base, nt_s + 4, ra as u32);
                        wr64(base, nt_s + 8, cw);
                        wr_other(base, nt_s, nb_s);
                        wr64(bb, nb_s, (nt_s as u64) << 32);
                        wr32(bb, BPAD + 4 * k_a, TAG | nb_s as u32);
                        wr32(bb, BPAD + 4 * k_b, TAG | nt_s as u32);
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

    /// Arm 3b (`lazy_tie_conserve`): Exact zero-churn tie-slot conservation at BOTH `'fresh` ties
    /// AND phase-exit stream-born ties (`SL` and `LS`, updating stale winner `ra`/`other`/`top`).
    #[inline(never)]
    pub fn induce_lazy_tie_conserve(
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
        // SAFETY: Same invariants as `induce_lazy_tie_fresh`, plus phase-exit `LS`/`SL` dead-slot
        // reuse writes all stale winner fields (`ra`, `other`, `top`) before returning to `'fresh`.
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
                }};
            }
            macro_rules! read_bottom {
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
                            fb = ENTRY | kb;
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
                read_top!(na);
                read_bottom!(nb);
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
                if ra == rb {
                    let cw = make_word!(aw, bw);
                    let a_entry = bs & ENTRY != 0;
                    let b_entry = fb & ENTRY != 0;
                    if !a_entry && !b_entry {
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                    } else if a_entry && !b_entry {
                        let k_a = bs ^ ENTRY;
                        wr64(base, ts + 8, cw);
                        wr32(bb, fb, 0);
                        wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                    } else if !a_entry {
                        let k_b = fb ^ ENTRY;
                        wr32(base, fa, 0);
                        wr64(base, fa + 8, cw);
                        wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                    } else {
                        let k_a = bs ^ ENTRY;
                        let k_b = fb ^ ENTRY;
                        let (nt_s, nb_s) = take!();
                        wr32(base, nt_s, 0);
                        wr32(base, nt_s + 4, ra as u32);
                        wr64(base, nt_s + 8, cw);
                        wr_other(base, nt_s, nb_s);
                        wr64(bb, nb_s, (nt_s as u64) << 32);
                        wr32(bb, BPAD + 4 * k_a, TAG | nb_s as u32);
                        wr32(bb, BPAD + 4 * k_b, TAG | nt_s as u32);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        if (bs | fb) & ENTRY == 0 {
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                        } else if fb & ENTRY != 0 {
                            // Phase-exit LS tie: reuse A's dead fa as ts, writing stale winner fields
                            let k_b = fb ^ ENTRY;
                            wr32(base, fa, 0);
                            wr32(base, fa + 4, ra as u32);
                            wr64(base, fa + 8, cw);
                            wr_other(base, fa, bs);
                            wr32(bb, bs + 4, fa as u32);
                            wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                        } else {
                            // Phase-exit SL tie: reuse B's dead fb as bs, writing stale winner fields
                            let k_a = bs ^ ENTRY;
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, fb);
                            wr64(bb, fb, (ts as u64) << 32);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        }
                        continue 'fresh;
                    }
                    if (bs | fb) & ENTRY != 0 {
                        settle_top!();
                        settle_bottom!();
                    }
                    if ra > rb {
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
                            read_bottom!(s);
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
                                read_bottom!(next_s);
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
                            read_top!(s);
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
                                read_top!(next_s);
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

    /// Deliberately weaker variant for unit-test counterexamples: treats phase-exit `LS` (`MODE=1`)
    /// or phase-exit `SL` (`MODE=2`) ties identically to `'fresh` ties by omitting the stale winner
    /// slot updates (`ra`, `other`, `top`). Used solely to verify constructive failure witnesses.
    #[cfg(test)]
    pub(crate) fn induce_lazy_weaker_phase_exit<const MODE: u8>(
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
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Test-only counterexample runner over valid `slots_lazy` buffers.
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
                }};
            }
            macro_rules! read_bottom {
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
                            fb = ENTRY | kb;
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
                read_top!(na);
                read_bottom!(nb);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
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
                if ra == rb {
                    let cw = make_word!(aw, bw);
                    let a_entry = bs & ENTRY != 0;
                    let b_entry = fb & ENTRY != 0;
                    if !a_entry && !b_entry {
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                    } else if a_entry && !b_entry {
                        let k_a = bs ^ ENTRY;
                        wr64(base, ts + 8, cw);
                        wr32(bb, fb, 0);
                        wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                    } else if !a_entry {
                        let k_b = fb ^ ENTRY;
                        wr32(base, fa, 0);
                        wr64(base, fa + 8, cw);
                        wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                    } else {
                        let k_a = bs ^ ENTRY;
                        let k_b = fb ^ ENTRY;
                        let (nt_s, nb_s) = take!();
                        wr32(base, nt_s, 0);
                        wr32(base, nt_s + 4, ra as u32);
                        wr64(base, nt_s + 8, cw);
                        wr_other(base, nt_s, nb_s);
                        wr64(bb, nb_s, (nt_s as u64) << 32);
                        wr32(bb, BPAD + 4 * k_a, TAG | nb_s as u32);
                        wr32(bb, BPAD + 4 * k_b, TAG | nt_s as u32);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        if (bs | fb) & ENTRY == 0 {
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                        } else if fb & ENTRY != 0 {
                            let k_b = fb ^ ENTRY;
                            wr32(base, fa, 0);
                            if MODE != 1 {
                                wr32(base, fa + 4, ra as u32);
                                wr_other(base, fa, bs);
                                wr32(bb, bs + 4, fa as u32);
                            }
                            wr64(base, fa + 8, cw);
                            wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                        } else {
                            let k_a = bs ^ ENTRY;
                            if MODE != 2 {
                                wr32(base, ts + 4, ra as u32);
                                wr_other(base, ts, fb);
                                wr64(bb, fb, (ts as u64) << 32);
                            } else {
                                wr32(bb, fb, 0);
                            }
                            wr64(base, ts + 8, cw);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        }
                        continue 'fresh;
                    }
                    if (bs | fb) & ENTRY != 0 {
                        settle_top!();
                        settle_bottom!();
                    }
                    if ra > rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb);
                    } else {
                        let cw = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        read_top!(na);
                    }
                }
            }
        }
    }
}
