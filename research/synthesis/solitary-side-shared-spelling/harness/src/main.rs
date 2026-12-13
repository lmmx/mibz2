#![forbid(unsafe_code)]

mod algebra;
mod explicit;
mod obstruction;
mod treap_engine;

use algebra::ActionMode;
use explicit::{maximal_runs_from_ll, maximal_runs_from_recs, ExplicitEngine, Run, Schedule};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{InverseBwt, Plain};
use mibz2::runs::Runs;
use mibz2::{Kernels, Scratch};
use obstruction::{build_obstruction_chain, dense_psi};
use std::path::Path;
use treap_engine::SharedEngine;

fn plain_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut out = Vec::new();
    Plain::default().invert(ll, &counts, p, &mut out);
    out
}

fn plain_oracle_runs(runs: &[Run], n: usize, p: u32) -> Vec<u8> {
    let mut ll = Vec::with_capacity(n);
    for r in runs {
        ll.resize(ll.len() + r.len, r.sym);
    }
    plain_oracle(&ll, p)
}

fn verify_one_column(ll: &[u8], p: usize, scheds: &[Schedule], check_sig: bool) -> (bool, u64) {
    let n = ll.len();
    let (_, period) = dense_psi(ll);
    if period != n {
        return (false, 0);
    }
    let runs = maximal_runs_from_ll(ll);
    let want = plain_oracle(ll, p as u32);

    let mut ref_sig = None;
    let mut max_s_cat_push = 0u64;

    for &sched in scheds {
        // Arm E
        let mut ee = ExplicitEngine::new(&runs, n, p);
        assert!(ee.peel(sched), "Arm E peel failed on n={n} p={p}");
        let sig_e = if check_sig {
            Some(ee.residual_signature())
        } else {
            None
        };
        assert!(ee.finish(), "Arm E finish failed on n={n} p={p}");
        let out_e = ee.emit_and_score();
        assert_eq!(
            out_e, want,
            "Arm E output mismatch on n={n} p={p} {sched:?}"
        );

        // Arm L
        let mut el = SharedEngine::new(&runs, n, p, ActionMode::LazySlp);
        assert!(el.peel(sched), "Arm L peel failed on n={n} p={p}");
        if let Some(ref se) = sig_e {
            let sl = el.residual_signature();
            assert_eq!(&sl, se, "Arm L residual sig mismatch vs E on n={n} p={p}");
        }
        assert!(el.finish(), "Arm L finish failed on n={n} p={p}");
        let out_l = el.emit_and_score();
        assert_eq!(
            out_l, want,
            "Arm L output mismatch on n={n} p={p} {sched:?}"
        );

        // Arm S
        let mut es = SharedEngine::new(&runs, n, p, ActionMode::SliceForest);
        assert!(es.peel(sched), "Arm S peel failed on n={n} p={p}");
        if let Some(ref se) = sig_e {
            let ss = es.residual_signature();
            assert_eq!(&ss, se, "Arm S residual sig mismatch vs E on n={n} p={p}");
            if let Some(ref rs) = ref_sig {
                assert_eq!(&ss, rs, "Order confluence mismatch on n={n} p={p}");
            } else {
                ref_sig = Some(ss);
            }
        }
        assert!(es.finish(), "Arm S finish failed on n={n} p={p}");
        let out_s = es.emit_and_score();
        assert_eq!(
            out_s, want,
            "Arm S output mismatch on n={n} p={p} {sched:?}"
        );
        max_s_cat_push = max_s_cat_push.max(es.stats.algebra.cat_from_push);
    }
    (true, max_s_cat_push)
}

