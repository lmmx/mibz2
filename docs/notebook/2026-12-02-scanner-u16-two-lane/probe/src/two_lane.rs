#![deny(unsafe_op_in_unsafe_fn)]
//! Zero-selector-boundary rolling two-lane Huffman scanner & single-lane scanners for:
//! - `C2L_u32`: `#1343` `B=10` `u32` `K=3` (`48 KiB > 32 KiB` L1d)
//! - `U1`: `B=10` `u16` zero-mask `K=1/2/3` (`24 KiB < 32 KiB` L1d, BMI2 `pdep`)
//! - `U2`: `B=10` `u16` 10-bit payload `K=1/2/3` (`24 KiB < 32 KiB` L1d, BMI2 `pdep`)
//! - `U2K4`: `B=10` `u16` 9-bit+add `K=1/2/3/4` (`24 KiB < 32 KiB` L1d, BMI2 `pdep`)
//! - `U3_side`: `B=10` `u16` zero-mask root + shared per-block `u32` side table (`30 KiB < 32 KiB` L1d, zero `pdep`)
//! - `H_2L_hybrid`: adaptive `B=10 u16` for `!multi` (`24 KiB < 32 KiB` L1d, zero unpack) + `u32` for `multi`
//!
//! Generic over `S: SymSink` (`Vec<u16>` or `SymBuf` `u8`) with zero runtime overhead.

use crate::bits::{Bits, Reg};
use crate::block_common::{
    decode_runs_u32, parse_block_header, ErrorKind, HeaderMeta, SymSink, MAX_GROUPS, MAX_SELECTORS,
};
use crate::finder::{find_candidates, Candidate};
use crate::huff_u16::{
    unpack_u1_pdep, unpack_u1_scalar, HuffU16, BATCH_SYMS, CHUNK_MASK, CHUNK_STOP, CNT_SH_U16,
    SINGLE_STEPS, SUB_PTR_U16, SYM1_U16, SYM256_U16,
};
use crate::huff_u2::{
    unpack_k4_pdep, unpack_k4_scalar, unpack_u2_pdep, unpack_u2_scalar, HuffU2, HuffU2K4,
    BATCH_SYMS_K4, CNT_SH_K4, K4_CNT, SUB_PTR_K4, SYM1_U2, SYM256_K4,
};
use crate::huff_u3::{HuffU3, PackTable, SYM1_U3};
use crate::huff_u32::{Huff, Patches, CHUNK_LEN, CNT_SH, GROUP, LUT_BITS, SUB_PTR, SYM1, SYM256};
use std::collections::VecDeque;

const MAX_SPEC_QUEUE: usize = 4;

#[inline(always)]
unsafe fn refill_ptr_unchecked(p: &mut *const u8, buf: &mut u64, live: &mut u32) {
    let v = u64::from_be(unsafe { (*p as *const u64).read_unaligned() });
    *buf |= v >> *live;
    let take = (63 - *live) >> 3;
    *p = unsafe { p.add(take as usize) };
    *live += take * 8;
}

// ============================================================================
// Single-lane scanners for U1, U2, U2K4, and U3_side
// ============================================================================

pub struct SingleScratch<T, A = ()> {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[T; MAX_GROUPS]>,
    pub aux: Box<A>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl<T: Default, A: Default> Default for SingleScratch<T, A> {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| T::default())),
            aux: Box::default(),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

macro_rules! def_single_scanner {
    ($fn_name:ident, $bmi2_name:ident, $tbl:ty, $decode_call:expr) => {
        #[cfg(target_arch = "x86_64")]
        #[target_feature(enable = "bmi2")]
        #[inline(never)]
        unsafe fn $bmi2_name<S: SymSink>(
            tables: &[$tbl; MAX_GROUPS],
            runs: &[(u8, u16)],
            mut r: Reg,
            data: &[u8],
            chunk: &mut [u8; CHUNK_LEN],
            patches: &mut Patches,
            syms: &mut S,
        ) -> (Result<(), ErrorKind>, Reg) {
            let data_len = data.len();
            let mut ck = 0usize;
            patches.clear();
            for &(g, n) in runs {
                let mut rem = n as usize;
                let t = &tables[g as usize];
                while rem > 0 {
                    let need = rem * 125 + 16;
                    let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                        (rem, false)
                    } else {
                        let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                        if safe_m >= 1 { (safe_m, false) } else { (1, true) }
                    };
                    let res = ($decode_call)(t, &mut r, data, chunk, patches, &mut ck, syms, take * GROUP);
                    match res {
                        Ok(true) => return (Ok(()), r),
                        Ok(false) => {}
                        Err(err) => return (Err(err), r),
                    }
                    if check_overran && r.pos > data_len && r.overran(data) {
                        return (Err(ErrorKind::Truncated), r);
                    }
                    rem -= take;
                }
            }
            (Err(ErrorKind::SelectorOverrun), r)
        }

        pub fn $fn_name<S: SymSink>(
            data: &[u8],
            scratch: &mut SingleScratch<$tbl>,
            syms: &mut S,
            mut on_block: impl FnMut(&HeaderMeta, u64, &S),
        ) -> Result<(usize, usize), ErrorKind> {
            let mut byte_off = 0usize;
            let mut blocks = 0usize;
            let mut total_syms = 0usize;
            syms.reserve_block();
            while byte_off < data.len() {
                if byte_off + 4 > data.len() || &data[byte_off..byte_off + 3] != b"BZh" {
                    return Err(ErrorKind::BadHeader);
                }
                let d = data[byte_off + 3];
                if !(b'1'..=b'9').contains(&d) {
                    return Err(ErrorKind::BadLevel);
                }
                let level = (d - b'0') as u32;
                let mut br = Bits::at(data, ((byte_off + 4) as u64) * 8);
                loop {
                    let parsed = parse_block_header(&mut br, level, &mut scratch.runs, |g, lens, bp, bt| {
                        scratch.tables[g].build_into(lens, bp, bt);
                    })?;
                    let Some((meta, r)) = parsed else {
                        let bit_pos = br.bit_pos();
                        byte_off = ((bit_pos + 7) / 8) as usize;
                        break;
                    };
                    syms.clear_buf();
                    let (res, r_end) = unsafe {
                        $bmi2_name(
                            &scratch.tables,
                            &scratch.runs[..meta.n_runs],
                            r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            syms,
                        )
                    };
                    br.set(r_end);
                    res?;
                    blocks += 1;
                    total_syms += syms.sym_len();
                    on_block(&meta, r_end.bit_pos(), syms);
                }
            }
            Ok((blocks, total_syms))
        }
    };
}

def_single_scanner!(
    scan_single_u1_pdep,
    decode_runs_u1_pdep_bmi2,
    HuffU16,
    |t: &HuffU16, r, d, ck_buf, p, ck, syms, target| unsafe {
        t.decode_run_u1::<true, _>(r, d, ck_buf, p, ck, syms, target)
    }
);

def_single_scanner!(
    scan_single_u2_pdep,
    decode_runs_u2_pdep_bmi2,
    HuffU2,
    |t: &HuffU2, r, d, ck_buf, p, ck, syms, target| unsafe {
        t.decode_run_u2(r, d, ck_buf, p, ck, syms, target)
    }
);

