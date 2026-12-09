//! V4: 100%-leaf (zero in-loop `call` instructions) combinations and ablations on `#2946`
//! `induce_lazy_splice`:
//! - `lazy_v4_jt_only`: `#2946` `lazy_splice` with ONLY jump-threadable `read_top`/`read_bottom`
//!   (no `if s != 0` join) to isolate its standalone effect.
//! - `lazy_v4_leaf_clean`: jump-threadable readers + deduplicated phase-exit `read_bottom`/`read_top`
//!   (1 per direction instead of 2) + lockstep `tnew + SLOT > tend` + tie slot writes hoisted
//!   before `make_word!` (exact `#2946` `lz.peak` preserved).
//! - `lazy_v4_leaf_clean_v2`: `lazy_v4_leaf_clean` + packed `pool_new = tnew | (bnew << 32)`.
//! - `lazy_v4_leaf_tie_sl_ls`: `lazy_v4_leaf_clean` + zero-`take!` dead-slot reuse on `'fresh`
//!   `SL`/`LS` ties only (`(bs ^ fb) & ENTRY != 0`, adding zero extra `take!` expansions).
//! - `lazy_v4_leaf_tie_fresh`: `lazy_v4_leaf_clean` + all `'fresh` ties (`SS`/`SL`/`LS`/`LL`)
//!   conserved before a single shared tie `make_word!` block.
//! - `lazy_v4_leaf_tie_full`: `lazy_v4_leaf_clean` + both `'fresh` and phase-exit ties conserved
//!   before a single shared tie `make_word!` block.

use crate::base::{
    copy16, rd32, rd64, rd_bottom, rd_other, wr32, wr64, wr_other, Lazy, ProbeKernel, Refusal,
    BPAD, BSLOT, BYTES, GAP, LEN_BITS, MARK, ROW, SLOT, SMALL, TAG,
};

const M: u64 = 0xFFFF_FFFF;
const ENTRY: usize = 1 << 31;

