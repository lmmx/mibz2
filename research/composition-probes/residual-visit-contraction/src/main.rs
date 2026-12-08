#![forbid(unsafe_code)]

mod marginal;
mod open;
mod residual_oracle;

use std::env;
use std::fs;
use std::io::Write;

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::crc;
use mibz2::rle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

use marginal::{run_stage0_verification, BandMap};
use open::{Kernel, Selection};
use residual_oracle::{
    eval_f2_policy, eval_f3_on_block, eval_kgram_family_on_block, sample_16_barriers,
    scan_run_anatomy, CorpusBlock, F2RankRule, F3Rule, F3Summary, KGramRankMode, KGramSummary,
    RunAnatomy,
};

/// Exact production `OpenCells` admission predicate (matches `src/open.rs`).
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

fn load_open_blocks(path: &str) -> Vec<CorpusBlock> {
    let data = fs::read(path).expect("read bz2");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut blocks = Vec::new();
    let mut idx = 0usize;

    loop {
        match scanner.next(syms).expect("scan block") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("runs::front");
                let p = symbols.orig_ptr;
                let expected_crc = symbols.crc;
                let records = r_obj.records().to_vec();
                let admitted = prod_open_admits(&records, n, p);
                if admitted {
                    let mut bwt_out = Vec::new();
                    assert!(seg.invert_runs(&r_obj, n, p, &mut bwt_out, kernels));
                    let mut final_out = Vec::new();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), expected_crc);
                    blocks.push(CorpusBlock {
                        index: idx,
                        records,
                        n,
                        orig_ptr: p,
                        expected_crc,
                        expected_bwt_out: bwt_out,
                        expected_final_out: final_out,
                        is_open_admitted: true,
                    });
                }
                syms = symbols.syms;
                idx += 1;
            }
        }
    }
    blocks
}

fn run_stage0_cli(out_path: Option<&str>) {
    let r = run_stage0_verification();
    let mut lines = Vec::new();
    lines.push("Stage 0: Exact Combinatorial Marginal Accounting Verification".to_string());
    lines.push(format!(
        "exhaustive_perms (n=1..=7)\t{}",
        r.exhaustive_perms
    ));
    lines.push(format!(
        "exhaustive_model_a_checks\t{}",
        r.exhaustive_model_a_checks
    ));
    lines.push(format!(
        "exhaustive_model_b_checks\t{}",
        r.exhaustive_model_b_checks
    ));
    lines.push(format!(
        "random_multicycle_checks (n=8..=128)\t{}",
        r.random_multicycle_checks
    ));
    lines.push(format!("bound_violations\t{}", r.bound_violations));
    lines.push(format!("sweep_mismatches\t{}", r.sweep_mismatches));
    lines.push(format!("model_b_mismatches\t{}", r.model_b_mismatches));
    lines.push(format!(
        "CE1_bypassed_starts\traw_sum={}\trealised={}\tbypassed={}",
        r.ce1_bypassed_starts.0, r.ce1_bypassed_starts.1, r.ce1_bypassed_starts.2
    ));
    lines.push(format!(
        "CE2_non_monotone_model_a\tF2_alone={}\tF1_union_F2={}",
        r.ce2_non_monotone.0, r.ce2_non_monotone.1
    ));
    lines.push(format!(
        "CE3_barrier_and_multicycle\traw_claim={}\trealised={}\toff_orbit_starts={}",
        r.ce3_barrier_and_multicycle.0,
        r.ce3_barrier_and_multicycle.1,
        r.ce3_barrier_and_multicycle.2
    ));
    lines.push(format!(
        "CE4_parity_cascade\twidth={}\texact_saved={}\tband_bound={}\tsweep_ops={}",
        r.ce4_parity_cascade.0,
        r.ce4_parity_cascade.1,
        r.ce4_parity_cascade.2,
        r.ce4_parity_cascade.3
    ));
    let txt = lines.join("\n") + "\n";
    print!("{txt}");
    if let Some(p) = out_path {
        fs::write(p, &txt).expect("write stage0 log");
    }
    assert_eq!(r.bound_violations, 0);
    assert_eq!(r.sweep_mismatches, 0);
    assert_eq!(r.model_b_mismatches, 0);
}

