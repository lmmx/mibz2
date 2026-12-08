#![forbid(unsafe_code)]
//! CLI driver for `decoder-composition--adaptive-limit-slab-stitch-open`:
//! - `verify <corpus_dir>`: bit-exact parity across `wikidata.bz2` + 6 guards + heap audit
//! - `census <wiki_train.bz2>`: Stage 1 train-set empirical dissection of `L = 2..16`, per-byte
//!   heterogeneity, and online `AdaptiveChunk0` rules
//! - `bench <corpus.bz2> <warm|cold64> <rounds> <arm1,arm2,...>`: interleaved rotating steal-free
//!   thread-CPU benchmark (`/proc/thread-self/schedstat`) with bootstrap 95% CI & IQR gate
//! - `single <corpus.bz2> <arm>`: single-pass execution for deterministic Callgrind profiling

use adaptive_limit_slab_stitch_open::open_core::{AdaptiveRule, EmitMode, LimitPolicy, OpenConfig};
use adaptive_limit_slab_stitch_open::pipeline::{decode_stream_sink, BlockEngine};
use std::path::Path;
use std::time::Instant;

fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(buf[i]));
        i += 64;
    }
    std::hint::black_box(acc);
}

fn parse_arm(name: &str) -> (String, BlockEngine) {
    let engine = match name {
        "C0_ship" => BlockEngine::ShippedOpen,
        "C1_v2b" => BlockEngine::FusedStream(OpenConfig::C1_V2B),
        "M2_u16_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(16),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M1_u14_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(14),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u12_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(12),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u10_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(10),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u8_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(8),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u6_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(6),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u4_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(4),
            emit: EmitMode::StandardStitch,
        }),
        "M1_u2_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(2),
            emit: EmitMode::StandardStitch,
        }),
        "M12_u14_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(14),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_u12_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(12),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_u10_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(10),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_u8_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(8),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_u6_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(6),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_u4_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::Uniform(4),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M1_ml8_16_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage {
                lo: 8,
                hi: 16,
                min_med_rows: 16,
            }),
            emit: EmitMode::StandardStitch,
        }),
        "M12_ml8_16_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::MediumLeverage {
                lo: 8,
                hi: 16,
                min_med_rows: 16,
            }),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M1_cm8_12_16_a10_std" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                lo: 8,
                mid: 12,
                hi: 16,
                alpha: 10,
            }),
            emit: EmitMode::StandardStitch,
        }),
        "M12_cm8_12_16_a10_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                lo: 8,
                mid: 12,
                hi: 16,
                alpha: 10,
            }),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_cm6_10_16_a8_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                lo: 6,
                mid: 10,
                hi: 16,
                alpha: 8,
            }),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_cm4_8_16_a6_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                lo: 4,
                mid: 8,
                hi: 16,
                alpha: 6,
            }),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        "M12_cm8_12_16_a14_fused" => BlockEngine::FusedStream(OpenConfig {
            limit_policy: LimitPolicy::AdaptiveChunk0(AdaptiveRule::CostModel {
                lo: 8,
                mid: 12,
                hi: 16,
                alpha: 14,
            }),
            emit: EmitMode::FusedSlabRleCrc,
        }),
        other => panic!("unknown arm: {other}"),
    };
    (name.to_string(), engine)
}

