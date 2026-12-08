#![forbid(unsafe_code)]
//! Compact `u16` multi-symbol Huffman root LUT engines:
//! - `HuffU16<10>` (`V2a` 1-lane, `V2b` 2-lane): `2 KiB/table`, `12 KiB/lane`, `24 KiB` for 2 lanes
//!   (fits 32 KiB L1d), inline `K=1/2/3` (`s0:8`, `s0:5|s1:5`, `s0:3|s1:3|s2:3`), branchless unpack.
//! - `HuffU16<11>` (`V4` 1-lane): `4 KiB/table`, `24 KiB/lane` (same footprint as `C0` `u32` `B=10`),
//!   11-bit root LUT with 4-step overlapped refill (`56 - 11 = 45 >= 4 * 11`).
//! - `HuffU16ZeroAnd` (`V3a` 1-lane, `V3b` 2-lane): `B=10`, `2 KiB/table`, `12 KiB/lane`,
//!   `bits 4..5 == 00` for zero-`and` `shlx`, inline `K=1/2` (`s0:8`, `s0:4|s1:4`).

use crate::bits::Reg;
use crate::huff_u32::{Patches, CHUNK_LEN};
use crate::parse::{
    OutSink, ParsedBlock, SymBuf, GROUP, MAX_ALPHA, MAX_GROUPS, PAIR_GATE_SEL, TRIPLE_GATE_SEL,
};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

const CNT_SH16: u32 = 14;
const SUB_PTR16: u16 = 1 << 13;
const EOB_FAST16: u16 = 1 << 12;
const BAD16: u16 = 1 << 11;
const SYM256_16: u16 = 1 << 10;

const M0: [u32; 4] = [0, 0xff, 0x1f, 0x07];
const MZ: [u32; 4] = [0, 0xff, 0x0f, 0];

const BATCH_SYMS_K3: usize = 12;
const BATCH_SYMS_K2: usize = 8;
const SINGLE_STEPS: usize = 5;

#[cold]
#[inline(always)]
fn cold() {}

/// Generic compact `u16` multi-symbol Huffman table for root width `B` (`10` or `11`)
/// with `LEN = 1 << B`.
pub struct HuffU16<const B: u32, const LEN: usize> {
    pub lut: [u16; LEN],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    alpha: i32,
    eob: u16,
}