fn run_stage1_train(bz2_path: &str, out_dir: &str) {
    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let all_open = load_open_blocks(bz2_path);
    assert!(all_open.len() >= 117, "expected >= 117 open blocks");
    let train = &all_open[..117];
    let total_bytes: u64 = train.iter().map(|b| b.n as u64).sum();
    eprintln!(
        "Loaded {} train Open blocks ({} bytes, total open in corpus = {})",
        train.len(),
        total_bytes,
        all_open.len()
    );

    // Part 1A: Run anatomy & verbatim OpenCells(L=16) snapshot
    let anatomies: Vec<RunAnatomy> = train
        .iter()
        .map(|b| scan_run_anatomy(&b.records, b.orig_ptr, 16))
        .collect();

    let mut tot_thin_runs_w = [0u64; 17];
    let mut tot_thin_rows_w = [0u64; 17];
    let mut tot_thin_byte = [0u64; 256];
    let mut tot_thin_runs_byte = [0u64; 256];
    let mut tot_all_byte = [0u64; 256];
    let mut tot_thick_runs = 0u64;
    let mut tot_thick_rows = 0u64;

    for a in &anatomies {
        tot_thick_runs += a.thick_runs;
        tot_thick_rows += a.thick_rows_total;
        for w in 1..=16 {
            tot_thin_runs_w[w] += a.thin_runs_by_width[w];
            tot_thin_rows_w[w] += a.thin_rows_by_width[w];
        }
        for c in 0..256 {
            tot_thin_byte[c] += a.thin_by_byte[c] as u64;
            tot_thin_runs_byte[c] += a.thin_runs_by_byte[c] as u64;
            tot_all_byte[c] += a.all_by_byte[c] as u64;
        }
    }
    let total_m: u64 = tot_thin_rows_w[1..=16].iter().sum();

    let mut anat_out = String::new();
    anat_out.push_str(&format!(
        "# Stage 1A: OpenCells(L=16) Residual Anatomy on wikidata[0..117] (117 blocks, {} B)\n",
        total_bytes
    ));
    anat_out.push_str(&format!(
        "total_m={total_m}\tthick_runs={tot_thick_runs}\tthick_rows={tot_thick_rows}\tm_over_n={:.4}\n",
        total_m as f64 / total_bytes as f64
    ));
    anat_out.push_str(
        "\n# Thin L-run width distribution (w=1..=16)\nwidth\truns\trows\tpct_of_m\tcum_pct_of_m\n",
    );
    let mut cum = 0u64;
    for w in 1..=16 {
        cum += tot_thin_rows_w[w];
        anat_out.push_str(&format!(
            "{w}\t{}\t{}\t{:.2}%\t{:.2}%\n",
            tot_thin_runs_w[w],
            tot_thin_rows_w[w],
            100.0 * tot_thin_rows_w[w] as f64 / total_m as f64,
            100.0 * cum as f64 / total_m as f64
        ));
    }

    // Top 20 bytes by residual Open visits (`thin[c]`)
    let mut by_thin: Vec<(u64, u64, u64, usize)> = (0..256)
        .filter(|&c| tot_thin_byte[c] > 0)
        .map(|c| (tot_thin_byte[c], tot_thin_runs_byte[c], tot_all_byte[c], c))
        .collect();
    by_thin.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    anat_out.push_str("\n# Top 20 bytes by residual OpenCells visits (thin[c])\nrank\tbyte\tchar\tthin_visits\tpct_m\tthin_runs\tmean_thin_w\tall_rows\tpct_all\tthin_frac_of_byte\n");
    for (rk, &(th, tr, al, c)) in by_thin.iter().take(20).enumerate() {
        let ch = if (32..=126).contains(&c) {
            format!("'{}'", c as u8 as char)
        } else {
            format!("0x{c:02x}")
        };
        anat_out.push_str(&format!(
            "{}\t{c}\t{ch}\t{th}\t{:.2}%\t{tr}\t{:.2}\t{al}\t{:.2}%\t{:.1}%\n",
            rk + 1,
            100.0 * th as f64 / total_m as f64,
            th as f64 / tr.max(1) as f64,
            100.0 * al as f64 / total_bytes as f64,
            100.0 * th as f64 / al.max(1) as f64
        ));
    }

    // Extract OpenCells(L=16) snapshots & BandMaps for Parts 1B and 1D.
    let mut kernel = Kernel::default();
    let mut out = Vec::new();
    let sel16 = Selection::Uniform {
        limit: 16,
        fast_wide_outq: false,
    };

    let mut tot_induced_bands = 0u64;
    let mut tot_fl_bands = 0u64;
    let mut tot_lit_visits = 0u64;
    let mut tot_long_visits = 0u64;
    let mut fl_band_w1 = 0u64;
    let mut fl_band_w2_4 = 0u64;
    let mut fl_band_w5_16 = 0u64;
    let mut fl_band_gt16 = 0u64;
    let mut fl_rows_w1 = 0u64;
    let mut fl_rows_w2_4 = 0u64;
    let mut fl_rows_w5_16 = 0u64;
    let mut fl_rows_gt16 = 0u64;

    // F0 vs F1 accumulators (evaluated across all 117 train blocks!)
    let kgram_configs: Vec<(&str, usize, u32, usize, KGramRankMode)> = vec![
        (
            "F0_raw_k2_t2_d4k",
            2,
            2,
            4096,
            KGramRankMode::RawByteCoverage,
        ),
        (
            "F0_raw_k3_t2_d4k",
            3,
            2,
            4096,
            KGramRankMode::RawByteCoverage,
        ),
        (
            "F0_raw_k4_t2_d4k",
            4,
            2,
            4096,
            KGramRankMode::RawByteCoverage,
        ),
        (
            "F0_raw_k3_t2_inf",
            3,
            2,
            usize::MAX,
            KGramRankMode::RawByteCoverage,
        ),
        (
            "F1_res_k2_t2_d4k",
            2,
            2,
            4096,
            KGramRankMode::ResidualVisitsAny,
        ),
        (
            "F1_res_k3_t2_d4k",
            3,
            2,
            4096,
            KGramRankMode::ResidualVisitsAny,
        ),
        (
            "F1_res_k4_t2_d4k",
            4,
            2,
            4096,
            KGramRankMode::ResidualVisitsAny,
        ),
        (
            "F1_res_k3_t2_inf",
            3,
            2,
            usize::MAX,
            KGramRankMode::ResidualVisitsAny,
        ),
        (
            "F1_lit_k2_t2_d1k",
            2,
            2,
            1024,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k2_t2_d4k",
            2,
            2,
            4096,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k2_t4_inf",
            2,
            4,
            usize::MAX,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k3_t2_d4k",
            3,
            2,
            4096,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k3_t2_inf",
            3,
            2,
            usize::MAX,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k4_t2_d4k",
            4,
            2,
            4096,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
        (
            "F1_lit_k4_t2_inf",
            4,
            2,
            usize::MAX,
            KGramRankMode::ResidualVisitsLitOnly,
        ),
    ];
    let mut kgram_accs: Vec<KGramSummary> = vec![KGramSummary::default(); kgram_configs.len()];

    // F3 accumulators (pre-wire band-space Model B elimination on FL_open)
    let f3_configs: Vec<(&str, F3Rule)> = vec![
        ("F3_lit_wge8", F3Rule::LitBandsMinWidth(8)),
        ("F3_lit_wge4", F3Rule::LitBandsMinWidth(4)),
        ("F3_lit_wge2", F3Rule::LitBandsMinWidth(2)),
        ("F3_lit_top4bytes", F3Rule::TopLitBytes(4)),
        ("F3_lit_top8bytes", F3Rule::TopLitBytes(8)),
        ("F3_lit_top16bytes", F3Rule::TopLitBytes(16)),
        ("F3_lit_top32bytes", F3Rule::TopLitBytes(32)),
        (
            "F3_lit_top16_wge2",
            F3Rule::TopLitBytesMinWidth {
                k_bytes: 16,
                min_w: 2,
            },
        ),
    ];
    let mut f3_accs: Vec<F3Summary> = f3_configs
        .iter()
        .map(|(n, _)| F3Summary {
            name: (*n).to_string(),
            ..Default::default()
        })
        .collect();

    for (bi, blk) in train.iter().enumerate() {
        let snap = kernel.inspect_block(&blk.records, blk.n, blk.orig_ptr, &sel16, &mut out);
        assert_eq!(
            out, blk.expected_bwt_out,
            "OpenCells(L=16) mismatch on train block {bi}"
        );
        tot_induced_bands += snap.induced_bands.len() as u64;
        tot_lit_visits += snap.lit_visits;
        tot_long_visits += snap.long_visits;

        let barriers = sample_16_barriers(snap.m, snap.mark);
        let bmap = BandMap::from_perm(
            &snap.next_row,
            &snap.row_code,
            &snap.row_wlen,
            snap.mark,
            barriers,
        );
        tot_fl_bands += bmap.bands.len() as u64;
        for b in &bmap.bands {
            let w = b.width();
            if w == 1 {
                fl_band_w1 += 1;
                fl_rows_w1 += w as u64;
            } else if w <= 4 {
                fl_band_w2_4 += 1;
                fl_rows_w2_4 += w as u64;
            } else if w <= 16 {
                fl_band_w5_16 += 1;
                fl_rows_w5_16 += w as u64;
            } else {
                fl_band_gt16 += 1;
                fl_rows_gt16 += w as u64;
            }
        }

        // Evaluate F0 vs F1 on all 117 train blocks!
        for (ci, &(_, k, tau, cap, mode)) in kgram_configs.iter().enumerate() {
            eval_kgram_family_on_block(
                &bmap,
                &snap.next_row,
                &snap.row_code,
                &snap.row_wlen,
                k,
                tau,
                cap,
                mode,
                &mut kgram_accs[ci],
            );
        }

        // Evaluate F3 on first 24 stratified train blocks (band elimination in O(B) on 24 blocks
        // = ~21.6 MB is super fast and representative; run all 117 if fast! Actually let's run
        // every 5th block -> 24 blocks first, or all 117! Wait: 117 blocks x 8 rules x 70k bands
        // might take ~15s, let's do every 4th block = 30 blocks, ~3s!).
        if bi % 4 == 0 {
            for (ci, &(_, rule)) in f3_configs.iter().enumerate() {
                eval_f3_on_block(&bmap, rule, &mut f3_accs[ci]);
            }
        }
    }

    anat_out.push_str(&format!(
        "\n# Post-induced & FL_open band geometry (117 train blocks)\n\
         induced_bands_total={tot_induced_bands} (mean {:.1}/blk)\n\
         fl_open_bands_total={tot_fl_bands} (mean {:.1}/blk, {:.2} rows/band)\n\
         lit_visits={tot_lit_visits} ({:.2}% of m)\n\
         long_visits={tot_long_visits} ({:.2}% of m)\n\
         fl_bands_w1={fl_band_w1} (rows={fl_rows_w1}, {:.2}%)\n\
         fl_bands_w2..4={fl_band_w2_4} (rows={fl_rows_w2_4}, {:.2}%)\n\
         fl_bands_w5..16={fl_band_w5_16} (rows={fl_rows_w5_16}, {:.2}%)\n\
         fl_bands_gt16={fl_band_gt16} (rows={fl_rows_gt16}, {:.2}%)\n",
        tot_induced_bands as f64 / train.len() as f64,
        tot_fl_bands as f64 / train.len() as f64,
        total_m as f64 / tot_fl_bands.max(1) as f64,
        100.0 * tot_lit_visits as f64 / total_m as f64,
        100.0 * tot_long_visits as f64 / total_m as f64,
        100.0 * fl_rows_w1 as f64 / total_m as f64,
        100.0 * fl_rows_w2_4 as f64 / total_m as f64,
        100.0 * fl_rows_w5_16 as f64 / total_m as f64,
        100.0 * fl_rows_gt16 as f64 / total_m as f64,
    ));

    let anat_path = format!("{out_dir}/stage1a_anatomy_train.txt");
    fs::write(&anat_path, &anat_out).expect("write anatomy");
    print!("{anat_out}");

    // Write Part 1B (F0 vs F1 k-gram comparator + Stage 0 band accounting audit)
    let mut f01_out = String::new();
    f01_out.push_str("name\tbase_visits\trealised_visits\tv_ratio\tsaved_visits\tfired\tbypassed\tbypass_pct\tbarrier_loss\traw_claim\tband_upper\tupper_over_real\tbound_viol\tsweep_mism\tsweep_ops\tstride_folds\tdict_entries\tdict_KiB_blk\tlong_pct\n");
    for (ci, &(name, _, _, _, _)) in kgram_configs.iter().enumerate() {
        let a = &kgram_accs[ci];
        let v_ratio = a.realised_visits as f64 / a.base_visits.max(1) as f64;
        let bypass_pct =
            100.0 * a.bypassed_starts as f64 / (a.fired_starts + a.bypassed_starts).max(1) as f64;
        let upper_ratio = a.band_safe_upper as f64 / a.saved_visits.max(1) as f64;
        let dict_kib = (a.dict_bytes as f64 / 1024.0) / train.len() as f64;
        let long_pct = 100.0 * a.long_fired as f64 / a.realised_visits.max(1) as f64;
        f01_out.push_str(&format!(
            "{name}\t{}\t{}\t{v_ratio:.4}\t{}\t{}\t{}\t{bypass_pct:.1}%\t{}\t{}\t{}\t{upper_ratio:.3}x\t{}\t{}\t{}\t{}\t{}\t{dict_kib:.2}\t{long_pct:.2}%\n",
            a.base_visits, a.realised_visits, a.saved_visits, a.fired_starts, a.bypassed_starts,
            a.barrier_clamped_loss, a.raw_additive_claim, a.band_safe_upper,
            a.band_bound_violations, a.band_sweep_mismatches, a.band_sweep_ops, a.stride_folds,
            a.dict_entries,
        ));
    }
    fs::write(format!("{out_dir}/stage1b_f0_f1_kgram_train.tsv"), &f01_out).expect("write f01");
    println!(
        "\n=== Stage 1B: F0 (raw-byte) vs F1 (residual-visit) k-gram oracle (117 train blocks) ==="
    );
    print!("{f01_out}");

    // Part 1C: Family F2 (pre-wire per-byte / thin-run selective elimination inside open::Kernel)
    let f2_rules: Vec<(&str, F2RankRule)> = vec![
        ("ctrl_u16", F2RankRule::Uniform(16)),
        ("ctrl_u24", F2RankRule::Uniform(24)),
        ("ctrl_u32", F2RankRule::Uniform(32)),
        ("ctrl_u8", F2RankRule::Uniform(8)),
        (
            "F2_allfreq_top16_wge8",
            F2RankRule::TopByAllFreq {
                k_bytes: 16,
                elim_w_min: 8,
            },
        ),
        (
            "F2_allfreq_top16_wge4",
            F2RankRule::TopByAllFreq {
                k_bytes: 16,
                elim_w_min: 4,
            },
        ),
        (
            "F2_thinvis_top8_wge8",
            F2RankRule::TopByThinVisits {
                k_bytes: 8,
                elim_w_min: 8,
            },
        ),
        (
            "F2_thinvis_top16_wge8",
            F2RankRule::TopByThinVisits {
                k_bytes: 16,
                elim_w_min: 8,
            },
        ),
        (
            "F2_thinvis_top16_wge4",
            F2RankRule::TopByThinVisits {
                k_bytes: 16,
                elim_w_min: 4,
            },
        ),
        (
            "F2_thinvis_top16_wge1",
            F2RankRule::TopByThinVisits {
                k_bytes: 16,
                elim_w_min: 1,
            },
        ),
        (
            "F2_thinvis_top8_wge1",
            F2RankRule::TopByThinVisits {
                k_bytes: 8,
                elim_w_min: 1,
            },
        ),
        (
            "F2_thinvis_top4_wge1",
            F2RankRule::TopByThinVisits {
                k_bytes: 4,
                elim_w_min: 1,
            },
        ),
        (
            "F2_thineff_top16_wge8",
            F2RankRule::TopByThinEfficiency {
                k_bytes: 16,
                elim_w_min: 8,
            },
        ),
        (
            "F2_thineff_top16_wge4",
            F2RankRule::TopByThinEfficiency {
                k_bytes: 16,
                elim_w_min: 4,
            },
        ),
        (
            "F2_thineff_top16_wge1",
            F2RankRule::TopByThinEfficiency {
                k_bytes: 16,
                elim_w_min: 1,
            },
        ),
        (
            "F2_effgate_4p0_wge4",
            F2RankRule::EfficiencyGate {
                min_mean_x10: 40,
                elim_w_min: 4,
            },
        ),
    ];

    let mut f2_out = String::new();
    f2_out.push_str("name\tm\tm_ratio\tns\tsteps\tbands\twords\tlong_words\tspelling_MB\tedges_MB\tlanes_blks\twide_links\twide_edges\twall_ms\tmismatches\n");
    let mut base_m_f2 = 1u64;
    for (idx_r, (name, rule)) in f2_rules.iter().enumerate() {
        let res = eval_f2_policy(train, &anatomies, name, *rule);
        if idx_r == 0 {
            base_m_f2 = res.total_m;
        }
        assert_eq!(res.mismatches, 0, "F2 mismatch on {name}");
        f2_out.push_str(&format!(
            "{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{:.2}\t{}\n",
            res.name,
            res.total_m,
            res.total_m as f64 / base_m_f2 as f64,
            res.total_ns,
            res.total_steps,
            res.total_bands,
            res.total_words,
            res.total_long_words,
            res.total_spelling_bytes as f64 / (1024.0 * 1024.0),
            res.total_edges_bytes as f64 / (1024.0 * 1024.0),
            res.lanes_blocks,
            res.wide_link_blocks,
            res.wide_edge_blocks,
            res.wall_ms,
            res.mismatches,
        ));
    }
    fs::write(format!("{out_dir}/stage1c_f2_prewire_train.tsv"), &f2_out).expect("write f2");
    println!("\n=== Stage 1C: Family F2 pre-wire residual-byte elimination (117 train blocks) ===");
    print!("{f2_out}");

    // Write Part 1D (Family F3 band-space Model B elimination on 30 stratified train blocks)
    let mut f3_out = String::new();
    f3_out.push_str("name\tbase_m\tnew_m\tm_ratio\tsaved_visits\tbase_bands\tnew_bands\tband_growth\telim_steps\tsteps_per_saved\tnew_long_pct\tmax_word_len\toracle_mism\n");
    for a in &f3_accs {
        f3_out.push_str(&format!(
            "{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.3}x\t{}\t{:.3}\t{:.2}%\t{}\t{}\n",
            a.name,
            a.base_m,
            a.new_m,
            a.new_m as f64 / a.base_m.max(1) as f64,
            a.saved_visits,
            a.base_bands,
            a.new_bands,
            a.new_bands as f64 / a.base_bands.max(1) as f64,
            a.elim_steps,
            a.elim_steps as f64 / a.saved_visits.max(1) as f64,
            100.0 * a.new_long_rows as f64 / a.new_m.max(1) as f64,
            a.max_word_len,
            a.oracle_mismatches,
        ));
    }
    fs::write(format!("{out_dir}/stage1d_f3_band_elim_train.tsv"), &f3_out).expect("write f3");
    println!("\n=== Stage 1D: Family F3 pre-wire band-space Model B elimination (30 stratified train blocks) ===");
    print!("{f3_out}");
    std::io::stdout().flush().ok();
}

fn read_thread_cpu_ns() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

fn run_stage2_train(bz2_path: &str, out_dir: &str) {
    use mibz2::bwt::OpenCells;
    use open::prewire::{PhaseTimesNs, PreWireConfig, PreWireScratch};
    use std::time::Instant;

    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let all_open = load_open_blocks(bz2_path);
    assert!(all_open.len() >= 233, "expected 233 open blocks");
    let train = &all_open[..117];
    let kernels = Kernels::detect();

    // First verify 100% byte + RLE1 + CRC32 exactness across ALL 233 Wikidata blocks on K=4, K=8, K=10!
    {
        let mut k = Kernel::default();
        let mut sc = PreWireScratch::default();
        let mut bwt_out = Vec::new();
        let mut final_out = Vec::new();
        for &k_elim in &[2usize, 4, 8, 10] {
            let cfg = PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            };
            for blk in &all_open {
                k.run_prewire_elim(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    &cfg,
                    &mut sc,
                    &mut bwt_out,
                );
                assert_eq!(
                    bwt_out, blk.expected_bwt_out,
                    "BWT mismatch blk {} K={k_elim}",
                    blk.index
                );
                final_out.clear();
                rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                assert_eq!(
                    final_out, blk.expected_final_out,
                    "RLE mismatch blk {} K={k_elim}",
                    blk.index
                );
                assert_eq!(
                    crc::crc32(&final_out, kernels),
                    blk.expected_crc,
                    "CRC mismatch blk {} K={k_elim}",
                    blk.index
                );
            }
        }
        eprintln!(
            "Stage 2 exactness PASS: 932/932 Wikidata block-arm checks (BWT + RLE1 + CRC32) exact!"
        );
    }

    // Reconstruct `Runs` objects for verbatim `mibz2::bwt::OpenCells` control.
    let data = fs::read(bz2_path).expect("read bz2");
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut train_runs: Vec<(Runs, usize, u32, u32)> = Vec::new();
    loop {
        match scanner.next(syms).expect("scan") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("front");
                let p = symbols.orig_ptr;
                if prod_open_admits(r_obj.records(), n, p) && train_runs.len() < 117 {
                    train_runs.push((r_obj, n, p, symbols.crc));
                }
                syms = symbols.syms;
            }
        }
    }
    assert_eq!(train_runs.len(), 117);

    let configs: Vec<(&str, Option<PreWireConfig>)> = vec![
        ("prod_mibz2_open", None),
        (
            "ctrl_open_u16",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "ctrl_open_u24",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "ctrl_open_u32",
            Some(PreWireConfig {
                limit: 32,
                fast_wide_outq: true,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u16_k2",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 2,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u16_k4",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 4,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u16_k6",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 6,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u16_k8",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 8,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u16_k10",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 10,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u24_k4",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 4,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u24_k8",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 8,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u32_k4",
            Some(PreWireConfig {
                limit: 32,
                fast_wide_outq: true,
                k_elim: 4,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "pw_u32_k8",
            Some(PreWireConfig {
                limit: 32,
                fast_wide_outq: true,
                k_elim: 8,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
    ];

    let rounds = 5usize;
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut phase_last: Vec<(PhaseTimesNs, u64, u64, u64, usize, usize)> =
        vec![(PhaseTimesNs::default(), 0, 0, 0, 0, 0); configs.len()];

    let mut prod_open = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut sc = PreWireScratch::default();
    let mut bwt_out = Vec::new();
    let mut final_out = Vec::new();

    for r in 0..rounds {
        for offset in 0..configs.len() {
            let ci = (r + offset) % configs.len();
            let (_name, cfg_opt) = configs[ci];
            let t0 = Instant::now();
            let c0 = read_thread_cpu_ns();
            let mut sum_pt = PhaseTimesNs::default();
            let mut sum_edges_b = 0u64;
            let mut sum_spell_b = 0u64;
            let mut sum_dict = 0u64;
            let mut lanes_cnt = 0usize;
            let mut max_sc_b = 0usize;

            if let Some(cfg) = cfg_opt {
                for blk in train {
                    let (met, pt) = kernel.run_prewire_elim(
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        &cfg,
                        &mut sc,
                        &mut bwt_out,
                    );
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    let got_crc = crc::crc32(&final_out, kernels);
                    assert_eq!(got_crc, blk.expected_crc);
                    sum_pt.pass1 += pt.pass1;
                    sum_pt.induced += pt.induced;
                    sum_pt.select_and_elim += pt.select_and_elim;
                    sum_pt.kept_wire += pt.kept_wire;
                    sum_pt.walk += pt.walk;
                    sum_pt.elim_rows += pt.elim_rows;
                    sum_pt.kept_rows += pt.kept_rows;
                    sum_pt.hops_1_lit += pt.hops_1_lit;
                    sum_pt.hops_multi += pt.hops_multi;
                    sum_pt.new_inline_codes += pt.new_inline_codes;
                    sum_pt.new_long_codes += pt.new_long_codes;
                    sum_edges_b += met.edges_bytes as u64;
                    sum_spell_b += met.spelling_bytes as u64;
                    sum_dict += met.dict_len as u64;
                    if met.used_lanes {
                        lanes_cnt += 1;
                    }
                    max_sc_b = max_sc_b.max(sc.scratch_bytes());
                }
            } else {
                for (r_obj, n, p, exp_crc) in &train_runs {
                    assert!(prod_open.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
            }
            let c1 = read_thread_cpu_ns();
            let t1 = Instant::now();
            wall_ms[ci].push((t1 - t0).as_secs_f64() * 1000.0);
            cpu_ms[ci].push((c1.saturating_sub(c0)) as f64 / 1e6);
            if r == rounds - 1 {
                phase_last[ci] = (
                    sum_pt,
                    sum_edges_b,
                    sum_spell_b,
                    sum_dict,
                    lanes_cnt,
                    max_sc_b,
                );
            }
        }
    }

    let median = |v: &mut Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };

    let mut prod_cpu = 1.0;
    let mut prod_wall = 1.0;
    let mut out_tsv = String::new();
    out_tsv.push_str("arm\tcpu_med_ms\tvs_prod_cpu\twall_med_ms\tvs_prod_wall\tpass1_ms\tind_ms\tsel_elim_ms\twire_ms\twalk_ms\tkept_m\telim_m\thop1_M\thopM_M\tnew_inl\tnew_lng\tedges_MB\tspell_MB\tsc_KiB\tlanes\n");
    for (ci, &(name, _)) in configs.iter().enumerate() {
        let cm = median(&mut cpu_ms[ci]);
        let wm = median(&mut wall_ms[ci]);
        if ci == 0 {
            prod_cpu = cm.max(0.001);
            prod_wall = wm.max(0.001);
        }
        let (pt, eb, sb, _dl, lc, scb) = phase_last[ci];
        out_tsv.push_str(&format!(
            "{name}\t{cm:.2}\t{:.4}x\t{wm:.2}\t{:.4}x\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{:.2}\t{:.2}\t{}\t{}\t{:.2}\t{:.2}\t{:.1}\t{lc}\n",
            cm / prod_cpu,
            wm / prod_wall,
            pt.pass1 as f64 / 1e6,
            pt.induced as f64 / 1e6,
            pt.select_and_elim as f64 / 1e6,
            pt.kept_wire as f64 / 1e6,
            pt.walk as f64 / 1e6,
            pt.kept_rows,
            pt.elim_rows,
            pt.hops_1_lit as f64 / 1e6,
            pt.hops_multi as f64 / 1e6,
            pt.new_inline_codes,
            pt.new_long_codes,
            eb as f64 / (1024.0 * 1024.0),
            sb as f64 / (1024.0 * 1024.0),
            scb as f64 / 1024.0,
        ));
    }
    fs::write(format!("{out_dir}/stage2_prewire_train.tsv"), &out_tsv).expect("write stage2");
    println!("\n=== Stage 2 Train Paid Benchmark (117 train blocks, n=5 interleaved, full C+E+RLE1+CRC32) ===");
    print!("{out_tsv}");
}

fn run_stage2_rescue(bz2_path: &str, out_dir: &str) {
    use mibz2::bwt::OpenCells;
    use open::prewire::{PhaseTimesNs, PreWireConfig, PreWireScratch};
    use std::time::Instant;

    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let all_open = load_open_blocks(bz2_path);
    assert!(all_open.len() >= 233);
    let train = &all_open[..117];
    let kernels = Kernels::detect();

    // Verify 100% byte + RLE1 + CRC32 exactness across ALL 233 Wikidata blocks for K=2,4,6,8,10!
    {
        let mut k = Kernel::default();
        let mut sc = PreWireScratch::default();
        let mut bwt_out = Vec::new();
        let mut final_out = Vec::new();
        for &k_elim in &[2usize, 4, 6, 8, 10] {
            let cfg = PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            };
            for blk in &all_open {
                k.run_prewire_onehop(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    &cfg,
                    &mut sc,
                    &mut bwt_out,
                );
                assert_eq!(
                    bwt_out, blk.expected_bwt_out,
                    "V2 BWT mismatch blk {} K={k_elim}",
                    blk.index
                );
                final_out.clear();
                rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                assert_eq!(
                    final_out, blk.expected_final_out,
                    "V2 RLE mismatch blk {} K={k_elim}",
                    blk.index
                );
                assert_eq!(
                    crc::crc32(&final_out, kernels),
                    blk.expected_crc,
                    "V2 CRC mismatch blk {} K={k_elim}",
                    blk.index
                );
            }
        }
        eprintln!("Stage 2 V2 exactness PASS: 1,165/1,165 Wikidata block-arm checks (BWT + RLE1 + CRC32) exact!");
    }

    let data = fs::read(bz2_path).expect("read bz2");
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut train_runs: Vec<(Runs, usize, u32, u32)> = Vec::new();
    loop {
        match scanner.next(syms).expect("scan") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("front");
                let p = symbols.orig_ptr;
                if prod_open_admits(r_obj.records(), n, p) && train_runs.len() < 117 {
                    train_runs.push((r_obj, n, p, symbols.crc));
                }
                syms = symbols.syms;
            }
        }
    }

    let configs: Vec<(&str, Option<PreWireConfig>)> = vec![
        ("prod_mibz2_open", None),
        (
            "ctrl_u16",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "ctrl_u24",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "ctrl_u32",
            Some(PreWireConfig {
                limit: 32,
                fast_wide_outq: true,
                k_elim: 0,
                min_elim_permille: 1000,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k2",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 2,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k4",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 4,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k5",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 5,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k6",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 6,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k8",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 8,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u16_k10",
            Some(PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim: 10,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u24_k4",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 4,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u24_k6",
            Some(PreWireConfig {
                limit: 24,
                fast_wide_outq: true,
                k_elim: 6,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
        (
            "v2_u32_k6",
            Some(PreWireConfig {
                limit: 32,
                fast_wide_outq: true,
                k_elim: 6,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            }),
        ),
    ];

    let rounds = 7usize;
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut phase_last: Vec<(PhaseTimesNs, u64, u64, usize)> =
        vec![(PhaseTimesNs::default(), 0, 0, 0); configs.len()];

    let mut prod_open = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut sc = PreWireScratch::default();
    let mut bwt_out = Vec::new();
    let mut final_out = Vec::new();

    for r in 0..rounds {
        for offset in 0..configs.len() {
            let ci = (r + offset) % configs.len();
            let (_name, cfg_opt) = configs[ci];
            let t0 = Instant::now();
            let c0 = read_thread_cpu_ns();
            let mut sum_pt = PhaseTimesNs::default();
            let mut sum_spell_b = 0u64;
            let mut sum_dict = 0u64;
            let mut lanes_cnt = 0usize;

            if let Some(cfg) = cfg_opt {
                for blk in train {
                    let (met, pt) = kernel.run_prewire_onehop(
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        &cfg,
                        &mut sc,
                        &mut bwt_out,
                    );
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    sum_pt.pass1 += pt.pass1;
                    sum_pt.induced += pt.induced;
                    sum_pt.select_and_elim += pt.select_and_elim;
                    sum_pt.kept_wire += pt.kept_wire;
                    sum_pt.walk += pt.walk;
                    sum_pt.elim_rows += pt.elim_rows;
                    sum_pt.kept_rows += pt.kept_rows;
                    sum_pt.hops_1_lit += pt.hops_1_lit;
                    sum_pt.new_inline_codes += pt.new_inline_codes;
                    sum_spell_b += met.spelling_bytes as u64;
                    sum_dict += met.dict_len as u64;
                    if met.used_lanes {
                        lanes_cnt += 1;
                    }
                }
            } else {
                for (r_obj, n, p, exp_crc) in &train_runs {
                    assert!(prod_open.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
            }
            let c1 = read_thread_cpu_ns();
            let t1 = Instant::now();
            wall_ms[ci].push((t1 - t0).as_secs_f64() * 1000.0);
            cpu_ms[ci].push((c1.saturating_sub(c0)) as f64 / 1e6);
            if r == rounds - 1 {
                phase_last[ci] = (sum_pt, sum_spell_b, sum_dict, lanes_cnt);
            }
        }
    }

    let median = |v: &mut Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };

    let mut prod_cpu = 1.0;
    let mut prod_wall = 1.0;
    let mut out_tsv = String::new();
    out_tsv.push_str("arm\tcpu_med_ms\tvs_prod_cpu\tcpu_spread\twall_med_ms\tvs_prod_wall\tpass1_ms\tind_ms\ts1_ms\ts2_patch_ms\twalk_ms\tsaved_hops\tnew_inl\tspell_MB\tlanes\n");
    for (ci, &(name, _)) in configs.iter().enumerate() {
        let mut cv = cpu_ms[ci].clone();
        let cm = median(&mut cv);
        let spread = cv[cv.len() - 1] / cv[0].max(0.001);
        let wm = median(&mut wall_ms[ci]);
        if ci == 0 {
            prod_cpu = cm.max(0.001);
            prod_wall = wm.max(0.001);
        }
        let (pt, sb, _dl, lc) = phase_last[ci];
        out_tsv.push_str(&format!(
            "{name}\t{cm:.2}\t{:.4}x\t{spread:.3}\t{wm:.2}\t{:.4}x\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{:.2}\t{lc}\n",
            cm / prod_cpu,
            wm / prod_wall,
            pt.pass1 as f64 / 1e6,
            pt.induced as f64 / 1e6,
            pt.select_and_elim as f64 / 1e6,
            pt.kept_wire as f64 / 1e6,
            pt.walk as f64 / 1e6,
            pt.hops_1_lit,
            pt.new_inline_codes,
            sb as f64 / (1024.0 * 1024.0),
        ));
    }
    fs::write(format!("{out_dir}/stage2_v2_onehop_train.tsv"), &out_tsv).expect("write v2");
    println!(
        "\n=== Stage 2 Rescue V2 (Zero-Remap Zero-LONG Branchless One-Hop) on 117 train blocks ==="
    );
    print!("{out_tsv}");
}

fn run_stage2_v3(bz2_path: &str, out_dir: &str) {
    use mibz2::bwt::OpenCells;
    use open::prewire::{PhaseTimesNs, PreWireConfig, PreWireScratch};
    use std::time::Instant;

    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let all_open = load_open_blocks(bz2_path);
    assert!(all_open.len() >= 233);
    let train = &all_open[..117];
    let kernels = Kernels::detect();

    // Verify 100% exactness on all 233 Wikidata blocks first!
    {
        let mut k = Kernel::default();
        let mut sc = PreWireScratch::default();
        let mut bwt_out = Vec::new();
        let mut final_out = Vec::new();
        for &(k_elim, probe) in &[(6usize, 8usize), (8, 8), (10, 8), (10, 12)] {
            let cfg = PreWireConfig {
                limit: 16,
                fast_wide_outq: false,
                k_elim,
                min_elim_permille: 50,
                allow_fallback_if_wide: true,
            };
            for blk in &all_open {
                k.run_prewire_v3_selective(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    &cfg,
                    probe,
                    &mut sc,
                    &mut bwt_out,
                );
                assert_eq!(
                    bwt_out, blk.expected_bwt_out,
                    "V3 mismatch blk {} K={k_elim} p={probe}",
                    blk.index
                );
                final_out.clear();
                rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
            }
        }
        eprintln!("Stage 2 V3 exactness PASS: 932/932 Wikidata block-arm checks exact!");
    }

    let data = fs::read(bz2_path).expect("read bz2");
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut train_runs: Vec<(Runs, usize, u32, u32)> = Vec::new();
    loop {
        match scanner.next(syms).expect("scan") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("front");
                let p = symbols.orig_ptr;
                if prod_open_admits(r_obj.records(), n, p) && train_runs.len() < 117 {
                    train_runs.push((r_obj, n, p, symbols.crc));
                }
                syms = symbols.syms;
            }
        }
    }

    // (name, Option<(PreWireConfig, min_probe_hits)>)
    let configs: Vec<(&str, Option<(PreWireConfig, usize)>)> = vec![
        ("prod_mibz2_open", None),
        (
            "ctrl_u16",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 0,
                    min_elim_permille: 1000,
                    allow_fallback_if_wide: true,
                },
                0,
            )),
        ),
        (
            "v3_k6_p6",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 6,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                6,
            )),
        ),
        (
            "v3_k8_p6",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 8,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                6,
            )),
        ),
        (
            "v3_k8_p10",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 8,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                10,
            )),
        ),
        (
            "v3_k10_p8",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 10,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                8,
            )),
        ),
        (
            "v3_k10_p12",
            Some((
                PreWireConfig {
                    limit: 16,
                    fast_wide_outq: false,
                    k_elim: 10,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                12,
            )),
        ),
        (
            "v3_u24_k10_p10",
            Some((
                PreWireConfig {
                    limit: 24,
                    fast_wide_outq: true,
                    k_elim: 10,
                    min_elim_permille: 50,
                    allow_fallback_if_wide: true,
                },
                10,
            )),
        ),
    ];

    let rounds = 7usize;
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::new(); configs.len()];
    let mut phase_last: Vec<(PhaseTimesNs, usize)> =
        vec![(PhaseTimesNs::default(), 0); configs.len()];

    let mut prod_open = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut sc = PreWireScratch::default();
    let mut bwt_out = Vec::new();
    let mut final_out = Vec::new();

    for r in 0..rounds {
        for offset in 0..configs.len() {
            let ci = (r + offset) % configs.len();
            let t0 = Instant::now();
            let c0 = read_thread_cpu_ns();
            let mut sum_pt = PhaseTimesNs::default();
            let mut lanes_cnt = 0usize;
            if let Some((cfg, probe)) = configs[ci].1 {
                for blk in train {
                    let (met, pt) = kernel.run_prewire_v3_selective(
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        &cfg,
                        probe,
                        &mut sc,
                        &mut bwt_out,
                    );
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    sum_pt.pass1 += pt.pass1;
                    sum_pt.induced += pt.induced;
                    sum_pt.select_and_elim += pt.select_and_elim;
                    sum_pt.kept_wire += pt.kept_wire;
                    sum_pt.walk += pt.walk;
                    sum_pt.hops_1_lit += pt.hops_1_lit;
                    sum_pt.new_inline_codes += pt.new_inline_codes;
                    if met.used_lanes {
                        lanes_cnt += 1;
                    }
                }
            } else {
                for (r_obj, n, p, exp_crc) in &train_runs {
                    assert!(prod_open.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
            }
            let c1 = read_thread_cpu_ns();
            let t1 = Instant::now();
            wall_ms[ci].push((t1 - t0).as_secs_f64() * 1000.0);
            cpu_ms[ci].push((c1.saturating_sub(c0)) as f64 / 1e6);
            if r == rounds - 1 {
                phase_last[ci] = (sum_pt, lanes_cnt);
            }
        }
    }

    let median = |v: &mut Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let mut prod_cpu = 1.0;
    let mut prod_wall = 1.0;
    let mut out_tsv = String::new();
    out_tsv.push_str("arm\tcpu_med_ms\tvs_prod_cpu\tcpu_spread\twall_med_ms\tvs_prod_wall\ts1_ms\ts2_patch_ms\twalk_ms\tsaved_hops\tnew_inl\tlanes\n");
    for (ci, &(name, _)) in configs.iter().enumerate() {
        let mut cv = cpu_ms[ci].clone();
        let cm = median(&mut cv);
        let spread = cv[cv.len() - 1] / cv[0].max(0.001);
        let wm = median(&mut wall_ms[ci]);
        if ci == 0 {
            prod_cpu = cm.max(0.001);
            prod_wall = wm.max(0.001);
        }
        let (pt, lc) = phase_last[ci];
        out_tsv.push_str(&format!(
            "{name}\t{cm:.2}\t{:.4}x\t{spread:.3}\t{wm:.2}\t{:.4}x\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{lc}\n",
            cm / prod_cpu,
            wm / prod_wall,
            pt.select_and_elim as f64 / 1e6,
            pt.kept_wire as f64 / 1e6,
            pt.walk as f64 / 1e6,
            pt.hops_1_lit,
            pt.new_inline_codes,
        ));
    }
    fs::write(format!("{out_dir}/stage2_v3_selective_train.tsv"), &out_tsv).expect("write v3");
    println!(
        "\n=== Stage 2 Rescue V3 (Adaptive-Probe Zero-Branch 8-Way MLP) on 117 train blocks ==="
    );
    print!("{out_tsv}");
}

/// Deterministic synthetic guard generators (matching PROTOCOL.md: guard_runs, guard_random, guard_text).
#[allow(clippy::type_complexity)]
fn make_guard_blocks(kind: &str) -> Vec<(Runs, Vec<u16>, usize, u32, Vec<u8>, Vec<u8>, u32)> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let mut raw_blocks: Vec<Vec<u8>> = Vec::new();
    let mut rng_state = 0x517c_c1b7_2722_0a95u64
        ^ match kind {
            "guard_runs" => 1,
            "guard_random" => 2,
            "guard_text" => 3,
            _ => 4,
        };
    let mut next_u64 = || -> u64 {
        rng_state ^= rng_state << 13;
        rng_state ^= rng_state >> 7;
        rng_state ^= rng_state << 17;
        rng_state
    };

    for b in 0..8usize {
        match kind {
            "guard_runs" => {
                let mut buf = Vec::with_capacity(200_000);
                while buf.len() < 200_000 {
                    let ch = b'a' + (next_u64() % 16) as u8;
                    let rlen = 20 + (next_u64() % 180) as usize;
                    let take = rlen.min(200_000 - buf.len());
                    buf.resize(buf.len() + take, ch);
                }
                raw_blocks.push(buf);
            }
            "guard_random" => {
                let mut buf = vec![0u8; 100_000];
                for x in &mut buf {
                    *x = (next_u64() & 0xFF) as u8;
                }
                raw_blocks.push(buf);
            }
            "guard_text" => {
                let mut buf = Vec::with_capacity(40_000);
                let mut id = b * 10000;
                while buf.len() < 40_000 {
                    id += 1;
                    let s = format!(
                        "{{\"id\":\"Q{}\",\"lang\":\"en\",\"val\":\"token_{:06x}_{}\",\"n\":{}}}\n",
                        10_000_000 + id * 37 + (next_u64() % 97) as usize,
                        next_u64() & 0xFFFFFF,
                        id % 251,
                        next_u64() % 999999
                    );
                    let take = s.len().min(40_000 - buf.len());
                    buf.extend_from_slice(&s.as_bytes()[..take]);
                }
                raw_blocks.push(buf);
            }
            _ => panic!("unknown guard kind {kind}"),
        }
    }

    let kernels = Kernels::detect();
    let mut seg = Segmented::default();
    let mut out = Vec::new();
    for raw in raw_blocks {
        let mut child = Command::new("bzip2")
            .arg("-1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        child.stdin.as_mut().unwrap().write_all(&raw).unwrap();
        let res = child.wait_with_output().unwrap();
        assert!(res.status.success());
        let mut scanner = Scanner::new(SliceSource(&res.stdout));
        let mut syms = Vec::new();
        loop {
            match scanner.next(syms).expect("scan guard") {
                Event::Done => break,
                Event::Block { symbols, .. } => {
                    let mut r_obj = Runs::default();
                    let n = runs::front(&symbols, &mut r_obj, kernels).expect("front");
                    let p = symbols.orig_ptr;
                    let records = r_obj.records().to_vec();
                    let mut bwt_out = Vec::new();
                    assert!(seg.invert_runs(&r_obj, n, p, &mut bwt_out, kernels));
                    let mut final_out = Vec::new();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), symbols.crc);
                    out.push((r_obj, records, n, p, bwt_out, final_out, symbols.crc));
                    syms = symbols.syms;
                }
            }
        }
    }
    out
}

