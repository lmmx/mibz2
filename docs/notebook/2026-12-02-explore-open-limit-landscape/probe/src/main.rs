#![forbid(unsafe_code)]

mod open;

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use open::{BlockMetrics, Kernel, Selection};
use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

struct BlockData {
    index: usize,
    n: usize,
    p: u32,
    records: Vec<u16>,
    runs_obj: Runs,
    #[allow(dead_code)]
    open_admitted: bool,
    r_over_n: f64,
    ref_hash: u64,
    ref_len: usize,
    /// Per-byte total rows and maximal run counts (for non-uniform strip selection policies)
    byte_rows: [u32; 256],
    byte_runs: [u32; 256],
    max_runs: usize,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Exact production `OpenCells` admission predicate (mirrors `src/open.rs:1021-1037` at `bff974f7`).
fn prod_open_admits(records: &[u16], n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        return false;
    }
    let r = records.len();
    if r * 64 < n || r * 100 >= n * 21 {
        return false;
    }
    if r * 10 < n {
        return true;
    }
    // Dense band 0.10 <= r/n < 0.21: check m <= min(256_000, 0.27*n) and strips <= 16_384 at LIMIT=16
    let cap_m = 256_000u32.min((n as u64 * 27 / 100) as u32);
    let mut pos = 0u32;
    let mut i = 0usize;
    let mut m = 0u32;
    let mut ns = 0usize;
    while i < r {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < r && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        let end = pos + w;
        if w > 16 && (pos..end).contains(&p) {
            if pos < p {
                ns += 1;
            }
            m += 1;
            if p + 1 < end {
                ns += 1;
            }
        } else if w <= 16 {
            m += w;
        } else {
            ns += 1;
        }
        pos = end;
    }
    m <= cap_m && ns <= 16_384
}

fn load_blocks(path: &str, open_only: bool) -> Vec<BlockData> {
    let data = fs::read(path).expect("read bz2");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut out = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;

    loop {
        match scanner.next(syms).expect("scan block") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("runs::front");
                let p = symbols.orig_ptr;
                let records = r_obj.records().to_vec();
                let admitted = prod_open_admits(&records, n, p);
                if (!open_only || admitted) && n > 0 && n <= 900_000 && (p as usize) < n {
                    assert!(
                        seg.invert_runs(&r_obj, n, p, &mut out, kernels),
                        "Segmented::invert_runs failed on block {idx}"
                    );
                    let ref_hash = fnv1a(&out);
                    let ref_len = out.len();

                    // Compute maximal-run byte statistics
                    let mut byte_rows = [0u32; 256];
                    let mut byte_runs = [0u32; 256];
                    let mut max_runs = 0usize;
                    let mut i = 0usize;
                    while i < records.len() {
                        let c = (records[i] >> 8) as u8;
                        let mut w = u32::from(records[i] & 255);
                        i += 1;
                        while i < records.len() && (records[i] >> 8) as u8 == c {
                            w += u32::from(records[i] & 255);
                            i += 1;
                        }
                        byte_rows[usize::from(c)] += w;
                        byte_runs[usize::from(c)] += 1;
                        max_runs += 1;
                    }

                    blocks.push(BlockData {
                        index: idx,
                        n,
                        p,
                        r_over_n: records.len() as f64 / n as f64,
                        records,
                        runs_obj: r_obj,
                        open_admitted: admitted,
                        ref_hash,
                        ref_len,
                        byte_rows,
                        byte_runs,
                        max_runs,
                    });
                }
                syms = symbols.syms;
                idx += 1;
            }
        }
    }
    blocks
}

#[derive(Clone, Debug)]
enum PolicySpec {
    Segmented,
    Uniform {
        limit: u32,
        fast_wide: bool,
    },
    /// Eliminate runs > limit ONLY on the top-K bytes by total rows in the block
    TopKBytes {
        k: usize,
        limit: u32,
        fast_wide: bool,
    },
    /// Eliminate runs > limit ONLY on the top-K bytes by mean maximal run width (rows/runs)
    TopKMeanWidth {
        k: usize,
        limit: u32,
        fast_wide: bool,
    },
    /// Eliminate runs > limit ONLY on bytes with mean maximal run width >= min_mean
    MinMeanWidth {
        min_mean: u32,
        limit: u32,
        fast_wide: bool,
    },
    /// Density-adaptive uniform limit based on r/n
    AdaptiveDensity,
}

