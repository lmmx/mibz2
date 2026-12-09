use cells_width1_tie_batching::{
    column_to_recs, lf_walk_oracle, FreshSnapshot, ProbeKernel, TieCensus,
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

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut agg = TieCensus::default();
    let mut tsv_lines = Vec::new();
    tsv_lines.push(
        "block\tn\tletters\tcells\tties\tties_w1\tfresh_w1\tpost_strict_w1\tw1_direct_slot\tw1_tag_slot\tw1_top_slot_bot_stream\tw1_top_stream_bot_slot\tw1_both_stream\timm_top\timm_bot\tre_d1_top\tre_d1_bot\tre_d2_top\tre_d2_bot\tre_d3p_top\tre_d3p_bot\tsettled_re_d1\tsettled_re_d2p\tw1_streaks\tsettled_w1_streaks"
            .to_string(),
    );

    for b in &blocks {
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let st = kern.census_ties(b.n, &mut out).unwrap();
        agg.add(&st);
        let re_d3p_top = st.all_reentry_d3_top + st.all_reentry_d4_7_top + st.all_reentry_d8p_top;
        let re_d3p_bot = st.all_reentry_d3_bot + st.all_reentry_d4_7_bot + st.all_reentry_d8p_bot;
        tsv_lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx, b.n, st.letters, st.cells, st.ties_total, st.ties_w1, st.ties_fresh_w1, st.ties_post_strict_w1,
            st.w1_direct_both_slot, st.w1_tag_both_slot, st.w1_top_slot_bot_stream, st.w1_top_stream_bot_slot, st.w1_both_stream,
            st.imm_tie_reuse_top, st.imm_tie_reuse_bot,
            st.all_reentry_d1_top, st.all_reentry_d1_bot,
            st.all_reentry_d2_top, st.all_reentry_d2_bot,
            re_d3p_top, re_d3p_bot,
            st.settled_reentry_d1_top + st.settled_reentry_d1_bot,
            st.settled_reentry_d2p_top + st.settled_reentry_d2p_bot,
            st.w1_streaks, st.settled_w1_streaks,
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    let pct = |x: u64, d: u64| 100.0 * (x as f64) / (d.max(1) as f64);
    println!(
        "=== TIE CENSUS: {} ({} blocks, min_rows={}) ===",
        path.display(),
        blocks.len(),
        min_rows
    );
    println!(
        "letters={} cells={} ties={} ({:.2}%) w1_ties={} ({:.2}% of ties, {:.2}% of cells)",
        agg.letters,
        agg.cells,
        agg.ties_total,
        pct(agg.ties_total, agg.cells),
        agg.ties_w1,
        pct(agg.ties_w1, agg.ties_total),
        pct(agg.ties_w1, agg.cells),
    );
    println!(
        "fresh_w1={} direct_slot={} ({:.2}%) tag_slot={} ({:.2}%) top_slot_bot_stream={} ({:.2}%) top_stream_bot_slot={} ({:.2}%) both_stream={} ({:.2}%)",
        agg.ties_fresh_w1,
        agg.w1_direct_both_slot, pct(agg.w1_direct_both_slot, agg.ties_fresh_w1),
        agg.w1_tag_both_slot, pct(agg.w1_tag_both_slot, agg.ties_fresh_w1),
        agg.w1_top_slot_bot_stream, pct(agg.w1_top_slot_bot_stream, agg.ties_fresh_w1),
        agg.w1_top_stream_bot_slot, pct(agg.w1_top_stream_bot_slot, agg.ties_fresh_w1),
        agg.w1_both_stream, pct(agg.w1_both_stream, agg.ties_fresh_w1),
    );
}

#[derive(Clone, Copy)]
enum Arm {
    LazySplice,
    TieScalar,
    TieScalarRelink,
    TieBatchSettled,
    TieBatchAll,
}

impl Arm {
    const ALL: [Arm; 5] = [
        Arm::LazySplice,
        Arm::TieScalar,
        Arm::TieScalarRelink,
        Arm::TieBatchSettled,
        Arm::TieBatchAll,
    ];

    fn name(self) -> &'static str {
        match self {
            Arm::LazySplice => "lazy_splice",
            Arm::TieScalar => "tie_scalar",
            Arm::TieScalarRelink => "tie_scalar_relink",
            Arm::TieBatchSettled => "tie_batch_settled",
            Arm::TieBatchAll => "tie_batch_all",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "lazy_splice" => Arm::LazySplice,
            "tie_scalar" => Arm::TieScalar,
            "tie_scalar_relink" => Arm::TieScalarRelink,
            "tie_batch_settled" => Arm::TieBatchSettled,
            "tie_batch_all" => Arm::TieBatchAll,
            other => panic!("unknown arm {other}"),
        }
    }

    fn run(self, kern: &mut ProbeKernel, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        match self {
            Arm::LazySplice => kern.induce_lazy_splice(budget, out).unwrap(),
            Arm::TieScalar => kern.induce_lazy_tie_scalar(budget, out).unwrap(),
            Arm::TieScalarRelink => kern.induce_lazy_tie_scalar_relink(budget, out).unwrap(),
            Arm::TieBatchSettled => kern.induce_lazy_tie_batch_settled(budget, out).unwrap(),
            Arm::TieBatchAll => kern.induce_lazy_tie_batch_all(budget, out).unwrap(),
        }
    }

    fn run_traced(
        self,
        kern: &mut ProbeKernel,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> (u32, u32, usize) {
        match self {
            Arm::LazySplice => kern.induce_lazy_splice_traced(budget, out, snaps).unwrap(),
            Arm::TieScalar => kern.induce_lazy_tie_scalar_traced(budget, out, snaps).unwrap(),
            Arm::TieScalarRelink => kern
                .induce_lazy_tie_scalar_relink_traced(budget, out, snaps)
                .unwrap(),
            Arm::TieBatchSettled => kern
                .induce_lazy_tie_batch_settled_traced(budget, out, snaps)
                .unwrap(),
            Arm::TieBatchAll => kern
                .induce_lazy_tie_batch_all_traced(budget, out, snaps)
                .unwrap(),
        }
    }
}

fn assert_snaps_match(base: &[FreshSnapshot], arm: &[FreshSnapshot], label: &str) {
    assert_eq!(arm[0], base[0], "{label}: init snapshot mismatch");
    let mut bi = 0usize;
    for s in arm {
        while bi < base.len()
            && (base[bi].cells < s.cells
                || (base[bi].cells == s.cells && base[bi].top_order.len() > s.top_order.len()))
        {
            bi += 1;
        }
        assert!(
            bi < base.len() && s == &base[bi],
            "{label}: intermediate logical state mismatch at cells={}",
            s.cells
        );
        bi += 1;
    }
    assert_eq!(
        arm.last().unwrap(),
        base.last().unwrap(),
        "{label}: final snapshot mismatch"
    );
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut k0 = ProbeKernel::default();
    let mut k1 = ProbeKernel::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut total_cells = 0u64;
    let mut state_blocks_checked = 0usize;
    let mut sum_peak_base = 0u64;
    let mut sum_peak_relink = 0u64;

    for b in &blocks {
        out0.clear();
        out0.extend(b.expected.iter().map(|x| !x));
        k0.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        // Run full intermediate-state tracing on small real blocks (`n <= 4096`) to verify
        // real-data intermediate logical state in addition to all 39,758 small columns.
        let trace_state = b.n <= 4096;
        let mut base_snaps = Vec::new();
        let (w0, l0, c0) = if trace_state {
            state_blocks_checked += 1;
            Arm::LazySplice.run_traced(&mut k0, b.n, &mut out0, &mut base_snaps)
        } else {
            Arm::LazySplice.run(&mut k0, b.n, &mut out0)
        };
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        let peak0 = k0.lazy_peak();
        sum_peak_base += peak0 as u64;
        k0.write_owned(w0, l0, b.n, &mut out0);
        assert_eq!(out0, b.expected, "lazy_splice mismatch block {}", b.idx);

        for &arm in &Arm::ALL[1..] {
            out1.clear();
            out1.extend(b.expected.iter().map(|x| !x));
            k1.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
            let mut snaps = Vec::new();
            let (w1, l1, c1) = if trace_state {
                arm.run_traced(&mut k1, b.n, &mut out1, &mut snaps)
            } else {
                arm.run(&mut k1, b.n, &mut out1)
            };
            assert_eq!(
                (w1, l1, c1),
                (w0, l0, c0),
                "{} header mismatch block {}",
                arm.name(),
                b.idx
            );
            assert_eq!(
                k1.rule_bytes(),
                rules0.as_slice(),
                "{} rules mismatch block {}",
                arm.name(),
                b.idx
            );
            assert_eq!(
                k1.arena_bytes(),
                arena0.as_slice(),
                "{} arena mismatch block {}",
                arm.name(),
                b.idx
            );
            match arm {
                Arm::TieScalar | Arm::TieBatchSettled => {
                    assert_eq!(k1.lazy_peak(), peak0, "{} peak mismatch block {}", arm.name(), b.idx);
                }
                Arm::TieScalarRelink => {
                    assert!(k1.lazy_peak() <= peak0, "{} peak grew block {}", arm.name(), b.idx);
                    sum_peak_relink += k1.lazy_peak() as u64;
                }
                Arm::TieBatchAll => {
                    assert!(k1.lazy_peak() <= peak0, "{} peak grew block {}", arm.name(), b.idx);
                }
                Arm::LazySplice => unreachable!(),
            }
            if trace_state {
                assert_snaps_match(&base_snaps, &snaps, &format!("{} blk {}", arm.name(), b.idx));
            }
            k1.write_owned(w1, l1, b.n, &mut out1);
            assert_eq!(out1, b.expected, "{} output mismatch block {}", arm.name(), b.idx);
        }
        total_cells += c0 as u64;
    }
    println!(
        "VERIFY PASS: {} ({} blocks, {} cells, {} traced intermediate-state blocks): all 5 arms 100% bit-exact rules+arena+output vs LF walk | sum peak slots: base={} relink={} ({:.4}x)",
        path.display(),
        blocks.len(),
        total_cells,
        state_blocks_checked,
        sum_peak_base,
        sum_peak_relink,
        sum_peak_relink as f64 / sum_peak_base.max(1) as f64,
    );
}

fn time_arm(arm: Arm, blocks: &[Block], kern: &mut ProbeKernel, out: &mut Vec<u8>) -> (u128, u64) {
    let mut induce_ns = 0u128;
    let mut fold = 0u64;
    for b in blocks {
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, out).unwrap();
        let t0 = Instant::now();
        let (w, l, c) = black_box(arm.run(kern, b.n, out));
        let t1 = Instant::now();
        induce_ns += (t1 - t0).as_nanos();
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64) ^ (c as u64));
    }
    (induce_ns, fold)
}

