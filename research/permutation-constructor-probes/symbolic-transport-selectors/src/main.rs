//! CLI runner for `symbolic-transport-selectors`:
//! `--stage dump-train | dsl-eval | cost-data | confirm | guards`
//! with nanosecond thread CPU timing (`/proc/thread-self/schedstat`, `#![forbid(unsafe_code)]`),
//! monotonic wall time, `WARM` & `COLD_64M`, order-rotating interleaved rounds,
//! and 100% byte-for-byte exactness verification against `mibz2::bwt::walk`.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use mibz2::bwt::{build, walk, InverseBwt, OpenCells, Segmented, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use symbolic_transport_selectors::{
    build_dsl_program, consume_hybrid_rep, count_rep_visits, extract_train_child_oracle,
    run_ctrl_fl4, run_ctrl_lf8, run_ctrl_v4, run_ctrl_v6b, BuildStats, DictScore, DslProgram,
    ExpandGate, GateAtom, HybridRep, PrescoreScratch, RepMode,
};
use transport_geometry::lf_transport::{
    consume_lf_multilane, LfConsumerScratch, OnlineLfUnified16,
};
use transport_geometry::{consume_online_4lane, BlockData, OnlineConsumerScratch, OnlineUnified16};

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_WIKI_BLOCKS: usize = 20;
const HELDOUT_WIKI_START: usize = 117;
const MIN_MULTILANE_N: usize = 2048;

struct LoadedBlock {
    blk: BlockData,
    expected: Vec<u8>,
}

fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn flush_caches(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn load_corpus(path: &Path, open_only: bool, max_blocks: Option<usize>) -> Vec<LoadedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        if n < 1024 {
            syms = blk.syms;
            continue;
        }
        let mut r = 1usize;
        for i in 1..n {
            if l_buf[i] != l_buf[i - 1] {
                r += 1;
            }
        }
        let is_open = r * 100 < n * 16;
        if open_only && !is_open {
            syms = blk.syms;
            continue;
        }
        let orig_ptr = blk.orig_ptr as usize;
        build(&l_buf, &counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, orig_ptr as u32, &mut expected);
        let bd = BlockData::from_l(l_buf.clone(), orig_ptr);
        blocks.push(LoadedBlock { blk: bd, expected });
        syms = blk.syms;
        if let Some(limit) = max_blocks {
            if blocks.len() >= limit {
                break;
            }
        }
    }
    blocks
}

fn xorshift64(mut x: u64) -> u64 {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

fn build_guard_suite() -> Vec<(&'static str, Vec<LoadedBlock>)> {
    let mut suites = Vec::new();
    let mut tv = TVector::default();

    // 1. guard_random: 8 blocks x 100 KB pseudo-random uniform bytes
    let mut random_blocks = Vec::new();
    let mut st = 0xDEAD_BEEF_CAFE_0001u64;
    for _ in 0..8 {
        let n = 100_000;
        let mut l = Vec::with_capacity(n);
        for _ in 0..n {
            st = xorshift64(st);
            l.push((st & 0xFF) as u8);
        }
        let orig_ptr = (st as usize) % n;
        let bd = BlockData::from_l(l, orig_ptr);
        build(&bd.l, &bd.counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, orig_ptr as u32, &mut expected);
        random_blocks.push(LoadedBlock { blk: bd, expected });
    }
    suites.push(("guard_random", random_blocks));

    // 2. guard_runs: 8 blocks x 200 KB long runs
    let mut run_blocks = Vec::new();
    st = 0x1234_5678_9ABC_DEF1u64;
    for _ in 0..8 {
        let n = 200_000;
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            st = xorshift64(st);
            let b = (st & 0x0F) as u8;
            let rl = 50 + ((st >> 8) as usize % 500);
            for _ in 0..rl.min(n - l.len()) {
                l.push(b);
            }
        }
        let orig_ptr = (st as usize) % n;
        let bd = BlockData::from_l(l, orig_ptr);
        build(&bd.l, &bd.counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, orig_ptr as u32, &mut expected);
        run_blocks.push(LoadedBlock { blk: bd, expected });
    }
    suites.push(("guard_runs", run_blocks));

    // 3. guard_periodic: 8 blocks x 100 KB periodic multicycle L
    let mut per_blocks = Vec::new();
    st = 0xFEED_FACE_1357_2468u64;
    for idx in 0..8 {
        let n = 100_000;
        let per = 7 + idx * 5;
        let mut pat = Vec::with_capacity(per);
        for _ in 0..per {
            st = xorshift64(st);
            pat.push((st & 0x1F) as u8);
        }
        let l: Vec<u8> = (0..n).map(|i| pat[i % per]).collect();
        let orig_ptr = (st as usize) % n;
        let bd = BlockData::from_l(l, orig_ptr);
        build(&bd.l, &bd.counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, orig_ptr as u32, &mut expected);
        per_blocks.push(LoadedBlock { blk: bd, expected });
    }
    suites.push(("guard_periodic", per_blocks));

    suites
}

