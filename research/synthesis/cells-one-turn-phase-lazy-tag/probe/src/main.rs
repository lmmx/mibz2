#![forbid(unsafe_code)]

mod btree_phase;
mod grammar;
mod scalar;
mod splay_phase;

use btree_phase::{BTreePhase, BTreeStats};
use grammar::{
    letters_from_column, letters_from_records, write_sharing_owned, Letter, WriterStats,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{Cells, InverseBwt, LazyCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::Kernels;
use scalar::{ScalarState, ScalarStats};
use splay_phase::{PhaseEvent, SplayPhase, SplayStats};
use std::path::Path;
use std::time::Instant;

struct WikidataBlock {
    window: String,
    index: usize,
    n: usize,
    p: u32,
    runs_obj: Runs,
    letters: Vec<Letter>,
    cells_admitted: bool,
    lazy_admitted: bool,
}

fn load_wikidata_windows(dir: &Path, range: std::ops::RangeInclusive<usize>) -> Vec<WikidataBlock> {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    for w_idx in range {
        let path = dir.join(format!("w{:02}.bin", w_idx));
        let data = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {}", path.display(), e));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("no block magic in window");
        let mut bit = first;
        let mut level = 9u32;
        let mut syms = Vec::new();
        let mut blk_in_win = 0usize;
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let mut runs_obj = Runs::default();
                    let n = runs::front(&b, &mut runs_obj, k).expect("runs::front");
                    let recs = runs_obj.records();
                    let letters = letters_from_records(recs, n, b.orig_ptr);
                    let cells_admitted = recs.len() * 10 < n && recs.len() * 64 >= n;
                    let lazy_admitted = recs.len() * 20 < n * 3 && recs.len() * 64 >= n;
                    blocks.push(WikidataBlock {
                        window: format!("w{:02}", w_idx),
                        index: blk_in_win,
                        n,
                        p: b.orig_ptr,
                        runs_obj,
                        letters,
                        cells_admitted,
                        lazy_admitted,
                    });
                    blk_in_win += 1;
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((err, _)) => panic!("w{:02}: decode error at bit {}: {}", w_idx, bit, err),
            }
        }
    }
    blocks
}

fn check_column_full(ll: &[u8], p: u32, check_geometry: bool) {
    let n = ll.len();
    let letters = letters_from_column(ll, p);

    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut ref_out = vec![0xA5u8; n];
    let mut seg = Segmented::default();
    seg.invert(ll, &counts, p, &mut ref_out);

    let mut scalar = ScalarState::new(&letters);
    let mut splay = SplayPhase::new(&letters);
    let mut bt_u = BTreePhase::<false>::new(&letters);
    let mut bt_f = BTreePhase::<true>::new(&letters);

    let (scalar_root, splay_root, btu_root, btf_root) = if check_geometry {
        let init_snap = scalar.snapshot();
        assert_eq!(splay.snapshot(), init_snap);
        assert_eq!(bt_u.snapshot(), init_snap);
        assert_eq!(bt_f.snapshot(), init_snap);
        loop {
            let ev_sp = splay.step_phase();
            let ev_bu = bt_u.step_phase();
            let ev_bf = bt_f.step_phase();
            match (ev_sp, ev_bu, ev_bf) {
                (
                    PhaseEvent::ClosedMarked(ws),
                    PhaseEvent::ClosedMarked(wbu),
                    PhaseEvent::ClosedMarked(wbf),
                ) => {
                    let sw = scalar.step_one().expect("scalar must close marked");
                    break (sw, ws, wbu, wbf);
                }
                (a, b, c) => {
                    assert_eq!(a, b, "splay vs btree_u mismatch on n={n}, p={p}");
                    assert_eq!(a, c, "splay vs btree_f mismatch on n={n}, p={p}");
                    match a {
                        PhaseEvent::ClosedUnmarked
                        | PhaseEvent::ScalarTie
                        | PhaseEvent::ScalarMark => {
                            assert!(scalar.step_one().is_none(), "scalar closed early");
                        }
                        PhaseEvent::TopPhase { k } | PhaseEvent::BotPhase { k } => {
                            for step in 0..k {
                                assert!(scalar.step_one().is_none(), "scalar closed at {step}/{k}");
                            }
                        }
                        PhaseEvent::ClosedMarked(_) => unreachable!(),
                    }
                    let snap = scalar.snapshot();
                    assert_eq!(
                        splay.snapshot(),
                        snap,
                        "splay geometry mismatch after {a:?}"
                    );
                    assert_eq!(
                        bt_u.snapshot(),
                        snap,
                        "btree_u geometry mismatch after {a:?}"
                    );
                    assert_eq!(
                        bt_f.snapshot(),
                        snap,
                        "btree_f geometry mismatch after {a:?}"
                    );
                }
            }
        }
    } else {
        (
            scalar.run_to_end(),
            splay.run_to_end(),
            bt_u.run_to_end(),
            bt_f.run_to_end(),
        )
    };

    let mut pos_buf = Vec::new();
    for (name, g, root) in [
        ("scalar", &mut scalar.grammar, scalar_root),
        ("splay", &mut splay.grammar, splay_root),
        ("btree_u", &mut bt_u.grammar, btu_root),
        ("btree_f", &mut bt_f.grammar, btf_root),
    ] {
        let mut out = vec![0xA5u8; n];
        write_sharing_owned(g, root, n, &mut out, &mut pos_buf);
        assert_eq!(out, ref_out, "{name} output mismatch on n={n}, p={p}");
    }
}

