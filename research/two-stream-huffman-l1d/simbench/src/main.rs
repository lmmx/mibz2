//! Coffee Lake OoO cycle benchmark (traced with e1a43808 cfe-sim) comparing:
//!   mark 1: u32_b10_1s       (shipped B=10 u32 K=3 single-stream, 24 KiB/blk)
//!   mark 2: u32_b10_2s       (naive B=10 u32 K=3 two-stream, 48 KiB > 32 KiB L1d)
//!   mark 3: u32_b9_2s        (L84 B=9 u32 K=3 two-stream, 24 KiB <= 32 KiB L1d)
//!   mark 4: u16_a2_1s_pdep   (compact B=10 u16 A2(16,8,8) single-stream, 12 KiB/blk)
//!   mark 5: u16_a2_2s_pdep   (compact B=10 u16 A2(16,8,8) two-stream, 24 KiB <= 32 KiB L1d, BMI2 pdep)
//!   mark 6: u16_a2_2s_alu    (compact B=10 u16 A2(16,8,8) two-stream, portable shift/mask ALU)
//!   mark 7: u16_a2_2s_split  (compact B=10 u16 A2 two-stream with branch-per-kind unpack, no pdep/masks)
//!   mark 8: u16_k1_2s_nomulti (when !multi, 1-symbol B=10 u16 two-stream, 24 KiB)
//!   mark 9: u16_a2_build     (table construction for 2 blocks)
//!   mark 10: u32_b10_build   (shipped table construction for 2 blocks)
//!
//! All variants cross-checked symbol-exact against `mibz2::block::read_item`.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use std::arch::x86_64::_pdep_u32;
use std::env;
use std::fs;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

// CFE_TRACE marker protocol matching e1a43808 compressed-front-end/sim/
static PAD: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];
static PLUS: AtomicU32 = AtomicU32::new(u32::MAX);

fn trace_init(plus: u32) {
    let Some(file) = env::var_os("CFE_TRACE") else { return };
    if PLUS.swap(plus, Relaxed) == u32::MAX {
        let maps = fs::read_to_string("/proc/self/maps").unwrap();
        fs::write(file, format!("{}\n{maps}end\n", PAD.as_ptr() as usize)).unwrap();
    }
}

#[inline(never)]
fn mark(id: u32) {
    let plus = PLUS.load(Relaxed);
    if plus != u32::MAX {
        PAD[if id == 0 { 0 } else { (id + plus) as usize & 255 }].store(1, Relaxed);
    }
}

const MAX_GROUPS: usize = 6;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;
const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

#[derive(Clone, Copy)]
struct Reg {
    pos: usize,
    buf: u64,
    live: u32,
}

impl Reg {
    #[inline(always)]
    fn at(data: &[u8], bit: u64) -> Self {
        let pos = (bit / 8) as usize;
        let off = (bit % 8) as u32;
        let mut r = Reg { pos, buf: 0, live: 0 };
        r.refill(data);
        if off > 0 {
            r.skip_short(off);
        }
        r
    }
    #[inline(always)]
    fn refill(&mut self, data: &[u8]) {
        if let Some(w) = data.get(self.pos..self.pos + 8) {
            let v = u64::from_be_bytes(w.try_into().unwrap());
            self.buf |= v >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take * 8;
        } else {
            *self = self.refill_slow(data);
        }
    }
    #[cold]
    #[inline(never)]
    fn refill_slow(mut self, data: &[u8]) -> Reg {
        while self.live <= 56 {
            let b = data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.buf |= (b as u64) << (56 - self.live);
            self.live += 8;
        }
        self
    }
    #[inline(always)]
    fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
    }
    #[inline(always)]
    fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        (self.buf >> (64 - n)) as u32
    }
    #[inline(always)]
    fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }
    #[inline(always)]
    fn skip_low4_no_mask(&mut self, e: u32) {
        self.buf = self.buf.wrapping_shl(e);
        self.live -= e & 15;
    }
    #[inline(always)]
    fn skip_low4_mask(&mut self, e: u32) {
        let n = e & 15;
        self.buf = self.buf.wrapping_shl(n);
        self.live -= n;
    }
}

struct Patches {
    pos: Vec<u16>,
}
impl Patches {
    fn new() -> Self { Self { pos: Vec::with_capacity(64) } }
    #[inline(always)]
    fn push(&mut self, at: usize) { self.pos.push(at as u16); }
    #[inline(always)]
    fn flush(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        out.extend_from_slice(chunk);
        self.pos.clear();
    }
}

// =========================================================================
// U32 table (supports B=10 and B=9 via const B)
// Layout matches src/huff.rs:
//   bits 0..4  : total len (1..=B)
//   bits 4..6  : 00 (so shlx needs no mask)
//   bits 6..14 : sym1
//   bits 14..22: sym2
//   bits 22..30: sym3
//   bit 26     : SYM256 (when cnt == 0)
//   bit 27     : SUB_PTR
//   bit 28     : BAD
//   bit 29     : EOB_FAST
//   bits 30..32: cnt (0=slow, 1, 2, 3)
// =========================================================================
const U32_SYM256: u32 = 1 << 26;
const U32_SUB: u32 = 1 << 27;
const U32_BAD: u32 = 1 << 28;
const U32_EOB: u32 = 1 << 29;
const U32_SYM1: u32 = 6;
const U32_CNT: u32 = 30;

#[derive(Clone)]
struct HuffU32<const N: usize> {
    lut: [u32; N],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    alpha: usize,
    eob: u16,
    multi: bool,
}

impl<const N: usize> HuffU32<N> {
    fn new() -> Self {
        Self {
            lut: [0; N],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            alpha: 0,
            eob: 0,
            multi: false,
        }
    }
    fn root_bits() -> u32 { N.trailing_zeros() }

    fn build(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        let rb = Self::root_bits();
        let alpha = lens.len();
        self.alpha = alpha;
        self.eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l { min_l = lu; }
            if lu > max_l { max_l = lu; }
        }
        self.min_len = min_l as u32;
        self.multi = build_pairs && 2 * self.min_len <= rb;
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0usize; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as usize;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let idx = pos[l as usize];
            self.perm[idx] = j as u16;
            pos[l as usize] = idx + 1;
        }
        let mut vec = 0i32;
        for i in min_l..=max_l {
            self.base[i] = vec - base[i];
            vec += counts[i];
            self.limit[i] = vec - 1;
            vec <<= 1;
        }
        // Build root LUT using canonical ranges (fast single-pass write like src/huff.rs)
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_l as u32..=rb {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a { filled_to = ((hi + 1) << (rb - zn)) as usize; }
            a = 2 * a.max(hi + 1);
        }
        let max_pair_l1 = if self.multi { rb.saturating_sub(self.min_len) } else { 0 };
        for zn in min_l as u32..=rb {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p { continue; }
            let sh = (rb - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = rb - zn;
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha as i32).contains(&idx).then(|| self.perm[idx as usize]);
                let e = match s {
                    Some(s) if s == self.eob => U32_EOB | zn,
                    Some(256) => U32_SYM256 | zn,
                    Some(s) => (1u32 << U32_CNT) | ((s as u32) << U32_SYM1) | zn,
                    None => U32_BAD,
                };
                if !pairable || (e >> U32_CNT) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> U32_SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << U32_SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *d = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u32 << U32_CNT) | (s1 << U32_SYM1);
                let mut sub_pos = 0usize;
                for l2 in self.min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 { continue; }
                    let sh2 = (max_l2 - l2) as usize;
                    let span2 = 1usize << sh2;
                    let b2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - b2;
                        let s2 = (0..alpha as i32).contains(&idx2).then(|| self.perm[idx2 as usize]);
                        let entry = match s2 {
                            Some(s2) if s2 < 256 => pair_base | ((s2 as u32) << 14) | (zn + l2),
                            _ => e,
                        };
                        self.lut[off_p + sub_pos..off_p + sub_pos + span2].fill(entry);
                        sub_pos += span2;
                    }
                }
                if sub_pos < span {
                    self.lut[off_p + sub_pos..off_p + span].fill(e);
                }
                tpl = Some((off_p, s1));
            }
        }
        // Long-code tail -> SUB_PTR or BAD
        if filled_to < N {
            self.lut[filled_to..N].fill(U32_BAD);
        }
        // Fill triples if requested and multi
        if self.multi && build_triples && 3 * self.min_len <= rb {
            let max_l1 = rb - 2 * self.min_len;
            let mask = N - 1;
            let mut end_at_len = [0usize; 11];
            for zn in self.min_len..=rb {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                let prev = end_at_len[zn as usize - 1];
                end_at_len[zn as usize] = if lo_p <= hi_p {
                    ((hi_p + 1) << (rb - zn)) as usize
                } else {
                    prev
                };
            }
            for zn in self.min_len..=max_l1 {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p { continue; }
                let sh = (rb - zn) as usize;
                let max_l2 = (rb - zn - self.min_len) as usize;
                let u_lim = end_at_len[max_l2] >> zn;
                if u_lim == 0 { continue; }
                let mut tpl: Option<(usize, u32)> = None;
                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let e0 = self.lut[off_p];
                    if (e0 >> U32_CNT) == 0 { continue; }
                    let s1 = (e0 >> U32_SYM1) & 0xff;
                    if let Some((off0, s0)) = tpl {
                        let delta = s1.wrapping_sub(s0) << U32_SYM1;
                        let (left, right) = self.lut.split_at_mut(off_p);
                        for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                            *d = s.wrapping_add(delta);
                        }
                        continue;
                    }
                    let mut u = 0usize;
                    while u < u_lim {
                        let e23 = self.lut[(u << zn) & mask];
                        let c23 = e23 >> U32_CNT;
                        if c23 < 2 { u += 1; continue; }
                        let s2 = (e23 >> U32_SYM1) & 0xff;
                        let s3 = (e23 >> 14) & 0xff;
                        let l23 = if c23 == 2 {
                            e23 & 15
                        } else {
                            (self.sym_len[s2 as usize] + self.sym_len[s3 as usize]) as u32
                        };
                        let tot = zn + l23;
                        if tot > rb { u += 1; continue; }
                        let end_u = (u + (1usize << (rb - tot))).min(u_lim);
                        let entry = (3u32 << U32_CNT) | (s3 << 22) | (s2 << 14) | (s1 << U32_SYM1) | tot;
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                        u = end_u;
                    }
                    tpl = Some((off_p, s1));
                }
            }
        }
        // Note: sub_lut intentionally omitted here only if not needed — we handle >rb via canonical fallback
        let _ = (SUB_BAD_U16, U32_SUB);
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (u16, Reg) {
        if (e & U32_EOB) != 0 {
            r.skip_short(e & 15);
            return (self.eob, r);
        }
        if (e & U32_SYM256) != 0 {
            r.skip_short(e & 15);
            return (256, r);
        }
        let mut zn = self.min_len.max(Self::root_bits() + 1);
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        let idx = zvec - self.base[zn as usize];
        (self.perm[idx as usize], r)
    }
}

