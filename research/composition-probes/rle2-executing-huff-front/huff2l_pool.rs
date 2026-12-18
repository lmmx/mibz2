#![deny(unsafe_op_in_unsafe_fn)]
//! Attempt 3 Rescue (v2): Unified-BMI2 Rolling 2-Lane Compact `u8` Huffman (`H2L_U10`, `H2L_REG`)
//! and Equal-Core Rolling-2-Lane Pool (`PSHL_2L`) using `F_avx2_5n_64b` parallel discovery,
//! handing exact `CompactSymbols` straight into unmodified production `runs::front_compact` /
//! `decode_owned`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use crate::bits::{Bits, Reg};
use crate::block::{
    self, read_lengths_pub, read_selectors_pub, CompactSymbols, SymBuf, BLOCK_MAGIC, END_MAGIC,
};
use crate::finder_avx2::find_avx2_5n_64b_range;
use crate::packed_huff::{
    PackedTables, Patches, CHUNK_LEN, CHUNK_MASK, CHUNK_STOP, CNT_SH, GROUP, SUB_BAD_U16, SUB_PTR,
    SYM1, SYM256,
};
use crate::pooled::{header_level, read48};
use crate::{bwt, decode_owned, Error, ErrorKind, Kernels, Scratch};

const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
const WINDOW_PER_WORKER: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LutPolicy {
    /// `B=10` (4 KiB) for all active tables (matches production `src/huff.rs` `LUT_BITS=10`).
    Uniform10,
    /// `B=10` (4 KiB) when `min_l <= 5` (`multi`), `B=9` (2 KiB) when `min_l >= 6` (`!multi`,
    /// fitting 12 tables across 2 blocks inside `24 KiB <= 32 KiB` L1d).
    RegimeAware,
}

#[derive(Clone, Copy)]
struct ParsedHeader {
    crc: u32,
    orig_ptr: u32,
    seq_to_unseq: [u8; 256],
    eob: u16,
    max_len: usize,
    n_runs: usize,
}

