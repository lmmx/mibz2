//! Tests for `ideal-construction` four-lane replay fidelity and per-phase (`construct_capped` /
//! `walk` / replay edge-copy) counters (`construction-oracle-lanes-replay`).
//!
//! Kept separate from `tests/ideal_oracles.rs` to stay disjoint from `ideal-parts-model-renewal`.

mod common;

use common::compress;
use mibz2::{BzReader, Kernels};
use std::io::Read;

/// One level-9 block of JSON-like records (~850 kB), an id per `id_every` lines: matches the
/// OpenCells admitted fixtures in `tests/ideal_oracles.rs` (both `OPEN_BAND` and `OPEN_OUTRIGHT`).
fn keyed_records(id_every: u64) -> Vec<u8> {
    const LABELS: [&str; 12] = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
        "lambda", "mu",
    ];
    let mut rng = common::Rng(0x1234_5678);
    let mut d = Vec::new();
    let mut i = 0u64;
    while d.len() < 850_000 {
        let label = LABELS[rng.below(12) as usize];
        let p31 = rng.below(4);
        d.extend(
            format!(
                "{{\"id\":\"Q{}\",\"label\":\"{label}\",\"P31\":{p31},\"lang\":\"en\"}}\n",
                i / id_every
            )
            .bytes(),
        );
        i += 1;
    }
    d
}

fn decode_workers(z: &[u8], workers: usize) -> Vec<u8> {
    let mut r = BzReader::parallel_workers(
        std::io::Cursor::new(z.to_vec()),
        workers,
        mibz2::parallel::SLOTS_PER_THREAD * workers,
        Kernels::detect(),
        true,
    );
    let mut out = Vec::new();
    r.read_to_end(&mut out).expect("decode");
    drop(r);
    out
}

#[cfg(not(feature = "ideal-construction"))]
#[test]
fn default_build_decodes_admitted_fixtures_without_ideal_construction() {
    let data = keyed_records(64);
    let z = compress(&data, 9);
    let got = decode_workers(&z, 4);
    assert_eq!(got, data);
}

#[cfg(feature = "ideal-construction")]
mod with_ideal_construction {
    use super::*;
    use common::corpora;
    use mibz2::ideal::{construction as ic, Mode};
    use std::sync::Mutex;

    /// Oracle mode and counters are process-global; serialise tests in this binary.
    static LOCK: Mutex<()> = Mutex::new(());
    const WORKERS: [usize; 3] = [1, 4, 8];

    fn count_blocks(z: &[u8]) -> u64 {
        let mut n = 0u64;
        for r in mibz2::scan(z) {
            r.expect("scan");
            n += 1;
        }
        n
    }

    /// Small block admitted by OpenCells (`1/64 <= r/n < 0.10`) whose retained rows stay below
    /// `lanes::MIN_ROWS` (256), exercising the `walk_slices` fallback path in both Real and Replay.
    fn small_fallback_block() -> Vec<u8> {
        let mut d = keyed_records(16);
        d.truncate(1200);
        d
    }

    #[test]
    fn replay_takes_lanes_walk_and_times_phases_on_admitted_fixtures() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ic::set_mode(Mode::Real);

        // Build all fixtures from `tests/ideal_oracles.rs`: `corpora(1)` + `keyed` + `keyed x3`.
        let mut inputs: Vec<(String, Vec<u8>, Vec<u8>)> = Vec::new();
        for (name, data) in corpora(1) {
            let z = compress(&data, 9);
            inputs.push((name.to_string(), z, data));
        }
        for (name, id_every, streams) in [("keyed", 1u64, 1usize), ("keyed x3", 64, 3)] {
            let data = keyed_records(id_every);
            let one = compress(&data, 9);
            let mut multi_z = Vec::with_capacity(one.len() * streams);
            let mut multi_data = Vec::with_capacity(data.len() * streams);
            for _ in 0..streams {
                multi_z.extend_from_slice(&one);
                multi_data.extend_from_slice(&data);
            }
            inputs.push((name.to_string(), multi_z, multi_data));
        }

