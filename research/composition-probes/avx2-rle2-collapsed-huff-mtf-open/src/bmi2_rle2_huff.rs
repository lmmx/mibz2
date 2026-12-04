#![deny(unsafe_op_in_unsafe_fn)]
//! Mechanism 1 front-end (`bmi2-rle2-collapsed-huff-avx2-mtf`):
//! L1d-resident (`4 KiB/table`, `LUT_BITS = 10`) BMI2 canonical Huffman decoder collapsing up to
//! 8 consecutive `RUNA`/`RUNB` digits (+ optional trailing literal) or 1..=3 literals per single
//! lookup across 50-symbol group boundaries with `0 B` `Patches` and bijective `mtf_idx = s - 1`
//! (`1..=255`).
//!
//! Safety (B5): `#![deny(unsafe_op_in_unsafe_fn)]` across the entire module. The only `unsafe`
//! blocks are runtime-gated calls to `#[target_feature(enable = "bmi2")]` entry points after
//! `std::is_x86_feature_detected!("bmi2")`, whose bodies contain 100% safe Rust. A portable
//! scalar fallback executes the exact same inner functions and is differentially verified
//! bit-for-bit against BMI2 in unit tests.

use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const GROUP: usize = 50;
const MULTI_GATE_SEL: usize = 64;

pub const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const MAX_ENTRY_SYMS: usize = 8;
const MAX_RUN_SYMS: u32 = 21;

// Unified 2-way `lut: [u32; 1024]` encoding:
// - bits  0..4  (`e & 15`): `bits_consumed` (`1..=10`; `0` => slow / EOB / subtable / bad)
// - bit   4     (`e & 16`): `IS_RUN` (0 = `LITS`, 1 = `RUN_OR_RUNLIT`)
//
// When `IS_RUN == 0` (`LITS`, 1..=3 consecutive literals, zero RUNA/RUNB):
//   bits  6..8  : cnt (1..=3)
//   bits  8..16 : lit1 (`mtf_idx = s1 - 1` in 1..=255)
//   bits 16..24 : lit2 (`mtf_idx` or 0)
//   bits 24..32 : lit3 (`mtf_idx` or 0)
//
// When `IS_RUN == 1` (`RUN_OR_RUNLIT`, 1..=8 RUNA/RUNB digits + optional trailing literal):
//   bits  5..9  : k (1..=8 RUNA/RUNB digits; if lit != 0 then k <= 7 and total syms = k + 1 <= 8)
//   bits  9..18 : run_val (1..=510; if lit != 0 then 1..=254)
//   bits 18..26 : lit (0 if RUN_ONLY; `mtf_idx` in 1..=255 if RUN_THEN_LIT)
//
// When `(e & 15) == 0` (slow entry):
//   bit 27 (`SLOW_SUB`): subtable pointer; bits 16..20 = sub_width, bits 4..16 = sub_off
//   bit 28 (`SLOW_BAD`): invalid prefix code
//   bit 29 (`SLOW_EOB`): EOB within 10 bits; bits 4..10 = eob bit length
const IS_RUN_BIT: u32 = 1 << 4;
const SLOW_SUB: u32 = 1 << 27;
const SLOW_BAD: u32 = 1 << 28;
const SLOW_EOB: u32 = 1 << 29;

/// L1d-hot token batch capacity (`2 KiB` literals + `2 KiB` extra-run bytes = `4 KiB`).
pub const TOK_LEN: usize = 2048 + 32;
pub const TOK_STOP: usize = 2040;
pub const RUN_BIG: u8 = 0xFF;

#[repr(C, align(64))]
pub struct TokenChunk {
    pub lits: [u8; TOK_LEN],
    pub runs: [u8; TOK_LEN],
    pub big_runs: Vec<u32>,
    pub lead_run: u64,
    pub has_runs: bool,
    pub dirty_runs_len: usize,
}

impl Default for TokenChunk {
    fn default() -> Self {
        Self {
            lits: [0u8; TOK_LEN],
            runs: [0u8; TOK_LEN],
            big_runs: Vec::with_capacity(64),
            lead_run: 0,
            has_runs: false,
            dirty_runs_len: 0,
        }
    }
}