fn verify_exhaustive() {
    let mut bin_cases = 0usize;
    for n in 1..=10usize {
        let total = 1usize << n;
        let mut ll = vec![0u8; n];
        for mask in 0..total {
            for i in 0..n {
                ll[i] = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
            }
            for p in 0..n as u32 {
                check_column_full(&ll, p, true);
                bin_cases += 1;
            }
        }
    }
    println!("[PASS] Exhaustive binary n=1..=10: {bin_cases} (ll, p) cases — all 4 variants 0 geometry/byte mismatches");

    let mut tern_cases = 0usize;
    for n in 1..=7usize {
        let total = 3usize.pow(n as u32);
        let mut ll = vec![0u8; n];
        for mut code in 0..total {
            for i in 0..n {
                ll[i] = b'a' + (code % 3) as u8;
                code /= 3;
            }
            for p in 0..n as u32 {
                check_column_full(&ll, p, true);
                tern_cases += 1;
            }
        }
    }
    println!("[PASS] Exhaustive ternary n=1..=7: {tern_cases} (ll, p) cases — all 4 variants 0 geometry/byte mismatches");

    let mut adv_cases = 0usize;
    for k in [5, 17, 64, 200] {
        let mut ll = Vec::with_capacity(2 * k + 1);
        for _ in 0..k {
            ll.push(b'a');
            ll.push(b'b');
        }
        ll.push(b'a');
        for p in [0, 1, k as u32, (2 * k) as u32] {
            check_column_full(&ll, p, k <= 64);
            adv_cases += 1;
        }
    }
    let mut tm = vec![b'a'];
    for _ in 0..9 {
        let inv: Vec<u8> = tm
            .iter()
            .map(|&c| if c == b'a' { b'b' } else { b'a' })
            .collect();
        tm.extend_from_slice(&inv);
    }
    for p in [0, 1, 7, 127, 255, 511] {
        check_column_full(&tm, p, true);
        adv_cases += 1;
    }
    {
        let mut ll = Vec::new();
        ll.extend(std::iter::repeat_n(b'z', 500));
        for i in 0..350usize {
            ll.push(b'a' + (i % 20) as u8);
        }
        ll.extend(std::iter::repeat_n(b'a', 450));
        for p in [0, 250, 499, 500, 675, 850, (ll.len() - 1) as u32] {
            check_column_full(&ll, p, true);
            adv_cases += 1;
        }
    }
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for alpha in [2u8, 4, 16, 64] {
        for _ in 0..25 {
            let n = 64 + (next_u64() as usize % 300);
            let mut ll = Vec::with_capacity(n);
            while ll.len() < n {
                let c = (next_u64() as u8) % alpha;
                let run = 1 + (next_u64() as usize % 12);
                for _ in 0..run.min(n - ll.len()) {
                    ll.push(c);
                }
            }
            let p = (next_u64() as u32) % (n as u32);
            check_column_full(&ll, p, true);
            adv_cases += 1;
        }
    }
    println!("[PASS] Adversarial & random suite: {adv_cases} cases — all 4 variants 0 geometry/byte mismatches");
}

