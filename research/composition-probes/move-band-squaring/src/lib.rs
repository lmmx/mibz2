//! Standalone `#![forbid(unsafe_code)]` probe for Move-Structure Band Squaring
//! (`decoder-composition--move-band-squaring`).

#![forbid(unsafe_code)]

pub mod corpus;
pub mod emit;
pub mod fast_aos;
pub mod move_table;

use emit::{
    emit_1lane_128, emit_1lane_64, emit_klane_128, emit_klane_64, emit_klane_aos8,
    plan_anchors_from_m1, AnchorPlan, EmitScratch,
};
use move_table::{
    balance_d_128, balance_d_64, build_m1_from_l, build_m1_from_records, square_64, square_8_to_16,
    table128_live_bytes, table64_live_bytes, BuildStats, MoveError, MoveScratch,
};

/// Configuration for one move-band-squaring pipeline arm.
#[derive(Debug, Clone, Copy)]
pub struct MoveConfig {
    /// Step width `k` in `{1, 2, 4, 8, 16}`.
    pub k: usize,
    /// `d`-balancing parameter for intermediate levels (`0` = no intermediate balancing).
    pub d_mid: usize,
    /// `d`-balancing parameter for final level (`0` = no final balancing).
    pub d_final: usize,
    /// Number of parallel walk lanes (`1`, `4`, `8`, or `16`).
    pub lanes: usize,
    /// Number of sampled anchors (`S >= lanes`, e.g. `16` or `32`).
    pub anchors: usize,
    /// Use compact 16-byte AoS layout for `k = 8`.
    pub aos8: bool,
}

/// Per-block construction and emission metrics.
#[derive(Debug, Clone, Default)]
pub struct RunOutcome {
    pub persist_bytes: usize,
    pub num_bands: usize,
    pub stats: BuildStats,
}

/// Full end-to-end `Runs` -> `out` inversion using move-structure band squaring.
/// Splits `construct` and `emit` timing cleanly via closures or direct calls.
pub fn construct_from_records(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    cfg: MoveConfig,
    scratch: &mut MoveScratch,
    plan: &mut AnchorPlan,
) -> Result<RunOutcome, MoveError> {
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    let mut stats = BuildStats::default();

    // Build M_1 into scratch.ping.
    let mut m1 = std::mem::take(&mut scratch.ping);
    build_m1_from_records(records, n, &mut m1, scratch, Some(&mut stats))?;
    scratch.ping = m1;

    finish_construct(orig_ptr, cfg, scratch, plan, stats)
}

/// Same pipeline starting from raw last-column slice `ll` (tests and dense verification).
pub fn construct_from_l(
    ll: &[u8],
    orig_ptr: u32,
    cfg: MoveConfig,
    scratch: &mut MoveScratch,
    plan: &mut AnchorPlan,
) -> Result<RunOutcome, MoveError> {
    let n = ll.len();
    if n == 0 {
        return Err(MoveError::EmptyBlock);
    }
    if (orig_ptr as usize) >= n {
        return Err(MoveError::OrigPtrOutOfRange { orig_ptr, n });
    }
    let mut stats = BuildStats::default();
    let mut m1 = std::mem::take(&mut scratch.ping);
    build_m1_from_l(ll, &mut m1, scratch, Some(&mut stats))?;
    scratch.ping = m1;

    finish_construct(orig_ptr, cfg, scratch, plan, stats)
}