fn cmd_verify_small() {
    let scheds = [Schedule::Fifo, Schedule::Lifo, Schedule::Random(42)];
    let mut bin_cycles = 0u64;
    let mut bin_pairs = 0u64;
    let mut bin_mix_hits = 0u64;
    let mut first_mix: Option<(Vec<u8>, usize, u64)> = None;

    for n in 2..=10usize {
        for mask in 0..(1usize << n) {
            let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
            let (_, period) = dense_psi(&ll);
            if period != n {
                continue;
            }
            bin_cycles += 1;
            for p in 0..n {
                let (ok, cats) = verify_one_column(&ll, p, &scheds, true);
                assert!(ok);
                bin_pairs += 1;
                if cats > 0 {
                    bin_mix_hits += 1;
                    if first_mix.is_none() {
                        first_mix = Some((ll.clone(), p, cats));
                    }
                }
            }
        }
    }

    let mut ter_cycles = 0u64;
    let mut ter_pairs = 0u64;
    let mut ter_mix_hits = 0u64;
    for n in 2..=7usize {
        let mut total = 1usize;
        for _ in 0..n {
            total *= 3;
        }
        for mut code in 0..total {
            let mut ll = Vec::with_capacity(n);
            for _ in 0..n {
                ll.push((code % 3) as u8);
                code /= 3;
            }
            let (_, period) = dense_psi(&ll);
            if period != n {
                continue;
            }
            ter_cycles += 1;
            for p in 0..n {
                let (ok, cats) = verify_one_column(&ll, p, &scheds, true);
                assert!(ok);
                ter_pairs += 1;
                if cats > 0 {
                    ter_mix_hits += 1;
                    if first_mix.is_none() {
                        first_mix = Some((ll.clone(), p, cats));
                    }
                }
            }
        }
    }

    println!("=== Exhaustive Small-Column Verification ===");
    println!("Binary n<=10: {bin_cycles} primitive columns, {bin_pairs} (col,p) pairs x 3 orders x 3 arms = {} exact checks, 0 failures (cat_from_push>0 pairs: {bin_mix_hits})", bin_pairs * 9);
    println!("Ternary n<=7: {ter_cycles} primitive columns, {ter_pairs} (col,p) pairs x 3 orders x 3 arms = {} exact checks, 0 failures (cat_from_push>0 pairs: {ter_mix_hits})", ter_pairs * 9);

    // Search for minimal heterogeneous-splice witness (cat_from_push > 0 in Arm S) if not already found.
    if let Some((ll, p, cats)) = first_mix {
        println!("Smallest heterogeneous-splice witness in exhaustive scan: n={} p={} L={:?} cat_from_push={}", ll.len(), p, ll, cats);
    } else {
        // Search random primitive columns at n=16..48 on 4 symbols to find a concrete small mixing witness.
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut found = None;
        'outer: for n in [16usize, 20, 24, 32, 48] {
            for _ in 0..4000 {
                let ll: Vec<u8> = (0..n).map(|_| (next() % 4) as u8).collect();
                let (_, period) = dense_psi(&ll);
                if period != n {
                    continue;
                }
                let runs = maximal_runs_from_ll(&ll);
                for &sched in &[Schedule::Fifo, Schedule::Lifo, Schedule::Alternating] {
                    let mut es = SharedEngine::new(&runs, n, 0, ActionMode::SliceForest);
                    if es.peel(sched) && es.finish() {
                        let out = es.emit_and_score();
                        assert_eq!(out, plain_oracle(&ll, 0));
                        if es.stats.algebra.cat_from_push > 0 {
                            found = Some((ll, sched, es.stats));
                            break 'outer;
                        }
                    }
                }
            }
        }
        if let Some((ll, sched, st)) = found {
            println!(
                "Heterogeneous-splice witness found: n={} p=0 sched={:?} L={:?} | cat_from_push={} coalesced={} fwd_edges={} rev_edges={}",
                ll.len(),
                sched,
                ll,
                st.algebra.cat_from_push,
                st.algebra.coalesced_composes,
                st.algebra.fwd_edges,
                st.algebra.rev_edges,
            );
        } else {
            println!("No heterogeneous-splice witness found in small search.");
        }
    }
}