impl ProbeKernel {
    /// Ablation V4.0 (`lazy_v4_jt_only`): `#2946` `lazy_splice` with ONLY jump-threadable
    /// `read_top`/`read_bottom` (no `if s != 0` join), preserving `lz.peak` identically.
    #[inline(never)]
    pub fn induce_lazy_v4_jt_only(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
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
        // SAFETY: Identical invariants to `induce_lazy_splice`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let tby_ptr = bb.add(tby);
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb): (u64, u64);
            let (mut aw, mut bw): (u64, u64);
            let mut bs: usize;
            let mut ts = 0usize;
            let mut fa = 0usize;
            let mut fb: usize;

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
            macro_rules! read_top_jt {
                ($s:expr, $settle:literal) => {{
                    let sa: usize = $s;
                    if sa == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *tby_ptr.add(ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            let s = (e ^ TAG) as usize;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            fa = s;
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
                    } else {
                        na = rd32(base, sa) as usize;
                        ra = rd32(base, sa + 4) as u64;
                        aw = rd64(base, sa + 8);
                        bs = rd_other(base, sa);
                        fa = sa;
                    }
                }};
            }
            macro_rules! read_bottom_jt {
                ($s:expr, $settle:literal) => {{
                    let sb: usize = $s;
                    if sb == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            let s = (e ^ TAG) as usize;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            fb = s;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = ((e >> LEN_BITS) & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    } else {
                        (nb, ts) = rd_bottom(bb, sb);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = sb;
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
                read_top_jt!(na, false);
                read_bottom_jt!(nb, false);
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
                            read_bottom_jt!(s, true);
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
                                read_bottom_jt!(next_s, true);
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
                            read_top_jt!(s, true);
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
                                read_top_jt!(next_s, true);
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

    /// V4a (`lazy_v4_leaf_clean`): 100%-leaf codegen/spill cleanup of `#2946` `lazy_splice`
    /// without tie-slot conservation (preserves `lz.peak` identically).
    #[inline(never)]
    pub fn induce_lazy_v4_leaf_clean(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v4_impl::<0, false, false>(budget, out)
    }

    /// V4b (`lazy_v4_leaf_clean_v2`): `lazy_v4_leaf_clean` + packed `pool_new` (`tnew | bnew<<32`)
    /// (preserves `lz.peak` identically).
    #[inline(never)]
    pub fn induce_lazy_v4_leaf_clean_v2(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v4_impl::<0, false, true>(budget, out)
    }

    /// V4c (`lazy_v4_leaf_tie_sl_ls`): `lazy_v4_leaf_clean` (`PACK_POOL = false`) + zero-`take!`
    /// dead-slot reuse on `'fresh` `SL`/`LS` ties ONLY (`(bs ^ fb) & ENTRY != 0`, adding ZERO
    /// extra `take!` copies).
    #[inline(never)]
    pub fn induce_lazy_v4_leaf_tie_sl_ls(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v4_impl::<1, false, false>(budget, out)
    }

    /// V4d (`lazy_v4_leaf_tie_fresh`): 100%-leaf + exact `'fresh` zero-churn tie-slot conservation
    /// (`SS`/`SL`/`LS`/`LL`) before a single shared tie `make_word!` block.
    #[inline(never)]
    pub fn induce_lazy_v4_leaf_tie_fresh(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v4_impl::<2, false, false>(budget, out)
    }

    /// V4e (`lazy_v4_leaf_tie_full`): 100%-leaf + BOTH `'fresh` AND phase-exit zero-churn tie-slot
    /// conservation before a single shared tie `make_word!` block.
    #[inline(never)]
    pub fn induce_lazy_v4_leaf_tie_full(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v4_impl::<2, true, false>(budget, out)
    }

    /// `TIE_MODE`: 0 = none (exact `#2946`), 1 = `'fresh` SL/LS only (zero extra `take!`),
    /// 2 = all `'fresh` ties (`SS`/`SL`/`LS`/`LL`).
    #[inline(always)]
    fn induce_lazy_v4_impl<const TIE_MODE: u8, const CONSERVE_EXIT: bool, const PACK_POOL: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        let tend = lay.ends[0];
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || tend != lay.tops + rr * SLOT
            || bend != lay.bots + rr * BSLOT
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: `tend - lay.tops == rr * SLOT` and `bend - lay.bots == rr * BSLOT`, and `tnew`
        // and `bnew` always advance in lockstep (`+SLOT` / `+BSLOT`), so `tnew + SLOT > tend` is
        // mathematically equivalent to `bnew + BSLOT > bend`. All other invariants match
        // `induce_lazy_splice` and `induce_lazy_tie_conserve`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let tby_ptr = bb.add(tby);
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let mut pool_new: u64 = (lay.tops as u64) | ((lay.bots as u64) << 32);
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb): (u64, u64);
            let (mut aw, mut bw): (u64, u64);
            let mut bs: usize;
            let mut ts = 0usize;
            let mut fa = 0usize;
            let mut fb: usize;

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else if PACK_POOL {
                        t = (pool_new & M) as usize;
                        if t + SLOT > tend {
                            return Err(Refusal::Invalid);
                        }
                        b = (pool_new >> 32) as usize;
                        pool_new += (SLOT as u64) | ((BSLOT as u64) << 32);
                    } else {
                        if tnew + SLOT > tend {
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
            macro_rules! make_word_body {
                ($a:expr, $b:expr) => {{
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
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    make_word_body!($a, $b)
                }};
            }
            macro_rules! read_top_jt {
                ($s:expr, $settle:expr) => {{
                    let sa: usize = $s;
                    if sa == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *tby_ptr.add(ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            let s = (e ^ TAG) as usize;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            fa = s;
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
                    } else {
                        na = rd32(base, sa) as usize;
                        ra = rd32(base, sa + 4) as u64;
                        aw = rd64(base, sa + 8);
                        bs = rd_other(base, sa);
                        fa = sa;
                    }
                }};
            }
            macro_rules! read_bottom_jt {
                ($s:expr, $settle:expr) => {{
                    let sb: usize = $s;
                    if sb == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            let s = (e ^ TAG) as usize;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            fb = s;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = ((e >> LEN_BITS) & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    } else {
                        (nb, ts) = rd_bottom(bb, sb);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = sb;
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
                read_top_jt!(na, false);
                read_bottom_jt!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        let final_tnew = if PACK_POOL {
                            (pool_new & M) as usize
                        } else {
                            tnew
                        };
                        self.lz.peak = (final_tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }

                let dst_ts: usize = 'tie: {
                    if TIE_MODE == 1 {
                        // Conserve ONLY `SL`/`LS` at `'fresh` (0 take!, 0 give!, zero extra `take!` copy).
                        if ra == rb && (bs ^ fb) & ENTRY != 0 {
                            if left == 0 {
                                return Err(Refusal::Budget);
                            }
                            left -= 1;
                            if bs & ENTRY == 0 {
                                let k_b = fb ^ ENTRY;
                                wr32(base, fa, 0);
                                wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                                break 'tie fa;
                            } else {
                                let k_a = bs ^ ENTRY;
                                wr32(bb, fb, 0);
                                wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                                break 'tie ts;
                            }
                        }
                    } else if TIE_MODE == 2 && ra == rb {
                        if left == 0 {
                            return Err(Refusal::Budget);
                        }
                        left -= 1;
                        if bs & ENTRY == 0 {
                            if fb & ENTRY == 0 {
                                wr_other(base, ts, bs);
                                wr32(bb, bs + 4, ts as u32);
                                give!(fa, fb);
                                break 'tie ts;
                            } else {
                                let k_b = fb ^ ENTRY;
                                wr32(base, fa, 0);
                                wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                                break 'tie fa;
                            }
                        } else if fb & ENTRY == 0 {
                            let k_a = bs ^ ENTRY;
                            wr32(bb, fb, 0);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                            break 'tie ts;
                        } else {
                            let k_a = bs ^ ENTRY;
                            let k_b = fb ^ ENTRY;
                            let (nt_s, nb_s) = take!();
                            wr32(base, nt_s, 0);
                            wr32(base, nt_s + 4, ra as u32);
                            wr_other(base, nt_s, nb_s);
                            wr64(bb, nb_s, (nt_s as u64) << 32);
                            wr32(bb, BPAD + 4 * k_a, TAG | nb_s as u32);
                            wr32(bb, BPAD + 4 * k_b, TAG | nt_s as u32);
                            break 'tie nt_s;
                        }
                    }
                    settle_top!();
                    settle_bottom!();
                    'strict: loop {
                        if ra == rb {
                            if left == 0 {
                                return Err(Refusal::Budget);
                            }
                            left -= 1;
                            if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
                                if fb & ENTRY != 0 {
                                    let k_b = fb ^ ENTRY;
                                    wr32(base, fa, 0);
                                    wr32(base, fa + 4, ra as u32);
                                    wr_other(base, fa, bs);
                                    wr32(bb, bs + 4, fa as u32);
                                    wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                                    break 'tie fa;
                                } else {
                                    let k_a = bs ^ ENTRY;
                                    wr32(base, ts + 4, ra as u32);
                                    wr_other(base, ts, fb);
                                    wr64(bb, fb, (ts as u64) << 32);
                                    wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                                    break 'tie ts;
                                }
                            } else {
                                wr32(base, ts + 4, ra as u32);
                                wr_other(base, ts, bs);
                                wr32(bb, bs + 4, ts as u32);
                                give!(fa, fb);
                                break 'tie ts;
                            }
                        }
                        if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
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

                            let exit_s: usize = 'top_exit: {
                                let s = nb;
                                if s != 0 && s != bs0 {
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
                                            break 'top_exit next_s;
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
                                            continue 'strict;
                                        }
                                    }
                                } else {
                                    wr32(bb, fb1, p_bs);
                                    wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                                    s
                                }
                            };
                            bs = fb1;
                            read_bottom_jt!(exit_s, !CONSERVE_EXIT);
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

                            let exit_s: usize = 'bot_exit: {
                                let s = na;
                                if s != 0 && s != ts0 {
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
                                            break 'bot_exit next_s;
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
                                            continue 'strict;
                                        }
                                    }
                                } else {
                                    wr32(base, fa1, q_ts);
                                    wr32(base, ts0, fa1 as u32);
                                    s
                                }
                            };
                            ts = fa1;
                            read_top_jt!(exit_s, !CONSERVE_EXIT);
                        }
                    }
                };
                let cw = make_word_body!(aw, bw);
                wr64(base, dst_ts + 8, cw);
            }
        }
    }
}
