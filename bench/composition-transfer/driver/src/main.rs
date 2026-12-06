//! Paired elapsed-wall driver for the composition i9 transfer screen
//! (docs/journal/2026-12-03-composition-transfer/registration.md).
//!
//! One process measures one cell: one corpus, one thread count `t`, a list of arms. It first
//! decodes every arm once and checks the output's SHA-256 against the registered reference,
//! then times `rounds` paired rounds, rotating the arm order each round, and prints one raw TSV
//! row per timed decode. Every decode delivers its full output into one reused `Vec<u8>`.
//!
//! Arms:
//!   ship                 mibz2::BzReader (t = 1: BzReader::new; t > 1: BzReader::parallel(t))
//!   da:bar:<ARM>         #2391 probe, t = 1: decode_seq_sink; t > 1: barrier decode_parallel_sink
//!   da:ov:<ARM>          #2391 probe, overlapping zero-handover pool (t > 1 only)
//!   dm:par:<ARM>         #2392 probe, t = 1: decode_seq_sink; t > 1: decode_parallel_sink
//! Both probes' parallel paths use the safe four-byte magic finder (SafeF4).

#![forbid(unsafe_code)]

use std::hint::black_box;
use std::io::{Cursor, Read};
use std::sync::Arc;
use std::time::Instant;

use denser_anchor_quadspell_cycle_pool as da;
use direct_mtf_openlf_reverse_simd as dm;
use fused_scan_mtf::corpora::sha256_hex;

enum Arm {
    Ship,
    DaBar(da::open_core::OpenConfig),
    DaOv(da::open_core::OpenConfig),
    DmPar(dm::pipeline::BlockEngine),
}

fn parse_arm(spec: &str) -> Arm {
    if spec == "ship" {
        return Arm::Ship;
    }
    let parts: Vec<&str> = spec.splitn(3, ':').collect();
    match parts.as_slice() {
        ["da", "bar", name] => {
            Arm::DaBar(da::find_arm(name).unwrap_or_else(|| panic!("unknown #2391 arm {name}")))
        }
        ["da", "ov", name] => {
            Arm::DaOv(da::find_arm(name).unwrap_or_else(|| panic!("unknown #2391 arm {name}")))
        }
        ["dm", "par", name] => {
            Arm::DmPar(dm::find_arm(name).unwrap_or_else(|| panic!("unknown #2392 arm {name}")))
        }
        _ => panic!("unknown arm spec {spec}"),
    }
}

