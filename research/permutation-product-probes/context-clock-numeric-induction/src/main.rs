#![forbid(unsafe_code)]

use context_clock_numeric_induction::{
    build_synthetic_debruijn_numeric_witness, build_synthetic_pisano60_witness,
    build_synthetic_timestamp_witness, run_exp1_grammar, run_exp2_chart, run_exp2_induction,
    BlockOracle, ChartFitResult, Exp1GrammarStats, GrammarId, InductionResult, NumericDomain,
    EXP1_KS,
};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXP2_KS: [usize; 3] = [2, 3, 4];
const EXP2_QS: [usize; 4] = [1, 2, 4, 8];

struct RawBlock {
    block_idx: usize,
    open_idx: usize,
    l_col: Vec<u8>,
    orig_ptr: u32,
}

fn count_127_records(l: &[u8]) -> usize {
    let mut recs = 0usize;
    let mut i = 0usize;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        let len = j - i;
        recs += len.div_ceil(127);
        i = j;
    }
    recs
}

fn load_open_admitted_blocks(path: &Path) -> (usize, Vec<RawBlock>) {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut prod_open = OpenCells::default();

    let mut total_blocks = 0usize;
    let mut open_blocks = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        let mut r_buf = Runs::default();
        let n = runs::front(&blk, &mut r_buf, kernels).expect("runs::front");
        let n2 = mibz2::mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        assert_eq!(n, n2);
        let rec_len = count_127_records(&l_buf);
        let admitted = rec_len * 64 >= n && rec_len * 100 < n * 21 && n <= 900_000;

        if admitted {
            // Verify production OpenCells + RLE1 + CRC on load.
            let mut expected_bwt = Vec::with_capacity(n + 64);
            assert!(
                prod_open.invert_runs(&r_buf, n, blk.orig_ptr, &mut expected_bwt, kernels),
                "prod OpenCells invert_runs failed on block {total_blocks}"
            );
            let mut expected_final = Vec::with_capacity(n + 64);
            mibz2::rle::unrle(&expected_bwt, &mut expected_final, kernels).expect("unrle");
            let crc = mibz2::crc::crc32(&expected_final, kernels);
            assert_eq!(crc, blk.crc, "stored CRC mismatch on block {total_blocks}");

            let open_idx = open_blocks.len();
            open_blocks.push(RawBlock {
                block_idx: total_blocks,
                open_idx,
                l_col: l_buf.clone(),
                orig_ptr: blk.orig_ptr,
            });
        }
        total_blocks += 1;
        syms = blk.syms;
    }

    (total_blocks, open_blocks)
}

