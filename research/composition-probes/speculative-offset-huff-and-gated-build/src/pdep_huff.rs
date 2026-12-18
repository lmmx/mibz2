#![forbid(unsafe_code)]

use crate::bits::{Bits, Reg};
use crate::huff::{Patches, SymBuf, GROUP, MAX_ALPHA};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 2048;
const SUB_BAD_U16: u16 = 0xffff;

// PDEP-K6 32-bit LUT entry layout (fits in exact 4 KiB for B=10, 8 KiB for B=11):
// - bits 29..=31 (3 bits): cnt (`0` = slow, `1..=6` = fast symbol count)
// - when cnt != 0:
//   - bits 26..=28 (3 bits): mode (`0..=7`, index into 64-byte `PDEP_MASKS`)
//   - bits  6..=25 (20 bits): packed symbols (LSB = s0)
//   - bits  4..=5  (2 bits): 00 (so `shlx` reads `e` directly without masking)
//   - bits  0..=3  (4 bits): total bits consumed (`1..=11`)
// - when cnt == 0:
//   - bit 28: EOB_FAST (low 6 bits = zn)
//   - bit 27: BAD
//   - bit 26: SUB_PTR (d_w in 16..=19, sub_off in 0..=15)
//   - bit 25: SYM256 (low 6 bits = zn)
const P_CNT_SH: u32 = 29;
const P_MODE_SH: u32 = 26;
const P_SYM_SH: u32 = 6;
const P_EOB_FAST: u32 = 1 << 28;
const P_BAD: u32 = 1 << 27;
const P_SUB_PTR: u32 = 1 << 26;
const P_SYM256: u32 = 1 << 25;

pub const PDEP_CHUNK_LEN: usize = 1072;
const PDEP_CHUNK_MASK: usize = 1023;
const PDEP_CHUNK_STOP: usize = 1000;

/// Single 64-byte L1d cache line holding all 8 `_pdep_u64` expansion masks.
#[repr(align(64))]
struct AlignedMasks([u64; 8]);

static PDEP_MASKS: AlignedMasks = AlignedMasks([
    0x0000_000f_0f0f_0f0f, // 0: (4,4,4,4,4) -> 1..=5 syms all < 16
    0x0000_0707_0707_0707, // 1: (3,3,3,3,3,3) -> 1..=6 syms all < 8
    0x0000_0000_000f_ffff, // 2: (8,8,4) -> 1..=3 syms: s0<256, s1<256, s2<16
    0x0000_0000_00ff_ff0f, // 3: (4,8,8) -> 1..=3 syms: s0<16, s1<256, s2<256
    0x0000_0000_00ff_0fff, // 4: (8,4,8) -> 1..=3 syms: s0<256, s1<16, s2<256
    0x0000_0000_0f0f_0fff, // 5: (8,4,4,4) -> 1..=4 syms: s0<256, s1..3<16
    0x0000_0000_0f0f_ff0f, // 6: (4,8,4,4) -> 1..=4 syms: s1<256, others<16
    0x0000_0000_0fff_0f0f, // 7: (4,4,8,4) -> 1..=4 syms: s2<256, others<16
]);

// Semantic replay for the retired PDEP arms. Their hardware measurements
// and executable remain pinned separately at 8a1da853. This version
// exercises their packing and width checks without a CPU precondition.
fn deposit(mut bits: u64, mut mask: u64) -> u64 {
    let mut word = 0;
    while mask != 0 {
        word |= (bits & 1) << mask.trailing_zeros();
        bits >>= 1;
        mask &= mask - 1;
    }
    word
}