fn verify_wikidata(blocks: &[WikidataBlock]) {
    let k = Kernels::detect();
    let mut shipped = LazyCells::default();
    let mut pos_buf = Vec::new();
    let mut ref_out = Vec::new();
    let mut out = Vec::new();

    for (idx, b) in blocks.iter().enumerate() {
        ref_out.clear();
        ref_out.resize(b.n, 0xA5);
        assert!(shipped.invert_runs(&b.runs_obj, b.n, b.p, &mut ref_out, k));

        let mut sc = ScalarState::new(&b.letters);
        let sc_root = sc.run_to_end();
        out.clear();
        out.resize(b.n, 0xA5);
        write_sharing_owned(&mut sc.grammar, sc_root, b.n, &mut out, &mut pos_buf);
        assert_eq!(out, ref_out, "scalar mismatch on {}#{}", b.window, b.index);

        let mut sp = SplayPhase::new(&b.letters);
        let sp_root = sp.run_to_end();
        out.clear();
        out.resize(b.n, 0xA5);
        write_sharing_owned(&mut sp.grammar, sp_root, b.n, &mut out, &mut pos_buf);
        assert_eq!(out, ref_out, "splay mismatch on {}#{}", b.window, b.index);

        let mut bu = BTreePhase::<false>::new(&b.letters);
        let bu_root = bu.run_to_end();
        out.clear();
        out.resize(b.n, 0xA5);
        write_sharing_owned(&mut bu.grammar, bu_root, b.n, &mut out, &mut pos_buf);
        assert_eq!(out, ref_out, "btree_u mismatch on {}#{}", b.window, b.index);

        let mut bf = BTreePhase::<true>::new(&b.letters);
        let bf_root = bf.run_to_end();
        out.clear();
        out.resize(b.n, 0xA5);
        write_sharing_owned(&mut bf.grammar, bf_root, b.n, &mut out, &mut pos_buf);
        assert_eq!(out, ref_out, "btree_f mismatch on {}#{}", b.window, b.index);

        if (idx + 1) % 100 == 0 || idx + 1 == blocks.len() {
            println!(
                "  verified {}/{} Wikidata blocks (all 4 variants)...",
                idx + 1,
                blocks.len()
            );
        }
    }
    println!("[PASS] All {}/{} real Wikidata blocks byte-exact across Scalar, SplayPhase, BTreePhase<uniform>, and BTreePhase<fast-k1> (pre-poisoned 0xA5)", blocks.len(), blocks.len());
}

fn add_writer(dst: &mut WriterStats, src: WriterStats) {
    dst.rules_total += src.rules_total;
    dst.rules_visited += src.rules_visited;
    dst.arena_writes += src.arena_writes;
    dst.deferred_copies += src.deferred_copies;
    dst.copy_bytes += src.copy_bytes;
    dst.scan_ns += src.scan_ns;
    dst.copy_ns += src.copy_ns;
}

fn add_bt(dst: &mut BTreeStats, src: BTreeStats) {
    dst.elementary_steps += src.elementary_steps;
    dst.phases_executed += src.phases_executed;
    dst.phases_k_ge_2 += src.phases_k_ge_2;
    dst.steps_in_k_ge_2 += src.steps_in_k_ge_2;
    dst.fast_k1_hits += src.fast_k1_hits;
    dst.scalar_ties += src.scalar_ties;
    dst.scalar_marks += src.scalar_marks;
    dst.closures += src.closures;
    dst.splits += src.splits;
    dst.joins += src.joins;
    dst.boundary_internal_hops += src.boundary_internal_hops;
    dst.boundary_leaf_scans += src.boundary_leaf_scans;
    dst.tag_applies += src.tag_applies;
    dst.internal_pushdowns += src.internal_pushdowns;
    dst.leaf_pushdowns += src.leaf_pushdowns;
    dst.leaf_word_concats += src.leaf_word_concats;
    dst.child_tag_copies += src.child_tag_copies;
    dst.child_tag_concats += src.child_tag_concats;
    dst.max_height = dst.max_height.max(src.max_height);
    dst.build_ns += src.build_ns;
    dst.induce_ns += src.induce_ns;
}