fn parse_policy(name: &str) -> PolicySpec {
    if name == "segmented" {
        return PolicySpec::Segmented;
    }
    if name == "adapt_density" {
        return PolicySpec::AdaptiveDensity;
    }
    if let Some(rest) = name.strip_prefix("u") {
        if let Some(num) = rest.strip_suffix("_orig") {
            let limit: u32 = num.parse().expect("valid uN_orig");
            return PolicySpec::Uniform {
                limit,
                fast_wide: false,
            };
        }
        if let Some(num) = rest.strip_suffix("_wide") {
            let limit: u32 = num.parse().expect("valid uN_wide");
            return PolicySpec::Uniform {
                limit,
                fast_wide: true,
            };
        }
        let limit: u32 = rest.parse().expect("valid uN");
        return PolicySpec::Uniform {
            limit,
            fast_wide: limit > 16,
        };
    }
    if let Some(rest) = name.strip_prefix("topmean") {
        let parts: Vec<&str> = rest.split("_l").collect();
        assert_eq!(parts.len(), 2, "expected topmeanK_lL");
        let k: usize = parts[0].parse().expect("K");
        let limit: u32 = parts[1].parse().expect("L");
        return PolicySpec::TopKMeanWidth {
            k,
            limit,
            fast_wide: true,
        };
    }
    if let Some(rest) = name.strip_prefix("top") {
        let parts: Vec<&str> = rest.split("_l").collect();
        assert_eq!(parts.len(), 2, "expected topK_lL");
        let k: usize = parts[0].parse().expect("K");
        let limit: u32 = parts[1].parse().expect("L");
        return PolicySpec::TopKBytes {
            k,
            limit,
            fast_wide: true,
        };
    }
    if let Some(rest) = name.strip_prefix("mean") {
        let parts: Vec<&str> = rest.split("_l").collect();
        assert_eq!(parts.len(), 2, "expected meanM_lL");
        let min_mean: u32 = parts[0].parse().expect("M");
        let limit: u32 = parts[1].parse().expect("L");
        return PolicySpec::MinMeanWidth {
            min_mean,
            limit,
            fast_wide: true,
        };
    }
    panic!("unknown policy: {name}");
}

fn selection_for_block(spec: &PolicySpec, b: &BlockData) -> Option<Selection> {
    match spec {
        PolicySpec::Segmented => None,
        PolicySpec::Uniform { limit, fast_wide } => Some(Selection::Uniform {
            limit: *limit,
            fast_wide_outq: *fast_wide,
        }),
        PolicySpec::AdaptiveDensity => {
            // Simple 3-tier density rule: sparser blocks tolerate slightly larger L? (refined by data)
            let limit = if b.r_over_n < 0.05 {
                32
            } else if b.r_over_n < 0.12 {
                24
            } else {
                16
            };
            Some(Selection::Uniform {
                limit,
                fast_wide_outq: limit > 16,
            })
        }
        PolicySpec::TopKBytes {
            k,
            limit,
            fast_wide,
        } => {
            let mut order: Vec<(u32, usize)> = (0..256)
                .filter(|&c| b.byte_rows[c] > 0)
                .map(|c| (b.byte_rows[c], c))
                .collect();
            order.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            let mut limits = Box::new([u32::MAX; 256]);
            for &(_, c) in order.iter().take(*k) {
                limits[c] = *limit;
            }
            Some(Selection::PerByte {
                limits,
                fast_wide_outq: *fast_wide,
            })
        }
        PolicySpec::TopKMeanWidth {
            k,
            limit,
            fast_wide,
        } => {
            let mut order: Vec<(u64, usize)> = (0..256)
                .filter(|&c| b.byte_runs[c] > 0)
                .map(|c| {
                    (
                        (u64::from(b.byte_rows[c]) * 1000) / u64::from(b.byte_runs[c]),
                        c,
                    )
                })
                .collect();
            order.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            let mut limits = Box::new([u32::MAX; 256]);
            for &(_, c) in order.iter().take(*k) {
                limits[c] = *limit;
            }
            Some(Selection::PerByte {
                limits,
                fast_wide_outq: *fast_wide,
            })
        }
        PolicySpec::MinMeanWidth {
            min_mean,
            limit,
            fast_wide,
        } => {
            let mut limits = Box::new([u32::MAX; 256]);
            for c in 0..256 {
                if b.byte_runs[c] > 0 && b.byte_rows[c] >= b.byte_runs[c].saturating_mul(*min_mean)
                {
                    limits[c] = *limit;
                }
            }
            Some(Selection::PerByte {
                limits,
                fast_wide_outq: *fast_wide,
            })
        }
    }
}

