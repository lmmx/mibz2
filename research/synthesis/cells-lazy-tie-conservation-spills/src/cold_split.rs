//! Register-spill elimination (`lazy_cold_split`, `lazy_regime_split`) and composed lazy
//! tie-slot conservation (`lazy_tie_cold`, `lazy_tie_full_cold`) on top of `#2946` `lazy_splice`.
//!
//! Grounded in PC-level Callgrind + `objdump -d` attribution of `#2946` `induce_lazy_splice`:
//! - `#2946` `induce_lazy_splice` has 1,048 instructions, a 1,240-byte stack frame (including a
//!   1 KiB copy of `nt: [u32; 256]` + 216 bytes of scalar spill slots), and executes **19.97
//!   scalar `(%rsp)` spill instructions per cell** (20.97% of Ir, 58.99% of Dr, 50.19% of Dw).
//! - Splitting across the rare `'fresh` -> strict transition (`ra != rb` occurs on only 15.67% of
//!   `'fresh` iterations = **0.0865 calls/cell**, 2.37M calls across 27.44M cells!) decouples the
//!   stream/tie register set from the phase-splice register set (`bs0, fb1, p_bs, ts0, fa1, q_ts,
//!   cur_*`), while `LazyCold` + `#[cold] take_bump` eliminates the 1 KiB `nt` copy and cold pool
//!   bounds variables from both regimes.

use crate::base::{
    copy16, rd32, rd64, rd_bottom, rd_other, wr32, wr64, wr_other, ProbeKernel, Refusal, BPAD,
    BSLOT, BYTES, GAP, LEN_BITS, MARK, ROW, SLOT, SMALL, TAG,
};

const M: u64 = 0xFFFF_FFFF;
const ENTRY: usize = 1 << 31;