fn run_bench(path: &Path, min_rows: usize, rounds: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    for &arm in &Arm::ALL {
        let _ = time_arm(arm, &blocks, &mut kern, &mut out);
    }

    let mut results: [Vec<f64>; 5] = Default::default();
    let mut ratios: [Vec<f64>; 4] = Default::default();
    let mut tsv_lines = Vec::new();
    tsv_lines.push("round\tlazy_splice_ms\ttie_scalar_ms\ttie_scalar_relink_ms\ttie_batch_settled_ms\ttie_batch_all_ms\tratio_tie_scalar\tratio_tie_scalar_relink\tratio_tie_batch_settled\tratio_tie_batch_all".to_string());

    println!(
        "=== CONTAINER PAIRED BENCH: {} ({} blocks, {} rounds; NOT workstation i9) ===",
        path.display(),
        blocks.len(),
        rounds
    );
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..5).collect();
        order.rotate_left(r % 5);
        if r % 2 == 1 {
            order.reverse();
        }
        let mut round_ms = [0.0f64; 5];
        let mut folds = [0u64; 5];
        for &idx in &order {
            let (i_ns, fold) = time_arm(Arm::ALL[idx], &blocks, &mut kern, &mut out);
            round_ms[idx] = i_ns as f64 / 1e6;
            folds[idx] = fold;
        }
        for idx in 1..5 {
            assert_eq!(folds[0], folds[idx], "fold mismatch arm {idx}");
        }
        for idx in 0..5 {
            results[idx].push(round_ms[idx]);
        }
        let mut rr = [0.0f64; 4];
        for idx in 0..4 {
            rr[idx] = round_ms[idx + 1] / round_ms[0];
            ratios[idx].push(rr[idx]);
        }
        println!(
            "round {:>2}: base={:6.2}ms | scalar={:6.2}ms({:.4}x) | relink={:6.2}ms({:.4}x) | b_set={:6.2}ms({:.4}x) | b_all={:6.2}ms({:.4}x)",
            r + 1, round_ms[0], round_ms[1], rr[0], round_ms[2], rr[1], round_ms[3], rr[2], round_ms[4], rr[3]
        );
        tsv_lines.push(format!(
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.5}\t{:.5}\t{:.5}\t{:.5}",
            r + 1, round_ms[0], round_ms[1], round_ms[2], round_ms[3], round_ms[4],
            rr[0], rr[1], rr[2], rr[3]
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        (v[v.len() / 2], v[0], v[v.len() - 1])
    };
    let (m0, lo0, hi0) = stats(&mut results[0]);
    println!("--- summary (induce_ns median [min, max]) ---");
    println!(
        "{:<18} {:7.2} ms [{:.2}, {:.2}] (max/min {:.4}x)",
        Arm::ALL[0].name(),
        m0,
        lo0,
        hi0,
        hi0 / lo0
    );
    for idx in 1..5 {
        let (m, lo, hi) = stats(&mut results[idx]);
        let (mr, lor, hir) = stats(&mut ratios[idx - 1]);
        let faster = ratios[idx - 1].iter().filter(|&&x| x < 1.0).count();
        println!(
            "{:<18} {:7.2} ms [{:.2}, {:.2}] | paired ratio median={:.4}x [{:.4}, {:.4}] ({}/{} faster)",
            Arm::ALL[idx].name(),
            m,
            lo,
            hi,
            mr,
            lor,
            hir,
            faster,
            rounds
        );
    }
}

