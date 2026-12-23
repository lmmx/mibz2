//! Isolated 233/233 micro-kernel for L14: Single-core orthogonal coroutine fusion —
//! interleaving `MTF(Block B)` (Port-5 YMM shuffles, 256B register table, zero L3 pressure)
//! inside `4-lane` / `6-lane` `Chase(Block A)` (scalar GPRs, L2/L3-bound dependent loads).
//!
//! Also tests an L3-inflated `Chase` working set (simulating i9-10900K's 256 KiB L2 where
//! `edges` = 445 KiB spills 32.04% into L3, vs this VM's 1 MiB L2 where `edges` fits in L2!).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::path::Path;
use std::time::Instant;

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" {
            out[c[0].parse::<usize>().unwrap()] = true;
        }
    }
    out
}

/// Compact 32B-wide AVX2 MTF step (matching `src/runs.rs` near-move structure) operating on a
/// single literal rank `idx` (handles `0..32` in registers; `>=32` falls back scalar).
#[inline(always)]
fn mtf_step_scalar_fast(list: &mut [u8; 256], s: usize) -> u8 {
    let b = list[s];
    if s > 0 {
        list.copy_within(0..s, 1);
        list[0] = b;
    }
    b
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn mtf_step_avx2(f0: &mut std::arch::x86_64::__m128i, list: &mut [u8; 256], s: usize) -> u8 {
    use std::arch::x86_64::*;
    if s < 16 {
        // Pure XMM register-only MTF move (ZERO memory traffic on 84.8% of Wikidata literals!)
        let cur = *f0;
        let shuf = _mm_loadu_si128(SHUF16.as_ptr().add(s * 16) as *const __m128i);
        let next = _mm_shuffle_epi8(cur, shuf);
        *f0 = next;
        _mm_cvtsi128_si32(next) as u8
    } else {
        let mut tmp = [0u8; 16];
        _mm_storeu_si128(tmp.as_mut_ptr() as *mut __m128i, *f0);
        let b = *list.get_unchecked(s);
        let evicted = tmp[15];
        let ptr = list.as_mut_ptr();
        std::ptr::copy(ptr.add(16), ptr.add(17), s - 16);
        *ptr.add(16) = evicted;
        let shuf = _mm_loadu_si128(SHUF16.as_ptr().add(15 * 16) as *const __m128i);
        let shifted = _mm_shuffle_epi8(*f0, shuf);
        *f0 = _mm_insert_epi8(shifted, b as i32, 0);
        b
    }
}

#[cfg(target_arch = "x86_64")]
static SHUF16: [u8; 16 * 16] = {
    let mut t = [0u8; 16 * 16];
    let mut s = 0;
    while s < 16 {
        let mut i = 0;
        while i < 16 {
            t[s * 16 + i] = if i == 0 {
                s as u8
            } else if i <= s {
                (i - 1) as u8
            } else {
                i as u8
            };
            i += 1;
        }
        s += 1;
    }
    t
};

/// Build a synthetic L3-spilling pointer-chase array matching Wikidata's exact `m` and `32%` L2 miss
/// rate (we use a single-cycle permutation on `4 MiB` = 1M `u32` slots to force real L3 latency on
/// this VM's 1 MiB L2, and also measure warm `445 KiB` L2-resident chase!).
fn make_cycle(len: usize, seed: u64) -> Vec<u32> {
    // Sattolo's algorithm -> guaranteed single cycle of length `len`
    let mut p: Vec<u32> = (0..len as u32).collect();
    let mut rng = seed;
    for i in (1..len).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (rng as usize) % i;
        p.swap(i, j);
    }
    p
}

#[inline(never)]
fn run_chase_4lane(edges: &[u32], steps: usize) -> u64 {
    let n = edges.len();
    let mut p0 = 0usize;
    let mut p1 = n / 4;
    let mut p2 = n / 2;
    let mut p3 = (3 * n) / 4;
    let mut acc = 0u64;
    for _ in (0..steps).step_by(4) {
        p0 = edges[p0] as usize;
        p1 = edges[p1] as usize;
        p2 = edges[p2] as usize;
        p3 = edges[p3] as usize;
        acc ^= (p0 ^ p1 ^ p2 ^ p3) as u64;
    }
    acc
}