def_single_scanner!(
    scan_single_u2k4_pdep,
    decode_runs_u2k4_pdep_bmi2,
    HuffU2K4,
    |t: &HuffU2K4, r, d, ck_buf, p, ck, syms, target| unsafe {
        t.decode_run_k4(r, d, ck_buf, p, ck, syms, target)
    }
);

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_runs_u3_side_bmi2<S: SymSink>(
    tables: &[HuffU3; MAX_GROUPS],
    pack: &[u32; 1024],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 { (safe_m, false) } else { (1, true) }
            };
            let res = unsafe {
                t.decode_run_u3(pack, &mut r, data, chunk, patches, &mut ck, syms, take * GROUP)
            };
            match res {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(err) => return (Err(err), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

pub fn scan_single_u3_side<S: SymSink>(
    data: &[u8],
    scratch: &mut SingleScratch<HuffU3, PackTable>,
    syms: &mut S,
    mut on_block: impl FnMut(&HeaderMeta, u64, &S),
) -> Result<(usize, usize), ErrorKind> {
    let mut byte_off = 0usize;
    let mut blocks = 0usize;
    let mut total_syms = 0usize;
    syms.reserve_block();
    while byte_off < data.len() {
        if byte_off + 4 > data.len() || &data[byte_off..byte_off + 3] != b"BZh" {
            return Err(ErrorKind::BadHeader);
        }
        let d = data[byte_off + 3];
        if !(b'1'..=b'9').contains(&d) {
            return Err(ErrorKind::BadLevel);
        }
        let level = (d - b'0') as u32;
        let mut br = Bits::at(data, ((byte_off + 4) as u64) * 8);
        loop {
            scratch.aux.reset();
            let parsed = parse_block_header(&mut br, level, &mut scratch.runs, |g, lens, bp, bt| {
                scratch.tables[g].build_into(lens, bp, bt, &mut scratch.aux);
            })?;
            let Some((meta, r)) = parsed else {
                let bit_pos = br.bit_pos();
                byte_off = ((bit_pos + 7) / 8) as usize;
                break;
            };
            syms.clear_buf();
            let (res, r_end) = unsafe {
                decode_runs_u3_side_bmi2(
                    &scratch.tables,
                    &scratch.aux.pack,
                    &scratch.runs[..meta.n_runs],
                    r,
                    data,
                    &mut scratch.chunk,
                    &mut scratch.patches,
                    syms,
                )
            };
            br.set(r_end);
            res?;
            blocks += 1;
            total_syms += syms.sym_len();
            on_block(&meta, r_end.bit_pos(), syms);
        }
    }
    Ok((blocks, total_syms))
}

// ============================================================================
// Cold out-of-line SubLut handlers
// ============================================================================

#[cold]
#[inline(never)]
unsafe fn try_inline_sub_u16(
    sub_lut: &[u16; 1024],
    eob: u16,
    e: u16,
    mut in_p: *const u8,
    mut buf: u64,
    mut live: u32,
    mut out_p: *mut u8,
) -> Option<(*const u8, u64, u32, *mut u8)> {
    if (e & SUB_PTR_U16) == 0 {
        return None;
    }
    if live < 20 {
        unsafe { refill_ptr_unchecked(&mut in_p, &mut buf, &mut live) };
    }
    let sub_off = ((e & 0x1ff) as usize) << 1;
    let d_w = ((e >> 9) & 15) as u32;
    let idx = ((buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
    let se = sub_lut[sub_off + idx];
    let sym = se >> 6;
    if se != 0xffff && sym < 256 && sym != eob {
        let nb = (se & 31) as u32;
        buf <<= nb;
        live -= nb;
        unsafe {
            refill_ptr_unchecked(&mut in_p, &mut buf, &mut live);
            *out_p = sym as u8;
            out_p = out_p.add(1);
        }
        Some((in_p, buf, live, out_p))
    } else {
        None
    }
}

#[cold]
#[inline(never)]
unsafe fn try_inline_sub_k4(
    sub_lut: &[u16; 1024],
    eob: u16,
    e: u16,
    mut in_p: *const u8,
    mut buf: u64,
    mut live: u32,
    mut out_p: *mut u8,
) -> Option<(*const u8, u64, u32, *mut u8)> {
    if (e & SUB_PTR_K4) == 0 {
        return None;
    }
    if live < 20 {
        unsafe { refill_ptr_unchecked(&mut in_p, &mut buf, &mut live) };
    }
    let sub_off = ((e & 0xff) as usize) << 2;
    let d_w = ((e >> 8) & 15) as u32;
    let idx = ((buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
    let se = sub_lut[sub_off + idx];
    let sym = se >> 6;
    if se != 0xffff && sym < 256 && sym != eob {
        let nb = (se & 31) as u32;
        buf <<= nb;
        live -= nb;
        unsafe {
            refill_ptr_unchecked(&mut in_p, &mut buf, &mut live);
            *out_p = sym as u8;
            out_p = out_p.add(1);
        }
        Some((in_p, buf, live, out_p))
    } else {
        None
    }
}

#[cold]
#[inline(never)]
unsafe fn try_inline_sub_u32(
    sub_lut: &[u16; 1024],
    eob: u16,
    e: u32,
    mut in_p: *const u8,
    mut buf: u64,
    mut live: u32,
    mut out_p: *mut u8,
) -> Option<(*const u8, u64, u32, *mut u8)> {
    if (e & SUB_PTR) == 0 {
        return None;
    }
    if live < 20 {
        unsafe { refill_ptr_unchecked(&mut in_p, &mut buf, &mut live) };
    }
    let sub_off = (e & 0xffff) as usize;
    let d_w = (e >> 16) & 15;
    let idx = ((buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
    let se = sub_lut[sub_off + idx];
    let sym = se >> 6;
    if se != 0xffff && sym < 256 && sym != eob {
        let nb = (se & 31) as u32;
        buf <<= nb;
        live -= nb;
        unsafe {
            refill_ptr_unchecked(&mut in_p, &mut buf, &mut live);
            *out_p = sym as u8;
            out_p = out_p.add(1);
        }
        Some((in_p, buf, live, out_p))
    } else {
        None
    }
}

// ============================================================================
// TableKind trait + Rolling LaneState / TwoLaneScratch
// ============================================================================

pub trait TableKind: Sized {
    type Entry: Copy;
    type Aux: Default;
    fn default_table() -> Self;
    fn reset_aux(_aux: &mut Self::Aux) {}
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, aux: &mut Self::Aux);
    fn is_multi(&self) -> bool;
    fn resolve_slow<S: SymSink>(
        &self,
        e: Self::Entry,
        r: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck: &mut usize,
        syms: &mut S,
    ) -> Result<bool, ErrorKind>;
    fn decode_slice_fast<S: SymSink>(
        &self,
        aux: &Self::Aux,
        r: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck: &mut usize,
        syms: &mut S,
        rem: usize,
    ) -> Result<bool, ErrorKind>;
    fn decode_block_solo<S: SymSink>(
        tables: &[Self; MAX_GROUPS],
        aux: &Self::Aux,
        runs: &[(u8, u16)],
        r: Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        syms: &mut S,
    ) -> (Result<(), ErrorKind>, Reg);
    fn drive_pair<S: SymSink>(
        a: &mut LaneState<Self, S>,
        b: &mut LaneState<Self, S>,
        data: &[u8],
    ) -> Result<(), ErrorKind>;
}

pub struct FinishedSpec<S: SymSink> {
    pub start_bit: u64,
    pub end_bit: u64,
    pub level: u32,
    pub meta: HeaderMeta,
    pub syms: S,
}

pub struct LaneState<T: TableKind, S: SymSink = Vec<u16>> {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[T; MAX_GROUPS]>,
    pub aux: Box<T::Aux>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
    pub syms: S,
    pub active: bool,
    pub finished: bool,
    pub failed: Option<ErrorKind>,
    pub start_bit: u64,
    pub level: u32,
    pub meta: Option<HeaderMeta>,
    pub r: Reg,
    pub run_idx: usize,
    pub run_rem_groups: usize,
    pub slice_rem_syms: usize,
    pub slice_check_overran: bool,
    pub ck: usize,
    pub cur_group: usize,
}

impl<T: TableKind, S: SymSink> Default for LaneState<T, S> {
    fn default() -> Self {
        let mut syms = S::default();
        syms.reserve_block();
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| T::default_table())),
            aux: Box::default(),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
            syms,
            active: false,
            finished: false,
            failed: None,
            start_bit: 0,
            level: 9,
            meta: None,
            r: Reg { pos: 0, buf: 0, live: 0 },
            run_idx: 0,
            run_rem_groups: 0,
            slice_rem_syms: 0,
            slice_check_overran: false,
            ck: 0,
            cur_group: 0,
        }
    }
}

impl<T: TableKind, S: SymSink> LaneState<T, S> {
    fn start_block(&mut self, data: &[u8], bit_pos: u64, level: u32) -> Result<bool, ErrorKind> {
        self.active = false;
        self.finished = false;
        self.failed = None;
        self.start_bit = bit_pos;
        self.level = level;
        self.syms.clear_buf();
        self.patches.clear();
        self.ck = 0;
        T::reset_aux(&mut self.aux);
        let mut br = Bits::at(data, bit_pos);
        let parsed = parse_block_header(&mut br, level, &mut self.runs, |g, lens, bp, bt| {
            self.tables[g].build(lens, bp, bt, &mut self.aux);
        })?;
        let Some((meta, r)) = parsed else {
            self.r = br.parts().1;
            return Ok(false);
        };
        self.r = r;
        self.run_idx = 0;
        self.run_rem_groups = 0;
        self.slice_rem_syms = 0;
        self.slice_check_overran = false;
        self.meta = Some(meta);
        self.active = true;
        self.advance_slice(data)?;
        Ok(true)
    }

    #[inline]
    fn advance_slice(&mut self, data: &[u8]) -> Result<(), ErrorKind> {
        let data_len = data.len();
        let n_runs = self.meta.as_ref().unwrap().n_runs;
        while self.slice_rem_syms == 0 {
            if self.slice_check_overran && self.r.pos > data_len && self.r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            self.slice_check_overran = false;
            if self.run_rem_groups == 0 {
                if self.run_idx >= n_runs {
                    return Err(ErrorKind::SelectorOverrun);
                }
                let (g, n) = self.runs[self.run_idx];
                self.run_idx += 1;
                self.cur_group = g as usize;
                self.run_rem_groups = n as usize;
            }
            let rem = self.run_rem_groups;
            let need = rem * 125 + 16;
            let (take, check_overran) = if self.r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 { (safe_m, false) } else { (1, true) }
            };
            self.run_rem_groups -= take;
            self.slice_rem_syms = take * GROUP;
            self.slice_check_overran = check_overran;
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn flush_chunk_cold(&mut self) {
        self.patches.flush(&self.chunk[..self.ck], &mut self.syms);
        self.ck = 0;
    }

    #[cold]
    #[inline(never)]
    fn finish_short_tail(&mut self, data: &[u8]) -> Result<bool, ErrorKind> {
        let t = &self.tables[self.cur_group];
        let eob = t.decode_slice_fast(
            &self.aux,
            &mut self.r,
            data,
            &mut self.chunk,
            &mut self.patches,
            &mut self.ck,
            &mut self.syms,
            self.slice_rem_syms,
        )?;
        self.slice_rem_syms = 0;
        if eob {
            self.finished = true;
            self.active = false;
            return Ok(true);
        }
        self.advance_slice(data)?;
        Ok(false)
    }

    fn finish_solo(&mut self, data: &[u8]) -> Result<(), ErrorKind> {
        while self.active {
            let t = &self.tables[self.cur_group];
            let eob = t.decode_slice_fast(
                &self.aux,
                &mut self.r,
                data,
                &mut self.chunk,
                &mut self.patches,
                &mut self.ck,
                &mut self.syms,
                self.slice_rem_syms,
            )?;
            self.slice_rem_syms = 0;
            if eob {
                self.finished = true;
                self.active = false;
                return Ok(());
            }
            self.advance_slice(data)?;
        }
        Ok(())
    }
}

// ============================================================================
// Solo BMI2 slice decoders
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn solo_slice_u32_bmi2<S: SymSink>(
    h: &Huff,
    r: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck: &mut usize,
    syms: &mut S,
    rem: usize,
) -> Result<bool, ErrorKind> {
    if rem >= BATCH_SYMS {
        return h.decode_run(r, data, chunk, patches, ck, syms, rem);
    }
    let mut rem_syms = rem;
    r.refill(data);
    while rem_syms >= 3 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            chunk[*ck..*ck + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            *ck += c;
            rem_syms -= c;
        } else {
            if (e & SYM256) != 0 {
                r.skip_short(e & 63);
                patches.push(*ck);
                chunk[*ck & CHUNK_MASK] = 0;
            } else {
                let (s, after) = h.decode_entry_slow_pub(e, *r, data);
                *r = after;
                let s = s?;
                if s == h.eob_sym() {
                    patches.flush(&chunk[..*ck], syms);
                    syms.push_eob(s);
                    *ck = 0;
                    return Ok(true);
                }
                if s > 255 { patches.push(*ck); }
                chunk[*ck & CHUNK_MASK] = s as u8;
            }
            *ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            let s = ((e >> SYM1) & 0xff) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[*ck & CHUNK_MASK] = s;
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = h.decode_entry_slow_pub(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob_sym() {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
        }
        *ck += 1;
        rem_syms -= 1;
    }
    if *ck > CHUNK_STOP {
        patches.flush(&chunk[..*ck], syms);
        *ck = 0;
    }
    Ok(false)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn solo_slice_u1_bmi2<S: SymSink>(
    h: &HuffU16,
    r: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck: &mut usize,
    syms: &mut S,
    rem: usize,
) -> Result<bool, ErrorKind> {
    if rem >= BATCH_SYMS {
        return unsafe { h.decode_run_u1::<true, _>(r, data, chunk, patches, ck, syms, rem) };
    }
    let mut rem_syms = rem;
    r.refill(data);
    while rem_syms >= 3 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            r.buf = r.buf.wrapping_shl(e as u32);
            r.live -= (e & 15) as u32;
            let w = unsafe { unpack_u1_pdep(e, c) };
            chunk[*ck..*ck + 4].copy_from_slice(&w.to_le_bytes());
            *ck += c;
            rem_syms -= c;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            rem_syms -= 1;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
            *ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            let s = (unpack_u1_scalar(e, c) & 0xff) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[*ck & CHUNK_MASK] = s;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
        }
        *ck += 1;
        rem_syms -= 1;
    }
    if *ck > CHUNK_STOP {
        patches.flush(&chunk[..*ck], syms);
        *ck = 0;
    }
    Ok(false)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn solo_slice_u2_bmi2<S: SymSink>(
    h: &HuffU2,
    r: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck: &mut usize,
    syms: &mut S,
    rem: usize,
) -> Result<bool, ErrorKind> {
    if rem >= BATCH_SYMS {
        return unsafe { h.decode_run_u2(r, data, chunk, patches, ck, syms, rem) };
    }
    let mut rem_syms = rem;
    r.refill(data);
    while rem_syms >= 3 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            let nb = (e & 15) as u32;
            r.buf <<= nb;
            r.live -= nb;
            let w = unsafe { unpack_u2_pdep(e, c) };
            chunk[*ck..*ck + 4].copy_from_slice(&w.to_le_bytes());
            *ck += c;
            rem_syms -= c;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            rem_syms -= 1;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
            *ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            let s = (unpack_u2_scalar(e, c) & 0xff) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[*ck & CHUNK_MASK] = s;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
        }
        *ck += 1;
        rem_syms -= 1;
    }
    if *ck > CHUNK_STOP {
        patches.flush(&chunk[..*ck], syms);
        *ck = 0;
    }
    Ok(false)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn solo_slice_k4_bmi2<S: SymSink>(
    h: &HuffU2K4,
    r: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck: &mut usize,
    syms: &mut S,
    rem: usize,
) -> Result<bool, ErrorKind> {
    if rem >= BATCH_SYMS_K4 {
        return unsafe { h.decode_run_k4(r, data, chunk, patches, ck, syms, rem) };
    }
    let mut rem_syms = rem;
    r.refill(data);
    while rem_syms >= 4 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let tag = (e >> CNT_SH_K4) as usize;
        if tag != 0 {
            let nb = (e & 15) as u32;
            r.buf <<= nb;
            r.live -= nb;
            let w = unsafe { unpack_k4_pdep(e, tag) };
            let c = K4_CNT[tag] as usize;
            chunk[*ck..*ck + 4].copy_from_slice(&w.to_le_bytes());
            *ck += c;
            rem_syms -= c;
        } else if (e & (SUB_PTR_K4 | SYM256_K4)) == SYM256_K4 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            rem_syms -= 1;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
            *ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let tag = (e >> CNT_SH_K4) as usize;
        if tag != 0 {
            let s = (unpack_k4_scalar(e, tag) & 0xff) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[*ck & CHUNK_MASK] = s;
        } else if (e & (SUB_PTR_K4 | SYM256_K4)) == SYM256_K4 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
        }
        *ck += 1;
        rem_syms -= 1;
    }
    if *ck > CHUNK_STOP {
        patches.flush(&chunk[..*ck], syms);
        *ck = 0;
    }
    Ok(false)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn solo_slice_u3_bmi2<S: SymSink>(
    h: &HuffU3,
    pack: &[u32; 1024],
    r: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck: &mut usize,
    syms: &mut S,
    rem: usize,
) -> Result<bool, ErrorKind> {
    if rem >= BATCH_SYMS {
        return unsafe { h.decode_run_u3(pack, r, data, chunk, patches, ck, syms, rem) };
    }
    let mut rem_syms = rem;
    r.refill(data);
    while rem_syms >= 3 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            r.buf = r.buf.wrapping_shl(e as u32);
            r.live -= (e & 15) as u32;
            let w = pack[(e >> SYM1_U3) as usize];
            chunk[*ck..*ck + 4].copy_from_slice(&w.to_le_bytes());
            *ck += c;
            rem_syms -= c;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            rem_syms -= 1;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
            *ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        let c = (e >> CNT_SH_U16) as usize;
        if c != 0 {
            let s = (pack[(e >> SYM1_U3) as usize] & 0xff) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[*ck & CHUNK_MASK] = s;
        } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = h.decode_entry_slow(e, *r, data);
            *r = after;
            let s = s?;
            if s == h.eob {
                patches.flush(&chunk[..*ck], syms);
                syms.push_eob(s);
                *ck = 0;
                return Ok(true);
            }
            if s > 255 { patches.push(*ck); }
            chunk[*ck & CHUNK_MASK] = s as u8;
        }
        *ck += 1;
        rem_syms -= 1;
    }
    if *ck > CHUNK_STOP {
        patches.flush(&chunk[..*ck], syms);
        *ck = 0;
    }
    Ok(false)
}

// ============================================================================
// Zero-selector-boundary lockstep inner loops (spill-free, zero mulx/imul!)
// ============================================================================

macro_rules! def_drive_pair {
    (
        $fn_name:ident,
        $kind:ty,
        $entry:ty,
        $cnt_sh:expr,
        $sym_sh_single:expr,
        $sub_fn:ident,
        $eob_expr:expr,
        $shift_buf:expr,
        $unpack_word:expr,
        $step_cnt:expr,
        $multi_thresh:expr
    ) => {
        #[cfg(target_arch = "x86_64")]
        #[target_feature(enable = "bmi2")]
        #[inline(never)]
        unsafe fn $fn_name<S: SymSink>(
            a: &mut LaneState<$kind, S>,
            b: &mut LaneState<$kind, S>,
            data: &[u8],
        ) -> Result<(), ErrorKind> {
            let data_base = data.as_ptr();
            a.r.refill(data);
            b.r.refill(data);
            let mut in_a = unsafe { data_base.add(a.r.pos) };
            let mut abuf = a.r.buf;
            let mut alive = a.r.live;
            let mut in_b = unsafe { data_base.add(b.r.pos) };
            let mut bbuf = b.r.buf;
            let mut blive = b.r.live;

            loop {
                if !a.active || !b.active || a.slice_check_overran || b.slice_check_overran {
                    break;
                }
                let ta_multi = a.tables[a.cur_group].is_multi();
                let tb_multi = b.tables[b.cur_group].is_multi();
                let both_single = !ta_multi && !tb_multi;
                let thresh = if both_single { SINGLE_STEPS } else { $multi_thresh };

                if a.slice_rem_syms < thresh {
                    a.r = Reg {
                        pos: unsafe { in_a.offset_from(data_base) as usize },
                        buf: abuf,
                        live: alive,
                    };
                    if a.finish_short_tail(data)? {
                        break;
                    }
                    a.r.refill(data);
                    in_a = unsafe { data_base.add(a.r.pos) };
                    abuf = a.r.buf;
                    alive = a.r.live;
                    continue;
                }
                if b.slice_rem_syms < thresh {
                    b.r = Reg {
                        pos: unsafe { in_b.offset_from(data_base) as usize },
                        buf: bbuf,
                        live: blive,
                    };
                    match b.finish_short_tail(data) {
                        Ok(true) => break,
                        Ok(false) => {
                            b.r.refill(data);
                            in_b = unsafe { data_base.add(b.r.pos) };
                            bbuf = b.r.buf;
                            blive = b.r.live;
                            continue;
                        }
                        Err(e) => {
                            b.active = false;
                            b.failed = Some(e);
                            break;
                        }
                    }
                }

                let stop_a = (a.ck + (a.slice_rem_syms - thresh)).min(CHUNK_STOP);
                let stop_b = (b.ck + (b.slice_rem_syms - thresh)).min(CHUNK_STOP);
                let out_a0 = unsafe { a.chunk.as_mut_ptr().add(a.ck) };
                let out_b0 = unsafe { b.chunk.as_mut_ptr().add(b.ck) };
                let stop_a_ptr = unsafe { a.chunk.as_mut_ptr().add(stop_a) };
                let stop_b_ptr = unsafe { b.chunk.as_mut_ptr().add(stop_b) };
                let mut out_a = out_a0;
                let mut out_b = out_b0;
                let mut slow_a: Option<$entry> = None;
                let mut slow_b: Option<$entry> = None;

                if both_single {
                    let la = a.tables[a.cur_group].0.lut.as_ptr();
                    let lb = b.tables[b.cur_group].0.lut.as_ptr();
                    let ta_ref = &a.tables[a.cur_group].0;
                    let tb_ref = &b.tables[b.cur_group].0;
                    unsafe {
                        refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                        refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                    }
                    'single: while out_a <= stop_a_ptr && out_b <= stop_b_ptr {
                        macro_rules! sstep {
                            () => {{
                                let ea = unsafe { *la.add((abuf >> (64 - LUT_BITS)) as usize) };
                                let eb = unsafe { *lb.add((bbuf >> (64 - LUT_BITS)) as usize) };
                                let ca = (ea >> $cnt_sh) as usize;
                                let cb = (eb >> $cnt_sh) as usize;
                                if ca != 0 && cb != 0 {
                                    abuf = ($shift_buf)(abuf, ea);
                                    bbuf = ($shift_buf)(bbuf, eb);
                                    alive -= (ea & 15) as u32;
                                    blive -= (eb & 15) as u32;
                                    unsafe {
                                        *out_a = (ea >> $sym_sh_single) as u8;
                                        *out_b = (eb >> $sym_sh_single) as u8;
                                        out_a = out_a.add(1);
                                        out_b = out_b.add(1);
                                    }
                                } else {
                                    if ca != 0 {
                                        abuf = ($shift_buf)(abuf, ea);
                                        alive -= (ea & 15) as u32;
                                        unsafe {
                                            *out_a = (ea >> $sym_sh_single) as u8;
                                            out_a = out_a.add(1);
                                        }
                                    } else if let Some((ni, nb, nl, no)) = unsafe {
                                        $sub_fn(
                                            &ta_ref.sub_lut,
                                            ($eob_expr)(ta_ref),
                                            ea,
                                            in_a,
                                            abuf,
                                            alive,
                                            out_a,
                                        )
                                    } {
                                        in_a = ni; abuf = nb; alive = nl; out_a = no;
                                    } else {
                                        slow_a = Some(ea);
                                    }
                                    if cb != 0 {
                                        bbuf = ($shift_buf)(bbuf, eb);
                                        blive -= (eb & 15) as u32;
                                        unsafe {
                                            *out_b = (eb >> $sym_sh_single) as u8;
                                            out_b = out_b.add(1);
                                        }
                                    } else if let Some((ni, nb, nl, no)) = unsafe {
                                        $sub_fn(
                                            &tb_ref.sub_lut,
                                            ($eob_expr)(tb_ref),
                                            eb,
                                            in_b,
                                            bbuf,
                                            blive,
                                            out_b,
                                        )
                                    } {
                                        in_b = ni; bbuf = nb; blive = nl; out_b = no;
                                    } else {
                                        slow_b = Some(eb);
                                    }
                                    if slow_a.is_some() || slow_b.is_some() {
                                        break 'single;
                                    }
                                }
                            }};
                        }
                        sstep!();
                        sstep!();
                        sstep!();
                        sstep!();
                        sstep!();
                        unsafe {
                            refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                            refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                        }
                    }
                } else {
                    let la = a.tables[a.cur_group].0.lut.as_ptr();
                    let lb = b.tables[b.cur_group].0.lut.as_ptr();
                    let ta_ref = &a.tables[a.cur_group].0;
                    let tb_ref = &b.tables[b.cur_group].0;
                    let aux_a = &*a.aux;
                    let aux_b = &*b.aux;
                    'multi: while out_a <= stop_a_ptr && out_b <= stop_b_ptr {
                        macro_rules! mstep {
                            ($refill:expr) => {{
                                let ea = unsafe { *la.add((abuf >> (64 - LUT_BITS)) as usize) };
                                let eb = unsafe { *lb.add((bbuf >> (64 - LUT_BITS)) as usize) };
                                if $refill {
                                    unsafe {
                                        refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                                        refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                                    }
                                }
                                let ca = (ea >> $cnt_sh) as usize;
                                let cb = (eb >> $cnt_sh) as usize;
                                if ca != 0 && cb != 0 {
                                    abuf = ($shift_buf)(abuf, ea);
                                    bbuf = ($shift_buf)(bbuf, eb);
                                    alive -= (ea & 15) as u32;
                                    blive -= (eb & 15) as u32;
                                    let wa: u32 = ($unpack_word)(ea, ca, aux_a);
                                    let wb: u32 = ($unpack_word)(eb, cb, aux_b);
                                    unsafe {
                                        (out_a as *mut u32).write_unaligned(wa.to_le());
                                        (out_b as *mut u32).write_unaligned(wb.to_le());
                                        out_a = out_a.add(($step_cnt)(ca));
                                        out_b = out_b.add(($step_cnt)(cb));
                                    }
                                } else {
                                    if ca != 0 {
                                        abuf = ($shift_buf)(abuf, ea);
                                        alive -= (ea & 15) as u32;
                                        let wa: u32 = ($unpack_word)(ea, ca, aux_a);
                                        unsafe {
                                            (out_a as *mut u32).write_unaligned(wa.to_le());
                                            out_a = out_a.add(($step_cnt)(ca));
                                        }
                                    } else if let Some((ni, nb, nl, no)) = unsafe {
                                        $sub_fn(
                                            &ta_ref.sub_lut,
                                            ($eob_expr)(ta_ref),
                                            ea,
                                            in_a,
                                            abuf,
                                            alive,
                                            out_a,
                                        )
                                    } {
                                        in_a = ni; abuf = nb; alive = nl; out_a = no;
                                    } else {
                                        slow_a = Some(ea);
                                    }
                                    if cb != 0 {
                                        bbuf = ($shift_buf)(bbuf, eb);
                                        blive -= (eb & 15) as u32;
                                        let wb: u32 = ($unpack_word)(eb, cb, aux_b);
                                        unsafe {
                                            (out_b as *mut u32).write_unaligned(wb.to_le());
                                            out_b = out_b.add(($step_cnt)(cb));
                                        }
                                    } else if let Some((ni, nb, nl, no)) = unsafe {
                                        $sub_fn(
                                            &tb_ref.sub_lut,
                                            ($eob_expr)(tb_ref),
                                            eb,
                                            in_b,
                                            bbuf,
                                            blive,
                                            out_b,
                                        )
                                    } {
                                        in_b = ni; bbuf = nb; blive = nl; out_b = no;
                                    } else {
                                        slow_b = Some(eb);
                                    }
                                    if slow_a.is_some() || slow_b.is_some() {
                                        break 'multi;
                                    }
                                }
                            }};
                        }
                        mstep!(false);
                        mstep!(false);
                        mstep!(false);
                        mstep!(true);
                    }
                }

                let wrote_a = unsafe { out_a.offset_from(out_a0) as usize };
                let wrote_b = unsafe { out_b.offset_from(out_b0) as usize };
                a.ck += wrote_a;
                b.ck += wrote_b;
                a.slice_rem_syms -= wrote_a;
                b.slice_rem_syms -= wrote_b;

                if slow_a.is_some() || slow_b.is_some() {
                    if let Some(ea) = slow_a {
                        a.r = Reg {
                            pos: unsafe { in_a.offset_from(data_base) as usize },
                            buf: abuf,
                            live: alive,
                        };
                        let eob = a.tables[a.cur_group].resolve_slow(
                            ea,
                            &mut a.r,
                            data,
                            &mut a.chunk,
                            &mut a.patches,
                            &mut a.ck,
                            &mut a.syms,
                        )?;
                        a.slice_rem_syms -= 1;
                        if eob {
                            a.finished = true;
                            a.active = false;
                        } else {
                            a.r.refill(data);
                            in_a = unsafe { data_base.add(a.r.pos) };
                            abuf = a.r.buf;
                            alive = a.r.live;
                        }
                    } else if a.active {
                        unsafe { refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive) };
                    }
                    if let Some(eb) = slow_b {
                        b.r = Reg {
                            pos: unsafe { in_b.offset_from(data_base) as usize },
                            buf: bbuf,
                            live: blive,
                        };
                        match b.tables[b.cur_group].resolve_slow(
                            eb,
                            &mut b.r,
                            data,
                            &mut b.chunk,
                            &mut b.patches,
                            &mut b.ck,
                            &mut b.syms,
                        ) {
                            Ok(eob) => {
                                b.slice_rem_syms -= 1;
                                if eob {
                                    b.finished = true;
                                    b.active = false;
                                } else {
                                    b.r.refill(data);
                                    in_b = unsafe { data_base.add(b.r.pos) };
                                    bbuf = b.r.buf;
                                    blive = b.r.live;
                                }
                            }
                            Err(e) => {
                                b.active = false;
                                b.failed = Some(e);
                            }
                        }
                    } else if b.active {
                        unsafe { refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive) };
                    }
                }

                if a.active {
                    if a.ck > CHUNK_STOP {
                        a.flush_chunk_cold();
                    }
                    if a.slice_rem_syms == 0 {
                        a.r = Reg {
                            pos: unsafe { in_a.offset_from(data_base) as usize },
                            buf: abuf,
                            live: alive,
                        };
                        a.advance_slice(data)?;
                    }
                }
                if b.active {
                    if b.ck > CHUNK_STOP {
                        b.flush_chunk_cold();
                    }
                    if b.slice_rem_syms == 0 {
                        b.r = Reg {
                            pos: unsafe { in_b.offset_from(data_base) as usize },
                            buf: bbuf,
                            live: blive,
                        };
                        if let Err(e) = b.advance_slice(data) {
                            b.active = false;
                            b.failed = Some(e);
                        }
                    }
                }
            }

            if a.active {
                a.r = Reg {
                    pos: unsafe { in_a.offset_from(data_base) as usize },
                    buf: abuf,
                    live: alive,
                };
            }
            if b.active {
                b.r = Reg {
                    pos: unsafe { in_b.offset_from(data_base) as usize },
                    buf: bbuf,
                    live: blive,
                };
            }
            Ok(())
        }
    };
}

