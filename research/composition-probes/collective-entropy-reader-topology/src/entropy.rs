#![forbid(unsafe_code)]
//! Collective canonical Huffman entropy acquisition (`E0..E6`) and exact corpus census.
//!
//! All arms are 100% safe Rust (`#![forbid(unsafe_code)]`) and preserve exact libbzip2 / `mibz2`
//! symbol-for-symbol, bit-position, and malformed-input `ErrorKind` parity.

use crate::bits_local::Reg;
use mibz2::block::{Item, Symbols, BLOCK_MAGIC, END_MAGIC, MAX_SYMS};
use mibz2::ErrorKind;

pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
pub const GROUP: usize = 50;

pub const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const ZERO_STREAK: u32 = 1 << 25;
const SYM256: u32 = 1 << 26;
const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;

const PRE_STEPS: usize = 3;
const BATCH_SYMS: usize = 3 * (PRE_STEPS + 1);
const SINGLE_STEPS: usize = 5;
const OV4_K1_STEPS: usize = 4;

const PAIR_GATE_SEL_SHIPPED: usize = 64;
const TRIPLE_GATE_SEL_SHIPPED: usize = 1024;
/// Per-table selector-count thresholds when `per_table_gate` is enabled.
const PAIR_GATE_PER_TABLE: u32 = 16;
const TRIPLE_GATE_PER_TABLE: u32 = 256;

const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

/// Compact byte-width symbol buffer (`u8` bytes + sparse `pos256` list, EOB implicit at `bytes.len()`).
#[derive(Default, Debug, Clone)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
}

impl SymBuf {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
    }

    /// Reconstruct exact `Vec<u16>` (including trailing `eob`) for differential parity verification.
    pub fn to_u16_with_eob(&self, eob: u16) -> Vec<u16> {
        let mut out: Vec<u16> = self.bytes.iter().map(|&b| u16::from(b)).collect();
        for &p in &self.pos256 {
            out[p as usize] = 256;
        }
        out.push(eob);
        out
    }
}

/// Compact block output for `E4`/`E6` (`u8 + pos256`).
pub struct CompactBlock {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub syms: SymBuf,
    pub eob: u16,
    pub max_len: usize,
}

#[allow(clippy::large_enum_variant)]
pub enum CompactItem {
    Block(CompactBlock),
    End(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntropyArm {
    /// Exact local safe baseline mirroring `src/block.rs` + `src/huff.rs`.
    E0Shipped,
    /// `E0` + `lut[0]` 1-bit `ZERO_STREAK` collective `lzcnt` decoding.
    E1ZStreak,
    /// `E0` + safe single-write `K=3` table builder + per-table `group_sel` gating.
    E2BuildGate,
    /// `E0` + cross-run persistent `Reg` + 1-refill tail + 4-step overlapped `K=1` + inline `SubLut`.
    E3TailOv4Sub,
    /// `E3` + direct `SymBuf` (`u8 + pos256`) output without `chunk` staging or `u16` widening.
    E4U8Direct,
    /// Full `Vec<u16>` composition (`E1 + E2 + E3`), drop-in compatible with `mibz2::block::Symbols`.
    E5FullU16,
    /// Full compact `SymBuf` composition (`E1 + E2 + E3 + E4`).
    E6FullU8,
}

impl EntropyArm {
    pub fn name(self) -> &'static str {
        match self {
            EntropyArm::E0Shipped => "E0_shipped",
            EntropyArm::E1ZStreak => "E1_zstreak",
            EntropyArm::E2BuildGate => "E2_build_gate",
            EntropyArm::E3TailOv4Sub => "E3_tail_ov4_sub",
            EntropyArm::E4U8Direct => "E4_u8_direct",
            EntropyArm::E5FullU16 => "E5_full_u16",
            EntropyArm::E6FullU8 => "E6_full_u8",
        }
    }

    pub const fn uses_u8_direct(self) -> bool {
        matches!(self, EntropyArm::E4U8Direct | EntropyArm::E6FullU8)
    }

    pub const fn flags(self) -> (bool, bool, bool, bool, bool, bool) {
        // (zstreak, single_write, per_table_gate, fast_tail, ov4_k1, inline_sub)
        match self {
            EntropyArm::E0Shipped => (false, false, false, false, false, false),
            EntropyArm::E1ZStreak => (true, false, false, false, false, false),
            EntropyArm::E2BuildGate => (false, true, true, false, false, false),
            EntropyArm::E3TailOv4Sub => (false, false, false, true, true, true),
            EntropyArm::E4U8Direct => (false, false, false, true, true, true),
            EntropyArm::E5FullU16 => (true, true, true, true, true, true),
            EntropyArm::E6FullU8 => (true, true, true, true, true, true),
        }
    }
}

/// Exact structural census over all blocks of a corpus (no timing distortion).
#[derive(Default, Debug, Clone)]
pub struct CensusStats {
    pub blocks: u64,
    pub runt_blocks: u64,
    pub total_syms: u64,
    pub total_runs: u64,
    pub run50_count: u64,
    pub tables_built: u64,
    pub tables_min_len_1: u64,
    pub cold_tables_k3_skipped: u64,
    pub cold_tables_k2_skipped: u64,
    pub total_lookups_e0: u64,
    pub zstreak_hits: u64,
    pub zstreak_syms: u64,
    pub zstreak_max_len: u64,
    pub zstreak_lookups_saved: u64,
    pub sublut_hits: u64,
    pub sym256_hits: u64,
    pub tail_syms: u64,
    pub lut_bit_mismatches: u64,
}

#[cold]
#[inline(always)]
fn cold() {}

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
    fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    fn push(&mut self, at: usize) {
        if let Some(slot) = self.pos.get_mut(self.len) {
            *slot = at as u16;
            self.len += 1;
        }
    }

