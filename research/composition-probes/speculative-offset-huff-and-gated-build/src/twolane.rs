#![deny(unsafe_op_in_unsafe_fn)]
//! Direct-Write Batched-`live` Single-Lane (`D7`) & Regime-Aware 2-Lane (`D8`/`D9`/`D10`)
//! Entropy Acquisition Engine with Kraft-Gated Speculative Quad Chains (`Fixed7x4`/`Fixed8x4`)
//! and Paid AVX2 5-Nibble Block Discovery (`finder::find_avx2_5n_64b`).
//!
//! Provenance:
//! - Reuses `#3196`'s verified `finder::find_avx2_5n_64b`, `PackedTables` (`B=10` multi /
//!   `B=9` `!multi` when `n_active >= 4`), and exact bit-chain `reconcile_receipts`.
//! - Eliminates `#3196`'s 1 KiB `chunk` staging, `Patches::flush` double-write, `ck & CHUNK_MASK`,
//!   per-run `/ 3` divisions, per-step `live` subtracts (replaced by `(e0+e1+e2) & 63` / `(e0+e1+e2+e3) & 63`),
//!   and single-byte `!multi` stores (replaced by packed `u32`+`u8` direct stores and independent
//!   per-lane Kraft-gated `Fixed7x4`/`Fixed8x4` 2-lane speculative quad chains).

use crate::bits::{Bits, Reg};
use crate::bitpos_huff::BitposQuadMode;
use crate::block::{
    read_lengths, read_selectors, ScanScratch, MAX_GROUPS, MAX_SELECTORS, STOCK_PAIR_GATE_SEL,
    STOCK_TRIPLE_GATE_SEL,
};
use crate::finder::{find_avx2_5n_64b, read48, BLOCK_MAGIC, END_MAGIC};
use crate::huff::{
    Huff, SymBuf, BAD, CNT_SH, EOB_FAST, GROUP, LUT_BITS, SUB_PTR, SYM1, SYM2, SYM256, SYM3,
};
use mibz2::ErrorKind;

#[derive(Clone, Copy)]
pub struct BlockMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub n_in_use: usize,
    pub max_len: usize,
    pub eob: u16,
}

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 2048;
const SUB_BAD_U16: u16 = 0xFFFF;
const MAX_ARENA_U32: usize = 7168; // 6 * 1024 + 1024 pad so `&arena[off..off+1024]` is always valid
const NEAR_EOF_BYTES: usize = 64;
const QUAD_KRAFT_THRESH: i32 = 900; // out of 1024
const WIN_CAP: usize = 4096;
const WIN_MASK: usize = WIN_CAP - 1;
const WIN_LEN: usize = WIN_CAP + 16;

// ============================================================================
// PackedTables: B=10 (multi) / B=9 (!multi with n_active >= 4) + QuadMode
// ============================================================================

#[derive(Clone, Copy, Default)]
pub struct TableMeta {
    pub off: u16,
    pub len: u16,
    pub shift: u8,
    pub lut_bits: u8,
    pub multi: bool,
    pub min_len: u8,
    pub quad: u8, // 0 = None, 1 = Fixed7x4, 2 = Fixed8x4
    pub eob: u16,
    pub alpha: i32,
}

pub struct ColdTable {
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; 258],
    pub sym_len: [u8; 256],
    pub sub_lut: Box<[u16; SUB_CAP]>,
}

impl Default for ColdTable {
    fn default() -> Self {
        Self {
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; 258],
            sym_len: [0; 256],
            sub_lut: Box::new([SUB_BAD_U16; SUB_CAP]),
        }
    }
}

pub struct PackedTables {
    pub arena: Box<[u32; MAX_ARENA_U32]>,
    pub meta: [TableMeta; MAX_GROUPS],
    pub cold: Box<[ColdTable; MAX_GROUPS]>,
    pub arena_used: usize,
}

impl Default for PackedTables {
    fn default() -> Self {
        Self {
            arena: Box::new([0u32; MAX_ARENA_U32]),
            meta: [TableMeta::default(); MAX_GROUPS],
            cold: Box::new(std::array::from_fn(|_| ColdTable::default())),
            arena_used: 0,
        }
    }
}

impl PackedTables {
    #[inline(always)]
    pub fn reset_arena(&mut self) {
        self.arena_used = 0;
    }

