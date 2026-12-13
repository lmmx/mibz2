#![forbid(unsafe_code)]

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::{decode_block, Kernels, Scratch};
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;
use width_ordered_budget_one_closure::dense_oracle::{find_minimal_k2_counterexample, DenseBwt};
use width_ordered_budget_one_closure::evaluator::{CoreEvaluator, EvalMetrics};
use width_ordered_budget_one_closure::frozen_ref::{
    woc_vertices_sorted, FrozenInitial, FrozenMeter, FrozenNetwork,
};
use width_ordered_budget_one_closure::{
    bytes_to_runs, run_woc1, symbols_to_runs, RefinedColumn, WocMetrics, BAND_LABELS, NUM_BANDS,
};

struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            buf: 0,
            bits: 0,
        }
    }
    fn put(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.buf >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.buf << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn build_wikidata(win_dir: &str, out_path: &str) {
    let mut combined = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    let k = Kernels::detect();
    for wi in 0..12 {
        let name = format!("w{wi:02}.bin");
        let data = fs::read(Path::new(win_dir).join(&name)).expect("read window");
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("find block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch<mibz2::bwt::OpenCells> = Scratch::default();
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
                    want.clear();
                    let c = decode_block(&b, k, &mut scratch, &mut want).expect("decode block");
                    assert_eq!(c, b.crc);
                    total_bytes += want.len();
                    blocks.push((bit, end, c));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End { .. }) => {
                    let at = end.div_ceil(8) as usize;
                    if at + 4 > data.len() || &data[at..at + 3] != b"BZh" {
                        break;
                    }
                    level = (data[at + 3] - b'0') as u32;
                    bit = (at + 4) as u64 * 8;
                    syms = Vec::new();
                }
                Err(_) => break,
            }
        }
        let mut w = BitWriter::new();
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
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        combined.extend_from_slice(&stream);
    }
    fs::write(out_path, &combined).expect("write wikidata.bz2");
    println!(
        "Built {out_path}: {} bytes, {total_blocks} blocks, {total_bytes} decoded bytes",
        combined.len()
    );
}

fn check_one_small(l: &[u8], p: usize, check_truncated: bool) {
    let dense = DenseBwt::new(l, p);
    let runs = bytes_to_runs(l);
    let col = RefinedColumn::from_runs(&runs, l.len() as u32, p as u32);
    let woc = run_woc1(&col, 1);

    let finit = FrozenInitial::from_refined(&col);
    let mut fnet = FrozenNetwork::new(&finit);
    fnet.first();

    assert_eq!(
        woc.closed_cycle, fnet.closed,
        "cycle detection mismatch on L={l:?} p={p}"
    );
    if !dense.is_primitive() {
        // Non-primitive input: either both hit a cycle or both leave an identical valid 1-core.
        if !woc.closed_cycle {
            assert_eq!(woc_vertices_sorted(&woc.core), fnet.live_vertices_sorted());
        }
        return;
    }

    assert!(!woc.closed_cycle, "false cycle on primitive L={l:?} p={p}");
    assert_eq!(
        woc_vertices_sorted(&woc.core),
        fnet.live_vertices_sorted(),
        "1-core vertex set mismatch on L={l:?} p={p}"
    );
    assert_eq!(woc.metrics.vertices, fnet.b.vertices);
    assert_eq!(woc.metrics.edges, fnet.b.edges);
    assert_eq!(woc.metrics.mass, fnet.b.slots);
    assert_eq!(woc.metrics.total_cuts, fnet.b.paths);
    assert_eq!(woc.metrics.smooth, fnet.b.joined);

    // Independent dense slot-by-slot & full-walk audit.
    dense.verify_core(&woc.core, &woc.book, true);

    // Direct CoreEvaluator check (both SLP and flat).
    let eval = CoreEvaluator::build(&col, &woc.core);
    let want = dense.decode_forward();
    let mut out1 = Vec::new();
    eval.evaluate_slp(&woc.book, &mut out1);
    assert_eq!(out1, want, "CoreEvaluator SLP mismatch on L={l:?} p={p}");
    let mut out2 = Vec::new();
    eval.evaluate_flat_words(&woc.book, &mut out2);
    assert_eq!(out2, want, "CoreEvaluator flat mismatch on L={l:?} p={p}");

    // Direct WOC-1 -> Frozen K>=2 completion check.
    let mut handoff = FrozenNetwork::from_woc1(&finit, &col, woc);
    for k in 2..=l.len() {
        if handoff.root().is_some() {
            break;
        }
        handoff.sweep(k);
    }
    let root = handoff.root().expect("handoff did not close primitive BWT");
    let mut out3 = Vec::new();
    handoff.words.spell(root, &mut out3);
    assert_eq!(
        out3, want,
        "WOC-1 + Frozen-K>=2 spelling mismatch on L={l:?} p={p}"
    );

    if check_truncated {
        for &wmin in &[2u32, 4u32] {
            let tw = run_woc1(&col, wmin);
            assert!(!tw.closed_cycle);
            dense.verify_core(&tw.core, &tw.book, false);
            let teval = CoreEvaluator::build(&col, &tw.core);
            let mut tout = Vec::new();
            teval.evaluate_flat_words(&tw.book, &mut tout);
            assert_eq!(
                tout, want,
                "truncated w_min={wmin} mismatch on L={l:?} p={p}"
            );
        }
    }
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }
}

