#![forbid(unsafe_code)]
//! Safe (`#![forbid(unsafe_code)]`) L1d-table-gated block-pair 2-lane interleaved K=3 `u32`
//! Huffman decoder with a `!multi` compact `2 KiB` `u16` uniform-table fast path, zero-`Vec<u16>`
//! 4 KiB `AlignedChunk` streaming, and an optional compact `u8` `SymBufU8` staging sink.

use fused_scan_mtf::fused_huff::{AlignedChunk, ChunkSink, CHUNK_LEN};
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub struct LocalPatches {
    pos: [u16; CHUNK_LEN],
    len: usize,
}

impl Default for LocalPatches {
    fn default() -> Self {
        Self {
            pos: [0; CHUNK_LEN],
            len: 0,
        }
    }
}

impl LocalPatches {
    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push(&mut self, at: usize) {
        self.pos[self.len] = at as u16;
        self.len += 1;
    }

    #[inline(always)]
    pub fn slice(&self) -> &[u16] {
        &self.pos[..self.len]
    }
}

pub const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const GROUP: usize = 50;
const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;

pub const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const SYM256: u32 = 1 << 26;
const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;
const BATCH_SYMS: usize = 12; // 4 steps * max 3 syms
const SINGLE_STEPS: usize = 4;

const CHUNK_MASK: usize = 4095;
const CHUNK_STOP: usize = 4064;

/// Bit 15 = 1 marks a direct fast `!multi` u16 entry:
/// `0x8000 | ((sym as u16) << 6) | (nb as u16)`, with bits 4..5 == 0 so
/// `buf.wrapping_shl(e as u32)` shifts by `nb` with zero mask (`shlx`).
const U16_FAST: u16 = 0x8000;

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy, Default)]
pub struct Reg {
    pub buf: u64,
    pub live: u32,
    pub pos: usize,
}

impl Reg {
    #[inline(always)]
    pub fn at(data: &[u8], bit: u64) -> Self {
        let pos = (bit >> 3) as usize;
        let skip = (bit & 7) as u32;
        let mut r = Self {
            buf: 0,
            live: 0,
            pos,
        };
        if skip != 0 {
            r.refill(data);
            r.skip(skip);
        }
        r
    }

    #[inline(always)]
    pub fn refill(&mut self, data: &[u8]) {
        if let Some(bytes) = data.get(self.pos..self.pos + 8) {
            let word = u64::from_be_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]);
            self.buf |= word >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take << 3;
        } else {
            self.refill_tail(data);
        }
    }

    #[cold]
    #[inline(never)]
    fn refill_tail(&mut self, data: &[u8]) {
        while self.live < 56 {
            let b = data.get(self.pos).copied().unwrap_or(0) as u64;
            self.buf |= b << (56 - self.live);
            self.pos += 1;
            self.live += 8;
        }
    }

    #[inline(always)]
    pub fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    pub fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }

    #[inline(always)]
    pub fn skip(&mut self, n: u32) {
        self.buf = if n >= 64 { 0 } else { self.buf << n };
        self.live -= n;
    }

    #[inline(always)]
    pub fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        let v = self.peek(data, n);
        self.skip(n);
        v
    }

    #[inline(always)]
    pub fn bit(&mut self, data: &[u8]) -> bool {
        self.bits(data, 1) == 1
    }

    #[inline(always)]
    pub fn bit_pos(&self) -> u64 {
        self.pos as u64 * 8 - self.live as u64
    }

    #[inline(always)]
    pub fn overran(&self, data: &[u8]) -> bool {
        self.bit_pos() > data.len() as u64 * 8
    }
}

#[inline(always)]
fn refill_fast(data: &[u8], pos: &mut usize, buf: &mut u64, live: &mut u32) {
    if let Some(b) = data.get(*pos..*pos + 8) {
        let word = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        *buf |= word >> *live;
        let take = (63 - *live) >> 3;
        *pos += take as usize;
        *live += take << 3;
    } else {
        let mut r = Reg {
            buf: *buf,
            live: *live,
            pos: *pos,
        };
        r.refill_tail(data);
        *buf = r.buf;
        *live = r.live;
        *pos = r.pos;
    }
}

pub struct HuffTable {
    lut: [u32; LUT_LEN],
    lut16: [u16; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    pub multi: bool,
    pub has_u16: bool,
    alpha: i32,
    eob: u16,
}

impl Default for HuffTable {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            lut16: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            multi: false,
            has_u16: false,
            alpha: 0,
            eob: 0,
        }
    }
}

#[cold]
#[inline(always)]
fn cold() {}

impl HuffTable {
    pub fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        enable_u16_uniform: bool,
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

        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        if enable_u16_uniform && !self.multi {
            self.has_u16 = true;
            self.fill_lut16(min_l as u32);
        } else {
            self.has_u16 = false;
            self.fill_lut(min_l as u32, max_l, build_pairs);
            if build_pairs && build_triples {
                self.fill_triples(min_l as u32);
            }
        }
    }

    fn fill_lut16(&mut self, min_len: u32) {
        let alpha = self.alpha;
        let eob = self.eob;
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            if hi >= a {
                let sh = (LUT_BITS - zn) as usize;
                let span = 1usize << sh;
                let base_zn = self.base[zn as usize];
                for p in a..=hi {
                    let off_p = (p as usize) << sh;
                    let idx = (p as i32) - base_zn;
                    let entry = if (0..alpha).contains(&idx) {
                        let s = self.perm[idx as usize];
                        if s < 256 && s != eob {
                            U16_FAST | (s << 6) | (zn as u16)
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    self.lut16[off_p..off_p + span].fill(entry);
                }
                filled_to = ((hi + 1) << sh) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        if filled_to < LUT_LEN {
            self.lut16[filled_to..].fill(0);
        }
    }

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
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    #[cold]
    #[inline(never)]
    fn decode_canonical_slow(&self, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if r.live < 20 {
            r.refill(data);
        }
        let mut zn = self.min_len;
        let mut zvec = (r.buf >> (64 - zn)) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn >= MAX_CODE_LEN as u32 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zvec = (r.buf >> (64 - zn)) as i32;
        }
        r.buf <<= zn;
        r.live -= zn;
        match self.symbol(zn, zvec) {
            Some(s) => (Ok(s), r),
            None => (Err(ErrorKind::BadHuffmanCode), r),
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(self.eob), r);
        }
        if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        if (e & SUB_PTR) != 0 {
            if r.live < 20 {
                r.refill(data);
            }
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se == SUB_BAD_U16 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            let nb = (se & 31) as u32;
            r.buf <<= nb;
            r.live -= nb;
            return (Ok(se >> 6), r);
        }
        if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        }
        self.decode_canonical_slow(r, data)
    }
}