fn run_stage0() {
    println!("=== Stage 0: Positive Synthetic Witnesses & Exactness Verification ===");

    // 1. Positive Timestamp Witness
    let ts_blk = build_synthetic_timestamp_witness();
    let ts_st = run_exp1_grammar(&ts_blk, GrammarId::F1IsoTsFull);
    println!(
        "[WITNESS 1: synthetic_iso_ts] n={} E_Open={} E_Open_nonrep={} occs={} field_B={} net_open_nonrep={} split_adj={} F4_cert_rows={} ({:.1}%) F4_cert_open_nonrep={} ({:.1}%)",
        ts_blk.n,
        ts_blk.open_visits_marked,
        ts_blk.open_visits_nonrep,
        ts_st.occurrences,
        ts_st.field_bytes,
        ts_st.net_open_nonrep,
        ts_st.split_adj_net_nonrep,
        ts_st.phase_cert[2].fk_cert_rows,
        100.0 * ts_st.phase_cert[2].fk_cert_rows as f64 / ts_st.field_bytes as f64,
        ts_st.phase_cert[2].fk_cert_open_nonrep,
        100.0 * ts_st.phase_cert[2].fk_cert_open_nonrep as f64 / ts_blk.open_visits_nonrep.max(1) as f64,
    );

    // 2. Positive de Bruijn B(10, 2) Complete Numeric Rank-Chart Witness
    let db_blk = build_synthetic_debruijn_numeric_witness();
    let db_fits = run_exp2_chart(&db_blk, 2, NumericDomain::All, &[1]);
    let db_q1 = &db_fits[0];
    let db_ind = run_exp2_induction(&db_blk, 2, false, false);
    println!(
        "[WITNESS 2: debruijn_B10_2] n={} present={}/{} intervening={} eps_domain={:.4} eps_grid={:.4} fl_exit={} ind_exact={} ind_hitB={} ind_exit={}",
        db_blk.n,
        db_q1.present_values,
        db_q1.total_values,
        db_q1.intervening_non_domain,
        db_q1.eps_domain,
        db_q1.eps_grid,
        db_q1.fl_exit_rows,
        db_ind.exact_reconstruct_ok,
        db_ind.hit_b_excursions,
        db_ind.exit_outside_excursions,
    );

    // 3. Positive Pisano Affine Mod-10 Feedback Witness
    let pis_blk = build_synthetic_pisano60_witness();
    let pis_fits = run_exp2_chart(&pis_blk, 2, NumericDomain::All, &[1]);
    let pis_q1 = &pis_fits[0];
    let pis_ind = run_exp2_induction(&pis_blk, 2, false, false);
    println!(
        "[WITNESS 3: pisano_affine_mod10] n={} present={}/{} fl_stay={} fl_exit={} lin2_acc={}/{} ({:.1}%) ind_exact={} ind_hitB={} ind_exit={}",
        pis_blk.n,
        pis_q1.present_values,
        pis_q1.total_values,
        pis_q1.fl_stay_rows,
        pis_q1.fl_exit_rows,
        pis_q1.lin2_exact,
        pis_q1.affine_eligible,
        100.0 * pis_q1.lin2_exact as f64 / pis_q1.affine_eligible.max(1) as f64,
        pis_ind.exact_reconstruct_ok,
        pis_ind.hit_b_excursions,
        pis_ind.exit_outside_excursions,
    );

    // 4. Exhaustive small binary (n=1..=8) exactness check for first-return induction
    let mut checked = 0usize;
    for n in 2..=8usize {
        for mask in 0..(1u32 << n) {
            let mut l_col = Vec::with_capacity(n);
            for bit in 0..n {
                l_col.push(if (mask >> bit) & 1 == 1 { b'1' } else { b'0' });
            }
            for op in 0..n as u32 {
                let blk = BlockOracle::from_l_col(l_col.clone(), op);
                let ind = run_exp2_induction(&blk, 2, false, false);
                assert!(ind.exact_reconstruct_ok);
                checked += 1;
            }
        }
    }
    println!("[EXHAUSTIVE BINARY n=2..=8] {checked}/{checked} columns exact PASS");
    println!("STAGE0: ALL PASS");
}

#[derive(Default)]
struct AggChart {
    blocks: usize,
    present_sum: u64,
    total_vals_sum: u64,
    domain_rows_sum: u64,
    span_rows_sum: u64,
    intervening_sum: u64,
    exact_q_vals_sum: u64,
    max_conforming_sum: u64,
    eps_domain_sum: f64,
    eps_grid_sum: f64,
    eps_span_sum: f64,
    cv_mult_sum: f64,
    mean_mult_sum: f64,
    median_mult_sum: u64,
    max_mult_max: usize,
    fl_stay_sum: u64,
    fl_exit_sum: u64,
    affine_elig_sum: u64,
    affine_exact_sum: u64,
    lin2_exact_sum: u64,
    lane_det_sum: u64,
    chart_pass_blocks: usize,
}

