#![deny(unsafe_op_in_unsafe_fn)]
//! Shared-L1d intra-block multi-lane (`K = 2, 3, 4`) Huffman decoders, matched production
//! single-lane `S0_u8`, cross-block 2-lane comparator `X2_cross_2l`, and multi-core
//! coarse-packet parallel decoder.
//!
//! Zero unsafe operations inside any loop body: `unsafe` is used strictly for runtime-checked
//! `#[target_feature(enable = "bmi2")]` dispatch.

use crate::bits::Reg;
use crate::huff::{
    cold, decode_runs_inner, BlockHeader, BlockScratch, Huff, Patches, SymBuf, CHUNK_LEN,
    CHUNK_MASK, CHUNK_STOP, CNT_SH, GROUP, LUT_BITS, MAX_GROUPS, SUB_PTR, SYM1, SYM256,
};
use crate::scout::Checkpoint;
use mibz2::ErrorKind;

// ============================================================================
// Matched Production Single-Lane BMI2 (`S0_u8`)
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_s0_bmi2(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, runs, r, data, chunk, patches, syms)
}

pub fn decode_block_s0(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &mut BlockScratch,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    syms.clear();
    syms.eob = hdr.eob;
    let r = Reg::at(data, hdr.payload_bit);
    let runs = &sc.runs[..hdr.n_runs];
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked; body contains zero unsafe operations.
        return unsafe {
            decode_runs_s0_bmi2(
                &sc.tables,
                runs,
                r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                syms,
            )
        };
    }
    decode_runs_inner(
        &sc.tables,
        runs,
        r,
        data,
        &mut sc.chunk,
        &mut sc.patches,
        syms,
    )
}

// ============================================================================
// Reusable Segment State for Intra-Block Lanes (Shared `&[Huff; MAX_GROUPS]`)
// ============================================================================

pub struct SegLane {
    pub r: Reg,
    pub run_idx: usize,
    pub rem_in_run: usize,
    pub cur_g: usize,
    /// Remaining symbols this lane must emit (`usize::MAX` for the last lane which stops at EOB).
    pub target_rem: usize,
    pub is_last: bool,
    pub chunk: [u8; CHUNK_LEN],
    pub patches: Patches,
    pub ck: usize,
    pub out: SymBuf,
    pub active: bool,
    pub done_eob: bool,
    pub failed: Option<ErrorKind>,
}

impl Default for SegLane {
    fn default() -> Self {
        Self {
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            run_idx: 0,
            rem_in_run: 0,
            cur_g: 0,
            target_rem: 0,
            is_last: false,
            chunk: [0; CHUNK_LEN],
            patches: Patches::default(),
            ck: 0,
            out: SymBuf::default(),
            active: false,
            done_eob: false,
            failed: None,
        }
    }
}

impl SegLane {
    pub fn init(
        &mut self,
        data: &[u8],
        bit_pos: u64,
        run_idx: usize,
        rem_in_run: usize,
        runs: &[(u8, u16)],
        target_syms: Option<usize>,
        eob: u16,
    ) {
        self.out.clear();
        self.out.eob = eob;
        self.patches.clear();
        self.ck = 0;
        self.done_eob = false;
        self.failed = None;
        self.run_idx = run_idx;
        self.rem_in_run = rem_in_run;
        if run_idx >= runs.len() {
            self.active = false;
            self.failed = Some(ErrorKind::SelectorOverrun);
            return;
        }
        self.cur_g = runs[run_idx].0 as usize;
        let mut r = Reg::at(data, bit_pos);
        r.refill(data);
        self.r = r;
        match target_syms {
            Some(0) => {
                self.target_rem = 0;
                self.is_last = false;
                self.active = false;
            }
            Some(n) => {
                self.target_rem = n;
                self.is_last = false;
                self.active = true;
            }
            None => {
                self.target_rem = usize::MAX;
                self.is_last = true;
                self.active = true;
            }
        }
    }

    /// Symbols currently safe to decode in one run-constant span (`min(rem_in_run, target_rem)`).
    #[inline(always)]
    fn span_rem(&self) -> usize {
        self.rem_in_run.min(self.target_rem)
    }

    #[inline(always)]
    fn consume_syms(&mut self, n: usize) {
        self.rem_in_run -= n;
        if !self.is_last {
            self.target_rem -= n;
        }
    }

