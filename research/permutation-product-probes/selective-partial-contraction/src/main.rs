//! CLI runner for `selective-partial-contraction` (Stage 0 verify, Q1, Q2).
//!
//! Standalone `#![forbid(unsafe_code)]` benchmark and verifier.

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use selective_partial_contraction::{
    build_complete_filtered_reference, build_pruned_backward_trie, consume_branch_tag16_4lane,
    consume_complete_top3_flat_c32, consume_fl_1lane, consume_fl_4lane, consume_move_d2_1lane,
    consume_open_control_4lane, consume_top3_sel_fl, consume_top3_sel_move, consume_uni16_1lane,
    consume_uni16_4lane, consume_uni32_1lane, consume_uni32_4lane, run_stage0_verification,
    BlockGeom, CompleteTop3FlatC32, DenseFl, MoveD2Fl, OpenControl4, SelectorKind,
    Top3SelectiveMap, UnifiedStats, UnifiedTagFl16, UnifiedTagFl32,
};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

struct LoadedBlock {
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_corpus_blocks(path: &Path, open_only: bool) -> (Vec<LoadedBlock>, usize) {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut blocks = Vec::new();
    let mut runts = 0usize;

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = 0usize;
        if n > 0 {
            r = 1;
            for i in 1..n {
                if l_buf[i] != l_buf[i - 1] {
                    r += 1;
                }
            }
        }
        let open_admitted = r * 64 >= n && r * 100 < n * 21;
        if open_only {
            if !open_admitted {
                syms = blk.syms;
                continue;
            }
        } else if n < 1024 {
            runts += 1;
            syms = blk.syms;
            continue;
        }
        let mut expected = Vec::with_capacity(n);
        build(&l_buf, &counts, &mut tv);
        walk(&tv, blk.orig_ptr, &mut expected);
        let geom = BlockGeom::build(l_buf.clone(), blk.orig_ptr as usize);
        debug_assert_eq!(geom.decode_exact(), expected);
        blocks.push(LoadedBlock { geom, expected });
        syms = blk.syms;
    }
    (blocks, runts)
}

fn flush_caches(buf: &mut [u8], round: usize) {
    let tag = (round as u8).wrapping_mul(37).wrapping_add(11);
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(tag);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

/// Safe nanosecond thread CPU time (`se.sum_exec_runtime` from `/proc/thread-self/schedstat`),
/// immune to OS scheduler preemption on shared devboxes.
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn median_sorted(xs: &[f64]) -> f64 {
    let n = xs.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn summarize_samples(raw: &[f64]) -> (f64, f64, f64, f64) {
    let mut s = raw.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let med = median_sorted(&s);
    let min = s[0];
    let max = *s.last().unwrap();
    let spread = if min > 0.0 { max / min } else { f64::INFINITY };
    (med, min, max, spread)
}

fn overlap_flag(cand: &[f64], ctrl: &[f64]) -> &'static str {
    let (_, cmin, cmax, _) = summarize_samples(cand);
    let (_, rmin, rmax, _) = summarize_samples(ctrl);
    if cmax < rmin {
        "DISJOINT_FASTER"
    } else if cmin > rmax {
        "DISJOINT_SLOWER"
    } else {
        "OVERLAP"
    }
}

fn run_verify_stage(corpora_dir: &Path) {
    let t0 = Instant::now();
    let s0 = run_stage0_verification();
    println!(
        "STAGE0_FINITE: exhaustive_bijections={} exhaustive_emit_checks={} seeded_bijections={} seeded_emit_checks={} thm2_finite_bwts={} thm2_finite_checks={} invalid_rejections={}",
        s0.exhaustive_bijections,
        s0.exhaustive_emit_checks,
        s0.seeded_bijections,
        s0.seeded_emit_checks,
        s0.thm2_finite_bwts,
        s0.thm2_finite_checks,
        s0.invalid_rejections_passed
    );

    // Real-BWT Theorem 2 check on 20 stratified blocks across all 4 corpora.
    let (wiki_all, _) = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), true);
    let (docs, _) = load_corpus_blocks(&corpora_dir.join("docs_md-base.bz2"), false);
    let (src_rs, _) = load_corpus_blocks(&corpora_dir.join("src_rs-base.bz2"), false);
    let (repo_json, _) = load_corpus_blocks(&corpora_dir.join("repo_json-base.bz2"), false);

    let mut sampled: Vec<(&str, usize, &LoadedBlock)> = Vec::new();
    for &idx in &[0usize, 30, 60, 90, 120, 150, 180, 210] {
        sampled.push(("wikidata", idx, &wiki_all[idx]));
    }
    for &idx in &[0usize, 4, 8, 12] {
        sampled.push(("docs_md", idx, &docs[idx]));
    }
    for &idx in &[0usize, 3, 6, 9] {
        sampled.push(("src_rs", idx, &src_rs[idx]));
    }
    for &idx in &[0usize, 3, 6, 10] {
        sampled.push(("repo_json", idx, &repo_json[idx]));
    }

    let mut real_checks = 0usize;
    for (cname, bidx, blk) in sampled {
        for &tau in &[1usize, 2, 4, 8, 16] {
            let trie = build_pruned_backward_trie(&blk.geom, blk.geom.top3, tau);
            let ref_map = build_complete_filtered_reference(&blk.geom, blk.geom.top3, tau);
            assert_eq!(trie.row_shortcut.len(), ref_map.len());
            if tau >= 2 {
                assert_eq!(
                    trie.u1_bytes, 0,
                    "real Thm2 U1 != 0 on {cname}[{bidx}] tau={tau}"
                );
            }
            for (u, (got, exp)) in trie.row_shortcut.iter().zip(ref_map.iter()).enumerate() {
                match (got, exp) {
                    (None, None) => {}
                    (Some((du, wid)), Some((edu, ew))) => {
                        assert_eq!(du, edu, "real Thm2 dest mismatch on {cname}[{bidx}] u={u}");
                        assert_eq!(
                            &trie.words[*wid as usize], ew,
                            "real Thm2 word mismatch on {cname}[{bidx}] u={u}"
                        );
                    }
                    _ => panic!("real Thm2 presence mismatch on {cname}[{bidx}] tau={tau} u={u}"),
                }
            }
            real_checks += 1;
        }
    }
    println!(
        "STAGE0_REAL_THM2: blocks=20 taus=5 checks={} failures=0 elapsed_s={:.2}",
        real_checks,
        t0.elapsed().as_secs_f64()
    );
}