// ============================================================================
// KindHybrid: u16 (2 KiB, 24 KiB for 2L < 32 KiB L1d) for !multi + u32 for multi
// ============================================================================

pub struct KindHybrid {
    pub u32_tbl: Huff,
    pub u16_tbl: HuffU16,
    pub multi: bool,
    pub has_u32: bool,
    pub alpha: u16,
    pub lens_cache: [u8; 258],
}

impl Default for KindHybrid {
    fn default() -> Self {
        Self {
            u32_tbl: Huff::default(),
            u16_tbl: HuffU16::default(),
            multi: false,
            has_u32: false,
            alpha: 0,
            lens_cache: [0; 258],
        }
    }
}

impl KindHybrid {
    #[cold]
    #[inline(never)]
    fn ensure_u32(&mut self) {
        if !self.has_u32 {
            self.u32_tbl
                .build_into(&self.lens_cache[..self.alpha as usize], false, false);
            self.has_u32 = true;
        }
    }

    #[cold]
    #[inline(never)]
    fn resolve_slow_u16<S: SymSink>(
        &self,
        e: u16,
        r: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck: &mut usize,
        syms: &mut S,
    ) -> Result<bool, ErrorKind> {
        if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.u16_tbl.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.u16_tbl.eob {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 {
            patches.push(*ck);
        }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_runs_hybrid_bmi2<S: SymSink>(
    tables: &[KindHybrid; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 { (safe_m, false) } else { (1, true) }
            };
            let res = if t.multi {
                t.u32_tbl.decode_run(&mut r, data, chunk, patches, &mut ck, syms, take * GROUP)
            } else {
                unsafe {
                    t.u16_tbl.decode_run_u1::<true, _>(
                        &mut r,
                        data,
                        chunk,
                        patches,
                        &mut ck,
                        syms,
                        take * GROUP,
                    )
                }
            };
            match res {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(err) => return (Err(err), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn drive_pair_hybrid_bmi2<S: SymSink>(
    a: &mut LaneState<KindHybrid, S>,
    b: &mut LaneState<KindHybrid, S>,
    data: &[u8],
) -> Result<(), ErrorKind> {
    let data_base = data.as_ptr();
    a.r.refill(data);
    b.r.refill(data);
    let mut in_a = unsafe { data_base.add(a.r.pos) };
    let mut abuf = a.r.buf;
    let mut alive = a.r.live;
    let mut in_b = unsafe { data_base.add(b.r.pos) };
    let mut bbuf = b.r.buf;
    let mut blive = b.r.live;

    loop {
        if !a.active || !b.active || a.slice_check_overran || b.slice_check_overran {
            break;
        }
        let ta_multi = a.tables[a.cur_group].multi;
        let tb_multi = b.tables[b.cur_group].multi;
        let both_single = !ta_multi && !tb_multi;
        let thresh = if both_single { SINGLE_STEPS } else { BATCH_SYMS };

        if a.slice_rem_syms < thresh {
            a.r = Reg {
                pos: unsafe { in_a.offset_from(data_base) as usize },
                buf: abuf,
                live: alive,
            };
            if a.finish_short_tail(data)? {
                break;
            }
            a.r.refill(data);
            in_a = unsafe { data_base.add(a.r.pos) };
            abuf = a.r.buf;
            alive = a.r.live;
            continue;
        }
        if b.slice_rem_syms < thresh {
            b.r = Reg {
                pos: unsafe { in_b.offset_from(data_base) as usize },
                buf: bbuf,
                live: blive,
            };
            match b.finish_short_tail(data) {
                Ok(true) => break,
                Ok(false) => {
                    b.r.refill(data);
                    in_b = unsafe { data_base.add(b.r.pos) };
                    bbuf = b.r.buf;
                    blive = b.r.live;
                    continue;
                }
                Err(e) => {
                    b.active = false;
                    b.failed = Some(e);
                    break;
                }
            }
        }

        let stop_a = (a.ck + (a.slice_rem_syms - thresh)).min(CHUNK_STOP);
        let stop_b = (b.ck + (b.slice_rem_syms - thresh)).min(CHUNK_STOP);
        let out_a0 = unsafe { a.chunk.as_mut_ptr().add(a.ck) };
        let out_b0 = unsafe { b.chunk.as_mut_ptr().add(b.ck) };
        let stop_a_ptr = unsafe { a.chunk.as_mut_ptr().add(stop_a) };
        let stop_b_ptr = unsafe { b.chunk.as_mut_ptr().add(stop_b) };
        let mut out_a = out_a0;
        let mut out_b = out_b0;

        if both_single {
            let mut slow_a16: Option<u16> = None;
            let mut slow_b16: Option<u16> = None;
            let ta_ref = &a.tables[a.cur_group].u16_tbl;
            let tb_ref = &b.tables[b.cur_group].u16_tbl;
            let la = ta_ref.lut.as_ptr();
            let lb = tb_ref.lut.as_ptr();
            unsafe {
                refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
            }
            'single: while out_a <= stop_a_ptr && out_b <= stop_b_ptr {
                macro_rules! sstep16 {
                    () => {{
                        let ea = unsafe { *la.add((abuf >> (64 - LUT_BITS)) as usize) };
                        let eb = unsafe { *lb.add((bbuf >> (64 - LUT_BITS)) as usize) };
                        let ca = (ea >> CNT_SH_U16) as usize;
                        let cb = (eb >> CNT_SH_U16) as usize;
                        if ca != 0 && cb != 0 {
                            abuf = abuf.wrapping_shl(ea as u32);
                            bbuf = bbuf.wrapping_shl(eb as u32);
                            alive -= (ea & 15) as u32;
                            blive -= (eb & 15) as u32;
                            unsafe {
                                *out_a = (ea >> SYM1_U16) as u8;
                                *out_b = (eb >> SYM1_U16) as u8;
                                out_a = out_a.add(1);
                                out_b = out_b.add(1);
                            }
                        } else {
                            if ca != 0 {
                                abuf = abuf.wrapping_shl(ea as u32);
                                alive -= (ea & 15) as u32;
                                unsafe {
                                    *out_a = (ea >> SYM1_U16) as u8;
                                    out_a = out_a.add(1);
                                }
                            } else if let Some((ni, nb, nl, no)) = unsafe {
                                try_inline_sub_u16(&ta_ref.sub_lut, ta_ref.eob, ea, in_a, abuf, alive, out_a)
                            } {
                                in_a = ni; abuf = nb; alive = nl; out_a = no;
                            } else {
                                slow_a16 = Some(ea);
                            }
                            if cb != 0 {
                                bbuf = bbuf.wrapping_shl(eb as u32);
                                blive -= (eb & 15) as u32;
                                unsafe {
                                    *out_b = (eb >> SYM1_U16) as u8;
                                    out_b = out_b.add(1);
                                }
                            } else if let Some((ni, nb, nl, no)) = unsafe {
                                try_inline_sub_u16(&tb_ref.sub_lut, tb_ref.eob, eb, in_b, bbuf, blive, out_b)
                            } {
                                in_b = ni; bbuf = nb; blive = nl; out_b = no;
                            } else {
                                slow_b16 = Some(eb);
                            }
                            if slow_a16.is_some() || slow_b16.is_some() {
                                break 'single;
                            }
                        }
                    }};
                }
                sstep16!();
                sstep16!();
                sstep16!();
                sstep16!();
                sstep16!();
                unsafe {
                    refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                    refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                }
            }
            let wrote_a = unsafe { out_a.offset_from(out_a0) as usize };
            let wrote_b = unsafe { out_b.offset_from(out_b0) as usize };
            a.ck += wrote_a;
            b.ck += wrote_b;
            a.slice_rem_syms -= wrote_a;
            b.slice_rem_syms -= wrote_b;
            if slow_a16.is_some() || slow_b16.is_some() {
                if let Some(ea) = slow_a16 {
                    a.r = Reg { pos: unsafe { in_a.offset_from(data_base) as usize }, buf: abuf, live: alive };
                    let eob = a.tables[a.cur_group].resolve_slow_u16(ea, &mut a.r, data, &mut a.chunk, &mut a.patches, &mut a.ck, &mut a.syms)?;
                    a.slice_rem_syms -= 1;
                    if eob { a.finished = true; a.active = false; } else {
                        a.r.refill(data); in_a = unsafe { data_base.add(a.r.pos) }; abuf = a.r.buf; alive = a.r.live;
                    }
                } else if a.active {
                    unsafe { refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive) };
                }
                if let Some(eb) = slow_b16 {
                    b.r = Reg { pos: unsafe { in_b.offset_from(data_base) as usize }, buf: bbuf, live: blive };
                    match b.tables[b.cur_group].resolve_slow_u16(eb, &mut b.r, data, &mut b.chunk, &mut b.patches, &mut b.ck, &mut b.syms) {
                        Ok(eob) => {
                            b.slice_rem_syms -= 1;
                            if eob { b.finished = true; b.active = false; } else {
                                b.r.refill(data); in_b = unsafe { data_base.add(b.r.pos) }; bbuf = b.r.buf; blive = b.r.live;
                            }
                        }
                        Err(e) => { b.active = false; b.failed = Some(e); }
                    }
                } else if b.active {
                    unsafe { refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive) };
                }
            }
        } else {
            if !a.tables[a.cur_group].has_u32 {
                a.tables[a.cur_group].ensure_u32();
            }
            if !b.tables[b.cur_group].has_u32 {
                b.tables[b.cur_group].ensure_u32();
            }
            let mut slow_a32: Option<u32> = None;
            let mut slow_b32: Option<u32> = None;
            let ta_ref = &a.tables[a.cur_group].u32_tbl;
            let tb_ref = &b.tables[b.cur_group].u32_tbl;
            let la = ta_ref.lut.as_ptr();
            let lb = tb_ref.lut.as_ptr();
            'multi: while out_a <= stop_a_ptr && out_b <= stop_b_ptr {
                macro_rules! mstep32 {
                    ($refill:expr) => {{
                        let ea = unsafe { *la.add((abuf >> (64 - LUT_BITS)) as usize) };
                        let eb = unsafe { *lb.add((bbuf >> (64 - LUT_BITS)) as usize) };
                        if $refill {
                            unsafe {
                                refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                                refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                            }
                        }
                        let ca = (ea >> CNT_SH) as usize;
                        let cb = (eb >> CNT_SH) as usize;
                        if ca != 0 && cb != 0 {
                            abuf = abuf.wrapping_shl(ea);
                            bbuf = bbuf.wrapping_shl(eb);
                            alive -= ea & 15;
                            blive -= eb & 15;
                            unsafe {
                                (out_a as *mut u32).write_unaligned((ea >> SYM1).to_le());
                                (out_b as *mut u32).write_unaligned((eb >> SYM1).to_le());
                                out_a = out_a.add(ca);
                                out_b = out_b.add(cb);
                            }
                        } else {
                            if ca != 0 {
                                abuf = abuf.wrapping_shl(ea);
                                alive -= ea & 15;
                                unsafe {
                                    (out_a as *mut u32).write_unaligned((ea >> SYM1).to_le());
                                    out_a = out_a.add(ca);
                                }
                            } else if let Some((ni, nb, nl, no)) = unsafe {
                                try_inline_sub_u32(&ta_ref.sub_lut, ta_ref.eob_sym(), ea, in_a, abuf, alive, out_a)
                            } {
                                in_a = ni; abuf = nb; alive = nl; out_a = no;
                            } else {
                                slow_a32 = Some(ea);
                            }
                            if cb != 0 {
                                bbuf = bbuf.wrapping_shl(eb);
                                blive -= eb & 15;
                                unsafe {
                                    (out_b as *mut u32).write_unaligned((eb >> SYM1).to_le());
                                    out_b = out_b.add(cb);
                                }
                            } else if let Some((ni, nb, nl, no)) = unsafe {
                                try_inline_sub_u32(&tb_ref.sub_lut, tb_ref.eob_sym(), eb, in_b, bbuf, blive, out_b)
                            } {
                                in_b = ni; bbuf = nb; blive = nl; out_b = no;
                            } else {
                                slow_b32 = Some(eb);
                            }
                            if slow_a32.is_some() || slow_b32.is_some() {
                                break 'multi;
                            }
                        }
                    }};
                }
                mstep32!(false);
                mstep32!(false);
                mstep32!(false);
                mstep32!(true);
            }
            let wrote_a = unsafe { out_a.offset_from(out_a0) as usize };
            let wrote_b = unsafe { out_b.offset_from(out_b0) as usize };
            a.ck += wrote_a;
            b.ck += wrote_b;
            a.slice_rem_syms -= wrote_a;
            b.slice_rem_syms -= wrote_b;
            if slow_a32.is_some() || slow_b32.is_some() {
                if let Some(ea) = slow_a32 {
                    a.r = Reg { pos: unsafe { in_a.offset_from(data_base) as usize }, buf: abuf, live: alive };
                    let eob = a.tables[a.cur_group].resolve_slow(ea, &mut a.r, data, &mut a.chunk, &mut a.patches, &mut a.ck, &mut a.syms)?;
                    a.slice_rem_syms -= 1;
                    if eob { a.finished = true; a.active = false; } else {
                        a.r.refill(data); in_a = unsafe { data_base.add(a.r.pos) }; abuf = a.r.buf; alive = a.r.live;
                    }
                } else if a.active {
                    unsafe { refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive) };
                }
                if let Some(eb) = slow_b32 {
                    b.r = Reg { pos: unsafe { in_b.offset_from(data_base) as usize }, buf: bbuf, live: blive };
                    match b.tables[b.cur_group].resolve_slow(eb, &mut b.r, data, &mut b.chunk, &mut b.patches, &mut b.ck, &mut b.syms) {
                        Ok(eob) => {
                            b.slice_rem_syms -= 1;
                            if eob { b.finished = true; b.active = false; } else {
                                b.r.refill(data); in_b = unsafe { data_base.add(b.r.pos) }; bbuf = b.r.buf; blive = b.r.live;
                            }
                        }
                        Err(e) => { b.active = false; b.failed = Some(e); }
                    }
                } else if b.active {
                    unsafe { refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive) };
                }
            }
        }

        if a.active {
            if a.ck > CHUNK_STOP { a.flush_chunk_cold(); }
            if a.slice_rem_syms == 0 {
                a.r = Reg { pos: unsafe { in_a.offset_from(data_base) as usize }, buf: abuf, live: alive };
                a.advance_slice(data)?;
            }
        }
        if b.active {
            if b.ck > CHUNK_STOP { b.flush_chunk_cold(); }
            if b.slice_rem_syms == 0 {
                b.r = Reg { pos: unsafe { in_b.offset_from(data_base) as usize }, buf: bbuf, live: blive };
                if let Err(e) = b.advance_slice(data) { b.active = false; b.failed = Some(e); }
            }
        }
    }

