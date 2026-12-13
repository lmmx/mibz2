#![forbid(unsafe_code)]
//! Exact `#![forbid(unsafe_code)]` bzip2 block header parser, canonical Huffman
//! `B=10, K<=3, SubLut` decoder, exact Kraft expected bit-rate estimator, and
//! progressive `SymPacket` (`u8 + pos256`) streaming emitter.

use crate::equiv_mtf::SymPacket;
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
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

const PRE_STEPS: usize = 3;
const BATCH_SYMS: usize = 3 * (PRE_STEPS + 1);
const SINGLE_STEPS: usize = 5;

const LOW_MASK_SEL: [u64; MAX_GROUPS] =
    [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[derive(Clone, Copy, Debug)]
pub struct BitReg {
    pub pos: usize,
    pub buf: u64,
    pub live: u32,
}

impl BitReg {
    #[inline(always)]
    pub fn at(data: &[u8], bit: u64) -> Self {
        let mut r = Self {
            pos: (bit / 8) as usize,
            buf: 0,
            live: 0,
        };
        let rem = (bit % 8) as u32;
        if rem != 0 {
            r.refill(data);
            r.skip_short(rem);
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
    pub fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    pub fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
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
        let v = self.peek(data, n);
        self.skip_short(n);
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

#[cold]
#[inline(always)]
fn cold() {}

#[derive(Clone)]
pub struct HuffTable {
    pub lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub max_len: u32,
    pub multi: bool,
    pub alpha: i32,
    pub eob: u16,
    /// Exact Kraft-weighted expected bits per symbol: sum_{s} 2^{-l(s)} * l(s).
    pub kraft_avg_bits: f64,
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
            max_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
            kraft_avg_bits: 0.0,
        }
    }
}

impl HuffTable {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);

        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        let mut kraft_sum = 0.0f64;
        let mut kraft_weighted = 0.0f64;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
            let p = (-f64::from(l)).exp2();
            kraft_sum += p;
            kraft_weighted += p * f64::from(l);
        }
        self.kraft_avg_bits = if kraft_sum > 0.0 {
            kraft_weighted / kraft_sum
        } else {
            f64::from(min_l as u32)
        };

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
        self.max_len = max_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;
        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;

        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }
    }

    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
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

        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let can_pair = zn <= max_pair_l1;
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e = match self.symbol(zn, p as i32) {
                    Some(s) if s == eob => EOB_FAST | zn,
                    Some(256) => SYM256 | zn,
                    Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                    None => BAD,
                };
                if !can_pair || (e >> CNT_SH) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    let delta = s1.wrapping_sub(s0) << SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *d = src.wrapping_add(delta);
                    }
                    continue;
                }
                let mut sub_pos = 0usize;
                for l2 in min_len..=(LUT_BITS - zn) {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (LUT_BITS - zn - l2) as usize;
                    let span2 = 1usize << sh2;
                    let tot = zn + l2;
                    for p2 in lo2..=hi2 {
                        let off2 = (p2 as usize) << sh2;
                        let e2 = match self.symbol(l2, p2 as i32) {
                            Some(s2) if s2 < 256 && s2 != eob => {
                                (2u32 << CNT_SH)
                                    | ((s2 as u32) << SYM2)
                                    | (s1 << SYM1)
                                    | tot
                            }
                            _ => e,
                        };
                        self.lut[off_p + off2..off_p + off2 + span2].fill(e2);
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
                    let entry =
                        (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | tot;
                    self.lut[off_p + u..off_p + end_u].fill(entry);
                    u = end_u;
                }
                tpl = Some((off_p, s1));
            }
        }
    }

    /// Decode exactly one symbol (used for bit-exact checkpointing and reconciliation in M3).
    #[inline(always)]
    pub fn decode_one(&self, r: &mut BitReg, data: &[u8]) -> Result<u16, ErrorKind> {
        let e = self.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = ((e >> SYM1) & 0xff) as usize;
            r.skip_short(self.sym_len[s] as u32);
            return Ok(s as u16);
        }
        let (res, after) = self.decode_entry_slow(e, *r, data);
        *r = after;
        res
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(
        &self,
        e: u32,
        mut r: BitReg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, BitReg) {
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
        let sym = self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode);
        (sym, r)
    }

    /// Decode up to `target` symbols directly into a reusable compact `u8` staging buffer
    /// `cur_pkt` (zero `Vec<u16>`!), calling `emit_pkt` whenever `cur_pkt.bytes.len() >= pkt_size`.
    /// Returns `Ok(true)` if EOB was reached (flushing the final packet excluding EOB).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn decode_run_streaming<F: FnMut(SymPacket)>(
        &self,
        r_out: &mut BitReg,
        data: &[u8],
        cur_pkt: &mut SymPacket,
        pkt_size: usize,
        target: usize,
        emit_pkt: &mut F,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let eob = self.eob;
        let mut rem_syms = target;
        // L1d-resident staging chunk (exact same 1 KiB strategy as `src/huff.rs`).
        let mut chunk = [0u8; 1042];
        let mut patches = [0u16; 1042];
        let mut patch_len = 0usize;
        let mut ck = 0usize;

        let flush_chunk = |ck_len: usize,
                           chunk: &[u8; 1042],
                           patches: &[u16; 1042],
                           patch_len: &mut usize,
                           cur_pkt: &mut SymPacket,
                           emit_pkt: &mut F,
                           force_emit: bool| {
            if ck_len > 0 {
                let mut src_off = 0usize;
                let mut pi = 0usize;
                let pslice = &patches[..*patch_len];
                while src_off < ck_len {
                    let space = pkt_size.saturating_sub(cur_pkt.bytes.len()).max(1);
                    let take = (ck_len - src_off).min(space);
                    let base_dst = cur_pkt.bytes.len();
                    cur_pkt
                        .bytes
                        .extend_from_slice(&chunk[src_off..src_off + take]);
                    while pi < pslice.len() && (pslice[pi] as usize) < src_off + take {
                        let local = (pslice[pi] as usize) - src_off;
                        cur_pkt.pos256.push((base_dst + local) as u32);
                        pi += 1;
                    }
                    src_off += take;
                    if cur_pkt.bytes.len() >= pkt_size {
                        let finished = std::mem::replace(
                            cur_pkt,
                            SymPacket {
                                bytes: Vec::with_capacity(pkt_size),
                                pos256: Vec::new(),
                            },
                        );
                        emit_pkt(finished);
                    }
                }
                *patch_len = 0;
            }
            if force_emit && !cur_pkt.bytes.is_empty() {
                let finished = std::mem::take(cur_pkt);
                emit_pkt(finished);
            }
        };

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
                    patches[patch_len] = $at as u16;
                    patch_len += 1;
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
                        flush_chunk(
                            at,
                            &chunk,
                            &patches,
                            &mut patch_len,
                            cur_pkt,
                            emit_pkt,
                            true,
                        );
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches[patch_len] = at as u16;
                        patch_len += 1;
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
                    let stop_ck = (ck + (rem_syms - $most)).min(1000);
                    let before_ck = ck;
                    while ck <= stop_ck {
                        let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                        let mut $bk = 0usize;
                        $body
                        ck += $bk;
                    }
                    rem_syms -= ck - before_ck;
                    if ck > 1000 {
                        flush_chunk(
                            ck,
                            &chunk,
                            &patches,
                            &mut patch_len,
                            cur_pkt,
                            emit_pkt,
                            false,
                        );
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
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = ck & 1023;
                chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & 1023]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & 1023] = s;
            } else {
                slow!(e, ck, chunk[ck & 1023]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > 0 {
            flush_chunk(
                ck,
                &chunk,
                &patches,
                &mut patch_len,
                cur_pkt,
                emit_pkt,
                false,
            );
        }
        *r_out = r;
        Ok(false)
    }
}

