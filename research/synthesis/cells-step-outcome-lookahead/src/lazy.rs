//! Lazy W16 Cells splice baseline (`#2946`) and T96 lookahead / branchless arms.

use crate::{
    copy16, rd128, rd32, rd64, rd_bottom, rd_other, wr128, wr32, wr64, wr_other, BPAD, BSLOT,
    BYTES, GAP, LEN_BITS, Lazy, MARK, ProbeKernel, ROW, Refusal, SLOT, SMALL, TAG,
};
use core::hint::select_unpredictable as sel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LazyArm {
    SpliceBase,
    LookaheadExit,
    BranchlessWord,
    BranchlessTag,
    BranchlessFresh,
    LookaheadTag,
    LookaheadFresh,
}

impl LazyArm {
    pub const ALL: &'static [LazyArm] = &[
        LazyArm::SpliceBase,
        LazyArm::LookaheadExit,
        LazyArm::BranchlessWord,
        LazyArm::BranchlessTag,
        LazyArm::BranchlessFresh,
        LazyArm::LookaheadTag,
        LazyArm::LookaheadFresh,
    ];

    pub const CANDIDATES: &'static [LazyArm] = &[
        LazyArm::LookaheadExit,
        LazyArm::BranchlessWord,
        LazyArm::BranchlessTag,
        LazyArm::BranchlessFresh,
        LazyArm::LookaheadTag,
        LazyArm::LookaheadFresh,
    ];

    pub fn name(self) -> &'static str {
        match self {
            LazyArm::SpliceBase => "lazy_splice_base",
            LazyArm::LookaheadExit => "lazy_lookahead_exit",
            LazyArm::BranchlessWord => "lazy_branchless_word",
            LazyArm::BranchlessTag => "lazy_branchless_tag",
            LazyArm::BranchlessFresh => "lazy_branchless_fresh",
            LazyArm::LookaheadTag => "lazy_lookahead_tag",
            LazyArm::LookaheadFresh => "lazy_lookahead_fresh",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.name() == s)
    }
}

impl ProbeKernel {
    pub fn run_lazy(
        &mut self,
        arm: LazyArm,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        match arm {
            LazyArm::SpliceBase => self.induce_lazy_splice_base(budget, out),
            LazyArm::LookaheadExit => self.induce_lazy_lookahead_exit(budget, out),
            LazyArm::BranchlessWord => self.induce_lazy_branchless_word(budget, out),
            LazyArm::BranchlessTag => self.induce_lazy_branchless_tag(budget, out),
            LazyArm::BranchlessFresh => self.induce_lazy_branchless_fresh(budget, out),
            LazyArm::LookaheadTag => self.induce_lazy_lookahead_tag(budget, out),
            LazyArm::LookaheadFresh => self.induce_lazy_lookahead_fresh(budget, out),
        }
    }

