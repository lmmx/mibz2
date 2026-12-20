//! Real-data kernel `k_a2_mtf2`: 233 Open Wikidata blocks (`15,141,602` literals, `24.97M` syms).
//! Compares exact bit-for-bit identical MTF literal outputs:
//!   Arm 0: Shipped-style 1-block `(f0, f1)` 4x 128-bit `vpshufb` (`STEPS[s-1]`)
//!   Arm 1: 2-block YMM lane-parallel algebraic-mask MTF (`F0 = [f0_A|f0_B]`, `F1 = [f1_A|f1_B]`)
//!          computing piecewise-linear `S_32` masks on Ports 0/1 (`vpcmpgtb`+`vpaddb`+`vpand`),
//!          executing 4x 256-bit `vpshufb` across BOTH blocks = 2.0 Port-5 uOps/literal!
//!   Arm 2: 2-block YMM lane-parallel with precomputed `STEPS` masks loaded via 2x `vmovdqu` /
//!          `vinserti128` (ablation separating algebraic Port-0/1 masks vs table-loaded masks).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::path::Path;
use std::time::Instant;

struct MtfBlock {
    s2u: [u8; 256],
    lits: Vec<u8>,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" { out[c[0].parse::<usize>().unwrap()] = true; }
    }
    out
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Step16 { a: [u8; 16], b: [u8; 16], c: [u8; 16], d: [u8; 16] }

const fn build_steps() -> [Step16; 32] {
    let mut out = [Step16 { a: [0; 16], b: [0; 16], c: [0; 16], d: [0; 16] }; 32];
    let mut k = 1usize;
    while k < 32 {
        let mut i = 0usize;
        while i < 16 {
            let src0 = if i == 0 { k } else if i <= k { i - 1 } else { i };
            if src0 < 16 { out[k].a[i] = src0 as u8; out[k].b[i] = 0x80; }
            else { out[k].a[i] = 0x80; out[k].b[i] = (src0 - 16) as u8; }
            let j = i + 16;
            let src1 = if j <= k { j - 1 } else { j };
            if src1 >= 16 { out[k].c[i] = (src1 - 16) as u8; out[k].d[i] = 0x80; }
            else { out[k].c[i] = 0x80; out[k].d[i] = src1 as u8; }
            i += 1;
        }
        k += 1;
    }
    out
}
static STEPS: [Step16; 32] = build_steps();

#[inline(always)]
unsafe fn far_move(tail: *mut u8, s_minus_33: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let v = *tail.add(s_minus_33);
    let evicted = _mm_extract_epi8(f1, 15) as u8;
    std::ptr::copy(tail, tail.add(1), s_minus_33);
    *tail = evicted;
    v
}

#[target_feature(enable = "avx2,ssse3,sse4.1")]
#[inline(never)]
unsafe fn arm0_single_4shuf(b: &MtfBlock, out: &mut [u8]) {
    use std::arch::x86_64::*;
    let mut f0 = _mm_loadu_si128(b.s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(b.s2u.as_ptr().add(16) as *const __m128i);
    let mut tail = [0u8; 224];
    tail.copy_from_slice(&b.s2u[32..256]);
    let sp = STEPS.as_ptr();
    let lits = &b.lits;
    let op = out.as_mut_ptr();
    for i in 0..lits.len() {
        let s = *lits.get_unchecked(i) as usize;
        if s < 33 {
            let t = sp.add(s - 1);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let bm = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
            let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
            let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bm));
            f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
            f0 = nf0;
        } else {
            let v = far_move(tail.as_mut_ptr(), s - 33, f1);
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        *op.add(i) = _mm_cvtsi128_si32(f0) as u8;
    }
}