    #[inline(never)]
    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {
        let base = syms.len();
        syms.extend(chunk.iter().map(|&b| u16::from(b)));
        for &p in &self.pos[..self.len] {
            syms[base + p as usize] = 256;
        }
        self.len = 0;
    }
}

pub struct Huff {
    pub lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    pub min_len: u32,
    multi: bool,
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
            alpha: 0,
            eob: 0,
        }
    }
}

impl Huff {
    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    fn build_canonical(&mut self, lens: &[u8]) -> (usize, usize) {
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
        (min_l, max_l)
    }

    /// Build root LUT + SubLut using either 2-pass shipped builder or safe single-write K=3 builder.
    pub fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        single_write: bool,
        zero_streak: bool,
    ) {
        let (min_l, max_l) = self.build_canonical(lens);
        let min_len = min_l as u32;
        self.multi = build_pairs && 2 * min_len <= LUT_BITS;
        if single_write && build_pairs && build_triples && 3 * min_len <= LUT_BITS {
            self.fill_lut_single_write_k3(min_len, max_l);
        } else {
            self.fill_lut_two_pass(min_len, max_l, build_pairs);
            if build_pairs && build_triples && 3 * min_len <= LUT_BITS {
                self.fill_triples(min_len);
            }
        }
        if zero_streak && min_len == 1 {
            if let Some(s0) = self.symbol(1, 0) {
                if s0 < 256 && s0 != self.eob {
                    // LUT index 0 means 10 consecutive 0 bits -> >= 10 copies of s0.
                    // `CNT_SH` is 0, so zero extra checks on the other 1,023 entries.
                    self.lut[0] = ZERO_STREAK | ((s0 as u32) << SYM1) | 1;
                }
            }
        }
    }

    /// Exact 100% safe single-write K=3 builder: every root LUT entry in `0..filled_to`
    /// is written once, and template-cloned across identical-length first symbols once.
    fn fill_lut_single_write_k3(&mut self, min_len: u32, max_l: usize) {
        let alpha = self.alpha;
        let eob = self.eob;
        let max_pair_l1 = LUT_BITS.saturating_sub(min_len);
        let max_triple_l1 = LUT_BITS.saturating_sub(2 * min_len);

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
            let tripleable = zn <= max_triple_l1;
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
                let triple_base = (3u32 << CNT_SH) | (s1 << SYM1);
                let mut sub_pos = 0usize;
                for l2 in min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let span2 = 1usize << sh2;
                    let base2 = self.base[l2 as usize];
                    let can_t3 = tripleable && zn + l2 + min_len <= LUT_BITS;
                    let max_l3 = LUT_BITS - zn - l2;
                    let mut tpl2: Option<(usize, u32)> = None;

                    for p2 in lo2..=hi2 {
                        let start2 = off_p + ((p2 as usize) << sh2);
                        let idx2 = (p2 as i32) - base2;
                        let e2 = k1(
                            (0..alpha).contains(&idx2).then(|| self.perm[idx2 as usize]),
                            l2,
                        );
                        if (e2 >> CNT_SH) == 0 {
                            self.lut[start2..start2 + span2].fill(e);
                            sub_pos = ((p2 as usize) + 1) << sh2;
                            continue;
                        }
                        let s2 = (e2 >> SYM1) & 0xff;
                        let ep = pair_base | (s2 << SYM2) | (zn + l2);
                        if !can_t3 {
                            self.lut[start2..start2 + span2].fill(ep);
                            sub_pos = ((p2 as usize) + 1) << sh2;
                            continue;
                        }
                        if let Some((off2_0, s2_0)) = tpl2 {
                            let delta2 = s2.wrapping_sub(s2_0) << SYM2;
                            let (left, right) = self.lut.split_at_mut(start2);
                            for (dst, &src) in
                                right[..span2].iter_mut().zip(&left[off2_0..off2_0 + span2])
                            {
                                *dst = src.wrapping_add(delta2);
                            }
                            sub_pos = ((p2 as usize) + 1) << sh2;
                            continue;
                        }
                        let t3_base = triple_base | (s2 << SYM2);
                        let mut sub3_pos = 0usize;
                        for l3 in min_len..=max_l3 {
                            let (lo3, hi3) = zn_ranges[l3 as usize];
                            if lo3 > hi3 {
                                continue;
                            }
                            let sh3 = (max_l3 - l3) as usize;
                            let base3 = self.base[l3 as usize];
                            let tot = zn + l2 + l3;
                            for p3 in lo3..=hi3 {
                                let idx3 = (p3 as i32) - base3;
                                let e3 = k1(
                                    (0..alpha).contains(&idx3).then(|| self.perm[idx3 as usize]),
                                    l3,
                                );
                                let et = if (e3 >> CNT_SH) != 0 {
                                    t3_base | (((e3 >> SYM1) & 0xff) << SYM3) | tot
                                } else {
                                    ep
                                };
                                let st3 = start2 + ((p3 as usize) << sh3);
                                self.lut[st3..st3 + (1usize << sh3)].fill(et);
                                sub3_pos = ((p3 as usize) + 1) << sh3;
                            }
                        }
                        self.lut[start2 + sub3_pos..start2 + span2].fill(ep);
                        tpl2 = Some((start2, s2));
                        sub_pos = ((p2 as usize) + 1) << sh2;
                    }
                }
                self.lut[off_p + sub_pos..off_p + span].fill(e);
                tpl = Some((off_p, s1));
            }
        }

        self.fill_sublut(filled_to, a, min_len, max_l);
    }

    fn fill_triples(&mut self, min_len: u32) {
        let max_l1 = LUT_BITS - 2 * min_len;
        let mask = LUT_LEN - 1;
        let mut a = 0i64;
        for zn in min_len..=max_l1 {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            let lo = a;
            a = 2 * a.max(hi + 1);
            if lo > hi {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let u_lim = 1usize << sh;
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo..=hi {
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

    fn fill_lut_two_pass(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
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
        self.fill_sublut(filled_to, a, min_len, max_l);
    }

    fn fill_sublut(&mut self, filled_to: usize, a: i64, min_len: u32, max_l: usize) {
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
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        } else if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        } else if (e & ZERO_STREAK) != 0 {
            r.skip_short(1);
            return (Ok(((e >> SYM1) & 0xff) as u16), r);
        }
        let s = self.decode_slow(&mut r, data);
        r.refill(data);
        (s, r)
    }

    #[cold]
    fn decode_slow(&self, r: &mut Reg, data: &[u8]) -> Result<u16, ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = r.peek(data, zn) as i32;
        }
        r.skip(zn);
        self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode)
    }

    /// Decode `target` symbols (`u16` output through `chunk`) with compile-time mechanism flags.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn decode_run_u16<
        const ZSTREAK: bool,
        const FAST_TAIL: bool,
        const OV4_K1: bool,
        const INLINE_SUB: bool,
    >(
        &self,
        r_in: Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut Vec<u16>,
        target: usize,
    ) -> (Result<bool, ErrorKind>, Reg) {
        // Keep `Reg` unpacked in local value so LLVM holds (pos, buf, live) in GPRs.
        let mut r = r_in;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow_u16 {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
                    patches.push($at);
                    $place = 0;
                } else if INLINE_SUB && ($e & SUB_PTR) != 0 {
                    if r.live < 20 {
                        r.refill(data);
                    }
                    let sub_off = ($e & 0xffff) as usize;
                    let d_w = ($e >> 16) & 15;
                    let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
                    let se = self.sub_lut[sub_off + idx];
                    if se != SUB_BAD_U16 {
                        r.skip_short((se & 31) as u32);
                        r.refill(data);
                        let s = se >> 6;
                        if s == eob {
                            patches.flush(&chunk[..$at], syms);
                            syms.push(s);
                            *ck_out = 0;
                            return (Ok(true), r);
                        }
                        if s > 255 {
                            patches.push($at);
                        }
                        $place = s as u8;
                    } else {
                        let (s, after) = self.decode_entry_slow($e, r, data);
                        r = after;
                        let s = match s {
                            Ok(s) => s,
                            Err(err) => return (Err(err), r),
                        };
                        if s == eob {
                            patches.flush(&chunk[..$at], syms);
                            syms.push(s);
                            *ck_out = 0;
                            return (Ok(true), r);
                        }
                        if s > 255 {
                            patches.push($at);
                        }
                        $place = s as u8;
                    }
                } else {
                    let (s, after) = self.decode_entry_slow($e, r, data);
                    r = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    };
                    if s == eob {
                        patches.flush(&chunk[..$at], syms);
                        syms.push(s);
                        *ck_out = 0;
                        return (Ok(true), r);
                    }
                    if s > 255 {
                        patches.push($at);
                    }
                    $place = s as u8;
                }
            }};
        }

        if !FAST_TAIL || r.live < 46 {
            r.refill(data);
        }

        if self.multi {
            while rem_syms >= BATCH_SYMS {
                let stop_ck = (ck + (rem_syms - BATCH_SYMS)).min(CHUNK_STOP);
                let before_ck = ck;
                let mut zstreak_hit = false;
                while ck <= stop_ck {
                    let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    macro_rules! step_m {
                        ($refill:expr) => {{
                            let e = self.lut[r.peek_live(LUT_BITS) as usize];
                            if $refill {
                                r.refill(data);
                            }
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                r.skip_short_shl_low4(e);
                                let idx = bk & 15;
                                batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                                bk += c;
                            } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                                cold();
                                ck += bk;
                                let s0 = ((e >> SYM1) & 0xff) as u8;
                                let mut run_rem = rem_syms - (ck - before_ck);
                                loop {
                                    let k = r.buf.leading_zeros().min(r.live).min(run_rem as u32)
                                        as usize;
                                    if k == 0 {
                                        break;
                                    }
                                    r.skip(k as u32);
                                    if ck + k > CHUNK_STOP {
                                        patches.flush(&chunk[..ck], syms);
                                        rem_syms -= ck - before_ck;
                                        let fill_n = k;
                                        chunk[..fill_n].fill(s0);
                                        ck = fill_n;
                                        rem_syms -= fill_n;
                                        zstreak_hit = true;
                                        if r.live < 46 {
                                            r.refill(data);
                                        }
                                        break;
                                    }
                                    chunk[ck..ck + k].fill(s0);
                                    ck += k;
                                    run_rem -= k;
                                    if r.live == 0 && run_rem > 0 {
                                        r.refill(data);
                                    } else {
                                        if r.live < 46 {
                                            r.refill(data);
                                        }
                                        break;
                                    }
                                }
                                break;
                            } else {
                                cold();
                                slow_u16!(e, ck + bk, batch[bk & 15]);
                                bk += 1;
                            }
                        }};
                    }
                    step_m!(false);
                    step_m!(false);
                    step_m!(false);
                    step_m!(true);
                    ck += bk;
                    if zstreak_hit {
                        break;
                    }
                }
                if !zstreak_hit {
                    rem_syms -= ck - before_ck;
                }
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        } else if OV4_K1 {
            // 4-step overlapped refill for !self.multi (K=1 tables: records/random)
            while rem_syms >= OV4_K1_STEPS {
                let stop_ck = (ck + (rem_syms - OV4_K1_STEPS)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let batch: &mut [u8; 8] = (&mut chunk[ck..ck + 8]).try_into().unwrap();
                    let mut bk = 0usize;
                    macro_rules! step_k1 {
                        ($refill:expr) => {{
                            let e = self.lut[r.peek_live(LUT_BITS) as usize];
                            if $refill {
                                r.refill(data);
                            }
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                r.skip_short_shl_low4(e);
                                batch[bk & 7] = (e >> SYM1) as u8;
                                bk += 1;
                            } else {
                                cold();
                                slow_u16!(e, ck + bk, batch[bk & 7]);
                                bk += 1;
                            }
                        }};
                    }
                    step_k1!(false);
                    step_k1!(false);
                    step_k1!(false);
                    step_k1!(true);
                    ck += bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        } else {
            // Shipped 5-step non-overlapped refill for !self.multi
            while rem_syms >= SINGLE_STEPS {
                let stop_ck = (ck + (rem_syms - SINGLE_STEPS)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let batch: &mut [u8; 8] = (&mut chunk[ck..ck + 8]).try_into().unwrap();
                    let mut bk = 0usize;
                    macro_rules! step_s {
                        () => {{
                            let e = self.lut[r.peek_live(LUT_BITS) as usize];
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                r.skip_short_shl_low4(e);
                                batch[bk & 7] = (e >> SYM1) as u8;
                                bk += 1;
                            } else {
                                cold();
                                slow_u16!(e, ck + bk, batch[bk & 7]);
                                bk += 1;
                            }
                        }};
                    }
                    step_s!();
                    step_s!();
                    step_s!();
                    step_s!();
                    step_s!();
                    r.refill(data);
                    ck += bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        }

        // Tail: 1-refill fast tail (`FAST_TAIL`) vs shipped per-step `if r.live < 10`.
        if FAST_TAIL {
            if rem_syms >= 3 {
                if r.live < 40 {
                    r.refill(data);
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
                    } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                        let s0 = ((e >> SYM1) & 0xff) as u8;
                        let k = r.buf.leading_zeros().min(r.live).min(rem_syms as u32) as usize;
                        r.skip(k as u32);
                        let idx = ck & CHUNK_MASK;
                        chunk[idx..idx + k].fill(s0);
                        ck += k;
                        rem_syms -= k;
                    } else {
                        slow_u16!(e, ck, chunk[ck & CHUNK_MASK]);
                        ck += 1;
                        rem_syms -= 1;
                    }
                }
            }
        } else {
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
                } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                    let s0 = ((e >> SYM1) & 0xff) as u8;
                    let k = r.buf.leading_zeros().min(r.live).min(rem_syms as u32) as usize;
                    r.skip(k as u32);
                    let idx = ck & CHUNK_MASK;
                    chunk[idx..idx + k].fill(s0);
                    ck += k;
                    rem_syms -= k;
                } else {
                    slow_u16!(e, ck, chunk[ck & CHUNK_MASK]);
                    ck += 1;
                    rem_syms -= 1;
                }
            }
        }

        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                r.skip_short(1);
                chunk[ck & CHUNK_MASK] = ((e >> SYM1) & 0xff) as u8;
            } else {
                slow_u16!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        (Ok(false), r)
    }

    /// Direct safe `SymBuf` (`u8 + pos256`) decoder for `E4`/`E6` — zero `chunk` staging and zero
    /// `u8 -> u16` widening. `out` must have pre-allocated `len >= *out_pos + target + 16`.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn decode_run_u8_direct<const ZSTREAK: bool>(
        &self,
        r_in: Reg,
        data: &[u8],
        out: &mut [u8],
        pos256: &mut Vec<u32>,
        out_pos: &mut usize,
        target: usize,
    ) -> (Result<bool, ErrorKind>, Reg) {
        let mut r = r_in;
        let mut op = *out_pos;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow_u8 {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
                    pos256.push($at as u32);
                    $place = 255;
                } else if ($e & SUB_PTR) != 0 {
                    if r.live < 20 {
                        r.refill(data);
                    }
                    let sub_off = ($e & 0xffff) as usize;
                    let d_w = ($e >> 16) & 15;
                    let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
                    let se = self.sub_lut[sub_off + idx];
                    if se != SUB_BAD_U16 {
                        r.skip_short((se & 31) as u32);
                        r.refill(data);
                        let s = se >> 6;
                        if s == eob {
                            *out_pos = $at;
                            return (Ok(true), r);
                        }
                        if s > 255 {
                            pos256.push($at as u32);
                            $place = 255;
                        } else {
                            $place = s as u8;
                        }
                    } else {
                        let (s, after) = self.decode_entry_slow($e, r, data);
                        r = after;
                        let s = match s {
                            Ok(s) => s,
                            Err(err) => return (Err(err), r),
                        };
                        if s == eob {
                            *out_pos = $at;
                            return (Ok(true), r);
                        }
                        if s > 255 {
                            pos256.push($at as u32);
                            $place = 255;
                        } else {
                            $place = s as u8;
                        }
                    }
                } else {
                    let (s, after) = self.decode_entry_slow($e, r, data);
                    r = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    };
                    if s == eob {
                        *out_pos = $at;
                        return (Ok(true), r);
                    }
                    if s > 255 {
                        pos256.push($at as u32);
                        $place = 255;
                    } else {
                        $place = s as u8;
                    }
                }
            }};
        }

        if r.live < 46 {
            r.refill(data);
        }

        if self.multi {
            let end_fast = op + rem_syms.saturating_sub(BATCH_SYMS);
            let start_op = op;
            while op <= end_fast && rem_syms >= BATCH_SYMS {
                let batch: &mut [u8; 20] = (&mut out[op..op + 20]).try_into().unwrap();
                let mut bk = 0usize;
                macro_rules! step_u8m {
                    ($refill:expr) => {{
                        let e = self.lut[r.peek_live(LUT_BITS) as usize];
                        if $refill {
                            r.refill(data);
                        }
                        let c = (e >> CNT_SH) as usize;
                        if c != 0 {
                            r.skip_short_shl_low4(e);
                            let idx = bk & 15;
                            batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                            bk += c;
                        } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                            cold();
                            op += bk;
                            let s0 = ((e >> SYM1) & 0xff) as u8;
                            let mut run_rem = target - (op - start_op);
                            loop {
                                let k =
                                    r.buf.leading_zeros().min(r.live).min(run_rem as u32) as usize;
                                if k == 0 {
                                    break;
                                }
                                r.skip(k as u32);
                                out[op..op + k].fill(s0);
                                op += k;
                                run_rem -= k;
                                if r.live == 0 && run_rem > 0 {
                                    r.refill(data);
                                } else {
                                    if r.live < 46 {
                                        r.refill(data);
                                    }
                                    break;
                                }
                            }
                            break;
                        } else {
                            cold();
                            slow_u8!(e, op + bk, batch[bk & 15]);
                            bk += 1;
                        }
                    }};
                }
                step_u8m!(false);
                step_u8m!(false);
                step_u8m!(false);
                step_u8m!(true);
                op += bk;
            }
            rem_syms = target - (op - start_op);
        } else {
            let end_fast = op + rem_syms.saturating_sub(OV4_K1_STEPS);
            let start_op = op;
            while op <= end_fast && rem_syms >= OV4_K1_STEPS {
                let batch: &mut [u8; 8] = (&mut out[op..op + 8]).try_into().unwrap();
                let mut bk = 0usize;
                macro_rules! step_u8k1 {
                    ($refill:expr) => {{
                        let e = self.lut[r.peek_live(LUT_BITS) as usize];
                        if $refill {
                            r.refill(data);
                        }
                        let c = (e >> CNT_SH) as usize;
                        if c != 0 {
                            r.skip_short_shl_low4(e);
                            batch[bk & 7] = (e >> SYM1) as u8;
                            bk += 1;
                        } else {
                            cold();
                            slow_u8!(e, op + bk, batch[bk & 7]);
                            bk += 1;
                        }
                    }};
                }
                step_u8k1!(false);
                step_u8k1!(false);
                step_u8k1!(false);
                step_u8k1!(true);
                op += bk;
            }
            rem_syms = target - (op - start_op);
        }

        if rem_syms >= 3 {
            if r.live < 40 {
                r.refill(data);
            }
            while rem_syms >= 3 {
                if r.live < LUT_BITS {
                    r.refill(data);
                }
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    out[op..op + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    op += c;
                    rem_syms -= c;
                } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                    let s0 = ((e >> SYM1) & 0xff) as u8;
                    let k = r.buf.leading_zeros().min(r.live).min(rem_syms as u32) as usize;
                    r.skip(k as u32);
                    out[op..op + k].fill(s0);
                    op += k;
                    rem_syms -= k;
                } else {
                    slow_u8!(e, op, out[op]);
                    op += 1;
                    rem_syms -= 1;
                }
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                out[op] = s;
            } else if ZSTREAK && (e & ZERO_STREAK) != 0 {
                r.skip_short(1);
                out[op] = ((e >> SYM1) & 0xff) as u8;
            } else {
                slow_u8!(e, op, out[op]);
            }
            op += 1;
            rem_syms -= 1;
        }
        *out_pos = op;
        (Ok(false), r)
    }
}