// =========================================================================
// Compact U16_A2(16,8,8) table (2 KiB per group at B=10 -> 12 KiB/blk, 24 KiB for 2 blks!)
// Bit layout (u16):
//   bits 0..4  : len (1..=10)
//   bits 14..16: kind:
//     00: slow (bit 13: 0=SYM256, 1=EOB/LONG -> check bit 12: 0=EOB, 1=LONG)
//     01: K=1  (sym = bits 4..12, 0..255)
//     10: K=2  (s0 = bits 4..9 [0..31], s1 = bits 9..14 [0..31])
//     11: K=3  (s0 = bits 4..8 [0..15], s1 = bits 8..11 [0..7], s2 = bits 11..14 [0..7])
// =========================================================================
const U16_SYM256: u16 = 0x0000;
const U16_EOB: u16 = 0x2000;
const U16_LONG: u16 = 0x3000;

static PDEP_MASKS: [u32; 4] = [0, 0x0000_00ff, 0x0000_1f1f, 0x0007_070f];

#[derive(Clone)]
struct HuffU16 {
    lut: [u16; 1024],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    alpha: usize,
    eob: u16,
    multi: bool,
}

impl HuffU16 {
    fn new() -> Self {
        Self {
            lut: [0; 1024],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            alpha: 0,
            eob: 0,
            multi: false,
        }
    }

    fn build(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        const RB: u32 = 10;
        let alpha = lens.len();
        self.alpha = alpha;
        self.eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l { min_l = lu; }
            if lu > max_l { max_l = lu; }
        }
        self.min_len = min_l as u32;
        self.multi = build_pairs && 2 * self.min_len <= RB;
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0usize; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as usize;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let idx = pos[l as usize];
            self.perm[idx] = j as u16;
            pos[l as usize] = idx + 1;
        }
        let mut vec = 0i32;
        for i in min_l..=max_l {
            self.base[i] = vec - base[i];
            vec += counts[i];
            self.limit[i] = vec - 1;
            vec <<= 1;
        }
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_l as u32..=RB {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a { filled_to = ((hi + 1) << (RB - zn)) as usize; }
            a = 2 * a.max(hi + 1);
        }
        let max_pair_l1 = if self.multi { RB.saturating_sub(self.min_len) } else { 0 };
        for zn in min_l as u32..=RB {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p { continue; }
            let sh = (RB - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = RB - zn;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha as i32).contains(&idx).then(|| self.perm[idx as usize]);
                let e = match s {
                    Some(s) if s == self.eob => U16_EOB | zn as u16,
                    Some(256) => U16_SYM256 | zn as u16,
                    Some(s) => (1u16 << 14) | ((s as u16) << 4) | zn as u16,
                    None => U16_LONG,
                };
                if !pairable || (e >> 14) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = ((e >> 4) & 0xff) as u16;
                if s1 >= 32 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let pair_base = (2u16 << 14) | (s1 << 4);
                let mut sub_pos = 0usize;
                for l2 in self.min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 { continue; }
                    let sh2 = (max_l2 - l2) as usize;
                    let span2 = 1usize << sh2;
                    let b2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - b2;
                        let s2 = (0..alpha as i32).contains(&idx2).then(|| self.perm[idx2 as usize]);
                        let entry = match s2 {
                            Some(s2) if s2 < 32 && s2 != self.eob => pair_base | (s2 << 9) | (zn + l2) as u16,
                            _ => e,
                        };
                        self.lut[off_p + sub_pos..off_p + sub_pos + span2].fill(entry);
                        sub_pos += span2;
                    }
                }
                if sub_pos < span {
                    self.lut[off_p + sub_pos..off_p + span].fill(e);
                }
            }
        }
        if filled_to < 1024 {
            self.lut[filled_to..1024].fill(U16_LONG);
        }
        if self.multi && build_triples && 3 * self.min_len <= RB {
            let max_l1 = RB - 2 * self.min_len;
            let mut end_at_len = [0usize; 11];
            for zn in self.min_len..=RB {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                let prev = end_at_len[zn as usize - 1];
                end_at_len[zn as usize] = if lo_p <= hi_p {
                    ((hi_p + 1) << (RB - zn)) as usize
                } else {
                    prev
                };
            }
            for zn in self.min_len..=max_l1 {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p { continue; }
                let sh = (RB - zn) as usize;
                let max_l2 = (RB - zn - self.min_len) as usize;
                let u_lim = end_at_len[max_l2] >> zn;
                if u_lim == 0 { continue; }
                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let e0 = self.lut[off_p];
                    if (e0 >> 14) == 0 { continue; }
                    let s1 = (e0 >> 4) & if (e0 >> 14) == 1 { 0xff } else { 0x1f };
                    if s1 >= 16 { continue; }
                    let mut u = 0usize;
                    while u < u_lim {
                        let e23 = self.lut[(u << zn) & 1023];
                        let c23 = e23 >> 14;
                        if c23 < 2 { u += 1; continue; }
                        let (s2, s3, l23) = if c23 == 2 {
                            ((e23 >> 4) & 0x1f, (e23 >> 9) & 0x1f, (e23 & 15) as u32)
                        } else {
                            let a = (e23 >> 4) & 0x0f;
                            let b = (e23 >> 8) & 0x07;
                            (a, b, (self.sym_len[a as usize] + self.sym_len[b as usize]) as u32)
                        };
                        if s2 >= 8 || s3 >= 8 { u += 1; continue; }
                        let tot = zn + l23;
                        if tot > RB { u += 1; continue; }
                        let end_u = (u + (1usize << (RB - tot))).min(u_lim);
                        let entry = (3u16 << 14) | (s3 << 11) | (s2 << 8) | (s1 << 4) | tot as u16;
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                        u = end_u;
                    }
                }
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, e: u16, mut r: Reg, data: &[u8]) -> (u16, Reg) {
        if (e & 0x3000) == U16_EOB {
            r.skip_short((e & 15) as u32);
            return (self.eob, r);
        }
        if (e & 0x3000) == U16_SYM256 {
            r.skip_short((e & 15) as u32);
            return (256, r);
        }
        let mut zn = self.min_len.max(11);
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        let idx = zvec - self.base[zn as usize];
        (self.perm[idx as usize], r)
    }
}

// =========================================================================
// Block loader
// =========================================================================
struct Blk {
    n_groups: usize,
    n_sel: usize,
    alpha: usize,
    eob: u16,
    used_groups: u8,
    runs: Vec<(u8, u32)>,
    lens: Vec<Vec<u8>>,
    data_start_bit: u64,
    expected: Vec<u16>,
}

fn load_blocks(data: &[u8], limit: usize) -> Vec<Blk> {
    let total_bits = data.len() as u64 * 8;
    let mut bit = (0..total_bits - 48)
        .find(|&i| {
            let mut br = Bits::at(data, i);
            ((br.bits(24) as u64) << 24) | (br.bits(24) as u64) == BLOCK_MAGIC
        })
        .unwrap();
    let mut out = Vec::new();
    while bit + 48 < total_bits && out.len() < limit {
        let mut br = Bits::at(data, bit);
        let magic = ((br.bits(24) as u64) << 24) | (br.bits(24) as u64);
        if magic == 0x1772_4538_5090 {
            bit = (br.bit_pos() + 32).div_ceil(8) * 8;
            continue;
        }
        if magic != BLOCK_MAGIC { bit += 1; continue; }
        let start_bit = bit;
        let _crc = br.bits(32);
        let _rand = br.bits(1);
        let _orig = br.bits(24);
        let in_use16 = br.bits(16);
        let mut n_in_use = 0usize;
        for i in 0..16 {
            if (in_use16 & (1 << (15 - i))) != 0 {
                n_in_use += br.bits(16).count_ones() as usize;
            }
        }
        let alpha = n_in_use + 2;
        let eob = (alpha - 1) as u16;
        let n_groups = br.bits(3) as usize;
        let n_sel = br.bits(15) as usize;
        let mut pos_mtf = [0u8, 1, 2, 3, 4, 5];
        let mut runs: Vec<(u8, u32)> = Vec::new();
        let mut used_groups = 0u8;
        for _ in 0..n_sel {
            let mut j = 0usize;
            while br.bits(1) != 0 { j += 1; }
            let g = pos_mtf[j];
            for k in (1..=j).rev() { pos_mtf[k] = pos_mtf[k - 1]; }
            pos_mtf[0] = g;
            used_groups |= 1 << g;
            if let Some(last) = runs.last_mut() {
                if last.0 == g { last.1 += 1; continue; }
            }
            runs.push((g, 1));
        }
        let mut lens = Vec::with_capacity(n_groups);
        for _ in 0..n_groups {
            let mut curr = br.bits(5) as i32;
            let mut gl = Vec::with_capacity(alpha);
            for _ in 0..alpha {
                loop {
                    if br.bits(1) == 0 { break; }
                    if br.bits(1) == 0 { curr += 1; } else { curr -= 1; }
                }
                gl.push(curr as u8);
            }
            lens.push(gl);
        }
        let data_start_bit = br.bit_pos();
        let mut br_chk = Bits::at(data, start_bit);
        let Ok(Item::Block(mb)) = read_item(&mut br_chk, 9, Vec::new()) else { break };
        bit = br_chk.bit_pos();
        if n_sel >= 64 {
            out.push(Blk {
                n_groups, n_sel, alpha, eob, used_groups, runs, lens, data_start_bit,
                expected: mb.syms.iter().copied().collect(),
            });
        }
    }
    out
}

