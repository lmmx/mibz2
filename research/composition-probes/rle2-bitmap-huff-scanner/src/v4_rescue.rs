#![forbid(unsafe_code)]
//! Prospective rescues (`INVESTIGATION.md` §2.3):
//! - `V4a_bmp_staged_b10` (`8 KiB`) & `V4b_bmp_staged_b9` (`4 KiB`): Zero-spill L1-staged
//!   bitmap-accumulator (`[u64; 32]` local chunk buffers, `&mut [u8; 20]` `lbatch`, zero
//!   `Vec::push` in the hot loop, `u_lim`-pruned fast `A2` build).
//! - `V5a_k6_u64_b10` (`8 KiB`) & `V5b_k6_u64_b9` (`4 KiB`): Zero-bitmap, zero-extra-insn
//!   `K <= 6` `u64` root LUT (`e >> 61 == cnt`, `e >> 13 == s0..s5` in one 64-bit store)
//!   emitting `SymBuf` (`u8 + pos256`) directly, with `C0`-identical `!multi` single-step path.

use crate::bits::Reg;
use crate::c0_shipped::Patches;
use crate::parse::{
    BitmapBuf, OutSink, ParsedBlock, GROUP, MAX_ALPHA, MAX_GROUPS, PAIR_GATE_SEL, TRIPLE_GATE_SEL,
};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 2048;
const SUB_BAD_U16: u16 = 0xffff;

#[cold]
#[inline(always)]
fn cold() {}

// ===========================================================================
// Rescue 1: V4a / V4b — Zero-spill L1-staged Bitmap-Accumulator (`u64`)
// ===========================================================================

const V4_SLOW_BIT: u64 = 1u64 << 63;
const V4_EOB_FAST: u64 = V4_SLOW_BIT | (1u64 << 62);
const V4_BAD: u64 = V4_SLOW_BIT | (1u64 << 61);
const V4_SUB_PTR: u64 = V4_SLOW_BIT | (1u64 << 60);

const V4_LCHUNK_LEN: usize = 1056;
const V4_LCHUNK_STOP: usize = 1000;
const V4_WBUF_LEN: usize = 24;
const V4_WBUF_STOP: usize = 16;

