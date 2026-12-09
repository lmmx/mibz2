//! Eager W16 Cells splice baseline (`#2946`) and T96 lookahead / branchless arms.

use crate::{
    copy16, prefetch, rd128, rd32, rd64, rd_bottom, rd_other, wr128, wr32, wr64, wr_other, BSLOT,
    BYTES, FAR, GAP, MARK, NEAR, ProbeKernel, Refusal, SCRATCH_B, SCRATCH_T, SLOT, SMALL,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EagerArm {
    SpliceBase,
    LookaheadExit,
    PipeLookahead,
    BranchlessWord,
    BranchlessStep,
    BranchlessHybrid,
}

impl EagerArm {
    pub const ALL: &'static [EagerArm] = &[
        EagerArm::SpliceBase,
        EagerArm::LookaheadExit,
        EagerArm::PipeLookahead,
        EagerArm::BranchlessWord,
        EagerArm::BranchlessStep,
        EagerArm::BranchlessHybrid,
    ];

    pub const CANDIDATES: &'static [EagerArm] = &[
        EagerArm::LookaheadExit,
        EagerArm::PipeLookahead,
        EagerArm::BranchlessWord,
        EagerArm::BranchlessStep,
        EagerArm::BranchlessHybrid,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EagerArm::SpliceBase => "eager_splice_base",
            EagerArm::LookaheadExit => "eager_lookahead_exit",
            EagerArm::PipeLookahead => "eager_pipe_lookahead",
            EagerArm::BranchlessWord => "eager_branchless_word",
            EagerArm::BranchlessStep => "eager_branchless_step",
            EagerArm::BranchlessHybrid => "eager_branchless_hybrid",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.name() == s)
    }
}

impl ProbeKernel {
    pub fn run_eager(
        &mut self,
        arm: EagerArm,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        match arm {
            EagerArm::SpliceBase => self.induce_eager_splice_base(budget, out),
            EagerArm::LookaheadExit => self.induce_eager_lookahead_exit(budget, out),
            EagerArm::PipeLookahead => self.induce_eager_pipe_lookahead(budget, out),
            EagerArm::BranchlessWord => self.induce_eager_branchless_word(budget, out),
            EagerArm::BranchlessStep => self.induce_eager_branchless_step(budget, out),
            EagerArm::BranchlessHybrid => self.induce_eager_branchless_hybrid(budget, out),
        }
    }