        for (name, z, want) in &inputs {
            let total_blocks = count_blocks(z);

            // 1. Real mode: verify production construct_capped and walk counters are populated.
            ic::clear_store();
            ic::set_mode(Mode::Real);
            let _ = ic::take_constructed();
            let _ = ic::take_replayed();
            let _ = ic::take_refused_replayed();
            ic::reset_phase_stats();

            let real_out = decode_workers(z, 4);
            assert_eq!(real_out, *want, "{name} real decode");
            let real_snap = ic::phase_stats();
            let real_ps = ic::take_phase_stats();
            assert_eq!(
                real_snap, real_ps,
                "{name} phase_stats matches take_phase_stats"
            );
            assert_eq!(
                ic::phase_stats(),
                ic::PhaseStats::default(),
                "{name} take_phase_stats resets counters to zero"
            );
            assert_eq!(real_ps.replay_lanes, 0, "{name} real has no replay_lanes");
            assert_eq!(
                real_ps.replay_fallback, 0,
                "{name} real has no replay_fallback"
            );
            assert_eq!(
                real_ps.replay_edge_copy_ns, 0,
                "{name} real has no edge copy"
            );
            assert_eq!(
                real_ps.replay_edge_copy_bytes, 0,
                "{name} real has no edge copy bytes"
            );
            assert_eq!(
                real_ps.replay_walk_ns, 0,
                "{name} real has no replay walk time"
            );

            if name.starts_with("keyed") {
                assert_eq!(
                    real_ps.construct_admitted, total_blocks,
                    "{name} real construct_admitted"
                );
                assert_eq!(
                    real_ps.construct_refused, 0,
                    "{name} real construct_refused"
                );
                assert!(
                    real_ps.construct_admitted_ns > 0,
                    "{name} real construct_admitted_ns must be non-zero"
                );
                assert_eq!(
                    real_ps.walk_lanes, total_blocks,
                    "{name} real walk_lanes must match admitted blocks"
                );
                assert_eq!(real_ps.walk_fallback, 0, "{name} real walk_fallback");
                assert!(
                    real_ps.walk_lanes_ns > 0,
                    "{name} real walk_lanes_ns must be non-zero"
                );
                assert_eq!(
                    real_ps.walk_ns,
                    real_ps.walk_lanes_ns + real_ps.walk_fallback_ns
                );
            }

            // 2. Record mode: populate store and capture reference walk_lanes / walk_fallback split.
            ic::clear_store();
            let _ = ic::take_constructed();
            let _ = ic::take_replayed();
            let _ = ic::take_refused_replayed();
            ic::reset_phase_stats();
            ic::set_mode(Mode::Record);

            let rec_out = decode_workers(z, 4);
            assert_eq!(rec_out, *want, "{name} record decode");
            let rec_constructed = ic::take_constructed();
            let rec_ps = ic::take_phase_stats();
            assert_eq!(
                rec_ps.construct_admitted + rec_ps.construct_refused,
                rec_constructed,
                "{name} record construct counts sum to take_constructed"
            );
            assert_eq!(
                rec_ps.walk_lanes + rec_ps.walk_fallback,
                rec_ps.construct_admitted,
                "{name} every admitted block is walked"
            );

            // 3. Replay mode at 1, 4, and 8 workers: byte-identical, identical lanes/fallback split,
            //    zero real construction, non-zero edge-copy and walk timing on lanes blocks.
            for w in WORKERS {
                let _ = ic::take_constructed();
                let _ = ic::take_replayed();
                let _ = ic::take_refused_replayed();
                ic::reset_phase_stats();
                ic::set_mode(Mode::Replay);

                let got = decode_workers(z, w);
                assert_eq!(got, *want, "{name} replay w={w} byte-identical");
                assert_eq!(
                    ic::take_constructed(),
                    0,
                    "{name} replay w={w} no real construct"
                );
                assert_eq!(
                    ic::take_replayed() + ic::take_refused_replayed(),
                    rec_constructed,
                    "{name} replay w={w} all Open blocks replayed"
                );
                let ps = ic::take_phase_stats();
                assert_eq!(
                    ps.construct_admitted, 0,
                    "{name} replay w={w} construct_admitted"
                );
                assert_eq!(
                    ps.construct_refused, 0,
                    "{name} replay w={w} construct_refused"
                );
                assert_eq!(
                    ps.construct_admitted_ns, 0,
                    "{name} replay w={w} construct_admitted_ns"
                );
                assert_eq!(ps.walk_lanes, 0, "{name} replay w={w} real walk_lanes");
                assert_eq!(
                    ps.walk_fallback, 0,
                    "{name} replay w={w} real walk_fallback"
                );
                assert_eq!(ps.walk_ns, 0, "{name} replay w={w} real walk_ns");
                assert_eq!(
                    ps.replay_lanes, rec_ps.walk_lanes,
                    "{name} replay w={w} must take lanes::walk on every block where lanes::fits"
                );
                assert_eq!(
                    ps.replay_fallback, rec_ps.walk_fallback,
                    "{name} replay w={w} fallback count matches real"
                );
                if rec_ps.walk_lanes > 0 {
                    assert!(
                        ps.replay_edge_copy_bytes > 0,
                        "{name} replay w={w} edge copy bytes > 0"
                    );
                    assert!(
                        ps.replay_edge_copy_ns > 0,
                        "{name} replay w={w} edge copy ns > 0"
                    );
                    assert!(
                        ps.replay_walk_ns > 0,
                        "{name} replay w={w} replay walk ns > 0"
                    );
                } else {
                    assert_eq!(
                        ps.replay_edge_copy_bytes, 0,
                        "{name} replay w={w} no edge copy"
                    );
                    assert_eq!(
                        ps.replay_edge_copy_ns, 0,
                        "{name} replay w={w} no edge copy ns"
                    );
                }
            }
            ic::set_mode(Mode::Real);
        }

        ic::clear_store();
        ic::reset_phase_stats();
    }

    #[test]
    fn replay_uses_walk_slices_fallback_when_lanes_does_not_fit() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let data = small_fallback_block();
        let z = compress(&data, 9);

        ic::clear_store();
        let _ = ic::take_constructed();
        let _ = ic::take_replayed();
        let _ = ic::take_refused_replayed();
        ic::reset_phase_stats();
        ic::set_mode(Mode::Record);

        let rec_out = decode_workers(&z, 1);
        assert_eq!(rec_out, data);
        let rec_ps = ic::take_phase_stats();
        assert_eq!(
            rec_ps.construct_admitted, 1,
            "small_fallback_block must be admitted by OpenCells"
        );
        assert_eq!(
            rec_ps.walk_lanes, 0,
            "m < MIN_ROWS must not take lanes::walk"
        );
        assert_eq!(
            rec_ps.walk_fallback, 1,
            "m < MIN_ROWS must take walk_slices fallback"
        );

        ic::reset_phase_stats();
        ic::set_mode(Mode::Replay);
        let rep_out = decode_workers(&z, 1);
        assert_eq!(rep_out, data);
        let rep_ps = ic::take_phase_stats();
        assert_eq!(rep_ps.replay_lanes, 0);
        assert_eq!(rep_ps.replay_fallback, 1);
        assert_eq!(rep_ps.replay_edge_copy_bytes, 0);
        assert_eq!(rep_ps.replay_edge_copy_ns, 0);

        ic::set_mode(Mode::Real);
        ic::clear_store();
        ic::reset_phase_stats();
    }
}