fn parse_atom(s: &str) -> GateAtom {
    let s = s.trim();
    if s == "Always" || s == "true" || s.is_empty() {
        return GateAtom::Always;
    }
    if s == "HcEqZero" {
        return GateAtom::HcEqZero;
    }
    let parts: Vec<&str> = s.split(':').collect();
    match parts[0] {
        "OccGte" => GateAtom::OccGte(parts[1].parse().expect("OccGte")),
        "KappaGte" => GateAtom::KappaGte(
            parts[1].parse().expect("KappaGte num"),
            parts[2].parse().expect("KappaGte den"),
        ),
        "HcLteRcRatio" => GateAtom::HcLteRcRatio(
            parts[1].parse().expect("HcLteRcRatio num"),
            parts[2].parse().expect("HcLteRcRatio den"),
        ),
        "HcLteMcRatio" => GateAtom::HcLteMcRatio(
            parts[1].parse().expect("HcLteMcRatio num"),
            parts[2].parse().expect("HcLteMcRatio den"),
        ),
        "HcLte" => GateAtom::HcLte(parts[1].parse().expect("HcLte")),
        "McLte" => GateAtom::McLte(parts[1].parse().expect("McLte")),
        "GainMinusSegGte" => GateAtom::GainMinusSegGte(
            parts[1].parse().expect("GainMinusSegGte alpha"),
            parts[2].parse().expect("GainMinusSegGte thresh"),
        ),
        "OccShareGte" => GateAtom::OccShareGte(
            parts[1].parse().expect("OccShareGte num"),
            parts[2].parse().expect("OccShareGte den"),
        ),
        "RcKappaGte" => GateAtom::RcKappaGte(
            parts[1].parse().expect("RcKappaGte num"),
            parts[2].parse().expect("RcKappaGte den"),
        ),
        "DepthKappaGte" => GateAtom::DepthKappaGte(
            parts[1].parse().expect("DepthKappaGte min_k"),
            parts[2].parse().expect("DepthKappaGte num"),
            parts[3].parse().expect("DepthKappaGte den"),
        ),
        "DepthOccGte" => GateAtom::DepthOccGte(
            parts[1].parse().expect("DepthOccGte min_k"),
            parts[2].parse().expect("DepthOccGte thresh"),
        ),
        "DepthGainMinusSegGte" => GateAtom::DepthGainMinusSegGte(
            parts[1].parse().expect("DepthGainMinusSegGte min_k"),
            parts[2].parse().expect("DepthGainMinusSegGte alpha"),
        ),
        "DepthRcKappaGte" => GateAtom::DepthRcKappaGte(
            parts[1].parse().expect("DepthRcKappaGte min_k"),
            parts[2].parse().expect("DepthRcKappaGte num"),
            parts[3].parse().expect("DepthRcKappaGte den"),
        ),
        "DepthHcLteMcRatio" => GateAtom::DepthHcLteMcRatio(
            parts[1].parse().expect("DepthHcLteMcRatio min_k"),
            parts[2].parse().expect("DepthHcLteMcRatio num"),
            parts[3].parse().expect("DepthHcLteMcRatio den"),
        ),
        "OccPerNRatio" => GateAtom::OccPerNRatio(
            parts[1].parse().expect("OccPerNRatio num"),
            parts[2].parse().expect("OccPerNRatio den"),
        ),
        other => panic!("unknown GateAtom: {other} in {s}"),
    }
}

fn parse_score(s: &str) -> DictScore {
    let parts: Vec<&str> = s.trim().split(':').collect();
    match parts[0] {
        "GainOnly" => DictScore::GainOnly,
        "GainPerSeg" => DictScore::GainPerSeg,
        "GainMinusAlphaSeg" => DictScore::GainMinusAlphaSeg(parts[1].parse().expect("alpha")),
        "GainKappaBlend" => DictScore::GainKappaBlend(parts[1].parse().expect("beta")),
        "GainHcPenalty" => DictScore::GainHcPenalty(parts[1].parse().expect("gamma")),
        "GainSplitPenalty" => DictScore::GainSplitPenalty(
            parts[1].parse().expect("ar"),
            parts[2].parse().expect("ah"),
        ),
        other => panic!("unknown DictScore: {other}"),
    }
}

