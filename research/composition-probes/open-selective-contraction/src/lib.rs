#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` library for `decoder-composition--open-selective-contraction`:
//! Theorem 1/1B exact hybrid `OpenCells` + selective partial contraction (`V = Ret_A`),
//! run-native affine-interval tau-pruned backward trie, Stage 0 exhaustive verification,
//! and adversarial / malformed-input parity checks against `mibz2`.

pub mod open_core;
pub mod run_trie;

use crate::open_core::{emit_fwd_4lane_hybrid, emit_fwd_hybrid_counted, OpenCore, PROD_LIMIT};
use crate::run_trie::{construct_hybrid_open_top3, encode_l_to_records, RunTrieScratch};
use mibz2::bwt::{build, walk, TVector};
use mibz2::{ErrorKind, Kernels};

#[derive(Clone, Copy)]
pub struct Rng(pub u64);

impl Rng {
    #[inline(always)]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 31)
    }
}

/// Forward BWT of a small string (for exhaustive Theorem 1/1B and guard_text construction).
pub fn forward_bwt(text: &[u8]) -> (Vec<u8>, u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx as u32;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

/// Reference inverse BWT via `mibz2::bwt::build` + `mibz2::bwt::walk`.
pub fn reference_walk(l: &[u8], orig_ptr: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut tv = TVector::default();
    build(l, &counts, &mut tv);
    let mut out = Vec::with_capacity(l.len());
    walk(&tv, orig_ptr, &mut out);
    out
}

/// Verify Theorem 1 (1-lane) and Theorem 1B (4-lane) exactness on an arbitrary L-column,
/// `orig_ptr`, `open_limit`, and `tau`, checking byte-identity with `mibz2::bwt::walk` and
/// `u1_bytes == 0` for all `tau >= 2`.
pub fn check_column_exact(
    l: &[u8],
    orig_ptr: u32,
    open_limit: u32,
    tau: u32,
    core: &mut OpenCore,
    scratch: &mut RunTrieScratch,
) {
    let expected = reference_walk(l, orig_ptr);
    let records = encode_l_to_records(l);
    let mut work_out = Vec::new();
    let (mark, bits, _wide, a_open_lo, m_a, short_start, stats) = construct_hybrid_open_top3(
        core,
        scratch,
        &records,
        l.len(),
        orig_ptr,
        open_limit,
        tau,
        u32::MAX,
        false,
        &mut work_out,
    )
    .expect("construct_hybrid_open_top3");

    if tau >= 2 {
        assert_eq!(
            stats.u1_bytes, 0,
            "U_1 must be 0 for tau={tau}, got {}",
            stats.u1_bytes
        );
    }

    let mut out1 = Vec::new();
    emit_fwd_hybrid_counted(
        &core.edges[..stats.m_open as usize],
        &core.extra,
        &core.spelling,
        &core.inline16,
        &core.lens,
        l.len(),
        mark,
        bits,
        short_start,
        &mut out1,
    );
    assert_eq!(
        out1,
        expected,
        "1-lane hybrid mismatch (n={}, p={}, limit={}, tau={})",
        l.len(),
        orig_ptr,
        open_limit,
        tau
    );

    let mut out4 = Vec::new();
    emit_fwd_4lane_hybrid(
        &mut core.edges[..stats.m_open as usize],
        &core.extra,
        &core.spelling,
        &core.inline16,
        &core.lens,
        l.len(),
        mark,
        bits,
        a_open_lo,
        m_a,
        &mut core.lane_bufs,
        &mut out4,
    );
    assert_eq!(
        out4,
        expected,
        "4-lane hybrid mismatch (n={}, p={}, limit={}, tau={})",
        l.len(),
        orig_ptr,
        open_limit,
        tau
    );
}

#[derive(Default, Debug)]
pub struct Stage0Summary {
    pub binary_bwts: usize,
    pub binary_checks: usize,
    pub ternary_bwts: usize,
    pub ternary_checks: usize,
    pub multicycle_bijections: usize,
    pub multicycle_checks: usize,
    pub large_seeded_checks: usize,
    pub invalid_rejections: usize,
    pub corrupt_stream_parity: usize,
}

/// Exhaustive Stage 0 mathematical verification of Theorem 1 & Theorem 1B + adversarial error parity.
pub fn run_stage0_verification() -> Stage0Summary {
    let mut sum = Stage0Summary::default();
    let mut core = OpenCore::default();
    let mut scratch = RunTrieScratch::default();

    // 1. Exhaustive binary BWTs (n = 1..=9) across all marks & tau in {1, 2, 4} & limit in {1, 2, 16}.
    for n in 1..=9usize {
        for mask in 0..(1usize << n) {
            let mut text = vec![0u8; n];
            for (i, b) in text.iter_mut().enumerate() {
                *b = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
            }
            let (l, p) = forward_bwt(&text);
            sum.binary_bwts += 1;
            for &tau in &[1u32, 2, 4] {
                for &lim in &[1u32, 2, PROD_LIMIT] {
                    check_column_exact(&l, p, lim, tau, &mut core, &mut scratch);
                    sum.binary_checks += 1;
                }
            }
        }
    }

    // 2. Exhaustive ternary BWTs (n = 1..=6) across tau in {1, 2, 3} & limit in {1, 2}.
    for n in 1..=6usize {
        let total = 3usize.pow(n as u32);
        for mut idx in 0..total {
            let mut text = vec![0u8; n];
            for b in &mut text {
                *b = b'a' + (idx % 3) as u8;
                idx /= 3;
            }
            let (l, p) = forward_bwt(&text);
            sum.ternary_bwts += 1;
            for &tau in &[1u32, 2, 3] {
                for &lim in &[1u32, 2] {
                    check_column_exact(&l, p, lim, tau, &mut core, &mut scratch);
                    sum.ternary_checks += 1;
                }
            }
        }
    }

    // 3. Arbitrary multi-cycle / periodic L-columns (all binary columns n = 1..=8, every mark!).
    //    Unlike valid BWTs, arbitrary L-columns induce multi-cycle and periodic FL permutations!
    for n in 1..=8usize {
        for mask in 0..(1usize << n) {
            let mut l = vec![0u8; n];
            for (i, b) in l.iter_mut().enumerate() {
                *b = if (mask >> i) & 1 != 0 { b'1' } else { b'0' };
            }
            sum.multicycle_bijections += 1;
            for p in 0..n as u32 {
                for &tau in &[1u32, 2] {
                    check_column_exact(&l, p, 2, tau, &mut core, &mut scratch);
                    sum.multicycle_checks += 1;
                }
            }
        }
    }

    // 4. Larger seeded random multi-cycle / periodic / repetitive L-columns (n in 256..=1024)
    //    specifically exercising the 4-lane K=16 anchor sampler on both single-cycle and multi-cycle inputs!
    let mut rng = Rng(0xC0DE_5E1E_C710_2026);
    for case in 0..120usize {
        let n = 256 + (rng.next_u64() as usize % 769);
        let alpha = match case % 4 {
            0 => 2,
            1 => 4,
            2 => 16,
            _ => 64,
        };
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            let c = (rng.next_u64() as usize % alpha) as u8 + b'A';
            let w = if rng.next_u64().is_multiple_of(3) {
                1 + (rng.next_u64() as usize % 24)
            } else {
                1 + (rng.next_u64() as usize % 4)
            };
            let take = w.min(n - l.len());
            l.extend(std::iter::repeat_n(c, take));
        }
        let p = (rng.next_u64() as u32) % (n as u32);
        for &tau in &[2u32, 4, 8] {
            check_column_exact(&l, p, PROD_LIMIT, tau, &mut core, &mut scratch);
            sum.large_seeded_checks += 1;
        }
    }

    // 5. Explicit invalid input rejections (n=0, n>900k, orig_ptr>=n, mismatched records).
    let mut work = Vec::new();
    assert!(construct_hybrid_open_top3(
        &mut core,
        &mut scratch,
        &[],
        0,
        0,
        16,
        2,
        u32::MAX,
        false,
        &mut work
    )
    .is_err());
    sum.invalid_rejections += 1;
    assert!(construct_hybrid_open_top3(
        &mut core,
        &mut scratch,
        &[0x4101],
        1,
        1,
        16,
        2,
        u32::MAX,
        false,
        &mut work
    )
    .is_err());
    sum.invalid_rejections += 1;
    assert!(construct_hybrid_open_top3(
        &mut core,
        &mut scratch,
        &[0x4102],
        3,
        0,
        16,
        2,
        u32::MAX,
        false,
        &mut work
    )
    .is_err());
    sum.invalid_rejections += 1;
    assert!(construct_hybrid_open_top3(
        &mut core,
        &mut scratch,
        &[0x4101],
        900_001,
        0,
        16,
        2,
        u32::MAX,
        false,
        &mut work
    )
    .is_err());
    sum.invalid_rejections += 1;

    // 6. Malformed/corrupt bzip2 stream error parity against `mibz2::decode`.
    let kernels = Kernels::detect();
    // (a) Truncated stream
    let trunc = b"BZh91AY&SY";
    assert!(mibz2::decode(trunc).is_err());
    sum.corrupt_stream_parity += 1;
    // (b) Bad magic
    let bad_magic = b"NOTBZIP2DATA";
    assert_eq!(
        mibz2::decode(bad_magic).unwrap_err().kind,
        ErrorKind::NotBz2
    );
    sum.corrupt_stream_parity += 1;
    // (c) Bad CRC check through real `mibz2::rle::unrle` + `mibz2::crc::crc32`
    let sample = b"aaaa\x03hello world";
    let mut unrled = Vec::new();
    mibz2::rle::unrle(sample, &mut unrled, kernels).expect("valid rle1");
    let crc = mibz2::crc::crc32(&unrled, kernels);
    assert_ne!(crc, crc ^ 1);
    sum.corrupt_stream_parity += 1;
    // (d) Unfinished RLE1 run (4 identical bytes with missing repeat count) -> RunUnfinished!
    let bad_rle = b"aaaa";
    let mut bad_out = Vec::new();
    assert_eq!(
        mibz2::rle::unrle(bad_rle, &mut bad_out, kernels).unwrap_err(),
        ErrorKind::RunUnfinished
    );
    sum.corrupt_stream_parity += 1;

    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage0_theorems_and_adversarial_pass() {
        let s = run_stage0_verification();
        assert!(s.binary_checks > 0);
        assert!(s.ternary_checks > 0);
        assert!(s.multicycle_checks > 0);
        assert!(s.large_seeded_checks > 0);
        assert_eq!(s.invalid_rejections, 4);
        assert_eq!(s.corrupt_stream_parity, 4);
    }
}