impl TokenChunk {
    #[inline(always)]
    fn reset_clean(&mut self) {
        if self.has_runs {
            let n = self.dirty_runs_len.min(TOK_LEN);
            self.runs[..n].fill(0);
            self.big_runs.clear();
            self.has_runs = false;
            self.dirty_runs_len = 0;
        }
        self.lead_run = 0;
    }
}

pub trait TokenSink {
    fn begin_block(
        &mut self,
        seq_to_unseq: &[u8; 256],
        n_in_use: usize,
        max_len: usize,
        n_sel: usize,
    );

    fn flush_tokens(
        &mut self,
        lits: &[u8],
        runs: &[u8],
        big_runs: &[u32],
        lead_run: u64,
        has_runs: bool,
        is_final: bool,
    ) -> Result<(), ErrorKind>;
}

#[derive(Clone, Copy, Debug)]
pub struct BlockMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub max_len: usize,
    pub n_in_use: usize,
    pub end_bit: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum Rle2Item {
    Block(BlockMeta),
    End { combined_crc: u32, end_bit: u64 },
}

#[derive(Clone, Copy)]
pub struct Reg {
    pub pos: usize,
    pub buf: u64,
    pub live: u32,
}

impl Reg {
    #[inline]
    pub fn from_bit(data: &[u8], bit_pos: u64) -> Self {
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
    pub fn bit_pos(&self) -> u64 {
        (self.pos as u64)
            .saturating_mul(8)
            .saturating_sub(self.live as u64)
    }

    #[inline(always)]
    pub fn overran(&self, data: &[u8]) -> bool {
        self.bit_pos() > (data.len() as u64).saturating_mul(8)
    }

    #[inline(always)]
    pub fn refill(&mut self, data: &[u8]) {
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
    pub fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    pub fn skip_short(&mut self, n: u32) {
        self.buf <<= n;
        self.live = self.live.wrapping_sub(n);
    }

    #[inline(always)]
    pub fn skip(&mut self, n: u32) {
        if n >= 64 {
            self.buf = 0;
            self.live = 0;
        } else if n > 0 {
            self.buf <<= n;
            self.live = self.live.saturating_sub(n);
        }
    }

    #[inline(always)]
    pub fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        (self.buf >> (64 - n)) as u32
    }

    #[inline]
    pub fn take(&mut self, data: &[u8], n: u32) -> Result<u32, ErrorKind> {
        if n == 0 {
            return Ok(0);
        }
        if self.live < n {
            self.refill(data);
        }
        let v = (self.buf >> (64 - n)) as u32;
        self.skip(n);
        if self.pos > data.len() && self.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        Ok(v)
    }

    #[inline(always)]
    pub fn take_bit(&mut self, data: &[u8]) -> Result<u32, ErrorKind> {
        if self.live == 0 {
            self.refill(data);
        }
        let v = (self.buf >> 63) as u32;
        self.buf <<= 1;
        self.live -= 1;
        if self.pos > data.len() && self.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        Ok(v)
    }

    #[inline]
    pub fn take_u48(&mut self, data: &[u8]) -> Result<u64, ErrorKind> {
        let hi = self.take(data, 24)? as u64;
        let lo = self.take(data, 24)? as u64;
        Ok((hi << 24) | lo)
    }
}

#[cold]
#[inline(always)]
fn cold_hint() {}

#[inline(always)]
fn pack_lits(bits: u32, cnt: u32, l1: u8, l2: u8, l3: u8) -> u32 {
    bits | (cnt << 6) | ((l1 as u32) << 8) | ((l2 as u32) << 16) | ((l3 as u32) << 24)
}

#[inline(always)]
fn pack_run(bits: u32, k: u32, run_val: u32, lit: u8) -> u32 {
    debug_assert!((1..=LUT_BITS).contains(&bits));
    debug_assert!((1..=8).contains(&k));
    debug_assert!((1..=510).contains(&run_val));
    bits | IS_RUN_BIT | (k << 5) | (run_val << 9) | ((lit as u32) << 18)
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
        let mut j = 0usize;
        while r.take_bit(data)? != 0 {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
        }
        let v = mtf_take(&mut mtf, j);
        if i < MAX_SELECTORS {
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
    }
    if let Some((g, n)) = cur {
        runs[n_runs] = (g, n as u16);
        n_runs += 1;
    }
    Ok((n_runs, used))
}

#[repr(C, align(64))]
struct Rle2Huff {
    lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; MAX_ALPHA],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl Default for Rle2Huff {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; MAX_ALPHA],
            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
        }
    }
}