fn run_stats_and_bench(blocks: &[&WikidataBlock], label: &str) {
    let mut tot_n = 0u64;
    let mut tot_r = 0u64;

    let mut sc_sum = ScalarStats::default();
    let (mut sc_inline, mut sc_rules, mut sc_arena) = (0u64, 0u64, 0u64);
    let mut sc_w = WriterStats::default();

    let mut sp_sum = SplayStats::default();
    let (mut sp_inline, mut sp_rules, mut sp_arena, mut sp_tag_comp, mut sp_tag_rules) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut sp_w = WriterStats::default();

    let mut bu_sum = BTreeStats::default();
    let (mut bu_inline, mut bu_rules, mut bu_arena, mut bu_tag_comp, mut bu_tag_rules) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut bu_w = WriterStats::default();

    let mut bf_sum = BTreeStats::default();
    let (mut bf_inline, mut bf_rules, mut bf_arena, mut bf_tag_comp, mut bf_tag_rules) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut bf_w = WriterStats::default();

    let mut pos_buf = Vec::new();
    let mut out = Vec::new();

    for &b in blocks {
        tot_n += b.n as u64;
        tot_r += b.letters.len() as u64;

        let mut sc = ScalarState::new(&b.letters);
        let sc_root = sc.run_to_end();
        let sw = write_sharing_owned(&mut sc.grammar, sc_root, b.n, &mut out, &mut pos_buf);
        sc_sum.steps += sc.stats.steps;
        sc_sum.closures += sc.stats.closures;
        sc_sum.ties += sc.stats.ties;
        sc_sum.marked_steps += sc.stats.marked_steps;
        sc_sum.top_wins += sc.stats.top_wins;
        sc_sum.bot_wins += sc.stats.bot_wins;
        sc_sum.build_ns += sc.stats.build_ns;
        sc_sum.induce_ns += sc.stats.induce_ns;
        sc_inline += sc.grammar.inline_births;
        sc_rules += sc.grammar.rule_births;
        sc_arena += (sc.grammar.arena.len() - 256) as u64;
        add_writer(&mut sc_w, sw);

        let mut sp = SplayPhase::new(&b.letters);
        let sp_root = sp.run_to_end();
        let pw = write_sharing_owned(&mut sp.grammar, sp_root, b.n, &mut out, &mut pos_buf);
        sp_sum.elementary_steps += sp.stats.elementary_steps;
        sp_sum.phases_executed += sp.stats.phases_executed;
        sp_sum.phases_k_ge_2 += sp.stats.phases_k_ge_2;
        sp_sum.steps_in_k_ge_2 += sp.stats.steps_in_k_ge_2;
        sp_sum.scalar_ties += sp.stats.scalar_ties;
        sp_sum.scalar_marks += sp.stats.scalar_marks;
        sp_sum.closures += sp.stats.closures;
        sp_sum.splays += sp.stats.splays;
        sp_sum.rotations += sp.stats.rotations;
        sp_sum.boundary_hops += sp.stats.boundary_hops;
        sp_sum.tag_applies += sp.stats.tag_applies;
        sp_sum.tag_pushdowns += sp.stats.tag_pushdowns;
        sp_sum.tag_word_concats += sp.stats.tag_word_concats;
        sp_sum.tag_child_copies += sp.stats.tag_child_copies;
        sp_sum.tag_child_concats += sp.stats.tag_child_concats;
        sp_sum.build_ns += sp.stats.build_ns;
        sp_sum.induce_ns += sp.stats.induce_ns;
        sp_inline += sp.grammar.inline_births;
        sp_rules += sp.grammar.rule_births;
        sp_arena += (sp.grammar.arena.len() - 256) as u64;
        sp_tag_comp += sp.grammar.tag_compositions;
        sp_tag_rules += sp.grammar.tag_rule_births;
        add_writer(&mut sp_w, pw);

        let mut bu = BTreePhase::<false>::new(&b.letters);
        let bu_root = bu.run_to_end();
        let buw = write_sharing_owned(&mut bu.grammar, bu_root, b.n, &mut out, &mut pos_buf);
        add_bt(&mut bu_sum, bu.stats);
        bu_inline += bu.grammar.inline_births;
        bu_rules += bu.grammar.rule_births;
        bu_arena += (bu.grammar.arena.len() - 256) as u64;
        bu_tag_comp += bu.grammar.tag_compositions;
        bu_tag_rules += bu.grammar.tag_rule_births;
        add_writer(&mut bu_w, buw);

        let mut bf = BTreePhase::<true>::new(&b.letters);
        let bf_root = bf.run_to_end();
        let bfw = write_sharing_owned(&mut bf.grammar, bf_root, b.n, &mut out, &mut pos_buf);
        add_bt(&mut bf_sum, bf.stats);
        bf_inline += bf.grammar.inline_births;
        bf_rules += bf.grammar.rule_births;
        bf_arena += (bf.grammar.arena.len() - 256) as u64;
        bf_tag_comp += bf.grammar.tag_compositions;
        bf_tag_rules += bf.grammar.tag_rule_births;
        add_writer(&mut bf_w, bfw);
    }

    assert_eq!(sc_sum.steps, sp_sum.elementary_steps);
    assert_eq!(sc_sum.steps, bu_sum.elementary_steps);
    assert_eq!(sc_sum.steps, bf_sum.elementary_steps);

    let s = sc_sum.steps as f64;
    let r = tot_r as f64;
    let tot_ops = (sp_sum.phases_executed + sp_sum.scalar_ties + sp_sum.scalar_marks) as f64;

    println!("\n======================================================================");
    println!("WORK & COST BREAKDOWN: {label}");
    println!(
        "  blocks={}, decoded={:.2} MB, letters r={}, elementary steps S={} ({:.3} r)",
        blocks.len(),
        tot_n as f64 / 1e6,
        tot_r,
        sc_sum.steps,
        s / r
    );
    println!("======================================================================");
    println!("Phase structure:");
    println!("  outer ops = {} ({:.3} S): phases={} (k>=2: {}, covering {} steps = {:.1}% S; k=1: {}), ties={} ({:.1}% S), marks={}, closures={}",
        tot_ops as u64, tot_ops / s,
        sp_sum.phases_executed, sp_sum.phases_k_ge_2, sp_sum.steps_in_k_ge_2,
        100.0 * sp_sum.steps_in_k_ge_2 as f64 / s,
        sp_sum.phases_executed - sp_sum.phases_k_ge_2,
        sp_sum.scalar_ties, 100.0 * sp_sum.scalar_ties as f64 / s,
        sp_sum.scalar_marks, sp_sum.closures);

    println!("\n1. Locator maintenance counters:");
    println!("  SplayPhase:        splays={} ({:.2}/op), rotations={} ({:.2}/splay, {:.2}/S), boundary_hops={} ({:.2}/phase)",
        sp_sum.splays, sp_sum.splays as f64 / tot_ops,
        sp_sum.rotations, sp_sum.rotations as f64 / sp_sum.splays as f64,
        sp_sum.rotations as f64 / s,
        sp_sum.boundary_hops, sp_sum.boundary_hops as f64 / sp_sum.phases_executed as f64);
    println!("  BTreePhase<unif>:  max_h={}, splits={} ({:.2}/op), joins={} ({:.2}/op), bnd_int_hops={} ({:.2}/phase), bnd_leaf_scans={}",
        bu_sum.max_height, bu_sum.splits, bu_sum.splits as f64 / tot_ops,
        bu_sum.joins, bu_sum.joins as f64 / tot_ops,
        bu_sum.boundary_internal_hops, bu_sum.boundary_internal_hops as f64 / bu_sum.phases_executed as f64,
        bu_sum.boundary_leaf_scans);
    println!("  BTreePhase<fast>:  max_h={}, splits={} ({:.2}/op), joins={} ({:.2}/op), fast_k1={}, bnd_int_hops={}, bnd_leaf_scans={}",
        bf_sum.max_height, bf_sum.splits, bf_sum.splits as f64 / tot_ops,
        bf_sum.joins, bf_sum.joins as f64 / tot_ops,
        bf_sum.fast_k1_hits, bf_sum.boundary_internal_hops, bf_sum.boundary_leaf_scans);

    println!("\n2. Lazy-tag & grammar work (testing whether per-loser writes actually drop):");
    println!("  Scalar:            inline={} ({:.3} r), rules={} ({:.3} r), total_births={} ({:.3} r, {:.3} S), arena={:.2} MB",
        sc_inline, sc_inline as f64 / r, sc_rules, sc_rules as f64 / r,
        sc_inline + sc_rules, (sc_inline + sc_rules) as f64 / r, (sc_inline + sc_rules) as f64 / s,
        sc_arena as f64 / 1e6);
    println!("  SplayPhase:        tag_applies={} ({:.3} S), pushdowns={} ({:.3} S), word_concats={} ({:.3} S), child_copy={}, child_comp={} (tag_rules={})",
        sp_sum.tag_applies, sp_sum.tag_applies as f64 / s,
        sp_sum.tag_pushdowns, sp_sum.tag_pushdowns as f64 / s,
        sp_sum.tag_word_concats, sp_sum.tag_word_concats as f64 / s,
        sp_sum.tag_child_copies, sp_sum.tag_child_concats, sp_tag_rules);
    println!("                     inline={} ({:.3} r), rules={} ({:.3} r), total_births={} ({:.3} r, {:.3} S), arena={:.2} MB (tag_comp={})",
        sp_inline, sp_inline as f64 / r, sp_rules, sp_rules as f64 / r,
        sp_inline + sp_rules, (sp_inline + sp_rules) as f64 / r, (sp_inline + sp_rules) as f64 / s,
        sp_arena as f64 / 1e6, sp_tag_comp);
    println!("  BTreePhase<unif>:  tag_applies={} ({:.3} S), int_push={}, leaf_push={}, leaf_word_concats={} ({:.3} S), child_copy={}, child_comp={} (tag_rules={})",
        bu_sum.tag_applies, bu_sum.tag_applies as f64 / s,
        bu_sum.internal_pushdowns, bu_sum.leaf_pushdowns,
        bu_sum.leaf_word_concats, bu_sum.leaf_word_concats as f64 / s,
        bu_sum.child_tag_copies, bu_sum.child_tag_concats, bu_tag_rules);
    println!("                     inline={} ({:.3} r), rules={} ({:.3} r), total_births={} ({:.3} r, {:.3} S), arena={:.2} MB (tag_comp={})",
        bu_inline, bu_inline as f64 / r, bu_rules, bu_rules as f64 / r,
        bu_inline + bu_rules, (bu_inline + bu_rules) as f64 / r, (bu_inline + bu_rules) as f64 / s,
        bu_arena as f64 / 1e6, bu_tag_comp);
    println!("  BTreePhase<fast>:  tag_applies={} ({:.3} S), int_push={}, leaf_push={}, leaf_word_concats={} ({:.3} S), child_copy={}, child_comp={} (tag_rules={})",
        bf_sum.tag_applies, bf_sum.tag_applies as f64 / s,
        bf_sum.internal_pushdowns, bf_sum.leaf_pushdowns,
        bf_sum.leaf_word_concats, bf_sum.leaf_word_concats as f64 / s,
        bf_sum.child_tag_copies, bf_sum.child_tag_concats, bf_tag_rules);
    println!("                     inline={} ({:.3} r), rules={} ({:.3} r), total_births={} ({:.3} r, {:.3} S), arena={:.2} MB (tag_comp={})",
        bf_inline, bf_inline as f64 / r, bf_rules, bf_rules as f64 / r,
        bf_inline + bf_rules, (bf_inline + bf_rules) as f64 / r, (bf_inline + bf_rules) as f64 / s,
        bf_arena as f64 / 1e6, bf_tag_comp);

    println!("\n3. Sharing-aware one-scan writer expansion:");
    for (name, w) in [
        ("Scalar      ", sc_w),
        ("SplayPhase  ", sp_w),
        ("BTree<unif> ", bu_w),
        ("BTree<fast> ", bf_w),
    ] {
        println!("  {name}: rules_tot={}, visited={}, arena_wr={}, def_copies={}, copy_MB={:.2}, scan={:.1} ms, copy={:.1} ms, tot={:.1} ms",
            w.rules_total, w.rules_visited, w.arena_writes, w.deferred_copies,
            w.copy_bytes as f64 / 1e6, w.scan_ns as f64 / 1e6, w.copy_ns as f64 / 1e6,
            (w.scan_ns + w.copy_ns) as f64 / 1e6);
    }

    println!("\n4. Single-pass component timing (build / induce / writer = total ms):");
    let sc_tot = (sc_sum.build_ns + sc_sum.induce_ns + sc_w.scan_ns + sc_w.copy_ns) as f64 / 1e6;
    let sp_tot = (sp_sum.build_ns + sp_sum.induce_ns + sp_w.scan_ns + sp_w.copy_ns) as f64 / 1e6;
    let bu_tot = (bu_sum.build_ns + bu_sum.induce_ns + bu_w.scan_ns + bu_w.copy_ns) as f64 / 1e6;
    let bf_tot = (bf_sum.build_ns + bf_sum.induce_ns + bf_w.scan_ns + bf_w.copy_ns) as f64 / 1e6;
    println!("  Scalar (safe):      build={:5.1}, induce={:7.1}, writer={:5.1} => {:7.1} ms ({:.1} ns/S)",
        sc_sum.build_ns as f64 / 1e6, sc_sum.induce_ns as f64 / 1e6,
        (sc_w.scan_ns + sc_w.copy_ns) as f64 / 1e6, sc_tot, sc_sum.induce_ns as f64 / s);
    println!("  SplayPhase (safe):  build={:5.1}, induce={:7.1}, writer={:5.1} => {:7.1} ms ({:.2}x scalar, {:.1} ns/S)",
        sp_sum.build_ns as f64 / 1e6, sp_sum.induce_ns as f64 / 1e6,
        (sp_w.scan_ns + sp_w.copy_ns) as f64 / 1e6, sp_tot, sp_tot / sc_tot, sp_sum.induce_ns as f64 / s);
    println!("  BTree<unif> (safe): build={:5.1}, induce={:7.1}, writer={:5.1} => {:7.1} ms ({:.2}x scalar, {:.1} ns/S)",
        bu_sum.build_ns as f64 / 1e6, bu_sum.induce_ns as f64 / 1e6,
        (bu_w.scan_ns + bu_w.copy_ns) as f64 / 1e6, bu_tot, bu_tot / sc_tot, bu_sum.induce_ns as f64 / s);
    println!("  BTree<fast> (safe): build={:5.1}, induce={:7.1}, writer={:5.1} => {:7.1} ms ({:.2}x scalar, {:.1} ns/S)",
        bf_sum.build_ns as f64 / 1e6, bf_sum.induce_ns as f64 / 1e6,
        (bf_w.scan_ns + bf_w.copy_ns) as f64 / 1e6, bf_tot, bf_tot / sc_tot, bf_sum.induce_ns as f64 / s);

    // 5. Paired 3-round interleaved wall-time against shipped Cells & LazyCells
    let k = Kernels::detect();
    let rounds = 3usize;
    let (mut t_cells, mut t_lazy, mut t_scalar, mut t_splay, mut t_btu, mut t_btf) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let mut cells_k = Cells::default();
    let mut lazy_k = LazyCells::default();

    for _ in 0..rounds {
        let t0 = Instant::now();
        for &b in blocks {
            out.clear();
            cells_k.invert_runs(&b.runs_obj, b.n, b.p, &mut out, k);
        }
        t_cells.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for &b in blocks {
            out.clear();
            lazy_k.invert_runs(&b.runs_obj, b.n, b.p, &mut out, k);
        }
        t_lazy.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for &b in blocks {
            let mut sc = ScalarState::new(&b.letters);
            let root = sc.run_to_end();
            write_sharing_owned(&mut sc.grammar, root, b.n, &mut out, &mut pos_buf);
        }
        t_scalar.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for &b in blocks {
            let mut sp = SplayPhase::new(&b.letters);
            let root = sp.run_to_end();
            write_sharing_owned(&mut sp.grammar, root, b.n, &mut out, &mut pos_buf);
        }
        t_splay.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for &b in blocks {
            let mut bu = BTreePhase::<false>::new(&b.letters);
            let root = bu.run_to_end();
            write_sharing_owned(&mut bu.grammar, root, b.n, &mut out, &mut pos_buf);
        }
        t_btu.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        for &b in blocks {
            let mut bf = BTreePhase::<true>::new(&b.letters);
            let root = bf.run_to_end();
            write_sharing_owned(&mut bf.grammar, root, b.n, &mut out, &mut pos_buf);
        }
        t_btf.push(t0.elapsed().as_secs_f64() * 1e3);
    }
    let med = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };
    let mc = med(&mut t_cells);
    let ml = med(&mut t_lazy);
    let ms = med(&mut t_scalar);
    let mp = med(&mut t_splay);
    let mu = med(&mut t_btu);
    let mf = med(&mut t_btf);
    println!("\n5. Paired {rounds}-round medians ({label}):");
    println!("  shipped Cells:      {:7.1} ms  (1.00x)", mc);
    println!(
        "  shipped LazyCells:  {:7.1} ms  ({:.2}x Cells)",
        ml,
        ml / mc
    );
    println!(
        "  safe ScalarState:   {:7.1} ms  ({:.2}x Cells, {:.2}x Lazy)",
        ms,
        ms / mc,
        ms / ml
    );
    println!(
        "  safe SplayPhase:    {:7.1} ms  ({:.2}x Cells, {:.2}x Lazy, {:.2}x safe Scalar)",
        mp,
        mp / mc,
        mp / ml,
        mp / ms
    );
    println!(
        "  safe BTree<unif>:   {:7.1} ms  ({:.2}x Cells, {:.2}x Lazy, {:.2}x safe Scalar)",
        mu,
        mu / mc,
        mu / ml,
        mu / ms
    );
    println!(
        "  safe BTree<fast>:   {:7.1} ms  ({:.2}x Cells, {:.2}x Lazy, {:.2}x safe Scalar)",
        mf,
        mf / mc,
        mf / ml,
        mf / ms
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let win_dir = Path::new("windows/wikidata-20261019");

    if mode == "verify" || mode == "all" {
        verify_exhaustive();
        if win_dir.exists() {
            println!("Loading all 12 Wikidata windows (w00..w11)...");
            let all_blocks = load_wikidata_windows(win_dir, 0..=11);
            let full_cnt = all_blocks.iter().filter(|b| b.n >= 65536).count();
            println!(
                "Loaded {} total blocks ({} full blocks >= 65536 rows, {} tiny).",
                all_blocks.len(),
                full_cnt,
                all_blocks.len() - full_cnt
            );
            verify_wikidata(&all_blocks);
        }
    }

    if mode == "bench" || mode == "all" {
        if win_dir.exists() {
            println!("\nLoading held-out Wikidata windows (w06..w11)...");
            let heldout = load_wikidata_windows(win_dir, 6..=11);
            let full: Vec<&WikidataBlock> = heldout.iter().filter(|b| b.n >= 65536).collect();
            let cells_only: Vec<&WikidataBlock> =
                full.iter().copied().filter(|b| b.cells_admitted).collect();
            let lazy_only: Vec<&WikidataBlock> =
                full.iter().copied().filter(|b| b.lazy_admitted).collect();
            println!(
                "Held-out w06..w11 full blocks (>=65536 rows): {} total ({} Cells-admitted, {} LazyCells-admitted)",
                full.len(),
                cells_only.len(),
                lazy_only.len()
            );
            run_stats_and_bench(&cells_only, "held-out w06..w11 full Cells-admitted");
            run_stats_and_bench(&lazy_only, "held-out w06..w11 full LazyCells-admitted");
        }
    }
}
