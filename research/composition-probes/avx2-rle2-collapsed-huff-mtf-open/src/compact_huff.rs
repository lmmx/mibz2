#![deny(unsafe_op_in_unsafe_fn)]
//! Mechanism 2 Huffman front-end (`adaptive-lut-bijective-avx2-mtf-direct-outq`):
//! Compact BMI2 adaptive `B=10 K=3` (`4 KiB/table`, L1d-resident multi-symbol) / `B=12 K=1`
//! (`16 KiB/table`, lazily allocated single-symbol LUT for wide-alphabet `!multi` blocks such as
//! `records`/`random`, `0 B` extra heap on Open/Wikidata/text).
//!
//! Fixes `fused_huff::decode_runs_bmi2`'s `3,064 insns / 1,152 %rsp` spill bloat by keeping
//! `decode_run_multi_bmi2` / `decode_run_single_bmi2` as separate `#[inline(never)]` kernels
//! and isolating every slow/flush path in `#[cold] #[inline(never)]` helpers, while using
//! `&mut [u8; 20]` batch windows (`bk & 15`) for zero-bounds-check register-clean hot loops.
//!
//! Safety (B5): `#![deny(unsafe_op_in_unsafe_fn)]`. The only `unsafe` blocks are runtime-gated
//! calls to `#[target_feature(enable = "bmi2")]` entry points after
//! `std::is_x86_feature_detected!("bmi2")`, whose bodies contain 100% safe Rust. A portable
//! scalar path executes the exact same inner functions when `force_scalar` is enabled.

use fused_scan_mtf::fused_huff::{
    AlignedChunk, BlockMeta, ChunkSink, FusedItem, Patches, CHUNK_STOP, GROUP, LUT_BITS, MAX_ALPHA,
    MAX_GROUPS, MAX_SELECTORS,
};
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;

const LUT_LEN: usize = 1 << LUT_BITS;
const LUT12_BITS: u32 = 12;
const LUT12_LEN: usize = 1 << LUT12_BITS;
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
const BATCH_SYMS: usize = 12;
const SINGLE_STEPS: usize = 4;
const CHUNK_MASK: usize = 4095;

#[derive(Clone, Copy)]
struct Reg {
    pos: usize,
    buf: u64,
    live: u32,
}

impl Reg {
    #[inline]
    fn from_bit(data: &[u8], bit_pos: u64) -> Self {
        let byte_pos = (bit_pos >> 3) as usize;
        let bit_off = (bit_pos & 7) as u32;
        let mut r = Self {
            pos: byte_pos.min(data.len()),
            buf: 0,
            live: 0,
        };
        r.refill(data);
        if bit_off > 0 {
            r.skip(bit_off);
        }
        r
    }

    #[inline(always)]
    fn bit_pos(&self) -> u64 {
        (self.pos as u64)
            .saturating_mul(8)
            .saturating_sub(self.live as u64)
    }

    #[inline(always)]
    fn overran(&self, data: &[u8]) -> bool {
        self.bit_pos() > (data.len() as u64).saturating_mul(8)
    }

    #[inline(always)]
    fn refill(&mut self, data: &[u8]) {
        if let Some(bytes) = data.get(self.pos..self.pos + 8) {
            let w = u64::from_be_bytes(bytes.try_into().unwrap());
            let shift = self.live;
            self.buf |= w >> shift;
            let bytes_read = ((63 - shift) >> 3) as usize;
            self.pos += bytes_read;
            self.live = shift + (bytes_read as u32) * 8;
        } else {
            self.refill_tail(data);
        }
    }

    #[cold]
    #[inline(never)]
    fn refill_tail(&mut self, data: &[u8]) {
        while self.live <= 56 {
            let b = if self.pos < data.len() {
                data[self.pos]
            } else {
                0
            };
            self.pos += 1;
            self.buf |= (b as u64) << (56 - self.live);
            self.live += 8;
        }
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
        self.buf <<= n;
        self.live = self.live.wrapping_sub(n);
    }

    #[inline(always)]
    fn skip_short_low4(&mut self, e: u32) {
        let n = e & 15;
        self.buf <<= n;
        self.live = self.live.wrapping_sub(n);
    }

    #[inline(always)]
    fn skip(&mut self, n: u32) {
        if n >= 64 {
            self.buf = 0;
            self.live = 0;
        } else if n > 0 {
            self.buf <<= n;
            self.live = self.live.saturating_sub(n);
        }
    }