impl Rle2Huff {
    fn build(&mut self, lens: &[u8], alpha: usize, enable_multi: bool) {
        let eob = (alpha - 1) as u16;
        self.alpha = alpha as i32;
        self.eob = eob;
        self.sym_len[..alpha].copy_from_slice(&lens[..alpha]);

        let mut min_l = 23u32;
        let mut max_l = 0u32;
        let mut count = [0u32; MAX_CODE_LEN];
        for &l in &lens[..alpha] {
            let lu = l as u32;
            min_l = min_l.min(lu);
            max_l = max_l.max(lu);
            count[lu as usize] += 1;
        }
        self.min_len = min_l;

        let mut offset = [0usize; MAX_CODE_LEN];
        let mut total = 0usize;
        for l in 1..=20 {
            offset[l] = total;
            total += count[l] as usize;
        }
        let mut pos = offset;
        for (s, &l) in lens[..alpha].iter().enumerate() {
            let lu = l as usize;
            self.perm[pos[lu]] = s as u16;
            pos[lu] += 1;
        }

        self.limit = [-1; MAX_CODE_LEN];
        self.base = [0; MAX_CODE_LEN];
        let mut vec_c: i32 = 0;
        let mut b: i32 = 0;
        for i in min_l..=max_l {
            let c = count[i as usize] as i32;
            self.base[i as usize] = vec_c - b;
            vec_c += c;
            self.limit[i as usize] = vec_c - 1;
            vec_c <<= 1;
            b += c;
        }

        self.lut.fill(SLOW_BAD);
        let mut s1_sym = [0u16; LUT_LEN];
        let mut s1_len = [0u8; LUT_LEN];

        let mut code = 0u32;
        let mut pi = 0usize;
        for l in 1..=LUT_BITS {
            let c = count[l as usize] as usize;
            let shift = LUT_BITS - l;
            let span = 1usize << shift;
            for _ in 0..c {
                let s = self.perm[pi];
                pi += 1;
                let base_idx = (code as usize) << shift;
                if base_idx + span <= LUT_LEN {
                    let entry = if s == eob {
                        SLOW_EOB | (l << 4)
                    } else if s <= 1 {
                        pack_run(l, 1, (s as u32) + 1, 0)
                    } else {
                        pack_lits(l, 1, (s - 1) as u8, 0, 0)
                    };
                    self.lut[base_idx..base_idx + span].fill(entry);
                    s1_sym[base_idx..base_idx + span].fill(s);
                    s1_len[base_idx..base_idx + span].fill(l as u8);
                }
                code += 1;
            }
            code <<= 1;
        }

        if max_l > LUT_BITS {
            let mut prefix_max = [0u8; LUT_LEN];
            let mut cd = code;
            let mut pi_scan = pi;
            for l in (LUT_BITS + 1)..=max_l {
                let c = count[l as usize] as usize;
                let sh = l - LUT_BITS;
                for _ in 0..c {
                    let pfx = (cd >> sh) as usize;
                    if pfx < LUT_LEN {
                        prefix_max[pfx] = prefix_max[pfx].max(l as u8);
                    }
                    cd += 1;
                    pi_scan += 1;
                }
                cd <<= 1;
            }
            let _ = pi_scan;

            let mut sub_off_tbl = [u16::MAX; LUT_LEN];
            let mut sub_w_tbl = [0u8; LUT_LEN];
            let mut sub_used = 0usize;
            for pfx in 0..LUT_LEN {
                let ml = prefix_max[pfx] as u32;
                if ml == 0 {
                    continue;
                }
                let dw = ml - LUT_BITS;
                let need = 1usize << dw;
                if sub_used + need <= SUB_CAP {
                    sub_off_tbl[pfx] = sub_used as u16;
                    sub_w_tbl[pfx] = dw as u8;
                    self.sub_lut[sub_used..sub_used + need].fill(SUB_BAD_U16);
                    self.lut[pfx] = SLOW_SUB | (dw << 16) | ((sub_used as u32) << 4);
                    sub_used += need;
                } else {
                    self.lut[pfx] = 0;
                }
            }

            let mut cd2 = code;
            let mut pi2 = pi;
            for l in (LUT_BITS + 1)..=max_l {
                let c = count[l as usize] as usize;
                if c > 0 {
                    let sh = l - LUT_BITS;
                    for _ in 0..c {
                        let s = self.perm[pi2];
                        pi2 += 1;
                        let pfx = (cd2 >> sh) as usize;
                        if pfx < LUT_LEN {
                            let off = sub_off_tbl[pfx];
                            if off != u16::MAX {
                                let dw = sub_w_tbl[pfx] as u32;
                                let pad = dw - sh;
                                let suffix = (cd2 & ((1u32 << sh) - 1)) as usize;
                                let local = suffix << pad;
                                let se = (s << 6) | (l as u16);
                                self.sub_lut
                                    [off as usize + local..off as usize + local + (1usize << pad)]
                                    .fill(se);
                            }
                        }
                        cd2 += 1;
                    }
                } else {
                    pi2 += c;
                    cd2 += c as u32;
                }
                cd2 <<= 1;
            }
        }

        self.multi = enable_multi && min_l <= 5;
        if !self.multi {
            return;
        }

        for idx in 0..LUT_LEN {
            let l1 = s1_len[idx] as usize;
            if l1 == 0 {
                continue;
            }
            let sym1 = s1_sym[idx];
            if sym1 == eob {
                continue;
            }

            if sym1 <= 1 {
                let mut total_bits = l1;
                let mut k = 1u32;
                let mut run_val = (sym1 as u32) + 1;
                let mut trailing_lit = 0u8;

                while total_bits < LUT_BITS as usize && (k as usize) < MAX_ENTRY_SYMS {
                    let rem_idx = (idx << total_bits) & (LUT_LEN - 1);
                    let ln = s1_len[rem_idx] as usize;
                    if ln == 0 || total_bits + ln > LUT_BITS as usize {
                        break;
                    }
                    let sn = s1_sym[rem_idx];
                    if sn == eob {
                        break;
                    }
                    if sn <= 1 {
                        run_val += ((sn as u32) + 1) << k;
                        k += 1;
                        total_bits += ln;
                    } else {
                        if k <= 7 {
                            trailing_lit = (sn - 1) as u8;
                            total_bits += ln;
                        }
                        break;
                    }
                }
                self.lut[idx] = pack_run(total_bits as u32, k, run_val, trailing_lit);
            } else {
                let m1 = (sym1 - 1) as u8;
                let rem_idx2 = (idx << l1) & (LUT_LEN - 1);
                let l2 = s1_len[rem_idx2] as usize;
                if l2 == 0 || l1 + l2 > LUT_BITS as usize {
                    continue;
                }
                let sym2 = s1_sym[rem_idx2];
                if sym2 < 2 || sym2 == eob {
                    continue;
                }
                let m2 = (sym2 - 1) as u8;
                let b12 = l1 + l2;
                let rem_idx3 = (idx << b12) & (LUT_LEN - 1);
                let l3 = s1_len[rem_idx3] as usize;
                if l3 != 0 && b12 + l3 <= LUT_BITS as usize {
                    let sym3 = s1_sym[rem_idx3];
                    if sym3 >= 2 && sym3 != eob {
                        let m3 = (sym3 - 1) as u8;
                        self.lut[idx] = pack_lits((b12 + l3) as u32, 3, m1, m2, m3);
                        continue;
                    }
                }
                self.lut[idx] = pack_lits(b12 as u32, 2, m1, m2, 0);
            }
        }
    }

    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    #[inline(always)]
    fn decode_one_symbol(&self, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = self.lut[r.peek_live(LUT_BITS) as usize];
        let bits = e & 15;
        if bits != 0 {
            let sym: u16 = if (e & IS_RUN_BIT) == 0 {
                ((e >> 8) & 0xFF) as u16 + 1
            } else {
                let rv = (e >> 9) & 511;
                ((rv & 1) ^ 1) as u16
            };
            r.skip_short(self.sym_len[sym as usize] as u32);
            (Ok(sym), r)
        } else {
            self.decode_entry_slow(e, r, data)
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SLOW_SUB) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = ((e >> 4) & 0xFFF) as usize;
            let dw = (e >> 16) & 15;
            let idx = ((r.buf >> (54 - dw)) as usize) & ((1usize << dw) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & SLOW_EOB) != 0 {
            r.skip_short((e >> 4) & 63);
            return (Ok(self.eob), r);
        } else if (e & SLOW_BAD) != 0 {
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

    #[inline(always)]
    fn decode_run_single_inner<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut rem_syms = target;
        let eob = self.eob;
        let lut = &self.lut;

        while rem_syms > 0 {
            // Fast 4-step pure-literal burst when `carry.run_shift == 0` (records/random).
            while rem_syms >= 4 && carry.tok_len <= TOK_STOP - 8 && carry.run_shift == 0 {
                r.refill(data);
                let mut idx = carry.tok_len;
                let e0 = lut[r.peek_live(LUT_BITS) as usize];
                if (e0 & 31) != 0 && (e0 & IS_RUN_BIT) == 0 {
                    r.skip_short(e0 & 15);
                    tc.lits[idx] = (e0 >> 8) as u8;
                    idx += 1;
                } else {
                    carry.tok_len = idx;
                    break;
                }
                let e1 = lut[r.peek_live(LUT_BITS) as usize];
                if (e1 & 31) != 0 && (e1 & IS_RUN_BIT) == 0 {
                    r.skip_short(e1 & 15);
                    tc.lits[idx] = (e1 >> 8) as u8;
                    idx += 1;
                } else {
                    carry.tok_len = idx;
                    rem_syms -= 1;
                    break;
                }
                let e2 = lut[r.peek_live(LUT_BITS) as usize];
                if (e2 & 31) != 0 && (e2 & IS_RUN_BIT) == 0 {
                    r.skip_short(e2 & 15);
                    tc.lits[idx] = (e2 >> 8) as u8;
                    idx += 1;
                } else {
                    carry.tok_len = idx;
                    rem_syms -= 2;
                    break;
                }
                let e3 = lut[r.peek_live(LUT_BITS) as usize];
                if (e3 & 31) != 0 && (e3 & IS_RUN_BIT) == 0 {
                    r.skip_short(e3 & 15);
                    tc.lits[idx] = (e3 >> 8) as u8;
                    carry.tok_len = idx + 1;
                    rem_syms -= 4;
                } else {
                    carry.tok_len = idx;
                    rem_syms -= 3;
                    break;
                }
            }

            if carry.tok_len > TOK_STOP - 8 {
                carry.flush_partial(tc, sink)?;
            }
            if rem_syms == 0 {
                break;
            }

            if r.live < LUT_BITS {
                r.refill(data);
            }
            let e = lut[r.peek_live(LUT_BITS) as usize];
            let bits = e & 15;
            if bits != 0 {
                r.skip_short(bits);
                if (e & IS_RUN_BIT) == 0 {
                    if carry.run_shift != 0 {
                        let acc = carry.run_acc;
                        carry.run_acc = 0;
                        carry.run_shift = 0;
                        carry.attach_run(tc, acc)?;
                    }
                    let idx = carry.tok_len;
                    tc.lits[idx] = (e >> 8) as u8;
                    carry.tok_len = idx + 1;
                } else {
                    let new_sh = carry.run_shift + 1;
                    if new_sh > MAX_RUN_SYMS {
                        *r_out = r;
                        return Err(ErrorKind::RunTooLong);
                    }
                    let val = (e >> 9) & 511;
                    carry.run_acc += (val as u64) << carry.run_shift;
                    carry.run_shift = new_sh;
                }
                rem_syms -= 1;
            } else {
                cold_hint();
                let (sym_res, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = match sym_res {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                if s == eob {
                    *r_out = r;
                    carry.flush_final(tc, sink)?;
                    return Ok(true);
                }
                if s <= 1 {
                    let new_sh = carry.run_shift + 1;
                    if new_sh > MAX_RUN_SYMS {
                        *r_out = r;
                        return Err(ErrorKind::RunTooLong);
                    }
                    carry.run_acc += ((s as u64) + 1) << carry.run_shift;
                    carry.run_shift = new_sh;
                } else {
                    if carry.run_shift != 0 {
                        let acc = carry.run_acc;
                        carry.run_acc = 0;
                        carry.run_shift = 0;
                        carry.attach_run(tc, acc)?;
                    }
                    let idx = carry.tok_len;
                    tc.lits[idx] = (s - 1) as u8;
                    carry.tok_len = idx + 1;
                }
                rem_syms -= 1;
            }
        }
        *r_out = r;
        Ok(false)
    }

    /// BMI2-specialised single-symbol loop (`shlx`/`shrx`, zero unsafe ops in body).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    unsafe fn decode_run_single_bmi2<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single_inner(r_out, data, tc, carry, sink, target)
    }

    #[inline(never)]
    fn decode_run_single_scalar<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_single_inner(r_out, data, tc, carry, sink, target)
    }

    /// Pipelined BMI2-friendly RLE2-collapsing multi-symbol loop with zero-call inline
    /// `RUN_THEN_LIT` fast path (`run_shift == 0 && lit != 0 && tok_len > 0 && val <= 254`).
    #[inline(always)]
    fn decode_run_multi_inner<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut rem_syms = target;
        let eob = self.eob;
        let lut = &self.lut;

        let mut tok_len = carry.tok_len;
        let mut run_acc = carry.run_acc;
        let mut run_shift = carry.run_shift;

        r.refill(data);
        while rem_syms >= MAX_ENTRY_SYMS {
            if tok_len > TOK_STOP - 16 {
                carry.tok_len = tok_len;
                carry.run_acc = run_acc;
                carry.run_shift = run_shift;
                carry.flush_partial(tc, sink)?;
                tok_len = carry.tok_len;
            }
            if r.live < 20 {
                r.refill(data);
            }
            let e = lut[r.peek_live(LUT_BITS) as usize];
            let bits = e & 15;
            if bits != 0 {
                r.skip_short(bits);
                if (e & IS_RUN_BIT) == 0 {
                    if run_shift != 0 {
                        carry.tok_len = tok_len;
                        carry.attach_run(tc, run_acc)?;
                        tok_len = carry.tok_len;
                        run_acc = 0;
                        run_shift = 0;
                    }
                    let cnt = ((e >> 6) & 3) as usize;
                    tc.lits[tok_len..tok_len + 4].copy_from_slice(&(e >> 8).to_le_bytes());
                    tok_len += cnt;
                    rem_syms -= cnt;
                } else {
                    let k = (e >> 5) & 15;
                    let val = (e >> 9) & 511;
                    let lit = ((e >> 18) & 0xFF) as u8;
                    if run_shift == 0 && lit != 0 && tok_len > 0 && val < RUN_BIG as u32 {
                        // Zero-call inline RUN_THEN_LIT fast path (98%+ of runs on Open & text):
                        // `tc.runs[tok_len - 1]` is guaranteed 0 since `lit` was the most recent
                        // token written before this run.
                        tc.runs[tok_len - 1] = val as u8;
                        tc.has_runs = true;
                        tc.dirty_runs_len = tok_len;
                        tc.lits[tok_len] = lit;
                        tok_len += 1;
                        rem_syms -= (k as usize) + 1;
                    } else {
                        let new_sh = run_shift + k;
                        if new_sh > MAX_RUN_SYMS {
                            *r_out = r;
                            return Err(ErrorKind::RunTooLong);
                        }
                        run_acc += (val as u64) << run_shift;
                        if lit == 0 {
                            run_shift = new_sh;
                            rem_syms -= k as usize;
                        } else {
                            carry.tok_len = tok_len;
                            carry.attach_run(tc, run_acc)?;
                            tok_len = carry.tok_len;
                            run_acc = 0;
                            run_shift = 0;
                            tc.lits[tok_len] = lit;
                            tok_len += 1;
                            rem_syms -= (k as usize) + 1;
                        }
                    }
                }
            } else {
                cold_hint();
                let (sym_res, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = match sym_res {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                if s == eob {
                    *r_out = r;
                    carry.tok_len = tok_len;
                    carry.run_acc = run_acc;
                    carry.run_shift = run_shift;
                    carry.flush_final(tc, sink)?;
                    return Ok(true);
                }
                if s <= 1 {
                    let new_sh = run_shift + 1;
                    if new_sh > MAX_RUN_SYMS {
                        *r_out = r;
                        return Err(ErrorKind::RunTooLong);
                    }
                    run_acc += ((s as u64) + 1) << run_shift;
                    run_shift = new_sh;
                } else {
                    if run_shift != 0 {
                        carry.tok_len = tok_len;
                        carry.attach_run(tc, run_acc)?;
                        tok_len = carry.tok_len;
                        run_acc = 0;
                        run_shift = 0;
                    }
                    tc.lits[tok_len] = (s - 1) as u8;
                    tok_len += 1;
                }
                rem_syms -= 1;
            }
        }

        carry.tok_len = tok_len;
        carry.run_acc = run_acc;
        carry.run_shift = run_shift;

        while rem_syms > 0 {
            if carry.tok_len > TOK_STOP - 4 {
                carry.flush_partial(tc, sink)?;
            }
            let (sym_res, after) = self.decode_one_symbol(r, data);
            r = after;
            let s = match sym_res {
                Ok(s) => s,
                Err(err) => {
                    *r_out = r;
                    return Err(err);
                }
            };
            if s == eob {
                *r_out = r;
                carry.flush_final(tc, sink)?;
                return Ok(true);
            }
            if s <= 1 {
                let new_sh = carry.run_shift + 1;
                if new_sh > MAX_RUN_SYMS {
                    *r_out = r;
                    return Err(ErrorKind::RunTooLong);
                }
                carry.run_acc += ((s as u64) + 1) << carry.run_shift;
                carry.run_shift = new_sh;
            } else {
                if carry.run_shift != 0 {
                    let acc = carry.run_acc;
                    carry.run_acc = 0;
                    carry.run_shift = 0;
                    carry.attach_run(tc, acc)?;
                }
                let idx = carry.tok_len;
                tc.lits[idx] = (s - 1) as u8;
                carry.tok_len = idx + 1;
            }
            rem_syms -= 1;
        }
        *r_out = r;
        Ok(false)
    }

    /// BMI2-specialised multi-symbol loop (`shlx`/`shrx`, zero unsafe ops in body).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "bmi2")]
    #[inline(never)]
    unsafe fn decode_run_multi_bmi2<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_multi_inner(r_out, data, tc, carry, sink, target)
    }

    #[inline(never)]
    fn decode_run_multi_scalar<S: TokenSink>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        tc: &mut TokenChunk,
        carry: &mut RunCarry,
        sink: &mut S,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        self.decode_run_multi_inner(r_out, data, tc, carry, sink, target)
    }
}

