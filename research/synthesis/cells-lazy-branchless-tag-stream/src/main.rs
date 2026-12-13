use cells_lazy_branchless_tag_stream::{column_to_recs, lf_walk_oracle, ProbeKernel, TagStreamCensus};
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

#[derive(Clone, Copy)]
enum Arm {
    LazySplice,
    Split,
    BtagReadOnly,
    BtagFull,
    BtagTopOnly,
    BtagTopLean,
}

const ALL_ARMS: [Arm; 6] = [
    Arm::LazySplice,
    Arm::Split,
    Arm::BtagReadOnly,
    Arm::BtagFull,
    Arm::BtagTopOnly,
    Arm::BtagTopLean,
];

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::LazySplice => "lazy_splice",
            Arm::Split => "lazy_splice_split",
            Arm::BtagReadOnly => "lazy_splice_btag_read_only",
            Arm::BtagFull => "lazy_splice_btag_full",
            Arm::BtagTopOnly => "lazy_splice_btag_top_only",
            Arm::BtagTopLean => "lazy_splice_btag_top_lean",
        }
    }

    fn from_name(s: &str) -> Self {
        match s {
            "lazy_splice" => Arm::LazySplice,
            "lazy_splice_split" => Arm::Split,
            "lazy_splice_btag_read_only" => Arm::BtagReadOnly,
            "lazy_splice_btag_full" => Arm::BtagFull,
            "lazy_splice_btag_top_only" => Arm::BtagTopOnly,
            "lazy_splice_btag_top_lean" => Arm::BtagTopLean,
            other => panic!("unknown arm {other}"),
        }
    }

    fn run(self, kern: &mut ProbeKernel, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        match self {
            Arm::LazySplice => kern.induce_lazy_splice(budget, out).unwrap(),
            Arm::Split => kern.induce_lazy_splice_split(budget, out).unwrap(),
            Arm::BtagReadOnly => kern.induce_lazy_splice_btag_read_only(budget, out).unwrap(),
            Arm::BtagFull => kern.induce_lazy_splice_btag_full(budget, out).unwrap(),
            Arm::BtagTopOnly => kern.induce_lazy_splice_btag_top_only(budget, out).unwrap(),
            Arm::BtagTopLean => kern.induce_lazy_splice_btag_top_lean(budget, out).unwrap(),
        }
    }
}

fn markov_order1_acc(trans: [u64; 4]) -> (f64, f64, f64) {
    let from0 = trans[0] + trans[1];
    let from1 = trans[2] + trans[3];
    let tot = from0 + from1;
    let p00 = if from0 > 0 { trans[0] as f64 / from0 as f64 } else { 0.0 };
    let p11 = if from1 > 0 { trans[3] as f64 / from1 as f64 } else { 0.0 };
    let best = trans[0].max(trans[1]) + trans[2].max(trans[3]);
    let acc = if tot > 0 { best as f64 / tot as f64 } else { 0.0 };
    (p00, p11, acc)
}

