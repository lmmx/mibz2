use cells_step_outcome_lookahead::census::{
    find_smallest_witnesses, EagerLookaheadCensus, LazyLookaheadCensus,
};
use cells_step_outcome_lookahead::eager::EagerArm;
use cells_step_outcome_lookahead::lazy::LazyArm;
use cells_step_outcome_lookahead::{column_to_recs, lf_walk_oracle, ProbeKernel};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

struct Block {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    expected: Vec<u8>,
}

fn load_blocks_bz2(path: &Path, min_rows: usize, keep_expected: bool) -> Vec<Block> {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min_rows {
            let n = ll.len();
            let recs = column_to_recs(&ll);
            let expected = if keep_expected {
                lf_walk_oracle(&ll, b.orig_ptr)
            } else {
                Vec::new()
            };
            blocks.push(Block {
                idx,
                n,
                p: b.orig_ptr,
                recs,
                expected,
            });
            idx += 1;
        }
        syms = b.syms;
    }
    blocks
}

fn dump_cache(bz2_path: &Path, out_path: &Path, every: usize, min_rows: usize) {
    let blocks = load_blocks_bz2(bz2_path, min_rows, false);
    let selected: Vec<&Block> = blocks.iter().step_by(every.max(1)).collect();
    let mut buf = Vec::new();
    buf.extend_from_slice(b"T96CACHE");
    buf.extend_from_slice(&(selected.len() as u32).to_le_bytes());
    for b in &selected {
        buf.extend_from_slice(&(b.idx as u32).to_le_bytes());
        buf.extend_from_slice(&(b.n as u32).to_le_bytes());
        buf.extend_from_slice(&b.p.to_le_bytes());
        buf.extend_from_slice(&(b.recs.len() as u32).to_le_bytes());
        for &r in &b.recs {
            buf.extend_from_slice(&r.to_le_bytes());
        }
    }
    if let Some(p) = out_path.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_path, &buf).unwrap();
    eprintln!(
        "wrote {} blocks ({} bytes) to {}",
        selected.len(),
        buf.len(),
        out_path.display()
    );
}

fn load_blocks_cache(path: &Path) -> Vec<Block> {
    let data = std::fs::read(path).expect("read cache file");
    assert!(&data[..8] == b"T96CACHE", "bad cache magic");
    let mut pos = 8usize;
    let rd_u32 = |pos: &mut usize| -> u32 {
        let v = u32::from_le_bytes(data[*pos..*pos + 4].try_into().unwrap());
        *pos += 4;
        v
    };
    let count = rd_u32(&mut pos) as usize;
    let mut blocks = Vec::with_capacity(count);
    for _ in 0..count {
        let idx = rd_u32(&mut pos) as usize;
        let n = rd_u32(&mut pos) as usize;
        let p = rd_u32(&mut pos);
        let nrec = rd_u32(&mut pos) as usize;
        let mut recs = Vec::with_capacity(nrec);
        for _ in 0..nrec {
            let r = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap());
            pos += 2;
            recs.push(r);
        }
        blocks.push(Block {
            idx,
            n,
            p,
            recs,
            expected: Vec::new(),
        });
    }
    blocks
}