impl<const B: u32, const LEN: usize> Default for HuffU16<B, LEN> {
    fn default() -> Self {
        Self {
            lut: [0; LEN],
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

impl<const B: u32, const LEN: usize> HuffU16<B, LEN> {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        debug_assert!(LEN == (1usize << B) && (B == 10 || B == 11));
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

        self.multi = build_pairs && 2 * min_l <= B as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }
    }

    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
        let alpha = self.alpha;
        let eob = self.eob;
        let max_pair_l1 = if build_pairs {
            B.saturating_sub(min_len)
        } else {
            0
        };
        let mut zn_ranges = [(0i64, -1i64); 12];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=B {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (B - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u16 {
            match s {
                Some(s) if s == eob => EOB_FAST16 | (zn as u16),
                Some(256) => SYM256_16 | (zn as u16),
                Some(s) => (1u16 << CNT_SH16) | ((s & 0xff) << 4) | (zn as u16),
                None => BAD16,
            }
        };
        for zn in min_len..=B {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (B - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = B - zn;
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH16) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> 4) & 0xff;
                // Only symbols < 32 can be packed as first symbol of a K=2 pair in 5+5 bits
                if s1 >= 32 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    // Both `cnt == 1` and `cnt == 2` store `s1` in bits `4..` (no carry into bit 9
                    // since `s0 < s1 < 32`)!
                    let delta = s1.wrapping_sub(s0) << 4;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u16 << CNT_SH16) | (s1 << 4);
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
                        let e2 = k1(
                            (0..alpha).contains(&idx2).then(|| self.perm[idx2 as usize]),
                            l2,
                        );
                        let ep = if (e2 >> CNT_SH16) != 0 {
                            let s2 = (e2 >> 4) & 0xff;
                            if s2 < 32 {
                                pair_base | (s2 << 9) | ((zn + l2) as u16)
                            } else {
                                e
                            }
                        } else {
                            e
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

        if filled_to >= LEN {
            return;
        }
        if max_l <= B as usize {
            self.lut[filled_to..].fill(BAD16);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u16; LEN], w: usize, d_w: u32| {
            // `d_w - 1` fits in 3 bits (`d_w` in `1..=8`); deeper overhangs fall back cleanly to 0 (`decode_slow`)
            if w >= filled_to && d_w <= 8 && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR16 | (((d_w - 1) as u16) << 10) | (sub_used as u16);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (B + 1).max(min_len);
        let mut a_hi = a;
        for zn in start_zn..=(max_l as u32) {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            ranges[(zn - (B + 1)) as usize] = (zn, a_hi, hi);
            if hi >= a_hi {
                let sh = zn - B;
                let w_lo = (a_hi >> sh) as usize;
                let w_hi = ((hi >> sh) as usize).min(LEN - 1);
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
            let sh = zn - B;
            for p in lo_c..=hi_c {
                let e_root = self.lut[(p >> sh) as usize];
                if (e_root & SUB_PTR16) == 0 || (e_root >> CNT_SH16) != 0 {
                    continue;
                }
                let d_w = (((e_root >> 10) & 7) as u32) + 1;
                let sub_off = (e_root & 0x3ff) as usize;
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

    fn fill_triples(&mut self, min_len: u32) {
        if min_len * 3 > B {
            return;
        }
        let mut zn_ranges = [(0i64, -1i64); 12];
        let mut end_at_len = [0usize; 12];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=B {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (B - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }
        let mask = LEN - 1;
        for zn in min_len..=B - 2 * min_len {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (B - zn) as usize;
            let max_l2 = (B - zn - min_len) as usize;
            let u_lim = end_at_len[max_l2] >> zn;
            if u_lim == 0 {
                continue;
            }
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = self.lut[off_p];
                let c0 = (e0 >> CNT_SH16) as usize;
                if c0 == 0 {
                    continue;
                }
                let s1 = (e0 >> 4) & (M0[c0] as u16);
                if s1 >= 8 {
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    // For every entry in `off0..off0 + u_lim`, `s0 < s1 < 8` sits in bits `4..`
                    // without carry into bit 7 for `c=3`, bit 9 for `c=2`, or bit 12 for `c=1`.
                    let delta = s1.wrapping_sub(s0) << 4;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                        *d = s.wrapping_add(delta);
                    }
                    continue;
                }
                let mut u = 0usize;
                while u < u_lim {
                    let e23 = self.lut[(u << zn) & mask];
                    let c23 = (e23 >> CNT_SH16) as usize;
                    if c23 < 2 {
                        u += 1;
                        continue;
                    }
                    let (s2, s3) = if c23 == 2 {
                        ((e23 >> 4) & 0x1f, (e23 >> 9) & 0x1f)
                    } else {
                        ((e23 >> 4) & 0x07, (e23 >> 7) & 0x07)
                    };
                    if s2 >= 8 || s3 >= 8 {
                        u += 1;
                        continue;
                    }
                    let l23 = if c23 == 2 {
                        (e23 & 15) as u32
                    } else {
                        (self.sym_len[s2 as usize] + self.sym_len[s3 as usize]) as u32
                    };
                    let tot = zn + l23;
                    if tot > B {
                        u += 1;
                        continue;
                    }
                    let end_u = (u + (1usize << (B - tot))).min(u_lim);
                    let entry =
                        (3u16 << CNT_SH16) | (s3 << 10) | (s2 << 7) | (s1 << 4) | (tot as u16);
                    self.lut[off_p + u..off_p + end_u].fill(entry);
                    u = end_u;
                }
                tpl = Some((off_p, s1));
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
    pub fn decode_entry_slow(
        &self,
        e: u16,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR16) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0x3ff) as usize;
            let d_w = (((e >> 10) & 7) as u32) + 1;
            let idx = ((r.buf >> (64 - B - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST16) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & BAD16) != 0 {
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
    #[allow(clippy::too_many_arguments)]
    pub fn decode_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        out: &mut OutSink<'_>,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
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
                        patches.flush(&chunk[..at], out);
                        out.push_eob(s);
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
                let e = self.lut[r.peek_live(B) as usize];
                if $refill {
                    r.refill(data);
                }
                let eu = e as u32;
                let c = (eu >> CNT_SH16) as usize;
                if c != 0 {
                    r.skip_short_mask15(eu);
                    let idx = $bk & 15;
                    let p = eu >> 4;
                    if $wide {
                        let m = M0[c];
                        $batch[idx] = (p & m) as u8;
                        $batch[idx + 1] = ((p >> (9 - 2 * c)) & m) as u8;
                        $batch[idx + 2] = ((p >> 6) & 0x07) as u8;
                    } else {
                        $batch[idx] = p as u8;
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
                        patches.flush(&chunk[..ck], out);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(BATCH_SYMS_K3, |batch, bk| {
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
            if r.live < B {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(B) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                r.skip_short_mask15(eu);
                let idx = ck & CHUNK_MASK;
                let p = eu >> 4;
                let m = M0[c];
                chunk[idx] = (p & m) as u8;
                chunk[idx + 1] = ((p >> (9 - 2 * c)) & m) as u8;
                chunk[idx + 2] = ((p >> 6) & 0x07) as u8;
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, B) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                let s = ((eu >> 4) & M0[c]) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], out);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}

pub struct ScratchU16<const B: u32, const LEN: usize> {
    pub tables: Box<[HuffU16<B, LEN>; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl<const B: u32, const LEN: usize> Default for ScratchU16<B, LEN> {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffU16::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::new(Patches::default()),
        }
    }
}

pub fn build_block_tables_u16<const B: u32, const LEN: usize>(
    blk: &ParsedBlock,
    tables: &mut [HuffU16<B, LEN>; MAX_GROUPS],
) {
    let build_pairs = blk.n_sel >= PAIR_GATE_SEL;
    let build_triples = blk.n_sel >= TRIPLE_GATE_SEL;
    for (g, table) in tables.iter_mut().enumerate().take(blk.n_groups) {
        if (blk.used_groups >> g) & 1 != 0 {
            table.build_into(&blk.lens[g], build_pairs, build_triples);
        }
    }
}

#[inline(never)]
pub fn decode_block_1l_u16<const B: u32, const LEN: usize>(
    data: &[u8],
    blk: &ParsedBlock,
    scratch: &mut ScratchU16<B, LEN>,
    out: &mut OutSink<'_>,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut ck = 0usize;
    scratch.patches.clear();
    for &(g, n) in &blk.runs {
        let mut rem = n as usize;
        let t = &scratch.tables[g as usize];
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
                &mut scratch.chunk,
                &mut scratch.patches,
                &mut ck,
                out,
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

// ============================================================================
// Rolling two-lane `HuffU16<10, 1024>` (`V2b`): 24 KiB live LUTs (fits 32 KiB L1d!)
// ============================================================================

struct LaneU16 {
    tables: Box<[HuffU16<10, 1024>; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
    r: Reg,
    ck: usize,
    run_idx: usize,
    rem_syms: usize,
    blk_idx: usize,
    active: bool,
}

impl LaneU16 {
    fn new() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffU16::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::new(Patches::default()),
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            ck: 0,
            run_idx: 0,
            rem_syms: 0,
            blk_idx: 0,
            active: false,
        }
    }

    fn load(&mut self, data: &[u8], blk: &ParsedBlock, idx: usize) {
        build_block_tables_u16(blk, &mut self.tables);
        self.r = Reg::at(data, blk.payload_bit);
        self.r.refill(data);
        self.ck = 0;
        self.patches.clear();
        self.run_idx = 0;
        self.rem_syms = blk.runs.first().map_or(0, |&(_, n)| n as usize * GROUP);
        self.blk_idx = idx;
        self.active = true;
    }

    #[inline(never)]
    fn finish_run_tail(
        &mut self,
        data: &[u8],
        blk: &ParsedBlock,
        out: &mut OutSink<'_>,
    ) -> Result<bool, ErrorKind> {
        let g = blk.runs[self.run_idx].0 as usize;
        let t = &self.tables[g];
        let eob = t.eob;
        let mut r = self.r;
        let mut ck = self.ck;
        let mut rem = self.rem_syms;
        while rem >= 3 {
            if r.live < 10 {
                r.refill(data);
            }
            let e = t.lut[r.peek_live(10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                r.skip_short_mask15(eu);
                let idx = ck & CHUNK_MASK;
                let p = eu >> 4;
                let m = M0[c];
                self.chunk[idx] = (p & m) as u8;
                self.chunk[idx + 1] = ((p >> (9 - 2 * c)) & m) as u8;
                self.chunk[idx + 2] = ((p >> 6) & 0x07) as u8;
                ck += c;
                rem -= c;
            } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                r.skip_short((e & 63) as u32);
                self.patches.push(ck);
                self.chunk[ck & CHUNK_MASK] = 0;
                ck += 1;
                rem -= 1;
            } else {
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                let s = s?;
                if s == eob {
                    self.patches.flush(&self.chunk[..ck], out);
                    out.push_eob(s);
                    self.ck = 0;
                    self.r = r;
                    self.rem_syms = 0;
                    return Ok(true);
                }
                if s > 255 {
                    self.patches.push(ck);
                }
                self.chunk[ck & CHUNK_MASK] = s as u8;
                ck += 1;
                rem -= 1;
            }
        }
        while rem > 0 {
            let e = t.lut[r.peek(data, 10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                let s = ((eu >> 4) & M0[c]) as u8;
                r.skip_short(t.sym_len[s as usize] as u32);
                self.chunk[ck & CHUNK_MASK] = s;
            } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                r.skip_short((e & 63) as u32);
                self.patches.push(ck);
                self.chunk[ck & CHUNK_MASK] = 0;
            } else {
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                let s = s?;
                if s == eob {
                    self.patches.flush(&self.chunk[..ck], out);
                    out.push_eob(s);
                    self.ck = 0;
                    self.r = r;
                    self.rem_syms = 0;
                    return Ok(true);
                }
                if s > 255 {
                    self.patches.push(ck);
                }
                self.chunk[ck & CHUNK_MASK] = s as u8;
            }
            ck += 1;
            rem -= 1;
        }
        if ck > CHUNK_STOP {
            self.patches.flush(&self.chunk[..ck], out);
            ck = 0;
        }
        self.ck = ck;
        self.r = r;
        self.run_idx += 1;
        if self.run_idx >= blk.runs.len() {
            return Err(ErrorKind::SelectorOverrun);
        }
        self.rem_syms = blk.runs[self.run_idx].1 as usize * GROUP;
        Ok(false)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u16(
    data: &[u8],
    ta: &HuffU16<10, 1024>,
    tb: &HuffU16<10, 1024>,
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    cka_out: &mut usize,
    ckb_out: &mut usize,
    rema_out: &mut usize,
    remb_out: &mut usize,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    out_a: &mut OutSink<'_>,
    out_b: &mut OutSink<'_>,
) -> Result<(bool, bool), ErrorKind> {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut cka = *cka_out;
    let mut ckb = *ckb_out;
    let mut rema = *rema_out;
    let mut remb = *remb_out;
    let eoba = ta.eob;
    let eobb = tb.eob;

    ra.refill(data);
    rb.refill(data);
    let data_len = data.len();

    macro_rules! step_pair {
        ($ba:ident, $bka:ident, $bb:ident, $bkb:ident, $refill:expr, $slow_out:ident) => {{
            let ea = ta.lut[ra.peek_live(10) as usize];
            let eb = tb.lut[rb.peek_live(10) as usize];
            if $refill {
                ra.refill(data);
                rb.refill(data);
            }
            let eau = ea as u32;
            let ebu = eb as u32;
            let ca = (eau >> CNT_SH16) as usize;
            let cb = (ebu >> CNT_SH16) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_mask15(eau);
                rb.skip_short_mask15(ebu);
                let ia = $bka & 15;
                let ib = $bkb & 15;
                let pa_v = eau >> 4;
                let pb_v = ebu >> 4;
                let ma = M0[ca];
                let mb = M0[cb];
                $ba[ia] = (pa_v & ma) as u8;
                $ba[ia + 1] = ((pa_v >> (9 - 2 * ca)) & ma) as u8;
                $ba[ia + 2] = ((pa_v >> 6) & 0x07) as u8;
                $bb[ib] = (pb_v & mb) as u8;
                $bb[ib + 1] = ((pb_v >> (9 - 2 * cb)) & mb) as u8;
                $bb[ib + 2] = ((pb_v >> 6) & 0x07) as u8;
                $bka += ca;
                $bkb += cb;
            } else {
                cold();
                $slow_out = Some((ea, eb));
                break;
            }
        }};
    }

    while rema >= BATCH_SYMS_K3 && remb >= BATCH_SYMS_K3 {
        if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
            break;
        }
        let stop_a = (cka + (rema - BATCH_SYMS_K3)).min(CHUNK_STOP);
        let stop_b = (ckb + (remb - BATCH_SYMS_K3)).min(CHUNK_STOP);
        while cka <= stop_a && ckb <= stop_b {
            if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
                break;
            }
            let mut slow_hit: Option<(u16, u16)> = None;
            let mut bka = 0usize;
            let mut bkb = 0usize;
            {
                let ba: &mut [u8; 20] = (&mut chunk_a[cka..cka + 20]).try_into().unwrap();
                let bb: &mut [u8; 20] = (&mut chunk_b[ckb..ckb + 20]).try_into().unwrap();
                #[allow(clippy::never_loop)]
                loop {
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, true, slow_hit);
                    break;
                }
            }
            cka += bka;
            ckb += bkb;
            rema -= bka;
            remb -= bkb;
            if let Some((ea, eb)) = slow_hit {
                let eau = ea as u32;
                let ca = (eau >> CNT_SH16) as usize;
                let mut eob_a = false;
                if ca != 0 {
                    ra.skip_short_mask15(eau);
                    let p = eau >> 4;
                    let m = M0[ca];
                    chunk_a[cka] = (p & m) as u8;
                    chunk_a[cka + 1] = ((p >> (9 - 2 * ca)) & m) as u8;
                    chunk_a[cka + 2] = ((p >> 6) & 0x07) as u8;
                    cka += ca;
                    rema -= ca;
                } else if (ea & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                    ra.skip_short((ea & 63) as u32);
                    pa.push(cka);
                    chunk_a[cka] = 0;
                    cka += 1;
                    rema -= 1;
                } else {
                    let (s, after) = ta.decode_entry_slow(ea, ra, data);
                    ra = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *ra_out = ra;
                            *rb_out = rb;
                            return Err(err);
                        }
                    };
                    if s == eoba {
                        pa.flush(&chunk_a[..cka], out_a);
                        out_a.push_eob(s);
                        cka = 0;
                        rema = 0;
                        eob_a = true;
                    } else {
                        if s > 255 {
                            pa.push(cka);
                        }
                        chunk_a[cka] = s as u8;
                        cka += 1;
                        rema -= 1;
                    }
                }
                let ebu = eb as u32;
                let cb = (ebu >> CNT_SH16) as usize;
                let mut eob_b = false;
                if cb != 0 {
                    rb.skip_short_mask15(ebu);
                    let p = ebu >> 4;
                    let m = M0[cb];
                    chunk_b[ckb] = (p & m) as u8;
                    chunk_b[ckb + 1] = ((p >> (9 - 2 * cb)) & m) as u8;
                    chunk_b[ckb + 2] = ((p >> 6) & 0x07) as u8;
                    ckb += cb;
                    remb -= cb;
                } else if (eb & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                    rb.skip_short((eb & 63) as u32);
                    pb.push(ckb);
                    chunk_b[ckb] = 0;
                    ckb += 1;
                    remb -= 1;
                } else {
                    let (s, after) = tb.decode_entry_slow(eb, rb, data);
                    rb = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *ra_out = ra;
                            *rb_out = rb;
                            return Err(err);
                        }
                    };
                    if s == eobb {
                        pb.flush(&chunk_b[..ckb], out_b);
                        out_b.push_eob(s);
                        ckb = 0;
                        remb = 0;
                        eob_b = true;
                    } else {
                        if s > 255 {
                            pb.push(ckb);
                        }
                        chunk_b[ckb] = s as u8;
                        ckb += 1;
                        remb -= 1;
                    }
                }
                if eob_a || eob_b {
                    *ra_out = ra;
                    *rb_out = rb;
                    *cka_out = cka;
                    *ckb_out = ckb;
                    *rema_out = rema;
                    *remb_out = remb;
                    return Ok((eob_a, eob_b));
                }
                ra.refill(data);
                rb.refill(data);
                break;
            }
        }
        if cka > CHUNK_STOP {
            pa.flush(&chunk_a[..cka], out_a);
            cka = 0;
        }
        if ckb > CHUNK_STOP {
            pb.flush(&chunk_b[..ckb], out_b);
            ckb = 0;
        }
        if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
            break;
        }
    }

    *ra_out = ra;
    *rb_out = rb;
    *cka_out = cka;
    *ckb_out = ckb;
    *rema_out = rema;
    *remb_out = remb;
    Ok((false, false))
}

/// Rolling two-lane `HuffU16<10, 1024>` (`V2b`) over a slice of blocks (paid A2 + A3).
pub fn decode_corpus_2l_u16<F>(
    data: &[u8],
    blocks: &[ParsedBlock],
    use_u16_out: bool,
    mut on_done: F,
) -> Result<Vec<u64>, ErrorKind>
where
    F: FnMut(usize, &SymBuf, &Vec<u16>),
{
    let n = blocks.len();
    let mut end_bits = vec![0u64; n];
    if n == 0 {
        return Ok(end_bits);
    }
    let mut sb_a = SymBuf::default();
    let mut sb_b = SymBuf::default();
    let mut v_a: Vec<u16> = Vec::new();
    let mut v_b: Vec<u16> = Vec::new();
    if use_u16_out {
        v_a.reserve(900_100);
        v_b.reserve(900_100);
    } else {
        sb_a.reserve_block(900_100);
        sb_b.reserve_block(900_100);
    }

    if n == 1 {
        let mut s = ScratchU16::<10, 1024>::default();
        build_block_tables_u16(&blocks[0], &mut s.tables);
        sb_a.clear_keep();
        v_a.clear();
        let mut sink = if use_u16_out {
            OutSink::U16(&mut v_a)
        } else {
            OutSink::U8(&mut sb_a)
        };
        end_bits[0] = decode_block_1l_u16(data, &blocks[0], &mut s, &mut sink)?;
        on_done(0, &sb_a, &v_a);
        return Ok(end_bits);
    }

    let mut la = LaneU16::new();
    let mut lb = LaneU16::new();
    la.load(data, &blocks[0], 0);
    lb.load(data, &blocks[1], 1);
    let mut next_idx = 2usize;

    loop {
        if la.active && lb.active {
            // Advance A if needed
            let mut a_done = false;
            {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut v_a)
                } else {
                    OutSink::U8(&mut sb_a)
                };
                let blk = &blocks[la.blk_idx];
                while la.rem_syms < BATCH_SYMS_K3 || la.r.pos + 64 > data.len() {
                    if la.finish_run_tail(data, blk, &mut sink_a)? {
                        a_done = true;
                        break;
                    }
                }
            }
            if a_done {
                end_bits[la.blk_idx] = la.r.bit_pos();
                on_done(la.blk_idx, &sb_a, &v_a);
                sb_a.clear_keep();
                v_a.clear();
                if next_idx < n {
                    la.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    la.active = false;
                }
                continue;
            }
            let mut b_done = false;
            {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut v_b)
                } else {
                    OutSink::U8(&mut sb_b)
                };
                let blk = &blocks[lb.blk_idx];
                while lb.rem_syms < BATCH_SYMS_K3 || lb.r.pos + 64 > data.len() {
                    if lb.finish_run_tail(data, blk, &mut sink_b)? {
                        b_done = true;
                        break;
                    }
                }
            }
            if b_done {
                end_bits[lb.blk_idx] = lb.r.bit_pos();
                on_done(lb.blk_idx, &sb_b, &v_b);
                sb_b.clear_keep();
                v_b.clear();
                if next_idx < n {
                    lb.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    lb.active = false;
                }
                continue;
            }
            let ga = blocks[la.blk_idx].runs[la.run_idx].0 as usize;
            let gb = blocks[lb.blk_idx].runs[lb.run_idx].0 as usize;
            let (eoba, eobb) = {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut v_a)
                } else {
                    OutSink::U8(&mut sb_a)
                };
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut v_b)
                } else {
                    OutSink::U8(&mut sb_b)
                };
                lockstep_u16(
                    data,
                    &la.tables[ga],
                    &lb.tables[gb],
                    &mut la.r,
                    &mut lb.r,
                    &mut la.ck,
                    &mut lb.ck,
                    &mut la.rem_syms,
                    &mut lb.rem_syms,
                    &mut la.chunk,
                    &mut lb.chunk,
                    &mut la.patches,
                    &mut lb.patches,
                    &mut sink_a,
                    &mut sink_b,
                )?
            };
            if eoba {
                end_bits[la.blk_idx] = la.r.bit_pos();
                on_done(la.blk_idx, &sb_a, &v_a);
                sb_a.clear_keep();
                v_a.clear();
                if next_idx < n {
                    la.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    la.active = false;
                }
            }
            if eobb {
                end_bits[lb.blk_idx] = lb.r.bit_pos();
                on_done(lb.blk_idx, &sb_b, &v_b);
                sb_b.clear_keep();
                v_b.clear();
                if next_idx < n {
                    lb.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    lb.active = false;
                }
            }
        } else if la.active {
            let blk = &blocks[la.blk_idx];
            let mut sink_a = if use_u16_out {
                OutSink::U16(&mut v_a)
            } else {
                OutSink::U8(&mut sb_a)
            };
            loop {
                let g = blk.runs[la.run_idx].0 as usize;
                let hit = la.tables[g].decode_run(
                    &mut la.r,
                    data,
                    &mut la.chunk,
                    &mut la.patches,
                    &mut la.ck,
                    &mut sink_a,
                    la.rem_syms,
                )?;
                if hit {
                    end_bits[la.blk_idx] = la.r.bit_pos();
                    la.active = false;
                    break;
                }
                la.run_idx += 1;
                if la.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                la.rem_syms = blk.runs[la.run_idx].1 as usize * GROUP;
            }
            on_done(la.blk_idx, &sb_a, &v_a);
            sb_a.clear_keep();
            v_a.clear();
        } else if lb.active {
            let blk = &blocks[lb.blk_idx];
            let mut sink_b = if use_u16_out {
                OutSink::U16(&mut v_b)
            } else {
                OutSink::U8(&mut sb_b)
            };
            loop {
                let g = blk.runs[lb.run_idx].0 as usize;
                let hit = lb.tables[g].decode_run(
                    &mut lb.r,
                    data,
                    &mut lb.chunk,
                    &mut lb.patches,
                    &mut lb.ck,
                    &mut sink_b,
                    lb.rem_syms,
                )?;
                if hit {
                    end_bits[lb.blk_idx] = lb.r.bit_pos();
                    lb.active = false;
                    break;
                }
                lb.run_idx += 1;
                if lb.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                lb.rem_syms = blk.runs[lb.run_idx].1 as usize * GROUP;
            }
            on_done(lb.blk_idx, &sb_b, &v_b);
            sb_b.clear_keep();
            v_b.clear();
        } else {
            break;
        }
    }
    Ok(end_bits)
}

