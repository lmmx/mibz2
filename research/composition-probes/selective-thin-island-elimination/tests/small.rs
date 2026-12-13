#![forbid(unsafe_code)]

use selective_thin_island_elimination::open_engine::{
    column_to_records, dense_lf_inverse, Policy, SelectiveOpenEngine,
};

fn all_policies() -> Vec<Policy> {
    vec![
        Policy::Uniform(16),
        Policy::Uniform(8),
        Policy::Uniform(4),
        Policy::Uniform(2),
        Policy::Uniform(1),
        Policy::Iso { base: 16, min_w: 1 },
        Policy::Iso { base: 4, min_w: 1 },
        Policy::FThin { base: 16, min_w: 1 },
        Policy::FThin { base: 4, min_w: 1 },
        Policy::FThin { base: 16, min_w: 2 },
        Policy::FThin { base: 4, min_w: 2 },
        Policy::LThin { base: 16, min_w: 1 },
        Policy::LThin { base: 4, min_w: 1 },
        Policy::NonShatter {
            base: 16,
            min_w: 2,
            max_thick_w: 64,
        },
        Policy::NonShatter {
            base: 4,
            min_w: 1,
            max_thick_w: 8,
        },
        Policy::SplitBudget {
            base: 16,
            min_w: 2,
            max_splits: 1,
        },
        Policy::SplitBudget {
            base: 4,
            min_w: 1,
            max_splits: 1,
        },
    ]
}

fn check_column(
    eng: &mut SelectiveOpenEngine,
    l: &[u8],
    p: usize,
    policies: &[Policy],
    out: &mut Vec<u8>,
) {
    let expected = dense_lf_inverse(l, p);
    let recs = column_to_records(l);
    for &pol in policies {
        let st = eng.invert_records(&recs, l.len(), p as u32, pol, out);
        assert_eq!(
            out.as_slice(),
            expected.as_slice(),
            "mismatch for policy {:?}, l={:?}, p={}",
            pol,
            l,
            p
        );
        // Theorem 1 invariants:
        match pol {
            Policy::Iso { .. } => {
                assert_eq!(
                    st.promoted_f_splits, 0,
                    "Iso must cause 0 F-side thick splits"
                );
                assert_eq!(
                    st.promoted_l_overlaps, 0,
                    "Iso must have 0 L-side thick overlaps"
                );
            }
            Policy::FThin { .. } => {
                assert_eq!(
                    st.promoted_f_splits, 0,
                    "FThin must cause 0 F-side thick splits"
                );
            }
            Policy::LThin { .. } => {
                assert_eq!(
                    st.promoted_l_overlaps, 0,
                    "LThin must have 0 L-side thick overlaps"
                );
            }
            _ => {}
        }
    }
}

#[test]
fn exhaustive_binary_columns_1_to_8() {
    let policies = all_policies();
    let mut eng = SelectiveOpenEngine::new();
    let mut out = Vec::new();
    let mut cases = 0usize;
    for n in 1..=8usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
            for p in 0..n {
                check_column(&mut eng, &l, p, &policies, &mut out);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 3_586);
}

#[test]
fn exhaustive_ternary_columns_1_to_5() {
    let policies = all_policies();
    let mut eng = SelectiveOpenEngine::new();
    let mut out = Vec::new();
    let mut cases = 0usize;
    for n in 1..=5usize {
        let total = 3u32.pow(n as u32);
        for mut code in 0..total {
            let mut l = Vec::with_capacity(n);
            for _ in 0..n {
                l.push((code % 3) as u8);
                code /= 3;
            }
            for p in 0..n {
                check_column(&mut eng, &l, p, &policies, &mut out);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 1_641);
}

#[test]
fn seeded_large_and_periodic_columns() {
    let policies = all_policies();
    let mut eng = SelectiveOpenEngine::new();
    let mut out = Vec::new();

    // Explicit periodic/all-equal/RLE1-like edge cases including 0x00^5 and 4-lane threshold > 256.
    let explicit: Vec<Vec<u8>> = vec![
        vec![0u8; 5],
        vec![0u8; 512],
        (0..400).map(|i| (i % 2) as u8).collect(),
        (0..600).map(|i| ((i / 17) % 3) as u8).collect(),
        (0..700).map(|i| ((i / 5) % 7) as u8).collect(),
    ];
    for l in &explicit {
        for &p in &[0usize, 1, l.len() / 2, l.len() - 1] {
            check_column(&mut eng, l, p, &policies, &mut out);
        }
    }

    // 1,000 seeded pseudo-random columns (mix of small runs, wide runs, and >256 rows to exercise 4-lane walk).
    let mut rng = 0x2026_1212_1704_cafeu64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    for trial in 0..1_000usize {
        let n = if trial < 700 {
            16 + (next_u64() as usize % 200)
        } else {
            300 + (next_u64() as usize % 900)
        };
        let alpha = match trial % 4 {
            0 => 2,
            1 => 4,
            2 => 16,
            _ => 64,
        };
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            let sym = (next_u64() as usize % alpha) as u8;
            let run = match next_u64() % 10 {
                0..=4 => 1,
                5..=7 => 2 + (next_u64() as usize % 6),
                8 => 8 + (next_u64() as usize % 16),
                _ => 20 + (next_u64() as usize % 60),
            };
            let take = run.min(n - l.len());
            l.resize(l.len() + take, sym);
        }
        let p = next_u64() as usize % n;
        check_column(&mut eng, &l, p, &policies, &mut out);
    }
}