#[inline(always)]
fn pack_syms(syms: &[u8]) -> Option<(u32, u32)> {
    let k = syms.len();
    debug_assert!((1..=6).contains(&k));
    // Fast check: all < 16 (mode 0 for k <= 5)
    let mut or_all = 0u8;
    for &s in syms {
        or_all |= s;
    }
    if k <= 5 && or_all < 16 {
        let mut p = 0u32;
        for (i, &s) in syms.iter().enumerate() {
            p |= (s as u32) << (4 * i);
        }
        return Some((0, p));
    }
    if k == 6 && or_all < 8 {
        let mut p = 0u32;
        for (i, &s) in syms.iter().enumerate() {
            p |= (s as u32) << (3 * i);
        }
        return Some((1, p));
    }
    if k == 1 {
        return Some((2, syms[0] as u32));
    }
    if k == 2 {
        return Some((2, (syms[0] as u32) | ((syms[1] as u32) << 8)));
    }
    if k == 3 {
        let (s0, s1, s2) = (syms[0], syms[1], syms[2]);
        if s2 < 16 {
            return Some((2, (s0 as u32) | ((s1 as u32) << 8) | ((s2 as u32) << 16)));
        }
        if s0 < 16 {
            return Some((3, (s0 as u32) | ((s1 as u32) << 4) | ((s2 as u32) << 12)));
        }
        if s1 < 16 {
            return Some((4, (s0 as u32) | ((s1 as u32) << 8) | ((s2 as u32) << 12)));
        }
        return None;
    }
    if k == 4 {
        let (s0, s1, s2, s3) = (syms[0], syms[1], syms[2], syms[3]);
        if s1 < 16 && s2 < 16 && s3 < 16 {
            return Some((
                5,
                (s0 as u32) | ((s1 as u32) << 8) | ((s2 as u32) << 12) | ((s3 as u32) << 16),
            ));
        }
        if s0 < 16 && s2 < 16 && s3 < 16 {
            return Some((
                6,
                (s0 as u32) | ((s1 as u32) << 4) | ((s2 as u32) << 12) | ((s3 as u32) << 16),
            ));
        }
        if s0 < 16 && s1 < 16 && s3 < 16 {
            return Some((
                7,
                (s0 as u32) | ((s1 as u32) << 4) | ((s2 as u32) << 8) | ((s3 as u32) << 16),
            ));
        }
        return None;
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingleFastMode {
    Stock5,
    Fixed7x4,
    Fixed8x4,
}

#[derive(Clone, Debug, Default)]
pub struct PdepCensus {
    pub lookups: u64,
    pub syms: u64,
    pub cnt_hist: [u64; 7], // 0 = slow, 1..=6 = fast count
    pub len_hist: [u64; 12],
}

pub struct PdepHuff {
    pub lut: [u32; 2048], // uses [..1024] for B=10 (4 KiB), [..2048] for B=11 (8 KiB)
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub lut_bits: u32,
    pub multi: bool,
    pub single_mode: SingleFastMode,
    alpha: i32,
    eob: u16,
}

impl Default for PdepHuff {
    fn default() -> Self {
        Self {
            lut: [0; 2048],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            lut_bits: 10,
            multi: false,
            single_mode: SingleFastMode::Stock5,
            alpha: 0,
            eob: 0,
        }
    }
}

#[cold]
#[inline(always)]
fn cold() {}

impl PdepHuff {
    pub fn build_into(&mut self, lens: &[u8], lut_bits: u32, pack_multi: bool) {
        debug_assert!(lut_bits == 10 || lut_bits == 11);
        let lut_len = 1usize << lut_bits;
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
        self.lut_bits = lut_bits;
        self.alpha = alpha as i32;
        self.eob = eob;

        let min_len = min_l as u32;
        self.multi = pack_multi && 2 * min_len <= lut_bits;

        // Choose dominant-stride quad mode for !multi tables (O(1) from counts[]).
        // On a 1024-unit Kraft scale: len 7 has weight 8, len 8 has weight 4.
        if !self.multi {
            let mass7 = counts[7] * 8;
            let mass8 = counts[8] * 4;
            if mass7 >= 768 {
                self.single_mode = SingleFastMode::Fixed7x4;
            } else if mass8 >= 768 {
                self.single_mode = SingleFastMode::Fixed8x4;
            } else {
                self.single_mode = SingleFastMode::Stock5;
            }
        } else {
            self.single_mode = SingleFastMode::Stock5;
        }

        // Step 1: Build K=1 canonical table into k1[..lut_len] (and directly into self.lut if !multi)
        let mut k1 = [0u32; 2048];
        let dst: &mut [u32] = if self.multi {
            &mut k1[..lut_len]
        } else {
            &mut self.lut[..lut_len]
        };

        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=lut_bits {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            if hi >= a {
                let sh = (lut_bits - zn) as usize;
                let span = 1usize << sh;
                let base_zn = self.base[zn as usize];
                for p in a..=hi {
                    let idx = (p as i32) - base_zn;
                    let s = (0..self.alpha)
                        .contains(&idx)
                        .then(|| self.perm[idx as usize]);
                    let e = match s {
                        Some(s) if s == eob => P_EOB_FAST | zn,
                        Some(256) => P_SYM256 | zn,
                        Some(s) => {
                            let mode = if s < 16 { 0u32 } else { 2u32 };
                            (1u32 << P_CNT_SH)
                                | (mode << P_MODE_SH)
                                | ((s as u32) << P_SYM_SH)
                                | zn
                        }
                        None => P_BAD,
                    };
                    let off = (p as usize) << sh;
                    dst[off..off + span].fill(e);
                }
                filled_to = ((hi + 1) << (lut_bits - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }

        // Fill tail + SubLut
        if filled_to < lut_len {
            if max_l <= lut_bits as usize {
                dst[filled_to..lut_len].fill(P_BAD);
            } else {
                dst[filled_to..lut_len].fill(0);
                let mut ranges = [(0u32, 0i64, -1i64); 10];
                let mut sub_used = 0usize;
                let mut pending: Option<(usize, u32)> = None;
                let mut assign = |tbl: &mut [u32], w: usize, d_w: u32| {
                    if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                        tbl[w] = P_SUB_PTR | (d_w << 16) | (sub_used as u32);
                        sub_used += 1usize << d_w;
                    }
                };
                let start_zn = (lut_bits + 1).max(min_len);
                let mut a_hi = a;
                for zn in start_zn..=(max_l as u32) {
                    let top = (1i64 << zn) - 1;
                    let hi = (self.limit[zn as usize] as i64).min(top);
                    ranges[(zn - (lut_bits + 1)) as usize] = (zn, a_hi, hi);
                    if hi >= a_hi {
                        let sh = zn - lut_bits;
                        let w_lo = (a_hi >> sh) as usize;
                        let w_hi = ((hi >> sh) as usize).min(lut_len - 1);
                        for w in w_lo..=w_hi {
                            match pending {
                                Some((pw, _)) if pw == w => {}
                                Some((pw, pd)) => assign(dst, pw, pd),
                                None => {}
                            }
                            pending = Some((w, sh));
                        }
                    }
                    a_hi = 2 * a_hi.max(hi + 1);
                }
                if let Some((pw, pd)) = pending {
                    assign(dst, pw, pd);
                }
                if sub_used > 0 {
                    self.sub_lut[..sub_used].fill(SUB_BAD_U16);
                    for &(zn, lo_c, hi_c) in &ranges {
                        if zn == 0 || lo_c > hi_c {
                            continue;
                        }
                        let sh = zn - lut_bits;
                        for p in lo_c..=hi_c {
                            let e_root = dst[(p >> sh) as usize];
                            if (e_root & P_SUB_PTR) == 0 {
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
                            self.sub_lut[sub_off + local..sub_off + local + (1usize << pad)]
                                .fill(se);
                        }
                    }
                }
            }
        }

        if !self.multi {
            return;
        }

        // Step 2: Single-pass greedy K<=6 PDEP packing directly from k1[..lut_len] into self.lut[..lut_len]!
        let mask = lut_len - 1;
        let max_extend_tot = lut_bits - min_len;
        for x in 0..lut_len {
            let e0 = k1[x];
            let l0 = e0 & 15;
            if (e0 >> P_CNT_SH) == 0 || l0 > max_extend_tot {
                self.lut[x] = e0;
                continue;
            }
            let mut syms = [0u8; 6];
            syms[0] = ((e0 >> P_SYM_SH) & 0xff) as u8;
            let mut cnt = 1usize;
            let mut tot = l0;
            let mut cur_mode = (e0 >> P_MODE_SH) & 7;
            let mut cur_payload = syms[0] as u32;

            while cnt < 6 && tot <= max_extend_tot {
                let en = k1[(x << tot) & mask];
                if (en >> P_CNT_SH) == 0 {
                    break;
                }
                let ln = en & 15;
                if tot + ln > lut_bits {
                    break;
                }
                syms[cnt] = ((en >> P_SYM_SH) & 0xff) as u8;
                if let Some((m, p)) = pack_syms(&syms[..cnt + 1]) {
                    cnt += 1;
                    tot += ln;
                    cur_mode = m;
                    cur_payload = p;
                } else {
                    break;
                }
            }
            self.lut[x] = ((cnt as u32) << P_CNT_SH)
                | (cur_mode << P_MODE_SH)
                | (cur_payload << P_SYM_SH)
                | tot;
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
        if (e & P_SUB_PTR) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let idx = ((r.buf >> (64 - self.lut_bits - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & P_EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(self.eob), r);
        } else if (e & P_SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        } else if (e & P_BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut br = Bits::of(data, r);
        let s = self.decode_slow(&mut br);
        br.refill();
        (s, br.parts().1)
    }

    #[cold]
    fn decode_slow(&self, br: &mut Bits) -> Result<u16, ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = br.peek(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = br.peek(zn) as i32;
        }
        br.skip(zn);
        self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode)
    }

    /// Semantic replay of the BMI2 leaf for `B`-bit (`10` or `11`) `PDEP-K6` multi-symbol decode.
    #[cfg(target_arch = "x86_64")]
    #[inline(never)]
    pub fn decode_run_pdep_bmi2<const B: u32, const USE_QUAD: bool>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; PDEP_CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        debug_assert!(target >= GROUP && *ck_out <= PDEP_CHUNK_STOP);
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;
        let lut = &self.lut;
        let masks = &PDEP_MASKS.0;
        let sh_peek = 64 - B;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & P_SYM256) != 0 {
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
                        patches.flush(&chunk[..at], syms);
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

        macro_rules! pdep_step {
            ($batch:ident, $bk:ident, $refill:expr) => {{
                let e = lut[(r.buf >> sh_peek) as usize];
                if $refill {
                    r.refill(data);
                }
                let c = (e >> P_CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    let mask = masks[((e >> P_MODE_SH) & 7) as usize];
                    let out_u64 = deposit((e >> P_SYM_SH) as u64, mask);
                    let idx = $bk & 31;
                    $batch[idx..idx + 8].copy_from_slice(&out_u64.to_le_bytes());
                    $bk += c;
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 31]);
                    $bk += 1;
                }
            }};
        }

        macro_rules! single_step {
            ($batch:ident, $bk:ident) => {{
                let e = lut[(r.buf >> sh_peek) as usize];
                let c = (e >> P_CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    $batch[$bk & 15] = (e >> P_SYM_SH) as u8;
                    $bk += 1;
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }
            }};
        }

        r.refill(data);
        if self.multi {
            // 4 PDEP-K6 steps per batch: max 24 symbols, max 4*B <= 44 bits (refill at step 4
            // sees live >= 56 - 3*B >= 23 >= B!).
            const MOST: usize = 24;
            while rem_syms >= MOST {
                let stop_ck = (ck + (rem_syms - MOST)).min(PDEP_CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let batch: &mut [u8; 40] = (&mut chunk[ck..ck + 40]).try_into().unwrap();
                    let mut bk = 0usize;
                    pdep_step!(batch, bk, false);
                    pdep_step!(batch, bk, false);
                    pdep_step!(batch, bk, false);
                    pdep_step!(batch, bk, true);
                    ck += bk;
                }
                rem_syms -= ck - before_ck;
                if ck > PDEP_CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        } else if USE_QUAD && self.single_mode == SingleFastMode::Fixed7x4 {
            // 4-step fixed-7 speculative chain (+0, +7, +14, +21): 4 parallel L1d loads in 1
            // latency cycle, 1 u32 store, 1 shlx! (Peeks bits 0..31 <= 56; consumes <= 31 bits!)
            let lut_mask = (1u64 << B) - 1;
            while rem_syms >= 4 {
                let stop_ck = (ck + (rem_syms - 4)).min(PDEP_CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let b = r.buf;
                    let e0 = lut[(b >> sh_peek) as usize];
                    let e1 = lut[((b >> (sh_peek - 7)) & lut_mask) as usize];
                    let e2 = lut[((b >> (sh_peek - 14)) & lut_mask) as usize];
                    let e3 = lut[((b >> (sh_peek - 21)) & lut_mask) as usize];
                    let fast_all = (e0 & e1 & e2 & e3) >> P_CNT_SH;
                    let all7 = (((e0 ^ 7) | (e1 ^ 7) | (e2 ^ 7)) & 15) == 0;
                    if fast_all != 0 && all7 {
                        let tot = 21 + (e3 & 15);
                        r.buf = b.wrapping_shl(tot);
                        r.live -= tot;
                        r.refill(data);
                        let w = ((e0 >> P_SYM_SH) & 0xff)
                            | (((e1 >> P_SYM_SH) & 0xff) << 8)
                            | (((e2 >> P_SYM_SH) & 0xff) << 16)
                            | (((e3 >> P_SYM_SH) & 0xff) << 24);
                        chunk[ck..ck + 4].copy_from_slice(&w.to_le_bytes());
                        ck += 4;
                    } else if (e0 >> P_CNT_SH) != 0 {
                        r.skip_short_shl_low4(e0);
                        chunk[ck] = (e0 >> P_SYM_SH) as u8;
                        ck += 1;
                        r.refill(data);
                    } else {
                        cold();
                        slow!(e0, ck, chunk[ck]);
                        ck += 1;
                        r.refill(data);
                    }
                }
                rem_syms -= ck - before_ck;
                if ck > PDEP_CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        } else if USE_QUAD && self.single_mode == SingleFastMode::Fixed8x4 {
            let lut_mask = (1u64 << B) - 1;
            while rem_syms >= 4 {
                let stop_ck = (ck + (rem_syms - 4)).min(PDEP_CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let b = r.buf;
                    let e0 = lut[(b >> sh_peek) as usize];
                    let e1 = lut[((b >> (sh_peek - 8)) & lut_mask) as usize];
                    let e2 = lut[((b >> (sh_peek - 16)) & lut_mask) as usize];
                    let e3 = lut[((b >> (sh_peek - 24)) & lut_mask) as usize];
                    let fast_all = (e0 & e1 & e2 & e3) >> P_CNT_SH;
                    let all8 = (((e0 ^ 8) | (e1 ^ 8) | (e2 ^ 8)) & 15) == 0;
                    if fast_all != 0 && all8 {
                        let tot = 24 + (e3 & 15);
                        r.buf = b.wrapping_shl(tot);
                        r.live -= tot;
                        r.refill(data);
                        let w = ((e0 >> P_SYM_SH) & 0xff)
                            | (((e1 >> P_SYM_SH) & 0xff) << 8)
                            | (((e2 >> P_SYM_SH) & 0xff) << 16)
                            | (((e3 >> P_SYM_SH) & 0xff) << 24);
                        chunk[ck..ck + 4].copy_from_slice(&w.to_le_bytes());
                        ck += 4;
                    } else if (e0 >> P_CNT_SH) != 0 {
                        r.skip_short_shl_low4(e0);
                        chunk[ck] = (e0 >> P_SYM_SH) as u8;
                        ck += 1;
                        r.refill(data);
                    } else {
                        cold();
                        slow!(e0, ck, chunk[ck]);
                        ck += 1;
                        r.refill(data);
                    }
                }
                rem_syms -= ck - before_ck;
                if ck > PDEP_CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        } else {
            // Standard 5-step single-symbol batch (identical to stock S0)
            while rem_syms >= 5 {
                let stop_ck = (ck + (rem_syms - 5)).min(PDEP_CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    single_step!(batch, bk);
                    single_step!(batch, bk);
                    single_step!(batch, bk);
                    single_step!(batch, bk);
                    single_step!(batch, bk);
                    r.refill(data);
                    ck += bk;
                }
                rem_syms -= ck - before_ck;
                if ck > PDEP_CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        }

        // Tail: whole PDEP-K6 entries while >= 6 remain, then single-symbol
        while rem_syms >= 6 {
            if r.live < B {
                r.refill(data);
            }
            let e = lut[(r.buf >> sh_peek) as usize];
            let c = (e >> P_CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let mask = masks[((e >> P_MODE_SH) & 7) as usize];
                let out_u64 = deposit((e >> P_SYM_SH) as u64, mask);
                let idx = ck & PDEP_CHUNK_MASK;
                chunk[idx..idx + 8].copy_from_slice(&out_u64.to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & PDEP_CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
            if ck > PDEP_CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        while rem_syms > 0 {
            let e = lut[r.peek(data, B) as usize];
            if (e >> P_CNT_SH) != 0 {
                let mask0 = (masks[((e >> P_MODE_SH) & 7) as usize] & 0xff) as u32;
                let s0 = ((e >> P_SYM_SH) & mask0) as u8;
                r.skip_short(self.sym_len[s0 as usize] as u32);
                chunk[ck & PDEP_CHUNK_MASK] = s0;
            } else {
                slow!(e, ck, chunk[ck & PDEP_CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
            if ck > PDEP_CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        if ck > PDEP_CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }

    /// Untimed census for `PDEP-K6` counting exact lookups & `K=1..=6` symbol packing histogram.
    #[cfg(target_arch = "x86_64")]
    pub fn decode_run_pdep_census<const B: u32>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; PDEP_CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
        stats: &mut PdepCensus,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;
        let lut = &self.lut;
        let masks = &PDEP_MASKS.0;
        let sh_peek = 64 - B;

        r.refill(data);
        while rem_syms >= 6 {
            if r.live < B {
                r.refill(data);
            }
            let e = lut[(r.buf >> sh_peek) as usize];
            let c = (e >> P_CNT_SH) as usize;
            stats.lookups += 1;
            if c != 0 {
                stats.cnt_hist[c] += 1;
                stats.len_hist[(e & 15) as usize] += 1;
                stats.syms += c as u64;
                r.skip_short_shl_low4(e);
                let mask = masks[((e >> P_MODE_SH) & 7) as usize];
                let out_u64 = deposit((e >> P_SYM_SH) as u64, mask);
                let idx = ck & PDEP_CHUNK_MASK;
                chunk[idx..idx + 8].copy_from_slice(&out_u64.to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                stats.cnt_hist[0] += 1;
                stats.len_hist[0] += 1;
                stats.syms += 1;
                if (e & P_SYM256) != 0 {
                    r.skip_short(e & 63);
                    patches.push(ck);
                    chunk[ck & PDEP_CHUNK_MASK] = 0;
                } else {
                    let (s, after) = self.decode_entry_slow(e, r, data);
                    r = after;
                    let s = match s {
                        Ok(s) => s,
                        Err(err) => {
                            *r_out = r;
                            return Err(err);
                        }
                    };
                    if s == eob {
                        patches.flush(&chunk[..ck], syms);
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches.push(ck);
                    }
                    chunk[ck & PDEP_CHUNK_MASK] = s as u8;
                }
                ck += 1;
                rem_syms -= 1;
            }
            if ck > PDEP_CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        while rem_syms > 0 {
            let e = lut[r.peek(data, B) as usize];
            stats.lookups += 1;
            stats.syms += 1;
            if (e >> P_CNT_SH) != 0 {
                let mask0 = (masks[((e >> P_MODE_SH) & 7) as usize] & 0xff) as u32;
                let s0 = ((e >> P_SYM_SH) & mask0) as u8;
                r.skip_short(self.sym_len[s0 as usize] as u32);
                chunk[ck & PDEP_CHUNK_MASK] = s0;
            } else if (e & P_SYM256) != 0 {
                r.skip_short(e & 63);
                patches.push(ck);
                chunk[ck & PDEP_CHUNK_MASK] = 0;
            } else {
                let (s, after) = self.decode_entry_slow(e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                if s == eob {
                    patches.flush(&chunk[..ck], syms);
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push(ck);
                }
                chunk[ck & PDEP_CHUNK_MASK] = s as u8;
            }
            ck += 1;
            rem_syms -= 1;
            if ck > PDEP_CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
        if ck > PDEP_CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}