    if a.active {
        a.r = Reg { pos: unsafe { in_a.offset_from(data_base) as usize }, buf: abuf, live: alive };
    }
    if b.active {
        b.r = Reg { pos: unsafe { in_b.offset_from(data_base) as usize }, buf: bbuf, live: blive };
    }
    Ok(())
}

// ============================================================================
// Concrete TableKind implementations
// ============================================================================

pub struct KindU32(pub Huff);
pub struct KindU1Pdep(pub HuffU16);
pub struct KindU2Pdep(pub HuffU2);
pub struct KindU2K4Pdep(pub HuffU2K4);
pub struct KindU3Side(pub HuffU3);

def_drive_pair!(
    drive_pair_u32_bmi2,
    KindU32,
    u32,
    CNT_SH,
    SYM1,
    try_inline_sub_u32,
    |t: &Huff| t.eob_sym(),
    |buf: u64, e: u32| buf.wrapping_shl(e),
    |e: u32, _c: usize, _aux: &()| e >> SYM1,
    |c: usize| c,
    BATCH_SYMS
);

def_drive_pair!(
    drive_pair_u1_bmi2,
    KindU1Pdep,
    u16,
    CNT_SH_U16,
    SYM1_U16,
    try_inline_sub_u16,
    |t: &HuffU16| t.eob,
    |buf: u64, e: u16| buf.wrapping_shl(e as u32),
    |e: u16, c: usize, _aux: &()| unsafe { unpack_u1_pdep(e, c) },
    |c: usize| c,
    BATCH_SYMS
);

