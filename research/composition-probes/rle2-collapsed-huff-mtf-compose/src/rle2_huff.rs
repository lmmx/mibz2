#![forbid(unsafe_code)]
//! Mechanism 1 (`rle2-collapsed-multisym-huff`, V2 rescue): L1d-resident (`4 KiB/table`,
//! `LUT_BITS = 10`) `#![forbid(unsafe_code)]` canonical Huffman decoder collapsing up to 8
//! consecutive `RUNA`/`RUNB` digits (and optional trailing literal) per single lookup across
//! 50-symbol group boundaries with `0 B` `Patches`.
//!
//! V2 rescue fixes Stage 1's `6,512 insn / 2,044 %rsp` bloat and `records` regression via:
//! 1. Dedicated tight `!self.multi` fast loop (1-symbol literal-first path with zero multi-way
//!    kind dispatch on high-entropy `records`/`random` blocks).
//! 2. Unified 2-way fast dispatch in `self.multi` (`KIND_LITS` vs unified `RUN_OR_RUNLIT`,
//!    removing `LIT_THEN_RUN` and unrolling bloat -> ~250 insns, minimal `%rsp` spills).
//! 3. `#[inline(never)]` on `decode_run_multi` and `decode_run_single` to keep the hot loop
//!    100% resident in the DSB uop cache.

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
    pub has_runs: bool,
}

impl Default for TokenChunk {
    fn default() -> Self {
        Self {
            lits: [0u8; TOK_LEN],
            runs: [0u8; TOK_LEN],
            big_runs: Vec::with_capacity(64),
            has_runs: false,
        }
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
        let mut bytes = [0u8; 8];
        if self.pos < data.len() {
            let avail = (data.len() - self.pos).min(8);
            bytes[..avail].copy_from_slice(&data[self.pos..self.pos + avail]);
        }
        let w = u64::from_be_bytes(bytes);
        let shift = self.live;
        self.buf |= w >> shift;
        let bytes_read = ((63 - shift) >> 3) as usize;
        self.pos += bytes_read;
        self.live = shift + (bytes_read as u32) * 8;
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
        self.buf <<= n;
        self.live = self.live.wrapping_sub(n);
    }

    #[inline(always)]
    pub fn skip(&mut self, n: u32) {
        if n == 0 {
            return;
        }
        self.buf = if n >= 64 { 0 } else { self.buf << n };
        self.live = self.live.saturating_sub(n);
    }

    #[inline(always)]
    pub fn take(&mut self, data: &[u8], n: u32) -> Result<u32, ErrorKind> {
        if n == 0 {
            return Ok(0);
        }
        let v = self.peek(data, n);
        self.skip(n);
        if self.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        Ok(v)
    }

    #[inline(always)]
    pub fn take_bit(&mut self, data: &[u8]) -> Result<u32, ErrorKind> {
        self.take(data, 1)
    }

    #[inline(always)]
    pub fn take_u48(&mut self, data: &[u8]) -> Result<u64, ErrorKind> {
        let hi = self.take(data, 24)? as u64;
        let lo = self.take(data, 24)? as u64;
        Ok((hi << 24) | lo)
    }
}

struct Rle2Huff {
    min_len: u32,
    eob: u16,
    alpha: i32,
    multi: bool,
    limit: [i32; MAX_CODE_LEN + 1],
    base: [i32; MAX_CODE_LEN + 1],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; MAX_ALPHA],
    lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
}

impl Default for Rle2Huff {
    fn default() -> Self {
        Self {
            min_len: 1,
            eob: 0,
            alpha: 0,
            multi: false,
            limit: [0; MAX_CODE_LEN + 1],
            base: [0; MAX_CODE_LEN + 1],
            perm: [0; MAX_ALPHA],
            sym_len: [0; MAX_ALPHA],
            lut: [0; LUT_LEN],
            sub_lut: [SUB_BAD_U16; SUB_CAP],
        }
    }
}

#[inline(always)]
const fn pack_lits(bits: u32, cnt: u32, m1: u8, m2: u8, m3: u8) -> u32 {
    bits | (cnt << 6) | ((m1 as u32) << 8) | ((m2 as u32) << 16) | ((m3 as u32) << 24)
}

#[inline(always)]
const fn pack_run(bits: u32, k: u32, run_val: u32, lit: u8) -> u32 {
    bits | IS_RUN_BIT | (k << 5) | (run_val << 9) | ((lit as u32) << 18)
}