// =========================================================================
// Single-stream U32 decode
// =========================================================================
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_1s<const N: usize>(
    tables: &[HuffU32<N>; MAX_GROUPS],
    blk: &Blk,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut Vec<u8>,
) -> u16 {
    let rb = HuffU32::<N>::root_bits();
    let mut r = Reg::at(data, blk.data_start_bit);
    let mut ck = 0usize;
    let eob = blk.eob;
    for &(g, count) in &blk.runs {
        let t = &tables[g as usize];
        let mut rem = count as usize * GROUP;
        r.refill(data);
        macro_rules! step {
            ($batch:ident, $bk:ident, $refill:expr) => {{
                let e = t.lut[r.peek_live(rb) as usize];
                if $refill { r.refill(data); }
                let c = (e >> U32_CNT) as usize;
                if c != 0 {
                    r.skip_low4_no_mask(e);
                    let idx = $bk & 15;
                    $batch[idx..idx + 4].copy_from_slice(&(e >> U32_SYM1).to_le_bytes());
                    $bk += c;
                } else {
                    let (s, nr) = t.decode_slow(e, r, data);
                    r = nr;
                    if s == eob {
                        patches.flush(&chunk[..ck + $bk], out);
                        return s;
                    }
                    if s > 255 { patches.push(ck + $bk); }
                    $batch[$bk & 15] = s as u8;
                    $bk += 1;
                }
            }};
        }
        while rem >= 12 {
            let stop_ck = (ck + (rem - 12)).min(CHUNK_STOP);
            let before = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                step!(batch, bk, false);
                step!(batch, bk, false);
                step!(batch, bk, false);
                step!(batch, bk, true);
                ck += bk;
            }
            rem -= ck - before;
            if ck > CHUNK_STOP { patches.flush(&chunk[..ck], out); ck = 0; }
        }
        while rem >= 3 {
            if r.live < rb { r.refill(data); }
            let e = t.lut[r.peek_live(rb) as usize];
            let c = (e >> U32_CNT) as usize;
            if c != 0 {
                r.skip_low4_no_mask(e);
                let idx = ck & CHUNK_MASK;
                chunk[idx..idx + 4].copy_from_slice(&(e >> U32_SYM1).to_le_bytes());
                ck += c;
                rem -= c;
            } else {
                let (s, nr) = t.decode_slow(e, r, data);
                r = nr;
                if s == eob { patches.flush(&chunk[..ck], out); return s; }
                if s > 255 { patches.push(ck); }
                chunk[ck & CHUNK_MASK] = s as u8;
                ck += 1;
                rem -= 1;
            }
        }
        while rem > 0 {
            let e = t.lut[r.peek(data, rb) as usize];
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                r.skip_short(t.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t.decode_slow(e, r, data);
                r = nr;
                if s == eob { patches.flush(&chunk[..ck], out); return s; }
                if s > 255 { patches.push(ck); }
                chunk[ck & CHUNK_MASK] = s as u8;
            }
            ck += 1;
            rem -= 1;
        }
        if ck > CHUNK_STOP { patches.flush(&chunk[..ck], out); ck = 0; }
    }
    patches.flush(&chunk[..ck], out);
    eob
}

// =========================================================================
// Two-stream interleaved U32 decode (for both B=10 and B=9)
// =========================================================================
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_2s<const N: usize>(
    ta: &[HuffU32<N>; MAX_GROUPS],
    tb: &[HuffU32<N>; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let rb = HuffU32::<N>::root_bits();
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let mut cka = 0usize;
    let mut ckb = 0usize;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    macro_rules! step_lane {
        ($t:expr, $r:expr, $ck:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $refill:expr) => {{
            let e = $t.lut[$r.peek_live(rb) as usize];
            if $refill { $r.refill(data); }
            let cnt = (e >> U32_CNT) as usize;
            if cnt != 0 {
                $r.skip_low4_no_mask(e);
                let idx = $ck & CHUNK_MASK;
                $c[idx..idx + 4].copy_from_slice(&(e >> U32_SYM1).to_le_bytes());
                $ck += cnt;
            } else {
                let (s, nr) = $t.decode_slow(e, $r, data);
                $r = nr;
                if s == $eob {
                    $p.flush(&$c[..$ck], $o);
                    $ck = 0;
                    $done = true;
                } else {
                    if s > 255 { $p.push($ck); }
                    $c[$ck & CHUNK_MASK] = s as u8;
                    $ck += 1;
                }
            }
        }};
    }

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let mut na = rema;
        let mut nb = remb;
        while na >= 12 && nb >= 12 && !done_a && !done_b {
            let ea = (cka + (na - 12)).min(CHUNK_STOP);
            let eb = (ckb + (nb - 12)).min(CHUNK_STOP);
            let ba0 = cka;
            let bb0 = ckb;
            while cka <= ea && ckb <= eb && !done_a && !done_b {
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, true);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { na -= cka - ba0; }
            if !done_b { nb -= ckb - bb0; }
            if !done_a && cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            if !done_b && ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        rema = na;
        remb = nb;
        if !done_a && rema < 12 {
            while rema > 0 {
                let e = t_a.lut[ra.peek(data, rb) as usize];
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    ca[cka & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e, ra, data);
                    ra = nr;
                    if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                    if s > 255 { pa.push(cka); }
                    ca[cka & CHUNK_MASK] = s as u8;
                }
                cka += 1; rema -= 1;
                if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = t_b.lut[rb_r.peek(data, rb) as usize];
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    cb[ckb & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e, rb_r, data);
                    rb_r = nr;
                    if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                    if s > 255 { pb.push(ckb); }
                    cb[ckb & CHUNK_MASK] = s as u8;
                }
                ckb += 1; remb -= 1;
                if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    // Drain whichever block remains
    while !done_a {
        let t_a = &ta[ga];
        while rema > 0 {
            let e = t_a.lut[ra.peek(data, rb) as usize];
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                ca[cka & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_a.decode_slow(e, ra, data);
                ra = nr;
                if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                if s > 255 { pa.push(cka); }
                ca[cka & CHUNK_MASK] = s as u8;
            }
            cka += 1; rema -= 1;
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
        }
        if !done_a {
            ia += 1;
            if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; }
        }
    }
    while !done_b {
        let t_b = &tb[gb];
        while remb > 0 {
            let e = t_b.lut[rb_r.peek(data, rb) as usize];
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                cb[ckb & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_b.decode_slow(e, rb_r, data);
                rb_r = nr;
                if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                if s > 255 { pb.push(ckb); }
                cb[ckb & CHUNK_MASK] = s as u8;
            }
            ckb += 1; remb -= 1;
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if !done_b {
            ib += 1;
            if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; }
        }
    }
    (ba.eob, bb.eob)
}

// =========================================================================
// Single-stream U16_A2(16,8,8) with BMI2 pdep (12 KiB/blk!)
// =========================================================================
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_1s_pdep(
    tables: &[HuffU16; MAX_GROUPS],
    blk: &Blk,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut Vec<u8>,
) -> u16 {
    let mut r = Reg::at(data, blk.data_start_bit);
    let mut ck = 0usize;
    let eob = blk.eob;
    for &(g, count) in &blk.runs {
        let t = &tables[g as usize];
        let mut rem = count as usize * GROUP;
        r.refill(data);
        macro_rules! step {
            ($batch:ident, $bk:ident, $refill:expr) => {{
                let e = t.lut[r.peek_live(10) as usize] as u32;
                if $refill { r.refill(data); }
                let c = (e >> 14) as usize;
                if c != 0 {
                    r.skip_low4_mask(e);
                    let packed = _pdep_u32(e >> 4, PDEP_MASKS[c]);
                    let idx = $bk & 15;
                    $batch[idx..idx + 4].copy_from_slice(&packed.to_le_bytes());
                    $bk += c;
                } else {
                    let (s, nr) = t.decode_slow(e as u16, r, data);
                    r = nr;
                    if s == eob { patches.flush(&chunk[..ck + $bk], out); return s; }
                    if s > 255 { patches.push(ck + $bk); }
                    $batch[$bk & 15] = s as u8;
                    $bk += 1;
                }
            }};
        }
        while rem >= 12 {
            let stop_ck = (ck + (rem - 12)).min(CHUNK_STOP);
            let before = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                step!(batch, bk, false);
                step!(batch, bk, false);
                step!(batch, bk, false);
                step!(batch, bk, true);
                ck += bk;
            }
            rem -= ck - before;
            if ck > CHUNK_STOP { patches.flush(&chunk[..ck], out); ck = 0; }
        }
        while rem > 0 {
            let e = t.lut[r.peek(data, 10) as usize] as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                r.skip_short(t.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t.decode_slow(e as u16, r, data);
                r = nr;
                if s == eob { patches.flush(&chunk[..ck], out); return s; }
                if s > 255 { patches.push(ck); }
                chunk[ck & CHUNK_MASK] = s as u8;
            }
            ck += 1; rem -= 1;
        }
        if ck > CHUNK_STOP { patches.flush(&chunk[..ck], out); ck = 0; }
    }
    patches.flush(&chunk[..ck], out);
    eob
}

