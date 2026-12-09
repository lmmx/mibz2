//! No-escape (`&mut`-free in hot loops) implementations of:
//! - `induce_lazy_v3_coldbump`: `#2946` `lazy_splice` + by-value `#[cold] take_bump_val`
//! - `induce_lazy_v3_tie_fresh`: `v3_coldbump` + `'fresh` tie-slot conservation BEFORE `make_word!`
//! - `induce_lazy_v3_tie_full`: `v3_coldbump` + `'fresh` & phase-exit tie conservation BEFORE `make_word!`
//! - `induce_lazy_v3_regime_only`: 2-regime split with zero `&mut` escapes in hot loops (no tie conservation)
//! - `induce_lazy_v3_regime_tie`: 2-regime split + `'fresh` tie-slot conservation BEFORE `make_word!`
//! - `induce_lazy_v3_regime_tie_full`: 2-regime split + `'fresh` & phase-exit tie conservation BEFORE `make_word!`

use crate::base::{
    copy16, rd32, rd64, rd_bottom, rd_other, wr32, wr64, wr_other, Lazy, ProbeKernel, Refusal,
    BPAD, BSLOT, BYTES, GAP, LEN_BITS, MARK, ROW, SLOT, SMALL, TAG,
};

const M: u64 = 0xFFFF_FFFF;
const ENTRY: usize = 1 << 31;

/// Pure by-value cold bump allocator (`free == 0`, ~0.3% of `take!` calls).
/// Takes no `&mut` references so callers never suffer alias-induced stack spills.
#[cold]
#[inline(never)]
fn take_bump_val(
    tnew: usize,
    bnew: usize,
    tend: usize,
    bend: usize,
) -> Result<(usize, usize), Refusal> {
    if tnew + SLOT > tend || bnew + BSLOT > bend {
        return Err(Refusal::Invalid);
    }
    Ok((tnew, bnew))
}

#[repr(C)]
struct StreamState {
    tnew: usize,
    bnew: usize,
    tend: usize,
    bend: usize,
    ti: usize,
    kb: usize,
    tby_ptr: *const u8,
    first1: u64,
    nt: *mut u32,
}

#[repr(C)]
struct PhaseBridge {
    top: usize,
    rp: usize,
    left: usize,
    free: usize,
    na: usize,
    nb: usize,
    ra: u64,
    rb: u64,
    aw: u64,
    bw: u64,
    bs: usize,
    ts: usize,
    fa: usize,
    fb: usize,
}

/// Cold stream reader for bottom phase exits (`s == 0`), taking `free` by value and returning it
/// so the caller keeps `free` in a register with zero `&mut` escape.
#[cold]
#[inline(never)]
unsafe fn read_bottom_stream_v3<const CONSERVE_EXIT: bool>(
    base: *mut u8,
    bb: *mut u8,
    mut free: usize,
    st: &mut StreamState,
) -> Result<(usize, usize, usize, u64, u64, usize), Refusal> {
    // Returns (fb_or_entry, nb, ts, rb, bw, free)
    // SAFETY: Caller supplies valid `base`, `bb`, `st`, and `free`.
    unsafe {
        if st.kb == 0 {
            return Err(Refusal::Invalid);
        }
        st.kb -= 1;
        let kb = st.kb;
        let e = rd32(bb, BPAD + 4 * kb);
        if e & TAG != 0 {
            let s = (e ^ TAG) as usize;
            let (nb, ts) = rd_bottom(bb, s);
            let rb = rd32(base, ts + 4) as u64;
            let bw = rd64(base, ts + 8);
            Ok((s, nb, ts, rb, bw, free))
        } else {
            let rb = (e & ((1 << LEN_BITS) - 1)) as u64;
            let c = ((e >> LEN_BITS) & 255) as u64;
            let bw = st.first1 + (c << 32) + (((e & ROW) as u64) << 1);
            if !CONSERVE_EXIT {
                let (ts, fb) = if free != 0 {
                    let t = free;
                    free = rd32(base, t) as usize;
                    let b = rd32(base, t + 4) as usize;
                    (t, b)
                } else {
                    let (t, b) = take_bump_val(st.tnew, st.bnew, st.tend, st.bend)?;
                    st.tnew = t + SLOT;
                    st.bnew = b + BSLOT;
                    (t, b)
                };
                wr32(base, ts, 0);
                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                Ok((fb, 0, ts, rb, bw, free))
            } else {
                Ok((ENTRY | kb, 0, 0, rb, bw, free))
            }
        }
    }
}