impl AggChart {
    fn push(&mut self, r: &ChartFitResult) {
        self.blocks += 1;
        self.present_sum += r.present_values as u64;
        self.total_vals_sum += r.total_values as u64;
        self.domain_rows_sum += r.domain_rows as u64;
        self.span_rows_sum += r.span_rows as u64;
        self.intervening_sum += r.intervening_non_domain as u64;
        self.exact_q_vals_sum += r.exact_q_values as u64;
        self.max_conforming_sum += r.max_conforming as u64;
        self.eps_domain_sum += r.eps_domain;
        self.eps_grid_sum += r.eps_grid;
        self.eps_span_sum += r.eps_span;
        self.cv_mult_sum += r.cv_mult;
        self.mean_mult_sum += r.mean_mult;
        self.median_mult_sum += r.median_mult as u64;
        if r.max_mult > self.max_mult_max {
            self.max_mult_max = r.max_mult;
        }
        self.fl_stay_sum += r.fl_stay_rows as u64;
        self.fl_exit_sum += r.fl_exit_rows as u64;
        self.affine_elig_sum += r.affine_eligible as u64;
        self.affine_exact_sum += r.affine_exact as u64;
        self.lin2_exact_sum += r.lin2_exact as u64;
        self.lane_det_sum += r.lane_det_exact as u64;
        let val_cov = r.present_values as f64 / r.total_values as f64;
        if r.eps_domain <= 0.05 && val_cov >= 0.90 {
            self.chart_pass_blocks += 1;
        }
    }
}