    /// Baseline: Verbatim standalone `#2946` `induce_lazy_splice` (zero wrapper drift).
    #[inline(never)]
    pub fn induce_lazy_splice_base(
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
        // SAFETY: Verbatim `#2946::induce_lazy_splice`.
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

    /// Arm L2 (`lazy_branchless_word`): Unchanged `#2946` lazy splice + branchless `make_word!`.
    #[inline(never)]
    pub fn induce_lazy_branchless_word(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        // MODE: 0 = standard fresh, 1 = branchless TAG only, 2 = branchless s==0 + TAG
        self.induce_lazy_splice_var::<true, 0>(budget, out)
    }

    /// Arm L3 (`lazy_branchless_tag`): Unchanged `#2946` lazy splice + `select_unpredictable`
    /// on `e & TAG != 0` in `'fresh` `read_top!`/`read_bottom!` (eliminates the #1 measured `Bcm`
    /// test, 26.48%+0.81% = 27.29% of all `lazy_splice` `Bcm`, with zero wasted stream reads when
    /// `s != 0` and bit-for-bit identical `lz.peak`).
    #[inline(never)]
    pub fn induce_lazy_branchless_tag(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_var::<false, 1>(budget, out)
    }

    /// Arm L4 (`lazy_branchless_fresh`): Unchanged `#2946` lazy splice + `select_unpredictable`
    /// on BOTH `s == 0` AND `e & TAG != 0` at `'fresh` (attacks 41.95% of all `lazy_splice` `Bcm`).
    #[inline(never)]
    pub fn induce_lazy_branchless_fresh(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_var::<false, 2>(budget, out)
    }

    /// Arm L1 (`lazy_lookahead_exit`): Phase-exit direct dispatch + zero-load self-alias handling.
    #[inline(never)]
    pub fn induce_lazy_lookahead_exit(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_lookahead_var::<0>(budget, out)
    }

    /// Arm L5 (`lazy_lookahead_tag`): `LookaheadExit` + `BranchlessTag` (`select_unpredictable`).
    #[inline(never)]
    pub fn induce_lazy_lookahead_tag(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_lookahead_var::<1>(budget, out)
    }

    /// Arm L6 (`lazy_lookahead_fresh`): `LookaheadExit` + `BranchlessFresh` (`select_unpredictable`).
    #[inline(never)]
    pub fn induce_lazy_lookahead_fresh(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_lookahead_var::<2>(budget, out)
    }

    #[inline(always)]
    fn induce_lazy_splice_var<const BL_WORD: bool, const FRESH_MODE: u8>(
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
        // SAFETY: Same bounds and pool invariants as `induce_lazy_splice_base`. `base[0..20]` and
        // `bb[0..8]` are strictly zero-initialized in `slots_lazy`, so speculative dummy reads at
        // offset 0 are in-bounds, L1-hot, and return 0 with zero side effects.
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
                    if BL_WORD {
                        let va = rd128(base.add(($a >> 32) as usize));
                        let vb = rd128(base.add(($b >> 32) as usize));
                        wr128(base.add(top), va);
                        wr128(base.add(top + la.min(16) as usize), vb);
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                        let word = sel(small, top, rp);
                        top += sel(small, len as usize, 0);
                        rp += sel(small, 0, 16);
                        len | (word as u64) << 32
                    } else {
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
                    }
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
            macro_rules! read_fresh_tag_bl {
                () => {{
                    // Top: keep `s == 0` branched (86.6% taken), make `e & TAG != 0` forced cmov!
                    let s = na;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        let tagged = (e & TAG) != 0;
                        let st = sel(tagged, (e ^ TAG) as usize, 0);
                        na = rd32(base, st) as usize;
                        ra = sel(
                            tagged,
                            rd32(base, st + 4) as u64,
                            (e & ((1 << LEN_BITS) - 1)) as u64,
                        );
                        aw = sel(
                            tagged,
                            rd64(base, st + 8),
                            first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1),
                        );
                        bs = sel(tagged, rd_other(base, st), ENTRY | k);
                        fa = st;
                    } else {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                    // Bottom: keep `s == 0` branched, make `e & TAG != 0` forced cmov!
                    let s = nb;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        let tagged = (e & TAG) != 0;
                        let sb = sel(tagged, (e ^ TAG) as usize, 0);
                        let (s_nb, s_ts) = rd_bottom(bb, sb);
                        nb = s_nb;
                        ts = s_ts;
                        rb = sel(
                            tagged,
                            rd32(base, s_ts + 4) as u64,
                            (e & ((1 << LEN_BITS) - 1)) as u64,
                        );
                        let c = (e >> LEN_BITS & 255) as u64;
                        bw = sel(
                            tagged,
                            rd64(base, s_ts + 8),
                            first1 + (c << 32) + (((e & ROW) as u64) << 1),
                        );
                        fb = sel(tagged, sb, ENTRY | kb);
                    } else {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! read_fresh_full_bl {
                () => {{
                    // Top: forced cmov across BOTH `s == 0` and `e & TAG != 0`.
                    let s_t = na;
                    let from_t = s_t == 0;
                    if from_t && ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    let ti_safe = ti.saturating_sub(1);
                    ti -= from_t as usize;
                    let c_t = *bb.add(tby + ti_safe) as usize;
                    let k_t = *nt.get_unchecked(c_t) as usize;
                    *nt.get_unchecked_mut(c_t) = (k_t as u32).wrapping_sub(from_t as u32);
                    let e_t = rd32(bb, BPAD + 4 * k_t.min(rr - 1));
                    let tag_t = (e_t & TAG) != 0;
                    let st_stream = sel(tag_t, (e_t ^ TAG) as usize, 0);
                    let st_eff = sel(from_t, st_stream, s_t);
                    let use_t = st_eff != 0;
                    na = rd32(base, st_eff) as usize;
                    ra = sel(
                        use_t,
                        rd32(base, st_eff + 4) as u64,
                        (e_t & ((1 << LEN_BITS) - 1)) as u64,
                    );
                    aw = sel(
                        use_t,
                        rd64(base, st_eff + 8),
                        first1 + ((c_t as u64) << 32) + (((e_t & ROW) as u64) << 1),
                    );
                    bs = sel(use_t, rd_other(base, st_eff), ENTRY | k_t);
                    fa = st_eff;

                    // Bottom: forced cmov across BOTH `s == 0` and `e & TAG != 0`.
                    let s_b = nb;
                    let from_b = s_b == 0;
                    if from_b && kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    let kb_safe = kb.saturating_sub(1);
                    kb -= from_b as usize;
                    let e_b = rd32(bb, BPAD + 4 * kb_safe);
                    let tag_b = (e_b & TAG) != 0;
                    let sb_stream = sel(tag_b, (e_b ^ TAG) as usize, 0);
                    let sb_eff = sel(from_b, sb_stream, s_b);
                    let use_b = sb_eff != 0;
                    let (s_nb, s_ts) = rd_bottom(bb, sb_eff);
                    nb = s_nb;
                    ts = s_ts;
                    rb = sel(
                        use_b,
                        rd32(base, s_ts + 4) as u64,
                        (e_b & ((1 << LEN_BITS) - 1)) as u64,
                    );
                    let c_b = (e_b >> LEN_BITS & 255) as u64;
                    bw = sel(
                        use_b,
                        rd64(base, s_ts + 8),
                        first1 + (c_b << 32) + (((e_b & ROW) as u64) << 1),
                    );
                    fb = sel(use_b, sb_eff, ENTRY | kb);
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
                if FRESH_MODE == 1 {
                    read_fresh_tag_bl!();
                } else if FRESH_MODE == 2 {
                    read_fresh_full_bl!();
                } else {
                    read_top!(na, false);
                    read_bottom!(nb, false);
                }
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

    #[inline(always)]
    fn induce_lazy_lookahead_var<const FRESH_MODE: u8>(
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
        // SAFETY: Same bounds and pool invariants as `induce_lazy_splice_var`.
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
            macro_rules! read_fresh_tag_bl {
                () => {{
                    let s = na;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        let tagged = (e & TAG) != 0;
                        let st = sel(tagged, (e ^ TAG) as usize, 0);
                        na = rd32(base, st) as usize;
                        ra = sel(
                            tagged,
                            rd32(base, st + 4) as u64,
                            (e & ((1 << LEN_BITS) - 1)) as u64,
                        );
                        aw = sel(
                            tagged,
                            rd64(base, st + 8),
                            first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1),
                        );
                        bs = sel(tagged, rd_other(base, st), ENTRY | k);
                        fa = st;
                    } else {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                    let s = nb;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        let tagged = (e & TAG) != 0;
                        let sb = sel(tagged, (e ^ TAG) as usize, 0);
                        let (s_nb, s_ts) = rd_bottom(bb, sb);
                        nb = s_nb;
                        ts = s_ts;
                        rb = sel(
                            tagged,
                            rd32(base, s_ts + 4) as u64,
                            (e & ((1 << LEN_BITS) - 1)) as u64,
                        );
                        let c = (e >> LEN_BITS & 255) as u64;
                        bw = sel(
                            tagged,
                            rd64(base, s_ts + 8),
                            first1 + (c << 32) + (((e & ROW) as u64) << 1),
                        );
                        fb = sel(tagged, sb, ENTRY | kb);
                    } else {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! read_fresh_full_bl {
                () => {{
                    let s_t = na;
                    let from_t = s_t == 0;
                    if from_t && ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    let ti_safe = ti.saturating_sub(1);
                    ti -= from_t as usize;
                    let c_t = *bb.add(tby + ti_safe) as usize;
                    let k_t = *nt.get_unchecked(c_t) as usize;
                    *nt.get_unchecked_mut(c_t) = (k_t as u32).wrapping_sub(from_t as u32);
                    let e_t = rd32(bb, BPAD + 4 * k_t.min(rr - 1));
                    let tag_t = (e_t & TAG) != 0;
                    let st_stream = sel(tag_t, (e_t ^ TAG) as usize, 0);
                    let st_eff = sel(from_t, st_stream, s_t);
                    let use_t = st_eff != 0;
                    na = rd32(base, st_eff) as usize;
                    ra = sel(
                        use_t,
                        rd32(base, st_eff + 4) as u64,
                        (e_t & ((1 << LEN_BITS) - 1)) as u64,
                    );
                    aw = sel(
                        use_t,
                        rd64(base, st_eff + 8),
                        first1 + ((c_t as u64) << 32) + (((e_t & ROW) as u64) << 1),
                    );
                    bs = sel(use_t, rd_other(base, st_eff), ENTRY | k_t);
                    fa = st_eff;

                    let s_b = nb;
                    let from_b = s_b == 0;
                    if from_b && kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    let kb_safe = kb.saturating_sub(1);
                    kb -= from_b as usize;
                    let e_b = rd32(bb, BPAD + 4 * kb_safe);
                    let tag_b = (e_b & TAG) != 0;
                    let sb_stream = sel(tag_b, (e_b ^ TAG) as usize, 0);
                    let sb_eff = sel(from_b, sb_stream, s_b);
                    let use_b = sb_eff != 0;
                    let (s_nb, s_ts) = rd_bottom(bb, sb_eff);
                    nb = s_nb;
                    ts = s_ts;
                    rb = sel(
                        use_b,
                        rd32(base, s_ts + 4) as u64,
                        (e_b & ((1 << LEN_BITS) - 1)) as u64,
                    );
                    let c_b = (e_b >> LEN_BITS & 255) as u64;
                    bw = sel(
                        use_b,
                        rd64(base, s_ts + 8),
                        first1 + (c_b << 32) + (((e_b & ROW) as u64) << 1),
                    );
                    fb = sel(use_b, sb_eff, ENTRY | kb);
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
            macro_rules! finish_tie_and_fresh {
                ($fresh:lifetime) => {{
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    give!(fa, fb);
                    continue $fresh;
                }};
            }
            macro_rules! run_top_phase {
                ($fresh:lifetime) => {{
                    'top_phase: loop {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom!(0, true);
                            if ra > rb {
                                continue 'top_phase;
                            }
                            if ra == rb {
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'top_phase;
                        }
                        if s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = bs0;
                            nb = fb1;
                            bw = cw1;
                            if ra > rb {
                                continue 'top_phase;
                            }
                            if ra == rb {
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'top_phase;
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
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'top_phase;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                read_bottom!(0, true);
                                if ra > rb {
                                    continue 'top_phase;
                                }
                                if ra == rb {
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'top_phase;
                            }
                            if next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = bs0;
                                nb = s;
                                bw = cw1;
                                if ra > rb {
                                    continue 'top_phase;
                                }
                                if ra == rb {
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'top_phase;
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
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'top_phase;
                            }
                        }
                    }
                }};
            }
            macro_rules! run_bot_phase {
                ($fresh:lifetime) => {{
                    'bot_phase: loop {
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
                        if s == 0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            read_top!(0, true);
                            if rb > ra {
                                continue 'bot_phase;
                            }
                            if rb == ra {
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'bot_phase;
                        }
                        if s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = ts0;
                            na = fa1;
                            aw = cw1;
                            if rb > ra {
                                continue 'bot_phase;
                            }
                            if rb == ra {
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'bot_phase;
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
                            if rb == ra {
                                finish_tie_and_fresh!($fresh);
                            }
                            break 'bot_phase;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                read_top!(0, true);
                                if rb > ra {
                                    continue 'bot_phase;
                                }
                                if rb == ra {
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'bot_phase;
                            }
                            if next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = ts0;
                                na = s;
                                aw = cw1;
                                if rb > ra {
                                    continue 'bot_phase;
                                }
                                if rb == ra {
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'bot_phase;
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
                                if rb == ra {
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'bot_phase;
                            }
                        }
                    }
                }};
            }

            'fresh: loop {
                if FRESH_MODE == 1 {
                    read_fresh_tag_bl!();
                } else if FRESH_MODE == 2 {
                    read_fresh_full_bl!();
                } else {
                    read_top!(na, false);
                    read_bottom!(nb, false);
                }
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
                if ra == rb {
                    finish_tie_and_fresh!('fresh);
                } else if ra > rb {
                    loop {
                        run_top_phase!('fresh);
                        run_bot_phase!('fresh);
                    }
                } else {
                    loop {
                        run_bot_phase!('fresh);
                        run_top_phase!('fresh);
                    }
                }
            }
        }
    }
}