fn finish_construct(
    orig_ptr: u32,
    cfg: MoveConfig,
    scratch: &mut MoveScratch,
    plan: &mut AnchorPlan,
    mut stats: BuildStats,
) -> Result<RunOutcome, MoveError> {
    // Always capture anchor 0's k-window (and extra anchors when lanes > 1) from M_1
    // before squaring overwrites M_1.
    let want_anchors = if cfg.lanes > 1 { cfg.anchors } else { 1 };
    plan_anchors_from_m1(&scratch.ping, orig_ptr, cfg.k, want_anchors, plan)?;

    // Balance M_1 if requested.
    if cfg.k == 1 {
        if cfg.d_final >= 2 {
            balance_d_64(
                &mut scratch.ping,
                &mut scratch.pong,
                &mut scratch.split_start,
                cfg.d_final,
                Some(&mut stats),
            );
        }
        scratch.record_peak();
        return Ok(RunOutcome {
            persist_bytes: table64_live_bytes(&scratch.ping),
            num_bands: scratch.ping.num_bands,
            stats,
        });
    }

    if cfg.d_mid >= 2 {
        balance_d_64(
            &mut scratch.ping,
            &mut scratch.pong,
            &mut scratch.split_start,
            cfg.d_mid,
            None,
        );
    }

    // Square M_1 -> M_2 -> M_4 -> M_8 as needed.
    let target_64 = cfg.k.min(8);
    while scratch.ping.k < target_64 {
        square_64(
            &mut scratch.ping,
            &mut scratch.pong,
            &mut scratch.split_start,
            &mut scratch.tmp_band,
            &mut scratch.tmp_off,
            Some(&mut stats),
        )?;
        std::mem::swap(&mut scratch.ping, &mut scratch.pong);
        let is_final_64 = scratch.ping.k == cfg.k;
        if !is_final_64 && cfg.d_mid >= 2 {
            balance_d_64(
                &mut scratch.ping,
                &mut scratch.pong,
                &mut scratch.split_start,
                cfg.d_mid,
                None,
            );
        }
    }

    if cfg.k <= 8 {
        if cfg.d_final >= 2 {
            balance_d_64(
                &mut scratch.ping,
                &mut scratch.pong,
                &mut scratch.split_start,
                cfg.d_final,
                Some(&mut stats),
            );
        } else {
            stats.bands_before_balance = scratch.ping.num_bands;
            stats.bands_after_balance = scratch.ping.num_bands;
        }
        let persist = if cfg.aos8 && cfg.k == 8 {
            scratch.ping.num_bands * 16
        } else {
            table64_live_bytes(&scratch.ping)
        };
        scratch.record_peak();
        return Ok(RunOutcome {
            persist_bytes: persist,
            num_bands: scratch.ping.num_bands,
            stats,
        });
    }

    // k == 16: square M_8 -> M_{16} into scratch.t128.
    square_8_to_16(
        &mut scratch.ping,
        &mut scratch.t128,
        &mut scratch.split_start,
        &mut scratch.tmp_band,
        &mut scratch.tmp_off,
        Some(&mut stats),
    )?;
    if cfg.d_final >= 2 {
        balance_d_128(
            &mut scratch.t128,
            &mut scratch.split_start,
            cfg.d_final,
            Some(&mut stats),
        );
    } else {
        stats.bands_before_balance = scratch.t128.num_bands;
        stats.bands_after_balance = scratch.t128.num_bands;
    }
    scratch.record_peak();
    Ok(RunOutcome {
        persist_bytes: table128_live_bytes(&scratch.t128),
        num_bands: scratch.t128.num_bands,
        stats,
    })
}

