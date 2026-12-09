use cells_tie_phase_direct_transfer::{
    column_to_recs, lf_walk_oracle, EagerTransitionCensus, LazyTransitionCensus, ProbeKernel,
};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, Kernels, Scratch};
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

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn extract_wikidata(windows_dir: &Path, out_bz2: &Path) {
    let mut out_all = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_decoded = 0usize;
    for wi in 0..12 {
        let wpath = windows_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&wpath).unwrap_or_else(|e| panic!("read {wpath:?}: {e}"));
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                ((br.bits(24) as u64) << 24) | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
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
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("w{wi:02} bit {bit}: {k}"));
                    total_decoded += want.len();
                    blocks.push((bit, end, crc));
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
                Err((k, _)) => panic!("w{wi:02} bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        out_all.extend_from_slice(&stream);
    }
    if let Some(p) = out_bz2.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_bz2, &out_all).unwrap();
    eprintln!(
        "extracted {} blocks, {} compressed bytes, {} decoded bytes -> {}",
        total_blocks,
        out_all.len(),
        total_decoded,
        out_bz2.display()
    );
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut k_base = ProbeKernel::default();
    let mut k_cand = ProbeKernel::default();
    let mut out = Vec::new();
    let mut total_cells = 0u64;
    for b in &blocks {
        // Eager baseline vs eager_direct_transfer
        k_base.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w0, l0, c0) = k_base.induce_cells_splice_geo(b.n, &mut out).unwrap();
        let rules_eb = k_base.rule_bytes().to_vec();
        let arena_eb = k_base.arena_bytes().to_vec();
        k_base.write_owned(w0, l0, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} eager_splice_base bytes", b.idx);

        k_cand.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w1, l1, c1) = k_cand.induce_cells_direct_transfer(b.n, &mut out).unwrap();
        assert_eq!((w1, l1, c1), (w0, l0, c0), "block {} eager_direct header", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_eb.as_slice(), "block {} eager_direct rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_eb.as_slice(), "block {} eager_direct arena", b.idx);
        k_cand.write_owned(w1, l1, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} eager_direct bytes", b.idx);

        k_cand.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w1c, l1c, c1c) = k_cand.induce_cells_compact_transfer(b.n, &mut out).unwrap();
        assert_eq!((w1c, l1c, c1c), (w0, l0, c0), "block {} eager_compact header", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_eb.as_slice(), "block {} eager_compact rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_eb.as_slice(), "block {} eager_compact arena", b.idx);
        k_cand.write_owned(w1c, l1c, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} eager_compact bytes", b.idx);

        // Lazy baseline vs lazy_direct_transfer / pool and compact variants
        k_base.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w2, l2, c2) = k_base.induce_lazy_splice(b.n, &mut out).unwrap();
        let rules_lb = k_base.rule_bytes().to_vec();
        let arena_lb = k_base.arena_bytes().to_vec();
        let peak_lb = k_base.lazy_peak();
        k_base.write_owned(w2, l2, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} lazy_splice_base bytes", b.idx);

        k_cand.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w3, l3, c3) = k_cand.induce_lazy_direct_transfer(b.n, &mut out).unwrap();
        assert_eq!((w3, l3, c3), (w2, l2, c2), "block {} lazy_direct header", b.idx);
        assert_eq!(k_cand.lazy_peak(), peak_lb, "block {} lazy_direct peak", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "block {} lazy_direct rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "block {} lazy_direct arena", b.idx);
        k_cand.write_owned(w3, l3, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} lazy_direct bytes", b.idx);

        k_cand.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w4, l4, c4) = k_cand.induce_lazy_direct_transfer_pool(b.n, &mut out).unwrap();
        assert_eq!((w4, l4, c4), (w2, l2, c2), "block {} lazy_direct_pool header", b.idx);
        assert_eq!(k_cand.lazy_peak(), peak_lb, "block {} lazy_direct_pool peak", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "block {} lazy_direct_pool rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "block {} lazy_direct_pool arena", b.idx);
        k_cand.write_owned(w4, l4, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} lazy_direct_pool bytes", b.idx);

        k_cand.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w5, l5, c5) = k_cand.induce_lazy_compact_transfer(b.n, &mut out).unwrap();
        assert_eq!((w5, l5, c5), (w2, l2, c2), "block {} lazy_compact header", b.idx);
        assert_eq!(k_cand.lazy_peak(), peak_lb, "block {} lazy_compact peak", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "block {} lazy_compact rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "block {} lazy_compact arena", b.idx);
        k_cand.write_owned(w5, l5, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} lazy_compact bytes", b.idx);

        k_cand.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w6, l6, c6) = k_cand.induce_lazy_compact_transfer_pool(b.n, &mut out).unwrap();
        assert_eq!((w6, l6, c6), (w2, l2, c2), "block {} lazy_compact_pool header", b.idx);
        assert_eq!(k_cand.lazy_peak(), peak_lb, "block {} lazy_compact_pool peak", b.idx);
        assert_eq!(k_cand.rule_bytes(), rules_lb.as_slice(), "block {} lazy_compact_pool rules", b.idx);
        assert_eq!(k_cand.arena_bytes(), arena_lb.as_slice(), "block {} lazy_compact_pool arena", b.idx);
        k_cand.write_owned(w6, l6, b.n, &mut out);
        assert_eq!(out, b.expected, "block {} lazy_compact_pool bytes", b.idx);

        total_cells += c0 as u64;
    }
    println!(
        "VERIFY OK: {} blocks (min_rows={}), {} total cells, 8/8 arms 3-way exact (LF walk + bit-identical rules/arena/peak + unmodified write_owned)",
        blocks.len(),
        min_rows,
        total_cells
    );
}

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut ae = EagerTransitionCensus::default();
    let mut al = LazyTransitionCensus::default();
    let mut total_rows = 0u64;
    let mut total_recs = 0u64;
    let mut tsv_lines = Vec::new();
    tsv_lines.push(
        "block\tn\tletters\tcells\tties\teager_tie_v_ok\teager_tie_v_bot\teager_tie_v_stale\ttop_ph\tbot_ph\ttop_k1\tbot_k1\ttop_norm_tie\ttop_norm_bot\tbot_norm_tie\tbot_norm_top\ttie_streaks\ttie_lag1_reentry\tlazy_tie_v_ok\tlazy_tie_bot\tlazy_tie_settle\tlazy_tie_stale\tlazy_pool_saved\tlazy_exit_na0_tag\tlazy_exit_na0_stream\tlazy_exit_nb0\tlazy_exit_top\tlazy_exit_bot"
            .to_string(),
    );

    for b in &blocks {
        total_rows += b.n as u64;
        total_recs += b.recs.len() as u64;
        kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let e = kern.census_eager_transitions(b.n, &mut out).unwrap();
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let l = kern.census_lazy_transitions(b.n, &mut out).unwrap();
        assert_eq!(e.cells, l.cells, "block {} cells mismatch", b.idx);
        assert_eq!(e.ties, l.ties_total, "block {} ties mismatch", b.idx);

        ae.letters += e.letters;
        ae.cells += e.cells;
        ae.ties += e.ties;
        ae.top_cuts += e.top_cuts;
        ae.bot_cuts += e.bot_cuts;
        ae.top_phases += e.top_phases;
        ae.bot_phases += e.bot_phases;
        ae.top_phases_k1 += e.top_phases_k1;
        ae.bot_phases_k1 += e.bot_phases_k1;
        ae.closures_mark += e.closures_mark;
        ae.closures_unmarked += e.closures_unmarked;
        for r in 0..4 {
            for c in 0..5 {
                ae.trans[r][c] += e.trans[r][c];
            }
        }
        ae.top_exit_normal_tie += e.top_exit_normal_tie;
        ae.top_exit_normal_bot += e.top_exit_normal_bot;
        ae.top_exit_alias_top += e.top_exit_alias_top;
        ae.top_exit_alias_tie += e.top_exit_alias_tie;
        ae.top_exit_alias_bot += e.top_exit_alias_bot;
        ae.bot_exit_normal_tie += e.bot_exit_normal_tie;
        ae.bot_exit_normal_top += e.bot_exit_normal_top;
        ae.bot_exit_alias_bot += e.bot_exit_alias_bot;
        ae.bot_exit_alias_tie += e.bot_exit_alias_tie;
        ae.bot_exit_alias_top += e.bot_exit_alias_top;
        ae.tie_v_guaranteed += e.tie_v_guaranteed;
        ae.tie_v_unguarded_bot_exit += e.tie_v_unguarded_bot_exit;
        ae.tie_v_actually_stale += e.tie_v_actually_stale;
        ae.top_l1_v_guaranteed += e.top_l1_v_guaranteed;
        ae.top_l1_v_actually_stale += e.top_l1_v_actually_stale;
        ae.tie_streaks += e.tie_streaks;
        ae.tie_max_streak = ae.tie_max_streak.max(e.tie_max_streak);
        ae.tie_survivor_reentry_lag1 += e.tie_survivor_reentry_lag1;

        al.letters += l.letters;
        al.cells += l.cells;
        al.ties_total += l.ties_total;
        al.ties_v_guaranteed += l.ties_v_guaranteed;
        al.ties_v_stale_bot_phase += l.ties_v_stale_bot_phase;
        al.ties_v_stale_settle_bot += l.ties_v_stale_settle_bot;
        al.ties_v_actually_stale += l.ties_v_actually_stale;
        al.top_phases += l.top_phases;
        al.bot_phases += l.bot_phases;
        al.closures_mark += l.closures_mark;
        al.closures_unmarked += l.closures_unmarked;
        al.settled_tie_steps += l.settled_tie_steps;
        al.settled_tie_streaks += l.settled_tie_streaks;
        al.settled_tie_pool_prev_saved += l.settled_tie_pool_prev_saved;
        al.settled_tie_exit_na0_tag += l.settled_tie_exit_na0_tag;
        al.settled_tie_exit_na0_stream += l.settled_tie_exit_na0_stream;
        al.settled_tie_exit_nb0_only += l.settled_tie_exit_nb0_only;
        al.settled_tie_exit_closure_mark += l.settled_tie_exit_closure_mark;
        al.settled_tie_exit_closure_unmarked += l.settled_tie_exit_closure_unmarked;
        al.settled_tie_exit_top += l.settled_tie_exit_top;
        al.settled_tie_exit_bot += l.settled_tie_exit_bot;
        al.top_exit_normal_tie_v += l.top_exit_normal_tie_v;
        al.top_exit_normal_bot += l.top_exit_normal_bot;
        al.top_exit_alias += l.top_exit_alias;
        al.top_exit_stream_tie_v += l.top_exit_stream_tie_v;
        al.top_exit_stream_tie_nov += l.top_exit_stream_tie_nov;
        al.top_exit_stream_strict += l.top_exit_stream_strict;
        al.bot_exit_normal_tie += l.bot_exit_normal_tie;
        al.bot_exit_normal_top += l.bot_exit_normal_top;
        al.bot_exit_alias += l.bot_exit_alias;
        al.bot_exit_stream += l.bot_exit_stream;

        tsv_lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx,
            b.n,
            e.letters,
            e.cells,
            e.ties,
            e.tie_v_guaranteed,
            e.tie_v_unguarded_bot_exit,
            e.tie_v_actually_stale,
            e.top_phases,
            e.bot_phases,
            e.top_phases_k1,
            e.bot_phases_k1,
            e.top_exit_normal_tie,
            e.top_exit_normal_bot,
            e.bot_exit_normal_tie,
            e.bot_exit_normal_top,
            e.tie_streaks,
            e.tie_survivor_reentry_lag1,
            l.ties_v_guaranteed,
            l.ties_v_stale_bot_phase,
            l.ties_v_stale_settle_bot,
            l.ties_v_actually_stale,
            l.settled_tie_pool_prev_saved,
            l.settled_tie_exit_na0_tag,
            l.settled_tie_exit_na0_stream,
            l.settled_tie_exit_nb0_only,
            l.settled_tie_exit_top,
            l.settled_tie_exit_bot,
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    println!("=== 233-block Wikidata Exact Transition & Invariant-V Census ===");
    println!(
        "blocks={} rows={} recs={} letters={} cells={}",
        blocks.len(),
        total_rows,
        total_recs,
        ae.letters,
        ae.cells
    );
    println!(
        "EAGER cuts: ties={} ({:.2}%), top_cuts={} ({:.2}%), bot_cuts={} ({:.2}%)",
        ae.ties,
        100.0 * ae.ties as f64 / ae.cells as f64,
        ae.top_cuts,
        100.0 * ae.top_cuts as f64 / ae.cells as f64,
        ae.bot_cuts,
        100.0 * ae.bot_cuts as f64 / ae.cells as f64
    );
    println!(
        "EAGER phases: top={} (k=1: {}, {:.2}%), bot={} (k=1: {}, {:.2}%), closures mark={} unmarked={}",
        ae.top_phases,
        ae.top_phases_k1,
        100.0 * ae.top_phases_k1 as f64 / ae.top_phases.max(1) as f64,
        ae.bot_phases,
        ae.bot_phases_k1,
        100.0 * ae.bot_phases_k1 as f64 / ae.bot_phases.max(1) as f64,
        ae.closures_mark,
        ae.closures_unmarked
    );
    let names = ["Entry   ", "Tie     ", "TopPhase", "BotPhase"];
    println!("EAGER transition matrix (from -> Tie, TopPhase, BotPhase, ClosureMark, ClosureUnmarked):");
    for (r, name) in names.iter().enumerate() {
        println!(
            "  {} -> {:>10} {:>10} {:>10} {:>8} {:>8}",
            name,
            ae.trans[r][0],
            ae.trans[r][1],
            ae.trans[r][2],
            ae.trans[r][3],
            ae.trans[r][4]
        );
    }
    println!(
        "EAGER TOP exits: normal_tie={} normal_bot={} alias(top={}, tie={}, bot={})",
        ae.top_exit_normal_tie,
        ae.top_exit_normal_bot,
        ae.top_exit_alias_top,
        ae.top_exit_alias_tie,
        ae.top_exit_alias_bot
    );
    println!(
        "EAGER BOT exits: normal_tie={} normal_top={} alias(bot={}, tie={}, top={})",
        ae.bot_exit_normal_tie,
        ae.bot_exit_normal_top,
        ae.bot_exit_alias_bot,
        ae.bot_exit_alias_tie,
        ae.bot_exit_alias_top
    );
    println!(
        "EAGER invariant V: tie_v_guaranteed={} ({:.2}% of ties), tie_bot_exit={} (actually_stale={}), top_l1_v_guaranteed={}, top_l1_actually_stale={}",
        ae.tie_v_guaranteed,
        100.0 * ae.tie_v_guaranteed as f64 / ae.ties.max(1) as f64,
        ae.tie_v_unguarded_bot_exit,
        ae.tie_v_actually_stale,
        ae.top_l1_v_guaranteed,
        ae.top_l1_v_actually_stale
    );
    println!(
        "EAGER tie streaks: count={} mean={:.3} max={} lag1_survivor_reentry={} ({:.3}% of ties)",
        ae.tie_streaks,
        ae.ties as f64 / ae.tie_streaks.max(1) as f64,
        ae.tie_max_streak,
        ae.tie_survivor_reentry_lag1,
        100.0 * ae.tie_survivor_reentry_lag1 as f64 / ae.ties.max(1) as f64
    );
    println!("--- LAZY ---");
    println!(
        "LAZY invariant V: ties_total={} v_guaranteed={} ({:.2}%) bot_phase={} settle_bot={} actually_stale={}",
        al.ties_total,
        al.ties_v_guaranteed,
        100.0 * al.ties_v_guaranteed as f64 / al.ties_total.max(1) as f64,
        al.ties_v_stale_bot_phase,
        al.ties_v_stale_settle_bot,
        al.ties_v_actually_stale
    );
    println!(
        "LAZY settled tie loop: steps={} streaks={} mean={:.3} pool_prev_stores_saved={} ({:.2}% of ties)",
        al.settled_tie_steps,
        al.settled_tie_streaks,
        al.settled_tie_steps as f64 / al.settled_tie_streaks.max(1) as f64,
        al.settled_tie_pool_prev_saved,
        100.0 * al.settled_tie_pool_prev_saved as f64 / al.ties_total.max(1) as f64
    );
    println!(
        "LAZY settled tie exits: na0_tag={} na0_stream={} nb0_only={} top={} bot={} clos_mark={} clos_unmarked={}",
        al.settled_tie_exit_na0_tag,
        al.settled_tie_exit_na0_stream,
        al.settled_tie_exit_nb0_only,
        al.settled_tie_exit_top,
        al.settled_tie_exit_bot,
        al.settled_tie_exit_closure_mark,
        al.settled_tie_exit_closure_unmarked
    );
    println!(
        "LAZY phase exits: top(norm_tie_v={}, norm_bot={}, alias={}, str_tie_v={}, str_tie_nov={}, str_strict={}) bot(norm_tie={}, norm_top={}, alias={}, stream={})",
        al.top_exit_normal_tie_v,
        al.top_exit_normal_bot,
        al.top_exit_alias,
        al.top_exit_stream_tie_v,
        al.top_exit_stream_tie_nov,
        al.top_exit_stream_strict,
        al.bot_exit_normal_tie,
        al.bot_exit_normal_top,
        al.bot_exit_alias,
        al.bot_exit_stream
    );
}

