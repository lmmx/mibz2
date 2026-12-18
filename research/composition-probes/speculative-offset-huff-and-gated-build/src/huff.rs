#![forbid(unsafe_code)]

use crate::bits::{Bits, Reg};
use mibz2::ErrorKind;

pub const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
pub const GROUP: usize = 50;

pub const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

pub const SYM256: u32 = 1 << 26;
pub const SUB_PTR: u32 = 1 << 27;
pub const BAD: u32 = 1 << 28;
pub const EOB_FAST: u32 = 1 << 29;
pub const SYM1: u32 = 6;
pub const SYM2: u32 = 14;
pub const SYM3: u32 = 22;
pub const CNT_SH: u32 = 30;

const PRE_STEPS: usize = 3;
const BATCH_SYMS: usize = 3 * (PRE_STEPS + 1); // 12
const SINGLE_STEPS: usize = 5;

pub const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

/// Compact 1-byte-per-symbol buffer matching production `src/block.rs::SymBuf` (#3399).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
}

impl SymBuf {
    #[inline]
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
    }

    #[inline]
    pub fn reserve_block(&mut self, cap: usize) {
        if self.bytes.capacity() < cap {
            self.bytes.reserve(cap - self.bytes.len());
        }
    }

    #[inline(always)]
    pub fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        let base = self.bytes.len();
        self.bytes.extend_from_slice(chunk);
        for &p in pos {
            let at = base + p as usize;
            self.bytes[at] = 255;
            self.pos256.push(at as u32);
        }
    }

    /// Convert to production `Vec<u16>` with trailing `eob` for `mibz2::block::Symbols` checks.
    pub fn to_u16_with_eob(&self, eob: u16) -> Vec<u16> {
        let mut v: Vec<u16> = self.bytes.iter().map(|&b| b as u16).collect();
        for &p in &self.pos256 {
            v[p as usize] = 256;
        }
        v.push(eob);
        v
    }
}

pub struct Patches {
    pos: [u16; CHUNK_LEN],
    len: usize,
}

impl Default for Patches {
    fn default() -> Self {
        Self {
            pos: [0; CHUNK_LEN],
            len: 0,
        }
    }
}

impl Patches {
    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push(&mut self, at: usize) {
        if let Some(slot) = self.pos.get_mut(self.len) {
            *slot = at as u16;
            self.len += 1;
        }
    }

    #[inline(never)]
    pub fn flush(&mut self, chunk: &[u8], syms: &mut SymBuf) {
        syms.append_chunk(chunk, &self.pos[..self.len]);
        self.len = 0;
    }
}

/// Adaptive speculative mode chosen for free during `Huff::build_into`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecMode {
    Stock,
    Multi7_10,
    Multi8_10,
    Multi6_9,
    SingleFixed8x4,
    Single7_9,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeVariant {
    Stock,
    Spec4_7_10,
    Spec3_8_10,
    SpecAdaptive,
    Spec3Step,
}

/// Census statistics collected in untimed census mode.
#[derive(Clone, Debug, Default)]
pub struct CensusStats {
    pub multi_len_hist: [u64; 12],  // 0 = slow, 1..=10 = fast bit length
    pub single_len_hist: [u64; 12], // 0 = slow, 1..=10 = fast bit length
    pub multi_cnt_hist: [u64; 4],   // 0 = slow, 1..=3 = sym count
    pub single_cnt_hist: [u64; 4],
    pub multi_lookups: u64,
    pub single_lookups: u64,
    pub spec_pair_hits_8_10: u64,
    pub spec_pair_hits_7_10: u64,
    pub spec_pair_hits_6_9: u64,
    pub single_fixed8_quad_hits: u64,
    pub single_fixed8_quad_tries: u64,
}

pub struct Huff {
    pub lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    pub spec_mode: SpecMode,
    /// 0 = none, 1 = Fixed7x4 (mass7 >= 900/1024), 2 = Fixed8x4 (mass8 >= 900/1024)
    pub quad_mode_code: u8,
    alpha: i32,
    eob: u16,
}

impl Default for Huff {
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
            spec_mode: SpecMode::Stock,
            quad_mode_code: 0,
            alpha: 0,
            eob: 0,
        }
    }
}

impl Huff {
    #[inline(always)]
    pub fn eob_sym(&self) -> u16 {
        self.eob
    }

