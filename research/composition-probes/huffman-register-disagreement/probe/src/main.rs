//! Research probe (6a): Settling the Multi-Block Register-Only Huffman Disagreement.
//!
//! Compares on the exact same real bzip2 blocks, same harness, default & JCC-32B builds:
//! - `shipped_scanner`: mibz2::stream::Scanner (A2 tables + A3 K=3 LUT10 + framing)
//! - `neon_8lane_reg`: Steelmanned 8-lane canonical SIMD on 8 real distinct blocks
//!   (len<=8, 2-YMM 64-bit bitbuf, amortized refill, branchless andnot + tzcnt escape, cached L1 perm_ptr)
//! - `carbon_16lane_word`: Steelmanned 16-lane word-planar canonical SIMD on 16 real distinct blocks
//!   (len<=11, 16 scalar refills, 11 threshold sweeps, cached L1 perm_ptr)
//! - `opt_16lane_reg`: Steelmanned 16-lane canonical SIMD on 16 real distinct blocks
//!   (len<=8, 4-YMM 64-bit bitbuf, amortized refill, mulhi shift, branchless andnot + tzcnt escape, cached L1 perm_ptr)
//! - `diag_sametable_vpshufb8` / `diag_sametable_vpshufb16`: Diagnostic upper-bound floor with
//!   register-only `vpshufb` perm[0..32] (0 memory lookups; valid ONLY when all lanes share one table,
//!   isolating why Neon's 8-lane draft reached ~1.3 ns/sym vs real multi-block decoding).
//!
//! Usage:
//!   cargo run --release -- FILE.bz2 [REPEATS]

use mibz2::stream::{Event, Scanner, SliceSource};
use std::arch::x86_64::*;
use std::hint::black_box;
use std::time::Instant;

const GROUP: usize = 50;
const MAX_SEL: usize = 18_002;
const PAD: usize = 128;

#[derive(Clone)]
struct CanonTable {
    first_code: [u32; 21],
    end_code: [u32; 21],
    base_off: [u16; 21],
    thresh_bias: [i16; 12],
    delta_step8: [i16; 9],
    delta_step11: [i16; 12],
    perm: [u16; 258],
    perm_u8: [u8; 32],
    perm_u8_hi_mask: u32,
}

#[derive(Clone)]
struct BlockMeta {
    data_bit: u64,
    eob: u16,
    sel: Vec<u8>,
    tables: Vec<CanonTable>,
    sym_count: usize,
}

struct Br<'a> {
    d: &'a [u8],
    pos: u64,
    bit_len: u64,
}

impl<'a> Br<'a> {
    #[inline]
    fn bit(&mut self) -> Result<u32, &'static str> {
        if self.pos >= self.bit_len {
            return Err("truncated header");
        }
        let b = (self.d[(self.pos >> 3) as usize] >> (7 - (self.pos & 7))) & 1;
        self.pos += 1;
        Ok(b as u32)
    }

    #[inline]
    fn bits(&mut self, n: u32) -> Result<u32, &'static str> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Ok(v)
    }
}

fn build_canon_table(lens: &[u8], alpha: usize) -> Result<CanonTable, &'static str> {
    let mut counts = [0u16; 21];
    for &l in &lens[..alpha] {
        if l == 0 || l > 20 {
            return Err("invalid huffman code length");
        }
        counts[l as usize] += 1;
    }

    let mut first_code = [0u32; 21];
    let mut end_code = [0u32; 21];
    let mut base_off = [0u16; 21];
    let mut code = 0u32;
    let mut off = 0u16;
    for l in 1..=20 {
        first_code[l] = code;
        base_off[l] = off;
        let c = counts[l] as u32;
        code += c;
        if code > (1u32 << l) {
            return Err("oversubscribed huffman tree");
        }
        end_code[l] = code;
        off += counts[l];
        code <<= 1;
    }

    let mut perm = [0u16; 258];
    let mut next_off = base_off;
    for s in 0..alpha {
        let l = lens[s] as usize;
        let idx = next_off[l] as usize;
        perm[idx] = s as u16;
        next_off[l] += 1;
    }

    let mut thresh_bias = [0i16; 12];
    let mut delta = [0i16; 12];
    for l in 1..=11 {
        let sh = 16 - l;
        let t = (end_code[l] << sh).min(65535) as u16;
        thresh_bias[l] = (t ^ 0x8000) as i16;
        delta[l] = (first_code[l] as i32 - base_off[l] as i32) as i16;
    }

    let mut delta_step8 = [0i16; 9];
    delta_step8[8] = delta[8];
    for l in (1..=7).rev() {
        delta_step8[l] = delta[l].wrapping_sub(delta[l + 1]);
    }

    let mut delta_step11 = [0i16; 12];
    delta_step11[11] = delta[11];
    for l in (1..=10).rev() {
        delta_step11[l] = delta[l].wrapping_sub(delta[l + 1]);
    }

    let mut perm_u8 = [0u8; 32];
    let mut perm_u8_hi_mask = 0u32;
    for i in 0..32 {
        if perm[i] < 256 {
            perm_u8[i] = perm[i] as u8;
        } else {
            perm_u8[i] = 0;
            perm_u8_hi_mask |= 1u32 << i;
        }
    }

    Ok(CanonTable {
        first_code,
        end_code,
        base_off,
        thresh_bias,
        delta_step8,
        delta_step11,
        perm,
        perm_u8,
        perm_u8_hi_mask,
    })
}

fn parse_block_header(d: &[u8], bit: u64, bit_len: u64) -> Result<BlockMeta, &'static str> {
    let mut r = Br { d, pos: bit, bit_len };
    let m = ((r.bits(24)? as u64) << 24) | (r.bits(24)? as u64);
    if m != 0x3141_5926_5359 {
        return Err("bad block magic");
    }
    r.bits(32)?;
    if r.bit()? != 0 {
        return Err("randomised block unsupported");
    }
    r.bits(24)?;
    let in16 = r.bits(16)?;
    let mut n = 0usize;
    for i in 0..16 {
        if in16 & (0x8000 >> i) != 0 {
            n += r.bits(16)?.count_ones() as usize;
        }
    }
    let alpha = n + 2;
    if alpha < 3 || alpha > 258 {
        return Err("bad alpha");
    }
    let ng = r.bits(3)? as usize;
    if !(2..=6).contains(&ng) {
        return Err("bad n_groups");
    }
    let ns = r.bits(15)? as usize;
    if ns == 0 {
        return Err("zero selectors");
    }
    let mut mtf: Vec<u8> = (0..ng as u8).collect();
    let mut sel = Vec::with_capacity(ns.min(MAX_SEL));
    for i in 0..ns {
        let mut j = 0usize;
        while r.bit()? == 1 {
            j += 1;
            if j >= ng {
                return Err("bad selector mtf");
            }
        }
        let v = mtf.remove(j);
        mtf.insert(0, v);
        if i < MAX_SEL {
            sel.push(v);
        }
    }
    let mut tables = Vec::with_capacity(ng);
    let mut lens = [0u8; 258];
    for _ in 0..ng {
        let mut c = r.bits(5)? as i32;
        for s in 0..alpha {
            while r.bit()? == 1 {
                if r.bit()? == 0 {
                    c += 1;
                } else {
                    c -= 1;
                }
                if !(1..=20).contains(&c) {
                    return Err("code length out of range");
                }
            }
            lens[s] = c as u8;
        }
        tables.push(build_canon_table(&lens, alpha)?);
    }

    Ok(BlockMeta {
        data_bit: r.pos,
        eob: (alpha - 1) as u16,
        sel,
        tables,
        sym_count: 0,
    })
}

#[inline(always)]
unsafe fn be64_unchecked(d: *const u8, i: usize) -> u64 {
    let raw = (d.add(i) as *const u64).read_unaligned();
    u64::from_be(raw)
}

#[inline(always)]
unsafe fn refill_one(d: *const u8, bytep: &mut usize, buf: &mut u64, live: &mut u32) {
    let raw = be64_unchecked(d, *bytep);
    *buf |= raw >> *live;
    let k = (63 - *live) >> 3;
    *bytep += k as usize;
    *live += k * 8;
}