def_drive_pair!(
    drive_pair_u2_bmi2,
    KindU2Pdep,
    u16,
    CNT_SH_U16,
    SYM1_U2,
    try_inline_sub_u16,
    |t: &HuffU2| t.eob,
    |buf: u64, e: u16| buf << ((e & 15) as u32),
    |e: u16, c: usize, _aux: &()| unsafe { unpack_u2_pdep(e, c) },
    |c: usize| c,
    BATCH_SYMS
);

def_drive_pair!(
    drive_pair_k4_bmi2,
    KindU2K4Pdep,
    u16,
    CNT_SH_K4,
    SYM1_U2,
    try_inline_sub_k4,
    |t: &HuffU2K4| t.eob,
    |buf: u64, e: u16| buf << ((e & 15) as u32),
    |e: u16, tag: usize, _aux: &()| unsafe { unpack_k4_pdep(e, tag) },
    |tag: usize| K4_CNT[tag] as usize,
    BATCH_SYMS_K4
);

def_drive_pair!(
    drive_pair_u3_bmi2,
    KindU3Side,
    u16,
    CNT_SH_U16,
    SYM1_U3,
    try_inline_sub_u16,
    |t: &HuffU3| t.eob,
    |buf: u64, e: u16| buf.wrapping_shl(e as u32),
    |e: u16, _c: usize, aux: &PackTable| unsafe { *aux.pack.as_ptr().add((e >> SYM1_U3) as usize) },
    |c: usize| c,
    BATCH_SYMS
);

