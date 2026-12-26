use cfe_interface_price_audit::{
    abs_diff, eval_pairing_strategy, loocv_errors, pair_active_bytes, pair_indices_sequential,
    pair_indices_windowed, parse_bz2_blocks, simulate_w10_makespan_ms, solve_ols, BlockStats,
    L1D_BYTES, L2_BYTES, ROOM_BYTES, TREE_BYTES,
};

fn pct(xs: &[u64], p: f64) -> u64 {
    if xs.is_empty() {
        return 0;
    }
    let idx = ((xs.len() - 1) as f64 * p).round() as usize;
    xs[idx.min(xs.len() - 1)]
}

fn summarize_corpus(name: &str, path: &str) -> Vec<BlockStats> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let blocks = parse_bz2_blocks(&data).unwrap_or_else(|e| panic!("parse {name}: {e}"));
    let full: Vec<&BlockStats> = blocks.iter().filter(|b| b.is_full()).collect();
    let tiny: Vec<&BlockStats> = blocks.iter().filter(|b| !b.is_full()).collect();
    let all_syms: u64 = blocks.iter().map(|b| b.symbols as u64).sum();
    let full_syms: u64 = full.iter().map(|b| b.symbols as u64).sum();
    let mut syms_sorted: Vec<u64> = full.iter().map(|b| b.symbols as u64).collect();
    syms_sorted.sort_unstable();
    let mut lits_sorted: Vec<u64> = full.iter().map(|b| b.literals as u64).collect();
    lits_sorted.sort_unstable();
    let mut runs_sorted: Vec<u64> = full.iter().map(|b| b.selector_runs as u64).collect();
    runs_sorted.sort_unstable();
    let mut chunks_sorted: Vec<u64> = full.iter().map(|b| b.outq_chunks_est as u64).collect();
    chunks_sorted.sort_unstable();

    let oversub: usize = blocks.iter().map(|b| b.oversubscribed_tables).sum();
    let over_1024: usize = blocks.iter().map(|b| b.over_1024_sub_cells).sum();
    let over_4356: usize = blocks.iter().map(|b| b.over_4356_sub_cells).sum();
    let max_sub: usize = blocks.iter().map(|b| b.max_sub_cells).max().unwrap_or(0);
    let over_sels: usize = blocks.iter().filter(|b| b.selectors > 18002).count();
    let dense_admitted: usize = blocks.iter().filter(|b| b.admitted_dense).count();
    let short_rows: usize = full.iter().filter(|b| b.short_of_rows_risk).count();
    let eob_le_10: usize = full.iter().filter(|b| b.eob_le_10).count();
    let total_r32: u64 = full.iter().map(|b| b.rank_ge_32 as u64).sum();
    let total_lits: u64 = full.iter().map(|b| b.literals as u64).sum();
    let total_strips: u64 = full.iter().map(|b| b.strips as u64).sum();
    let total_sel_runs: u64 = full.iter().map(|b| b.selector_runs as u64).sum();
    let total_tables_used: u64 = full.iter().map(|b| b.tables_used as u64).sum();
    let total_tables_all: u64 = full.iter().map(|b| b.tables as u64).sum();
    let total_unused_tables: u64 = total_tables_all - total_tables_used;

    println!("=== Corpus: {name} ({} bytes) ===", data.len());
    println!(
        "  blocks: {} total, {} full (>=3200), {} tiny (<3200), dense_admitted={} ({:.1}% of full)",
        blocks.len(),
        full.len(),
        tiny.len(),
        dense_admitted,
        100.0 * dense_admitted as f64 / full.len().max(1) as f64
    );
    for b in &blocks {
        if b.is_full() && !b.admitted_dense && name == "wikidata" {
            println!(
                "    [wikidata full-but-refused] block {} syms={} lits={} strips={} chunks={} reason={:?}",
                b.index, b.symbols, b.literals, b.strips, b.outq_chunks_est, b.dense_reject_reason
            );
        }
    }
    println!(
        "  symbols in full: {}/{} ({:.5}), full syms mean={:.1} p50={} p90={} max={}",
        full_syms,
        all_syms,
        full_syms as f64 / all_syms.max(1) as f64,
        full_syms as f64 / full.len().max(1) as f64,
        pct(&syms_sorted, 0.50),
        pct(&syms_sorted, 0.90),
        pct(&syms_sorted, 1.00),
    );
    println!(
        "  full lits mean={:.1} p50={} p90={} max={} | rank>=32: {:.2}% ({:.1}/blk) | strips: {:.1}/blk | sel_runs mean={:.1} max={}",
        total_lits as f64 / full.len().max(1) as f64,
        pct(&lits_sorted, 0.50),
        pct(&lits_sorted, 0.90),
        pct(&lits_sorted, 1.00),
        100.0 * total_r32 as f64 / total_lits.max(1) as f64,
        total_r32 as f64 / full.len().max(1) as f64,
        total_strips as f64 / full.len().max(1) as f64,
        total_sel_runs as f64 / full.len().max(1) as f64,
        pct(&runs_sorted, 1.00),
    );
    println!(
        "  seams: oversub_tables={oversub}, over_1024_sub={over_1024}, over_4356_sub={over_4356}, max_sub_cells={max_sub}, sels>18002={over_sels}, eob<=10={eob_le_10}/{}, short_of_rows(<65536)={short_rows}, unused_tables={total_unused_tables}",
        full.len()
    );
    println!(
        "  OutQ chunks/full blk: p50={} p90={} max={} (est bytes p50={} KiB, max={} KiB)",
        pct(&chunks_sorted, 0.50),
        pct(&chunks_sorted, 0.90),
        pct(&chunks_sorted, 1.00),
        pct(&chunks_sorted, 0.50) * 2,
        pct(&chunks_sorted, 1.00) * 2,
    );

    // Working-set & L2 eviction audit for sequential full-block pairs
    let full_indices: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.is_full())
        .map(|(i, _)| i)
        .collect();
    let (seq_pairs, _unp) = pair_indices_sequential(&full_indices);
    let mut pair_ws: Vec<u64> = Vec::with_capacity(seq_pairs.len());
    let mut over_l2 = 0usize;
    let mut single_over_l2 = 0usize;
    let mut evict_extra_bytes = 0u64;
    let mut total_syms_b = 0u64;
    for &b in &full {
        if b.active_working_set_bytes() > L2_BYTES {
            single_over_l2 += 1;
        }
    }
    for &(i, j) in &seq_pairs {
        let a = &blocks[i];
        let b = &blocks[j];
        let ws = pair_active_bytes(
            a.symbols as u64,
            b.symbols as u64,
            a.selector_runs as u64,
            b.selector_runs as u64,
        );
        pair_ws.push(ws);
        total_syms_b += b.symbols as u64;
        if ws > L2_BYTES {
            over_l2 += 1;
            evict_extra_bytes += b.symbols as u64;
        }
    }
    pair_ws.sort_unstable();
    println!(
        "  working set (L1d={L1D_BYTES}, L2={L2_BYTES}, Tree={TREE_BYTES}, Room={ROOM_BYTES}): single_over_L2={single_over_l2}/{}, pair_over_L2={over_l2}/{} ({:.1}%), pair_active p50={} B p90={} B max={} B, L3_readback_B_est={} KiB",
        full.len(),
        seq_pairs.len(),
        100.0 * over_l2 as f64 / seq_pairs.len().max(1) as f64,
        pct(&pair_ws, 0.50),
        pct(&pair_ws, 0.90),
        pct(&pair_ws, 1.00),
        evict_extra_bytes / 1024,
    );
    let _ = total_syms_b;

    // Pairing strategy audit under BOTH `pairing.py` [5.0, 4.01, 0] and `mean.py` [4.68, 4.43, 0.45]
    let all_indices: Vec<usize> = (0..blocks.len()).collect();
    let (nb_even, nb_even_u) = pair_indices_sequential(&all_indices);
    let (nb_odd, mut nb_odd_u) = pair_indices_sequential(&all_indices[1..]);
    if !all_indices.is_empty() {
        nb_odd_u.push(all_indices[0]);
    }
    let (nf_pairs, nf_u) = pair_indices_sequential(&full_indices);
    let (w4_pairs, w4_u) = pair_indices_windowed(&blocks, &full_indices, 4);
    let (w8_pairs, w8_u) = pair_indices_windowed(&blocks, &full_indices, 8);
    let (opt_pairs, opt_u) = pair_indices_windowed(&blocks, &full_indices, full_indices.len().max(1));

    println!("  pairing (mean loop k-cycles/full block | imbalance % | max |x-y|):");
    let strategies: Vec<(&str, Vec<(usize, usize)>, Vec<usize>)> = vec![
        ("one-lane (all single)", vec![], full_indices.clone()),
        ("neighbours even", nb_even.clone(), nb_even_u),
        ("neighbours odd", nb_odd, nb_odd_u),
        ("next full (J-join)", nf_pairs, nf_u),
        ("windowed-4 sorted", w4_pairs, w4_u),
        ("windowed-8 sorted", w8_pairs, w8_u),
        ("globally sorted opt", opt_pairs, opt_u),
    ];
    for (label, ps, unp) in &strategies {
        let (p_py, imb, mimb) =
            eval_pairing_strategy(&blocks, 5.0, 4.01, 0.0, 4.01, 0.0, ps, unp);
        let (p_mn, _, _) =
            eval_pairing_strategy(&blocks, 4.68, 4.43, 0.45, 4.01, 0.0, ps, unp);
        println!(
            "    {label:22} pairing.py={p_py:7.1}k | mean.py={p_mn:7.1}k | imb={imb:5.2}% | max_diff={mimb}"
        );
    }
    let ideal_py = 5.0 / 2.0 * (full_syms as f64) / full.len().max(1) as f64 / 1e3;
    let ideal_mn = (4.68 / 2.0 * (full_syms as f64) + 0.45 * (total_lits as f64))
        / full.len().max(1) as f64
        / 1e3;
    println!(
        "    {:22} pairing.py={ideal_py:7.1}k | mean.py={ideal_mn:7.1}k",
        "ideal refill-at-once"
    );

    if name == "wikidata" {
        let rate = 0.0185;
        let wall = 125.77;
        let other = wall / rate * 1e3 - 652e3;
        let head = 22_100.0; // huffman-mean.txt: 12.8k + 9.3k
        let w_always = simulate_w10_makespan_ms(
            &full, false, 4.68, 4.43, 0.45, 4.01, 0.0, head, other, rate, 10, 4,
        );
        let w_stop2w = simulate_w10_makespan_ms(
            &full, true, 4.68, 4.43, 0.45, 4.01, 0.0, head, other, rate, 10, 4,
        );
        // Same but with 4.90 GHz -> 0.01902 ms/1000 cyc (10 workers, no 10.3 factor)
        let w_stop2w_490 = simulate_w10_makespan_ms(
            &full, true, 4.68, 4.43, 0.45, 4.01, 0.0, head, other, 0.01902, 10, 4,
        );
        // And compare against `pairing.py`'s exact hardcoded parameters (head=20k, [5.0, 4.01, 0])
        let w_py_always = simulate_w10_makespan_ms(
            &full, false, 5.0, 4.01, 0.0, 4.01, 0.0, 20_000.0, other, rate, 10, 4,
        );
        let w_py_stop2w = simulate_w10_makespan_ms(
            &full, true, 5.0, 4.01, 0.0, 4.01, 0.0, 20_000.0, other, rate, 10, 4,
        );
        // Shipped baseline under `pairing.py` scaling
        let w_ship = simulate_w10_makespan_ms(
            &full,
            false,
            0.0,
            0.0,
            0.0,
            652e3 * full.len() as f64 / full_syms as f64,
            0.0,
            0.0,
            other,
            rate,
            10,
            4,
        );
        let mean_syms = full_syms as f64 / full.len() as f64;
        // Properly compute shipped baseline using exact pairing.py formula
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<u64>> =
            (0..10).map(|_| std::cmp::Reverse(0)).collect();
        for _ in 0..4 {
            for b in &full {
                let std::cmp::Reverse(t) = heap.pop().unwrap();
                let c = other + 652e3 * (b.symbols as f64) / mean_syms;
                heap.push(std::cmp::Reverse(t + (c * 1000.0).round() as u64));
            }
        }
        let end_ship = heap.iter().map(|r| r.0).max().unwrap() as f64 / 1000.0;
        let ship_ms = end_ship * rate / 1e3 / (full.len() as f64 * 4.0 / 10.0);
        let _ = w_ship;
        println!(
            "  10-worker x4 makespan (ms): shipped={ship_ms:.2} | pairing.py always={w_py_always:.2} (save {:.2}) stop2W={w_py_stop2w:.2} (save {:.2}) | mean.py+22.1k always={w_always:.2} (save {:.2}) stop2W={w_stop2w:.2} (save {:.2}) | @4.90GHz(10.0w)={w_stop2w_490:.2}",
            ship_ms - w_py_always,
            ship_ms - w_py_stop2w,
            ship_ms - w_always,
            ship_ms - w_stop2w,
        );
        // Full sorted stream across x4
        let mut full_sorted: Vec<&BlockStats> = full.clone();
        full_sorted.sort_by_key(|b| b.symbols);
        let w_sorted = simulate_w10_makespan_ms(
            &full_sorted, true, 4.68, 4.43, 0.45, 4.01, 0.0, head, other, rate, 10, 4,
        );
        println!(
            "  10-worker x4 makespan (sorted by size, mean.py+22.1k stop2W)={w_sorted:.2} (save {:.2} vs shipped, {:.2} vs next-full)",
            ship_ms - w_sorted,
            w_stop2w - w_sorted
        );
    }

    // Check which tiny blocks sit between full blocks (pairing poison check)
    let tiny_adjacent_pairs = blocks
        .windows(2)
        .filter(|w| w[0].is_full() != w[1].is_full())
        .count();
    let ratio_lt_poison = nb_even
        .iter()
        .filter(|&&(i, j)| {
            let (a, b) = (blocks[i].symbols as u64, blocks[j].symbols as u64);
            let (lo, hi) = (a.min(b), a.max(b));
            188 * lo <= 21 * hi
        })
        .count();
    println!(
        "  neighbour poison check: full<->tiny transitions={tiny_adjacent_pairs}, even pairs failing 188*s>21*L={ratio_lt_poison}/{}",
        nb_even.len()
    );
    println!();
    blocks
}

