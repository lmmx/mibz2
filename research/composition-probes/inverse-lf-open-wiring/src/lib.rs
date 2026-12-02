#![forbid(unsafe_code)]

pub mod open;

/// Build bzip2-style CAP=127 run records `(byte << 8) | len` from an arbitrary column `l`.
pub fn records_of_column(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        let mut left = j - i;
        while left > 0 {
            let take = left.min(127);
            recs.push((u16::from(c) << 8) | take as u16);
            left -= take;
        }
        i = j;
    }
    recs
}

/// Plain inverse BWT reference (matches `src/open.rs`'s `b5::plain` on arbitrary columns,
/// valid BWT or multi-cycle/periodic).
pub fn plain_inverse(l: &[u8], p: u32) -> Vec<u8> {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut starts = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        starts[a] = sum;
        sum += counts[a];
    }
    let mut fl = vec![0u32; n];
    let mut cur = starts;
    for (j, &b) in l.iter().enumerate() {
        let f = cur[usize::from(b)] as usize;
        fl[f] = j as u32;
        cur[usize::from(b)] += 1;
    }
    let mut out = Vec::with_capacity(n);
    let mut row = p;
    for _ in 0..n {
        row = fl[row as usize];
        out.push(l[row as usize]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::open::{Kernel, WireMode};
    use super::*;
    use mibz2::block::Symbols;
    use mibz2::ErrorKind;

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0
        }
        fn range(&mut self, hi: usize) -> usize {
            (self.next() >> 33) as usize % hi
        }
    }

    #[test]
    fn exhaustive_binary_columns_n1_to_8() {
        let mut k = Kernel::default();
        let mut out_fwd = Vec::new();
        let mut out_inv = Vec::new();
        let mut checked = 0usize;
        for n in 1..=8usize {
            let mut l = vec![0u8; n];
            for bits in 0..(1u32 << n) {
                for (i, slot) in l.iter_mut().enumerate() {
                    *slot = ((bits >> i) & 1) as u8;
                }
                let recs = records_of_column(&l);
                for p in 0..n as u32 {
                    let want = plain_inverse(&l, p);
                    for &limit in &[1u32, 2, 3, 4, 8] {
                        out_fwd.clear();
                        k.run_fwd(&recs, n, p, limit, &mut out_fwd);
                        assert_eq!(
                            out_fwd, want,
                            "fwd binary n={n} bits={bits} p={p} L={limit}"
                        );
                        for &mode in &[
                            WireMode::Reread,
                            WireMode::ThinBufBranch,
                            WireMode::ThinBufVec4,
                            WireMode::ThinBufUncond8,
                        ] {
                            out_inv.clear();
                            out_inv.extend(want.iter().map(|b| !b));
                            k.run_inv(&recs, n, p, limit, mode, &mut out_inv);
                            assert_eq!(
                                out_inv, want,
                                "inv binary n={n} bits={bits} p={p} L={limit} mode={mode:?}"
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(checked, 71_720);
    }

    #[test]
    fn exhaustive_ternary_columns_n1_to_5() {
        let mut k = Kernel::default();
        let mut out_inv = Vec::new();
        let mut cols = 0usize;
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            let mut l = vec![0u8; n];
            for code in 0..total {
                let mut x = code;
                for slot in &mut l {
                    *slot = (x % 3) as u8;
                    x /= 3;
                }
                cols += 1;
                let recs = records_of_column(&l);
                for p in 0..n as u32 {
                    let want = plain_inverse(&l, p);
                    for &limit in &[1u32, 2, 4] {
                        for &mode in &[
                            WireMode::Reread,
                            WireMode::ThinBufBranch,
                            WireMode::ThinBufVec4,
                        ] {
                            out_inv.clear();
                            k.run_inv(&recs, n, p, limit, mode, &mut out_inv);
                            assert_eq!(out_inv, want, "ternary n={n} code={code} p={p} L={limit}");
                        }
                    }
                }
            }
        }
        assert_eq!(cols, 3 + 9 + 27 + 81 + 243);
    }

    #[test]
    fn seeded_large_multicycle_periodic_and_lanes_boundary() {
        let mut rng = Lcg(0x1f0a_2026_1202);
        let mut k = Kernel::default();
        let mut out_fwd = Vec::new();
        let mut out_inv = Vec::new();
        for case in 0..300usize {
            let n = match case % 5 {
                0 => 64 + rng.range(192),
                1 => 300 + rng.range(700),
                2 => 1024 + rng.range(2048),
                3 => 4096 + rng.range(4096), // crosses SLAB=4096 boundary in bwd_lanes!
                _ => 8192 + rng.range(8192), // multi-chunk + tails + periodic/long words
            };
            let alpha = match case % 4 {
                0 => 2,
                1 => 4,
                2 => 16,
                _ => 64,
            };
            let mut l = Vec::with_capacity(n);
            while l.len() < n {
                let c = (rng.range(alpha) as u8).wrapping_mul(3).wrapping_add(1);
                let run_len = if rng.range(5) == 0 {
                    1 + rng.range(64) // thick runs + long words
                } else {
                    1 + rng.range(6) // thin runs
                };
                let take = run_len.min(n - l.len());
                l.resize(l.len() + take, c);
            }
            let recs = records_of_column(&l);
            let p = rng.range(n) as u32;
            let limit = match case % 4 {
                0 => 4,
                1 => 16,
                2 => 24,
                _ => 32,
            };
            let want = plain_inverse(&l, p);
            out_fwd.clear();
            k.run_fwd(&recs, n, p, limit.min(16), &mut out_fwd);
            assert_eq!(out_fwd, want, "fwd case={case}");
            for &mode in &[
                WireMode::Reread,
                WireMode::ThinBufBranch,
                WireMode::ThinBufVec4,
            ] {
                out_inv.clear();
                out_inv.extend(want.iter().map(|b| !b));
                k.run_inv(&recs, n, p, limit, mode, &mut out_inv);
                assert_eq!(
                    out_inv, want,
                    "inv case={case} n={n} p={p} L={limit} mode={mode:?}"
                );
            }
        }
    }

    #[test]
    fn fused_mtf_error_and_non_injective_parity() {
        let mut k = Kernel::default();
        let mut out = Vec::new();
        // RunTooLong: 22+ consecutive RUNA/RUNB symbols exceed MAX_RUN_WEIGHT
        let bad_run = Symbols {
            syms: vec![0u16; 25],
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            orig_ptr: 0,
            max_len: 900_000,
            crc: 0,
            eob: 3,
        };
        assert_eq!(
            k.run_inv_fused_mtf(&bad_run, 16, WireMode::ThinBufVec4, &mut out)
                .unwrap_err(),
            ErrorKind::RunTooLong
        );

        // BlockTooLong: run exceeds max_len
        let too_long = Symbols {
            syms: vec![0, 0, 0, 0, 3], // run = 1+2+4+8 = 15, then eob=3
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            orig_ptr: 0,
            max_len: 10,
            crc: 0,
            eob: 3,
        };
        assert_eq!(
            k.run_inv_fused_mtf(&too_long, 16, WireMode::ThinBufVec4, &mut out)
                .unwrap_err(),
            ErrorKind::BlockTooLong
        );

        // BadOrigPtr: orig_ptr >= n
        let bad_ptr = Symbols {
            syms: vec![0, 2, 3], // 1 + 1 = 2 rows, then eob=3
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            orig_ptr: 2,
            max_len: 100,
            crc: 0,
            eob: 3,
        };
        assert_eq!(
            k.run_inv_fused_mtf(&bad_ptr, 16, WireMode::ThinBufVec4, &mut out)
                .unwrap_err(),
            ErrorKind::BadOrigPtr
        );

        // Non-injective seq_to_unseq (repeated byte values must merge into maximal runs identically)
        let mut seq = [0u8; 256];
        seq[0] = b'A';
        seq[1] = b'A';
        seq[2] = b'B';
        let non_inj = Symbols {
            syms: vec![0, 2, 0, 3, 2, 0, 4],
            seq_to_unseq: seq,
            orig_ptr: 1,
            max_len: 100,
            crc: 0,
            eob: 4,
        };
        let mut runs = mibz2::runs::Runs::default();
        let n = mibz2::runs::front(&non_inj, &mut runs, mibz2::Kernels::detect()).unwrap();
        let mut out_ref = Vec::new();
        let mut out_fused = Vec::new();
        k.run_fwd(runs.records(), n, non_inj.orig_ptr, 16, &mut out_ref);
        let (_, n2) = k
            .run_inv_fused_mtf(&non_inj, 16, WireMode::ThinBufVec4, &mut out_fused)
            .unwrap();
        assert_eq!(n2, n);
        assert_eq!(out_fused, out_ref);
    }
}