pub struct LocalScanScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
}

impl Default for LocalScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

#[inline(always)]
fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8, [u32; MAX_GROUPS]), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    let mut group_sel = [0u32; MAX_GROUPS];

    if n_sel <= MAX_SELECTORS && r.pos.saturating_add(n_sel + 8) <= data_len {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        let mut g = mtf_take(&mut mtf, j);
        let mut run = 1usize;
        let mut rem = n_sel - 1;
        while rem > 0 {
            if r.live < 8 {
                r.refill(data);
            }
            let k = r.buf.leading_zeros().min(r.live).min(rem as u32);
            r.skip_short(k);
            run += k as usize;
            rem -= k as usize;
            if rem == 0 || r.live < 8 {
                continue;
            }
            let j = (!r.buf).leading_zeros() as usize;
            if j >= n_groups {
                r.skip_short(n_groups as u32);
                return Err(ErrorKind::BadSelector);
            }
            r.skip_short((j + 1) as u32);
            rem -= 1;
            runs[n_runs] = (g, run as u16);
            n_runs += 1;
            used |= 1u8 << g;
            group_sel[g as usize] += run as u32;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        group_sel[g as usize] += run as u32;
        return Ok((n_runs, used, group_sel));
    }

    let mut cur: Option<(u8, usize)> = None;
    for i in 0..n_sel {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;
            group_sel[v as usize] += 1;
            cur = match cur {
                Some((g, n)) if g == v => Some((g, n + 1)),
                Some((g, n)) => {
                    runs[n_runs] = (g, n as u16);
                    n_runs += 1;
                    Some((v, 1))
                }
                None => Some((v, 1)),
            };
        }
        if r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
    }
    if let Some((g, n)) = cur {
        runs[n_runs] = (g, n as u16);
        n_runs += 1;
    }
    Ok((n_runs, used, group_sel))
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct MultiDelta {
    bits: u8,
    count: u8,
    min_off: i8,
    max_off: i8,
    net: i8,
    offs: [i8; 8],
}