fn run_q1_stage(corpora_dir: &Path, out_dir: &Path, tag: &str, rounds: usize, write_census: bool) {
    let (wiki_all, _) = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), true);
    assert_eq!(
        wiki_all.len(),
        233,
        "expected 233 primary Wikidata Open blocks"
    );
    let train = &wiki_all[..TRAIN_SPLIT_BLOCKS];
    let heldout = &wiki_all[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(heldout.len(), 116);

    // 1. Untimed structural & constructor-step census across train (117), heldout (116), all (233).
    let taus = [1usize, 2, 4, 8, 16, 32];
    let mv_ho_owned: Vec<MoveD2Fl>;
    let fl_ho_owned: Vec<DenseFl>;
    let (mv_ho, fl_ho): (&[MoveD2Fl], &[DenseFl]) = if write_census {
        let mv_all: Vec<MoveD2Fl> = wiki_all
            .iter()
            .map(|b| MoveD2Fl::build(&b.geom, 2))
            .collect();
        let fl_all: Vec<DenseFl> = wiki_all
            .iter()
            .map(|b| DenseFl::build(&b.geom).unwrap())
            .collect();
        let mut cw = BufWriter::new(
            File::create(out_dir.join(format!("{tag}_q1_census.tsv"))).expect("create q1 census"),
        );
        writeln!(
            cw,
            "split\tblocks\tn_bytes\ttau\ttrie_steps\tstep_ratio_vs_tau1\texpanded_nodes\tshort_hits\tshort_bytes\tcoverage_phi\tfb_steps\ttotal_visits\tu1_bytes\tu1_pct\tshortcut_bytes\tmove_d2_bytes\tsel_move_total_bytes\tsel_fl_total_bytes\tcomplete_bytes"
        )
        .unwrap();

        let complete_all: Vec<CompleteTop3FlatC32> = wiki_all
            .iter()
            .map(|b| CompleteTop3FlatC32::build(&b.geom))
            .collect();

        for (split_name, range) in [
            ("train", 0..TRAIN_SPLIT_BLOCKS),
            ("heldout", TRAIN_SPLIT_BLOCKS..233),
            ("all_233", 0..233),
        ] {
            let n_bytes: usize = wiki_all[range.clone()].iter().map(|b| b.geom.n).sum();
            let mv_bytes: usize = mv_all[range.clone()].iter().map(|m| m.total_bytes()).sum();
            let fl_bytes: usize = fl_all[range.clone()].iter().map(|f| f.total_bytes()).sum();
            let comp_bytes: usize = complete_all[range.clone()]
                .iter()
                .map(|c| c.total_bytes())
                .sum();
            let mut tau1_steps = 0u64;

            for &tau in &taus {
                let mut trie_steps = 0u64;
                let mut expanded_nodes = 0u64;
                let mut short_hits = 0u64;
                let mut short_bytes = 0u64;
                let mut fb_steps = 0u64;
                let mut u1_bytes = 0usize;
                let mut sc_bytes = 0usize;
                for blk in &wiki_all[range.clone()] {
                    let sel = Top3SelectiveMap::build(&blk.geom, tau);
                    trie_steps += sel.trie_steps;
                    expanded_nodes += sel.expanded_nodes;
                    short_hits += sel.short_hits;
                    short_bytes += sel.short_bytes;
                    fb_steps += sel.fb_steps;
                    u1_bytes += sel.u1_bytes;
                    sc_bytes += sel.shortcut_bytes();
                }
                if tau == 1 {
                    tau1_steps = trie_steps;
                }
                let step_ratio = if tau1_steps > 0 {
                    trie_steps as f64 / tau1_steps as f64
                } else {
                    1.0
                };
                let phi = short_bytes as f64 / n_bytes as f64;
                let total_visits = short_hits + fb_steps;
                let u1_pct = 100.0 * (u1_bytes as f64) / (n_bytes as f64);
                writeln!(
                    cw,
                    "{split_name}\t{}\t{n_bytes}\t{tau}\t{trie_steps}\t{step_ratio:.6}\t{expanded_nodes}\t{short_hits}\t{short_bytes}\t{phi:.6}\t{fb_steps}\t{total_visits}\t{u1_bytes}\t{u1_pct:.4}\t{sc_bytes}\t{mv_bytes}\t{}\t{}\t{comp_bytes}",
                    range.len(),
                    sc_bytes + mv_bytes,
                    sc_bytes + fl_bytes
                )
                .unwrap();
            }
        }
        cw.flush().unwrap();
        mv_ho_owned = mv_all.into_iter().skip(TRAIN_SPLIT_BLOCKS).collect();
        fl_ho_owned = fl_all.into_iter().skip(TRAIN_SPLIT_BLOCKS).collect();
        (&mv_ho_owned, &fl_ho_owned)
    } else {
        mv_ho_owned = heldout
            .iter()
            .map(|b| MoveD2Fl::build(&b.geom, 2))
            .collect();
        fl_ho_owned = heldout
            .iter()
            .map(|b| DenseFl::build(&b.geom).unwrap())
            .collect();
        (&mv_ho_owned, &fl_ho_owned)
    };

    // 2. Build held-out Q1 benchmark arms & verify 100% byte exactness on all 116 held-out blocks.
    let open4_ho: Vec<OpenControl4> = heldout
        .iter()
        .map(|b| OpenControl4::build(&b.geom))
        .collect();
    let comp_ho: Vec<CompleteTop3FlatC32> = heldout
        .iter()
        .map(|b| CompleteTop3FlatC32::build(&b.geom))
        .collect();
    let sel_t2: Vec<Top3SelectiveMap> = heldout
        .iter()
        .map(|b| Top3SelectiveMap::build(&b.geom, 2))
        .collect();
    let sel_t4: Vec<Top3SelectiveMap> = heldout
        .iter()
        .map(|b| Top3SelectiveMap::build(&b.geom, 4))
        .collect();
    let sel_t8: Vec<Top3SelectiveMap> = heldout
        .iter()
        .map(|b| Top3SelectiveMap::build(&b.geom, 8))
        .collect();
    let sel_t16: Vec<Top3SelectiveMap> = heldout
        .iter()
        .map(|b| Top3SelectiveMap::build(&b.geom, 16))
        .collect();

    let n_ho: usize = heldout.iter().map(|b| b.geom.n).sum();
    let fl_bytes_ho: usize = fl_ho.iter().map(|f| f.total_bytes()).sum();
    let mv_bytes_ho: usize = mv_ho.iter().map(|m| m.total_bytes()).sum();
    let open4_bytes_ho: usize = open4_ho.iter().map(|o| o.total_bytes()).sum();
    let comp_bytes_ho: usize = comp_ho.iter().map(|c| c.total_bytes()).sum();

    enum Q1Arm<'a> {
        Fl1(&'a [DenseFl]),
        Fl4(&'a [DenseFl]),
        MoveD2(&'a [MoveD2Fl]),
        Open4(&'a [OpenControl4]),
        CompTop3(&'a [CompleteTop3FlatC32]),
        SelMove(&'a [Top3SelectiveMap], &'a [MoveD2Fl]),
        SelFl(&'a [Top3SelectiveMap], &'a [DenseFl]),
    }

    let arms: Vec<(&str, usize, u64, Q1Arm)> = vec![
        ("ctrl_fl_1lane", fl_bytes_ho, n_ho as u64, Q1Arm::Fl1(fl_ho)),
        ("ctrl_fl_4lane", fl_bytes_ho, n_ho as u64, Q1Arm::Fl4(fl_ho)),
        (
            "ctrl_move_d2_1lane",
            mv_bytes_ho,
            n_ho as u64,
            Q1Arm::MoveD2(mv_ho),
        ),
        (
            "ctrl_open_4lane",
            open4_bytes_ho,
            open4_ho.iter().map(|o| o.visits).sum(),
            Q1Arm::Open4(&open4_ho),
        ),
        (
            "complete_top3_flat_c32",
            comp_bytes_ho,
            comp_ho.iter().map(|c| c.visits).sum(),
            Q1Arm::CompTop3(&comp_ho),
        ),
        (
            "top3_sel_move_t2",
            sel_t2.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + mv_bytes_ho,
            sel_t2.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelMove(&sel_t2, mv_ho),
        ),
        (
            "top3_sel_move_t4",
            sel_t4.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + mv_bytes_ho,
            sel_t4.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelMove(&sel_t4, mv_ho),
        ),
        (
            "top3_sel_move_t8",
            sel_t8.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + mv_bytes_ho,
            sel_t8.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelMove(&sel_t8, mv_ho),
        ),
        (
            "top3_sel_move_t16",
            sel_t16.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + mv_bytes_ho,
            sel_t16.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelMove(&sel_t16, mv_ho),
        ),
        (
            "top3_sel_fl_t2",
            sel_t2.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + fl_bytes_ho,
            sel_t2.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelFl(&sel_t2, fl_ho),
        ),
        (
            "top3_sel_fl_t4",
            sel_t4.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + fl_bytes_ho,
            sel_t4.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelFl(&sel_t4, fl_ho),
        ),
        (
            "top3_sel_fl_t8",
            sel_t8.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + fl_bytes_ho,
            sel_t8.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelFl(&sel_t8, fl_ho),
        ),
        (
            "top3_sel_fl_t16",
            sel_t16.iter().map(|s| s.shortcut_bytes()).sum::<usize>() + fl_bytes_ho,
            sel_t16.iter().map(|s| s.short_hits + s.fb_steps).sum(),
            Q1Arm::SelFl(&sel_t16, fl_ho),
        ),
    ];

    let run_arm_once = |arm: &Q1Arm, out: &mut Vec<u8>, verify: bool| -> u64 {
        let mut checksum = 0u64;
        for (i, blk) in heldout.iter().enumerate() {
            match arm {
                Q1Arm::Fl1(v) => consume_fl_1lane(&v[i], out),
                Q1Arm::Fl4(v) => consume_fl_4lane(&v[i], out),
                Q1Arm::MoveD2(v) => consume_move_d2_1lane(&v[i], out),
                Q1Arm::Open4(v) => consume_open_control_4lane(&v[i], out),
                Q1Arm::CompTop3(v) => consume_complete_top3_flat_c32(&v[i], out),
                Q1Arm::SelMove(s, m) => consume_top3_sel_move(&s[i], &m[i], out),
                Q1Arm::SelFl(s, f) => consume_top3_sel_fl(&s[i], &f[i], out),
            }
            if verify {
                assert_eq!(
                    out.as_slice(),
                    blk.expected.as_slice(),
                    "Q1 exactness mismatch blk={i}"
                );
            }
            checksum = checksum
                .wrapping_add(u64::from(out[0]))
                .wrapping_add(u64::from(out[out.len() - 1]))
                .wrapping_add(out.len() as u64);
        }
        black_box(checksum)
    };

    let mut out = Vec::with_capacity(950_000);
    for (name, _, _, arm) in &arms {
        let _ = run_arm_once(arm, &mut out, true);
        eprintln!("Q1 exactness PASS (116/116): {name}");
    }
    let _ = train;

    // Interleaved timing across WARM and COLD_64M (both thread CPU time and wall time).
    let mut flush_buf = vec![1u8; COLD_FLUSH_BYTES];
    let mut rw = BufWriter::new(
        File::create(out_dir.join(format!("{tag}_q1_repeats.tsv"))).expect("create q1 repeats"),
    );
    writeln!(rw, "build\tcache\tarm\tround\tcpu_ms\twall_ms").unwrap();
    let mut sw = BufWriter::new(
        File::create(out_dir.join(format!("{tag}_q1_summary.tsv"))).expect("create q1 summary"),
    );
    writeln!(
        sw,
        "build\tcache\tarm\ttotal_bytes\tbytes_per_byte\tvisits\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\twall_med_ms\twall_spread\tvalid\tratio_vs_open4\toverlap_vs_open4\tratio_vs_comp\toverlap_vs_comp"
    )
    .unwrap();

    for &cache in &["WARM", "COLD_64M"] {
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        // 1 warm-up round (not recorded).
        for (_, _, _, arm) in &arms {
            if cache == "COLD_64M" {
                flush_caches(&mut flush_buf, 0);
            }
            let _ = run_arm_once(arm, &mut out, false);
        }
        for r in 0..rounds {
            // Alternate order on odd rounds.
            let idxs: Vec<usize> = if r % 2 == 0 {
                (0..arms.len()).collect()
            } else {
                (0..arms.len()).rev().collect()
            };
            for idx in idxs {
                if cache == "COLD_64M" {
                    flush_caches(&mut flush_buf, r * 31 + idx);
                }
                let c0 = thread_cpu_ns();
                let t0 = Instant::now();
                let _ = run_arm_once(&arms[idx].3, &mut out, false);
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
                cpu_samples[idx].push(cpu_ms);
                wall_samples[idx].push(wall_ms);
                writeln!(
                    rw,
                    "{tag}\t{cache}\t{}\t{r}\t{cpu_ms:.4}\t{wall_ms:.4}",
                    arms[idx].0
                )
                .unwrap();
            }
        }
        let open4_idx = arms.iter().position(|a| a.0 == "ctrl_open_4lane").unwrap();
        let comp_idx = arms
            .iter()
            .position(|a| a.0 == "complete_top3_flat_c32")
            .unwrap();
        let (open4_med, _, _, open4_sp) = summarize_samples(&cpu_samples[open4_idx]);
        let (comp_med, _, _, comp_sp) = summarize_samples(&cpu_samples[comp_idx]);

        for (idx, (name, total_bytes, visits, _)) in arms.iter().enumerate() {
            let (med, min, max, spread) = summarize_samples(&cpu_samples[idx]);
            let (wmed, _, _, wsp) = summarize_samples(&wall_samples[idx]);
            let valid = if spread <= 1.25 && open4_sp <= 1.25 && comp_sp <= 1.25 {
                "VALID"
            } else {
                "VOID"
            };
            let r_open4 = med / open4_med;
            let ov_open4 = overlap_flag(&cpu_samples[idx], &cpu_samples[open4_idx]);
            let r_comp = med / comp_med;
            let ov_comp = overlap_flag(&cpu_samples[idx], &cpu_samples[comp_idx]);
            writeln!(
                sw,
                "{tag}\t{cache}\t{name}\t{total_bytes}\t{:.4}\t{visits}\t{med:.3}\t{min:.3}\t{max:.3}\t{spread:.4}\t{wmed:.3}\t{wsp:.4}\t{valid}\t{r_open4:.4}\t{ov_open4}\t{r_comp:.4}\t{ov_comp}",
                *total_bytes as f64 / n_ho as f64
            )
            .unwrap();
        }
        rw.flush().unwrap();
        sw.flush().unwrap();
    }
    rw.flush().unwrap();
    sw.flush().unwrap();
}

fn agg_uni16(v: &[UnifiedTagFl16]) -> UnifiedStats {
    let mut a = UnifiedStats {
        min_assigned_reuse: usize::MAX,
        ..Default::default()
    };
    for x in v {
        a.dict_shortcuts += x.stats.dict_shortcuts;
        a.total_bytes += x.stats.total_bytes;
        a.base_bytes += x.stats.base_bytes;
        a.dict_bytes += x.stats.dict_bytes;
        a.build_ms += x.stats.build_ms;
        a.visits += x.stats.visits;
        a.short_hits += x.stats.short_hits;
        a.short_bytes += x.stats.short_bytes;
        a.fb_steps += x.stats.fb_steps;
        if x.stats.dict_shortcuts > 0 {
            a.min_assigned_reuse = a.min_assigned_reuse.min(x.stats.min_assigned_reuse);
        }
        a.u1_bytes += x.stats.u1_bytes;
    }
    if a.min_assigned_reuse == usize::MAX {
        a.min_assigned_reuse = 0;
    }
    a
}

fn agg_uni32(v: &[UnifiedTagFl32]) -> UnifiedStats {
    let mut a = UnifiedStats {
        min_assigned_reuse: usize::MAX,
        ..Default::default()
    };
    for x in v {
        a.dict_shortcuts += x.stats.dict_shortcuts;
        a.total_bytes += x.stats.total_bytes;
        a.base_bytes += x.stats.base_bytes;
        a.dict_bytes += x.stats.dict_bytes;
        a.build_ms += x.stats.build_ms;
        a.visits += x.stats.visits;
        a.short_hits += x.stats.short_hits;
        a.short_bytes += x.stats.short_bytes;
        a.fb_steps += x.stats.fb_steps;
        if x.stats.dict_shortcuts > 0 {
            a.min_assigned_reuse = a.min_assigned_reuse.min(x.stats.min_assigned_reuse);
        }
        a.u1_bytes += x.stats.u1_bytes;
    }
    if a.min_assigned_reuse == usize::MAX {
        a.min_assigned_reuse = 0;
    }
    a
}

fn run_q2_stage(
    corpora_dir: &Path,
    out_dir: &Path,
    tag: &str,
    rounds: usize,
    write_census: bool,
    corpus_filter: &str,
) {
    let suffix = if corpus_filter == "all" {
        String::new()
    } else {
        format!("_{corpus_filter}")
    };

    let mut corpora: Vec<(&str, Vec<LoadedBlock>)> = Vec::new();
    if corpus_filter == "all" || corpus_filter == "dense" {
        let (docs, docs_runts) = load_corpus_blocks(&corpora_dir.join("docs_md-base.bz2"), false);
        let (src_rs, src_runts) = load_corpus_blocks(&corpora_dir.join("src_rs-base.bz2"), false);
        let (repo_json, repo_runts) =
            load_corpus_blocks(&corpora_dir.join("repo_json-base.bz2"), false);
        eprintln!(
            "Q2 dense loaded: docs_md={} (runts={docs_runts}), src_rs={} (runts={src_runts}), repo_json={} (runts={repo_runts})",
            docs.len(),
            src_rs.len(),
            repo_json.len(),
        );
        corpora.push(("docs_md", docs));
        corpora.push(("src_rs", src_rs));
        corpora.push(("repo_json", repo_json));
    }
    if corpus_filter == "all" || corpus_filter == "wikidata" {
        let (wiki_all, _) = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), true);
        let wiki_ho: Vec<LoadedBlock> = wiki_all.into_iter().skip(TRAIN_SPLIT_BLOCKS).collect();
        eprintln!("Q2 wikidata loaded: wikidata_ho={}", wiki_ho.len());
        corpora.push(("wikidata", wiki_ho));
    }

    let mut cw = if write_census {
        let mut f = BufWriter::new(
            File::create(out_dir.join(format!("{tag}_q2{suffix}_census.tsv")))
                .expect("create q2 census"),
        );
        writeln!(
            f,
            "corpus\tblocks\tn_bytes\tarm\tselector\ttotal_bytes\tbytes_vs_4n\tdict_bytes\tmean_shortcuts_per_blk\tvisits\tvisits_vs_n\tshort_hits\tshort_bytes\tcoverage_phi\tmean_short_len\tfb_steps\tmin_assigned_reuse\tu1_bytes\toffline_build_ms"
        )
        .unwrap();
        Some(f)
    } else {
        None
    };

    let mut rw = BufWriter::new(
        File::create(out_dir.join(format!("{tag}_q2{suffix}_repeats.tsv")))
            .expect("create q2 repeats"),
    );
    writeln!(rw, "build\tcache\tcorpus\tarm\tround\tcpu_ms\twall_ms").unwrap();
    let mut sw = BufWriter::new(
        File::create(out_dir.join(format!("{tag}_q2{suffix}_summary.tsv")))
            .expect("create q2 summary"),
    );
    writeln!(
        sw,
        "build\tcache\tcorpus\tarm\ttotal_bytes\tbytes_vs_4n\tvisits\tcoverage_phi\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\twall_med_ms\twall_spread\tvalid\tratio_vs_fl4\toverlap_vs_fl4\tratio_vs_fl1"
    )
    .unwrap();

    let mut flush_buf = vec![1u8; COLD_FLUSH_BYTES];
    let mut out = Vec::with_capacity(950_000);

    for (cname, blocks) in &corpora {
        let n_bytes: usize = blocks.iter().map(|b| b.geom.n).sum();
        let four_n = n_bytes * 4;
        let fl_vec: Vec<DenseFl> = blocks
            .iter()
            .map(|b| DenseFl::build(&b.geom).unwrap())
            .collect();
        let u16_2k_bwt: Vec<UnifiedTagFl16> = blocks
            .iter()
            .map(|b| UnifiedTagFl16::build(&b.geom, 2048, 4, SelectorKind::BwtInterval).unwrap())
            .collect();
        let u16_4k_bwt: Vec<UnifiedTagFl16> = blocks
            .iter()
            .map(|b| UnifiedTagFl16::build(&b.geom, 4096, 4, SelectorKind::BwtInterval).unwrap())
            .collect();
        let u32_2k_bwt: Vec<UnifiedTagFl32> = blocks
            .iter()
            .map(|b| UnifiedTagFl32::build(&b.geom, 2048, 4, SelectorKind::BwtInterval).unwrap())
            .collect();
        let u16_2k_orb: Vec<UnifiedTagFl16> = blocks
            .iter()
            .map(|b| UnifiedTagFl16::build(&b.geom, 2048, 4, SelectorKind::OrbitGreedy).unwrap())
            .collect();
        let u32_2k_orb: Vec<UnifiedTagFl32> = blocks
            .iter()
            .map(|b| UnifiedTagFl32::build(&b.geom, 2048, 4, SelectorKind::OrbitGreedy).unwrap())
            .collect();

        let st_u16_2k = agg_uni16(&u16_2k_bwt);
        let st_u16_4k = agg_uni16(&u16_4k_bwt);
        let st_u32_2k = agg_uni32(&u32_2k_bwt);
        let st_u16_2k_orb = agg_uni16(&u16_2k_orb);
        let st_u32_2k_orb = agg_uni32(&u32_2k_orb);

        // Enforce U1 == 0 and reuse >= 4 invariant across all blocks.
        for st in [
            &st_u16_2k,
            &st_u16_4k,
            &st_u32_2k,
            &st_u16_2k_orb,
            &st_u32_2k_orb,
        ] {
            assert_eq!(st.u1_bytes, 0, "Q2 U1 != 0 on {cname}");
            if st.dict_shortcuts > 0 {
                assert!(
                    st.min_assigned_reuse >= 4,
                    "Q2 min_assigned_reuse < 4 on {cname}"
                );
            }
        }

        if let Some(ref mut f) = cw {
            for (aname, sel_name, st) in [
                ("uni_16b_2k", "S-BWT", st_u16_2k),
                ("uni_16b_4k", "S-BWT", st_u16_4k),
                ("uni_32b_2k", "S-BWT", st_u32_2k),
                ("uni_16b_2k_orbit", "S-Orbit", st_u16_2k_orb),
                ("uni_32b_2k_orbit", "S-Orbit", st_u32_2k_orb),
            ] {
                let phi = st.short_bytes as f64 / n_bytes as f64;
                let mean_len = if st.short_hits > 0 {
                    st.short_bytes as f64 / st.short_hits as f64
                } else {
                    0.0
                };
                writeln!(
                    f,
                    "{cname}\t{}\t{n_bytes}\t{aname}\t{sel_name}\t{}\t{:.6}\t{}\t{:.1}\t{}\t{:.6}\t{}\t{}\t{phi:.6}\t{mean_len:.3}\t{}\t{}\t{}\t{:.2}",
                    blocks.len(),
                    st.total_bytes,
                    st.total_bytes as f64 / four_n as f64,
                    st.dict_bytes,
                    st.dict_shortcuts as f64 / blocks.len() as f64,
                    st.visits,
                    st.visits as f64 / n_bytes as f64,
                    st.short_hits,
                    st.short_bytes,
                    st.fb_steps,
                    st.min_assigned_reuse,
                    st.u1_bytes,
                    st.build_ms
                )
                .unwrap();
            }
        }

        enum Q2Arm<'a> {
            Fl1(&'a [DenseFl]),
            Fl4(&'a [DenseFl]),
            Uni16_1(&'a [UnifiedTagFl16]),
            Uni16_4(&'a [UnifiedTagFl16]),
            Branch16_4(&'a [UnifiedTagFl16]),
            Uni32_1(&'a [UnifiedTagFl32]),
            Uni32_4(&'a [UnifiedTagFl32]),
        }

        let arms: Vec<(&str, usize, u64, f64, Q2Arm)> = vec![
            (
                "ctrl_fl_1lane",
                four_n,
                n_bytes as u64,
                0.0,
                Q2Arm::Fl1(&fl_vec),
            ),
            (
                "ctrl_fl_4lane",
                four_n,
                n_bytes as u64,
                0.0,
                Q2Arm::Fl4(&fl_vec),
            ),
            (
                "uni_16b_2k_1lane",
                st_u16_2k.total_bytes,
                st_u16_2k.visits,
                st_u16_2k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni16_1(&u16_2k_bwt),
            ),
            (
                "uni_16b_2k_4lane",
                st_u16_2k.total_bytes,
                st_u16_2k.visits,
                st_u16_2k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni16_4(&u16_2k_bwt),
            ),
            (
                "branch_tag_2k_4lane",
                st_u16_2k.total_bytes,
                st_u16_2k.visits,
                st_u16_2k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Branch16_4(&u16_2k_bwt),
            ),
            (
                "uni_16b_4k_1lane",
                st_u16_4k.total_bytes,
                st_u16_4k.visits,
                st_u16_4k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni16_1(&u16_4k_bwt),
            ),
            (
                "uni_16b_4k_4lane",
                st_u16_4k.total_bytes,
                st_u16_4k.visits,
                st_u16_4k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni16_4(&u16_4k_bwt),
            ),
            (
                "uni_32b_2k_1lane",
                st_u32_2k.total_bytes,
                st_u32_2k.visits,
                st_u32_2k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni32_1(&u32_2k_bwt),
            ),
            (
                "uni_32b_2k_4lane",
                st_u32_2k.total_bytes,
                st_u32_2k.visits,
                st_u32_2k.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni32_4(&u32_2k_bwt),
            ),
            (
                "uni_16b_2k_orbit_4lane",
                st_u16_2k_orb.total_bytes,
                st_u16_2k_orb.visits,
                st_u16_2k_orb.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni16_4(&u16_2k_orb),
            ),
            (
                "uni_32b_2k_orbit_4lane",
                st_u32_2k_orb.total_bytes,
                st_u32_2k_orb.visits,
                st_u32_2k_orb.short_bytes as f64 / n_bytes as f64,
                Q2Arm::Uni32_4(&u32_2k_orb),
            ),
        ];

        let run_arm_once = |arm: &Q2Arm, out: &mut Vec<u8>, verify: bool| -> u64 {
            let mut checksum = 0u64;
            for (i, blk) in blocks.iter().enumerate() {
                match arm {
                    Q2Arm::Fl1(v) => consume_fl_1lane(&v[i], out),
                    Q2Arm::Fl4(v) => consume_fl_4lane(&v[i], out),
                    Q2Arm::Uni16_1(v) => consume_uni16_1lane(&v[i], out),
                    Q2Arm::Uni16_4(v) => consume_uni16_4lane(&v[i], out),
                    Q2Arm::Branch16_4(v) => consume_branch_tag16_4lane(&v[i], out),
                    Q2Arm::Uni32_1(v) => consume_uni32_1lane(&v[i], out),
                    Q2Arm::Uni32_4(v) => consume_uni32_4lane(&v[i], out),
                }
                if verify {
                    assert_eq!(
                        out.as_slice(),
                        blk.expected.as_slice(),
                        "Q2 exactness mismatch corpus={cname} blk={i}"
                    );
                }
                checksum = checksum
                    .wrapping_add(u64::from(out[0]))
                    .wrapping_add(u64::from(out[out.len() - 1]))
                    .wrapping_add(out.len() as u64);
            }
            black_box(checksum)
        };

        for (aname, _, _, _, arm) in &arms {
            let _ = run_arm_once(arm, &mut out, true);
            eprintln!(
                "Q2 exactness PASS ({}/{}): {cname}/{aname}",
                blocks.len(),
                blocks.len()
            );
        }

        for &cache in &["WARM", "COLD_64M"] {
            let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            for (_, _, _, _, arm) in &arms {
                if cache == "COLD_64M" {
                    flush_caches(&mut flush_buf, 0);
                }
                let _ = run_arm_once(arm, &mut out, false);
            }
            for r in 0..rounds {
                let idxs: Vec<usize> = if r % 2 == 0 {
                    (0..arms.len()).collect()
                } else {
                    (0..arms.len()).rev().collect()
                };
                for idx in idxs {
                    if cache == "COLD_64M" {
                        flush_caches(&mut flush_buf, r * 37 + idx);
                    }
                    let c0 = thread_cpu_ns();
                    let t0 = Instant::now();
                    let _ = run_arm_once(&arms[idx].4, &mut out, false);
                    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let cpu_ms = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
                    cpu_samples[idx].push(cpu_ms);
                    wall_samples[idx].push(wall_ms);
                    writeln!(
                        rw,
                        "{tag}\t{cache}\t{cname}\t{}\t{r}\t{cpu_ms:.4}\t{wall_ms:.4}",
                        arms[idx].0
                    )
                    .unwrap();
                }
            }
            let fl1_idx = 0;
            let fl4_idx = 1;
            let (fl1_med, _, _, _) = summarize_samples(&cpu_samples[fl1_idx]);
            let (fl4_med, _, _, fl4_sp) = summarize_samples(&cpu_samples[fl4_idx]);
            for (idx, (aname, total_bytes, visits, phi, _)) in arms.iter().enumerate() {
                let (med, min, max, spread) = summarize_samples(&cpu_samples[idx]);
                let (wmed, _, _, wsp) = summarize_samples(&wall_samples[idx]);
                let valid = if spread <= 1.25 && fl4_sp <= 1.25 {
                    "VALID"
                } else {
                    "VOID"
                };
                let r_fl4 = med / fl4_med;
                let ov_fl4 = overlap_flag(&cpu_samples[idx], &cpu_samples[fl4_idx]);
                let r_fl1 = med / fl1_med;
                writeln!(
                    sw,
                    "{tag}\t{cache}\t{cname}\t{aname}\t{total_bytes}\t{:.6}\t{visits}\t{phi:.4}\t{med:.3}\t{min:.3}\t{max:.3}\t{spread:.4}\t{wmed:.3}\t{wsp:.4}\t{valid}\t{r_fl4:.4}\t{ov_fl4}\t{r_fl1:.4}",
                    *total_bytes as f64 / four_n as f64
                )
                .unwrap();
            }
            rw.flush().unwrap();
            sw.flush().unwrap();
        }
    }

    if let Some(mut f) = cw {
        f.flush().unwrap();
    }
    rw.flush().unwrap();
    sw.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = String::from("verify");
    let mut corpora_dir = PathBuf::from("/tmp/spc-corpora");
    let mut out_dir = PathBuf::from("data");
    let mut tag = String::from("baseline");
    let mut rounds = 11usize;
    let mut write_census = true;
    let mut corpus_filter = String::from("all");

    let mut i = 1;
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
            "--out-dir" => {
                i += 1;
                out_dir = PathBuf::from(&args[i]);
            }
            "--tag" => {
                i += 1;
                tag = args[i].clone();
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("parse --rounds");
            }
            "--no-census" => {
                write_census = false;
            }
            "--corpus" => {
                i += 1;
                corpus_filter = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    fs::create_dir_all(&out_dir).expect("create out-dir");
    match stage.as_str() {
        "verify" => run_verify_stage(&corpora_dir),
        "q1" => run_q1_stage(&corpora_dir, &out_dir, &tag, rounds, write_census),
        "q2" => run_q2_stage(
            &corpora_dir,
            &out_dir,
            &tag,
            rounds,
            write_census,
            &corpus_filter,
        ),
        other => panic!("unknown --stage: {other}"),
    }
}
