//! Benchmark, Callgrind driver, anatomy census, and verifier for
//! `decoder-composition--absorbing-multi-anchor-walk`.
//! All decoder library code (`lib.rs`, `open_core/*`, `pipeline.rs`, `stream_open.rs`,
//! `fast_seg.rs`) remains strictly `#![forbid(unsafe_code)]`; only the Linux
//! `CLOCK_THREAD_CPUTIME_ID` timer FFI lives in this benchmark driver.

use absorbing_multi_anchor_walk::open_core::lanes::{
    walk, walk_with_stats, Arena, WalkMode, WalkStats,
};
use absorbing_multi_anchor_walk::open_core::WalkSnapshot;
use absorbing_multi_anchor_walk::pipeline::{
    capture_open_snapshots, decode_seq_sink, BlockEngine,
};
use absorbing_multi_anchor_walk::{build_all_corpora, e2e_config};
use fused_scan_mtf::corpora::{sha256_hex, Corpus};
use std::fs;
use std::hint::black_box;
use std::path::Path;

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn time_cpu_ns<F: FnMut()>(mut f: F) -> u64 {
    let t0 = thread_cpu_ns();
    f();
    thread_cpu_ns().saturating_sub(t0)
}

fn load_corpora_with_extra() -> Vec<Corpus> {
    let mut list = build_all_corpora();
    if let Ok(dir) = std::env::var("EXTRA_CORPORA_DIR") {
        for (fname, cname) in [
            ("open_low_rn.bz2", "open_low_rn"),
            ("open_mid_rn.bz2", "open_mid_rn"),
            ("open_low_rn_runts.bz2", "open_low_rn_runts"),
        ] {
            let p = Path::new(&dir).join(fname);
            if p.exists() {
                let bz2 = fs::read(&p).expect("read extra bz2");
                let raw = mibz2::decode(&bz2).expect("decode extra bz2");
                let raw_sha256 = sha256_hex(&raw);
                let bz2_sha256 = sha256_hex(&bz2);
                list.push(Corpus {
                    name: cname,
                    raw,
                    bz2,
                    raw_sha256,
                    bz2_sha256,
                });
            }
        }
    }
    list
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn sorted_median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    let med = sorted_median(&v);
    if med > 0.0 {
        (q3 - q1) / med
    } else {
        0.0
    }
}

fn bootstrap_ratio_ci(ratios: &[f64]) -> (f64, f64, f64) {
    let med = sorted_median(ratios);
    let n = ratios.len();
    if n <= 1 {
        return (med, med, med);
    }
    let mut st = 0x517c_c1b7_2722_0a95u64;
    let mut boot = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for x in &mut sample {
            st = st
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((st >> 33) as usize) % n;
            *x = ratios[idx];
        }
        boot.push(sorted_median(&sample));
    }
    boot.sort_by(|a, b| a.total_cmp(b));
    (med, boot[50], boot[1950])
}

fn filter_corpora(all: Vec<Corpus>, filter: Option<&str>) -> Vec<Corpus> {
    match filter {
        None | Some("all") => all,
        Some("primary") => all
            .into_iter()
            .filter(|c| {
                matches!(
                    c.name,
                    "keyed_r08" | "keyed_r13" | "open_low_rn" | "open_mid_rn" | "open_dense_rn"
                )
            })
            .collect(),
        Some("guards") => all
            .into_iter()
            .filter(|c| {
                matches!(
                    c.name,
                    "open_low_rn_runts" | "text" | "runs" | "records" | "random" | "pattern" | "onebyte"
                )
            })
            .collect(),
        Some(list) => {
            let names: Vec<&str> = list.split(',').collect();
            all.into_iter().filter(|c| names.contains(&c.name)).collect()
        }
    }
}

fn parse_modes(arg: Option<&str>) -> Vec<WalkMode> {
    match arg {
        None | Some("all") => WalkMode::ALL.iter().map(|(_, m)| *m).collect(),
        Some(list) => list
            .split(',')
            .map(|n| WalkMode::from_name(n).unwrap_or_else(|| panic!("unknown walk mode: {n}")))
            .collect(),
    }
}

