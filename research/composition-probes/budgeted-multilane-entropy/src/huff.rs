#![forbid(unsafe_code)]
//! Parameterized-width (`B in 7..=10`) canonical Huffman tables packed contiguously into a
//! flat `u32` root arena, with cold `SubLut` + `limit/base/perm` separated into a cold slab so
//! hot root LUTs of 2-3 concurrent blocks fit strictly inside `32 KiB` L1d.

use crate::bits::Reg;
use mibz2::ErrorKind;

pub const MAX_ALPHA: usize = 258;
pub const MAX_CODE_LEN: usize = 23;
pub const GROUP: usize = 50;
pub const MAX_GROUPS: usize = 6;
pub const SUB_CAP: usize = 1024;
pub const SUB_BAD_U16: u16 = 0xffff;
pub const MAX_ARENA_U32: usize = 6 * 1024; // 6 x B=10 worst-case

pub const SYM256: u32 = 1 << 26;
pub const SUB_PTR: u32 = 1 << 27;
pub const BAD: u32 = 1 << 28;
pub const EOB_FAST: u32 = 1 << 29;
pub const SYM1: u32 = 6;
pub const SYM2: u32 = 14;
pub const SYM3: u32 = 22;
pub const CNT_SH: u32 = 30;

pub const CHUNK_LEN: usize = 1042;
pub const CHUNK_MASK: usize = 1023;
pub const CHUNK_STOP: usize = 1000;

/// Compact `u8` symbol buffer with cold list of symbol-256 positions (eliminates `Vec<u16>`
/// widening and cuts handover memory 2x).
#[derive(Default, Debug)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
    pub eob: u16,
}

impl SymBuf {
    #[inline(always)]
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Materialise exact `Vec<u16>` (including trailing `eob`) for verification or `mibz2` handoff.
    pub fn to_u16_vec(&self) -> Vec<u16> {
        let mut out: Vec<u16> = Vec::with_capacity(self.bytes.len() + 1);
        out.extend(self.bytes.iter().map(|&b| u16::from(b)));
        for &p in &self.pos256 {
            out[p as usize] = 256;
        }
        out.push(self.eob);
        out
    }
}

/// Staging patch list for `u16` flushing (`S0_shipped_u16`).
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
    pub fn flush_u16(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {
        let base = syms.len();
        syms.extend(chunk.iter().map(|&b| u16::from(b)));
        for &p in &self.pos[..self.len] {
            syms[base + p as usize] = 256;
        }
        self.len = 0;
    }

    #[inline(never)]
    pub fn flush_u8(&mut self, chunk: &[u8], out: &mut SymBuf) {
        let base = out.bytes.len() as u32;
        out.bytes.extend_from_slice(chunk);
        for &p in &self.pos[..self.len] {
            out.pos256.push(base + p as u32);
        }
        self.len = 0;
    }
}

/// Hot per-table descriptor (16 bytes, lives alongside `arena` in L1d).
#[derive(Clone, Copy, Default)]
pub struct TableMeta {
    pub off: u16,
    pub len: u16,
    pub shift: u8,    // 64 - lut_bits (in 54..=57)
    pub lut_bits: u8, // in 7..=10
    pub multi: bool,
    pub min_len: u8,
    pub eob: u16,
    pub alpha: i32,
}

/// Cold per-table structures (separated from hot `arena` so `SubLut` / `perm` never evict roots).
pub struct ColdTable {
    pub sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
}

impl Default for ColdTable {
    fn default() -> Self {
        Self {
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
        }
    }
}

/// Packed block Huffman tables: contiguous hot `arena` + separate cold slab.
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
    /// Build table `g` with root width `lut_bits in 7..=10` at `self.arena[off..off + (1<<lut_bits)]`.
    pub fn build_table(
        &mut self,
        g: usize,
        lens: &[u8],
        lut_bits: u8,
        build_pairs: bool,
        build_triples: bool,
    ) {
        debug_assert!((7..=10).contains(&lut_bits));
        let lut_len = 1usize << lut_bits;
        let off = self.arena_used;
        debug_assert!(off + lut_len <= MAX_ARENA_U32);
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
        self.meta[g] = TableMeta {
            off: off as u16,
            len: lut_len as u16,
            shift: 64 - lut_bits,
            lut_bits,
            multi,
            min_len: min_l as u8,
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

    #[inline(always)]
    pub fn reset_arena(&mut self) {
        self.arena_used = 0;
    }

    /// Exact slow-path symbol decode (mirrors `src/huff.rs::decode_entry_slow` for any `lut_bits in 7..=10`).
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
        // Canonical slow loop for codes > lut_bits not covered by SubLut.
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

    /// Fast inline `SUB_PTR` resolution (no function call): returns `Ok(sym)` or `Err`.
    #[inline(always)]
    pub fn resolve_sub_inline(&self, g: usize, e: u32, r: &mut Reg, data: &[u8]) -> Result<u16, ErrorKind> {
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

    // Assign SubLut pointers for long codes `lut_bits + 1 ..= max_l` whenever overhang d_w <= 10
    // and fits in SUB_CAP.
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