fn run_split(split_name: &str, wiki_path: &Path, out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("create out_dir");
    let (total_blocks, open_all) = load_open_admitted_blocks(wiki_path);
    assert_eq!(total_blocks, 431, "Expected 431 Wikidata blocks");
    assert_eq!(open_all.len(), 233, "Expected 233 Open-admitted blocks");

    let slice: &[RawBlock] = match split_name {
        "train" => &open_all[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &open_all[TRAIN_SPLIT_BLOCKS..],
        _ => panic!("unknown split {split_name}"),
    };

    let mut total_bytes = 0u64;
    let mut total_open_raw = 0u64;
    let mut total_open_nonrep = 0u64;
    let mut total_periodic_bytes = 0u64;
    let mut total_affine_rep_open = 0u64;
    let mut multicycle_blocks = 0usize;

    let mut exp1_agg: Vec<Exp1GrammarStats> = (0..GrammarId::ALL.len())
        .map(|_| Exp1GrammarStats::new())
        .collect();

    // Exp2 chart aggregates: [k_idx][dom_idx][q_idx]
    let mut chart_agg: Vec<Vec<Vec<AggChart>>> = (0..EXP2_KS.len())
        .map(|_| {
            (0..NumericDomain::ALL.len())
                .map(|_| (0..EXP2_QS.len()).map(|_| AggChart::default()).collect())
                .collect()
        })
        .collect();

    // Exp2 induction aggregates: (k_idx, interior_only, end_zero) -> 3 * 2 * 2 = 12 configs.
    let mut ind_configs: Vec<(usize, bool, bool, InductionResult)> = Vec::new();
    for &k in &EXP2_KS {
        for &interior_only in &[false, true] {
            for &end_zero in &[false, true] {
                ind_configs.push((
                    k,
                    interior_only,
                    end_zero,
                    InductionResult {
                        k,
                        interior_only,
                        subsection: if end_zero { "B_end0" } else { "B_00" },
                        exact_reconstruct_ok: true,
                        ..Default::default()
                    },
                ));
            }
        }
    }

    let mut blk_tsv = BufWriter::new(
        File::create(out_dir.join(format!("{split_name}_blocks.tsv"))).expect("create blocks.tsv"),
    );
    writeln!(
        blk_tsv,
        "open_idx\tblock_idx\tn\tnum_cycles\topen_raw\topen_nonrep\tperiodic_bytes\taffine_rep_open\tF1_occs\tF1_net_nonrep\tF3_occs\tF3_net_nonrep\tF4_occs\tF4_net_nonrep\tF5_occs\tF5_net_nonrep"
    )
    .unwrap();

    for raw_blk in slice {
        let blk = BlockOracle::from_l_col(raw_blk.l_col.clone(), raw_blk.orig_ptr);
        total_bytes += blk.n as u64;
        total_open_raw += blk.open_visits_marked as u64;
        total_open_nonrep += blk.open_visits_nonrep as u64;
        let per_b = blk.is_periodic_pos.iter().filter(|&&x| x).count() as u64;
        let aff_o = blk.open_edge_is_repeat.iter().filter(|&&x| x).count() as u64;
        total_periodic_bytes += per_b;
        total_affine_rep_open += aff_o;
        if blk.num_cycles != 1 {
            multicycle_blocks += 1;
        }

        // Experiment 1: all 6 frozen grammars.
        let mut per_blk_exp1 = Vec::with_capacity(GrammarId::ALL.len());
        for (g_idx, &g) in GrammarId::ALL.iter().enumerate() {
            let st = run_exp1_grammar(&blk, g);
            exp1_agg[g_idx].add_assign(&st);
            per_blk_exp1.push(st);
        }

        writeln!(
            blk_tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            raw_blk.open_idx,
            raw_blk.block_idx,
            blk.n,
            blk.num_cycles,
            blk.open_visits_marked,
            blk.open_visits_nonrep,
            per_b,
            aff_o,
            per_blk_exp1[0].occurrences,
            per_blk_exp1[0].net_open_nonrep,
            per_blk_exp1[2].occurrences,
            per_blk_exp1[2].net_open_nonrep,
            per_blk_exp1[3].occurrences,
            per_blk_exp1[3].net_open_nonrep,
            per_blk_exp1[4].occurrences,
            per_blk_exp1[4].net_open_nonrep,
        )
        .unwrap();

        // Experiment 2a: numeric rank-chart & FL affine mod-10 feedback.
        for (k_idx, &k) in EXP2_KS.iter().enumerate() {
            for (d_idx, &dom) in NumericDomain::ALL.iter().enumerate() {
                let fits = run_exp2_chart(&blk, k, dom, &EXP2_QS);
                for (q_idx, r) in fits.iter().enumerate() {
                    chart_agg[k_idx][d_idx][q_idx].push(r);
                }
            }
        }

        // Experiment 2b: actual exact first-return induction (12 frozen configs).
        for (k, interior_only, end_zero, agg) in &mut ind_configs {
            let res = run_exp2_induction(&blk, *k, *interior_only, *end_zero);
            agg.add_assign(&res);
        }
    }
    blk_tsv.flush().unwrap();

    if split_name == "heldout" {
        assert_eq!(slice.len(), 116);
        assert_eq!(
            total_bytes, 104_398_845,
            "Held-out byte count must match frozen split 104,398,845 B"
        );
    }

    println!("==================================================================");
    println!(
        "SPLIT: {} ({} blocks, {} bytes, multicycle={})",
        split_name,
        slice.len(),
        total_bytes,
        multicycle_blocks
    );
    println!(
        "BASELINE OpenCells (L=16): E_Open_raw={} ({:.2} B/vis), E_Open_nonrep={} ({:.2}% of raw; periodic_B={:.2}%, affine_rep_open={:.2}%)",
        total_open_raw,
        total_bytes as f64 / total_open_raw as f64,
        total_open_nonrep,
        100.0 * total_open_nonrep as f64 / total_open_raw as f64,
        100.0 * total_periodic_bytes as f64 / total_bytes as f64,
        100.0 * total_affine_rep_open as f64 / total_open_raw as f64,
    );

    // Write Exp1 summary TSV
    let mut e1_tsv = BufWriter::new(
        File::create(out_dir.join(format!("{split_name}_exp1_summary.tsv"))).unwrap(),
    );
    writeln!(
        e1_tsv,
        "grammar\toccs\tnear_miss\tfield_bytes\tfield_bytes_pct\tfield_open_raw\tfield_open_nonrep\tnet_open_raw\tnet_open_nonrep\tnet_nonrep_pct_open\tentry_splits\texit_splits\tsplit_adj_net_nonrep\tsplit_adj_pct_open\tm1_total_bands\tm1_distinct_words\tm1_multi_bands\tm1_multi_occs\tm1_multi_net_nonrep\tm1_multi_net_pct_open\tm1_multi_split_adj_nonrep\tm1_rel_multi_bands\tm1_rel_multi_net_nonrep\tm2_raw_affine_pieces\tm2_open_affine_pieces\tcoord_adapt_breaks"
    )
    .unwrap();

    println!("\n--- Experiment 1: Context-Readable Clocks & Exact Transport/Emission ---");
    for (g_idx, &g) in GrammarId::ALL.iter().enumerate() {
        let s = &exp1_agg[g_idx];
        let fb_pct = 100.0 * s.field_bytes as f64 / total_bytes as f64;
        let net_pct = 100.0 * s.net_open_nonrep as f64 / total_open_raw as f64;
        let sa_pct = 100.0 * s.split_adj_net_nonrep as f64 / total_open_raw as f64;
        let m1_pct = 100.0 * s.m1_multi_net_nonrep as f64 / total_open_raw as f64;
        let m1_sa_pct = 100.0 * s.m1_multi_split_adj_nonrep as f64 / total_open_raw as f64;
        let rec_per_edge = if s.net_open_nonrep > 0 {
            s.m1_total_bands as f64 / s.net_open_nonrep as f64
        } else {
            f64::INFINITY
        };
        let multi_rec_per_edge = if s.m1_multi_net_nonrep > 0 {
            s.m1_multi_bands as f64 / s.m1_multi_net_nonrep as f64
        } else {
            f64::INFINITY
        };

        writeln!(
            e1_tsv,
            "{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}",
            g.name(),
            s.occurrences,
            s.near_miss_exits,
            s.field_bytes,
            fb_pct,
            s.field_open_raw,
            s.field_open_nonrep,
            s.net_open_raw,
            s.net_open_nonrep,
            net_pct,
            s.entry_open_splits,
            s.exit_open_splits,
            s.split_adj_net_nonrep,
            sa_pct,
            s.m1_total_bands,
            s.m1_distinct_words,
            s.m1_multi_bands,
            s.m1_multi_occs,
            s.m1_multi_net_nonrep,
            m1_pct,
            s.m1_multi_split_adj_nonrep,
            s.m1_rel_multi_bands,
            s.m1_rel_multi_net_nonrep,
            s.m2_raw_affine_pieces,
            s.m2_open_affine_pieces,
            s.coord_adapt_breaks,
        )
        .unwrap();

        println!(
            "{:<22} occs={:<8} field_B={:5.2}% open_nr={:<8} oracle_net_nr={:<8} ({:5.2}%) split_adj={:<8} ({:5.2}%) | M1_bands={:<8} M1_multi_net={:<7} ({:5.2}%, sa={:5.2}%) rec/edge={:.2} (multi={:.2}) | M2_raw_pcs={:<8} breaks={}",
            g.name(),
            s.occurrences,
            fb_pct,
            s.field_open_nonrep,
            s.net_open_nonrep,
            net_pct,
            s.split_adj_net_nonrep,
            sa_pct,
            s.m1_total_bands,
            s.m1_multi_net_nonrep,
            m1_pct,
            m1_sa_pct,
            rec_per_edge,
            multi_rec_per_edge,
            s.m2_raw_affine_pieces,
            s.coord_adapt_breaks,
        );
    }
    e1_tsv.flush().unwrap();

    // Write Exp1 Phase Certification TSV
    let mut e1_ph = BufWriter::new(
        File::create(out_dir.join(format!("{split_name}_exp1_phase_cert.tsv"))).unwrap(),
    );
    writeln!(
        e1_ph,
        "grammar\tk\tfk_cert_intervals\tfk_cert_rows\tfk_cert_pct_field\tfk_cert_open_raw\tfk_cert_open_nonrep\tfk_cert_open_nr_pct\tlfk_cert_sigs\tlfk_cert_rows\tlfk_cert_pct_field\tlfk_cert_open_raw\tlfk_cert_open_nonrep\tlfk_cert_open_nr_pct"
    )
    .unwrap();

    println!("\n--- Experiment 1 Phase Certification (Clock-Only vs Executable Separation) ---");
    for (g_idx, &g) in GrammarId::ALL.iter().enumerate() {
        let s = &exp1_agg[g_idx];
        for k_idx in 0..EXP1_KS.len() {
            let pc = s.phase_cert[k_idx];
            let fk_pf = 100.0 * pc.fk_cert_rows as f64 / s.field_bytes.max(1) as f64;
            let fk_po = 100.0 * pc.fk_cert_open_nonrep as f64 / total_open_raw as f64;
            let lfk_pf = 100.0 * pc.lfk_cert_rows as f64 / s.field_bytes.max(1) as f64;
            let lfk_po = 100.0 * pc.lfk_cert_open_nonrep as f64 / total_open_raw as f64;
            writeln!(
                e1_ph,
                "{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}",
                g.name(),
                pc.k,
                pc.fk_cert_intervals,
                pc.fk_cert_rows,
                fk_pf,
                pc.fk_cert_open_raw,
                pc.fk_cert_open_nonrep,
                fk_po,
                pc.lfk_cert_sigs,
                pc.lfk_cert_rows,
                lfk_pf,
                pc.lfk_cert_open_raw,
                pc.lfk_cert_open_nonrep,
                lfk_po,
            )
            .unwrap();
            if pc.k == 4 || pc.k == 8 {
                println!(
                    "{:<22} K={} | F_K: ints={:<7} field={:5.1}% open_nr={:5.2}% | (L,F_K): sigs={:<8} field={:5.1}% open_nr={:5.2}%",
                    g.name(),
                    pc.k,
                    pc.fk_cert_intervals,
                    fk_pf,
                    fk_po,
                    pc.lfk_cert_sigs,
                    lfk_pf,
                    lfk_po,
                );
            }
        }
    }
    e1_ph.flush().unwrap();

    // Write Exp2 Chart Summary TSV
    let mut e2_ch =
        BufWriter::new(File::create(out_dir.join(format!("{split_name}_exp2_chart.tsv"))).unwrap());
    writeln!(
        e2_ch,
        "k\tdomain\tq\tblocks\tval_cov_pct\tdom_rows_tot\tintervening_tot\tmean_mult\tcv_mult\texact_q_pct\tmean_eps_dom\tmean_eps_grid\tmean_eps_span\tchart_pass_blks\tfl_stay_pct\taffine_acc_pct\tlin2_acc_pct\tlane_det_pct"
    )
    .unwrap();

    println!(
        "\n--- Experiment 2a: Numeric Rank-Chart (i = b + qv + l) & Mod-10 Affine Feedback ---"
    );
    for (k_idx, &k) in EXP2_KS.iter().enumerate() {
        for (d_idx, &dom) in NumericDomain::ALL.iter().enumerate() {
            for (q_idx, &q) in EXP2_QS.iter().enumerate() {
                let a = &chart_agg[k_idx][d_idx][q_idx];
                let blks = a.blocks.max(1) as f64;
                let val_cov = 100.0 * a.present_sum as f64 / a.total_vals_sum.max(1) as f64;
                let ex_q_pct = 100.0 * a.exact_q_vals_sum as f64 / a.total_vals_sum.max(1) as f64;
                let eps_dom = a.eps_domain_sum / blks;
                let eps_grid = a.eps_grid_sum / blks;
                let eps_span = a.eps_span_sum / blks;
                let cv = a.cv_mult_sum / blks;
                let mm = a.mean_mult_sum / blks;
                let fl_tot = (a.fl_stay_sum + a.fl_exit_sum).max(1) as f64;
                let stay_pct = 100.0 * a.fl_stay_sum as f64 / fl_tot;
                let aff_pct = 100.0 * a.affine_exact_sum as f64 / a.affine_elig_sum.max(1) as f64;
                let lin2_pct = 100.0 * a.lin2_exact_sum as f64 / a.affine_elig_sum.max(1) as f64;
                let lane_pct = 100.0 * a.lane_det_sum as f64 / a.affine_elig_sum.max(1) as f64;

                writeln!(
                    e2_ch,
                    "{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{:.2}\t{:.3}\t{:.3}\t{:.5}\t{:.5}\t{:.5}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
                    k,
                    dom.name(),
                    q,
                    a.blocks,
                    val_cov,
                    a.domain_rows_sum,
                    a.intervening_sum,
                    mm,
                    cv,
                    ex_q_pct,
                    eps_dom,
                    eps_grid,
                    eps_span,
                    a.chart_pass_blocks,
                    stay_pct,
                    aff_pct,
                    lin2_pct,
                    lane_pct,
                )
                .unwrap();

                if q == 1 || q == 4 {
                    println!(
                        "k={} {:<10} q={} | cov={:5.1}% mult={:6.1} (cv={:4.2}) eps_dom={:.4} eps_span={:.4} pass={}/{} | stay={:5.1}% aff10={:5.1}% lin2={:5.1}% lane_det={:5.1}%",
                        k,
                        dom.name(),
                        q,
                        val_cov,
                        mm,
                        cv,
                        eps_dom,
                        eps_span,
                        a.chart_pass_blocks,
                        a.blocks,
                        stay_pct,
                        aff_pct,
                        lin2_pct,
                        lane_pct,
                    );
                }
            }
        }
    }
    e2_ch.flush().unwrap();

    // Write Exp2 Induction Summary TSV
    let mut e2_ind = BufWriter::new(
        File::create(out_dir.join(format!("{split_name}_exp2_induction.tsv"))).unwrap(),
    );
    writeln!(
        e2_ind,
        "k\tdomain\tsubsection\texact_ok\tu_size\tb_size\tnontrivial_exc\thit_b\texit_out\texit_rate_pct\texc_bytes\topen_raw_in_exc\topen_nr_in_exc\tnet_open_raw\tnet_open_nr\tnet_nr_pct_open\topen_splits\tsplit_adj_net_nr\tsplit_adj_pct_open\tdistinct_words\ttotal_bands\tmulti_bands\tmulti_band_net_nr\tmulti_band_pct_open"
    )
    .unwrap();

    println!("\n--- Experiment 2b: Real First-Return Induction on Numeric Contexts (§7.2) ---");
    for (k, interior_only, _end_zero, agg) in &ind_configs {
        assert!(
            agg.exact_reconstruct_ok,
            "Induction exactness MUST hold on all blocks"
        );
        let dom_str = if *interior_only {
            "D_interior"
        } else {
            "D_all"
        };
        let exit_rate =
            100.0 * agg.exit_outside_excursions as f64 / agg.nontrivial_excursions.max(1) as f64;
        let net_pct = 100.0 * agg.net_open_nonrep as f64 / total_open_raw as f64;
        let sa_pct = 100.0 * agg.split_adj_net_nonrep as f64 / total_open_raw as f64;
        let mb_pct = 100.0 * agg.multi_band_net_nonrep as f64 / total_open_raw as f64;

        writeln!(
            e2_ind,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{:.4}",
            k,
            dom_str,
            agg.subsection,
            agg.exact_reconstruct_ok,
            agg.u_size,
            agg.b_size,
            agg.nontrivial_excursions,
            agg.hit_b_excursions,
            agg.exit_outside_excursions,
            exit_rate,
            agg.excursion_bytes,
            agg.open_rows_in_excursions_raw,
            agg.open_rows_in_excursions_nonrep,
            agg.net_open_raw,
            agg.net_open_nonrep,
            net_pct,
            agg.open_splits,
            agg.split_adj_net_nonrep,
            sa_pct,
            agg.distinct_words,
            agg.total_bands,
            agg.multi_bands,
            agg.multi_band_net_nonrep,
            mb_pct,
        )
        .unwrap();

        println!(
            "k={} {:<10} {:<6} | exact={} exc={:<8} exit={:5.1}% net_nr={:<8} ({:5.2}%) sa={:5.2}% | bands={:<8} words={:<8} multi_net={:5.2}%",
            k,
            dom_str,
            agg.subsection,
            agg.exact_reconstruct_ok,
            agg.nontrivial_excursions,
            exit_rate,
            agg.net_open_nonrep,
            net_pct,
            sa_pct,
            agg.total_bands,
            agg.distinct_words,
            mb_pct,
        );
    }
    e2_ind.flush().unwrap();
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: {} <stage0|train|heldout> [wikidata.bz2] [out_dir]",
            args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "stage0" => run_stage0(),
        "train" | "heldout" => {
            if args.len() < 4 {
                eprintln!("Usage: {} {} <wikidata.bz2> <out_dir>", args[0], args[1]);
                std::process::exit(2);
            }
            run_split(&args[1], Path::new(&args[2]), Path::new(&args[3]));
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