#[repr(C)]
struct LazyCold {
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
struct WordCursors {
    top: usize,
    rp: usize,
    left: usize,
    free: usize,
}

#[cold]
#[inline(never)]
fn take_bump(cold: &mut LazyCold) -> Result<(usize, usize), Refusal> {
    if cold.tnew + SLOT > cold.tend || cold.bnew + BSLOT > cold.bend {
        return Err(Refusal::Invalid);
    }
    let t = cold.tnew;
    let b = cold.bnew;
    cold.tnew = t + SLOT;
    cold.bnew = b + BSLOT;
    Ok((t, b))
}

#[inline(always)]
unsafe fn take_slot(
    base: *mut u8,
    free: &mut usize,
    cold: &mut LazyCold,
) -> Result<(usize, usize), Refusal> {
    let f = *free;
    if f != 0 {
        // SAFETY: `f` is a valid top slot on the freelist in `base`.
        let next = unsafe { rd32(base, f) as usize };
        let b = unsafe { rd32(base, f + 4) as usize };
        *free = next;
        Ok((f, b))
    } else {
        take_bump(cold)
    }
}

#[inline(always)]
unsafe fn give_slot(base: *mut u8, free: &mut usize, t: usize, b: usize) {
    // SAFETY: `t` is an in-bounds dead top slot in `base`.
    unsafe {
        wr32(base, t, *free as u32);
        wr32(base, t + 4, b as u32);
    }
    *free = t;
}

/// Outlined helper for phase-exit `read_bottom!(s, true)` (`s == 0 || s == bs0`).
#[inline(never)]
unsafe fn read_bottom_phase_exit_settled(
    mut s: usize,
    base: *mut u8,
    bb: *mut u8,
    free: &mut usize,
    cold: &mut LazyCold,
) -> Result<(usize, usize, usize, u64, u64), Refusal> {
    // SAFETY: Caller supplies valid `base`, `bb`, `cold`, and `s == 0` or valid bottom slot.
    unsafe {
        if s == 0 {
            if cold.kb == 0 {
                return Err(Refusal::Invalid);
            }
            cold.kb -= 1;
            let kb = cold.kb;
            let e = rd32(bb, BPAD + 4 * kb);
            if e & TAG != 0 {
                s = (e ^ TAG) as usize;
            } else {
                let rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                let c = ((e >> LEN_BITS) & 255) as u64;
                let bw = cold.first1 + (c << 32) + (((e & ROW) as u64) << 1);
                let (ts, fb) = take_slot(base, free, cold)?;
                wr32(base, ts, 0);
                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                return Ok((fb, 0, ts, rb, bw));
            }
        }
        let (nb, ts) = rd_bottom(bb, s);
        let rb = rd32(base, ts + 4) as u64;
        let bw = rd64(base, ts + 8);
        Ok((s, nb, ts, rb, bw))
    }
}

/// Outlined helper for phase-exit `read_top!(s, true)` (`s == 0 || s == ts0`).
#[inline(never)]
unsafe fn read_top_phase_exit_settled(
    mut s: usize,
    base: *mut u8,
    bb: *mut u8,
    free: &mut usize,
    cold: &mut LazyCold,
) -> Result<(usize, usize, usize, u64, u64), Refusal> {
    // SAFETY: Caller supplies valid `base`, `bb`, `cold`, and `s == 0` or valid top slot.
    unsafe {
        if s == 0 {
            if cold.ti == 0 {
                return Err(Refusal::Invalid);
            }
            cold.ti -= 1;
            let c = *cold.tby_ptr.add(cold.ti) as usize;
            let k = *cold.nt.add(c) as usize;
            *cold.nt.add(c) = (k as u32).wrapping_sub(1);
            let e = rd32(bb, BPAD + 4 * k);
            if e & TAG != 0 {
                s = (e ^ TAG) as usize;
            } else {
                let ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                let aw = cold.first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                let (fa, bs) = take_slot(base, free, cold)?;
                wr32(bb, bs, 0);
                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                return Ok((fa, 0, bs, ra, aw));
            }
        }
        let na = rd32(base, s) as usize;
        let ra = rd32(base, s + 4) as u64;
        let aw = rd64(base, s + 8);
        let bs = rd_other(base, s);
        Ok((s, na, bs, ra, aw))
    }
}

/// Outlined helper for phase-exit `read_bottom!(s, false)` (unsettled stream read).
#[inline(never)]
unsafe fn read_bottom_phase_exit_lazy(
    mut s: usize,
    base: *mut u8,
    bb: *mut u8,
    cold: &mut LazyCold,
) -> Result<(usize, usize, usize, u64, u64), Refusal> {
    // SAFETY: Caller supplies valid `base`, `bb`, `cold`, and `s == 0` or valid bottom slot.
    unsafe {
        if s == 0 {
            if cold.kb == 0 {
                return Err(Refusal::Invalid);
            }
            cold.kb -= 1;
            let kb = cold.kb;
            let e = rd32(bb, BPAD + 4 * kb);
            if e & TAG != 0 {
                s = (e ^ TAG) as usize;
            } else {
                let rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                let c = ((e >> LEN_BITS) & 255) as u64;
                let bw = cold.first1 + (c << 32) + (((e & ROW) as u64) << 1);
                return Ok((ENTRY | kb, 0, 0, rb, bw));
            }
        }
        let (nb, ts) = rd_bottom(bb, s);
        let rb = rd32(base, ts + 4) as u64;
        let bw = rd64(base, ts + 8);
        Ok((s, nb, ts, rb, bw))
    }
}

/// Outlined helper for phase-exit `read_top!(s, false)` (unsettled stream read).
#[inline(never)]
unsafe fn read_top_phase_exit_lazy(
    mut s: usize,
    base: *mut u8,
    bb: *mut u8,
    cold: &mut LazyCold,
) -> Result<(usize, usize, usize, u64, u64), Refusal> {
    // SAFETY: Caller supplies valid `base`, `bb`, `cold`, and `s == 0` or valid top slot.
    unsafe {
        if s == 0 {
            if cold.ti == 0 {
                return Err(Refusal::Invalid);
            }
            cold.ti -= 1;
            let c = *cold.tby_ptr.add(cold.ti) as usize;
            let k = *cold.nt.add(c) as usize;
            *cold.nt.add(c) = (k as u32).wrapping_sub(1);
            let e = rd32(bb, BPAD + 4 * k);
            if e & TAG != 0 {
                s = (e ^ TAG) as usize;
            } else {
                let ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                let aw = cold.first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                return Ok((0, 0, ENTRY | k, ra, aw));
            }
        }
        let na = rd32(base, s) as usize;
        let ra = rd32(base, s + 4) as u64;
        let aw = rd64(base, s + 8);
        let bs = rd_other(base, s);
        Ok((s, na, bs, ra, aw))
    }
}

#[repr(C)]
struct PhaseArgs {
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

/// Outlined strict-phase chain runner (entered only on `'fresh` `ra != rb`, i.e. 0.0865 calls/cell).
/// Runs all consecutive strict phases (`ra > rb` / `rb > ra`) and their terminating tie (`ra == rb`),
/// returning `(na, nb)` to `'fresh`. Decouples the phase-splice register set completely from `'fresh`.
///
/// When `CONSERVE_EXIT` is false: uses settled phase-exit reads (`lazy_regime_split` / `lazy_tie_cold`).
/// When `CONSERVE_EXIT` is true: uses lazy phase-exit reads and conserves phase-exit `LS`/`SL` ties.
#[inline(never)]
unsafe fn run_strict_phase_chain<const CONSERVE_EXIT: bool>(
    base: *mut u8,
    bb: *mut u8,
    cur: &mut WordCursors,
    cold: &mut LazyCold,
    args: &mut PhaseArgs,
) -> Result<(), Refusal> {
    // SAFETY: Caller guarantees all pointers, slots, and `args` satisfy `induce_lazy_splice` invariants.
    unsafe {
        let mut top = cur.top;
        let mut rp = cur.rp;
        let mut left = cur.left;
        let mut free = cur.free;

        let mut na = args.na;
        let mut nb = args.nb;
        let mut ra = args.ra;
        let mut rb = args.rb;
        let mut aw = args.aw;
        let mut bw = args.bw;
        let mut bs = args.bs;
        let mut ts = args.ts;
        let mut fa = args.fa;
        let mut fb = args.fb;

        // If entered from `'fresh` with unsettled operands, settle them once on entry.
        if bs & ENTRY != 0 {
            let k = bs ^ ENTRY;
            (fa, bs) = take_slot(base, &mut free, cold)?;
            wr32(bb, bs, 0);
            wr32(bb, BPAD + 4 * k, TAG | bs as u32);
        }
        if fb & ENTRY != 0 {
            let k = fb ^ ENTRY;
            (ts, fb) = take_slot(base, &mut free, cold)?;
            wr32(base, ts, 0);
            wr32(bb, BPAD + 4 * k, TAG | ts as u32);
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
                    give_slot(base, &mut free, fa, fb);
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

                cur.top = top;
                cur.rp = rp;
                cur.left = left;
                cur.free = free;
                args.na = na;
                args.nb = nb;
                return Ok(());
            }

            if CONSERVE_EXIT && (bs | fb) & ENTRY != 0 {
                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take_slot(base, &mut free, cold)?;
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take_slot(base, &mut free, cold)?;
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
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
                    (fb, nb, ts, rb, bw) = if CONSERVE_EXIT {
                        read_bottom_phase_exit_lazy(s, base, bb, cold)?
                    } else {
                        read_bottom_phase_exit_settled(s, base, bb, &mut free, cold)?
                    };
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
                        (fb, nb, ts, rb, bw) = if CONSERVE_EXIT {
                            read_bottom_phase_exit_lazy(next_s, base, bb, cold)?
                        } else {
                            read_bottom_phase_exit_settled(next_s, base, bb, &mut free, cold)?
                        };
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
                    (fa, na, bs, ra, aw) = if CONSERVE_EXIT {
                        read_top_phase_exit_lazy(s, base, bb, cold)?
                    } else {
                        read_top_phase_exit_settled(s, base, bb, &mut free, cold)?
                    };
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
                        (fa, na, bs, ra, aw) = if CONSERVE_EXIT {
                            read_top_phase_exit_lazy(next_s, base, bb, cold)?
                        } else {
                            read_top_phase_exit_settled(next_s, base, bb, &mut free, cold)?
                        };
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
    /// Arm 4a (`lazy_cold_split`): Pure cold-state / `#[cold] take_bump` / outlined phase-exit
    /// stream reads on `#2946` `lazy_splice` (monolithic single function, NO tie-slot conservation,
    /// preserves `lz.peak`, arena bytes, rules, and `write_owned` bit-for-bit).
    #[inline(never)]
    pub fn induce_lazy_cold_split(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        let rr = self.letters;
        let lay = self.lay;
        let tby = self.lz.tby;
        let bend = self.lz.bend;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Identical invariants to `induce_lazy_splice`; `self.lz.nt` mutated in place.
        unsafe {
            let mut cold = LazyCold {
                tnew: lay.tops,
                bnew: lay.bots,
                tend: lay.ends[0],
                bend,
                ti: rr,
                kb: rr,
                tby_ptr: bb.add(tby),
                first1: (lay.arena as u64 + BYTES as u64) << 32 | 1,
                nt: self.lz.nt.as_mut_ptr(),
            };
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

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

            'fresh: loop {
                let mut sa = na;
                if sa == 0 {
                    if cold.ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    cold.ti -= 1;
                    let c = *cold.tby_ptr.add(cold.ti) as usize;
                    let k = *cold.nt.add(c) as usize;
                    *cold.nt.add(c) = (k as u32).wrapping_sub(1);
                    let e = rd32(bb, BPAD + 4 * k);
                    if e & TAG != 0 {
                        sa = (e ^ TAG) as usize;
                    } else {
                        na = 0;
                        ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                        aw = cold.first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        bs = ENTRY | k;
                    }
                }
                if sa != 0 {
                    na = rd32(base, sa) as usize;
                    ra = rd32(base, sa + 4) as u64;
                    aw = rd64(base, sa + 8);
                    bs = rd_other(base, sa);
                    fa = sa;
                }

                let mut sb = nb;
                if sb == 0 {
                    if cold.kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    cold.kb -= 1;
                    let kb = cold.kb;
                    let e = rd32(bb, BPAD + 4 * kb);
                    if e & TAG != 0 {
                        sb = (e ^ TAG) as usize;
                    } else {
                        nb = 0;
                        rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let c = ((e >> LEN_BITS) & 255) as u64;
                        bw = cold.first1 + (c << 32) + (((e & ROW) as u64) << 1);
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
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (cold.tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give_slot(base, &mut free, fa, fb);
                    }
                    continue 'fresh;
                }

                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take_slot(base, &mut free, &mut cold)?;
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take_slot(base, &mut free, &mut cold)?;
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
                        give_slot(base, &mut free, fa, fb);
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
                            (fb, nb, ts, rb, bw) =
                                read_bottom_phase_exit_settled(s, base, bb, &mut free, &mut cold)?;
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
                                (fb, nb, ts, rb, bw) = read_bottom_phase_exit_settled(
                                    next_s, base, bb, &mut free, &mut cold,
                                )?;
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
                            (fa, na, bs, ra, aw) =
                                read_top_phase_exit_settled(s, base, bb, &mut free, &mut cold)?;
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
                                (fa, na, bs, ra, aw) = read_top_phase_exit_settled(
                                    next_s, base, bb, &mut free, &mut cold,
                                )?;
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

    /// Arm 4b (`lazy_regime_split`): Two-regime split (`'fresh` tie loop vs `#[inline(never)]`
    /// `run_strict_phase_chain`), NO tie-slot conservation (preserves exact `#2946` `lz.peak`,
    /// arena bytes, rules, and `write_owned` bit-for-bit).
    #[inline(never)]
    pub fn induce_lazy_regime_split(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_regime_impl::<false, false>(budget, out)
    }

    /// Arm 5a (`lazy_tie_cold`): Two-regime split + exact `'fresh` zero-churn tie-slot
    /// conservation (slot resolution before `make_word!`).
    #[inline(never)]
    pub fn induce_lazy_tie_cold(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_regime_impl::<true, false>(budget, out)
    }

    /// Arm 5b (`lazy_tie_full_cold`): Two-regime split + BOTH `'fresh` AND phase-exit zero-churn
    /// tie-slot conservation (slot resolution before `make_word!`).
    #[inline(never)]
    pub fn induce_lazy_tie_full_cold(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_regime_impl::<true, true>(budget, out)
    }

    #[inline(always)]
    fn induce_lazy_regime_impl<const CONSERVE_FRESH: bool, const CONSERVE_EXIT: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        let rr = self.letters;
        let lay = self.lay;
        let tby = self.lz.tby;
        let bend = self.lz.bend;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Identical region, pool, and stream invariants as `induce_lazy_splice`.
        unsafe {
            let mut cold = LazyCold {
                tnew: lay.tops,
                bnew: lay.bots,
                tend: lay.ends[0],
                bend,
                ti: rr,
                kb: rr,
                tby_ptr: bb.add(tby),
                first1: (lay.arena as u64 + BYTES as u64) << 32 | 1,
                nt: self.lz.nt.as_mut_ptr(),
            };
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut na, mut nb) = (0usize, 0usize);

            loop {
                let (ra, aw, mut bs, mut fa);
                let mut sa = na;
                if sa == 0 {
                    if cold.ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    cold.ti -= 1;
                    let c = *cold.tby_ptr.add(cold.ti) as usize;
                    let k = *cold.nt.add(c) as usize;
                    *cold.nt.add(c) = (k as u32).wrapping_sub(1);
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
                        aw = cold.first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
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
                    if cold.kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    cold.kb -= 1;
                    let kb = cold.kb;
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
                        bw = cold.first1 + (c << 32) + (((e & ROW) as u64) << 1);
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
                        self.lz.peak = (cold.tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give_slot(base, &mut free, fa, fb);
                    }
                    continue;
                }

                if !CONSERVE_FRESH {
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take_slot(base, &mut free, &mut cold)?;
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take_slot(base, &mut free, &mut cold)?;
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
                                give_slot(base, &mut free, fa, fb);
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
                            let (nt_s, nb_s) = take_slot(base, &mut free, &mut cold)?;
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
                        give_slot(base, &mut free, fa, fb);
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

                // Rare transition (~15.67% of 'fresh, 0.0865 calls/cell): run entire strict chain!
                let mut cur = WordCursors {
                    top,
                    rp,
                    left,
                    free,
                };
                let mut pargs = PhaseArgs {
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
                run_strict_phase_chain::<CONSERVE_EXIT>(base, bb, &mut cur, &mut cold, &mut pargs)?;
                top = cur.top;
                rp = cur.rp;
                left = cur.left;
                free = cur.free;
                na = pargs.na;
                nb = pargs.nb;
            }
        }
    }
}