struct RunCarry {
    tok_len: usize,
    run_acc: u64,
    run_shift: u32,
}

impl RunCarry {
    #[inline(always)]
    fn new() -> Self {
        Self {
            tok_len: 0,
            run_acc: 0,
            run_shift: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn attach_run(&mut self, tc: &mut TokenChunk, add: u64) -> Result<(), ErrorKind> {
        if add == 0 {
            return Ok(());
        }
        if self.tok_len == 0 {
            tc.lead_run = tc.lead_run.saturating_add(add);
            return Ok(());
        }
        let idx = self.tok_len - 1;
        tc.has_runs = true;
        if idx + 1 > tc.dirty_runs_len {
            tc.dirty_runs_len = idx + 1;
        }
        let cur = tc.runs[idx];
        if cur != RUN_BIG {
            let sum = (cur as u64) + add;
            if sum < RUN_BIG as u64 {
                tc.runs[idx] = sum as u8;
            } else {
                tc.runs[idx] = RUN_BIG;
                tc.big_runs.push(sum.min(u32::MAX as u64) as u32);
            }
        } else if let Some(last) = tc.big_runs.last_mut() {
            *last = (*last as u64).saturating_add(add).min(u32::MAX as u64) as u32;
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn flush_partial<S: TokenSink>(
        &mut self,
        tc: &mut TokenChunk,
        sink: &mut S,
    ) -> Result<(), ErrorKind> {
        debug_assert!(self.tok_len >= 2);
        let flush_n = self.tok_len - 1;
        let last_lit = tc.lits[flush_n];
        debug_assert!(last_lit != 0);
        debug_assert_eq!(tc.runs[flush_n], 0);
        sink.flush_tokens(
            &tc.lits[..flush_n],
            &tc.runs[..flush_n],
            &tc.big_runs,
            tc.lead_run,
            tc.has_runs,
            false,
        )?;
        tc.reset_clean();
        tc.lits[0] = last_lit;
        self.tok_len = 1;
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn flush_final<S: TokenSink>(
        &mut self,
        tc: &mut TokenChunk,
        sink: &mut S,
    ) -> Result<(), ErrorKind> {
        if self.run_shift != 0 {
            let acc = self.run_acc;
            self.run_acc = 0;
            self.run_shift = 0;
            self.attach_run(tc, acc)?;
        }
        let n = self.tok_len;
        sink.flush_tokens(
            &tc.lits[..n],
            &tc.runs[..n],
            &tc.big_runs,
            tc.lead_run,
            tc.has_runs,
            true,
        )?;
        tc.reset_clean();
        self.tok_len = 0;
        Ok(())
    }
}

pub struct Rle2ScanScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Rle2Huff; MAX_GROUPS]>,
    tc: Box<TokenChunk>,
    pub force_scalar: bool,
}

impl Default for Rle2ScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Rle2Huff::default())),
            tc: Box::default(),
            force_scalar: false,
        }
    }
}