// ============================================================================
// `HuffU16ZeroAnd` (`V3a` 1-lane, `V3b` 2-lane): `B=10`, `K=1/2`, zero-`and` `shlx`
// ============================================================================

pub struct HuffU16ZeroAnd {
    pub lut: [u16; 1024],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    alpha: i32,
    eob: u16,
}

impl Default for HuffU16ZeroAnd {
    fn default() -> Self {
        Self {
            lut: [0; 1024],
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

impl HuffU16ZeroAnd {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool) {
        const B: u32 = 10;
        const LEN: usize = 1024;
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
        self.multi = build_pairs && 2 * min_l <= B as usize;

        let max_pair_l1 = if build_pairs {
            B.saturating_sub(min_l as u32)
        } else {
            0
        };
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in (min_l as u32)..=B {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (B - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u16 {
            match s {
                Some(s) if s == eob => EOB_FAST16 | (zn as u16),
                Some(256) => SYM256_16 | (zn as u16),
                Some(s) => (1u16 << CNT_SH16) | ((s & 0xff) << 6) | (zn as u16),
                None => BAD16,
            }
        };
        for zn in (min_l as u32)..=B {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (B - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = B - zn;
            let mut tpl: Option<(usize, u16)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..self.alpha)
                    .contains(&idx)
                    .then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH16) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> 6) & 0xff;
                if s1 >= 16 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << 6;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u16 << CNT_SH16) | (s1 << 6);
                let mut sub_pos = 0usize;
                for l2 in (min_l as u32)..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let e2 = k1(
                            (0..self.alpha)
                                .contains(&idx2)
                                .then(|| self.perm[idx2 as usize]),
                            l2,
                        );
                        let ep = if (e2 >> CNT_SH16) != 0 {
                            let s2 = (e2 >> 6) & 0xff;
                            if s2 < 16 {
                                pair_base | (s2 << 10) | ((zn + l2) as u16)
                            } else {
                                e
                            }
                        } else {
                            e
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
        if filled_to >= LEN {
            return;
        }
        if max_l <= B as usize {
            self.lut[filled_to..].fill(BAD16);
            return;
        }
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u16; LEN], w: usize, d_w: u32| {
            if w >= filled_to && d_w <= 8 && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR16 | (((d_w - 1) as u16) << 10) | (sub_used as u16);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (B + 1).max(min_l as u32);
        let mut a_hi = a;
        for zn in start_zn..=(max_l as u32) {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            ranges[(zn - 11) as usize] = (zn, a_hi, hi);
            if hi >= a_hi {
                let sh = zn - B;
                let w_lo = (a_hi >> sh) as usize;
                let w_hi = ((hi >> sh) as usize).min(LEN - 1);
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
            let sh = zn - B;
            for p in lo_c..=hi_c {
                let e_root = self.lut[(p >> sh) as usize];
                if (e_root & SUB_PTR16) == 0 || (e_root >> CNT_SH16) != 0 {
                    continue;
                }
                let d_w = (((e_root >> 10) & 7) as u32) + 1;
                let sub_off = (e_root & 0x3ff) as usize;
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
    pub fn decode_entry_slow(
        &self,
        e: u16,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR16) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0x3ff) as usize;
            let d_w = (((e >> 10) & 7) as u32) + 1;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST16) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & BAD16) != 0 {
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
    #[allow(clippy::too_many_arguments)]
    pub fn decode_run(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        out: &mut OutSink<'_>,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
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
                        patches.flush(&chunk[..at], out);
                        out.push_eob(s);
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
                let e = self.lut[r.peek_live(10) as usize];
                if $refill {
                    r.refill(data);
                }
                let eu = e as u32;
                let c = (eu >> CNT_SH16) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(eu);
                    let idx = $bk & 15;
                    let p = eu >> 6;
                    if $wide {
                        $batch[idx] = (p & MZ[c]) as u8;
                        $batch[idx + 1] = ((p >> 4) & 0x0f) as u8;
                    } else {
                        $batch[idx] = p as u8;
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
                        patches.flush(&chunk[..ck], out);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(BATCH_SYMS_K2, |batch, bk| {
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

        while rem_syms >= 2 {
            if r.live < 10 {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                r.skip_short_shl_low4(eu);
                let idx = ck & CHUNK_MASK;
                let p = eu >> 6;
                chunk[idx] = (p & MZ[c]) as u8;
                chunk[idx + 1] = ((p >> 4) & 0x0f) as u8;
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, 10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                let s = ((eu >> 6) & MZ[c]) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], out);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}

pub struct ScratchU16Z {
    pub tables: Box<[HuffU16ZeroAnd; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for ScratchU16Z {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffU16ZeroAnd::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::new(Patches::default()),
        }
    }
}

pub fn build_block_tables_u16z(blk: &ParsedBlock, tables: &mut [HuffU16ZeroAnd; MAX_GROUPS]) {
    let build_pairs = blk.n_sel >= PAIR_GATE_SEL;
    for (g, table) in tables.iter_mut().enumerate().take(blk.n_groups) {
        if (blk.used_groups >> g) & 1 != 0 {
            table.build_into(&blk.lens[g], build_pairs);
        }
    }
}

#[inline(never)]
pub fn decode_block_1l_u16z(
    data: &[u8],
    blk: &ParsedBlock,
    scratch: &mut ScratchU16Z,
    out: &mut OutSink<'_>,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut ck = 0usize;
    scratch.patches.clear();
    for &(g, n) in &blk.runs {
        let mut rem = n as usize;
        let t = &scratch.tables[g as usize];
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
                &mut scratch.chunk,
                &mut scratch.patches,
                &mut ck,
                out,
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

// Rolling two-lane `HuffU16ZeroAnd` (`V3b`)
struct LaneU16Z {
    tables: Box<[HuffU16ZeroAnd; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
    r: Reg,
    ck: usize,
    run_idx: usize,
    rem_syms: usize,
    blk_idx: usize,
    active: bool,
}

impl LaneU16Z {
    fn new() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffU16ZeroAnd::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::new(Patches::default()),
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            ck: 0,
            run_idx: 0,
            rem_syms: 0,
            blk_idx: 0,
            active: false,
        }
    }

    fn load(&mut self, data: &[u8], blk: &ParsedBlock, idx: usize) {
        build_block_tables_u16z(blk, &mut self.tables);
        self.r = Reg::at(data, blk.payload_bit);
        self.r.refill(data);
        self.ck = 0;
        self.patches.clear();
        self.run_idx = 0;
        self.rem_syms = blk.runs.first().map_or(0, |&(_, n)| n as usize * GROUP);
        self.blk_idx = idx;
        self.active = true;
    }

    #[inline(never)]
    fn finish_run_tail(
        &mut self,
        data: &[u8],
        blk: &ParsedBlock,
        out: &mut OutSink<'_>,
    ) -> Result<bool, ErrorKind> {
        let g = blk.runs[self.run_idx].0 as usize;
        let t = &self.tables[g];
        let eob = t.eob;
        let mut r = self.r;
        let mut ck = self.ck;
        let mut rem = self.rem_syms;
        while rem >= 2 {
            if r.live < 10 {
                r.refill(data);
            }
            let e = t.lut[r.peek_live(10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                r.skip_short_shl_low4(eu);
                let idx = ck & CHUNK_MASK;
                let p = eu >> 6;
                self.chunk[idx] = (p & MZ[c]) as u8;
                self.chunk[idx + 1] = ((p >> 4) & 0x0f) as u8;
                ck += c;
                rem -= c;
            } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                r.skip_short((e & 63) as u32);
                self.patches.push(ck);
                self.chunk[ck & CHUNK_MASK] = 0;
                ck += 1;
                rem -= 1;
            } else {
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                let s = s?;
                if s == eob {
                    self.patches.flush(&self.chunk[..ck], out);
                    out.push_eob(s);
                    self.ck = 0;
                    self.r = r;
                    self.rem_syms = 0;
                    return Ok(true);
                }
                if s > 255 {
                    self.patches.push(ck);
                }
                self.chunk[ck & CHUNK_MASK] = s as u8;
                ck += 1;
                rem -= 1;
            }
        }
        while rem > 0 {
            let e = t.lut[r.peek(data, 10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                let s = ((eu >> 6) & MZ[c]) as u8;
                r.skip_short(t.sym_len[s as usize] as u32);
                self.chunk[ck & CHUNK_MASK] = s;
            } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                r.skip_short((e & 63) as u32);
                self.patches.push(ck);
                self.chunk[ck & CHUNK_MASK] = 0;
            } else {
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                let s = s?;
                if s == eob {
                    self.patches.flush(&self.chunk[..ck], out);
                    out.push_eob(s);
                    self.ck = 0;
                    self.r = r;
                    self.rem_syms = 0;
                    return Ok(true);
                }
                if s > 255 {
                    self.patches.push(ck);
                }
                self.chunk[ck & CHUNK_MASK] = s as u8;
            }
            ck += 1;
            rem -= 1;
        }
        if ck > CHUNK_STOP {
            self.patches.flush(&self.chunk[..ck], out);
            ck = 0;
        }
        self.ck = ck;
        self.r = r;
        self.run_idx += 1;
        if self.run_idx >= blk.runs.len() {
            return Err(ErrorKind::SelectorOverrun);
        }
        self.rem_syms = blk.runs[self.run_idx].1 as usize * GROUP;
        Ok(false)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u16z(
    data: &[u8],
    ta: &HuffU16ZeroAnd,
    tb: &HuffU16ZeroAnd,
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    cka_out: &mut usize,
    ckb_out: &mut usize,
    rema_out: &mut usize,
    remb_out: &mut usize,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    out_a: &mut OutSink<'_>,
    out_b: &mut OutSink<'_>,
) -> Result<(bool, bool), ErrorKind> {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut cka = *cka_out;
    let mut ckb = *ckb_out;
    let mut rema = *rema_out;
    let mut remb = *remb_out;
    let eoba = ta.eob;
    let eobb = tb.eob;

    ra.refill(data);
    rb.refill(data);
    let data_len = data.len();

    macro_rules! step_pair {
        ($ba:ident, $bka:ident, $bb:ident, $bkb:ident, $refill:expr, $slow_out:ident) => {{
            let ea = ta.lut[ra.peek_live(10) as usize];
            let eb = tb.lut[rb.peek_live(10) as usize];
            if $refill {
                ra.refill(data);
                rb.refill(data);
            }
            let eau = ea as u32;
            let ebu = eb as u32;
            let ca = (eau >> CNT_SH16) as usize;
            let cb = (ebu >> CNT_SH16) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_shl_low4(eau);
                rb.skip_short_shl_low4(ebu);
                let ia = $bka & 15;
                let ib = $bkb & 15;
                let pa_v = eau >> 6;
                let pb_v = ebu >> 6;
                $ba[ia] = (pa_v & MZ[ca]) as u8;
                $ba[ia + 1] = ((pa_v >> 4) & 0x0f) as u8;
                $bb[ib] = (pb_v & MZ[cb]) as u8;
                $bb[ib + 1] = ((pb_v >> 4) & 0x0f) as u8;
                $bka += ca;
                $bkb += cb;
            } else {
                cold();
                $slow_out = Some((ea, eb));
                break;
            }
        }};
    }

    while rema >= BATCH_SYMS_K2 && remb >= BATCH_SYMS_K2 {
        if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
            break;
        }
        let stop_a = (cka + (rema - BATCH_SYMS_K2)).min(CHUNK_STOP);
        let stop_b = (ckb + (remb - BATCH_SYMS_K2)).min(CHUNK_STOP);
        while cka <= stop_a && ckb <= stop_b {
            if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
                break;
            }
            let mut slow_hit: Option<(u16, u16)> = None;
            let mut bka = 0usize;
            let mut bkb = 0usize;
            {
                let ba: &mut [u8; 20] = (&mut chunk_a[cka..cka + 20]).try_into().unwrap();
                let bb: &mut [u8; 20] = (&mut chunk_b[ckb..ckb + 20]).try_into().unwrap();
                #[allow(clippy::never_loop)]
                loop {
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, false, slow_hit);
                    step_pair!(ba, bka, bb, bkb, true, slow_hit);
                    break;
                }
            }
            cka += bka;
            ckb += bkb;
            rema -= bka;
            remb -= bkb;
            if let Some((ea, eb)) = slow_hit {
                let eau = ea as u32;
                let ca = (eau >> CNT_SH16) as usize;
                let mut eob_a = false;
                if ca != 0 {
                    ra.skip_short_shl_low4(eau);
                    let p = eau >> 6;
                    chunk_a[cka] = (p & MZ[ca]) as u8;
                    chunk_a[cka + 1] = ((p >> 4) & 0x0f) as u8;
                    cka += ca;
                    rema -= ca;
                } else if (ea & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                    ra.skip_short((ea & 63) as u32);
                    pa.push(cka);
                    chunk_a[cka] = 0;
                    cka += 1;
                    rema -= 1;
                } else {
                    let (s, after) = ta.decode_entry_slow(ea, ra, data);
                    ra = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *ra_out = ra;
                            *rb_out = rb;
                            return Err(err);
                        }
                    };
                    if s == eoba {
                        pa.flush(&chunk_a[..cka], out_a);
                        out_a.push_eob(s);
                        cka = 0;
                        rema = 0;
                        eob_a = true;
                    } else {
                        if s > 255 {
                            pa.push(cka);
                        }
                        chunk_a[cka] = s as u8;
                        cka += 1;
                        rema -= 1;
                    }
                }
                let ebu = eb as u32;
                let cb = (ebu >> CNT_SH16) as usize;
                let mut eob_b = false;
                if cb != 0 {
                    rb.skip_short_shl_low4(ebu);
                    let p = ebu >> 6;
                    chunk_b[ckb] = (p & MZ[cb]) as u8;
                    chunk_b[ckb + 1] = ((p >> 4) & 0x0f) as u8;
                    ckb += cb;
                    remb -= cb;
                } else if (eb & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                    rb.skip_short((eb & 63) as u32);
                    pb.push(ckb);
                    chunk_b[ckb] = 0;
                    ckb += 1;
                    remb -= 1;
                } else {
                    let (s, after) = tb.decode_entry_slow(eb, rb, data);
                    rb = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *ra_out = ra;
                            *rb_out = rb;
                            return Err(err);
                        }
                    };
                    if s == eobb {
                        pb.flush(&chunk_b[..ckb], out_b);
                        out_b.push_eob(s);
                        ckb = 0;
                        remb = 0;
                        eob_b = true;
                    } else {
                        if s > 255 {
                            pb.push(ckb);
                        }
                        chunk_b[ckb] = s as u8;
                        ckb += 1;
                        remb -= 1;
                    }
                }
                if eob_a || eob_b {
                    *ra_out = ra;
                    *rb_out = rb;
                    *cka_out = cka;
                    *ckb_out = ckb;
                    *rema_out = rema;
                    *remb_out = remb;
                    return Ok((eob_a, eob_b));
                }
                ra.refill(data);
                rb.refill(data);
                break;
            }
        }
        if cka > CHUNK_STOP {
            pa.flush(&chunk_a[..cka], out_a);
            cka = 0;
        }
        if ckb > CHUNK_STOP {
            pb.flush(&chunk_b[..ckb], out_b);
            ckb = 0;
        }
        if ra.pos + 64 > data_len || rb.pos + 64 > data_len {
            break;
        }
    }

    *ra_out = ra;
    *rb_out = rb;
    *cka_out = cka;
    *ckb_out = ckb;
    *rema_out = rema;
    *remb_out = remb;
    Ok((false, false))
}

pub fn decode_corpus_2l_u16z<F>(
    data: &[u8],
    blocks: &[ParsedBlock],
    use_u16_out: bool,
    mut on_done: F,
) -> Result<Vec<u64>, ErrorKind>
where
    F: FnMut(usize, &SymBuf, &Vec<u16>),
{
    let n = blocks.len();
    let mut end_bits = vec![0u64; n];
    if n == 0 {
        return Ok(end_bits);
    }
    let mut sb_a = SymBuf::default();
    let mut sb_b = SymBuf::default();
    let mut v_a: Vec<u16> = Vec::new();
    let mut v_b: Vec<u16> = Vec::new();
    if use_u16_out {
        v_a.reserve(900_100);
        v_b.reserve(900_100);
    } else {
        sb_a.reserve_block(900_100);
        sb_b.reserve_block(900_100);
    }

    if n == 1 {
        let mut s = ScratchU16Z::default();
        build_block_tables_u16z(&blocks[0], &mut s.tables);
        let mut sink = if use_u16_out {
            OutSink::U16(&mut v_a)
        } else {
            OutSink::U8(&mut sb_a)
        };
        end_bits[0] = decode_block_1l_u16z(data, &blocks[0], &mut s, &mut sink)?;
        on_done(0, &sb_a, &v_a);
        return Ok(end_bits);
    }

    let mut la = LaneU16Z::new();
    let mut lb = LaneU16Z::new();
    la.load(data, &blocks[0], 0);
    lb.load(data, &blocks[1], 1);
    let mut next_idx = 2usize;

    loop {
        if la.active && lb.active {
            let mut a_done = false;
            {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut v_a)
                } else {
                    OutSink::U8(&mut sb_a)
                };
                let blk = &blocks[la.blk_idx];
                while la.rem_syms < BATCH_SYMS_K2 || la.r.pos + 64 > data.len() {
                    if la.finish_run_tail(data, blk, &mut sink_a)? {
                        a_done = true;
                        break;
                    }
                }
            }
            if a_done {
                end_bits[la.blk_idx] = la.r.bit_pos();
                on_done(la.blk_idx, &sb_a, &v_a);
                sb_a.clear_keep();
                v_a.clear();
                if next_idx < n {
                    la.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    la.active = false;
                }
                continue;
            }
            let mut b_done = false;
            {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut v_b)
                } else {
                    OutSink::U8(&mut sb_b)
                };
                let blk = &blocks[lb.blk_idx];
                while lb.rem_syms < BATCH_SYMS_K2 || lb.r.pos + 64 > data.len() {
                    if lb.finish_run_tail(data, blk, &mut sink_b)? {
                        b_done = true;
                        break;
                    }
                }
            }
            if b_done {
                end_bits[lb.blk_idx] = lb.r.bit_pos();
                on_done(lb.blk_idx, &sb_b, &v_b);
                sb_b.clear_keep();
                v_b.clear();
                if next_idx < n {
                    lb.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    lb.active = false;
                }
                continue;
            }
            let ga = blocks[la.blk_idx].runs[la.run_idx].0 as usize;
            let gb = blocks[lb.blk_idx].runs[lb.run_idx].0 as usize;
            let (eoba, eobb) = {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut v_a)
                } else {
                    OutSink::U8(&mut sb_a)
                };
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut v_b)
                } else {
                    OutSink::U8(&mut sb_b)
                };
                lockstep_u16z(
                    data,
                    &la.tables[ga],
                    &lb.tables[gb],
                    &mut la.r,
                    &mut lb.r,
                    &mut la.ck,
                    &mut lb.ck,
                    &mut la.rem_syms,
                    &mut lb.rem_syms,
                    &mut la.chunk,
                    &mut lb.chunk,
                    &mut la.patches,
                    &mut lb.patches,
                    &mut sink_a,
                    &mut sink_b,
                )?
            };
            if eoba {
                end_bits[la.blk_idx] = la.r.bit_pos();
                on_done(la.blk_idx, &sb_a, &v_a);
                sb_a.clear_keep();
                v_a.clear();
                if next_idx < n {
                    la.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    la.active = false;
                }
            }
            if eobb {
                end_bits[lb.blk_idx] = lb.r.bit_pos();
                on_done(lb.blk_idx, &sb_b, &v_b);
                sb_b.clear_keep();
                v_b.clear();
                if next_idx < n {
                    lb.load(data, &blocks[next_idx], next_idx);
                    next_idx += 1;
                } else {
                    lb.active = false;
                }
            }
        } else if la.active {
            let blk = &blocks[la.blk_idx];
            let mut sink_a = if use_u16_out {
                OutSink::U16(&mut v_a)
            } else {
                OutSink::U8(&mut sb_a)
            };
            loop {
                let g = blk.runs[la.run_idx].0 as usize;
                let hit = la.tables[g].decode_run(
                    &mut la.r,
                    data,
                    &mut la.chunk,
                    &mut la.patches,
                    &mut la.ck,
                    &mut sink_a,
                    la.rem_syms,
                )?;
                if hit {
                    end_bits[la.blk_idx] = la.r.bit_pos();
                    la.active = false;
                    break;
                }
                la.run_idx += 1;
                if la.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                la.rem_syms = blk.runs[la.run_idx].1 as usize * GROUP;
            }
            on_done(la.blk_idx, &sb_a, &v_a);
            sb_a.clear_keep();
            v_a.clear();
        } else if lb.active {
            let blk = &blocks[lb.blk_idx];
            let mut sink_b = if use_u16_out {
                OutSink::U16(&mut v_b)
            } else {
                OutSink::U8(&mut sb_b)
            };
            loop {
                let g = blk.runs[lb.run_idx].0 as usize;
                let hit = lb.tables[g].decode_run(
                    &mut lb.r,
                    data,
                    &mut lb.chunk,
                    &mut lb.patches,
                    &mut lb.ck,
                    &mut sink_b,
                    lb.rem_syms,
                )?;
                if hit {
                    end_bits[lb.blk_idx] = lb.r.bit_pos();
                    lb.active = false;
                    break;
                }
                lb.run_idx += 1;
                if lb.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                lb.rem_syms = blk.runs[lb.run_idx].1 as usize * GROUP;
            }
            on_done(lb.blk_idx, &sb_b, &v_b);
            sb_b.clear_keep();
            v_b.clear();
        } else {
            break;
        }
    }
    Ok(end_bits)
}