fn parse_rep(s: &str) -> RepMode {
    let parts: Vec<&str> = s.trim().split(':').collect();
    match parts[0] {
        "FlPrescoreWeiner" => RepMode::FlPrescoreWeiner,
        "LfHot2" => RepMode::LfHot2,
        "AdaptiveDispatch" => RepMode::AdaptiveDispatch {
            r_over_n_milli: parts[1].parse().expect("r_over_n_milli"),
        },
        other => panic!("unknown RepMode: {other}"),
    }
}

#[derive(Clone, Debug)]
struct NamedSpec {
    name: String,
    prog: DslProgram,
}

fn load_specs(path: &Path) -> Vec<NamedSpec> {
    let text =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("read spec {}: {e}", path.display()));
    let mut specs = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("name\t") {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(
            cols.len() >= 8,
            "spec line needs 8 tab cols (name, rep, c1, c2, score, max_k, tau, dict_budget[, bail_r_milli]): {line}"
        );
        let bail_r_milli = if cols.len() >= 9 {
            cols[8].parse().expect("bail_r_milli")
        } else {
            850
        };
        specs.push(NamedSpec {
            name: cols[0].to_string(),
            prog: DslProgram {
                rep: parse_rep(cols[1]),
                gate: ExpandGate {
                    c1: parse_atom(cols[2]),
                    c2: parse_atom(cols[3]),
                },
                score: parse_score(cols[4]),
                max_k: cols[5].parse().expect("max_k"),
                tau: cols[6].parse().expect("tau"),
                dict_budget: cols[7].parse().expect("dict_budget"),
                bail_r_milli,
            },
        });
    }
    specs
}

fn stage_dump_train(corpora_dir: &Path, out_path: &Path) {
    let wiki = load_corpus(
        &corpora_dir.join("wikidata.bz2"),
        true,
        Some(TRAIN_WIKI_BLOCKS),
    );
    let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false, Some(6));
    let src = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false, Some(5));
    let json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false, Some(5));

    // Strict frozen train split ONLY!
    let datasets: [(&str, &[LoadedBlock]); 4] = [
        ("wikidata_train", &wiki[..TRAIN_WIKI_BLOCKS]),
        ("docs_md_train", &docs[..6]),
        ("src_rs_train", &src[..5]),
        ("repo_json_train", &json[..5]),
    ];

    let mut w = BufWriter::new(File::create(out_path).expect("create train_children.tsv"));
    writeln!(
        w,
        "corpus\tblk_idx\tn\tr_total\tk\tocc\tr_c\th_c\tm_c\tparent_occ\tm_parent\tr_u\tin_top_d\tsubtree_in_top_d\tsubtree_segs\tsubtree_gain"
    )
    .unwrap();

    for (cname, blks) in datasets {
        let mut total_recs = 0usize;
        let mut pos_sub = 0usize;
        let mut pos_top = 0usize;
        for (bi, b) in blks.iter().enumerate() {
            let recs = extract_train_child_oracle(&b.blk.l, &b.blk.counts, bi, 6, 4, 1792);
            for rec in &recs {
                total_recs += 1;
                if rec.in_top_d {
                    pos_top += 1;
                }
                if rec.subtree_in_top_d {
                    pos_sub += 1;
                }
                writeln!(
                    w,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    cname,
                    rec.blk_idx,
                    rec.n,
                    rec.r_total,
                    rec.k,
                    rec.occ,
                    rec.r_c,
                    rec.h_c,
                    rec.m_c,
                    rec.parent_occ,
                    rec.m_parent,
                    rec.r_u,
                    u8::from(rec.in_top_d),
                    u8::from(rec.subtree_in_top_d),
                    rec.subtree_segs,
                    rec.subtree_gain
                )
                .unwrap();
            }
        }
        eprintln!(
            "[dump-train] {cname}: {} blocks -> {total_recs} child nodes (in_top_d={pos_top}, subtree_in_top_d={pos_sub})",
            blks.len()
        );
    }
    w.flush().unwrap();
}