#[inline(never)]
fn run_policy_pass(
    blocks: &[BlockData],
    spec: &PolicySpec,
    kernel: &mut Kernel,
    seg: &mut Segmented,
    kernels: Kernels,
    out: &mut Vec<u8>,
    verify: bool,
) -> (u64, Vec<BlockMetrics>) {
    let mut sum_hash = 0u64;
    let mut metrics = Vec::with_capacity(blocks.len());
    for b in blocks {
        if let Some(sel) = selection_for_block(spec, b) {
            let m = kernel.run_policy(&b.records, b.n, b.p, &sel, out);
            if verify {
                assert_eq!(out.len(), b.ref_len, "length mismatch on block {}", b.index);
                assert_eq!(
                    fnv1a(out),
                    b.ref_hash,
                    "byte mismatch on block {} under {:?}",
                    b.index,
                    spec
                );
            }
            sum_hash ^= u64::from(out[0]) ^ (out.len() as u64);
            metrics.push(m);
        } else {
            assert!(seg.invert_runs(&b.runs_obj, b.n, b.p, out, kernels));
            if verify {
                assert_eq!(out.len(), b.ref_len);
                assert_eq!(fnv1a(out), b.ref_hash);
            }
            sum_hash ^= u64::from(out[0]) ^ (out.len() as u64);
        }
    }
    (black_box(sum_hash), metrics)
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn t_crit_95(df: usize) -> f64 {
    // Two-sided 95% Student-t critical values
    match df {
        1 => 12.706,
        2 => 4.303,
        3 => 3.182,
        4 => 2.776,
        5 => 2.571,
        6 => 2.447,
        7 => 2.365,
        8 => 2.306,
        9 => 2.262,
        10 => 2.228,
        11 => 2.201,
        12 => 2.179,
        13 => 2.160,
        14 => 2.145,
        15 => 2.131,
        16 => 2.120,
        17 => 2.110,
        18 => 2.101,
        19 => 2.093,
        20 => 2.086,
        21..=25 => 2.069,
        26..=35 => 2.042,
        _ => 1.960,
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage:\n  {} census <bz2> [--open-only] [policies...]\n  {} profile <bz2> <policy> [--open-only]\n  {} bench <bz2> [--rounds N] [--cold] [--open-only] <policies...>\n  {} blockopt <bz2> [--open-only]",
            args[0], args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let bz2 = &args[2];
    let kernels = Kernels::detect();

    if cmd == "dump" {
        let out_path = &args[3];
        let open_only = args[4..].iter().any(|a| a == "--open-only");
        let blocks = load_blocks(bz2, open_only);
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(&(blocks.len() as u32).to_le_bytes());
        for b in &blocks {
            buf.extend_from_slice(&(b.index as u32).to_le_bytes());
            buf.extend_from_slice(&(b.n as u32).to_le_bytes());
            buf.extend_from_slice(&b.p.to_le_bytes());
            buf.extend_from_slice(&b.ref_hash.to_le_bytes());
            buf.extend_from_slice(&(b.records.len() as u32).to_le_bytes());
            for &r in &b.records {
                buf.extend_from_slice(&r.to_le_bytes());
            }
        }
        fs::write(out_path, &buf).expect("write dump");
        eprintln!(
            "Dumped {} blocks ({} bytes) to {}",
            blocks.len(),
            buf.len(),
            out_path
        );
        return;
    }

    if cmd == "profile-bin" {
        let pol = &args[3];
        let spec = parse_policy(pol);
        let raw = fs::read(bz2).expect("read dump");
        let mut off = 0usize;
        let read_u32 = |off: &mut usize| -> u32 {
            let v = u32::from_le_bytes(raw[*off..*off + 4].try_into().unwrap());
            *off += 4;
            v
        };
        let nblocks = read_u32(&mut off) as usize;
        let mut blocks = Vec::with_capacity(nblocks);
        for _ in 0..nblocks {
            let index = read_u32(&mut off) as usize;
            let n = read_u32(&mut off) as usize;
            let p = read_u32(&mut off);
            let ref_hash = u64::from_le_bytes(raw[off..off + 8].try_into().unwrap());
            off += 8;
            let rlen = read_u32(&mut off) as usize;
            let mut records = Vec::with_capacity(rlen);
            for _ in 0..rlen {
                let v = u16::from_le_bytes(raw[off..off + 2].try_into().unwrap());
                off += 2;
                records.push(v);
            }
            let mut byte_rows = [0u32; 256];
            let mut byte_runs = [0u32; 256];
            let mut max_runs = 0usize;
            let mut i = 0usize;
            while i < records.len() {
                let c = (records[i] >> 8) as u8;
                let mut w = u32::from(records[i] & 255);
                i += 1;
                while i < records.len() && (records[i] >> 8) as u8 == c {
                    w += u32::from(records[i] & 255);
                    i += 1;
                }
                byte_rows[usize::from(c)] += w;
                byte_runs[usize::from(c)] += 1;
                max_runs += 1;
            }
            blocks.push(BlockData {
                index,
                n,
                p,
                r_over_n: records.len() as f64 / n as f64,
                records,
                runs_obj: Runs::default(),
                open_admitted: true,
                ref_hash,
                ref_len: n,
                byte_rows,
                byte_runs,
                max_runs,
            });
        }
        let mut kernel = Kernel::default();
        let mut seg = Segmented::default();
        let mut out = Vec::new();
        let (h, metrics) = run_policy_pass(
            &blocks,
            &spec,
            &mut kernel,
            &mut seg,
            kernels,
            &mut out,
            false,
        );
        let total_n: usize = blocks.iter().map(|b| b.n).sum();
        let m: usize = metrics.iter().map(|x| x.counts.retained).sum();
        let ns: usize = metrics.iter().map(|x| x.counts.thick).sum();
        let steps: usize = metrics.iter().map(|x| x.counts.steps).sum();
        println!(
            "profile-bin policy={} blocks={} total_n={} m={} ns={} steps={} hash={:#x}",
            pol,
            blocks.len(),
            total_n,
            m,
            ns,
            steps,
            h
        );
        return;
    }

    if cmd == "peakmem" {
        let open_only = args[3..].iter().any(|a| a == "--open-only");
        let blocks = load_blocks(bz2, open_only);
        let pols = ["u8", "u12", "u16", "u20", "u24", "u32", "u48", "u64"];
        println!("policy\tmax_m\tmax_ns\tmax_arena_kib\tmax_edges_kib\tmax_kernel_kib\tmean_edges_kib\tmax_spelling_kib\tmax_dict_kib\tmax_bands_kib\tcap_m_exceeded");
        let mut kernel = Kernel::default();
        let mut seg = Segmented::default();
        let mut out = Vec::new();
        for p in &pols {
            let spec = parse_policy(p);
            let (_, metrics) = run_policy_pass(
                &blocks,
                &spec,
                &mut kernel,
                &mut seg,
                kernels,
                &mut out,
                true,
            );
            let mut max_m = 0usize;
            let mut max_ns = 0usize;
            let mut max_arena_b = 0usize;
            let mut max_edges_b = 0usize;
            let mut max_spell_b = 0usize;
            let mut max_dict_b = 0usize;
            let mut max_bands_b = 0usize;
            let mut cap_m_exceeded = 0usize;
            for (b, m) in blocks.iter().zip(&metrics) {
                max_m = max_m.max(m.counts.retained);
                max_ns = max_ns.max(m.counts.thick);
                let stride = if m.used_wide_links { 6 } else { 4 };
                let nodes_most = 3 * m.counts.thick + 3;
                let arena_words =
                    (4 * m.counts.thick + (stride + 4) * nodes_most).max(m.counts.retained);
                max_arena_b = max_arena_b.max(arena_words * 4);
                max_edges_b = max_edges_b.max(m.edges_bytes + m.extra_bytes);
                max_spell_b = max_spell_b.max(m.spelling_bytes);
                max_dict_b = max_dict_b.max(m.dict_len * 17);
                max_bands_b = max_bands_b.max(m.counts.bands * 8);
                let cap_m = 256_000usize.min(b.n * 27 / 100);
                if b.records.len() * 10 >= b.n && m.counts.retained > cap_m {
                    cap_m_exceeded += 1;
                }
            }
            let max_kernel_b = max_arena_b + max_spell_b + max_dict_b + max_bands_b;
            let mean_edges_kib = metrics.iter().map(|m| m.edges_bytes).sum::<usize>() as f64
                / metrics.len() as f64
                / 1024.0;
            println!(
                "{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}",
                p,
                max_m,
                max_ns,
                max_arena_b as f64 / 1024.0,
                max_edges_b as f64 / 1024.0,
                max_kernel_b as f64 / 1024.0,
                mean_edges_kib,
                max_spell_b as f64 / 1024.0,
                max_dict_b as f64 / 1024.0,
                max_bands_b as f64 / 1024.0,
                cap_m_exceeded
            );
        }
        return;
    }

    match cmd {
        "census" => {
            let mut open_only = false;
            let mut pols: Vec<String> = Vec::new();
            for a in &args[3..] {
                if a == "--open-only" {
                    open_only = true;
                } else {
                    pols.push(a.clone());
                }
            }
            if pols.is_empty() {
                pols = [
                    "u1",
                    "u2",
                    "u3",
                    "u4",
                    "u6",
                    "u8",
                    "u10",
                    "u12",
                    "u16",
                    "u20",
                    "u24",
                    "u32",
                    "u48",
                    "u64",
                    "u96",
                    "u128",
                    "top8_l4",
                    "top16_l4",
                    "top16_l8",
                    "top32_l4",
                    "top32_l8",
                    "top32_l12",
                    "top64_l8",
                    "mean8_l4",
                    "mean16_l8",
                    "topmean16_l4",
                    "topmean32_l8",
                ]
                .iter()
                .map(|s| s.to_string())
                .collect();
            }
            let blocks = load_blocks(bz2, open_only);
            let total_n: usize = blocks.iter().map(|b| b.n).sum();
            let total_r: usize = blocks.iter().map(|b| b.records.len()).sum();
            let total_max_runs: usize = blocks.iter().map(|b| b.max_runs).sum();
            eprintln!(
                "Loaded {} blocks (open_only={}), total_n={}, total_records={}, total_max_runs={}",
                blocks.len(),
                open_only,
                total_n,
                total_r,
                total_max_runs
            );
            println!("policy\tblocks\ttotal_n\tm\tm_pct\tns\topen_nodes\tsteps\tsteps_per_ns\trules\tbands\twords\tdict_len\tlong_words\tspelling_kb\tedges_kb\textra_kb\tlanes_blks\twide_link_blks\twide_edge_blks\tspirals_blks\texact");
            let mut kernel = Kernel::default();
            let mut seg = Segmented::default();
            let mut out = Vec::new();
            for p in &pols {
                let spec = parse_policy(p);
                let (_, metrics) = run_policy_pass(
                    &blocks,
                    &spec,
                    &mut kernel,
                    &mut seg,
                    kernels,
                    &mut out,
                    true,
                );
                let m: usize = metrics.iter().map(|x| x.counts.retained).sum();
                let ns: usize = metrics.iter().map(|x| x.counts.thick).sum();
                let open_nodes: usize = metrics.iter().map(|x| x.counts.open_nodes).sum();
                let steps: usize = metrics.iter().map(|x| x.counts.steps).sum();
                let rules: usize = metrics.iter().map(|x| x.counts.rules).sum();
                let bands: usize = metrics.iter().map(|x| x.counts.bands).sum();
                let words: usize = metrics.iter().map(|x| x.counts.words).sum();
                let dict_len: usize = metrics.iter().map(|x| x.dict_len).sum();
                let long_words: usize = metrics.iter().map(|x| x.long_words).sum();
                let spelling_kb =
                    metrics.iter().map(|x| x.spelling_bytes).sum::<usize>() as f64 / 1024.0;
                let edges_kb = metrics.iter().map(|x| x.edges_bytes).sum::<usize>() as f64 / 1024.0;
                let extra_kb = metrics.iter().map(|x| x.extra_bytes).sum::<usize>() as f64 / 1024.0;
                let lanes_blks = metrics.iter().filter(|x| x.used_lanes).count();
                let wide_link_blks = metrics.iter().filter(|x| x.used_wide_links).count();
                let wide_edge_blks = metrics.iter().filter(|x| x.used_wide_edges).count();
                let spirals_blks = metrics.iter().filter(|x| x.counts.spirals).count();
                let spn = if ns > 0 {
                    steps as f64 / ns as f64
                } else {
                    0.0
                };
                println!(
                    "{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\tPASS",
                    p,
                    blocks.len(),
                    total_n,
                    m,
                    100.0 * m as f64 / total_n as f64,
                    ns,
                    open_nodes,
                    steps,
                    spn,
                    rules,
                    bands,
                    words,
                    dict_len,
                    long_words,
                    spelling_kb,
                    edges_kb,
                    extra_kb,
                    lanes_blks,
                    wide_link_blks,
                    wide_edge_blks,
                    spirals_blks
                );
            }
        }
        "profile" => {
            let pol = &args[3];
            let open_only = args[4..].iter().any(|a| a == "--open-only");
            let spec = parse_policy(pol);
            let blocks = load_blocks(bz2, open_only);
            let mut kernel = Kernel::default();
            let mut seg = Segmented::default();
            let mut out = Vec::new();
            // Warm up buffer capacities once on block 0 before profiling? No: profile exact cold-start
            // reuse across all blocks in one deterministic pass!
            let (h, metrics) = run_policy_pass(
                &blocks,
                &spec,
                &mut kernel,
                &mut seg,
                kernels,
                &mut out,
                true,
            );
            let total_n: usize = blocks.iter().map(|b| b.n).sum();
            let m: usize = metrics.iter().map(|x| x.counts.retained).sum();
            let ns: usize = metrics.iter().map(|x| x.counts.thick).sum();
            let steps: usize = metrics.iter().map(|x| x.counts.steps).sum();
            println!(
                "profile policy={} blocks={} total_n={} m={} ns={} steps={} hash={:#x} EXACT",
                pol,
                blocks.len(),
                total_n,
                m,
                ns,
                steps,
                h
            );
        }
        "bench" => {
            let mut rounds = 9usize;
            let mut cold = false;
            let mut open_only = false;
            let mut pols: Vec<String> = Vec::new();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().expect("rounds");
                        i += 2;
                    }
                    "--cold" => {
                        cold = true;
                        i += 1;
                    }
                    "--open-only" => {
                        open_only = true;
                        i += 1;
                    }
                    other => {
                        pols.push(other.to_string());
                        i += 1;
                    }
                }
            }
            assert!(!pols.is_empty(), "need at least one policy");
            let specs: Vec<PolicySpec> = pols.iter().map(|p| parse_policy(p)).collect();
            let blocks = load_blocks(bz2, open_only);
            let total_n: usize = blocks.iter().map(|b| b.n).sum();
            eprintln!(
                "Benchmarking {} blocks (total_n={}, open_only={}, rounds={}, cold={}) across {:?}",
                blocks.len(),
                total_n,
                open_only,
                rounds,
                cold,
                pols
            );
            let mut evict = if cold {
                vec![0u8; 64 * 1024 * 1024]
            } else {
                Vec::new()
            };
            // Pre-verify exactness and warm up buffers for every policy
            let mut kernels_per_pol: Vec<Kernel> =
                (0..pols.len()).map(|_| Kernel::default()).collect();
            let mut seg = Segmented::default();
            let mut outs: Vec<Vec<u8>> = (0..pols.len()).map(|_| Vec::new()).collect();
            for (idx, spec) in specs.iter().enumerate() {
                run_policy_pass(
                    &blocks,
                    spec,
                    &mut kernels_per_pol[idx],
                    &mut seg,
                    kernels,
                    &mut outs[idx],
                    true,
                );
            }
            // Interleaved alternating rounds
            let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; pols.len()];
            for r in 0..rounds {
                let order: Vec<usize> = if r % 2 == 0 {
                    (0..pols.len()).collect()
                } else {
                    (0..pols.len()).rev().collect()
                };
                for idx in order {
                    if cold {
                        evict_l3(&mut evict);
                    }
                    let t0 = Instant::now();
                    let (h, _) = run_policy_pass(
                        &blocks,
                        &specs[idx],
                        &mut kernels_per_pol[idx],
                        &mut seg,
                        kernels,
                        &mut outs[idx],
                        false,
                    );
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    black_box(h);
                    times[idx][r] = ms;
                }
            }
            // Print raw per-round table
            print!("round");
            for p in &pols {
                print!("\t{p}_ms");
            }
            println!();
            for r in 0..rounds {
                print!("{r}");
                for idx in 0..pols.len() {
                    print!("\t{:.3}", times[idx][r]);
                }
                println!();
            }
            // Print paired summary vs pols[0]
            println!("# SUMMARY vs {} (n={})", pols[0], rounds);
            println!("policy\tmedian_ms\tmin_ms\tmax_ms\tgm_ratio\tci95_lo\tci95_hi\tpaired_wins");
            let tcrit = t_crit_95(rounds.saturating_sub(1));
            for idx in 0..pols.len() {
                let mut sorted = times[idx].clone();
                sorted.sort_by(|a, b| a.total_cmp(b));
                let med = sorted[rounds / 2];
                let min_v = sorted[0];
                let max_v = sorted[rounds - 1];
                let logs: Vec<f64> = (0..rounds)
                    .map(|r| (times[idx][r] / times[0][r]).ln())
                    .collect();
                let mean = logs.iter().sum::<f64>() / rounds as f64;
                let var = if rounds > 1 {
                    logs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (rounds - 1) as f64
                } else {
                    0.0
                };
                let se = (var / rounds as f64).sqrt();
                let gm = mean.exp();
                let lo = (mean - tcrit * se).exp();
                let hi = (mean + tcrit * se).exp();
                let wins = (0..rounds).filter(|&r| times[idx][r] < times[0][r]).count();
                println!(
                    "{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                    pols[idx], med, min_v, max_v, gm, lo, hi, wins, rounds
                );
            }
        }
        "blockopt" => {
            let open_only = args[3..].iter().any(|a| a == "--open-only");
            let blocks = load_blocks(bz2, open_only);
            let lims = [2u32, 4, 8, 12, 16, 24, 32, 48, 64];
            let mut kernel = Kernel::default();
            let mut out = Vec::new();
            println!("block\tn\trecords\tr_over_n\tbest_L\tbest_us\tu16_us\tratio_best_u16\tm_16\tns_16\tsteps_16\tm_best\tns_best\tsteps_best");
            for b in &blocks {
                let mut best_l = 16u32;
                let mut best_us = f64::MAX;
                let mut u16_us = 0.0f64;
                let mut m16 = BlockMetrics::default();
                let mut mbest = BlockMetrics::default();
                for &l in &lims {
                    let sel = Selection::Uniform {
                        limit: l,
                        fast_wide_outq: l > 16,
                    };
                    // 1 warm + exactness check
                    let met = kernel.run_policy(&b.records, b.n, b.p, &sel, &mut out);
                    assert_eq!(fnv1a(&out), b.ref_hash);
                    // best-of-5 timing per block
                    let mut min_us = f64::MAX;
                    for _ in 0..5 {
                        let t0 = Instant::now();
                        let _ = kernel.run_policy(&b.records, b.n, b.p, &sel, &mut out);
                        let us = t0.elapsed().as_secs_f64() * 1e6;
                        black_box(out[0]);
                        if us < min_us {
                            min_us = us;
                        }
                    }
                    if l == 16 {
                        u16_us = min_us;
                        m16 = met;
                    }
                    if min_us < best_us {
                        best_us = min_us;
                        best_l = l;
                        mbest = met;
                    }
                }
                println!(
                    "{}\t{}\t{}\t{:.5}\t{}\t{:.1}\t{:.1}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}",
                    b.index,
                    b.n,
                    b.records.len(),
                    b.r_over_n,
                    best_l,
                    best_us,
                    u16_us,
                    best_us / u16_us,
                    m16.counts.retained,
                    m16.counts.thick,
                    m16.counts.steps,
                    mbest.counts.retained,
                    mbest.counts.thick,
                    mbest.counts.steps
                );
            }
        }
        other => panic!("unknown subcommand: {other}"),
    }
}