fn forward_bwt(v: &[u8]) -> (Vec<u8>, usize) {
    let n = v.len();
    let mut ids: Vec<usize> = (0..n).collect();
    ids.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = v[(a + k) % n];
            let cb = v[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut p = 0usize;
    for (rank, &pos) in ids.iter().enumerate() {
        if pos == 0 {
            p = rank;
        }
        l.push(v[(pos + n - 1) % n]);
    }
    (l, p)
}

fn verify_small() {
    let t0 = Instant::now();
    let mut prim_bin = 0usize;
    let mut nonprim_bin = 0usize;
    for n in 1usize..=11 {
        for mask in 0usize..(1usize << n) {
            let mut l = vec![0u8; n];
            for (i, slot) in l.iter_mut().enumerate() {
                *slot = ((mask >> i) & 1) as u8;
            }
            let d = DenseBwt::new(&l, 0);
            if d.is_primitive() {
                for p in 0..n {
                    check_one_small(&l, p, n <= 8);
                    prim_bin += 1;
                }
            } else if n <= 9 {
                for p in 0..n {
                    check_one_small(&l, p, false);
                    nonprim_bin += 1;
                }
            }
        }
    }

    let mut prim_ter = 0usize;
    for n in 1usize..=8 {
        let total = 3usize.pow(n as u32);
        for code in 0..total {
            let mut x = code;
            let mut l = vec![0u8; n];
            for slot in &mut l {
                *slot = (x % 3) as u8;
                x /= 3;
            }
            let d = DenseBwt::new(&l, 0);
            if d.is_primitive() {
                for p in 0..n {
                    check_one_small(&l, p, n <= 6);
                    prim_ter += 1;
                }
            }
        }
    }

    let mut rng = XorShift64(0x92117_deadbeef);
    let mut rand_prim = 0usize;
    let mut rand_nonprim = 0usize;
    for it in 0..5000 {
        let mut x = Vec::new();
        let m = 2 + rng.gen(18);
        let k_runs = 1 + rng.gen(34);
        for _ in 0..k_runs {
            let run_len = 1 + rng.gen(8);
            let sym = rng.gen(m) as u8;
            for _ in 0..run_len {
                x.push(sym);
            }
        }
        let (l, p) = if it % 3 != 0 {
            forward_bwt(&x)
        } else {
            let p = rng.gen(x.len());
            (x, p)
        };
        let d = DenseBwt::new(&l, p);
        check_one_small(&l, p, d.is_primitive());
        if d.is_primitive() {
            rand_prim += 1;
        } else {
            rand_nonprim += 1;
        }
    }

    println!(
        "PASS verify-small in {:.2}s: prim_bin={prim_bin}, nonprim_bin={nonprim_bin}, prim_ter={prim_ter}, rand_prim={rand_prim}, rand_nonprim={rand_nonprim}",
        t0.elapsed().as_secs_f64()
    );

    if let Some(cex) = find_minimal_k2_counterexample() {
        println!(
            "K=2 NON-MONOTONICITY COUNTEREXAMPLE (minimal n={}):",
            cex.l.len()
        );
        println!("  L = {:?}, p = {}", cex.l, cex.p);
        println!(
            "  narrow vertex = {:?}, wider vertex = {:?}",
            cex.narrow_vertex, cex.wider_vertex
        );
        println!("  detail: {}", cex.wider_gains_new_match_or_cut);
    } else {
        println!("No K=2 counterexample found up to n=11");
    }
}

fn load_blocks(bz2_path: &str) -> Vec<Symbols> {
    let data = fs::read(bz2_path).expect("read bz2");
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
        while let Item::Block(b) = read_item(&mut br, 9, Vec::new()).expect("read item") {
            blocks.push(b);
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    blocks
}

fn run_wikidata(bz2_path: &str, csv_path: Option<&str>, bench_rounds: usize) {
    let blocks = load_blocks(bz2_path);
    println!("Loaded {} blocks from {bz2_path}", blocks.len());
    let kernels = Kernels::detect();

    let mut csv_file = csv_path.map(|p| BufWriter::new(File::create(p).expect("create csv")));
    if let Some(w) = csv_file.as_mut() {
        writeln!(
            w,
            "block,n,runs,initial_strips,vertices,edges,mass,cuts,smooth,woc_scans,frozen_scans,frozen_rank_s1,frozen_propose_s1,frozen_dup_s1,woc_chains,woc_chains_scanned,woc_chains_skipped,woc_direct_core,woc_bytes,frozen_bytes,final_k"
        )
        .unwrap();
    }

    let mut woc_large = WocMetrics::default();
    let mut frozen_s1_large = FrozenMeter::default();
    let mut frozen_all_large = FrozenMeter::default();
    let mut woc_plus_f25_large = FrozenMeter::default();
    let mut eval_slp_large = EvalMetrics::default();
    let mut eval_flat_large = EvalMetrics::default();

    let mut large_count = 0usize;
    let mut total_decoded_bytes = 0usize;
    let mut total_large_n = 0u64;
    let mut total_large_runs = 0u64;
    let mut max_k_hist = [0usize; 8];
    let mut k5_blocks = Vec::new();

    // Also compute truncation sweep on large blocks for w_min in {1, 2, 4, 8, 16}.
    let trunc_ws = [1u32, 2, 4, 8, 16];
    let mut trunc_metrics: Vec<WocMetrics> = vec![WocMetrics::default(); trunc_ws.len()];
    let mut trunc_eval: Vec<EvalMetrics> = vec![EvalMetrics::default(); trunc_ws.len()];

    let mut scratch: Scratch<mibz2::bwt::OpenCells> = Scratch::default();
    let mut ref_out = Vec::new();
    let mut raw_bwt = Vec::new();
    let mut unrle_out = Vec::new();

    for (bi, b) in blocks.iter().enumerate() {
        ref_out.clear();
        let ref_crc = decode_block(b, kernels, &mut scratch, &mut ref_out).expect("mibz2 decode");
        assert_eq!(ref_crc, b.crc);
        total_decoded_bytes += ref_out.len();

        let (runs, n) = symbols_to_runs(b);
        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
        let is_large = n >= 500_000;
        if is_large {
            large_count += 1;
            total_large_n += n as u64;
            total_large_runs += runs.len() as u64;
        }

        // 1. Run WOC-1.
        let woc = run_woc1(&col, 1);
        assert!(!woc.closed_cycle, "unexpected cycle on block {bi}");

        // 2. Run Frozen-1 and compare exact 1-core!
        let finit = FrozenInitial::from_refined(&col);
        let mut fnet = FrozenNetwork::new(&finit);
        fnet.first();
        assert!(!fnet.closed);
        assert_eq!(
            woc_vertices_sorted(&woc.core),
            fnet.live_vertices_sorted(),
            "1-core vertex mismatch on block {bi}"
        );
        assert_eq!(woc.metrics.vertices, fnet.b.vertices);
        assert_eq!(woc.metrics.edges, fnet.b.edges);
        assert_eq!(woc.metrics.mass, fnet.b.slots);
        assert_eq!(woc.metrics.total_cuts, fnet.b.paths);
        assert_eq!(woc.metrics.smooth, fnet.b.joined);

        let f_s1_bytes = fnet.memory_bytes() as u64;
        let mut f_s1_meter = fnet.b.clone();
        f_s1_meter.working_bytes = f_s1_bytes;

        // 3. Complete Frozen K=2..5.
        let mut final_k = 1usize;
        for k in 2..=5 {
            if fnet.root().is_some() {
                break;
            }
            fnet.sweep(k);
            final_k = k;
        }
        let f_root = fnet.root().expect("Frozen did not close at K=5");
        fnet.words.spell(f_root, &mut raw_bwt);
        unrle_out.clear();
        unrle(&raw_bwt, &mut unrle_out, kernels).expect("unrle frozen");
        assert_eq!(unrle_out, ref_out, "Frozen bytes mismatch on block {bi}");
        assert_eq!(crc32(&unrle_out, kernels), b.crc);

        // 4. Direct 1-core CoreEvaluator (flat + SLP on large blocks; flat on all 431).
        let eval = CoreEvaluator::build(&col, &woc.core);
        let em_flat = eval.evaluate_flat_words(&woc.book, &mut raw_bwt);
        unrle_out.clear();
        unrle(&raw_bwt, &mut unrle_out, kernels).expect("unrle eval flat");
        assert_eq!(
            unrle_out, ref_out,
            "CoreEvaluator flat mismatch on block {bi}"
        );
        assert_eq!(crc32(&unrle_out, kernels), b.crc);

        let em_slp = if is_large {
            let em = eval.evaluate_slp(&woc.book, &mut raw_bwt);
            assert_eq!(raw_bwt.len(), n as usize);
            em
        } else {
            EvalMetrics::default()
        };

        // 5. WOC-1 -> Frozen K=2..5 handoff.
        let woc_metrics_copy = woc.metrics.clone();
        let mut hnet = FrozenNetwork::from_woc1(&finit, &col, woc);
        let mut hk = 1usize;
        for k in 2..=5 {
            if hnet.root().is_some() {
                break;
            }
            hnet.sweep(k);
            hk = k;
        }
        assert_eq!(hk, final_k, "final_k mismatch on block {bi}");
        let h_root = hnet.root().expect("WOC+Frozen2..5 did not close at K=5");
        hnet.words.spell(h_root, &mut raw_bwt);
        unrle_out.clear();
        unrle(&raw_bwt, &mut unrle_out, kernels).expect("unrle handoff");
        assert_eq!(unrle_out, ref_out, "WOC+Frozen2..5 mismatch on block {bi}");
        assert_eq!(crc32(&unrle_out, kernels), b.crc);

        if is_large {
            woc_large.add(&woc_metrics_copy);
            frozen_s1_large.add(&f_s1_meter);
            frozen_all_large.add(&fnet.b);
            woc_plus_f25_large.add(&hnet.b);
            eval_slp_large.add(&em_slp);
            eval_flat_large.add(&em_flat);
            max_k_hist[final_k] += 1;
            if final_k == 5 {
                k5_blocks.push(bi);
            }

            // Truncation sweep on large blocks.
            trunc_metrics[0].add(&woc_metrics_copy);
            trunc_eval[0].add(&em_flat);
            for (ti, &wmin) in trunc_ws.iter().enumerate().skip(1) {
                let tw = run_woc1(&col, wmin);
                assert!(!tw.closed_cycle);
                let te = CoreEvaluator::build(&col, &tw.core);
                let tem = te.evaluate_flat_words(&tw.book, &mut raw_bwt);
                assert_eq!(raw_bwt.len(), n as usize);
                trunc_metrics[ti].add(&tw.metrics);
                trunc_eval[ti].add(&tem);
            }
        }

        if let Some(w) = csv_file.as_mut() {
            writeln!(
                w,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                bi,
                n,
                runs.len(),
                woc_metrics_copy.initial_strips,
                woc_metrics_copy.vertices,
                woc_metrics_copy.edges,
                woc_metrics_copy.mass,
                woc_metrics_copy.total_cuts,
                woc_metrics_copy.smooth,
                woc_metrics_copy.total_scans,
                f_s1_meter.scans,
                f_s1_meter.rank,
                f_s1_meter.propose,
                f_s1_meter.again,
                woc_metrics_copy.chains_contracted,
                woc_metrics_copy.chains_scanned,
                woc_metrics_copy.chains_skipped_scan,
                woc_metrics_copy.direct_to_core,
                woc_metrics_copy.working_bytes,
                f_s1_bytes,
                final_k
            )
            .unwrap();
        }
    }

    println!("\n=== EXACT VERIFICATION SUMMARY (ALL 431 BLOCKS) ===");
    println!(
        "All {} blocks byte-exact + CRC-exact; total decoded bytes = {}",
        blocks.len(),
        total_decoded_bytes
    );
    println!("Large blocks (n >= 500k): {large_count}, total n = {total_large_n}, total L-runs = {total_large_runs}");
    println!(
        "Final budget histogram (large): k=3:{}, k=4:{}, k=5:{}",
        max_k_hist[3], max_k_hist[4], max_k_hist[5]
    );
    println!("K=5 blocks: {k5_blocks:?}");

    println!("\n=== STAGE 1 COMPARISON (233 LARGE BLOCKS): Frozen-1 vs WOC-1 ===");
    println!(
        "  initial_strips    : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.initial, woc_large.initial_strips
    );
    println!(
        "  1-core vertices   : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.vertices, woc_large.vertices
    );
    println!(
        "  1-core edges      : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.edges, woc_large.edges
    );
    println!(
        "  1-core mass       : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.slots, woc_large.mass
    );
    println!(
        "  budget-1 cuts     : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.paths, woc_large.total_cuts
    );
    println!(
        "  budget-1 products : Frozen-1 = {:>12} | WOC-1 = {:>12}",
        frozen_s1_large.joined, woc_large.smooth
    );
    println!(
        "  rank calls        : Frozen-1 = {:>12} | WOC-1 = {:>12} (-100.0%)",
        frozen_s1_large.rank, 0
    );
    println!(
        "  match proposals   : Frozen-1 = {:>12} | WOC-1 = {:>12} (-100.0%)",
        frozen_s1_large.propose, 0
    );
    println!(
        "  duplicate offers  : Frozen-1 = {:>12} | WOC-1 = {:>12} (-100.0%)",
        frozen_s1_large.again, 0
    );
    println!(
        "  boundary scans    : Frozen-1 = {:>12} | WOC-1 = {:>12} ({:+.2}%)",
        frozen_s1_large.scans,
        woc_large.total_scans,
        100.0 * (woc_large.total_scans as f64 - frozen_s1_large.scans as f64)
            / frozen_s1_large.scans as f64
    );
    println!(
        "    - init bucket scans = {}, cuts = {}",
        woc_large.initial_bucket_scans, woc_large.initial_bucket_cuts
    );
    println!(
        "    - chain scans       = {}, cuts = {}",
        woc_large.chain_scans, woc_large.chain_cuts
    );
    println!(
        "  chains contracted : {} (max_len={}, scanned={}, skipped_scan={}, direct_to_core={})",
        woc_large.chains_contracted,
        woc_large.chain_max_len,
        woc_large.chains_scanned,
        woc_large.chains_skipped_scan,
        woc_large.direct_to_core
    );
    println!(
        "  peak working mem  : Frozen-1 = {:.2} MiB | WOC-1 = {:.2} MiB ({:.2}x smaller)",
        frozen_s1_large.working_bytes as f64 / (1024.0 * 1024.0),
        woc_large.working_bytes as f64 / (1024.0 * 1024.0),
        frozen_s1_large.working_bytes as f64 / woc_large.working_bytes as f64
    );

    println!(
        "\n=== FULL K=1..5 COMPARISON (233 LARGE BLOCKS): Frozen-1..5 vs WOC-1 + Frozen-2..5 ==="
    );
    println!(
        "  total products    : Frozen = {:>12} | WOC+F25 = {:>12}",
        frozen_all_large.joined, woc_plus_f25_large.joined
    );
    println!(
        "  total rank calls  : Frozen = {:>12} | WOC+F25 = {:>12} ({:+.2}%)",
        frozen_all_large.rank,
        woc_plus_f25_large.rank,
        100.0 * (woc_plus_f25_large.rank as f64 - frozen_all_large.rank as f64)
            / frozen_all_large.rank as f64
    );
    println!(
        "  total proposals   : Frozen = {:>12} | WOC+F25 = {:>12} ({:+.2}%)",
        frozen_all_large.propose,
        woc_plus_f25_large.propose,
        100.0 * (woc_plus_f25_large.propose as f64 - frozen_all_large.propose as f64)
            / frozen_all_large.propose as f64
    );
    println!(
        "  total duplicates  : Frozen = {:>12} | WOC+F25 = {:>12} ({:+.2}%)",
        frozen_all_large.again,
        woc_plus_f25_large.again,
        100.0 * (woc_plus_f25_large.again as f64 - frozen_all_large.again as f64)
            / frozen_all_large.again as f64
    );
    println!(
        "  K>=2 finds/probes : Frozen = {}/{} | WOC+F25 = {}/{}",
        frozen_all_large.finds,
        frozen_all_large.probes,
        woc_plus_f25_large.finds,
        woc_plus_f25_large.probes
    );

    println!("\n=== WIDTH-STRATIFIED ANATOMY OF WOC-1 (233 LARGE BLOCKS) ===");
    println!(
        "{:>10} {:>12} {:>12} {:>12} {:>12} {:>12} {:>12} {:>12}",
        "band",
        "init_strips",
        "chains",
        "products",
        "chain_scans",
        "chain_cuts",
        "core_verts",
        "core_mass"
    );
    for (b, label) in BAND_LABELS.iter().enumerate().take(NUM_BANDS) {
        println!(
            "{:>10} {:>12} {:>12} {:>12} {:>12} {:>12} {:>12} {:>12}",
            label,
            woc_large.band_init_strips[b],
            woc_large.band_chains[b],
            woc_large.band_smooth[b],
            woc_large.band_chain_scans[b],
            woc_large.band_chain_cuts[b],
            woc_large.band_core_vertices[b],
            woc_large.band_core_mass[b],
        );
    }

    println!("\n=== TRUNCATION SWEEP WOC-1(w >= w_min) + DIRECT EVALUATOR (233 LARGE BLOCKS) ===");
    println!(
        "{:>6} {:>11} {:>11} {:>11} {:>12} {:>12} {:>10} {:>10}",
        "w_min",
        "products",
        "cuts",
        "core_verts",
        "core_edges",
        "walk_steps",
        "bytes/step",
        "max_graph_KiB"
    );
    for (ti, &wmin) in trunc_ws.iter().enumerate() {
        let tm = &trunc_metrics[ti];
        let te = &trunc_eval[ti];
        println!(
            "{:>6} {:>11} {:>11} {:>11} {:>12} {:>12} {:>10.3} {:>10.1}",
            wmin,
            tm.smooth,
            tm.total_cuts,
            tm.vertices,
            tm.edges,
            te.walk_steps,
            total_large_n as f64 / te.walk_steps as f64,
            te.graph_bytes as f64 / 1024.0,
        );
    }

    println!("\n=== DIRECT 1-CORE EVALUATOR ANATOMY (w_min=1, 233 LARGE BLOCKS) ===");
    println!(
        "  walk_steps       = {} (vs raw n = {}, {:.2}% reduction, {:.3} B/step)",
        eval_slp_large.walk_steps,
        total_large_n,
        100.0 * (1.0 - eval_slp_large.walk_steps as f64 / total_large_n as f64),
        total_large_n as f64 / eval_slp_large.walk_steps as f64
    );
    println!(
        "  deg1_steps       = {} ({:.1}%)",
        eval_slp_large.deg1_steps,
        100.0 * eval_slp_large.deg1_steps as f64 / eval_slp_large.walk_steps as f64
    );
    println!(
        "  linear_steps     = {} ({:.1}%)",
        eval_slp_large.linear_scan_steps,
        100.0 * eval_slp_large.linear_scan_steps as f64 / eval_slp_large.walk_steps as f64
    );
    println!(
        "  bsearch_steps    = {} ({:.1}%)",
        eval_slp_large.bsearch_steps,
        100.0 * eval_slp_large.bsearch_steps as f64 / eval_slp_large.walk_steps as f64
    );
    println!(
        "  avg strip probes = {:.3} / step (total {})",
        eval_slp_large.total_strip_probes as f64 / eval_slp_large.walk_steps as f64,
        eval_slp_large.total_strip_probes
    );
    println!(
        "  slp_pops         = {} ({:.3} / emitted byte)",
        eval_slp_large.slp_pops,
        eval_slp_large.slp_pops as f64 / total_large_n as f64
    );
    println!(
        "  max graph_bytes  = {:.1} KiB | max flat_dict_bytes = {:.1} KiB",
        eval_flat_large.graph_bytes as f64 / 1024.0,
        eval_flat_large.flat_dict_bytes as f64 / 1024.0
    );

    if bench_rounds == 0 {
        return;
    }

    // Collect the 233 large blocks for paired alternating single-thread VM timing!
    let large_blocks: Vec<&Symbols> = blocks
        .iter()
        .filter(|b| symbols_to_runs(b).1 >= 500_000)
        .collect();
    assert_eq!(large_blocks.len(), 233);

    println!("\n=== PAIRED ALTERNATING SINGLE-THREAD VM TIMINGS ({bench_rounds} rounds, 233 large blocks, from Symbols) ===");
    let arm_names = [
        "1. Open (mibz2 decode_block: MTF+C+walk+RLE1+CRC)",
        "2. Frozen-1 stage-1 only (MTF+runs+Axis+Frozen-1)",
        "3. WOC-1 stage-1 only (MTF+runs+Refined+WOC-1)",
        "4. WOC-1(w>=2) stage-1 only (shared phrases only)",
        "5. Frozen-1..5 full decode (+SLP emit+RLE1+CRC)",
        "6. WOC-1 + Frozen-2..5 full decode (+SLP+RLE1+CRC)",
        "7. WOC-1 + CoreEval(flat) full decode (+RLE1+CRC)",
        "8. WOC-1(w>=2) + CoreEval(flat) full decode (+RLE1+CRC)",
    ];
    let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(bench_rounds); arm_names.len()];

    // Warmup 1 pass of Open and WOC-1.
    for b in &large_blocks[..8] {
        ref_out.clear();
        let _ = decode_block(b, kernels, &mut scratch, &mut ref_out).unwrap();
        let (runs, n) = symbols_to_runs(b);
        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
        let _ = run_woc1(&col, 1);
    }

    for round in 0..bench_rounds {
        // Alternate order on odd rounds to cancel drift.
        let order: Vec<usize> = if round % 2 == 0 {
            (0..arm_names.len()).collect()
        } else {
            (0..arm_names.len()).rev().collect()
        };
        for arm in order {
            let t0 = Instant::now();
            let mut checksum = 0u64;
            match arm {
                0 => {
                    for b in &large_blocks {
                        ref_out.clear();
                        let c = decode_block(b, kernels, &mut scratch, &mut ref_out).unwrap();
                        checksum = checksum.wrapping_add(c as u64);
                    }
                }
                1 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let finit = FrozenInitial::from_runs(&runs, n, b.orig_ptr);
                        let mut fnet = FrozenNetwork::new(&finit);
                        fnet.first();
                        checksum = checksum.wrapping_add(fnet.b.vertices);
                    }
                }
                2 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
                        let woc = run_woc1(&col, 1);
                        checksum = checksum.wrapping_add(woc.metrics.vertices);
                    }
                }
                3 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
                        let woc = run_woc1(&col, 2);
                        checksum = checksum.wrapping_add(woc.metrics.vertices);
                    }
                }
                4 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let finit = FrozenInitial::from_runs(&runs, n, b.orig_ptr);
                        let mut fnet = FrozenNetwork::new(&finit);
                        fnet.first();
                        for k in 2..=5 {
                            if fnet.root().is_some() {
                                break;
                            }
                            fnet.sweep(k);
                        }
                        let root = fnet.root().unwrap();
                        fnet.words.spell(root, &mut raw_bwt);
                        unrle_out.clear();
                        unrle(&raw_bwt, &mut unrle_out, kernels).unwrap();
                        let c = crc32(&unrle_out, kernels);
                        checksum = checksum.wrapping_add(c as u64);
                    }
                }
                5 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
                        let woc = run_woc1(&col, 1);
                        let finit = FrozenInitial::from_refined(&col);
                        let mut hnet = FrozenNetwork::from_woc1(&finit, &col, woc);
                        for k in 2..=5 {
                            if hnet.root().is_some() {
                                break;
                            }
                            hnet.sweep(k);
                        }
                        let root = hnet.root().unwrap();
                        hnet.words.spell(root, &mut raw_bwt);
                        unrle_out.clear();
                        unrle(&raw_bwt, &mut unrle_out, kernels).unwrap();
                        let c = crc32(&unrle_out, kernels);
                        checksum = checksum.wrapping_add(c as u64);
                    }
                }
                6 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
                        let woc = run_woc1(&col, 1);
                        let eval = CoreEvaluator::build(&col, &woc.core);
                        let _ = eval.evaluate_flat_words(&woc.book, &mut raw_bwt);
                        unrle_out.clear();
                        unrle(&raw_bwt, &mut unrle_out, kernels).unwrap();
                        let c = crc32(&unrle_out, kernels);
                        checksum = checksum.wrapping_add(c as u64);
                    }
                }
                7 => {
                    for b in &large_blocks {
                        let (runs, n) = symbols_to_runs(b);
                        let col = RefinedColumn::from_runs(&runs, n, b.orig_ptr);
                        let woc = run_woc1(&col, 2);
                        let eval = CoreEvaluator::build(&col, &woc.core);
                        let _ = eval.evaluate_flat_words(&woc.book, &mut raw_bwt);
                        unrle_out.clear();
                        unrle(&raw_bwt, &mut unrle_out, kernels).unwrap();
                        let c = crc32(&unrle_out, kernels);
                        checksum = checksum.wrapping_add(c as u64);
                    }
                }
                _ => unreachable!(),
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            times[arm].push(ms);
            std::hint::black_box(checksum);
        }
    }

    let median = |v: &[f64]| -> f64 {
        let mut s = v.to_vec();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    };
    let open_med = median(&times[0]);
    let f1_med = median(&times[1]);
    let f15_med = median(&times[4]);
    println!(
        "{:<56} {:>10} {:>10} {:>10} {:>10}",
        "Arm", "median_ms", "min_ms", "vs_Open", "vs_Frozen"
    );
    for (i, name) in arm_names.iter().enumerate() {
        let med = median(&times[i]);
        let min_v = times[i].iter().cloned().fold(f64::INFINITY, f64::min);
        let vs_f = match i {
            1..=3 => format!("{:.3}x F1", med / f1_med),
            4..=7 => format!("{:.3}x F15", med / f15_med),
            _ => "-".to_string(),
        };
        println!(
            "{:<56} {:>10.1} {:>10.1} {:>9.2}x {:>10}",
            name,
            med,
            min_v,
            med / open_med,
            vs_f
        );
    }
    println!("Raw round ms:");
    for (i, name) in arm_names.iter().enumerate() {
        println!(
            "  [{}] {}: {:?}",
            i + 1,
            name,
            times[i]
                .iter()
                .map(|x| format!("{x:.1}"))
                .collect::<Vec<_>>()
        );
    }
}