// =========================================================================
// Two-stream interleaved U16_A2(16,8,8) with BMI2 pdep (24 KiB <= 32 KiB L1d!)
// =========================================================================
#[inline(always)]
fn unpack_u16_alu(e: u32, c: usize) -> u32 {
    if c == 1 {
        (e >> 4) & 0xff
    } else if c == 2 {
        ((e >> 4) & 0x1f) | (((e >> 9) & 0x1f) << 8)
    } else {
        ((e >> 4) & 0x0f) | (((e >> 8) & 0x07) << 8) | (((e >> 11) & 0x07) << 16)
    }
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_2s<const USE_PDEP: bool, const BRANCHY_UNPACK: bool>(
    ta: &[HuffU16; MAX_GROUPS],
    tb: &[HuffU16; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let mut cka = 0usize;
    let mut ckb = 0usize;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    macro_rules! step_lane {
        ($t:expr, $r:expr, $ck:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $refill:expr) => {{
            let e = $t.lut[$r.peek_live(10) as usize] as u32;
            if $refill { $r.refill(data); }
            let cnt = (e >> 14) as usize;
            if cnt != 0 {
                $r.skip_low4_mask(e);
                let packed = if USE_PDEP {
                    _pdep_u32(e >> 4, PDEP_MASKS[cnt])
                } else if BRANCHY_UNPACK {
                    unpack_u16_alu(e, cnt)
                } else {
                    // Branchless pure-ALU unpack using mask select
                    let m = PDEP_MASKS[cnt];
                    let s0 = (e >> 4) & m;
                    let s1 = ((e >> if cnt == 3 { 8 } else { 9 }) & 0x1f) << 8;
                    let s2 = if cnt == 3 { ((e >> 11) & 0x07) << 16 } else { 0 };
                    s0 | s1 | s2
                };
                let idx = $ck & CHUNK_MASK;
                $c[idx..idx + 4].copy_from_slice(&packed.to_le_bytes());
                $ck += cnt;
            } else {
                let (s, nr) = $t.decode_slow(e as u16, $r, data);
                $r = nr;
                if s == $eob {
                    $p.flush(&$c[..$ck], $o);
                    $ck = 0;
                    $done = true;
                } else {
                    if s > 255 { $p.push($ck); }
                    $c[$ck & CHUNK_MASK] = s as u8;
                    $ck += 1;
                }
            }
        }};
    }

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let mut na = rema;
        let mut nb = remb;
        while na >= 12 && nb >= 12 && !done_a && !done_b {
            let ea = (cka + (na - 12)).min(CHUNK_STOP);
            let eb = (ckb + (nb - 12)).min(CHUNK_STOP);
            let ba0 = cka;
            let bb0 = ckb;
            while cka <= ea && ckb <= eb && !done_a && !done_b {
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_lane!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, true);
                step_lane!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { na -= cka - ba0; }
            if !done_b { nb -= ckb - bb0; }
            if !done_a && cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            if !done_b && ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        rema = na;
        remb = nb;
        if !done_a && rema < 12 {
            while rema > 0 {
                let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    ca[cka & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                    ra = nr;
                    if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                    if s > 255 { pa.push(cka); }
                    ca[cka & CHUNK_MASK] = s as u8;
                }
                cka += 1; rema -= 1;
                if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    cb[ckb & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                    rb_r = nr;
                    if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                    if s > 255 { pb.push(ckb); }
                    cb[ckb & CHUNK_MASK] = s as u8;
                }
                ckb += 1; remb -= 1;
                if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        while rema > 0 {
            let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                ca[cka & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                ra = nr;
                if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                if s > 255 { pa.push(cka); }
                ca[cka & CHUNK_MASK] = s as u8;
            }
            cka += 1; rema -= 1;
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
        }
        if !done_a {
            ia += 1;
            if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; }
        }
    }
    while !done_b {
        let t_b = &tb[gb];
        while remb > 0 {
            let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                cb[ckb & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                rb_r = nr;
                if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                if s > 255 { pb.push(ckb); }
                cb[ckb & CHUNK_MASK] = s as u8;
            }
            ckb += 1; remb -= 1;
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if !done_b {
            ib += 1;
            if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; }
        }
    }
    (ba.eob, bb.eob)
}

// =========================================================================
// Two-stream interleaved U16 K=1 only (for !multi blocks like random/records)
// =========================================================================
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_k1_2s(
    ta: &[HuffU16; MAX_GROUPS],
    tb: &[HuffU16; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let mut cka = 0usize;
    let mut ckb = 0usize;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    macro_rules! step_k1 {
        ($t:expr, $r:expr, $ck:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $refill:expr) => {{
            let e = $t.lut[$r.peek_live(10) as usize] as u32;
            if $refill { $r.refill(data); }
            if (e >> 14) != 0 {
                $r.skip_low4_mask(e);
                $c[$ck & CHUNK_MASK] = (e >> 4) as u8;
                $ck += 1;
            } else {
                let (s, nr) = $t.decode_slow(e as u16, $r, data);
                $r = nr;
                $r.refill(data);
                if s == $eob {
                    $p.flush(&$c[..$ck], $o);
                    $ck = 0;
                    $done = true;
                } else {
                    if s > 255 { $p.push($ck); }
                    $c[$ck & CHUNK_MASK] = s as u8;
                    $ck += 1;
                }
            }
        }};
    }

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let mut na = rema;
        let mut nb = remb;
        while na >= 5 && nb >= 5 && !done_a && !done_b {
            let ea = (cka + (na - 5)).min(CHUNK_STOP);
            let eb = (ckb + (nb - 5)).min(CHUNK_STOP);
            let ba0 = cka;
            let bb0 = ckb;
            while cka <= ea && ckb <= eb && !done_a && !done_b {
                step_k1!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_k1!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_k1!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_k1!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_k1!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_k1!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_k1!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, false);
                step_k1!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, false);
                if done_a || done_b { break; }
                step_k1!(t_a, ra, cka, ca, pa, oa, ba.eob, done_a, true);
                step_k1!(t_b, rb_r, ckb, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { na -= cka - ba0; }
            if !done_b { nb -= ckb - bb0; }
            if !done_a && cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            if !done_b && ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        rema = na;
        remb = nb;
        if !done_a && rema < 5 {
            while rema > 0 {
                let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
                if (e >> 14) != 0 {
                    ra.skip_low4_mask(e);
                    ca[cka & CHUNK_MASK] = (e >> 4) as u8;
                } else {
                    let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                    ra = nr;
                    if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                    if s > 255 { pa.push(cka); }
                    ca[cka & CHUNK_MASK] = s as u8;
                }
                cka += 1; rema -= 1;
                if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 5 {
            while remb > 0 {
                let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
                if (e >> 14) != 0 {
                    rb_r.skip_low4_mask(e);
                    cb[ckb & CHUNK_MASK] = (e >> 4) as u8;
                } else {
                    let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                    rb_r = nr;
                    if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                    if s > 255 { pb.push(ckb); }
                    cb[ckb & CHUNK_MASK] = s as u8;
                }
                ckb += 1; remb -= 1;
                if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        while rema > 0 {
            let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
            if (e >> 14) != 0 { ra.skip_low4_mask(e); ca[cka & CHUNK_MASK] = (e >> 4) as u8; } else {
                let (s, nr) = t_a.decode_slow(e as u16, ra, data); ra = nr;
                if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                if s > 255 { pa.push(cka); }
                ca[cka & CHUNK_MASK] = s as u8;
            }
            cka += 1; rema -= 1;
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
        }
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        while remb > 0 {
            let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
            if (e >> 14) != 0 { rb_r.skip_low4_mask(e); cb[ckb & CHUNK_MASK] = (e >> 4) as u8; } else {
                let (s, nr) = t_b.decode_slow(e as u16, rb_r, data); rb_r = nr;
                if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                if s > 255 { pb.push(ckb); }
                cb[ckb & CHUNK_MASK] = s as u8;
            }
            ckb += 1; remb -= 1;
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

// =========================================================================
// Clean batch-based v2 two-stream kernels (no `and 0x3ff` inside batch, no
// inter-step `done` checks, packed u64 PDEP mask constant!)
// =========================================================================
const MASK_PACK: u64 = 0x0000_00ffu64 | (0x0000_1f1fu64 << 20) | (0x0007_070fu64 << 40);

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_2s_v2<const N: usize>(
    ta: &[HuffU32<N>; MAX_GROUPS],
    tb: &[HuffU32<N>; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let rb = HuffU32::<N>::root_bits();
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let mut cka = 0usize;
    let mut ckb = 0usize;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let mut na = rema;
        let mut nb = remb;
        while na >= 12 && nb >= 12 {
            let ea = (cka + (na - 12)).min(CHUNK_STOP);
            let eb = (ckb + (nb - 12)).min(CHUNK_STOP);
            let ba0 = cka;
            let bb0 = ckb;
            'inner: while cka <= ea && ckb <= eb {
                let batch_a: &mut [u8; 20] = (&mut ca[cka..cka + 20]).try_into().unwrap();
                let batch_b: &mut [u8; 20] = (&mut cb[ckb..ckb + 20]).try_into().unwrap();
                let mut bka = 0usize;
                let mut bkb = 0usize;
                macro_rules! st {
                    ($t:expr, $r:expr, $batch:ident, $bk:ident, $ck:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = $t.lut[$r.peek_live(rb) as usize];
                        if $rf { $r.refill(data); }
                        let cnt = (e >> U32_CNT) as usize;
                        if cnt != 0 {
                            $r.skip_low4_no_mask(e);
                            let idx = $bk & 15;
                            $batch[idx..idx + 4].copy_from_slice(&(e >> U32_SYM1).to_le_bytes());
                            $bk += cnt;
                        } else {
                            let (s, nr) = $t.decode_slow(e, $r, data);
                            $r = nr;
                            if s == $eob {
                                $p.flush(&$c[..$ck + $bk], $o);
                                cka += bka;
                                ckb += bkb;
                                $ck = 0;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push($ck + $bk); }
                            $batch[$bk & 15] = s as u8;
                            $bk += 1;
                        }
                    }};
                }
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, true);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, true);
                cka += bka;
                ckb += bkb;
            }
            if !done_a { na -= cka - ba0; }
            if !done_b { nb -= ckb - bb0; }
            if done_a || done_b {
                rema = na;
                remb = nb;
                break;
            }
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if done_a || done_b { break; }
        rema = na;
        remb = nb;
        if rema < 12 {
            while rema > 0 {
                let e = t_a.lut[ra.peek(data, rb) as usize];
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    ca[cka & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e, ra, data);
                    ra = nr;
                    if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                    if s > 255 { pa.push(cka); }
                    ca[cka & CHUNK_MASK] = s as u8;
                }
                cka += 1; rema -= 1;
                if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = t_b.lut[rb_r.peek(data, rb) as usize];
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    cb[ckb & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e, rb_r, data);
                    rb_r = nr;
                    if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                    if s > 255 { pb.push(ckb); }
                    cb[ckb & CHUNK_MASK] = s as u8;
                }
                ckb += 1; remb -= 1;
                if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        while rema > 0 {
            let e = t_a.lut[ra.peek(data, rb) as usize];
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                ca[cka & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_a.decode_slow(e, ra, data);
                ra = nr;
                if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                if s > 255 { pa.push(cka); }
                ca[cka & CHUNK_MASK] = s as u8;
            }
            cka += 1; rema -= 1;
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
        }
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        while remb > 0 {
            let e = t_b.lut[rb_r.peek(data, rb) as usize];
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                cb[ckb & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_b.decode_slow(e, rb_r, data);
                rb_r = nr;
                if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                if s > 255 { pb.push(ckb); }
                cb[ckb & CHUNK_MASK] = s as u8;
            }
            ckb += 1; remb -= 1;
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_2s_v2(
    ta: &[HuffU16; MAX_GROUPS],
    tb: &[HuffU16; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let mut cka = 0usize;
    let mut ckb = 0usize;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let mut na = rema;
        let mut nb = remb;
        while na >= 12 && nb >= 12 {
            let ea = (cka + (na - 12)).min(CHUNK_STOP);
            let eb = (ckb + (nb - 12)).min(CHUNK_STOP);
            let ba0 = cka;
            let bb0 = ckb;
            'inner: while cka <= ea && ckb <= eb {
                let batch_a: &mut [u8; 20] = (&mut ca[cka..cka + 20]).try_into().unwrap();
                let batch_b: &mut [u8; 20] = (&mut cb[ckb..ckb + 20]).try_into().unwrap();
                let mut bka = 0usize;
                let mut bkb = 0usize;
                macro_rules! st {
                    ($t:expr, $r:expr, $batch:ident, $bk:ident, $ck:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = $t.lut[$r.peek_live(10) as usize] as u32;
                        if $rf { $r.refill(data); }
                        let cnt = (e >> 14) as usize;
                        if cnt != 0 {
                            $r.skip_low4_mask(e);
                            let sh = (cnt * 20 - 20) as u32;
                            let mask = (MASK_PACK >> sh) as u32;
                            let packed = _pdep_u32(e >> 4, mask);
                            let idx = $bk & 15;
                            $batch[idx..idx + 4].copy_from_slice(&packed.to_le_bytes());
                            $bk += cnt;
                        } else {
                            let (s, nr) = $t.decode_slow(e as u16, $r, data);
                            $r = nr;
                            if s == $eob {
                                $p.flush(&$c[..$ck + $bk], $o);
                                cka += bka;
                                ckb += bkb;
                                $ck = 0;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push($ck + $bk); }
                            $batch[$bk & 15] = s as u8;
                            $bk += 1;
                        }
                    }};
                }
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, false);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, false);
                st!(t_a, ra, batch_a, bka, cka, ca, pa, oa, ba.eob, done_a, true);
                st!(t_b, rb_r, batch_b, bkb, ckb, cb, pb, ob, bb.eob, done_b, true);
                cka += bka;
                ckb += bkb;
            }
            if !done_a { na -= cka - ba0; }
            if !done_b { nb -= ckb - bb0; }
            if done_a || done_b {
                rema = na;
                remb = nb;
                break;
            }
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if done_a || done_b { break; }
        rema = na;
        remb = nb;
        if rema < 12 {
            while rema > 0 {
                let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    ca[cka & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                    ra = nr;
                    if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                    if s > 255 { pa.push(cka); }
                    ca[cka & CHUNK_MASK] = s as u8;
                }
                cka += 1; rema -= 1;
                if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    cb[ckb & CHUNK_MASK] = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                    rb_r = nr;
                    if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                    if s > 255 { pb.push(ckb); }
                    cb[ckb & CHUNK_MASK] = s as u8;
                }
                ckb += 1; remb -= 1;
                if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        while rema > 0 {
            let e = t_a.lut[ra.peek(data, 10) as usize] as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                ca[cka & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                ra = nr;
                if s == ba.eob { pa.flush(&ca[..cka], oa); cka = 0; done_a = true; break; }
                if s > 255 { pa.push(cka); }
                ca[cka & CHUNK_MASK] = s as u8;
            }
            cka += 1; rema -= 1;
            if cka > CHUNK_STOP { pa.flush(&ca[..cka], oa); cka = 0; }
        }
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        while remb > 0 {
            let e = t_b.lut[rb_r.peek(data, 10) as usize] as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = if c == 1 { ((e >> 4) & 0xff) as u8 } else if c == 2 { ((e >> 4) & 0x1f) as u8 } else { ((e >> 4) & 0x0f) as u8 };
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                cb[ckb & CHUNK_MASK] = s;
            } else {
                let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                rb_r = nr;
                if s == bb.eob { pb.flush(&cb[..ckb], ob); ckb = 0; done_b = true; break; }
                if s > 255 { pb.push(ckb); }
                cb[ckb & CHUNK_MASK] = s as u8;
            }
            ckb += 1; remb -= 1;
            if ckb > CHUNK_STOP { pb.flush(&cb[..ckb], ob); ckb = 0; }
        }
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

// =========================================================================
// Zero-spill v3 kernels: direct pointers (no bka/bkb/and-0x3ff/reloads),
// branchless u16 tail unpack, single hoisted MASK_PACK u64 register.
// =========================================================================
#[inline(always)]
fn u16_first_sym(e: u32, c: usize) -> u8 {
    // c=1 -> 0xff, c=2 -> 0x1f, c=3 -> 0x0f
    const FIRST_MASK: u32 = 0x00_0f_1f_ff;
    ((e >> 4) & (FIRST_MASK >> ((c - 1) * 8))) as u8
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_1s_v3<const N: usize>(
    tables: &[HuffU32<N>; MAX_GROUPS],
    blk: &Blk,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut Vec<u8>,
) -> u16 {
    let rb = HuffU32::<N>::root_bits();
    let mut r = Reg::at(data, blk.data_start_bit);
    let c_ptr = chunk.as_mut_ptr();
    let mut out_p = c_ptr;
    let end_chunk = c_ptr.add(CHUNK_STOP);
    let eob = blk.eob;
    for &(g, count) in &blk.runs {
        let t = &tables[g as usize];
        let lut = t.lut.as_ptr();
        let mut rem = count as usize * GROUP;
        r.refill(data);
        while rem >= 12 {
            let ck = out_p.offset_from(c_ptr) as usize;
            let room = CHUNK_STOP.saturating_sub(ck).min(rem - 12);
            let stop_p = out_p.add(room);
            let before = out_p;
            while out_p <= stop_p {
                macro_rules! st1 {
                    ($rf:expr) => {{
                        let e = *lut.add(r.peek_live(rb) as usize);
                        if $rf { r.refill(data); }
                        let cnt = (e >> U32_CNT) as usize;
                        if cnt != 0 {
                            r.skip_low4_no_mask(e);
                            out_p.cast::<u32>().write_unaligned(e >> U32_SYM1);
                            out_p = out_p.add(cnt);
                        } else {
                            let (s, nr) = t.decode_slow(e, r, data);
                            r = nr;
                            let pos = out_p.offset_from(c_ptr) as usize;
                            if s == eob { patches.flush(&chunk[..pos], out); return s; }
                            if s > 255 { patches.push(pos); }
                            *out_p = s as u8;
                            out_p = out_p.add(1);
                        }
                    }};
                }
                st1!(false);
                st1!(false);
                st1!(false);
                st1!(true);
            }
            rem -= out_p.offset_from(before) as usize;
            if out_p > end_chunk {
                let len = out_p.offset_from(c_ptr) as usize;
                patches.flush(&chunk[..len], out);
                out_p = c_ptr;
            }
        }
        while rem > 0 {
            let e = *lut.add(r.peek(data, rb) as usize);
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                r.skip_short(t.sym_len[s as usize] as u32);
                *out_p = s;
            } else {
                let (s, nr) = t.decode_slow(e, r, data);
                r = nr;
                let pos = out_p.offset_from(c_ptr) as usize;
                if s == eob { patches.flush(&chunk[..pos], out); return s; }
                if s > 255 { patches.push(pos); }
                *out_p = s as u8;
            }
            out_p = out_p.add(1);
            rem -= 1;
            if out_p > end_chunk {
                let len = out_p.offset_from(c_ptr) as usize;
                patches.flush(&chunk[..len], out);
                out_p = c_ptr;
            }
        }
    }
    let len = out_p.offset_from(c_ptr) as usize;
    patches.flush(&chunk[..len], out);
    eob
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_2s_v3<const N: usize>(
    ta: &[HuffU32<N>; MAX_GROUPS],
    tb: &[HuffU32<N>; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let rb = HuffU32::<N>::root_bits();
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let ca_base = ca.as_mut_ptr();
    let cb_base = cb.as_mut_ptr();
    let mut opa = ca_base;
    let mut opb = cb_base;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let la = t_a.lut.as_ptr();
        let lb = t_b.lut.as_ptr();
        while rema >= 12 && remb >= 12 {
            let cka = opa.offset_from(ca_base) as usize;
            let ckb = opb.offset_from(cb_base) as usize;
            let sa = opa.add(CHUNK_STOP.saturating_sub(cka).min(rema - 12));
            let sb = opb.add(CHUNK_STOP.saturating_sub(ckb).min(remb - 12));
            let ba0 = opa;
            let bb0 = opb;
            'inner: while opa <= sa && opb <= sb {
                macro_rules! st3 {
                    ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = *$lut.add($r.peek_live(rb) as usize);
                        if $rf { $r.refill(data); }
                        let cnt = (e >> U32_CNT) as usize;
                        if cnt != 0 {
                            $r.skip_low4_no_mask(e);
                            $op.cast::<u32>().write_unaligned(e >> U32_SYM1);
                            $op = $op.add(cnt);
                        } else {
                            let (s, nr) = $t.decode_slow(e, $r, data);
                            $r = nr;
                            let pos = $op.offset_from($base) as usize;
                            if s == $eob {
                                $p.flush(&$c[..pos], $o);
                                $op = $base;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push(pos); }
                            *$op = s as u8;
                            $op = $op.add(1);
                        }
                    }};
                }
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, true);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { rema -= opa.offset_from(ba0) as usize; }
            if !done_b { remb -= opb.offset_from(bb0) as usize; }
            if done_a || done_b { break; }
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if done_a || done_b { break; }
        if rema < 12 {
            while rema > 0 {
                let e = *la.add(ra.peek(data, rb) as usize);
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    *opa = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e, ra, data);
                    ra = nr;
                    let pos = opa.offset_from(ca_base) as usize;
                    if s == ba.eob { pa.flush(&ca[..pos], oa); opa = ca_base; done_a = true; break; }
                    if s > 255 { pa.push(pos); }
                    *opa = s as u8;
                }
                opa = opa.add(1); rema -= 1;
                if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                    pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                    opa = ca_base;
                }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = *lb.add(rb_r.peek(data, rb) as usize);
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    *opb = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e, rb_r, data);
                    rb_r = nr;
                    let pos = opb.offset_from(cb_base) as usize;
                    if s == bb.eob { pb.flush(&cb[..pos], ob); opb = cb_base; done_b = true; break; }
                    if s > 255 { pb.push(pos); }
                    *opb = s as u8;
                }
                opb = opb.add(1); remb -= 1;
                if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                    pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                    opb = cb_base;
                }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        let la = t_a.lut.as_ptr();
        while rema > 0 {
            let e = *la.add(ra.peek(data, rb) as usize);
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                *opa = s;
            } else {
                let (s, nr) = t_a.decode_slow(e, ra, data);
                ra = nr;
                let pos = opa.offset_from(ca_base) as usize;
                if s == ba.eob { pa.flush(&ca[..pos], oa); opa = ca_base; done_a = true; break; }
                if s > 255 { pa.push(pos); }
                *opa = s as u8;
            }
            opa = opa.add(1); rema -= 1;
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
        }
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        let lb = t_b.lut.as_ptr();
        while remb > 0 {
            let e = *lb.add(rb_r.peek(data, rb) as usize);
            if (e >> U32_CNT) != 0 {
                let s = (e >> U32_SYM1) as u8;
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                *opb = s;
            } else {
                let (s, nr) = t_b.decode_slow(e, rb_r, data);
                rb_r = nr;
                let pos = opb.offset_from(cb_base) as usize;
                if s == bb.eob { pb.flush(&cb[..pos], ob); opb = cb_base; done_b = true; break; }
                if s > 255 { pb.push(pos); }
                *opb = s as u8;
            }
            opb = opb.add(1); remb -= 1;
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_2s_v3(
    ta: &[HuffU16; MAX_GROUPS],
    tb: &[HuffU16; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let ca_base = ca.as_mut_ptr();
    let cb_base = cb.as_mut_ptr();
    let mut opa = ca_base;
    let mut opb = cb_base;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let la = t_a.lut.as_ptr();
        let lb = t_b.lut.as_ptr();
        while rema >= 12 && remb >= 12 {
            let cka = opa.offset_from(ca_base) as usize;
            let ckb = opb.offset_from(cb_base) as usize;
            let sa = opa.add(CHUNK_STOP.saturating_sub(cka).min(rema - 12));
            let sb = opb.add(CHUNK_STOP.saturating_sub(ckb).min(remb - 12));
            let ba0 = opa;
            let bb0 = opb;
            'inner: while opa <= sa && opb <= sb {
                macro_rules! st3 {
                    ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = *$lut.add($r.peek_live(10) as usize) as u32;
                        if $rf { $r.refill(data); }
                        let cnt = (e >> 14) as usize;
                        if cnt != 0 {
                            $r.skip_low4_mask(e);
                            let mask = (MASK_PACK >> (cnt * 20 - 20)) as u32;
                            let packed = _pdep_u32(e >> 4, mask);
                            $op.cast::<u32>().write_unaligned(packed);
                            $op = $op.add(cnt);
                        } else {
                            let (s, nr) = $t.decode_slow(e as u16, $r, data);
                            $r = nr;
                            let pos = $op.offset_from($base) as usize;
                            if s == $eob {
                                $p.flush(&$c[..pos], $o);
                                $op = $base;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push(pos); }
                            *$op = s as u8;
                            $op = $op.add(1);
                        }
                    }};
                }
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st3!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, true);
                st3!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { rema -= opa.offset_from(ba0) as usize; }
            if !done_b { remb -= opb.offset_from(bb0) as usize; }
            if done_a || done_b { break; }
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if done_a || done_b { break; }
        if rema < 12 {
            while rema > 0 {
                let e = *la.add(ra.peek(data, 10) as usize) as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = u16_first_sym(e, c);
                    ra.skip_short(t_a.sym_len[s as usize] as u32);
                    *opa = s;
                } else {
                    let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                    ra = nr;
                    let pos = opa.offset_from(ca_base) as usize;
                    if s == ba.eob { pa.flush(&ca[..pos], oa); opa = ca_base; done_a = true; break; }
                    if s > 255 { pa.push(pos); }
                    *opa = s as u8;
                }
                opa = opa.add(1); rema -= 1;
                if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                    pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                    opa = ca_base;
                }
            }
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            while remb > 0 {
                let e = *lb.add(rb_r.peek(data, 10) as usize) as u32;
                let c = (e >> 14) as usize;
                if c != 0 {
                    let s = u16_first_sym(e, c);
                    rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                    *opb = s;
                } else {
                    let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                    rb_r = nr;
                    let pos = opb.offset_from(cb_base) as usize;
                    if s == bb.eob { pb.flush(&cb[..pos], ob); opb = cb_base; done_b = true; break; }
                    if s > 255 { pb.push(pos); }
                    *opb = s as u8;
                }
                opb = opb.add(1); remb -= 1;
                if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                    pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                    opb = cb_base;
                }
            }
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        let la = t_a.lut.as_ptr();
        while rema > 0 {
            let e = *la.add(ra.peek(data, 10) as usize) as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = u16_first_sym(e, c);
                ra.skip_short(t_a.sym_len[s as usize] as u32);
                *opa = s;
            } else {
                let (s, nr) = t_a.decode_slow(e as u16, ra, data);
                ra = nr;
                let pos = opa.offset_from(ca_base) as usize;
                if s == ba.eob { pa.flush(&ca[..pos], oa); opa = ca_base; done_a = true; break; }
                if s > 255 { pa.push(pos); }
                *opa = s as u8;
            }
            opa = opa.add(1); rema -= 1;
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
        }
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        let lb = t_b.lut.as_ptr();
        while remb > 0 {
            let e = *lb.add(rb_r.peek(data, 10) as usize) as u32;
            let c = (e >> 14) as usize;
            if c != 0 {
                let s = u16_first_sym(e, c);
                rb_r.skip_short(t_b.sym_len[s as usize] as u32);
                *opb = s;
            } else {
                let (s, nr) = t_b.decode_slow(e as u16, rb_r, data);
                rb_r = nr;
                let pos = opb.offset_from(cb_base) as usize;
                if s == bb.eob { pb.flush(&cb[..pos], ob); opb = cb_base; done_b = true; break; }
                if s > 255 { pb.push(pos); }
                *opb = s as u8;
            }
            opb = opb.add(1); remb -= 1;
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

// =========================================================================
// v4 kernels: v3 zero-spill + K=2/K=3 fast tail (`while rem >= 3`),
// matching shipped src/huff.rs lines 865-882 so tail runs don't drop to
// 1 symbol/lookup with sym_len loads!
// =========================================================================
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u32_2s_v4<const N: usize>(
    ta: &[HuffU32<N>; MAX_GROUPS],
    tb: &[HuffU32<N>; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let rb = HuffU32::<N>::root_bits();
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let ca_base = ca.as_mut_ptr();
    let cb_base = cb.as_mut_ptr();
    let mut opa = ca_base;
    let mut opb = cb_base;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    macro_rules! tail_u32 {
        ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rem:expr) => {{
            while $rem >= 3 {
                if $r.live < rb { $r.refill(data); }
                let e = *$lut.add($r.peek_live(rb) as usize);
                let cnt = (e >> U32_CNT) as usize;
                if cnt != 0 {
                    $r.skip_low4_no_mask(e);
                    $op.cast::<u32>().write_unaligned(e >> U32_SYM1);
                    $op = $op.add(cnt);
                    $rem -= cnt;
                } else {
                    let (s, nr) = $t.decode_slow(e, $r, data);
                    $r = nr;
                    let pos = $op.offset_from($base) as usize;
                    if s == $eob { $p.flush(&$c[..pos], $o); $op = $base; $done = true; break; }
                    if s > 255 { $p.push(pos); }
                    *$op = s as u8;
                    $op = $op.add(1);
                    $rem -= 1;
                }
                if $op.offset_from($base) as usize > CHUNK_STOP {
                    $p.flush(&$c[..$op.offset_from($base) as usize], $o);
                    $op = $base;
                }
            }
            while !$done && $rem > 0 {
                let e = *$lut.add($r.peek(data, rb) as usize);
                if (e >> U32_CNT) != 0 {
                    let s = (e >> U32_SYM1) as u8;
                    $r.skip_short($t.sym_len[s as usize] as u32);
                    *$op = s;
                } else {
                    let (s, nr) = $t.decode_slow(e, $r, data);
                    $r = nr;
                    let pos = $op.offset_from($base) as usize;
                    if s == $eob { $p.flush(&$c[..pos], $o); $op = $base; $done = true; break; }
                    if s > 255 { $p.push(pos); }
                    *$op = s as u8;
                }
                $op = $op.add(1);
                $rem -= 1;
                if $op.offset_from($base) as usize > CHUNK_STOP {
                    $p.flush(&$c[..$op.offset_from($base) as usize], $o);
                    $op = $base;
                }
            }
        }};
    }

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let la = t_a.lut.as_ptr();
        let lb = t_b.lut.as_ptr();
        while rema >= 12 && remb >= 12 {
            let cka = opa.offset_from(ca_base) as usize;
            let ckb = opb.offset_from(cb_base) as usize;
            let sa = opa.add(CHUNK_STOP.saturating_sub(cka).min(rema - 12));
            let sb = opb.add(CHUNK_STOP.saturating_sub(ckb).min(remb - 12));
            let ba0 = opa;
            let bb0 = opb;
            'inner: while opa <= sa && opb <= sb {
                macro_rules! st4 {
                    ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = *$lut.add($r.peek_live(rb) as usize);
                        if $rf { $r.refill(data); }
                        let cnt = (e >> U32_CNT) as usize;
                        if cnt != 0 {
                            $r.skip_low4_no_mask(e);
                            $op.cast::<u32>().write_unaligned(e >> U32_SYM1);
                            $op = $op.add(cnt);
                        } else {
                            let (s, nr) = $t.decode_slow(e, $r, data);
                            $r = nr;
                            let pos = $op.offset_from($base) as usize;
                            if s == $eob {
                                $p.flush(&$c[..pos], $o);
                                $op = $base;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push(pos); }
                            *$op = s as u8;
                            $op = $op.add(1);
                        }
                    }};
                }
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, true);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { rema -= opa.offset_from(ba0) as usize; }
            if !done_b { remb -= opb.offset_from(bb0) as usize; }
            if done_a || done_b { break; }
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if done_a || done_b { break; }
        if rema < 12 {
            tail_u32!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, rema);
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            tail_u32!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, remb);
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        let la = t_a.lut.as_ptr();
        tail_u32!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, rema);
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        let lb = t_b.lut.as_ptr();
        tail_u32!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, remb);
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_u16_2s_v4(
    ta: &[HuffU16; MAX_GROUPS],
    tb: &[HuffU16; MAX_GROUPS],
    ba: &Blk,
    bb: &Blk,
    data: &[u8],
    ca: &mut [u8; CHUNK_LEN],
    cb: &mut [u8; CHUNK_LEN],
    pa: &mut Patches,
    pb: &mut Patches,
    oa: &mut Vec<u8>,
    ob: &mut Vec<u8>,
) -> (u16, u16) {
    let mut ra = Reg::at(data, ba.data_start_bit);
    let mut rb_r = Reg::at(data, bb.data_start_bit);
    let ca_base = ca.as_mut_ptr();
    let cb_base = cb.as_mut_ptr();
    let mut opa = ca_base;
    let mut opb = cb_base;
    let (mut ia, mut ib) = (0usize, 0usize);
    let (mut rema, mut remb) = (ba.runs[0].1 as usize * GROUP, bb.runs[0].1 as usize * GROUP);
    let (mut ga, mut gb) = (ba.runs[0].0 as usize, bb.runs[0].0 as usize);
    let (mut done_a, mut done_b) = (false, false);
    ra.refill(data);
    rb_r.refill(data);

    macro_rules! tail_u16 {
        ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rem:expr) => {{
            while $rem >= 3 {
                if $r.live < 10 { $r.refill(data); }
                let e = *$lut.add($r.peek_live(10) as usize) as u32;
                let cnt = (e >> 14) as usize;
                if cnt != 0 {
                    $r.skip_low4_mask(e);
                    let mask = (MASK_PACK >> (cnt * 20 - 20)) as u32;
                    let packed = _pdep_u32(e >> 4, mask);
                    $op.cast::<u32>().write_unaligned(packed);
                    $op = $op.add(cnt);
                    $rem -= cnt;
                } else {
                    let (s, nr) = $t.decode_slow(e as u16, $r, data);
                    $r = nr;
                    let pos = $op.offset_from($base) as usize;
                    if s == $eob { $p.flush(&$c[..pos], $o); $op = $base; $done = true; break; }
                    if s > 255 { $p.push(pos); }
                    *$op = s as u8;
                    $op = $op.add(1);
                    $rem -= 1;
                }
                if $op.offset_from($base) as usize > CHUNK_STOP {
                    $p.flush(&$c[..$op.offset_from($base) as usize], $o);
                    $op = $base;
                }
            }
            while !$done && $rem > 0 {
                let e = *$lut.add($r.peek(data, 10) as usize) as u32;
                let cnt = (e >> 14) as usize;
                if cnt != 0 {
                    let s = u16_first_sym(e, cnt);
                    $r.skip_short($t.sym_len[s as usize] as u32);
                    *$op = s;
                } else {
                    let (s, nr) = $t.decode_slow(e as u16, $r, data);
                    $r = nr;
                    let pos = $op.offset_from($base) as usize;
                    if s == $eob { $p.flush(&$c[..pos], $o); $op = $base; $done = true; break; }
                    if s > 255 { $p.push(pos); }
                    *$op = s as u8;
                }
                $op = $op.add(1);
                $rem -= 1;
                if $op.offset_from($base) as usize > CHUNK_STOP {
                    $p.flush(&$c[..$op.offset_from($base) as usize], $o);
                    $op = $base;
                }
            }
        }};
    }

    while !done_a && !done_b {
        let t_a = &ta[ga];
        let t_b = &tb[gb];
        let la = t_a.lut.as_ptr();
        let lb = t_b.lut.as_ptr();
        while rema >= 12 && remb >= 12 {
            let cka = opa.offset_from(ca_base) as usize;
            let ckb = opb.offset_from(cb_base) as usize;
            let sa = opa.add(CHUNK_STOP.saturating_sub(cka).min(rema - 12));
            let sb = opb.add(CHUNK_STOP.saturating_sub(ckb).min(remb - 12));
            let ba0 = opa;
            let bb0 = opb;
            'inner: while opa <= sa && opb <= sb {
                macro_rules! st4 {
                    ($t:expr, $lut:expr, $r:expr, $op:expr, $base:expr, $c:expr, $p:expr, $o:expr, $eob:expr, $done:expr, $rf:expr) => {{
                        let e = *$lut.add($r.peek_live(10) as usize) as u32;
                        if $rf { $r.refill(data); }
                        let cnt = (e >> 14) as usize;
                        if cnt != 0 {
                            $r.skip_low4_mask(e);
                            let mask = (MASK_PACK >> (cnt * 20 - 20)) as u32;
                            let packed = _pdep_u32(e >> 4, mask);
                            $op.cast::<u32>().write_unaligned(packed);
                            $op = $op.add(cnt);
                        } else {
                            let (s, nr) = $t.decode_slow(e as u16, $r, data);
                            $r = nr;
                            let pos = $op.offset_from($base) as usize;
                            if s == $eob {
                                $p.flush(&$c[..pos], $o);
                                $op = $base;
                                $done = true;
                                break 'inner;
                            }
                            if s > 255 { $p.push(pos); }
                            *$op = s as u8;
                            $op = $op.add(1);
                        }
                    }};
                }
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, false);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, false);
                st4!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, true);
                st4!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, true);
            }
            if !done_a { rema -= opa.offset_from(ba0) as usize; }
            if !done_b { remb -= opb.offset_from(bb0) as usize; }
            if done_a || done_b { break; }
            if opa.offset_from(ca_base) as usize > CHUNK_STOP {
                pa.flush(&ca[..opa.offset_from(ca_base) as usize], oa);
                opa = ca_base;
            }
            if opb.offset_from(cb_base) as usize > CHUNK_STOP {
                pb.flush(&cb[..opb.offset_from(cb_base) as usize], ob);
                opb = cb_base;
            }
        }
        if done_a || done_b { break; }
        if rema < 12 {
            tail_u16!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, rema);
            if !done_a {
                ia += 1;
                if ia >= ba.runs.len() { done_a = true; } else {
                    ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; ra.refill(data);
                }
            }
        }
        if !done_b && remb < 12 {
            tail_u16!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, remb);
            if !done_b {
                ib += 1;
                if ib >= bb.runs.len() { done_b = true; } else {
                    gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; rb_r.refill(data);
                }
            }
        }
    }
    while !done_a {
        let t_a = &ta[ga];
        let la = t_a.lut.as_ptr();
        tail_u16!(t_a, la, ra, opa, ca_base, ca, pa, oa, ba.eob, done_a, rema);
        if !done_a { ia += 1; if ia >= ba.runs.len() { done_a = true; } else { ga = ba.runs[ia].0 as usize; rema = ba.runs[ia].1 as usize * GROUP; } }
    }
    while !done_b {
        let t_b = &tb[gb];
        let lb = t_b.lut.as_ptr();
        tail_u16!(t_b, lb, rb_r, opb, cb_base, cb, pb, ob, bb.eob, done_b, remb);
        if !done_b { ib += 1; if ib >= bb.runs.len() { done_b = true; } else { gb = bb.runs[ib].0 as usize; remb = bb.runs[ib].1 as usize * GROUP; } }
    }
    (ba.eob, bb.eob)
}