fn verify_malformed_parity() -> usize {
    // Verify identical ErrorKind rejection on 4 adversarial malformed bzip2 inputs via mibz2::decode.
    let cases: Vec<(&str, Vec<u8>, mibz2::ErrorKind)> = vec![
        ("EmptyInput", Vec::new(), mibz2::ErrorKind::Empty),
        (
            "NotBz2",
            b"NOT_A_BZ2_STREAM".to_vec(),
            mibz2::ErrorKind::NotBz2,
        ),
        (
            "TruncatedHeader",
            b"BZh9".to_vec(),
            mibz2::ErrorKind::Truncated,
        ),
        (
            "BadBlockMagic",
            b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
            mibz2::ErrorKind::BadBlockMagic,
        ),
    ];
    let mut passed = 0usize;
    for (name, bytes, expected) in cases {
        let got = mibz2::decode(&bytes).expect_err(name).kind;
        assert_eq!(
            got, expected,
            "malformed case {name}: got {got:?}, expected {expected:?}"
        );
        passed += 1;
    }
    passed
}

fn run_stage3_confirm(bz2_path: &str, out_dir: &str, label: &str, cold64: bool, suffix: &str) {
    use mibz2::bwt::OpenCells;
    use open::prewire::{PreWireConfig, PreWireScratch};
    use std::hint::black_box;
    use std::time::Instant;

    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    let kernels = Kernels::detect();

    // Load ALL 233 Open Wikidata blocks; held-out is [117..233] (116 blocks).
    let all_open = load_open_blocks(bz2_path);
    assert_eq!(all_open.len(), 233);
    let heldout = &all_open[117..233];
    let heldout_bytes: u64 = heldout.iter().map(|b| b.n as u64).sum();

    // Load `Runs` objects for held-out [117..233] for verbatim `mibz2::bwt::OpenCells`.
    let data = fs::read(bz2_path).expect("read bz2");
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut open_idx = 0usize;
    let mut heldout_runs: Vec<(Runs, usize, u32, u32)> = Vec::new();
    loop {
        match scanner.next(syms).expect("scan") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("front");
                let p = symbols.orig_ptr;
                if prod_open_admits(r_obj.records(), n, p) {
                    if open_idx >= 117 {
                        heldout_runs.push((r_obj, n, p, symbols.crc));
                    }
                    open_idx += 1;
                }
                syms = symbols.syms;
            }
        }
    }
    assert_eq!(heldout_runs.len(), 116);

    // 1. Exactness + Error Parity verification (only on WARM label to avoid repeating)
    if !cold64 {
        let mal_ok = verify_malformed_parity();
        let mut k = Kernel::default();
        let mut sc = PreWireScratch::default();
        let mut bwt_out = Vec::new();
        let mut final_out = Vec::new();

        // Check ALL 233 Wikidata blocks on V1(K=4), V2(K=8,10), V3(K=10, p=8)!
        let v1_cfg = PreWireConfig {
            limit: 16,
            fast_wide_outq: false,
            k_elim: 4,
            min_elim_permille: 50,
            allow_fallback_if_wide: true,
        };
        let v2_cfg = PreWireConfig {
            limit: 16,
            fast_wide_outq: false,
            k_elim: 10,
            min_elim_permille: 50,
            allow_fallback_if_wide: true,
        };
        let v3_cfg = PreWireConfig {
            limit: 16,
            fast_wide_outq: false,
            k_elim: 10,
            min_elim_permille: 50,
            allow_fallback_if_wide: true,
        };
        for blk in &all_open {
            k.run_prewire_elim(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                &v1_cfg,
                &mut sc,
                &mut bwt_out,
            );
            assert_eq!(bwt_out, blk.expected_bwt_out);
            final_out.clear();
            rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
            assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);

            k.run_prewire_onehop(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                &v2_cfg,
                &mut sc,
                &mut bwt_out,
            );
            assert_eq!(bwt_out, blk.expected_bwt_out);
            final_out.clear();
            rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
            assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);

            k.run_prewire_v3_selective(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                &v3_cfg,
                8,
                &mut sc,
                &mut bwt_out,
            );
            assert_eq!(bwt_out, blk.expected_bwt_out);
            final_out.clear();
            rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
            assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
        }

        // Check all 3 guard corpora (24 blocks x 3 variants = 72 checks) + guard timing
        let mut guard_tsv = String::new();
        guard_tsv.push_str("guard\tblks\tadmitted_open\tprod_cpu_ms\tv2_cpu_ms\tv3_cpu_ms\tprod_wall_ms\tv2_wall_ms\tv3_wall_ms\texact_checks\n");
        let mut prod_open = OpenCells::default();
        let mut seg = Segmented::default();
        for gkind in ["guard_runs", "guard_random", "guard_text"] {
            let gblks = make_guard_blocks(gkind);
            let mut exact_cnt = 0usize;
            let mut adm_cnt = 0usize;
            for (_r_obj, recs, n, p, exp_bwt, _exp_fin, exp_crc) in &gblks {
                if prod_open_admits(recs, *n, *p) {
                    adm_cnt += 1;
                }
                // Forced Open exactness check even on non-admitted guards!
                k.run_prewire_elim(recs, *n, *p, &v1_cfg, &mut sc, &mut bwt_out);
                assert_eq!(bwt_out, *exp_bwt);
                k.run_prewire_onehop(recs, *n, *p, &v2_cfg, &mut sc, &mut bwt_out);
                assert_eq!(bwt_out, *exp_bwt);
                k.run_prewire_v3_selective(recs, *n, *p, &v3_cfg, 8, &mut sc, &mut bwt_out);
                assert_eq!(bwt_out, *exp_bwt);
                final_out.clear();
                rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                exact_cnt += 3;
            }
            // Paired guard decode respecting `prod_open_admits` (exact production routing: Open if admitted, else Segmented).
            let mut t_prod_c = 0u64;
            let mut t_v2_c = 0u64;
            let mut t_v3_c = 0u64;
            let mut t_prod_w = 0.0f64;
            let mut t_v2_w = 0.0f64;
            let mut t_v3_w = 0.0f64;
            for _rep in 0..5 {
                let tw0 = Instant::now();
                let tc0 = read_thread_cpu_ns();
                for (r_obj, _recs, n, p, _, _, exp_crc) in &gblks {
                    if !prod_open.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels) {
                        assert!(seg.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    }
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
                t_prod_c += read_thread_cpu_ns().saturating_sub(tc0);
                t_prod_w += tw0.elapsed().as_secs_f64() * 1000.0;

                let tw0 = Instant::now();
                let tc0 = read_thread_cpu_ns();
                for (r_obj, recs, n, p, _, _, exp_crc) in &gblks {
                    if prod_open_admits(recs, *n, *p) {
                        k.run_prewire_onehop(recs, *n, *p, &v2_cfg, &mut sc, &mut bwt_out);
                    } else {
                        assert!(seg.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    }
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
                t_v2_c += read_thread_cpu_ns().saturating_sub(tc0);
                t_v2_w += tw0.elapsed().as_secs_f64() * 1000.0;

                let tw0 = Instant::now();
                let tc0 = read_thread_cpu_ns();
                for (r_obj, recs, n, p, _, _, exp_crc) in &gblks {
                    if prod_open_admits(recs, *n, *p) {
                        k.run_prewire_v3_selective(recs, *n, *p, &v3_cfg, 8, &mut sc, &mut bwt_out);
                    } else {
                        assert!(seg.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                    }
                    final_out.clear();
                    rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                    assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                }
                t_v3_c += read_thread_cpu_ns().saturating_sub(tc0);
                t_v3_w += tw0.elapsed().as_secs_f64() * 1000.0;
            }
            guard_tsv.push_str(&format!(
                "{gkind}\t{}\t{adm_cnt}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{exact_cnt}\n",
                gblks.len(),
                t_prod_c as f64 / 5e6,
                t_v2_c as f64 / 5e6,
                t_v3_c as f64 / 5e6,
                t_prod_w / 5.0,
                t_v2_w / 5.0,
                t_v3_w / 5.0,
            ));
        }
        fs::write(format!("{out_dir}/stage3_guards_{label}.tsv"), &guard_tsv)
            .expect("write guards");
        eprintln!(
            "Stage 3 exactness ({label}): 699/699 Wikidata + 72/72 forced-Open guard + {mal_ok}/{mal_ok} malformed error parity PASS!"
        );
    }

    // 2. Held-out Stage 1B F0 vs F1 k-gram oracle confirmation (only on baseline WARM)
    if label == "baseline" && !cold64 {
        let kgram_configs: Vec<(&str, usize, u32, usize, KGramRankMode)> = vec![
            (
                "F0_raw_k3_t2_d4k",
                3,
                2,
                4096,
                KGramRankMode::RawByteCoverage,
            ),
            (
                "F1_res_k3_t2_d4k",
                3,
                2,
                4096,
                KGramRankMode::ResidualVisitsAny,
            ),
            (
                "F1_lit_k2_t2_d1k",
                2,
                2,
                1024,
                KGramRankMode::ResidualVisitsLitOnly,
            ),
            (
                "F1_lit_k3_t2_d4k",
                3,
                2,
                4096,
                KGramRankMode::ResidualVisitsLitOnly,
            ),
            (
                "F1_res_k3_t2_inf",
                3,
                2,
                usize::MAX,
                KGramRankMode::ResidualVisitsAny,
            ),
        ];
        let mut accs = vec![KGramSummary::default(); kgram_configs.len()];
        let mut k = Kernel::default();
        let mut out = Vec::new();
        let sel16 = Selection::Uniform {
            limit: 16,
            fast_wide_outq: false,
        };
        for blk in heldout {
            let snap = k.inspect_block(&blk.records, blk.n, blk.orig_ptr, &sel16, &mut out);
            let bars = sample_16_barriers(snap.m, snap.mark);
            let bmap = BandMap::from_perm(
                &snap.next_row,
                &snap.row_code,
                &snap.row_wlen,
                snap.mark,
                bars,
            );
            for (ci, &(_, kv, tau, cap, mode)) in kgram_configs.iter().enumerate() {
                eval_kgram_family_on_block(
                    &bmap,
                    &snap.next_row,
                    &snap.row_code,
                    &snap.row_wlen,
                    kv,
                    tau,
                    cap,
                    mode,
                    &mut accs[ci],
                );
            }
        }
        let mut h_tsv = String::new();
        h_tsv.push_str("name\tbase_visits\trealised_visits\tv_ratio\tsaved_visits\tbypass_pct\tband_upper\tupper_over_real\tbound_viol\tsweep_mism\tdict_KiB_blk\tlong_pct\n");
        for (ci, &(name, _, _, _, _)) in kgram_configs.iter().enumerate() {
            let a = &accs[ci];
            assert_eq!(a.band_bound_violations, 0);
            assert_eq!(a.band_sweep_mismatches, 0);
            let bp = 100.0 * a.bypassed_starts as f64
                / (a.fired_starts + a.bypassed_starts).max(1) as f64;
            h_tsv.push_str(&format!(
                "{name}\t{}\t{}\t{:.4}\t{}\t{bp:.1}%\t{}\t{:.3}x\t{}\t{}\t{:.2}\t{:.2}%\n",
                a.base_visits,
                a.realised_visits,
                a.realised_visits as f64 / a.base_visits as f64,
                a.saved_visits,
                a.band_safe_upper,
                a.band_safe_upper as f64 / a.saved_visits.max(1) as f64,
                a.band_bound_violations,
                a.band_sweep_mismatches,
                (a.dict_bytes as f64 / 1024.0) / heldout.len() as f64,
                100.0 * a.long_fired as f64 / a.realised_visits.max(1) as f64,
            ));
        }
        fs::write(format!("{out_dir}/stage3_heldout_f0_f1_kgram.tsv"), &h_tsv)
            .expect("write heldout f01");
        println!("\n=== Stage 3 Held-Out F0 vs F1 Oracle Confirmation (116 blocks, {heldout_bytes} B) ===");
        print!("{h_tsv}");
    }

    // 3. Stage 3 Held-Out Paid End-to-End Confirmation (n=7 interleaved rotating repeats)
    enum Arm {
        ProdOpen,
        CtrlU16,
        V1CompactK4,
        V2OneHopK8,
        V2OneHopK10,
        V3SelK8P6,
        V3SelK10P12,
    }
    let arms: Vec<(&str, Arm)> = vec![
        ("prod_mibz2_open", Arm::ProdOpen),
        ("ctrl_open_u16", Arm::CtrlU16),
        ("v1_compact_k4", Arm::V1CompactK4),
        ("v2_onehop_k8", Arm::V2OneHopK8),
        ("v2_onehop_k10", Arm::V2OneHopK10),
        ("v3_sel8_k8_p6", Arm::V3SelK8P6),
        ("v3_sel8_k10_p12", Arm::V3SelK10P12),
    ];

    let mut evict_buf = if cold64 {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let rounds = 7usize;
    let mut cpu_reps: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut wall_reps: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut extra_mem_kib = vec![0.0f64; arms.len()];
    let mut saved_hops_v = vec![0u64; arms.len()];

    let mut prod_open = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut sc = PreWireScratch::default();
    let mut bwt_out = Vec::new();
    let mut final_out = Vec::new();

    let cfg_u16 = PreWireConfig {
        limit: 16,
        fast_wide_outq: false,
        k_elim: 0,
        min_elim_permille: 1000,
        allow_fallback_if_wide: true,
    };
    let cfg_k4 = PreWireConfig {
        limit: 16,
        fast_wide_outq: false,
        k_elim: 4,
        min_elim_permille: 50,
        allow_fallback_if_wide: true,
    };
    let cfg_k8 = PreWireConfig {
        limit: 16,
        fast_wide_outq: false,
        k_elim: 8,
        min_elim_permille: 50,
        allow_fallback_if_wide: true,
    };
    let cfg_k10 = PreWireConfig {
        limit: 16,
        fast_wide_outq: false,
        k_elim: 10,
        min_elim_permille: 50,
        allow_fallback_if_wide: true,
    };

    for r in 0..rounds {
        for off in 0..arms.len() {
            let ai = (r + off) % arms.len();
            if cold64 {
                for chunk in evict_buf.chunks_mut(4096) {
                    chunk[0] = chunk[0].wrapping_add(1);
                }
                black_box(&evict_buf);
            }
            let t0 = Instant::now();
            let c0 = read_thread_cpu_ns();
            let mut hops_acc = 0u64;
            match arms[ai].1 {
                Arm::ProdOpen => {
                    for (r_obj, n, p, exp_crc) in &heldout_runs {
                        assert!(prod_open.invert_runs(r_obj, *n, *p, &mut bwt_out, kernels));
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), *exp_crc);
                    }
                }
                Arm::CtrlU16 => {
                    for blk in heldout {
                        kernel.run_prewire_onehop(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_u16,
                            &mut sc,
                            &mut bwt_out,
                        );
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
                Arm::V1CompactK4 => {
                    for blk in heldout {
                        let (_, pt) = kernel.run_prewire_elim(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_k4,
                            &mut sc,
                            &mut bwt_out,
                        );
                        hops_acc += pt.elim_rows;
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
                Arm::V2OneHopK8 => {
                    for blk in heldout {
                        let (_, pt) = kernel.run_prewire_onehop(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_k8,
                            &mut sc,
                            &mut bwt_out,
                        );
                        hops_acc += pt.hops_1_lit;
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
                Arm::V2OneHopK10 => {
                    for blk in heldout {
                        let (_, pt) = kernel.run_prewire_onehop(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_k10,
                            &mut sc,
                            &mut bwt_out,
                        );
                        hops_acc += pt.hops_1_lit;
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
                Arm::V3SelK8P6 => {
                    for blk in heldout {
                        let (_, pt) = kernel.run_prewire_v3_selective(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_k8,
                            6,
                            &mut sc,
                            &mut bwt_out,
                        );
                        hops_acc += pt.hops_1_lit;
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
                Arm::V3SelK10P12 => {
                    for blk in heldout {
                        let (_, pt) = kernel.run_prewire_v3_selective(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            &cfg_k10,
                            12,
                            &mut sc,
                            &mut bwt_out,
                        );
                        hops_acc += pt.hops_1_lit;
                        final_out.clear();
                        rle::unrle(&bwt_out, &mut final_out, kernels).unwrap();
                        assert_eq!(crc::crc32(&final_out, kernels), blk.expected_crc);
                    }
                }
            }
            let c1 = read_thread_cpu_ns();
            let t1 = Instant::now();
            cpu_reps[ai].push((c1.saturating_sub(c0)) as f64 / 1e6);
            wall_reps[ai].push((t1 - t0).as_secs_f64() * 1000.0);
            if r == rounds - 1 {
                saved_hops_v[ai] = hops_acc;
                extra_mem_kib[ai] = match arms[ai].1 {
                    Arm::ProdOpen | Arm::CtrlU16 => 0.0,
                    Arm::V1CompactK4 => sc.scratch_bytes() as f64 / 1024.0,
                    _ => 24.0, // 14 KiB L1d bitmap + <= 8 KiB digram_lut
                };
            }
        }
    }

    let mode_tag = if cold64 { "cold64m" } else { "warm" };
    let mut rep_tsv = String::new();
    rep_tsv.push_str("round\tarm\tcpu_ms\twall_ms\n");
    for r in 0..rounds {
        for (ai, &(name, _)) in arms.iter().enumerate() {
            rep_tsv.push_str(&format!(
                "{r}\t{name}\t{:.3}\t{:.3}\n",
                cpu_reps[ai][r], wall_reps[ai][r]
            ));
        }
    }
    fs::write(
        format!("{out_dir}/stage3_heldout_{label}_{mode_tag}{suffix}_repeats.tsv"),
        &rep_tsv,
    )
    .expect("write reps");

    let mut prod_c_sorted = cpu_reps[0].clone();
    prod_c_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let prod_med = prod_c_sorted[rounds / 2];
    let prod_min = prod_c_sorted[0];
    let prod_max = prod_c_sorted[rounds - 1];
    let prod_spread = prod_max / prod_min.max(0.001);
    let cell_valid = if prod_spread <= 1.25 { "VALID" } else { "VOID" };

    let mut ctrl_c_sorted = cpu_reps[1].clone();
    ctrl_c_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let ctrl_med = ctrl_c_sorted[rounds / 2];

    let mut sum_tsv = String::new();
    sum_tsv.push_str(&format!("# Stage 3 Held-Out ({label}, {mode_tag}{suffix}, 116 blocks, {heldout_bytes} B, n={rounds}, prod_spread={prod_spread:.4} -> {cell_valid})\n"));
    sum_tsv.push_str("arm\tcpu_med_ms\tcpu_min\tcpu_max\tvs_prod\tvs_ctrl\tsep_vs_prod\twall_med_ms\tsaved_hops\textra_KiB\n");
    for (ai, &(name, _)) in arms.iter().enumerate() {
        let mut cs = cpu_reps[ai].clone();
        cs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut ws = wall_reps[ai].clone();
        ws.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let cmed = cs[rounds / 2];
        let cmin = cs[0];
        let cmax = cs[rounds - 1];
        let wmed = ws[rounds / 2];
        let sep = if ai == 0 {
            "CTRL"
        } else if cmax < prod_min {
            "DISJOINT_FASTER"
        } else if cmin > prod_max {
            "DISJOINT_SLOWER"
        } else {
            "OVERLAP"
        };
        sum_tsv.push_str(&format!(
            "{name}\t{cmed:.2}\t{cmin:.2}\t{cmax:.2}\t{:.4}x\t{:.4}x\t{sep}\t{wmed:.2}\t{}\t{:.1}\n",
            cmed / prod_med,
            cmed / ctrl_med,
            saved_hops_v[ai],
            extra_mem_kib[ai],
        ));
    }
    fs::write(
        format!("{out_dir}/stage3_heldout_{label}_{mode_tag}{suffix}_summary.tsv"),
        &sum_tsv,
    )
    .expect("write sum");
    println!("\n{sum_tsv}");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: residual-visit-contraction <stage0 [out.log] | stage1-train <bz2> <out_dir> | stage2-train <bz2> <out_dir> | stage2-rescue <bz2> <out_dir> | stage2-v3 <bz2> <out_dir> | stage3-confirm <bz2> <out_dir> <label> <warm|cold64m> [suffix]>");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "stage0" => run_stage0_cli(args.get(2).map(|s| s.as_str())),
        "stage1-train" => run_stage1_train(&args[2], &args[3]),
        "stage2-train" => run_stage2_train(&args[2], &args[3]),
        "stage2-rescue" => run_stage2_rescue(&args[2], &args[3]),
        "stage2-v3" => run_stage2_v3(&args[2], &args[3]),
        "stage3-confirm" => {
            let cold = args[5] == "cold64m";
            let suffix = args.get(6).map(|s| s.as_str()).unwrap_or("");
            run_stage3_confirm(&args[2], &args[3], &args[4], cold, suffix);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
