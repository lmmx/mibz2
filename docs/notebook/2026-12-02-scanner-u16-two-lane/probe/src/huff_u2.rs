#![deny(unsafe_op_in_unsafe_fn)]
//! Compact `u16` `B=10` canonical Huffman tables (`2 KiB/table`, `12 KiB/block`, `24 KiB` for
//! two lanes < `32 KiB` L1d) with 10-bit (`U2_10b`) and 9-bit+add (`U2_k4`) multi-symbol packing.
//!
//! ### `HuffU2` (`U2_10b`, 2-bit tag `bits 14..15`, 10-bit payload `bits 4..13`, 4-bit len `bits 0..3`):
//! - `tag == 0`: slow (`bit 13 = SUB_PTR` with `d_w` in `9..12` and `sub_off >> 1` in `0..8`;
//!   else `bit 12 = EOB_FAST`, `bit 11 = SYM256`, `bit 10 = BAD`, `0 = >10b slow`)
//! - `tag == 1` (`K=1`): `s0` in `0..=255` (`bits 4..11`)
//! - `tag == 2` (`K=2`): `s0` in `0..=31` (`bits 4..8`), `s1` in `0..=31` (`bits 9..13`)
//! - `tag == 3` (`K=3`): `s0` in `0..=15` (`bits 4..7`), `s1` in `0..=7` (`bits 8..10`), `s2` in `0..=7` (`bits 11..13`)
//! - Unpacked branchlessly off the critical chain via `_pdep_u32((e >> 4) as u32, PDEP_MASK_U2[tag])`
//!   where `PDEP_MASK_U2 = [0, 0x0000_00ff, 0x0000_1f1f, 0x0007_070f]`.
//!
//! ### `HuffU2K4` (`U2_k4`, 3-bit tag `bits 13..15`, 9-bit payload `bits 4..12`, 4-bit len `bits 0..3`):
//! - `tag == 0`: slow (`bit 12 = SUB_PTR` with `d_w` in `8..11` and `sub_off >> 2` in `0..7`;
//!   else `bit 11 = EOB_FAST`, `bit 10 = SYM256`, `bit 9 = BAD`, `0 = >10b slow`)
//! - `tag == 1` (`cnt=1`): `s0 in 0..255`
//! - `tag == 2` (`cnt=2`): `s0 in 0..31, s1 in 0..15`
//! - `tag == 3` (`cnt=3`): `s0 in 0..7,  s1 in 0..7,  s2 in 0..7`
//! - `tag == 4` (`cnt=4`): `s0 in 0..3,  s1 in 0..3,  s2 in 0..3,  s3 in 0..7`
//! - `tag == 5` (`cnt=2`): `s0 in 0..31, s1 in 16..31` (via `ADD = 0x0000_1000`)
//! - `tag == 6` (`cnt=3`): `s0 in 8..15, s1 in 0..7,  s2 in 0..7` (via `ADD = 0x0000_0008`)
//! - `tag == 7` (`cnt=4`): `s0 in 0..3,  s1 in 0..3,  s2 in 4..7,  s3 in 0..7` (via `ADD = 0x0004_0000`)

use crate::bits::{Bits, Reg};
use crate::block_common::ErrorKind;
use crate::huff_u16::{
    BAD_U16, BATCH_SYMS, CHUNK_MASK, CHUNK_STOP, CNT_SH_U16, EOB_FAST_U16, LUT_LEN, SINGLE_STEPS,
    SUB_PTR_U16, SYM256_U16,
};
use crate::huff_u32::{Patches, CHUNK_LEN, LUT_BITS, MAX_ALPHA};

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

pub const SYM1_U2: u32 = 4;
pub static PDEP_MASK_U2: [u32; 4] = [0, 0x0000_00ff, 0x0000_1f1f, 0x0007_070f];

#[cold]
#[inline(always)]
fn cold() {}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline]
pub unsafe fn unpack_u2_pdep(e: u16, c: usize) -> u32 {
    core::arch::x86_64::_pdep_u32((e >> SYM1_U2) as u32, PDEP_MASK_U2[c])
}

#[inline(always)]
pub fn unpack_u2_scalar(e: u16, c: usize) -> u32 {
    let p = (e >> SYM1_U2) as u32;
    match c {
        1 => p & 0xff,
        2 => (p & 0x1f) | ((p & 0x3e0) << 3),
        _ => (p & 0x0f) | ((p & 0x70) << 4) | ((p & 0x380) << 9),
    }
}