fn stage_dsl_eval(corpora_dir: &Path, spec_path: &Path, out_path: &Path) {
    let specs = load_specs(spec_path);
    let wiki = load_corpus(
        &corpora_dir.join("wikidata.bz2"),
        true,
        Some(TRAIN_WIKI_BLOCKS),
    );
    let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false, Some(6));
    let src = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false, Some(5));
    let json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false, Some(5));
    let guards = build_guard_suite();
    let guard_rand = &guards[0].1;

    // Strictly TRAINING corpora + synthetic guard_random ONLY!
    let datasets: [(&str, &[LoadedBlock]); 5] = [
        ("wikidata_train", &wiki[..TRAIN_WIKI_BLOCKS]),
        ("docs_md_train", &docs[..6]),
        ("src_rs_train", &src[..5]),
        ("repo_json_train", &json[..5]),
        ("guard_random", guard_rand.as_slice()),
    ];

    let mut w = BufWriter::new(File::create(out_path).expect("create dsl_eval.tsv"));
    writeln!(
        w,
        "name\tcorpus\tn_bytes\tr_runs\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tvisits\tvis_over_n\tcov_pct\tsegs_mat\tsegs_pruned\tprescore_ops\tbase_writes\tdict_words\tpeak_scratch_mb\tpersist_mb\tbailed\tt_runs_ms\tt_d1_ms\tt_weiner_ms\tt_fill_ms\texact_ok"
    )
    .unwrap();

    let mut scratch = PrescoreScratch::new();
    let mut rep = HybridRep::new();
    let mut fl_sc = OnlineConsumerScratch::default();
    let mut lf_sc = LfConsumerScratch::default();
    let mut out = Vec::new();

    for spec in &specs {
        for (cname, blks) in datasets {
            let mut n_bytes = 0u64;
            let mut r_runs = 0u64;
            let mut agg = BuildStats::default();
            let mut total_visits = 0u64;
            let mut total_short_bytes = 0u64;
            let mut persist_bytes = 0usize;
            let mut exact_ok = true;

            // Warmup + exactness + structural count pass (1 pass)
            for b in blks {
                n_bytes += b.blk.n as u64;
                r_runs += b.blk.r as u64;
                let st = build_dsl_program(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    spec.prog,
                    &mut scratch,
                    &mut rep,
                    MIN_MULTILANE_N,
                    true,
                );
                agg.add_assign(&st);
                persist_bytes += rep.persistent_bytes();
                let (vis, sb) = count_rep_visits(&rep);
                total_visits += vis;
                total_short_bytes += sb;
                consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                if out != b.expected {
                    exact_ok = false;
                }
            }

            // Timed pass (3 repeats, take median thread CPU ms for low-noise search oracle)
            let mut c_samples = [0.0f64; 3];
            let mut e_samples = [0.0f64; 3];
            for rep_i in 0..3 {
                let mut c_ns = 0u64;
                let mut e_ns = 0u64;
                for b in blks {
                    let t0 = thread_cpu_ns();
                    build_dsl_program(
                        &b.blk.l,
                        &b.blk.counts,
                        b.blk.orig_ptr,
                        spec.prog,
                        &mut scratch,
                        &mut rep,
                        MIN_MULTILANE_N,
                        false,
                    );
                    let t1 = thread_cpu_ns();
                    consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                    let t2 = thread_cpu_ns();
                    black_box(out.first());
                    c_ns += t1 - t0;
                    e_ns += t2 - t1;
                }
                c_samples[rep_i] = c_ns as f64 / 1e6;
                e_samples[rep_i] = e_ns as f64 / 1e6;
            }
            c_samples.sort_by(|a, b| a.total_cmp(b));
            e_samples.sort_by(|a, b| a.total_cmp(b));
            let c_ms = c_samples[1];
            let e_ms = e_samples[1];
            let ce_ms = c_ms + e_ms;
            let vis_n = total_visits as f64 / n_bytes as f64;
            let cov = 100.0 * total_short_bytes as f64 / n_bytes as f64;

            writeln!(
                w,
                "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{:.5}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}",
                spec.name,
                cname,
                n_bytes,
                r_runs,
                c_ms,
                e_ms,
                ce_ms,
                total_visits,
                vis_n,
                cov,
                agg.segs_materialized,
                agg.segs_pruned,
                agg.prescore_ops,
                agg.base_ramp_writes,
                agg.dict_words_selected,
                agg.peak_scratch_bytes as f64 / (1024.0 * 1024.0),
                persist_bytes as f64 / (1024.0 * 1024.0),
                u8::from(agg.bailed_entropy),
                agg.t_runs_ns as f64 / 1e6,
                agg.t_d1_ns as f64 / 1e6,
                agg.t_weiner_ns as f64 / 1e6,
                agg.t_select_fill_ns as f64 / 1e6,
                u8::from(exact_ok)
            )
            .unwrap();
        }
    }
    w.flush().unwrap();
}