const fn build_delta_lut() -> [MultiDelta; 256] {
    let mut lut = [MultiDelta {
        bits: 0,
        count: 0,
        min_off: 0,
        max_off: 0,
        net: 0,
        offs: [0; 8],
    }; 256];
    let mut p = 0usize;
    while p < 256 {
        let mut e = lut[p];
        let mut bit = 0usize;
        let mut off = 0i8;
        while e.count < 8 {
            let (mut b, mut o, mut lo, mut hi) = (bit, off, e.min_off, e.max_off);
            let mut ended = false;
            while b < 8 {
                let first = (p >> (7 - b)) & 1;
                b += 1;
                if first == 0 {
                    ended = true;
                    break;
                }
                if b == 8 {
                    break;
                }
                let second = (p >> (7 - b)) & 1;
                b += 1;
                o += if second == 1 { -1 } else { 1 };
                if o < lo {
                    lo = o;
                }
                if o > hi {
                    hi = o;
                }
            }
            if !ended {
                break;
            }
            e.offs[e.count as usize] = o;
            e.count += 1;
            e.bits = b as u8;
            e.min_off = lo;
            e.max_off = hi;
            e.net = o;
            bit = b;
            off = o;
        }
        lut[p] = e;
        p += 1;
    }
    lut
}

static DELTA_LUT: [MultiDelta; 256] = build_delta_lut();