    #[inline]
    fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let v = self.peek(data, n);
        self.skip(n);
        v
    }

    #[inline]
    fn take(&mut self, data: &[u8], n: u32) -> Result<u32, ErrorKind> {
        let v = self.bits(data, n);
        if self.pos > data.len() && self.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        Ok(v)
    }

    #[inline]
    fn take_u48(&mut self, data: &[u8]) -> Result<u64, ErrorKind> {
        let hi = self.take(data, 24)? as u64;
        let lo = self.take(data, 24)? as u64;
        Ok((hi << 24) | lo)
    }
}

#[cold]
#[inline(always)]
fn cold_hint() {}

#[cold]
#[inline(never)]
fn flush_sink_partial<S: ChunkSink>(
    sink: &mut S,
    chunk: &AlignedChunk,
    len: usize,
    patches: &mut Patches,
) -> Result<(), ErrorKind> {
    let res = sink.flush_chunk(&chunk.bytes, len, patches.slice(), false);
    patches.clear();
    res
}

#[cold]
#[inline(never)]
fn flush_sink_final<S: ChunkSink>(
    sink: &mut S,
    chunk: &AlignedChunk,
    len: usize,
    patches: &mut Patches,
) -> Result<(), ErrorKind> {
    let res = sink.flush_chunk(&chunk.bytes, len, patches.slice(), true);
    patches.clear();
    res
}

#[repr(C, align(64))]
struct CompactHuff {
    lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    multi: bool,
    use_lut12: bool,
    alpha: i32,
    eob: u16,
}

impl Default for CompactHuff {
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
            use_lut12: false,
            alpha: 0,
            eob: 0,
        }
    }
}

