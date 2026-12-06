#![forbid(unsafe_code)]
//! `V1_rle_u32_b10`: `4 KiB/table` (`[u32; 1024]`, identical L1d footprint to shipped `C0`)
//! run-collapsed Huffman root LUT emitting `(lit, one, dense_lits)` (`BitmapBuf`) directly.
//!
//! Root LUT entry layout (`u32`, bits `4..5` always `00` for zero-`and` `shlx`):
//! - `tag = e >> 30`:
//!   - `tag == 3`: **Pure `RUNA`/`RUNB` streak (`1..=10` symbols, 0 literals!)**
//!     - `bits[0..3]`: total bits (`1..=10`), `[4..5] = 00`
//!     - `k[6..9]`: number of run symbols (`1..=10`)
//!     - `one_mask[10..19]`: bit `i` = 1 iff symbol `i` is `RUNB`
//!   - `tag == 2`: **`1` literal (`2..=256`, zero `Patches`!) + `0..=8` trailing `RUNA`/`RUNB`**
//!     - `bits[0..3]`: total bits (`1..=10`), `[4..5] = 00`
//!     - `nsym[6..9]`: `1..=9` (`1` literal + `nsym-1` trailing runs)
//!     - `mtf0[10..17]`: `(sym0 - 1) as u8` (`1..=255`)
//!     - `trail_one[18..25]`: 8-bit `RUNB` mask for the trailing runs (shifted by +1 on emit)
//!   - `tag == 1`: **`2` or `3` pure literals (`2..=256`, zero `Patches`!)**
//!     - `bits[0..3]`: total bits (`1..=10`), `[4..5] = 00`
//!     - `mtf0[6..13]`, `mtf1[14..21]`, `mtf2[22..29]` (`mtf2 == 0` uniquely means 2 literals,
//!       since every valid `mtf_idx` is in `1..=255`!)
//!   - `tag == 0`: Slow (`EOB_FAST`, `SUB_PTR`, `BAD`, or `0` for `> 10`-bit fallback).

use crate::bits::Reg;
use crate::parse::{BitmapBuf, ParsedBlock, GROUP, MAX_ALPHA, MAX_GROUPS, PAIR_GATE_SEL};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
pub const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const TAG_SH: u32 = 30;
const TAG_LITS23: u32 = 1 << TAG_SH;
const TAG_LIT_RUN: u32 = 2 << TAG_SH;
const TAG_PURE_RUN: u32 = 3 << TAG_SH;

const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;

const LCHUNK_LEN: usize = 1042;
const LCHUNK_STOP: usize = 1000;

/// Max symbols a single 4-step batch can produce (`4 * 10 = 40`).
const BATCH_MAX_SYMS: usize = 40;

#[cold]
#[inline(always)]
fn cold() {}

pub struct RleHuffU32 {
    pub lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    /// Code lengths for all symbols `0..=256` (`sym_len[s]`).
    sym_len: [u8; 257],
    min_len: u32,
    alpha: i32,
    eob: u16,
}

impl Default for RleHuffU32 {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 257],
            min_len: 1,
            alpha: 0,
            eob: 0,
        }
    }
}

impl RleHuffU32 {
    pub fn build_into(&mut self, lens: &[u8], build_multi: bool) {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(257);
        self.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            self.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        self.limit = limit;
        self.base = base;
        self.min_len = min_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;

        // K=1 table on stack (2 KiB, L1d-hot): `(sym << 5) | len`, `0` = non-fast/EOB/BAD/>10.
        let mut k1 = [0u16; LUT_LEN];
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in (min_l as u32)..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }

        // Fill K=1 stack lookup + base LUT for non-fast entries
        for zn in (min_l as u32)..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..self.alpha)
                    .contains(&idx)
                    .then(|| self.perm[idx as usize]);
                match s {
                    Some(sym) if sym == eob => {
                        self.lut[off_p..off_p + span].fill(EOB_FAST | zn);
                    }
                    Some(sym) => {
                        k1[off_p..off_p + span].fill((sym << 5) | (zn as u16));
                    }
                    None => {
                        self.lut[off_p..off_p + span].fill(BAD);
                    }
                }
            }
        }

        let can_multi = build_multi && 2 * min_l <= LUT_BITS as usize;
        let mask = LUT_LEN - 1;

        // Build fast entries with template cloning across literals of identical length `zn`
        for zn in (min_l as u32)..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = can_multi && zn + (min_l as u32) <= LUT_BITS;
            let mut lit_tpl: Option<(usize, u32)> = None;

            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let Some(s1) = (0..self.alpha)
                    .contains(&idx)
                    .then(|| self.perm[idx as usize])
                else {
                    continue;
                };
                if s1 == eob {
                    continue;
                }
                if !pairable {
                    let e = if s1 <= 1 {
                        TAG_PURE_RUN | ((s1 as u32) << 10) | (1u32 << 6) | zn
                    } else {
                        let mtf0 = (s1 - 1) as u32;
                        TAG_LIT_RUN | (mtf0 << 10) | (1u32 << 6) | zn
                    };
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }

                if s1 <= 1 {
                    // Pure RUNA/RUNB streak starting with s1 (up to 10 run symbols!)
                    for u in 0..span {
                        let mut tot = zn;
                        let mut k = 1u32;
                        let mut om = s1 as u32;
                        let mut rem_bits = u << zn;
                        while tot < LUT_BITS {
                            let kv = k1[rem_bits & mask];
                            if kv == 0 {
                                break;
                            }
                            let ns = kv >> 5;
                            let nl = (kv & 31) as u32;
                            if ns > 1 || tot + nl > LUT_BITS {
                                break;
                            }
                            om |= (ns as u32) << k;
                            k += 1;
                            tot += nl;
                            rem_bits <<= nl;
                        }
                        self.lut[off_p + u] = TAG_PURE_RUN | (om << 10) | (k << 6) | tot;
                    }
                } else {
                    // Literal s1 in 2..=256 (mtf0 in 1..=255)
                    let mtf0 = (s1 - 1) as u32;
                    if let Some((off0, mtf_tpl)) = lit_tpl {
                        // Every entry in `off0..off0+span` is either TAG_LIT_RUN (mtf0 at bit 10)
                        // or TAG_LITS23 (mtf0 at bit 6). Apply exact shift per entry!
                        let d_run = mtf0.wrapping_sub(mtf_tpl) << 10;
                        let d_lit = mtf0.wrapping_sub(mtf_tpl) << 6;
                        let (left, right) = self.lut.split_at_mut(off_p);
                        for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                            let d = if (src >> TAG_SH) == 2 { d_run } else { d_lit };
                            *dst = src.wrapping_add(d);
                        }
                        continue;
                    }
                    for u in 0..span {
                        let rem0 = (u << zn) & mask;
                        let kv2 = k1[rem0];
                        if kv2 == 0 || zn + ((kv2 & 31) as u32) > LUT_BITS {
                            self.lut[off_p + u] = TAG_LIT_RUN | (mtf0 << 10) | (1u32 << 6) | zn;
                            continue;
                        }
                        let s2 = kv2 >> 5;
                        let l2 = (kv2 & 31) as u32;
                        if s2 <= 1 {
                            // LIT + 1..=8 trailing RUNA/RUNB!
                            let mut tot = zn + l2;
                            let mut nsym = 2u32;
                            let mut trail_om = s2 as u32;
                            let mut rem_bits = rem0 << l2;
                            while tot < LUT_BITS && nsym < 9 {
                                let kv = k1[rem_bits & mask];
                                if kv == 0 {
                                    break;
                                }
                                let ns = kv >> 5;
                                let nl = (kv & 31) as u32;
                                if ns > 1 || tot + nl > LUT_BITS {
                                    break;
                                }
                                trail_om |= (ns as u32) << (nsym - 1);
                                nsym += 1;
                                tot += nl;
                                rem_bits <<= nl;
                            }
                            self.lut[off_p + u] =
                                TAG_LIT_RUN | (trail_om << 18) | (mtf0 << 10) | (nsym << 6) | tot;
                        } else {
                            // 2 or 3 consecutive literals!
                            let mtf1 = (s2 - 1) as u32;
                            let mut tot = zn + l2;
                            let mut mtf2 = 0u32;
                            if tot < LUT_BITS {
                                let kv3 = k1[(rem0 << l2) & mask];
                                if kv3 != 0 {
                                    let s3 = kv3 >> 5;
                                    let l3 = (kv3 & 31) as u32;
                                    if s3 >= 2 && tot + l3 <= LUT_BITS {
                                        mtf2 = (s3 - 1) as u32;
                                        tot += l3;
                                    }
                                }
                            }
                            self.lut[off_p + u] =
                                TAG_LITS23 | (mtf2 << 22) | (mtf1 << 14) | (mtf0 << 6) | tot;
                        }
                    }
                    lit_tpl = Some((off_p, mtf0));
                }
            }
        }

        // Long codes (> 10 bits) SubLut — identical to C0
        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u32; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (LUT_BITS + 1).max(min_l as u32);
        let mut a_hi = a;
        for zn in start_zn..=(max_l as u32) {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            ranges[(zn - 11) as usize] = (zn, a_hi, hi);
            if hi >= a_hi {
                let sh = zn - LUT_BITS;
                let w_lo = (a_hi >> sh) as usize;
                let w_hi = ((hi >> sh) as usize).min(LUT_LEN - 1);
                for w in w_lo..=w_hi {
                    match pending {
                        Some((pw, _)) if pw == w => {}
                        Some((pw, pd)) => assign(&mut self.lut, pw, pd),
                        None => {}
                    }
                    pending = Some((w, sh));
                }
            }
            a_hi = 2 * a_hi.max(hi + 1);
        }
        if let Some((pw, pd)) = pending {
            assign(&mut self.lut, pw, pd);
        }
        if sub_used == 0 {
            return;
        }
        self.sub_lut[..sub_used].fill(SUB_BAD_U16);
        for &(zn, lo_c, hi_c) in &ranges {
            if zn == 0 || lo_c > hi_c {
                continue;
            }
            let sh = zn - LUT_BITS;
            for p in lo_c..=hi_c {
                let e_root = self.lut[(p >> sh) as usize];
                if (e_root & SUB_PTR) == 0 {
                    continue;
                }
                let d_w = (e_root >> 16) & 15;
                let sub_off = (e_root & 0xffff) as usize;
                let idx_sym = (p as i32) - self.base[zn as usize];
                let se = if (0..self.alpha).contains(&idx_sym) {
                    (self.perm[idx_sym as usize] << 6) | (zn as u16)
                } else {
                    SUB_BAD_U16
                };
                let pad = d_w - sh;
                let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
                self.sub_lut[sub_off + local..sub_off + local + (1usize << pad)].fill(se);
            }
        }
    }

    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(self.eob), r);
        } else if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zvec = r.peek(data, zn) as i32;
        }
        r.skip(zn);
        r.refill(data);
        (self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode), r)
    }

    /// Decode a single symbol (used for `rem_syms < 10` tail at selector boundaries).
    #[inline(always)]
    fn decode_one_sym(&self, r: &mut Reg, data: &[u8]) -> Result<u16, ErrorKind> {
        let e = self.lut[r.peek(data, LUT_BITS) as usize];
        let tag = e >> TAG_SH;
        match tag {
            3 => {
                // First symbol is RUNA (0) or RUNB (1)
                let s = (e >> 10) & 1;
                r.skip_short(self.sym_len[s as usize] as u32);
                Ok(s as u16)
            }
            2 => {
                let s = ((e >> 10) & 0xff) + 1;
                r.skip_short(self.sym_len[s as usize] as u32);
                Ok(s as u16)
            }
            1 => {
                let s = ((e >> 6) & 0xff) + 1;
                r.skip_short(self.sym_len[s as usize] as u32);
                Ok(s as u16)
            }
            _ => {
                let (res, after) = self.decode_entry_slow(e, *r, data);
                *r = after;
                res
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        lchunk: &mut [u8; LCHUNK_LEN],
        lck_out: &mut usize,
        lit_acc_out: &mut u64,
        one_acc_out: &mut u64,
        pos_out: &mut u32,
        bmp: &mut BitmapBuf,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut lck = *lck_out;
        let mut lit_acc = *lit_acc_out;
        let mut one_acc = *one_acc_out;
        let mut pos = *pos_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! commit_word {
            ($blit:expr, $bone:expr, $bpos:expr) => {{
                let bl: u64 = $blit;
                let bo: u64 = $bone;
                let bp: u32 = $bpos;
                lit_acc |= bl << pos;
                one_acc |= bo << pos;
                let np = pos + bp;
                if np >= 64 {
                    bmp.lit.push(lit_acc);
                    bmp.one.push(one_acc);
                    let carry_sh = 64 - pos;
                    if pos == 0 {
                        lit_acc = 0;
                        one_acc = 0;
                    } else {
                        lit_acc = bl >> carry_sh;
                        one_acc = bo >> carry_sh;
                    }
                    pos = np - 64;
                } else {
                    pos = np;
                }
            }};
        }

        macro_rules! finish_eob {
            ($blit:expr, $bone:expr, $bpos:expr) => {{
                commit_word!($blit, $bone, $bpos);
                // Set EOB's own bit in `one` (and 0 in `lit`), record `end`, push final + 2 zero words
                bmp.end = bmp.lit.len() * 64 + pos as usize;
                one_acc |= 1u64 << pos;
                bmp.lit.push(lit_acc);
                bmp.one.push(one_acc);
                bmp.lit.push(0);
                bmp.one.push(0);
                bmp.lit.push(0);
                bmp.one.push(0);
                bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                *lck_out = 0;
                *lit_acc_out = 0;
                *one_acc_out = 0;
                *pos_out = 0;
                *r_out = r;
                return Ok(true);
            }};
        }

        macro_rules! step_v1 {
            ($blit:ident, $bone:ident, $bpos:ident, $refill:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                let tag = e >> TAG_SH;
                if tag == 3 {
                    // Pure RUNA/RUNB streak (1..=10 symbols!)
                    r.skip_short_shl_low4(e);
                    $bone |= (((e >> 10) & 0x3ff) as u64) << $bpos;
                    $bpos += (e >> 6) & 15;
                } else if tag == 2 {
                    // 1 literal + 0..=8 trailing RUNA/RUNB
                    r.skip_short_shl_low4(e);
                    $blit |= 1u64 << $bpos;
                    let om = 1u64 | ((((e >> 18) & 0xff) as u64) << 1);
                    $bone |= om << $bpos;
                    lchunk[lck & 1023] = (e >> 10) as u8;
                    lck += 1;
                    $bpos += (e >> 6) & 15;
                } else if tag == 1 {
                    // 2 or 3 pure literals
                    r.skip_short_shl_low4(e);
                    let k = 2u32 + u32::from(((e >> 22) & 0xff) != 0);
                    let m = (1u64 << k) - 1;
                    $blit |= m << $bpos;
                    $bone |= m << $bpos;
                    let idx = lck & 1023;
                    lchunk[idx..idx + 4].copy_from_slice(&(e >> 6).to_le_bytes());
                    lck += k as usize;
                    $bpos += k;
                } else {
                    cold();
                    let (res, after) = self.decode_entry_slow(e, r, data);
                    r = after;
                    let s = match res {
                        Ok(s) => s,
                        Err(err) => {
                            *r_out = r;
                            return Err(err);
                        }
                    };
                    if s == eob {
                        finish_eob!($blit, $bone, $bpos);
                    }
                    if s >= 2 {
                        $blit |= 1u64 << $bpos;
                        $bone |= 1u64 << $bpos;
                        lchunk[lck & 1023] = (s - 1) as u8;
                        lck += 1;
                    } else if s == 1 {
                        $bone |= 1u64 << $bpos;
                    }
                    $bpos += 1;
                }
            }};
        }

        r.refill(data);
        while rem_syms >= BATCH_MAX_SYMS {
            let mut blit = 0u64;
            let mut bone = 0u64;
            let mut bpos = 0u32;
            step_v1!(blit, bone, bpos, false);
            step_v1!(blit, bone, bpos, false);
            step_v1!(blit, bone, bpos, false);
            step_v1!(blit, bone, bpos, true);
            commit_word!(blit, bone, bpos);
            rem_syms -= bpos as usize;
            if lck > LCHUNK_STOP {
                bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                lck = 0;
            }
        }

        // Single-lookup tail while >= 10 symbols remain
        while rem_syms >= LUT_BITS as usize {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let mut blit = 0u64;
            let mut bone = 0u64;
            let mut bpos = 0u32;
            step_v1!(blit, bone, bpos, false);
            commit_word!(blit, bone, bpos);
            rem_syms -= bpos as usize;
            if lck > LCHUNK_STOP {
                bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                lck = 0;
            }
        }

        // Exact 1-symbol tail (< 10 symbols before selector boundary)
        while rem_syms > 0 {
            let s = match self.decode_one_sym(&mut r, data) {
                Ok(s) => s,
                Err(err) => {
                    *r_out = r;
                    return Err(err);
                }
            };
            if s == eob {
                finish_eob!(0u64, 0u64, 0u32);
            }
            let (bl, bo) = if s >= 2 {
                lchunk[lck & 1023] = (s - 1) as u8;
                lck += 1;
                (1u64, 1u64)
            } else {
                (0u64, u64::from(s))
            };
            commit_word!(bl, bo, 1);
            rem_syms -= 1;
            if lck > LCHUNK_STOP {
                bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                lck = 0;
            }
        }

        *lck_out = lck;
        *lit_acc_out = lit_acc;
        *one_acc_out = one_acc;
        *pos_out = pos;
        *r_out = r;
        Ok(false)
    }

    #[allow(dead_code)]
    pub fn census_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        target: usize,
    ) -> (u64, u64, u64, u64, u64, bool) {
        let mut r = *r_out;
        let mut rem_syms = target;
        let mut lookups = 0u64;
        let mut pure_runs = 0u64;
        let mut lit_runs = 0u64;
        let mut lits23 = 0u64;
        let mut syms_out = 0u64;
        r.refill(data);
        while rem_syms >= LUT_BITS as usize {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            lookups += 1;
            match e >> TAG_SH {
                3 => {
                    r.skip_short_shl_low4(e);
                    let k = ((e >> 6) & 15) as usize;
                    pure_runs += 1;
                    syms_out += k as u64;
                    rem_syms -= k;
                }
                2 => {
                    r.skip_short_shl_low4(e);
                    let k = ((e >> 6) & 15) as usize;
                    lit_runs += 1;
                    syms_out += k as u64;
                    rem_syms -= k;
                }
                1 => {
                    r.skip_short_shl_low4(e);
                    let k = 2 + usize::from(((e >> 22) & 0xff) != 0);
                    lits23 += 1;
                    syms_out += k as u64;
                    rem_syms -= k;
                }
                _ => {
                    let (s, after) = self.decode_entry_slow(e, r, data);
                    r = after;
                    let s = s.expect("valid census");
                    syms_out += 1;
                    rem_syms -= 1;
                    if s == self.eob {
                        *r_out = r;
                        return (lookups, pure_runs, lit_runs, lits23, syms_out, true);
                    }
                }
            }
        }
        while rem_syms > 0 {
            lookups += 1;
            let s = self.decode_one_sym(&mut r, data).expect("valid census");
            syms_out += 1;
            rem_syms -= 1;
            if s == self.eob {
                *r_out = r;
                return (lookups, pure_runs, lit_runs, lits23, syms_out, true);
            }
        }
        *r_out = r;
        (lookups, pure_runs, lit_runs, lits23, syms_out, false)
    }
}