fn fnv1a_update(mut h: u64, data: &[u8]) -> u64 {
    for &b in data {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn cmd_verify(corpus_dir: &str) {
    let base = Path::new(corpus_dir);
    let files = [
        ("wikidata", base.join("wikidata.bz2")),
        ("text", base.join("gen/text.bz2")),
        ("runs", base.join("gen/runs.bz2")),
        ("records", base.join("gen/records.bz2")),
        ("random", base.join("gen/random.bz2")),
        ("pattern", base.join("gen/pattern.bz2")),
        ("onebyte", base.join("gen/onebyte.bz2")),
    ];
    let arm_names = [
        "C0_ship",
        "C1_v2b",
        "M2_u16_fused",
        "M1_u12_std",
        "M12_u12_fused",
        "M1_u10_std",
        "M12_u10_fused",
        "M1_u8_std",
        "M12_u8_fused",
        "M12_u6_fused",
        "M12_u4_fused",
        "M12_ml8_16_fused",
        "M12_cm8_12_16_a10_fused",
        "M12_cm6_10_16_a8_fused",
        "M12_cm8_12_16_a14_fused",
    ];
    println!("corpus\tarm\tbytes\tfnv1a\tblocks_open\tchimeric\theap_kib\tedges_kib\tinline_kib\tlanes_kib");
    let mut mismatches = 0usize;
    let mut checks = 0usize;
    for (cname, path) in &files {
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let mut ref_hash = None;
        let mut ref_bytes = 0usize;
        for &aname in &arm_names {
            let (_, eng) = parse_arm(aname);
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            let mut nbytes = 0usize;
            let stats = decode_stream_sink(&data, eng, false, |chunk| {
                h = fnv1a_update(h, chunk);
                nbytes += chunk.len();
            })
            .unwrap_or_else(|e| panic!("verify failed {cname} {aname}: {e:?}"));
            checks += 1;
            if let Some(rh) = ref_hash {
                if h != rh || nbytes != ref_bytes {
                    eprintln!("MISMATCH {cname} {aname}: got ({nbytes}, {h:016x}) vs ({ref_bytes}, {rh:016x})");
                    mismatches += 1;
                }
            } else {
                ref_hash = Some(h);
                ref_bytes = nbytes;
            }
            let open_cnt = stats.routes.blocks_open_streamed + stats.routes.blocks_open_maxruns;
            let hb = stats.peak_heap;
            println!(
                "{cname}\t{aname}\t{nbytes}\t{h:016x}\t{open_cnt}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                stats.routes.blocks_chimeric_fallback,
                hb.total() as f64 / 1024.0,
                hb.edges_bytes as f64 / 1024.0,
                hb.inline_bytes as f64 / 1024.0,
                hb.lanes_bytes as f64 / 1024.0,
            );
        }
    }
    assert_eq!(mismatches, 0, "VERIFY_FAIL: {mismatches} mismatches");
    eprintln!("VERIFY_PASS: 0 mismatches across {checks} corpus x arm runs");
}

fn cmd_census(corpus_path: &str) {
    let data = std::fs::read(corpus_path).expect("read train corpus");
    let arm_names = [
        "C1_v2b",
        "M1_u14_std",
        "M1_u12_std",
        "M1_u10_std",
        "M1_u8_std",
        "M1_u6_std",
        "M1_u4_std",
        "M1_u2_std",
        "M1_ml8_16_std",
        "M1_cm8_12_16_a10_std",
        "M12_cm6_10_16_a8_fused",
        "M12_cm4_8_16_a6_fused",
        "M12_cm8_12_16_a14_fused",
    ];
    println!(
        "arm\topen_blks\tchim\tm_total\tm_pct_n\tns_total\tmax_ns\twords_total\tavg_edges_kib\tavg_inline_kib\tavg_spell_kib\tlit_pct\tshort_pct\tlong_pct\twide_blks\tpeak_heap_kib"
    );
    for &aname in &arm_names {
        let (_, eng) = parse_arm(aname);
        let stats = decode_stream_sink(&data, eng, true, |c| {
            std::hint::black_box(c.len());
        })
        .expect("census decode");
        let nb = stats.census.len().max(1);
        let sum_n: usize = stats.census.iter().map(|c| c.n).sum();
        let sum_m: usize = stats.census.iter().map(|c| c.m).sum();
        let sum_ns: usize = stats.census.iter().map(|c| c.ns).sum();
        let max_ns: usize = stats.census.iter().map(|c| c.ns).max().unwrap_or(0);
        let sum_words: usize = stats.census.iter().map(|c| c.words).sum();
        let sum_edges: usize = stats.census.iter().map(|c| c.edges_bytes).sum();
        let sum_inline: usize = stats.census.iter().map(|c| c.inline_bytes).sum();
        let sum_spell: usize = stats.census.iter().map(|c| c.spelling_bytes).sum();
        let sum_lit: usize = stats.census.iter().map(|c| c.lit_edges).sum();
        let sum_short: usize = stats.census.iter().map(|c| c.short_edges).sum();
        let sum_long: usize = stats.census.iter().map(|c| c.long_edges).sum();
        let wide_blks: usize = stats.census.iter().filter(|c| c.wide_fallback).count();
        let edge_den = (sum_lit + sum_short + sum_long).max(1) as f64;
        println!(
            "{aname}\t{}\t{}\t{sum_m}\t{:.2}\t{sum_ns}\t{max_ns}\t{sum_words}\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{wide_blks}\t{:.1}",
            stats.census.len(),
            stats.routes.blocks_chimeric_fallback,
            100.0 * sum_m as f64 / sum_n.max(1) as f64,
            (sum_edges as f64 / nb as f64) / 1024.0,
            (sum_inline as f64 / nb as f64) / 1024.0,
            (sum_spell as f64 / nb as f64) / 1024.0,
            100.0 * sum_lit as f64 / edge_den,
            100.0 * sum_short as f64 / edge_den,
            100.0 * sum_long as f64 / edge_den,
            stats.peak_heap.total() as f64 / 1024.0,
        );
    }
}

fn median(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn iqr_over_med(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let q1 = s[n / 4];
    let q3 = s[(3 * n) / 4];
    (q3 - q1) / median(&s)
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len();
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median(&ratios);
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut boots = Vec::with_capacity(10_000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..10_000 {
        for slot in &mut sample {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((rng >> 33) as usize) % n;
            *slot = ratios[idx];
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[250], boots[9750], wins)
}

fn cmd_bench(corpus_path: &str, mode: &str, rounds: usize, arms_csv: &str) {
    let data = std::fs::read(corpus_path).expect("read corpus");
    let cname = Path::new(corpus_path)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let cold = match mode {
        "warm" => false,
        "cold64" => true,
        other => panic!("mode must be warm|cold64, got {other}"),
    };
    let arms: Vec<(String, BlockEngine)> = arms_csv.split(',').map(parse_arm).collect();
    let na = arms.len();
    let mut evict_buf = if cold {
        vec![0x5Au8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // 1 untimed warmup pass per arm
    for (aname, eng) in &arms {
        let mut h = 0u64;
        let _ = decode_stream_sink(&data, *eng, false, |c| {
            h = h.wrapping_add(c.len() as u64);
        })
        .unwrap_or_else(|e| panic!("warmup {aname}: {e:?}"));
        std::hint::black_box(h);
    }

    println!("corpus\tmode\tround\tarm\tcpu_ms\twall_ms\tbytes");
    let mut cpu_by_arm: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); na];
    for r in 0..rounds {
        for step in 0..na {
            let idx = (r + step) % na;
            let (ref aname, eng) = arms[idx];
            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = thread_cpu_ns();
            let t0 = Instant::now();
            let mut sum = 0u64;
            let stats = decode_stream_sink(&data, eng, false, |chunk| {
                if !chunk.is_empty() {
                    sum = sum
                        .wrapping_add(u64::from(chunk[0]))
                        .wrapping_add(u64::from(chunk[chunk.len() - 1]));
                }
            })
            .unwrap_or_else(|e| panic!("bench {aname} round {r}: {e:?}"));
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let cpu_ms = (thread_cpu_ns() - c0) as f64 * 1e-6;
            std::hint::black_box(sum);
            cpu_by_arm[idx].push(cpu_ms);
            println!(
                "{cname}\t{mode}\t{r}\t{aname}\t{cpu_ms:.3}\t{wall_ms:.3}\t{}",
                stats.decoded_bytes
            );
        }
    }

    // Find C1_v2b index (default 0 if absent)
    let base_idx = arms.iter().position(|(n, _)| n == "C1_v2b").unwrap_or(0);
    let base_cpu = &cpu_by_arm[base_idx];
    eprintln!(
        "\n=== SUMMARY {cname} ({mode}, n={rounds}, base={}) ===",
        arms[base_idx].0
    );
    eprintln!("arm\tmed_ms\tiqr_med\tvalid\tratio_vs_base\tci95_lo\tci95_hi\twins");
    for (idx, (aname, _)) in arms.iter().enumerate() {
        let xs = &cpu_by_arm[idx];
        let med = median(xs);
        let iqr = iqr_over_med(xs);
        let valid = if iqr <= 0.08 { "VALID" } else { "VOID" };
        let (rat, lo, hi, wins) = bootstrap_ratio_ci(xs, base_cpu);
        eprintln!(
            "{aname}\t{med:.3}\t{iqr:.4}\t{valid}\t{rat:.4}\t{lo:.4}\t{hi:.4}\t{wins}/{rounds}"
        );
    }
}

fn cmd_single(corpus_path: &str, arm: &str) {
    let data = std::fs::read(corpus_path).expect("read corpus");
    let (_, eng) = parse_arm(arm);
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let stats = decode_stream_sink(&data, eng, false, |chunk| {
        if !chunk.is_empty() {
            h = h
                .wrapping_add(u64::from(chunk[0]))
                .wrapping_add(chunk.len() as u64);
        }
    })
    .unwrap_or_else(|e| panic!("single {arm}: {e:?}"));
    println!(
        "arm={arm} bytes={} blocks={} hash={h:016x}",
        stats.decoded_bytes, stats.blocks
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify") => cmd_verify(&args[2]),
        Some("census") => cmd_census(&args[2]),
        Some("bench") => {
            let corpus = &args[2];
            let mode = &args[3];
            let rounds: usize = args[4].parse().expect("rounds");
            let arms = &args[5];
            cmd_bench(corpus, mode, rounds, arms);
        }
        Some("single") => cmd_single(&args[2], &args[3]),
        _ => {
            eprintln!("Usage:");
            eprintln!("  verify <corpus_dir>");
            eprintln!("  census <wiki_train.bz2>");
            eprintln!("  bench <corpus.bz2> <warm|cold64> <rounds> <arm1,arm2,...>");
            eprintln!("  single <corpus.bz2> <arm>");
            std::process::exit(2);
        }
    }
}