fn run_census(path: &Path, min_rows: usize, tsv_out: Option<&Path>) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut agg = TagStreamCensus::default();
    let mut total_rows = 0u64;
    let mut lines = Vec::new();
    lines.push(
        "block\tn\tletters\tcells\tfresh_iters\tfresh_top_slot\tfresh_top_stream\tfresh_top_tagged\tfresh_bot_slot\tfresh_bot_stream\tfresh_bot_tagged\tphase_top_stream\tphase_top_tagged\tphase_bot_stream\tphase_bot_tagged\ttop_t00\ttop_t01\ttop_t10\ttop_t11\tbot_t00\tbot_t01\tbot_t10\tbot_t11\tsettle_top_unsettled\tsettle_top_free0\tsettle_bot_unsettled\tsettle_bot_free0"
            .to_string(),
    );
    for b in &blocks {
        total_rows += b.n as u64;
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let c = kern.census_tag_stream(b.n, &mut out).unwrap();
        agg.add_assign(&c);
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx,
            b.n,
            c.letters,
            c.cells,
            c.fresh_iters,
            c.fresh_top_slot,
            c.fresh_top_stream,
            c.fresh_top_tagged,
            c.fresh_bot_slot,
            c.fresh_bot_stream,
            c.fresh_bot_tagged,
            c.phase_top_stream,
            c.phase_top_tagged,
            c.phase_bot_stream,
            c.phase_bot_tagged,
            c.fresh_top_trans[0],
            c.fresh_top_trans[1],
            c.fresh_top_trans[2],
            c.fresh_top_trans[3],
            c.fresh_bot_trans[0],
            c.fresh_bot_trans[1],
            c.fresh_bot_trans[2],
            c.fresh_bot_trans[3],
            c.settle_top_unsettled,
            c.settle_top_free_zero,
            c.settle_bot_unsettled,
            c.settle_bot_free_zero,
        ));
    }
    if let Some(p) = tsv_out {
        if let Some(par) = p.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(p, lines.join("\n") + "\n").unwrap();
    }
    let (tp00, tp11, tacc) = markov_order1_acc(agg.fresh_top_trans);
    let (bp00, bp11, bacc) = markov_order1_acc(agg.fresh_bot_trans);
    let top_rate = 100.0 * agg.fresh_top_tagged as f64 / agg.fresh_top_stream as f64;
    let bot_rate = 100.0 * agg.fresh_bot_tagged as f64 / agg.fresh_bot_stream as f64;
    let ph_top_rate = 100.0 * agg.phase_top_tagged as f64 / agg.phase_top_stream.max(1) as f64;
    let ph_bot_rate = 100.0 * agg.phase_bot_tagged as f64 / agg.phase_bot_stream.max(1) as f64;
    println!("=== TAG-STREAM CENSUS ({} blocks, {} rows, {} letters, {} cells) ===", blocks.len(), total_rows, agg.letters, agg.cells);
    println!("fresh_iters={} (closed={})", agg.fresh_iters, agg.closed_iters);
    println!(
        "fresh TOP: slot={} ({:.2}%), stream={} ({:.2}%), tagged={} ({:.2}% of stream)",
        agg.fresh_top_slot,
        100.0 * agg.fresh_top_slot as f64 / agg.fresh_iters as f64,
        agg.fresh_top_stream,
        100.0 * agg.fresh_top_stream as f64 / agg.fresh_iters as f64,
        agg.fresh_top_tagged,
        top_rate
    );
    println!(
        "  TOP order-1 Markov: P(0|0)={:.4} P(1|1)={:.4} static_acc={:.2}% (error={:.2}%)",
        tp00, tp11, 100.0 * tacc, 100.0 * (1.0 - tacc)
    );
    println!(
        "fresh BOT: slot={} ({:.2}%), stream={} ({:.2}%), tagged={} ({:.2}% of stream)",
        agg.fresh_bot_slot,
        100.0 * agg.fresh_bot_slot as f64 / agg.fresh_iters as f64,
        agg.fresh_bot_stream,
        100.0 * agg.fresh_bot_stream as f64 / agg.fresh_iters as f64,
        agg.fresh_bot_tagged,
        bot_rate
    );
    println!(
        "  BOT order-1 Markov: P(0|0)={:.4} P(1|1)={:.4} static_acc={:.2}% (error={:.2}%)",
        bp00, bp11, 100.0 * bacc, 100.0 * (1.0 - bacc)
    );
    println!(
        "phase TOP stream={} (tagged={} {:.2}%), phase BOT stream={} (tagged={} {:.2}%)",
        agg.phase_top_stream, agg.phase_top_tagged, ph_top_rate,
        agg.phase_bot_stream, agg.phase_bot_tagged, ph_bot_rate
    );
    println!(
        "settle_top: unsettled={} (free==0: {}, {:.2}%); settle_bot: unsettled={} (free==0: {}, {:.2}%)",
        agg.settle_top_unsettled,
        agg.settle_top_free_zero,
        100.0 * agg.settle_top_free_zero as f64 / agg.settle_top_unsettled.max(1) as f64,
        agg.settle_bot_unsettled,
        agg.settle_bot_free_zero,
        100.0 * agg.settle_bot_free_zero as f64 / agg.settle_bot_unsettled.max(1) as f64,
    );
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut kernels: [ProbeKernel; 6] = Default::default();
    let mut outs: [Vec<u8>; 6] = Default::default();
    let mut total_cells = 0u64;
    for b in &blocks {
        kernels[0].slots_lazy(b.n, &b.recs, b.p, b.n, &mut outs[0]).unwrap();
        let (w0, l0, c0) = Arm::LazySplice.run(&mut kernels[0], b.n, &mut outs[0]);
        let peak0 = kernels[0].lazy_peak();
        let rules0 = kernels[0].rule_bytes().to_vec();
        let arena0 = kernels[0].arena_bytes().to_vec();
        kernels[0].write_owned(w0, l0, b.n, &mut outs[0]);
        assert_eq!(outs[0], b.expected, "baseline mismatch on block {}", b.idx);
        total_cells += c0 as u64;

        for (i, &arm) in ALL_ARMS.iter().enumerate().skip(1) {
            kernels[i].slots_lazy(b.n, &b.recs, b.p, b.n, &mut outs[i]).unwrap();
            let (w, l, c) = arm.run(&mut kernels[i], b.n, &mut outs[i]);
            assert_eq!(
                (w, l, c, kernels[i].lazy_peak()),
                (w0, l0, c0, peak0),
                "{} header/peak mismatch on block {}",
                arm.name(),
                b.idx
            );
            assert_eq!(
                kernels[i].rule_bytes(),
                rules0.as_slice(),
                "{} rule_bytes mismatch on block {}",
                arm.name(),
                b.idx
            );
            assert_eq!(
                kernels[i].arena_bytes(),
                arena0.as_slice(),
                "{} arena_bytes mismatch on block {}",
                arm.name(),
                b.idx
            );
            kernels[i].write_owned(w, l, b.n, &mut outs[i]);
            assert_eq!(
                outs[i], b.expected,
                "{} decoded output mismatch on block {}",
                arm.name(),
                b.idx
            );
        }
    }
    println!(
        "VERIFY PASS: {} — {} blocks, {} cells, all 6 arms bit-exact (rules, arena, peak, output) with reused buffers",
        path.display(),
        blocks.len(),
        total_cells
    );
}