#[inline(always)]
fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let data_len = data.len();
    let alpha = lens.len();
    let mut curr = r.bits(data, 5) as i32;
    let mut i = 0usize;
    while i < alpha {
        if r.live < 8 {
            r.refill(data);
        }
        if i + 8 <= alpha && r.pos <= data_len {
            let e = &DELTA_LUT[(r.buf >> 56) as usize];
            if e.count != 0 && curr + e.min_off as i32 >= 1 && curr + e.max_off as i32 <= 20 {
                let base = curr as u8;
                for (d, &o) in lens[i..i + 8].iter_mut().zip(&e.offs) {
                    *d = base.wrapping_add(o as u8);
                }
                curr += e.net as i32;
                r.skip_short(e.bits as u32);
                i += e.count as usize;
                continue;
            }
        }
        if (r.buf >> 63) == 0 && (1..=20).contains(&curr) {
            r.skip_short(1);
            lens[i] = curr as u8;
            i += 1;
            continue;
        }
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if !r.bit(data) {
                break;
            }
            if r.bit(data) {
                curr -= 1;
            } else {
                curr += 1;
            }
            if r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        lens[i] = curr as u8;
        i += 1;
    }
    Ok(())
}

/// Read one item (block or stream end) into `Vec<u16>` using the chosen `EntropyArm` (`E0..E3, E5`).
/// Returns `(Result<Item, (ErrorKind, Vec<u16>)>, Reg)` so callers check `r.overran(data)` and `r.bit_pos()`.
pub fn read_item_u16(
    data: &[u8],
    bit: u64,
    level: u32,
    mut syms: Vec<u16>,
    scratch: &mut LocalScanScratch,
    arm: EntropyArm,
) -> (Result<Item, (ErrorKind, Vec<u16>)>, Reg) {
    let mut r = Reg::at(data, bit);
    macro_rules! fail {
        ($k:expr) => {
            return (Err(($k, syms)), r)
        };
    }

    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if magic == END_MAGIC {
        let crc = r.bits(data, 32);
        return (Ok(Item::End(crc)), r);
    }
    if magic != BLOCK_MAGIC {
        fail!(ErrorKind::BadBlockMagic);
    }
    let crc = r.bits(data, 32);
    if r.bit(data) {
        fail!(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        fail!(ErrorKind::BadOrigPtr);
    }

    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        fail!(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        fail!(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        fail!(ErrorKind::BadSelectors);
    }

    let (n_runs, used_groups, group_sel) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => fail!(k),
        };

    let (zstreak, single_write, per_table_gate, fast_tail, ov4_k1, inline_sub) = arm.flags();
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            fail!(k);
        }
        if (used_groups >> g) & 1 != 0 {
            let (bp, bt) = if per_table_gate {
                (
                    group_sel[g] >= PAIR_GATE_PER_TABLE,
                    group_sel[g] >= TRIPLE_GATE_PER_TABLE,
                )
            } else {
                (
                    n_sel >= PAIR_GATE_SEL_SHIPPED,
                    n_sel >= TRIPLE_GATE_SEL_SHIPPED,
                )
            };
            scratch.tables[g].build_into(&lens[..alpha], bp, bt, single_write, zstreak);
        }
    }

    let eob = (alpha - 1) as u16;
    if syms.capacity() < MAX_SYMS {
        syms.clear();
        syms.reserve(MAX_SYMS);
    } else {
        syms.clear();
    }

    let (res, r_after) = decode_runs_u16_dispatch(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
        zstreak,
        fast_tail,
        ov4_k1,
        inline_sub,
    );
    r = r_after;
    if let Err(err) = res {
        fail!(err);
    }
    (
        Ok(Item::Block(Symbols {
            crc,
            orig_ptr,
            seq_to_unseq,
            syms,
            eob,
            max_len,
        })),
        r,
    )
}