/// Collect per-block exact structural features + measured C and E for Stage 1C symbolic cost-model
/// induction (split = "train") and held-out model validation (split = "heldout").
fn stage_cost_data(corpora_dir: &Path, spec_path: &Path, split: &str, out_path: &Path) {
    let specs = load_specs(spec_path);
    let lim_wiki = if split == "train" {
        Some(TRAIN_WIKI_BLOCKS)
    } else {
        None
    };
    let lim_docs = if split == "train" { Some(6) } else { None };
    let lim_src = if split == "train" { Some(5) } else { None };
    let lim_json = if split == "train" { Some(5) } else { None };
    let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true, lim_wiki);
    let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false, lim_docs);
    let src = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false, lim_src);
    let json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false, lim_json);

    let datasets: Vec<(&str, &[LoadedBlock])> = if split == "train" {
        vec![
            ("wikidata", &wiki[..TRAIN_WIKI_BLOCKS]),
            ("docs_md", &docs[..6]),
            ("src_rs", &src[..5]),
            ("repo_json", &json[..5]),
        ]
    } else if split == "heldout" {
        vec![
            ("wikidata", &wiki[HELDOUT_WIKI_START..]),
            ("docs_md", &docs[6..]),
            ("src_rs", &src[5..]),
            ("repo_json", &json[5..]),
        ]
    } else {
        panic!("unknown split {split}; expected train or heldout");
    };

    let mut w = BufWriter::new(File::create(out_path).expect("create cost_data.tsv"));
    writeln!(
        w,
        "split\tarm\tcorpus\tblk_idx\tn\tr\tr_over_n\tprescore_ops\tsegs_mat\tsegs_pruned\tbase_writes\tdict_words\tvisits\tshort_bytes\tused_lf\tc_ms\te_ms"
    )
    .unwrap();

    let mut scratch = PrescoreScratch::new();
    let mut rep = HybridRep::new();
    let mut fl_sc = OnlineConsumerScratch::default();
    let mut lf_sc = LfConsumerScratch::default();
    let mut out = Vec::new();

    for spec in &specs {
        for &(cname, blks) in &datasets {
            for (bi, b) in blks.iter().enumerate() {
                // Repeat 5x per block (using Instant wall time on pinned CPU 0 since single block is ~1-15ms,
                // below Linux's 4ms schedstat tick!) -> median of 5 warm runs gives sub-microsecond resolution!
                let st = build_dsl_program(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    spec.prog,
                    &mut scratch,
                    &mut rep,
                    MIN_MULTILANE_N,
                    false,
                );
                let (vis, sb) = count_rep_visits(&rep);
                consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                assert_eq!(out, b.expected, "cost-data exactness mismatch");

                let mut c_s = [0.0f64; 5];
                let mut e_s = [0.0f64; 5];
                for r_i in 0..5 {
                    let t0 = Instant::now();
                    build_dsl_program(
                        &b.blk.l,
                        &b.blk.counts,
                        b.blk.orig_ptr,
                        spec.prog,
                        &mut scratch,
                        &mut rep,
                        MIN_MULTILANE_N,
                        false,
                    );
                    let t1 = Instant::now();
                    consume_hybrid_rep(&rep, &mut fl_sc, &mut lf_sc, &mut out);
                    let t2 = Instant::now();
                    black_box(out.first());
                    c_s[r_i] = (t1 - t0).as_nanos() as f64 / 1e6;
                    e_s[r_i] = (t2 - t1).as_nanos() as f64 / 1e6;
                }
                c_s.sort_by(|a, b| a.total_cmp(b));
                e_s.sort_by(|a, b| a.total_cmp(b));

                writeln!(
                    w,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{:.5}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}",
                    split,
                    spec.name,
                    cname,
                    bi,
                    b.blk.n,
                    b.blk.r,
                    b.blk.r as f64 / b.blk.n as f64,
                    st.prescore_ops,
                    st.segs_materialized,
                    st.segs_pruned,
                    st.base_ramp_writes,
                    st.dict_words_selected,
                    vis,
                    sb,
                    u8::from(st.used_lf_rep),
                    c_s[2],
                    e_s[2]
                )
                .unwrap();
            }
        }
    }
    w.flush().unwrap();
}

#[derive(Clone)]
enum ConfirmArm {
    CtrlFl4,
    CtrlLf8,
    CtrlV4Weiner,
    CtrlV6bLf2,
    CtrlMibz2Shipped,
    Dsl(NamedSpec),
}

impl ConfirmArm {
    fn name(&self) -> &str {
        match self {
            ConfirmArm::CtrlFl4 => "ctrl_fl_online_4lane",
            ConfirmArm::CtrlLf8 => "ctrl_lf_online_8lane",
            ConfirmArm::CtrlV4Weiner => "ctrl_v4_weiner_k6",
            ConfirmArm::CtrlV6bLf2 => "ctrl_v6b_lf2_8lane",
            ConfirmArm::CtrlMibz2Shipped => "ctrl_mibz2_shipped",
            ConfirmArm::Dsl(s) => &s.name,
        }
    }
}