/// Cold stream reader for top phase exits (`s == 0`), taking `free` by value and returning it.
#[cold]
#[inline(never)]
unsafe fn read_top_stream_v3<const CONSERVE_EXIT: bool>(
    base: *mut u8,
    bb: *mut u8,
    mut free: usize,
    st: &mut StreamState,
) -> Result<(usize, usize, usize, u64, u64, usize), Refusal> {
    // Returns (fa, na, bs_or_entry, ra, aw, free)
    // SAFETY: Caller supplies valid `base`, `bb`, `st`, and `free`.
    unsafe {
        if st.ti == 0 {
            return Err(Refusal::Invalid);
        }
        st.ti -= 1;
        let c = *st.tby_ptr.add(st.ti) as usize;
        let k = *st.nt.add(c) as usize;
        *st.nt.add(c) = (k as u32).wrapping_sub(1);
        let e = rd32(bb, BPAD + 4 * k);
        if e & TAG != 0 {
            let s = (e ^ TAG) as usize;
            let na = rd32(base, s) as usize;
            let ra = rd32(base, s + 4) as u64;
            let aw = rd64(base, s + 8);
            let bs = rd_other(base, s);
            Ok((s, na, bs, ra, aw, free))
        } else {
            let ra = (e & ((1 << LEN_BITS) - 1)) as u64;
            let aw = st.first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
            if !CONSERVE_EXIT {
                let (fa, bs) = if free != 0 {
                    let t = free;
                    free = rd32(base, t) as usize;
                    let b = rd32(base, t + 4) as usize;
                    (t, b)
                } else {
                    let (t, b) = take_bump_val(st.tnew, st.bnew, st.tend, st.bend)?;
                    st.tnew = t + SLOT;
                    st.bnew = b + BSLOT;
                    (t, b)
                };
                wr32(bb, bs, 0);
                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                Ok((fa, 0, bs, ra, aw, free))
            } else {
                Ok((0, 0, ENTRY | k, ra, aw, free))
            }
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn settle_stream_entry_v3(
    base: *mut u8,
    bb: *mut u8,
    mut free: usize,
    st: &mut StreamState,
    bs: usize,
    fa: usize,
    fb: usize,
    ts: usize,
) -> Result<(usize, usize, usize, usize, usize), Refusal> {
    // Returns (bs, fa, fb, ts, free)
    // SAFETY: Caller supplies valid pointers and ENTRY-tagged or settled slot ids.
    unsafe {
        let (mut r_bs, mut r_fa, mut r_fb, mut r_ts) = (bs, fa, fb, ts);
        if r_bs & ENTRY != 0 {
            let k = r_bs ^ ENTRY;
            let (t, b) = if free != 0 {
                let t = free;
                free = rd32(base, t) as usize;
                let b = rd32(base, t + 4) as usize;
                (t, b)
            } else {
                let (t, b) = take_bump_val(st.tnew, st.bnew, st.tend, st.bend)?;
                st.tnew = t + SLOT;
                st.bnew = b + BSLOT;
                (t, b)
            };
            wr32(bb, b, 0);
            wr32(bb, BPAD + 4 * k, TAG | b as u32);
            r_fa = t;
            r_bs = b;
        }
        if r_fb & ENTRY != 0 {
            let k = r_fb ^ ENTRY;
            let (t, b) = if free != 0 {
                let t = free;
                free = rd32(base, t) as usize;
                let b = rd32(base, t + 4) as usize;
                (t, b)
            } else {
                let (t, b) = take_bump_val(st.tnew, st.bnew, st.tend, st.bend)?;
                st.tnew = t + SLOT;
                st.bnew = b + BSLOT;
                (t, b)
            };
            wr32(base, t, 0);
            wr32(bb, BPAD + 4 * k, TAG | t as u32);
            r_ts = t;
            r_fb = b;
        }
        Ok((r_bs, r_fa, r_fb, r_ts, free))
    }
}

/// Outlined strict-phase chain runner (`ra != rb` at `'fresh`, 0.0865 calls/cell).
/// ZERO `&mut` escapes on any hot variable (`top, rp, left, free, na, nb, ra, rb, aw, bw, bs, ts,
/// fa, fb` are all unescaped locals in registers!).
#[inline(never)]
unsafe fn run_strict_v3<const CONSERVE_EXIT: bool>(
    base: *mut u8,
    bb: *mut u8,
    br: &mut PhaseBridge,
    st: &mut StreamState,
) -> Result<(), Refusal> {
    // SAFETY: Caller guarantees valid `base`, `bb`, `br`, `st`.
    unsafe {
        let mut top = br.top;
        let mut rp = br.rp;
        let mut left = br.left;
        let mut free = br.free;

        let mut na = br.na;
        let mut nb = br.nb;
        let mut ra = br.ra;
        let mut rb = br.rb;
        let mut aw = br.aw;
        let mut bw = br.bw;
        let mut bs = br.bs;
        let mut ts = br.ts;
        let mut fa = br.fa;
        let mut fb = br.fb;

        if (bs | fb) & ENTRY != 0 {
            (bs, fa, fb, ts, free) = settle_stream_entry_v3(base, bb, free, st, bs, fa, fb, ts)?;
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

        loop {
            if ra == rb {
                if left == 0 {
                    return Err(Refusal::Budget);
                }
                left -= 1;
                let dst_ts = if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
                    if fb & ENTRY != 0 {
                        let k_b = fb ^ ENTRY;
                        wr32(base, fa, 0);
                        wr32(base, fa + 4, ra as u32);
                        wr_other(base, fa, bs);
                        wr32(bb, bs + 4, fa as u32);
                        wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                        fa
                    } else {
                        let k_a = bs ^ ENTRY;
                        wr32(base, ts + 4, ra as u32);
                        wr_other(base, ts, fb);
                        wr64(bb, fb, (ts as u64) << 32);
                        wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        ts
                    }
                } else {
                    wr32(base, ts + 4, ra as u32);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    wr32(base, fa, free as u32);
                    wr32(base, fa + 4, fb as u32);
                    free = fa;
                    ts
                };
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
                wr64(base, dst_ts + 8, len | (word as u64) << 32);

                br.top = top;
                br.rp = rp;
                br.left = left;
                br.free = free;
                br.na = na;
                br.nb = nb;
                return Ok(());
            }

            if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
                (bs, fa, fb, ts, free) =
                    settle_stream_entry_v3(base, bb, free, st, bs, fa, fb, ts)?;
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
                    if s == 0 {
                        (fb, nb, ts, rb, bw, free) =
                            read_bottom_stream_v3::<CONSERVE_EXIT>(base, bb, free, st)?;
                    } else {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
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
                        if next_s == 0 {
                            (fb, nb, ts, rb, bw, free) =
                                read_bottom_stream_v3::<CONSERVE_EXIT>(base, bb, free, st)?;
                        } else {
                            (nb, ts) = rd_bottom(bb, next_s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            fb = next_s;
                        }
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
                    if s == 0 {
                        (fa, na, bs, ra, aw, free) =
                            read_top_stream_v3::<CONSERVE_EXIT>(base, bb, free, st)?;
                    } else {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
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
                        if next_s == 0 {
                            (fa, na, bs, ra, aw, free) =
                                read_top_stream_v3::<CONSERVE_EXIT>(base, bb, free, st)?;
                        } else {
                            na = rd32(base, next_s) as usize;
                            ra = rd32(base, next_s + 4) as u64;
                            aw = rd64(base, next_s + 8);
                            bs = rd_other(base, next_s);
                            fa = next_s;
                        }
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

impl ProbeKernel {
    /// V3a (`lazy_v3_coldbump`): Unchanged `#2946` `lazy_splice` + by-value `#[cold] take_bump_val`.
    #[inline(never)]
    pub fn induce_lazy_v3_coldbump(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_mono::<false, false>(budget, out)
    }

    /// V3b (`lazy_v3_tie_fresh`): Monolithic + by-value `take_bump_val` + `'fresh` tie-slot
    /// conservation BEFORE `make_word!` (ZERO `&mut` escapes).
    #[inline(never)]
    pub fn induce_lazy_v3_tie_fresh(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_mono::<true, false>(budget, out)
    }

    /// V3c (`lazy_v3_tie_full`): Monolithic + by-value `take_bump_val` + `'fresh` & phase-exit
    /// tie-slot conservation BEFORE `make_word!` (ZERO `&mut` escapes).
    #[inline(never)]
    pub fn induce_lazy_v3_tie_full(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_mono::<true, true>(budget, out)
    }

    /// V3d (`lazy_v3_regime_only`): 2-regime split with ZERO `&mut` escapes in hot loops,
    /// NO tie-slot conservation (exact `#2946` `lz.peak` and semantics).
    #[inline(never)]
    pub fn induce_lazy_v3_regime_only(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_regime::<false, false>(budget, out)
    }

    /// V3e (`lazy_v3_regime_tie`): 2-regime split (ZERO `&mut` escapes in hot loops) + `'fresh`
    /// tie-slot conservation BEFORE `make_word!`.
    #[inline(never)]
    pub fn induce_lazy_v3_regime_tie(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_regime::<true, false>(budget, out)
    }

    /// V3f (`lazy_v3_regime_tie_full`): 2-regime split (ZERO `&mut` escapes in hot loops) + BOTH
    /// `'fresh` AND phase-exit tie-slot conservation BEFORE `make_word!`.
    #[inline(never)]
    pub fn induce_lazy_v3_regime_tie_full(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_v3_regime::<true, true>(budget, out)
    }

    #[inline(always)]
    fn induce_lazy_v3_mono<const CONSERVE_FRESH: bool, const CONSERVE_EXIT: bool>(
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
        // SAFETY: Identical invariants to `induce_lazy_splice` / `induce_lazy_tie_conserve`.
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
                    if free != 0 {
                        let t = free;
                        free = rd32(base, t) as usize;
                        let b = rd32(base, t + 4) as usize;
                        (t, b)
                    } else {
                        let (t, b) = take_bump_val(tnew, bnew, tend, bend)?;
                        tnew = t + SLOT;
                        bnew = b + BSLOT;
                        (t, b)
                    }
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
            macro_rules! read_top {
                ($s:expr, $settle:expr) => {{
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
                ($s:expr, $settle:expr) => {{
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
                if CONSERVE_FRESH && ra == rb {
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let dst_ts = if bs & ENTRY == 0 {
                        if fb & ENTRY == 0 {
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                            ts
                        } else {
                            let k_b = fb ^ ENTRY;
                            wr32(base, fa, 0);
                            wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                            fa
                        }
                    } else if fb & ENTRY == 0 {
                        let k_a = bs ^ ENTRY;
                        wr32(bb, fb, 0);
                        wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                        ts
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
                        nt_s
                    };
                    let cw = make_word_body!(aw, bw);
                    wr64(base, dst_ts + 8, cw);
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        if left == 0 {
                            return Err(Refusal::Budget);
                        }
                        left -= 1;
                        let dst_ts = if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
                            if fb & ENTRY != 0 {
                                let k_b = fb ^ ENTRY;
                                wr32(base, fa, 0);
                                wr32(base, fa + 4, ra as u32);
                                wr_other(base, fa, bs);
                                wr32(bb, bs + 4, fa as u32);
                                wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                                fa
                            } else {
                                let k_a = bs ^ ENTRY;
                                wr32(base, ts + 4, ra as u32);
                                wr_other(base, ts, fb);
                                wr64(bb, fb, (ts as u64) << 32);
                                wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                                ts
                            }
                        } else {
                            wr32(base, ts + 4, ra as u32);
                            wr_other(base, ts, bs);
                            wr32(bb, bs + 4, ts as u32);
                            give!(fa, fb);
                            ts
                        };
                        let cw = make_word_body!(aw, bw);
                        wr64(base, dst_ts + 8, cw);
                        continue 'fresh;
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

                        let s = nb;
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom!(s, !CONSERVE_EXIT);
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
                                read_bottom!(next_s, !CONSERVE_EXIT);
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
                            read_top!(s, !CONSERVE_EXIT);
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
                                read_top!(next_s, !CONSERVE_EXIT);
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
    fn induce_lazy_v3_regime<const CONSERVE_FRESH: bool, const CONSERVE_EXIT: bool>(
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
        // SAFETY: Identical region, pool, and stream bounds to `induce_lazy_splice`.
        // All hot variables (`top, rp, left, free, ti, kb, tnew, bnew, na, nb`) are pure
        // unescaped locals inside the `'fresh` loop; they are packed into `StreamState`/`PhaseBridge`
        // ONLY on the rare `ra != rb` transition (0.0865 calls/cell).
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

            macro_rules! take {
                () => {{
                    if free != 0 {
                        let t = free;
                        free = rd32(base, t) as usize;
                        let b = rd32(base, t + 4) as usize;
                        (t, b)
                    } else {
                        let (t, b) = take_bump_val(tnew, bnew, tend, bend)?;
                        tnew = t + SLOT;
                        bnew = b + BSLOT;
                        (t, b)
                    }
                }};
            }

            loop {
                let (ra, aw, mut bs, mut fa);
                let mut sa = na;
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
                        sa = (e ^ TAG) as usize;
                        na = rd32(base, sa) as usize;
                        ra = rd32(base, sa + 4) as u64;
                        aw = rd64(base, sa + 8);
                        bs = rd_other(base, sa);
                        fa = sa;
                    } else {
                        na = 0;
                        ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                        aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        bs = ENTRY | k;
                        fa = 0;
                    }
                } else {
                    na = rd32(base, sa) as usize;
                    ra = rd32(base, sa + 4) as u64;
                    aw = rd64(base, sa + 8);
                    bs = rd_other(base, sa);
                    fa = sa;
                }

                let (rb, bw, mut ts, mut fb);
                let mut sb = nb;
                if sb == 0 {
                    if kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    kb -= 1;
                    let e = rd32(bb, BPAD + 4 * kb);
                    if e & TAG != 0 {
                        sb = (e ^ TAG) as usize;
                        (nb, ts) = rd_bottom(bb, sb);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = sb;
                    } else {
                        nb = 0;
                        rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let c = ((e >> LEN_BITS) & 255) as u64;
                        bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                        fb = ENTRY | kb;
                        ts = 0;
                    }
                } else {
                    (nb, ts) = rd_bottom(bb, sb);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = sb;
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
                        wr32(base, fa, free as u32);
                        wr32(base, fa + 4, fb as u32);
                        free = fa;
                    }
                    continue;
                }

                if !CONSERVE_FRESH {
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }

                if ra == rb {
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let dst_ts = if CONSERVE_FRESH {
                        if bs & ENTRY == 0 {
                            if fb & ENTRY == 0 {
                                wr_other(base, ts, bs);
                                wr32(bb, bs + 4, ts as u32);
                                wr32(base, fa, free as u32);
                                wr32(base, fa + 4, fb as u32);
                                free = fa;
                                ts
                            } else {
                                let k_b = fb ^ ENTRY;
                                wr32(base, fa, 0);
                                wr32(bb, BPAD + 4 * k_b, TAG | fa as u32);
                                fa
                            }
                        } else if fb & ENTRY == 0 {
                            let k_a = bs ^ ENTRY;
                            wr32(bb, fb, 0);
                            wr32(bb, BPAD + 4 * k_a, TAG | fb as u32);
                            ts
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
                            nt_s
                        }
                    } else {
                        wr32(base, ts + 4, ra as u32);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, free as u32);
                        wr32(base, fa + 4, fb as u32);
                        free = fa;
                        ts
                    };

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
                    wr64(base, dst_ts + 8, len | (word as u64) << 32);
                    continue;
                }

                // Rare strict-phase chain (15.67% of 'fresh, 0.0865 calls/cell).
                let mut st = StreamState {
                    tnew,
                    bnew,
                    tend,
                    bend,
                    ti,
                    kb,
                    tby_ptr,
                    first1,
                    nt: nt.as_mut_ptr(),
                };
                let mut br = PhaseBridge {
                    top,
                    rp,
                    left,
                    free,
                    na,
                    nb,
                    ra,
                    rb,
                    aw,
                    bw,
                    bs,
                    ts,
                    fa,
                    fb,
                };
                run_strict_v3::<CONSERVE_EXIT>(base, bb, &mut br, &mut st)?;
                tnew = st.tnew;
                bnew = st.bnew;
                ti = st.ti;
                kb = st.kb;
                top = br.top;
                rp = br.rp;
                left = br.left;
                free = br.free;
                na = br.na;
                nb = br.nb;
            }
        }
    }
}
