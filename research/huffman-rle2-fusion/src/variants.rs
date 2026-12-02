#![deny(unsafe_op_in_unsafe_fn)]
//! Candidate variants for Huffman + RLE2 fusion:
//! - `ctrl_u8`: K=3 B=10 flushing to `Vec<u8>` + `pos256` (`SymBuf`) + AVX2 `u8` `runs::front`
//! - `v1_rle2`: Branchless 32-bit B=10 bijective run-collapse LUT -> `Vec<u32>` `(run<<8)|lit` + bitmap-free AVX2 MTF
//! - `v2_hybrid`: Dual-tag 32-bit B=10 LUT (10-run+lit OR 2-3 lits) -> `CompactRle2` byte stream + bitmap-free AVX2 MTF
//! - `v3_fused`: Unmodified K=3 B=10 A3 + L1d-fused 1 KiB streaming chunk-MTF (0 B `syms`, stack `[u64; 18]` bitmaps) -> `Runs`

use crate::common::*;
use mibz2::ErrorKind;

pub const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;
const BATCH_SYMS: usize = 12;
const SINGLE_STEPS: usize = 5;

/// Patches for symbol `256` inside a 1 KiB `u8` chunk.
pub struct ChunkPatches {
    pub pos: [u16; CHUNK_LEN],
    pub len: usize,
}

impl Default for ChunkPatches {
    fn default() -> Self {
        Self {
            pos: [0; CHUNK_LEN],
            len: 0,
        }
    }
}

impl ChunkPatches {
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
}

/// Standard `K=3` `B=10` Huffman table (matching `src/huff.rs`), shared by `ctrl_u8` and `v3_fused`.
pub struct HuffK3 {
    pub lut: [u32; LUT_LEN],
    pub cb: CanonicalBase,
    pub multi: bool,
}

impl Default for HuffK3 {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            cb: CanonicalBase::default(),
            multi: false,
        }
    }
}

impl HuffK3 {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        self.cb.build_canonical(lens);
        let min_len = self.cb.min_len;
        let alpha = self.cb.alpha;
        let eob = self.cb.eob;
        let max_pair_l1 = if build_pairs {
            LUT_BITS.saturating_sub(min_len)
        } else {
            0
        };
        let k1 = |s: Option<u16>, zn: u32| -> u32 {
            match s {
                Some(s) if s == eob => EOB_FAST | zn,
                Some(256) => SYM256 | zn,
                Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                None => BAD,
            }
        };
        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = self.cb.zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.cb.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = LUT_BITS - zn;
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.cb.perm[idx as usize]);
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
                    let (lo2, hi2) = self.cb.zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.cb.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let e2 = k1(
                            (0..alpha)
                                .contains(&idx2)
                                .then(|| self.cb.perm[idx2 as usize]),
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
        self.cb.fill_sub_lut(&mut self.lut);
        self.multi = build_pairs && 2 * min_len <= LUT_BITS;

        if build_triples && build_pairs && 3 * min_len <= LUT_BITS {
            let max_l1 = LUT_BITS - 2 * min_len;
            let mask = LUT_LEN - 1;
            for zn in (min_len..=max_l1).rev() {
                let (lo_p, hi_p) = self.cb.zn_ranges[zn as usize];
                if lo_p > hi_p {
                    continue;
                }
                let sh = (LUT_BITS - zn) as usize;
                let u_lim = 1usize << sh;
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
                            (self.cb.sym_len[s2 as usize] + self.cb.sym_len[s3 as usize]) as u32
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
    }
}

// ================================================================================================
// Variant 0 (`ctrl_u8`): K=3 B=10 -> SymBuf (Vec<u8> + pos256) + AVX2 u8 runs::front
// ================================================================================================

#[derive(Default)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
    pub seq_to_unseq: [u8; 256],
    pub max_len: usize,
    pub crc: u32,
    pub orig_ptr: u32,
}

impl SymBuf {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
    }

    pub fn handover_bytes(&self) -> usize {
        self.bytes.len() + self.pos256.len() * 4
    }
}