pub struct HuffU2 {
    pub lut: [u16; LUT_LEN],
    pub sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    pub alpha: i32,
    pub eob: u16,
}

impl Default for HuffU2 {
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

impl HuffU2 {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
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
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }
    }

    #[inline(always)]
    pub fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
        let alpha = self.alpha;
        let eob = self.eob;
        let max_pair_l1 = if build_pairs {
            LUT_BITS.saturating_sub(min_len)
        } else {
            0
        };
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u16 {
            match s {
                Some(s) if s == eob => EOB_FAST_U16 | (zn as u16),
                Some(256) => SYM256_U16 | (zn as u16),
                Some(s) => (1u16 << CNT_SH_U16) | (s << SYM1_U2) | (zn as u16),
                None => BAD_U16,
            }
        };
        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = LUT_BITS - zn;
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH_U16) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> SYM1_U2) & 0xff;
                // U2_10b K=2 packs s1 in 0..=31 and s2 in 0..=31
                if s1 > 31 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    // s0 < s1 <= 31: delta << 4 updates s1 in both K=1 and K=2 entries with zero carry!
                    let delta = s1.wrapping_sub(s0) << SYM1_U2;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u16 << CNT_SH_U16) | (s1 << SYM1_U2);
                let mut sub_pos = 0usize;
                for l2 in min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let s2_opt = (0..alpha).contains(&idx2).then(|| self.perm[idx2 as usize]);
                        let ep = match s2_opt {
                            Some(s2) if s2 != eob && s2 <= 31 => {
                                pair_base | (s2 << (SYM1_U2 + 5)) | ((zn + l2) as u16)
                            }
                            _ => e,
                        };
                        let start = off_p + ((p2 as usize) << sh2);
                        self.lut[start..start + (1usize << sh2)].fill(ep);
                        sub_pos = ((p2 as usize) + 1) << sh2;
                    }
                }
                self.lut[off_p + sub_pos..off_p + span].fill(e);
                tpl = Some((off_p, s1));
            }
        }

        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD_U16);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u16; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR_U16 | ((d_w as u16) << 9) | ((sub_used >> 1) as u16);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (LUT_BITS + 1).max(min_len);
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
                if (e_root & SUB_PTR_U16) == 0 {
                    continue;
                }
                let d_w = ((e_root >> 9) & 15) as u32;
                let sub_off = ((e_root & 0x1ff) as usize) << 1;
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

    /// Upgrade eligible `K=2` entries to `K=3` where `s1 <= 15, s2 <= 7, s3 <= 7` and `tot <= 10`.
    fn fill_triples(&mut self, min_len: u32) {
        if min_len * 3 > LUT_BITS {
            return;
        }
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut end_at_len = [0usize; 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }
        let mask = LUT_LEN - 1;
        for zn in min_len..=LUT_BITS - 2 * min_len {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let max_l2 = (LUT_BITS - zn - min_len) as usize;
            let u_lim = end_at_len[max_l2] >> zn;
            if u_lim == 0 {
                continue;
            }
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = self.lut[off_p];
                let c0 = e0 >> CNT_SH_U16;
                if c0 == 0 {
                    continue;
                }
                let s1 = if c0 == 1 {
                    (e0 >> SYM1_U2) & 0xff
                } else {
                    (e0 >> SYM1_U2) & 0x1f
                };
                if s1 > 15 {
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    // s0 < s1 <= 15: delta << 4 updates s1 in K=1, K=2, and K=3 entries with zero carry!
                    let delta = s1.wrapping_sub(s0) << SYM1_U2;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                        *d = s.wrapping_add(delta);
                    }
                    continue;
                }
                let mut u = 0usize;
                while u < u_lim {
                    let e23 = self.lut[(u << zn) & mask];
                    let c23 = e23 >> CNT_SH_U16;
                    if c23 < 2 {
                        u += 1;
                        continue;
                    }
                    let (s2, s3, l23) = if c23 == 2 {
                        let s2 = (e23 >> SYM1_U2) & 0x1f;
                        let s3 = (e23 >> (SYM1_U2 + 5)) & 0x1f;
                        (s2, s3, (e23 & 15) as u32)
                    } else {
                        let s2 = (e23 >> SYM1_U2) & 0x0f;
                        let s3 = (e23 >> (SYM1_U2 + 4)) & 0x07;
                        let l = (self.sym_len[s2 as usize] + self.sym_len[s3 as usize]) as u32;
                        (s2, s3, l)
                    };
                    let tot = zn + l23;
                    if tot > LUT_BITS {
                        u += 1;
                        continue;
                    }
                    let end_u = (u + (1usize << (LUT_BITS - tot))).min(u_lim);
                    if s2 <= 7 && s3 <= 7 {
                        let entry = (3u16 << CNT_SH_U16)
                            | (s3 << (SYM1_U2 + 7))
                            | (s2 << (SYM1_U2 + 4))
                            | (s1 << SYM1_U2)
                            | (tot as u16);
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                    }
                    u = end_u;
                }
                tpl = Some((off_p, s1));
            }
        }
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(
        &self,
        e: u16,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR_U16) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = ((e & 0x1ff) as usize) << 1;
            let d_w = ((e >> 9) & 15) as u32;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST_U16) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & SYM256_U16) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & BAD_U16) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut br = Bits::of(data, r);
        let s = self.decode_slow(&mut br);
        br.refill();
        (s, br.parts().1)
    }

    #[cold]
    pub fn decode_slow(&self, br: &mut Bits) -> Result<u16, ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = br.peek(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = br.peek(zn) as i32;
        }
        br.skip(zn);
        self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode)
    }

    /// Single-lane 4-step pipelined `decode_run` for `U2_10b` (`BMI2 pdep`).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub unsafe fn decode_run_u2<S: crate::block_common::SymSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                    r.skip_short(($e & 63) as u32);
                    patches.push($at);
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
                        patches.flush(&chunk[..at], syms);
                        syms.push_eob(s);
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches.push(at);
                    }
                    $place = s as u8;
                }
            }};
        }

        macro_rules! step {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                let c = (e >> CNT_SH_U16) as usize;
                if c != 0 {
                    let n = (e & 15) as u32;
                    r.buf <<= n;
                    r.live -= n;
                    let idx = $bk & 15;
                    if $wide {
                        #[cfg(target_arch = "x86_64")]
                        let w = unsafe { unpack_u2_pdep(e, c) };
                        #[cfg(not(target_arch = "x86_64"))]
                        let w = unpack_u2_scalar(e, c);
                        $batch[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                    } else {
                        $batch[idx] = (e >> SYM1_U2) as u8;
                    }
                    $bk += c;
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }
            }};
        }

        macro_rules! batches {
            ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
                while rem_syms >= $most {
                    let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                    let before_ck = ck;
                    while ck <= stop_ck {
                        let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                        let mut $bk = 0usize;
                        $body
                        ck += $bk;
                    }
                    rem_syms -= ck - before_ck;
                    if ck > CHUNK_STOP {
                        patches.flush(&chunk[..ck], syms);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(BATCH_SYMS, |batch, bk| {
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, true, true);
            });
        } else {
            batches!(SINGLE_STEPS, |batch, bk| {
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                r.refill(data);
            });
        }

        while rem_syms >= 3 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH_U16) as usize;
            if c != 0 {
                let n = (e & 15) as u32;
                r.buf <<= n;
                r.live -= n;
                let idx = ck & CHUNK_MASK;
                #[cfg(target_arch = "x86_64")]
                let w = unsafe { unpack_u2_pdep(e, c) };
                #[cfg(not(target_arch = "x86_64"))]
                let w = unpack_u2_scalar(e, c);
                chunk[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            let c = (e >> CNT_SH_U16) as usize;
            if c != 0 {
                let s = match c {
                    1 => ((e >> SYM1_U2) & 0xff) as u8,
                    2 => ((e >> SYM1_U2) & 0x1f) as u8,
                    _ => ((e >> SYM1_U2) & 0x0f) as u8,
                };
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}

// ============================================================================
// HuffU2K4: 3-bit tag (K=1,2,3,4), 9-bit payload + 1-cache-line (mask, add, cnt)
// ============================================================================

pub const CNT_SH_K4: u32 = 13;
pub const SUB_PTR_K4: u16 = 1 << 12;
pub const EOB_FAST_K4: u16 = 1 << 11;
pub const SYM256_K4: u16 = 1 << 10;
pub const BAD_K4: u16 = 1 << 9;
pub const BATCH_SYMS_K4: usize = 16; // 4 steps * up to 4 syms

/// One 64-byte L1d cache line describing all 8 tags of `U2_k4`:
/// `w = _pdep_u32((e >> 4) as u32, mask) | add`, `cnt` symbols emitted.
#[repr(C, align(64))]
pub struct K4DescTable {
    pub mask: [u32; 8],
    pub add: [u32; 8],
}

pub static K4_DESC: K4DescTable = K4DescTable {
    mask: [
        0,
        0x0000_00ff, // tag 1: K=1 (0..255)
        0x0000_0f1f, // tag 2: K=2 (0..31, 0..15)
        0x0007_0707, // tag 3: K=3 (0..7, 0..7, 0..7)
        0x0703_0303, // tag 4: K=4 (0..3, 0..3, 0..3, 0..7)
        0x0000_0f1f, // tag 5: K=2 (0..31, 16..31)
        0x0007_0707, // tag 6: K=3 (8..15, 0..7, 0..7)
        0x0703_0303, // tag 7: K=4 (0..3, 0..3, 4..7, 0..7)
    ],
    add: [
        0,
        0,
        0,
        0,
        0,
        0x0000_1000, // +16 to byte 1
        0x0000_0008, // +8 to byte 0
        0x0004_0000, // +4 to byte 2
    ],
};
pub static K4_CNT: [u8; 8] = [0, 1, 2, 3, 4, 2, 3, 4];

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline]
pub unsafe fn unpack_k4_pdep(e: u16, tag: usize) -> u32 {
    core::arch::x86_64::_pdep_u32((e >> 4) as u32, K4_DESC.mask[tag]) | K4_DESC.add[tag]
}

#[inline(always)]
pub fn unpack_k4_scalar(e: u16, tag: usize) -> u32 {
    let p = (e >> 4) as u32;
    let base = match tag {
        1 => p & 0xff,
        2 | 5 => (p & 0x1f) | ((p & 0x1e0) << 3),
        3 | 6 => (p & 0x07) | ((p & 0x38) << 5) | ((p & 0x1c0) << 10),
        _ => (p & 0x03) | ((p & 0x0c) << 6) | ((p & 0x30) << 12) | ((p & 0x1c0) << 18),
    };
    base | K4_DESC.add[tag]
}

pub struct HuffU2K4 {
    pub lut: [u16; LUT_LEN],
    pub sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    pub alpha: i32,
    pub eob: u16,
}

impl Default for HuffU2K4 {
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

impl HuffU2K4 {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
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
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples_and_quads(min_l as u32);
        }
    }

    #[inline(always)]
    pub fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
        let alpha = self.alpha;
        let eob = self.eob;
        let max_pair_l1 = if build_pairs {
            LUT_BITS.saturating_sub(min_len)
        } else {
            0
        };
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u16 {
            match s {
                Some(s) if s == eob => EOB_FAST_K4 | (zn as u16),
                Some(256) => SYM256_K4 | (zn as u16),
                Some(s) => (1u16 << CNT_SH_K4) | (s << 4) | (zn as u16),
                None => BAD_K4,
            }
        };
        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = LUT_BITS - zn;
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH_K4) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> 4) & 0xff;
                if s1 > 31 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << 4;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let mut sub_pos = 0usize;
                for l2 in min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let s2_opt = (0..alpha).contains(&idx2).then(|| self.perm[idx2 as usize]);
                        let ep = match s2_opt {
                            Some(s2) if s2 != eob && s2 <= 15 => {
                                (2u16 << CNT_SH_K4) | (s2 << 9) | (s1 << 4) | ((zn + l2) as u16)
                            }
                            Some(s2) if s2 != eob && s2 <= 31 => {
                                (5u16 << CNT_SH_K4)
                                    | ((s2 - 16) << 9)
                                    | (s1 << 4)
                                    | ((zn + l2) as u16)
                            }
                            _ => e,
                        };
                        let start = off_p + ((p2 as usize) << sh2);
                        self.lut[start..start + (1usize << sh2)].fill(ep);
                        sub_pos = ((p2 as usize) + 1) << sh2;
                    }
                }
                self.lut[off_p + sub_pos..off_p + span].fill(e);
                tpl = Some((off_p, s1));
            }
        }

        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD_K4);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u16; LUT_LEN], w: usize, d_w: u32| {
            // Align sub_used to multiple of 4 so (sub_used >> 2) fits in 8 bits (0..=255 -> 0..1020)
            let aligned = (sub_used + 3) & !3;
            if w >= filled_to && aligned + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR_K4 | ((d_w as u16) << 8) | ((aligned >> 2) as u16);
                sub_used = aligned + (1usize << d_w);
            }
        };
        let start_zn = (LUT_BITS + 1).max(min_len);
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
                if (e_root & SUB_PTR_K4) == 0 {
                    continue;
                }
                let d_w = ((e_root >> 8) & 15) as u32;
                let sub_off = ((e_root & 0xff) as usize) << 2;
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

    /// Upgrade eligible entries to K=3 (`tags 3, 6`) and K=4 (`tags 4, 7`).
    fn fill_triples_and_quads(&mut self, min_len: u32) {
        if min_len * 3 > LUT_BITS {
            return;
        }
        // Snapshot K=1/K=2 LUT so suffix reads are order-independent & clean
        let k12 = self.lut;
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut end_at_len = [0usize; 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }
        let mask = LUT_LEN - 1;

        // Pass 1: K=3 (`s1 <= 15, s2 <= 7, s3 <= 7`)
        for zn in min_len..=LUT_BITS - 2 * min_len {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let max_l2 = (LUT_BITS - zn - min_len) as usize;
            let u_lim = end_at_len[max_l2] >> zn;
            if u_lim == 0 {
                continue;
            }
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = k12[off_p];
                let t0 = e0 >> CNT_SH_K4;
                if t0 == 0 {
                    continue;
                }
                let s1 = if t0 == 1 {
                    (e0 >> 4) & 0xff
                } else {
                    (e0 >> 4) & 0x1f
                };
                if s1 > 15 {
                    continue;
                }
                let (k3_tag, s1_lo) = if s1 <= 7 { (3u16, s1) } else { (6u16, s1 - 8) };
                let mut u = 0usize;
                while u < u_lim {
                    let e23 = k12[(u << zn) & mask];
                    let t23 = e23 >> CNT_SH_K4;
                    if t23 != 2 {
                        // t23 == 5 has s3 in 16..31 > 7, so only t23 == 2 can have s2, s3 <= 7!
                        u += 1;
                        continue;
                    }
                    let s2 = (e23 >> 4) & 0x1f;
                    let s3 = (e23 >> 9) & 0x0f;
                    let l23 = (e23 & 15) as u32;
                    let tot = zn + l23;
                    if tot > LUT_BITS {
                        u += 1;
                        continue;
                    }
                    let end_u = (u + (1usize << (LUT_BITS - tot))).min(u_lim);
                    if s2 <= 7 && s3 <= 7 {
                        let entry = (k3_tag << CNT_SH_K4)
                            | (s3 << 10)
                            | (s2 << 7)
                            | (s1_lo << 4)
                            | (tot as u16);
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                    }
                    u = end_u;
                }
            }
        }

        // Pass 2: K=4 (`s1 <= 3, s2 <= 3, s3 <= 7, s4 <= 7`)
        if min_len * 4 > LUT_BITS {
            return;
        }
        let k123 = self.lut;
        for zn in min_len..=LUT_BITS - 3 * min_len {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let max_l2 = (LUT_BITS - zn - 2 * min_len) as usize;
            let u_lim = end_at_len[max_l2] >> zn;
            if u_lim == 0 {
                continue;
            }
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = k12[off_p];
                let t0 = e0 >> CNT_SH_K4;
                if t0 == 0 {
                    continue;
                }
                let s1 = if t0 == 1 {
                    (e0 >> 4) & 0xff
                } else {
                    (e0 >> 4) & 0x1f
                };
                if s1 > 3 {
                    continue;
                }
                let mut u = 0usize;
                while u < u_lim {
                    let e234 = k123[(u << zn) & mask];
                    let t234 = e234 >> CNT_SH_K4;
                    if t234 != 3 {
                        // t234 == 6 has s2 in 8..15 > 3, so only t234 == 3 can have s2 <= 3!
                        u += 1;
                        continue;
                    }
                    let s2 = (e234 >> 4) & 0x07;
                    let s3 = (e234 >> 7) & 0x07;
                    let s4 = (e234 >> 10) & 0x07;
                    let l234 = (e234 & 15) as u32;
                    let tot = zn + l234;
                    if tot > LUT_BITS {
                        u += 1;
                        continue;
                    }
                    let end_u = (u + (1usize << (LUT_BITS - tot))).min(u_lim);
                    if s2 <= 3 {
                        let (k4_tag, s3_lo) = if s3 <= 3 { (4u16, s3) } else { (7u16, s3 - 4) };
                        let entry = (k4_tag << CNT_SH_K4)
                            | (s4 << 10)
                            | (s3_lo << 8)
                            | (s2 << 6)
                            | (s1 << 4)
                            | (tot as u16);
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                    }
                    u = end_u;
                }
            }
        }
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(
        &self,
        e: u16,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR_K4) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = ((e & 0xff) as usize) << 2;
            let d_w = ((e >> 8) & 15) as u32;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST_K4) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & SYM256_K4) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & BAD_K4) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut br = Bits::of(data, r);
        let s = self.decode_slow(&mut br);
        br.refill();
        (s, br.parts().1)
    }

    #[cold]
    pub fn decode_slow(&self, br: &mut Bits) -> Result<u16, ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = br.peek(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = br.peek(zn) as i32;
        }
        br.skip(zn);
        self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode)
    }

    #[inline(always)]
    pub fn first_sym(e: u16, tag: usize) -> u8 {
        let p = (e >> 4) as u32;
        match tag {
            1 => (p & 0xff) as u8,
            2 | 5 => (p & 0x1f) as u8,
            3 => (p & 0x07) as u8,
            6 => ((p & 0x07) + 8) as u8,
            _ => (p & 0x03) as u8,
        }
    }

    /// Single-lane 4-step pipelined `decode_run` for `U2_k4` (`BMI2 pdep`).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub unsafe fn decode_run_k4<S: crate::block_common::SymSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & (SUB_PTR_K4 | SYM256_K4)) == SYM256_K4 {
                    r.skip_short(($e & 63) as u32);
                    patches.push($at);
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
                        patches.flush(&chunk[..at], syms);
                        syms.push_eob(s);
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches.push(at);
                    }
                    $place = s as u8;
                }
            }};
        }

        macro_rules! step {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                if $refill {
                    r.refill(data);
                }
                let tag = (e >> CNT_SH_K4) as usize;
                if tag != 0 {
                    let n = (e & 15) as u32;
                    r.buf <<= n;
                    r.live -= n;
                    let idx = $bk & 15;
                    if $wide {
                        #[cfg(target_arch = "x86_64")]
                        let w = unsafe { unpack_k4_pdep(e, tag) };
                        #[cfg(not(target_arch = "x86_64"))]
                        let w = unpack_k4_scalar(e, tag);
                        $batch[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                        $bk += K4_CNT[tag] as usize;
                    } else {
                        $batch[idx] = (e >> 4) as u8;
                        $bk += 1;
                    }
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }
            }};
        }

        macro_rules! batches {
            ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
                while rem_syms >= $most {
                    let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                    let before_ck = ck;
                    while ck <= stop_ck {
                        let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                        let mut $bk = 0usize;
                        $body
                        ck += $bk;
                    }
                    rem_syms -= ck - before_ck;
                    if ck > CHUNK_STOP {
                        patches.flush(&chunk[..ck], syms);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(BATCH_SYMS_K4, |batch, bk| {
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, true, true);
            });
        } else {
            batches!(SINGLE_STEPS, |batch, bk| {
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                r.refill(data);
            });
        }

        while rem_syms >= 4 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            let tag = (e >> CNT_SH_K4) as usize;
            if tag != 0 {
                let n = (e & 15) as u32;
                r.buf <<= n;
                r.live -= n;
                let idx = ck & CHUNK_MASK;
                #[cfg(target_arch = "x86_64")]
                let w = unsafe { unpack_k4_pdep(e, tag) };
                #[cfg(not(target_arch = "x86_64"))]
                let w = unpack_k4_scalar(e, tag);
                chunk[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                let c = K4_CNT[tag] as usize;
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            let tag = (e >> CNT_SH_K4) as usize;
            if tag != 0 {
                let s = Self::first_sym(e, tag);
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}