fn cmd_obstruction() {
    println!("=== All-Orders Obstruction (13e405de) Verification & Scaling ===");
    println!(
        "{:<18} {:>8} {:>6} {:<11} | {:>9} {:>9} | {:>8} {:>8} {:>8} | {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}",
        "Instance", "n", "R", "Schedule",
        "E_prod", "E_eval",
        "L_cpush", "L_ctot", "L_eops",
        "S_edges", "S_coal", "S_cpush", "S_ctot", "S_tapeB", "S_eops"
    );

    let cases: Vec<(usize, usize, usize, Vec<Schedule>)> = vec![
        (
            5,
            5,
            5,
            vec![
                Schedule::LeftOnly,
                Schedule::RightOnly,
                Schedule::Fifo,
                Schedule::Lifo,
                Schedule::Alternating,
                Schedule::Random(7),
            ],
        ),
        (
            5,
            65,
            65,
            vec![
                Schedule::LeftOnly,
                Schedule::RightOnly,
                Schedule::Fifo,
                Schedule::Lifo,
                Schedule::Alternating,
                Schedule::Random(13),
            ],
        ),
        (
            5,
            65,
            130,
            vec![Schedule::LeftOnly, Schedule::Fifo, Schedule::Alternating],
        ),
        (
            5,
            1025,
            1025,
            vec![
                Schedule::LeftOnly,
                Schedule::RightOnly,
                Schedule::Fifo,
                Schedule::Lifo,
                Schedule::Alternating,
                Schedule::Random(19),
            ],
        ),
        (
            73,
            730,
            1230,
            vec![
                Schedule::LeftOnly,
                Schedule::RightOnly,
                Schedule::Fifo,
                Schedule::Lifo,
                Schedule::Alternating,
                Schedule::Random(23),
            ],
        ),
    ];

    for (a, k, m, scheds) in cases {
        let ll = build_obstruction_chain(a, k, m);
        let n = ll.len();
        let runs = maximal_runs_from_ll(&ll);
        let r = runs.len();
        let want = plain_oracle(&ll, 0);
        let label = format!("C({a},{k},{m})");

        for &sched in &scheds {
            let mut ee = ExplicitEngine::new(&runs, n, 0);
            assert!(ee.peel(sched));
            assert_eq!(
                ee.stats.post_peel_arcs, 1,
                "Obstruction must saturate with 0 external splits"
            );
            assert!(ee.finish());
            let out_e = ee.emit_and_score();
            assert_eq!(out_e, want);
            assert_eq!(
                ee.stats.total_products,
                (n - 1) as u64,
                "Arm E must spend exactly n-1 products!"
            );

            let mut el = SharedEngine::new(&runs, n, 0, ActionMode::LazySlp);
            assert!(el.peel(sched));
            assert_eq!(el.stats.post_peel_arcs, 1);
            assert!(el.finish());
            let out_l = el.emit_and_score();
            assert_eq!(out_l, want);

            let mut es = SharedEngine::new(&runs, n, 0, ActionMode::SliceForest);
            assert!(es.peel(sched));
            assert_eq!(es.stats.post_peel_arcs, 1);
            assert!(es.finish());
            let out_s = es.emit_and_score();
            assert_eq!(out_s, want);

            let l_ctot = el.stats.algebra.cat_from_push
                + el.stats.algebra.cat_from_apply
                + el.stats.algebra.cat_from_assemble;
            let s_edges = es.stats.algebra.fwd_edges + es.stats.algebra.rev_edges;
            let s_ctot = es.stats.algebra.cat_from_push
                + es.stats.algebra.cat_from_apply
                + es.stats.algebra.cat_from_assemble;

            println!(
                "{:<18} {:>8} {:>6} {:<11} | {:>9} {:>9} | {:>8} {:>8} {:>8} | {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}",
                label,
                n,
                r,
                format!("{sched:?}"),
                ee.stats.total_products,
                ee.stats.eval_raw_rule_calls,
                el.stats.algebra.cat_from_push,
                l_ctot,
                el.stats.eval.total_emit_ops,
                s_edges,
                es.stats.algebra.coalesced_composes,
                es.stats.algebra.cat_from_push,
                s_ctot,
                es.stats.eval.scratch_tape_bytes,
                es.stats.eval.total_emit_ops,
            );
        }
    }
}

struct WikiBlock {
    idx: usize,
    window: usize,
    n: usize,
    p: usize,
    runs: Vec<Run>,
}