pub struct K3Scratch {
    pub sel_runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[HuffK3; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<ChunkPatches>,
}

impl Default for K3Scratch {
    fn default() -> Self {
        Self {
            sel_runs: Box::new([(0, 0); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| HuffK3::default())),
            chunk: Box::new([0; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

#[inline(never)]
fn flush_u8(patches: &mut ChunkPatches, chunk: &[u8], out: &mut SymBuf) {
    let base = out.bytes.len();
    out.bytes.extend_from_slice(chunk);
    for &p in &patches.pos[..patches.len] {
        out.bytes[base + p as usize] = 255; // placeholder; true 256 in pos256
        out.pos256.push((base + p as usize) as u32);
    }
    patches.len = 0;
}

#[inline(always)]
fn decode_run_k3_sink<F>(
    t: &HuffK3,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut ChunkPatches,
    ck_out: &mut usize,
    target: usize,
    flush_fn: &mut F,
) -> Result<bool, ErrorKind>
where
    F: FnMut(&[u8], &mut ChunkPatches) -> Result<(), ErrorKind>,
{
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = t.cb.eob;
    let mut rem_syms = target;

    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push($at);
                $place = 255;
            } else {
                let (s, after) = t.cb.decode_entry_slow($e, r, data);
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
                    flush_fn(&chunk[..at], patches)?;
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push(at);
                    $place = 255;
                } else {
                    $place = s as u8;
                }
            }
        }};
    }

    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = t.lut[r.peek_live(LUT_BITS) as usize];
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
                    flush_fn(&chunk[..ck], patches)?;
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if t.multi {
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
        let e = t.lut[r.peek_live(LUT_BITS) as usize];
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
        let e = t.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(t.cb.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CHUNK_STOP {
        flush_fn(&chunk[..ck], patches)?;
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_k3_u8_bmi2(
    tables: &[HuffK3; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut ChunkPatches,
    out: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    let mut flusher = |c: &[u8], p: &mut ChunkPatches| -> Result<(), ErrorKind> {
        flush_u8(p, c, out);
        Ok(())
    };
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
            match decode_run_k3_sink(
                t,
                &mut r,
                data,
                chunk,
                patches,
                &mut ck,
                take * GROUP,
                &mut flusher,
            ) {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(e) => return (Err(e), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

/// Full A2 + A3 for `ctrl_u8`: returns `Ok(true)` for block, `Ok(false)` for stream end.
pub fn scan_block_u8(
    r: &mut Reg,
    data: &[u8],
    level: u32,
    sc: &mut K3Scratch,
    out: &mut SymBuf,
) -> Result<bool, ErrorKind> {
    let hdr = match read_block_header(r, data, level, &mut sc.sel_runs)? {
        HeaderOrEnd::End(_) => return Ok(false),
        HeaderOrEnd::Block(h) => h,
    };
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..hdr.n_groups {
        read_lengths(r, data, &mut lens[..hdr.alpha])?;
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&lens[..hdr.alpha], build_pairs, build_triples);
        }
    }
    out.clear();
    out.seq_to_unseq = hdr.seq_to_unseq;
    out.max_len = hdr.max_len;
    out.crc = hdr.crc;
    out.orig_ptr = hdr.orig_ptr;
    let (res, r_after) = unsafe {
        // SAFETY: probe runs on x86-64 Haswell-EP with BMI2 verified at startup.
        decode_k3_u8_bmi2(
            &sc.tables,
            &sc.sel_runs[..hdr.n_runs],
            *r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            out,
        )
    };
    *r = r_after;
    res?;
    Ok(true)
}

#[derive(Default)]
pub struct U8FrontScratch {
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
}

/// AVX2 `runs::front` directly over `SymBuf` (`u8` + sparse `pos256`, zero `vpack`/`vpermq`/EOB scan).
///
/// # Safety
/// Requires AVX2, BMI1, BMI2, LZCNT, POPCNT.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn front_u8_avx2(
    b: &SymBuf,
    sc: &mut U8FrontScratch,
    f: &mut RunsOut,
) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let bytes = &b.bytes;
    let m = bytes.len();
    if b.max_len >= (1 << 31) || m >= (1 << 24) {
        return front_u8_scalar(b, f);
    }
    let words = m / 64 + 3;
    sc.lit.clear();
    sc.lit.reserve(words);
    sc.one.clear();
    sc.one.reserve(words);
    let lit_base = sc.lit.as_mut_ptr();
    let one_base = sc.one.as_mut_ptr();
    let sp = bytes.as_ptr();
    let v0 = _mm256_setzero_si256();
    let vfe = _mm256_set1_epi8(0xfeu8 as i8);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = unsafe { sp.add(wi * 64) };
        let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
        let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x0, vfe), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x1, vfe), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        let run64 = (r0 as u64) | ((r1 as u64) << 32);
        let runa64 = (a0 as u64) | ((a1 as u64) << 32);
        unsafe {
            *lit_base.add(wi) = !run64;
            *one_base.add(wi) = !runa64;
        }
        wi += 1;
    }
    let rem = m - wi * 64;
    if rem > 0 {
        let mut l64 = 0u64;
        let mut o64 = 0u64;
        for t in 0..rem {
            let s = bytes[wi * 64 + t];
            o64 |= ((s != 0) as u64) << t;
            l64 |= ((s > 1) as u64) << t;
        }
        unsafe {
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
        }
        wi += 1;
    }
    // Mark virtual EOB bit in `one` at index `m` (so `count!` stops cleanly at `m`)
    let eob_w = m / 64;
    let eob_b = m % 64;
    unsafe {
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        *one_base.add(eob_w) |= 1u64 << eob_b;
        sc.lit.set_len(wi + 2);
        sc.one.set_len(wi + 2);
    }

    // Pass 2: 2-cycle XMM (f0, f1) MTF
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let mut slack = b.max_len / CAP as usize + 1;
    f.runs.clear();
    f.runs.reserve(m + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = sc.lit.as_ptr();
    let onep = sc.one.as_ptr();
    let mut p256_idx = 0usize;
    let p256 = &b.pos256;

    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP as u64 {
                if $span > 22 {
                    return front_u8_scalar(b, f);
                }
                let recs = total.div_ceil(CAP as u64);
                let more = recs.saturating_sub(1) as usize;
                big += total;
                if more > slack || big > b.max_len as u64 {
                    return front_u8_scalar(b, f);
                }
                slack -= more;
                cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    unsafe {
                        *out = ((c << 8) | len) as u16;
                        out = out.add(1);
                    }
                    left -= len;
                }
            } else {
                unsafe {
                    *(out as *mut u8) = total as u8;
                    *(out as *mut u8).add(1) = c as u8;
                    out = out.add(1);
                }
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = m / 64;
    let mut wi = 0usize;
    let mut w = unsafe { *litp };
    while w == 0 && wi < last {
        wi += 1;
        w = unsafe { *litp.add(wi) };
    }
    if w == 0 {
        // Pure run block (or empty block)
        if m == 0 {
            f.counts = [0; 256];
            f.len = 0;
            return Ok(0);
        }
        return front_u8_scalar(b, f);
    }
    let first = wi * 64 + w.trailing_zeros() as usize;
    if first > 0 {
        if first > 21 {
            return front_u8_scalar(b, f);
        }
        let bits = unsafe { std::ptr::read_unaligned(onep as *const u64) } & ((1u64 << first) - 1);
        let run = bits + (1u64 << first) - 1;
        let c = s2u[0] as u64;
        emit!(c, run, first + 1);
    }

    let mut q = first;
    w &= w - 1;
    loop {
        let next = if w != 0 {
            let nq = wi * 64 + w.trailing_zeros() as usize;
            w &= w - 1;
            nq
        } else {
            let mut nq = m;
            while wi < last {
                wi += 1;
                w = unsafe { *litp.add(wi) };
                if w != 0 {
                    nq = wi * 64 + w.trailing_zeros() as usize;
                    w &= w - 1;
                    break;
                }
            }
            nq
        };

        let mut sym = unsafe { *sp.add(q) } as usize;
        if !p256.is_empty() && p256_idx < p256.len() && p256[p256_idx] as usize == q {
            sym = 256;
            p256_idx += 1;
        }
        let nn = sym - 1;
        let c = if nn < 32 {
            let st = unsafe { &*steps.add(nn) };
            let a = unsafe { _mm_load_si128(st.a.as_ptr() as *const __m128i) };
            let bb = unsafe { _mm_load_si128(st.b.as_ptr() as *const __m128i) };
            let cc = unsafe { _mm_load_si128(st.c.as_ptr() as *const __m128i) };
            let d = unsafe { _mm_load_si128(st.d.as_ptr() as *const __m128i) };
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
            let nf1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
            f0 = nf0;
            f1 = nf1;
            (_mm_cvtsi128_si32(f0) & 0xff) as u64
        } else {
            let v = unsafe { mtf_second(tail, nn - 32, f1, idx) };
            let nf1 = _mm_alignr_epi8::<15>(f1, f0);
            let nf0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            f0 = nf0;
            f1 = nf1;
            v as u64
        };

        let span = next - q;
        let total = if span == 1 {
            1u64
        } else {
            let rlen = span - 1;
            if rlen > 21 {
                return front_u8_scalar(b, f);
            }
            let from = q + 1;
            let raw = unsafe { std::ptr::read_unaligned((onep as *const u8).add(from >> 3) as *const u64) };
            let bits = (raw >> (from & 7)) & ((1u64 << rlen) - 1);
            bits + (1u64 << rlen)
        };
        emit!(c, total, span);

        if next == m {
            break;
        }
        q = next;
    }

    let n: usize = cnt.iter().map(|&x| x as usize).sum();
    if n > b.max_len {
        return Err(ErrorKind::BlockTooLong);
    }
    unsafe {
        f.runs.set_len(out.offset_from(out0) as usize);
    }
    f.counts = cnt;
    f.len = n;
    Ok(n)
}

pub fn front_u8_scalar(b: &SymBuf, f: &mut RunsOut) -> Result<usize, ErrorKind> {
    fn close(open: (u8, u32), runs: &mut Vec<u16>) {
        let (c, mut left) = open;
        while left > 0 {
            let len = left.min(CAP);
            runs.push((c as u16) << 8 | len as u16);
            left -= len;
        }
    }
    f.runs.clear();
    f.counts = [0; 256];
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut n = 0usize;
    let mut open = (0u8, 0u32);
    let mut p256_idx = 0usize;
    for (i, &sb) in b.bytes.iter().enumerate() {
        let s = if p256_idx < b.pos256.len() && b.pos256[p256_idx] as usize == i {
            p256_idx += 1;
            256u16
        } else {
            sb as u16
        };
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(ErrorKind::RunTooLong);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > b.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = b.seq_to_unseq[list[0] as usize];
            open = (c, open.1 + run);
            f.counts[c as usize] += run;
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if n >= b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let nn = (s - 1) as usize;
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        close(open, &mut f.runs);
        open = (c, 1);
        f.counts[c as usize] += 1;
        n += 1;
    }
    if run != 0 {
        if n + run as usize > b.max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let c = b.seq_to_unseq[list[0] as usize];
        open = (c, open.1 + run);
        f.counts[c as usize] += run;
        n += run as usize;
    }
    close(open, &mut f.runs);
    f.len = n;
    Ok(n)
}

// ================================================================================================
// Variant 1 (`v1_rle2`): Branchless 32-bit B=10 bijective run-collapse LUT -> Vec<u32>
// ================================================================================================
//
// Entry layout (32 bits):
// - bits 30..31:
//     0 -> slow (EOB_FAST | BAD | SUB_PTR | SYM256 | 0)
//     1 -> fast run+optional-lit:
//          bits  0.. 3: total bits consumed (1..=10); bits 4..5 == 0 for shlx!
//          bits  6.. 9: m = count of leading RUNA/RUNB symbols (0..=10)
//          bits 10..20: V = bijective base-2 value of those m RUNA/RUNB (0..=2046)
//          bits 21..28: lit (0 if pure run, 2..=255 if terminated by literal)
//          bit  29:     has_lit (0 or 1)

const V1_FAST: u32 = 1 << 30;
const V1_HAS_LIT: u32 = 1 << 29;
const V1_M_SH: u32 = 6;
const V1_V_SH: u32 = 10;
const V1_LIT_SH: u32 = 21;

pub struct HuffRle2 {
    pub lut: [u32; LUT_LEN],
    /// Single-symbol root LUT for tail `rem_syms < 10` (low 4 bits = bits, 6..13 = sym, bit 30 = fast)
    pub k1_lut: [u32; LUT_LEN],
    pub cb: CanonicalBase,
    pub hybrid: bool,
}

impl Default for HuffRle2 {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            k1_lut: [0; LUT_LEN],
            cb: CanonicalBase::default(),
            hybrid: false,
        }
    }
}

impl HuffRle2 {
    /// Build `B=10` bijective run-collapse LUT.
    /// If `hybrid == false` (V1): Tag 1 only (0..=10 RUNA/RUNB + optional 1 literal).
    /// If `hybrid == true` (V2): Tag 1 (run+opt lit OR 1 lit) + Tag 2 (2 lits) + Tag 3 (3 lits).
    pub fn build_into(&mut self, lens: &[u8], build_multi: bool, hybrid: bool) {
        self.cb.build_canonical(lens);
        self.hybrid = hybrid;
        let min_len = self.cb.min_len;
        let alpha = self.cb.alpha;
        let eob = self.cb.eob;

        // Pass 1: build K=1 table (`k1_lut`) and seed `lut` with slow entries
        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = self.cb.zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.cb.base[zn as usize];
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let e = match (0..alpha).contains(&idx).then(|| self.cb.perm[idx as usize]) {
                    Some(s) if s == eob => EOB_FAST | zn,
                    Some(256) => SYM256 | zn,
                    Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                    None => BAD,
                };
                self.k1_lut[off_p..off_p + span].fill(e);
            }
        }
        self.cb.fill_sub_lut(&mut self.k1_lut);

