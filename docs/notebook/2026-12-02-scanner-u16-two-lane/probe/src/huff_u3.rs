#![deny(unsafe_op_in_unsafe_fn)]
//! `U3_side`: `B = 10` `u16` root LUT (`2 KiB/table`, `12 KiB/block`) + shared per-block `u32`
//! side table (`pack[256..1024]`, `3 KiB/block`, total `15 KiB/lane`, `30 KiB` for 2 lanes `< 32 KiB` L1d).
//!
//! Layout of each `u16` root entry:
//! - `bits 0..3`: total bit length `nb` (`1..=10`)
//! - `bits 4..5`: ALWAYS `0` for fast entries (`bits 0..5 == nb`, so `abuf.wrapping_shl(e as u32)`
//!   compiles to a single zero-mask `shlx`, matching `#1343`'s 6-cycle critical dependency chain!)
//! - `bits 6..13`: `idx8` (`0..=255`)
//! - `bits 14..15`: `cnt` (`0` = slow / `SUB_PTR` / `SYM256`, `1` = K=1, `2` = K=2, `3` = K=3)
//!
//! Therefore `(e >> 6) as usize` directly indexes `pack`:
//! - `cnt == 1`: `256 + s0` -> `pack[256 + s0] == s0 as u32` (pre-initialized once; also `(e >> 6) as u8 == s0` directly!)
//! - `cnt == 2`: `512 + pair_id` -> `pack[512 + pair_id] == s0 | (s1 << 8)`
//! - `cnt == 3`: `768 + triple_id` -> `pack[768 + triple_id] == s0 | (s1 << 8) | (s2 << 16)`
//!
//! Zero `pdep`, zero Port-1 contention, full `0..255` symbol domain for `K=2` and `K=3`!

use crate::bits::Reg;
use crate::block_common::ErrorKind;
use crate::huff_u16::{
    BATCH_SYMS, CHUNK_MASK, CHUNK_STOP, CNT_SH_U16, SINGLE_STEPS, SUB_PTR_U16, SYM256_U16,
};
use crate::huff_u32::{Patches, CHUNK_LEN, LUT_BITS, MAX_ALPHA};

const LUT_LEN: usize = 1 << LUT_BITS;
const MAX_BITS: usize = 20;

pub const SYM1_U3: u32 = 6;

pub struct PackTable {
    pub pack: [u32; 1024],
    pub n_pairs: u16,
    pub n_triples: u16,
    ht_key: [u32; 1024],
    ht_slot: [u8; 1024],
}

impl Default for PackTable {
    fn default() -> Self {
        let mut pack = [0u32; 1024];
        for s in 0..256u32 {
            pack[256 + s as usize] = s;
        }
        Self {
            pack,
            n_pairs: 0,
            n_triples: 0,
            ht_key: [0u32; 1024],
            ht_slot: [0u8; 1024],
        }
    }
}

impl PackTable {
    #[inline]
    pub fn reset(&mut self) {
        self.n_pairs = 0;
        self.n_triples = 0;
        self.ht_key.fill(0);
    }

    #[inline(always)]
    fn intern(&mut self, val: u32, cnt: u32) -> Option<u8> {
        let key = (val << 2) | cnt;
        let mut h = (key.wrapping_mul(0x9e37_79b1) >> 22) as usize;
        loop {
            let k = self.ht_key[h];
            if k == key {
                return Some(self.ht_slot[h]);
            }
            if k == 0 {
                let (slot, base) = if cnt == 2 {
                    if self.n_pairs >= 256 {
                        return None;
                    }
                    let s = self.n_pairs as u8;
                    self.n_pairs += 1;
                    (s, 512usize)
                } else {
                    if self.n_triples >= 256 {
                        return None;
                    }
                    let s = self.n_triples as u8;
                    self.n_triples += 1;
                    (s, 768usize)
                };
                self.pack[base + slot as usize] = val;
                self.ht_key[h] = key;
                self.ht_slot[h] = slot;
                return Some(slot);
            }
            h = (h + 1) & 1023;
        }
    }