impl TableKind for KindU32 {
    type Entry = u32;
    type Aux = ();
    fn default_table() -> Self { Self(Huff::default()) }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, _aux: &mut ()) { self.0.build_into(lens, bp, bt); }
    fn is_multi(&self) -> bool { self.0.is_multi() }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u32, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.0.decode_entry_slow_pub(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.0.eob_sym() {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, _aux: &(), r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        unsafe { solo_slice_u32_bmi2(&self.0, r, data, chunk, patches, ck, syms, rem) }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], _aux: &(), runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        let raw: &[Huff; MAX_GROUPS] = unsafe { &*(tables as *const [Self; MAX_GROUPS] as *const [Huff; MAX_GROUPS]) };
        decode_runs_u32(raw, runs, r, data, chunk, patches, syms)
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_u32_bmi2(a, b, data) }
    }
}

impl TableKind for KindU1Pdep {
    type Entry = u16;
    type Aux = ();
    fn default_table() -> Self { Self(HuffU16::default()) }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, _aux: &mut ()) { self.0.build_into(lens, bp, bt); }
    fn is_multi(&self) -> bool { self.0.multi }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u16, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.0.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.0.eob {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, _aux: &(), r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        unsafe { solo_slice_u1_bmi2(&self.0, r, data, chunk, patches, ck, syms, rem) }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], _aux: &(), runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        let raw: &[HuffU16; MAX_GROUPS] = unsafe { &*(tables as *const [Self; MAX_GROUPS] as *const [HuffU16; MAX_GROUPS]) };
        unsafe { decode_runs_u1_pdep_bmi2(raw, runs, r, data, chunk, patches, syms) }
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_u1_bmi2(a, b, data) }
    }
}