        if !build_multi {
            // Single-symbol mode: translate k1_lut into V1 entries directly
            for i in 0..LUT_LEN {
                let e = self.k1_lut[i];
                if (e >> CNT_SH) == 0 {
                    self.lut[i] = e;
                } else {
                    let s = (e >> SYM1) & 0xff;
                    let b = e & 15;
                    if s <= 1 {
                        self.lut[i] = V1_FAST | ((s + 1) << V1_V_SH) | (1 << V1_M_SH) | b;
                    } else {
                        self.lut[i] = V1_FAST | V1_HAS_LIT | (s << V1_LIT_SH) | b;
                    }
                }
            }
            return;
        }

        // Pass 2: for each 10-bit prefix `p`, simulate decoding from `k1_lut` directly!
        // Note: `1024` iterations, each taking ~2-4 array lookups in L1d (~2 us/table = ~8 us/block).
        // We charge this full paid A2 cost in benchmarks!
        for p in 0..LUT_LEN {
            let e0 = self.k1_lut[p];
            if (e0 >> CNT_SH) == 0 {
                self.lut[p] = e0;
                continue;
            }
            let s0 = (e0 >> SYM1) & 0xff;
            let b0 = e0 & 15;
            if s0 <= 1 {
                // Accumulate RUNA/RUNB streak + optional terminating literal
                let mut tot_bits = b0;
                let mut m = 1u32;
                let mut v = s0 + 1;
                let mut weight = 2u32;
                let mut lit = 0u32;
                let mut has_lit = 0u32;
                while tot_bits < LUT_BITS {
                    let rem_p = (p << tot_bits) & (LUT_LEN - 1);
                    let en = self.k1_lut[rem_p];
                    if (en >> CNT_SH) == 0 {
                        break;
                    }
                    let bn = en & 15;
                    if tot_bits + bn > LUT_BITS {
                        break;
                    }
                    let sn = (en >> SYM1) & 0xff;
                    tot_bits += bn;
                    if sn <= 1 {
                        v += (sn + 1) * weight;
                        weight <<= 1;
                        m += 1;
                    } else {
                        lit = sn;
                        has_lit = V1_HAS_LIT;
                        break;
                    }
                }
                self.lut[p] = V1_FAST | has_lit | (lit << V1_LIT_SH) | (v << V1_V_SH) | (m << V1_M_SH) | tot_bits;
            } else if !hybrid {
                // V1: single literal
                self.lut[p] = V1_FAST | V1_HAS_LIT | (s0 << V1_LIT_SH) | b0;
            } else {
                // V2 hybrid: try up to 3 consecutive literals (stopping before RUNA/RUNB or slow)
                let mut tot_bits = b0;
                let rem1 = (p << tot_bits) & (LUT_LEN - 1);
                let e1 = self.k1_lut[rem1];
                if (e1 >> CNT_SH) != 0 && tot_bits + (e1 & 15) <= LUT_BITS {
                    let s1 = (e1 >> SYM1) & 0xff;
                    if s1 >= 2 {
                        tot_bits += e1 & 15;
                        let rem2 = (p << tot_bits) & (LUT_LEN - 1);
                        let e2 = self.k1_lut[rem2];
                        if (e2 >> CNT_SH) != 0 && tot_bits + (e2 & 15) <= LUT_BITS {
                            let s2 = (e2 >> SYM1) & 0xff;
                            if s2 >= 2 {
                                tot_bits += e2 & 15;
                                // Tag 3: 3 literals
                                self.lut[p] = (3u32 << CNT_SH)
                                    | (s2 << SYM3)
                                    | (s1 << SYM2)
                                    | (s0 << SYM1)
                                    | tot_bits;
                                continue;
                            }
                        }
                        // Tag 2: 2 literals
                        self.lut[p] = (2u32 << CNT_SH) | (s1 << SYM2) | (s0 << SYM1) | tot_bits;
                        continue;
                    }
                }
                // Tag 1: 1 literal (m=0, V=0, has_lit=1)
                self.lut[p] = V1_FAST | V1_HAS_LIT | (s0 << V1_LIT_SH) | b0;
            }
        }
    }
}

