use cells_splice_transition_audit::{
    column_to_recs, lf_walk_oracle, verify_column_three_way, AuditKernel, EagerTransitionAudit,
    LazyTransitionAudit, ProbeKernel,
};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::path::Path;

struct Block {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    expected: Vec<u8>,
}

fn load_blocks(path: &Path, min_rows: usize, keep_expected: bool) -> Vec<Block> {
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

fn verify_guard_corpora(bench_dir: &Path) {
    let mut blocks = 0usize;
    let mut cells = 0u64;
    for name in ["text", "runs", "pattern", "records", "random"] {
        let p = bench_dir.join(format!("{name}.bz2"));
        if !p.exists() {
            continue;
        }
        let data = std::fs::read(&p).expect("read guard bz2");
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut syms = Vec::new();
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let (ea, _la) = verify_column_three_way(&ll, b.orig_ptr);
            blocks += 1;
            cells += ea.cells;
            syms = b.syms;
        }
    }
    println!("guard-corpora verified: blocks={blocks} cells={cells} failures=0");
}

fn verify_and_census_wikidata(bz2_path: &Path, min_rows: usize, out_tsv: &Path) {
    let blocks = load_blocks(bz2_path, min_rows, true);
    let mut ak_e = AuditKernel::default();
    let mut ak_l = AuditKernel::default();
    let mut pk_ec = ProbeKernel::default();
    let mut pk_es = ProbeKernel::default();
    let mut pk_lc = ProbeKernel::default();
    let mut pk_ls = ProbeKernel::default();
    let (mut out_e, mut out_l) = (Vec::new(), Vec::new());
    let (mut out_ec, mut out_es, mut out_lc, mut out_ls) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut dec_ec, mut dec_es, mut dec_lc, mut dec_ls) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());

    let mut ea_tot = EagerTransitionAudit::default();
    let mut la_tot = LazyTransitionAudit::default();
    let mut lines = Vec::with_capacity(blocks.len() + 1);
    lines.push(
        "block\tn\tletters\tcells\tties\tstrict_top\tstrict_bot\ttie_alias_none\ttie_alias_top\ttie_alias_bot\ttie_alias_both_mark\ttie_alias_both_unmark\tlazy_tag_tie_top\tlazy_tag_tie_bot\ttie_streaks\ttie_prefix_mismatch\ttie_exit_top\ttie_exit_bot\ttie_exit_mark\ttie_exit_unmark_close\ttie_v_fail_bot\tlazy_v_fail_new_bot\ttop_k1_settled_tie\ttop_k1_settled_bot\ttop_kge2_settled_tie\ttop_kge2_settled_bot\tbot_k1_settled_tie\tbot_k1_settled_top\tbot_kge2_settled_tie\tbot_kge2_settled_top\tlazy_top_s0\tlazy_bot_s0\ttop_alias_brk\tbot_alias_brk"
            .to_string(),
    );

    for blk in &blocks {
        let budget = (blk.n * 2).max(blk.recs.len() * 8).max(65536);

        // Unmodified #2946 three-way exactness check on every block.
        // Note: `write_owned` mutates `rules` in place when storing duplicate-copy tail entries,
        // so pristine `arena_bytes()` and `rule_bytes()` MUST be compared BEFORE `write_owned`.
        pk_ec
            .slots(blk.n, &blk.recs, blk.p, budget, &mut out_ec)
            .unwrap();
        let (w_ec, l_ec, c_ec) = pk_ec.induce_cells_control(budget, &mut out_ec).unwrap();

        pk_es
            .slots(blk.n, &blk.recs, blk.p, budget, &mut out_es)
            .unwrap();
        let (w_es, l_es, c_es) = pk_es.induce_cells_splice_geo(budget, &mut out_es).unwrap();
        assert_eq!((w_es, l_es, c_es), (w_ec, l_ec, c_ec));
        assert_eq!(pk_es.arena_bytes(), pk_ec.arena_bytes());
        assert_eq!(pk_es.rule_bytes(), pk_ec.rule_bytes());

        pk_lc
            .slots_lazy(blk.n, &blk.recs, blk.p, budget, &mut out_lc)
            .unwrap();
        let (w_lc, l_lc, c_lc) = pk_lc.induce_lazy_control(budget, &mut out_lc).unwrap();

        pk_ls
            .slots_lazy(blk.n, &blk.recs, blk.p, budget, &mut out_ls)
            .unwrap();
        let (w_ls, l_ls, c_ls) = pk_ls.induce_lazy_splice(budget, &mut out_ls).unwrap();
        assert_eq!((w_ls, l_ls, c_ls), (w_lc, l_lc, c_lc));
        assert_eq!(pk_ls.arena_bytes(), pk_lc.arena_bytes());
        assert_eq!(pk_ls.rule_bytes(), pk_lc.rule_bytes());

        // Audited eager + lazy splice runs (compare pristine arena/rules BEFORE write_owned!)
        ak_e.slots(blk.n, &blk.recs, blk.p, budget, &mut out_e)
            .unwrap();
        let (aw_e, al_e, ac_e, ea) = ak_e.audit_eager_splice(budget, &mut out_e, None).unwrap();
        assert_eq!((aw_e, al_e, ac_e), (w_es, l_es, c_es));
        assert_eq!(ak_e.arena_bytes(), pk_es.arena_bytes());
        assert_eq!(ak_e.rule_bytes(), pk_es.rule_bytes());

        ak_l.slots_lazy(blk.n, &blk.recs, blk.p, budget, &mut out_l)
            .unwrap();
        let (aw_l, al_l, ac_l, la) = ak_l.audit_lazy_splice(budget, &mut out_l, None).unwrap();
        assert_eq!((aw_l, al_l, ac_l), (w_ls, l_ls, c_ls));
        assert_eq!(ak_l.arena_bytes(), pk_ls.arena_bytes());
        assert_eq!(ak_l.rule_bytes(), pk_ls.rule_bytes());

        // Now run unmodified `write_owned` on all four #2946 arms and verify byte-exact output!
        pk_ec.write_owned(w_ec, l_ec, blk.n, &mut dec_ec);
        assert_eq!(dec_ec, blk.expected, "block {} eager control mismatch", blk.idx);
        pk_es.write_owned(w_es, l_es, blk.n, &mut dec_es);
        assert_eq!(dec_es, blk.expected, "block {} eager splice mismatch", blk.idx);
        pk_lc.write_owned(w_lc, l_lc, blk.n, &mut dec_lc);
        assert_eq!(dec_lc, blk.expected, "block {} lazy control mismatch", blk.idx);
        pk_ls.write_owned(w_ls, l_ls, blk.n, &mut dec_ls);
        assert_eq!(dec_ls, blk.expected, "block {} lazy splice mismatch", blk.idx);

        // Exact eager-vs-lazy resolved tie-alias cross-check on every real block!
        assert_eq!(ea.cells, la.cells);
        assert_eq!(ea.ties, la.ties);
        assert_eq!(ea.strict_top_total, la.strict_top_total);
        assert_eq!(ea.strict_bot_total, la.strict_bot_total);
        assert_eq!(
            ea.self_match_unmarked,
            la.self_match_unmarked_entry + la.self_match_unmarked_settled
        );
        assert_eq!(ea.tie_alias_none, la.tie_alias_resolved_none);
        assert_eq!(ea.tie_alias_top_only, la.tie_alias_resolved_top_only);
        assert_eq!(ea.tie_alias_bot_only, la.tie_alias_resolved_bot_only);
        assert_eq!(
            ea.tie_alias_both_marked + ea.tie_alias_both_unmarked,
            la.tie_alias_resolved_both
        );

        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blk.idx,
            blk.n,
            ea.letters,
            ea.cells,
            ea.ties,
            ea.strict_top_total,
            ea.strict_bot_total,
            ea.tie_alias_none,
            ea.tie_alias_top_only,
            ea.tie_alias_bot_only,
            ea.tie_alias_both_marked,
            ea.tie_alias_both_unmarked,
            la.tie_alias_tag_top,
            la.tie_alias_tag_bot,
            ea.tie_streaks,
            ea.tie_streak_prefix_cert_mismatch,
            ea.tie_streak_exit_top,
            ea.tie_streak_exit_bot,
            ea.tie_streak_exit_mark,
            ea.tie_streak_exit_unmarked_close,
            ea.tie_v_fails_from_bot,
            la.tie_v_fails_fresh_newly_settled_bot,
            ea.top_k1_settled_exit_to_tie,
            ea.top_k1_settled_exit_to_bot,
            ea.top_kge2_settled_exit_to_tie,
            ea.top_kge2_settled_exit_to_bot,
            ea.bot_k1_settled_exit_to_tie,
            ea.bot_k1_settled_exit_to_top,
            ea.bot_kge2_settled_exit_to_tie,
            ea.bot_kge2_settled_exit_to_top,
            la.top_k1_stream_zero + la.top_kge2_stream_zero,
            la.bot_k1_stream_zero + la.bot_kge2_stream_zero,
            ea.top_k1_alias_break + ea.top_kge2_alias_break,
            ea.bot_k1_alias_break + ea.bot_kge2_alias_break,
        ));
        ea_tot.add_assign(&ea);
        la_tot.add_assign(&la);
    }

    ea_tot.assert_conservation();
    la_tot.assert_conservation();
    if let Some(parent) = out_tsv.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(out_tsv, lines.join("\n") + "\n").unwrap();

    println!("=== WIKIDATA TRANSITION AUDIT (blocks={}, min_rows={}) ===", blocks.len(), min_rows);
    println!("EAGER TOTALS: {ea_tot:#?}");
    println!("LAZY TOTALS: {la_tot:#?}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage:");
        eprintln!("  audit-wikidata <wikidata.bz2> <min_rows> <out.tsv>");
        eprintln!("  verify-guards <bench_dir>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "audit-wikidata" => {
            let bz2 = Path::new(&args[2]);
            let min_rows: usize = args[3].parse().unwrap();
            let out_tsv = Path::new(&args[4]);
            verify_and_census_wikidata(bz2, min_rows, out_tsv);
        }
        "verify-guards" => {
            verify_guard_corpora(Path::new(&args[2]));
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