fn parse_block_header(
    data: &[u8],
    start_bit: u64,
    level: u32,
    policy: LutPolicy,
    runs: &mut [(u8, u16); MAX_SELECTORS],
    tables: &mut PackedTables,
) -> Result<(ParsedHeader, Reg), ErrorKind> {
    if read48(data, start_bit) != Some(BLOCK_MAGIC) {
        return Err(ErrorKind::BadBlockMagic);
    }
    let mut r = Bits::at(data, start_bit + 48).parts().1;
    let crc = r.bits(data, 32);
    if r.bit(data) {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let max_len = (level as usize) * 100_000;
    if (orig_ptr as usize) >= max_len {
        return Err(ErrorKind::BadOrigPtr);
    }

    let in_use_16 = r.bits(data, 16);
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16usize {
        if (in_use_16 & (1u32 << (15 - i))) != 0 {
            let group = r.bits(data, 16);
            for j in 0..16usize {
                if (group & (1u32 << (15 - j))) != 0 {
                    seq_to_unseq[n_in_use] = (i * 16 + j) as u8;
                    n_in_use += 1;
                }
            }
        }
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let eob = (alpha - 1) as u16;

    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if !(1..=MAX_SELECTORS).contains(&n_sel) {
        return Err(ErrorKind::BadSelectors);
    }
    let (n_runs, used_mask) = read_selectors_pub(&mut r, data, n_groups, n_sel, runs)?;

    tables.reset_arena();
    let mut lens = [0u8; 258];
    for g in 0..n_groups {
        read_lengths_pub(&mut r, data, &mut lens[..alpha])?;
        if (used_mask & (1u8 << g)) != 0 {
            let mut min_l = 23u8;
            for &l in &lens[..alpha] {
                if l < min_l {
                    min_l = l;
                }
            }
            if policy == LutPolicy::RegimeAware && min_l >= 6 {
                tables.build_table(g, &lens[..alpha], 9, false, false);
            } else {
                let pairs = min_l <= 5;
                tables.build_table(g, &lens[..alpha], 10, pairs, pairs);
            }
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok((
        ParsedHeader {
            crc,
            orig_ptr,
            seq_to_unseq,
            eob,
            max_len,
            n_runs,
        },
        r,
    ))
}

// ============================================================================
// Lane State & Unified BMI2 Rolling 2-Lane Engine
// ============================================================================

struct Lane {
    tables: PackedTables,
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
    syms: SymBuf,
    hdr: Option<ParsedHeader>,
    r: Reg,
    run_idx: usize,
    rem_syms: usize,
    cur_g: usize,
    ck: usize,
    cand_idx: usize,
    level: u32,
    active: bool,
    done: bool,
    failed: Option<ErrorKind>,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            tables: PackedTables::default(),
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
            syms: SymBuf::default(),
            hdr: None,
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            run_idx: 0,
            rem_syms: 0,
            cur_g: 0,
            ck: 0,
            cand_idx: 0,
            level: 9,
            active: false,
            done: false,
            failed: None,
        }
    }
}

impl Lane {
    fn load(
        &mut self,
        data: &[u8],
        cand_idx: usize,
        start_bit: u64,
        level: u32,
        policy: LutPolicy,
        mut syms: SymBuf,
    ) {
        syms.clear();
        self.patches.clear();
        self.syms = syms;
        self.ck = 0;
        self.cand_idx = cand_idx;
        self.level = level;
        self.done = false;
        self.failed = None;

        match parse_block_header(data, start_bit, level, policy, &mut self.runs, &mut self.tables) {
            Ok((hdr, mut r)) => {
                r.refill(data);
                self.r = r;
                self.run_idx = 0;
                if hdr.n_runs == 0 {
                    self.hdr = None;
                    self.active = false;
                    self.failed = Some(ErrorKind::SelectorOverrun);
                    return;
                }
                let (g, n) = self.runs[0];
                self.cur_g = g as usize;
                self.rem_syms = (n as usize) * GROUP;
                self.hdr = Some(hdr);
                self.active = true;
            }
            Err(e) => {
                self.hdr = None;
                self.active = false;
                self.failed = Some(e);
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn flush_chunk(&mut self) {
        let base = self.syms.bytes.len() as u32;
        self.syms.bytes.extend_from_slice(&self.chunk[..self.ck]);
        self.patches.flush_pos256(base, &mut self.syms.pos256);
        self.ck = 0;
    }

    #[inline(always)]
    fn try_sub_fast(&mut self, e: u32, data: &[u8]) -> bool {
        if (e & SYM256) != 0 {
            self.r.skip_short(e & 63);
            self.patches.push(self.ck);
            self.chunk[self.ck & CHUNK_MASK] = 255;
            self.ck += 1;
            self.rem_syms -= 1;
            return true;
        }
        if (e & SUB_PTR) != 0 {
            let g = self.cur_g;
            let meta = self.tables.meta[g];
            let lut_bits = meta.lut_bits as u32;
            let d_w = (e >> 16) & 15;
            let sub_off = (e & 0xFFFF) as usize;
            let need = lut_bits + d_w;
            if self.r.live < need {
                self.r.refill(data);
            }
            let sub_idx = ((self.r.buf << lut_bits) >> (64 - d_w)) as usize;
            let se = self.tables.cold[g].sub_lut[sub_off + sub_idx];
            if se != SUB_BAD_U16 {
                let sym = se >> 6;
                if sym != meta.eob {
                    self.r.skip_short((se & 63) as u32);
                    self.r.refill(data);
                    if sym > 255 {
                        self.patches.push(self.ck);
                        self.chunk[self.ck & CHUNK_MASK] = 255;
                    } else {
                        self.chunk[self.ck & CHUNK_MASK] = sym as u8;
                    }
                    self.ck += 1;
                    self.rem_syms -= 1;
                    return true;
                }
            }
        }
        false
    }

    #[cold]
    #[inline(never)]
    fn resolve_slow_cold(&mut self, e: u32, data: &[u8]) {
        let g = self.cur_g;
        let eob = self.tables.meta[g].eob;
        let (res, after) = self.tables.decode_entry_slow(g, e, self.r, data);
        self.r = after;
        match res {
            Ok(sym) if sym == eob => {
                self.flush_chunk();
                self.rem_syms = 0;
                if self.r.overran(data) {
                    self.failed = Some(ErrorKind::Truncated);
                } else {
                    self.done = true;
                }
                self.active = false;
            }
            Ok(sym) => {
                if sym > 255 {
                    self.patches.push(self.ck);
                    self.chunk[self.ck & CHUNK_MASK] = 255;
                } else {
                    self.chunk[self.ck & CHUNK_MASK] = sym as u8;
                }
                self.ck += 1;
                self.rem_syms -= 1;
                if self.ck > CHUNK_STOP {
                    self.flush_chunk();
                }
            }
            Err(err) => {
                self.failed = Some(err);
                self.active = false;
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn finish_run_tail_and_advance_cold(&mut self, data: &[u8]) {
        let g = self.cur_g;
        let meta = self.tables.meta[g];
        let shift = meta.shift as u32;
        let off = meta.off as usize;
        if self.ck > CHUNK_STOP {
            self.flush_chunk();
        }
        while self.rem_syms > 0 {
            if self.r.live < 10 {
                self.r.refill(data);
            }
            let e = self.tables.arena[off + ((self.r.buf >> shift) as usize)];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                if self.rem_syms >= 3 {
                    self.r.skip_short_shl_low4(e);
                    let idx = self.ck & CHUNK_MASK;
                    self.chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    self.ck += c;
                    self.rem_syms -= c;
                } else {
                    let s1 = ((e >> SYM1) & 0xff) as usize;
                    let sl = self.tables.cold[g].sym_len[s1] as u32;
                    self.r.skip_short(sl);
                    self.chunk[self.ck & CHUNK_MASK] = s1 as u8;
                    self.ck += 1;
                    self.rem_syms -= 1;
                }
            } else if !self.try_sub_fast(e, data) {
                self.resolve_slow_cold(e, data);
                if !self.active {
                    return;
                }
            }
            if self.ck > CHUNK_STOP {
                self.flush_chunk();
            }
        }
        if self.r.pos > data.len() && self.r.overran(data) {
            self.failed = Some(ErrorKind::Truncated);
            self.active = false;
            return;
        }
        self.run_idx += 1;
        let n_runs = self.hdr.as_ref().unwrap().n_runs;
        if self.run_idx >= n_runs {
            self.failed = Some(ErrorKind::SelectorOverrun);
            self.active = false;
            return;
        }
        let (ng, nn) = self.runs[self.run_idx];
        self.cur_g = ng as usize;
        self.rem_syms = (nn as usize) * GROUP;
        self.r.refill(data);
    }

    fn take_result(&mut self) -> (usize, u32, Result<(CompactSymbols, u64), ErrorKind>, Option<SymBuf>) {
        let syms = std::mem::take(&mut self.syms);
        let idx = self.cand_idx;
        let lvl = self.level;
        if self.done {
            let hdr = self.hdr.take().unwrap();
            let end_bit = self.r.bit_pos();
            (
                idx,
                lvl,
                Ok((
                    CompactSymbols {
                        crc: hdr.crc,
                        orig_ptr: hdr.orig_ptr,
                        seq_to_unseq: hdr.seq_to_unseq,
                        syms,
                        eob: hdr.eob,
                        max_len: hdr.max_len,
                    },
                    end_bit,
                )),
                None,
            )
        } else {
            let err = self.failed.take().unwrap_or(ErrorKind::Truncated);
            (idx, lvl, Err(err), Some(syms))
        }
    }
}

struct SpanCtx2 {
    ra: Reg,
    rb: Reg,
    cka: usize,
    ckb: usize,
    stop_a: usize,
    stop_b: usize,
}

#[inline(always)]
fn span_2lane_multi_core<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ctx: &mut SpanCtx2,
) -> Option<(u32, u32)> {
    let mut ra = ctx.ra;
    let mut rb = ctx.rb;
    let mut cka = ctx.cka;
    let mut ckb = ctx.ckb;
    let stop_a = ctx.stop_a;
    let stop_b = ctx.stop_b;
    let mut slow = None;
    'lp: while cka <= stop_a && ckb <= stop_b {
        macro_rules! step {
            ($do_refill:expr) => {{
                let ea = lut_a[(ra.buf >> SHA) as usize];
                let eb = lut_b[(rb.buf >> SHB) as usize];
                if $do_refill {
                    if !ra.refill_inbounds(data) || !rb.refill_inbounds(data) {
                        break 'lp;
                    }
                }
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    let ia = cka & CHUNK_MASK;
                    let ib = ckb & CHUNK_MASK;
                    chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                    chunk_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                    cka += ca;
                    ckb += cb;
                } else {
                    slow = Some((ea, eb));
                    break 'lp;
                }
            }};
        }
        step!(false);
        step!(false);
        step!(false);
        step!(true);
    }
    ctx.ra = ra;
    ctx.rb = rb;
    ctx.cka = cka;
    ctx.ckb = ckb;
    slow
}

#[inline(always)]
fn span_2lane_single_core<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ctx: &mut SpanCtx2,
) -> Option<(u32, u32)> {
    let mut ra = ctx.ra;
    let mut rb = ctx.rb;
    let mut cka = ctx.cka;
    let mut ckb = ctx.ckb;
    let stop_a = ctx.stop_a;
    let stop_b = ctx.stop_b;
    let mut slow = None;
    'lp: while cka <= stop_a && ckb <= stop_b {
        macro_rules! step {
            () => {{
                let ea = lut_a[(ra.buf >> SHA) as usize];
                let eb = lut_b[(rb.buf >> SHB) as usize];
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    chunk_a[cka & CHUNK_MASK] = (ea >> SYM1) as u8;
                    chunk_b[ckb & CHUNK_MASK] = (eb >> SYM1) as u8;
                    cka += 1;
                    ckb += 1;
                } else {
                    slow = Some((ea, eb));
                    break 'lp;
                }
            }};
        }
        step!();
        step!();
        step!();
        step!();
        step!();
        if !ra.refill_inbounds(data) || !rb.refill_inbounds(data) {
            break 'lp;
        }
    }
    ctx.ra = ra;
    ctx.rb = rb;
    ctx.cka = cka;
    ctx.ckb = ckb;
    slow
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_multi_leaf_bmi2<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ctx: &mut SpanCtx2,
) -> Option<(u32, u32)> {
    span_2lane_multi_core::<SHA, SHB>(lut_a, lut_b, chunk_a, chunk_b, data, ctx)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_single_leaf_bmi2<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ctx: &mut SpanCtx2,
) -> Option<(u32, u32)> {
    span_2lane_single_core::<SHA, SHB>(lut_a, lut_b, chunk_a, chunk_b, data, ctx)
}

/// Core 2-lane lockstep driver dispatching to tiny zero-spill BMI2 leaves.
#[inline(always)]
fn drive_2lane_until_one_done_inner<const BMI2: bool>(a: &mut Lane, b: &mut Lane, data: &[u8]) {
    let data_len = data.len();
    let safe_pos_lim = data_len.saturating_sub(32);

    while a.active && b.active {
        if a.ck > CHUNK_STOP {
            a.flush_chunk();
        }
        if b.ck > CHUNK_STOP {
            b.flush_chunk();
        }
        let ma = a.tables.meta[a.cur_g];
        let mb = b.tables.meta[b.cur_g];
        let both_single = !ma.multi && !mb.multi;
        let most = if both_single { 5usize } else { 12usize };

        if a.rem_syms < most || a.r.pos > safe_pos_lim {
            a.finish_run_tail_and_advance_cold(data);
            continue;
        }
        if b.rem_syms < most || b.r.pos > safe_pos_lim {
            b.finish_run_tail_and_advance_cold(data);
            continue;
        }
        if both_single {
            a.r.refill(data);
            b.r.refill(data);
        } else {
            if a.r.live < 46 {
                a.r.refill(data);
            }
            if b.r.live < 46 {
                b.r.refill(data);
            }
        }
        if a.r.pos > safe_pos_lim {
            a.finish_run_tail_and_advance_cold(data);
            continue;
        }
        if b.r.pos > safe_pos_lim {
            b.finish_run_tail_and_advance_cold(data);
            continue;
        }

        let stop_a = (a.ck + (a.rem_syms - most)).min(CHUNK_STOP);
        let stop_b = (b.ck + (b.rem_syms - most)).min(CHUNK_STOP);
        let before_a = a.ck;
        let before_b = b.ck;
        let off_a = ma.off as usize;
        let off_b = mb.off as usize;
        let lut_a: &[u32; 1024] = (&a.tables.arena[off_a..off_a + 1024]).try_into().unwrap();
        let lut_b: &[u32; 1024] = (&b.tables.arena[off_b..off_b + 1024]).try_into().unwrap();
        let mut ctx = SpanCtx2 {
            ra: a.r,
            rb: b.r,
            cka: a.ck,
            ckb: b.ck,
            stop_a,
            stop_b,
        };

        let slow = if both_single {
            match (ma.shift, mb.shift) {
                (55, 55) => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_single_leaf_bmi2::<55, 55>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_single_core::<55, 55>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_single_core::<55, 55>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
                _ => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_single_leaf_bmi2::<54, 54>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_single_core::<54, 54>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_single_core::<54, 54>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
            }
        } else {
            match (ma.shift, mb.shift) {
                (54, 54) => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_multi_leaf_bmi2::<54, 54>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_multi_core::<54, 54>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_multi_core::<54, 54>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
                (54, 55) => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_multi_leaf_bmi2::<54, 55>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_multi_core::<54, 55>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_multi_core::<54, 55>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
                (55, 54) => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_multi_leaf_bmi2::<55, 54>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_multi_core::<55, 54>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_multi_core::<55, 54>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
                _ => {
                    #[cfg(target_arch = "x86_64")]
                    if BMI2 {
                        // SAFETY: caller verified BMI2 feature support.
                        unsafe {
                            span_2lane_multi_leaf_bmi2::<55, 55>(
                                lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                            )
                        }
                    } else {
                        span_2lane_multi_core::<55, 55>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                        )
                    }
                    #[cfg(not(target_arch = "x86_64"))]
                    span_2lane_multi_core::<55, 55>(
                        lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut ctx,
                    )
                }
            }
        };

        a.r = ctx.ra;
        b.r = ctx.rb;
        a.ck = ctx.cka;
        b.ck = ctx.ckb;
        a.rem_syms -= ctx.cka - before_a;
        b.rem_syms -= ctx.ckb - before_b;

        if let Some((ea, eb)) = slow {
            let ca = (ea >> CNT_SH) as usize;
            if ca != 0 {
                a.r.skip_short_shl_low4(ea);
                let ia = a.ck & CHUNK_MASK;
                if both_single {
                    a.chunk[ia] = (ea >> SYM1) as u8;
                } else {
                    a.chunk[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                }
                a.ck += ca;
                a.rem_syms -= ca;
            } else if !a.try_sub_fast(ea, data) {
                a.resolve_slow_cold(ea, data);
            }

            let cb = (eb >> CNT_SH) as usize;
            if cb != 0 {
                b.r.skip_short_shl_low4(eb);
                let ib = b.ck & CHUNK_MASK;
                if both_single {
                    b.chunk[ib] = (eb >> SYM1) as u8;
                } else {
                    b.chunk[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                }
                b.ck += cb;
                b.rem_syms -= cb;
            } else if !b.try_sub_fast(eb, data) {
                b.resolve_slow_cold(eb, data);
            }
        }
    }
}

/// Finish a single lane inside one `#[target_feature(enable = "bmi2")]` frame.
#[inline(always)]
fn drive_1lane_solo_inner(a: &mut Lane, data: &[u8]) {
    let data_len = data.len();
    let safe_pos_lim = data_len.saturating_sub(32);

    while a.active {
        if a.ck > CHUNK_STOP {
            a.flush_chunk();
        }
        let ma = a.tables.meta[a.cur_g];
        let most = if ma.multi { 12usize } else { 5usize };
        if a.rem_syms < most || a.r.pos > safe_pos_lim {
            a.finish_run_tail_and_advance_cold(data);
            continue;
        }
        if a.r.live < 46 {
            a.r.refill(data);
            if a.r.pos > safe_pos_lim {
                a.finish_run_tail_and_advance_cold(data);
                continue;
            }
        }
        let stop_a = (a.ck + (a.rem_syms - most)).min(CHUNK_STOP);
        let before_a = a.ck;
        let off_a = ma.off as usize;
        let lut_a: &[u32; 1024] = (&a.tables.arena[off_a..off_a + 1024]).try_into().unwrap();
        let chunk_a: &mut [u8; CHUNK_LEN] = &mut a.chunk;
        let mut ra = a.r;
        let mut cka = a.ck;
        let mut slow: Option<u32> = None;

        if ma.multi {
            'lp: while cka <= stop_a {
                macro_rules! step {
                    ($do_refill:expr) => {{
                        let ea = lut_a[(ra.buf >> 54) as usize];
                        if $do_refill {
                            if !ra.refill_inbounds(data) {
                                break 'lp;
                            }
                        }
                        let ca = (ea >> CNT_SH) as usize;
                        if ca != 0 {
                            ra.skip_short_shl_low4(ea);
                            let ia = cka & CHUNK_MASK;
                            chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                            cka += ca;
                        } else {
                            slow = Some(ea);
                            break 'lp;
                        }
                    }};
                }
                step!(false);
                step!(false);
                step!(false);
                step!(true);
            }
        } else {
            let sh_a = (ma.shift as u32).clamp(54, 57);
            'lp: while cka <= stop_a {
                macro_rules! step {
                    () => {{
                        let ea = lut_a[(ra.buf >> sh_a) as usize];
                        let ca = (ea >> CNT_SH) as usize;
                        if ca != 0 {
                            ra.skip_short_shl_low4(ea);
                            chunk_a[cka & CHUNK_MASK] = (ea >> SYM1) as u8;
                            cka += 1;
                        } else {
                            slow = Some(ea);
                            break 'lp;
                        }
                    }};
                }
                step!();
                step!();
                step!();
                step!();
                step!();
                if !ra.refill_inbounds(data) {
                    break 'lp;
                }
            }
        }

        a.r = ra;
        a.ck = cka;
        a.rem_syms -= cka - before_a;

        if let Some(ea) = slow {
            if !a.try_sub_fast(ea, data) {
                a.resolve_slow_cold(ea, data);
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn drive_2lane_until_one_done_bmi2(a: &mut Lane, b: &mut Lane, data: &[u8]) {
    drive_2lane_until_one_done_inner::<true>(a, b, data);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn drive_1lane_solo_bmi2(a: &mut Lane, data: &[u8]) {
    drive_1lane_solo_inner(a, data);
}

pub struct Rolling2L {
    a: Lane,
    b: Lane,
    bmi2: bool,
}

impl Default for Rolling2L {
    fn default() -> Self {
        #[cfg(target_arch = "x86_64")]
        let bmi2 = std::is_x86_feature_detected!("bmi2");
        #[cfg(not(target_arch = "x86_64"))]
        let bmi2 = false;
        Self {
            a: Lane::default(),
            b: Lane::default(),
            bmi2,
        }
    }
}

impl Rolling2L {
    #[inline]
    fn drive_pair(&mut self, data: &[u8]) {
        #[cfg(target_arch = "x86_64")]
        if self.bmi2 {
            // SAFETY: runtime `bmi2` check guarantees BMI2 support.
            unsafe { drive_2lane_until_one_done_bmi2(&mut self.a, &mut self.b, data) };
            return;
        }
        drive_2lane_until_one_done_inner::<false>(&mut self.a, &mut self.b, data);
    }

    #[inline]
    fn drive_solo_a(&mut self, data: &[u8]) {
        #[cfg(target_arch = "x86_64")]
        if self.bmi2 {
            // SAFETY: runtime `bmi2` check guarantees BMI2 support.
            unsafe { drive_1lane_solo_bmi2(&mut self.a, data) };
            return;
        }
        drive_1lane_solo_inner(&mut self.a, data);
    }

    #[inline]
    fn drive_solo_b(&mut self, data: &[u8]) {
        #[cfg(target_arch = "x86_64")]
        if self.bmi2 {
            // SAFETY: runtime `bmi2` check guarantees BMI2 support.
            unsafe { drive_1lane_solo_bmi2(&mut self.b, data) };
            return;
        }
        drive_1lane_solo_inner(&mut self.b, data);
    }
}

// ============================================================================
// Parallel AVX2 Block-Magic Discovery (`F_avx2_5n_64b`)
// ============================================================================

pub fn block_magics_avx2(data: &[u8], threads: usize) -> Vec<u64> {
    let threads = threads.max(1);
    if threads == 1 || data.len() < 4096 {
        let mut out = Vec::new();
        find_avx2_5n_64b_range(data, 0, data.len(), &mut out);
        return out;
    }
    let last_even = data.len() & !1usize;
    let stripe = (last_even.div_ceil(threads).div_ceil(2).max(1)) * 2;
    let bounds: Vec<(usize, usize)> = (0..threads)
        .map(|t| ((t * stripe).min(last_even), ((t + 1) * stripe).min(last_even)))
        .collect();
    let parts: Vec<Vec<u64>> = std::thread::scope(|s| {
        let hs: Vec<_> = bounds
            .iter()
            .map(|&(a, b)| {
                s.spawn(move || {
                    let mut v = Vec::new();
                    find_avx2_5n_64b_range(data, a, b, &mut v);
                    v
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    parts.concat()
}

// ============================================================================
// Fully Paid Equal-Core Rolling-2-Lane Pool (`PSHL_2L`)
// ============================================================================

struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

struct State {
    results: Vec<Option<Option<Done>>>,
    base: usize,
    free: Vec<Vec<u8>>,
}

struct Pool2L<'a> {
    data: &'a [u8],
    cands: Vec<u64>,
    levels: Vec<u32>,
    policy: LutPolicy,
    next: AtomicUsize,
    stop: AtomicBool,
    window: usize,
    state: Mutex<State>,
    moved: Condvar,
}

impl<'a> Pool2L<'a> {
    fn new(data: &'a [u8], workers: usize, policy: LutPolicy) -> Self {
        let cands = block_magics_avx2(data, workers);
        let mut last = None;
        let levels: Vec<u32> = cands
            .iter()
            .map(|&c| {
                if let Some(l) = header_level(data, c) {
                    last = Some(l);
                }
                last.unwrap_or(9)
            })
            .collect();
        let n = cands.len();
        Pool2L {
            data,
            cands,
            levels,
            policy,
            next: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            window: WINDOW_PER_WORKER * workers,
            state: Mutex::new(State {
                results: (0..n).map(|_| None).collect(),
                base: 0,
                free: Vec::new(),
            }),
            moved: Condvar::new(),
        }
    }

    fn claim_one(&self) -> Option<(usize, Option<Vec<u8>>)> {
        let n = self.cands.len();
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= n || self.stop.load(Ordering::Acquire) {
                return None;
            }
            let mut st = self.state.lock().unwrap();
            while i >= st.base + self.window && !self.stop.load(Ordering::Acquire) {
                st = self.moved.wait(st).unwrap();
            }
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if i < st.base {
                continue;
            }
            return Some((i, st.free.pop()));
        }
    }

    /// Non-blocking second-lane claim (never stalls the already-loaded lane!).
    fn try_claim_second(&self) -> Option<(usize, Option<Vec<u8>>)> {
        let n = self.cands.len();
        let mut st = self.state.lock().unwrap();
        if self.stop.load(Ordering::Acquire) {
            return None;
        }
        let cur = self.next.load(Ordering::Relaxed);
        if cur >= n || cur >= st.base + self.window {
            return None;
        }
        let i = self.next.fetch_add(1, Ordering::Relaxed);
        if i >= n {
            return None;
        }
        Some((i, st.free.pop()))
    }

    fn worker(&self, k: Kernels) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut eng = Rolling2L::default();
        let mut syms_a = SymBuf::default();
        let mut syms_b = SymBuf::default();
        let mut out_a: Option<Vec<u8>> = None;
        let mut out_b: Option<Vec<u8>> = None;

        let finish_and_publish = |idx: usize,
                                  level: u32,
                                  res: Result<(CompactSymbols, u64), ErrorKind>,
                                  ret_syms: Option<SymBuf>,
                                  out_slot: &mut Option<Vec<u8>>,
                                  syms_slot: &mut SymBuf,
                                  scratch: &mut Scratch<bwt::OpenCells>| {
            if let Some(s) = ret_syms {
                *syms_slot = s;
            }
            let done = match res {
                Ok((mut blk, end)) => {
                    let crc = blk.crc;
                    let given = out_slot.take();
                    let dec = catch_unwind(AssertUnwindSafe(|| {
                        decode_owned(&mut blk, k, scratch, |sz, s| {
                            *syms_slot = s;
                            let mut v = given.unwrap_or_default();
                            v.reserve(sz.saturating_sub(v.len()));
                            v
                        })
                    }));
                    if syms_slot.bytes.capacity() == 0 {
                        *syms_slot = std::mem::take(&mut blk.syms);
                    }
                    match dec {
                        Ok(Ok(bytes)) => Some(Done {
                            end,
                            level,
                            bytes,
                            crc,
                        }),
                        Ok(Err(_)) => None,
                        Err(_) => {
                            *scratch = Scratch::default();
                            None
                        }
                    }
                }
                Err(_) => None,
            };
            self.publish(idx, done);
        };

        loop {
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            // Refill idle lanes without ever blocking an already-active lane
            if !eng.a.active {
                let claimed = if eng.b.active {
                    self.try_claim_second()
                } else {
                    self.claim_one()
                };
                if let Some((i, buf)) = claimed {
                    out_a = buf;
                    eng.a.load(
                        self.data,
                        i,
                        self.cands[i],
                        self.levels[i],
                        self.policy,
                        std::mem::take(&mut syms_a),
                    );
                    if !eng.a.active {
                        let (idx, lvl, res, ret) = eng.a.take_result();
                        finish_and_publish(idx, lvl, res, ret, &mut out_a, &mut syms_a, &mut scratch);
                        continue;
                    }
                }
            }
            if !eng.b.active {
                let claimed = if eng.a.active {
                    self.try_claim_second()
                } else {
                    self.claim_one()
                };
                if let Some((i, buf)) = claimed {
                    out_b = buf;
                    eng.b.load(
                        self.data,
                        i,
                        self.cands[i],
                        self.levels[i],
                        self.policy,
                        std::mem::take(&mut syms_b),
                    );
                    if !eng.b.active {
                        let (idx, lvl, res, ret) = eng.b.take_result();
                        finish_and_publish(idx, lvl, res, ret, &mut out_b, &mut syms_b, &mut scratch);
                        continue;
                    }
                }
            }

            match (eng.a.active, eng.b.active) {
                (true, true) => {
                    eng.drive_pair(self.data);
                    if !eng.a.active {
                        let (idx, lvl, res, ret) = eng.a.take_result();
                        finish_and_publish(idx, lvl, res, ret, &mut out_a, &mut syms_a, &mut scratch);
                    }
                    if !eng.b.active {
                        let (idx, lvl, res, ret) = eng.b.take_result();
                        finish_and_publish(idx, lvl, res, ret, &mut out_b, &mut syms_b, &mut scratch);
                    }
                }
                (true, false) => {
                    eng.drive_solo_a(self.data);
                    let (idx, lvl, res, ret) = eng.a.take_result();
                    finish_and_publish(idx, lvl, res, ret, &mut out_a, &mut syms_a, &mut scratch);
                }
                (false, true) => {
                    eng.drive_solo_b(self.data);
                    let (idx, lvl, res, ret) = eng.b.take_result();
                    finish_and_publish(idx, lvl, res, ret, &mut out_b, &mut syms_b, &mut scratch);
                }
                (false, false) => return,
            }
        }
    }

    #[inline]
    fn publish(&self, idx: usize, done: Option<Done>) {
        let mut st = self.state.lock().unwrap();
        if idx >= st.base {
            st.results[idx] = Some(done);
        } else if let Some(d) = done {
            if st.free.len() < self.window {
                st.free.push(d.bytes);
            }
        }
        drop(st);
        self.moved.notify_all();
    }

    fn take(&self, i: usize) -> Option<Done> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            for j in st.base..i {
                if let Some(Some(d)) = st.results[j].take() {
                    if st.free.len() < self.window {
                        st.free.push(d.bytes);
                    }
                }
            }
            st.base = i;
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        if st.free.len() < self.window {
            st.free.push(v);
        }
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

struct Fallback;

fn chain_2l(pool: &Pool2L<'_>, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let data = pool.data;
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut started = false;
    let mut stream: Option<(u32, u32)> = None;

    loop {
        let Some((level, combined)) = stream else {
            let at = (bit / 8) as usize;
            if at == data.len() && started {
                return Ok(());
            }
            let level = match data.get(at..at + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => return Err(Fallback),
            };
            started = true;
            bit += 32;
            stream = Some((level, 0));
            continue;
        };
        match read48(data, bit) {
            Some(END_MAGIC) => {
                let mut br = Bits::at(data, bit);
                let item = block::read_item(&mut br, level, Vec::new());
                if br.overran() || br.bit_pos() > len_bits {
                    return Err(Fallback);
                }
                match item {
                    Ok(block::Item::End(stored)) if stored == combined => {}
                    _ => return Err(Fallback),
                }
                bit = br.bit_pos().div_ceil(8) * 8;
                stream = None;
            }
            Some(BLOCK_MAGIC) => {
                let Ok(i) = pool.cands.binary_search(&bit) else {
                    return Err(Fallback);
                };
                let Some(done) = pool.take(i) else {
                    return Err(Fallback);
                };
                if done.level != level {
                    return Err(Fallback);
                }
                stream = Some((level, combined.rotate_left(1) ^ done.crc));
                bit = done.end;
                sink(&done.bytes);
                pool.give_back(done.bytes);
            }
            _ => return Err(Fallback),
        }
    }
}

/// Fully paid equal-core rolling-2-lane pool (`PSHL_2L`), matching `pooled::decode_pooled_with`.
pub fn decode_pooled_h2l_with(
    data: &[u8],
    threads: usize,
    workers: usize,
    policy: LutPolicy,
    mut sink: impl FnMut(&[u8]),
) -> Result<(), Error> {
    let workers = workers.max(1);
    let pool = Pool2L::new(data, workers, policy);
    let k = Kernels::detect();
    let mut delivered = 0usize;
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(move || pool_ref.worker(k));
        }
        struct Halt<'p, 'a>(&'p Pool2L<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);
        chain_2l(&pool, |b| {
            delivered += b.len();
            sink(b)
        })
    });
    match res {
        Ok(()) => Ok(()),
        Err(Fallback) => {
            let out = crate::decode_parallel(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(())
        }
    }
}

// ============================================================================
// Stage / Huff / Seq / Verify Helpers for `driver.rs`
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HuffArm {
    H1lU10,
    H2lU10,
    H2lReg,
}

/// Stock S0 pure Huffman stage baseline (serial `read_item_compact_with_scratch`, no MTF).
pub fn bench_huff_s0(data: &[u8]) -> Result<(usize, usize, u64), ErrorKind> {
    let mut br = Bits::at(data, 0);
    let mut sc = block::ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut blocks = 0usize;
    let mut total = 0usize;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let len_bits = data.len() as u64 * 8;
    while br.bit_pos() < len_bits {
        let at = (br.bit_pos() / 8) as usize;
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(ErrorKind::NotBz2),
        };
        br = Bits::at(data, br.bit_pos() + 32);
        loop {
            match block::read_item_compact_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut sc) {
                Ok((block::CompactItem::Block(b), _)) => {
                    blocks += 1;
                    total += b.syms.bytes.len();
                    h ^= b.syms.bytes.len() as u64;
                    h = h.wrapping_mul(0x0000_0100_0000_01b3);
                    if let Some(&first) = b.syms.bytes.first() {
                        h ^= first as u64;
                        h = h.wrapping_mul(0x0000_0100_0000_01b3);
                    }
                    if let Some(&last_b) = b.syms.bytes.last() {
                        h ^= last_b as u64;
                        h = h.wrapping_mul(0x0000_0100_0000_01b3);
                    }
                    syms = b.syms;
                    syms.clear();
                }
                Ok((block::CompactItem::End(_), ret)) => {
                    if let Some(s) = ret {
                        syms = s;
                    }
                    let aligned = br.bit_pos().div_ceil(8) * 8;
                    br = Bits::at(data, aligned);
                    break;
                }
                Err((e, _)) => return Err(e),
            }
        }
    }
    Ok((blocks, total, h))
}

/// Paid discovery (`F_avx2_5n_64b`) + rolling 2-lane (or 1-lane) compact `u8` Huffman decode,
/// optionally followed by unmodified production `runs::front_compact` (`RUN_FRONT`).
pub fn run_huff_or_stage<const RUN_FRONT: bool>(
    data: &[u8],
    arm: HuffArm,
) -> Result<(usize, usize, u64), ErrorKind> {
    let cands = block_magics_avx2(data, 1);
    let mut last = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last = Some(l);
            }
            last.unwrap_or(9)
        })
        .collect();

    let policy = match arm {
        HuffArm::H1lU10 | HuffArm::H2lU10 => LutPolicy::Uniform10,
        HuffArm::H2lReg => LutPolicy::RegimeAware,
    };

    let mut eng = Rolling2L::default();
    let mut syms_a = SymBuf::default();
    let mut syms_b = SymBuf::default();
    let mut runs = crate::runs::Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total = 0usize;
    let mut h = 0u64;

    let mut consume = |blk: CompactSymbols, out_syms: &mut SymBuf| -> Result<(), ErrorKind> {
        blocks += 1;
        if RUN_FRONT {
            let _n = crate::runs::front_compact(&blk, &mut runs, k)?;
            let recs = runs.records();
            total += recs.len();
            // Order-independent XOR checksum (rolling 2-lane can finish b before a!)
            h ^= (recs.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (blk.crc as u64);
        } else {
            total += blk.syms.bytes.len();
            h ^= (blk.syms.bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (blk.crc as u64);
        }
        *out_syms = blk.syms;
        Ok(())
    };

    let n = cands.len();
    if arm == HuffArm::H1lU10 {
        for i in 0..n {
            eng.a.load(data, i, cands[i], levels[i], policy, std::mem::take(&mut syms_a));
            if eng.a.active {
                eng.drive_solo_a(data);
            }
            let (_, _, res, ret) = eng.a.take_result();
            if let Some(s) = ret {
                syms_a = s;
            }
            if let Ok((blk, _)) = res {
                consume(blk, &mut syms_a)?;
            }
        }
        return Ok((blocks, total, h));
    }

    let mut next_i = 0usize;
    loop {
        while !eng.a.active && next_i < n {
            let i = next_i;
            next_i += 1;
            eng.a.load(data, i, cands[i], levels[i], policy, std::mem::take(&mut syms_a));
            if !eng.a.active {
                let (_, _, _, ret) = eng.a.take_result();
                if let Some(s) = ret {
                    syms_a = s;
                }
            }
        }
        while !eng.b.active && next_i < n {
            let i = next_i;
            next_i += 1;
            eng.b.load(data, i, cands[i], levels[i], policy, std::mem::take(&mut syms_b));
            if !eng.b.active {
                let (_, _, _, ret) = eng.b.take_result();
                if let Some(s) = ret {
                    syms_b = s;
                }
            }
        }
        match (eng.a.active, eng.b.active) {
            (true, true) => {
                eng.drive_pair(data);
                if !eng.a.active {
                    let (_, _, res, ret) = eng.a.take_result();
                    if let Some(s) = ret {
                        syms_a = s;
                    }
                    if let Ok((blk, _)) = res {
                        consume(blk, &mut syms_a)?;
                    }
                }
                if !eng.b.active {
                    let (_, _, res, ret) = eng.b.take_result();
                    if let Some(s) = ret {
                        syms_b = s;
                    }
                    if let Ok((blk, _)) = res {
                        consume(blk, &mut syms_b)?;
                    }
                }
            }
            (true, false) => {
                eng.drive_solo_a(data);
                let (_, _, res, ret) = eng.a.take_result();
                if let Some(s) = ret {
                    syms_a = s;
                }
                if let Ok((blk, _)) = res {
                    consume(blk, &mut syms_a)?;
                }
            }
            (false, true) => {
                eng.drive_solo_b(data);
                let (_, _, res, ret) = eng.b.take_result();
                if let Some(s) = ret {
                    syms_b = s;
                }
                if let Ok((blk, _)) = res {
                    consume(blk, &mut syms_b)?;
                }
            }
            (false, false) => break,
        }
    }
    Ok((blocks, total, h))
}

/// Pure 1T sequential whole-decode using `F_avx2_5n_64b` + rolling 2-lane `H2L` + `decode_owned`.
pub fn decode_seq_h2l(data: &[u8], arm: HuffArm) -> Result<Vec<u8>, Error> {
    let policy = match arm {
        HuffArm::H1lU10 | HuffArm::H2lU10 => LutPolicy::Uniform10,
        HuffArm::H2lReg => LutPolicy::RegimeAware,
    };
    let mut out = Vec::new();
    decode_pooled_h2l_with(data, 1, 1, policy, |b| out.extend_from_slice(b))?;
    Ok(out)
}

/// Verify exact symbol-for-symbol `SymBuf` parity (bytes + pos256 + end_bit + crc + orig_ptr)
/// of `H2L_U10` and `H2L_REG` against stock `block::read_item_compact_with_scratch`, plus
/// exact whole-decode parity of `decode_pooled_h2l_with` (w=1 and w=2) against `mibz2::decode`.
pub fn verify_h2l_parity(data: &[u8]) -> Result<(usize, usize), String> {
    let expected = crate::decode(data).map_err(|e| format!("stock decode failed: {e:?}"))?;

    for (name, policy) in [
        ("pshl_2l_u10", LutPolicy::Uniform10),
        ("pshl_2l_reg", LutPolicy::RegimeAware),
    ] {
        for w in [1usize, 2usize] {
            let mut got = Vec::with_capacity(expected.len());
            decode_pooled_h2l_with(data, w + 1, w, policy, |b| got.extend_from_slice(b))
                .map_err(|e| format!("{name} w={w} failed: {e:?}"))?;
            if got != expected {
                return Err(format!(
                    "{name} w={w} byte mismatch: got {} want {}",
                    got.len(),
                    expected.len()
                ));
            }
        }
    }

    // Exact per-block SymBuf parity against stock scanner on Rolling2L (RegimeAware)
    let cands = block_magics_avx2(data, 1);
    let mut last = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = header_level(data, c) {
                last = Some(l);
            }
            last.unwrap_or(9)
        })
        .collect();

    let mut stock_sc = block::ScanScratch::default();
    let mut eng = Rolling2L::default();
    let mut syms_a = SymBuf::default();
    let mut syms_b = SymBuf::default();
    let mut blocks = 0usize;
    let mut syms_total = 0usize;

    let mut check_block = |idx: usize, res: Result<(CompactSymbols, u64), ErrorKind>, slot: &mut SymBuf| -> Result<(), String> {
        let mut br = Bits::at(data, cands[idx]);
        let stock_item = block::read_item_compact_with_scratch(
            &mut br,
            levels[idx],
            SymBuf::default(),
            &mut stock_sc,
        );
        match (stock_item, res) {
            (Ok((block::CompactItem::Block(sb), _)), Ok((hb, hend))) if !br.overran() => {
                if br.bit_pos() != hend
                    || sb.crc != hb.crc
                    || sb.orig_ptr != hb.orig_ptr
                    || sb.syms.bytes != hb.syms.bytes
                    || sb.syms.pos256 != hb.syms.pos256
                {
                    return Err(format!(
                        "block {idx} SymBuf mismatch: end=({},{}) bytes=({},{}) pos256=({},{})",
                        br.bit_pos(),
                        hend,
                        sb.syms.bytes.len(),
                        hb.syms.bytes.len(),
                        sb.syms.pos256.len(),
                        hb.syms.pos256.len()
                    ));
                }
                blocks += 1;
                syms_total += hb.syms.bytes.len();
                *slot = hb.syms;
            }
            (_, Ok((hb, _))) => {
                *slot = hb.syms;
            }
            _ => {}
        }
        Ok(())
    };

    let n = cands.len();
    let mut next_i = 0usize;
    loop {
        while !eng.a.active && next_i < n {
            let i = next_i;
            next_i += 1;
            eng.a.load(data, i, cands[i], levels[i], LutPolicy::RegimeAware, std::mem::take(&mut syms_a));
            if !eng.a.active {
                let (_, _, _, ret) = eng.a.take_result();
                if let Some(s) = ret {
                    syms_a = s;
                }
            }
        }
        while !eng.b.active && next_i < n {
            let i = next_i;
            next_i += 1;
            eng.b.load(data, i, cands[i], levels[i], LutPolicy::RegimeAware, std::mem::take(&mut syms_b));
            if !eng.b.active {
                let (_, _, _, ret) = eng.b.take_result();
                if let Some(s) = ret {
                    syms_b = s;
                }
            }
        }
        match (eng.a.active, eng.b.active) {
            (true, true) => {
                eng.drive_pair(data);
                if !eng.a.active {
                    let (idx, _, res, ret) = eng.a.take_result();
                    if let Some(s) = ret {
                        syms_a = s;
                    }
                    check_block(idx, res, &mut syms_a)?;
                }
                if !eng.b.active {
                    let (idx, _, res, ret) = eng.b.take_result();
                    if let Some(s) = ret {
                        syms_b = s;
                    }
                    check_block(idx, res, &mut syms_b)?;
                }
            }
            (true, false) => {
                eng.drive_solo_a(data);
                let (idx, _, res, ret) = eng.a.take_result();
                if let Some(s) = ret {
                    syms_a = s;
                }
                check_block(idx, res, &mut syms_a)?;
            }
            (false, true) => {
                eng.drive_solo_b(data);
                let (idx, _, res, ret) = eng.b.take_result();
                if let Some(s) = ret {
                    syms_b = s;
                }
                check_block(idx, res, &mut syms_b)?;
            }
            (false, false) => break,
        }
    }
    Ok((blocks, syms_total))
}