#[cold]
#[inline(never)]
fn try_inline_sub_u32_safe(
    sub_lut: &[u16; SUB_CAP],
    eob: u16,
    e: u32,
    data: &[u8],
    mut pos: usize,
    mut buf: u64,
    mut live: u32,
) -> Option<(usize, u64, u32, u8)> {
    if (e & SUB_PTR) == 0 {
        return None;
    }
    if live < 20 {
        refill_fast(data, &mut pos, &mut buf, &mut live);
    }
    let sub_off = (e & 0xffff) as usize;
    let d_w = (e >> 16) & 15;
    let idx = ((buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
    let se = sub_lut[sub_off + idx];
    let sym = se >> 6;
    if se != SUB_BAD_U16 && sym < 256 && sym != eob {
        let nb = (se & 31) as u32;
        buf <<= nb;
        live -= nb;
        refill_fast(data, &mut pos, &mut buf, &mut live);
        Some((pos, buf, live, sym as u8))
    } else {
        None
    }
}

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let shift = j * 8;
    let val = (*mtf >> shift) & 0xff;
    let lo = *mtf & LOW_MASK[j];
    let hi = *mtf & !LOW_MASK[j].wrapping_shl(8).wrapping_add(0xff);
    *mtf = val | (lo << 8) | hi;
    val as u8
}

fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    let mut mtf: u64 = 0x0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used: u8 = 0;
    let mut prev = 255u8;
    let mut count = 0u16;
    let mut i = 0usize;
    let fast_end = n_sel.saturating_sub(8);
    while i < fast_end {
        r.refill(data);
        if (r.buf & 0xff00_0000_0000_0000) == 0 {
            let lead = (r.buf.leading_zeros() as usize)
                .min(r.live as usize)
                .min(n_sel - i);
            let top = (mtf & 0xff) as u8;
            r.buf <<= lead;
            r.live -= lead as u32;
            used |= 1u8 << top;
            if top == prev {
                count += lead as u16;
            } else {
                if count != 0 {
                    runs[n_runs] = (prev, count);
                    n_runs += 1;
                }
                prev = top;
                count = lead as u16;
            }
            i += lead;
            continue;
        }
        let j = r.buf.leading_ones() as usize;
        if j >= n_groups {
            return Err(ErrorKind::BadSelector);
        }
        let step = (j + 1) as u32;
        r.buf <<= step;
        r.live -= step;
        let g = if j == 0 {
            (mtf & 0xff) as u8
        } else {
            mtf_take(&mut mtf, j)
        };
        used |= 1u8 << g;
        if g == prev {
            count += 1;
        } else {
            if count != 0 {
                runs[n_runs] = (prev, count);
                n_runs += 1;
            }
            prev = g;
            count = 1;
        }
        i += 1;
    }
    while i < n_sel {
        r.refill(data);
        let j = r.buf.leading_ones() as usize;
        if j >= n_groups {
            return Err(ErrorKind::BadSelector);
        }
        let step = (j + 1) as u32;
        r.buf <<= step;
        r.live -= step;
        let g = if j == 0 {
            (mtf & 0xff) as u8
        } else {
            mtf_take(&mut mtf, j)
        };
        used |= 1u8 << g;
        if g == prev {
            count += 1;
        } else {
            if count != 0 {
                runs[n_runs] = (prev, count);
                n_runs += 1;
            }
            prev = g;
            count = 1;
        }
        i += 1;
    }
    if count != 0 {
        runs[n_runs] = (prev, count);
        n_runs += 1;
    }
    Ok((n_runs, used))
}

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

#[derive(Clone, Copy, Debug)]
pub struct ParsedBlockMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub n_in_use: usize,
    pub max_len: usize,
    pub n_sel: usize,
    pub n_groups: usize,
    pub used_tables: u8,
    pub all_single: bool,
    pub any_u16: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedBlockEnd {
    pub crc: u32,
    pub orig_ptr: u32,
    pub end_bit: u64,
    pub used_tables: u8,
    pub all_single: bool,
}

pub enum ParsedHeader {
    End { combined_crc: u32, end_bit: u64 },
    Block(ParsedBlockMeta),
}

pub struct LaneScratch {
    pub tables: Box<[HuffTable; MAX_GROUPS]>,
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub n_runs: usize,
    pub chunk: Box<AlignedChunk>,
    pub patches: Box<LocalPatches>,
    pub seq_to_unseq: [u8; 256],
    pub r: Reg,
    pub meta: Option<ParsedBlockMeta>,
    pub run_idx: usize,
    pub run_rem_groups: usize,
    pub slice_rem_syms: usize,
    pub slice_check_overran: bool,
    pub ck: usize,
    pub cur_group: usize,
    pub finished: bool,
    pub failed: Option<ErrorKind>,
}

impl Default for LaneScratch {
    fn default() -> Self {
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffTable::default())),
            runs: Box::new([(0, 0); MAX_SELECTORS]),
            n_runs: 0,
            chunk: Box::new(AlignedChunk::default()),
            patches: Box::new(LocalPatches::default()),
            seq_to_unseq: [0u8; 256],
            r: Reg::default(),
            meta: None,
            run_idx: 0,
            run_rem_groups: 0,
            slice_rem_syms: 0,
            slice_check_overran: false,
            ck: 0,
            cur_group: 0,
            finished: false,
            failed: None,
        }
    }
}

impl LaneScratch {
    pub fn heap_bytes(&self) -> usize {
        std::mem::size_of::<[HuffTable; MAX_GROUPS]>()
            + std::mem::size_of::<[(u8, u16); MAX_SELECTORS]>()
            + std::mem::size_of::<AlignedChunk>()
            + std::mem::size_of::<LocalPatches>()
    }

    pub fn parse_header(
        &mut self,
        data: &[u8],
        start_bit: u64,
        level: u32,
        enable_u16_uniform: bool,
    ) -> Result<ParsedHeader, ErrorKind> {
        let mut r = Reg::at(data, start_bit);
        let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        if magic == END_MAGIC {
            let combined_crc = r.bits(data, 32);
            if r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            return Ok(ParsedHeader::End {
                combined_crc,
                end_bit: r.bit_pos(),
            });
        }
        if magic != BLOCK_MAGIC {
            return Err(ErrorKind::BadBlockMagic);
        }
        let crc = r.bits(data, 32);
        if r.bit(data) {
            return Err(ErrorKind::Randomised);
        }
        let orig_ptr = r.bits(data, 24);
        let max_len = 100_000 * level as usize;
        if orig_ptr as usize > 10 + max_len {
            return Err(ErrorKind::BadOrigPtr);
        }
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }

        let in_use16 = r.bits(data, 16) as u16;
        let mut n_in_use = 0usize;
        for i in 0..16 {
            if in_use16 & (0x8000 >> i) != 0 {
                let mut w = (r.bits(data, 16) as u16).reverse_bits();
                let base_b = (i * 16) as u8;
                while w != 0 {
                    let tz = w.trailing_zeros() as u8;
                    w &= w - 1;
                    self.seq_to_unseq[n_in_use] = base_b + tz;
                    n_in_use += 1;
                }
            }
        }
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        if n_in_use == 0 {
            return Err(ErrorKind::NoSymbols);
        }
        let alpha = n_in_use + 2;
        let n_groups = r.bits(data, 3) as usize;
        if !(2..=MAX_GROUPS).contains(&n_groups) {
            return Err(ErrorKind::BadGroups);
        }
        let n_sel = r.bits(data, 15) as usize;
        if n_sel < 1 {
            return Err(ErrorKind::BadSelectors);
        }
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }

        let (n_runs, used_groups) = read_selectors(&mut r, data, n_groups, n_sel, &mut self.runs)?;
        let build_pairs = n_sel >= PAIR_GATE_SEL;
        let build_triples = n_sel >= TRIPLE_GATE_SEL;
        let mut all_lens = [[0u8; MAX_ALPHA]; MAX_GROUPS];
        let mut all_single = true;
        for (g, lens_g) in all_lens.iter_mut().enumerate().take(n_groups) {
            read_lengths(&mut r, data, &mut lens_g[..alpha])?;
            if (used_groups >> g) & 1 != 0 && build_pairs {
                let min_l = lens_g[..alpha].iter().copied().min().unwrap_or(23) as usize;
                if 2 * min_l <= LUT_BITS as usize {
                    all_single = false;
                }
            }
        }
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        let use_u16 = enable_u16_uniform && all_single;
        for (g, lens_g) in all_lens.iter().enumerate().take(n_groups) {
            if (used_groups >> g) & 1 != 0 {
                self.tables[g].build_into(&lens_g[..alpha], build_pairs, build_triples, use_u16);
            }
        }
        let any_u16 = use_u16 && used_groups != 0;

        self.n_runs = n_runs;
        self.r = r;
        self.patches.clear();
        self.ck = 0;
        self.run_idx = 0;
        self.run_rem_groups = 0;
        self.slice_rem_syms = 0;
        self.slice_check_overran = false;
        self.cur_group = 0;
        self.finished = false;
        self.failed = None;

        let meta = ParsedBlockMeta {
            crc,
            orig_ptr,
            n_in_use,
            max_len,
            n_sel,
            n_groups,
            used_tables: used_groups.count_ones() as u8,
            all_single,
            any_u16,
        };
        self.meta = Some(meta);
        Ok(ParsedHeader::Block(meta))
    }

    fn advance_slice(&mut self, data_len: usize) -> Result<bool, ErrorKind> {
        if self.slice_check_overran
            && self.r.pos > data_len
            && self.r.bit_pos() > data_len as u64 * 8
        {
            return Err(ErrorKind::Truncated);
        }
        while self.run_rem_groups == 0 {
            if self.run_idx >= self.n_runs {
                if self.r.pos > data_len && self.r.bit_pos() > data_len as u64 * 8 {
                    return Err(ErrorKind::Truncated);
                }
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
            if safe_m >= 1 {
                (safe_m, false)
            } else {
                (1, true)
            }
        };
        self.run_rem_groups -= take;
        self.slice_rem_syms = take * GROUP;
        self.slice_check_overran = check_overran;
        Ok(true)
    }

    #[inline(never)]
    fn finish_short_tail<S: ChunkSink>(
        &mut self,
        data: &[u8],
        sink: &mut S,
    ) -> Result<bool, ErrorKind> {
        let mut rem = self.slice_rem_syms;
        let t = &self.tables[self.cur_group];
        let eob = t.eob;
        self.r.refill(data);
        if t.has_u16 {
            while rem > 0 {
                let e = t.lut16[self.r.peek(data, LUT_BITS) as usize];
                if (e as i16) < 0 {
                    self.r.buf = self.r.buf.wrapping_shl(e as u32);
                    self.r.live -= (e & 15) as u32;
                    self.chunk.bytes[self.ck & CHUNK_MASK] = (e >> 6) as u8;
                    self.ck += 1;
                    rem -= 1;
                } else {
                    let (s_res, after) = t.decode_canonical_slow(self.r, data);
                    self.r = after;
                    let s = match s_res {
                        Ok(s) => s,
                        Err(err) => {
                            if self.r.pos > data.len() && self.r.overran(data) {
                                return Err(ErrorKind::Truncated);
                            }
                            return Err(err);
                        }
                    };
                    if s == eob {
                        if self.r.pos > data.len() && self.r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        let res = sink.flush_chunk(
                            &self.chunk.bytes,
                            self.ck,
                            self.patches.slice(),
                            true,
                        );
                        self.patches.clear();
                        self.ck = 0;
                        self.slice_rem_syms = 0;
                        self.finished = true;
                        res?;
                        return Ok(true);
                    }
                    if s > 255 {
                        self.patches.push(self.ck);
                    }
                    self.chunk.bytes[self.ck & CHUNK_MASK] = s as u8;
                    self.ck += 1;
                    rem -= 1;
                }
                if self.ck > CHUNK_STOP {
                    let res =
                        sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), false);
                    self.patches.clear();
                    self.ck = 0;
                    res?;
                }
            }
        } else {
            while rem >= 3 {
                let e = t.lut[self.r.peek(data, LUT_BITS) as usize];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    self.r.buf = self.r.buf.wrapping_shl(e);
                    self.r.live -= e & 15;
                    self.chunk.bytes[self.ck..self.ck + 4]
                        .copy_from_slice(&(e >> SYM1).to_le_bytes());
                    self.ck += c;
                    rem -= c;
                } else if (e & SYM256) != 0 {
                    self.r.skip_short(e & 63);
                    self.patches.push(self.ck);
                    self.chunk.bytes[self.ck & CHUNK_MASK] = 0;
                    self.ck += 1;
                    rem -= 1;
                } else {
                    let (s_res, after) = t.decode_entry_slow(e, self.r, data);
                    self.r = after;
                    let s = match s_res {
                        Ok(s) => s,
                        Err(err) => {
                            if self.r.pos > data.len() && self.r.overran(data) {
                                return Err(ErrorKind::Truncated);
                            }
                            return Err(err);
                        }
                    };
                    if s == eob {
                        if self.r.pos > data.len() && self.r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        let res = sink.flush_chunk(
                            &self.chunk.bytes,
                            self.ck,
                            self.patches.slice(),
                            true,
                        );
                        self.patches.clear();
                        self.ck = 0;
                        self.slice_rem_syms = 0;
                        self.finished = true;
                        res?;
                        return Ok(true);
                    }
                    if s > 255 {
                        self.patches.push(self.ck);
                    }
                    self.chunk.bytes[self.ck & CHUNK_MASK] = s as u8;
                    self.ck += 1;
                    rem -= 1;
                }
                if self.ck > CHUNK_STOP {
                    let res =
                        sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), false);
                    self.patches.clear();
                    self.ck = 0;
                    res?;
                }
            }
            while rem > 0 {
                let e = t.lut[self.r.peek(data, LUT_BITS) as usize];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    let s = ((e >> SYM1) & 0xff) as u8;
                    self.r.skip_short(t.sym_len[s as usize] as u32);
                    self.chunk.bytes[self.ck & CHUNK_MASK] = s;
                } else if (e & SYM256) != 0 {
                    self.r.skip_short(e & 63);
                    self.patches.push(self.ck);
                    self.chunk.bytes[self.ck & CHUNK_MASK] = 0;
                } else {
                    let (s_res, after) = t.decode_entry_slow(e, self.r, data);
                    self.r = after;
                    let s = match s_res {
                        Ok(s) => s,
                        Err(err) => {
                            if self.r.pos > data.len() && self.r.overran(data) {
                                return Err(ErrorKind::Truncated);
                            }
                            return Err(err);
                        }
                    };
                    if s == eob {
                        if self.r.pos > data.len() && self.r.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        let res = sink.flush_chunk(
                            &self.chunk.bytes,
                            self.ck,
                            self.patches.slice(),
                            true,
                        );
                        self.patches.clear();
                        self.ck = 0;
                        self.slice_rem_syms = 0;
                        self.finished = true;
                        res?;
                        return Ok(true);
                    }
                    if s > 255 {
                        self.patches.push(self.ck);
                    }
                    self.chunk.bytes[self.ck & CHUNK_MASK] = s as u8;
                }
                self.ck += 1;
                rem -= 1;
                if self.ck > CHUNK_STOP {
                    let res =
                        sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), false);
                    self.patches.clear();
                    self.ck = 0;
                    res?;
                }
            }
        }
        self.slice_rem_syms = 0;
        self.advance_slice(data.len())?;
        Ok(false)
    }

    #[inline(never)]
    fn resolve_slow_one<S: ChunkSink>(
        &mut self,
        e_u32: u32,
        is_u16: bool,
        data: &[u8],
        sink: &mut S,
    ) -> Result<bool, ErrorKind> {
        let t = &self.tables[self.cur_group];
        let eob = t.eob;
        let s = if !is_u16 && (e_u32 & SYM256) != 0 {
            self.r.skip_short(e_u32 & 63);
            256u16
        } else {
            let (s_res, after) = if is_u16 {
                t.decode_canonical_slow(self.r, data)
            } else {
                t.decode_entry_slow(e_u32, self.r, data)
            };
            self.r = after;
            match s_res {
                Ok(s) => s,
                Err(err) => {
                    if self.r.pos > data.len() && self.r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
        };
        if s == eob {
            if self.r.pos > data.len() && self.r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            let res = sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), true);
            self.patches.clear();
            self.ck = 0;
            self.slice_rem_syms = 0;
            self.finished = true;
            res?;
            return Ok(true);
        }
        if s > 255 {
            self.patches.push(self.ck);
        }
        self.chunk.bytes[self.ck & CHUNK_MASK] = s as u8;
        self.ck += 1;
        self.slice_rem_syms -= 1;
        if self.ck > CHUNK_STOP {
            let res = sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), false);
            self.patches.clear();
            self.ck = 0;
            res?;
        }
        Ok(false)
    }

    /// Finish decoding this lane solo (used for unpaired tail blocks, `> L1_GATE` fallback,
    /// and after the sibling lane reaches EOB).
    #[inline(never)]
    pub fn decode_solo<S: ChunkSink>(
        &mut self,
        data: &[u8],
        sink: &mut S,
    ) -> Result<DecodedBlockEnd, ErrorKind> {
        let meta = self.meta.expect("parse_header called before decode_solo");
        if self.finished {
            return Ok(DecodedBlockEnd {
                crc: meta.crc,
                orig_ptr: meta.orig_ptr,
                end_bit: self.r.bit_pos(),
                used_tables: meta.used_tables,
                all_single: meta.all_single,
            });
        }
        if self.slice_rem_syms == 0 {
            self.advance_slice(data.len())?;
        }
        let mut pos = self.r.pos;
        let mut buf = self.r.buf;
        let mut live = self.r.live;

        loop {
            let has_u16 = self.tables[self.cur_group].has_u16;
            let is_multi = self.tables[self.cur_group].multi;
            let thresh = if has_u16 || !is_multi {
                SINGLE_STEPS
            } else {
                BATCH_SYMS
            };

            if self.slice_rem_syms < thresh {
                self.r = Reg { buf, live, pos };
                if self.finish_short_tail(data, sink)? {
                    return Ok(DecodedBlockEnd {
                        crc: meta.crc,
                        orig_ptr: meta.orig_ptr,
                        end_bit: self.r.bit_pos(),
                        used_tables: meta.used_tables,
                        all_single: meta.all_single,
                    });
                }
                pos = self.r.pos;
                buf = self.r.buf;
                live = self.r.live;
                continue;
            }

            let stop_ck = (self.ck + (self.slice_rem_syms - thresh)).min(CHUNK_STOP);
            let before_ck = self.ck;
            let mut ck = self.ck;
            let mut slow_entry: Option<(u32, bool)> = None;

            if has_u16 {
                let lut = &self.tables[self.cur_group].lut16;
                refill_fast(data, &mut pos, &mut buf, &mut live);
                while ck <= stop_ck {
                    let b: &mut [u8; 4] = (&mut self.chunk.bytes[ck..ck + 4]).try_into().unwrap();
                    let e0 = lut[(buf >> (64 - LUT_BITS)) as usize];
                    if (e0 as i16) < 0 {
                        buf = buf.wrapping_shl(e0 as u32);
                        live -= (e0 & 15) as u32;
                        b[0] = (e0 >> 6) as u8;
                    } else {
                        slow_entry = Some((e0 as u32, true));
                        break;
                    }
                    let e1 = lut[(buf >> (64 - LUT_BITS)) as usize];
                    if (e1 as i16) < 0 {
                        buf = buf.wrapping_shl(e1 as u32);
                        live -= (e1 & 15) as u32;
                        b[1] = (e1 >> 6) as u8;
                    } else {
                        ck += 1;
                        slow_entry = Some((e1 as u32, true));
                        break;
                    }
                    let e2 = lut[(buf >> (64 - LUT_BITS)) as usize];
                    if (e2 as i16) < 0 {
                        buf = buf.wrapping_shl(e2 as u32);
                        live -= (e2 & 15) as u32;
                        b[2] = (e2 >> 6) as u8;
                    } else {
                        ck += 2;
                        slow_entry = Some((e2 as u32, true));
                        break;
                    }
                    let e3 = lut[(buf >> (64 - LUT_BITS)) as usize];
                    refill_fast(data, &mut pos, &mut buf, &mut live);
                    if (e3 as i16) < 0 {
                        buf = buf.wrapping_shl(e3 as u32);
                        live -= (e3 & 15) as u32;
                        b[3] = (e3 >> 6) as u8;
                        ck += 4;
                    } else {
                        ck += 3;
                        slow_entry = Some((e3 as u32, true));
                        break;
                    }
                }
            } else if is_multi {
                let lut = &self.tables[self.cur_group].lut;
                let sub = &self.tables[self.cur_group].sub_lut;
                let eob = self.tables[self.cur_group].eob;
                refill_fast(data, &mut pos, &mut buf, &mut live);
                'multi_solo: while ck <= stop_ck {
                    let batch: &mut [u8; 20] =
                        (&mut self.chunk.bytes[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    macro_rules! mstep {
                        ($refill:expr) => {{
                            let e = lut[(buf >> (64 - LUT_BITS)) as usize];
                            if $refill {
                                refill_fast(data, &mut pos, &mut buf, &mut live);
                            }
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                buf = buf.wrapping_shl(e);
                                live -= e & 15;
                                let idx = bk & 15;
                                batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                                bk += c;
                            } else {
                                cold();
                                if let Some((np, nb, nl, sym)) =
                                    try_inline_sub_u32_safe(sub, eob, e, data, pos, buf, live)
                                {
                                    pos = np;
                                    buf = nb;
                                    live = nl;
                                    batch[bk & 15] = sym;
                                    bk += 1;
                                } else {
                                    ck += bk;
                                    slow_entry = Some((e, false));
                                    break 'multi_solo;
                                }
                            }
                        }};
                    }
                    mstep!(false);
                    mstep!(false);
                    mstep!(false);
                    mstep!(true);
                    ck += bk;
                }
            } else {
                let lut = &self.tables[self.cur_group].lut;
                let sub = &self.tables[self.cur_group].sub_lut;
                let eob = self.tables[self.cur_group].eob;
                refill_fast(data, &mut pos, &mut buf, &mut live);
                'single_solo: while ck <= stop_ck {
                    let batch: &mut [u8; 20] =
                        (&mut self.chunk.bytes[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    macro_rules! sstep {
                        ($refill:expr) => {{
                            let e = lut[(buf >> (64 - LUT_BITS)) as usize];
                            if $refill {
                                refill_fast(data, &mut pos, &mut buf, &mut live);
                            }
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                buf = buf.wrapping_shl(e);
                                live -= e & 15;
                                batch[bk & 15] = (e >> SYM1) as u8;
                                bk += 1;
                            } else {
                                cold();
                                if let Some((np, nb, nl, sym)) =
                                    try_inline_sub_u32_safe(sub, eob, e, data, pos, buf, live)
                                {
                                    pos = np;
                                    buf = nb;
                                    live = nl;
                                    batch[bk & 15] = sym;
                                    bk += 1;
                                } else {
                                    ck += bk;
                                    slow_entry = Some((e, false));
                                    break 'single_solo;
                                }
                            }
                        }};
                    }
                    sstep!(false);
                    sstep!(false);
                    sstep!(false);
                    sstep!(true);
                    ck += bk;
                }
            }

            self.ck = ck;
            self.slice_rem_syms -= ck - before_ck;
            self.r = Reg { buf, live, pos };

            if self.ck > CHUNK_STOP {
                let res = sink.flush_chunk(&self.chunk.bytes, self.ck, self.patches.slice(), false);
                self.patches.clear();
                self.ck = 0;
                res?;
            }
            if let Some((se, is_u16)) = slow_entry {
                if self.resolve_slow_one(se, is_u16, data, sink)? {
                    return Ok(DecodedBlockEnd {
                        crc: meta.crc,
                        orig_ptr: meta.orig_ptr,
                        end_bit: self.r.bit_pos(),
                        used_tables: meta.used_tables,
                        all_single: meta.all_single,
                    });
                }
            }
            pos = self.r.pos;
            buf = self.r.buf;
            live = self.r.live;
        }
    }
}