fn decode(arm: &Arm, t: usize, bz2: &Arc<[u8]>, out: &mut Vec<u8>) {
    out.clear();
    match arm {
        Arm::Ship => {
            let cur = Cursor::new(Arc::clone(bz2));
            if t <= 1 {
                mibz2::BzReader::new(cur)
                    .read_to_end(out)
                    .expect("ship decode");
            } else {
                mibz2::BzReader::parallel(cur, t)
                    .read_to_end(out)
                    .expect("ship decode");
            }
        }
        Arm::DaBar(cfg) => {
            let engine = da::pipeline::BlockEngine::FusedStream(*cfg);
            if t <= 1 {
                da::pipeline::decode_seq_sink(bz2, engine, |c| out.extend_from_slice(c))
                    .expect("#2391 seq");
            } else {
                da::pipeline::decode_parallel_sink(
                    bz2,
                    t,
                    engine,
                    da::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .expect("#2391 barrier pool");
            }
        }
        Arm::DaOv(cfg) => {
            assert!(
                t > 1,
                "the overlapping pool arm is registered for t > 1 only"
            );
            let engine = da::pipeline::BlockEngine::FusedStream(*cfg);
            da::pool::decode_overlapping_sink(bz2, t, engine, |c| out.extend_from_slice(c))
                .expect("#2391 overlapping pool");
        }
        Arm::DmPar(engine) => {
            if t <= 1 {
                dm::pipeline::decode_seq_sink(bz2, *engine, |c| out.extend_from_slice(c))
                    .expect("#2392 seq");
            } else {
                dm::pipeline::decode_parallel_sink(
                    bz2,
                    t,
                    *engine,
                    dm::pipeline::MagicFinder::SafeF4,
                    |c| out.extend_from_slice(c),
                )
                .expect("#2392 parallel");
            }
        }
    }
    black_box(out.as_slice());
}

fn arg(args: &[String], key: &str) -> String {
    let i = args
        .iter()
        .position(|a| a == key)
        .unwrap_or_else(|| panic!("missing {key}"));
    args[i + 1].clone()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let corpus = arg(&args, "--corpus");
    let path = arg(&args, "--file");
    let want_sha = arg(&args, "--sha256");
    let want_len: usize = arg(&args, "--raw-bytes").parse().expect("raw bytes");
    let t: usize = arg(&args, "--threads").parse().expect("threads");
    let rounds: usize = arg(&args, "--rounds").parse().expect("rounds");
    let offset: usize = arg(&args, "--offset").parse().expect("offset");
    let specs: Vec<String> = arg(&args, "--arms")
        .split(',')
        .map(str::to_string)
        .collect();
    let arms: Vec<Arm> = specs.iter().map(|s| parse_arm(s)).collect();
    let bz2: Arc<[u8]> = Arc::from(
        std::fs::read(&path)
            .expect("read corpus")
            .into_boxed_slice(),
    );
    let mut out: Vec<u8> = Vec::with_capacity(want_len + (1 << 20));

    // Parity: every arm's complete output against the registered reference digest.
    for (spec, arm) in specs.iter().zip(&arms) {
        let (_, builds) = mibz2::parallel::observe_builds(|| decode(arm, t, &bz2, &mut out));
        // Untimed evidence of the actual production plan after affinity and trims.
        // Keep requested threads separate from decoder threads (teams are not workers).
        if args.iter().any(|a| a == "--plans") {
            let (workers, decoder_threads, slots) = match arm {
                Arm::Ship if t > 1 => {
                    let b = builds.last().expect("production build observation");
                    let workers = if b.service {
                        mibz2::parallel::SERVICE_PLAN.teams
                    } else {
                        match mibz2::parallel::Plan::for_threads(t) {
                            mibz2::parallel::Plan::Workers(_) => b.threads,
                            mibz2::parallel::Plan::Teams { teams, k } if teams * k == b.threads => {
                                teams
                            }
                            // i9 unpinned trims can replace the nominal team plan
                            // with independent workers (e.g. requested 12 -> 8).
                            _ => b.threads,
                        }
                    };
                    (workers, b.threads, b.window)
                }
                Arm::Ship => (1, 1, 0),
                Arm::DaOv(_) => (t.max(1), t.max(1), (t.max(1) * 4).max(8) as u64),
                _ => (t.max(1), t.max(1), 0),
            };
            println!(
                "PLAN\t{corpus}\t{spec}\t{t}\t{workers}\t{decoder_threads}\t{slots}\t{builds:?}"
            );
        }
        let got = sha256_hex(&out);
        if out.len() != want_len || got != want_sha {
            println!("PARITY\t{corpus}\t{spec}\t{t}\tFAIL\t{}\t{got}", out.len());
            std::process::exit(3);
        }
        println!("PARITY\t{corpus}\t{spec}\t{t}\tOK\t{}\t{got}", out.len());
    }

    let n = arms.len();
    for r in 0..rounds {
        for step in 0..n {
            let ai = (r + step + offset) % n;
            let t0 = Instant::now();
            decode(&arms[ai], t, &bz2, &mut out);
            let wall = t0.elapsed().as_nanos();
            assert_eq!(out.len(), want_len, "length changed in a timed decode");
            println!(
                "RUN\t{corpus}\t{}\t{t}\t{r}\t{step}\t{wall}\t{}",
                specs[ai],
                out.len()
            );
        }
    }
}
