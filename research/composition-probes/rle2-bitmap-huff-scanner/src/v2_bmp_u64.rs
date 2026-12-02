#![forbid(unsafe_code)]
//! `V2_bmp_u64_b10` (`8 KiB/table`, `B=10`) and `V3_bmp_u64_b9` (`4 KiB/table`, `B=9`):
//! Branchless 64-bit bit-accumulator Huffman root LUTs emitting `(lit, one, dense_lits)`
//! (`BitmapBuf`) directly in a single straight-line fast path for ANY combination of
//! up to `LUT_BITS` total symbols and up to `3` literals (`2..=256`, zero `Patches`!).
//!
//! Root LUT entry layout (`u64`, bits `4..5` always `00` for zero-`and` `shlx`):
//! - bit `63` == `0` (fast entry, `(e as i64) >= 0`):
//!   - `bits[0..3]`: total bits consumed (`1..=LUT_BITS`), `[4..5] = 00`
//!   - `nsym[6..9]`: total symbols consumed (`1..=LUT_BITS`)
//!   - `nlit[10..11]`: number of literals (`0..=3`)
//!   - `lit_mask[12..21]`: 10-bit mask (`1` where symbol `i` is a literal `2..=256`)
//!   - `one_mask[22..31]`: 10-bit mask (`1` where symbol `i` is `RUNB` or literal)
//!   - `packed_lits[32..55]`: `mtf0 | (mtf1 << 8) | (mtf2 << 16)`, each in `1..=255`
//! - bit `63` == `1` (slow entry, `(e as i64) < 0`):
//!   - bit `62` (`EOB_FAST`): `<= LUT_BITS`-bit EOB (low 6 bits = `zn`)
//!   - bit `61` (`BAD`): invalid/oversubscribed prefix
//!   - bit `60` (`SUB_PTR`): 2nd-level `SubLut` pointer (`d_w` in `16..19`, `sub_off` in `0..15`)
//!   - otherwise: `> LUT_BITS`-bit slow decode fallback.

use crate::bits::Reg;
use crate::parse::{BitmapBuf, ParsedBlock, GROUP, MAX_ALPHA, MAX_GROUPS, PAIR_GATE_SEL};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 2048;
const SUB_BAD_U16: u16 = 0xffff;

const SLOW_BIT: u64 = 1u64 << 63;
const EOB_FAST: u64 = SLOW_BIT | (1u64 << 62);
const BAD: u64 = SLOW_BIT | (1u64 << 61);
const SUB_PTR: u64 = SLOW_BIT | (1u64 << 60);

const LCHUNK_LEN: usize = 1042;
const LCHUNK_STOP: usize = 1000;

#[cold]
#[inline(always)]
fn cold() {}