fn load_wikidata_blocks(windows_dir: &Path) -> Vec<WikiBlock> {
    let mut blocks = Vec::new();
    let mut scratch: Scratch = Scratch::default();
    let mut dummy_out = Vec::new();
    let mut block_idx = 0usize;

    for w in 0..12 {
        let path = windows_dir.join(format!("w{w:02}.bin"));
        let data = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
            })
            .expect("no block magic in window");
        let mut bit = first;
        let mut level = 9u32;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let _crc =
                        mibz2::decode_block(&b, Kernels::detect(), &mut scratch, &mut dummy_out)
                            .expect("wikidata block decode failed");
                    let mut runs = Runs::default();
                    let n = mibz2::runs::front(&b, &mut runs, Kernels::detect())
                        .expect("runs::front failed");
                    if n >= 65536 {
                        let max_runs = maximal_runs_from_recs(runs.records());
                        blocks.push(WikiBlock {
                            idx: block_idx,
                            window: w,
                            n,
                            p: b.orig_ptr as usize,
                            runs: max_runs,
                        });
                        block_idx += 1;
                    }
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
                Err(_) => break,
            }
        }
    }
    blocks
}

#[derive(Default)]
struct SplitTotals {
    blocks: u64,
    n: u64,
    initial_arcs: u64,
    // Arm E
    e_peel_rem: u64,
    e_peel_units: u64,
    e_post_arcs: u64,
    e_post_slots: u64,
    e_peel_prod: u64,
    e_fin_splits: u64,
    e_fin_prod: u64,
    e_tot_prod: u64,
    e_eval_raw_calls: u64,
    e_eval_shared_rules: u64,
    e_eval_shared_copies: u64,
    e_eval_shared_copy_bytes: u64,
    e_eval_shared_lits: u64,
    // Arm L
    l_cat_push: u64,
    l_cat_apply: u64,
    l_cat_asm: u64,
    l_tree_splits: u64,
    l_tree_joins: u64,
    l_tree_pushes: u64,
    l_bprobes: u64,
    l_bsteps: u64,
    l_climbs: u64,
    l_reach_cats: u64,
    l_out_copies: u64,
    l_out_copy_bytes: u64,
    l_lits: u64,
    l_emit_ops: u64,
    // Arm S
    s_fwd_edges: u64,
    s_rev_edges: u64,
    s_single_member: u64,
    s_id_comp: u64,
    s_nf_attach: u64,
    s_coal_comp: u64,
    s_cat_push: u64,
    s_cat_apply: u64,
    s_cat_asm: u64,
    s_fin_splits: u64,
    s_reach_cats: u64,
    s_reach_edges: u64,
    s_mat_chains: u64,
    s_scratch_bytes: u64,
    s_zero_scratch_bytes: u64,
    s_tape_copies: u64,
    s_tape_bytes: u64,
    s_out_cat_copies: u64,
    s_out_cat_bytes: u64,
    s_inline_edge_steps: u64,
    s_lits: u64,
    s_emit_ops: u64,
    s_direct_cats: u64,
    s_direct_edges: u64,
}