#[allow(clippy::too_many_arguments)]
fn decode_runs_u16_dispatch(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut Vec<u16>,
    zstreak: bool,
    fast_tail: bool,
    ov4_k1: bool,
    inline_sub: bool,
) -> (Result<(), ErrorKind>, Reg) {
    match (zstreak, fast_tail, ov4_k1, inline_sub) {
        (false, false, false, false) => {
            decode_runs_u16_inner::<false, false, false, false>(tables, runs, r, data, chunk, patches, syms)
        }
        (true, false, false, false) => {
            decode_runs_u16_inner::<true, false, false, false>(tables, runs, r, data, chunk, patches, syms)
        }
        (false, true, true, true) => {
            decode_runs_u16_inner::<false, true, true, true>(tables, runs, r, data, chunk, patches, syms)
        }
        (true, true, true, true) => {
            decode_runs_u16_inner::<true, true, true, true>(tables, runs, r, data, chunk, patches, syms)
        }
        _ => decode_runs_u16_inner::<false, false, false, false>(tables, runs, r, data, chunk, patches, syms),
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_runs_u16_inner<
    const ZSTREAK: bool,
    const FAST_TAIL: bool,
    const OV4_K1: bool,
    const INLINE_SUB: bool,
>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut Vec<u16>,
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
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let (res, r_next) = t.decode_run_u16::<ZSTREAK, FAST_TAIL, OV4_K1, INLINE_SUB>(
                r,
                data,
                chunk,
                patches,
                &mut ck,
                syms,
                take * GROUP,
            );
            r = r_next;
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

/// Read one item directly into compact `SymBuf` (`E4`/`E6`) without `chunk` staging or `u16` widening.
pub fn read_item_u8_direct(
    data: &[u8],
    bit: u64,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut LocalScanScratch,
    arm: EntropyArm,
) -> (Result<CompactItem, (ErrorKind, SymBuf)>, Reg) {
    let mut r = Reg::at(data, bit);
    macro_rules! fail {
        ($k:expr) => {
            return (Err(($k, syms)), r)
        };
    }

    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if magic == END_MAGIC {
        let crc = r.bits(data, 32);
        return (Ok(CompactItem::End(crc)), r);
    }
    if magic != BLOCK_MAGIC {
        fail!(ErrorKind::BadBlockMagic);
    }
    let crc = r.bits(data, 32);
    if r.bit(data) {
        fail!(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        fail!(ErrorKind::BadOrigPtr);
    }

    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        fail!(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        fail!(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        fail!(ErrorKind::BadSelectors);
    }

    let (n_runs, used_groups, group_sel) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => fail!(k),
        };

    let (zstreak, single_write, per_table_gate, _, _, _) = arm.flags();
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            fail!(k);
        }
        if (used_groups >> g) & 1 != 0 {
            let (bp, bt) = if per_table_gate {
                (
                    group_sel[g] >= PAIR_GATE_PER_TABLE,
                    group_sel[g] >= TRIPLE_GATE_PER_TABLE,
                )
            } else {
                (
                    n_sel >= PAIR_GATE_SEL_SHIPPED,
                    n_sel >= TRIPLE_GATE_SEL_SHIPPED,
                )
            };
            scratch.tables[g].build_into(&lens[..alpha], bp, bt, single_write, zstreak);
        }
    }

    let eob = (alpha - 1) as u16;
    let cap_need = n_sel.min(MAX_SELECTORS) * GROUP + 32;
    syms.pos256.clear();
    if syms.bytes.len() < cap_need {
        syms.bytes.resize(cap_need, 0);
    }

    let data_len = data.len();
    let mut out_pos = 0usize;
    let mut hit_eob = false;
    for &(g, n) in &scratch.runs[..n_runs] {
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
            let (res, r_next) = if zstreak {
                t.decode_run_u8_direct::<true>(
                    r,
                    data,
                    &mut syms.bytes,
                    &mut syms.pos256,
                    &mut out_pos,
                    take * GROUP,
                )
            } else {
                t.decode_run_u8_direct::<false>(
                    r,
                    data,
                    &mut syms.bytes,
                    &mut syms.pos256,
                    &mut out_pos,
                    take * GROUP,
                )
            };
            r = r_next;
            match res {
                Ok(true) => {
                    hit_eob = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => fail!(err),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                fail!(ErrorKind::Truncated);
            }
            rem -= take;
        }
        if hit_eob {
            break;
        }
    }
    if !hit_eob {
        fail!(ErrorKind::SelectorOverrun);
    }
    syms.bytes.truncate(out_pos);
    (
        Ok(CompactItem::Block(CompactBlock {
            crc,
            orig_ptr,
            seq_to_unseq,
            syms,
            eob,
            max_len,
        })),
        r,
    )
}

/// Exact structural census over an entire multi-stream `.bz2` slice (also verifies single-write
/// `K=3` LUT bit-identity against 2-pass `build_into` on 100% of built tables).
pub fn census_corpus(data: &[u8]) -> Result<CensusStats, String> {
    let mut stats = CensusStats::default();
    let mut bit = 0u64;
    let len_bytes = data.len();
    let mut scratch = LocalScanScratch::default();
    let mut h_ref = Huff::default();
    let mut h_sw = Huff::default();

    loop {
        let at = (bit / 8) as usize;
        if at >= len_bytes {
            break;
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(format!("bad stream header at byte {at}")),
        };
        bit += 32;
        loop {
            let mut r = Reg::at(data, bit);
            let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
            if magic == END_MAGIC {
                let _ = r.bits(data, 32);
                bit = r.bit_pos().div_ceil(8) * 8;
                break;
            }
            if magic != BLOCK_MAGIC {
                return Err(format!("bad block magic at bit {bit}"));
            }
            let _crc = r.bits(data, 32);
            let _rand = r.bit(data);
            let _orig_ptr = r.bits(data, 24);
            let in_use16 = r.bits(data, 16) as u16;
            let mut n_in_use = 0usize;
            for i in 0..16 {
                if in_use16 & (0x8000 >> i) != 0 {
                    let w = r.bits(data, 16) as u16;
                    n_in_use += w.count_ones() as usize;
                }
            }
            let alpha = n_in_use + 2;
            let n_groups = r.bits(data, 3) as usize;
            let n_sel = r.bits(data, 15) as usize;
            let (n_runs, used_groups, group_sel) =
                read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs)
                    .map_err(|e| format!("selectors err {e:?}"))?;

            stats.blocks += 1;
            if n_sel < PAIR_GATE_SEL_SHIPPED {
                stats.runt_blocks += 1;
            }
            stats.total_runs += n_runs as u64;
            for &(_, cnt) in &scratch.runs[..n_runs] {
                if cnt == 1 {
                    stats.run50_count += 1;
                }
            }

            let bp_ship = n_sel >= PAIR_GATE_SEL_SHIPPED;
            let bt_ship = n_sel >= TRIPLE_GATE_SEL_SHIPPED;
            let mut lens = [0u8; MAX_ALPHA];
            for g in 0..n_groups {
                read_lengths(&mut r, data, &mut lens[..alpha])
                    .map_err(|e| format!("lens err {e:?}"))?;
                if (used_groups >> g) & 1 != 0 {
                    stats.tables_built += 1;
                    h_ref.build_into(&lens[..alpha], bp_ship, bt_ship, false, false);
                    h_sw.build_into(&lens[..alpha], bp_ship, bt_ship, true, false);
                    if h_ref.lut != h_sw.lut {
                        stats.lut_bit_mismatches += 1;
                    }
                    if h_ref.min_len == 1 {
                        stats.tables_min_len_1 += 1;
                    }
                    if bt_ship && group_sel[g] < TRIPLE_GATE_PER_TABLE {
                        stats.cold_tables_k3_skipped += 1;
                    }
                    if bp_ship && group_sel[g] < PAIR_GATE_PER_TABLE {
                        stats.cold_tables_k2_skipped += 1;
                    }
                    scratch.tables[g].build_into(&lens[..alpha], bp_ship, bt_ship, true, true);
                }
            }

            let eob = (alpha - 1) as u16;
            let mut hit_eob = false;
            for &(g, n) in &scratch.runs[..n_runs] {
                let t = &scratch.tables[g as usize];
                let mut rem = (n as usize) * GROUP;
                while rem > 0 {
                    if r.live < LUT_BITS {
                        r.refill(data);
                    }
                    if rem < BATCH_SYMS && t.multi {
                        // count tail symbols accurately on transition
                    }
                    let e = t.lut[r.peek_live(LUT_BITS) as usize];
                    let c = (e >> CNT_SH) as usize;
                    if c != 0 && rem >= c {
                        stats.total_lookups_e0 += 1;
                        if rem < BATCH_SYMS {
                            stats.tail_syms += c as u64;
                        }
                        r.skip_short_shl_low4(e);
                        stats.total_syms += c as u64;
                        rem -= c;
                    } else if c != 0 {
                        // rem < c (only when rem == 1 or 2)
                        stats.total_lookups_e0 += 1;
                        stats.tail_syms += 1;
                        let s = (e >> SYM1) as u8;
                        r.skip_short(t.sym_len[s as usize] as u32);
                        stats.total_syms += 1;
                        rem -= 1;
                    } else if (e & ZERO_STREAK) != 0 {
                        if r.live < 46 {
                            r.refill(data);
                        }
                        let mut k_total = 0usize;
                        loop {
                            let k = r.buf.leading_zeros().min(r.live).min(rem as u32) as usize;
                            if k == 0 {
                                break;
                            }
                            r.skip(k as u32);
                            k_total += k;
                            rem -= k;
                            if r.live == 0 && rem > 0 {
                                r.refill(data);
                            } else {
                                break;
                            }
                        }
                        stats.zstreak_hits += 1;
                        stats.zstreak_syms += k_total as u64;
                        if k_total as u64 > stats.zstreak_max_len {
                            stats.zstreak_max_len = k_total as u64;
                        }
                        // Shipped K=3 would take ceil(k_total / 3) lookups for those zero bits
                        let e0_lkps = k_total.div_ceil(3) as u64;
                        stats.total_lookups_e0 += e0_lkps;
                        stats.zstreak_lookups_saved += e0_lkps.saturating_sub(1);
                        stats.total_syms += k_total as u64;
                    } else {
                        stats.total_lookups_e0 += 1;
                        if (e & SUB_PTR) != 0 {
                            stats.sublut_hits += 1;
                        } else if (e & SYM256) != 0 {
                            stats.sym256_hits += 1;
                        }
                        let (s, after) = t.decode_entry_slow(e, r, data);
                        r = after;
                        let s = s.map_err(|er| format!("decode err {er:?} at bit {}", r.bit_pos()))?;
                        stats.total_syms += 1;
                        if s == eob {
                            hit_eob = true;
                            break;
                        }
                        rem -= 1;
                    }
                }
                if hit_eob {
                    break;
                }
            }
            if !hit_eob {
                return Err(format!("missing EOB on block {}", stats.blocks));
            }
            bit = r.bit_pos();
            let _ = level;
        }
    }
    Ok(stats)
}