#[inline(always)]
unsafe fn decode_escape_scalar(
    d: *const u8,
    tbl: &CanonTable,
    bytep: &mut usize,
    buf: &mut u64,
    live: &mut u32,
) -> Result<(u16, u32), &'static str> {
    if *live < 20 {
        refill_one(d, bytep, buf, live);
    }
    let peek20 = (*buf >> 44) as u32;
    for l in 1..=20usize {
        let code = peek20 >> (20 - l);
        if code < tbl.end_code[l] {
            let idx = (tbl.base_off[l] as u32 + code - tbl.first_code[l]) as usize;
            let sym = *tbl.perm.get_unchecked(idx);
            *buf <<= l;
            *live = live.checked_sub(l as u32).ok_or("bit underflow")?;
            return Ok((sym, l as u32));
        }
    }
    Err("invalid huffman code")
}

fn run_shipped_ground_truth(raw: &[u8]) -> (Vec<u64>, Vec<Vec<u16>>, usize) {
    let mut sc = Scanner::new(SliceSource(raw));
    let mut starts = Vec::new();
    let mut all_syms = Vec::new();
    let mut total = 0usize;
    loop {
        match sc.next(Vec::new()).expect("shipped scanner failed") {
            Event::Block { bit, symbols, .. } => {
                starts.push(bit);
                total += symbols.syms.len();
                all_syms.push(symbols.syms);
            }
            Event::Done => break,
        }
    }
    (starts, all_syms, total)
}

fn bench_shipped(raw: &[u8]) -> usize {
    let mut sc = Scanner::new(SliceSource(raw));
    let mut total = 0usize;
    let mut buf = Vec::new();
    loop {
        match sc.next(buf).unwrap() {
            Event::Block { symbols, .. } => {
                total += symbols.syms.len();
                black_box(&symbols.syms);
                buf = symbols.syms;
                buf.clear();
            }
            Event::Done => break,
        }
    }
    total
}

struct Stats {
    total_syms: usize,
    escapes: usize,
    refills: usize,
}