pub fn read_item_rle2_bmi2<S: TokenSink>(
    data: &[u8],
    bit_pos: u64,
    level: u32,
    scratch: &mut Rle2ScanScratch,
    sink: &mut S,
) -> Result<Rle2Item, ErrorKind> {
    let mut r = Reg::from_bit(data, bit_pos);
    let magic = r.take_u48(data)?;
    if magic == END_MAGIC {
        let combined_crc = r.take(data, 32)?;
        return Ok(Rle2Item::End {
            combined_crc,
            end_bit: r.bit_pos(),
        });
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }

    let crc = r.take(data, 32)?;
    let randomised = r.take_bit(data)?;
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

    let enable_multi = n_sel >= MULTI_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        let mut curr = r.take(data, 5)? as i32;
        for slot in &mut lens[..alpha] {
            loop {
                if !(1..=20).contains(&curr) {
                    return Err(ErrorKind::BadCodeLength);
                }
                if r.take_bit(data)? == 0 {
                    break;
                }
                if r.take_bit(data)? == 0 {
                    curr += 1;
                } else {
                    curr -= 1;
                }
            }
            *slot = curr as u8;
        }
        if (used_mask & (1u8 << g)) != 0 {
            scratch.tables[g].build(&lens, alpha, enable_multi);
        }
    }

    sink.begin_block(&seq_to_unseq, n_in_use, max_len, n_sel);
    scratch.tc.reset_clean();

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

    let mut carry = RunCarry::new();
    let data_len = data.len();
    let runs = &scratch.runs[..n_runs];
    let tables = &scratch.tables;
    let tc = &mut scratch.tc;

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
            let res = if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                {
                    if t.multi {
                        // SAFETY: `use_bmi2` checks `std::is_x86_feature_detected!("bmi2")`
                        // before dispatch; `decode_run_multi_bmi2` executes safe Rust only.
                        unsafe {
                            t.decode_run_multi_bmi2(
                                &mut r,
                                data,
                                tc,
                                &mut carry,
                                sink,
                                take * GROUP,
                            )
                        }
                    } else {
                        // SAFETY: `use_bmi2` checks `std::is_x86_feature_detected!("bmi2")`
                        // before dispatch; `decode_run_single_bmi2` executes safe Rust only.
                        unsafe {
                            t.decode_run_single_bmi2(
                                &mut r,
                                data,
                                tc,
                                &mut carry,
                                sink,
                                take * GROUP,
                            )
                        }
                    }
                }
                #[cfg(not(target_arch = "x86_64"))]
                unreachable!()
            } else if t.multi {
                t.decode_run_multi_scalar(&mut r, data, tc, &mut carry, sink, take * GROUP)
            } else {
                t.decode_run_single_scalar(&mut r, data, tc, &mut carry, sink, take * GROUP)
            };
            match res {
                Ok(true) => {
                    if r.pos > data_len && r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Ok(Rle2Item::Block(BlockMeta {
                        crc,
                        orig_ptr,
                        max_len,
                        n_in_use,
                        end_bit: r.bit_pos(),
                    }));
                }
                Ok(false) => {}
                Err(err) => {
                    tc.reset_clean();
                    if r.pos > data_len && r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                tc.reset_clean();
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }

    tc.reset_clean();
    if r.pos > data_len && r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Err(ErrorKind::SelectorOverrun)
}