fn check_exact(name: &str, out: &[u8], expected: &[u16]) {
    let exp_len = expected.len() - 1; // without EOB
    assert_eq!(out.len(), exp_len, "{name}: len mismatch {} vs {}", out.len(), exp_len);
    for (i, (&got, &want)) in out.iter().zip(expected[..exp_len].iter()).enumerate() {
        let want_b = if want == 256 { 0 } else { want as u8 };
        if got != want_b {
            panic!("{name}: mismatch at {i}: got {got} want {want}");
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: huff-simbench <file.bz2> <blkA> <blkB> [check|1,2,3,...]");
        std::process::exit(1);
    }
    let path = &args[1];
    let ia: usize = args[2].parse().unwrap();
    let ib: usize = args[3].parse().unwrap();
    let mode = args.get(4).map(|s| s.as_str()).unwrap_or("all");
    let check_only = mode == "check";
    let want = |id: u32| -> bool {
        if mode == "all" || mode == "check" { return true; }
        mode.split(',').any(|s| s.parse::<u32>().ok() == Some(id))
    };
    let data = fs::read(path).unwrap();
    let blks = load_blocks(&data, ia.max(ib) + 1);
    let (ba, bb) = (&blks[ia], &blks[ib]);

    let mut t32_a: [HuffU32<1024>; MAX_GROUPS] = std::array::from_fn(|_| HuffU32::new());
    let mut t32_b: [HuffU32<1024>; MAX_GROUPS] = std::array::from_fn(|_| HuffU32::new());
    let mut t32_9a: [HuffU32<512>; MAX_GROUPS] = std::array::from_fn(|_| HuffU32::new());
    let mut t32_9b: [HuffU32<512>; MAX_GROUPS] = std::array::from_fn(|_| HuffU32::new());
    let mut t16_a: [HuffU16; MAX_GROUPS] = std::array::from_fn(|_| HuffU16::new());
    let mut t16_b: [HuffU16; MAX_GROUPS] = std::array::from_fn(|_| HuffU16::new());

    for g in 0..ba.n_groups {
        t32_a[g].build(&ba.lens[g], ba.n_sel >= 64, ba.n_sel >= 1024);
        t32_9a[g].build(&ba.lens[g], ba.n_sel >= 64, ba.n_sel >= 1024);
        t16_a[g].build(&ba.lens[g], ba.n_sel >= 64, ba.n_sel >= 1024);
    }
    for g in 0..bb.n_groups {
        t32_b[g].build(&bb.lens[g], bb.n_sel >= 64, bb.n_sel >= 1024);
        t32_9b[g].build(&bb.lens[g], bb.n_sel >= 64, bb.n_sel >= 1024);
        t16_b[g].build(&bb.lens[g], bb.n_sel >= 64, bb.n_sel >= 1024);
    }

    let mut ca = [0u8; CHUNK_LEN];
    let mut cb = [0u8; CHUNK_LEN];
    let mut pa = Patches::new();
    let mut pb = Patches::new();
    let mut oa = Vec::with_capacity(ba.expected.len());
    let mut ob = Vec::with_capacity(bb.expected.len());

    if !check_only {
        trace_init(0);
    }

    unsafe {
        if want(1) {
            oa.clear(); ob.clear();
            if !check_only { mark(1); }
            decode_u32_1s(&t32_a, ba, &data, &mut ca, &mut pa, &mut oa);
            decode_u32_1s(&t32_b, bb, &data, &mut cb, &mut pb, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_1s_a", &oa, &ba.expected);
            check_exact("u32_b10_1s_b", &ob, &bb.expected);
        }
        if want(2) {
            oa.clear(); ob.clear();
            if !check_only { mark(2); }
            decode_u32_2s(&t32_a, &t32_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_2s_a", &oa, &ba.expected);
            check_exact("u32_b10_2s_b", &ob, &bb.expected);
        }
        if want(3) {
            oa.clear(); ob.clear();
            if !check_only { mark(3); }
            decode_u32_2s(&t32_9a, &t32_9b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b9_2s_a", &oa, &ba.expected);
            check_exact("u32_b9_2s_b", &ob, &bb.expected);
        }
        if want(4) {
            oa.clear(); ob.clear();
            if !check_only { mark(4); }
            decode_u16_1s_pdep(&t16_a, ba, &data, &mut ca, &mut pa, &mut oa);
            decode_u16_1s_pdep(&t16_b, bb, &data, &mut cb, &mut pb, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_1s_a", &oa, &ba.expected);
            check_exact("u16_a2_1s_b", &ob, &bb.expected);
        }
        if want(5) {
            oa.clear(); ob.clear();
            if !check_only { mark(5); }
            decode_u16_2s::<true, false>(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_2s_pdep_a", &oa, &ba.expected);
            check_exact("u16_a2_2s_pdep_b", &ob, &bb.expected);
        }
        if want(6) {
            oa.clear(); ob.clear();
            if !check_only { mark(6); }
            decode_u16_2s::<false, true>(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_2s_alu_a", &oa, &ba.expected);
            check_exact("u16_a2_2s_alu_b", &ob, &bb.expected);
        }
        let both_single = (0..ba.n_groups).all(|g| t16_a[g].lut.iter().all(|&e| (e >> 14) <= 1))
            && (0..bb.n_groups).all(|g| t16_b[g].lut.iter().all(|&e| (e >> 14) <= 1));
        if want(7) && both_single {
            oa.clear(); ob.clear();
            if !check_only { mark(7); }
            decode_u16_k1_2s(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_k1_2s_a", &oa, &ba.expected);
            check_exact("u16_k1_2s_b", &ob, &bb.expected);
        }
        if want(8) {
            if !check_only { mark(8); }
            for g in 0..ba.n_groups { t16_a[g].build(&ba.lens[g], ba.n_sel >= 64, ba.n_sel >= 1024); }
            for g in 0..bb.n_groups { t16_b[g].build(&bb.lens[g], bb.n_sel >= 64, bb.n_sel >= 1024); }
            if !check_only { mark(0); }
        }
        if want(9) {
            if !check_only { mark(9); }
            for g in 0..ba.n_groups { t32_a[g].build(&ba.lens[g], ba.n_sel >= 64, ba.n_sel >= 1024); }
            for g in 0..bb.n_groups { t32_b[g].build(&bb.lens[g], bb.n_sel >= 64, bb.n_sel >= 1024); }
            if !check_only { mark(0); }
        }
        if want(10) {
            oa.clear(); ob.clear();
            if !check_only { mark(10); }
            decode_u16_2s_v2(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_2s_v2_a", &oa, &ba.expected);
            check_exact("u16_a2_2s_v2_b", &ob, &bb.expected);
        }
        if want(11) {
            oa.clear(); ob.clear();
            if !check_only { mark(11); }
            decode_u32_2s_v2(&t32_a, &t32_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_2s_v2_a", &oa, &ba.expected);
            check_exact("u32_b10_2s_v2_b", &ob, &bb.expected);
        }
        if want(12) {
            oa.clear(); ob.clear();
            if !check_only { mark(12); }
            decode_u32_2s_v2(&t32_9a, &t32_9b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b9_2s_v2_a", &oa, &ba.expected);
            check_exact("u32_b9_2s_v2_b", &ob, &bb.expected);
        }
        if want(13) {
            oa.clear(); ob.clear();
            if !check_only { mark(13); }
            decode_u32_1s_v3(&t32_a, ba, &data, &mut ca, &mut pa, &mut oa);
            decode_u32_1s_v3(&t32_b, bb, &data, &mut cb, &mut pb, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_1s_v3_a", &oa, &ba.expected);
            check_exact("u32_b10_1s_v3_b", &ob, &bb.expected);
        }
        if want(14) {
            oa.clear(); ob.clear();
            if !check_only { mark(14); }
            decode_u32_2s_v3(&t32_a, &t32_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_2s_v3_a", &oa, &ba.expected);
            check_exact("u32_b10_2s_v3_b", &ob, &bb.expected);
        }
        if want(15) {
            oa.clear(); ob.clear();
            if !check_only { mark(15); }
            decode_u16_2s_v3(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_2s_v3_a", &oa, &ba.expected);
            check_exact("u16_a2_2s_v3_b", &ob, &bb.expected);
        }
        if want(16) {
            oa.clear(); ob.clear();
            if !check_only { mark(16); }
            decode_u32_2s_v3(&t32_9a, &t32_9b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b9_2s_v3_a", &oa, &ba.expected);
            check_exact("u32_b9_2s_v3_b", &ob, &bb.expected);
        }
        if want(17) {
            oa.clear(); ob.clear();
            if !check_only { mark(17); }
            decode_u32_2s_v4(&t32_a, &t32_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u32_b10_2s_v4_a", &oa, &ba.expected);
            check_exact("u32_b10_2s_v4_b", &ob, &bb.expected);
        }
        if want(18) {
            oa.clear(); ob.clear();
            if !check_only { mark(18); }
            decode_u16_2s_v4(&t16_a, &t16_b, ba, bb, &data, &mut ca, &mut cb, &mut pa, &mut pb, &mut oa, &mut ob);
            if !check_only { mark(0); }
            check_exact("u16_a2_2s_v4_a", &oa, &ba.expected);
            check_exact("u16_a2_2s_v4_b", &ob, &bb.expected);
        }
    }
    println!(
        "EXACT OK: {path} blk {ia} ({} syms, {} runs, multi={}) + blk {ib} ({} syms, {} runs, multi={}) mode={mode}",
        ba.expected.len(), ba.runs.len(), t16_a[0].multi,
        bb.expected.len(), bb.runs.len(), t16_b[0].multi,
    );
}