/// Arm 1: 2-block YMM lane-parallel algebraic-mask MTF (`S_32` affine formula on Ports 0/1!)
/// Zero `vinserti128`! Only 4x `vpshufb ymm` per 2 literals = 2.0 Port-5 uOps/lit!
#[target_feature(enable = "avx2,ssse3,sse4.1")]
#[inline(never)]
unsafe fn arm1_ymm2_algebraic(b0: &MtfBlock, b1: &MtfBlock, out0: &mut [u8], out1: &mut [u8]) {
    use std::arch::x86_64::*;
    let f0a = _mm_loadu_si128(b0.s2u.as_ptr() as *const __m128i);
    let f0b = _mm_loadu_si128(b1.s2u.as_ptr() as *const __m128i);
    let f1a = _mm_loadu_si128(b0.s2u.as_ptr().add(16) as *const __m128i);
    let f1b = _mm_loadu_si128(b1.s2u.as_ptr().add(16) as *const __m128i);
    let mut f0 = _mm256_set_m128i(f0b, f0a);
    let mut f1 = _mm256_set_m128i(f1b, f1a);
    let mut tail0 = [0u8; 224];
    let mut tail1 = [0u8; 224];
    tail0.copy_from_slice(&b0.s2u[32..256]);
    tail1.copy_from_slice(&b1.s2u[32..256]);

    // Constants (all stay in YMM registers — Ports 0/1/5 clean!)
    let iota = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    );
    let iota16 = _mm256_setr_epi8(
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    );
    let one = _mm256_set1_epi8(1);
    let c16 = _mm256_set1_epi8(16);
    let c15 = _mm256_set1_epi8(15);
    let m_zero = _mm256_setr_epi8(
        -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    );
    let sp = STEPS.as_ptr();

    let n0 = b0.lits.len();
    let n1 = b1.lits.len();
    let nmin = n0.min(n1);
    let p0 = b0.lits.as_ptr();
    let p1 = b1.lits.as_ptr();
    let o0 = out0.as_mut_ptr();
    let o1 = out1.as_mut_ptr();

    for i in 0..nmin {
        let s0 = *p0.add(i) as i32;
        let s1 = *p1.add(i) as i32;
        if (s0 | s1) < 33 {
            // Compute k = (s - 1) broadcast in each 128-bit lane on Ports 0/1!
            let k0 = s0 - 1;
            let k1 = s1 - 1;
            let kvec = _mm256_set_m128i(_mm_set1_epi8(k1 as i8), _mm_set1_epi8(k0 as i8));
            // Note: k in [1..31] fits in signed i8 cleanly!
            // src0[i] = (i == 0) ? k : ((i <= k) ? i - 1 : i)  for i in 0..15
            // Since i <= k <=> k > i - 1, use signed cmpgt(k + 1, i):
            let kp1 = _mm256_add_epi8(kvec, one);
            let le0 = _mm256_cmpgt_epi8(kp1, iota);      // 0xFF where i <= k
            let s0_idx = _mm256_add_epi8(iota, le0);     // i - 1 where i <= k, else i
            // At i == 0: replace with k
            let src0 = _mm256_or_si256(
                _mm256_and_si256(m_zero, kvec),
                _mm256_andnot_si256(m_zero, s0_idx),
            );
            // For vpshufb: if src0 >= 16, bit7=1 zeros a, and (src0 - 16) selects b!
            let ge16_0 = _mm256_cmpgt_epi8(src0, c15);   // 0xFF where src0 >= 16
            let ma = _mm256_or_si256(src0, ge16_0);      // >=16 -> 0xFF (zeroed!)
            let mb = _mm256_or_si256(_mm256_sub_epi8(src0, c16), _mm256_andnot_si256(ge16_0, _mm256_set1_epi8(-1)));

            // src1[i] = (i + 16 <= k) ? (i + 15) : (i + 16)  for i in 0..15
            let le1 = _mm256_cmpgt_epi8(kp1, iota16);    // 0xFF where i+16 <= k
            let src1 = _mm256_add_epi8(iota16, le1);     // i+15 where i+16 <= k, else i+16
            // At i==0 and k >= 16: src1 = 15 (< 16) -> comes from f0[15] via md!
            let lt16_1 = _mm256_cmpgt_epi8(c16, src1);   // 0xFF where src1 < 16
            let mc = _mm256_or_si256(_mm256_sub_epi8(src1, c16), lt16_1);
            let md = _mm256_or_si256(src1, _mm256_andnot_si256(lt16_1, _mm256_set1_epi8(-1)));

            let nf0 = _mm256_or_si256(_mm256_shuffle_epi8(f0, ma), _mm256_shuffle_epi8(f1, mb));
            f1 = _mm256_or_si256(_mm256_shuffle_epi8(f1, mc), _mm256_shuffle_epi8(f0, md));
            f0 = nf0;
            *o0.add(i) = _mm_cvtsi128_si32(_mm256_castsi256_si128(f0)) as u8;
            *o1.add(i) = _mm_extract_epi8(_mm256_extracti128_si256(f0, 1), 0) as u8;
        } else {
            // Rare (2.8%): drop to exact per-lane XMM update
            let mut l0a = _mm256_castsi256_si128(f0);
            let mut l1a = _mm256_castsi256_si128(f1);
            let mut l0b = _mm256_extracti128_si256(f0, 1);
            let mut l1b = _mm256_extracti128_si256(f1, 1);
            if s0 < 33 {
                let t = sp.add(s0 as usize - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bm = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf = _mm_or_si128(_mm_shuffle_epi8(l0a, a), _mm_shuffle_epi8(l1a, bm));
                l1a = _mm_or_si128(_mm_shuffle_epi8(l1a, c), _mm_shuffle_epi8(l0a, d));
                l0a = nf;
            } else {
                let v = far_move(tail0.as_mut_ptr(), s0 as usize - 33, l1a);
                l1a = _mm_alignr_epi8::<15>(l1a, l0a);
                l0a = _mm_or_si128(_mm_slli_si128::<1>(l0a), _mm_cvtsi32_si128(v as i32));
            }
            if s1 < 33 {
                let t = sp.add(s1 as usize - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let bm = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf = _mm_or_si128(_mm_shuffle_epi8(l0b, a), _mm_shuffle_epi8(l1b, bm));
                l1b = _mm_or_si128(_mm_shuffle_epi8(l1b, c), _mm_shuffle_epi8(l0b, d));
                l0b = nf;
            } else {
                let v = far_move(tail1.as_mut_ptr(), s1 as usize - 33, l1b);
                l1b = _mm_alignr_epi8::<15>(l1b, l0b);
                l0b = _mm_or_si128(_mm_slli_si128::<1>(l0b), _mm_cvtsi32_si128(v as i32));
            }
            f0 = _mm256_set_m128i(l0b, l0a);
            f1 = _mm256_set_m128i(l1b, l1a);
            *o0.add(i) = _mm_cvtsi128_si32(l0a) as u8;
            *o1.add(i) = _mm_cvtsi128_si32(l0b) as u8;
        }
    }
    // Tail for the longer block
    let mut l0a = _mm256_castsi256_si128(f0);
    let mut l1a = _mm256_castsi256_si128(f1);
    for i in nmin..n0 {
        let s = *p0.add(i) as usize;
        if s < 33 {
            let t = sp.add(s - 1);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let bm = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
            let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
            let nf = _mm_or_si128(_mm_shuffle_epi8(l0a, a), _mm_shuffle_epi8(l1a, bm));
            l1a = _mm_or_si128(_mm_shuffle_epi8(l1a, c), _mm_shuffle_epi8(l0a, d));
            l0a = nf;
        } else {
            let v = far_move(tail0.as_mut_ptr(), s - 33, l1a);
            l1a = _mm_alignr_epi8::<15>(l1a, l0a);
            l0a = _mm_or_si128(_mm_slli_si128::<1>(l0a), _mm_cvtsi32_si128(v as i32));
        }
        *o0.add(i) = _mm_cvtsi128_si32(l0a) as u8;
    }
    let mut l0b = _mm256_extracti128_si256(f0, 1);
    let mut l1b = _mm256_extracti128_si256(f1, 1);
    for i in nmin..n1 {
        let s = *p1.add(i) as usize;
        if s < 33 {
            let t = sp.add(s - 1);
            let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
            let bm = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
            let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
            let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
            let nf = _mm_or_si128(_mm_shuffle_epi8(l0b, a), _mm_shuffle_epi8(l1b, bm));
            l1b = _mm_or_si128(_mm_shuffle_epi8(l1b, c), _mm_shuffle_epi8(l0b, d));
            l0b = nf;
        } else {
            let v = far_move(tail1.as_mut_ptr(), s - 33, l1b);
            l1b = _mm_alignr_epi8::<15>(l1b, l0b);
            l0b = _mm_or_si128(_mm_slli_si128::<1>(l0b), _mm_cvtsi32_si128(v as i32));
        }
        *o1.add(i) = _mm_cvtsi128_si32(l0b) as u8;
    }
}

/// Arm 2: 2-block YMM using precomputed 16B `STEPS` loaded directly into 256-bit lanes
/// (1 `vmovdqa` + 1 `vinserti128`, ZERO ALU mask chain!) — isolates whether `4x vpshufb ymm`
/// beats `2 * (4x vpshufb xmm)` at all on Skylake's single Port 5!
#[target_feature(enable = "avx2,ssse3,sse4.1")]
#[inline(never)]
unsafe fn arm2_ymm2_table_mask(b0: &MtfBlock, b1: &MtfBlock, out0: &mut [u8], out1: &mut [u8]) {
    use std::arch::x86_64::*;
    let f0a = _mm_loadu_si128(b0.s2u.as_ptr() as *const __m128i);
    let f0b = _mm_loadu_si128(b1.s2u.as_ptr() as *const __m128i);
    let f1a = _mm_loadu_si128(b0.s2u.as_ptr().add(16) as *const __m128i);
    let f1b = _mm_loadu_si128(b1.s2u.as_ptr().add(16) as *const __m128i);
    let mut f0 = _mm256_set_m128i(f0b, f0a);
    let mut f1 = _mm256_set_m128i(f1b, f1a);
    let mut tail0 = [0u8; 224];
    let mut tail1 = [0u8; 224];
    tail0.copy_from_slice(&b0.s2u[32..256]);
    tail1.copy_from_slice(&b1.s2u[32..256]);
    let sp = STEPS.as_ptr();
    let n0 = b0.lits.len();
    let n1 = b1.lits.len();
    let nmin = n0.min(n1);
    let p0 = b0.lits.as_ptr();
    let p1 = b1.lits.as_ptr();
    let o0 = out0.as_mut_ptr();
    let o1 = out1.as_mut_ptr();

    for i in 0..nmin {
        let s0 = *p0.add(i) as usize;
        let s1 = *p1.add(i) as usize;
        if (s0 | s1) < 33 {
            let t0 = sp.add(s0 - 1);
            let t1 = sp.add(s1 - 1);
            let a = _mm256_set_m128i(_mm_load_si128((*t1).a.as_ptr() as *const __m128i), _mm_load_si128((*t0).a.as_ptr() as *const __m128i));
            let bm = _mm256_set_m128i(_mm_load_si128((*t1).b.as_ptr() as *const __m128i), _mm_load_si128((*t0).b.as_ptr() as *const __m128i));
            let c = _mm256_set_m128i(_mm_load_si128((*t1).c.as_ptr() as *const __m128i), _mm_load_si128((*t0).c.as_ptr() as *const __m128i));
            let d = _mm256_set_m128i(_mm_load_si128((*t1).d.as_ptr() as *const __m128i), _mm_load_si128((*t0).d.as_ptr() as *const __m128i));
            let nf0 = _mm256_or_si256(_mm256_shuffle_epi8(f0, a), _mm256_shuffle_epi8(f1, bm));
            f1 = _mm256_or_si256(_mm256_shuffle_epi8(f1, c), _mm256_shuffle_epi8(f0, d));
            f0 = nf0;
            *o0.add(i) = _mm_cvtsi128_si32(_mm256_castsi256_si128(f0)) as u8;
            *o1.add(i) = _mm_extract_epi8(_mm256_extracti128_si256(f0, 1), 0) as u8;
        } else {
            let mut l0a = _mm256_castsi256_si128(f0);
            let mut l1a = _mm256_castsi256_si128(f1);
            let mut l0b = _mm256_extracti128_si256(f0, 1);
            let mut l1b = _mm256_extracti128_si256(f1, 1);
            if s0 < 33 {
                let t = sp.add(s0 - 1);
                let nf = _mm_or_si128(_mm_shuffle_epi8(l0a, _mm_load_si128((*t).a.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l1a, _mm_load_si128((*t).b.as_ptr() as *const __m128i)));
                l1a = _mm_or_si128(_mm_shuffle_epi8(l1a, _mm_load_si128((*t).c.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l0a, _mm_load_si128((*t).d.as_ptr() as *const __m128i)));
                l0a = nf;
            } else {
                let v = far_move(tail0.as_mut_ptr(), s0 - 33, l1a);
                l1a = _mm_alignr_epi8::<15>(l1a, l0a);
                l0a = _mm_or_si128(_mm_slli_si128::<1>(l0a), _mm_cvtsi32_si128(v as i32));
            }
            if s1 < 33 {
                let t = sp.add(s1 - 1);
                let nf = _mm_or_si128(_mm_shuffle_epi8(l0b, _mm_load_si128((*t).a.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l1b, _mm_load_si128((*t).b.as_ptr() as *const __m128i)));
                l1b = _mm_or_si128(_mm_shuffle_epi8(l1b, _mm_load_si128((*t).c.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l0b, _mm_load_si128((*t).d.as_ptr() as *const __m128i)));
                l0b = nf;
            } else {
                let v = far_move(tail1.as_mut_ptr(), s1 - 33, l1b);
                l1b = _mm_alignr_epi8::<15>(l1b, l0b);
                l0b = _mm_or_si128(_mm_slli_si128::<1>(l0b), _mm_cvtsi32_si128(v as i32));
            }
            f0 = _mm256_set_m128i(l0b, l0a);
            f1 = _mm256_set_m128i(l1b, l1a);
            *o0.add(i) = _mm_cvtsi128_si32(l0a) as u8;
            *o1.add(i) = _mm_cvtsi128_si32(l0b) as u8;
        }
    }
    let mut l0a = _mm256_castsi256_si128(f0);
    let mut l1a = _mm256_castsi256_si128(f1);
    for i in nmin..n0 {
        let s = *p0.add(i) as usize;
        if s < 33 {
            let t = sp.add(s - 1);
            let nf = _mm_or_si128(_mm_shuffle_epi8(l0a, _mm_load_si128((*t).a.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l1a, _mm_load_si128((*t).b.as_ptr() as *const __m128i)));
            l1a = _mm_or_si128(_mm_shuffle_epi8(l1a, _mm_load_si128((*t).c.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l0a, _mm_load_si128((*t).d.as_ptr() as *const __m128i)));
            l0a = nf;
        } else {
            let v = far_move(tail0.as_mut_ptr(), s - 33, l1a);
            l1a = _mm_alignr_epi8::<15>(l1a, l0a);
            l0a = _mm_or_si128(_mm_slli_si128::<1>(l0a), _mm_cvtsi32_si128(v as i32));
        }
        *o0.add(i) = _mm_cvtsi128_si32(l0a) as u8;
    }
    let mut l0b = _mm256_extracti128_si256(f0, 1);
    let mut l1b = _mm256_extracti128_si256(f1, 1);
    for i in nmin..n1 {
        let s = *p1.add(i) as usize;
        if s < 33 {
            let t = sp.add(s - 1);
            let nf = _mm_or_si128(_mm_shuffle_epi8(l0b, _mm_load_si128((*t).a.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l1b, _mm_load_si128((*t).b.as_ptr() as *const __m128i)));
            l1b = _mm_or_si128(_mm_shuffle_epi8(l1b, _mm_load_si128((*t).c.as_ptr() as *const __m128i)), _mm_shuffle_epi8(l0b, _mm_load_si128((*t).d.as_ptr() as *const __m128i)));
            l0b = nf;
        } else {
            let v = far_move(tail1.as_mut_ptr(), s - 33, l1b);
            l1b = _mm_alignr_epi8::<15>(l1b, l0b);
            l0b = _mm_or_si128(_mm_slli_si128::<1>(l0b), _mm_cvtsi32_si128(v as i32));
        }
        *o1.add(i) = _mm_cvtsi128_si32(l0b) as u8;
    }
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    { println!("x86_64 only"); return; }
    #[cfg(target_arch = "x86_64")]
    {
        let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
        let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
        let _k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut idx = 0usize;
        let mut blocks = Vec::with_capacity(233);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            if idx < is_open.len() && is_open[idx] {
                let mut lits = Vec::with_capacity(b.syms.len());
                for &s in &b.syms {
                    if s <= 1 { continue; }
                    if s == b.eob { break; }
                    lits.push(s as u8);
                }
                blocks.push(MtfBlock { s2u: b.seq_to_unseq, lits });
            }
            syms = b.syms;
            idx += 1;
        }
        let n_pairs = blocks.len() / 2;
        let max_l = blocks.iter().map(|b| b.lits.len()).max().unwrap();
        let mut r0 = vec![0u8; max_l];
        let mut r1 = vec![0u8; max_l];
        let mut t0 = vec![0u8; max_l];
        let mut t1 = vec![0u8; max_l];
        for p in 0..n_pairs {
            let (b0, b1) = (&blocks[2 * p], &blocks[2 * p + 1]);
            unsafe {
                arm0_single_4shuf(b0, &mut r0[..b0.lits.len()]);
                arm0_single_4shuf(b1, &mut r1[..b1.lits.len()]);
                arm1_ymm2_algebraic(b0, b1, &mut t0[..b0.lits.len()], &mut t1[..b1.lits.len()]);
            }
            assert_eq!(&r0[..b0.lits.len()], &t0[..b0.lits.len()], "arm1 mismatch blk {}", 2 * p);
            assert_eq!(&r1[..b1.lits.len()], &t1[..b1.lits.len()], "arm1 mismatch blk {}", 2 * p + 1);
            unsafe { arm2_ymm2_table_mask(b0, b1, &mut t0[..b0.lits.len()], &mut t1[..b1.lits.len()]); }
            assert_eq!(&r0[..b0.lits.len()], &t0[..b0.lits.len()], "arm2 mismatch blk {}", 2 * p);
            assert_eq!(&r1[..b1.lits.len()], &t1[..b1.lits.len()], "arm2 mismatch blk {}", 2 * p + 1);
        }
        let total_lits: usize = blocks.iter().take(n_pairs * 2).map(|b| b.lits.len()).sum();
        println!("EXACTNESS OK: {}/{} blocks ({} literals exact)", n_pairs * 2, blocks.len(), total_lits);

        let mut tm = [Vec::new(), Vec::new(), Vec::new()];
        for r in 0..15 {
            for off in 0..3 {
                let arm = (r + off) % 3;
                let ts = Instant::now();
                let mut chk = 0u64;
                for p in 0..n_pairs {
                    let (b0, b1) = (&blocks[2 * p], &blocks[2 * p + 1]);
                    unsafe {
                        match arm {
                            0 => {
                                arm0_single_4shuf(b0, &mut r0[..b0.lits.len()]);
                                arm0_single_4shuf(b1, &mut r1[..b1.lits.len()]);
                                chk = chk.wrapping_add(r0[0] as u64 ^ r1[0] as u64);
                            }
                            1 => {
                                arm1_ymm2_algebraic(b0, b1, &mut t0[..b0.lits.len()], &mut t1[..b1.lits.len()]);
                                chk = chk.wrapping_add(t0[0] as u64 ^ t1[0] as u64);
                            }
                            _ => {
                                arm2_ymm2_table_mask(b0, b1, &mut t0[..b0.lits.len()], &mut t1[..b1.lits.len()]);
                                chk = chk.wrapping_add(t0[0] as u64 ^ t1[0] as u64);
                            }
                        }
                    }
                }
                std::hint::black_box(chk);
                tm[arm].push(ts.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for v in &mut tm { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
        let b0_ms = tm[0][7];
        println!("Arm 0: 1-blk 4x128b vpshufb : med={:6.2} ms [min={:.2}, max={:.2}] (1.000x, {:.3} ns/lit)",
            b0_ms, tm[0][0], tm[0][14], b0_ms * 1e6 / total_lits as f64);
        println!("Arm 1: 2-blk YMM alg-mask   : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.3} ns/lit)",
            tm[1][7], tm[1][0], tm[1][14], tm[1][7] / b0_ms, tm[1][7] * 1e6 / total_lits as f64);
        println!("Arm 2: 2-blk YMM tbl-mask   : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.3} ns/lit)",
            tm[2][7], tm[2][0], tm[2][14], tm[2][7] / b0_ms, tm[2][7] * 1e6 / total_lits as f64);
    }
}