fn run_confirm_arm_once(
    arm: &ConfirmArm,
    blks: &[LoadedBlock],
    is_open_corpus: bool,
    scratch: &mut PrescoreScratch,
    fl_rep: &mut OnlineUnified16,
    lf_rep: &mut OnlineLfUnified16,
    hyb_rep: &mut HybridRep,
    fl_sc: &mut OnlineConsumerScratch,
    lf_sc: &mut LfConsumerScratch,
    out: &mut Vec<u8>,
    verify: bool,
) -> (u64, u64, u64, u64, u64, u64, usize, usize) {
    let mut oc = OpenCells::default();
    let mut seg = Segmented::default();
    let mut c_cpu = 0u64;
    let mut e_cpu = 0u64;
    let mut c_wall = 0u64;
    let mut e_wall = 0u64;
    let mut total_visits = 0u64;
    let mut total_segs_mat = 0u64;
    let mut persist_bytes = 0usize;
    let mut peak_scratch = 0usize;

    for b in blks {
        let n = b.blk.n;
        match arm {
            ConfirmArm::CtrlFl4 => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                run_ctrl_fl4(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    scratch,
                    fl_rep,
                    MIN_MULTILANE_N,
                );
                let t1 = thread_cpu_ns();
                let w1 = Instant::now();
                consume_online_4lane(fl_rep, fl_sc, out);
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                c_cpu += t1 - t0;
                e_cpu += t2 - t1;
                c_wall += (w1 - w0).as_nanos() as u64;
                e_wall += (w2 - w1).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "CtrlFl4 exactness fail");
                    total_visits += n as u64;
                    persist_bytes += fl_rep.persistent_bytes();
                }
            }
            ConfirmArm::CtrlLf8 => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                run_ctrl_lf8(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    scratch,
                    lf_rep,
                    MIN_MULTILANE_N,
                );
                let t1 = thread_cpu_ns();
                let w1 = Instant::now();
                consume_lf_multilane::<8>(lf_rep, lf_sc, out);
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                c_cpu += t1 - t0;
                e_cpu += t2 - t1;
                c_wall += (w1 - w0).as_nanos() as u64;
                e_wall += (w2 - w1).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "CtrlLf8 exactness fail");
                    total_visits += n as u64;
                    persist_bytes += lf_rep.persistent_bytes();
                }
            }
            ConfirmArm::CtrlV4Weiner => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                run_ctrl_v4(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    scratch,
                    fl_rep,
                    MIN_MULTILANE_N,
                );
                let t1 = thread_cpu_ns();
                let w1 = Instant::now();
                consume_online_4lane(fl_rep, fl_sc, out);
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                c_cpu += t1 - t0;
                e_cpu += t2 - t1;
                c_wall += (w1 - w0).as_nanos() as u64;
                e_wall += (w2 - w1).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "CtrlV4Weiner exactness fail");
                    let tmp = HybridRep {
                        fl: std::mem::take(fl_rep),
                        lf: OnlineLfUnified16::default(),
                        use_lf: false,
                    };
                    let (vis, _) = count_rep_visits(&tmp);
                    *fl_rep = tmp.fl;
                    total_visits += vis;
                    total_segs_mat += scratch.v4_scratch.segs_all.len() as u64;
                    persist_bytes += fl_rep.persistent_bytes();
                    peak_scratch = peak_scratch.max(scratch.v4_scratch.last_peak_scratch);
                }
            }
            ConfirmArm::CtrlV6bLf2 => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                run_ctrl_v6b(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    scratch,
                    lf_rep,
                    MIN_MULTILANE_N,
                );
                let t1 = thread_cpu_ns();
                let w1 = Instant::now();
                consume_lf_multilane::<8>(lf_rep, lf_sc, out);
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                c_cpu += t1 - t0;
                e_cpu += t2 - t1;
                c_wall += (w1 - w0).as_nanos() as u64;
                e_wall += (w2 - w1).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "CtrlV6bLf2 exactness fail");
                    let tmp = HybridRep {
                        fl: OnlineUnified16::default(),
                        lf: std::mem::take(lf_rep),
                        use_lf: true,
                    };
                    let (vis, _) = count_rep_visits(&tmp);
                    *lf_rep = tmp.lf;
                    total_visits += vis;
                    persist_bytes += lf_rep.persistent_bytes();
                    peak_scratch = peak_scratch.max(scratch.lf_scratch.last_peak_scratch);
                }
            }
            ConfirmArm::CtrlMibz2Shipped => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                if is_open_corpus {
                    oc.invert(&b.blk.l, &b.blk.counts, b.blk.orig_ptr as u32, out);
                } else {
                    seg.invert(&b.blk.l, &b.blk.counts, b.blk.orig_ptr as u32, out);
                }
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                e_cpu += t2 - t0;
                e_wall += (w2 - w0).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "CtrlMibz2Shipped exactness fail");
                }
            }
            ConfirmArm::Dsl(spec) => {
                let w0 = Instant::now();
                let t0 = thread_cpu_ns();
                let st = build_dsl_program(
                    &b.blk.l,
                    &b.blk.counts,
                    b.blk.orig_ptr,
                    spec.prog,
                    scratch,
                    hyb_rep,
                    MIN_MULTILANE_N,
                    false,
                );
                let t1 = thread_cpu_ns();
                let w1 = Instant::now();
                consume_hybrid_rep(hyb_rep, fl_sc, lf_sc, out);
                let t2 = thread_cpu_ns();
                let w2 = Instant::now();
                c_cpu += t1 - t0;
                e_cpu += t2 - t1;
                c_wall += (w1 - w0).as_nanos() as u64;
                e_wall += (w2 - w1).as_nanos() as u64;
                if verify {
                    assert_eq!(*out, b.expected, "DSL {} exactness fail", spec.name);
                    let (vis, _) = count_rep_visits(hyb_rep);
                    total_visits += vis;
                    total_segs_mat += st.segs_materialized;
                    persist_bytes += hyb_rep.persistent_bytes();
                    peak_scratch = peak_scratch.max(st.peak_scratch_bytes);
                }
            }
        }
        black_box(out.first());
    }
    (
        c_cpu,
        e_cpu,
        c_wall,
        e_wall,
        total_visits,
        total_segs_mat,
        persist_bytes,
        peak_scratch,
    )
}