fn dissect_wikidata(bz2_path: &str) {
    let blocks = load_blocks(bz2_path);
    let kernels = Kernels::detect();
    let large_blocks: Vec<&Symbols> = blocks
        .iter()
        .filter(|b| symbols_to_runs(b).1 >= 500_000)
        .collect();
    assert_eq!(large_blocks.len(), 233);

    // Warmup
    let mut scratch: Scratch<mibz2::bwt::OpenCells> = Scratch::default();
    let mut out = Vec::new();
    for b in &large_blocks[..8] {
        out.clear();
        let _ = decode_block(b, kernels, &mut scratch, &mut out).unwrap();
    }

    // 1. Open end-to-end
    let t0 = Instant::now();
    let mut open_crc = 0u64;
    for b in &large_blocks {
        out.clear();
        open_crc =
            open_crc.wrapping_add(decode_block(b, kernels, &mut scratch, &mut out).unwrap() as u64);
    }
    let open_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Scalar symbols_to_runs vs mibz2::runs::front (SIMD MTF)
    let t0 = Instant::now();
    let mut parsed: Vec<(Vec<width_ordered_budget_one_closure::Run>, u32, u32)> =
        Vec::with_capacity(233);
    for b in &large_blocks {
        let (runs, n) = symbols_to_runs(b);
        parsed.push((runs, n, b.orig_ptr));
    }
    let scalar_mtf_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 3. RefinedColumn::from_runs (from pre-parsed runs)
    let t0 = Instant::now();
    let mut cols: Vec<RefinedColumn> = Vec::with_capacity(233);
    for (runs, n, p) in &parsed {
        cols.push(RefinedColumn::from_runs(runs, *n, *p));
    }
    let refined_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 4. WOC-1 (w>=1) pure algorithm (from RefinedColumn)
    let t0 = Instant::now();
    let mut woc1_res = Vec::with_capacity(233);
    for col in &cols {
        woc1_res.push(run_woc1(col, 1));
    }
    let woc1_pure_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 5. WOC-1 (w>=2) pure algorithm (from RefinedColumn)
    let t0 = Instant::now();
    let mut woc2_sum = 0u64;
    for col in &cols {
        let r = run_woc1(col, 2);
        woc2_sum += r.metrics.vertices;
    }
    let woc2_pure_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 6. WOC-1 (w>=16) pure algorithm (from RefinedColumn)
    let t0 = Instant::now();
    let mut woc16_sum = 0u64;
    for col in &cols {
        let r = run_woc1(col, 16);
        woc16_sum += r.metrics.vertices;
    }
    let woc16_pure_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 7. FrozenInitial::from_refined (Axis bits + rank base)
    let t0 = Instant::now();
    let mut finits = Vec::with_capacity(233);
    for col in &cols {
        finits.push(FrozenInitial::from_refined(col));
    }
    let axis_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 8. Frozen-1 pure (Directory alloc + first())
    let t0 = Instant::now();
    let mut f1_sum = 0u64;
    for finit in &finits {
        let mut net = FrozenNetwork::new(finit);
        net.first();
        f1_sum += net.b.vertices;
    }
    let frozen1_pure_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 9. WOC-1 -> Frozen-2..5 (Directory init + K=2..5 sweeps) + SLP spell + unrle + crc
    let mut handoff_init_ms = 0.0;
    let mut handoff_sweep_ms = 0.0;
    let mut spell_ms = 0.0;
    let mut rle_crc_ms = 0.0;
    let mut raw_bwt = Vec::new();
    let mut unrle_out = Vec::new();
    let mut h_crc = 0u64;
    for (i, woc) in woc1_res.into_iter().enumerate() {
        let t1 = Instant::now();
        let mut hnet = FrozenNetwork::from_woc1(&finits[i], &cols[i], woc);
        handoff_init_ms += t1.elapsed().as_secs_f64() * 1000.0;

        let t2 = Instant::now();
        for k in 2..=5 {
            if hnet.root().is_some() {
                break;
            }
            hnet.sweep(k);
        }
        handoff_sweep_ms += t2.elapsed().as_secs_f64() * 1000.0;

        let t3 = Instant::now();
        let root = hnet.root().unwrap();
        hnet.words.spell(root, &mut raw_bwt);
        spell_ms += t3.elapsed().as_secs_f64() * 1000.0;

        let t4 = Instant::now();
        unrle_out.clear();
        unrle(&raw_bwt, &mut unrle_out, kernels).unwrap();
        h_crc = h_crc.wrapping_add(crc32(&unrle_out, kernels) as u64);
        rle_crc_ms += t4.elapsed().as_secs_f64() * 1000.0;
    }
    assert_eq!(h_crc, open_crc);

    // 10. CoreEvaluator build vs flat walk
    let mut eval_build_ms = 0.0;
    let mut eval_flat_ms = 0.0;
    let mut eval_slp_ms = 0.0;
    for col in &cols {
        let woc = run_woc1(col, 1);
        let t1 = Instant::now();
        let ev = CoreEvaluator::build(col, &woc.core);
        eval_build_ms += t1.elapsed().as_secs_f64() * 1000.0;
        let t2 = Instant::now();
        let _ = ev.evaluate_flat_words(&woc.book, &mut raw_bwt);
        eval_flat_ms += t2.elapsed().as_secs_f64() * 1000.0;
        let t3 = Instant::now();
        let _ = ev.evaluate_slp(&woc.book, &mut raw_bwt);
        eval_slp_ms += t3.elapsed().as_secs_f64() * 1000.0;
    }

    std::hint::black_box((woc2_sum, woc16_sum, f1_sum));
    println!("=== PHASE-BY-PHASE DISSECTION (233 LARGE BLOCKS, 209.7 MB, SINGLE THREAD) ===");
    println!(
        "  Open full decode (MTF+C+walk+RLE1+CRC) : {:>8.1} ms (1.00x)",
        open_ms
    );
    println!(
        "  Scalar symbols_to_runs (MTF->runs)     : {:>8.1} ms ({:.2}x Open)",
        scalar_mtf_ms,
        scalar_mtf_ms / open_ms
    );
    println!(
        "  RefinedColumn::from_runs (O(r) strips) : {:>8.1} ms ({:.2}x Open)",
        refined_ms,
        refined_ms / open_ms
    );
    println!(
        "  WOC-1 pure (w>=1, all 10.58M products) : {:>8.1} ms ({:.2}x Open)",
        woc1_pure_ms,
        woc1_pure_ms / open_ms
    );
    println!(
        "  WOC-1 pure (w>=2, 2.42M shared prods)  : {:>8.1} ms ({:.2}x Open)",
        woc2_pure_ms,
        woc2_pure_ms / open_ms
    );
    println!(
        "  WOC-1 pure (w>=16, 0.39M wide prods)   : {:>8.1} ms ({:.2}x Open)",
        woc16_pure_ms,
        woc16_pure_ms / open_ms
    );
    println!(
        "  Delta (w==1 pure closure: 8.17M prods) : {:>8.1} ms ({:.2}x Open)",
        woc1_pure_ms - woc2_pure_ms,
        (woc1_pure_ms - woc2_pure_ms) / open_ms
    );
    println!(
        "  Frozen Axis build (O(n) bitmaps+rank)  : {:>8.1} ms ({:.2}x Open)",
        axis_ms,
        axis_ms / open_ms
    );
    println!("  Frozen-1 pure (O(n) Dir + first())     : {:>8.1} ms ({:.2}x Open, WOC-1 pure is {:.2}x faster)",
        frozen1_pure_ms, frozen1_pure_ms / open_ms, frozen1_pure_ms / woc1_pure_ms);
    println!(
        "  WOC->F25 Directory init (O(n) Dir)     : {:>8.1} ms ({:.2}x Open)",
        handoff_init_ms,
        handoff_init_ms / open_ms
    );
    println!(
        "  Frozen K=2..5 sweeps                   : {:>8.1} ms ({:.2}x Open)",
        handoff_sweep_ms,
        handoff_sweep_ms / open_ms
    );
    println!(
        "  SLP spell (root -> 209.7 MB BWT)       : {:>8.1} ms ({:.2}x Open)",
        spell_ms,
        spell_ms / open_ms
    );
    println!(
        "  unrle + crc32 (209.7 MB)               : {:>8.1} ms ({:.2}x Open)",
        rle_crc_ms,
        rle_crc_ms / open_ms
    );
    println!(
        "  CoreEvaluator::build (O(|V1|+|E1|))    : {:>8.1} ms ({:.2}x Open)",
        eval_build_ms,
        eval_build_ms / open_ms
    );
    println!(
        "  CoreEvaluator::evaluate_flat_words     : {:>8.1} ms ({:.2}x Open)",
        eval_flat_ms,
        eval_flat_ms / open_ms
    );
    println!(
        "  CoreEvaluator::evaluate_slp            : {:>8.1} ms ({:.2}x Open)",
        eval_slp_ms,
        eval_slp_ms / open_ms
    );
}