    /// Handle one slow-path / tail / chunk-flush / run-transition event on this lane.
    #[inline(never)]
    fn step_slow_or_advance(&mut self, data: &[u8], tables: &[Huff; MAX_GROUPS], runs: &[(u8, u16)]) {
        if !self.active {
            return;
        }
        if self.ck > CHUNK_STOP {
            self.patches.flush(&self.chunk[..self.ck], &mut self.out);
            self.ck = 0;
        }

        // If span_rem >= 12 and we broke out due to a slow entry or EOF refill, decode one slow symbol.
        let mut srem = self.span_rem();
        if srem >= 12 {
            let t = &tables[self.cur_g];
            if self.r.live < LUT_BITS {
                self.r.refill(data);
            }
            let e = t.lut[self.r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                // Refill boundary near EOF: take 1 entry safely
                self.r.skip_short_shl_low4(e);
                let idx = self.ck & CHUNK_MASK;
                self.chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                self.ck += c;
                self.consume_syms(c);
                self.r.refill(data);
            } else {
                let s = if (e & SYM256) != 0 {
                    self.r.skip_short(e & 63);
                    Ok(256u16)
                } else if (e & SUB_PTR) != 0 {
                    let (res, after) = t.decode_entry_slow(e, self.r, data);
                    self.r = after;
                    res
                } else {
                    let (res, after) = t.decode_entry_slow(e, self.r, data);
                    self.r = after;
                    res
                };
                match s {
                    Ok(sym) if sym == t.eob => {
                        self.patches.flush(&self.chunk[..self.ck], &mut self.out);
                        self.ck = 0;
                        if self.r.overran(data) {
                            self.failed = Some(ErrorKind::Truncated);
                        } else {
                            self.done_eob = true;
                        }
                        self.active = false;
                        return;
                    }
                    Ok(sym) => {
                        if sym > 255 {
                            self.patches.push(self.ck);
                        }
                        self.chunk[self.ck & CHUNK_MASK] = sym as u8;
                        self.ck += 1;
                        self.consume_syms(1);
                    }
                    Err(err) => {
                        self.failed = Some(err);
                        self.active = false;
                        return;
                    }
                }
            }
            if self.ck > CHUNK_STOP {
                self.patches.flush(&self.chunk[..self.ck], &mut self.out);
                self.ck = 0;
            }
            srem = self.span_rem();
            if srem >= 12 {
                self.r.refill(data);
                return;
            }
        }

        // Finish `< 12` tail of current run (or of this lane's target_rem).
        let t = &tables[self.cur_g];
        while srem > 0 {
            if self.r.live < LUT_BITS {
                self.r.refill(data);
            }
            let e = t.lut[self.r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                if srem >= 3 {
                    self.r.skip_short_shl_low4(e);
                    let idx = self.ck & CHUNK_MASK;
                    self.chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    self.ck += c;
                    self.consume_syms(c);
                    srem -= c;
                } else {
                    let s1 = ((e >> SYM1) & 0xff) as usize;
                    self.r.skip_short(t.sym_len[s1] as u32);
                    self.chunk[self.ck & CHUNK_MASK] = s1 as u8;
                    self.ck += 1;
                    self.consume_syms(1);
                    srem -= 1;
                }
            } else {
                let s = if (e & SYM256) != 0 {
                    self.r.skip_short(e & 63);
                    Ok(256u16)
                } else {
                    let (res, after) = t.decode_entry_slow(e, self.r, data);
                    self.r = after;
                    res
                };
                match s {
                    Ok(sym) if sym == t.eob => {
                        self.patches.flush(&self.chunk[..self.ck], &mut self.out);
                        self.ck = 0;
                        if self.r.overran(data) {
                            self.failed = Some(ErrorKind::Truncated);
                        } else {
                            self.done_eob = true;
                        }
                        self.active = false;
                        return;
                    }
                    Ok(sym) => {
                        if sym > 255 {
                            self.patches.push(self.ck);
                        }
                        self.chunk[self.ck & CHUNK_MASK] = sym as u8;
                        self.ck += 1;
                        self.consume_syms(1);
                        srem -= 1;
                    }
                    Err(err) => {
                        self.failed = Some(err);
                        self.active = false;
                        return;
                    }
                }
            }
            if self.ck > CHUNK_STOP {
                self.patches.flush(&self.chunk[..self.ck], &mut self.out);
                self.ck = 0;
            }
        }

        if !self.is_last && self.target_rem == 0 {
            self.patches.flush(&self.chunk[..self.ck], &mut self.out);
            self.ck = 0;
            self.active = false;
            return;
        }

        if self.r.pos > data.len() && self.r.overran(data) {
            self.failed = Some(ErrorKind::Truncated);
            self.active = false;
            return;
        }

        // Advance to next coalesced selector run.
        self.run_idx += 1;
        if self.run_idx >= runs.len() {
            self.failed = Some(ErrorKind::SelectorOverrun);
            self.active = false;
            return;
        }
        let (ng, nn) = runs[self.run_idx];
        self.cur_g = ng as usize;
        self.rem_in_run = (nn as usize) * GROUP;
        self.r.refill(data);
    }