fn run_callgrind_target(arm_name: &str, path: &Path, every: usize, min_rows: usize) {
    let all = load_blocks(path, min_rows, false);
    let blocks: Vec<&Block> = all
        .iter()
        .enumerate()
        .filter(|(i, _)| i % every == 0)
        .map(|(_, b)| b)
        .collect();
    let arm = Arm::from_str(arm_name);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut fold = 0u64;
    let mut cells = 0u64;
    for b in &blocks {
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let (w, l, c) = black_box(arm.run(&mut kern, b.n, &mut out));
        cells += c as u64;
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64));
    }
    println!(
        "arm={} blocks={} cells={} fold={}",
        arm.name(),
        blocks.len(),
        cells,
        fold
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: cells-width1-tie-batching <extract-wikidata|census|verify|bench|callgrind-target> ..."
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract-wikidata" => extract_wikidata(Path::new(&args[2]), Path::new(&args[3])),
        "census" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(65536);
            let tsv = args.get(4).map(|s| Path::new(s.as_str()));
            run_census(Path::new(&args[2]), min_rows, tsv);
        }
        "verify" => {
            let min_rows: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(1);
            run_verify(Path::new(&args[2]), min_rows);
        }
        "bench" => {
            let rounds: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(7);
            let min_rows: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(65536);
            let tsv = args.get(5).map(|s| Path::new(s.as_str()));
            run_bench(Path::new(&args[2]), min_rows, rounds, tsv);
        }
        "callgrind-target" => {
            let arm = &args[2];
            let path = Path::new(&args[3]);
            let every: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(10);
            let min_rows: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(65536);
            run_callgrind_target(arm, path, every, min_rows);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