fn dissect_stream(bz2_path: &str, rounds: usize) {
    use mibz2::runs::{front as runs_front, Runs};
    use width_ordered_budget_one_closure::{
        mibz2_records_to_runs, run_woc1_scratch, WocPhaseTimes, WocScratch,
    };

    let blocks = load_blocks(bz2_path);
    let kernels = Kernels::detect();
    let large_blocks: Vec<&Symbols> = blocks
        .iter()
        .filter(|b| symbols_to_runs(b).1 >= 500_000)
        .collect();
    assert_eq!(large_blocks.len(), 233);

    let mut scratch: Scratch<mibz2::bwt::OpenCells> = Scratch::default();
    let mut out = Vec::new();
    let mut mib_runs = Runs::default();
    let mut wsc = WocScratch::default();

    // Warmup all scratch buffers (zero page faults during measurement).
    for b in &large_blocks[..8] {
        out.clear();
        let _ = decode_block(b, kernels, &mut scratch, &mut out).unwrap();
        let n = runs_front(b, &mut mib_runs, kernels).unwrap() as u32;
        let rn = mibz2_records_to_runs(mib_runs.records(), &mut wsc.runs);
        assert_eq!(rn, n);
        let mut runs_copy = std::mem::take(&mut wsc.runs);
        let _ = run_woc1_scratch(&runs_copy, n, b.orig_ptr, 1, &mut wsc, false);
        runs_copy.clear();
        wsc.runs = runs_copy;
    }

    let names = [
        "Open full decode (mibz2 decode_block)",
        "SIMD runs::front + coalesce only",
        "SIMD runs::front + WOC-1(w>=1) [reused scratch]",
        "SIMD runs::front + WOC-1(w>=2) [reused scratch, skip w=1]",
        "SIMD runs::front + WOC-1(w>=16) [reused scratch, skip w<16]",
    ];
    let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); names.len()];

    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..names.len()).collect()
        } else {
            (0..names.len()).rev().collect()
        };
        for arm in order {
            let t0 = Instant::now();
            let mut acc = 0u64;
            match arm {
                0 => {
                    for b in &large_blocks {
                        out.clear();
                        acc = acc.wrapping_add(
                            decode_block(b, kernels, &mut scratch, &mut out).unwrap() as u64,
                        );
                    }
                }
                1 => {
                    for b in &large_blocks {
                        let n = runs_front(b, &mut mib_runs, kernels).unwrap() as u32;
                        let rn = mibz2_records_to_runs(mib_runs.records(), &mut wsc.runs);
                        debug_assert_eq!(rn, n);
                        acc = acc.wrapping_add(wsc.runs.len() as u64);
                    }
                }
                2..=4 => {
                    let wmin = match arm {
                        2 => 1,
                        3 => 2,
                        _ => 16,
                    };
                    for b in &large_blocks {
                        let n = runs_front(b, &mut mib_runs, kernels).unwrap() as u32;
                        let rn = mibz2_records_to_runs(mib_runs.records(), &mut wsc.runs);
                        debug_assert_eq!(rn, n);
                        let runs_vec = std::mem::take(&mut wsc.runs);
                        let pt = run_woc1_scratch(&runs_vec, n, b.orig_ptr, wmin, &mut wsc, false);
                        wsc.runs = runs_vec;
                        acc = acc.wrapping_add(pt.vertices);
                    }
                }
                _ => unreachable!(),
            }
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(acc);
        }
    }

    let median = |v: &[f64]| -> f64 {
        let mut s = v.to_vec();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    };
    let open_med = median(&times[0]);
    println!(
        "=== REUSED-SCRATCH STREAMING BENCHMARK ({rounds} rounds, 233 large blocks, SIMD MTF) ==="
    );
    println!(
        "{:<60} {:>9} {:>9} {:>8}",
        "Arm", "median_ms", "min_ms", "vs_Open"
    );
    for (i, name) in names.iter().enumerate() {
        let med = median(&times[i]);
        let min_v = times[i].iter().cloned().fold(f64::INFINITY, f64::min);
        println!(
            "{:<60} {:>9.1} {:>9.1} {:>7.2}x",
            name,
            med,
            min_v,
            med / open_med
        );
    }

    // Internal sub-phase breakdown (single streaming pass with reused scratch).
    for &wmin in &[1u32, 2, 16] {
        let mut mtf_ms = 0.0;
        let mut tot = WocPhaseTimes::default();
        for b in &large_blocks {
            let t0 = Instant::now();
            let n = runs_front(b, &mut mib_runs, kernels).unwrap() as u32;
            let _ = mibz2_records_to_runs(mib_runs.records(), &mut wsc.runs);
            mtf_ms += t0.elapsed().as_secs_f64() * 1000.0;
            let runs_vec = std::mem::take(&mut wsc.runs);
            let pt = run_woc1_scratch(&runs_vec, n, b.orig_ptr, wmin, &mut wsc, true);
            wsc.runs = runs_vec;
            tot.add(&pt);
        }
        let sum = mtf_ms
            + tot.refine_ms
            + tot.step0_buckets_ms
            + tot.step1_sort_ms
            + tot.step2_w2plus_ms
            + tot.step2_w1_ms;
        println!(
            "\nSub-phase breakdown WOC-1(w>={wmin}) [verts={}, smooth={}, cuts={}, sum={:.1} ms = {:.2}x Open]:",
            tot.vertices, tot.smooth, tot.cuts, sum, sum / open_med
        );
        println!(
            "  MTF (runs::front+coal): {:>6.1} ms ({:>5.1}%)",
            mtf_ms,
            100.0 * mtf_ms / sum
        );
        println!(
            "  Refine O(r) strips    : {:>6.1} ms ({:>5.1}%)",
            tot.refine_ms,
            100.0 * tot.refine_ms / sum
        );
        println!(
            "  Step 0 F-bucket scan  : {:>6.1} ms ({:>5.1}%)",
            tot.step0_buckets_ms,
            100.0 * tot.step0_buckets_ms / sum
        );
        println!(
            "  Step 1 width bucket   : {:>6.1} ms ({:>5.1}%)",
            tot.step1_sort_ms,
            100.0 * tot.step1_sort_ms / sum
        );
        println!(
            "  Step 2 w>=2 closure   : {:>6.1} ms ({:>5.1}%)",
            tot.step2_w2plus_ms,
            100.0 * tot.step2_w2plus_ms / sum
        );
        println!(
            "  Step 2 w==1 closure   : {:>6.1} ms ({:>5.1}%)",
            tot.step2_w1_ms,
            100.0 * tot.step2_w1_ms / sum
        );
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  build-wikidata <WIN_DIR> <OUT_BZ2>");
        eprintln!("  verify-small");
        eprintln!("  wikidata <WIKIDATA_BZ2> [--csv <PATH>] [--bench-rounds <N>]");
        eprintln!("  dissect <WIKIDATA_BZ2>");
        eprintln!("  dissect-stream <WIKIDATA_BZ2> [rounds]");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "build-wikidata" => {
            build_wikidata(&args[2], &args[3]);
        }
        "verify-small" => {
            verify_small();
        }
        "wikidata" => {
            let bz2 = &args[2];
            let mut csv_path = None;
            let mut bench_rounds = 0usize;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--csv" => {
                        csv_path = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    "--bench-rounds" => {
                        bench_rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            run_wikidata(bz2, csv_path, bench_rounds);
        }
        "dissect" => {
            dissect_wikidata(&args[2]);
        }
        "dissect-stream" => {
            let rounds = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(5);
            dissect_stream(&args[2], rounds);
        }
        other => panic!("unknown subcommand: {other}"),
    }
}