pub struct ScratchV1 {
    pub tables: Box<[RleHuffU32; MAX_GROUPS]>,
    pub lchunk: Box<[u8; LCHUNK_LEN]>,
}

impl Default for ScratchV1 {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| RleHuffU32::default())),
            lchunk: Box::new([0u8; LCHUNK_LEN]),
        }
    }
}

#[inline(never)]
pub fn build_tables_v1(blk: &ParsedBlock, sc: &mut ScratchV1) {
    let build_multi = blk.n_sel >= PAIR_GATE_SEL;
    for (g, lens) in blk.lens.iter().enumerate() {
        if (blk.used_groups & (1u8 << g)) != 0 {
            sc.tables[g].build_into(lens, build_multi);
        }
    }
}

#[inline(never)]
pub fn decode_block_v1(
    blk: &ParsedBlock,
    data: &[u8],
    sc: &mut ScratchV1,
    bmp: &mut BitmapBuf,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut lck = 0usize;
    let mut lit_acc = 0u64;
    let mut one_acc = 0u64;
    let mut pos = 0u32;
    for &(g, n) in &blk.runs {
        let mut rem = n as usize;
        let t = &sc.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run(
                &mut r,
                data,
                &mut sc.lchunk,
                &mut lck,
                &mut lit_acc,
                &mut one_acc,
                &mut pos,
                bmp,
                take * GROUP,
            ) {
                Ok(true) => return Ok(r.bit_pos()),
                Ok(false) => {}
                Err(err) => return Err(err),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }
    Err(ErrorKind::SelectorOverrun)
}