fn run_witnesses() {
    let w = find_smallest_witnesses();
    println!("=== SMALLEST BINARY WITNESSES (EXHAUSTIVE n = 2..=12, ALL PRIMARIES) ===");
    println!("mark_width_violations={}", w.mark_width_violations);
    let show_pair = |label: &str, opt: &Option<cells_step_outcome_lookahead::census::DivergencePair>| {
        if let Some(d) = opt {
            println!(
                "[{label}] min_n={} step={} loaded=(ra={}, rb={}, a_mark={}, b_mark={}):\n  col1={:?} p1={} -> next={:?} (ra'={}, rb'={})\n  col2={:?} p2={} -> next={:?} (ra'={}, rb'={})",
                d.n, d.step, d.ra, d.rb, d.a_mark, d.b_mark,
                d.ll1, d.p1, d.next1, d.next_ra1, d.next_rb1,
                d.ll2, d.p2, d.next2, d.next_ra2, d.next_rb2,
            );
        } else {
            println!("[{label}] NOT FOUND");
        }
    };
    show_pair("T-NO (missing ra' & rb', 3 loads)", &w.tie_no_alias_pair);
    show_pair("T-TA (na==ts, missing rb', 2 dep loads)", &w.tie_top_alias_pair);
    show_pair("T-BA (nb==bs, missing ra', 1 load)", &w.tie_bot_alias_pair);
    show_pair("A-NO (ra>rb, missing rb', 2 dep loads)", &w.top_no_alias_pair);
    show_pair("B-NO (rb>ra, missing ra', 1 load)", &w.bot_no_alias_pair);

    let show_single = |label: &str, opt: &Option<cells_step_outcome_lookahead::census::SingleWitness>| {
        if let Some(s) = opt {
            println!(
                "[{label}] min_n={} col={:?} p={} ({})",
                s.ll.len(),
                s.ll,
                s.p,
                s.detail
            );
        } else {
            println!("[{label}] NOT FOUND");
        }
    };
    show_single("T-DD (zero-load double-alias tie -> terminal)", &w.tie_double_alias_terminal);
    show_single("A-AL-k1 (zero-load top self-alias k=1)", &w.top_self_alias_k1);
    show_single("A-AL-kge2 (zero-load top self-alias k>=2)", &w.top_self_alias_kge2);
    show_single("B-AL-k1 (zero-load bot self-alias k=1)", &w.bot_self_alias_k1);
    show_single("B-AL-kge2 (zero-load bot self-alias k>=2)", &w.bot_self_alias_kge2);
    show_single("T-TA-stale (na==ts stale mem before tie write)", &w.tie_top_alias_stale);
    show_single("T-BA-stale (nb==bs stale mem before tie write)", &w.tie_bot_alias_stale);
    show_single("NonMarkedSelfMatch (multi-cycle skip)", &w.non_marked_self_match);
}

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks_bz2(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut agg_e = EagerLookaheadCensus::default();
    let mut agg_l = LazyLookaheadCensus::default();
    let mut lines = Vec::new();
    lines.push(
        "block\tn\tletters\tcells\tties\ttop_wins\tbot_wins\ttie_dd\ttie_ta\ttie_ta_stale\ttie_ba\ttie_ba_stale\ttie_no\ttop_al_k1\ttop_al_k2\ttop_no\tbot_al_k1\tbot_al_k2\tbot_no\tmark_tie\tmark_top_lose\tmark_bot_lose\tterm_sm\tnonmark_sm\tlazy_fresh\tlazy_t_slot\tlazy_t_tag\tlazy_t_raw\tlazy_b_slot\tlazy_b_tag\tlazy_b_raw"
            .to_string(),
    );

    for b in &blocks {
        kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let e = kern.census_lookahead_eager(b.n, &mut out, None).unwrap();
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let l = kern.census_lookahead_lazy(b.n, &mut out).unwrap();
        assert_eq!(e.cells, l.cells, "block {} cells mismatch", b.idx);
        assert_eq!(e.mark_width_violations, 0, "block {} mark width != 1", b.idx);
        assert_eq!(
            e.ties,
            e.tie_double_alias + e.tie_top_alias + e.tie_bot_alias + e.tie_no_alias
        );
        assert_eq!(
            e.top_wins,
            e.top_self_alias_k1 + e.top_self_alias_kge2 + e.top_no_alias
        );
        assert_eq!(
            e.bot_wins,
            e.bot_self_alias_k1 + e.bot_self_alias_kge2 + e.bot_no_alias
        );
        assert_eq!(e.cells, e.ties + e.top_wins + e.bot_wins);
        agg_e.add(&e);
        agg_l.add(&l);

        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx, b.n, e.letters, e.cells, e.ties, e.top_wins, e.bot_wins,
            e.tie_double_alias, e.tie_top_alias, e.tie_top_alias_stale,
            e.tie_bot_alias, e.tie_bot_alias_stale, e.tie_no_alias,
            e.top_self_alias_k1, e.top_self_alias_kge2, e.top_no_alias,
            e.bot_self_alias_k1, e.bot_self_alias_kge2, e.bot_no_alias,
            e.mark_cuts_tie, e.mark_cuts_top_loser, e.mark_cuts_bot_loser,
            e.terminal_self_matches, e.non_marked_self_matches,
            l.fresh_entries, l.fresh_top_slot, l.fresh_top_stream_tag, l.fresh_top_stream_raw,
            l.fresh_bot_slot, l.fresh_bot_stream_tag, l.fresh_bot_stream_raw,
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, lines.join("\n") + "\n").unwrap();
    }

    let pct = |x: u64, d: u64| 100.0 * (x as f64) / (d.max(1) as f64);
    println!("=== T96 LOOKAHEAD CENSUS: {} ({} blocks, min_rows={}) ===", path.display(), blocks.len(), min_rows);
    println!("letters={} cells={} ties={} ({:.2}%) top_wins={} ({:.2}%) bot_wins={} ({:.2}%)",
        agg_e.letters, agg_e.cells,
        agg_e.ties, pct(agg_e.ties, agg_e.cells),
        agg_e.top_wins, pct(agg_e.top_wins, agg_e.cells),
        agg_e.bot_wins, pct(agg_e.bot_wins, agg_e.cells));
    println!("Zero-load next-outcome computable: {} ({:.5}% of cells):",
        agg_e.zero_load_transitions(), pct(agg_e.zero_load_transitions(), agg_e.cells));
    println!("  T-DD (double-alias tie -> terminal): {}", agg_e.tie_double_alias);
    println!("  A-AL (top self-alias k=1 / k>=2):    {} / {}", agg_e.top_self_alias_k1, agg_e.top_self_alias_kge2);
    println!("  B-AL (bot self-alias k=1 / k>=2):    {} / {}", agg_e.bot_self_alias_k1, agg_e.bot_self_alias_kge2);
    println!("Missing-load transitions: {} ({:.5}% of cells):",
        agg_e.cells - agg_e.zero_load_transitions(), pct(agg_e.cells - agg_e.zero_load_transitions(), agg_e.cells));
    println!("  T-NO (3 loads: ra' & rb'): {} ({:.2}% of cells, {:.2}% of ties)",
        agg_e.tie_no_alias, pct(agg_e.tie_no_alias, agg_e.cells), pct(agg_e.tie_no_alias, agg_e.ties));
    println!("  T-TA (2 dep loads: rb'):   {} ({:.3}% of cells; stale_mem_before_write={})",
        agg_e.tie_top_alias, pct(agg_e.tie_top_alias, agg_e.cells), agg_e.tie_top_alias_stale);
    println!("  T-BA (1 load: ra'):        {} ({:.3}% of cells; stale_mem_before_write={})",
        agg_e.tie_bot_alias, pct(agg_e.tie_bot_alias, agg_e.cells), agg_e.tie_bot_alias_stale);
    println!("  A-NO (2 dep loads: rb'):   {} ({:.2}% of cells)", agg_e.top_no_alias, pct(agg_e.top_no_alias, agg_e.cells));
    println!("  B-NO (1 load: ra'):        {} ({:.2}% of cells)", agg_e.bot_no_alias, pct(agg_e.bot_no_alias, agg_e.cells));
    println!("Phase exits: top->tie={} top->bot={} | bot->tie={} bot->top={}",
        agg_e.top_exit_tie, agg_e.top_exit_flip_bot, agg_e.bot_exit_tie, agg_e.bot_exit_flip_top);
    println!("Marks & self-matches: tie={} top_loser={} bot_loser={} width_violations={} terminal={} non_marked={}",
        agg_e.mark_cuts_tie, agg_e.mark_cuts_top_loser, agg_e.mark_cuts_bot_loser,
        agg_e.mark_width_violations, agg_e.terminal_self_matches, agg_e.non_marked_self_matches);
    println!("Lazy 'fresh ({} entries):", agg_l.fresh_entries);
    println!("  top: slot={} ({:.2}%) stream_tag={} ({:.2}%) stream_raw={} ({:.2}%)",
        agg_l.fresh_top_slot, pct(agg_l.fresh_top_slot, agg_l.fresh_entries),
        agg_l.fresh_top_stream_tag, pct(agg_l.fresh_top_stream_tag, agg_l.fresh_entries),
        agg_l.fresh_top_stream_raw, pct(agg_l.fresh_top_stream_raw, agg_l.fresh_entries));
    println!("  bot: slot={} ({:.2}%) stream_tag={} ({:.2}%) stream_raw={} ({:.2}%)",
        agg_l.fresh_bot_slot, pct(agg_l.fresh_bot_slot, agg_l.fresh_entries),
        agg_l.fresh_bot_stream_tag, pct(agg_l.fresh_bot_stream_tag, agg_l.fresh_entries),
        agg_l.fresh_bot_stream_raw, pct(agg_l.fresh_bot_stream_raw, agg_l.fresh_entries));
}