pub struct StagedBmpHuff<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub lut: [u64; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 257],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for StagedBmpHuff<LUT_LEN, LUT_BITS> {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 257],
            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
        }
    }
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> StagedBmpHuff<LUT_LEN, LUT_BITS> {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_deep: bool) {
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
        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;

        let mut k1 = [0u16; LUT_LEN];
        let mut zn_ranges = [(0i64, -1i64); 12];
        let mut end_at_len = [0usize; 12];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in (min_l as u32)..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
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
                        self.lut[off_p..off_p + span].fill(V4_EOB_FAST | u64::from(zn));
                    }
                    Some(sym) => {
                        k1[off_p..off_p + span].fill((sym << 5) | (zn as u16));
                    }
                    None => {
                        self.lut[off_p..off_p + span].fill(V4_BAD);
                    }
                }
            }
        }

        let max_syms: u64 = if build_deep { LUT_BITS as u64 } else { 2 };
        let mask = LUT_LEN - 1;
        for zn in (min_l as u32)..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = self.multi && zn + (min_l as u32) <= LUT_BITS;
            let u_lim = if pairable {
                end_at_len[(LUT_BITS - zn) as usize] >> zn
            } else {
                0
            };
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
                let e1 = if s1 <= 1 {
                    (u64::from(s1) << 22) | (1u64 << 6) | u64::from(zn)
                } else {
                    (u64::from(s1 - 1) << 32)
                        | (1u64 << 22)
                        | (1u64 << 12)
                        | (1u64 << 10)
                        | (1u64 << 6)
                        | u64::from(zn)
                };
                if u_lim == 0 {
                    self.lut[off_p..off_p + span].fill(e1);
                    continue;
                }
                if s1 >= 2 {
                    let mtf0 = (s1 - 1) as u8;
                    if let Some((off0, mtf_tpl)) = lit_tpl {
                        let delta = u64::from(mtf0 - mtf_tpl) << 32;
                        let (left, right) = self.lut.split_at_mut(off_p);
                        for (dst, &src) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim])
                        {
                            *dst = src.wrapping_add(delta);
                        }
                        if u_lim < span {
                            right[u_lim..span].fill(e1);
                        }
                        continue;
                    }
                    lit_tpl = Some((off_p, mtf0));
                }

                for u in 0..u_lim {
                    let mut tot = zn;
                    let mut nsym = 1u64;
                    let (mut nlit, mut lm, mut om, mut plits) = if s1 >= 2 {
                        (1u64, 1u64, 1u64, u64::from(s1 - 1))
                    } else {
                        (0u64, 0u64, u64::from(s1), 0u64)
                    };
                    let mut rem_bits = u << zn;
                    while tot < LUT_BITS && nsym < max_syms {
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
                if u_lim < span {
                    self.lut[off_p + u_lim..off_p + span].fill(e1);
                }
            }
        }

        // Long codes (> LUT_BITS) SubLut
        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(V4_BAD);
            return;
        }
        self.lut[filled_to..].fill(V4_SLOW_BIT);
        let mut ranges = [(0u32, 0i64, -1i64); 12];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u64; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = V4_SUB_PTR | (u64::from(d_w) << 16) | (sub_used as u64);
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
                if (e_root & V4_SUB_PTR) != V4_SUB_PTR {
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

    #[cold]
    #[inline(never)]
    fn flush_staged(
        lit_buf: &[u64; V4_WBUF_LEN],
        one_buf: &[u64; V4_WBUF_LEN],
        wi: &mut usize,
        lchunk: &[u8; V4_LCHUNK_LEN],
        lck: &mut usize,
        bmp: &mut BitmapBuf,
    ) {
        if *wi > 0 {
            bmp.lit.extend_from_slice(&lit_buf[..*wi]);
            bmp.one.extend_from_slice(&one_buf[..*wi]);
            *wi = 0;
        }
        if *lck > 0 {
            bmp.dense_lits.extend_from_slice(&lchunk[..*lck]);
            *lck = 0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        lit_buf: &mut [u64; V4_WBUF_LEN],
        one_buf: &mut [u64; V4_WBUF_LEN],
        wi_out: &mut usize,
        lchunk: &mut [u8; V4_LCHUNK_LEN],
        lck_out: &mut usize,
        lit_acc_out: &mut u64,
        one_acc_out: &mut u64,
        pos_out: &mut u32,
        bmp: &mut BitmapBuf,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut wi = *wi_out;
        let mut lck = *lck_out;
        let mut lit_acc = *lit_acc_out;
        let mut one_acc = *one_acc_out;
        let mut pos = *pos_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! commit_staged {
            ($bl:expr, $bo:expr, $bp:expr) => {{
                let bl: u64 = $bl;
                let bo: u64 = $bo;
                let bp: u32 = $bp;
                lit_acc |= bl << pos;
                one_acc |= bo << pos;
                let np = pos + bp;
                if np >= 64 {
                    let slot = wi & 15;
                    lit_buf[slot] = lit_acc;
                    one_buf[slot] = one_acc;
                    wi += 1;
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
            ($bl:expr, $bo:expr, $bp:expr) => {{
                commit_staged!($bl, $bo, $bp);
                Self::flush_staged(lit_buf, one_buf, &mut wi, lchunk, &mut lck, bmp);
                bmp.end = bmp.lit.len() * 64 + pos as usize;
                one_acc |= 1u64 << pos;
                bmp.lit.push(lit_acc);
                bmp.one.push(one_acc);
                bmp.lit.push(0);
                bmp.one.push(0);
                bmp.lit.push(0);
                bmp.one.push(0);
                *wi_out = 0;
                *lck_out = 0;
                *lit_acc_out = 0;
                *one_acc_out = 0;
                *pos_out = 0;
                *r_out = r;
                return Ok(true);
            }};
        }

        // Fixed-size `lbatch: &mut [u8; 20]` eliminates bounds checks inside the batch!
        macro_rules! step_staged {
            ($lbatch:ident, $lbk:ident, $blit:ident, $bone:ident, $bpos:ident, $first:expr, $refill:expr) => {{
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
                    let idx = $lbk & 15;
                    $lbatch[idx..idx + 4].copy_from_slice(&((e >> 32) as u32).to_le_bytes());
                    $lbk += ((e >> 10) & 3) as usize;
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
                        lck += $lbk;
                        finish_eob!($blit, $bone, $bpos);
                    }
                    if s >= 2 {
                        $blit |= 1u64 << $bpos;
                        $bone |= 1u64 << $bpos;
                        $lbatch[$lbk & 15] = (s - 1) as u8;
                        $lbk += 1;
                    } else if s == 1 {
                        $bone |= 1u64 << $bpos;
                    }
                    $bpos += 1;
                }
            }};
        }

        r.refill(data);
        let batch_max = if LUT_BITS == 10 { 40usize } else { 45usize };
        while rem_syms >= batch_max {
            // Inner tight loop: zero `BitmapBuf` calls, zero `Vec::push`, zero `lchunk` bounds checks!
            while rem_syms >= batch_max && wi < V4_WBUF_STOP && lck <= V4_LCHUNK_STOP {
                let lbatch: &mut [u8; 20] = (&mut lchunk[lck..lck + 20]).try_into().unwrap();
                let mut lbk = 0usize;
                let mut blit = 0u64;
                let mut bone = 0u64;
                let mut bpos = 0u32;
                if LUT_BITS == 10 {
                    step_staged!(lbatch, lbk, blit, bone, bpos, true, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, true);
                } else {
                    step_staged!(lbatch, lbk, blit, bone, bpos, true, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, false);
                    step_staged!(lbatch, lbk, blit, bone, bpos, false, true);
                }
                lck += lbk;
                commit_staged!(blit, bone, bpos);
                rem_syms -= bpos as usize;
            }
            if wi >= V4_WBUF_STOP || lck > V4_LCHUNK_STOP {
                Self::flush_staged(lit_buf, one_buf, &mut wi, lchunk, &mut lck, bmp);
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
                    commit_staged!(lm, om, k as u32);
                    rem_syms -= k;
                    if wi >= V4_WBUF_STOP || lck > V4_LCHUNK_STOP {
                        Self::flush_staged(lit_buf, one_buf, &mut wi, lchunk, &mut lck, bmp);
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
            commit_staged!(bl, bo, 1);
            rem_syms -= 1;
            if wi >= V4_WBUF_STOP || lck > V4_LCHUNK_STOP {
                Self::flush_staged(lit_buf, one_buf, &mut wi, lchunk, &mut lck, bmp);
            }
        }

        *wi_out = wi;
        *lck_out = lck;
        *lit_acc_out = lit_acc;
        *one_acc_out = one_acc;
        *pos_out = pos;
        *r_out = r;
        Ok(false)
    }
}

pub struct ScratchV4<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub tables: Box<[StagedBmpHuff<LUT_LEN, LUT_BITS>; MAX_GROUPS]>,
    pub lit_buf: Box<[u64; V4_WBUF_LEN]>,
    pub one_buf: Box<[u64; V4_WBUF_LEN]>,
    pub lchunk: Box<[u8; V4_LCHUNK_LEN]>,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for ScratchV4<LUT_LEN, LUT_BITS> {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| StagedBmpHuff::default())),
            lit_buf: Box::new([0u64; V4_WBUF_LEN]),
            one_buf: Box::new([0u64; V4_WBUF_LEN]),
            lchunk: Box::new([0u8; V4_LCHUNK_LEN]),
        }
    }
}

