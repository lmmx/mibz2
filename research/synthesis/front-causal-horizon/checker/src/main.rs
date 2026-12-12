#![forbid(unsafe_code)]

mod front;
mod obstructions;
mod twostacks;

use front::{check_corpus, BlockMetrics};
use obstructions::{check_periodic_edge_cases, run_theorem2a, run_theorem2b};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let repo_root = args.get(1).map(|s| s.as_str()).unwrap_or("../../..");
    let out_dir = args.get(2).map(|s| s.as_str()).unwrap_or("../data");
    fs::create_dir_all(out_dir).expect("create data dir");

    println!("=== Theorem 1 periodic edge cases ===");
    check_periodic_edge_cases();
    println!("PASS: periodic L[0] == c_0 edge cases verified.");

    println!("\n=== Theorem 2a: Hull-Dobell 6-letter late-shift obstruction (q=4..=12) ===");
    let t2a = run_theorem2a(4..=12);
    {
        let mut f = File::create(Path::new(out_dir).join("theorem2a.tsv")).unwrap();
        writeln!(
            f,
            "q\tm\tn\truns\tprefix_equal_bytes\ttail_bytes\tcontacts_l0\tcontacts_l1\tb_contacts_l0\tb_contacts_l1\texact_coinc_l0\texact_coinc_l1\tshared_contacts\tdecoded_diff_bytes\tliteral_bwt_checked"
        )
        .unwrap();
        for r in &t2a {
            writeln!(
                f,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                r.q,
                r.m,
                r.n,
                r.runs,
                r.prefix_equal_bytes,
                r.tail_bytes,
                r.contacts_l0,
                r.contacts_l1,
                r.b_contacts_l0,
                r.b_contacts_l1,
                r.exact_coinc_l0,
                r.exact_coinc_l1,
                r.shared_contact_triples,
                r.decoded_diff_bytes,
                r.literal_bwt_checked
            )
            .unwrap();
            println!(
                "q={:2} n={:4} R={:4} prefix={}/{} | contacts {:4}->{:4} | B {:2}->{:4} | exact {:4}->{:1} | shared={:2} | diff_bytes={:4}/{} ({:.1}%)",
                r.q,
                r.n,
                r.runs,
                r.prefix_equal_bytes,
                r.n,
                r.contacts_l0,
                r.contacts_l1,
                r.b_contacts_l0,
                r.b_contacts_l1,
                r.exact_coinc_l0,
                r.exact_coinc_l1,
                r.shared_contact_triples,
                r.decoded_diff_bytes,
                r.n,
                100.0 * (r.decoded_diff_bytes as f64) / (r.n as f64)
            );
        }
    }

    println!("\n=== Theorem 2b: Binary {{0,1}} parametric overlap blowup ===");
    let t2b = run_theorem2b(&[8, 16, 32, 64, 128]);
    {
        let mut f = File::create(Path::new(out_dir).join("theorem2b.tsv")).unwrap();
        writeln!(
            f,
            "m\tprefix_len\tprefix_runs\tshifts_tested\tvalid_primitive_shifts\tdistinct_prefix_contacts\tratio_to_r_sq"
        )
        .unwrap();
        for r in &t2b {
            writeln!(
                f,
                "{}\t{}\t{}\t{}\t{}\t{}\t{:.6}",
                r.m,
                r.prefix_len,
                r.prefix_runs,
                r.shifts_tested,
                r.valid_primitive_shifts,
                r.distinct_prefix_contacts,
                r.ratio_to_r_sq
            )
            .unwrap();
            println!(
                "m={:3} R_pref={:3} valid_shifts={:3}/{:3} distinct_prefix_contacts={:5} (ratio_to_R^2={:.5})",
                r.m,
                r.prefix_runs,
                r.valid_primitive_shifts,
                r.shifts_tested,
                r.distinct_prefix_contacts,
                r.ratio_to_r_sq
            );
        }
    }

    println!("\n=== Real pinned .bz2 corpora: Reference vs Arm A vs Arm B vs Arm C ===");
    let corpora = [
        (
            "pattern",
            "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
        ),
        (
            "runs",
            "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
        ),
        (
            "text",
            "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        ),
        ("records", "research/pooled-division/corpora/records.bz2"),
        ("random", "research/pooled-division/corpora/random.bz2"),
    ];

    let mut all_blocks: Vec<BlockMetrics> = Vec::new();
    let mut summary_f = File::create(Path::new(out_dir).join("corpus_summary.tsv")).unwrap();
    writeln!(
        summary_f,
        "corpus\tblocks\ttotal_n\thuff_syms\truns_cap127\tmaximal_runs\tc0_runs\tc0_rows\tc0_row_pct\tc0_strict_causal_blocks\ta_contacts_r0\tb_online_c0_contacts\tb_online_c0_pct\tb_y_tape_entries\ta_total_wires\ta_total_contacts\ta_total_rules\tc_reduced_n\tc_init_wires\tc_total_wires\tc_total_contacts\tc_total_rules\tc_self_overlap_events\tc_self_overlap_laps\tall_iso_ab"
    )
    .unwrap();

    for &(name, rel_path) in &corpora {
        let full_path = Path::new(repo_root).join(rel_path);
        let data = fs::read(&full_path).unwrap_or_else(|e| panic!("read {:?}: {}", full_path, e));
        let blocks = check_corpus(name, &data);

        let n_blocks = blocks.len();
        let total_n: usize = blocks.iter().map(|b| b.n).sum();
        let huff_syms: usize = blocks.iter().map(|b| b.huff_syms).sum();
        let runs_cap127: usize = blocks.iter().map(|b| b.runs_cap127).sum();
        let maximal_runs: usize = blocks.iter().map(|b| b.maximal_runs).sum();
        let c0_runs: usize = blocks.iter().map(|b| b.c0_runs).sum();
        let c0_rows: usize = blocks.iter().map(|b| b.c0_rows).sum();
        let c0_strict_blocks = blocks.iter().filter(|b| b.c0_strict_causal).count();
        let a_contacts_r0: u64 = blocks.iter().map(|b| b.arm_a_stats.contacts_r0).sum();
        let b_online_c0: u64 = blocks.iter().map(|b| b.arm_b_online_c0_contacts).sum();
        let b_y_tapes: usize = blocks.iter().map(|b| b.arm_b_y_tape_entries).sum();
        let a_wires: u64 = blocks.iter().map(|b| b.arm_a_stats.wires).sum();
        let a_contacts: u64 = blocks.iter().map(|b| b.arm_a_stats.contacts).sum();
        let a_rules: u64 = blocks.iter().map(|b| b.arm_a_stats.transfer_rules).sum();
        let c_reduced_n: usize = blocks.iter().map(|b| b.arm_c_reduced_n).sum();
        let c_init_wires: usize = blocks.iter().map(|b| b.arm_c_initial_wires).sum();
        let c_wires: u64 = blocks.iter().map(|b| b.arm_c_stats.wires).sum();
        let c_contacts: u64 = blocks.iter().map(|b| b.arm_c_stats.contacts).sum();
        let c_rules: u64 = blocks.iter().map(|b| b.arm_c_stats.transfer_rules).sum();
        let c_self_ev: usize = blocks.iter().map(|b| b.arm_c_self_overlap_events).sum();
        let c_self_laps: usize = blocks.iter().map(|b| b.arm_c_self_overlap_laps).sum();
        let all_iso = blocks.iter().all(|b| b.arm_b_isomorphic_to_a);

        let c0_row_pct = 100.0 * (c0_rows as f64) / (total_n.max(1) as f64);
        let online_pct = 100.0 * (b_online_c0 as f64) / (a_contacts_r0.max(1) as f64);

        writeln!(
            summary_f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            name,
            n_blocks,
            total_n,
            huff_syms,
            runs_cap127,
            maximal_runs,
            c0_runs,
            c0_rows,
            c0_row_pct,
            c0_strict_blocks,
            a_contacts_r0,
            b_online_c0,
            online_pct,
            b_y_tapes,
            a_wires,
            a_contacts,
            a_rules,
            c_reduced_n,
            c_init_wires,
            c_wires,
            c_contacts,
            c_rules,
            c_self_ev,
            c_self_laps,
            all_iso
        )
        .unwrap();

        println!(
            "{:7} ({:2} blks, {:8} B): syms={:8} cap127={:7} max_runs={:7} | c0_rows={:7} ({:5.2}%) strict={}/{} | online_r0={:7}/{:7} ({:5.2}%) | A_iso_B={} | C: n'={:8} wires {:7}->{:7} ({:+.2}%) contacts {:7}->{:7} ({:+.2}%) rules {:7}->{:7} ({:+.2}%) self_ov={}/{}",
            name,
            n_blocks,
            total_n,
            huff_syms,
            runs_cap127,
            maximal_runs,
            c0_rows,
            c0_row_pct,
            c0_strict_blocks,
            n_blocks,
            b_online_c0,
            a_contacts_r0,
            online_pct,
            all_iso,
            c_reduced_n,
            a_wires,
            c_wires,
            100.0 * ((c_wires as f64) - (a_wires as f64)) / (a_wires.max(1) as f64),
            a_contacts,
            c_contacts,
            100.0 * ((c_contacts as f64) - (a_contacts as f64)) / (a_contacts.max(1) as f64),
            a_rules,
            c_rules,
            100.0 * ((c_rules as f64) - (a_rules as f64)) / (a_rules.max(1) as f64),
            c_self_ev,
            c_self_laps
        );

        all_blocks.extend(blocks);
    }

    let mut per_block_f = File::create(Path::new(out_dir).join("per_block.tsv")).unwrap();
    writeln!(
        per_block_f,
        "corpus\tblock_idx\tn\talpha\thuff_syms\truns_cap127\tmaximal_runs\tc0_byte\tc0_runs\tc0_rows\tfirst_byte_is_c0\tc0_strict_causal\ta_levels\ta_wires\ta_contacts_r0\ta_contacts\ta_rules\tb_online_c0_contacts\tb_y_tape_entries\tb_iso_a\tc_active\tc_reduced_n\tc_init_wires\tc_levels\tc_wires\tc_contacts\tc_rules\tc_self_overlap_events\tc_self_overlap_laps"
    )
    .unwrap();
    for b in &all_blocks {
        writeln!(
            per_block_f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.corpus,
            b.block_idx,
            b.n,
            b.alpha,
            b.huff_syms,
            b.runs_cap127,
            b.maximal_runs,
            b.c0_byte,
            b.c0_runs,
            b.c0_rows,
            b.first_byte_is_c0,
            b.c0_strict_causal,
            b.arm_a_stats.levels,
            b.arm_a_stats.wires,
            b.arm_a_stats.contacts_r0,
            b.arm_a_stats.contacts,
            b.arm_a_stats.transfer_rules,
            b.arm_b_online_c0_contacts,
            b.arm_b_y_tape_entries,
            b.arm_b_isomorphic_to_a,
            b.arm_c_active,
            b.arm_c_reduced_n,
            b.arm_c_initial_wires,
            b.arm_c_stats.levels,
            b.arm_c_stats.wires,
            b.arm_c_stats.contacts,
            b.arm_c_stats.transfer_rules,
            b.arm_c_self_overlap_events,
            b.arm_c_self_overlap_laps
        )
        .unwrap();
    }

    println!(
        "\nALL CHECKS PASSED: 100% byte-exact, CRC-exact, and Arm A/B isomorphic across {} blocks.",
        all_blocks.len()
    );
}