    #[inline(always)]
    pub fn sublut_lookup(&self, e: u32, buf: u64) -> Option<(u16, u32)> {
        let sub_off = (e & 0xffff) as usize;
        let d_w = (e >> 16) & 15;
        let idx = ((buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
        let se = self.sub_lut[sub_off + idx];
        if se != SUB_BAD_U16 {
            Some((se >> 6, (se & 31) as u32))
        } else {
            None
        }
    }
}

#[cold]
#[inline(always)]
fn cold() {}

impl Huff {
    pub fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        build_sublut: bool,
    ) {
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

        let min_len = min_l as u32;
        self.fill_lut(min_len, max_l, build_pairs, build_sublut);
        self.multi = build_pairs && 2 * min_len <= LUT_BITS;
        if build_pairs && build_triples && 3 * min_len <= LUT_BITS {
            self.fill_triples(min_len);
        }

        // Choose adaptive speculative mode using only O(1) counts[]/min_len info (zero extra LUT scan!)
        if !self.multi {
            let mass7 = counts[7] * 8;
            let mass8 = counts[8] * 4;
            let mass789 = mass7 + mass8 + counts[9] * 2;
            self.quad_mode_code = if mass7 >= 900 {
                1
            } else if mass8 >= 900 {
                2
            } else {
                0
            };
            if mass8 >= 512 {
                self.spec_mode = SpecMode::SingleFixed8x4;
            } else if mass789 >= 640 {
                self.spec_mode = SpecMode::Single7_9;
            } else {
                self.spec_mode = SpecMode::Stock;
            }
        } else if min_len == 1 {
            self.quad_mode_code = 0;
            self.spec_mode = SpecMode::Stock;
        } else if min_len == 2 {
            self.quad_mode_code = 0;
            self.spec_mode = SpecMode::Multi7_10;
        } else {
            self.quad_mode_code = 0;
            self.spec_mode = SpecMode::Multi8_10;
        }
    }

    fn fill_triples(&mut self, min_len: u32) {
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
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = self.lut[off_p];
                if (e0 >> CNT_SH) == 0 {
                    continue;
                }
                let s1 = (e0 >> SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                        *d = s.wrapping_add(delta);
                    }
                    continue;
                }
                let mut u = 0usize;
                while u < u_lim {
                    let e23 = self.lut[(u << zn) & mask];
                    let c23 = e23 >> CNT_SH;
                    if c23 < 2 {
                        u += 1;
                        continue;
                    }
                    let s2 = (e23 >> SYM1) & 0xff;
                    let s3 = (e23 >> SYM2) & 0xff;
                    let l23 = if c23 == 2 {
                        e23 & 15
                    } else {
                        (self.sym_len[s2 as usize] + self.sym_len[s3 as usize]) as u32
                    };
                    let tot = zn + l23;
                    if tot > LUT_BITS {
                        u += 1;
                        continue;
                    }
                    let end_u = (u + (1usize << (LUT_BITS - tot))).min(u_lim);
                    let entry = (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | tot;
                    self.lut[off_p + u..off_p + end_u].fill(entry);
                    u = end_u;
                }
                tpl = Some((off_p, s1));
            }
        }
    }

    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool, build_sublut: bool) {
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
        let k1 = |s: Option<u16>, zn: u32| -> u32 {
            match s {
                Some(s) if s == eob => EOB_FAST | zn,
                Some(256) => SYM256 | zn,
                Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                None => BAD,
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
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u32 << CNT_SH) | (s1 << SYM1);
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
                        let ep = if (e2 >> CNT_SH) != 0 {
                            pair_base | (((e2 >> SYM1) & 0xff) << SYM2) | (zn + l2)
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

        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(0);
        if !build_sublut {
            return;
        }
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u32; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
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
    pub fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    /// Stock `decode_run` (verbatim mirror of production `src/huff.rs`).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run_stock(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        debug_assert!(target >= GROUP && *ck_out <= CHUNK_STOP);
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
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
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    let idx = $bk & 15;
                    if $wide {
                        $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    } else {
                        $batch[idx] = (e >> SYM1) as u8;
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

        self.finish_tail(r, ck, rem_syms, r_out, ck_out, data, chunk, patches, syms)
    }

    /// Speculative offset-parallel multi-step `decode_run` variants (`Spec4_7_10`, `Spec3_8_10`,
    /// `SpecAdaptive`, `Spec3Step`). All 100% `#![forbid(unsafe_code)]`, using the exact same
    /// 4 KiB `self.lut` with zero extra table compilation or memory footprint.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run_spec(
        &self,
        variant: DecodeVariant,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        debug_assert!(target >= GROUP && *ck_out <= CHUNK_STOP);
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;
        let lut = &self.lut;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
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

        // Branchless 4-way {7, 8, 9, 10} speculative 2-step pair (consumes at most 20 bits,
        // emits at most 6 symbols; requires >= 20 live bits at entry).
        macro_rules! spec_pair_7_10 {
            ($batch:ident, $bk:ident, $refill_after:expr) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e7 = lut[((b >> 47) & 1023) as usize];
                let e8 = lut[((b >> 46) & 1023) as usize];
                let e9 = lut[((b >> 45) & 1023) as usize];
                let e10 = lut[((b >> 44) & 1023) as usize];
                let c0 = (e0 >> CNT_SH) as usize;
                if c0 != 0 {
                    let len0 = e0 & 15;
                    let mut e1 = e10;
                    if len0 == 9 {
                        e1 = e9;
                    }
                    if len0 == 8 {
                        e1 = e8;
                    }
                    if len0 == 7 {
                        e1 = e7;
                    }
                    let c1_raw = (e1 >> CNT_SH) as usize;
                    let ok = (len0 >= 7) & (c1_raw != 0);
                    let c1 = if ok { c1_raw } else { 0 };
                    let len1 = if ok { e1 & 15 } else { 0 };
                    let tot = len0 + len1;
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    if $refill_after {
                        r.refill(data);
                    }
                    let idx0 = $bk & 15;
                    $batch[idx0..idx0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                    let idx1 = ($bk + c0) & 15;
                    $batch[idx1..idx1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                    $bk += c0 + c1;
                } else {
                    cold();
                    slow!(e0, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                    if $refill_after {
                        r.refill(data);
                    }
                }
            }};
        }

        // Lean 3-way {8, 9, 10} speculative 2-step pair (only 3 speculative loads).
        macro_rules! spec_pair_8_10 {
            ($batch:ident, $bk:ident, $refill_after:expr) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e8 = lut[((b >> 46) & 1023) as usize];
                let e9 = lut[((b >> 45) & 1023) as usize];
                let e10 = lut[((b >> 44) & 1023) as usize];
                let c0 = (e0 >> CNT_SH) as usize;
                if c0 != 0 {
                    let len0 = e0 & 15;
                    let mut e1 = e10;
                    if len0 == 9 {
                        e1 = e9;
                    }
                    if len0 == 8 {
                        e1 = e8;
                    }
                    let c1_raw = (e1 >> CNT_SH) as usize;
                    let ok = (len0 >= 8) & (c1_raw != 0);
                    let c1 = if ok { c1_raw } else { 0 };
                    let len1 = if ok { e1 & 15 } else { 0 };
                    let tot = len0 + len1;
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    if $refill_after {
                        r.refill(data);
                    }
                    let idx0 = $bk & 15;
                    $batch[idx0..idx0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                    let idx1 = ($bk + c0) & 15;
                    $batch[idx1..idx1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                    $bk += c0 + c1;
                } else {
                    cold();
                    slow!(e0, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                    if $refill_after {
                        r.refill(data);
                    }
                }
            }};
        }

        // 3-step chained speculative lookup on {8, 9, 10} -> {16..20} (consumes <= 30 bits,
        // emits <= 9 symbols; requires >= 30 live bits at entry).
        macro_rules! spec_triple_8_10 {
            ($batch:ident, $bk:ident) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e8 = lut[((b >> 46) & 1023) as usize];
                let e9 = lut[((b >> 45) & 1023) as usize];
                let e10 = lut[((b >> 44) & 1023) as usize];
                let e16 = lut[((b >> 38) & 1023) as usize];
                let e17 = lut[((b >> 37) & 1023) as usize];
                let e18 = lut[((b >> 36) & 1023) as usize];
                let e19 = lut[((b >> 35) & 1023) as usize];
                let e20 = lut[((b >> 34) & 1023) as usize];
                let c0 = (e0 >> CNT_SH) as usize;
                if c0 != 0 {
                    let len0 = e0 & 15;
                    let mut e1 = e10;
                    if len0 == 9 {
                        e1 = e9;
                    }
                    if len0 == 8 {
                        e1 = e8;
                    }
                    let c1_raw = (e1 >> CNT_SH) as usize;
                    let ok1 = (len0 >= 8) & (c1_raw != 0);
                    let c1 = if ok1 { c1_raw } else { 0 };
                    let len1 = if ok1 { e1 & 15 } else { 0 };
                    let len01 = len0 + len1;

                    let mut e2 = e20;
                    if len01 == 19 {
                        e2 = e19;
                    }
                    if len01 == 18 {
                        e2 = e18;
                    }
                    if len01 == 17 {
                        e2 = e17;
                    }
                    if len01 == 16 {
                        e2 = e16;
                    }
                    let c2_raw = (e2 >> CNT_SH) as usize;
                    let ok2 = ok1 & (len01 >= 16) & (c2_raw != 0);
                    let c2 = if ok2 { c2_raw } else { 0 };
                    let len2 = if ok2 { e2 & 15 } else { 0 };
                    let tot = len01 + len2;
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    r.refill(data);

                    let idx0 = $bk & 15;
                    $batch[idx0..idx0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                    let idx1 = ($bk + c0) & 15;
                    $batch[idx1..idx1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                    let idx2 = ($bk + c0 + c1) & 15;
                    $batch[idx2..idx2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
                    $bk += c0 + c1 + c2;
                } else {
                    cold();
                    slow!(e0, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                    r.refill(data);
                }
            }};
        }

        // Single-symbol 3-way {7, 8, 9} speculative 2-step (for !multi records/mixed tables).
        macro_rules! spec_single_7_9 {
            ($batch:ident, $bk:ident, $refill_after:expr) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e7 = lut[((b >> 47) & 1023) as usize];
                let e8 = lut[((b >> 46) & 1023) as usize];
                let e9 = lut[((b >> 45) & 1023) as usize];
                let c0 = (e0 >> CNT_SH) as usize;
                if c0 != 0 {
                    let len0 = e0 & 15;
                    let mut e1 = e9;
                    if len0 == 8 {
                        e1 = e8;
                    }
                    if len0 == 7 {
                        e1 = e7;
                    }
                    let c1_raw = (e1 >> CNT_SH) as usize;
                    let ok = ((len0.wrapping_sub(7)) <= 2) & (c1_raw != 0);
                    let c1 = if ok { 1usize } else { 0 };
                    let len1 = if ok { e1 & 15 } else { 0 };
                    let tot = len0 + len1;
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    if $refill_after {
                        r.refill(data);
                    }
                    let idx0 = $bk & 15;
                    $batch[idx0] = (e0 >> SYM1) as u8;
                    $batch[(idx0 + 1) & 15] = (e1 >> SYM1) as u8;
                    $bk += 1 + c1;
                } else {
                    cold();
                    slow!(e0, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                    if $refill_after {
                        r.refill(data);
                    }
                }
            }};
        }

        // Single-symbol 4-step fixed-8 speculative chain (+0, +8, +16, +24):
        // 4 independent L1d loads in 1 latency window, 1 u32 store, 1 shlx!
        macro_rules! spec_single_fixed8x4 {
            ($batch:ident, $bk:ident) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e1 = lut[((b >> 46) & 1023) as usize];
                let e2 = lut[((b >> 38) & 1023) as usize];
                let e3 = lut[((b >> 30) & 1023) as usize];
                let fast_all = (e0 & e1 & e2 & e3) >> CNT_SH;
                let len8_012 = (((e0 ^ 8) | (e1 ^ 8) | (e2 ^ 8)) & 15) == 0;
                if fast_all != 0 && len8_012 {
                    let tot = 24 + (e3 & 15);
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    r.refill(data);
                    let w = ((e0 >> SYM1) & 0xff)
                        | (((e1 >> SYM1) & 0xff) << 8)
                        | (((e2 >> SYM1) & 0xff) << 16)
                        | (((e3 >> SYM1) & 0xff) << 24);
                    let idx = $bk & 15;
                    $batch[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                    $bk += 4;
                } else {
                    // Fallback: branchless 2-step on {7, 8, 9} using already-loaded e0, e1!
                    let c0 = (e0 >> CNT_SH) as usize;
                    if c0 != 0 {
                        let len0 = e0 & 15;
                        let e7 = lut[((b >> 47) & 1023) as usize];
                        let e9 = lut[((b >> 45) & 1023) as usize];
                        let mut en = e9;
                        if len0 == 8 {
                            en = e1;
                        }
                        if len0 == 7 {
                            en = e7;
                        }
                        let c1_raw = (en >> CNT_SH) as usize;
                        let ok = ((len0.wrapping_sub(7)) <= 2) & (c1_raw != 0);
                        let c1 = if ok { 1usize } else { 0 };
                        let len1 = if ok { en & 15 } else { 0 };
                        let tot = len0 + len1;
                        r.buf = b.wrapping_shl(tot);
                        r.live -= tot;
                        r.refill(data);
                        let idx0 = $bk & 15;
                        $batch[idx0] = (e0 >> SYM1) as u8;
                        $batch[(idx0 + 1) & 15] = (en >> SYM1) as u8;
                        $bk += 1 + c1;
                    } else {
                        cold();
                        slow!(e0, ck + $bk, $batch[$bk & 15]);
                        $bk += 1;
                        r.refill(data);
                    }
                }
            }};
        }

        // Single-symbol 5-step fixed-8 chain (+0, +8, +16, +24, +32) for Spec3Step on !multi.
        macro_rules! spec_single_fixed8x5 {
            ($batch:ident, $bk:ident) => {{
                let b = r.buf;
                let e0 = lut[(b >> 54) as usize];
                let e1 = lut[((b >> 46) & 1023) as usize];
                let e2 = lut[((b >> 38) & 1023) as usize];
                let e3 = lut[((b >> 30) & 1023) as usize];
                let e4 = lut[((b >> 22) & 1023) as usize];
                let fast_all = (e0 & e1 & e2 & e3 & e4) >> CNT_SH;
                let len8_0123 = (((e0 ^ 8) | (e1 ^ 8) | (e2 ^ 8) | (e3 ^ 8)) & 15) == 0;
                if fast_all != 0 && len8_0123 {
                    let tot = 32 + (e4 & 15);
                    r.buf = b.wrapping_shl(tot);
                    r.live -= tot;
                    r.refill(data);
                    let w = ((e0 >> SYM1) & 0xff)
                        | (((e1 >> SYM1) & 0xff) << 8)
                        | (((e2 >> SYM1) & 0xff) << 16)
                        | (((e3 >> SYM1) & 0xff) << 24);
                    let idx = $bk & 15;
                    $batch[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                    $batch[idx + 4] = (e4 >> SYM1) as u8;
                    $bk += 5;
                } else {
                    let c0 = (e0 >> CNT_SH) as usize;
                    if c0 != 0 {
                        r.skip_short_shl_low4(e0);
                        $batch[$bk & 15] = (e0 >> SYM1) as u8;
                        $bk += 1;
                        r.refill(data);
                    } else {
                        cold();
                        slow!(e0, ck + $bk, $batch[$bk & 15]);
                        $bk += 1;
                        r.refill(data);
                    }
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

        let effective = match variant {
            DecodeVariant::Stock => SpecMode::Stock,
            DecodeVariant::Spec4_7_10 => {
                if self.multi {
                    SpecMode::Multi7_10
                } else {
                    SpecMode::SingleFixed8x4
                }
            }
            DecodeVariant::Spec3_8_10 => {
                if self.multi {
                    SpecMode::Multi8_10
                } else if self.spec_mode == SpecMode::SingleFixed8x4 {
                    SpecMode::SingleFixed8x4
                } else {
                    SpecMode::Single7_9
                }
            }
            DecodeVariant::SpecAdaptive => self.spec_mode,
            DecodeVariant::Spec3Step => {
                r.refill(data);
                if self.multi {
                    // 1 triple-step per refill (up to 9 syms, up to 30 bits; refill keeps >= 56)
                    batches!(9, |batch, bk| {
                        spec_triple_8_10!(batch, bk);
                    });
                } else {
                    batches!(5, |batch, bk| {
                        spec_single_fixed8x5!(batch, bk);
                    });
                }
                return self.finish_tail(
                    r, ck, rem_syms, r_out, ck_out, data, chunk, patches, syms,
                );
            }
        };

        r.refill(data);
        match effective {
            SpecMode::Stock => {
                return self.decode_run_stock(r_out, data, chunk, patches, ck_out, syms, target);
            }
            SpecMode::Multi7_10 => {
                // 2 speculative pairs = up to 4 lookups = up to 12 syms, up to 40 bits!
                // Refill keeps >= 56 live bits -> pair 1 uses <= 20 (leaves >= 36 >= 20),
                // pair 2 uses <= 20 (leaves >= 16), then refill restores >= 56!
                batches!(12, |batch, bk| {
                    spec_pair_7_10!(batch, bk, false);
                    spec_pair_7_10!(batch, bk, true);
                });
            }
            SpecMode::Multi8_10 | SpecMode::Multi6_9 => {
                batches!(12, |batch, bk| {
                    spec_pair_8_10!(batch, bk, false);
                    spec_pair_8_10!(batch, bk, true);
                });
            }
            SpecMode::SingleFixed8x4 => {
                batches!(4, |batch, bk| {
                    spec_single_fixed8x4!(batch, bk);
                });
            }
            SpecMode::Single7_9 => {
                // 2 pairs = up to 4 symbols, up to 38 bits -> 1 refill per 2 pairs!
                batches!(4, |batch, bk| {
                    spec_single_7_9!(batch, bk, false);
                    spec_single_7_9!(batch, bk, true);
                });
            }
        }

        self.finish_tail(r, ck, rem_syms, r_out, ck_out, data, chunk, patches, syms)
    }

    /// Untimed census pass recording exact per-lookup `len0` and speculative-hit statistics.
    #[allow(clippy::too_many_arguments)]
    pub fn decode_run_census(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
        stats: &mut CensusStats,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        r.refill(data);
        while rem_syms >= 3 {
            if r.live < 34 {
                r.refill(data);
            }
            let b = r.buf;
            let e = self.lut[(b >> 54) as usize];
            let c = (e >> CNT_SH) as usize;
            if self.multi {
                stats.multi_lookups += 1;
                if c != 0 {
                    let l = (e & 15) as usize;
                    stats.multi_len_hist[l] += 1;
                    stats.multi_cnt_hist[c] += 1;
                    if l >= 8 && l <= 10 {
                        let e1 = self.lut[((b >> (54 - l)) & 1023) as usize];
                        if (e1 >> CNT_SH) != 0 {
                            stats.spec_pair_hits_8_10 += 1;
                        }
                    }
                    if l >= 7 && l <= 10 {
                        let e1 = self.lut[((b >> (54 - l)) & 1023) as usize];
                        if (e1 >> CNT_SH) != 0 {
                            stats.spec_pair_hits_7_10 += 1;
                        }
                    }
                    if l >= 6 && l <= 9 {
                        let e1 = self.lut[((b >> (54 - l)) & 1023) as usize];
                        if (e1 >> CNT_SH) != 0 {
                            stats.spec_pair_hits_6_9 += 1;
                        }
                    }
                } else {
                    stats.multi_len_hist[0] += 1;
                    stats.multi_cnt_hist[0] += 1;
                }
            } else {
                stats.single_lookups += 1;
                if c != 0 {
                    let l = (e & 15) as usize;
                    stats.single_len_hist[l] += 1;
                    stats.single_cnt_hist[c] += 1;
                    stats.single_fixed8_quad_tries += 1;
                    let e1 = self.lut[((b >> 46) & 1023) as usize];
                    let e2 = self.lut[((b >> 38) & 1023) as usize];
                    let e3 = self.lut[((b >> 30) & 1023) as usize];
                    if ((e & e1 & e2 & e3) >> CNT_SH) != 0
                        && (((e ^ 8) | (e1 ^ 8) | (e2 ^ 8)) & 15) == 0
                    {
                        stats.single_fixed8_quad_hits += 1;
                    }
                } else {
                    stats.single_len_hist[0] += 1;
                    stats.single_cnt_hist[0] += 1;
                }
            }

            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = ck & CHUNK_MASK;
                chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else if (e & SYM256) != 0 {
                r.skip_short(e & 63);
                patches.push(ck);
                chunk[ck & CHUNK_MASK] = 0;
                ck += 1;
                rem_syms -= 1;
            } else {
                let (s, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                if s == eob {
                    patches.flush(&chunk[..ck], syms);
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push(ck);
                }
                chunk[ck & CHUNK_MASK] = s as u8;
                ck += 1;
                rem_syms -= 1;
            }
            if ck > CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        self.finish_tail(r, ck, rem_syms, r_out, ck_out, data, chunk, patches, syms)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn finish_tail(
        &self,
        mut r: Reg,
        mut ck: usize,
        mut rem_syms: usize,
        r_out: &mut Reg,
        ck_out: &mut usize,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        syms: &mut SymBuf,
    ) -> Result<bool, ErrorKind> {
        let eob = self.eob;
        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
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

        while rem_syms >= 3 {
            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = ck & CHUNK_MASK;
                chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
            if ck > CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
            if ck > CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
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
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        } else if (e & BAD) != 0 {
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
}