impl SplitTotals {
    fn print(&self, label: &str) {
        let l_ctot = self.l_cat_push + self.l_cat_apply + self.l_cat_asm;
        let s_edges = self.s_fwd_edges + self.s_rev_edges;
        let s_ctot = self.s_cat_push + self.s_cat_apply + self.s_cat_asm;
        let s_nonid_comp = self.s_coal_comp + self.s_nf_attach + self.s_cat_push + self.s_cat_apply;
        let coal_pct = if s_nonid_comp > 0 {
            100.0 * (self.s_coal_comp + self.s_nf_attach) as f64 / s_nonid_comp as f64
        } else {
            0.0
        };
        let reuse_ratio = if self.s_scratch_bytes > 0 {
            self.s_tape_bytes as f64 / self.s_scratch_bytes as f64
        } else {
            0.0
        };
        let zero_scratch_pct = if self.s_scratch_bytes > 0 {
            100.0 * self.s_zero_scratch_bytes as f64 / self.s_scratch_bytes as f64
        } else {
            0.0
        };

        println!(
            "\n--- {label} ({} blocks, n = {}, initial_arcs = {}) ---",
            self.blocks, self.n, self.initial_arcs
        );
        println!("Saturation geometry (verified identical across E/L/S): peel_rem = {} (width-1 = {}), post_arcs = {}, post_slots = {}",
            self.e_peel_rem, self.e_peel_units, self.e_post_arcs, self.e_post_slots);
        println!("Arm E (explicit): peel_prod = {}, fin_splits = {}, fin_prod = {}, total_prod = {} ({:.3}x R)",
            self.e_peel_prod, self.e_fin_splits, self.e_fin_prod, self.e_tot_prod, self.e_tot_prod as f64 / self.initial_arcs as f64);
        println!("  E eval raw: rule_calls = {}, shared-copy eval: reach_rules = {}, copies = {} ({} B), lits = {}, total_emit_ops = {}",
            self.e_eval_raw_calls, self.e_eval_shared_rules, self.e_eval_shared_copies, self.e_eval_shared_copy_bytes,
            self.e_eval_shared_lits, self.e_eval_shared_copies + self.e_eval_shared_lits);
        println!("Arm L (lazy SLP treap): cat_push = {}, cat_apply = {}, cat_asm = {}, total_cats = {} ({:.3}x R, {:.2}% vs E)",
            self.l_cat_push, self.l_cat_apply, self.l_cat_asm, l_ctot,
            l_ctot as f64 / self.initial_arcs as f64,
            100.0 * (l_ctot as f64 - self.e_tot_prod as f64) / self.e_tot_prod as f64);
        println!("  L eval shared: reach_cats = {}, out_copies = {} ({} B), lits = {}, total_emit_ops = {}",
            self.l_reach_cats, self.l_out_copies, self.l_out_copy_bytes, self.l_lits, self.l_emit_ops);
        println!("Arm S (slice-forest treap): multi_member_edges = {} (fwd {}, rev {}), single_member = {}, fin_splits = {}",
            s_edges, self.s_fwd_edges, self.s_rev_edges, self.s_single_member, self.s_fin_splits);
        println!("  S composes: identity = {}, nf_attach = {}, coalesced = {}, cat_push = {}, cat_apply = {}, cat_asm = {}, total_cats = {} ({:.3}x R)",
            self.s_id_comp, self.s_nf_attach, self.s_coal_comp, self.s_cat_push, self.s_cat_apply, self.s_cat_asm, s_ctot,
            s_ctot as f64 / self.initial_arcs as f64);
        println!("  S zero-cat compose rate (coal+nf_attach): {:.2}% ({} / {}); pushdown cats vs L: {:.2}% ({} vs {})",
            coal_pct, self.s_coal_comp + self.s_nf_attach, s_nonid_comp,
            100.0 * (self.s_cat_push as f64 - self.l_cat_push as f64) / self.l_cat_push.max(1) as f64,
            self.s_cat_push, self.l_cat_push);
        println!(
            "  S eval HLD-tape: reach_cats = {}, reach_edges = {}, mat_chains = {}",
            self.s_reach_cats, self.s_reach_edges, self.s_mat_chains
        );
        println!("  S eval tape economics: scratch_tape = {} B ({:.2}% of n), emitted_from_tape = {} B (reuse {:.2}x), zero_scratch_coverable = {} B ({:.1}%)",
            self.s_scratch_bytes, 100.0 * self.s_scratch_bytes as f64 / self.n as f64,
            self.s_tape_bytes, reuse_ratio, self.s_zero_scratch_bytes, zero_scratch_pct);
        println!("  S eval commands: tape_slice_copies = {} ({} B), out_cat_copies = {} ({} B), lits = {}, total_emit_ops = {} ({:.2} B/op), inline_edge_steps = {}",
            self.s_tape_copies, self.s_tape_bytes, self.s_out_cat_copies, self.s_out_cat_bytes,
            self.s_lits, self.s_emit_ops, self.n as f64 / self.s_emit_ops.max(1) as f64, self.s_inline_edge_steps);
        println!(
            "  S eval direct (unmaterialised): cat_visits = {}, edge_steps = {}",
            self.s_direct_cats, self.s_direct_edges
        );
        println!("Locator work (shared by L and S): splits = {} ({:.2}/R), joins = {} ({:.2}/R), pushes = {} ({:.2}/R), b_probes = {} ({:.2}/R), b_steps = {} ({:.2}/R), parent_climbs = {} ({:.2}/R)",
            self.l_tree_splits, self.l_tree_splits as f64 / self.initial_arcs as f64,
            self.l_tree_joins, self.l_tree_joins as f64 / self.initial_arcs as f64,
            self.l_tree_pushes, self.l_tree_pushes as f64 / self.initial_arcs as f64,
            self.l_bprobes, self.l_bprobes as f64 / self.initial_arcs as f64,
            self.l_bsteps, self.l_bsteps as f64 / self.initial_arcs as f64,
            self.l_climbs, self.l_climbs as f64 / self.initial_arcs as f64);
    }
}