pub struct BmpHuffU64<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub lut: [u64; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 257],
    min_len: u32,
    alpha: i32,
    eob: u16,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for BmpHuffU64<LUT_LEN, LUT_BITS> {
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

impl<const LUT_LEN: usize, const LUT_BITS: u32> BmpHuffU64<LUT_LEN, LUT_BITS> {
    pub fn build_into(&mut self, lens: &[u8], build_multi: bool) {
        debug_assert_eq!(LUT_LEN, 1usize << LUT_BITS);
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

        let mut k1 = [0u16; LUT_LEN];
        let mut zn_ranges = [(0i64, -1i64); 12];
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
                        self.lut[off_p..off_p + span].fill(EOB_FAST | u64::from(zn));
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

        for zn in (min_l as u32)..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = can_multi && zn + (min_l as u32) <= LUT_BITS;
            let mut lit_tpl: Option<(usize, u8)> = None;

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
                        (u64::from(s1) << 22) | (1u64 << 6) | u64::from(zn)
                    } else {
                        let mtf0 = u64::from(s1 - 1);
                        (mtf0 << 32)
                            | (1u64 << 22)
                            | (1u64 << 12)
                            | (1u64 << 10)
                            | (1u64 << 6)
                            | u64::from(zn)
                    };
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }

                if s1 >= 2 {
                    let mtf0 = (s1 - 1) as u8;
                    if let Some((off0, mtf_tpl)) = lit_tpl {
                        // Branchless vectorizable clone: `mtf0` is always in bits `32..39`,
                        // and `perm` ascends within `zn`, so `mtf0 > mtf_tpl` never carries!
                        let delta = u64::from(mtf0 - mtf_tpl) << 32;
                        let (left, right) = self.lut.split_at_mut(off_p);
                        for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                            *dst = src.wrapping_add(delta);
                        }
                        continue;
                    }
                    lit_tpl = Some((off_p, mtf0));
                }

                // Pack greedily up to `LUT_BITS` symbols and up to `3` literals!
                for u in 0..span {
                    let mut tot = zn;
                    let mut nsym = 1u64;
                    let (mut nlit, mut lm, mut om, mut plits) = if s1 >= 2 {
                        (1u64, 1u64, 1u64, u64::from(s1 - 1))
                    } else {
                        (0u64, 0u64, u64::from(s1), 0u64)
                    };
                    let mut rem_bits = u << zn;
                    while tot < LUT_BITS {
                        let kv = k1[rem_bits & mask];
                        if kv == 0 {
                            break;
                        }
                        let ns = kv >> 5;
                        let nl = (kv & 31) as u32;
                        if tot + nl > LUT_BITS {
                            break;
                        }
                        if ns >= 2 {
                            if nlit == 3 {
                                break;
                            }
                            lm |= 1u64 << nsym;
                            om |= 1u64 << nsym;
                            plits |= u64::from(ns - 1) << (8 * nlit);
                            nlit += 1;
                        } else if ns == 1 {
                            om |= 1u64 << nsym;
                        }
                        nsym += 1;
                        tot += nl;
                        rem_bits <<= nl;
                    }
                    self.lut[off_p + u] = (plits << 32)
                        | (om << 22)
                        | (lm << 12)
                        | (nlit << 10)
                        | (nsym << 6)
                        | u64::from(tot);
                }
            }
        }

        // Long codes (> LUT_BITS) SubLut
        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(SLOW_BIT);
        let mut ranges = [(0u32, 0i64, -1i64); 12];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u64; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR | (u64::from(d_w) << 16) | (sub_used as u64);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (LUT_BITS + 1).max(min_l as u32);
        let mut a_hi = a;
        for zn in start_zn..=(max_l as u32) {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            ranges[(zn - (LUT_BITS + 1)) as usize] = (zn, a_hi, hi);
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
                if (e_root & SUB_PTR) != SUB_PTR {
                    continue;
                }
                let d_w = ((e_root >> 16) & 15) as u32;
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
    fn decode_entry_slow(&self, e: u64, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & (1u64 << 60)) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = ((e >> 16) & 15) as u32;
            let idx = ((r.buf >> (64 - LUT_BITS - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & (1u64 << 62)) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & (1u64 << 61)) != 0 {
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

    #[inline(always)]
    fn decode_one_sym(&self, r: &mut Reg, data: &[u8]) -> Result<u16, ErrorKind> {
        let e = self.lut[r.peek(data, LUT_BITS) as usize];
        if (e as i64) >= 0 {
            let s = if (e & (1u64 << 12)) != 0 {
                (((e >> 32) & 0xff) + 1) as u16
            } else {
                ((e >> 22) & 1) as u16
            };
            r.skip_short(self.sym_len[s as usize] as u32);
            Ok(s)
        } else {
            let (res, after) = self.decode_entry_slow(e, *r, data);
            *r = after;
            res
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

        // Single straight-line branchless step inside a batch (up to 10 symbols + 3 literals!).
        macro_rules! step_u64 {
            ($blit:ident, $bone:ident, $bpos:ident, $first:expr, $refill:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                if (e as i64) >= 0 {
                    r.skip_short_shl_low4_u64(e);
                    let lm = (e >> 12) & 0x3ff;
                    let om = (e >> 22) & 0x3ff;
                    if $first {
                        $blit = lm;
                        $bone = om;
                    } else {
                        $blit |= lm << $bpos;
                        $bone |= om << $bpos;
                    }
                    let idx = lck & 1023;
                    lchunk[idx..idx + 4].copy_from_slice(&((e >> 32) as u32).to_le_bytes());
                    lck += ((e >> 10) & 3) as usize;
                    $bpos += ((e >> 6) & 15) as u32;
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
        if LUT_BITS == 10 {
            // 4 lookups/refill (<= 40 bits from >= 46 live; <= 40 symbols < 64)
            const BATCH_MAX: usize = 40;
            while rem_syms >= BATCH_MAX {
                let mut blit = 0u64;
                let mut bone = 0u64;
                let mut bpos = 0u32;
                step_u64!(blit, bone, bpos, true, false);
                step_u64!(blit, bone, bpos, false, false);
                step_u64!(blit, bone, bpos, false, false);
                step_u64!(blit, bone, bpos, false, true);
                commit_word!(blit, bone, bpos);
                rem_syms -= bpos as usize;
                if lck > LCHUNK_STOP {
                    bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                    lck = 0;
                }
            }
        } else {
            // B=9: 5 lookups/refill (<= 45 bits from >= 47 live; <= 45 symbols < 64)
            const BATCH_MAX: usize = 45;
            while rem_syms >= BATCH_MAX {
                let mut blit = 0u64;
                let mut bone = 0u64;
                let mut bpos = 0u32;
                step_u64!(blit, bone, bpos, true, false);
                step_u64!(blit, bone, bpos, false, false);
                step_u64!(blit, bone, bpos, false, false);
                step_u64!(blit, bone, bpos, false, false);
                step_u64!(blit, bone, bpos, false, true);
                commit_word!(blit, bone, bpos);
                rem_syms -= bpos as usize;
                if lck > LCHUNK_STOP {
                    bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                    lck = 0;
                }
            }
        }

        while rem_syms > 0 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            if (e as i64) >= 0 {
                let k = ((e >> 6) & 15) as usize;
                if k <= rem_syms {
                    r.skip_short_shl_low4_u64(e);
                    let lm = (e >> 12) & 0x3ff;
                    let om = (e >> 22) & 0x3ff;
                    let idx = lck & 1023;
                    lchunk[idx..idx + 4].copy_from_slice(&((e >> 32) as u32).to_le_bytes());
                    lck += ((e >> 10) & 3) as usize;
                    commit_word!(lm, om, k as u32);
                    rem_syms -= k;
                    if lck > LCHUNK_STOP {
                        bmp.dense_lits.extend_from_slice(&lchunk[..lck]);
                        lck = 0;
                    }
                    continue;
                }
            }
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

    pub fn census_run(&self, r_out: &mut Reg, data: &[u8], target: usize) -> (u64, u64, u64, bool) {
        let mut r = *r_out;
        let mut rem_syms = target;
        let mut lookups = 0u64;
        let mut fast_lookups = 0u64;
        let mut syms_out = 0u64;
        r.refill(data);
        while rem_syms > 0 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            lookups += 1;
            if (e as i64) >= 0 {
                let k = ((e >> 6) & 15) as usize;
                if k <= rem_syms {
                    r.skip_short_shl_low4_u64(e);
                    fast_lookups += 1;
                    syms_out += k as u64;
                    rem_syms -= k;
                    continue;
                }
                let s = if (e & (1u64 << 12)) != 0 {
                    (((e >> 32) & 0xff) + 1) as u16
                } else {
                    ((e >> 22) & 1) as u16
                };
                r.skip_short(self.sym_len[s as usize] as u32);
                fast_lookups += 1;
                syms_out += 1;
                rem_syms -= 1;
            } else {
                let (s, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = s.expect("valid census");
                syms_out += 1;
                rem_syms -= 1;
                if s == self.eob {
                    *r_out = r;
                    return (lookups, fast_lookups, syms_out, true);
                }
            }
        }
        *r_out = r;
        (lookups, fast_lookups, syms_out, false)
    }
}

pub struct ScratchBmp<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub tables: Box<[BmpHuffU64<LUT_LEN, LUT_BITS>; MAX_GROUPS]>,
    pub lchunk: Box<[u8; LCHUNK_LEN]>,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for ScratchBmp<LUT_LEN, LUT_BITS> {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| BmpHuffU64::default())),
            lchunk: Box::new([0u8; LCHUNK_LEN]),
        }
    }
}

pub type ScratchV2 = ScratchBmp<1024, 10>;
pub type ScratchV3 = ScratchBmp<512, 9>;

#[inline(never)]
pub fn build_tables_bmp<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    sc: &mut ScratchBmp<LUT_LEN, LUT_BITS>,
) {
    let build_multi = blk.n_sel >= PAIR_GATE_SEL;
    for (g, lens) in blk.lens.iter().enumerate() {
        if (blk.used_groups & (1u8 << g)) != 0 {
            sc.tables[g].build_into(lens, build_multi);
        }
    }
}

#[inline(never)]
pub fn decode_block_bmp<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    data: &[u8],
    sc: &mut ScratchBmp<LUT_LEN, LUT_BITS>,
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