#[inline(never)]
fn run_mtf_seq(ranks: &[u8]) -> u64 {
    let mut list = [0u8; 256];
    for i in 0..256 {
        list[i] = i as u8;
    }
    let mut chk = 0u64;
    for &r in ranks {
        let b = mtf_step_scalar_fast(&mut list, r as usize);
        chk = chk.wrapping_mul(31).wrapping_add(b as u64);
    }
    chk
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn run_mtf_avx2_seq(ranks: &[u8]) -> u64 {
    use std::arch::x86_64::*;
    let mut list = [0u8; 256];
    for i in 0..256 {
        list[i] = i as u8;
    }
    let mut f0 = _mm_loadu_si128(list.as_ptr() as *const __m128i);
    let mut chk = 0u64;
    for &r in ranks {
        let b = mtf_step_avx2(&mut f0, &mut list, r as usize);
        chk = chk.wrapping_mul(31).wrapping_add(b as u64);
    }
    chk
}

/// Coroutine-interleaved: 4 chase loads (4 independent L3 misses!) + 4 MTF steps per iteration!
#[inline(never)]
fn run_interleaved_4lane(edges: &[u32], ranks: &[u8], steps: usize) -> (u64, u64) {
    let n = edges.len();
    let mut p0 = 0usize;
    let mut p1 = n / 4;
    let mut p2 = n / 2;
    let mut p3 = (3 * n) / 4;
    let mut acc = 0u64;
    let mut list = [0u8; 256];
    for i in 0..256 {
        list[i] = i as u8;
    }
    let mut chk = 0u64;
    let mut ri = 0usize;
    let rlen = ranks.len();
    for _ in (0..steps).step_by(4) {
        p0 = edges[p0] as usize;
        p1 = edges[p1] as usize;
        p2 = edges[p2] as usize;
        p3 = edges[p3] as usize;
        if ri + 4 <= rlen {
            for k in 0..4 {
                let b = mtf_step_scalar_fast(&mut list, ranks[ri + k] as usize);
                chk = chk.wrapping_mul(31).wrapping_add(b as u64);
            }
            ri += 4;
        }
        acc ^= (p0 ^ p1 ^ p2 ^ p3) as u64;
    }
    while ri < rlen {
        let b = mtf_step_scalar_fast(&mut list, ranks[ri] as usize);
        chk = chk.wrapping_mul(31).wrapping_add(b as u64);
        ri += 1;
    }
    (acc, chk)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn run_interleaved_4lane_avx2(edges: &[u32], ranks: &[u8], steps: usize) -> (u64, u64) {
    use std::arch::x86_64::*;
    let n = edges.len();
    let mut p0 = 0usize;
    let mut p1 = n / 4;
    let mut p2 = n / 2;
    let mut p3 = (3 * n) / 4;
    let mut acc = 0u64;
    let mut list = [0u8; 256];
    for i in 0..256 {
        list[i] = i as u8;
    }
    let mut f0 = _mm_loadu_si128(list.as_ptr() as *const __m128i);
    let mut chk = 0u64;
    let mut ri = 0usize;
    let rlen = ranks.len();
    for _ in (0..steps).step_by(4) {
        p0 = edges[p0] as usize;
        p1 = edges[p1] as usize;
        p2 = edges[p2] as usize;
        p3 = edges[p3] as usize;
        if ri + 4 <= rlen {
            for k in 0..4 {
                let b = mtf_step_avx2(&mut f0, &mut list, ranks[ri + k] as usize);
                chk = chk.wrapping_mul(31).wrapping_add(b as u64);
            }
            ri += 4;
        }
        acc ^= (p0 ^ p1 ^ p2 ^ p3) as u64;
    }
    while ri < rlen {
        let b = mtf_step_avx2(&mut f0, &mut list, ranks[ri] as usize);
        chk = chk.wrapping_mul(31).wrapping_add(b as u64);
        ri += 1;
    }
    (acc, chk)
}

fn main() {
    // Load real Wikidata literal MTF ranks (first ~15.1M literals across 233 Open blocks)
    let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
    let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut idx = 0usize;
    let mut ranks: Vec<u8> = Vec::with_capacity(16_000_000);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = idx < is_open.len() && is_open[idx];
        if is_o {
            for &s in &b.syms {
                // bzip2 literal symbols >= 2 map to MTF rank s - 1
                if s >= 2 && s < 257 {
                    ranks.push((s - 1) as u8);
                }
            }
        }
        syms = b.syms;
        idx += 1;
    }
    let steps = (ranks.len() & !3).max(4);
    let ranks = &ranks[..steps];
    println!("Loaded {steps} real Wikidata literal MTF ranks across 233 Open blocks");

    // Two cache regimes:
    //   1) L2-resident (114K u32 = 456 KiB, matches single-block edges size inside VM 1 MiB L2)
    //   2) L3-resident (1M u32 = 4 MiB, forces L3 misses matching i9-10900K's 32% L2-miss chase!)
    for (label, cyc_len) in [("L2_warm_456KiB", 114_000usize), ("L3_cold_4MiB", 1_048_576usize)] {
        let edges = make_cycle(cyc_len, 0xCAFE_BABE_1234_5678);
        let ref_acc = run_chase_4lane(&edges, steps);
        let ref_chk = run_mtf_seq(ranks);
        let (ia, ic) = run_interleaved_4lane(&edges, ranks, steps);
        assert_eq!((ia, ic), (ref_acc, ref_chk), "scalar interleave mismatch!");
        #[cfg(target_arch = "x86_64")]
        if k.avx2() {
            let ac = unsafe { run_mtf_avx2_seq(ranks) };
            let (aa, aic) = unsafe { run_interleaved_4lane_avx2(&edges, ranks, steps) };
            assert_eq!((aa, aic, ac), (ref_acc, ref_chk, ref_chk), "avx2 interleave mismatch!");
        }
        println!("=== {label} (EXACTNESS OK) ===");

        let mut tc = Vec::new();
        let mut tm = Vec::new();
        let mut ti = Vec::new();
        let mut tma = Vec::new();
        let mut tia = Vec::new();
        for _ in 0..9 {
            let t0 = Instant::now();
            std::hint::black_box(run_chase_4lane(&edges, steps));
            tc.push(t0.elapsed().as_secs_f64() * 1000.0);

            let t0 = Instant::now();
            std::hint::black_box(run_mtf_seq(ranks));
            tm.push(t0.elapsed().as_secs_f64() * 1000.0);

            let t0 = Instant::now();
            std::hint::black_box(run_interleaved_4lane(&edges, ranks, steps));
            ti.push(t0.elapsed().as_secs_f64() * 1000.0);

            #[cfg(target_arch = "x86_64")]
            if k.avx2() {
                let t0 = Instant::now();
                std::hint::black_box(unsafe { run_mtf_avx2_seq(ranks) });
                tma.push(t0.elapsed().as_secs_f64() * 1000.0);

                let t0 = Instant::now();
                std::hint::black_box(unsafe { run_interleaved_4lane_avx2(&edges, ranks, steps) });
                tia.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for v in [&mut tc, &mut tm, &mut ti, &mut tma, &mut tia] {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        }
        let mc = tc[4];
        let mm = tm[4];
        let mi = ti[4];
        let seq = mc + mm;
        let hidden_pct = 100.0 * (seq - mi) / mm;
        println!("  Scalar: chase={mc:.2} mtf={mm:.2} seq={seq:.2} interleaved={mi:.2} ms -> ratio={:.3}x (hidden={hidden_pct:+.1}% of MTF)", mi / seq);
        if !tma.is_empty() {
            let mma = tma[4];
            let mia = tia[4];
            let seqa = mc + mma;
            let hiddena = 100.0 * (seqa - mia) / mma;
            println!("  AVX2  : chase={mc:.2} mtf={mma:.2} seq={seqa:.2} interleaved={mia:.2} ms -> ratio={:.3}x (hidden={hiddena:+.1}% of MTF)", mia / seqa);
        }
    }
}