fn audit_huffman_mean_prices(blocks: &[BlockStats]) {
    let ppath = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../compressed-front-end/results/huffman-mean-prices.txt"
    );
    let txt = std::fs::read_to_string(ppath).expect("read huffman-mean-prices.txt");
    let full: Vec<&BlockStats> = blocks.iter().filter(|b| b.is_full()).collect();
    let at = |idx: usize| full.iter().position(|b| b.index == idx).unwrap();

    let mut ship_x = Vec::new();
    let mut ship_xi = Vec::new();
    let mut ship_y = Vec::new();
    let mut ship_syms = Vec::new();
    let mut ship_r1 = Vec::new();
    let mut ship_r1_x = Vec::new();

    let mut lean_x = Vec::new();
    let mut lean_xi = Vec::new();
    let mut lean_y = Vec::new();
    let mut lean_syms = Vec::new();
    let mut lean_imb = Vec::new();
    let mut lean_r1 = Vec::new();
    let mut lean_r1_x = Vec::new();
    let mut lean_r7 = Vec::new();
    let mut lean_r7_x = Vec::new();

    for line in txt.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() <= 3 || f[2] != "now" {
            continue;
        }
        let cyc: f64 = f[3].parse().unwrap();
        if let Some(rest) = f[0].strip_prefix("ship-m") {
            let b = full[at(rest.parse().unwrap())];
            match f[1] {
                "r6" => {
                    ship_x.push(vec![b.symbols as f64, b.literals as f64]);
                    ship_xi.push(vec![1.0, b.symbols as f64, b.literals as f64]);
                    ship_y.push(cyc);
                    ship_syms.push(b.symbols as f64);
                }
                "r1" => {
                    ship_r1.push(cyc);
                    ship_r1_x.push(vec![1.0, b.selectors as f64, b.selector_runs as f64, b.alpha as f64]);
                }
                _ => {}
            }
        } else if let Some(rest) = f[0].strip_prefix("lean-m") {
            let k = at(rest.parse().unwrap());
            let (a, b) = (full[k], full[k + 1]);
            let mn = a.symbols.min(b.symbols) as f64;
            let imb = abs_diff(a.symbols as u64, b.symbols as u64) as f64;
            let lits = (a.literals + b.literals) as f64;
            match f[1] {
                "r6" => {
                    lean_x.push(vec![mn, imb, lits]);
                    lean_xi.push(vec![1.0, mn, imb, lits]);
                    lean_y.push(cyc);
                    lean_syms.push((a.symbols + b.symbols) as f64 / 2.0);
                    lean_imb.push(imb);
                }
                "r1" => {
                    lean_r1.push(cyc);
                    lean_r1_x.push(vec![
                        1.0,
                        (a.selectors + b.selectors) as f64,
                        (a.selector_runs + b.selector_runs) as f64,
                    ]);
                }
                "r7" => {
                    lean_r7.push(cyc);
                    lean_r7_x.push(vec![1.0, (a.tables_used + b.tables_used) as f64, (a.alpha + b.alpha) as f64]);
                }
                _ => {}
            }
        }
    }

    let pop_syms_mean: f64 = full.iter().map(|b| b.symbols as f64).sum::<f64>() / full.len() as f64;
    let pop_lits_mean: f64 = full.iter().map(|b| b.literals as f64).sum::<f64>() / full.len() as f64;
    let samp_ship_syms_mean: f64 = ship_syms.iter().sum::<f64>() / ship_syms.len() as f64;
    let samp_lean_syms_mean: f64 = lean_syms.iter().sum::<f64>() / lean_syms.len() as f64;
    let pop_pairs: Vec<(&BlockStats, &BlockStats)> = full.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    let pop_min_mean: f64 = pop_pairs.iter().map(|(a, b)| a.symbols.min(b.symbols) as f64).sum::<f64>() / pop_pairs.len() as f64;
    let pop_imb_mean: f64 = pop_pairs.iter().map(|(a, b)| abs_diff(a.symbols as u64, b.symbols as u64) as f64).sum::<f64>() / pop_pairs.len() as f64;
    let pop_lit_pair_mean: f64 = pop_pairs.iter().map(|(a, b)| (a.literals + b.literals) as f64).sum::<f64>() / pop_pairs.len() as f64;
    let samp_lean_imb_mean: f64 = lean_imb.iter().sum::<f64>() / lean_imb.len() as f64;

    println!("=== Statistical Audit: results/huffman-mean-prices.txt (waves/pairing/mean.py) ===");
    println!(
        "  sample vs pop (Wikidata 233 full): pop syms mean={pop_syms_mean:.0} | ship-19 mean={samp_ship_syms_mean:.0} ({:.2}x) | lean-19 pair/blk mean={samp_lean_syms_mean:.0} ({:.2}x)",
        samp_ship_syms_mean / pop_syms_mean,
        samp_lean_syms_mean / pop_syms_mean,
    );
    println!(
        "  pair imbalance |x-y|: pop mean={pop_imb_mean:.0} ({:.2}% of pop pair syms) | lean-19 sample mean={samp_lean_imb_mean:.0} ({:.2}% of sample pair syms)",
        100.0 * pop_imb_mean / (2.0 * pop_syms_mean),
        100.0 * samp_lean_imb_mean / (2.0 * samp_lean_syms_mean),
    );
    // Energy-weighted mean sum(x^2)/sum(x) from Lean OLS bias theorem
    let sx: f64 = ship_syms.iter().sum();
    let sx2: f64 = ship_syms.iter().map(|&x| x * x).sum();
    println!(
        "  no-intercept bias pivot (sum(x^2)/sum(x)) = {:.0} syms (vs pop mean {pop_syms_mean:.0}): blocks below pivot are systematically UNDER-predicted if intercept > 0",
        sx2 / sx
    );

    let cs0 = solve_ols(&ship_x, &ship_y);
    let cs1 = solve_ols(&ship_xi, &ship_y);
    let (s0_max, s0_rmse) = loocv_errors(&ship_x, &ship_y);
    let (s1_max, s1_rmse) = loocv_errors(&ship_xi, &ship_y);
    let pred_s0 = (cs0[0] * pop_syms_mean + cs0[1] * pop_lits_mean) / 1e3;
    let pred_s1 = (cs1[0] + cs1[1] * pop_syms_mean + cs1[2] * pop_lits_mean) / 1e3;
    println!(
        "  shipped loop (no-int): coef=[{:.4}, {:.4}] pop_mean={pred_s0:.1}k LOOCV(max={:.1}k, rmse={:.1}k)",
        cs0[0], cs0[1], s0_max / 1e3, s0_rmse / 1e3
    );
    println!(
        "  shipped loop (w/ int): int={:.1}k coef=[{:.4}, {:.4}] pop_mean={pred_s1:.1}k LOOCV(max={:.1}k, rmse={:.1}k)",
        cs1[0] / 1e3, cs1[1], cs1[2], s1_max / 1e3, s1_rmse / 1e3
    );

    let cl0 = solve_ols(&lean_x, &lean_y);
    let cl1 = solve_ols(&lean_xi, &lean_y);
    let (l0_max, l0_rmse) = loocv_errors(&lean_x, &lean_y);
    let (l1_max, l1_rmse) = loocv_errors(&lean_xi, &lean_y);
    let pred_l0 = (cl0[0] * pop_min_mean + cl0[1] * pop_imb_mean + cl0[2] * pop_lit_pair_mean) / 2e3;
    let pred_l1 = (cl1[0] + cl1[1] * pop_min_mean + cl1[2] * pop_imb_mean + cl1[3] * pop_lit_pair_mean) / 2e3;
    println!(
        "  lean pair    (no-int): coef=[{:.4}, {:.4}, {:.4}] pop_mean={pred_l0:.1}k/blk LOOCV(max={:.1}k, rmse={:.1}k/pair)",
        cl0[0], cl0[1], cl0[2], l0_max / 1e3, l0_rmse / 1e3
    );
    println!(
        "  lean pair    (w/ int): int={:.1}k coef=[{:.4}, {:.4}, {:.4}] pop_mean={pred_l1:.1}k/blk LOOCV(max={:.1}k, rmse={:.1}k/pair)",
        cl1[0] / 1e3, cl1[1], cl1[2], cl1[3], l1_max / 1e3, l1_rmse / 1e3
    );

    // Header (r1) and Tables (r7) sensitivity to population vs sample!
    let sr1_mean = ship_r1.iter().sum::<f64>() / ship_r1.len() as f64;
    let lr1_mean = lean_r1.iter().sum::<f64>() / lean_r1.len() as f64 / 2.0;
    let lr7_mean = lean_r7.iter().sum::<f64>() / lean_r7.len() as f64 / 2.0;
    let c_lr1 = solve_ols(&lean_r1_x, &lean_r1);
    let pop_sel_mean: f64 = full.iter().map(|b| b.selectors as f64).sum::<f64>() / full.len() as f64;
    let pop_sr_mean: f64 = full.iter().map(|b| b.selector_runs as f64).sum::<f64>() / full.len() as f64;
    let pred_lr1 = (c_lr1[0] + c_lr1[1] * 2.0 * pop_sel_mean + c_lr1[2] * 2.0 * pop_sr_mean) / 2e3;
    let c_sr1 = solve_ols(&ship_r1_x, &ship_r1);
    let pop_alpha_mean: f64 = full.iter().map(|b| b.alpha as f64).sum::<f64>() / full.len() as f64;
    let pred_sr1 = (c_sr1[0] + c_sr1[1] * pop_sel_mean + c_sr1[2] * pop_sr_mean + c_sr1[3] * pop_alpha_mean) / 1e3;
    let c_lr7 = solve_ols(&lean_r7_x, &lean_r7);
    let pop_tu_mean: f64 = full.iter().map(|b| b.tables_used as f64).sum::<f64>() / full.len() as f64;
    let pred_lr7 = (c_lr7[0] + c_lr7[1] * 2.0 * pop_tu_mean + c_lr7[2] * 2.0 * pop_alpha_mean) / 2e3;
    println!(
        "  r1 (header/selectors): shipped sample mean={:.1}k vs pop-fitted={pred_sr1:.1}k | lean sample mean={:.1}k/blk vs pop-fitted={pred_lr1:.1}k/blk",
        sr1_mean / 1e3, lr1_mean / 1e3
    );
    println!(
        "  r7 (table build):      lean sample mean={:.1}k/blk vs pop-fitted={pred_lr7:.1}k/blk",
        lr7_mean / 1e3
    );
    println!(
        "  TOTAL HUFFMAN STAGE:   J-join.md (699.4k vs 313.9k, save 385.5k) | w/ intercept & pop-fitted r1/r7: ({:.1}k vs {:.1}k, save {:.1}k)",
        pred_s1 + pred_sr1,
        pred_l1 + pred_lr1 + pred_lr7,
        (pred_s1 + pred_sr1) - (pred_l1 + pred_lr1 + pred_lr7),
    );
    // Double-check `lean-m` r6 imbalance range in the 19-pair sample
    let min_imb = lean_imb.iter().copied().fold(f64::INFINITY, f64::min);
    let max_imb = lean_imb.iter().copied().fold(0.0f64, f64::max);
    let pop_max_imb = pop_pairs.iter().map(|(a, b)| abs_diff(a.symbols as u64, b.symbols as u64)).max().unwrap_or(0);
    println!(
        "  lean-19 imbalance range: min={min_imb:.0}, max={max_imb:.0} (pop max={pop_max_imb})"
    );
    // Check collinearity/leverage: how many sample pairs have imb > 20k?
    let hi_imb_samp = lean_imb.iter().filter(|&&v| v > 20_000.0).count();
    let hi_imb_pop = pop_pairs.iter().filter(|(a, b)| abs_diff(a.symbols as u64, b.symbols as u64) > 20_000).count();
    println!(
        "  pairs with |x-y| > 20k: sample={hi_imb_samp}/{} ({:.1}%), pop={hi_imb_pop}/{} ({:.1}%)",
        lean_imb.len(),
        100.0 * hi_imb_samp as f64 / lean_imb.len() as f64,
        pop_pairs.len(),
        100.0 * hi_imb_pop as f64 / pop_pairs.len() as f64,
    );
}

fn main() {
    let corpora = [
        ("wikidata", "/home/antigravity/shared-corpora/wikidata.bz2"),
        ("cargo", "/home/antigravity/shared-corpora/cargo.bz2"),
        ("librustc_driver", "/home/antigravity/shared-corpora/librustc_driver.bz2"),
        ("text", "/home/antigravity/shared-corpora/text.bz2"),
    ];
    let mut wikidata_blocks = Vec::new();
    for (name, path) in corpora {
        let blocks = summarize_corpus(name, path);
        if name == "wikidata" {
            wikidata_blocks = blocks;
        }
    }
    audit_huffman_mean_prices(&wikidata_blocks);
}