/// Emit `out` from the constructed table in `scratch`.
pub fn emit_constructed(
    orig_ptr: u32,
    cfg: MoveConfig,
    scratch: &mut MoveScratch,
    plan: &AnchorPlan,
    emit_scratch: &mut EmitScratch,
    out: &mut Vec<u8>,
) -> Result<(), MoveError> {
    if cfg.k == 16 {
        return match cfg.lanes {
            1 => emit_1lane_128(&mut scratch.t128, plan, orig_ptr, emit_scratch, out),
            4 => emit_klane_128::<4>(&mut scratch.t128, plan, orig_ptr, emit_scratch, out),
            8 => emit_klane_128::<8>(&mut scratch.t128, plan, orig_ptr, emit_scratch, out),
            16 => emit_klane_128::<16>(&mut scratch.t128, plan, orig_ptr, emit_scratch, out),
            _ => emit_klane_128::<8>(&mut scratch.t128, plan, orig_ptr, emit_scratch, out),
        };
    }

    if cfg.k == 8 && cfg.aos8 && cfg.lanes > 1 {
        return match cfg.lanes {
            4 => emit_klane_aos8::<4>(
                &mut scratch.ping,
                &mut scratch.packed8,
                plan,
                orig_ptr,
                emit_scratch,
                out,
            ),
            8 => emit_klane_aos8::<8>(
                &mut scratch.ping,
                &mut scratch.packed8,
                plan,
                orig_ptr,
                emit_scratch,
                out,
            ),
            16 => emit_klane_aos8::<16>(
                &mut scratch.ping,
                &mut scratch.packed8,
                plan,
                orig_ptr,
                emit_scratch,
                out,
            ),
            _ => emit_klane_aos8::<8>(
                &mut scratch.ping,
                &mut scratch.packed8,
                plan,
                orig_ptr,
                emit_scratch,
                out,
            ),
        };
    }

    match (cfg.k, cfg.lanes) {
        (_, 1) => emit_1lane_64(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (1, 4) => emit_klane_64::<4, 1>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (1, 8) => emit_klane_64::<8, 1>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (2, 4) => emit_klane_64::<4, 2>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (2, 8) => emit_klane_64::<8, 2>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (4, 4) => emit_klane_64::<4, 4>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (4, 8) => emit_klane_64::<8, 4>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (4, 16) => emit_klane_64::<16, 4>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (8, 4) => emit_klane_64::<4, 8>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (8, 8) => emit_klane_64::<8, 8>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        (8, 16) => emit_klane_64::<16, 8>(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
        _ => emit_1lane_64(&mut scratch.ping, plan, orig_ptr, emit_scratch, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::bwt::{build, walk, TVector};

    fn ref_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
        let mut counts = [0u32; 256];
        for &b in ll {
            counts[b as usize] += 1;
        }
        let mut tt = TVector::new();
        build(ll, &counts, &mut tt);
        let mut out = Vec::new();
        walk(&tt, orig_ptr, &mut out);
        out
    }

    fn all_configs() -> Vec<MoveConfig> {
        vec![
            MoveConfig { k: 1, d_mid: 0, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 2, d_mid: 2, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 4, d_mid: 2, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 8, d_mid: 2, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 8, d_mid: 0, d_final: 3, lanes: 4, anchors: 8, aos8: false },
            MoveConfig { k: 8, d_mid: 2, d_final: 2, lanes: 4, anchors: 8, aos8: true },
            MoveConfig { k: 8, d_mid: 0, d_final: 0, lanes: 8, anchors: 16, aos8: false },
            MoveConfig { k: 4, d_mid: 0, d_final: 2, lanes: 8, anchors: 16, aos8: false },
            MoveConfig { k: 16, d_mid: 2, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 16, d_mid: 0, d_final: 3, lanes: 4, anchors: 8, aos8: false },
        ]
    }

    #[test]
    fn exhaustive_binary_n_1_to_9_theorems_1_to_4() {
        let mut scratch = MoveScratch::default();
        let mut plan = AnchorPlan::default();
        let mut emit_s = EmitScratch::default();
        let mut out = Vec::new();
        let cfgs = all_configs();
        let mut total_cases = 0usize;

        for n in 1usize..=9 {
            for mask in 0u32..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for orig_ptr in [0u32, (n / 2) as u32, (n - 1) as u32] {
                    let want = ref_invert(&ll, orig_ptr);
                    for &cfg in &cfgs {
                        let res = construct_from_l(&ll, orig_ptr, cfg, &mut scratch, &mut plan)
                            .expect("valid binary input");
                        // Theorem 1 check: cursor steps <= r_runs.
                        assert!(
                            res.stats.m1_cursor_steps <= res.stats.r_runs,
                            "Thm 1 violated: steps {} > r {}",
                            res.stats.m1_cursor_steps,
                            res.stats.r_runs
                        );
                        // Theorem 2 check: if balanced at final d, splits <= (B0-1)/(d-1) and max_span <= 2d-1.
                        if cfg.k <= 8 && cfg.d_final >= 2 && res.stats.bands_before_balance > 2 * cfg.d_final {
                            let bound = (res.stats.bands_before_balance - 1) / (cfg.d_final - 1);
                            assert!(
                                res.stats.balance_splits <= bound,
                                "Thm 2 split bound violated: {} > {}",
                                res.stats.balance_splits,
                                bound
                            );
                            assert!(
                                res.stats.max_span_after < 2 * cfg.d_final,
                                "Thm 2 max_span violated: {} > {}",
                                res.stats.max_span_after,
                                2 * cfg.d_final - 1
                            );
                        }
                        emit_constructed(orig_ptr, cfg, &mut scratch, &plan, &mut emit_s, &mut out)
                            .expect("emit ok");
                        assert_eq!(
                            out, want,
                            "mismatch n={n} mask={mask:#b} orig={orig_ptr} cfg={cfg:?}"
                        );
                        total_cases += 1;
                    }
                }
            }
        }
        assert!(total_cases >= 30_000, "expected >= 30k binary checks, got {total_cases}");
    }

    #[test]
    fn exhaustive_ternary_n_1_to_6() {
        let mut scratch = MoveScratch::default();
        let mut plan = AnchorPlan::default();
        let mut emit_s = EmitScratch::default();
        let mut out = Vec::new();
        let cfgs = [
            MoveConfig { k: 4, d_mid: 2, d_final: 2, lanes: 1, anchors: 1, aos8: false },
            MoveConfig { k: 8, d_mid: 0, d_final: 2, lanes: 4, anchors: 8, aos8: true },
            MoveConfig { k: 16, d_mid: 2, d_final: 3, lanes: 4, anchors: 8, aos8: false },
        ];
        for n in 1usize..=6 {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                let orig_ptr = (n / 2) as u32;
                let want = ref_invert(&ll, orig_ptr);
                for &cfg in &cfgs {
                    construct_from_l(&ll, orig_ptr, cfg, &mut scratch, &mut plan).unwrap();
                    emit_constructed(orig_ptr, cfg, &mut scratch, &plan, &mut emit_s, &mut out)
                        .unwrap();
                    assert_eq!(out, want, "ternary mismatch n={n} ll={ll:?} cfg={cfg:?}");
                }
            }
        }
    }

    #[test]
    fn seeded_multicycle_periodic_and_large_multilane_stress() {
        let mut scratch = MoveScratch::default();
        let mut plan = AnchorPlan::default();
        let mut emit_s = EmitScratch::default();
        let mut out = Vec::new();
        let cfgs = all_configs();

        let mut rng = 0x5EED_CAFE_BABEu64;
        let next_u64 = |s: &mut u64| -> u64 {
            *s ^= *s << 13;
            *s ^= *s >> 7;
            *s ^= *s << 17;
            *s
        };

        // 300 seeded cases spanning sizes 17..2049 (including prime, multiples of 8/16,
        // gcd(n, 8) in {1,2,4,8}, highly periodic, all-equal, and multicycle L).
        for case in 0..300usize {
            let n = match case % 6 {
                0 => 256 + (case % 31),       // crosses 4*k*S multi-lane threshold
                1 => 512 + (case % 16) * 2,   // even, gcd(n,8) >= 2
                2 => 1024 + (case % 17),      // large multi-lane
                3 => 384,                     // exact multiple of 16 and 8
                4 => 37 + (case % 19),        // small non-divisible
                _ => 1500 + (case % 73),      // multi-lane periodic/run-heavy
            };
            let alphabet = match case % 5 {
                0 => 1usize, // fixed points / all equal (n cycles of length 1!)
                1 => 2,      // dense runs / periodic
                2 => 4,
                3 => 16,
                _ => 256,
            };
            let mut ll = Vec::with_capacity(n);
            if case % 7 == 0 {
                // Deliberately run-heavy to exercise long spans and d-balancing.
                while ll.len() < n {
                    let b = (next_u64(&mut rng) % alphabet as u64) as u8;
                    let rlen = ((next_u64(&mut rng) % 40) + 1) as usize;
                    for _ in 0..rlen.min(n - ll.len()) {
                        ll.push(b);
                    }
                }
            } else if case % 7 == 1 {
                // Strictly periodic L -> multicycle LF!
                let p = ((next_u64(&mut rng) % 11) + 1) as usize;
                let pat: Vec<u8> = (0..p)
                    .map(|_| (next_u64(&mut rng) % alphabet as u64) as u8)
                    .collect();
                for i in 0..n {
                    ll.push(pat[i % p]);
                }
            } else {
                for _ in 0..n {
                    ll.push((next_u64(&mut rng) % alphabet as u64) as u8);
                }
            }
            let orig_ptr = (next_u64(&mut rng) as usize % n) as u32;
            let want = ref_invert(&ll, orig_ptr);
            for &cfg in &cfgs {
                let res = construct_from_l(&ll, orig_ptr, cfg, &mut scratch, &mut plan).unwrap();
                assert!(res.stats.m1_cursor_steps <= res.stats.r_runs);
                if cfg.k <= 8 && cfg.d_final >= 2 && res.stats.bands_before_balance > 2 * cfg.d_final {
                    let bound = (res.stats.bands_before_balance - 1) / (cfg.d_final - 1);
                    assert!(res.stats.balance_splits <= bound);
                    assert!(res.stats.max_span_after < 2 * cfg.d_final);
                }
                emit_constructed(orig_ptr, cfg, &mut scratch, &plan, &mut emit_s, &mut out)
                    .unwrap();
                assert_eq!(out, want, "seeded mismatch case={case} n={n} cfg={cfg:?}");
            }
        }
    }

    #[test]
    fn malformed_inputs_return_explicit_errors() {
        let mut scratch = MoveScratch::default();
        let mut plan = AnchorPlan::default();
        let cfg = MoveConfig { k: 8, d_mid: 0, d_final: 2, lanes: 4, anchors: 8, aos8: true };

        assert_eq!(
            construct_from_records(&[], 0, 0, cfg, &mut scratch, &mut plan).unwrap_err(),
            MoveError::EmptyBlock
        );
        assert_eq!(
            construct_from_records(&[0x4105], 5, 5, cfg, &mut scratch, &mut plan).unwrap_err(),
            MoveError::OrigPtrOutOfRange { orig_ptr: 5, n: 5 }
        );
        assert_eq!(
            construct_from_records(&[0x4105], 6, 0, cfg, &mut scratch, &mut plan).unwrap_err(),
            MoveError::RunLengthMismatch { expected: 6, got: 5 }
        );
        assert_eq!(
            construct_from_records(&[0x4100], 5, 0, cfg, &mut scratch, &mut plan).unwrap_err(),
            MoveError::InvalidRunRecord(0x4100)
        );
    }

    #[test]
    fn fast_aos_exhaustive_and_multilane_stress() {
        use crate::fast_aos::{
            construct_fast_aos_l, emit_fast_aos, emit_v5_aos8_u64, FastAosConfig, FastAosScratch,
        };
        let mut scratch = FastAosScratch::default();
        let mut plan = AnchorPlan::default();
        let mut emit_s = EmitScratch::default();
        let mut out = Vec::new();
        let cfgs = [
            FastAosConfig { k: 2, d_1pass: 4, lanes: 8, anchors: 16 },
            FastAosConfig { k: 4, d_1pass: 4, lanes: 8, anchors: 16 },
            FastAosConfig { k: 8, d_1pass: 0, lanes: 8, anchors: 16 },
            FastAosConfig { k: 8, d_1pass: 4, lanes: 8, anchors: 16 },
            FastAosConfig { k: 8, d_1pass: 4, lanes: 16, anchors: 32 },
            FastAosConfig { k: 16, d_1pass: 4, lanes: 8, anchors: 16 },
        ];
        let v5_cfg = FastAosConfig { k: 8, d_1pass: 4, lanes: 8, anchors: 48 };

        // Exhaustive binary n=1..8
        for n in 1usize..=8 {
            for mask in 0u32..(1u32 << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let orig_ptr = (n / 2) as u32;
                let want = ref_invert(&ll, orig_ptr);
                for &cfg in &cfgs {
                    construct_fast_aos_l(&ll, orig_ptr, cfg, &mut scratch, &mut plan).unwrap();
                    emit_fast_aos(n, cfg, &mut scratch, &plan, &mut emit_s, &mut out).unwrap();
                    assert_eq!(out, want, "fast_aos binary mismatch n={n} mask={mask:#b} cfg={cfg:?}");
                }
                construct_fast_aos_l(&ll, orig_ptr, v5_cfg, &mut scratch, &mut plan).unwrap();
                emit_v5_aos8_u64::<8>(&mut scratch, n, &plan, &mut out).unwrap();
                assert_eq!(out, want, "v5_u64 binary mismatch n={n} mask={mask:#b}");
            }
        }

        // 120 seeded stress cases including large multi-lane and periodic/multicycle.
        let mut rng = 0xA05_F457_1234u64;
        let next_u64 = |s: &mut u64| -> u64 {
            *s ^= *s << 13;
            *s ^= *s >> 7;
            *s ^= *s << 17;
            *s
        };
        for case in 0..120usize {
            let n = match case % 4 {
                0 => 1024 + (case % 19),
                1 => 2048 + (case % 31),
                2 => 512,
                _ => 400 + (case % 23),
            };
            let alpha = match case % 4 {
                0 => 2,
                1 => 8,
                2 => 32,
                _ => 256,
            };
            let mut ll = Vec::with_capacity(n);
            if case % 5 == 0 {
                let p = ((next_u64(&mut rng) % 13) + 1) as usize;
                let pat: Vec<u8> = (0..p).map(|_| (next_u64(&mut rng) % alpha) as u8).collect();
                for i in 0..n {
                    ll.push(pat[i % p]);
                }
            } else {
                while ll.len() < n {
                    let b = (next_u64(&mut rng) % alpha) as u8;
                    let rl = ((next_u64(&mut rng) % 24) + 1) as usize;
                    for _ in 0..rl.min(n - ll.len()) {
                        ll.push(b);
                    }
                }
            }
            let orig_ptr = (next_u64(&mut rng) as usize % n) as u32;
            let want = ref_invert(&ll, orig_ptr);
            for &cfg in &cfgs {
                construct_fast_aos_l(&ll, orig_ptr, cfg, &mut scratch, &mut plan).unwrap();
                emit_fast_aos(n, cfg, &mut scratch, &plan, &mut emit_s, &mut out).unwrap();
                assert_eq!(out, want, "fast_aos seeded mismatch case={case} n={n} cfg={cfg:?}");
            }
            construct_fast_aos_l(&ll, orig_ptr, v5_cfg, &mut scratch, &mut plan).unwrap();
            emit_v5_aos8_u64::<8>(&mut scratch, n, &plan, &mut out).unwrap();
            assert_eq!(out, want, "v5_u64 seeded mismatch case={case} n={n}");
        }
    }
}