#[inline(always)]
fn mtf_take_sel(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK_SEL[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

fn read_selectors(
    r: &mut BitReg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut Vec<(u8, u16)>,
) -> Result<u8, ErrorKind> {
    runs.clear();
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut used = 0u8;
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
            let v = mtf_take_sel(&mut mtf, j);
            used |= 1u8 << v;
            cur = match cur {
                Some((g, n)) if g == v => Some((g, n + 1)),
                Some((g, n)) => {
                    runs.push((g, n as u16));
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
        runs.push((g, n as u16));
    }
    Ok(used)
}

fn read_lengths(r: &mut BitReg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let data_len = data.len();
    let mut curr = r.bits(data, 5) as i32;
    for slot in lens.iter_mut() {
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
        *slot = curr as u8;
    }
    Ok(())
}

pub struct BlockHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub alpha: usize,
    pub eob: u16,
    pub max_len: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub runs: Vec<(u8, u16)>,
    pub used_groups: u8,
    pub payload_bit: u64,
    pub tables: Box<[HuffTable; MAX_GROUPS]>,
}

pub enum HeaderItem {
    Block(BlockHeader),
    End { stored_crc: u32, end_bit: u64 },
}

/// Parse a block header and build its `HuffTable`s, leaving `payload_bit` at the exact
/// first payload bit.
pub fn parse_block_header(data: &[u8], bit: u64, level: u32) -> Result<HeaderItem, ErrorKind> {
    let mut r = BitReg::at(data, bit);
    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    if magic == END_MAGIC {
        let crc = r.bits(data, 32);
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        return Ok(HeaderItem::End {
            stored_crc: crc,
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

    let mut runs = Vec::with_capacity(n_sel.min(MAX_SELECTORS));
    let used_groups = read_selectors(&mut r, data, n_groups, n_sel, &mut runs)?;

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut tables: Box<[HuffTable; MAX_GROUPS]> =
        Box::new(std::array::from_fn(|_| HuffTable::default()));
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        read_lengths(&mut r, data, &mut lens[..alpha])?;
        if (used_groups >> g) & 1 != 0 {
            tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }

    Ok(HeaderItem::Block(BlockHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        alpha,
        eob: (alpha - 1) as u16,
        max_len,
        n_groups,
        n_sel,
        runs,
        used_groups,
        payload_bit: r.bit_pos(),
        tables,
    }))
}

/// Stream a parsed block's payload directly into `SymPacket`s of `pkt_size` symbols,
/// invoking `emit_pkt` as each packet fills (BEFORE EOB). Returns exact end bit offset.
pub fn decode_payload_streaming<F: FnMut(SymPacket)>(
    hdr: &BlockHeader,
    data: &[u8],
    pkt_size: usize,
    mut emit_pkt: F,
) -> Result<u64, ErrorKind> {
    let mut r = BitReg::at(data, hdr.payload_bit);
    let data_len = data.len();
    let mut cur_pkt = SymPacket {
        bytes: Vec::with_capacity(pkt_size),
        pos256: Vec::new(),
    };
    for &(g, n) in &hdr.runs {
        let mut rem = n as usize;
        let t = &hdr.tables[g as usize];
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
            if t.decode_run_streaming(
                &mut r,
                data,
                &mut cur_pkt,
                pkt_size,
                take * GROUP,
                &mut emit_pkt,
            )? {
                if r.overran(data) {
                    return Err(ErrorKind::Truncated);
                }
                return Ok(r.bit_pos());
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }
    Err(ErrorKind::SelectorOverrun)
}
