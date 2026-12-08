#![forbid(unsafe_code)]
//! Paired alternating benchmark and conformance runner for `parallel-bitstream-scan-capability`.

use parallel_bitstream_scan::finder::{count_prefilter_hits, find_all, FinderVariant};
use parallel_bitstream_scan::scanner::{
    parallel_fused_decode, parallel_fused_decode_sink, parallel_fused_decode_windowed,
    parallel_scan_static, parallel_scan_workstealing, serial_scan, serial_scan_decode_opencells,
};
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

fn fnv1a_bytes(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn read_vmhwm_kib() -> Option<u64> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let num = rest.split_whitespace().next()?;
            return num.parse().ok();
        }
    }
    None
}

fn evict_l3(buf: &mut [u8], round: usize) {
    let mut acc: u64 = round as u64;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add((round & 0xff) as u8).wrapping_add(1);
        acc = acc.wrapping_add(buf[i] as u64);
    }
    black_box(acc);
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// Deterministic paired bootstrap 95% CI on median ratio `cand / base` (2000 resamples).
fn paired_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64) {
    let n = cand.len().min(base.len());
    assert!(n > 0);
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let med = median(&ratios);
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut boots = Vec::with_capacity(2000);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..2000 {
        sample.clear();
        for _ in 0..n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            sample.push(ratios[(x as usize) % n]);
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut corpora: Vec<(String, PathBuf)> = Vec::new();
    let mut rounds: usize = 11;
    let mut cold_mb: usize = 64;
    let mut chunk_kib: usize = 256;
    let mut build_tag = String::from("default");
    let mut mode = String::from("all");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--corpus" => {
                i += 1;
                let spec = &args[i];
                let (name, path) = spec.split_once(':').expect("--corpus NAME:PATH");
                corpora.push((name.to_string(), PathBuf::from(path)));
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("rounds");
            }
            "--cold-mb" => {
                i += 1;
                cold_mb = args[i].parse().expect("cold-mb");
            }
            "--chunk-kib" => {
                i += 1;
                chunk_kib = args[i].parse().expect("chunk-kib");
            }
            "--build-tag" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--mode" => {
                i += 1;
                mode = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    assert!(!corpora.is_empty(), "pass at least one --corpus NAME:PATH");
    let chunk_bytes = chunk_kib * 1024;
    let mut evict_buf = vec![0u8; cold_mb * 1024 * 1024];

    println!(
        "# parallel-bitstream-scan benchmark | build={build_tag} rounds={rounds} cold_mb={cold_mb} chunk_kib={chunk_kib}"
    );

    for (name, path) in &corpora {
        let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        println!(
            "\n=== CORPUS {name} | compressed={} B ({:.2} MiB) ===",
            data.len(),
            data.len() as f64 / (1024.0 * 1024.0)
        );

        // 1. Exactness gate on full corpus.
        let (ref_meta, _) = serial_scan(&data).expect("serial_scan failed");
        let ref_bytes = mibz2::decode_parallel(&data, 2).expect("mibz2::decode_parallel failed");
        let ref_hash = fnv1a_bytes(&ref_bytes);
        let decoded_len = ref_bytes.len();
        drop(ref_bytes);

        let f1_hits = find_all(FinderVariant::Stride4U16, &data);
        for &fv in &FinderVariant::ALL[2..] {
            assert_eq!(find_all(fv, &data), f1_hits, "{name}: F1 != {}", fv.name());
        }
        // Verify F0 bit-by-bit matches F4 on first 256 KiB (exact prefix check).
        let pfx = data.len().min(256 * 1024);
        assert_eq!(
            find_all(FinderVariant::RefBitscan, &data[..pfx]),
            find_all(FinderVariant::Chunks32Nospill8K, &data[..pfx]),
            "{name}: F0 != F4 on 256 KiB prefix"
        );

        let fast_finder = FinderVariant::Chunks32Nospill8K;
        let win_bytes = 2 * 1024 * 1024;

        for t in [1usize, 2] {
            let (m1, st1) = parallel_scan_static(&data, t, fast_finder).unwrap();
            assert_eq!(m1, ref_meta, "{name}: S1(t={t}) meta mismatch");
            assert_eq!(
                st1.chain_fallback_rescans, 0,
                "{name}: S1(t={t}) fallback != 0"
            );
            let (m2, st2) = parallel_scan_workstealing(&data, t, chunk_bytes, fast_finder).unwrap();
            assert_eq!(m2, ref_meta, "{name}: S2(t={t}) meta mismatch");
            assert_eq!(
                st2.chain_fallback_rescans, 0,
                "{name}: S2(t={t}) fallback != 0"
            );
            let (d3_bytes, d3_st) =
                parallel_fused_decode_windowed(&data, t, win_bytes, chunk_bytes, fast_finder)
                    .unwrap();
            assert_eq!(
                d3_bytes.len(),
                decoded_len,
                "{name}: D3(t={t}) len mismatch"
            );
            assert_eq!(
                fnv1a_bytes(&d3_bytes),
                ref_hash,
                "{name}: D3(t={t}) hash mismatch"
            );
            assert_eq!(
                d3_st.scan.chain_fallback_rescans, 0,
                "{name}: D3(t={t}) fallback != 0"
            );
            let mut sink_h: u64 = 0xcbf2_9ce4_8422_2325;
            let mut sink_n = 0usize;
            let sink_st =
                parallel_fused_decode_sink(&data, t, win_bytes, chunk_bytes, fast_finder, |blk| {
                    sink_n += blk.len();
                    for &b in blk {
                        sink_h ^= b as u64;
                        sink_h = sink_h.wrapping_mul(0x0100_0000_01b3);
                    }
                })
                .unwrap();
            assert_eq!(sink_n, decoded_len, "{name}: D3_sink(t={t}) len mismatch");
            assert_eq!(sink_h, ref_hash, "{name}: D3_sink(t={t}) hash mismatch");
            assert_eq!(sink_st.scan.chain_fallback_rescans, 0);
        }
        let (d2_bytes, _) = parallel_fused_decode(&data, 2, chunk_bytes, fast_finder).unwrap();
        assert_eq!(fnv1a_bytes(&d2_bytes), ref_hash);
        drop(d2_bytes);
        let (d1_bytes, _) = serial_scan_decode_opencells(&data).unwrap();
        assert_eq!(d1_bytes.len(), decoded_len);
        assert_eq!(fnv1a_bytes(&d1_bytes), ref_hash);
        drop(d1_bytes);

        let n_blk_hits = f1_hits
            .iter()
            .filter(|h| h.kind == parallel_bitstream_scan::finder::MagicKind::Block)
            .count();
        let n_end_hits = f1_hits.len() - n_blk_hits;
        let (p8, h8) = count_prefilter_hits(FinderVariant::Chunks32Nospill8K, &data);
        let (p1, h1) = count_prefilter_hits(FinderVariant::Chunks32Nospill1K, &data);
        println!(
            "EXACT PASS | blocks={} decoded={} B ({:.2} MiB) hash={ref_hash:#018x} | magics(blk={n_blk_hits},end={n_end_hits}) | prefilter_8k={h8}/{p8} ({:.4}%) prefilter_1k={h1}/{p1} ({:.4}%)",
            ref_meta.len(),
            decoded_len,
            decoded_len as f64 / (1024.0 * 1024.0),
            100.0 * h8 as f64 / p8.max(1) as f64,
            100.0 * h1 as f64 / p1.max(1) as f64,
        );

        // 2. Finder benchmark (F0 prefix + F1..F5 full, warm & cold).
        if mode == "all" || mode == "finder" {
            let t0 = Instant::now();
            let f0_pfx = find_all(FinderVariant::RefBitscan, &data[..pfx]);
            let f0_ms = t0.elapsed().as_secs_f64() * 1000.0;
            black_box(&f0_pfx);
            let f0_gbs = (pfx as f64 / 1e9) / (f0_ms / 1000.0);
            println!(
                "FINDER F0_ref_bitscan (256KiB pfx): {:.3} ms ({:.4} GB/s)",
                f0_ms, f0_gbs
            );

            let variants = &FinderVariant::ALL[1..]; // F1..F5
            for &(cache_label, cold) in &[("warm", false), ("cold64", true)] {
                let mut ms_by_v: Vec<Vec<f64>> = (0..variants.len())
                    .map(|_| Vec::with_capacity(rounds))
                    .collect();
                for r in 0..rounds {
                    let mut slot = vec![0.0f64; variants.len()];
                    for step in 0..variants.len() {
                        let arm = (r + step) % variants.len();
                        if cold {
                            evict_l3(&mut evict_buf, r * variants.len() + arm);
                        }
                        let t = Instant::now();
                        let hits = find_all(variants[arm], &data);
                        let ms = t.elapsed().as_secs_f64() * 1000.0;
                        black_box(hits.len());
                        slot[arm] = ms;
                    }
                    for a in 0..variants.len() {
                        ms_by_v[a].push(slot[a]);
                    }
                }
                let gb = data.len() as f64 / 1e9;
                for (a, v) in variants.iter().enumerate() {
                    let m = median(&ms_by_v[a]);
                    println!(
                        "FINDER [{cache_label:6}] {:18}: median={m:.3} ms ({:.2} GB/s)",
                        v.name(),
                        gb / (m / 1000.0)
                    );
                }
            }
        }

        // 3. Pure scan benchmark: S0 vs S1(1), S2(1), S1(2), S2(2) using F4 (chunks32_8k).
        if mode == "all" || mode == "scan" {
            for &(cache_label, cold) in &[("warm", false), ("cold64", true)] {
                let mut times: [Vec<f64>; 5] = Default::default();
                let mut last_s2_1 = None;
                let mut last_s2_2 = None;
                for r in 0..rounds {
                    let mut slot = [0.0f64; 5];
                    for step in 0..5 {
                        let arm = (r + step) % 5;
                        if cold {
                            evict_l3(&mut evict_buf, r * 10 + arm);
                        }
                        let t = Instant::now();
                        match arm {
                            0 => {
                                let (m, _) = serial_scan(&data).unwrap();
                                black_box(m.len());
                            }
                            1 => {
                                let (m, _) = parallel_scan_static(&data, 1, fast_finder).unwrap();
                                black_box(m.len());
                            }
                            2 => {
                                let (m, st) =
                                    parallel_scan_workstealing(&data, 1, chunk_bytes, fast_finder)
                                        .unwrap();
                                black_box(m.len());
                                last_s2_1 = Some(st);
                            }
                            3 => {
                                let (m, _) = parallel_scan_static(&data, 2, fast_finder).unwrap();
                                black_box(m.len());
                            }
                            _ => {
                                let (m, st) =
                                    parallel_scan_workstealing(&data, 2, chunk_bytes, fast_finder)
                                        .unwrap();
                                black_box(m.len());
                                last_s2_2 = Some(st);
                            }
                        }
                        slot[arm] = t.elapsed().as_secs_f64() * 1000.0;
                    }
                    for a in 0..5 {
                        times[a].push(slot[a]);
                    }
                }
                let s0_med = median(&times[0]);
                println!(
                    "SCAN   [{cache_label:6}] S0_serial        : median={s0_med:.2} ms (1.000x)"
                );
                for (idx, label) in [
                    (1, "S1_static_1T"),
                    (2, "S2_steal_1T"),
                    (3, "S1_static_2T"),
                    (4, "S2_steal_2T"),
                ] {
                    let m = median(&times[idx]);
                    let (rmed, rlo, rhi) = paired_ratio_ci(&times[idx], &times[0]);
                    println!(
                        "SCAN   [{cache_label:6}] {label:16}: median={m:.2} ms | ratio/S0={rmed:.4}x [{rlo:.4}, {rhi:.4}]"
                    );
                }
                if let Some(st) = last_s2_1 {
                    println!(
                        "  S2(1T) phases: finder={:.2} ms spec_scan={:.2} ms reconcile={:.3} ms fp_disc={} fallback={}",
                        st.finder_ns as f64 / 1e6,
                        st.spec_scan_ns as f64 / 1e6,
                        st.reconcile_ns as f64 / 1e6,
                        st.false_positives_discarded,
                        st.chain_fallback_rescans,
                    );
                }
                if let Some(st) = last_s2_2 {
                    println!(
                        "  S2(2T) sum_thread_phases: finder={:.2} ms spec_scan={:.2} ms reconcile={:.3} ms fp_disc={} fallback={}",
                        st.finder_ns as f64 / 1e6,
                        st.spec_scan_ns as f64 / 1e6,
                        st.reconcile_ns as f64 / 1e6,
                        st.false_positives_discarded,
                        st.chain_fallback_rescans,
                    );
                }
            }
        }

        // 4. End-to-end decode benchmark: D0(1), D0(2), D1(1), D3_win(1), D3_win(2), D3_sink(2).
        if mode == "all" || mode == "decode" {
            for &(cache_label, cold) in &[("warm", false), ("cold64", true)] {
                let mut times: [Vec<f64>; 6] = Default::default();
                let mut last_d3_1 = None;
                let mut last_d3_2 = None;
                let mut last_d3_sink2 = None;
                for r in 0..rounds {
                    let mut slot = [0.0f64; 6];
                    for step in 0..6 {
                        let arm = (r + step) % 6;
                        if cold {
                            evict_l3(&mut evict_buf, r * 20 + arm);
                        }
                        let t = Instant::now();
                        match arm {
                            0 => {
                                let out = mibz2::decode_parallel(&data, 1).unwrap();
                                black_box(out.len());
                            }
                            1 => {
                                let out = mibz2::decode_parallel(&data, 2).unwrap();
                                black_box(out.len());
                            }
                            2 => {
                                let (out, _) = serial_scan_decode_opencells(&data).unwrap();
                                black_box(out.len());
                            }
                            3 => {
                                let (out, st) = parallel_fused_decode_windowed(
                                    &data,
                                    1,
                                    win_bytes,
                                    chunk_bytes,
                                    fast_finder,
                                )
                                .unwrap();
                                black_box(out.len());
                                last_d3_1 = Some(st);
                            }
                            4 => {
                                let (out, st) = parallel_fused_decode_windowed(
                                    &data,
                                    2,
                                    win_bytes,
                                    chunk_bytes,
                                    fast_finder,
                                )
                                .unwrap();
                                black_box(out.len());
                                last_d3_2 = Some(st);
                            }
                            _ => {
                                let mut sink_bytes = 0usize;
                                let st = parallel_fused_decode_sink(
                                    &data,
                                    2,
                                    win_bytes,
                                    chunk_bytes,
                                    fast_finder,
                                    |blk| {
                                        sink_bytes += blk.len();
                                        black_box(blk.as_ptr());
                                    },
                                )
                                .unwrap();
                                black_box(sink_bytes);
                                last_d3_sink2 = Some(st);
                            }
                        }
                        slot[arm] = t.elapsed().as_secs_f64() * 1000.0;
                    }
                    for a in 0..6 {
                        times[a].push(slot[a]);
                    }
                }
                let dec_mb = decoded_len as f64 / 1e6;
                let labels = [
                    "D0_shipped_1T",
                    "D0_shipped_2T",
                    "D1_serial_open_1T",
                    "D3_win_fused_1T",
                    "D3_win_fused_2T",
                    "D3_sink_fused_2T",
                ];
                for idx in 0..6 {
                    let m = median(&times[idx]);
                    let mbs = dec_mb / (m / 1000.0);
                    println!(
                        "DECODE [{cache_label:6}] {:18}: median={m:.2} ms ({mbs:.1} MB/s)",
                        labels[idx]
                    );
                }
                let (r_1t, lo_1t, hi_1t) = paired_ratio_ci(&times[3], &times[2]);
                let (r_2t_d0, lo_2t_d0, hi_2t_d0) = paired_ratio_ci(&times[4], &times[1]);
                let (r_sink_d0, lo_sk, hi_sk) = paired_ratio_ci(&times[5], &times[1]);
                let (r_scale, lo_sc, hi_sc) = paired_ratio_ci(&times[4], &times[3]);
                println!(
                    "  ratios: D3(1T)/D1(1T)={r_1t:.4}x [{lo_1t:.4}, {hi_1t:.4}] | D3(2T)/D0(2T)={r_2t_d0:.4}x [{lo_2t_d0:.4}, {hi_2t_d0:.4}] | D3_sink(2T)/D0(2T)={r_sink_d0:.4}x [{lo_sk:.4}, {hi_sk:.4}] | D3(2T)/D3(1T)={r_scale:.4}x [{lo_sc:.4}, {hi_sc:.4}]"
                );
                if let Some(st) = last_d3_1 {
                    println!(
                        "  D3_win(1T) phases: finder={:.2} ms scan={:.2} ms decode={:.2} ms reconcile={:.3} ms assemble={:.2} ms",
                        st.scan.finder_ns as f64 / 1e6,
                        st.scan.spec_scan_ns as f64 / 1e6,
                        st.decode_ns as f64 / 1e6,
                        st.scan.reconcile_ns as f64 / 1e6,
                        st.assemble_ns as f64 / 1e6,
                    );
                }
                if let Some(st) = last_d3_2 {
                    println!(
                        "  D3_win(2T) sum_phases: finder={:.2} ms scan={:.2} ms decode={:.2} ms reconcile={:.3} ms assemble={:.2} ms",
                        st.scan.finder_ns as f64 / 1e6,
                        st.scan.spec_scan_ns as f64 / 1e6,
                        st.decode_ns as f64 / 1e6,
                        st.scan.reconcile_ns as f64 / 1e6,
                        st.assemble_ns as f64 / 1e6,
                    );
                }
                if let Some(st) = last_d3_sink2 {
                    println!(
                        "  D3_sink(2T) sum_phases: finder={:.2} ms scan={:.2} ms decode={:.2} ms reconcile={:.3} ms sink={:.3} ms",
                        st.scan.finder_ns as f64 / 1e6,
                        st.scan.spec_scan_ns as f64 / 1e6,
                        st.decode_ns as f64 / 1e6,
                        st.scan.reconcile_ns as f64 / 1e6,
                        st.assemble_ns as f64 / 1e6,
                    );
                }
            }
        }
    }

    if let Some(hwm) = read_vmhwm_kib() {
        println!("\nVmHWM: {} KiB ({:.2} MiB)", hwm, hwm as f64 / 1024.0);
    }
}