impl CompactHuff {
    fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        allow_lut12: bool,
        lut12_slot: &mut Option<Box<[u32; LUT12_LEN]>>,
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
        // Adaptive B=12 single-symbol LUT only on wide-alphabet `!multi` blocks (`records`/`random`)
        // where codes > 10 bits are hot, keeping 0 B extra heap on Open/Wikidata/text.
        self.use_lut12 = !self.multi && allow_lut12 && max_l > LUT_BITS as usize;
        if self.use_lut12 {
            let tbl = lut12_slot.get_or_insert_with(|| Box::new([0u32; LUT12_LEN]));
            self.fill_lut12(min_l as u32, max_l, tbl);
        } else {
            self.fill_lut(min_l as u32, max_l, build_pairs);
            if build_pairs && build_triples {
                self.fill_triples(min_l as u32);
            }
        }
    }

    fn fill_lut12(&mut self, min_len: u32, max_l: usize, tbl: &mut [u32; LUT12_LEN]) {
        let alpha = self.alpha;
        let eob = self.eob;
        let mut a = 0i64;
        let mut filled_to = 0usize;
        let hi_zn = (max_l as u32).min(LUT12_BITS);
        for zn in min_len..=hi_zn {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            if hi >= a {
                let sh = (LUT12_BITS - zn) as usize;
                let span = 1usize << sh;
                let base_zn = self.base[zn as usize];
                for p in a..=hi {
                    let off = (p as usize) << sh;
                    let idx = (p as i32) - base_zn;
                    let e = match (0..alpha).contains(&idx).then(|| self.perm[idx as usize]) {
                        Some(s) if s == eob => EOB_FAST | zn,
                        Some(256) => SYM256 | zn,
                        Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                        None => BAD,
                    };
                    tbl[off..off + span].fill(e);
                }
                filled_to = ((hi + 1) << sh) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        if filled_to < LUT12_LEN {
            if max_l <= LUT12_BITS as usize {
                tbl[filled_to..].fill(BAD);
            } else {
                tbl[filled_to..].fill(0);
            }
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

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn handle_slow_sym<S: ChunkSink>(
        &self,
        e: u32,
        r: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        at: usize,
        sink: &mut S,
    ) -> Result<bool, ErrorKind> {
        if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            if let Some(slot) = patches.pos.get_mut(patches.len) {
                *slot = at as u16;
                patches.len += 1;
            }
            chunk.bytes[at] = 0;
            return Ok(false);
        }
        let (sym_res, after) = self.decode_entry_slow(e, *r, data);
        *r = after;
        let s = sym_res?;
        if s == self.eob {
            flush_sink_final(sink, chunk, at, patches)?;
            return Ok(true);
        }
        if s > 255 {
            if let Some(slot) = patches.pos.get_mut(patches.len) {
                *slot = at as u16;
                patches.len += 1;
            }
        }
        chunk.bytes[at] = s as u8;
        Ok(false)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_multi_inner<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let mut rem_syms = target;
        let lut = &self.lut;

        r.refill(data);
        while rem_syms >= BATCH_SYMS {
            let stop_ck = (ck + (rem_syms - BATCH_SYMS)).min(CHUNK_STOP);
            let before_ck = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk.bytes[ck..ck + 20]).try_into().unwrap();
                let mut bk;
                // Fast path handles all 4 lookups with ZERO bounds checks; slow path exits batch.
                let e0 = lut[r.peek_live(LUT_BITS) as usize];
                let c0 = (e0 >> CNT_SH) as usize;
                if c0 != 0 {
                    r.skip_short_low4(e0);
                    batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());
                    bk = c0;
                    let e1 = lut[r.peek_live(LUT_BITS) as usize];
                    let c1 = (e1 >> CNT_SH) as usize;
                    if c1 != 0 {
                        r.skip_short_low4(e1);
                        let i1 = bk & 15;
                        batch[i1..i1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());
                        bk += c1;
                        let e2 = lut[r.peek_live(LUT_BITS) as usize];
                        let c2 = (e2 >> CNT_SH) as usize;
                        if c2 != 0 {
                            r.skip_short_low4(e2);
                            let i2 = bk & 15;
                            batch[i2..i2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
                            bk += c2;
                            let e3 = lut[r.peek_live(LUT_BITS) as usize];
                            r.refill(data);
                            let c3 = (e3 >> CNT_SH) as usize;
                            if c3 != 0 {
                                r.skip_short_low4(e3);
                                let i3 = bk & 15;
                                batch[i3..i3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
                                ck += bk + c3;
                                continue;
                            }
                            ck += bk;
                            cold_hint();
                            if self.handle_slow_sym(e3, &mut r, data, chunk, patches, ck, sink)? {
                                *ck_out = 0;
                                *r_out = r;
                                return Ok(true);
                            }
                            ck += 1;
                            continue;
                        }
                        ck += bk;
                        cold_hint();
                        if self.handle_slow_sym(e2, &mut r, data, chunk, patches, ck, sink)? {
                            *ck_out = 0;
                            *r_out = r;
                            return Ok(true);
                        }
                        ck += 1;
                        continue;
                    }
                    ck += bk;
                    cold_hint();
                    if self.handle_slow_sym(e1, &mut r, data, chunk, patches, ck, sink)? {
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    ck += 1;
                    continue;
                }
                cold_hint();
                if self.handle_slow_sym(e0, &mut r, data, chunk, patches, ck, sink)? {
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                ck += 1;
            }
            rem_syms -= ck - before_ck;
            if ck > CHUNK_STOP {
                if let Err(err) = flush_sink_partial(sink, chunk, ck, patches) {
                    *r_out = r;
                    *ck_out = 0;
                    return Err(err);
                }
                ck = 0;
            }
        }

        self.decode_run_tail(&mut r, data, chunk, patches, &mut ck, sink, rem_syms, true)?;
        if ck == usize::MAX {
            *ck_out = 0;
            *r_out = r;
            return Ok(true);
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_single_inner<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let mut rem_syms = target;
        let lut = &self.lut;

        r.refill(data);
        while rem_syms >= SINGLE_STEPS {
            let stop_ck = (ck + (rem_syms - SINGLE_STEPS)).min(CHUNK_STOP);
            let before_ck = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 4] = (&mut chunk.bytes[ck..ck + 4]).try_into().unwrap();
                let e0 = lut[r.peek_live(LUT_BITS) as usize];
                if (e0 >> CNT_SH) != 0 {
                    r.skip_short_low4(e0);
                    batch[0] = (e0 >> SYM1) as u8;
                    let e1 = lut[r.peek_live(LUT_BITS) as usize];
                    if (e1 >> CNT_SH) != 0 {
                        r.skip_short_low4(e1);
                        batch[1] = (e1 >> SYM1) as u8;
                        let e2 = lut[r.peek_live(LUT_BITS) as usize];
                        if (e2 >> CNT_SH) != 0 {
                            r.skip_short_low4(e2);
                            batch[2] = (e2 >> SYM1) as u8;
                            let e3 = lut[r.peek_live(LUT_BITS) as usize];
                            r.refill(data);
                            if (e3 >> CNT_SH) != 0 {
                                r.skip_short_low4(e3);
                                batch[3] = (e3 >> SYM1) as u8;
                                ck += 4;
                                continue;
                            }
                            ck += 3;
                            cold_hint();
                            if self.handle_slow_sym(e3, &mut r, data, chunk, patches, ck, sink)? {
                                *ck_out = 0;
                                *r_out = r;
                                return Ok(true);
                            }
                            ck += 1;
                            continue;
                        }
                        ck += 2;
                        cold_hint();
                        if self.handle_slow_sym(e2, &mut r, data, chunk, patches, ck, sink)? {
                            *ck_out = 0;
                            *r_out = r;
                            return Ok(true);
                        }
                        ck += 1;
                        continue;
                    }
                    ck += 1;
                    cold_hint();
                    if self.handle_slow_sym(e1, &mut r, data, chunk, patches, ck, sink)? {
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    ck += 1;
                    continue;
                }
                cold_hint();
                if self.handle_slow_sym(e0, &mut r, data, chunk, patches, ck, sink)? {
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                ck += 1;
            }
            rem_syms -= ck - before_ck;
            if ck > CHUNK_STOP {
                if let Err(err) = flush_sink_partial(sink, chunk, ck, patches) {
                    *r_out = r;
                    *ck_out = 0;
                    return Err(err);
                }
                ck = 0;
            }
        }

        self.decode_run_tail(&mut r, data, chunk, patches, &mut ck, sink, rem_syms, false)?;
        if ck == usize::MAX {
            *ck_out = 0;
            *r_out = r;
            return Ok(true);
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }

    /// Adaptive `B=12` 4-step single-symbol loop for wide-alphabet `!multi` blocks
    /// (`records`/`random`): eliminates ~90% of `decode_entry_slow` calls (4 * 12 = 48 <= 56 live bits!).
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_single12_inner<S: ChunkSink>(
        &self,
        lut12: &[u32; LUT12_LEN],
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let mut rem_syms = target;

        r.refill(data);
        while rem_syms >= SINGLE_STEPS {
            let stop_ck = (ck + (rem_syms - SINGLE_STEPS)).min(CHUNK_STOP);
            let before_ck = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 4] = (&mut chunk.bytes[ck..ck + 4]).try_into().unwrap();
                let e0 = lut12[r.peek_live(LUT12_BITS) as usize];
                if (e0 >> CNT_SH) != 0 {
                    r.skip_short_low4(e0);
                    batch[0] = (e0 >> SYM1) as u8;
                    let e1 = lut12[r.peek_live(LUT12_BITS) as usize];
                    if (e1 >> CNT_SH) != 0 {
                        r.skip_short_low4(e1);
                        batch[1] = (e1 >> SYM1) as u8;
                        let e2 = lut12[r.peek_live(LUT12_BITS) as usize];
                        if (e2 >> CNT_SH) != 0 {
                            r.skip_short_low4(e2);
                            batch[2] = (e2 >> SYM1) as u8;
                            let e3 = lut12[r.peek_live(LUT12_BITS) as usize];
                            r.refill(data);
                            if (e3 >> CNT_SH) != 0 {
                                r.skip_short_low4(e3);
                                batch[3] = (e3 >> SYM1) as u8;
                                ck += 4;
                                continue;
                            }
                            ck += 3;
                            cold_hint();
                            if self.handle_slow_sym(e3, &mut r, data, chunk, patches, ck, sink)? {
                                *ck_out = 0;
                                *r_out = r;
                                return Ok(true);
                            }
                            ck += 1;
                            continue;
                        }
                        ck += 2;
                        cold_hint();
                        if self.handle_slow_sym(e2, &mut r, data, chunk, patches, ck, sink)? {
                            *ck_out = 0;
                            *r_out = r;
                            return Ok(true);
                        }
                        ck += 1;
                        continue;
                    }
                    ck += 1;
                    cold_hint();
                    if self.handle_slow_sym(e1, &mut r, data, chunk, patches, ck, sink)? {
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    ck += 1;
                    continue;
                }
                cold_hint();
                if self.handle_slow_sym(e0, &mut r, data, chunk, patches, ck, sink)? {
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                ck += 1;
            }
            rem_syms -= ck - before_ck;
            if ck > CHUNK_STOP {
                if let Err(err) = flush_sink_partial(sink, chunk, ck, patches) {
                    *r_out = r;
                    *ck_out = 0;
                    return Err(err);
                }
                ck = 0;
            }
        }

        while rem_syms > 0 {
            let e = lut12[r.peek(data, LUT12_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                r.skip_short_low4(e);
                chunk.bytes[ck & CHUNK_MASK] = (e >> SYM1) as u8;
            } else if self.handle_slow_sym(e, &mut r, data, chunk, patches, ck, sink)? {
                *ck_out = 0;
                *r_out = r;
                return Ok(true);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            flush_sink_partial(sink, chunk, ck, patches)?;
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_tail<S: ChunkSink>(
        &self,
        r: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck: &mut usize,
        sink: &mut S,
        mut rem_syms: usize,
        allow_multi: bool,
    ) -> Result<(), ErrorKind> {
        if allow_multi {
            while rem_syms >= 3 {
                if r.live < LUT_BITS {
                    r.refill(data);
                }
                let e = self.lut[r.peek_live(LUT_BITS) as usize];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_low4(e);
                    let idx = *ck & CHUNK_MASK;
                    chunk.bytes[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    *ck += c;
                    rem_syms -= c;
                } else {
                    if self.handle_slow_sym(e, r, data, chunk, patches, *ck, sink)? {
                        *ck = usize::MAX;
                        return Ok(());
                    }
                    *ck += 1;
                    rem_syms -= 1;
                }
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk.bytes[*ck & CHUNK_MASK] = s;
            } else if self.handle_slow_sym(e, r, data, chunk, patches, *ck, sink)? {
                *ck = usize::MAX;
                return Ok(());
            }
            *ck += 1;
            rem_syms -= 1;
        }
        if *ck > CHUNK_STOP {
            flush_sink_partial(sink, chunk, *ck, patches)?;
            *ck = 0;
        }
        Ok(())
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn decode_run_multi_bmi2<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_multi_inner(r_out, data, chunk, patches, ck_out, sink, target)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn decode_run_single_bmi2<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single_inner(r_out, data, chunk, patches, ck_out, sink, target)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    unsafe fn decode_run_single12_bmi2<S: ChunkSink>(
        &self,
        lut12: &[u32; LUT12_LEN],
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single12_inner(lut12, r_out, data, chunk, patches, ck_out, sink, target)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_multi_scalar<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_multi_inner(r_out, data, chunk, patches, ck_out, sink, target)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_single_scalar<S: ChunkSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single_inner(r_out, data, chunk, patches, ck_out, sink, target)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn decode_run_single12_scalar<S: ChunkSink>(
        &self,
        lut12: &[u32; LUT12_LEN],
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut AlignedChunk,
        patches: &mut Patches,
        ck_out: &mut usize,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single12_inner(lut12, r_out, data, chunk, patches, ck_out, sink, target)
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
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;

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
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        return Ok((n_runs, used));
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
    Ok((n_runs, used))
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
            let e = &DELTA_LUT[r.peek_live(8) as usize];
            if e.count > 0 && curr + (e.min_off as i32) >= 1 && curr + (e.max_off as i32) <= 20 {
                for j in 0..e.count as usize {
                    lens[i + j] = (curr + e.offs[j] as i32) as u8;
                }
                curr += e.net as i32;
                r.skip_short(e.bits as u32);
                i += e.count as usize;
                continue;
            }
        }
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if r.live < 2 {
                r.refill(data);
            }
            let b0 = (r.buf >> 63) as u32;
            r.buf <<= 1;
            r.live -= 1;
            if b0 == 0 {
                break;
            }
            let b1 = (r.buf >> 63) as u32;
            r.buf <<= 1;
            r.live -= 1;
            if b1 == 0 {
                curr += 1;
            } else {
                curr -= 1;
            }
            if r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        lens[i] = curr as u8;
        i += 1;
    }
    if r.pos > data_len && r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok(())
}

pub struct CompactScanScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[CompactHuff; MAX_GROUPS]>,
    lut12s: [Option<Box<[u32; LUT12_LEN]>>; MAX_GROUPS],
    chunk: Box<AlignedChunk>,
    patches: Box<Patches>,
    pub force_scalar: bool,
}

impl Default for CompactScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| CompactHuff::default())),
            lut12s: std::array::from_fn(|_| None),
            chunk: Box::default(),
            patches: Box::default(),
            force_scalar: false,
        }
    }
}

pub fn read_item_compact<S: ChunkSink>(
    data: &[u8],
    bit_pos: u64,
    level: u32,
    scratch: &mut CompactScanScratch,
    sink: &mut S,
) -> Result<FusedItem, ErrorKind> {
    let mut r = Reg::from_bit(data, bit_pos);
    let magic = r.take_u48(data)?;
    if magic == END_MAGIC {
        let combined_crc = r.take(data, 32)?;
        return Ok(FusedItem::End {
            combined_crc,
            end_bit: r.bit_pos(),
        });
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }

    let crc = r.take(data, 32)?;
    let randomised = r.take(data, 1)?;
    if randomised != 0 {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = r.take(data, 24)?;
    let max_len = (level as usize) * 100_000;
    if (orig_ptr as usize) > max_len + 10 {
        return Err(ErrorKind::BadOrigPtr);
    }

    let in_use_16 = r.take(data, 16)?;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if (in_use_16 & (1 << (15 - i))) != 0 {
            let sub = r.take(data, 16)?;
            for j in 0..16 {
                if (sub & (1 << (15 - j))) != 0 {
                    seq_to_unseq[n_in_use] = (i * 16 + j) as u8;
                    n_in_use += 1;
                }
            }
        }
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;

    let n_groups = r.take(data, 3)? as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.take(data, 15)? as usize;
    if n_sel == 0 {
        return Err(ErrorKind::BadSelectors);
    }

    let (n_runs, used_mask) = read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs)?;

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let allow_lut12 = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        read_lengths(&mut r, data, &mut lens[..alpha])?;
        if (used_mask & (1u8 << g)) != 0 {
            scratch.tables[g].build_into(
                &lens[..alpha],
                build_pairs,
                build_triples,
                allow_lut12,
                &mut scratch.lut12s[g],
            );
        }
    }

    sink.begin_block(&seq_to_unseq, n_in_use, max_len, n_sel);
    scratch.patches.clear();
    let mut ck = 0usize;

    let use_bmi2 = {
        #[cfg(target_arch = "x86_64")]
        {
            !scratch.force_scalar && std::is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    };

    let data_len = data.len();
    let runs = &scratch.runs[..n_runs];
    let tables = &scratch.tables;
    let lut12s = &scratch.lut12s;
    let chunk = &mut scratch.chunk;
    let patches = &mut scratch.patches;

    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        let lut12_opt = lut12s[g as usize].as_deref();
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
            let res = if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                {
                    if t.multi {
                        // SAFETY: `use_bmi2` checked `std::is_x86_feature_detected!("bmi2")`;
                        // `decode_run_multi_bmi2` executes safe Rust only.
                        unsafe {
                            t.decode_run_multi_bmi2(
                                &mut r,
                                data,
                                chunk,
                                patches,
                                &mut ck,
                                sink,
                                take * GROUP,
                            )
                        }
                    } else if t.use_lut12 {
                        let lut12 = lut12_opt.expect("lut12 built");
                        // SAFETY: `use_bmi2` checked `std::is_x86_feature_detected!("bmi2")`;
                        // `decode_run_single12_bmi2` executes safe Rust only.
                        unsafe {
                            t.decode_run_single12_bmi2(
                                lut12,
                                &mut r,
                                data,
                                chunk,
                                patches,
                                &mut ck,
                                sink,
                                take * GROUP,
                            )
                        }
                    } else {
                        // SAFETY: `use_bmi2` checked `std::is_x86_feature_detected!("bmi2")`;
                        // `decode_run_single_bmi2` executes safe Rust only.
                        unsafe {
                            t.decode_run_single_bmi2(
                                &mut r,
                                data,
                                chunk,
                                patches,
                                &mut ck,
                                sink,
                                take * GROUP,
                            )
                        }
                    }
                }
                #[cfg(not(target_arch = "x86_64"))]
                unreachable!()
            } else if t.multi {
                t.decode_run_multi_scalar(&mut r, data, chunk, patches, &mut ck, sink, take * GROUP)
            } else if t.use_lut12 {
                let lut12 = lut12_opt.expect("lut12 built");
                t.decode_run_single12_scalar(
                    lut12,
                    &mut r,
                    data,
                    chunk,
                    patches,
                    &mut ck,
                    sink,
                    take * GROUP,
                )
            } else {
                t.decode_run_single_scalar(
                    &mut r,
                    data,
                    chunk,
                    patches,
                    &mut ck,
                    sink,
                    take * GROUP,
                )
            };
            match res {
                Ok(true) => {
                    if r.pos > data_len && r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Ok(FusedItem::Block(BlockMeta {
                        crc,
                        orig_ptr,
                        max_len,
                        n_in_use,
                        end_bit: r.bit_pos(),
                    }));
                }
                Ok(false) => {}
                Err(err) => {
                    patches.clear();
                    if r.pos > data_len && r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                patches.clear();
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }

    patches.clear();
    if r.pos > data_len && r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Err(ErrorKind::SelectorOverrun)
}