fn median_min_max(vals: &[f64]) -> (f64, f64, f64) {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let med = if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    };
    (med, s[0], s[n - 1])
}

fn run_confirm_suite(
    corpora: Vec<(&str, &[LoadedBlock], bool)>,
    arms: &[ConfirmArm],
    out_prefix: &Path,
    repeats: usize,
) {
    let rep_path = PathBuf::from(format!("{}_repeats.tsv", out_prefix.display()));
    let sum_path = PathBuf::from(format!("{}_summary.tsv", out_prefix.display()));
    let mut rw = BufWriter::new(File::create(&rep_path).expect("create repeats.tsv"));
    let mut sw = BufWriter::new(File::create(&sum_path).expect("create summary.tsv"));

    writeln!(
        rw,
        "corpus\tcache\tround\tarm\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tc_wall_ms\te_wall_ms\tce_wall_ms"
    )
    .unwrap();
    writeln!(
        sw,
        "corpus\tcache\tarm\tn_bytes\tvisits\tvis_over_n\tsegs_mat\tpersist_mb\tpeak_scratch_mb\tc_med_ms\te_med_ms\tce_med_ms\tce_min_ms\tce_max_ms\tce_spread\twall_med_ms\texact_ok"
    )
    .unwrap();

    let mut scratch = PrescoreScratch::new();
    let mut fl_rep = OnlineUnified16::default();
    let mut lf_rep = OnlineLfUnified16::default();
    let mut hyb_rep = HybridRep::new();
    let mut fl_sc = OnlineConsumerScratch::default();
    let mut lf_sc = LfConsumerScratch::default();
    let mut out = Vec::new();
    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];

    for (cname, blks, is_open) in corpora {
        let n_bytes: u64 = blks.iter().map(|b| b.blk.n as u64).sum();
        // Stage 0 verification + structural metrics (1 pass per arm)
        let mut arm_meta: Vec<(u64, u64, usize, usize)> = Vec::new();
        for arm in arms {
            let (_, _, _, _, vis, smat, pbytes, pscratch) = run_confirm_arm_once(
                arm,
                blks,
                is_open,
                &mut scratch,
                &mut fl_rep,
                &mut lf_rep,
                &mut hyb_rep,
                &mut fl_sc,
                &mut lf_sc,
                &mut out,
                true,
            );
            arm_meta.push((vis, smat, pbytes, pscratch));
        }

        for &(cache_mode, do_flush) in &[("WARM", false), ("COLD_64M", true)] {
            let mut c_recs: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
            let mut e_recs: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
            let mut ce_recs: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
            let mut w_recs: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];

            for r_i in 0..repeats {
                for step in 0..arms.len() {
                    // Order-rotating interleaved schedule across rounds
                    let ai = (step + r_i) % arms.len();
                    if do_flush {
                        flush_caches(&mut flush_buf);
                    }
                    let (cc, ec, cw, ew, _, _, _, _) = run_confirm_arm_once(
                        &arms[ai],
                        blks,
                        is_open,
                        &mut scratch,
                        &mut fl_rep,
                        &mut lf_rep,
                        &mut hyb_rep,
                        &mut fl_sc,
                        &mut lf_sc,
                        &mut out,
                        false,
                    );
                    let cm = cc as f64 / 1e6;
                    let em = ec as f64 / 1e6;
                    let cem = (cc + ec) as f64 / 1e6;
                    let cwm = cw as f64 / 1e6;
                    let ewm = ew as f64 / 1e6;
                    let cewm = (cw + ew) as f64 / 1e6;
                    c_recs[ai].push(cm);
                    e_recs[ai].push(em);
                    ce_recs[ai].push(cem);
                    w_recs[ai].push(cewm);
                    writeln!(
                        rw,
                        "{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
                        cname,
                        cache_mode,
                        r_i,
                        arms[ai].name(),
                        cm,
                        em,
                        cem,
                        cwm,
                        ewm,
                        cewm
                    )
                    .unwrap();
                }
            }

            for (ai, arm) in arms.iter().enumerate() {
                let (c_med, _, _) = median_min_max(&c_recs[ai]);
                let (e_med, _, _) = median_min_max(&e_recs[ai]);
                let (ce_med, ce_min, ce_max) = median_min_max(&ce_recs[ai]);
                let (w_med, _, _) = median_min_max(&w_recs[ai]);
                let spread = if ce_min > 0.0 {
                    ce_max / ce_min
                } else {
                    f64::INFINITY
                };
                let (vis, smat, pbytes, pscratch) = arm_meta[ai];
                writeln!(
                    sw,
                    "{}\t{}\t{}\t{}\t{}\t{:.5}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t1",
                    cname,
                    cache_mode,
                    arm.name(),
                    n_bytes,
                    vis,
                    vis as f64 / n_bytes as f64,
                    smat,
                    pbytes as f64 / (1024.0 * 1024.0),
                    pscratch as f64 / (1024.0 * 1024.0),
                    c_med,
                    e_med,
                    ce_med,
                    ce_min,
                    ce_max,
                    spread,
                    w_med
                )
                .unwrap();
            }
            eprintln!("[confirm] finished {cname} {cache_mode} ({repeats} rounds)");
        }
    }
    rw.flush().unwrap();
    sw.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = String::new();
    let mut corpora_dir = PathBuf::from("/tmp/sts-corpora");
    let mut spec_path = PathBuf::new();
    let mut out_path = PathBuf::new();
    let mut split = String::from("train");
    let mut repeats = 7usize;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                i += 1;
                stage = args[i].clone();
            }
            "--corpora" => {
                i += 1;
                corpora_dir = PathBuf::from(&args[i]);
            }
            "--spec" => {
                i += 1;
                spec_path = PathBuf::from(&args[i]);
            }
            "--out" | "--out-prefix" => {
                i += 1;
                out_path = PathBuf::from(&args[i]);
            }
            "--split" => {
                i += 1;
                split = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    match stage.as_str() {
        "dump-train" => stage_dump_train(&corpora_dir, &out_path),
        "dsl-eval" => stage_dsl_eval(&corpora_dir, &spec_path, &out_path),
        "cost-data" => stage_cost_data(&corpora_dir, &spec_path, &split, &out_path),
        "confirm" => {
            let specs = load_specs(&spec_path);
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true, None);
            let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false, None);
            let src = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false, None);
            let json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false, None);

            let mut arms = vec![
                ConfirmArm::CtrlFl4,
                ConfirmArm::CtrlLf8,
                ConfirmArm::CtrlV4Weiner,
                ConfirmArm::CtrlV6bLf2,
                ConfirmArm::CtrlMibz2Shipped,
            ];
            for s in specs {
                arms.push(ConfirmArm::Dsl(s));
            }
            // Strictly held-out corpora + full dense corpora for #2264 comparability
            let corpora: Vec<(&str, &[LoadedBlock], bool)> = vec![
                ("wikidata_heldout", &wiki[HELDOUT_WIKI_START..], true),
                ("docs_md_heldout", &docs[6..], false),
                ("src_rs_heldout", &src[5..], false),
                ("repo_json_heldout", &json[5..], false),
                ("docs_md_full", &docs[..], false),
                ("src_rs_full", &src[..], false),
                ("repo_json_full", &json[..], false),
            ];
            run_confirm_suite(corpora, &arms, &out_path, repeats);
        }
        "guards" => {
            let specs = load_specs(&spec_path);
            let guard_suites = build_guard_suite();
            let mut arms = vec![
                ConfirmArm::CtrlFl4,
                ConfirmArm::CtrlV4Weiner,
                ConfirmArm::CtrlV6bLf2,
                ConfirmArm::CtrlMibz2Shipped,
            ];
            for s in specs {
                arms.push(ConfirmArm::Dsl(s));
            }
            let corpora: Vec<(&str, &[LoadedBlock], bool)> = guard_suites
                .iter()
                .map(|(name, blks)| (*name, blks.as_slice(), false))
                .collect();
            run_confirm_suite(corpora, &arms, &out_path, repeats);
        }
        other => {
            panic!("unknown stage '{other}'; expected dump-train|dsl-eval|cost-data|confirm|guards")
        }
    }
}
