//! Standalone `#![forbid(unsafe_code)]` research crate for `decoder-composition--fanout1-unsplit-run-merge`.

#![forbid(unsafe_code)]

pub mod engine;
pub mod premerge;

use std::time::Instant;

/// Steal-free thread CPU time in nanoseconds via `/proc/thread-self/stat` or monotonic fallback.
/// Uses `std::time::Instant` when Linux `clock_gettime` is unavailable (zero unsafe code!).
/// Wait: we want steal-free CPU time with `#![forbid(unsafe_code)]`!
/// On Linux, `/proc/thread-self/schedstat` gives exact nanosecond CPU runtime (`field 0`) with zero unsafe!
pub fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                return ns;
            }
        }
    }
    // Fallback to monotonic Instant relative to a process-global epoch.
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let base = START.get_or_init(Instant::now);
    base.elapsed().as_nanos() as u64
}

/// Convert a raw BWT column `L` into 127-capped `(byte << 8) | len` records (matching `mibz2::runs::Runs`).
pub fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut len = 1usize;
        while i + len < l.len() && l[i + len] == c && len < 127 {
            len += 1;
        }
        recs.push((u16::from(c) << 8) | (len as u16));
        i += len;
    }
    recs
}

/// Reference inverse BWT for arbitrary column `L` and mark `p` (walks forward Psi from `p` for `n` steps).
pub fn reference_bwt_inverse(l: &[u8], p: usize) -> Vec<u8> {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut first = [0usize; 256];
    let mut acc = 0;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    let mut pos = first;
    let mut psi = vec![0usize; n];
    for (i, &b) in l.iter().enumerate() {
        let a = usize::from(b);
        psi[pos[a]] = i;
        pos[a] += 1;
    }
    let mut f = vec![0u8; n];
    for c in 0..256 {
        for x in first[c]..first[c] + counts[c] {
            f[x] = c as u8;
        }
    }
    let mut out = Vec::with_capacity(n);
    let mut cur = p;
    for _ in 0..n {
        out.push(f[cur]);
        cur = psi[cur];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{LinkLayout, OpenMergeEngine};
    use crate::premerge::MergeMode;

    fn test_modes() -> Vec<MergeMode> {
        vec![
            MergeMode::Baseline { limit: 1 },
            MergeMode::Baseline { limit: 2 },
            MergeMode::Baseline { limit: 4 },
            MergeMode::Fanout1 {
                limit: 2,
                min_w: 1,
                rounds: 1,
                max_strips: 0,
            },
            MergeMode::Fanout1 {
                limit: 2,
                min_w: 1,
                rounds: 2,
                max_strips: 0,
            },
            MergeMode::Fanout1 {
                limit: 2,
                min_w: 2,
                rounds: 1,
                max_strips: 0,
            },
            MergeMode::Weld1to1 { limit: 2, min_w: 1 },
            MergeMode::Weld1to1 { limit: 2, min_w: 2 },
            MergeMode::Weld1to1 { limit: 4, min_w: 1 },
            MergeMode::Combined {
                limit: 2,
                weld_min_w: 1,
                fanout_min_w: 1,
                max_strips: 0,
            },
            MergeMode::UnsplitDense {
                limit: 4,
                min_w: 1,
                max_strips: 0,
            },
            MergeMode::UnsplitDense {
                limit: 4,
                min_w: 2,
                max_strips: 0,
            },
        ]
    }

    #[test]
    fn exhaustive_binary_n_le_8() {
        let modes = test_modes();
        let mut eng = OpenMergeEngine::default();
        let mut out = Vec::new();
        let mut checked = 0usize;
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let mut col = vec![0u8; n];
                for i in 0..n {
                    col[i] = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
                }
                let recs = records_of(&col);
                for p in 0..n {
                    let want = reference_bwt_inverse(&col, p);
                    for &mode in &modes {
                        for &layout in &[LinkLayout::Packed32, LinkLayout::Split16] {
                            eng.decode_block(&recs, n, p as u32, mode, layout, &mut out, false);
                            assert_eq!(
                                out, want,
                                "mismatch binary n={n} mask={mask:#b} p={p} mode={mode:?} layout={layout:?}"
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(checked > 50_000);
    }

    #[test]
    fn exhaustive_ternary_n_le_5() {
        let modes = test_modes();
        let mut eng = OpenMergeEngine::default();
        let mut out = Vec::new();
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut col = vec![0u8; n];
                for i in 0..n {
                    col[i] = b'a' + (code % 3) as u8;
                    code /= 3;
                }
                let recs = records_of(&col);
                for p in 0..n {
                    let want = reference_bwt_inverse(&col, p);
                    for &mode in &modes {
                        eng.decode_block(&recs, n, p as u32, mode, LinkLayout::Split16, &mut out, false);
                        assert_eq!(
                            out, want,
                            "mismatch ternary n={n} col={col:?} p={p} mode={mode:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn malformed_stream_rejection() {
        // Verify mibz2 rejects malformed bzip2 inputs cleanly (truncated, bad magic, bad CRC).
        let cases: &[&[u8]] = &[
            b"",
            b"BZh9",
            b"not-bzip2-at-all",
            b"BZh91AY&SY\x00\x00\x00\x00\x00\x00",
        ];
        for &bad in cases {
            assert!(mibz2::decode(bad).is_err(), "expected error on malformed input {:?}", bad);
        }
    }
}