pub type ScratchV4a = ScratchV4<1024, 10>;
pub type ScratchV4b = ScratchV4<512, 9>;

#[inline(never)]
pub fn build_tables_v4<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    sc: &mut ScratchV4<LUT_LEN, LUT_BITS>,
) {
    let build_pairs = blk.n_sel >= PAIR_GATE_SEL;
    let build_deep = blk.n_sel >= TRIPLE_GATE_SEL;
    for (g, lens) in blk.lens.iter().enumerate() {
        if (blk.used_groups & (1u8 << g)) != 0 {
            sc.tables[g].build_into(lens, build_pairs, build_deep);
        }
    }
}

#[inline(never)]
pub fn decode_block_v4<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    data: &[u8],
    sc: &mut ScratchV4<LUT_LEN, LUT_BITS>,
    bmp: &mut BitmapBuf,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut wi = 0usize;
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
                &mut sc.lit_buf,
                &mut sc.one_buf,
                &mut wi,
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

// ===========================================================================
// Rescue 2: V5a / V5b — Zero-bitmap, zero-extra-insn K <= 6 `u64` LUT (`SymBuf`)
// ===========================================================================

const V5_CNT_SH: u32 = 61;
const V5_SYM1_SH: u32 = 13;
const V5_EOB_FAST: u64 = 1u64 << 60;
const V5_BAD: u64 = 1u64 << 59;
const V5_SUB_PTR: u64 = 1u64 << 58;
const V5_SYM256: u64 = 1u64 << 57;

const V5_CHUNK_LEN: usize = 1064;
const V5_CHUNK_STOP: usize = 1000;