#[cold]
#[inline(never)]
fn cold_hint() {}

impl Rle2Huff {
    #[allow(clippy::needless_range_loop)]
    fn build(&mut self, lens: &[u8], alpha: usize, enable_multi: bool) {
        let mut min_l = MAX_CODE_LEN as u8;
        let mut max_l = 0u8;
        for &l in &lens[..alpha] {
            if l < min_l {
                min_l = l;
            }
            if l > max_l {
                max_l = l;
            }
        }
        self.min_len = min_l as u32;
        self.eob = (alpha - 1) as u16;
        self.alpha = alpha as i32;
        self.sym_len[..alpha].copy_from_slice(&lens[..alpha]);

        let mut pp = 0usize;
        let mut count = [0i32; MAX_CODE_LEN + 1];
        for l in min_l..=max_l {
            for (s, &sl) in lens[..alpha].iter().enumerate() {
                if sl == l {
                    self.perm[pp] = s as u16;
                    pp += 1;
                    count[l as usize] += 1;
                }
            }
        }

        self.limit.fill(0);
        self.base.fill(0);
        let mut vec_code = 0i32;
        let mut base_acc = 0i32;
        for l in 1..=MAX_CODE_LEN {
            let c = count[l];
            self.base[l] = vec_code - base_acc;
            base_acc += c;
            vec_code += c;
            self.limit[l] = vec_code - 1;
            vec_code <<= 1;
        }
        for l in 1..(min_l as usize) {
            self.limit[l] = -1;
        }
        for l in (max_l as usize + 1)..=MAX_CODE_LEN {
            self.limit[l] = -1;
        }

        let mut s1_sym = [0xFFFFu16; LUT_LEN];
        let mut s1_len = [0u8; LUT_LEN];
        self.lut.fill(SLOW_BAD);

        let eob = self.eob;
        let mut sub_len = 0usize;
        let mut p_idx = 0usize;
        let mut code = 0u32;
        for l in (min_l as usize)..=(max_l as usize) {
            let c = count[l] as usize;
            if l <= LUT_BITS as usize {
                let shift = LUT_BITS as usize - l;
                let span = 1usize << shift;
                for _ in 0..c {
                    let sym = self.perm[p_idx];
                    p_idx += 1;
                    let start = (code as usize) << shift;
                    let entry = if sym == eob {
                        SLOW_EOB | ((l as u32) << 4)
                    } else if sym <= 1 {
                        pack_run(l as u32, 1, (sym as u32) + 1, 0)
                    } else {
                        pack_lits(l as u32, 1, (sym - 1) as u8, 0, 0)
                    };
                    self.lut[start..start + span].fill(entry);
                    s1_sym[start..start + span].fill(sym);
                    s1_len[start..start + span].fill(l as u8);
                    code += 1;
                }
            } else {
                p_idx += c;
                code += c as u32;
            }
            code <<= 1;
        }

        if (max_l as u32) > LUT_BITS {
            let mut prefix_max = [0u8; LUT_LEN];
            let mut cd = 0u32;
            for l in (min_l as usize)..=(max_l as usize) {
                let c = count[l] as usize;
                if l > LUT_BITS as usize {
                    let sh = l - LUT_BITS as usize;
                    for _ in 0..c {
                        let pref = (cd as usize) >> sh;
                        if pref < LUT_LEN && (l as u8) > prefix_max[pref] {
                            prefix_max[pref] = l as u8;
                        }
                        cd += 1;
                    }
                } else {
                    cd += c as u32;
                }
                cd <<= 1;
            }

            let mut sub_off_for_pref = [0xFFFFu16; LUT_LEN];
            let mut sub_dw_for_pref = [0u8; LUT_LEN];
            for pref in 0..LUT_LEN {
                let ml = prefix_max[pref];
                if ml > LUT_BITS as u8 {
                    let dw = (ml - LUT_BITS as u8) as usize;
                    let size = 1usize << dw;
                    if dw <= 10 && sub_len + size <= SUB_CAP {
                        sub_off_for_pref[pref] = sub_len as u16;
                        sub_dw_for_pref[pref] = dw as u8;
                        self.sub_lut[sub_len..sub_len + size].fill(SUB_BAD_U16);
                        self.lut[pref] = SLOW_SUB | ((dw as u32) << 16) | ((sub_len as u32) << 4);
                        sub_len += size;
                    } else {
                        self.lut[pref] = 0;
                    }
                }
            }

            let mut pi2 = 0usize;
            let mut cd2 = 0u32;
            for l in (min_l as usize)..=(max_l as usize) {
                let c = count[l] as usize;
                if l > LUT_BITS as usize {
                    let sh = l - LUT_BITS as usize;
                    for _ in 0..c {
                        let sym = self.perm[pi2];
                        pi2 += 1;
                        let pref = (cd2 as usize) >> sh;
                        if pref < LUT_LEN {
                            let off = sub_off_for_pref[pref];
                            if off != 0xFFFF {
                                let dw = sub_dw_for_pref[pref] as usize;
                                let se = (sym << 6) | (l as u16);
                                let pad = dw - sh;
                                let local = ((cd2 as usize) & ((1usize << sh) - 1)) << pad;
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

    /// Ultra-compact single-symbol fast loop (`!self.multi`: `records`, `random`, small blocks).
    /// Zero multi-way kind switch; 4 lookups per refill with literal-first straight-line path!
    #[inline(never)]
    fn decode_run_single<S: TokenSink>(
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
            // Fast 4-step pure-literal burst when `carry.run_shift == 0` (99.8% of records/random).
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

    /// Compact, DSB-resident unified 2-way RLE2-collapsing multi-symbol loop (`self.multi`).
    #[inline(never)]
    fn decode_run_multi<S: TokenSink>(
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
            if tok_len > TOK_STOP - 8 {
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

    #[inline(always)]
    fn attach_run(&mut self, tc: &mut TokenChunk, total_run: u64) -> Result<(), ErrorKind> {
        if total_run > (u32::MAX as u64) {
            return Err(ErrorKind::RunTooLong);
        }
        let r32 = total_run as u32;
        tc.has_runs = true;
        let slot = if self.tok_len > 0 {
            self.tok_len - 1
        } else {
            tc.lits[0] = 0;
            self.tok_len = 1;
            0
        };
        if r32 < RUN_BIG as u32 {
            tc.runs[slot] = r32 as u8;
        } else {
            tc.runs[slot] = RUN_BIG;
            tc.big_runs.push(r32);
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
            tc.has_runs,
            false,
        )?;
        if tc.has_runs {
            tc.runs[..flush_n].fill(0);
            tc.big_runs.clear();
            tc.has_runs = false;
        }
        tc.lits[0] = last_lit;
        tc.runs[0] = 0;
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
            tc.has_runs,
            true,
        )?;
        if tc.has_runs {
            tc.runs[..n].fill(0);
            tc.big_runs.clear();
            tc.has_runs = false;
        }
        self.tok_len = 0;
        Ok(())
    }
}

pub struct Rle2ScanScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Rle2Huff; MAX_GROUPS]>,
    tc: Box<TokenChunk>,
}

impl Default for Rle2ScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Rle2Huff::default())),
            tc: Box::default(),
        }
    }
}

pub fn read_item_rle2<S: TokenSink>(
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

    let mut sel_mtf = [0u8, 1, 2, 3, 4, 5];
    let mut used_mask = 0u8;
    let mut n_runs = 0usize;
    let mut prev_g = 0xFFu8;
    let mut cur_cnt = 0u16;
    for s_idx in 0..n_sel {
        let mut j = 0usize;
        while r.take_bit(data)? != 0 {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
        }
        let g = sel_mtf[j];
        if j > 0 {
            sel_mtf.copy_within(0..j, 1);
            sel_mtf[0] = g;
        }
        if s_idx < MAX_SELECTORS {
            used_mask |= 1u8 << g;
            if g == prev_g {
                cur_cnt += 1;
            } else {
                if prev_g != 0xFF {
                    scratch.runs[n_runs] = (prev_g, cur_cnt);
                    n_runs += 1;
                }
                prev_g = g;
                cur_cnt = 1;
            }
        }
    }
    if prev_g != 0xFF {
        scratch.runs[n_runs] = (prev_g, cur_cnt);
        n_runs += 1;
    }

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
    scratch.tc.runs.fill(0);
    scratch.tc.big_runs.clear();
    scratch.tc.has_runs = false;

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
            let res = if t.multi {
                t.decode_run_multi(&mut r, data, tc, &mut carry, sink, take * GROUP)
            } else {
                t.decode_run_single(&mut r, data, tc, &mut carry, sink, take * GROUP)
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
                    if r.pos > data_len && r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(err);
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }

    if r.pos > data_len && r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Err(ErrorKind::SelectorOverrun)
}