fn run_walk_snapshots(
    mode: WalkMode,
    snaps: &[WalkSnapshot],
    scratch_edges: &mut [Vec<u32>],
    arena: &mut Arena,
    out: &mut Vec<u8>,
) -> usize {
    let mut total_bytes = 0usize;
    for (s, e) in snaps.iter().zip(scratch_edges.iter_mut()) {
        walk(
            mode,
            e,
            &s.spelling,
            &s.inline16,
            &s.lens,
            s.n,
            s.mark,
            s.bits,
            arena,
            out,
        );
        total_bytes += out.len();
        black_box(out.as_slice());
    }
    total_bytes
}

fn cmd_verify() {
    let corpora = load_corpora_with_extra();
    let mut total_checks = 0usize;
    for c in &corpora {
        let want = sha256_hex(&c.raw);
        let snaps = capture_open_snapshots(&c.bz2).expect(c.name);
        for &(arm_name, mode) in WalkMode::ALL {
            let mut out = Vec::with_capacity(c.raw.len());
            let _ = decode_seq_sink(&c.bz2, BlockEngine::FusedStream(e2e_config(mode)), |chunk| {
                out.extend_from_slice(chunk);
            })
            .expect(arm_name);
            assert_eq!(sha256_hex(&out), want, "E2E mismatch {}/{arm_name}", c.name);
            let mut arena = Arena::default();
            let mut blk = Vec::new();
            for s in &snaps {
                let mut e = s.edges.clone();
                walk(
                    mode,
                    &mut e,
                    &s.spelling,
                    &s.inline16,
                    &s.lens,
                    s.n,
                    s.mark,
                    s.bits,
                    &mut arena,
                    &mut blk,
                );
                assert_eq!(blk, s.expected, "Walk mismatch {}/{arm_name}", c.name);
            }
            total_checks += 1;
        }
    }
    println!(
        "VERIFY_PASS: 0 mismatches across {} corpora x {} arms ({} checks)",
        corpora.len(),
        WalkMode::ALL.len(),
        total_checks
    );
}

fn cmd_anatomy(corpus_filter: Option<&str>, modes_arg: Option<&str>) {
    let corpora = filter_corpora(load_corpora_with_extra(), corpus_filter);
    let modes = parse_modes(modes_arg);
    println!(
        "corpus\tarm\tblocks\ttotal_m\tsteps_k4\tsteps_k3\tsteps_k2\tsteps_k1\tk_lt4_pct\tlat_units\tlat_vs_c0\tsegs_per_blk\tabs_per_blk\tchunks_per_blk\tavg_tails_kib\tmax_tails_kib\tarena_kib\tfallbacks"
    );
    for c in &corpora {
        let snaps = capture_open_snapshots(&c.bz2).expect(c.name);
        if snaps.is_empty() {
            continue;
        }
        let mut c0_lat = 0.0f64;
        for &mode in &modes {
            let mut st = WalkStats::default();
            let mut arena = Arena::default();
            let mut out = Vec::new();
            for s in &snaps {
                let mut e = s.edges.clone();
                walk_with_stats(
                    mode,
                    &mut e,
                    &s.spelling,
                    &s.inline16,
                    &s.lens,
                    s.n,
                    s.mark,
                    s.bits,
                    &mut arena,
                    &mut out,
                    &mut st,
                );
                assert_eq!(out, s.expected);
            }
            let tot = st.total_run_steps().max(1) as f64;
            let k_lt4_pct = 100.0 * (st.k_lt4_steps() as f64) / tot;
            let lat = st.latency_units();
            if mode == WalkMode::ShipS4KA16 {
                c0_lat = lat;
            }
            let lat_ratio = if c0_lat > 0.0 { lat / c0_lat } else { 1.0 };
            let b = st.blocks.max(1) as f64;
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.1}\t{:.4}\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{}",
                c.name,
                mode.name(),
                st.blocks,
                st.total_m,
                st.steps_k[4],
                st.steps_k[3],
                st.steps_k[2],
                st.steps_k[1],
                k_lt4_pct,
                lat,
                lat_ratio,
                st.segs_emitted as f64 / b,
                st.anchors_absorbed as f64 / b,
                st.chunks_flushed as f64 / b,
                (st.tails_bytes as f64 / b) / 1024.0,
                st.max_block_tails as f64 / 1024.0,
                arena.heap_bytes() as f64 / 1024.0,
                st.fallbacks,
            );
        }
    }
}