impl TableKind for KindU2Pdep {
    type Entry = u16;
    type Aux = ();
    fn default_table() -> Self { Self(HuffU2::default()) }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, _aux: &mut ()) { self.0.build_into(lens, bp, bt); }
    fn is_multi(&self) -> bool { self.0.multi }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u16, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.0.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.0.eob {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, _aux: &(), r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        unsafe { solo_slice_u2_bmi2(&self.0, r, data, chunk, patches, ck, syms, rem) }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], _aux: &(), runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        let raw: &[HuffU2; MAX_GROUPS] = unsafe { &*(tables as *const [Self; MAX_GROUPS] as *const [HuffU2; MAX_GROUPS]) };
        unsafe { decode_runs_u2_pdep_bmi2(raw, runs, r, data, chunk, patches, syms) }
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_u2_bmi2(a, b, data) }
    }
}

impl TableKind for KindU2K4Pdep {
    type Entry = u16;
    type Aux = ();
    fn default_table() -> Self { Self(HuffU2K4::default()) }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, _aux: &mut ()) { self.0.build_into(lens, bp, bt); }
    fn is_multi(&self) -> bool { self.0.multi }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u16, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & (SUB_PTR_K4 | SYM256_K4)) == SYM256_K4 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.0.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.0.eob {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, _aux: &(), r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        unsafe { solo_slice_k4_bmi2(&self.0, r, data, chunk, patches, ck, syms, rem) }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], _aux: &(), runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        let raw: &[HuffU2K4; MAX_GROUPS] = unsafe { &*(tables as *const [Self; MAX_GROUPS] as *const [HuffU2K4; MAX_GROUPS]) };
        unsafe { decode_runs_u2k4_pdep_bmi2(raw, runs, r, data, chunk, patches, syms) }
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_k4_bmi2(a, b, data) }
    }
}

impl TableKind for KindU3Side {
    type Entry = u16;
    type Aux = PackTable;
    fn default_table() -> Self { Self(HuffU3::default()) }
    fn reset_aux(aux: &mut PackTable) { aux.reset(); }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, aux: &mut PackTable) { self.0.build_into(lens, bp, bt, aux); }
    fn is_multi(&self) -> bool { self.0.multi }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u16, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
            r.skip_short((e & 63) as u32);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.0.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.0.eob {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, aux: &PackTable, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        unsafe { solo_slice_u3_bmi2(&self.0, &aux.pack, r, data, chunk, patches, ck, syms, rem) }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], aux: &PackTable, runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        let raw: &[HuffU3; MAX_GROUPS] = unsafe { &*(tables as *const [Self; MAX_GROUPS] as *const [HuffU3; MAX_GROUPS]) };
        unsafe { decode_runs_u3_side_bmi2(raw, &aux.pack, runs, r, data, chunk, patches, syms) }
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_u3_bmi2(a, b, data) }
    }
}

impl TableKind for KindHybrid {
    type Entry = u32;
    type Aux = ();
    fn default_table() -> Self { Self::default() }
    fn build(&mut self, lens: &[u8], bp: bool, bt: bool, _aux: &mut ()) {
        let min_l = lens.iter().copied().min().unwrap_or(20) as usize;
        if bp && min_l * 2 <= LUT_BITS as usize {
            self.u32_tbl.build_into(lens, bp, bt);
            self.multi = self.u32_tbl.is_multi();
            self.has_u32 = true;
            if !self.multi {
                self.u16_tbl.build_into(lens, false, false);
            }
        } else {
            self.u16_tbl.build_into(lens, false, false);
            self.multi = false;
            self.has_u32 = false;
            self.alpha = lens.len() as u16;
            self.lens_cache[..lens.len()].copy_from_slice(lens);
        }
    }
    fn is_multi(&self) -> bool { self.multi }
    #[cold]
    #[inline(never)]
    fn resolve_slow<S: SymSink>(&self, e: u32, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S) -> Result<bool, ErrorKind> {
        if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(*ck);
            chunk[*ck & CHUNK_MASK] = 0;
            *ck += 1;
            return Ok(false);
        }
        let (s, after) = self.u32_tbl.decode_entry_slow_pub(e, *r, data);
        *r = after;
        let s = s?;
        if s == self.u32_tbl.eob_sym() {
            patches.flush(&chunk[..*ck], syms);
            syms.push_eob(s);
            *ck = 0;
            return Ok(true);
        }
        if s > 255 { patches.push(*ck); }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        Ok(false)
    }
    fn decode_slice_fast<S: SymSink>(&self, _aux: &(), r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, rem: usize) -> Result<bool, ErrorKind> {
        if self.multi {
            unsafe { solo_slice_u32_bmi2(&self.u32_tbl, r, data, chunk, patches, ck, syms, rem) }
        } else {
            unsafe { solo_slice_u1_bmi2(&self.u16_tbl, r, data, chunk, patches, ck, syms, rem) }
        }
    }
    fn decode_block_solo<S: SymSink>(tables: &[Self; MAX_GROUPS], _aux: &(), runs: &[(u8, u16)], r: Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, syms: &mut S) -> (Result<(), ErrorKind>, Reg) {
        unsafe { decode_runs_hybrid_bmi2(tables, runs, r, data, chunk, patches, syms) }
    }
    fn drive_pair<S: SymSink>(a: &mut LaneState<Self, S>, b: &mut LaneState<Self, S>, data: &[u8]) -> Result<(), ErrorKind> {
        unsafe { drive_pair_hybrid_bmi2(a, b, data) }
    }
}

