//! Real-data kernel `k_b3_pass1`: 233 Open Wikidata blocks (`16,320,934` records).
//! Compares exact `OutQ16` / `FlatQ16` queue + `thin[256]` + `m` parity:
//!   Arm 0: Shipped-style scalar per-record `Slot8` + AVX2 `write_iota16`
//!   Arm 1: AVX2 16-wide parallel-prefix `(N, +)` `m`-rank + `thick_mask` + `w==1` scalar-u16 fast path

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;

struct P1Block {
    recs: Vec<u16>,
    p: u32,
    thin_cnt: [u32; 256],
    m: u32,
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

fn build_p1_block(l: &[u8], p: u32) -> P1Block {
    let mut recs = Vec::new();
    let mut thin_cnt = [0u32; 256];
    let mut m = 0u32;
    let mut i = 0usize;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c { j += 1; }
        let w = (j - i) as u32;
        if w <= LIMIT {
            thin_cnt[c as usize] += w;
            m += w;
            recs.push(((c as u16) << 8) | (w as u16));
        } else if p >= i as u32 && p < j as u32 {
            let left = p - i as u32;
            let right = (j as u32) - (p + 1);
            if left > 0 {
                let mut lrem = left;
                while lrem > 0 {
                    let t = lrem.min(127);
                    recs.push(((c as u16) << 8) | (t.max(17) as u16));
                    lrem -= t;
                }
            }
            recs.push(((c as u16) << 8) | 1);
            thin_cnt[c as usize] += 1;
            m += 1;
            if right > 0 {
                let mut rrem = right;
                while rrem > 0 {
                    let t = rrem.min(127);
                    recs.push(((c as u16) << 8) | (t.max(17) as u16));
                    rrem -= t;
                }
            }
        } else {
            let mut rem = w;
            while rem > 0 {
                let t = rem.min(127);
                recs.push(((c as u16) << 8) | (t.max(17) as u16));
                rem -= t;
            }
        }
        i = j;
    }
    P1Block { recs, p, thin_cnt, m }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn arm0_scalar_pass1(b: &P1Block, qbuf: &mut [u16]) -> (u32, u32) {
    use std::arch::x86_64::*;
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        cur[a] = acc;
        if b.thin_cnt[a] > 0 { acc += b.thin_cnt[a] + 16; }
    }
    let iota = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let qp = qbuf.as_mut_ptr();
    let mut m = 0u32;
    let mut strips = 0u32;
    for &rec in &b.recs {
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if w <= LIMIT {
            let c = *cur.get_unchecked(a);
            let v = _mm256_add_epi16(_mm256_set1_epi16(m as i16), iota);
            _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, v);
            *cur.get_unchecked_mut(a) = c + w;
            m += w;
        } else {
            strips += 1;
        }
    }
    (m, strips)
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn arm1_avx2_prefix16(b: &P1Block, qbuf: &mut [u16]) -> (u32, u32) {
    use std::arch::x86_64::*;
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        cur[a] = acc;
        if b.thin_cnt[a] > 0 { acc += b.thin_cnt[a] + 16; }
    }
    let iota = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let w_mask = _mm256_set1_epi16(0x00FF);
    let lim_v = _mm256_set1_epi16(LIMIT as i16);
    let one_v = _mm256_set1_epi16(1);
    let qp = qbuf.as_mut_ptr();
    let rp = b.recs.as_ptr();
    let n = b.recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut strips = 0u32;
    let mut ranks = [0u16; 16];
    let mut ws = [0u16; 16];
    let mut cs = [0u16; 16];

    while i + 16 <= n {
        let v = _mm256_loadu_si256(rp.add(i) as *const __m256i);
        let w = _mm256_and_si256(v, w_mask);
        let is_thick = _mm256_cmpgt_epi16(w, lim_v);
        let thick_bits = _mm256_movemask_epi8(is_thick) as u32;
        let is_w1 = _mm256_cmpeq_epi16(w, one_v);
        let w1_bits = _mm256_movemask_epi8(is_w1) as u32;

        // Zero thick lanes for thin-rank prefix sum
        let tw = _mm256_andnot_si256(is_thick, w);
        // Exclusive prefix sum within each 128-bit lane (Hillis-Steele 3 steps)
        let s1 = _mm256_add_epi16(tw, _mm256_slli_si256::<2>(tw));
        let s2 = _mm256_add_epi16(s1, _mm256_slli_si256::<4>(s1));
        let s3 = _mm256_add_epi16(s2, _mm256_slli_si256::<8>(s2));
        let lo_tot = _mm_extract_epi16(_mm256_castsi256_si128(s3), 7) as u16;
        let hi_tot = _mm_extract_epi16(_mm256_extracti128_si256(s3, 1), 7) as u16;
        let tot = lo_tot + hi_tot;
        let carry_hi = _mm256_set_m128i(_mm_set1_epi16(lo_tot as i16), _mm_setzero_si128());
        let incl = _mm256_add_epi16(s3, carry_hi);
        let excl = _mm256_add_epi16(_mm256_sub_epi16(incl, tw), _mm256_set1_epi16(m as i16));

        _mm256_storeu_si256(ranks.as_mut_ptr() as *mut __m256i, excl);
        _mm256_storeu_si256(ws.as_mut_ptr() as *mut __m256i, w);
        _mm256_storeu_si256(cs.as_mut_ptr() as *mut __m256i, _mm256_srli_epi16::<8>(v));

        if thick_bits == 0 {
            if w1_bits == 0xFFFF_FFFF {
                for k in 0..16 {
                    let a = cs[k] as usize;
                    let c = *cur.get_unchecked(a);
                    *qp.add(c as usize) = ranks[k];
                    *cur.get_unchecked_mut(a) = c + 1;
                }
            } else {
                for k in 0..16 {
                    let a = cs[k] as usize;
                    let wk = ws[k] as u32;
                    let c = *cur.get_unchecked(a);
                    if wk == 1 {
                        *qp.add(c as usize) = ranks[k];
                    } else {
                        let rv = _mm256_add_epi16(_mm256_set1_epi16(ranks[k] as i16), iota);
                        _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, rv);
                    }
                    *cur.get_unchecked_mut(a) = c + wk;
                }
            }
        } else {
            for k in 0..16 {
                let wk = ws[k] as u32;
                if wk <= LIMIT {
                    let a = cs[k] as usize;
                    let c = *cur.get_unchecked(a);
                    if wk == 1 {
                        *qp.add(c as usize) = ranks[k];
                    } else {
                        let rv = _mm256_add_epi16(_mm256_set1_epi16(ranks[k] as i16), iota);
                        _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, rv);
                    }
                    *cur.get_unchecked_mut(a) = c + wk;
                } else {
                    strips += 1;
                }
            }
        }
        m += tot as u32;
        i += 16;
    }
    while i < n {
        let rec = *rp.add(i);
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if w <= LIMIT {
            let c = *cur.get_unchecked(a);
            let rv = _mm256_add_epi16(_mm256_set1_epi16(m as i16), iota);
            _mm256_storeu_si256(qp.add(c as usize) as *mut __m256i, rv);
            *cur.get_unchecked_mut(a) = c + w;
            m += w;
        } else {
            strips += 1;
        }
        i += 1;
    }
    (m, strips)
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    { println!("x86_64 only"); return; }
    #[cfg(target_arch = "x86_64")]
    {
        let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
        let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut idx = 0usize;
        let mut blocks = Vec::with_capacity(233);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            let is_o = idx < is_open.len() && is_open[idx];
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            syms = b.syms;
            if is_o { blocks.push(build_p1_block(&ll, b.orig_ptr)); }
            idx += 1;
        }
        let _ = blocks[0].p;
        let mut q0 = vec![0u16; 1024 * 1024];
        let mut q1 = vec![0u16; 1024 * 1024];
        for (bi, blk) in blocks.iter().enumerate() {
            let r0 = unsafe { arm0_scalar_pass1(blk, &mut q0) };
            let r1 = unsafe { arm1_avx2_prefix16(blk, &mut q1) };
            assert_eq!(r0, r1, "stats mismatch blk {bi}");
            // Verify all written queue slots match
            let mut acc = 0usize;
            for a in 0..256 {
                if blk.thin_cnt[a] > 0 {
                    let len = blk.thin_cnt[a] as usize;
                    assert_eq!(&q0[acc..acc + len], &q1[acc..acc + len], "queue mismatch blk {bi} byte {a}");
                    acc += len + 16;
                }
            }
        }
        println!("EXACTNESS OK: 233/233 Open blocks bit-for-bit identical FlatQ16");

        let mut tm = [Vec::new(), Vec::new()];
        for r in 0..15 {
            let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
            for arm in order {
                let ts = Instant::now();
                let mut chk = 0u64;
                for blk in &blocks {
                    let (m, s) = unsafe {
                        if arm == 0 { arm0_scalar_pass1(blk, &mut q0) } else { arm1_avx2_prefix16(blk, &mut q1) }
                    };
                    chk = chk.wrapping_add(m as u64 ^ s as u64);
                }
                std::hint::black_box(chk);
                tm[arm].push(ts.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for v in &mut tm { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
        let recs: f64 = blocks.iter().map(|b| b.recs.len() as f64).sum();
        let b0 = tm[0][7];
        println!("Arm 0: scalar + iota16    : med={:6.2} ms [min={:.2}, max={:.2}] (1.000x, {:.3} ns/rec)",
            b0, tm[0][0], tm[0][14], b0 * 1e6 / recs);
        println!("Arm 1: AVX2 16w prefix    : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.3} ns/rec)",
            tm[1][7], tm[1][0], tm[1][14], tm[1][7] / b0, tm[1][7] * 1e6 / recs);
    }
}