#[derive(Clone, Copy)]
enum Arm {
    EagerBase,
    EagerDirect,
    EagerCompact,
    LazyBase,
    LazyDirect,
    LazyDirectPool,
    LazyCompact,
    LazyCompactPool,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::EagerBase => "eager_splice_base",
            Arm::EagerDirect => "eager_direct_transfer",
            Arm::EagerCompact => "eager_compact_transfer",
            Arm::LazyBase => "lazy_splice_base",
            Arm::LazyDirect => "lazy_direct_transfer",
            Arm::LazyDirectPool => "lazy_direct_transfer_pool",
            Arm::LazyCompact => "lazy_compact_transfer",
            Arm::LazyCompactPool => "lazy_compact_transfer_pool",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "eager_splice_base" => Arm::EagerBase,
            "eager_direct_transfer" => Arm::EagerDirect,
            "eager_compact_transfer" => Arm::EagerCompact,
            "lazy_splice_base" => Arm::LazyBase,
            "lazy_direct_transfer" => Arm::LazyDirect,
            "lazy_direct_transfer_pool" => Arm::LazyDirectPool,
            "lazy_compact_transfer" => Arm::LazyCompact,
            "lazy_compact_transfer_pool" => Arm::LazyCompactPool,
            other => panic!("unknown arm: {other}"),
        }
    }

    fn is_lazy(self) -> bool {
        matches!(
            self,
            Arm::LazyBase
                | Arm::LazyDirect
                | Arm::LazyDirectPool
                | Arm::LazyCompact
                | Arm::LazyCompactPool
        )
    }

    fn run_induce(
        self,
        kern: &mut ProbeKernel,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> (u32, u32, usize) {
        match self {
            Arm::EagerBase => kern.induce_cells_splice_geo(budget, out).unwrap(),
            Arm::EagerDirect => kern.induce_cells_direct_transfer(budget, out).unwrap(),
            Arm::EagerCompact => kern.induce_cells_compact_transfer(budget, out).unwrap(),
            Arm::LazyBase => kern.induce_lazy_splice(budget, out).unwrap(),
            Arm::LazyDirect => kern.induce_lazy_direct_transfer(budget, out).unwrap(),
            Arm::LazyDirectPool => kern.induce_lazy_direct_transfer_pool(budget, out).unwrap(),
            Arm::LazyCompact => kern.induce_lazy_compact_transfer(budget, out).unwrap(),
            Arm::LazyCompactPool => kern.induce_lazy_compact_transfer_pool(budget, out).unwrap(),
        }
    }
}