// ============================================================================
// Rolling two-lane scheduler (generic over SymSink, with 1-block solo fast path)
// ============================================================================

pub struct TwoLaneScratch<T: TableKind, S: SymSink = Vec<u16>> {
    pub a: LaneState<T, S>,
    pub b: LaneState<T, S>,
    pub ready_q: VecDeque<FinishedSpec<S>>,
    pub free_bufs: Vec<S>,
}

impl<T: TableKind, S: SymSink> Default for TwoLaneScratch<T, S> {
    fn default() -> Self {
        let mut free_bufs = Vec::with_capacity(MAX_SPEC_QUEUE);
        for _ in 0..MAX_SPEC_QUEUE {
            let mut v = S::default();
            v.reserve_block();
            free_bufs.push(v);
        }
        Self {
            a: LaneState::default(),
            b: LaneState::default(),
            ready_q: VecDeque::with_capacity(MAX_SPEC_QUEUE),
            free_bufs,
        }
    }
}

impl<T: TableKind, S: SymSink> TwoLaneScratch<T, S> {
    fn clear_spec(&mut self) {
        self.b.active = false;
        self.b.finished = false;
        self.b.failed = None;
        while let Some(mut f) = self.ready_q.pop_front() {
            f.syms.clear_buf();
            self.free_bufs.push(f.syms);
        }
    }
}

pub fn scan_two_lane_sink<T: TableKind, S: SymSink>(
    data: &[u8],
    scratch: &mut TwoLaneScratch<T, S>,
    precomputed_cands: Option<&[Candidate]>,
    mut on_block: impl FnMut(&HeaderMeta, u64, &S),
) -> Result<(usize, usize), ErrorKind> {
    let owned_cands;
    let cands: &[Candidate] = match precomputed_cands {
        Some(c) => c,
        None => {
            owned_cands = find_candidates(data);
            &owned_cands
        }
    };

    // Single-block inputs (< 2 candidates, e.g. `runs`, `onebyte`): direct single-lane path!
    if cands.len() < 2 {
        let mut byte_off = 0usize;
        let mut blocks = 0usize;
        let mut total_syms = 0usize;
        while byte_off < data.len() {
            if byte_off + 4 > data.len() || &data[byte_off..byte_off + 3] != b"BZh" {
                return Err(ErrorKind::BadHeader);
            }
            let d = data[byte_off + 3];
            if !(b'1'..=b'9').contains(&d) {
                return Err(ErrorKind::BadLevel);
            }
            let level = (d - b'0') as u32;
            let mut br = Bits::at(data, ((byte_off + 4) as u64) * 8);
            loop {
                T::reset_aux(&mut scratch.a.aux);
                let parsed = parse_block_header(&mut br, level, &mut scratch.a.runs, |g, lens, bp, bt| {
                    scratch.a.tables[g].build(lens, bp, bt, &mut scratch.a.aux);
                })?;
                let Some((meta, r)) = parsed else {
                    let bit_pos = br.bit_pos();
                    byte_off = ((bit_pos + 7) / 8) as usize;
                    break;
                };
                scratch.a.syms.clear_buf();
                let (res, r_end) = T::decode_block_solo(
                    &scratch.a.tables,
                    &scratch.a.aux,
                    &scratch.a.runs[..meta.n_runs],
                    r,
                    data,
                    &mut scratch.a.chunk,
                    &mut scratch.a.patches,
                    &mut scratch.a.syms,
                );
                br.set(r_end);
                res?;
                blocks += 1;
                total_syms += scratch.a.syms.sym_len();
                on_block(&meta, r_end.bit_pos(), &scratch.a.syms);
            }
        }
        return Ok((blocks, total_syms));
    }

    let mut cand_idx = 0usize;
    let mut byte_off = 0usize;
    let mut blocks = 0usize;
    let mut total_syms = 0usize;

    let next_cand = |cidx: &mut usize, after_bit: u64| -> Option<Candidate> {
        while *cidx < cands.len() && cands[*cidx].bit_pos <= after_bit {
            *cidx += 1;
        }
        if *cidx < cands.len() {
            let c = cands[*cidx];
            *cidx += 1;
            Some(c)
        } else {
            None
        }
    };

    scratch.clear_spec();

    while byte_off < data.len() {
        if byte_off + 4 > data.len() || &data[byte_off..byte_off + 3] != b"BZh" {
            return Err(ErrorKind::BadHeader);
        }
        let d = data[byte_off + 3];
        if !(b'1'..=b'9').contains(&d) {
            return Err(ErrorKind::BadLevel);
        }
        let level = (d - b'0') as u32;
        let mut cur_bit = ((byte_off + 4) as u64) * 8;

        loop {
            if let Some(front) = scratch.ready_q.front() {
                if front.start_bit == cur_bit && front.level == level {
                    let mut done = scratch.ready_q.pop_front().unwrap();
                    blocks += 1;
                    total_syms += done.syms.sym_len();
                    on_block(&done.meta, done.end_bit, &done.syms);
                    cur_bit = done.end_bit;
                    done.syms.clear_buf();
                    scratch.free_bufs.push(done.syms);
                    continue;
                }
            }

            let promoted = if scratch.ready_q.is_empty()
                && (scratch.b.active || scratch.b.finished)
                && scratch.b.failed.is_none()
                && scratch.b.start_bit == cur_bit
                && scratch.b.level == level
            {
                std::mem::swap(&mut scratch.a, &mut scratch.b);
                scratch.b.active = false;
                scratch.b.finished = false;
                scratch.b.failed = None;
                true
            } else {
                false
            };

            if !promoted {
                let has_block = scratch.a.start_block(data, cur_bit, level)?;
                if !has_block {
                    let bit_pos = scratch.a.r.bit_pos();
                    byte_off = ((bit_pos + 7) / 8) as usize;
                    break;
                }
                let stale = scratch
                    .ready_q
                    .front()
                    .map_or(false, |f| f.start_bit <= cur_bit)
                    || ((scratch.b.active || scratch.b.finished) && scratch.b.start_bit <= cur_bit);
                if stale {
                    scratch.clear_spec();
                }
            } else if scratch.a.finished {
                let end_bit = scratch.a.r.bit_pos();
                blocks += 1;
                total_syms += scratch.a.syms.sym_len();
                on_block(scratch.a.meta.as_ref().unwrap(), end_bit, &scratch.a.syms);
                cur_bit = end_bit;
                continue;
            }

            let try_launch_b = |sc: &mut TwoLaneScratch<T, S>, cidx: &mut usize| {
                if !sc.b.active
                    && !sc.b.finished
                    && sc.b.failed.is_none()
                    && sc.ready_q.len() < MAX_SPEC_QUEUE
                {
                    let after = sc
                        .ready_q
                        .back()
                        .map_or(sc.a.start_bit, |f| f.start_bit);
                    if let Some(c) = next_cand(cidx, after) {
                        match sc.b.start_block(data, c.bit_pos, c.level) {
                            Ok(true) => {}
                            Ok(false) => {
                                sc.b.active = false;
                            }
                            Err(e) => {
                                sc.b.active = false;
                                sc.b.failed = Some(e);
                            }
                        }
                    }
                }
            };

            try_launch_b(scratch, &mut cand_idx);

            while scratch.a.active && scratch.b.active {
                T::drive_pair(&mut scratch.a, &mut scratch.b, data)?;
                if scratch.a.active && scratch.b.active {
                    if scratch.a.slice_check_overran {
                        scratch.a.finish_short_tail(data)?;
                    }
                    if scratch.b.active && scratch.b.slice_check_overran {
                        if let Err(e) = scratch.b.finish_short_tail(data) {
                            scratch.b.active = false;
                            scratch.b.failed = Some(e);
                        }
                    }
                }
                if scratch.a.active && scratch.b.finished {
                    if let Some(mut buf) = scratch.free_bufs.pop() {
                        buf.clear_buf();
                        std::mem::swap(&mut buf, &mut scratch.b.syms);
                        scratch.ready_q.push_back(FinishedSpec {
                            start_bit: scratch.b.start_bit,
                            end_bit: scratch.b.r.bit_pos(),
                            level: scratch.b.level,
                            meta: scratch.b.meta.take().unwrap(),
                            syms: buf,
                        });
                        scratch.b.finished = false;
                        try_launch_b(scratch, &mut cand_idx);
                    }
                }
            }

            if scratch.a.active {
                scratch.a.finish_solo(data)?;
            }

            let end_bit = scratch.a.r.bit_pos();
            blocks += 1;
            total_syms += scratch.a.syms.sym_len();
            on_block(scratch.a.meta.as_ref().unwrap(), end_bit, &scratch.a.syms);
            cur_bit = end_bit;
        }
    }

    Ok((blocks, total_syms))
}

pub fn scan_two_lane<T: TableKind>(
    data: &[u8],
    scratch: &mut TwoLaneScratch<T, Vec<u16>>,
    precomputed_cands: Option<&[Candidate]>,
    mut on_block: impl FnMut(&HeaderMeta, u64, &[u16]),
) -> Result<(usize, usize), ErrorKind> {
    scan_two_lane_sink(data, scratch, precomputed_cands, |m, eb, sv| on_block(m, eb, sv))
}