// ============================================================================
// ARM 1: Steelmanned Neon 8-lane register-only canonical SIMD (8 distinct blocks)
// ============================================================================
#[target_feature(enable = "avx2")]
unsafe fn decode_neon_8lane_real(
    d: &[u8],
    blocks: &[BlockMeta],
    out_bufs: &mut [Vec<u16>],
) -> Result<Stats, &'static str> {
    let dp = d.as_ptr();
    let mut total_syms = 0usize;
    let mut escapes = 0usize;
    let mut refills = 0usize;
    let nblocks = blocks.len();
    let mut next_blk = 0usize;

    let mut dummy_out = [0u16; 64];
    let dummy_tbl = &blocks[0].tables[0];

    let mut active_mask: u32 = 0;
    let mut blk_idx = [0usize; 8];
    let mut bytep = [0usize; 8];
    let mut buf = [0u64; 8];
    let mut live = [64i16; 8];
    let mut group_idx = [0usize; 8];
    let mut group_rem = [GROUP; 8];
    let mut cur_tbl_idx = [0usize; 8];
    let mut eob = [0xFFFFu16; 8];
    let mut perm_ptr = [dummy_tbl.perm.as_ptr(); 8];
    let mut tbl_ptr = [dummy_tbl as *const CanonTable; 8];
    let mut out_ptr = [dummy_out.as_mut_ptr(); 8];
    let mut out_len = [0usize; 8];

    let mut thresh = [[0i16; 8]; 9];
    let mut dstep = [[0i16; 8]; 9];

    let load_lane_tbl = |lane: usize,
                         bidx: usize,
                         tidx: usize,
                         thresh: &mut [[i16; 8]; 9],
                         dstep: &mut [[i16; 8]; 9],
                         perm_ptr: &mut [*const u16; 8],
                         tbl_ptr: &mut [*const CanonTable; 8]| {
        let t = &blocks[bidx].tables[tidx];
        perm_ptr[lane] = t.perm.as_ptr();
        tbl_ptr[lane] = t as *const CanonTable;
        for l in 1..=8 {
            thresh[l][lane] = t.thresh_bias[l];
            dstep[l][lane] = t.delta_step8[l];
        }
    };

    macro_rules! init_lane {
        ($lane:expr, $bidx:expr) => {{
            let lane = $lane;
            let bidx = $bidx;
            let b = &blocks[bidx];
            active_mask |= 1 << lane;
            blk_idx[lane] = bidx;
            bytep[lane] = (b.data_bit >> 3) as usize;
            buf[lane] = 0;
            let mut lv = 0u32;
            refill_one(dp, &mut bytep[lane], &mut buf[lane], &mut lv);
            let s0 = (b.data_bit & 7) as u32;
            buf[lane] <<= s0;
            live[lane] = (lv - s0) as i16;
            group_idx[lane] = 0;
            group_rem[lane] = GROUP;
            cur_tbl_idx[lane] = b.sel[0] as usize;
            eob[lane] = b.eob;
            out_bufs[bidx].clear();
            out_bufs[bidx].reserve(b.sym_count);
            out_ptr[lane] = out_bufs[bidx].as_mut_ptr();
            out_len[lane] = 0;
            load_lane_tbl(lane, bidx, cur_tbl_idx[lane], &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
        }};
    }

    for lane in 0..8 {
        if next_blk < nblocks {
            init_lane!(lane, next_blk);
            next_blk += 1;
        }
    }

    let mul_lo_lut = _mm_setr_epi8(0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0);
    let mul_hi_lut = _mm_setr_epi8(0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0);
    let sign_flip = _mm_set1_epi16(-32768i16);
    let nine = _mm_set1_epi16(9);
    let eight = _mm_set1_epi16(8);
    let thirty_one = _mm_set1_epi16(31);
    let sixteen = _mm_set1_epi16(16);

    let mut live_v = _mm_loadu_si128(live.as_ptr() as *const __m128i);
    let mut b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
    let mut b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);

    while active_mask != 0 {
        // Vectorized refill check: any lane live < 16?
        let need_r = _mm_movemask_epi8(_mm_cmpgt_epi16(sixteen, live_v));
        if need_r != 0 {
            refills += 1;
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm_storeu_si128(live.as_mut_ptr() as *mut __m128i, live_v);
            for i in 0..8 {
                if (active_mask & (1 << i)) != 0 && live[i] < 48 {
                    let mut lv = live[i] as u32;
                    refill_one(dp, &mut bytep[i], &mut buf[i], &mut lv);
                    live[i] = lv as i16;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            live_v = _mm_loadu_si128(live.as_ptr() as *const __m128i);
        }

        // Extract top 16 bits of 8 x u64 in registers!
        let p0 = _mm256_srli_epi64(b0, 48);
        let p1 = _mm256_srli_epi64(b1, 48);
        // Pack 4 x u64 (in low 16 bits of each 64-bit lane) -> 8 x u16 in one XMM
        let p0_lo = _mm256_castsi256_si128(p0);
        let p0_hi = _mm256_extracti128_si256(p0, 1);
        let p1_lo = _mm256_castsi256_si128(p1);
        let p1_hi = _mm256_extracti128_si256(p1, 1);
        let shuf = _mm_setr_epi8(0, 1, 8, 9, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1);
        let q0 = _mm_unpacklo_epi32(_mm_shuffle_epi8(p0_lo, shuf), _mm_shuffle_epi8(p0_hi, shuf));
        let q1 = _mm_unpacklo_epi32(_mm_shuffle_epi8(p1_lo, shuf), _mm_shuffle_epi8(p1_hi, shuf));
        let peek_u16 = _mm_unpacklo_epi64(q0, q1);
        let peek_bias = _mm_xor_si128(peek_u16, sign_flip);

        // 8 canonical threshold sweeps + delta in registers
        let mut len_v = nine;
        let mut delta_v = _mm_setzero_si128();
        for l in 1..=8 {
            let t = _mm_loadu_si128(thresh[l].as_ptr() as *const __m128i);
            let ds = _mm_loadu_si128(dstep[l].as_ptr() as *const __m128i);
            let m = _mm_cmpgt_epi16(t, peek_bias);
            len_v = _mm_add_epi16(len_v, m);
            delta_v = _mm_add_epi16(delta_v, _mm_and_si128(m, ds));
        }

        let m_lo = _mm_shuffle_epi8(mul_lo_lut, len_v);
        let m_hi = _mm_shuffle_epi8(mul_hi_lut, len_v);
        let mul = _mm_or_si128(m_lo, _mm_slli_epi16(m_hi, 8));
        let code_v = _mm_mulhi_epu16(peek_u16, mul);
        let pidx_v = _mm_sub_epi16(code_v, delta_v);

        let esc_v = _mm_or_si128(
            _mm_cmpgt_epi16(len_v, eight),
            _mm_cmpgt_epi16(pidx_v, thirty_one),
        );
        let esc_bits = _mm_movemask_epi8(esc_v) as u32;

        // Branchless zeroing of escaping lanes so fast path runs unconditionally!
        let safe_len_v = _mm_andnot_si128(esc_v, len_v);
        let safe_pidx_v = _mm_andnot_si128(esc_v, pidx_v);

        // Advance all 8 bit-buffers in registers
        let l0 = _mm256_cvtepu16_epi64(safe_len_v);
        let l1 = _mm256_cvtepu16_epi64(_mm_srli_si128(safe_len_v, 8));
        b0 = _mm256_sllv_epi64(b0, l0);
        b1 = _mm256_sllv_epi64(b1, l1);
        live_v = _mm_sub_epi16(live_v, safe_len_v);

        let mut pidx_arr = [0u16; 8];
        _mm_storeu_si128(pidx_arr.as_mut_ptr() as *mut __m128i, safe_pidx_v);

        // 8 L1-hot perm lookups
        let mut syms = [
            *perm_ptr[0].add(pidx_arr[0] as usize),
            *perm_ptr[1].add(pidx_arr[1] as usize),
            *perm_ptr[2].add(pidx_arr[2] as usize),
            *perm_ptr[3].add(pidx_arr[3] as usize),
            *perm_ptr[4].add(pidx_arr[4] as usize),
            *perm_ptr[5].add(pidx_arr[5] as usize),
            *perm_ptr[6].add(pidx_arr[6] as usize),
            *perm_ptr[7].add(pidx_arr[7] as usize),
        ];

        // Fix ONLY escaping lanes (1.9% per lane)
        if esc_bits != 0 {
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm_storeu_si128(live.as_mut_ptr() as *mut __m128i, live_v);
            let mut em = esc_bits & 0x5555;
            while em != 0 {
                let i = (em.trailing_zeros() >> 1) as usize;
                em &= em - 1;
                if (active_mask & (1 << i)) != 0 {
                    escapes += 1;
                    let mut lv = live[i] as u32;
                    let (s, _) = decode_escape_scalar(dp, &*tbl_ptr[i], &mut bytep[i], &mut buf[i], &mut lv)?;
                    live[i] = lv as i16;
                    syms[i] = s;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            live_v = _mm_loadu_si128(live.as_ptr() as *const __m128i);
        }

        // Write 8 symbols via raw pointers + check EOB via SIMD
        for i in 0..8 {
            *out_ptr[i].add(out_len[i]) = syms[i];
            out_len[i] += ((active_mask >> i) & 1) as usize;
        }
        total_syms += active_mask.count_ones() as usize;

        // Check EOB across all 8 lanes in 1 instruction
        let sym_v = _mm_loadu_si128(syms.as_ptr() as *const __m128i);
        let eob_v = _mm_loadu_si128(eob.as_ptr() as *const __m128i);
        let eob_hit = _mm_movemask_epi8(_mm_cmpeq_epi16(sym_v, eob_v)) as u32;
        if eob_hit != 0 {
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm_storeu_si128(live.as_mut_ptr() as *mut __m128i, live_v);
            let mut hm = eob_hit & 0x5555;
            while hm != 0 {
                let i = (hm.trailing_zeros() >> 1) as usize;
                hm &= hm - 1;
                if (active_mask & (1 << i)) != 0 {
                    out_bufs[blk_idx[i]].set_len(out_len[i]);
                    if next_blk < nblocks {
                        init_lane!(i, next_blk);
                        next_blk += 1;
                    } else {
                        active_mask &= !(1 << i);
                        eob[i] = 0xFFFF;
                        live[i] = 64;
                        out_ptr[i] = dummy_out.as_mut_ptr();
                        out_len[i] = 0;
                    }
                    // Reset group_rem+1 so the decrement below leaves it at GROUP
                    group_rem[i] = GROUP + 1;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            live_v = _mm_loadu_si128(live.as_ptr() as *const __m128i);
        }

        // Decrement group_rem (only triggers 1 in 50 steps per lane)
        for i in 0..8 {
            if (active_mask & (1 << i)) != 0 {
                group_rem[i] -= 1;
                if group_rem[i] == 0 {
                    group_idx[i] += 1;
                    let b = &blocks[blk_idx[i]];
                    if group_idx[i] >= b.sel.len() {
                        return Err("selector overflow");
                    }
                    group_rem[i] = GROUP;
                    let nt = b.sel[group_idx[i]] as usize;
                    if nt != cur_tbl_idx[i] {
                        cur_tbl_idx[i] = nt;
                        load_lane_tbl(i, blk_idx[i], nt, &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
                    }
                }
            }
        }
    }

    Ok(Stats { total_syms, escapes, refills })
}

// ============================================================================
// ARM 2: Steelmanned Carbon 16-block word-planar AVX2 canonical-threshold (11 sweeps)
// ============================================================================
#[target_feature(enable = "avx2")]
unsafe fn decode_carbon_16lane_word(
    d: &[u8],
    blocks: &[BlockMeta],
    out_bufs: &mut [Vec<u16>],
) -> Result<Stats, &'static str> {
    let dp = d.as_ptr();
    let mut total_syms = 0usize;
    let mut escapes = 0usize;
    let mut refills = 0usize;
    let nblocks = blocks.len();
    let mut next_blk = 0usize;

    let mut dummy_out = [0u16; 64];
    let dummy_tbl = &blocks[0].tables[0];

    let mut active_mask: u32 = 0;
    let mut blk_idx = [0usize; 16];
    let mut bytep = [0usize; 16];
    let mut buf = [0u64; 16];
    let mut live = [64u32; 16];
    let mut group_idx = [0usize; 16];
    let mut group_rem = [GROUP; 16];
    let mut cur_tbl_idx = [0usize; 16];
    let mut eob = [0xFFFFu16; 16];
    let mut perm_ptr = [dummy_tbl.perm.as_ptr(); 16];
    let mut tbl_ptr = [dummy_tbl as *const CanonTable; 16];
    let mut out_ptr = [dummy_out.as_mut_ptr(); 16];
    let mut out_len = [0usize; 16];

    let mut thresh = [[0i16; 16]; 12];
    let mut dstep = [[0i16; 16]; 12];

    let load_lane_tbl = |lane: usize,
                         bidx: usize,
                         tidx: usize,
                         thresh: &mut [[i16; 16]; 12],
                         dstep: &mut [[i16; 16]; 12],
                         perm_ptr: &mut [*const u16; 16],
                         tbl_ptr: &mut [*const CanonTable; 16]| {
        let t = &blocks[bidx].tables[tidx];
        perm_ptr[lane] = t.perm.as_ptr();
        tbl_ptr[lane] = t as *const CanonTable;
        for l in 1..=11 {
            thresh[l][lane] = t.thresh_bias[l];
            dstep[l][lane] = t.delta_step11[l];
        }
    };

    macro_rules! init_lane {
        ($lane:expr, $bidx:expr) => {{
            let lane = $lane;
            let bidx = $bidx;
            let b = &blocks[bidx];
            active_mask |= 1 << lane;
            blk_idx[lane] = bidx;
            bytep[lane] = (b.data_bit >> 3) as usize;
            buf[lane] = 0;
            live[lane] = 0;
            refill_one(dp, &mut bytep[lane], &mut buf[lane], &mut live[lane]);
            let s0 = (b.data_bit & 7) as u32;
            buf[lane] <<= s0;
            live[lane] -= s0;
            group_idx[lane] = 0;
            group_rem[lane] = GROUP;
            cur_tbl_idx[lane] = b.sel[0] as usize;
            eob[lane] = b.eob;
            out_bufs[bidx].clear();
            out_bufs[bidx].reserve(b.sym_count);
            out_ptr[lane] = out_bufs[bidx].as_mut_ptr();
            out_len[lane] = 0;
            load_lane_tbl(lane, bidx, cur_tbl_idx[lane], &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
        }};
    }

    for lane in 0..16 {
        if next_blk < nblocks {
            init_lane!(lane, next_blk);
            next_blk += 1;
        }
    }

    let sign_flip = _mm256_set1_epi16(-32768i16);
    let twelve = _mm256_set1_epi16(12);

    while active_mask != 0 {
        // Carbon: 16 scalar refills + peek pack
        let mut peek_arr = [0u16; 16];
        for i in 0..16 {
            if live[i] < 16 {
                refill_one(dp, &mut bytep[i], &mut buf[i], &mut live[i]);
                refills += 1;
            }
            peek_arr[i] = (buf[i] >> 48) as u16;
        }

        let peek_u16 = _mm256_loadu_si256(peek_arr.as_ptr() as *const __m256i);
        let peek_bias = _mm256_xor_si256(peek_u16, sign_flip);

        // 11 canonical threshold sweeps
        let mut len_v = twelve;
        let mut delta_v = _mm256_setzero_si256();
        for l in 1..=11 {
            let t = _mm256_loadu_si256(thresh[l].as_ptr() as *const __m256i);
            let ds = _mm256_loadu_si256(dstep[l].as_ptr() as *const __m256i);
            let m = _mm256_cmpgt_epi16(t, peek_bias);
            len_v = _mm256_add_epi16(len_v, m);
            delta_v = _mm256_add_epi16(delta_v, _mm256_and_si256(m, ds));
        }

        let mut lens_arr = [0i16; 16];
        let mut delta_arr = [0i16; 16];
        _mm256_storeu_si256(lens_arr.as_mut_ptr() as *mut __m256i, len_v);
        _mm256_storeu_si256(delta_arr.as_mut_ptr() as *mut __m256i, delta_v);

        let mut syms = [0u16; 16];
        for i in 0..16 {
            let l = lens_arr[i] as u32;
            if l <= 11 {
                let code = (peek_arr[i] >> (16 - l)) as i32;
                let idx = (code - delta_arr[i] as i32) as usize;
                buf[i] <<= l;
                live[i] -= l;
                syms[i] = *perm_ptr[i].add(idx);
            } else if (active_mask & (1 << i)) != 0 {
                escapes += 1;
                let (s, _) = decode_escape_scalar(dp, &*tbl_ptr[i], &mut bytep[i], &mut buf[i], &mut live[i])?;
                syms[i] = s;
            }
            *out_ptr[i].add(out_len[i]) = syms[i];
            out_len[i] += ((active_mask >> i) & 1) as usize;
        }
        total_syms += active_mask.count_ones() as usize;

        let sym_v = _mm256_loadu_si256(syms.as_ptr() as *const __m256i);
        let eob_v = _mm256_loadu_si256(eob.as_ptr() as *const __m256i);
        let eob_hit = _mm256_movemask_epi8(_mm256_cmpeq_epi16(sym_v, eob_v)) as u32;
        if eob_hit != 0 {
            let mut hm = eob_hit & 0x5555_5555;
            while hm != 0 {
                let i = (hm.trailing_zeros() >> 1) as usize;
                hm &= hm - 1;
                if (active_mask & (1 << i)) != 0 {
                    out_bufs[blk_idx[i]].set_len(out_len[i]);
                    if next_blk < nblocks {
                        init_lane!(i, next_blk);
                        next_blk += 1;
                    } else {
                        active_mask &= !(1 << i);
                        eob[i] = 0xFFFF;
                        live[i] = 64;
                        out_ptr[i] = dummy_out.as_mut_ptr();
                        out_len[i] = 0;
                    }
                    group_rem[i] = GROUP + 1;
                }
            }
        }

        for i in 0..16 {
            if (active_mask & (1 << i)) != 0 {
                group_rem[i] -= 1;
                if group_rem[i] == 0 {
                    group_idx[i] += 1;
                    let b = &blocks[blk_idx[i]];
                    if group_idx[i] >= b.sel.len() {
                        return Err("selector overflow");
                    }
                    group_rem[i] = GROUP;
                    let nt = b.sel[group_idx[i]] as usize;
                    if nt != cur_tbl_idx[i] {
                        cur_tbl_idx[i] = nt;
                        load_lane_tbl(i, blk_idx[i], nt, &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
                    }
                }
            }
        }
    }

    Ok(Stats { total_syms, escapes, refills })
}

// ============================================================================
// ARM 3: Steelmanned Optimized 16-lane register-only canonical SIMD (16 distinct blocks)
// ============================================================================
#[target_feature(enable = "avx2")]
unsafe fn decode_opt_16lane_real(
    d: &[u8],
    blocks: &[BlockMeta],
    out_bufs: &mut [Vec<u16>],
) -> Result<Stats, &'static str> {
    let dp = d.as_ptr();
    let mut total_syms = 0usize;
    let mut escapes = 0usize;
    let mut refills = 0usize;
    let nblocks = blocks.len();
    let mut next_blk = 0usize;

    let mut dummy_out = [0u16; 64];
    let dummy_tbl = &blocks[0].tables[0];

    let mut active_mask: u32 = 0;
    let mut blk_idx = [0usize; 16];
    let mut bytep = [0usize; 16];
    let mut buf = [0u64; 16];
    let mut live = [64i16; 16];
    let mut group_idx = [0usize; 16];
    let mut group_rem = [GROUP; 16];
    let mut cur_tbl_idx = [0usize; 16];
    let mut eob = [0xFFFFu16; 16];
    let mut perm_ptr = [dummy_tbl.perm.as_ptr(); 16];
    let mut tbl_ptr = [dummy_tbl as *const CanonTable; 16];
    let mut out_ptr = [dummy_out.as_mut_ptr(); 16];
    let mut out_len = [0usize; 16];

    let mut thresh = [[0i16; 16]; 9];
    let mut dstep = [[0i16; 16]; 9];

    let load_lane_tbl = |lane: usize,
                         bidx: usize,
                         tidx: usize,
                         thresh: &mut [[i16; 16]; 9],
                         dstep: &mut [[i16; 16]; 9],
                         perm_ptr: &mut [*const u16; 16],
                         tbl_ptr: &mut [*const CanonTable; 16]| {
        let t = &blocks[bidx].tables[tidx];
        perm_ptr[lane] = t.perm.as_ptr();
        tbl_ptr[lane] = t as *const CanonTable;
        for l in 1..=8 {
            thresh[l][lane] = t.thresh_bias[l];
            dstep[l][lane] = t.delta_step8[l];
        }
    };

    macro_rules! init_lane {
        ($lane:expr, $bidx:expr) => {{
            let lane = $lane;
            let bidx = $bidx;
            let b = &blocks[bidx];
            active_mask |= 1 << lane;
            blk_idx[lane] = bidx;
            bytep[lane] = (b.data_bit >> 3) as usize;
            buf[lane] = 0;
            let mut lv = 0u32;
            refill_one(dp, &mut bytep[lane], &mut buf[lane], &mut lv);
            let s0 = (b.data_bit & 7) as u32;
            buf[lane] <<= s0;
            live[lane] = (lv - s0) as i16;
            group_idx[lane] = 0;
            group_rem[lane] = GROUP;
            cur_tbl_idx[lane] = b.sel[0] as usize;
            eob[lane] = b.eob;
            out_bufs[bidx].clear();
            out_bufs[bidx].reserve(b.sym_count);
            out_ptr[lane] = out_bufs[bidx].as_mut_ptr();
            out_len[lane] = 0;
            load_lane_tbl(lane, bidx, cur_tbl_idx[lane], &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
        }};
    }

    for lane in 0..16 {
        if next_blk < nblocks {
            init_lane!(lane, next_blk);
            next_blk += 1;
        }
    }

    let mul_lo_lut = _mm256_setr_epi8(
        0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0,
    );
    let mul_hi_lut = _mm256_setr_epi8(
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    );
    let sign_flip = _mm256_set1_epi16(-32768i16);
    let nine = _mm256_set1_epi16(9);
    let eight = _mm256_set1_epi16(8);
    let thirty_one = _mm256_set1_epi16(31);
    let sixteen = _mm256_set1_epi16(16);

    let mut live_v = _mm256_loadu_si256(live.as_ptr() as *const __m256i);
    let mut b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
    let mut b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
    let mut b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
    let mut b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);

    while active_mask != 0 {
        let need_r = _mm256_movemask_epi8(_mm256_cmpgt_epi16(sixteen, live_v));
        if need_r != 0 {
            refills += 1;
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
            _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
            _mm256_storeu_si256(live.as_mut_ptr() as *mut __m256i, live_v);
            for i in 0..16 {
                if (active_mask & (1 << i)) != 0 && live[i] < 48 {
                    let mut lv = live[i] as u32;
                    refill_one(dp, &mut bytep[i], &mut buf[i], &mut lv);
                    live[i] = lv as i16;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
            b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
            live_v = _mm256_loadu_si256(live.as_ptr() as *const __m256i);
        }

        // Extract top 16 bits of 16 x u64 via store+scalar (or shuf) -> YMM
        _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
        _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
        _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
        _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
        let peek_arr = [
            (buf[0] >> 48) as i16, (buf[1] >> 48) as i16, (buf[2] >> 48) as i16, (buf[3] >> 48) as i16,
            (buf[4] >> 48) as i16, (buf[5] >> 48) as i16, (buf[6] >> 48) as i16, (buf[7] >> 48) as i16,
            (buf[8] >> 48) as i16, (buf[9] >> 48) as i16, (buf[10] >> 48) as i16, (buf[11] >> 48) as i16,
            (buf[12] >> 48) as i16, (buf[13] >> 48) as i16, (buf[14] >> 48) as i16, (buf[15] >> 48) as i16,
        ];
        let peek_u16 = _mm256_loadu_si256(peek_arr.as_ptr() as *const __m256i);
        let peek_bias = _mm256_xor_si256(peek_u16, sign_flip);

        let mut len_v = nine;
        let mut delta_v = _mm256_setzero_si256();
        for l in 1..=8 {
            let t = _mm256_loadu_si256(thresh[l].as_ptr() as *const __m256i);
            let ds = _mm256_loadu_si256(dstep[l].as_ptr() as *const __m256i);
            let m = _mm256_cmpgt_epi16(t, peek_bias);
            len_v = _mm256_add_epi16(len_v, m);
            delta_v = _mm256_add_epi16(delta_v, _mm256_and_si256(m, ds));
        }

        let m_lo = _mm256_shuffle_epi8(mul_lo_lut, len_v);
        let m_hi = _mm256_shuffle_epi8(mul_hi_lut, len_v);
        let mul = _mm256_or_si256(m_lo, _mm256_slli_epi16(m_hi, 8));
        let code_v = _mm256_mulhi_epu16(peek_u16, mul);
        let pidx_v = _mm256_sub_epi16(code_v, delta_v);

        let esc_v = _mm256_or_si256(
            _mm256_cmpgt_epi16(len_v, eight),
            _mm256_cmpgt_epi16(pidx_v, thirty_one),
        );
        let esc_bits = _mm256_movemask_epi8(esc_v) as u32;

        let safe_len_v = _mm256_andnot_si256(esc_v, len_v);
        let safe_pidx_v = _mm256_andnot_si256(esc_v, pidx_v);

        let lo128 = _mm256_castsi256_si128(safe_len_v);
        let hi128 = _mm256_extracti128_si256(safe_len_v, 1);
        b0 = _mm256_sllv_epi64(b0, _mm256_cvtepu16_epi64(lo128));
        b1 = _mm256_sllv_epi64(b1, _mm256_cvtepu16_epi64(_mm_srli_si128(lo128, 8)));
        b2 = _mm256_sllv_epi64(b2, _mm256_cvtepu16_epi64(hi128));
        b3 = _mm256_sllv_epi64(b3, _mm256_cvtepu16_epi64(_mm_srli_si128(hi128, 8)));
        live_v = _mm256_sub_epi16(live_v, safe_len_v);

        let mut pidx_arr = [0u16; 16];
        _mm256_storeu_si256(pidx_arr.as_mut_ptr() as *mut __m256i, safe_pidx_v);

        let mut syms = [
            *perm_ptr[0].add(pidx_arr[0] as usize),
            *perm_ptr[1].add(pidx_arr[1] as usize),
            *perm_ptr[2].add(pidx_arr[2] as usize),
            *perm_ptr[3].add(pidx_arr[3] as usize),
            *perm_ptr[4].add(pidx_arr[4] as usize),
            *perm_ptr[5].add(pidx_arr[5] as usize),
            *perm_ptr[6].add(pidx_arr[6] as usize),
            *perm_ptr[7].add(pidx_arr[7] as usize),
            *perm_ptr[8].add(pidx_arr[8] as usize),
            *perm_ptr[9].add(pidx_arr[9] as usize),
            *perm_ptr[10].add(pidx_arr[10] as usize),
            *perm_ptr[11].add(pidx_arr[11] as usize),
            *perm_ptr[12].add(pidx_arr[12] as usize),
            *perm_ptr[13].add(pidx_arr[13] as usize),
            *perm_ptr[14].add(pidx_arr[14] as usize),
            *perm_ptr[15].add(pidx_arr[15] as usize),
        ];

        if esc_bits != 0 {
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
            _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
            _mm256_storeu_si256(live.as_mut_ptr() as *mut __m256i, live_v);
            let mut em = esc_bits & 0x5555_5555;
            while em != 0 {
                let i = (em.trailing_zeros() >> 1) as usize;
                em &= em - 1;
                if (active_mask & (1 << i)) != 0 {
                    escapes += 1;
                    let mut lv = live[i] as u32;
                    let (s, _) = decode_escape_scalar(dp, &*tbl_ptr[i], &mut bytep[i], &mut buf[i], &mut lv)?;
                    live[i] = lv as i16;
                    syms[i] = s;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
            b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
            live_v = _mm256_loadu_si256(live.as_ptr() as *const __m256i);
        }

        for i in 0..16 {
            *out_ptr[i].add(out_len[i]) = syms[i];
            out_len[i] += ((active_mask >> i) & 1) as usize;
        }
        total_syms += active_mask.count_ones() as usize;

        let sym_v = _mm256_loadu_si256(syms.as_ptr() as *const __m256i);
        let eob_v = _mm256_loadu_si256(eob.as_ptr() as *const __m256i);
        let eob_hit = _mm256_movemask_epi8(_mm256_cmpeq_epi16(sym_v, eob_v)) as u32;
        if eob_hit != 0 {
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
            _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
            _mm256_storeu_si256(live.as_mut_ptr() as *mut __m256i, live_v);
            let mut hm = eob_hit & 0x5555_5555;
            while hm != 0 {
                let i = (hm.trailing_zeros() >> 1) as usize;
                hm &= hm - 1;
                if (active_mask & (1 << i)) != 0 {
                    out_bufs[blk_idx[i]].set_len(out_len[i]);
                    if next_blk < nblocks {
                        init_lane!(i, next_blk);
                        next_blk += 1;
                    } else {
                        active_mask &= !(1 << i);
                        eob[i] = 0xFFFF;
                        live[i] = 64;
                        out_ptr[i] = dummy_out.as_mut_ptr();
                        out_len[i] = 0;
                    }
                    group_rem[i] = GROUP + 1;
                }
            }
            b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
            b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
            b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
            live_v = _mm256_loadu_si256(live.as_ptr() as *const __m256i);
        }

        for i in 0..16 {
            if (active_mask & (1 << i)) != 0 {
                group_rem[i] -= 1;
                if group_rem[i] == 0 {
                    group_idx[i] += 1;
                    let b = &blocks[blk_idx[i]];
                    if group_idx[i] >= b.sel.len() {
                        return Err("selector overflow");
                    }
                    group_rem[i] = GROUP;
                    let nt = b.sel[group_idx[i]] as usize;
                    if nt != cur_tbl_idx[i] {
                        cur_tbl_idx[i] = nt;
                        load_lane_tbl(i, blk_idx[i], nt, &mut thresh, &mut dstep, &mut perm_ptr, &mut tbl_ptr);
                    }
                }
            }
        }
    }

    Ok(Stats { total_syms, escapes, refills })
}

// ============================================================================
// DIAGNOSTIC ARMS 4a & 4b: Same-table register-only vpshufb (8-lane & 16-lane)
//   Isolates the pure register-only vpshufb kernel (zero memory table lookup)
// ============================================================================
#[target_feature(enable = "avx2")]
unsafe fn decode_sametable_vpshufb_8lane(
    d: &[u8],
    blocks: &[BlockMeta],
) -> Result<(Stats, u64), &'static str> {
    let dp = d.as_ptr();
    let mut total_syms = 0usize;
    let mut escapes = 0usize;
    let mut refills = 0usize;
    let mut checksum = 0u64;

    let mul_lo_lut = _mm_setr_epi8(0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0);
    let mul_hi_lut = _mm_setr_epi8(0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0);
    let sign_flip = _mm_set1_epi16(-32768i16);
    let nine = _mm_set1_epi16(9);
    let eight = _mm_set1_epi16(8);
    let thirty_one = _mm_set1_epi16(31);
    let sixteen_b = _mm_set1_epi8(16);
    let fifteen_b = _mm_set1_epi8(15);
    let mask_lo = _mm_set1_epi16(0x00FF);
    let shuf = _mm_setr_epi8(0, 1, 8, 9, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1);

    let mut out_chunk = [0u16; 8];
    let limit = blocks.len().min(64);
    for b in &blocks[..limit] {
        let mut bytep = [(b.data_bit >> 3) as usize; 8];
        let mut buf = [0u64; 8];
        let mut live = [0u32; 8];
        let s0 = (b.data_bit & 7) as u32;
        for i in 0..8 {
            refill_one(dp, &mut bytep[i], &mut buf[i], &mut live[i]);
            buf[i] <<= s0;
            live[i] -= s0;
        }
        let mut b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
        let mut b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
        let mut live0 = live[0];

        let mut gidx = 0usize;
        let mut grem = GROUP;
        let mut tidx = b.sel[0] as usize;
        let mut tbl = &b.tables[tidx];
        let mut t_reg = [_mm_setzero_si128(); 9];
        let mut ds_reg = [_mm_setzero_si128(); 9];
        let mut perm_lo = _mm_setzero_si128();
        let mut perm_hi = _mm_setzero_si128();

        let load_regs = |tbl: &CanonTable,
                         t_reg: &mut [__m128i; 9],
                         ds_reg: &mut [__m128i; 9],
                         perm_lo: &mut __m128i,
                         perm_hi: &mut __m128i| {
            for l in 1..=8 {
                t_reg[l] = _mm_set1_epi16(tbl.thresh_bias[l]);
                ds_reg[l] = _mm_set1_epi16(tbl.delta_step8[l]);
            }
            *perm_lo = _mm_loadu_si128(tbl.perm_u8.as_ptr() as *const __m128i);
            *perm_hi = _mm_loadu_si128(tbl.perm_u8.as_ptr().add(16) as *const __m128i);
        };
        load_regs(tbl, &mut t_reg, &mut ds_reg, &mut perm_lo, &mut perm_hi);

        loop {
            if live0 < 16 {
                refills += 1;
                _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
                _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
                for i in 0..8 {
                    let mut lv = live0;
                    refill_one(dp, &mut bytep[i], &mut buf[i], &mut lv);
                    live[i] = lv;
                }
                live0 = live[0];
                b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
                b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
            }

            let p0 = _mm256_srli_epi64(b0, 48);
            let p1 = _mm256_srli_epi64(b1, 48);
            let q0 = _mm_unpacklo_epi32(
                _mm_shuffle_epi8(_mm256_castsi256_si128(p0), shuf),
                _mm_shuffle_epi8(_mm256_extracti128_si256(p0, 1), shuf),
            );
            let q1 = _mm_unpacklo_epi32(
                _mm_shuffle_epi8(_mm256_castsi256_si128(p1), shuf),
                _mm_shuffle_epi8(_mm256_extracti128_si256(p1, 1), shuf),
            );
            let peek_u16 = _mm_unpacklo_epi64(q0, q1);
            let peek_bias = _mm_xor_si128(peek_u16, sign_flip);

            let mut len_v = nine;
            let mut delta_v = _mm_setzero_si128();
            for l in 1..=8 {
                let m = _mm_cmpgt_epi16(t_reg[l], peek_bias);
                len_v = _mm_add_epi16(len_v, m);
                delta_v = _mm_add_epi16(delta_v, _mm_and_si128(m, ds_reg[l]));
            }

            let m_lo = _mm_shuffle_epi8(mul_lo_lut, len_v);
            let m_hi = _mm_shuffle_epi8(mul_hi_lut, len_v);
            let mul = _mm_or_si128(m_lo, _mm_slli_epi16(m_hi, 8));
            let code_v = _mm_mulhi_epu16(peek_u16, mul);
            let pidx_v = _mm_sub_epi16(code_v, delta_v);

            let esc_v = _mm_or_si128(_mm_cmpgt_epi16(len_v, eight), _mm_cmpgt_epi16(pidx_v, thirty_one));
            let esc_bits = _mm_movemask_epi8(esc_v) as u32;

            let sym0: u16;
            if esc_bits == 0 && tbl.perm_u8_hi_mask == 0 {
                let idx_lo = _mm_and_si128(pidx_v, mask_lo);
                let s_lo = _mm_shuffle_epi8(perm_lo, idx_lo);
                let s_hi = _mm_shuffle_epi8(perm_hi, _mm_sub_epi8(idx_lo, sixteen_b));
                let is_hi = _mm_cmpgt_epi8(idx_lo, fifteen_b);
                let syms_v = _mm_and_si128(_mm_blendv_epi8(s_lo, s_hi, is_hi), mask_lo);
                _mm_storeu_si128(out_chunk.as_mut_ptr() as *mut __m128i, syms_v);
                sym0 = out_chunk[0];

                b0 = _mm256_sllv_epi64(b0, _mm256_cvtepu16_epi64(len_v));
                b1 = _mm256_sllv_epi64(b1, _mm256_cvtepu16_epi64(_mm_srli_si128(len_v, 8)));
                live0 -= _mm_extract_epi16(len_v, 0) as u32;
            } else {
                escapes += 8;
                _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
                _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
                let mut s_last = 0u16;
                for i in 0..8 {
                    let mut lv = live0;
                    let (s, _) = decode_escape_scalar(dp, tbl, &mut bytep[i], &mut buf[i], &mut lv)?;
                    live[i] = lv;
                    out_chunk[i] = s;
                    s_last = s;
                }
                live0 = live[0];
                b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
                b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
                sym0 = s_last;
            }
            checksum = checksum.wrapping_add(out_chunk[0] as u64);
            total_syms += 8;

            if sym0 == b.eob {
                break;
            }
            grem -= 1;
            if grem == 0 {
                gidx += 1;
                grem = GROUP;
                let nt = b.sel[gidx] as usize;
                if nt != tidx {
                    tidx = nt;
                    tbl = &b.tables[tidx];
                    load_regs(tbl, &mut t_reg, &mut ds_reg, &mut perm_lo, &mut perm_hi);
                }
            }
        }
    }

    Ok((Stats { total_syms, escapes, refills }, checksum))
}

#[target_feature(enable = "avx2")]
unsafe fn decode_sametable_vpshufb_16lane(
    d: &[u8],
    blocks: &[BlockMeta],
) -> Result<(Stats, u64), &'static str> {
    let dp = d.as_ptr();
    let mut total_syms = 0usize;
    let mut escapes = 0usize;
    let mut refills = 0usize;
    let mut checksum = 0u64;

    let mul_lo_lut = _mm256_setr_epi8(
        0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 2, 4, 8, 16, 32, 64, -128, 0, 0, 0, 0, 0, 0, 0, 0,
    );
    let mul_hi_lut = _mm256_setr_epi8(
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    );
    let sign_flip = _mm256_set1_epi16(-32768i16);
    let nine = _mm256_set1_epi16(9);
    let eight = _mm256_set1_epi16(8);
    let thirty_one = _mm256_set1_epi16(31);
    let sixteen_b = _mm256_set1_epi8(16);
    let fifteen_b = _mm256_set1_epi8(15);
    let mask_lo = _mm256_set1_epi16(0x00FF);

    let mut out_chunk = [0u16; 16];
    let limit = blocks.len().min(64);
    for b in &blocks[..limit] {
        let mut bytep = [(b.data_bit >> 3) as usize; 16];
        let mut buf = [0u64; 16];
        let mut live = [0u32; 16];
        let s0 = (b.data_bit & 7) as u32;
        for i in 0..16 {
            refill_one(dp, &mut bytep[i], &mut buf[i], &mut live[i]);
            buf[i] <<= s0;
            live[i] -= s0;
        }
        let mut b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
        let mut b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
        let mut b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
        let mut b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
        let mut live0 = live[0];

        let mut gidx = 0usize;
        let mut grem = GROUP;
        let mut tidx = b.sel[0] as usize;
        let mut tbl = &b.tables[tidx];
        let mut t_reg = [_mm256_setzero_si256(); 9];
        let mut ds_reg = [_mm256_setzero_si256(); 9];
        let mut perm_lo = _mm256_setzero_si256();
        let mut perm_hi = _mm256_setzero_si256();

        let load_regs = |tbl: &CanonTable,
                         t_reg: &mut [__m256i; 9],
                         ds_reg: &mut [__m256i; 9],
                         perm_lo: &mut __m256i,
                         perm_hi: &mut __m256i| {
            for l in 1..=8 {
                t_reg[l] = _mm256_set1_epi16(tbl.thresh_bias[l]);
                ds_reg[l] = _mm256_set1_epi16(tbl.delta_step8[l]);
            }
            let p0 = _mm_loadu_si128(tbl.perm_u8.as_ptr() as *const __m128i);
            let p1 = _mm_loadu_si128(tbl.perm_u8.as_ptr().add(16) as *const __m128i);
            *perm_lo = _mm256_broadcastsi128_si256(p0);
            *perm_hi = _mm256_broadcastsi128_si256(p1);
        };
        load_regs(tbl, &mut t_reg, &mut ds_reg, &mut perm_lo, &mut perm_hi);

        loop {
            if live0 < 16 {
                refills += 1;
                _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
                _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
                _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
                _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
                for i in 0..16 {
                    let mut lv = live0;
                    refill_one(dp, &mut bytep[i], &mut buf[i], &mut lv);
                    live[i] = lv;
                }
                live0 = live[0];
                b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
                b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
                b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
                b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
            }
            _mm256_storeu_si256(buf.as_mut_ptr() as *mut __m256i, b0);
            _mm256_storeu_si256(buf.as_mut_ptr().add(4) as *mut __m256i, b1);
            _mm256_storeu_si256(buf.as_mut_ptr().add(8) as *mut __m256i, b2);
            _mm256_storeu_si256(buf.as_mut_ptr().add(12) as *mut __m256i, b3);
            let peek_arr = [
                (buf[0] >> 48) as i16, (buf[1] >> 48) as i16, (buf[2] >> 48) as i16, (buf[3] >> 48) as i16,
                (buf[4] >> 48) as i16, (buf[5] >> 48) as i16, (buf[6] >> 48) as i16, (buf[7] >> 48) as i16,
                (buf[8] >> 48) as i16, (buf[9] >> 48) as i16, (buf[10] >> 48) as i16, (buf[11] >> 48) as i16,
                (buf[12] >> 48) as i16, (buf[13] >> 48) as i16, (buf[14] >> 48) as i16, (buf[15] >> 48) as i16,
            ];
            let peek_u16 = _mm256_loadu_si256(peek_arr.as_ptr() as *const __m256i);
            let peek_bias = _mm256_xor_si256(peek_u16, sign_flip);

            let mut len_v = nine;
            let mut delta_v = _mm256_setzero_si256();
            for l in 1..=8 {
                let m = _mm256_cmpgt_epi16(t_reg[l], peek_bias);
                len_v = _mm256_add_epi16(len_v, m);
                delta_v = _mm256_add_epi16(delta_v, _mm256_and_si256(m, ds_reg[l]));
            }

            let m_lo = _mm256_shuffle_epi8(mul_lo_lut, len_v);
            let m_hi = _mm256_shuffle_epi8(mul_hi_lut, len_v);
            let mul = _mm256_or_si256(m_lo, _mm256_slli_epi16(m_hi, 8));
            let code_v = _mm256_mulhi_epu16(peek_u16, mul);
            let pidx_v = _mm256_sub_epi16(code_v, delta_v);

            let esc_v = _mm256_or_si256(
                _mm256_cmpgt_epi16(len_v, eight),
                _mm256_cmpgt_epi16(pidx_v, thirty_one),
            );
            let esc_bits = _mm256_movemask_epi8(esc_v) as u32;

            let sym0: u16;
            if esc_bits == 0 && tbl.perm_u8_hi_mask == 0 {
                let idx_lo = _mm256_and_si256(pidx_v, mask_lo);
                let s_lo = _mm256_shuffle_epi8(perm_lo, idx_lo);
                let s_hi = _mm256_shuffle_epi8(perm_hi, _mm256_sub_epi8(idx_lo, sixteen_b));
                let is_hi = _mm256_cmpgt_epi8(idx_lo, fifteen_b);
                let syms_v = _mm256_and_si256(_mm256_blendv_epi8(s_lo, s_hi, is_hi), mask_lo);
                _mm256_storeu_si256(out_chunk.as_mut_ptr() as *mut __m256i, syms_v);
                sym0 = out_chunk[0];

                let lo128 = _mm256_castsi256_si128(len_v);
                let hi128 = _mm256_extracti128_si256(len_v, 1);
                b0 = _mm256_sllv_epi64(b0, _mm256_cvtepu16_epi64(lo128));
                b1 = _mm256_sllv_epi64(b1, _mm256_cvtepu16_epi64(_mm_srli_si128(lo128, 8)));
                b2 = _mm256_sllv_epi64(b2, _mm256_cvtepu16_epi64(hi128));
                b3 = _mm256_sllv_epi64(b3, _mm256_cvtepu16_epi64(_mm_srli_si128(hi128, 8)));
                live0 -= _mm_extract_epi16(lo128, 0) as u32;
            } else {
                escapes += 16;
                let mut s_last = 0u16;
                for i in 0..16 {
                    let mut lv = live0;
                    let (s, _) = decode_escape_scalar(dp, tbl, &mut bytep[i], &mut buf[i], &mut lv)?;
                    live[i] = lv;
                    out_chunk[i] = s;
                    s_last = s;
                }
                live0 = live[0];
                b0 = _mm256_loadu_si256(buf.as_ptr() as *const __m256i);
                b1 = _mm256_loadu_si256(buf.as_ptr().add(4) as *const __m256i);
                b2 = _mm256_loadu_si256(buf.as_ptr().add(8) as *const __m256i);
                b3 = _mm256_loadu_si256(buf.as_ptr().add(12) as *const __m256i);
                sym0 = s_last;
            }
            checksum = checksum.wrapping_add(out_chunk[0] as u64);
            total_syms += 16;

            if sym0 == b.eob {
                break;
            }
            grem -= 1;
            if grem == 0 {
                gidx += 1;
                grem = GROUP;
                let nt = b.sel[gidx] as usize;
                if nt != tidx {
                    tidx = nt;
                    tbl = &b.tables[tidx];
                    load_regs(tbl, &mut t_reg, &mut ds_reg, &mut perm_lo, &mut perm_hi);
                }
            }
        }
    }

    Ok((Stats { total_syms, escapes, refills }, checksum))
}

fn check_malformed() {
    let bad_magic = vec![0u8; 64];
    assert!(parse_block_header(&bad_magic, 0, 512).is_err());
    let trunc_magic = vec![0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0, 0, 0, 0];
    assert!(parse_block_header(&trunc_magic, 0, 80).is_err());
    assert!(build_canon_table(&[1u8, 1, 1], 3).is_err());
    assert!(build_canon_table(&[0u8, 1, 1], 3).is_err());
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    check_malformed();
    assert!(is_x86_feature_detected!("avx2"), "AVX2 required");

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: {} FILE.bz2 [REPEATS]", args[0]);
        std::process::exit(2);
    }
    let path = &args[1];
    let repeats: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(9);

    let raw = std::fs::read(path).expect("read input");
    let mut padded = Vec::with_capacity(raw.len() + PAD);
    padded.extend_from_slice(&raw);
    padded.resize(raw.len() + PAD, 0);
    let bit_len = (raw.len() as u64) * 8;

    let (starts, gt_syms, total_syms) = run_shipped_ground_truth(&raw);
    println!(
        "corpus={} bytes={} blocks={} total_syms={} repeats={}",
        path,
        raw.len(),
        starts.len(),
        total_syms,
        repeats
    );

    let mut blocks: Vec<BlockMeta> = starts
        .iter()
        .enumerate()
        .map(|(i, &bit)| {
            let mut m = parse_block_header(&padded, bit, bit_len).expect("parse header");
            m.sym_count = gt_syms[i].len();
            m
        })
        .collect();

    for (name, arm) in [
        ("neon_8lane_reg", 0),
        ("carbon_16lane_word", 1),
        ("opt_16lane_reg", 2),
    ] {
        let mut out_bufs: Vec<Vec<u16>> = blocks.iter().map(|b| Vec::with_capacity(b.sym_count)).collect();
        let st = unsafe {
            match arm {
                0 => decode_neon_8lane_real(&padded, &blocks, &mut out_bufs),
                1 => decode_carbon_16lane_word(&padded, &blocks, &mut out_bufs),
                2 => decode_opt_16lane_real(&padded, &blocks, &mut out_bufs),
                _ => unreachable!(),
            }
        }
        .expect("decode failed");
        assert_eq!(st.total_syms, total_syms, "{name}: total_syms mismatch");
        for (i, (got, exp)) in out_bufs.iter().zip(gt_syms.iter()).enumerate() {
            assert_eq!(got, exp, "{name}: block {i} symbol mismatch");
        }
        let esc_pct = 100.0 * (st.escapes as f64) / (st.total_syms as f64);
        println!(
            "EXACT_OK arm={name} syms={} escapes={} ({esc_pct:.3}%) refills={}",
            st.total_syms, st.escapes, st.refills
        );
    }

    let (st_diag8, chk8) = unsafe { decode_sametable_vpshufb_8lane(&padded, &blocks) }.expect("diag8 failed");
    let (st_diag16, chk16) = unsafe { decode_sametable_vpshufb_16lane(&padded, &blocks) }.expect("diag16 failed");
    assert_eq!(chk8, chk16);

    let mut t_shipped = Vec::with_capacity(repeats);
    let mut t_setup = Vec::with_capacity(repeats);
    let mut t_neon8_paid = Vec::with_capacity(repeats);
    let mut t_neon8_dec = Vec::with_capacity(repeats);
    let mut t_carbon16_paid = Vec::with_capacity(repeats);
    let mut t_carbon16_dec = Vec::with_capacity(repeats);
    let mut t_opt16_paid = Vec::with_capacity(repeats);
    let mut t_opt16_dec = Vec::with_capacity(repeats);
    let mut t_sametbl8_dec = Vec::with_capacity(repeats);
    let mut t_sametbl16_dec = Vec::with_capacity(repeats);

    for _ in 0..repeats {
        let t0 = Instant::now();
        let n = bench_shipped(&raw);
        t_shipped.push(t0.elapsed().as_secs_f64() * 1e3);
        assert_eq!(n, total_syms);

        let t0 = Instant::now();
        let fresh_blocks: Vec<BlockMeta> = starts
            .iter()
            .enumerate()
            .map(|(i, &bit)| {
                let mut m = parse_block_header(&padded, bit, bit_len).unwrap();
                m.sym_count = gt_syms[i].len();
                m
            })
            .collect();
        let setup_ms = t0.elapsed().as_secs_f64() * 1e3;
        t_setup.push(setup_ms);
        blocks = fresh_blocks;

        let t0 = Instant::now();
        let mut out_bufs: Vec<Vec<u16>> = blocks.iter().map(|b| Vec::with_capacity(b.sym_count)).collect();
        let st = unsafe { decode_neon_8lane_real(&padded, &blocks, &mut out_bufs).unwrap() };
        let dec_ms = t0.elapsed().as_secs_f64() * 1e3;
        black_box(&out_bufs);
        assert_eq!(st.total_syms, total_syms);
        t_neon8_dec.push(dec_ms);
        t_neon8_paid.push(dec_ms + setup_ms);

        let t0 = Instant::now();
        let mut out_bufs: Vec<Vec<u16>> = blocks.iter().map(|b| Vec::with_capacity(b.sym_count)).collect();
        let st = unsafe { decode_carbon_16lane_word(&padded, &blocks, &mut out_bufs).unwrap() };
        let dec_ms = t0.elapsed().as_secs_f64() * 1e3;
        black_box(&out_bufs);
        assert_eq!(st.total_syms, total_syms);
        t_carbon16_dec.push(dec_ms);
        t_carbon16_paid.push(dec_ms + setup_ms);

        let t0 = Instant::now();
        let mut out_bufs: Vec<Vec<u16>> = blocks.iter().map(|b| Vec::with_capacity(b.sym_count)).collect();
        let st = unsafe { decode_opt_16lane_real(&padded, &blocks, &mut out_bufs).unwrap() };
        let dec_ms = t0.elapsed().as_secs_f64() * 1e3;
        black_box(&out_bufs);
        assert_eq!(st.total_syms, total_syms);
        t_opt16_dec.push(dec_ms);
        t_opt16_paid.push(dec_ms + setup_ms);

        let t0 = Instant::now();
        let (st, chk) = unsafe { decode_sametable_vpshufb_8lane(&padded, &blocks).unwrap() };
        let d_ms = t0.elapsed().as_secs_f64() * 1e3;
        black_box(chk);
        assert_eq!(st.total_syms, st_diag8.total_syms);
        t_sametbl8_dec.push(d_ms);

        let t0 = Instant::now();
        let (st, chk) = unsafe { decode_sametable_vpshufb_16lane(&padded, &blocks).unwrap() };
        let d_ms = t0.elapsed().as_secs_f64() * 1e3;
        black_box(chk);
        assert_eq!(st.total_syms, st_diag16.total_syms);
        t_sametbl16_dec.push(d_ms);
    }

    let m_ship = median(&mut t_shipped);
    let m_setup = median(&mut t_setup);
    let m_n8_p = median(&mut t_neon8_paid);
    let m_n8_d = median(&mut t_neon8_dec);
    let m_c16_p = median(&mut t_carbon16_paid);
    let m_c16_d = median(&mut t_carbon16_dec);
    let m_o16_p = median(&mut t_opt16_paid);
    let m_o16_d = median(&mut t_opt16_dec);
    let m_st8 = median(&mut t_sametbl8_dec);
    let m_st16 = median(&mut t_sametbl16_dec);

    let to_ns = |ms: f64, syms: usize| (ms * 1e6) / (syms as f64);

    println!("\n=== MEDIAN RESULTS ({repeats} repeats) ===");
    println!(
        "{:<24} {:>9} {:>9} {:>9} {:>9} {:>8}",
        "arm", "paid_ms", "paid_ns", "dec_ms", "dec_ns", "vs_ship"
    );
    println!(
        "{:<24} {:>9.3} {:>9.3} {:>9} {:>9} {:>8.3}x",
        "shipped_scanner",
        m_ship,
        to_ns(m_ship, total_syms),
        "-",
        "-",
        1.0
    );
    println!(
        "{:<24} {:>9.3} {:>9.3} {:>9} {:>9} {:>8}",
        "canon_header_setup",
        m_setup,
        to_ns(m_setup, total_syms),
        "-",
        "-",
        "-"
    );
    println!(
        "{:<24} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>8.3}x",
        "neon_8lane_reg",
        m_n8_p,
        to_ns(m_n8_p, total_syms),
        m_n8_d,
        to_ns(m_n8_d, total_syms),
        m_n8_p / m_ship
    );
    println!(
        "{:<24} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>8.3}x",
        "carbon_16lane_word",
        m_c16_p,
        to_ns(m_c16_p, total_syms),
        m_c16_d,
        to_ns(m_c16_d, total_syms),
        m_c16_p / m_ship
    );
    println!(
        "{:<24} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>8.3}x",
        "opt_16lane_reg",
        m_o16_p,
        to_ns(m_o16_p, total_syms),
        m_o16_d,
        to_ns(m_o16_d, total_syms),
        m_o16_p / m_ship
    );
    println!(
        "{:<24} {:>9} {:>9} {:>9.3} {:>9.3} {:>8}",
        "diag_sametable_vpshufb8",
        "-",
        "-",
        m_st8,
        to_ns(m_st8, st_diag8.total_syms),
        "(floor)"
    );
    println!(
        "{:<24} {:>9} {:>9} {:>9.3} {:>9.3} {:>8}",
        "diag_sametable_vpshufb16",
        "-",
        "-",
        m_st16,
        to_ns(m_st16, st_diag16.total_syms),
        "(floor)"
    );
}