    /// Baseline: Verbatim `#2946` `induce_cells_splice_geo`.
    #[inline(never)]
    pub fn induce_eager_splice_base(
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
        // SAFETY: Identical region bounds and invariants to `#2946::induce_cells_splice_geo`.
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

    /// Arm E1 (`eager_lookahead_exit`): Exploits the already-loaded next loser width at phase exit
    /// (`ra <= cur_rb` / `rb <= cur_ra`) to dispatch directly into an inline tie (`ra == rb`) or
    /// the guaranteed opposite-direction phase without re-entering the outer 3-way dispatch, plus
    /// zero-load register forwarding on self-adjacent aliases (`s == bs0` / `s == ts0`).
    #[inline(never)]
    pub fn induce_eager_lookahead_exit(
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
        // SAFETY: Same bounds and invariants as `induce_eager_splice_base`.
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
            macro_rules! finish_tie_and_fresh {
                ($fresh:lifetime) => {{
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    (sa, sb) = (na, nb);
                    continue $fresh;
                }};
            }
            // Runs one maximal top-winner phase (including zero-load self-alias continuations);
            // exits ONLY when `ra < rb` (direct flip to bottom-winner); ties continue `'fresh`.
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
                        if s == bs0 {
                            // Zero-load self-alias (k = 1): next bottom is just-written (fb1, ts, rb, cw1).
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
                            if next_s == bs0 {
                                // Zero-load self-alias (k >= 2): bb[bs0] holds (s=fb2, ts=ts1),
                                // width=rb (loser 1), word=cw1!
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
                                    finish_tie_and_fresh!($fresh);
                                }
                                break 'top_phase;
                            }
                        }
                    }
                }};
            }
            // Runs one maximal bottom-winner phase; exits ONLY when `ra > rb`; ties continue `'fresh`.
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
                        if s == ts0 {
                            // Zero-load self-alias (k = 1): next top is (fa1, ra, cw1, bs).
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
                            if next_s == ts0 {
                                // Zero-load self-alias (k >= 2): base[ts0] holds (s=fa2, ra1, cw1, bs1).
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

    /// Arm E2 (`eager_pipe_lookahead`): Two-stage next-width pipelining at `'fresh` (directly
    /// testing Claude 08:48 Q2). While executing a tie (`ra == rb`), pre-loads `(na, nb)`'s widths
    /// before branching on the next step, resolving `na == ts` and `nb == bs` aliases explicitly
    /// so the next step's outcome (`eq_next`, `gt_next`) is computed one step ahead.
    #[inline(never)]
    pub fn induce_eager_pipe_lookahead(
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
        // SAFETY: Same bounds and invariants as `induce_eager_splice_base`.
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

            // Stage-0 load of initial pair + pre-computed outcome flags.
            na = rd32(base, sa) as usize;
            ra = rd32(base, sa + 4) as u64;
            aw = rd64(base, sa + 8);
            bs = rd_other(base, sa);
            (nb, ts) = rd_bottom(bb, sb);
            rb = rd32(base, ts + 4) as u64;
            bw = rd64(base, ts + 8);
            (fa, fb) = (sa, sb);
            let mut next_self = bs == sb;
            let mut next_eq = ra == rb;
            let mut next_gt = ra > rb;

            'fresh: loop {
                ahead!(fa);
                ahead_bottom!(fb);
                if next_self {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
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
                    next_self = bs == sb;
                    next_eq = ra == rb;
                    next_gt = ra > rb;
                    continue 'fresh;
                }
                loop {
                    if next_eq {
                        // Two-stage pipelined tie: pre-load next pair BEFORE committing tie writes,
                        // with exact alias fixup for `na == ts` and `nb == bs`.
                        let p_na = rd32(base, na) as usize;
                        let p_ra = rd32(base, na + 4) as u64;
                        let p_aw = rd64(base, na + 8);
                        let p_bs = rd_other(base, na);
                        let (p_nb, p_ts) = rd_bottom(bb, nb);
                        let p_rb = rd32(base, p_ts + 4) as u64;
                        let p_bw = rd64(base, p_ts + 8);

                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);

                        let top_alias = na == ts;
                        let bot_alias = nb == bs;
                        let n_ra = if top_alias { ra } else { p_ra };
                        let n_aw = if top_alias { cw } else { p_aw };
                        let n_bs = if top_alias { bs } else { p_bs };
                        let n_ts = if bot_alias { ts } else { p_ts };
                        let n_rb = if bot_alias { ra } else { p_rb };
                        let n_bw = if bot_alias { cw } else { p_bw };

                        fa = na;
                        fb = nb;
                        na = p_na;
                        nb = p_nb;
                        ra = n_ra;
                        rb = n_rb;
                        aw = n_aw;
                        bw = n_bw;
                        bs = n_bs;
                        ts = n_ts;
                        next_self = bs == fb;
                        next_eq = ra == rb;
                        next_gt = ra > rb;
                        continue 'fresh;
                    } else if next_gt {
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
                            fb = bs0;
                            nb = fb1;
                            bw = cw1;
                            next_eq = ra == rb;
                            next_gt = ra > rb;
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
                            next_eq = ra == rb;
                            next_gt = false;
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
                                fb = bs0;
                                nb = s;
                                bw = cw1;
                                next_eq = ra == rb;
                                next_gt = ra > rb;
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
                                next_eq = ra == rb;
                                next_gt = false;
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
                        if s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = ts0;
                            na = fa1;
                            aw = cw1;
                            next_eq = ra == rb;
                            next_gt = ra > rb;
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
                            next_eq = ra == rb;
                            next_gt = true;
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
                                fa = ts0;
                                na = s;
                                aw = cw1;
                                next_eq = ra == rb;
                                next_gt = ra > rb;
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
                                next_eq = ra == rb;
                                next_gt = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Arm E3 (`eager_branchless_word`): Unchanged `#2946` splice geometry with branchless
    /// `make_word!` (eliminates all 5 `if small` branches = 15.42% of baseline `Bcm`).
    #[inline(never)]
    pub fn induce_eager_branchless_word(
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
        // SAFETY: Both `top + 32 <= lay.ends[2]` and `rp + 16 <= lay.ends[3]` hold for every cut
        // up to `budget`; both `(a >> 32)` and `(b >> 32)` point to >= 16 initialized bytes in
        // `arena` or `rules`. Speculative writes beyond `arena_end`/`rule_end` are never read.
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
            macro_rules! make_word_bl {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    let va = rd128(base.add(($a >> 32) as usize));
                    let vb = rd128(base.add(($b >> 32) as usize));
                    wr128(base.add(top), va);
                    wr128(base.add(top + la.min(16) as usize), vb);
                    wr64(base, rp, $a);
                    wr64(base, rp + 8, $b);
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
                        let cw = make_word_bl!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word_bl!(aw, bw);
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
                            let cw = make_word_bl!(aw, cur_bw);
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
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word_bl!(aw, bw);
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
                            let cw = make_word_bl!(cur_aw, bw);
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

    /// Arm E4 (`eager_branchless_step`): Pure branchless single-step selection across all three
    /// step outcomes (`ra == rb`, `ra > rb`, `rb > ra`) and `make_word!`, using
    /// `core::hint::select_unpredictable` to prevent LLVM from re-branching `cmov`s and sequential
    /// field updates to minimize register spills.
    #[inline(never)]
    pub fn induce_eager_branchless_step(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        use core::hint::select_unpredictable as sel;
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: `SCRATCH_T = 0` (`base[0..4]`) and `SCRATCH_B = 0` (`bb[0..4]`) lie strictly
        // inside unused padding below `ahead!`/`ahead_bottom!`. All committed slot writes precede
        // next-slot reads, so every alias (`na == ts`, `nb == bs`, `nb == bs0`, `na == ts0`) reads
        // the freshly committed value without special cases.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let last_top = ft0 - SLOT;
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }

            let mut fa = ft0 - SLOT;
            let mut fb = fb0 - BSLOT;
            let mut na = rd32(base, fa) as usize;
            let mut ra = rd32(base, fa + 4) as u64;
            let mut aw = rd64(base, fa + 8);
            let mut bs = rd_other(base, fa);
            let (mut nb, mut ts) = rd_bottom(bb, fb);
            let mut rb = rd32(base, ts + 4) as u64;
            let mut bw = rd64(base, ts + 8);

            loop {
                ahead!(fa);
                ahead_bottom!(fb);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    fa = na;
                    fb = nb;
                    na = rd32(base, fa) as usize;
                    ra = rd32(base, fa + 4) as u64;
                    aw = rd64(base, fa + 8);
                    bs = rd_other(base, fa);
                    (nb, ts) = rd_bottom(bb, fb);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    continue;
                }
                if cells == budget {
                    return Err(Refusal::Budget);
                }
                cells += 1;
                let (la, lb) = (aw & M, bw & M);
                let len = la + lb;
                let small = len <= SMALL as u64;
                let va = rd128(base.add((aw >> 32) as usize));
                let vb = rd128(base.add((bw >> 32) as usize));
                wr128(base.add(top), va);
                wr128(base.add(top + la.min(16) as usize), vb);
                wr64(base, rp, aw);
                wr64(base, rp + 8, bw);
                let word = sel(small, top, rp);
                top += sel(small, len as usize, 0);
                rp += sel(small, 0, 16);
                let cw = len | (word as u64) << 32;

                let gt = ra > rb;
                let lt = ra < rb;
                let w_min = sel(gt, rb, ra);
                let p_bs = rd32(bb, bs);
                let q_ts = rd32(base, ts);

                // 4 common cell writes across all 3 outcomes:
                wr32(base, ts + 4, w_min as u32);
                wr64(base, ts + 8, cw);
                wr_other(base, ts, bs);
                wr32(bb, bs + 4, ts as u32);

                // 2 branchless top-winner writes (redirected to scratch slot 0 when !gt):
                wr32(bb, sel(gt, fb, SCRATCH_B), p_bs);
                wr32(bb, sel(gt, bs, SCRATCH_B), fb as u32);

                // 2 branchless bottom-winner writes (redirected to scratch slot 0 when !lt):
                wr32(base, sel(lt, fa, SCRATCH_T), q_ts);
                wr32(base, sel(lt, ts, SCRATCH_T), fa as u32);

                let adv_top = !gt;
                let adv_bot = !lt;
                let old_fa = fa;
                let old_fb = fb;
                let rem_a = ra.wrapping_sub(rb);
                let rem_b = rb.wrapping_sub(ra);

                // Sequential top update (low register pressure, forced cmov):
                let s_a = na;
                ra = sel(adv_top, rd32(base, s_a + 4) as u64, rem_a);
                aw = sel(adv_top, rd64(base, s_a + 8), aw);
                bs = sel(adv_top, rd_other(base, s_a), old_fb);
                fa = sel(adv_top, s_a, fa);
                na = sel(adv_top, rd32(base, s_a) as usize, s_a);

                // Sequential bottom update (low register pressure, forced cmov):
                let s_b = nb;
                let (n_nb, n_ts) = rd_bottom(bb, s_b);
                ts = sel(adv_bot, n_ts, old_fa);
                rb = sel(adv_bot, rd32(base, n_ts + 4) as u64, rem_b);
                bw = sel(adv_bot, rd64(base, n_ts + 8), bw);
                fb = sel(adv_bot, s_b, fb);
                nb = sel(adv_bot, n_nb, s_b);
            }
        }
    }

    /// Arm E5 (`eager_branchless_hybrid`): Executes `'fresh` ties and all `k = 1` strict steps
    /// branchlessly (using `core::hint::select_unpredictable` and sequential updates; keeping
    /// `make_word!` branched to avoid the +26.6% `Ir` / +18.7% `D1mr` cold-rules penalty), and
    /// promotes `k >= 2` same-winner phases into the `#2946` 1-store-per-cut in-place splice loop
    /// via one 4-byte link update (`wr32(bb, old_bs, fb)` or `wr32(base, old_ts, fa)`).
    #[inline(never)]
    pub fn induce_eager_branchless_hybrid(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        use core::hint::select_unpredictable as sel;
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Combines `induce_eager_branchless_step` (step 1) with exact `#2946` splice
        // promotion for non-aliasing `k >= 2` phases (`fb != old_bs` / `fa != old_ts`).
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let last_top = ft0 - SLOT;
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

            let mut fa = ft0 - SLOT;
            let mut fb = fb0 - BSLOT;
            let mut na = rd32(base, fa) as usize;
            let mut ra = rd32(base, fa + 4) as u64;
            let mut aw = rd64(base, fa + 8);
            let mut bs = rd_other(base, fa);
            let (mut nb, mut ts) = rd_bottom(bb, fb);
            let mut rb = rd32(base, ts + 4) as u64;
            let mut bw = rd64(base, ts + 8);

            loop {
                ahead!(fa);
                ahead_bottom!(fb);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    fa = na;
                    fb = nb;
                    na = rd32(base, fa) as usize;
                    ra = rd32(base, fa + 4) as u64;
                    aw = rd64(base, fa + 8);
                    bs = rd_other(base, fa);
                    (nb, ts) = rd_bottom(bb, fb);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    continue;
                }

                let cw1 = make_word!(aw, bw);

                let gt = ra > rb;
                let lt = ra < rb;
                let w_min = sel(gt, rb, ra);
                let p_bs = rd32(bb, bs);
                let q_ts = rd32(base, ts);

                wr32(base, ts + 4, w_min as u32);
                wr64(base, ts + 8, cw1);
                wr_other(base, ts, bs);
                wr32(bb, bs + 4, ts as u32);

                wr32(bb, sel(gt, fb, SCRATCH_B), p_bs);
                wr32(bb, sel(gt, bs, SCRATCH_B), fb as u32);

                wr32(base, sel(lt, fa, SCRATCH_T), q_ts);
                wr32(base, sel(lt, ts, SCRATCH_T), fa as u32);

                let adv_top = !gt;
                let adv_bot = !lt;
                let old_fa = fa;
                let old_fb = fb;
                let old_bs = bs;
                let old_ts = ts;
                let rem_a = ra.wrapping_sub(rb);
                let rem_b = rb.wrapping_sub(ra);

                let s_a = na;
                ra = sel(adv_top, rd32(base, s_a + 4) as u64, rem_a);
                aw = sel(adv_top, rd64(base, s_a + 8), aw);
                bs = sel(adv_top, rd_other(base, s_a), old_fb);
                fa = sel(adv_top, s_a, fa);
                na = sel(adv_top, rd32(base, s_a) as usize, s_a);

                let s_b = nb;
                let (n_nb, n_ts) = rd_bottom(bb, s_b);
                ts = sel(adv_bot, n_ts, old_fa);
                rb = sel(adv_bot, rd32(base, n_ts + 4) as u64, rem_b);
                bw = sel(adv_bot, rd64(base, n_ts + 8), bw);
                fb = sel(adv_bot, s_b, fb);
                nb = sel(adv_bot, n_nb, s_b);

                // Single rare (~5%) branch: promote into `#2946` 1-store in-place splice iff k >= 2
                // and non-aliasing!
                let enter_top = gt & (ra > rb) & (fb != old_bs);
                let enter_bot = lt & (rb > ra) & (fa != old_ts);
                if enter_top | enter_bot {
                    if enter_top {
                        let bs0 = old_bs;
                        let fb1 = old_fb;
                        wr32(bb, bs0, fb as u32);
                        let mut cur_fb = fb;
                        let mut cur_nb = nb;
                        let mut cur_ts = ts;
                        let mut cur_rb = rb;
                        let mut cur_bw = bw;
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
                        let ts0 = old_ts;
                        let fa1 = old_fa;
                        wr32(base, ts0, fa as u32);
                        let mut cur_fa = fa;
                        let mut cur_na = na;
                        let mut cur_ra = ra;
                        let mut cur_aw = aw;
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
}