fn verify_file(path: &Path, min_rows: usize) -> (usize, u64) {
    let blocks = load_blocks_bz2(path, min_rows, true);
    let mut k0 = ProbeKernel::default();
    let mut k1 = ProbeKernel::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut total_cells = 0u64;

    for b in &blocks {
        // Eager three-way check against unchanged #2946 splice baseline + LF oracle + write_owned
        k0.slots(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        let hdr_e0 = k0.run_eager(EagerArm::SpliceBase, b.n, &mut out0).unwrap();
        let rules_e0 = k0.rule_bytes().to_vec();
        let arena_e0 = k0.arena_bytes().to_vec();
        k0.write_owned(hdr_e0.0, hdr_e0.1, b.n, &mut out0);
        assert_eq!(out0, b.expected, "eager_splice_base byte mismatch on block {}", b.idx);
        total_cells += hdr_e0.2 as u64;

        for &arm in EagerArm::CANDIDATES {
            k1.slots(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
            let hdr_e = k1.run_eager(arm, b.n, &mut out1).unwrap();
            assert_eq!(hdr_e, hdr_e0, "{} header mismatch on block {}", arm.name(), b.idx);
            assert_eq!(k1.rule_bytes(), rules_e0.as_slice(), "{} rules mismatch on block {}", arm.name(), b.idx);
            assert_eq!(k1.arena_bytes(), arena_e0.as_slice(), "{} arena mismatch on block {}", arm.name(), b.idx);
            k1.write_owned(hdr_e.0, hdr_e.1, b.n, &mut out1);
            assert_eq!(out1, b.expected, "{} bytes mismatch on block {}", arm.name(), b.idx);
        }

        // Lazy three-way check against unchanged #2946 lazy splice baseline + LF oracle + write_owned
        k0.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        let hdr_l0 = k0.run_lazy(LazyArm::SpliceBase, b.n, &mut out0).unwrap();
        let rules_l0 = k0.rule_bytes().to_vec();
        let arena_l0 = k0.arena_bytes().to_vec();
        let peak_l0 = k0.lazy_peak();
        k0.write_owned(hdr_l0.0, hdr_l0.1, b.n, &mut out0);
        assert_eq!(out0, b.expected, "lazy_splice_base byte mismatch on block {}", b.idx);

        for &arm in LazyArm::CANDIDATES {
            k1.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
            let hdr_l = k1.run_lazy(arm, b.n, &mut out1).unwrap();
            assert_eq!(hdr_l, hdr_l0, "{} header mismatch on block {}", arm.name(), b.idx);
            assert_eq!(k1.lazy_peak(), peak_l0, "{} lz.peak mismatch on block {}", arm.name(), b.idx);
            assert_eq!(k1.rule_bytes(), rules_l0.as_slice(), "{} rules mismatch on block {}", arm.name(), b.idx);
            assert_eq!(k1.arena_bytes(), arena_l0.as_slice(), "{} arena mismatch on block {}", arm.name(), b.idx);
            k1.write_owned(hdr_l.0, hdr_l.1, b.n, &mut out1);
            assert_eq!(out1, b.expected, "{} bytes mismatch on block {}", arm.name(), b.idx);
        }
    }
    (blocks.len(), total_cells)
}

fn run_bench(path: &Path, rounds: usize, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks_bz2(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut tsv_lines = Vec::new();
    tsv_lines.push("family\tarm\tmedian_ms\tmin_ms\tmax_ms\tratio_median\tratio_min\tratio_max\trounds_faster\trounds".to_string());

    // 1. Eager family interleaved paired timing
    let e_arms = EagerArm::ALL;
    let mut e_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); e_arms.len()];
    // Warmup
    for &arm in e_arms {
        for b in &blocks {
            kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
            let res = kern.run_eager(arm, b.n, &mut out).unwrap();
            black_box(res);
        }
    }
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..e_arms.len()).collect();
        order.rotate_left(r % e_arms.len());
        if r % 2 == 1 {
            order.reverse();
        }
        for &ai in &order {
            let arm = e_arms[ai];
            let mut sum_ns = 0u128;
            let mut fold = 0u64;
            for b in &blocks {
                kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
                let t0 = Instant::now();
                let (w, l, c) = kern.run_eager(arm, b.n, &mut out).unwrap();
                sum_ns += t0.elapsed().as_nanos();
                fold = fold.wrapping_add((w as u64) ^ ((l as u64) << 1) ^ (c as u64));
            }
            black_box(fold);
            e_ms[ai].push(sum_ns as f64 / 1e6);
        }
    }

    // 2. Lazy family interleaved paired timing
    let l_arms = LazyArm::ALL;
    let mut l_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); l_arms.len()];
    for &arm in l_arms {
        for b in &blocks {
            kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
            let res = kern.run_lazy(arm, b.n, &mut out).unwrap();
            black_box(res);
        }
    }
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..l_arms.len()).collect();
        order.rotate_left(r % l_arms.len());
        if r % 2 == 1 {
            order.reverse();
        }
        for &ai in &order {
            let arm = l_arms[ai];
            let mut sum_ns = 0u128;
            let mut fold = 0u64;
            for b in &blocks {
                kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
                let t0 = Instant::now();
                let (w, l, c) = kern.run_lazy(arm, b.n, &mut out).unwrap();
                sum_ns += t0.elapsed().as_nanos();
                fold = fold.wrapping_add((w as u64) ^ ((l as u64) << 1) ^ (c as u64));
            }
            black_box(fold);
            l_ms[ai].push(sum_ns as f64 / 1e6);
        }
    }

    let median = |vals: &[f64]| -> f64 {
        let mut s = vals.to_vec();
        s.sort_by(|a, b| a.total_cmp(b));
        if s.len() % 2 == 1 {
            s[s.len() / 2]
        } else {
            0.5 * (s[s.len() / 2 - 1] + s[s.len() / 2])
        }
    };

    println!("=== INTERLEAVED CONTAINER BENCH ({} blocks, {} rounds, 2-vCPU VM - NOT i9) ===", blocks.len(), rounds);
    for (family, names, data) in [
        ("eager", e_arms.iter().map(|a| a.name()).collect::<Vec<_>>(), &e_ms),
        ("lazy", l_arms.iter().map(|a| a.name()).collect::<Vec<_>>(), &l_ms),
    ] {
        println!("\n[{family}]");
        let base = &data[0];
        for (i, name) in names.iter().enumerate() {
            let vals = &data[i];
            let med = median(vals);
            let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let ratios: Vec<f64> = vals.iter().zip(base.iter()).map(|(a, b)| a / b).collect();
            let r_med = median(&ratios);
            let r_min = ratios.iter().copied().fold(f64::INFINITY, f64::min);
            let r_max = ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let faster = ratios.iter().filter(|&&r| r < 1.0).count();
            println!(
                "  {:<26} med={:7.2} ms [{:7.2}, {:7.2}]  paired={:.4}x [{:.4}, {:.4}]  faster={}/{}",
                name, med, min, max, r_med, r_min, r_max, faster, rounds
            );
            tsv_lines.push(format!(
                "{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.5}\t{:.5}\t{:.5}\t{}\t{}",
                family, name, med, min, max, r_med, r_min, r_max, faster, rounds
            ));
        }
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }
}