    /// Finish this lane solo with fast single-lane BMI2 loop.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    unsafe fn finish_solo_bmi2(
        &mut self,
        data: &[u8],
        tables: &[Huff; MAX_GROUPS],
        runs: &[(u8, u16)],
    ) {
        while self.active {
            let srem = self.span_rem();
            if srem >= 12 {
                let t = &tables[self.cur_g];
                let lut = &t.lut;
                let stop_ck = (self.ck + (srem - 12)).min(CHUNK_STOP);
                let before_ck = self.ck;
                let mut r = self.r;
                r.refill(data);
                let mut ck = self.ck;
                let mut hit_slow = false;
                if t.multi {
                    while ck <= stop_ck {
                        let e0 = lut[r.peek_live(LUT_BITS) as usize];
                        let c0 = (e0 >> CNT_SH) as usize;
                        if c0 == 0 {
                            cold();
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e0);
                        let e1 = lut[r.peek_live(LUT_BITS) as usize];
                        let c1 = (e1 >> CNT_SH) as usize;
                        if c1 == 0 {
                            cold();
                            self.chunk[ck..ck + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                            ck += c0;
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e1);
                        let e2 = lut[r.peek_live(LUT_BITS) as usize];
                        let c2 = (e2 >> CNT_SH) as usize;
                        if c2 == 0 {
                            cold();
                            self.chunk[ck..ck + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                            self.chunk[ck + c0..ck + c0 + 4]
                                .copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                            ck += c0 + c1;
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e2);
                        let e3 = lut[r.peek_live(LUT_BITS) as usize];
                        if !r.refill_inbounds(data) {
                            self.chunk[ck..ck + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                            self.chunk[ck + c0..ck + c0 + 4]
                                .copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                            self.chunk[ck + c0 + c1..ck + c0 + c1 + 4]
                                .copy_from_slice(&(e2 >> SYM1).to_le_bytes());
                            ck += c0 + c1 + c2;
                            hit_slow = true;
                            break;
                        }
                        let c3 = (e3 >> CNT_SH) as usize;
                        if c3 == 0 {
                            cold();
                            self.chunk[ck..ck + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                            self.chunk[ck + c0..ck + c0 + 4]
                                .copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                            self.chunk[ck + c0 + c1..ck + c0 + c1 + 4]
                                .copy_from_slice(&(e2 >> SYM1).to_le_bytes());
                            ck += c0 + c1 + c2;
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e3);
                        let batch: &mut [u8; 20] = (&mut self.chunk[ck..ck + 20]).try_into().unwrap();
                        batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                        batch[c0..c0 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                        let c01 = c0 + c1;
                        batch[c01..c01 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
                        let c012 = c01 + c2;
                        batch[c012..c012 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
                        ck += c012 + c3;
                    }
                } else {
                    while ck <= stop_ck {
                        let e0 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e0 >> CNT_SH) == 0 {
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e0);
                        self.chunk[ck] = (e0 >> SYM1) as u8;
                        ck += 1;
                        let e1 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e1 >> CNT_SH) == 0 {
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e1);
                        self.chunk[ck] = (e1 >> SYM1) as u8;
                        ck += 1;
                        let e2 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e2 >> CNT_SH) == 0 {
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e2);
                        self.chunk[ck] = (e2 >> SYM1) as u8;
                        ck += 1;
                        let e3 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e3 >> CNT_SH) == 0 {
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e3);
                        self.chunk[ck] = (e3 >> SYM1) as u8;
                        ck += 1;
                        let e4 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e4 >> CNT_SH) == 0 {
                            hit_slow = true;
                            break;
                        }
                        r.skip_short_shl_low4(e4);
                        self.chunk[ck] = (e4 >> SYM1) as u8;
                        ck += 1;
                        if !r.refill_inbounds(data) {
                            hit_slow = true;
                            break;
                        }
                    }
                }
                self.r = r;
                self.ck = ck;
                self.consume_syms(ck - before_ck);
                if self.ck > CHUNK_STOP {
                    self.patches.flush(&self.chunk[..self.ck], &mut self.out);
                    self.ck = 0;
                }
                if !hit_slow && self.span_rem() >= 12 {
                    continue;
                }
            }
            self.step_slow_or_advance(data, tables, runs);
        }
    }
}

// ============================================================================
// Zero-Call BMI2 Leaf Kernels: K = 2, K = 3, K = 4 Shared-L1d Intra-Block
// ============================================================================

/// Zero-call BMI2 2-lane leaf: both lanes read from the SAME block's `<= 24 KiB` L1d tables!
/// Caller guarantees `r_a.live >= 56` and `r_b.live >= 56` on entry (zero `refill_slow` in leaf).
/// Returns bitmask of lanes that hit a slow entry / EOF refill (`bit 0 = lane a`, `bit 1 = lane b`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_multi_bmi2(
    data: &[u8],
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    r_a: &mut Reg,
    r_b: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ck_a: &mut usize,
    ck_b: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> u32 {
    let mut ra = *r_a;
    let mut rb = *r_b;
    let mut ca = *ck_a;
    let mut cb = *ck_b;
    let mut slow = 0u32;

    macro_rules! pair_step {
        ($refill:expr) => {{
            let ea = lut_a[ra.peek_live(LUT_BITS) as usize];
            let eb = lut_b[rb.peek_live(LUT_BITS) as usize];
            if $refill {
                let ok_a = ra.refill_inbounds(data);
                let ok_b = rb.refill_inbounds(data);
                if !(ok_a & ok_b) {
                    cold();
                    if !ok_a {
                        slow |= 1;
                    }
                    if !ok_b {
                        slow |= 2;
                    }
                    break;
                }
            }
            let c0 = (ea >> CNT_SH) as usize;
            let c1 = (eb >> CNT_SH) as usize;
            if (c0 != 0) & (c1 != 0) {
                ra.skip_short_shl_low4(ea);
                rb.skip_short_shl_low4(eb);
                let ia = ca & CHUNK_MASK;
                let ib = cb & CHUNK_MASK;
                chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                chunk_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                ca += c0;
                cb += c1;
            } else {
                cold();
                if c0 == 0 {
                    slow |= 1;
                }
                if c1 == 0 {
                    slow |= 2;
                }
                break;
            }
        }};
    }

    while ca <= stop_a && cb <= stop_b {
        pair_step!(false);
        pair_step!(false);
        pair_step!(false);
        pair_step!(true);
    }

    *r_a = ra;
    *r_b = rb;
    *ck_a = ca;
    *ck_b = cb;
    slow
}

/// Zero-call BMI2 2-lane leaf for `!multi` (`K = 1`) tables (5 steps per refill, byte stores).
/// Caller guarantees `r_a.live >= 56` and `r_b.live >= 56` on entry.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_single_bmi2(
    data: &[u8],
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    r_a: &mut Reg,
    r_b: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ck_a: &mut usize,
    ck_b: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> u32 {
    let mut ra = *r_a;
    let mut rb = *r_b;
    let mut ca = *ck_a;
    let mut cb = *ck_b;
    let mut slow = 0u32;

    while ca <= stop_a && cb <= stop_b {
        let ba: &mut [u8; 8] = (&mut chunk_a[ca..ca + 8]).try_into().unwrap();
        let bb: &mut [u8; 8] = (&mut chunk_b[cb..cb + 8]).try_into().unwrap();
        let mut done = 0usize;
        for step in 0..5 {
            let ea = lut_a[ra.peek_live(LUT_BITS) as usize];
            let eb = lut_b[rb.peek_live(LUT_BITS) as usize];
            if (ea >> CNT_SH) == 0 || (eb >> CNT_SH) == 0 {
                cold();
                if (ea >> CNT_SH) == 0 {
                    slow |= 1;
                }
                if (eb >> CNT_SH) == 0 {
                    slow |= 2;
                }
                break;
            }
            ra.skip_short_shl_low4(ea);
            rb.skip_short_shl_low4(eb);
            ba[step] = (ea >> SYM1) as u8;
            bb[step] = (eb >> SYM1) as u8;
            done = step + 1;
        }
        ca += done;
        cb += done;
        if slow != 0 {
            break;
        }
        let ok_a = ra.refill_inbounds(data);
        let ok_b = rb.refill_inbounds(data);
        if !ok_a || !ok_b {
            if !ok_a {
                slow |= 1;
            }
            if !ok_b {
                slow |= 2;
            }
            break;
        }
    }
    *r_a = ra;
    *r_b = rb;
    *ck_a = ca;
    *ck_b = cb;
    slow
}

/// Clean 3-lane leaf (no ambiguity on partial commit).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_3lane_clean_bmi2(
    data: &[u8],
    luts: [&[u32; 1024]; 3],
    rs: &mut [Reg; 3],
    chunks: [&mut [u8; CHUNK_LEN]; 3],
    cks: &mut [usize; 3],
    stops: [usize; 3],
) -> u32 {
    let mut slow = 0u32;
    for r in rs.iter_mut() {
        r.refill(data);
    }
    while cks[0] <= stops[0] && cks[1] <= stops[1] && cks[2] <= stops[2] {
        let mut b0 = rs[0].buf;
        let mut b1 = rs[1].buf;
        let mut b2 = rs[2].buf;
        let mut bits0 = 0u32;
        let mut bits1 = 0u32;
        let mut bits2 = 0u32;
        let mut d0 = 0usize;
        let mut d1 = 0usize;
        let mut d2 = 0usize;

        for _ in 0..4 {
            let e0 = luts[0][(b0 >> 54) as usize];
            let e1 = luts[1][(b1 >> 54) as usize];
            let e2 = luts[2][(b2 >> 54) as usize];
            let c0 = (e0 >> CNT_SH) as usize;
            let c1 = (e1 >> CNT_SH) as usize;
            let c2 = (e2 >> CNT_SH) as usize;
            if c0 == 0 || c1 == 0 || c2 == 0 {
                cold();
                if c0 == 0 {
                    slow |= 1;
                }
                if c1 == 0 {
                    slow |= 2;
                }
                if c2 == 0 {
                    slow |= 4;
                }
                break;
            }
            b0 = b0.wrapping_shl(e0);
            b1 = b1.wrapping_shl(e1);
            b2 = b2.wrapping_shl(e2);
            bits0 += e0 & 15;
            bits1 += e1 & 15;
            bits2 += e2 & 15;
            let p0 = cks[0] + d0;
            let p1 = cks[1] + d1;
            let p2 = cks[2] + d2;
            chunks[0][p0..p0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
            chunks[1][p1..p1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
            chunks[2][p2..p2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
            d0 += c0;
            d1 += c1;
            d2 += c2;
        }
        rs[0].buf = b0;
        rs[0].live -= bits0;
        rs[1].buf = b1;
        rs[1].live -= bits1;
        rs[2].buf = b2;
        rs[2].live -= bits2;
        cks[0] += d0;
        cks[1] += d1;
        cks[2] += d2;
        if slow != 0 {
            break;
        }
        let ok0 = rs[0].refill_inbounds(data);
        let ok1 = rs[1].refill_inbounds(data);
        let ok2 = rs[2].refill_inbounds(data);
        if !ok0 || !ok1 || !ok2 {
            if !ok0 {
                slow |= 1;
            }
            if !ok1 {
                slow |= 2;
            }
            if !ok2 {
                slow |= 4;
            }
            break;
        }
    }
    slow
}

/// Zero-call BMI2 4-lane leaf sharing the same block's `<= 24 KiB` L1d tables!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_4lane_clean_bmi2(
    data: &[u8],
    luts: [&[u32; 1024]; 4],
    rs: &mut [Reg; 4],
    chunks: [&mut [u8; CHUNK_LEN]; 4],
    cks: &mut [usize; 4],
    stops: [usize; 4],
) -> u32 {
    let mut slow = 0u32;
    for r in rs.iter_mut() {
        r.refill(data);
    }
    while cks[0] <= stops[0] && cks[1] <= stops[1] && cks[2] <= stops[2] && cks[3] <= stops[3] {
        let mut b0 = rs[0].buf;
        let mut b1 = rs[1].buf;
        let mut b2 = rs[2].buf;
        let mut b3 = rs[3].buf;
        let mut bits0 = 0u32;
        let mut bits1 = 0u32;
        let mut bits2 = 0u32;
        let mut bits3 = 0u32;
        let mut d0 = 0usize;
        let mut d1 = 0usize;
        let mut d2 = 0usize;
        let mut d3 = 0usize;

        for _ in 0..4 {
            let e0 = luts[0][(b0 >> 54) as usize];
            let e1 = luts[1][(b1 >> 54) as usize];
            let e2 = luts[2][(b2 >> 54) as usize];
            let e3 = luts[3][(b3 >> 54) as usize];
            let c0 = (e0 >> CNT_SH) as usize;
            let c1 = (e1 >> CNT_SH) as usize;
            let c2 = (e2 >> CNT_SH) as usize;
            let c3 = (e3 >> CNT_SH) as usize;
            if c0 == 0 || c1 == 0 || c2 == 0 || c3 == 0 {
                cold();
                if c0 == 0 {
                    slow |= 1;
                }
                if c1 == 0 {
                    slow |= 2;
                }
                if c2 == 0 {
                    slow |= 4;
                }
                if c3 == 0 {
                    slow |= 8;
                }
                break;
            }
            b0 = b0.wrapping_shl(e0);
            b1 = b1.wrapping_shl(e1);
            b2 = b2.wrapping_shl(e2);
            b3 = b3.wrapping_shl(e3);
            bits0 += e0 & 15;
            bits1 += e1 & 15;
            bits2 += e2 & 15;
            bits3 += e3 & 15;
            let p0 = cks[0] + d0;
            let p1 = cks[1] + d1;
            let p2 = cks[2] + d2;
            let p3 = cks[3] + d3;
            chunks[0][p0..p0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
            chunks[1][p1..p1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
            chunks[2][p2..p2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
            chunks[3][p3..p3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
            d0 += c0;
            d1 += c1;
            d2 += c2;
            d3 += c3;
        }
        rs[0].buf = b0;
        rs[0].live -= bits0;
        rs[1].buf = b1;
        rs[1].live -= bits1;
        rs[2].buf = b2;
        rs[2].live -= bits2;
        rs[3].buf = b3;
        rs[3].live -= bits3;
        cks[0] += d0;
        cks[1] += d1;
        cks[2] += d2;
        cks[3] += d3;
        if slow != 0 {
            break;
        }
        let ok0 = rs[0].refill_inbounds(data);
        let ok1 = rs[1].refill_inbounds(data);
        let ok2 = rs[2].refill_inbounds(data);
        let ok3 = rs[3].refill_inbounds(data);
        if !ok0 || !ok1 || !ok2 || !ok3 {
            if !ok0 {
                slow |= 1;
            }
            if !ok1 {
                slow |= 2;
            }
            if !ok2 {
                slow |= 4;
            }
            if !ok3 {
                slow |= 8;
            }
            break;
        }
    }
    slow
}

/// Reusable scratch holding up to 4 intra-block lanes.
pub struct MultiLaneScratch {
    pub lanes: [SegLane; 4],
}

impl Default for MultiLaneScratch {
    fn default() -> Self {
        Self {
            lanes: std::array::from_fn(|_| SegLane::default()),
        }
    }
}

/// Merge `k` completed lane outputs into a single exact `SymBuf` (`bytes` + ascending `pos256`).
/// Lane 0 is moved into `out` via `swap` (zero copy for lane 0!).
fn merge_lanes(lanes: &mut [SegLane], k: usize, out: &mut SymBuf, eob: u16) -> Result<Reg, ErrorKind> {
    for lane in &mut lanes[..k] {
        if let Some(err) = lane.failed.take() {
            return Err(err);
        }
    }
    if !lanes[k - 1].done_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    std::mem::swap(&mut lanes[0].out, out);
    out.eob = eob;
    let extra_bytes: usize = lanes[1..k].iter().map(|l| l.out.bytes.len()).sum();
    let extra_p256: usize = lanes[1..k].iter().map(|l| l.out.pos256.len()).sum();
    out.bytes.reserve(extra_bytes);
    out.pos256.reserve(extra_p256);
    let mut base = out.bytes.len() as u32;
    for lane in &lanes[1..k] {
        out.bytes.extend_from_slice(&lane.out.bytes);
        for &p in &lane.out.pos256 {
            out.pos256.push(base + p);
        }
        base += lane.out.bytes.len() as u32;
    }
    Ok(lanes[k - 1].r)
}

/// Decode ONE block with `K = 2` shared-L1d interleaved lanes given `1` exact interior checkpoint!
pub fn decode_intrablock_2l(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &BlockScratch,
    cp: Checkpoint,
    ml: &mut MultiLaneScratch,
    out: &mut SymBuf,
) -> Result<Reg, ErrorKind> {
    let runs = &sc.runs[..hdr.n_runs];
    let (l0_slice, rest) = ml.lanes.split_at_mut(1);
    let l0 = &mut l0_slice[0];
    let l1 = &mut rest[0];
    l0.init(
        data,
        hdr.payload_bit,
        0,
        (runs[0].1 as usize) * GROUP,
        runs,
        Some(cp.sym_offset),
        hdr.eob,
    );
    l1.init(data, cp.bit_pos, cp.run_idx, cp.rem_syms, runs, None, hdr.eob);

    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked; all inner span operations are safe Rust.
        unsafe {
            while l0.active && l1.active {
                let s0 = l0.span_rem();
                let s1 = l1.span_rem();
                let t0 = &sc.tables[l0.cur_g];
                let t1 = &sc.tables[l1.cur_g];
                if s0 >= 12 && s1 >= 12 {
                    l0.r.refill(data);
                    l1.r.refill(data);
                    let before0 = l0.ck;
                    let before1 = l1.ck;
                    let slow = if !t0.multi && !t1.multi {
                        let stop0 = (l0.ck + (s0 - 5)).min(CHUNK_STOP);
                        let stop1 = (l1.ck + (s1 - 5)).min(CHUNK_STOP);
                        span_2lane_single_bmi2(
                            data,
                            &t0.lut,
                            &t1.lut,
                            &mut l0.r,
                            &mut l1.r,
                            &mut l0.chunk,
                            &mut l1.chunk,
                            &mut l0.ck,
                            &mut l1.ck,
                            stop0,
                            stop1,
                        )
                    } else {
                        let stop0 = (l0.ck + (s0 - 12)).min(CHUNK_STOP);
                        let stop1 = (l1.ck + (s1 - 12)).min(CHUNK_STOP);
                        span_2lane_multi_bmi2(
                            data,
                            &t0.lut,
                            &t1.lut,
                            &mut l0.r,
                            &mut l1.r,
                            &mut l0.chunk,
                            &mut l1.chunk,
                            &mut l0.ck,
                            &mut l1.ck,
                            stop0,
                            stop1,
                        )
                    };
                    l0.consume_syms(l0.ck - before0);
                    l1.consume_syms(l1.ck - before1);
                    if l0.ck > CHUNK_STOP {
                        l0.patches.flush(&l0.chunk[..l0.ck], &mut l0.out);
                        l0.ck = 0;
                    }
                    if l1.ck > CHUNK_STOP {
                        l1.patches.flush(&l1.chunk[..l1.ck], &mut l1.out);
                        l1.ck = 0;
                    }
                    if (slow & 1) != 0 || l0.span_rem() < 12 {
                        l0.step_slow_or_advance(data, &sc.tables, runs);
                    }
                    if (slow & 2) != 0 || l1.span_rem() < 12 {
                        l1.step_slow_or_advance(data, &sc.tables, runs);
                    }
                } else {
                    if s0 < 12 {
                        l0.step_slow_or_advance(data, &sc.tables, runs);
                    }
                    if s1 < 12 {
                        l1.step_slow_or_advance(data, &sc.tables, runs);
                    }
                }
            }
            if l0.active {
                l0.finish_solo_bmi2(data, &sc.tables, runs);
            }
            if l1.active {
                l1.finish_solo_bmi2(data, &sc.tables, runs);
            }
        }
    }
    merge_lanes(&mut ml.lanes, 2, out, hdr.eob)
}

/// Decode ONE block with `K = 3` shared-L1d interleaved lanes given `2` interior checkpoints!
pub fn decode_intrablock_3l(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &BlockScratch,
    cps: &[Checkpoint],
    ml: &mut MultiLaneScratch,
    out: &mut SymBuf,
) -> Result<Reg, ErrorKind> {
    assert_eq!(cps.len(), 2);
    let runs = &sc.runs[..hdr.n_runs];
    ml.lanes[0].init(
        data,
        hdr.payload_bit,
        0,
        (runs[0].1 as usize) * GROUP,
        runs,
        Some(cps[0].sym_offset),
        hdr.eob,
    );
    ml.lanes[1].init(
        data,
        cps[0].bit_pos,
        cps[0].run_idx,
        cps[0].rem_syms,
        runs,
        Some(cps[1].sym_offset - cps[0].sym_offset),
        hdr.eob,
    );
    ml.lanes[2].init(
        data,
        cps[1].bit_pos,
        cps[1].run_idx,
        cps[1].rem_syms,
        runs,
        None,
        hdr.eob,
    );

    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked; zero unsafe inside loop.
        unsafe {
            while ml.lanes[0].active && ml.lanes[1].active && ml.lanes[2].active {
                let s0 = ml.lanes[0].span_rem();
                let s1 = ml.lanes[1].span_rem();
                let s2 = ml.lanes[2].span_rem();
                if s0 >= 12 && s1 >= 12 && s2 >= 12 {
                    let luts = [
                        &sc.tables[ml.lanes[0].cur_g].lut,
                        &sc.tables[ml.lanes[1].cur_g].lut,
                        &sc.tables[ml.lanes[2].cur_g].lut,
                    ];
                    let mut rs = [ml.lanes[0].r, ml.lanes[1].r, ml.lanes[2].r];
                    let before = [ml.lanes[0].ck, ml.lanes[1].ck, ml.lanes[2].ck];
                    let mut cks = before;
                    let stops = [
                        (cks[0] + (s0 - 12)).min(CHUNK_STOP),
                        (cks[1] + (s1 - 12)).min(CHUNK_STOP),
                        (cks[2] + (s2 - 12)).min(CHUNK_STOP),
                    ];
                    let (a0, rest1) = ml.lanes.split_at_mut(1);
                    let (a1, rest2) = rest1.split_at_mut(1);
                    let chunks = [&mut a0[0].chunk, &mut a1[0].chunk, &mut rest2[0].chunk];
                    let slow = span_3lane_clean_bmi2(data, luts, &mut rs, chunks, &mut cks, stops);
                    for k in 0..3 {
                        ml.lanes[k].r = rs[k];
                        ml.lanes[k].ck = cks[k];
                        ml.lanes[k].consume_syms(cks[k] - before[k]);
                        if ml.lanes[k].ck > CHUNK_STOP {
                            let ck = ml.lanes[k].ck;
                            let lane = &mut ml.lanes[k];
                            lane.patches.flush(&lane.chunk[..ck], &mut lane.out);
                            lane.ck = 0;
                        }
                        if (slow & (1 << k)) != 0 || ml.lanes[k].span_rem() < 12 {
                            ml.lanes[k].step_slow_or_advance(data, &sc.tables, runs);
                        }
                    }
                } else {
                    for k in 0..3 {
                        if ml.lanes[k].span_rem() < 12 {
                            ml.lanes[k].step_slow_or_advance(data, &sc.tables, runs);
                        }
                    }
                }
            }
            // Drop down to 2-lane if 2 remain active, then solo!
            for k in 0..3 {
                if ml.lanes[k].active {
                    ml.lanes[k].finish_solo_bmi2(data, &sc.tables, runs);
                }
            }
        }
    }
    merge_lanes(&mut ml.lanes, 3, out, hdr.eob)
}

/// Decode ONE block with `K = 4` shared-L1d interleaved lanes given `3` interior checkpoints!
pub fn decode_intrablock_4l(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &BlockScratch,
    cps: &[Checkpoint],
    ml: &mut MultiLaneScratch,
    out: &mut SymBuf,
) -> Result<Reg, ErrorKind> {
    assert_eq!(cps.len(), 3);
    let runs = &sc.runs[..hdr.n_runs];
    ml.lanes[0].init(
        data,
        hdr.payload_bit,
        0,
        (runs[0].1 as usize) * GROUP,
        runs,
        Some(cps[0].sym_offset),
        hdr.eob,
    );
    ml.lanes[1].init(
        data,
        cps[0].bit_pos,
        cps[0].run_idx,
        cps[0].rem_syms,
        runs,
        Some(cps[1].sym_offset - cps[0].sym_offset),
        hdr.eob,
    );
    ml.lanes[2].init(
        data,
        cps[1].bit_pos,
        cps[1].run_idx,
        cps[1].rem_syms,
        runs,
        Some(cps[2].sym_offset - cps[1].sym_offset),
        hdr.eob,
    );
    ml.lanes[3].init(
        data,
        cps[2].bit_pos,
        cps[2].run_idx,
        cps[2].rem_syms,
        runs,
        None,
        hdr.eob,
    );

    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked; zero unsafe inside loop.
        unsafe {
            while ml.lanes[0].active
                && ml.lanes[1].active
                && ml.lanes[2].active
                && ml.lanes[3].active
            {
                let s0 = ml.lanes[0].span_rem();
                let s1 = ml.lanes[1].span_rem();
                let s2 = ml.lanes[2].span_rem();
                let s3 = ml.lanes[3].span_rem();
                if s0 >= 12 && s1 >= 12 && s2 >= 12 && s3 >= 12 {
                    let luts = [
                        &sc.tables[ml.lanes[0].cur_g].lut,
                        &sc.tables[ml.lanes[1].cur_g].lut,
                        &sc.tables[ml.lanes[2].cur_g].lut,
                        &sc.tables[ml.lanes[3].cur_g].lut,
                    ];
                    let mut rs = [ml.lanes[0].r, ml.lanes[1].r, ml.lanes[2].r, ml.lanes[3].r];
                    let before = [ml.lanes[0].ck, ml.lanes[1].ck, ml.lanes[2].ck, ml.lanes[3].ck];
                    let mut cks = before;
                    let stops = [
                        (cks[0] + (s0 - 12)).min(CHUNK_STOP),
                        (cks[1] + (s1 - 12)).min(CHUNK_STOP),
                        (cks[2] + (s2 - 12)).min(CHUNK_STOP),
                        (cks[3] + (s3 - 12)).min(CHUNK_STOP),
                    ];
                    let (a0, r1) = ml.lanes.split_at_mut(1);
                    let (a1, r2) = r1.split_at_mut(1);
                    let (a2, r3) = r2.split_at_mut(1);
                    let chunks = [
                        &mut a0[0].chunk,
                        &mut a1[0].chunk,
                        &mut a2[0].chunk,
                        &mut r3[0].chunk,
                    ];
                    let slow = span_4lane_clean_bmi2(data, luts, &mut rs, chunks, &mut cks, stops);
                    for k in 0..4 {
                        ml.lanes[k].r = rs[k];
                        ml.lanes[k].ck = cks[k];
                        ml.lanes[k].consume_syms(cks[k] - before[k]);
                        if ml.lanes[k].ck > CHUNK_STOP {
                            let ck = ml.lanes[k].ck;
                            let lane = &mut ml.lanes[k];
                            lane.patches.flush(&lane.chunk[..ck], &mut lane.out);
                            lane.ck = 0;
                        }
                        if (slow & (1 << k)) != 0 || ml.lanes[k].span_rem() < 12 {
                            ml.lanes[k].step_slow_or_advance(data, &sc.tables, runs);
                        }
                    }
                } else {
                    for k in 0..4 {
                        if ml.lanes[k].span_rem() < 12 {
                            ml.lanes[k].step_slow_or_advance(data, &sc.tables, runs);
                        }
                    }
                }
            }
            for k in 0..4 {
                if ml.lanes[k].active {
                    ml.lanes[k].finish_solo_bmi2(data, &sc.tables, runs);
                }
            }
        }
    }
    merge_lanes(&mut ml.lanes, 4, out, hdr.eob)
}

/// Cross-block 2-lane `B=10` comparator (`X2_cross_2l`, reproducing #3196's 48 KiB L1d
/// comparator on two different blocks simultaneously into two `SymBuf`s).
pub fn decode_cross_2l(
    data: &[u8],
    hdr_a: &BlockHeader,
    sc_a: &BlockScratch,
    hdr_b: &BlockHeader,
    sc_b: &BlockScratch,
    ml: &mut MultiLaneScratch,
    out_a: &mut SymBuf,
    out_b: &mut SymBuf,
) -> (Result<Reg, ErrorKind>, Result<Reg, ErrorKind>) {
    let runs_a = &sc_a.runs[..hdr_a.n_runs];
    let runs_b = &sc_b.runs[..hdr_b.n_runs];
    let (l0_s, rest) = ml.lanes.split_at_mut(1);
    let l0 = &mut l0_s[0];
    let l1 = &mut rest[0];
    l0.init(
        data,
        hdr_a.payload_bit,
        0,
        (runs_a[0].1 as usize) * GROUP,
        runs_a,
        None,
        hdr_a.eob,
    );
    l1.init(
        data,
        hdr_b.payload_bit,
        0,
        (runs_b[0].1 as usize) * GROUP,
        runs_b,
        None,
        hdr_b.eob,
    );

    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked.
        unsafe {
            while l0.active && l1.active {
                let s0 = l0.span_rem();
                let s1 = l1.span_rem();
                let t0 = &sc_a.tables[l0.cur_g];
                let t1 = &sc_b.tables[l1.cur_g];
                if s0 >= 12 && s1 >= 12 {
                    l0.r.refill(data);
                    l1.r.refill(data);
                    let before0 = l0.ck;
                    let before1 = l1.ck;
                    let slow = if !t0.multi && !t1.multi {
                        let stop0 = (l0.ck + (s0 - 5)).min(CHUNK_STOP);
                        let stop1 = (l1.ck + (s1 - 5)).min(CHUNK_STOP);
                        span_2lane_single_bmi2(
                            data,
                            &t0.lut,
                            &t1.lut,
                            &mut l0.r,
                            &mut l1.r,
                            &mut l0.chunk,
                            &mut l1.chunk,
                            &mut l0.ck,
                            &mut l1.ck,
                            stop0,
                            stop1,
                        )
                    } else {
                        let stop0 = (l0.ck + (s0 - 12)).min(CHUNK_STOP);
                        let stop1 = (l1.ck + (s1 - 12)).min(CHUNK_STOP);
                        span_2lane_multi_bmi2(
                            data,
                            &t0.lut,
                            &t1.lut,
                            &mut l0.r,
                            &mut l1.r,
                            &mut l0.chunk,
                            &mut l1.chunk,
                            &mut l0.ck,
                            &mut l1.ck,
                            stop0,
                            stop1,
                        )
                    };
                    l0.consume_syms(l0.ck - before0);
                    l1.consume_syms(l1.ck - before1);
                    if l0.ck > CHUNK_STOP {
                        l0.patches.flush(&l0.chunk[..l0.ck], &mut l0.out);
                        l0.ck = 0;
                    }
                    if l1.ck > CHUNK_STOP {
                        l1.patches.flush(&l1.chunk[..l1.ck], &mut l1.out);
                        l1.ck = 0;
                    }
                    if (slow & 1) != 0 || l0.span_rem() < 12 {
                        l0.step_slow_or_advance(data, &sc_a.tables, runs_a);
                    }
                    if (slow & 2) != 0 || l1.span_rem() < 12 {
                        l1.step_slow_or_advance(data, &sc_b.tables, runs_b);
                    }
                } else {
                    if s0 < 12 {
                        l0.step_slow_or_advance(data, &sc_a.tables, runs_a);
                    }
                    if s1 < 12 {
                        l1.step_slow_or_advance(data, &sc_b.tables, runs_b);
                    }
                }
            }
            if l0.active {
                l0.finish_solo_bmi2(data, &sc_a.tables, runs_a);
            }
            if l1.active {
                l1.finish_solo_bmi2(data, &sc_b.tables, runs_b);
            }
        }
    }
    let ra = if let Some(err) = l0.failed.take() {
        Err(err)
    } else if !l0.done_eob {
        Err(ErrorKind::SelectorOverrun)
    } else {
        std::mem::swap(out_a, &mut l0.out);
        Ok(l0.r)
    };
    let rb = if let Some(err) = l1.failed.take() {
        Err(err)
    } else if !l1.done_eob {
        Err(ErrorKind::SelectorOverrun)
    } else {
        std::mem::swap(out_b, &mut l1.out);
        Ok(l1.r)
    };
    (ra, rb)
}

/// Multi-core coarse-packet intra-block parallel decode (`2` threads on one block sharing `&BlockScratch`).
pub fn decode_intrablock_parallel_2t(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &BlockScratch,
    cp: Checkpoint,
    out: &mut SymBuf,
) -> Result<Reg, ErrorKind> {
    let runs = &sc.runs[..hdr.n_runs];
    let tables = &sc.tables;
    let (mut l0, mut l1) = (SegLane::default(), SegLane::default());
    l0.init(
        data,
        hdr.payload_bit,
        0,
        (runs[0].1 as usize) * GROUP,
        runs,
        Some(cp.sym_offset),
        hdr.eob,
    );
    l1.init(data, cp.bit_pos, cp.run_idx, cp.rem_syms, runs, None, hdr.eob);

    std::thread::scope(|s| {
        let h1 = s.spawn(|| {
            #[cfg(target_arch = "x86_64")]
            if std::is_x86_feature_detected!("bmi2") {
                // SAFETY: BMI2 runtime-checked.
                unsafe {
                    l1.finish_solo_bmi2(data, tables, runs);
                }
            }
        });
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("bmi2") {
            // SAFETY: BMI2 runtime-checked.
            unsafe {
                l0.finish_solo_bmi2(data, tables, runs);
            }
        }
        h1.join().unwrap();
    });

    out.clear();
    out.eob = hdr.eob;
    if let Some(err) = l0.failed.take() {
        return Err(err);
    }
    if let Some(err) = l1.failed.take() {
        return Err(err);
    }
    if !l1.done_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    std::mem::swap(out, &mut l0.out);
    out.eob = hdr.eob;
    let b0 = out.bytes.len() as u32;
    out.bytes.reserve(l1.out.bytes.len());
    out.bytes.extend_from_slice(&l1.out.bytes);
    out.pos256.reserve(l1.out.pos256.len());
    for &p in &l1.out.pos256 {
        out.pos256.push(b0 + p);
    }
    Ok(l1.r)
}

/// Overlapped zero-wait 2-thread intra-block decode (`P2_overlap_2t`):
/// - Thread 1 starts decoding Lane 0 (`[0, cut_syms)`) IMMEDIATELY at `t = 0` from `hdr.payload_bit`.
/// - Thread 0 CONCURRENTLY builds Kraft-gated `BookPii2B` (`esc_mass <= 1.56%`) for active tables,
///   scouts to `cut_syms`, and the instant the checkpoint arrives, starts decoding Lane 1 (`[cut_syms, EOB)`).
/// Returns `(result, thread0_cpu_ns, thread1_cpu_ns)` for exact multi-core critical-path accounting.
pub fn decode_intrablock_overlap_2t(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &BlockScratch,
    books: &mut [crate::scout::BookPii2B; MAX_GROUPS],
    ml: &mut MultiLaneScratch,
    cut_pct: usize,
    out: &mut SymBuf,
) -> (Result<Reg, ErrorKind>, u64, u64) {
    let runs = &sc.runs[..hdr.n_runs];
    let tables = &sc.tables;
    let est_syms = hdr.n_sel * GROUP;
    let cut_syms = ((est_syms * cut_pct) / 100).max(GROUP);

    let (l0_s, rest) = ml.lanes.split_at_mut(1);
    let l0 = &mut l0_s[0];
    let l1 = &mut rest[0];
    l0.init(
        data,
        hdr.payload_bit,
        0,
        (runs[0].1 as usize) * GROUP,
        runs,
        Some(cut_syms),
        hdr.eob,
    );

    let mut lane1_ran = false;
    let mut t0_ns = 0u64;
    let mut t1_ns = 0u64;

    std::thread::scope(|s| {
        // Thread 1: IMMEDIATELY decode Lane 0 from `t = 0`!
        let h0 = s.spawn(|| {
            let c1 = crate::scout::thread_cpu_ns();
            #[cfg(target_arch = "x86_64")]
            if std::is_x86_feature_detected!("bmi2") {
                // SAFETY: BMI2 runtime-checked.
                unsafe {
                    l0.finish_solo_bmi2(data, tables, runs);
                }
            }
            crate::scout::thread_cpu_ns() - c1
        });

        // Thread 0: CONCURRENTLY build Kraft-gated `BookPii2B` + scout to `cut_syms` + decode Lane 1!
        let c0 = crate::scout::thread_cpu_ns();
        let mut all_ok = true;
        for g in 0..hdr.n_groups {
            if ((hdr.used_groups >> g) & 1) != 0
                && !books[g].build_gated(&sc.lens[g][..hdr.alpha], 16)
            {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            if let Ok(oc) =
                crate::scout::scout_pii_2b_targets(data, hdr.payload_bit, books, runs, &[cut_syms])
            {
                if let Some(cp) = oc.checkpoints.first().copied() {
                    l1.init(data, cp.bit_pos, cp.run_idx, cp.rem_syms, runs, None, hdr.eob);
                    lane1_ran = true;
                    #[cfg(target_arch = "x86_64")]
                    if std::is_x86_feature_detected!("bmi2") {
                        // SAFETY: BMI2 runtime-checked.
                        unsafe {
                            l1.finish_solo_bmi2(data, tables, runs);
                        }
                    }
                }
            }
        }
        t0_ns = crate::scout::thread_cpu_ns() - c0;
        t1_ns = h0.join().unwrap();
    });

    if let Some(err) = l0.failed.take() {
        return (Err(err), t0_ns, t1_ns);
    }
    if lane1_ran {
        if let Some(err) = l1.failed.take() {
            return (Err(err), t0_ns, t1_ns);
        }
        if !l1.done_eob {
            return (Err(ErrorKind::SelectorOverrun), t0_ns, t1_ns);
        }
        std::mem::swap(out, &mut l0.out);
        out.eob = hdr.eob;
        let b0 = out.bytes.len() as u32;
        out.bytes.reserve(l1.out.bytes.len());
        out.bytes.extend_from_slice(&l1.out.bytes);
        out.pos256.reserve(l1.out.pos256.len());
        for &p in &l1.out.pos256 {
            out.pos256.push(b0 + p);
        }
        return (Ok(l1.r), t0_ns, t1_ns);
    }

    if l0.done_eob {
        std::mem::swap(out, &mut l0.out);
        out.eob = hdr.eob;
        return (Ok(l0.r), t0_ns, t1_ns);
    }

    // Exact fallback (e.g., high-escape Kraft gate rejected like `records.bz2`, unfit book, or malformed):
    let cf = crate::scout::thread_cpu_ns();
    l0.is_last = true;
    l0.target_rem = usize::MAX;
    l0.active = true;
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 runtime-checked.
        unsafe {
            l0.finish_solo_bmi2(data, tables, runs);
        }
    }
    t1_ns += crate::scout::thread_cpu_ns() - cf;
    if let Some(err) = l0.failed.take() {
        return (Err(err), t0_ns, t1_ns);
    }
    if !l0.done_eob {
        return (Err(ErrorKind::SelectorOverrun), t0_ns, t1_ns);
    }
    std::mem::swap(out, &mut l0.out);
    out.eob = hdr.eob;
    (Ok(l0.r), t0_ns, t1_ns)
}
