#![forbid(unsafe_code)]
//! Shipped-equivalent `B=10, K<=3` canonical Huffman scanner with:
//! 1. Exact sub-stage timing dissection (`header_sel`, `code_lens`, `build_lut`, `decode_run`, `flush_u16`).
//! 2. Per-group usage-gated table construction (`BuildPolicy::GroupGated`) vs block-wide `BuildPolicy::Shipped`.
//! 3. Exact `decode_certified_runs` for decoding independent selector-run bit intervals certified by `ZC8`/`FN4`/`FB8`.

use std::time::Instant;

use mibz2::block::{BLOCK_MAGIC, END_MAGIC, MAX_SYMS};
use mibz2::ErrorKind;

pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_ALPHA: usize = 258;
pub const MAX_CODE_LEN: usize = 23;
pub const GROUP: usize = 50;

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

const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;

/// Fast MSB-first bit register mirroring `src/bits.rs::Reg`.
#[derive(Clone, Copy)]
pub struct FastReg {
    pub buf: u64,
    pub live: u32,
    pub pos: usize,
}

impl FastReg {
    #[inline(always)]
    pub fn at(data: &[u8], bit: u64) -> Self {
        let mut r = Self {
            buf: 0,
            live: 0,
            pos: (bit / 8) as usize,
        };
        r.refill(data);
        let skip = (bit & 7) as u32;
        if skip > 0 {
            r.skip_short(skip);
        }
        r
    }

    #[inline(always)]
    pub fn refill(&mut self, data: &[u8]) {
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
    fn refill_slow(mut self, data: &[u8]) -> Self {
        while self.live <= 56 {
            let b = data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.buf |= (b as u64) << (56 - self.live);
            self.live += 8;
        }
        self
    }

    #[inline(always)]
    pub fn bit_pos(&self) -> u64 {
        (self.pos as u64) * 8 - (self.live as u64)
    }

    #[inline(always)]
    pub fn overran(&self, data: &[u8]) -> bool {
        self.bit_pos() > (data.len() as u64) * 8
    }

    #[inline(always)]
    pub fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    pub fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        self.peek_live(n)
    }

    #[inline(always)]
    pub fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }

    #[inline(always)]
    pub fn skip_short_shl_low4(&mut self, e: u32) {
        self.buf = self.buf.wrapping_shl(e);
        self.live -= e & 15;
    }

    #[inline(always)]
    pub fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let v = self.peek(data, n);
        self.skip_short(n);
        v
    }

    #[inline(always)]
    pub fn bit(&mut self, data: &[u8]) -> bool {
        self.bits(data, 1) != 0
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

/// Table construction policy under test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildPolicy {
    /// Exact shipped policy from `src/block.rs`: gate `K=2` at block `n_sel >= 64`,
    /// `K=3` at block `n_sel >= 1024`, always build `SubLut`.
    Shipped,
    /// Per-group usage-gated policy: gate `K=2`, `K=3`, and `SubLut` independently on each
    /// group's actual selector count `group_sel[g]` (each selector = up to 50 symbols).
    GroupGated {
        pair_sel: u32,
        triple_sel: u32,
        sublut_sel: u32,
    },
}