struct PairHotState {
    pos_a: usize,
    abuf: u64,
    alive: u32,
    ck_a: usize,
    stop_a: usize,
    pos_b: usize,
    bbuf: u64,
    blive: u32,
    ck_b: usize,
    stop_b: usize,
}

enum PairExit {
    Stop,
    SlowU16(bool, bool),
    SlowU32(Option<u32>, Option<u32>),
}

/// Zero-call leaf kernel for 2-lane interleaved `!multi` `u16` Huffman (`0 calls`, `0 vzeroupper`).
#[inline(never)]
fn run_pair_u16_leaf(
    data: &[u8],
    la: &[u16; LUT_LEN],
    lb: &[u16; LUT_LEN],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    st: &mut PairHotState,
) -> PairExit {
    let dlen = data.len();
    let mut pos_a = st.pos_a;
    let mut abuf = st.abuf;
    let mut alive = st.alive;
    let mut ck_a = st.ck_a;
    let stop_a = st.stop_a;

    let mut pos_b = st.pos_b;
    let mut bbuf = st.bbuf;
    let mut blive = st.blive;
    let mut ck_b = st.ck_b;
    let stop_b = st.stop_b;

    let mut exit = PairExit::Stop;

    while ck_a <= stop_a && ck_b <= stop_b {
        if pos_a + 8 > dlen || pos_b + 8 > dlen {
            break;
        }
        {
            let b = &data[pos_a..pos_a + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            abuf |= w >> alive;
            let take = (63 - alive) >> 3;
            pos_a += take as usize;
            alive += take << 3;
        }
        {
            let b = &data[pos_b..pos_b + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            bbuf |= w >> blive;
            let take = (63 - blive) >> 3;
            pos_b += take as usize;
            blive += take << 3;
        }

        macro_rules! ustep {
            ($off:expr) => {{
                let ea = la[(abuf >> (64 - LUT_BITS)) as usize];
                let eb = lb[(bbuf >> (64 - LUT_BITS)) as usize];
                if ((ea & eb) as i16) < 0 {
                    abuf = abuf.wrapping_shl(ea as u32);
                    bbuf = bbuf.wrapping_shl(eb as u32);
                    alive -= (ea & 15) as u32;
                    blive -= (eb & 15) as u32;
                    chunk_a[(ck_a + $off) & CHUNK_MASK] = (ea >> 6) as u8;
                    chunk_b[(ck_b + $off) & CHUNK_MASK] = (eb >> 6) as u8;
                } else {
                    ck_a += $off;
                    ck_b += $off;
                    let mut sa = false;
                    let mut sb = false;
                    if (ea as i16) >= 0 {
                        sa = true;
                    } else {
                        abuf = abuf.wrapping_shl(ea as u32);
                        alive -= (ea & 15) as u32;
                        chunk_a[ck_a & CHUNK_MASK] = (ea >> 6) as u8;
                        ck_a += 1;
                    }
                    if (eb as i16) >= 0 {
                        sb = true;
                    } else {
                        bbuf = bbuf.wrapping_shl(eb as u32);
                        blive -= (eb & 15) as u32;
                        chunk_b[ck_b & CHUNK_MASK] = (eb >> 6) as u8;
                        ck_b += 1;
                    }
                    exit = PairExit::SlowU16(sa, sb);
                    break;
                }
            }};
        }
        ustep!(0);
        ustep!(1);
        ustep!(2);
        ustep!(3);
        ck_a += 4;
        ck_b += 4;
    }

    st.pos_a = pos_a;
    st.abuf = abuf;
    st.alive = alive;
    st.ck_a = ck_a;
    st.pos_b = pos_b;
    st.bbuf = bbuf;
    st.blive = blive;
    st.ck_b = ck_b;
    exit
}

/// Zero-call leaf kernel for 2-lane interleaved K=3 `u32` multi-symbol Huffman (`0 calls`,
/// `0 vzeroupper`, minimal stack spills).
#[inline(never)]
fn run_pair_u32_multi_leaf(
    data: &[u8],
    la: &[u32; LUT_LEN],
    lb: &[u32; LUT_LEN],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    st: &mut PairHotState,
) -> PairExit {
    let dlen = data.len();
    let mut pos_a = st.pos_a;
    let mut abuf = st.abuf;
    let mut alive = st.alive;
    let mut ck_a = st.ck_a;
    let stop_a = st.stop_a;

    let mut pos_b = st.pos_b;
    let mut bbuf = st.bbuf;
    let mut blive = st.blive;
    let mut ck_b = st.ck_b;
    let stop_b = st.stop_b;

    let mut exit = PairExit::Stop;

    while ck_a <= stop_a && ck_b <= stop_b {
        if pos_a + 8 > dlen || pos_b + 8 > dlen {
            break;
        }
        {
            let b = &data[pos_a..pos_a + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            abuf |= w >> alive;
            let take = (63 - alive) >> 3;
            pos_a += take as usize;
            alive += take << 3;
        }
        {
            let b = &data[pos_b..pos_b + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            bbuf |= w >> blive;
            let take = (63 - blive) >> 3;
            pos_b += take as usize;
            blive += take << 3;
        }

        macro_rules! mstep {
            () => {{
                let ea = la[(abuf >> (64 - LUT_BITS)) as usize];
                let eb = lb[(bbuf >> (64 - LUT_BITS)) as usize];
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if ca != 0 && cb != 0 {
                    abuf = abuf.wrapping_shl(ea);
                    bbuf = bbuf.wrapping_shl(eb);
                    alive -= ea & 15;
                    blive -= eb & 15;
                    let ia = ck_a & CHUNK_MASK;
                    let ib = ck_b & CHUNK_MASK;
                    let wa = (ea >> SYM1).to_le_bytes();
                    let wb = (eb >> SYM1).to_le_bytes();
                    chunk_a[ia] = wa[0];
                    chunk_a[ia + 1] = wa[1];
                    chunk_a[ia + 2] = wa[2];
                    chunk_b[ib] = wb[0];
                    chunk_b[ib + 1] = wb[1];
                    chunk_b[ib + 2] = wb[2];
                    ck_a += ca;
                    ck_b += cb;
                } else {
                    let mut sa = None;
                    let mut sb = None;
                    if ca != 0 {
                        abuf = abuf.wrapping_shl(ea);
                        alive -= ea & 15;
                        let ia = ck_a & CHUNK_MASK;
                        let wa = (ea >> SYM1).to_le_bytes();
                        chunk_a[ia] = wa[0];
                        chunk_a[ia + 1] = wa[1];
                        chunk_a[ia + 2] = wa[2];
                        ck_a += ca;
                    } else {
                        sa = Some(ea);
                    }
                    if cb != 0 {
                        bbuf = bbuf.wrapping_shl(eb);
                        blive -= eb & 15;
                        let ib = ck_b & CHUNK_MASK;
                        let wb = (eb >> SYM1).to_le_bytes();
                        chunk_b[ib] = wb[0];
                        chunk_b[ib + 1] = wb[1];
                        chunk_b[ib + 2] = wb[2];
                        ck_b += cb;
                    } else {
                        sb = Some(eb);
                    }
                    exit = PairExit::SlowU32(sa, sb);
                    break;
                }
            }};
        }
        mstep!();
        mstep!();
        mstep!();
        mstep!();
    }

    st.pos_a = pos_a;
    st.abuf = abuf;
    st.alive = alive;
    st.ck_a = ck_a;
    st.pos_b = pos_b;
    st.bbuf = bbuf;
    st.blive = blive;
    st.ck_b = ck_b;
    exit
}

/// Zero-call leaf kernel for 2-lane interleaved single-symbol `u32` Huffman.
#[inline(never)]
fn run_pair_u32_single_leaf(
    data: &[u8],
    la: &[u32; LUT_LEN],
    lb: &[u32; LUT_LEN],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    st: &mut PairHotState,
) -> PairExit {
    let dlen = data.len();
    let mut pos_a = st.pos_a;
    let mut abuf = st.abuf;
    let mut alive = st.alive;
    let mut ck_a = st.ck_a;
    let stop_a = st.stop_a;

    let mut pos_b = st.pos_b;
    let mut bbuf = st.bbuf;
    let mut blive = st.blive;
    let mut ck_b = st.ck_b;
    let stop_b = st.stop_b;

    let mut exit = PairExit::Stop;

    while ck_a <= stop_a && ck_b <= stop_b {
        if pos_a + 8 > dlen || pos_b + 8 > dlen {
            break;
        }
        {
            let b = &data[pos_a..pos_a + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            abuf |= w >> alive;
            let take = (63 - alive) >> 3;
            pos_a += take as usize;
            alive += take << 3;
        }
        {
            let b = &data[pos_b..pos_b + 8];
            let w = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            bbuf |= w >> blive;
            let take = (63 - blive) >> 3;
            pos_b += take as usize;
            blive += take << 3;
        }

        macro_rules! sstep {
            ($off:expr) => {{
                let ea = la[(abuf >> (64 - LUT_BITS)) as usize];
                let eb = lb[(bbuf >> (64 - LUT_BITS)) as usize];
                let ca = ea >> CNT_SH;
                let cb = eb >> CNT_SH;
                if ca != 0 && cb != 0 {
                    abuf = abuf.wrapping_shl(ea);
                    bbuf = bbuf.wrapping_shl(eb);
                    alive -= ea & 15;
                    blive -= eb & 15;
                    chunk_a[(ck_a + $off) & CHUNK_MASK] = (ea >> SYM1) as u8;
                    chunk_b[(ck_b + $off) & CHUNK_MASK] = (eb >> SYM1) as u8;
                } else {
                    ck_a += $off;
                    ck_b += $off;
                    let mut sa = None;
                    let mut sb = None;
                    if ca != 0 {
                        abuf = abuf.wrapping_shl(ea);
                        alive -= ea & 15;
                        chunk_a[ck_a & CHUNK_MASK] = (ea >> SYM1) as u8;
                        ck_a += 1;
                    } else {
                        sa = Some(ea);
                    }
                    if cb != 0 {
                        bbuf = bbuf.wrapping_shl(eb);
                        blive -= eb & 15;
                        chunk_b[ck_b & CHUNK_MASK] = (eb >> SYM1) as u8;
                        ck_b += 1;
                    } else {
                        sb = Some(eb);
                    }
                    exit = PairExit::SlowU32(sa, sb);
                    break;
                }
            }};
        }
        sstep!(0);
        sstep!(1);
        sstep!(2);
        sstep!(3);
        ck_a += 4;
        ck_b += 4;
    }

    st.pos_a = pos_a;
    st.abuf = abuf;
    st.alive = alive;
    st.ck_a = ck_a;
    st.pos_b = pos_b;
    st.bbuf = bbuf;
    st.blive = blive;
    st.ck_b = ck_b;
    exit
}

/// Zero-selector-boundary lockstep 2-lane interleaved `!multi` `u16` Huffman driver (`24 KiB` for
/// 12 tables < 32 KiB L1d). Both lanes MUST have `has_u16 == true` on all used tables.
#[inline(never)]
pub fn drive_pair_u16_safe<S: ChunkSink>(
    a: &mut LaneScratch,
    b: &mut LaneScratch,
    data: &[u8],
    sink_a: &mut S,
    sink_b: &mut S,
) -> Result<(), ErrorKind> {
    if a.slice_rem_syms == 0 {
        a.advance_slice(data.len())?;
    }
    if b.slice_rem_syms == 0 {
        if let Err(e) = b.advance_slice(data.len()) {
            b.failed = Some(e);
            return Ok(());
        }
    }
    a.r.refill(data);
    b.r.refill(data);

    loop {
        if a.finished || b.finished || a.slice_check_overran || b.slice_check_overran {
            break;
        }
        if a.r.pos + 8 > data.len() || b.r.pos + 8 > data.len() {
            break;
        }
        if a.slice_rem_syms < SINGLE_STEPS {
            if a.finish_short_tail(data, sink_a)? {
                break;
            }
            a.r.refill(data);
            continue;
        }
        if b.slice_rem_syms < SINGLE_STEPS {
            match b.finish_short_tail(data, sink_b) {
                Ok(true) => break,
                Ok(false) => {
                    b.r.refill(data);
                    continue;
                }
                Err(e) => {
                    b.failed = Some(e);
                    break;
                }
            }
        }

        let before_a = a.ck;
        let before_b = b.ck;
        let mut st = PairHotState {
            pos_a: a.r.pos,
            abuf: a.r.buf,
            alive: a.r.live,
            ck_a: a.ck,
            stop_a: (a.ck + (a.slice_rem_syms - SINGLE_STEPS)).min(CHUNK_STOP),
            pos_b: b.r.pos,
            bbuf: b.r.buf,
            blive: b.r.live,
            ck_b: b.ck,
            stop_b: (b.ck + (b.slice_rem_syms - SINGLE_STEPS)).min(CHUNK_STOP),
        };
        let exit = run_pair_u16_leaf(
            data,
            &a.tables[a.cur_group].lut16,
            &b.tables[b.cur_group].lut16,
            &mut a.chunk.bytes,
            &mut b.chunk.bytes,
            &mut st,
        );
        a.r = Reg {
            buf: st.abuf,
            live: st.alive,
            pos: st.pos_a,
        };
        b.r = Reg {
            buf: st.bbuf,
            live: st.blive,
            pos: st.pos_b,
        };
        a.ck = st.ck_a;
        b.ck = st.ck_b;
        a.slice_rem_syms -= a.ck - before_a;
        b.slice_rem_syms -= b.ck - before_b;

        if a.ck > CHUNK_STOP {
            let res = sink_a.flush_chunk(&a.chunk.bytes, a.ck, a.patches.slice(), false);
            a.patches.clear();
            a.ck = 0;
            res?;
        }
        if b.ck > CHUNK_STOP {
            let res = sink_b.flush_chunk(&b.chunk.bytes, b.ck, b.patches.slice(), false);
            b.patches.clear();
            b.ck = 0;
            if let Err(e) = res {
                b.failed = Some(e);
                break;
            }
        }
        if let PairExit::SlowU16(sa, sb) = exit {
            if sa && a.resolve_slow_one(0, true, data, sink_a)? {
                break;
            }
            if sb {
                match b.resolve_slow_one(0, true, data, sink_b) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => {
                        b.failed = Some(e);
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Zero-selector-boundary lockstep 2-lane interleaved K=3 `u32` Huffman driver dispatching into
/// zero-call leaf kernels (`run_pair_u32_multi_leaf` / `run_pair_u32_single_leaf`).
#[inline(never)]
pub fn drive_pair_u32_safe<S: ChunkSink>(
    a: &mut LaneScratch,
    b: &mut LaneScratch,
    data: &[u8],
    sink_a: &mut S,
    sink_b: &mut S,
) -> Result<(), ErrorKind> {
    if a.slice_rem_syms == 0 {
        a.advance_slice(data.len())?;
    }
    if b.slice_rem_syms == 0 {
        if let Err(e) = b.advance_slice(data.len()) {
            b.failed = Some(e);
            return Ok(());
        }
    }
    a.r.refill(data);
    b.r.refill(data);

    loop {
        if a.finished || b.finished || a.slice_check_overran || b.slice_check_overran {
            break;
        }
        if a.r.pos + 8 > data.len() || b.r.pos + 8 > data.len() {
            break;
        }
        let ta_multi = a.tables[a.cur_group].multi;
        let tb_multi = b.tables[b.cur_group].multi;
        let both_single = !ta_multi && !tb_multi;
        let thresh = if both_single {
            SINGLE_STEPS
        } else {
            BATCH_SYMS
        };

        if a.slice_rem_syms < thresh {
            if a.finish_short_tail(data, sink_a)? {
                break;
            }
            a.r.refill(data);
            continue;
        }
        if b.slice_rem_syms < thresh {
            match b.finish_short_tail(data, sink_b) {
                Ok(true) => break,
                Ok(false) => {
                    b.r.refill(data);
                    continue;
                }
                Err(e) => {
                    b.failed = Some(e);
                    break;
                }
            }
        }

        let before_a = a.ck;
        let before_b = b.ck;
        let mut st = PairHotState {
            pos_a: a.r.pos,
            abuf: a.r.buf,
            alive: a.r.live,
            ck_a: a.ck,
            stop_a: (a.ck + (a.slice_rem_syms - thresh)).min(CHUNK_STOP),
            pos_b: b.r.pos,
            bbuf: b.r.buf,
            blive: b.r.live,
            ck_b: b.ck,
            stop_b: (b.ck + (b.slice_rem_syms - thresh)).min(CHUNK_STOP),
        };
        let exit = if both_single {
            run_pair_u32_single_leaf(
                data,
                &a.tables[a.cur_group].lut,
                &b.tables[b.cur_group].lut,
                &mut a.chunk.bytes,
                &mut b.chunk.bytes,
                &mut st,
            )
        } else {
            run_pair_u32_multi_leaf(
                data,
                &a.tables[a.cur_group].lut,
                &b.tables[b.cur_group].lut,
                &mut a.chunk.bytes,
                &mut b.chunk.bytes,
                &mut st,
            )
        };

        a.r = Reg {
            buf: st.abuf,
            live: st.alive,
            pos: st.pos_a,
        };
        b.r = Reg {
            buf: st.bbuf,
            live: st.blive,
            pos: st.pos_b,
        };
        a.ck = st.ck_a;
        b.ck = st.ck_b;
        a.slice_rem_syms -= a.ck - before_a;
        b.slice_rem_syms -= b.ck - before_b;

        if a.ck > CHUNK_STOP {
            let res = sink_a.flush_chunk(&a.chunk.bytes, a.ck, a.patches.slice(), false);
            a.patches.clear();
            a.ck = 0;
            res?;
        }
        if b.ck > CHUNK_STOP {
            let res = sink_b.flush_chunk(&b.chunk.bytes, b.ck, b.patches.slice(), false);
            b.patches.clear();
            b.ck = 0;
            if let Err(e) = res {
                b.failed = Some(e);
                break;
            }
        }
        if let PairExit::SlowU32(sa, sb) = exit {
            if let Some(ea) = sa {
                if let Some((np, nb, nl, sym)) = try_inline_sub_u32_safe(
                    &a.tables[a.cur_group].sub_lut,
                    a.tables[a.cur_group].eob,
                    ea,
                    data,
                    a.r.pos,
                    a.r.buf,
                    a.r.live,
                ) {
                    a.r = Reg {
                        buf: nb,
                        live: nl,
                        pos: np,
                    };
                    a.chunk.bytes[a.ck & CHUNK_MASK] = sym;
                    a.ck += 1;
                    a.slice_rem_syms -= 1;
                } else if a.resolve_slow_one(ea, false, data, sink_a)? {
                    break;
                }
            }
            if let Some(eb) = sb {
                if let Some((np, nb, nl, sym)) = try_inline_sub_u32_safe(
                    &b.tables[b.cur_group].sub_lut,
                    b.tables[b.cur_group].eob,
                    eb,
                    data,
                    b.r.pos,
                    b.r.buf,
                    b.r.live,
                ) {
                    b.r = Reg {
                        buf: nb,
                        live: nl,
                        pos: np,
                    };
                    b.chunk.bytes[b.ck & CHUNK_MASK] = sym;
                    b.ck += 1;
                    b.slice_rem_syms -= 1;
                } else {
                    match b.resolve_slow_one(eb, false, data, sink_b) {
                        Ok(true) => break,
                        Ok(false) => {}
                        Err(e) => {
                            b.failed = Some(e);
                            break;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Compact `u8` symbol staging buffer (for `A4_bp_u8_staged` L2-residency control):
/// stores `syms: Vec<u8>` + sparse `pos256: Vec<u32>` so 2-lane Huffman runs with zero
/// simultaneous dual-`OutQ16` L2 contention, then replays 4 KiB chunks into one `StreamOpenSinkFast`.
pub struct SymBufU8 {
    pub syms: Vec<u8>,
    pub pos256: Vec<u32>,
    pub seq_to_unseq: [u8; 256],
    pub n_in_use: usize,
    pub max_len: usize,
    pub n_sel: usize,
}

impl Default for SymBufU8 {
    fn default() -> Self {
        Self {
            syms: Vec::new(),
            pos256: Vec::new(),
            seq_to_unseq: [0u8; 256],
            n_in_use: 0,
            max_len: 0,
            n_sel: 0,
        }
    }
}

impl SymBufU8 {
    pub fn heap_bytes(&self) -> usize {
        self.syms.capacity() + self.pos256.capacity() * 4
    }

    pub fn replay_into<S: ChunkSink>(&self, sink: &mut S) -> Result<(), ErrorKind> {
        sink.begin_block(&self.seq_to_unseq, self.n_in_use, self.max_len, self.n_sel);
        let mut chunk = AlignedChunk::default();
        let mut patches = LocalPatches::default();
        let total = self.syms.len();
        let mut p_idx = 0usize;
        let mut off = 0usize;
        if total == 0 {
            return sink.flush_chunk(&chunk.bytes, 0, &[], true);
        }
        while off < total {
            let take = (total - off).min(4096);
            let is_final = off + take == total;
            chunk.bytes[..take].copy_from_slice(&self.syms[off..off + take]);
            patches.clear();
            let end = (off + take) as u32;
            while p_idx < self.pos256.len() && self.pos256[p_idx] < end {
                patches.push(self.pos256[p_idx] as usize - off);
                p_idx += 1;
            }
            sink.flush_chunk(&chunk.bytes, take, patches.slice(), is_final)?;
            off += take;
        }
        Ok(())
    }
}

impl ChunkSink for SymBufU8 {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    ) {
        self.syms.clear();
        self.pos256.clear();
        self.seq_to_unseq = *seq_to_unseq;
        self.n_in_use = n_in_use;
        self.max_len = max_len;
        self.n_sel = n_sel;
        let est = n_sel.saturating_mul(50).min(max_len + 4096);
        if self.syms.capacity() < est {
            self.syms.reserve(est - self.syms.capacity());
        }
    }

    fn flush_chunk(
        &mut self,
        chunk: &[u8; CHUNK_LEN],
        len: usize,
        patches: &[u16],
        _is_final: bool,
    ) -> Result<(), ErrorKind> {
        let base = self.syms.len() as u32;
        self.syms.extend_from_slice(&chunk[..len]);
        for &p in patches {
            self.pos256.push(base + p as u32);
        }
        Ok(())
    }
}