fn time_arm(arm: Arm, blocks: &[Block], kern: &mut ProbeKernel, out: &mut Vec<u8>) -> (u128, u128, u64) {
    let mut slots_ns = 0u128;
    let mut induce_ns = 0u128;
    let mut fold = 0u64;
    for b in blocks {
        let t0 = Instant::now();
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, out).unwrap();
        let t1 = Instant::now();
        let (w, l, c) = black_box(arm.run(kern, b.n, out));
        let t2 = Instant::now();
        slots_ns += (t1 - t0).as_nanos();
        induce_ns += (t2 - t1).as_nanos();
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64) ^ (c as u64) ^ (kern.lazy_peak() as u64));
    }
    (slots_ns, induce_ns, fold)
}

fn run_bench(path: &Path, min_rows: usize, rounds: usize) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    for &arm in &ALL_ARMS {
        let _ = time_arm(arm, &blocks, &mut kern, &mut out);
    }

    let mut results: [Vec<f64>; 6] = Default::default();
    let mut ratios: [Vec<f64>; 6] = Default::default();

    println!(
        "=== CONTAINER PAIRED BENCH: {} ({} blocks, {} rounds; 2-vCPU container, NOT workstation i9) ===",
        path.display(),
        blocks.len(),
        rounds
    );
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..ALL_ARMS.len()).collect();
        order.rotate_left(r % ALL_ARMS.len());
        if r % 2 == 1 {
            order.reverse();
        }
        let mut round_ms = [0.0f64; 6];
        let mut folds = [0u64; 6];
        for &idx in &order {
            let (_s_ns, i_ns, fold) = time_arm(ALL_ARMS[idx], &blocks, &mut kern, &mut out);
            round_ms[idx] = i_ns as f64 / 1e6;
            folds[idx] = fold;
        }
        for idx in 1..ALL_ARMS.len() {
            assert_eq!(folds[0], folds[idx], "fold mismatch for {}", ALL_ARMS[idx].name());
        }
        for idx in 0..ALL_ARMS.len() {
            results[idx].push(round_ms[idx]);
            ratios[idx].push(round_ms[idx] / round_ms[0]);
        }
        println!(
            "round {:>2}: base={:6.2}ms | split={:6.2}ms({:.4}x) | read_only={:6.2}ms({:.4}x) | full={:6.2}ms({:.4}x) | top_only={:6.2}ms({:.4}x) | top_lean={:6.2}ms({:.4}x)",
            r + 1,
            round_ms[0],
            round_ms[1], round_ms[1] / round_ms[0],
            round_ms[2], round_ms[2] / round_ms[0],
            round_ms[3], round_ms[3] / round_ms[0],
            round_ms[4], round_ms[4] / round_ms[0],
            round_ms[5], round_ms[5] / round_ms[0],
        );
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        (v[v.len() / 2], v[0], v[v.len() - 1])
    };
    println!("--- summary (induce_ns median [min, max]) ---");
    for (idx, arm) in ALL_ARMS.iter().enumerate() {
        let (med, lo, hi) = stats(&mut results[idx]);
        let (rmed, rlo, rhi) = stats(&mut ratios[idx]);
        let faster = ratios[idx].iter().filter(|&&x| x < 1.0).count();
        println!(
            "{:<28} {:7.2} ms [{:6.2}, {:6.2}] | paired ratio median={:.4}x [{:.4}, {:.4}] | faster {}/{}",
            arm.name(),
            med,
            lo,
            hi,
            rmed,
            rlo,
            rhi,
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
    let arm = Arm::from_name(arm_name);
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
            .wrapping_add(((w as u64) << 32) ^ (l as u64) ^ (kern.lazy_peak() as u64));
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
        eprintln!("usage: cells-lazy-branchless-tag-stream <extract-wikidata|census|verify|bench|callgrind-target> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract-wikidata" => {
            extract_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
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
            run_bench(Path::new(&args[2]), min_rows, rounds);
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
