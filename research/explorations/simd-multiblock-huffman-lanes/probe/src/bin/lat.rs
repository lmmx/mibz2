//! Dependent-chain latency of the lookup primitives the lane decoder relies on (ns/step):
//! scalar L1 load, AVX2 vpgatherdd (8 x u32), and the same gather emulated by 8 scalar loads.
//! Table sizes 4 KiB (L1) and 256 KiB (L2). Research only.
use std::arch::x86_64::*;
use std::hint::black_box;
use std::time::Instant;

#[target_feature(enable = "avx2")]
unsafe fn gather_chain(t: &[u32], n: usize, mask: u32) -> u32 {
    let mut idx = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let m = _mm256_set1_epi32(mask as i32);
    for _ in 0..n {
        let e = _mm256_i32gather_epi32::<4>(t.as_ptr() as *const i32, idx);
        idx = _mm256_and_si256(e, m);
    }
    _mm256_extract_epi32::<0>(idx) as u32
}
#[target_feature(enable = "avx2")]
unsafe fn emu_chain(t: &[u32], n: usize, mask: u32) -> u32 {
    let mut idx = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let m = _mm256_set1_epi32(mask as i32);
    let p = t.as_ptr();
    for _ in 0..n {
        let mut ix = [0u32; 8];
        _mm256_storeu_si256(ix.as_mut_ptr() as *mut __m256i, idx);
        let e = _mm256_setr_epi32(
            *p.add(ix[0] as usize) as i32, *p.add(ix[1] as usize) as i32,
            *p.add(ix[2] as usize) as i32, *p.add(ix[3] as usize) as i32,
            *p.add(ix[4] as usize) as i32, *p.add(ix[5] as usize) as i32,
            *p.add(ix[6] as usize) as i32, *p.add(ix[7] as usize) as i32,
        );
        idx = _mm256_and_si256(e, m);
    }
    _mm256_extract_epi32::<0>(idx) as u32
}
fn scalar_chain(t: &[u32], n: usize, mask: u32) -> u32 {
    let mut i = 0u32;
    for _ in 0..n {
        i = unsafe { *t.get_unchecked(i as usize) } & mask;
    }
    i
}
fn main() {
    let n = 20_000_000usize;
    for &kib in &[4usize, 256] {
        let len = kib * 256;
        let mut s = 0x9e3779b97f4a7c15u64;
        let t: Vec<u32> = (0..len)
            .map(|_| {
                s ^= s << 13; s ^= s >> 7; s ^= s << 17;
                (s % len as u64) as u32
            })
            .collect();
        let mask = (len - 1) as u32;
        for _ in 0..2 {
            let t0 = Instant::now();
            black_box(scalar_chain(&t, n, mask));
            let a = t0.elapsed().as_secs_f64() * 1e9 / n as f64;
            let t0 = Instant::now();
            black_box(unsafe { gather_chain(&t, n, mask) });
            let b = t0.elapsed().as_secs_f64() * 1e9 / n as f64;
            let t0 = Instant::now();
            black_box(unsafe { emu_chain(&t, n, mask) });
            let c = t0.elapsed().as_secs_f64() * 1e9 / n as f64;
            println!("table {kib} KiB: scalar load {a:.2} ns/step, vpgatherdd x8 {b:.2} ns/step, emulated x8 {c:.2} ns/step");
        }
    }
}