/// Handover buffer for V1: `tokens: Vec<u32>` where each token is `(zero_run << 8) | lit`.
/// `lit == 0` is a trailing zero-run before EOB; `lit == 1` encodes literal `sym == 256` (since
/// RUNA/RUNB are collapsed, literal values in `tokens` are `2..=255` and `1` for `256`!).
#[derive(Default)]
pub struct Rle2TokBuf {
    pub tokens: Vec<u32>,
    pub seq_to_unseq: [u8; 256],
    pub max_len: usize,
    pub crc: u32,
    pub orig_ptr: u32,
}

impl Rle2TokBuf {
    pub fn handover_bytes(&self) -> usize {
        self.tokens.len() * 4
    }
}

pub struct Rle2Scratch {
    pub sel_runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[HuffRle2; MAX_GROUPS]>,
    pub tok_chunk: Box<[u32; 256]>,
}

impl Default for Rle2Scratch {
    fn default() -> Self {
        Self {
            sel_runs: Box::new([(0, 0); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| HuffRle2::default())),
            tok_chunk: Box::new([0; 256]),
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_v1_bmi2(
    tables: &[HuffRle2; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    tok_chunk: &mut [u32; 256],
    out: &mut Rle2TokBuf,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut run_acc: u32 = 0;
    let mut run_shift: u32 = 0;
    let mut ck: usize = 0;

    macro_rules! flush_toks {
        () => {{
            if ck > 0 {
                out.tokens.extend_from_slice(&tok_chunk[..ck]);
                ck = 0;
            }
        }};
    }

    for &(g, n) in runs {
        let mut rem_grp = n as usize;
        let t = &tables[g as usize];
        let eob = t.cb.eob;
        while rem_grp > 0 {
            let need = rem_grp * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem_grp, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let mut rem_syms = take * GROUP;
            r.refill(data);

            // Fast branchless 4-step batch while rem_syms >= 44 (4 * max 11 syms/step)
            macro_rules! v1_step {
                ($refill:expr) => {{
                    let e = t.lut[r.peek_live(LUT_BITS) as usize];
                    if $refill {
                        r.refill(data);
                    }
                    if (e >> CNT_SH) != 0 {
                        r.skip_short_shl_low4(e);
                        let m = (e >> V1_M_SH) & 15;
                        let v = (e >> V1_V_SH) & 0x7ff;
                        let lit = (e >> V1_LIT_SH) & 0xff;
                        let has_lit = (e >> 29) & 1;
                        if run_shift + m > 21 {
                            return (Err(ErrorKind::RunTooLong), r);
                        }
                        let total_run = run_acc + (v << run_shift);
                        tok_chunk[ck] = (total_run << 8) | lit;
                        ck += has_lit as usize;
                        let keep_mask = (has_lit as u32).wrapping_sub(1); // 0xFFFF_FFFF if has_lit==0 else 0
                        run_acc = total_run & keep_mask;
                        run_shift = (run_shift + m) & keep_mask;
                        rem_syms -= (m + has_lit) as usize;
                    } else {
                        cold();
                        let (s_res, after) = t.cb.decode_entry_slow(e, r, data);
                        r = after;
                        let s = match s_res {
                            Ok(s) => s,
                            Err(err) => return (Err(err), r),
                        };
                        if s == eob {
                            if run_shift > 0 {
                                tok_chunk[ck] = run_acc << 8;
                                ck += 1;
                            }
                            flush_toks!();
                            return (Ok(()), r);
                        }
                        rem_syms -= 1;
                        if s <= 1 {
                            if run_shift >= 21 {
                                return (Err(ErrorKind::RunTooLong), r);
                            }
                            run_acc += (s as u32 + 1) << run_shift;
                            run_shift += 1;
                        } else {
                            let tok_lit = if s == 256 { 1u32 } else { s as u32 };
                            tok_chunk[ck] = (run_acc << 8) | tok_lit;
                            ck += 1;
                            run_acc = 0;
                            run_shift = 0;
                        }
                    }
                }};
            }

            while rem_syms >= 44 {
                if ck > 240 {
                    flush_toks!();
                }
                v1_step!(false);
                v1_step!(false);
                v1_step!(false);
                v1_step!(true);
            }
            while rem_syms >= 11 {
                if ck > 250 {
                    flush_toks!();
                }
                if r.live < LUT_BITS {
                    r.refill(data);
                }
                v1_step!(false);
            }
            // Tail: single-symbol via k1_lut
            while rem_syms > 0 {
                if ck > 250 {
                    flush_toks!();
                }
                let e = t.k1_lut[r.peek(data, LUT_BITS) as usize];
                let s = if (e >> CNT_SH) != 0 {
                    r.skip_short_shl_low4(e);
                    ((e >> SYM1) & 0xff) as u16
                } else {
                    let (s_res, after) = t.cb.decode_entry_slow(e, r, data);
                    r = after;
                    match s_res {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    }
                };
                if s == eob {
                    if run_shift > 0 {
                        tok_chunk[ck] = run_acc << 8;
                        ck += 1;
                    }
                    flush_toks!();
                    return (Ok(()), r);
                }
                rem_syms -= 1;
                if s <= 1 {
                    if run_shift >= 21 {
                        return (Err(ErrorKind::RunTooLong), r);
                    }
                    run_acc += (s as u32 + 1) << run_shift;
                    run_shift += 1;
                } else {
                    let tok_lit = if s == 256 { 1u32 } else { s as u32 };
                    tok_chunk[ck] = (run_acc << 8) | tok_lit;
                    ck += 1;
                    run_acc = 0;
                    run_shift = 0;
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem_grp -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

pub fn scan_block_v1(
    r: &mut Reg,
    data: &[u8],
    level: u32,
    sc: &mut Rle2Scratch,
    out: &mut Rle2TokBuf,
) -> Result<bool, ErrorKind> {
    let hdr = match read_block_header(r, data, level, &mut sc.sel_runs)? {
        HeaderOrEnd::End(_) => return Ok(false),
        HeaderOrEnd::Block(h) => h,
    };
    let build_multi = hdr.n_sel >= PAIR_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..hdr.n_groups {
        read_lengths(r, data, &mut lens[..hdr.alpha])?;
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&lens[..hdr.alpha], build_multi, false);
        }
    }
    out.tokens.clear();
    out.seq_to_unseq = hdr.seq_to_unseq;
    out.max_len = hdr.max_len;
    out.crc = hdr.crc;
    out.orig_ptr = hdr.orig_ptr;
    let (res, r_after) = unsafe {
        decode_v1_bmi2(
            &sc.tables,
            &sc.sel_runs[..hdr.n_runs],
            *r,
            data,
            &mut sc.tok_chunk,
            out,
        )
    };
    *r = r_after;
    res?;
    Ok(true)
}

/// Bitmap-free AVX2 `(f0, f1)` MTF consumer for V1 `Rle2TokBuf` (`(zero_run << 8) | lit`).
///
/// # Safety
/// Requires AVX2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn front_v1_avx2(b: &Rle2TokBuf, f: &mut RunsOut) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let max_len = b.max_len;
    let slack = max_len / CAP as usize + 2;
    f.runs.clear();
    f.runs.reserve(b.tokens.len() + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut total_n = 0usize;
    let mut open_c = s2u[0] as u64;
    let mut open_len = 0u32;

    macro_rules! close_open {
        () => {{
            if open_len > 0 {
                cnt[open_c as usize] += open_len;
                total_n += open_len as usize;
                if total_n > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                if open_len <= CAP {
                    unsafe {
                        *(out as *mut u8) = open_len as u8;
                        *(out as *mut u8).add(1) = open_c as u8;
                        out = out.add(1);
                    }
                } else {
                    let mut left = open_len;
                    while left > 0 {
                        let len = left.min(CAP);
                        unsafe {
                            *out = ((open_c << 8) | len as u64) as u16;
                            out = out.add(1);
                        }
                        left -= len;
                    }
                }
            }
        }};
    }

    for &tok in &b.tokens {
        let zrun = tok >> 8;
        let lit = tok & 0xff;
        open_len = open_len.saturating_add(zrun);
        if lit == 0 {
            // Trailing run before EOB
            break;
        }
        close_open!();
        let nn = if lit == 1 { 255usize } else { (lit - 1) as usize };
        let c = if nn < 32 {
            let st = unsafe { &*steps.add(nn) };
            let a = unsafe { _mm_load_si128(st.a.as_ptr() as *const __m128i) };
            let bb = unsafe { _mm_load_si128(st.b.as_ptr() as *const __m128i) };
            let cc = unsafe { _mm_load_si128(st.c.as_ptr() as *const __m128i) };
            let d = unsafe { _mm_load_si128(st.d.as_ptr() as *const __m128i) };
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
            let nf1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
            f0 = nf0;
            f1 = nf1;
            (_mm_cvtsi128_si32(f0) & 0xff) as u64
        } else {
            let v = unsafe { mtf_second(tail, nn - 32, f1, idx) };
            let nf1 = _mm_alignr_epi8::<15>(f1, f0);
            let nf0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            f0 = nf0;
            f1 = nf1;
            v as u64
        };
        open_c = c;
        open_len = 1;
    }
    close_open!();
    unsafe {
        f.runs.set_len(out.offset_from(out0) as usize);
    }
    f.counts = cnt;
    f.len = total_n;
    Ok(total_n)
}

// ================================================================================================
// Variant 2 (`v2_hybrid`): Dual-tag B=10 LUT (run+lit OR 2..3 lits) -> CompactRle2 byte stream
// ================================================================================================
//
// `CompactRle2` byte stream encoding:
// - `b >= 2`: literal symbol `b` (MTF index `b - 1`)
// - `0x00, r`: zero-run of length `r as u32` (`r in 1..=255`)
// - `0x01`: escape -> consume next entry from `extras: Vec<u32>` (`0` => literal `sym == 256`; `r >= 256` => zero-run of length `r`)

#[derive(Default)]
pub struct CompactRle2Buf {
    pub stream: Vec<u8>,
    pub extras: Vec<u32>,
    pub seq_to_unseq: [u8; 256],
    pub max_len: usize,
    pub crc: u32,
    pub orig_ptr: u32,
}

impl CompactRle2Buf {
    pub fn handover_bytes(&self) -> usize {
        self.stream.len() + self.extras.len() * 4
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_v2_bmi2(
    tables: &[HuffRle2; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    out: &mut CompactRle2Buf,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut run_acc: u32 = 0;
    let mut run_shift: u32 = 0;
    let mut buf = [0u8; 1048];
    let mut ck: usize = 0;

    macro_rules! flush_buf {
        () => {{
            if ck > 0 {
                out.stream.extend_from_slice(&buf[..ck]);
                ck = 0;
            }
        }};
    }

    macro_rules! emit_pending_run {
        () => {{
            if run_shift > 0 {
                if run_acc <= 255 {
                    buf[ck] = 0;
                    buf[ck + 1] = run_acc as u8;
                    ck += 2;
                } else {
                    buf[ck] = 1;
                    ck += 1;
                    out.extras.push(run_acc);
                }
                run_acc = 0;
                run_shift = 0;
            }
        }};
    }

    for &(g, n) in runs {
        let mut rem_grp = n as usize;
        let t = &tables[g as usize];
        let eob = t.cb.eob;
        while rem_grp > 0 {
            let need = rem_grp * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem_grp, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let mut rem_syms = take * GROUP;
            r.refill(data);

            macro_rules! v2_step {
                ($refill:expr) => {{
                    let e = t.lut[r.peek_live(LUT_BITS) as usize];
                    if $refill {
                        r.refill(data);
                    }
                    let tag = e >> CNT_SH;
                    if tag >= 2 {
                        // 2 or 3 consecutive literals! Flush any pending run first.
                        r.skip_short_shl_low4(e);
                        emit_pending_run!();
                        let idx = ck & 1023;
                        buf[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                        ck += tag as usize;
                        rem_syms -= tag as usize;
                    } else if tag == 1 {
                        r.skip_short_shl_low4(e);
                        let m = (e >> V1_M_SH) & 15;
                        let v = (e >> V1_V_SH) & 0x7ff;
                        let lit = (e >> V1_LIT_SH) & 0xff;
                        let has_lit = (e >> 29) & 1;
                        if run_shift + m > 21 {
                            return (Err(ErrorKind::RunTooLong), r);
                        }
                        run_acc += v << run_shift;
                        run_shift += m;
                        if has_lit != 0 {
                            emit_pending_run!();
                            buf[ck] = lit as u8;
                            ck += 1;
                        }
                        rem_syms -= (m + has_lit) as usize;
                    } else {
                        cold();
                        let (s_res, after) = t.cb.decode_entry_slow(e, r, data);
                        r = after;
                        let s = match s_res {
                            Ok(s) => s,
                            Err(err) => return (Err(err), r),
                        };
                        if s == eob {
                            emit_pending_run!();
                            flush_buf!();
                            return (Ok(()), r);
                        }
                        rem_syms -= 1;
                        if s <= 1 {
                            if run_shift >= 21 {
                                return (Err(ErrorKind::RunTooLong), r);
                            }
                            run_acc += (s as u32 + 1) << run_shift;
                            run_shift += 1;
                        } else {
                            emit_pending_run!();
                            if s == 256 {
                                buf[ck] = 1;
                                ck += 1;
                                out.extras.push(0);
                            } else {
                                buf[ck] = s as u8;
                                ck += 1;
                            }
                        }
                    }
                }};
            }

            while rem_syms >= 44 {
                if ck > 1000 {
                    flush_buf!();
                }
                v2_step!(false);
                v2_step!(false);
                v2_step!(false);
                v2_step!(true);
            }
            while rem_syms >= 11 {
                if ck > 1000 {
                    flush_buf!();
                }
                if r.live < LUT_BITS {
                    r.refill(data);
                }
                v2_step!(false);
            }
            while rem_syms > 0 {
                if ck > 1000 {
                    flush_buf!();
                }
                let e = t.k1_lut[r.peek(data, LUT_BITS) as usize];
                let s = if (e >> CNT_SH) != 0 {
                    r.skip_short_shl_low4(e);
                    ((e >> SYM1) & 0xff) as u16
                } else {
                    let (s_res, after) = t.cb.decode_entry_slow(e, r, data);
                    r = after;
                    match s_res {
                        Ok(s) => s,
                        Err(err) => return (Err(err), r),
                    }
                };
                if s == eob {
                    emit_pending_run!();
                    flush_buf!();
                    return (Ok(()), r);
                }
                rem_syms -= 1;
                if s <= 1 {
                    if run_shift >= 21 {
                        return (Err(ErrorKind::RunTooLong), r);
                    }
                    run_acc += (s as u32 + 1) << run_shift;
                    run_shift += 1;
                } else {
                    emit_pending_run!();
                    if s == 256 {
                        buf[ck] = 1;
                        ck += 1;
                        out.extras.push(0);
                    } else {
                        buf[ck] = s as u8;
                        ck += 1;
                    }
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem_grp -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

pub fn scan_block_v2(
    r: &mut Reg,
    data: &[u8],
    level: u32,
    sc: &mut Rle2Scratch,
    out: &mut CompactRle2Buf,
) -> Result<bool, ErrorKind> {
    let hdr = match read_block_header(r, data, level, &mut sc.sel_runs)? {
        HeaderOrEnd::End(_) => return Ok(false),
        HeaderOrEnd::Block(h) => h,
    };
    let build_multi = hdr.n_sel >= PAIR_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..hdr.n_groups {
        read_lengths(r, data, &mut lens[..hdr.alpha])?;
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&lens[..hdr.alpha], build_multi, true);
        }
    }
    out.stream.clear();
    out.extras.clear();
    out.seq_to_unseq = hdr.seq_to_unseq;
    out.max_len = hdr.max_len;
    out.crc = hdr.crc;
    out.orig_ptr = hdr.orig_ptr;
    let (res, r_after) = unsafe {
        decode_v2_bmi2(
            &sc.tables,
            &sc.sel_runs[..hdr.n_runs],
            *r,
            data,
            out,
        )
    };
    *r = r_after;
    res?;
    Ok(true)
}

/// Bitmap-free AVX2 `(f0, f1)` MTF consumer for V2 `CompactRle2Buf`.
///
/// # Safety
/// Requires AVX2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn front_v2_avx2(b: &CompactRle2Buf, f: &mut RunsOut) -> Result<usize, ErrorKind> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let s2u = &b.seq_to_unseq;
    let mut f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    unsafe {
        std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    }
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    let max_len = b.max_len;
    let slack = max_len / CAP as usize + 2;
    f.runs.clear();
    f.runs.reserve(b.stream.len() + slack + 2);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut total_n = 0usize;
    let mut open_c = s2u[0] as u64;
    let mut open_len = 0u32;
    let mut ex_idx = 0usize;
    let stream = &b.stream;
    let extras = &b.extras;

    macro_rules! close_open {
        () => {{
            if open_len > 0 {
                cnt[open_c as usize] += open_len;
                total_n += open_len as usize;
                if total_n > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                if open_len <= CAP {
                    unsafe {
                        *(out as *mut u8) = open_len as u8;
                        *(out as *mut u8).add(1) = open_c as u8;
                        out = out.add(1);
                    }
                } else {
                    let mut left = open_len;
                    while left > 0 {
                        let len = left.min(CAP);
                        unsafe {
                            *out = ((open_c << 8) | len as u64) as u16;
                            out = out.add(1);
                        }
                        left -= len;
                    }
                }
            }
        }};
    }

    let mut i = 0usize;
    while i < stream.len() {
        let sb = stream[i];
        i += 1;
        let nn = if sb >= 2 {
            (sb - 1) as usize
        } else if sb == 0 {
            let zrun = stream[i] as u32;
            i += 1;
            open_len = open_len.saturating_add(zrun);
            continue;
        } else {
            let ex = extras[ex_idx];
            ex_idx += 1;
            if ex != 0 {
                open_len = open_len.saturating_add(ex);
                continue;
            }
            255usize
        };
        close_open!();
        let c = if nn < 32 {
            let st = unsafe { &*steps.add(nn) };
            let a = unsafe { _mm_load_si128(st.a.as_ptr() as *const __m128i) };
            let bb = unsafe { _mm_load_si128(st.b.as_ptr() as *const __m128i) };
            let cc = unsafe { _mm_load_si128(st.c.as_ptr() as *const __m128i) };
            let d = unsafe { _mm_load_si128(st.d.as_ptr() as *const __m128i) };
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
            let nf1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
            f0 = nf0;
            f1 = nf1;
            (_mm_cvtsi128_si32(f0) & 0xff) as u64
        } else {
            let v = unsafe { mtf_second(tail, nn - 32, f1, idx) };
            let nf1 = _mm_alignr_epi8::<15>(f1, f0);
            let nf0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            f0 = nf0;
            f1 = nf1;
            v as u64
        };
        open_c = c;
        open_len = 1;
    }
    close_open!();
    unsafe {
        f.runs.set_len(out.offset_from(out0) as usize);
    }
    f.counts = cnt;
    f.len = total_n;
    Ok(total_n)
}

// ================================================================================================
// Variant 3 (`v3_fused`): Unmodified K=3 B=10 A3 + L1d-fused 1 KiB streaming chunk-MTF -> Runs
// ================================================================================================
//
// Zero `syms` buffer, zero heap `lit`/`one` bitmaps: every ~1000-byte L1d-hot `chunk` from
// `decode_run_k3_sink` is consumed in-place with stack `[u64; 18]` bitmaps and persistent
// `(f0, f1)` + `tail[224]` + `(open_c, open_len, carry_run, carry_shift)` state!

#[cfg(target_arch = "x86_64")]
#[repr(align(64))]
struct AlignedTail {
    data: [u8; 224],
}

#[cfg(target_arch = "x86_64")]
struct StreamMtfState<'a> {
    f0: std::arch::x86_64::__m128i,
    f1: std::arch::x86_64::__m128i,
    tail: AlignedTail,
    cnt: [u32; 256],
    open_c: u64,
    open_len: u32,
    carry_run: u32,
    carry_shift: u32,
    total_n: usize,
    max_len: usize,
    out_runs: &'a mut Vec<u16>,
}

#[cfg(target_arch = "x86_64")]
impl<'a> StreamMtfState<'a> {
    #[target_feature(enable = "avx2")]
    unsafe fn new(s2u: &[u8; 256], max_len: usize, out_runs: &'a mut Vec<u16>) -> Self {
        use std::arch::x86_64::*;
        let f0 = unsafe { _mm_loadu_si128(s2u.as_ptr() as *const __m128i) };
        let f1 = unsafe { _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i) };
        let mut tail = AlignedTail { data: [0; 224] };
        tail.data.copy_from_slice(&s2u[32..256]);
        out_runs.clear();
        StreamMtfState {
            f0,
            f1,
            tail,
            cnt: [0; 256],
            open_c: s2u[0] as u64,
            open_len: 0,
            carry_run: 0,
            carry_shift: 0,
            total_n: 0,
            max_len,
            out_runs,
        }
    }

    #[inline(always)]
    fn close_open(&mut self) -> Result<(), ErrorKind> {
        let len = self.open_len;
        if len > 0 {
            let c = self.open_c;
            self.cnt[c as usize] += len;
            self.total_n += len as usize;
            if self.total_n > self.max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            if len <= CAP {
                self.out_runs.push(((c << 8) | len as u64) as u16);
            } else {
                let mut left = len;
                while left > 0 {
                    let part = left.min(CAP);
                    self.out_runs.push(((c << 8) | part as u64) as u16);
                    left -= part;
                }
            }
            self.open_len = 0;
        }
        Ok(())
    }

    /// Consume one L1d-hot `chunk` (`<= 1042` bytes) with stack `[u64; 18]` bitmaps!
    ///
    /// # Safety
    /// Requires AVX2, BMI1, BMI2, LZCNT, POPCNT.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn flush_chunk(
        &mut self,
        chunk: &[u8],
        patches: &mut ChunkPatches,
    ) -> Result<(), ErrorKind> {
        use std::arch::x86_64::*;
        let m = chunk.len();
        if m == 0 {
            patches.len = 0;
            return Ok(());
        }
        // Stack-resident bitmaps: 18 * 8 = 144 bytes each (100% L1d!)
        let mut lit = [0u64; 19];
        let mut one = [0u64; 19];
        let sp = chunk.as_ptr();
        let v0 = _mm256_setzero_si256();
        let vfe = _mm256_set1_epi8(0xfeu8 as i8);
        let n64 = m >> 6;
        let mut wi = 0usize;
        while wi < n64 {
            let p0 = unsafe { sp.add(wi * 64) };
            let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
            let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
            let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x0, vfe), v0)) as u32;
            let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(x1, vfe), v0)) as u32;
            let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
            let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
            let run64 = (r0 as u64) | ((r1 as u64) << 32);
            let runa64 = (a0 as u64) | ((a1 as u64) << 32);
            lit[wi] = !run64;
            one[wi] = !runa64;
            wi += 1;
        }
        let rem = m - wi * 64;
        if rem > 0 {
            let mut l64 = 0u64;
            let mut o64 = 0u64;
            for t in 0..rem {
                let s = chunk[wi * 64 + t];
                o64 |= ((s != 0) as u64) << t;
                l64 |= ((s > 1) as u64) << t;
            }
            lit[wi] = l64;
            one[wi] = o64;
            wi += 1;
        }
        let last = wi - 1;
        let onep = one.as_ptr() as *const u8;

        // Reserve worst-case records for this chunk (at most `m` literals + long-run headroom)
        self.out_runs.reserve(m + 16);

        // Find first literal in this chunk
        let mut cur_w = 0usize;
        let mut w = lit[0];
        while w == 0 && cur_w < last {
            cur_w += 1;
            w = lit[cur_w];
        }
        if w == 0 {
            // Entire chunk is RUNA/RUNB! Extend carry_run/carry_shift.
            if self.carry_shift + (m as u32) > 21 {
                patches.len = 0;
                return Err(ErrorKind::RunTooLong);
            }
            let bits = unsafe { std::ptr::read_unaligned(onep as *const u64) } & ((1u64 << m) - 1);
            let add_val = bits + (1u64 << m) - 1;
            self.carry_run += (add_val as u32) << self.carry_shift;
            self.carry_shift += m as u32;
            patches.len = 0;
            return Ok(());
        }

        let first = cur_w * 64 + w.trailing_zeros() as usize;
        // Resolve any leading RUNA/RUNB + prior carry before `first`
        if first > 0 {
            if self.carry_shift + (first as u32) > 21 {
                patches.len = 0;
                return Err(ErrorKind::RunTooLong);
            }
            let bits =
                unsafe { std::ptr::read_unaligned(onep as *const u64) } & ((1u64 << first) - 1);
            let add_val = bits + (1u64 << first) - 1;
            self.carry_run += (add_val as u32) << self.carry_shift;
            self.carry_shift += first as u32;
        }
        if self.carry_shift > 0 {
            self.open_len = self.open_len.saturating_add(self.carry_run);
            self.carry_run = 0;
            self.carry_shift = 0;
        }

        // Fast inner loop over all literals in this 1 KiB chunk!
        let mut f0 = self.f0;
        let mut f1 = self.f1;
        let tail = self.tail.data.as_mut_ptr();
        let idx = _mm256_setr_epi8(
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        );
        let steps = STEPS.as_ptr();
        let mut p_idx = 0usize;
        let p_len = patches.len;

        // Close any open run from the previous chunk (or leading run of block)
        self.close_open()?;

        let mut q = first;
        w &= w - 1;
        loop {
            let next = if w != 0 {
                let nq = cur_w * 64 + w.trailing_zeros() as usize;
                w &= w - 1;
                nq
            } else {
                let mut nq = m;
                while cur_w < last {
                    cur_w += 1;
                    w = lit[cur_w];
                    if w != 0 {
                        nq = cur_w * 64 + w.trailing_zeros() as usize;
                        w &= w - 1;
                        break;
                    }
                }
                nq
            };

            let mut sym = unsafe { *sp.add(q) } as usize;
            if p_len > 0 && p_idx < p_len && patches.pos[p_idx] as usize == q {
                sym = 256;
                p_idx += 1;
            }
            let nn = sym - 1;
            let c = if nn < 32 {
                let st = unsafe { &*steps.add(nn) };
                let a = unsafe { _mm_load_si128(st.a.as_ptr() as *const __m128i) };
                let bb = unsafe { _mm_load_si128(st.b.as_ptr() as *const __m128i) };
                let cc = unsafe { _mm_load_si128(st.c.as_ptr() as *const __m128i) };
                let d = unsafe { _mm_load_si128(st.d.as_ptr() as *const __m128i) };
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
                let nf1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
                f1 = nf1;
                (_mm_cvtsi128_si32(f0) & 0xff) as u64
            } else {
                let v = unsafe { mtf_second(tail, nn - 32, f1, idx) };
                let nf1 = _mm_alignr_epi8::<15>(f1, f0);
                let nf0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
                f0 = nf0;
                f1 = nf1;
                v as u64
            };

            if next == m {
                // Last literal in this chunk! Keep it open so any RUNA/RUNB in the next chunk can extend it.
                let rlen = m - q - 1;
                self.open_c = c;
                self.open_len = 1;
                if rlen > 0 {
                    if rlen > 21 {
                        patches.len = 0;
                        return Err(ErrorKind::RunTooLong);
                    }
                    let from = q + 1;
                    let raw =
                        unsafe { std::ptr::read_unaligned(onep.add(from >> 3) as *const u64) };
                    let bits = (raw >> (from & 7)) & ((1u64 << rlen) - 1);
                    self.carry_run = (bits + (1u64 << rlen) - 1) as u32;
                    self.carry_shift = rlen as u32;
                }
                break;
            }

            // Interior literal with complete run ending before `next`!
            let span = next - q;
            let total = if span == 1 {
                1u32
            } else {
                let rlen = span - 1;
                if rlen > 21 {
                    patches.len = 0;
                    return Err(ErrorKind::RunTooLong);
                }
                let from = q + 1;
                let raw = unsafe { std::ptr::read_unaligned(onep.add(from >> 3) as *const u64) };
                let bits = (raw >> (from & 7)) & ((1u64 << rlen) - 1);
                (bits + (1u64 << rlen)) as u32
            };
            self.cnt[c as usize] += total;
            self.total_n += total as usize;
            if self.total_n > self.max_len {
                patches.len = 0;
                return Err(ErrorKind::BlockTooLong);
            }
            if total <= CAP {
                self.out_runs.push(((c << 8) | total as u64) as u16);
            } else {
                let mut left = total;
                while left > 0 {
                    let part = left.min(CAP);
                    self.out_runs.push(((c << 8) | part as u64) as u16);
                    left -= part;
                }
            }
            q = next;
        }

        self.f0 = f0;
        self.f1 = f1;
        patches.len = 0;
        Ok(())
    }

    fn finish(mut self, out_counts: &mut [u32; 256]) -> Result<usize, ErrorKind> {
        if self.carry_shift > 0 {
            self.open_len = self.open_len.saturating_add(self.carry_run);
            self.carry_run = 0;
            self.carry_shift = 0;
        }
        self.close_open()?;
        *out_counts = self.cnt;
        Ok(self.total_n)
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_v3_fused_bmi2(
    tables: &[HuffK3; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut ChunkPatches,
    s2u: &[u8; 256],
    max_len: usize,
    out: &mut RunsOut,
) -> (Result<usize, ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    let mut st = unsafe { StreamMtfState::new(s2u, max_len, &mut out.runs) };
    let mut flusher = |c: &[u8], p: &mut ChunkPatches| -> Result<(), ErrorKind> {
        unsafe { st.flush_chunk(c, p) }
    };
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
            match decode_run_k3_sink(
                t,
                &mut r,
                data,
                chunk,
                patches,
                &mut ck,
                take * GROUP,
                &mut flusher,
            ) {
                Ok(true) => {
                    let res = st.finish(&mut out.counts);
                    if let Ok(n_rows) = res {
                        out.len = n_rows;
                    }
                    return (res, r);
                }
                Ok(false) => {}
                Err(e) => return (Err(e), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

/// Full paid `A2 + A3 + M` for V3 (`v3_fused`): streams directly from compressed bits -> `RunsOut`!
pub fn decode_block_v3_fused(
    r: &mut Reg,
    data: &[u8],
    level: u32,
    sc: &mut K3Scratch,
    out: &mut RunsOut,
) -> Result<bool, ErrorKind> {
    let hdr = match read_block_header(r, data, level, &mut sc.sel_runs)? {
        HeaderOrEnd::End(_) => return Ok(false),
        HeaderOrEnd::Block(h) => h,
    };
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..hdr.n_groups {
        read_lengths(r, data, &mut lens[..hdr.alpha])?;
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&lens[..hdr.alpha], build_pairs, build_triples);
        }
    }
    let (res, r_after) = unsafe {
        decode_v3_fused_bmi2(
            &sc.tables,
            &sc.sel_runs[..hdr.n_runs],
            *r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &hdr.seq_to_unseq,
            hdr.max_len,
            out,
        )
    };
    *r = r_after;
    res?;
    Ok(true)
}