fn run_callgrind_target(arm_name: &str, path: &Path, every: usize, min_rows: usize) {
    let blocks = if path.extension().and_then(|s| s.to_str()) == Some("bin") {
        load_blocks_cache(path)
    } else {
        load_blocks_bz2(path, min_rows, false)
            .into_iter()
            .step_by(every.max(1))
            .collect()
    };
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut total_cells = 0usize;
    let mut fold = 0u64;

    if let Some(arm) = EagerArm::from_name(arm_name) {
        for b in &blocks {
            kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
            let (w, l, c) = kern.run_eager(arm, b.n, &mut out).unwrap();
            total_cells += c;
            fold = fold.wrapping_mul(1315423911).wrapping_add((w as u64) ^ ((l as u64) << 1));
        }
    } else if let Some(arm) = LazyArm::from_name(arm_name) {
        for b in &blocks {
            kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
            let (w, l, c) = kern.run_lazy(arm, b.n, &mut out).unwrap();
            total_cells += c;
            fold = fold.wrapping_mul(1315423911).wrapping_add((w as u64) ^ ((l as u64) << 1));
        }
    } else {
        panic!("unknown arm: {arm_name}");
    }
    black_box(fold);
    println!(
        "arm={} blocks={} cells={} fold={}",
        arm_name,
        blocks.len(),
        total_cells,
        fold
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: cells-step-outcome-lookahead <witnesses|census|verify|bench|dump-cache|callgrind-target> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "witnesses" => run_witnesses(),
        "census" => {
            let path = Path::new(&args[2]);
            let min_rows: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(65536);
            let tsv = args.get(4).map(Path::new);
            run_census(path, min_rows, tsv);
        }
        "verify" => {
            let path = Path::new(&args[2]);
            let min_rows: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
            let (nblocks, cells) = verify_file(path, min_rows);
            let n_arms = EagerArm::ALL.len() + LazyArm::ALL.len();
            println!("VERIFY PASS: {} ({} blocks, {} cells) across all {} arms (three-way bit-exact)", path.display(), nblocks, cells, n_arms);
        }
        "bench" => {
            let path = Path::new(&args[2]);
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            let min_rows: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(65536);
            let tsv = args.get(5).map(Path::new);
            run_bench(path, rounds, min_rows, tsv);
        }
        "dump-cache" => {
            let bz2 = Path::new(&args[2]);
            let out = Path::new(&args[3]);
            let every: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(10);
            let min_rows: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(65536);
            dump_cache(bz2, out, every, min_rows);
        }
        "callgrind-target" => {
            let arm = &args[2];
            let path = Path::new(&args[3]);
            let every: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(10);
            let min_rows: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(65536);
            run_callgrind_target(arm, path, every, min_rows);
        }
        other => panic!("unknown subcommand: {other}"),
    }
}