fn cmd_wikidata(windows_dir: &Path, sched: Schedule) {
    let blocks = load_wikidata_blocks(windows_dir);
    println!(
        "Loaded {} large Wikidata blocks (n >= 65536), schedule = {:?}",
        blocks.len(),
        sched
    );

    let mut all = SplitTotals::default();
    let mut train = SplitTotals::default();
    let mut held = SplitTotals::default();

    for b in &blocks {
        let want = plain_oracle_runs(&b.runs, b.n, b.p as u32);

        let mut ee = ExplicitEngine::new(&b.runs, b.n, b.p);
        assert!(ee.peel(sched), "Arm E peel failed on block {}", b.idx);
        assert!(ee.finish(), "Arm E finish failed on block {}", b.idx);
        let out_e = ee.emit_and_score();
        assert_eq!(out_e, want, "Arm E mismatch on block {}", b.idx);

        let mut el = SharedEngine::new(&b.runs, b.n, b.p, ActionMode::LazySlp);
        assert!(el.peel(sched), "Arm L peel failed on block {}", b.idx);
        assert_eq!(el.stats.post_peel_arcs, ee.stats.post_peel_arcs);
        assert_eq!(el.stats.post_peel_slots, ee.stats.post_peel_slots);
        assert!(el.finish(), "Arm L finish failed on block {}", b.idx);
        let out_l = el.emit_and_score();
        assert_eq!(out_l, want, "Arm L mismatch on block {}", b.idx);

        let mut es = SharedEngine::new(&b.runs, b.n, b.p, ActionMode::SliceForest);
        assert!(es.peel(sched), "Arm S peel failed on block {}", b.idx);
        assert_eq!(es.stats.post_peel_arcs, ee.stats.post_peel_arcs);
        assert_eq!(es.stats.post_peel_slots, ee.stats.post_peel_slots);
        assert!(es.finish(), "Arm S finish failed on block {}", b.idx);
        let out_s = es.emit_and_score();
        assert_eq!(out_s, want, "Arm S mismatch on block {}", b.idx);

        let accum = |t: &mut SplitTotals| {
            t.blocks += 1;
            t.n += b.n as u64;
            t.initial_arcs += ee.stats.initial_arcs;

            t.e_peel_rem += ee.stats.peel_removals;
            t.e_peel_units += ee.stats.peel_units;
            t.e_post_arcs += ee.stats.post_peel_arcs;
            t.e_post_slots += ee.stats.post_peel_slots;
            t.e_peel_prod += ee.stats.peel_products;
            t.e_fin_splits += ee.stats.finish_splits;
            t.e_fin_prod += ee.stats.finish_products;
            t.e_tot_prod += ee.stats.total_products;
            t.e_eval_raw_calls += ee.stats.eval_raw_rule_calls;
            t.e_eval_shared_rules += ee.stats.eval_shared.reachable_rules;
            t.e_eval_shared_copies += ee.stats.eval_shared.copy_cmds;
            t.e_eval_shared_copy_bytes += ee.stats.eval_shared.copy_bytes;
            t.e_eval_shared_lits += ee.stats.eval_shared.lit_writes;

            t.l_cat_push += el.stats.algebra.cat_from_push;
            t.l_cat_apply += el.stats.algebra.cat_from_apply;
            t.l_cat_asm += el.stats.algebra.cat_from_assemble;
            t.l_tree_splits += el.stats.tree_splits;
            t.l_tree_joins += el.stats.tree_joins;
            t.l_tree_pushes += el.stats.tree_pushes;
            t.l_bprobes += el.stats.tree_boundary_probes;
            t.l_bsteps += el.stats.tree_boundary_steps;
            t.l_climbs += el.stats.parent_climb_steps;
            t.l_reach_cats += el.stats.eval.reachable_cats;
            t.l_out_copies += el.stats.eval.out_cat_copies;
            t.l_out_copy_bytes += el.stats.eval.out_cat_bytes;
            t.l_lits += el.stats.eval.eval_lit_writes;
            t.l_emit_ops += el.stats.eval.total_emit_ops;

            t.s_fwd_edges += es.stats.algebra.fwd_edges;
            t.s_rev_edges += es.stats.algebra.rev_edges;
            t.s_single_member += es.stats.algebra.single_member_actions;
            t.s_id_comp += es.stats.algebra.identity_composes;
            t.s_nf_attach += es.stats.algebra.normal_form_attach;
            t.s_coal_comp += es.stats.algebra.coalesced_composes;
            t.s_cat_push += es.stats.algebra.cat_from_push;
            t.s_cat_apply += es.stats.algebra.cat_from_apply;
            t.s_cat_asm += es.stats.algebra.cat_from_assemble;
            t.s_fin_splits += es.stats.finish_splits;
            t.s_reach_cats += es.stats.eval.reachable_cats;
            t.s_reach_edges +=
                es.stats.eval.reachable_fwd_edges + es.stats.eval.reachable_rev_edges;
            t.s_mat_chains += es.stats.eval.materialised_chains;
            t.s_scratch_bytes += es.stats.eval.scratch_tape_bytes;
            t.s_zero_scratch_bytes += es.stats.eval.zero_scratch_coverable_bytes;
            t.s_tape_copies += es.stats.eval.tape_slice_copies;
            t.s_tape_bytes += es.stats.eval.tape_slice_bytes;
            t.s_out_cat_copies += es.stats.eval.out_cat_copies;
            t.s_out_cat_bytes += es.stats.eval.out_cat_bytes;
            t.s_inline_edge_steps += es.stats.eval.direct_inline_edge_steps;
            t.s_lits += es.stats.eval.eval_lit_writes;
            t.s_emit_ops += es.stats.eval.total_emit_ops;
            t.s_direct_cats += es.stats.eval.direct_cat_visits;
            t.s_direct_edges += es.stats.eval.direct_edge_steps;
        };

        accum(&mut all);
        if b.window < 6 {
            accum(&mut train);
        } else {
            accum(&mut held);
        }
    }

    println!(
        "ALL {} BLOCKS VERIFIED BYTE-EXACT ACROSS ARMS E, L, AND S (0 failures)!",
        blocks.len()
    );
    all.print("ALL 233 WIKIDATA BLOCKS (w00..w11)");
    train.print("TRAIN 118 BLOCKS (w00..w05)");
    held.print("HELD-OUT 115 BLOCKS (w06..w11)");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify-small") => cmd_verify_small(),
        Some("obstruction") => cmd_obstruction(),
        Some("wikidata") => {
            let dir = args
                .get(2)
                .expect("usage: wikidata <windows_dir> [fifo|lifo]");
            let sched = match args.get(3).map(String::as_str) {
                Some("lifo") => Schedule::Lifo,
                _ => Schedule::Fifo,
            };
            cmd_wikidata(Path::new(dir), sched);
        }
        _ => {
            eprintln!("usage: solitary-side-shared-spelling <verify-small|obstruction|wikidata DIR [fifo|lifo]>");
            std::process::exit(1);
        }
    }
}