pub struct K6HuffU64<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub lut: [u64; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for K6HuffU64<LUT_LEN, LUT_BITS> {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
        }
    }
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> K6HuffU64<LUT_LEN, LUT_BITS> {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_deep: bool) {
        debug_assert_eq!(LUT_LEN, 1usize << LUT_BITS);
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(256);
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
        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;

        let mut k1 = [0u16; LUT_LEN];
        let mut zn_ranges = [(0i64, -1i64); 12];
        let mut end_at_len = [0usize; 12];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in (min_l as u32)..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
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
                        self.lut[off_p..off_p + span].fill(V5_EOB_FAST | u64::from(zn));
                    }
                    Some(256) => {
                        self.lut[off_p..off_p + span].fill(V5_SYM256 | u64::from(zn));
                    }
                    Some(sym) => {
                        k1[off_p..off_p + span].fill((sym << 5) | (zn as u16));
                    }
                    None => {
                        self.lut[off_p..off_p + span].fill(V5_BAD);
                    }
                }
            }
        }

        let max_k: u64 = if build_deep { 6 } else { 2 };
        let mask = LUT_LEN - 1;
        for zn in (min_l as u32)..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = self.multi && zn + (min_l as u32) <= LUT_BITS;
            let u_lim = if pairable {
                end_at_len[(LUT_BITS - zn) as usize] >> zn
            } else {
                0
            };
            let mut tpl: Option<(usize, u16)> = None;

            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let Some(s1) = (0..self.alpha)
                    .contains(&idx)
                    .then(|| self.perm[idx as usize])
                else {
                    continue;
                };
                if s1 == eob || s1 == 256 {
                    continue;
                }
                let e1 = (1u64 << V5_CNT_SH) | (u64::from(s1) << V5_SYM1_SH) | u64::from(zn);
                if u_lim == 0 {
                    self.lut[off_p..off_p + span].fill(e1);
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    // `perm` ascends within `zn`, `s0 < s1 <= 255`: branchless vector clone!
                    let delta = u64::from(s1 - s0) << V5_SYM1_SH;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                        *dst = src.wrapping_add(delta);
                    }
                    if u_lim < span {
                        right[u_lim..span].fill(e1);
                    }
                    continue;
                }
                tpl = Some((off_p, s1));

                for u in 0..u_lim {
                    let mut tot = zn;
                    let mut cnt = 1u64;
                    let mut payload = u64::from(s1);
                    let mut rem_bits = u << zn;
                    while tot < LUT_BITS && cnt < max_k {
                        let kv = k1[rem_bits & mask];
                        if kv == 0 {
                            break;
                        }
                        let ns = kv >> 5;
                        let nl = (kv & 31) as u32;
                        if tot + nl > LUT_BITS {
                            break;
                        }
                        payload |= u64::from(ns) << (8 * cnt);
                        cnt += 1;
                        tot += nl;
                        rem_bits <<= nl;
                    }
                    self.lut[off_p + u] =
                        (cnt << V5_CNT_SH) | (payload << V5_SYM1_SH) | u64::from(tot);
                }
                if u_lim < span {
                    self.lut[off_p + u_lim..off_p + span].fill(e1);
                }
            }
        }

        // Long codes (> LUT_BITS) SubLut
        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(V5_BAD);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 12];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u64; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = V5_SUB_PTR | (u64::from(d_w) << 16) | (sub_used as u64);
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
                if (e_root & V5_SUB_PTR) == 0 {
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
        if (e & V5_SUB_PTR) != 0 {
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
        } else if (e & V5_EOB_FAST) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & V5_SYM256) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & V5_BAD) != 0 {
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

    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; V5_CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut OutSink<'_>,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & V5_SYM256) != 0 {
                    r.skip_short(($e & 63) as u32);
                    patches.push_at($at);
                    $place = 0;
                } else {
                    let (s, after) = self.decode_entry_slow($e, r, data);
                    r = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *r_out = r;
                            return Err(err);
                        }
                    };
                    let at = $at;
                    if s == eob {
                        patches.flush_to(&chunk[..at], sink);
                        sink.push_eob(s);
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches.push_at(at);
                    }
                    $place = s as u8;
                }
            }};
        }

        macro_rules! step_v5 {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                let c = (e >> V5_CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4_u64(e);
                    let idx = $bk & 31;
                    if $wide {
                        $batch[idx..idx + 8].copy_from_slice(&(e >> V5_SYM1_SH).to_le_bytes());
                    } else {
                        $batch[idx] = (e >> V5_SYM1_SH) as u8;
                    }
                    $bk += c;
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 31]);
                    $bk += 1;
                }
            }};
        }

        macro_rules! batches_v5 {
            ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
                while rem_syms >= $most {
                    let stop_ck = (ck + (rem_syms - $most)).min(V5_CHUNK_STOP);
                    let before_ck = ck;
                    while ck <= stop_ck {
                        let $batch: &mut [u8; 40] = (&mut chunk[ck..ck + 40]).try_into().unwrap();
                        let mut $bk = 0usize;
                        $body
                        ck += $bk;
                    }
                    rem_syms -= ck - before_ck;
                    if ck > V5_CHUNK_STOP {
                        patches.flush_to(&chunk[..ck], sink);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            if LUT_BITS == 10 {
                // 4 lookups * max 6 syms = 24 syms/batch
                batches_v5!(24, |batch, bk| {
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, true, true);
                });
            } else {
                // B=9: 5 lookups * max 6 syms = 30 syms/batch
                batches_v5!(30, |batch, bk| {
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, false, true);
                    step_v5!(batch, bk, true, true);
                });
            }
        } else {
            batches_v5!(5, |batch, bk| {
                step_v5!(batch, bk, false, false);
                step_v5!(batch, bk, false, false);
                step_v5!(batch, bk, false, false);
                step_v5!(batch, bk, false, false);
                step_v5!(batch, bk, false, false);
                r.refill(data);
            });
        }

        while rem_syms > 0 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            let c = (e >> V5_CNT_SH) as usize;
            if c != 0 {
                if c <= rem_syms {
                    r.skip_short_shl_low4_u64(e);
                    let idx = ck & 1023;
                    chunk[idx..idx + 8].copy_from_slice(&(e >> V5_SYM1_SH).to_le_bytes());
                    ck += c;
                    rem_syms -= c;
                } else {
                    let s = (e >> V5_SYM1_SH) as u8;
                    r.skip_short(self.sym_len[s as usize] as u32);
                    chunk[ck & 1023] = s;
                    ck += 1;
                    rem_syms -= 1;
                }
            } else {
                slow!(e, ck, chunk[ck & 1023]);
                ck += 1;
                rem_syms -= 1;
            }
            if ck > V5_CHUNK_STOP {
                patches.flush_to(&chunk[..ck], sink);
                ck = 0;
            }
        }
        if ck > V5_CHUNK_STOP {
            patches.flush_to(&chunk[..ck], sink);
            ck = 0;
        }
        *ck_out = ck;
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
            let c = (e >> V5_CNT_SH) as usize;
            if c != 0 {
                if c <= rem_syms {
                    r.skip_short_shl_low4_u64(e);
                    fast_lookups += 1;
                    syms_out += c as u64;
                    rem_syms -= c;
                } else {
                    let s = (e >> V5_SYM1_SH) as u8;
                    r.skip_short(self.sym_len[s as usize] as u32);
                    fast_lookups += 1;
                    syms_out += 1;
                    rem_syms -= 1;
                }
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

pub struct ScratchV5<const LUT_LEN: usize, const LUT_BITS: u32> {
    pub tables: Box<[K6HuffU64<LUT_LEN, LUT_BITS>; MAX_GROUPS]>,
    pub chunk: Box<[u8; V5_CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl<const LUT_LEN: usize, const LUT_BITS: u32> Default for ScratchV5<LUT_LEN, LUT_BITS> {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| K6HuffU64::default())),
            chunk: Box::new([0u8; V5_CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

pub type ScratchV5a = ScratchV5<1024, 10>;
pub type ScratchV5b = ScratchV5<512, 9>;

#[inline(never)]
pub fn build_tables_v5<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    sc: &mut ScratchV5<LUT_LEN, LUT_BITS>,
) {
    let build_pairs = blk.n_sel >= PAIR_GATE_SEL;
    let build_deep = blk.n_sel >= TRIPLE_GATE_SEL;
    for (g, lens) in blk.lens.iter().enumerate() {
        if (blk.used_groups & (1u8 << g)) != 0 {
            sc.tables[g].build_into(lens, build_pairs, build_deep);
        }
    }
}

#[inline(never)]
pub fn decode_block_v5<const LUT_LEN: usize, const LUT_BITS: u32>(
    blk: &ParsedBlock,
    data: &[u8],
    sc: &mut ScratchV5<LUT_LEN, LUT_BITS>,
    sink: &mut OutSink<'_>,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut ck = 0usize;
    sc.patches.clear();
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
                &mut sc.chunk,
                &mut sc.patches,
                &mut ck,
                sink,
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