fn time_arm(arm: Arm, blocks: &[Block]) -> (u128, u64) {
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut induce_ns = 0u128;
    let mut checksum = 0u64;
    for b in blocks {
        if arm.is_lazy() {
            kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        } else {
            kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        }
        let t0 = Instant::now();
        let (w, l, c) = arm.run_induce(&mut kern, b.n, &mut out);
        induce_ns += t0.elapsed().as_nanos();
        checksum = checksum.wrapping_add((w as u64) ^ ((l as u64) << 1) ^ (c as u64));
    }
    black_box(checksum);
    (induce_ns, checksum)
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.total_cmp(b));
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn run_bench(path: &Path, rounds: usize, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let arms = [
        Arm::EagerBase,
        Arm::EagerDirect,
        Arm::EagerCompact,
        Arm::LazyBase,
        Arm::LazyDirect,
        Arm::LazyDirectPool,
        Arm::LazyCompact,
        Arm::LazyCompactPool,
    ];
    // Warmup
    for &arm in &arms {
        let _ = time_arm(arm, &blocks);
    }

    let mut per_round_ms = vec![[0.0f64; 8]; rounds];
    let mut tsv_lines = Vec::new();
    tsv_lines.push(
        "round\teager_splice_base_ms\teager_direct_transfer_ms\teager_compact_transfer_ms\tlazy_splice_base_ms\tlazy_direct_transfer_ms\tlazy_direct_transfer_pool_ms\tlazy_compact_transfer_ms\tlazy_compact_transfer_pool_ms"
            .to_string(),
    );

    for (r, row) in per_round_ms.iter_mut().enumerate() {
        let mut order: Vec<usize> = (0..8).collect();
        order.rotate_left(r % 8);
        if r % 2 == 1 {
            order.reverse();
        }
        let mut ref_cs = None;
        for &idx in &order {
            let (ns, cs) = time_arm(arms[idx], &blocks);
            row[idx] = ns as f64 / 1e6;
            if let Some(rc) = ref_cs {
                assert_eq!(cs, rc, "checksum mismatch on arm {}", arms[idx].name());
            } else {
                ref_cs = Some(cs);
            }
        }
        tsv_lines.push(format!(
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            r + 1,
            row[0],
            row[1],
            row[2],
            row[3],
            row[4],
            row[5],
            row[6],
            row[7],
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    println!(
        "=== Interleaved Paired Container Bench ({} blocks, {} rounds, 2-vCPU VM container-only) ===",
        blocks.len(),
        rounds
    );
    for (i, &arm) in arms.iter().enumerate() {
        let vals: Vec<f64> = per_round_ms.iter().map(|row| row[i]).collect();
        let med = median(vals.clone());
        let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let base_i = if arm.is_lazy() { 3 } else { 0 };
        let ratios: Vec<f64> = per_round_ms
            .iter()
            .map(|row| row[i] / row[base_i])
            .collect();
        let rmed = median(ratios.clone());
        let rmin = ratios.iter().copied().fold(f64::INFINITY, f64::min);
        let rmax = ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let faster = ratios.iter().filter(|&&x| x < 1.0).count();
        println!(
            "{:<27} med={:>7.2} ms [{:>7.2}, {:>7.2}] stab={:.4}x | paired={:.4}x [{:.4}, {:.4}] faster={}/{}",
            arm.name(),
            med,
            min_v,
            max_v,
            max_v / min_v,
            rmed,
            rmin,
            rmax,
            faster,
            rounds
        );
    }
}

fn run_callgrind_target(arm: Arm, path: &Path, every: usize, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut total_cells = 0usize;
    let mut count = 0usize;
    for (i, b) in blocks.iter().enumerate() {
        if i % every != 0 {
            continue;
        }
        if arm.is_lazy() {
            kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        } else {
            kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        }
        let (w, l, c) = arm.run_induce(&mut kern, b.n, &mut out);
        black_box((w, l, c));
        total_cells += c;
        count += 1;
    }
    eprintln!(
        "callgrind-target arm={} blocks={} cells={}",
        arm.name(),
        count,
        total_cells
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: cells-tie-phase-direct-transfer <extract-wikidata|verify|census|bench|callgrind-target> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract-wikidata" => {
            extract_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "verify" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(1);
            run_verify(Path::new(&args[2]), min_rows);
        }
        "census" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(65536);
            let tsv = args.get(4).map(|s| Path::new(s.as_str()));
            run_census(Path::new(&args[2]), min_rows, tsv);
        }
        "bench" => {
            let rounds: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(7);
            let min_rows: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(65536);
            let tsv = args.get(5).map(|s| Path::new(s.as_str()));
            run_bench(Path::new(&args[2]), rounds, min_rows, tsv);
        }
        "callgrind-target" => {
            let arm = Arm::from_str(&args[2]);
            let every: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(10);
            let min_rows: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(65536);
            run_callgrind_target(arm, Path::new(&args[3]), every, min_rows);
        }
        other => panic!("unknown command: {other}"),
    }
}