fn cmd_bench_walk(
    corpus_filter: Option<&str>,
    modes_arg: Option<&str>,
    rounds: usize,
    cold_mb: usize,
) {
    let corpora = filter_corpora(load_corpora_with_extra(), corpus_filter);
    let mut modes = parse_modes(modes_arg);
    if !modes.contains(&WalkMode::ShipS4KA16) {
        modes.insert(0, WalkMode::ShipS4KA16);
    }
    let mut flush_buf = if cold_mb > 0 {
        vec![0xA5u8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let regime = if cold_mb > 0 {
        format!("COLD{cold_mb}M")
    } else {
        "WARM".to_string()
    };
    println!(
        "corpus\tregime\tarm\trounds\tc0_med_ms\tarm_med_ms\tratio_med\tci_lo\tci_hi\twins\tiqr_med\tvalid\tarena_kib"
    );
    for c in &corpora {
        let snaps = capture_open_snapshots(&c.bz2).expect(c.name);
        if snaps.is_empty() {
            continue;
        }
        let mut scratch_edges: Vec<Vec<u32>> = snaps.iter().map(|s| s.edges.clone()).collect();
        let mut arenas: Vec<Arena> = modes.iter().map(|_| Arena::default()).collect();
        let mut out = Vec::with_capacity(1_000_000);
        // Warmup 1 round per arm.
        for (mi, &mode) in modes.iter().enumerate() {
            let _ = run_walk_snapshots(mode, &snaps, &mut scratch_edges, &mut arenas[mi], &mut out);
        }

        let mut times: Vec<Vec<f64>> = modes.iter().map(|_| Vec::with_capacity(rounds)).collect();
        let m_len = modes.len();
        for r in 0..rounds {
            for offset in 0..m_len {
                let mi = (r + offset) % m_len;
                let mode = modes[mi];
                if !flush_buf.is_empty() {
                    flush_l3(&mut flush_buf);
                }
                let ns = time_cpu_ns(|| {
                    let nb = run_walk_snapshots(
                        mode,
                        &snaps,
                        &mut scratch_edges,
                        &mut arenas[mi],
                        &mut out,
                    );
                    black_box(nb);
                });
                times[mi].push(ns as f64 / 1e6);
            }
        }
        let c0_idx = modes
            .iter()
            .position(|&m| m == WalkMode::ShipS4KA16)
            .unwrap();
        let c0_med = sorted_median(&times[c0_idx]);
        for (mi, &mode) in modes.iter().enumerate() {
            let arm_med = sorted_median(&times[mi]);
            let ratios: Vec<f64> = times[mi]
                .iter()
                .zip(times[c0_idx].iter())
                .map(|(a, b)| a / b)
                .collect();
            let (rmed, ci_lo, ci_hi) = bootstrap_ratio_ci(&ratios);
            let wins = ratios.iter().filter(|&&x| x < 1.0).count();
            let iqr = iqr_over_med(&times[mi]);
            let c0_iqr = iqr_over_med(&times[c0_idx]);
            let valid = if iqr <= 0.08 && c0_iqr <= 0.08 {
                "VALID"
            } else {
                "VOID"
            };
            println!(
                "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{}\t{:.2}",
                c.name,
                regime,
                mode.name(),
                rounds,
                c0_med,
                arm_med,
                rmed,
                ci_lo,
                ci_hi,
                wins,
                rounds,
                iqr,
                valid,
                arenas[mi].heap_bytes() as f64 / 1024.0
            );
        }
    }
}

fn cmd_bench_e2e(
    corpus_filter: Option<&str>,
    modes_arg: Option<&str>,
    rounds: usize,
    cold_mb: usize,
) {
    let corpora = filter_corpora(load_corpora_with_extra(), corpus_filter);
    let mut modes = parse_modes(modes_arg);
    if !modes.contains(&WalkMode::ShipS4KA16) {
        modes.insert(0, WalkMode::ShipS4KA16);
    }
    let mut flush_buf = if cold_mb > 0 {
        vec![0x5Au8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let regime = if cold_mb > 0 {
        format!("COLD{cold_mb}M")
    } else {
        "WARM".to_string()
    };
    // Arms: C0_ship, C0_unfused, plus each FusedStream(e2e_config(mode)).
    let mut arm_names: Vec<String> = vec!["C0_ship".into(), "C0_unfused".into()];
    for &m in &modes {
        arm_names.push(format!("V2b_{}", m.name()));
    }
    println!(
        "corpus\tregime\tarm\trounds\tc1_med_ms\tarm_med_ms\tratio_vs_c1\tci_lo\tci_hi\twins\tiqr_med\tvalid\tlanes_kib\ttotal_heap_kib"
    );
    for c in &corpora {
        let mut sink_sum = 0usize;
        // Warmup.
        for (ai, _) in arm_names.iter().enumerate() {
            match ai {
                0 => {
                    let out = mibz2::decode(&c.bz2).unwrap();
                    sink_sum ^= out.len();
                }
                1 => {
                    let _ = decode_seq_sink(&c.bz2, BlockEngine::UnfusedOpen, |ch| {
                        sink_sum ^= ch.len();
                    })
                    .unwrap();
                }
                k => {
                    let m = modes[k - 2];
                    let _ = decode_seq_sink(
                        &c.bz2,
                        BlockEngine::FusedStream(e2e_config(m)),
                        |ch| {
                            sink_sum ^= ch.len();
                        },
                    )
                    .unwrap();
                }
            }
        }
        black_box(sink_sum);

        let n_arms = arm_names.len();
        let mut times: Vec<Vec<f64>> = (0..n_arms).map(|_| Vec::with_capacity(rounds)).collect();
        let mut lanes_kib = vec![0.0f64; n_arms];
        let mut total_kib = vec![0.0f64; n_arms];
        for r in 0..rounds {
            for offset in 0..n_arms {
                let ai = (r + offset) % n_arms;
                if !flush_buf.is_empty() {
                    flush_l3(&mut flush_buf);
                }
                let ns = time_cpu_ns(|| match ai {
                    0 => {
                        let out = mibz2::decode(&c.bz2).unwrap();
                        black_box(out.len());
                    }
                    1 => {
                        let mut tot = 0usize;
                        let _ = decode_seq_sink(&c.bz2, BlockEngine::UnfusedOpen, |ch| {
                            tot += ch.len();
                            black_box(ch);
                        })
                        .unwrap();
                        black_box(tot);
                    }
                    k => {
                        let m = modes[k - 2];
                        let mut tot = 0usize;
                        let st = decode_seq_sink(
                            &c.bz2,
                            BlockEngine::FusedStream(e2e_config(m)),
                            |ch| {
                                tot += ch.len();
                                black_box(ch);
                            },
                        )
                        .unwrap();
                        lanes_kib[ai] = st.peak_heap.lanes_bytes as f64 / 1024.0;
                        total_kib[ai] = st.peak_heap.total() as f64 / 1024.0;
                        black_box(tot);
                    }
                });
                times[ai].push(ns as f64 / 1e6);
            }
        }
        let c1_idx = 2 + modes
            .iter()
            .position(|&m| m == WalkMode::ShipS4KA16)
            .unwrap();
        let c1_med = sorted_median(&times[c1_idx]);
        let c1_iqr = iqr_over_med(&times[c1_idx]);
        for ai in 0..n_arms {
            let arm_med = sorted_median(&times[ai]);
            let ratios: Vec<f64> = times[ai]
                .iter()
                .zip(times[c1_idx].iter())
                .map(|(a, b)| a / b)
                .collect();
            let (rmed, ci_lo, ci_hi) = bootstrap_ratio_ci(&ratios);
            let wins = ratios.iter().filter(|&&x| x < 1.0).count();
            let iqr = iqr_over_med(&times[ai]);
            let valid = if iqr <= 0.08 && c1_iqr <= 0.08 {
                "VALID"
            } else {
                "VOID"
            };
            println!(
                "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{}\t{:.2}\t{:.2}",
                c.name,
                regime,
                arm_names[ai],
                rounds,
                c1_med,
                arm_med,
                rmed,
                ci_lo,
                ci_hi,
                wins,
                rounds,
                iqr,
                valid,
                lanes_kib[ai],
                total_kib[ai]
            );
        }
    }
}

fn load_single_corpus(corpus_name: &str) -> Corpus {
    if let Ok(dir) = std::env::var("EXTRA_CORPORA_DIR") {
        let p = Path::new(&dir).join(format!("{corpus_name}.bz2"));
        if p.exists() {
            let bz2 = fs::read(&p).expect("read cached bz2");
            let raw = mibz2::decode(&bz2).expect("decode cached bz2");
            let raw_sha256 = sha256_hex(&raw);
            let bz2_sha256 = sha256_hex(&bz2);
            return Corpus {
                name: Box::leak(corpus_name.to_string().into_boxed_str()),
                raw,
                bz2,
                raw_sha256,
                bz2_sha256,
            };
        }
    }
    load_corpora_with_extra()
        .into_iter()
        .find(|c| c.name == corpus_name)
        .unwrap_or_else(|| panic!("unknown corpus: {corpus_name}"))
}

fn cmd_dump_corpora(dir: &str) {
    fs::create_dir_all(dir).expect("mkdir");
    for c in load_corpora_with_extra() {
        let p = Path::new(dir).join(format!("{}.bz2", c.name));
        fs::write(&p, &c.bz2).expect("write bz2");
        println!(
            "dumped {:18} bz2={:7} ({}) raw={:9} ({})",
            c.name,
            c.bz2.len(),
            &c.bz2_sha256[..16],
            c.raw.len(),
            &c.raw_sha256[..16]
        );
    }
}

fn cmd_cg_walk(corpus_name: &str, mode_name: &str) {
    let c = load_single_corpus(corpus_name);
    let mode = WalkMode::from_name(mode_name)
        .unwrap_or_else(|| panic!("unknown walk mode: {mode_name}"));
    let snaps = capture_open_snapshots(&c.bz2).expect(c.name);
    let mut scratch_edges: Vec<Vec<u32>> = snaps.iter().map(|s| s.edges.clone()).collect();
    let mut arena = Arena::default();
    let mut out = Vec::with_capacity(1_000_000);
    let nb = run_walk_snapshots(mode, &snaps, &mut scratch_edges, &mut arena, &mut out);
    println!(
        "CG_WALK corpus={} arm={} blocks={} bytes={} arena_kib={:.2}",
        c.name,
        mode.name(),
        snaps.len(),
        nb,
        arena.heap_bytes() as f64 / 1024.0
    );
}

fn load_bz2_only(corpus_name: &str) -> Vec<u8> {
    if let Ok(dir) = std::env::var("EXTRA_CORPORA_DIR") {
        let p = Path::new(&dir).join(format!("{corpus_name}.bz2"));
        if p.exists() {
            return fs::read(&p).expect("read cached bz2");
        }
    }
    load_single_corpus(corpus_name).bz2
}

fn cmd_cg_e2e(corpus_name: &str, mode_name: &str) {
    let bz2 = load_bz2_only(corpus_name);
    let mode = WalkMode::from_name(mode_name)
        .unwrap_or_else(|| panic!("unknown walk mode: {mode_name}"));
    let mut nb = 0usize;
    let st = decode_seq_sink(&bz2, BlockEngine::FusedStream(e2e_config(mode)), |ch| {
        nb += ch.len();
        black_box(ch);
    })
    .unwrap();
    println!(
        "CG_E2E corpus={} arm={} bytes={} lanes_kib={:.2} total_kib={:.2}",
        corpus_name,
        mode.name(),
        nb,
        st.peak_heap.lanes_bytes as f64 / 1024.0,
        st.peak_heap.total() as f64 / 1024.0
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("verify");
    match cmd {
        "verify" => cmd_verify(),
        "dump-corpora" => {
            let dir = args.get(2).map(|s| s.as_str()).unwrap_or("/tmp/amaw_corpora");
            cmd_dump_corpora(dir);
        }
        "anatomy" => {
            let corpus = args.get(2).map(|s| s.as_str());
            let modes = args.get(3).map(|s| s.as_str());
            cmd_anatomy(corpus, modes);
        }
        "bench-walk" => {
            let corpus = args.get(2).map(|s| s.as_str());
            let modes = args.get(3).map(|s| s.as_str());
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(7);
            let cold_mb: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(64);
            cmd_bench_walk(corpus, modes, rounds, cold_mb);
        }
        "bench-e2e" => {
            let corpus = args.get(2).map(|s| s.as_str());
            let modes = args.get(3).map(|s| s.as_str());
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(7);
            let cold_mb: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(64);
            cmd_bench_e2e(corpus, modes, rounds, cold_mb);
        }
        "cg-walk" => {
            let corpus = args.get(2).expect("corpus");
            let mode = args.get(3).expect("mode");
            cmd_cg_walk(corpus, mode);
        }
        "cg-e2e" => {
            let corpus = args.get(2).expect("corpus");
            let mode = args.get(3).expect("mode");
            cmd_cg_e2e(corpus, mode);
        }
        other => panic!("unknown command: {other}"),
    }
}