/// Canonical `B=10, K<=3` Huffman table mirroring `src/huff.rs`.
pub struct HuffTable {
    pub lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl Default for HuffTable {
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

#[cold]
#[inline(always)]
fn cold() {}

impl HuffTable {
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

        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs, build_sublut);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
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
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: FastReg, data: &[u8]) -> (Result<u16, ErrorKind>, FastReg) {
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
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        r.refill(data);
        (self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode), r)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run(
        &self,
        r_out: &mut FastReg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut Vec<u16>,
        target: usize,
        flush_ns: &mut u64,
        time_flush: bool,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! do_flush {
            ($slice:expr) => {{
                if time_flush {
                    let t0 = Instant::now();
                    patches.flush($slice, syms);
                    *flush_ns += t0.elapsed().as_nanos() as u64;
                } else {
                    patches.flush($slice, syms);
                }
            }};
        }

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
                        do_flush!(&chunk[..at]);
                        syms.push(s);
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
                        do_flush!(&chunk[..ck]);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(12, |batch, bk| {
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, true, true);
            });
        } else {
            batches!(5, |batch, bk| {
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
        }
        if ck > CHUNK_STOP {
            do_flush!(&chunk[..ck]);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}

/// Reusable scratch matching `mibz2::block::ScanScratch`.
pub struct DissectScratch {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[HuffTable; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for DissectScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| HuffTable::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

/// Parsed block metadata (for census & bit-clock drivers).
#[derive(Clone, Debug)]
pub struct ParsedHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub alpha: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub runs: Vec<(u8, u16)>,
    pub group_sel: [u32; MAX_GROUPS],
    pub code_lens: Vec<Vec<u8>>,
    pub payload_start_bit: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SubStageTimes {
    pub header_sel_ns: u64,
    pub code_lens_ns: u64,
    pub build_lut_ns: u64,
    pub decode_run_ns: u64,
    pub flush_u16_ns: u64,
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
    r: &mut FastReg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, [u32; MAX_GROUPS]), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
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
            runs[n_runs] = (g, run as u16);
            group_sel[g as usize] += run as u32;
            n_runs += 1;
            g = mtf_take(&mut mtf, j);
            run = 1;
            rem -= 1;
        }
        runs[n_runs] = (g, run as u16);
        group_sel[g as usize] += run as u32;
        n_runs += 1;
        return Ok((n_runs, group_sel));
    }

    // Slow overrun-checked path mirroring `src/block.rs`.
    let mut prev: Option<(u8, u16)> = None;
    for i in 0..n_sel {
        let mut j = 0usize;
        while r.bit(data) {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
            if r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        if r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        if i < MAX_SELECTORS {
            let g = mtf_take(&mut mtf, j);
            group_sel[g as usize] += 1;
            match prev {
                Some((pg, cnt)) if pg == g => prev = Some((pg, cnt + 1)),
                Some(pair) => {
                    runs[n_runs] = pair;
                    n_runs += 1;
                    prev = Some((g, 1));
                }
                None => prev = Some((g, 1)),
            }
        }
    }
    if let Some(pair) = prev {
        runs[n_runs] = pair;
        n_runs += 1;
    }
    Ok((n_runs, group_sel))
}

#[inline(always)]
fn read_lengths(r: &mut FastReg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let data_len = data.len();
    let alpha = lens.len();
    let mut curr = r.bits(data, 5) as i32;
    let mut i = 0usize;
    while i < alpha {
        if r.live < 8 {
            r.refill(data);
        }
        if (r.buf >> 63) == 0 && (1..=20).contains(&curr) && r.pos <= data_len {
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
        if r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        lens[i] = curr as u8;
        i += 1;
    }
    Ok(())
}

pub enum DissectItem {
    Block {
        crc: u32,
        orig_ptr: u32,
        end_bit: u64,
        syms_len: usize,
    },
    End {
        stored_crc: u32,
        end_bit: u64,
    },
}

/// Parse only the header (magic, CRC, orig_ptr, in_use, selectors, code_lens) starting at `bit`.
pub fn parse_block_header(
    data: &[u8],
    bit: u64,
    level: u32,
) -> Result<Result<ParsedHeader, (u32, u64)>, ErrorKind> {
    let mut r = FastReg::at(data, bit);
    let magic = ((r.bits(data, 24) as u64) << 24) | (r.bits(data, 24) as u64);
    if magic == END_MAGIC {
        let stored = r.bits(data, 32);
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        return Ok(Err((stored, r.bit_pos())));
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
    let mut runs_buf = Box::new([(0u8, 0u16); MAX_SELECTORS]);
    let (n_runs, group_sel) = read_selectors(&mut r, data, n_groups, n_sel, &mut runs_buf)?;
    let mut code_lens = Vec::with_capacity(n_groups);
    for _ in 0..n_groups {
        let mut lens = vec![0u8; alpha];
        read_lengths(&mut r, data, &mut lens)?;
        code_lens.push(lens);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok(Ok(ParsedHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        alpha,
        n_groups,
        n_sel,
        runs: runs_buf[..n_runs].to_vec(),
        group_sel,
        code_lens,
        payload_start_bit: r.bit_pos(),
    }))
}

/// Full item scan under `policy`, optionally recording exact per-stage nanosecond breakdown.
#[allow(clippy::too_many_arguments)]
pub fn scan_item(
    data: &[u8],
    bit: u64,
    level: u32,
    policy: BuildPolicy,
    syms: &mut Vec<u16>,
    scratch: &mut DissectScratch,
    mut times: Option<&mut SubStageTimes>,
) -> Result<DissectItem, ErrorKind> {
    let t0 = times.as_ref().map(|_| Instant::now());
    let mut r = FastReg::at(data, bit);
    let magic = ((r.bits(data, 24) as u64) << 24) | (r.bits(data, 24) as u64);
    if magic == END_MAGIC {
        let stored_crc = r.bits(data, 32);
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        return Ok(DissectItem::End {
            stored_crc,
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
    let in_use16 = r.bits(data, 16) as u16;
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let w = r.bits(data, 16) as u16;
            n_in_use += w.count_ones() as usize;
        }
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
    let (n_runs, group_sel) = read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs)?;
    if let (Some(ts), Some(t0)) = (times.as_deref_mut(), t0) {
        ts.header_sel_ns += t0.elapsed().as_nanos() as u64;
    }

    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        let tl = times.as_ref().map(|_| Instant::now());
        read_lengths(&mut r, data, &mut lens[..alpha])?;
        if let (Some(ts), Some(tl)) = (times.as_deref_mut(), tl) {
            ts.code_lens_ns += tl.elapsed().as_nanos() as u64;
        }
        let gsel = group_sel[g];
        if gsel > 0 {
            let tb = times.as_ref().map(|_| Instant::now());
            let (bp, bt, bs) = match policy {
                BuildPolicy::Shipped => (n_sel >= PAIR_GATE_SEL, n_sel >= TRIPLE_GATE_SEL, true),
                BuildPolicy::GroupGated {
                    pair_sel,
                    triple_sel,
                    sublut_sel,
                } => (gsel >= pair_sel, gsel >= triple_sel, gsel >= sublut_sel),
            };
            scratch.tables[g].build_into(&lens[..alpha], bp, bt, bs);
            if let (Some(ts), Some(tb)) = (times.as_deref_mut(), tb) {
                ts.build_lut_ns += tb.elapsed().as_nanos() as u64;
            }
        }
    }

    if syms.capacity() < MAX_SYMS {
        syms.clear();
        syms.reserve(MAX_SYMS);
    } else {
        syms.clear();
    }

    let td = times.as_ref().map(|_| Instant::now());
    let mut flush_ns = 0u64;
    let time_flush = times.is_some();
    let data_len = data.len();
    let mut ck = 0usize;
    scratch.patches.clear();

    let mut hit_eob = false;
    'runs: for &(g, n) in &scratch.runs[..n_runs] {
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
                syms,
                take * GROUP,
                &mut flush_ns,
                time_flush,
            )? {
                true => {
                    hit_eob = true;
                    break 'runs;
                }
                false => {}
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }

    if let (Some(ts), Some(td)) = (times.as_deref_mut(), td) {
        let tot = td.elapsed().as_nanos() as u64;
        ts.flush_u16_ns += flush_ns;
        ts.decode_run_ns += tot.saturating_sub(flush_ns);
    }

    if !hit_eob {
        return Err(ErrorKind::SelectorOverrun);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok(DissectItem::Block {
        crc,
        orig_ptr,
        end_bit: r.bit_pos(),
        syms_len: syms.len(),
    })
}

/// Certified coalesced selector-run bit interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CertifiedRun {
    pub group: u8,
    pub start_bit: u64,
    pub target_syms: usize,
    pub is_terminal: bool,
}

/// Decode a contiguous slice of certified runs using prebuilt `HuffTable`s into `out_syms`,
/// returning `(end_bit, hit_eob)`. Used by parallel interior workers after `ZC8`/`FN4`/`FB8`
/// locates selector boundaries.
pub fn decode_certified_slice(
    tables: &[HuffTable; MAX_GROUPS],
    data: &[u8],
    certified: &[CertifiedRun],
    out_syms: &mut Vec<u16>,
) -> Result<(u64, bool), ErrorKind> {
    out_syms.clear();
    if certified.is_empty() {
        return Ok((0, false));
    }
    let mut chunk = [0u8; CHUNK_LEN];
    let mut patches = Patches::default();
    let mut ck = 0usize;
    let mut flush_ns = 0u64;
    let mut r = FastReg::at(data, certified[0].start_bit);
    let data_len = data.len();

    for cr in certified {
        let t = &tables[cr.group as usize];
        // Note: adjacent certified runs are contiguous in bit position, so `r` already sits at `cr.start_bit`.
        debug_assert_eq!(r.bit_pos(), cr.start_bit);
        let mut rem_groups = cr.target_syms / GROUP;
        while rem_groups > 0 {
            let need = rem_groups * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem_groups, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            if t.decode_run(
                &mut r,
                data,
                &mut chunk,
                &mut patches,
                &mut ck,
                out_syms,
                take * GROUP,
                &mut flush_ns,
                false,
            )? {
                return Ok((r.bit_pos(), true));
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem_groups -= take;
        }
    }
    if ck > 0 {
        patches.flush(&chunk[..ck], out_syms);
    }
    Ok((r.bit_pos(), false))
}