    #[inline(always)]
    pub fn intern_pair(&mut self, s0: u16, s1: u16) -> Option<u8> {
        self.intern((s0 as u32) | ((s1 as u32) << 8), 2)
    }

    #[inline(always)]
    pub fn intern_triple(&mut self, s0: u16, s1: u16, s2: u16) -> Option<u8> {
        self.intern((s0 as u32) | ((s1 as u32) << 8) | ((s2 as u32) << 16), 3)
    }
}

pub struct HuffU3 {
    pub lut: [u16; LUT_LEN],
    pub sub_lut: [u16; 1024],
    pub sym_len: [u8; 256],
    limit: [u32; MAX_BITS + 2],
    base: [i32; MAX_BITS + 2],
    perm: [u16; MAX_ALPHA],
    min_len: usize,
    max_len: usize,
    pub eob: u16,
    pub multi: bool,
}

impl Default for HuffU3 {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0xffff; 1024],
            sym_len: [0; 256],
            limit: [0; MAX_BITS + 2],
            base: [0; MAX_BITS + 2],
            perm: [0; MAX_ALPHA],
            min_len: 1,
            max_len: 1,
            eob: 0,
            multi: false,
        }
    }
}

impl HuffU3 {
    pub fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        pack: &mut PackTable,
    ) {
        let mut count = [0u32; MAX_BITS + 2];
        let mut min_l = MAX_BITS;
        let mut max_l = 1usize;
        for &l in lens {
            let l = l as usize;
            count[l] += 1;
            min_l = min_l.min(l);
            max_l = max_l.max(l);
        }

        let mut offs = [0usize; MAX_BITS + 2];
        let mut sum = 0usize;
        for l in 1..=MAX_BITS {
            offs[l] = sum;
            sum += count[l] as usize;
        }
        let mut cur = offs;
        for (s, &l) in lens.iter().enumerate() {
            let p = cur[l as usize];
            self.perm[p] = s as u16;
            cur[l as usize] = p + 1;
        }

        let mut code = 0u32;
        for l in 1..=MAX_BITS {
            self.base[l] = code as i32 - offs[l] as i32;
            code += count[l];
            self.limit[l] = code;
            code <<= 1;
        }
        self.min_len = min_l;
        self.max_len = max_l;
        let eob = (lens.len() - 1) as u16;
        self.eob = eob;

        self.lut.fill(0);
        self.sym_len.fill(0);
        let mut s_sym = [0u16; MAX_ALPHA];
        let mut s_len = [0u8; MAX_ALPHA];
        let mut s_code = [0u16; MAX_ALPHA];
        let mut n_short = 0usize;

        let mut c = 0u32;
        for l in 1..=LUT_BITS as usize {
            let n = count[l] as usize;
            let shift = LUT_BITS as usize - l;
            let span = 1usize << shift;
            for i in 0..n {
                let sym = self.perm[offs[l] + i];
                if sym < 256 {
                    self.sym_len[sym as usize] = l as u8;
                }
                if sym != eob {
                    let e = if sym < 256 {
                        (1u16 << CNT_SH_U16) | (sym << SYM1_U3) | (l as u16)
                    } else {
                        SYM256_U16 | (l as u16)
                    };
                    let start = (c as usize) << shift;
                    self.lut[start..start + span].fill(e);
                    if sym < 256 {
                        s_sym[n_short] = sym;
                        s_len[n_short] = l as u8;
                        s_code[n_short] = c as u16;
                        n_short += 1;
                    }
                }
                c += 1;
            }
            c <<= 1;
        }

        // Sub-tables for codes with l in (LUT_BITS + 1)..=max_l (even-aligned offset `sub_off >> 1`).
        let mut sub_used = 0usize;
        if max_l > LUT_BITS as usize {
            let mut prefix_max_l = [0u8; LUT_LEN];
            let mut cc = c;
            for l in (LUT_BITS as usize + 1)..=max_l {
                let n = count[l] as usize;
                let extra = l - LUT_BITS as usize;
                for _ in 0..n {
                    let pref = (cc >> extra) as usize;
                    if pref < LUT_LEN {
                        prefix_max_l[pref] = l as u8;
                    }
                    cc += 1;
                }
                cc <<= 1;
            }
            let mut prefix_off = [0u16; LUT_LEN];
            for pref in 0..LUT_LEN {
                let ml = prefix_max_l[pref] as usize;
                if ml == 0 {
                    continue;
                }
                let d_w = ml - LUT_BITS as usize;
                let sub_size = 1usize << d_w;
                if (sub_used & 1) != 0 {
                    sub_used += 1;
                }
                if sub_used + sub_size <= 1024 {
                    prefix_off[pref] = sub_used as u16;
                    self.sub_lut[sub_used..sub_used + sub_size].fill(0xffff);
                    self.lut[pref] = SUB_PTR_U16 | ((d_w as u16) << 9) | ((sub_used >> 1) as u16);
                    sub_used += sub_size;
                }
            }
            let mut cc = c;
            for l in (LUT_BITS as usize + 1)..=max_l {
                let n = count[l] as usize;
                let extra = l - LUT_BITS as usize;
                for i in 0..n {
                    let sym = self.perm[offs[l] + i];
                    let pref = (cc >> extra) as usize;
                    if pref < LUT_LEN && (self.lut[pref] & SUB_PTR_U16) != 0 {
                        let d_w = ((self.lut[pref] >> 9) & 15) as usize;
                        let off = prefix_off[pref] as usize;
                        let suf_shift = d_w - extra;
                        let suf_start = ((cc as usize) & ((1usize << extra) - 1)) << suf_shift;
                        let suf_span = 1usize << suf_shift;
                        let se = (sym << 6) | (l as u16);
                        self.sub_lut[off + suf_start..off + suf_start + suf_span].fill(se);
                    }
                    cc += 1;
                }
                cc <<= 1;
            }
        }
        let _ = sub_used;

        self.multi = false;
        if build_pairs && min_l * 2 <= LUT_BITS as usize {
            let mut has_pair = false;
            // s_sym/s_len are already sorted by ascending code length, so the highest-probability
            // shortest pairs naturally claim the 256 side-table slots first!
            for i in 0..n_short {
                let l1 = s_len[i] as usize;
                if l1 + min_l > LUT_BITS as usize {
                    break;
                }
                let s1 = s_sym[i];
                let c1 = s_code[i] as usize;
                let max_l2 = LUT_BITS as usize - l1;
                for j in 0..n_short {
                    let l2 = s_len[j] as usize;
                    if l2 > max_l2 {
                        break;
                    }
                    let s2 = s_sym[j];
                    let Some(slot) = pack.intern_pair(s1, s2) else {
                        continue;
                    };
                    let l12 = l1 + l2;
                    let c12 = (c1 << l2) | (s_code[j] as usize);
                    let shift = LUT_BITS as usize - l12;
                    let start = c12 << shift;
                    let span = 1usize << shift;
                    let e = (2u16 << CNT_SH_U16) | ((slot as u16) << SYM1_U3) | (l12 as u16);
                    self.lut[start..start + span].fill(e);
                    has_pair = true;
                }
            }
            if build_triples && has_pair && min_l * 3 <= LUT_BITS as usize {
                for i in 0..n_short {
                    let l1 = s_len[i] as usize;
                    if l1 + min_l * 2 > LUT_BITS as usize {
                        break;
                    }
                    let s1 = s_sym[i];
                    let c1 = s_code[i] as usize;
                    for j in 0..n_short {
                        let l2 = s_len[j] as usize;
                        let l12 = l1 + l2;
                        if l12 + min_l > LUT_BITS as usize {
                            break;
                        }
                        let s2 = s_sym[j];
                        let c12 = (c1 << l2) | (s_code[j] as usize);
                        let max_l3 = LUT_BITS as usize - l12;
                        for k in 0..n_short {
                            let l3 = s_len[k] as usize;
                            if l3 > max_l3 {
                                break;
                            }
                            let s3 = s_sym[k];
                            let Some(slot) = pack.intern_triple(s1, s2, s3) else {
                                continue;
                            };
                            let l123 = l12 + l3;
                            let c123 = (c12 << l3) | (s_code[k] as usize);
                            let shift = LUT_BITS as usize - l123;
                            let start = c123 << shift;
                            let span = 1usize << shift;
                            let e =
                                (3u16 << CNT_SH_U16) | ((slot as u16) << SYM1_U3) | (l123 as u16);
                            self.lut[start..start + span].fill(e);
                        }
                    }
                }
            }
            self.multi = has_pair;
        }
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(&self, e: u16, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR_U16) != 0 {
            if r.live < 20 {
                r.refill(data);
            }
            let sub_off = ((e & 0x1ff) as usize) << 1;
            let d_w = ((e >> 9) & 15) as u32;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != 0xffff {
                let nb = (se & 31) as u32;
                let sym = se >> 6;
                r.buf <<= nb;
                r.live -= nb;
                return (Ok(sym), r);
            }
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        (self.decode_canon(&mut r, data), r)
    }

    #[cold]
    #[inline(never)]
    fn decode_canon(&self, r: &mut Reg, data: &[u8]) -> Result<u16, ErrorKind> {
        let mut l = self.min_len;
        if r.live < MAX_BITS as u32 {
            r.refill(data);
        }
        let mut v = (r.buf >> (64 - l)) as u32;
        while v >= self.limit[l] {
            l += 1;
            if l > self.max_len {
                return Err(ErrorKind::BadHuffmanCode);
            }
            v = (r.buf >> (64 - l)) as u32;
        }
        r.buf <<= l as u32;
        r.live -= l as u32;
        let idx = v as i32 - self.base[l];
        Ok(self.perm[idx as usize])
    }

    /// Single-lane 4-step pipelined BMI2 decode (`U3_1L`).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline]
    pub unsafe fn decode_run_u3<S: crate::block_common::SymSink>(
        &self,
        pack: &[u32; 1024],
        r_io: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck: &mut usize,
        syms: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_io;
        let mut rem = target;
        r.refill(data);

        if self.multi {
            while rem >= BATCH_SYMS {
                let stop = (*ck + (rem - BATCH_SYMS)).min(CHUNK_STOP);
                let ck0 = *ck;
                let mut cur = ck0;
                while cur <= stop {
                    let dst = &mut chunk[cur..cur + BATCH_SYMS + 4];
                    let e0 = self.lut[(r.buf >> (64 - LUT_BITS)) as usize];
                    let c0 = (e0 >> CNT_SH_U16) as usize;
                    if c0 == 0 {
                        *ck = cur;
                        rem -= cur - ck0;
                        if (e0 & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                            r.skip_short((e0 & 63) as u32);
                            patches.push(*ck);
                            chunk[*ck & CHUNK_MASK] = 0;
                            *ck += 1;
                            rem -= 1;
                            r.refill(data);
                            break;
                        }
                        let (s, after) = self.decode_entry_slow(e0, r, data);
                        r = after;
                        let s = s?;
                        if s == self.eob {
                            patches.flush(&chunk[..*ck], syms);
                            syms.push_eob(s);
                            *ck = 0;
                            *r_io = r;
                            return Ok(true);
                        }
                        if s > 255 {
                            patches.push(*ck);
                        }
                        chunk[*ck & CHUNK_MASK] = s as u8;
                        *ck += 1;
                        rem -= 1;
                        r.refill(data);
                        break;
                    }
                    r.buf = r.buf.wrapping_shl(e0 as u32);
                    r.live -= (e0 & 15) as u32;
                    let w0 = pack[(e0 >> SYM1_U3) as usize];
                    dst[0..4].copy_from_slice(&w0.to_le_bytes());

                    let e1 = self.lut[(r.buf >> (64 - LUT_BITS)) as usize];
                    let c1 = (e1 >> CNT_SH_U16) as usize;
                    if c1 == 0 {
                        *ck = cur + c0;
                        rem -= (cur + c0) - ck0;
                        if (e1 & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                            r.skip_short((e1 & 63) as u32);
                            patches.push(*ck);
                            chunk[*ck & CHUNK_MASK] = 0;
                            *ck += 1;
                            rem -= 1;
                            r.refill(data);
                            break;
                        }
                        let (s, after) = self.decode_entry_slow(e1, r, data);
                        r = after;
                        let s = s?;
                        if s == self.eob {
                            patches.flush(&chunk[..*ck], syms);
                            syms.push_eob(s);
                            *ck = 0;
                            *r_io = r;
                            return Ok(true);
                        }
                        if s > 255 {
                            patches.push(*ck);
                        }
                        chunk[*ck & CHUNK_MASK] = s as u8;
                        *ck += 1;
                        rem -= 1;
                        r.refill(data);
                        break;
                    }
                    r.buf = r.buf.wrapping_shl(e1 as u32);
                    r.live -= (e1 & 15) as u32;
                    let w1 = pack[(e1 >> SYM1_U3) as usize];
                    dst[c0..c0 + 4].copy_from_slice(&w1.to_le_bytes());
                    let c01 = c0 + c1;

                    let e2 = self.lut[(r.buf >> (64 - LUT_BITS)) as usize];
                    let c2 = (e2 >> CNT_SH_U16) as usize;
                    if c2 == 0 {
                        *ck = cur + c01;
                        rem -= (cur + c01) - ck0;
                        if (e2 & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                            r.skip_short((e2 & 63) as u32);
                            patches.push(*ck);
                            chunk[*ck & CHUNK_MASK] = 0;
                            *ck += 1;
                            rem -= 1;
                            r.refill(data);
                            break;
                        }
                        let (s, after) = self.decode_entry_slow(e2, r, data);
                        r = after;
                        let s = s?;
                        if s == self.eob {
                            patches.flush(&chunk[..*ck], syms);
                            syms.push_eob(s);
                            *ck = 0;
                            *r_io = r;
                            return Ok(true);
                        }
                        if s > 255 {
                            patches.push(*ck);
                        }
                        chunk[*ck & CHUNK_MASK] = s as u8;
                        *ck += 1;
                        rem -= 1;
                        r.refill(data);
                        break;
                    }
                    r.buf = r.buf.wrapping_shl(e2 as u32);
                    r.live -= (e2 & 15) as u32;
                    let w2 = pack[(e2 >> SYM1_U3) as usize];
                    dst[c01..c01 + 4].copy_from_slice(&w2.to_le_bytes());
                    let c012 = c01 + c2;

                    let e3 = self.lut[(r.buf >> (64 - LUT_BITS)) as usize];
                    r.refill(data);
                    let c3 = (e3 >> CNT_SH_U16) as usize;
                    if c3 == 0 {
                        *ck = cur + c012;
                        rem -= (cur + c012) - ck0;
                        if (e3 & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                            r.skip_short((e3 & 63) as u32);
                            patches.push(*ck);
                            chunk[*ck & CHUNK_MASK] = 0;
                            *ck += 1;
                            rem -= 1;
                            break;
                        }
                        let (s, after) = self.decode_entry_slow(e3, r, data);
                        r = after;
                        let s = s?;
                        if s == self.eob {
                            patches.flush(&chunk[..*ck], syms);
                            syms.push_eob(s);
                            *ck = 0;
                            *r_io = r;
                            return Ok(true);
                        }
                        if s > 255 {
                            patches.push(*ck);
                        }
                        chunk[*ck & CHUNK_MASK] = s as u8;
                        *ck += 1;
                        rem -= 1;
                        break;
                    }
                    r.buf = r.buf.wrapping_shl(e3 as u32);
                    r.live -= (e3 & 15) as u32;
                    let w3 = pack[(e3 >> SYM1_U3) as usize];
                    dst[c012..c012 + 4].copy_from_slice(&w3.to_le_bytes());
                    cur += c012 + c3;
                }
                if cur > stop {
                    *ck = cur;
                    rem -= cur - ck0;
                }
                if *ck > CHUNK_STOP {
                    patches.flush(&chunk[..*ck], syms);
                    *ck = 0;
                }
            }
        } else {
            while rem >= SINGLE_STEPS {
                let stop = (*ck + (rem - SINGLE_STEPS)).min(CHUNK_STOP);
                let ck0 = *ck;
                let mut cur = ck0;
                while cur <= stop {
                    let dst = &mut chunk[cur..cur + SINGLE_STEPS];
                    macro_rules! step1 {
                        ($k:expr) => {{
                            let e = self.lut[(r.buf >> (64 - LUT_BITS)) as usize];
                            if (e >> CNT_SH_U16) == 0 {
                                *ck = cur + $k;
                                rem -= (cur + $k) - ck0;
                                if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                                    r.skip_short((e & 63) as u32);
                                    patches.push(*ck);
                                    chunk[*ck & CHUNK_MASK] = 0;
                                    *ck += 1;
                                    rem -= 1;
                                    r.refill(data);
                                    break;
                                }
                                let (s, after) = self.decode_entry_slow(e, r, data);
                                r = after;
                                let s = s?;
                                if s == self.eob {
                                    patches.flush(&chunk[..*ck], syms);
                                    syms.push_eob(s);
                                    *ck = 0;
                                    *r_io = r;
                                    return Ok(true);
                                }
                                if s > 255 {
                                    patches.push(*ck);
                                }
                                chunk[*ck & CHUNK_MASK] = s as u8;
                                *ck += 1;
                                rem -= 1;
                                r.refill(data);
                                break;
                            }
                            r.buf = r.buf.wrapping_shl(e as u32);
                            r.live -= (e & 15) as u32;
                            dst[$k] = (e >> SYM1_U3) as u8;
                        }};
                    }
                    step1!(0);
                    step1!(1);
                    step1!(2);
                    step1!(3);
                    step1!(4);
                    r.refill(data);
                    cur += SINGLE_STEPS;
                }
                if cur > stop {
                    *ck = cur;
                    rem -= cur - ck0;
                }
                if *ck > CHUNK_STOP {
                    patches.flush(&chunk[..*ck], syms);
                    *ck = 0;
                }
            }
        }

        while rem > 0 {
            let e = self.lut[r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH_U16) != 0 {
                let s = (pack[(e >> SYM1_U3) as usize] & 0xff) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[*ck & CHUNK_MASK] = s;
            } else if (e & (SUB_PTR_U16 | SYM256_U16)) == SYM256_U16 {
                r.skip_short((e & 63) as u32);
                patches.push(*ck);
                chunk[*ck & CHUNK_MASK] = 0;
            } else {
                let (s, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = s?;
                if s == self.eob {
                    patches.flush(&chunk[..*ck], syms);
                    syms.push_eob(s);
                    *ck = 0;
                    *r_io = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push(*ck);
                }
                chunk[*ck & CHUNK_MASK] = s as u8;
            }
            *ck += 1;
            rem -= 1;
        }
        if *ck > CHUNK_STOP {
            patches.flush(&chunk[..*ck], syms);
            *ck = 0;
        }
        *r_io = r;
        Ok(false)
    }
}