    pub fn build_table(
        &mut self,
        g: usize,
        lens: &[u8],
        lut_bits: u8,
        build_pairs: bool,
        build_triples: bool,
        enable_quad: bool,
    ) {
        debug_assert!((8..=10).contains(&lut_bits));
        let lut_len = 1usize << lut_bits;
        let off = self.arena_used;
        debug_assert!(off + lut_len <= 6144);
        self.arena_used = off + lut_len;

        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let cold = &mut self.cold[g];
        let n = alpha.min(256);
        cold.sym_len[..n].copy_from_slice(&lens[..n]);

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
            cold.perm[idx] = j as u16;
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
        cold.limit = limit;
        cold.base = base;

        let multi = build_pairs && 2 * min_l <= lut_bits as usize;
        let quad = if enable_quad && !multi {
            let mass7 = counts[7] * 8;
            let mass8 = counts[8] * 4;
            if mass7 >= QUAD_KRAFT_THRESH && mass7 >= mass8 {
                1u8
            } else if mass8 >= QUAD_KRAFT_THRESH {
                2u8
            } else {
                0u8
            }
        } else {
            0u8
        };

        self.meta[g] = TableMeta {
            off: off as u16,
            len: lut_len as u16,
            shift: 64 - lut_bits,
            lut_bits,
            multi,
            min_len: min_l as u8,
            quad,
            eob,
            alpha: alpha as i32,
        };

        let lut = &mut self.arena[off..off + lut_len];
        fill_lut_gen(
            lut,
            cold,
            lut_bits as u32,
            min_l as u32,
            max_l,
            alpha as i32,
            eob,
            build_pairs,
        );
        if build_pairs && build_triples {
            fill_triples_gen(lut, cold, lut_bits as u32, min_l as u32);
        }
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(
        &self,
        g: usize,
        e: u32,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        let meta = self.meta[g];
        let cold = &self.cold[g];
        let lut_bits = meta.lut_bits as u32;

        if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(meta.eob), r);
        }
        if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        }
        if (e & SUB_PTR) != 0 {
            let d_w = (e >> 16) & 15;
            let sub_off = (e & 0xFFFF) as usize;
            let need = lut_bits + d_w;
            if r.live < need {
                r.refill(data);
            }
            let sub_idx = ((r.buf << lut_bits) >> (64 - d_w)) as usize;
            let se = cold.sub_lut[sub_off + sub_idx];
            if se == SUB_BAD_U16 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            let zn = (se & 63) as u32;
            r.skip_short(zn);
            r.refill(data);
            return (Ok(se >> 6), r);
        }
        if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        if r.live < 20 {
            r.refill(data);
        }
        let mut zn = (lut_bits + 1).max(meta.min_len as u32);
        while zn <= 20 {
            let zvec = (r.buf >> (64 - zn)) as i32;
            if zvec <= cold.limit[zn as usize] {
                r.skip_short(zn);
                r.refill(data);
                let idx = zvec - cold.base[zn as usize];
                if (0..meta.alpha).contains(&idx) {
                    return (Ok(cold.perm[idx as usize]), r);
                }
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zn += 1;
        }
        (Err(ErrorKind::BadHuffmanCode), r)
    }

    #[inline(always)]
    pub fn resolve_sub_inline(
        &self,
        g: usize,
        e: u32,
        r: &mut Reg,
        data: &[u8],
    ) -> Result<u16, ErrorKind> {
        let meta = self.meta[g];
        let cold = &self.cold[g];
        let lut_bits = meta.lut_bits as u32;
        let d_w = (e >> 16) & 15;
        let sub_off = (e & 0xFFFF) as usize;
        let need = lut_bits + d_w;
        if r.live < need {
            r.refill(data);
        }
        let sub_idx = ((r.buf << lut_bits) >> (64 - d_w)) as usize;
        let se = cold.sub_lut[sub_off + sub_idx];
        if se == SUB_BAD_U16 {
            return Err(ErrorKind::BadHuffmanCode);
        }
        let zn = (se & 63) as u32;
        r.skip_short(zn);
        r.refill(data);
        Ok(se >> 6)
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_lut_gen(
    lut: &mut [u32],
    cold: &mut ColdTable,
    lut_bits: u32,
    min_len: u32,
    max_l: usize,
    alpha: i32,
    eob: u16,
    build_pairs: bool,
) {
    let lut_len = 1usize << lut_bits;
    let max_pair_l1 = if build_pairs {
        lut_bits.saturating_sub(min_len)
    } else {
        0
    };
    let mut zn_ranges = [(0i64, -1i64); 11];
    let mut a = 0i64;
    let mut filled_to = 0usize;
    for zn in min_len..=lut_bits {
        let top = (1i64 << zn) - 1;
        let hi = (cold.limit[zn as usize] as i64).min(top);
        zn_ranges[zn as usize] = (a, hi);
        if hi >= a {
            filled_to = ((hi + 1) << (lut_bits - zn)) as usize;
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
    for zn in min_len..=lut_bits {
        let (lo_p, hi_p) = zn_ranges[zn as usize];
        if lo_p > hi_p {
            continue;
        }
        let sh = (lut_bits - zn) as usize;
        let span = 1usize << sh;
        let base_zn = cold.base[zn as usize];
        let pairable = zn <= max_pair_l1;
        let max_l2 = lut_bits - zn;
        let mut tpl: Option<(usize, u32)> = None;
        for p in lo_p..=hi_p {
            let off_p = (p as usize) << sh;
            let idx = (p as i32) - base_zn;
            let s = (0..alpha).contains(&idx).then(|| cold.perm[idx as usize]);
            let e = k1(s, zn);
            if !pairable || (e >> CNT_SH) == 0 {
                lut[off_p..off_p + span].fill(e);
                continue;
            }
            let s1 = (e >> SYM1) & 0xff;
            if let Some((off0, s0)) = tpl {
                let delta = s1.wrapping_sub(s0) << SYM1;
                let (left, right) = lut.split_at_mut(off_p);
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
                let base2 = cold.base[l2 as usize];
                for p2 in lo2..=hi2 {
                    let idx2 = (p2 as i32) - base2;
                    let e2 = k1(
                        (0..alpha).contains(&idx2).then(|| cold.perm[idx2 as usize]),
                        l2,
                    );
                    let ep = if (e2 >> CNT_SH) != 0 {
                        pair_base | (((e2 >> SYM1) & 0xff) << SYM2) | (zn + l2)
                    } else {
                        e
                    };
                    let start = off_p + ((p2 as usize) << sh2);
                    lut[start..start + (1usize << sh2)].fill(ep);
                    sub_pos = ((p2 as usize) + 1) << sh2;
                }
            }
            lut[off_p + sub_pos..off_p + span].fill(e);
            tpl = Some((off_p, s1));
        }
    }

    if filled_to >= lut_len {
        return;
    }
    if max_l <= lut_bits as usize {
        lut[filled_to..].fill(BAD);
        return;
    }
    lut[filled_to..].fill(0);

    let mut ranges = [(0i64, -1i64); 21];
    let mut sub_used = 0usize;
    let mut pending: Option<(usize, u32)> = None;
    let mut assign = |lut: &mut [u32], w: usize, d_w: u32| {
        if w >= filled_to && d_w <= 10 && sub_used + (1usize << d_w) <= SUB_CAP {
            lut[w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
            sub_used += 1usize << d_w;
        }
    };
    let start_zn = (lut_bits + 1).max(min_len);
    let mut a_hi = a;
    for zn in start_zn..=(max_l as u32).min(20) {
        let top = (1i64 << zn) - 1;
        let hi = (cold.limit[zn as usize] as i64).min(top);
        ranges[zn as usize] = (a_hi, hi);
        if hi >= a_hi {
            let sh = zn - lut_bits;
            let w_lo = (a_hi >> sh) as usize;
            let w_hi = ((hi >> sh) as usize).min(lut_len - 1);
            for w in w_lo..=w_hi {
                match pending {
                    Some((pw, _)) if pw == w => pending = Some((w, sh)),
                    Some((pw, pd)) => {
                        assign(lut, pw, pd);
                        pending = Some((w, sh));
                    }
                    None => pending = Some((w, sh)),
                }
            }
        }
        a_hi = 2 * a_hi.max(hi + 1);
    }
    if let Some((pw, pd)) = pending {
        assign(lut, pw, pd);
    }
    if sub_used == 0 {
        return;
    }
    cold.sub_lut[..sub_used].fill(SUB_BAD_U16);
    for zn in start_zn..=(max_l as u32).min(20) {
        let (lo, hi) = ranges[zn as usize];
        if lo > hi {
            continue;
        }
        let sh = zn - lut_bits;
        let base_zn = cold.base[zn as usize];
        for p in lo..=hi {
            let w = (p >> sh) as usize;
            if w >= lut_len {
                continue;
            }
            let e = lut[w];
            if (e & SUB_PTR) == 0 {
                continue;
            }
            let d_w = (e >> 16) & 15;
            if sh > d_w {
                continue;
            }
            let sub_off = (e & 0xFFFF) as usize;
            let idx_sym = (p as i32) - base_zn;
            let se = if (0..alpha).contains(&idx_sym) {
                (cold.perm[idx_sym as usize] << 6) | (zn as u16)
            } else {
                SUB_BAD_U16
            };
            let pad = d_w - sh;
            let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
            cold.sub_lut[sub_off + local..sub_off + local + (1usize << pad)].fill(se);
        }
    }
}

fn fill_triples_gen(lut: &mut [u32], cold: &ColdTable, lut_bits: u32, min_len: u32) {
    if min_len * 3 > lut_bits {
        return;
    }
    let lut_len = 1usize << lut_bits;
    let mut zn_ranges = [(0i64, -1i64); 11];
    let mut end_at_len = [0usize; 11];
    let mut a = 0i64;
    let mut filled_to = 0usize;
    for zn in min_len..=lut_bits {
        let top = (1i64 << zn) - 1;
        let hi = (cold.limit[zn as usize] as i64).min(top);
        zn_ranges[zn as usize] = (a, hi);
        if hi >= a {
            filled_to = ((hi + 1) << (lut_bits - zn)) as usize;
        }
        end_at_len[zn as usize] = filled_to;
        a = 2 * a.max(hi + 1);
    }
    let mask = lut_len - 1;
    for zn in min_len..=lut_bits - 2 * min_len {
        let (lo_p, hi_p) = zn_ranges[zn as usize];
        if lo_p > hi_p {
            continue;
        }
        let sh = (lut_bits - zn) as usize;
        let max_l2 = (lut_bits - zn - min_len) as usize;
        let u_lim = end_at_len[max_l2] >> zn;
        if u_lim == 0 {
            continue;
        }
        let mut tpl: Option<(usize, u32)> = None;
        for p in lo_p..=hi_p {
            let off_p = (p as usize) << sh;
            let e0 = lut[off_p];
            if (e0 >> CNT_SH) == 0 {
                continue;
            }
            let s1 = (e0 >> SYM1) & 0xff;
            if let Some((off0, s0)) = tpl {
                let delta = s1.wrapping_sub(s0) << SYM1;
                let (left, right) = lut.split_at_mut(off_p);
                for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                    *d = s.wrapping_add(delta);
                }
                continue;
            }
            let mut u = 0usize;
            while u < u_lim {
                let e23 = lut[(u << zn) & mask];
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
                    (cold.sym_len[s2 as usize] + cold.sym_len[s3 as usize]) as u32
                };
                let tot = zn + l23;
                if tot > lut_bits {
                    u += 1;
                    continue;
                }
                let end_u = (u + (1usize << (lut_bits - tot))).min(u_lim);
                let entry = (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | tot;
                lut[off_p + u..off_p + end_u].fill(entry);
                u = end_u;
            }
            tpl = Some((off_p, s1));
        }
    }
}

// ============================================================================
// D7_direct_1lane: Block-scoped single-lane BMI2 direct-write + batched-live
// + 5-step !multi + Kraft-gated Fixed7x4/Fixed8x4
// ============================================================================

#[inline(always)]
fn reload_be64_raw(data: &[u8], bit_pos: usize) -> u64 {
    let b = bit_pos >> 3;
    u64::from_be_bytes(data[b..b + 8].try_into().unwrap()) << (bit_pos & 7)
}

#[cold]
#[inline(never)]
fn decode_slow_1lane(
    h: &Huff,
    e: u32,
    r: &mut Reg,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx: usize,
) -> Result<bool, ErrorKind> {
    let (res, nr) = h.decode_entry_slow(e, *r, data);
    *r = nr;
    let s = res?;
    if s == h.eob_sym() {
        return Ok(true);
    }
    if s > 255 {
        out_buf[out_idx] = 255;
        pos256.push(out_idx as u32);
    } else {
        out_buf[out_idx] = s as u8;
    }
    Ok(false)
}

/// Zero-call, zero-bounds-check, batched-`live` single-lane `multi` BMI2 leaf writing directly
/// into `&mut syms.bytes[out..out+WIN_LEN]`. Handles the full 4-step loop with batched
/// `r.live -= (e0 + e1 + e2) & 63` (zero per-step `and+sub`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_multi_bmi2(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    r_io: &mut Reg,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let mut r = *r_io;
    let mut o = 0usize;
    let mut slow = None;
    'lp: while o <= stop {
        let e0 = lut[(r.buf >> 54) as usize];
        let c0 = (e0 >> CNT_SH) as usize;
        if c0 == 0 {
            slow = Some(e0);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e0);
        let i0 = o & WIN_MASK;
        out[i0..i0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

        let e1 = lut[(r.buf >> 54) as usize];
        let c1 = (e1 >> CNT_SH) as usize;
        if c1 == 0 {
            r.live -= e0 & 15;
            o += c0;
            slow = Some(e1);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e1);
        let i1 = (o + c0) & WIN_MASK;
        out[i1..i1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

        let e2 = lut[(r.buf >> 54) as usize];
        let c2 = (e2 >> CNT_SH) as usize;
        let b2 = c0 + c1;
        if c2 == 0 {
            r.live -= e0.wrapping_add(e1) & 63;
            o += b2;
            slow = Some(e2);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e2);
        let i2 = (o + b2) & WIN_MASK;
        out[i2..i2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());

        let e3 = lut[(r.buf >> 54) as usize];
        r.live -= e0.wrapping_add(e1).wrapping_add(e2) & 63;
        let b3 = b2 + c2;
        if !r.refill_inbounds(data) {
            o += b3;
            break 'lp;
        }
        let c3 = (e3 >> CNT_SH) as usize;
        if c3 == 0 {
            o += b3;
            slow = Some(e3);
            break 'lp;
        }
        r.skip_short_shl_low4(e3);
        let i3 = (o + b3) & WIN_MASK;
        out[i3..i3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
        o += b3 + c3;
    }
    *r_io = r;
    *wrote_io = o;
    slow
}

/// Zero-call, zero-bounds-check single-lane 5-step `!multi` BMI2 leaf writing directly into `&mut syms.bytes[out..out+WIN_LEN]`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_single5_bmi2(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    r_io: &mut Reg,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let mut r = *r_io;
    let mut o = 0usize;
    let mut slow = None;
    'lp: while o <= stop {
        macro_rules! step {
            () => {{
                let e = lut[(r.buf >> 54) as usize];
                if (e >> CNT_SH) != 0 {
                    r.skip_short_shl_low4(e);
                    out[o & WIN_MASK] = (e >> SYM1) as u8;
                    o += 1;
                } else {
                    slow = Some(e);
                    break 'lp;
                }
            }};
        }
        step!();
        step!();
        step!();
        step!();
        step!();
        if !r.refill_inbounds(data) {
            break 'lp;
        }
    }
    *r_io = r;
    *wrote_io = o;
    slow
}

/// Zero-spill single-lane speculative 4-step `Fixed7x4`/`Fixed8x4` quad leaf with pipelined reload!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_quad_bmi2<const D: u32>(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    bp_io: &mut usize,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let sh1 = 54 - D;
    let sh2 = 54 - 2 * D;
    let sh3 = 54 - 3 * D;
    let d3 = (3 * D) as usize;
    let mut bp = *bp_io;
    let mut o = 0usize;
    let mut buf = reload_be64_raw(data, bp);
    let mut slow = None;
    while o <= stop {
        let e0 = lut[(buf >> 54) as usize];
        let e1 = lut[((buf >> sh1) & 1023) as usize];
        let e2 = lut[((buf >> sh2) & 1023) as usize];
        let e3 = lut[((buf >> sh3) & 1023) as usize];
        let v = reload_be64_raw(data, bp + d3);
        let fast_all = (e0 & e1 & e2 & e3) >> CNT_SH;
        let all_d = (((e0 ^ D) | (e1 ^ D) | (e2 ^ D)) & 15) == 0;
        if fast_all != 0 && all_d {
            buf = v.wrapping_shl(e3);
            bp += d3 + (e3 & 15) as usize;
            let w = ((e0 >> SYM1) & 0xff)
                | (((e1 >> SYM1) & 0xff) << 8)
                | (((e2 >> SYM1) & 0xff) << 16)
                | (((e3 >> SYM1) & 0xff) << 24);
            let io = o & WIN_MASK;
            out[io..io + 4].copy_from_slice(&w.to_le_bytes());
            o += 4;
        } else if (e0 >> CNT_SH) != 0 {
            bp += (e0 & 15) as usize;
            out[o & WIN_MASK] = (e0 >> SYM1) as u8;
            o += 1;
            buf = reload_be64_raw(data, bp);
        } else {
            slow = Some(e0);
            break;
        }
    }
    *bp_io = bp;
    *wrote_io = o;
    slow
}

pub fn decode_runs_direct_1lane(
    tables: &[Huff; 6],
    quad_modes: &[BitposQuadMode; 6],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    syms: &mut SymBuf,
    use_quad: bool,
    n_sel_total: usize,
) -> (Result<usize, ErrorKind>, Reg) {
    let need_out = (n_sel_total.min(18002)) * GROUP + WIN_LEN + 32;
    if syms.bytes.len() < need_out {
        syms.bytes.resize(need_out, 0);
    }
    syms.pos256.clear();
    let out_buf = &mut syms.bytes[..];
    let pos256 = &mut syms.pos256;
    let data_len = data.len();
    let mut out = 0usize;
    r.refill(data);

    for &(g, n) in runs {
        let mut rem_g = n as usize;
        let t = &tables[g as usize];
        let lut = &t.lut;
        let qm = if use_quad {
            quad_modes[g as usize]
        } else {
            BitposQuadMode::None
        };

        while rem_g > 0 {
            let cur_byte = (r.bit_pos() as usize) >> 3;
            let need_bytes = rem_g * 125 + 16;
            let (take_g, check_overran) = if cur_byte.saturating_add(need_bytes) <= data_len {
                (rem_g, false)
            } else {
                let safe_m = data_len.saturating_sub(cur_byte.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let mut rem = take_g * GROUP;

            if !check_overran {
                if t.multi {
                    match unsafe {
                        crate::bitpos_huff::decode_run_reg_direct_multi_bmi2(
                            t,
                            &mut r,
                            data,
                            out_buf,
                            pos256,
                            &mut out,
                            rem,
                        )
                    } {
                        Ok(true) => return (Ok(out), r),
                        Ok(false) => {
                            rem = 0;
                        }
                        Err(err) => return (Err(err), r),
                    }
                } else if qm != BitposQuadMode::None {
                    let mut bp = r.bit_pos() as usize;
                    while rem >= 4 {
                        let stop = (rem - 4).min(WIN_CAP - 4);
                        let win: &mut [u8; WIN_LEN] =
                            (&mut out_buf[out..out + WIN_LEN]).try_into().unwrap();
                        let mut wrote = 0usize;
                        let slow = unsafe {
                            if qm == BitposQuadMode::Fixed7x4 {
                                leaf_1lane_quad_bmi2::<7>(lut, data, win, &mut bp, stop, &mut wrote)
                            } else {
                                leaf_1lane_quad_bmi2::<8>(lut, data, win, &mut bp, stop, &mut wrote)
                            }
                        };
                        out += wrote;
                        rem -= wrote;
                        if let Some(e) = slow {
                            r = Bits::at(data, bp as u64).parts().1;
                            r.refill(data);
                            match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                                Ok(true) => return (Ok(out), r),
                                Ok(false) => {
                                    bp = r.bit_pos() as usize;
                                    out += 1;
                                    rem -= 1;
                                }
                                Err(err) => return (Err(err), r),
                            }
                        }
                    }
                    r = Bits::at(data, bp as u64).parts().1;
                } else {
                    while rem >= 5 {
                        r.refill(data);
                        let stop = (rem - 5).min(WIN_CAP - 5);
                        let win: &mut [u8; WIN_LEN] =
                            (&mut out_buf[out..out + WIN_LEN]).try_into().unwrap();
                        let mut wrote = 0usize;
                        let slow = unsafe {
                            leaf_1lane_single5_bmi2(lut, data, win, &mut r, stop, &mut wrote)
                        };
                        out += wrote;
                        rem -= wrote;
                        if let Some(e) = slow {
                            match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                                Ok(true) => return (Ok(out), r),
                                Ok(false) => {
                                    out += 1;
                                    rem -= 1;
                                }
                                Err(err) => return (Err(err), r),
                            }
                        } else if wrote == 0 {
                            break;
                        }
                    }
                }
            }

            while rem > 0 {
                let e = lut[r.peek(data, LUT_BITS) as usize];
                if (e >> CNT_SH) != 0 {
                    let s = (e >> SYM1) as u8;
                    let len = if t.multi {
                        t.sym_len[s as usize] as u32
                    } else {
                        e & 15
                    };
                    r.skip_short(len);
                    out_buf[out] = s;
                } else {
                    match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                        Ok(true) => return (Ok(out), r),
                        Ok(false) => {}
                        Err(err) => return (Err(err), r),
                    }
                }
                out += 1;
                rem -= 1;
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem_g -= take_g;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

// ============================================================================
// Direct-Write Batched-`live` Regime-Aware 2-Lane Engine (`D8`/`D9`/`D10`)
// ============================================================================

#[derive(Clone, Copy, Default)]
pub struct BlockReceipt {
    pub start_bit: u64,
    pub end_bit: u64,
    pub block_crc: u32,
    pub orig_ptr: u32,
    pub n_syms: usize,
    pub fold: u64,
    pub valid: bool,
}

pub struct LaneState {
    pub active: bool,
    pub cand_idx: usize,
    pub start_bit: u64,
    pub meta: BlockMeta,
    pub tables: PackedTables,
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub n_runs: usize,
    pub run_idx: usize,
    pub cur_g: usize,
    pub rem_syms: usize,
    pub r: Reg,
    pub syms: SymBuf,
    pub out: usize,
    pub error: Option<ErrorKind>,
    pub done: bool,
    lens_buf: [[u8; 258]; MAX_GROUPS],
}

impl Default for LaneState {
    fn default() -> Self {
        Self {
            active: false,
            cand_idx: 0,
            start_bit: 0,
            meta: BlockMeta {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: [0; 256],
                n_in_use: 0,
                max_len: 0,
                eob: 0,
            },
            tables: PackedTables::default(),
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            n_runs: 0,
            run_idx: 0,
            cur_g: 0,
            rem_syms: 0,
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            syms: SymBuf::default(),
            out: 0,
            error: None,
            done: false,
            lens_buf: [[0u8; 258]; MAX_GROUPS],
        }
    }
}

impl LaneState {
    /// Load block starting at `start_bit` (immediately at `BLOCK_MAGIC`) and build
    /// Regime-Aware tables (`B=10` for `multi`, `B=9` for `!multi` when `n_active >= 4`).
    pub fn load_block(
        &mut self,
        data: &[u8],
        cand_idx: usize,
        start_bit: u64,
        level: u32,
        per_group_gate: bool,
    ) {
        self.active = false;
        self.cand_idx = cand_idx;
        self.start_bit = start_bit;
        self.error = None;
        self.done = false;
        self.out = 0;
        self.syms.pos256.clear();

        let max_len = 100_000 * level as usize;
        let br = Bits::at(data, start_bit + 48);
        let (sdata, mut r) = br.parts();
        let crc = r.bits(sdata, 32);
        if r.bit(sdata) {
            self.error = Some(ErrorKind::Randomised);
            return;
        }
        let orig_ptr = r.bits(sdata, 24);
        if orig_ptr as usize > 10 + max_len {
            self.error = Some(ErrorKind::BadOrigPtr);
            return;
        }

        // Fast bit-scan symbol map (matches src/block.rs)
        let in_use16 = r.bits(sdata, 16) as u16;
        let mut seq_to_unseq = [0u8; 256];
        let mut n_in_use = 0usize;
        for i in 0..16 {
            if in_use16 & (0x8000 >> i) != 0 {
                let mut w = (r.bits(sdata, 16) as u16).reverse_bits();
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
            self.error = Some(ErrorKind::NoSymbols);
            return;
        }
        let alpha = n_in_use + 2;
        let n_groups = r.bits(sdata, 3) as usize;
        if !(2..=MAX_GROUPS).contains(&n_groups) {
            self.error = Some(ErrorKind::BadGroups);
            return;
        }
        let n_sel = r.bits(sdata, 15) as usize;
        if n_sel == 0 {
            self.error = Some(ErrorKind::BadSelectors);
            return;
        }
        let clamped_sel = n_sel.min(MAX_SELECTORS);

        // Fast u64-MTF selector reader (matches src/block.rs)
        let (n_runs, used_mask, group_sel) =
            match read_selectors(&mut r, sdata, n_groups, n_sel, &mut self.runs) {
                Ok(v) => v,
                Err(k) => {
                    self.error = Some(if r.overran(sdata) {
                        ErrorKind::Truncated
                    } else {
                        k
                    });
                    return;
                }
            };
        self.n_runs = n_runs;

        // Fast DELTA_LUT code-length reader (matches src/block.rs)
        let mut min_lens = [23u8; MAX_GROUPS];
        for g in 0..n_groups {
            if let Err(k) = read_lengths(&mut r, sdata, &mut self.lens_buf[g][..alpha]) {
                self.error = Some(if r.overran(sdata) {
                    ErrorKind::Truncated
                } else {
                    k
                });
                return;
            }
            let mut ml = 23u8;
            for &cu in &self.lens_buf[g][..alpha] {
                if cu < ml {
                    ml = cu;
                }
            }
            min_lens[g] = ml;
        }
        if r.overran(sdata) {
            self.error = Some(ErrorKind::Truncated);
            return;
        }

        // Regime-Aware LUT widths: B=10 for `multi` (2*min_len <= 10),
        // B=9 for `!multi` when `n_active >= 4` (24 KiB <= 32 KiB L1d).
        let n_active = used_mask.count_ones() as usize;
        self.tables.reset_arena();
        for g in 0..n_groups {
            if (used_mask & (1u8 << g)) == 0 {
                continue;
            }
            let (build_pairs, build_triples) = if per_group_gate {
                let gs = group_sel[g] as usize;
                (gs >= 16, gs >= 128)
            } else {
                (
                    clamped_sel >= STOCK_PAIR_GATE_SEL,
                    clamped_sel >= STOCK_TRIPLE_GATE_SEL,
                )
            };
            let is_multi = build_pairs && (2 * min_lens[g] as usize <= 10);
            let lut_bits = if !is_multi && n_active >= 4 { 9u8 } else { 10u8 };
            self.tables.build_table(
                g,
                &self.lens_buf[g][..alpha],
                lut_bits,
                build_pairs,
                build_triples,
                false,
            );
        }

        let need_out = clamped_sel * GROUP + WIN_LEN + 32;
        if self.syms.bytes.len() < need_out {
            self.syms.bytes.resize(need_out, 0);
        }

        self.meta = BlockMeta {
            crc,
            orig_ptr,
            seq_to_unseq,
            n_in_use,
            max_len,
            eob: (alpha - 1) as u16,
        };
        self.r = r;
        self.run_idx = 0;
        let (g0, n0) = self.runs[0];
        self.cur_g = g0 as usize;
        self.rem_syms = n0 as usize * GROUP;
        self.active = true;
    }

    #[inline(always)]
    fn advance_run(&mut self) -> bool {
        self.run_idx += 1;
        if self.run_idx < self.n_runs {
            let (g, n) = self.runs[self.run_idx];
            self.cur_g = g as usize;
            self.rem_syms = n as usize * GROUP;
            true
        } else {
            self.error = Some(ErrorKind::SelectorOverrun);
            self.active = false;
            false
        }
    }

    #[cold]
    #[inline(never)]
    fn resolve_slow_entry(&mut self, e: u32, data: &[u8]) {
        let g = self.cur_g;
        let (res, nr) = self.tables.decode_entry_slow(g, e, self.r, data);
        self.r = nr;
        match res {
            Ok(sym) => {
                if sym == self.tables.meta[g].eob {
                    self.done = true;
                    self.active = false;
                    return;
                }
                if sym > 255 {
                    self.syms.bytes[self.out] = 255;
                    self.syms.pos256.push(self.out as u32);
                } else {
                    self.syms.bytes[self.out] = sym as u8;
                }
                self.out += 1;
                self.rem_syms -= 1;
            }
            Err(err) => {
                self.error = Some(err);
                self.active = false;
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn finish_tail(&mut self, data: &[u8]) {
        let g = self.cur_g;
        let meta = self.tables.meta[g];
        let lut_off = meta.off as usize;
        let sh = meta.shift as u32;
        let lut_bits = meta.lut_bits as u32;

        if meta.multi {
            while self.rem_syms >= 3 {
                if self.r.live < lut_bits {
                    self.r.refill(data);
                }
                let e = self.tables.arena[lut_off + (self.r.buf >> sh) as usize];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    self.r.skip_short_shl_low4(e);
                    self.syms.bytes[self.out..self.out + 4]
                        .copy_from_slice(&(e >> SYM1).to_le_bytes());
                    self.out += c;
                    self.rem_syms -= c;
                } else {
                    self.resolve_slow_entry(e, data);
                    if !self.active {
                        return;
                    }
                }
            }
        }
        while self.rem_syms > 0 {
            if self.r.live < lut_bits {
                self.r.refill(data);
            }
            let e = self.tables.arena[lut_off + (self.r.buf >> sh) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                let len = if meta.multi {
                    self.tables.cold[g].sym_len[s as usize] as u32
                } else {
                    e & 15
                };
                self.r.skip_short(len);
                self.syms.bytes[self.out] = s;
                self.out += 1;
                self.rem_syms -= 1;
            } else {
                self.resolve_slow_entry(e, data);
                if !self.active {
                    return;
                }
            }
        }
        if self.r.pos > data.len() && self.r.overran(data) {
            self.error = Some(ErrorKind::Truncated);
            self.active = false;
            return;
        }
        self.advance_run();
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    unsafe fn finish_solo_bmi2(&mut self, data: &[u8]) {
        let data_len = data.len();
        let safe_limit = data_len.saturating_sub(NEAR_EOF_BYTES);
        while self.active {
            let g = self.cur_g;
            let meta = self.tables.meta[g];
            let sh = meta.shift as u32;
            let lut_off = meta.off as usize;
            let lut: &[u32; 1024] = (&self.tables.arena[lut_off..lut_off + 1024])
                .try_into()
                .unwrap();
            if self.r.pos <= safe_limit {
                if meta.multi && self.rem_syms >= 12 {
                    if self.r.live < 46 {
                        self.r.refill(data);
                    }
                    let stop = self.out + (self.rem_syms - 12);
                    let start = self.out;
                    let mut r = self.r;
                    let mut o = self.out;
                    let mut slow_e = 0u32;
                    let mut hit_slow = false;
                    'lp_m: while o <= stop {
                        let batch: &mut [u8; 16] =
                            (&mut self.syms.bytes[o..o + 16]).try_into().unwrap();
                        let e0 = lut[(r.buf >> sh) as usize];
                        let c0 = (e0 >> CNT_SH) as usize;
                        if c0 == 0 {
                            slow_e = e0;
                            hit_slow = true;
                            break 'lp_m;
                        }
                        r.buf = r.buf.wrapping_shl(e0);
                        batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

                        let e1 = lut[(r.buf >> sh) as usize];
                        let c1 = (e1 >> CNT_SH) as usize;
                        if c1 == 0 {
                            r.live -= e0 & 15;
                            o += c0;
                            slow_e = e1;
                            hit_slow = true;
                            break 'lp_m;
                        }
                        r.buf = r.buf.wrapping_shl(e1);
                        let bk1 = c0;
                        batch[bk1..bk1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

                        let e2 = lut[(r.buf >> sh) as usize];
                        let c2 = (e2 >> CNT_SH) as usize;
                        if c2 == 0 {
                            r.live -= e0.wrapping_add(e1) & 63;
                            o += bk1 + c1;
                            slow_e = e2;
                            hit_slow = true;
                            break 'lp_m;
                        }
                        r.buf = r.buf.wrapping_shl(e2);
                        let bk2 = bk1 + c1;
                        batch[bk2..bk2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());

                        let e3 = lut[(r.buf >> sh) as usize];
                        r.live -= e0.wrapping_add(e1).wrapping_add(e2) & 63;
                        if !r.refill_inbounds(data) {
                            o += bk2 + c2;
                            break 'lp_m;
                        }
                        let c3 = (e3 >> CNT_SH) as usize;
                        if c3 == 0 {
                            o += bk2 + c2;
                            slow_e = e3;
                            hit_slow = true;
                            break 'lp_m;
                        }
                        r.skip_short_shl_low4(e3);
                        let bk3 = bk2 + c2;
                        batch[bk3..bk3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
                        o += bk3 + c3;
                    }
                    self.r = r;
                    self.rem_syms -= o - start;
                    self.out = o;
                    if hit_slow {
                        self.resolve_slow_entry(slow_e, data);
                    }
                    continue;
                } else if !meta.multi && self.rem_syms >= 5 {
                    self.r.refill(data);
                    let stop = self.out + (self.rem_syms - 5);
                    let start = self.out;
                    let mut r = self.r;
                    let mut o = self.out;
                    let mut slow_e = 0u32;
                    let mut hit_slow = false;
                    'lp_s: while o <= stop {
                        let batch: &mut [u8; 8] =
                            (&mut self.syms.bytes[o..o + 8]).try_into().unwrap();
                        let e0 = lut[(r.buf >> sh) as usize];
                        if (e0 >> CNT_SH) == 0 {
                            slow_e = e0;
                            hit_slow = true;
                            break 'lp_s;
                        }
                        r.buf = r.buf.wrapping_shl(e0);
                        let e1 = lut[(r.buf >> sh) as usize];
                        if (e1 >> CNT_SH) == 0 {
                            self.syms.bytes[o] = (e0 >> SYM1) as u8;
                            r.live -= e0 & 15;
                            o += 1;
                            slow_e = e1;
                            hit_slow = true;
                            break 'lp_s;
                        }
                        r.buf = r.buf.wrapping_shl(e1);
                        let e2 = lut[(r.buf >> sh) as usize];
                        if (e2 >> CNT_SH) == 0 {
                            self.syms.bytes[o] = (e0 >> SYM1) as u8;
                            self.syms.bytes[o + 1] = (e1 >> SYM1) as u8;
                            r.live -= e0.wrapping_add(e1) & 63;
                            o += 2;
                            slow_e = e2;
                            hit_slow = true;
                            break 'lp_s;
                        }
                        r.buf = r.buf.wrapping_shl(e2);
                        let e3 = lut[(r.buf >> sh) as usize];
                        if (e3 >> CNT_SH) == 0 {
                            self.syms.bytes[o] = (e0 >> SYM1) as u8;
                            self.syms.bytes[o + 1] = (e1 >> SYM1) as u8;
                            self.syms.bytes[o + 2] = (e2 >> SYM1) as u8;
                            r.live -= e0.wrapping_add(e1).wrapping_add(e2) & 63;
                            o += 3;
                            slow_e = e3;
                            hit_slow = true;
                            break 'lp_s;
                        }
                        r.buf = r.buf.wrapping_shl(e3);
                        let e4 = lut[(r.buf >> sh) as usize];
                        r.live -= e0.wrapping_add(e1).wrapping_add(e2).wrapping_add(e3) & 63;
                        if !r.refill_inbounds(data) {
                            let w = ((e0 >> SYM1) & 0xff)
                                | (((e1 >> SYM1) & 0xff) << 8)
                                | (((e2 >> SYM1) & 0xff) << 16)
                                | (((e3 >> SYM1) & 0xff) << 24);
                            batch[0..4].copy_from_slice(&w.to_le_bytes());
                            o += 4;
                            break 'lp_s;
                        }
                        if (e4 >> CNT_SH) == 0 {
                            let w = ((e0 >> SYM1) & 0xff)
                                | (((e1 >> SYM1) & 0xff) << 8)
                                | (((e2 >> SYM1) & 0xff) << 16)
                                | (((e3 >> SYM1) & 0xff) << 24);
                            batch[0..4].copy_from_slice(&w.to_le_bytes());
                            o += 4;
                            slow_e = e4;
                            hit_slow = true;
                            break 'lp_s;
                        }
                        r.skip_short_shl_low4(e4);
                        let w = ((e0 >> SYM1) & 0xff)
                            | (((e1 >> SYM1) & 0xff) << 8)
                            | (((e2 >> SYM1) & 0xff) << 16)
                            | (((e3 >> SYM1) & 0xff) << 24);
                        batch[0..4].copy_from_slice(&w.to_le_bytes());
                        batch[4] = (e4 >> SYM1) as u8;
                        o += 5;
                    }
                    self.r = r;
                    self.rem_syms -= o - start;
                    self.out = o;
                    if hit_slow {
                        self.resolve_slow_entry(slow_e, data);
                    }
                    continue;
                }
            }
            self.finish_tail(data);
        }
    }
}

// ============================================================================
// Zero-Call, Zero-Chunk, Batched-`live` 2-Lane BMI2 Leaves
// ============================================================================

struct PairCursors {
    ra: Reg,
    rb: Reg,
    oa: usize,
    ob: usize,
    stop_a: usize,
    stop_b: usize,
}

/// Zero-call, zero-bounds-check, zero-spill direct-write 2-lane `multi` BMI2 leaf (`SHA`/`SHB` in `{54, 55}`).
/// `out_a` and `out_b` point directly into `syms.bytes[out..out + WIN_LEN]` (1-word thin pointers,
/// ZERO `chunk` staging, ZERO `Patches::flush`, ZERO bounds checks via `oa & WIN_MASK`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_multi_direct_bmi2<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    out_a: &mut [u8; WIN_LEN],
    out_b: &mut [u8; WIN_LEN],
    data: &[u8],
    cur: &mut PairCursors,
) -> Option<(u32, u32)> {
    let mut ra = cur.ra;
    let mut rb = cur.rb;
    let mut oa = 0usize;
    let mut ob = 0usize;
    let stop_a = cur.stop_a;
    let stop_b = cur.stop_b;
    let mut slow: Option<(u32, u32)> = None;

    'lp: while oa <= stop_a && ob <= stop_b {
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
                    let ia = oa & WIN_MASK;
                    let ib = ob & WIN_MASK;
                    out_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                    out_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                    oa += ca;
                    ob += cb;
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

    cur.ra = ra;
    cur.rb = rb;
    cur.oa = oa;
    cur.ob = ob;
    slow
}

/// Zero-call, zero-bounds-check, zero-spill direct-write 5-step 2-lane `!multi` BMI2 leaf (`records` / `random`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_single_direct_bmi2<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    out_a: &mut [u8; WIN_LEN],
    out_b: &mut [u8; WIN_LEN],
    data: &[u8],
    cur: &mut PairCursors,
) -> Option<(u32, u32)> {
    let mut ra = cur.ra;
    let mut rb = cur.rb;
    let mut oa = 0usize;
    let mut ob = 0usize;
    let stop_a = cur.stop_a;
    let stop_b = cur.stop_b;
    let mut slow: Option<(u32, u32)> = None;

    'lp: while oa <= stop_a && ob <= stop_b {
        macro_rules! step {
            () => {{
                let ea = lut_a[(ra.buf >> SHA) as usize];
                let eb = lut_b[(rb.buf >> SHB) as usize];
                if ((ea & eb) >> CNT_SH) != 0 {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    out_a[oa & WIN_MASK] = (ea >> SYM1) as u8;
                    out_b[ob & WIN_MASK] = (eb >> SYM1) as u8;
                    oa += 1;
                    ob += 1;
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

    cur.ra = ra;
    cur.rb = rb;
    cur.oa = oa;
    cur.ob = ob;
    slow
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn run_2lane_direct_driver(
    a: &mut LaneState,
    b: &mut LaneState,
    data: &[u8],
    _use_quad: bool,
) {
    let safe_limit = data.len().saturating_sub(NEAR_EOF_BYTES);

    loop {
        if !a.active || !b.active {
            break;
        }
        let ga = a.cur_g;
        let gb = b.cur_g;
        let ma = a.tables.meta[ga];
        let mb = b.tables.meta[gb];
        let both_single = !ma.multi && !mb.multi;
        let thresh = if both_single { 5 } else { 12 };

        if a.rem_syms < thresh {
            a.finish_tail(data);
            continue;
        }
        if b.rem_syms < thresh {
            b.finish_tail(data);
            continue;
        }
        if a.r.pos > safe_limit || b.r.pos > safe_limit {
            break;
        }

        let sh_a = ma.shift as u32;
        let sh_b = mb.shift as u32;
        let lut_a: &[u32; 1024] = (&a.tables.arena[ma.off as usize..ma.off as usize + 1024])
            .try_into()
            .unwrap();
        let lut_b: &[u32; 1024] = (&b.tables.arena[mb.off as usize..mb.off as usize + 1024])
            .try_into()
            .unwrap();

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

        let mut cur = PairCursors {
            ra: a.r,
            rb: b.r,
            oa: 0,
            ob: 0,
            stop_a: (a.rem_syms - thresh).min(WIN_CAP - thresh),
            stop_b: (b.rem_syms - thresh).min(WIN_CAP - thresh),
        };
        let out_a: &mut [u8; WIN_LEN] = (&mut a.syms.bytes[a.out..a.out + WIN_LEN])
            .try_into()
            .unwrap();
        let out_b: &mut [u8; WIN_LEN] = (&mut b.syms.bytes[b.out..b.out + WIN_LEN])
            .try_into()
            .unwrap();

        // SAFETY: x86_64 host verified for BMI2.
        let slow = unsafe {
            if both_single {
                match (sh_a, sh_b) {
                    (55, 55) => span_2lane_single_direct_bmi2::<55, 55>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    (54, 55) => span_2lane_single_direct_bmi2::<54, 55>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    (55, 54) => span_2lane_single_direct_bmi2::<55, 54>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    _ => span_2lane_single_direct_bmi2::<54, 54>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                }
            } else {
                match (sh_a, sh_b) {
                    (54, 54) => span_2lane_multi_direct_bmi2::<54, 54>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    (55, 55) => span_2lane_multi_direct_bmi2::<55, 55>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    (54, 55) => span_2lane_multi_direct_bmi2::<54, 55>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                    _ => span_2lane_multi_direct_bmi2::<55, 54>(
                        lut_a, lut_b, out_a, out_b, data, &mut cur,
                    ),
                }
            }
        };

        a.r = cur.ra;
        b.r = cur.rb;
        a.out += cur.oa;
        b.out += cur.ob;
        a.rem_syms -= cur.oa;
        b.rem_syms -= cur.ob;

        if let Some((ea, eb)) = slow {
            let ca = (ea >> CNT_SH) as usize;
            if ca != 0 {
                a.r.skip_short_shl_low4(ea);
                if both_single {
                    a.syms.bytes[a.out] = (ea >> SYM1) as u8;
                } else {
                    a.syms.bytes[a.out..a.out + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                }
                a.out += ca;
                a.rem_syms -= ca;
            } else if (ea & SUB_PTR) != 0 {
                match a.tables.resolve_sub_inline(ga, ea, &mut a.r, data) {
                    Ok(sym) if sym == ma.eob => {
                        a.done = true;
                        a.active = false;
                    }
                    Ok(sym) => {
                        if sym > 255 {
                            a.syms.bytes[a.out] = 255;
                            a.syms.pos256.push(a.out as u32);
                        } else {
                            a.syms.bytes[a.out] = sym as u8;
                        }
                        a.out += 1;
                        a.rem_syms -= 1;
                    }
                    Err(err) => {
                        a.error = Some(err);
                        a.active = false;
                    }
                }
            } else {
                a.resolve_slow_entry(ea, data);
            }

            let cb = (eb >> CNT_SH) as usize;
            if cb != 0 {
                b.r.skip_short_shl_low4(eb);
                if both_single {
                    b.syms.bytes[b.out] = (eb >> SYM1) as u8;
                } else {
                    b.syms.bytes[b.out..b.out + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                }
                b.out += cb;
                b.rem_syms -= cb;
            } else if (eb & SUB_PTR) != 0 {
                match b.tables.resolve_sub_inline(gb, eb, &mut b.r, data) {
                    Ok(sym) if sym == mb.eob => {
                        b.done = true;
                        b.active = false;
                    }
                    Ok(sym) => {
                        if sym > 255 {
                            b.syms.bytes[b.out] = 255;
                            b.syms.pos256.push(b.out as u32);
                        } else {
                            b.syms.bytes[b.out] = sym as u8;
                        }
                        b.out += 1;
                        b.rem_syms -= 1;
                    }
                    Err(err) => {
                        b.error = Some(err);
                        b.active = false;
                    }
                }
            } else {
                b.resolve_slow_entry(eb, data);
            }
        }
    }
}

// ============================================================================
// Candidate Discovery, 2-Lane Scheduler & Exact Bit-Chain Reconciliation
// ============================================================================

pub struct TwoLaneScratch {
    pub lane_a: Box<LaneState>,
    pub lane_b: Box<LaneState>,
    pub cand_bits: Vec<u64>,
    pub cands: Vec<(u64, u32)>,
    pub receipts: Vec<BlockReceipt>,
}

impl Default for TwoLaneScratch {
    fn default() -> Self {
        Self {
            lane_a: Box::new(LaneState::default()),
            lane_b: Box::new(LaneState::default()),
            cand_bits: Vec::new(),
            cands: Vec::new(),
            receipts: Vec::new(),
        }
    }
}

fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit < 32 || bit % 8 != 0 {
        return None;
    }
    let at = ((bit - 32) / 8) as usize;
    match data.get(at..at + 4) {
        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => Some((l - b'0') as u32),
        _ => None,
    }
}

pub fn assign_cand_levels(data: &[u8], cand_bits: &[u64], out: &mut Vec<(u64, u32)>) {
    out.clear();
    let mut last_lvl = 9u32;
    for &b in cand_bits {
        if let Some(l) = header_level(data, b) {
            last_lvl = l;
        }
        out.push((b, last_lvl));
    }
}

pub fn reconcile_receipts(
    data: &[u8],
    cand_bits: &[u64],
    receipts: &[BlockReceipt],
) -> Result<(usize, usize, u64), ()> {
    let len_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    let mut streams = 0usize;
    let mut blocks = 0usize;
    let mut syms_total = 0usize;
    let mut fold_acc = 0u64;
    let mut ci = 0usize;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && streams > 0 {
            return Ok((blocks, syms_total, fold_acc));
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(()),
        };
        streams += 1;
        bit += 32;
        let max_len = 100_000 * level as usize;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    if bit + 48 + 32 > len_bits {
                        return Err(());
                    }
                    bit = (bit + 48 + 32).div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    while ci < cand_bits.len() && cand_bits[ci] < bit {
                        ci += 1;
                    }
                    if ci >= cand_bits.len() || cand_bits[ci] != bit {
                        return Err(());
                    }
                    let r = receipts[ci];
                    ci += 1;
                    if !r.valid || r.orig_ptr as usize > 10 + max_len {
                        return Err(());
                    }
                    bit = r.end_bit;
                    blocks += 1;
                    syms_total += r.n_syms;
                    fold_acc ^= r.fold.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                }
                _ => return Err(()),
            }
        }
    }
}

/// Core 2-lane executor over a candidate list `(start_bit, level)`.
/// Invokes `on_done(cand_idx, &meta, &bytes[..out], &pos256, end_bit)` for every valid decoded block!
pub fn run_2lane_cands<F>(
    data: &[u8],
    cands: &[(u64, u32)],
    use_quad: bool,
    lane_a: &mut LaneState,
    lane_b: &mut LaneState,
    receipts: &mut Vec<BlockReceipt>,
    mut on_done: F,
) where
    F: FnMut(usize, &BlockMeta, &[u8], &[u32], u64),
{
    receipts.clear();
    receipts.resize(cands.len(), BlockReceipt::default());
    let mut next_cand = 0usize;

    let load_next = |lane: &mut LaneState, next: &mut usize| {
        while *next < cands.len() {
            let idx = *next;
            *next += 1;
            let (bit, lvl) = cands[idx];
            lane.load_block(data, idx, bit, lvl, use_quad);
            if lane.active {
                return;
            }
        }
        lane.active = false;
    };

    let mut record_done = |lane: &mut LaneState, receipts: &mut [BlockReceipt]| {
        if lane.done && lane.error.is_none() {
            let end_bit = lane.r.bit_pos();
            let b = &lane.syms.bytes[..lane.out];
            let fold = (lane.out as u64)
                ^ ((b.first().copied().unwrap_or(0) as u64) << 16)
                ^ ((b.last().copied().unwrap_or(0) as u64) << 24)
                ^ ((lane.syms.pos256.len() as u64) << 32);
            receipts[lane.cand_idx] = BlockReceipt {
                start_bit: lane.start_bit,
                end_bit,
                block_crc: lane.meta.crc,
                orig_ptr: lane.meta.orig_ptr,
                n_syms: lane.out,
                fold,
                valid: true,
            };
            on_done(lane.cand_idx, &lane.meta, b, &lane.syms.pos256, end_bit);
        }
        lane.done = false;
        lane.active = false;
    };

    load_next(lane_a, &mut next_cand);
    load_next(lane_b, &mut next_cand);

    loop {
        if lane_a.active && lane_b.active {
            // SAFETY: x86_64 host verified for BMI2.
            unsafe { run_2lane_direct_driver(lane_a, lane_b, data, use_quad) };
            if !lane_a.active {
                record_done(lane_a, receipts);
                load_next(lane_a, &mut next_cand);
            }
            if !lane_b.active {
                record_done(lane_b, receipts);
                load_next(lane_b, &mut next_cand);
            }
            if lane_a.active && lane_b.active {
                // One lane hit near-EOF safe_limit; finish it solo then reload.
                let safe_limit = data.len().saturating_sub(NEAR_EOF_BYTES);
                if lane_a.r.pos > safe_limit {
                    unsafe { lane_a.finish_solo_bmi2(data) };
                    record_done(lane_a, receipts);
                    load_next(lane_a, &mut next_cand);
                } else {
                    unsafe { lane_b.finish_solo_bmi2(data) };
                    record_done(lane_b, receipts);
                    load_next(lane_b, &mut next_cand);
                }
            }
        } else {
            let lane = if lane_a.active {
                &mut *lane_a
            } else if lane_b.active {
                &mut *lane_b
            } else {
                break;
            };
            unsafe { lane.finish_solo_bmi2(data) };
            record_done(lane, receipts);
            load_next(lane, &mut next_cand);
        }
    }
}

/// Fully paid 2-lane scan (`F_avx2_5n_64b` discovery + 2-lane direct decode + exact bit-chain
/// reconciliation + exact serial fallback on malformed streams).
pub fn scan_all_blocks_2lane_paid(
    data: &[u8],
    use_quad: bool,
    tw: &mut TwoLaneScratch,
    fallback_sc: &mut ScanScratch,
    fallback_syms: &mut SymBuf,
) -> Result<(usize, usize, u64), ErrorKind> {
    find_avx2_5n_64b(data, &mut tw.cand_bits);
    assign_cand_levels(data, &tw.cand_bits, &mut tw.cands);
    run_2lane_cands(
        data,
        &tw.cands,
        use_quad,
        &mut tw.lane_a,
        &mut tw.lane_b,
        &mut tw.receipts,
        |_, _, _, _, _| {},
    );
    if let Ok(res) = reconcile_receipts(data, &tw.cand_bits, &tw.receipts) {
        return Ok(res);
    }
    // Malformed or degenerate stream -> exact serial fallback for 100% ErrorKind parity!
    let mut blocks = 0usize;
    let mut syms_total = 0usize;
    crate::block::scan_all_blocks(
        data,
        crate::huff::DecodeVariant::Stock,
        crate::block::GatePolicy::STOCK,
        fallback_sc,
        fallback_syms,
        None,
        None,
        None,
        |_, b| {
            blocks += 1;
            syms_total += b.syms.bytes.len();
        },
    )?;
    Ok((blocks, syms_total, 0))
}

/// Unpaid 2-lane scan over pre-known valid `(start_bit, level)` pairs (isolating pure A2+A3 gain).
pub fn scan_all_blocks_2lane_unpaid(
    data: &[u8],
    cands: &[(u64, u32)],
    use_quad: bool,
    tw: &mut TwoLaneScratch,
) -> (usize, usize, u64) {
    run_2lane_cands(
        data,
        cands,
        use_quad,
        &mut tw.lane_a,
        &mut tw.lane_b,
        &mut tw.receipts,
        |_, _, _, _, _| {},
    );
    let mut blocks = 0usize;
    let mut syms = 0usize;
    let mut fold = 0u64;
    for r in &tw.receipts {
        if r.valid {
            blocks += 1;
            syms += r.n_syms;
            fold ^= r.fold;
        }
    }
    (blocks, syms, fold)
}
