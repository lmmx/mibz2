use cells_lazy_tie_conservation_spills::{
    column_to_recs, lf_walk_oracle, ProbeKernel, TieConservationCensus,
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
    let mut agg = TieConservationCensus::default();
    let mut max_base_peak = 0u64;
    let mut max_fresh_peak = 0u64;
    let mut max_full_peak = 0u64;
    let mut tsv_lines = Vec::new();
    tsv_lines.push(
        "block\tn\tletters\tcells\tties\tfresh_ss\tfresh_sl\tfresh_ls\tfresh_ll\tph_top_ls\tph_top_ll\tph_top_stale_ls\tph_bot_sl\tph_bot_ll\tph_bot_stale_sl\tbase_takes\tbase_gives\tbase_peak\tfresh_takes\tfresh_gives\tfresh_peak\tfull_takes\tfull_gives\tfull_peak"
            .to_string(),
    );

    for b in &blocks {
        kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        let s = kern.census_lazy_ties(b.n, &mut out).unwrap();

        agg.letters += s.letters;
        agg.cells += s.cells;
        agg.ties_total += s.ties_total;
        agg.fresh_ties_ss += s.fresh_ties_ss;
        agg.fresh_ties_sl += s.fresh_ties_sl;
        agg.fresh_ties_ls += s.fresh_ties_ls;
        agg.fresh_ties_ll += s.fresh_ties_ll;
        agg.phase_top_exit_ties_ls += s.phase_top_exit_ties_ls;
        agg.phase_top_exit_ties_ll += s.phase_top_exit_ties_ll;
        agg.phase_top_exit_stale_ls += s.phase_top_exit_stale_ls;
        agg.phase_bot_exit_ties_sl += s.phase_bot_exit_ties_sl;
        agg.phase_bot_exit_ties_ll += s.phase_bot_exit_ties_ll;
        agg.phase_bot_exit_stale_sl += s.phase_bot_exit_stale_sl;
        agg.self_loops_entry += s.self_loops_entry;
        agg.self_loops_slot += s.self_loops_slot;
        agg.baseline_takes += s.baseline_takes;
        agg.baseline_gives += s.baseline_gives;
        agg.baseline_peak += s.baseline_peak;
        agg.fresh_takes += s.fresh_takes;
        agg.fresh_gives += s.fresh_gives;
        agg.fresh_peak += s.fresh_peak;
        agg.full_takes += s.full_takes;
        agg.full_gives += s.full_gives;
        agg.full_peak += s.full_peak;
        max_base_peak = max_base_peak.max(s.baseline_peak);
        max_fresh_peak = max_fresh_peak.max(s.fresh_peak);
        max_full_peak = max_full_peak.max(s.full_peak);

        tsv_lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.idx, b.n, s.letters, s.cells, s.ties_total,
            s.fresh_ties_ss, s.fresh_ties_sl, s.fresh_ties_ls, s.fresh_ties_ll,
            s.phase_top_exit_ties_ls, s.phase_top_exit_ties_ll, s.phase_top_exit_stale_ls,
            s.phase_bot_exit_ties_sl, s.phase_bot_exit_ties_ll, s.phase_bot_exit_stale_sl,
            s.baseline_takes, s.baseline_gives, s.baseline_peak,
            s.fresh_takes, s.fresh_gives, s.fresh_peak,
            s.full_takes, s.full_gives, s.full_peak,
        ));
    }

    if let Some(p) = tsv_out {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, tsv_lines.join("\n") + "\n").unwrap();
    }

    let pct = |x: u64, d: u64| 100.0 * (x as f64) / (d.max(1) as f64);
    let fresh_tot = agg.fresh_ties_ss + agg.fresh_ties_sl + agg.fresh_ties_ls + agg.fresh_ties_ll;
    let fresh_stream = agg.fresh_ties_ss + agg.fresh_ties_sl + agg.fresh_ties_ls;
    let ph_tot = agg.phase_top_exit_ties_ls
        + agg.phase_top_exit_ties_ll
        + agg.phase_bot_exit_ties_sl
        + agg.phase_bot_exit_ties_ll;
    let ph_stream = agg.phase_top_exit_ties_ls + agg.phase_bot_exit_ties_sl;

    println!("=== TIE-SLOT CONSERVATION CENSUS: {} ({} blocks, min_rows={}) ===", path.display(), blocks.len(), min_rows);
    println!("letters={} cells={} ties={} ({:.2}% of cells)", agg.letters, agg.cells, agg.ties_total, pct(agg.ties_total, agg.cells));
    println!(
        "fresh ties: {} ({:.2}% of ties) | SS={} ({:.2}%) SL={} ({:.2}%) LS={} ({:.2}%) LL={} ({:.2}%) | stream-involving={} ({:.2}% of ties)",
        fresh_tot, pct(fresh_tot, agg.ties_total),
        agg.fresh_ties_ss, pct(agg.fresh_ties_ss, agg.ties_total),
        agg.fresh_ties_sl, pct(agg.fresh_ties_sl, agg.ties_total),
        agg.fresh_ties_ls, pct(agg.fresh_ties_ls, agg.ties_total),
        agg.fresh_ties_ll, pct(agg.fresh_ties_ll, agg.ties_total),
        fresh_stream, pct(fresh_stream, agg.ties_total),
    );
    println!(
        "phase-exit ties: {} ({:.2}% of ties) | top_LS={} (stale={}) top_LL={} | bot_SL={} (stale={}) bot_LL={} | stream-involving={} ({:.2}% of ties)",
        ph_tot, pct(ph_tot, agg.ties_total),
        agg.phase_top_exit_ties_ls, agg.phase_top_exit_stale_ls, agg.phase_top_exit_ties_ll,
        agg.phase_bot_exit_ties_sl, agg.phase_bot_exit_stale_sl, agg.phase_bot_exit_ties_ll,
        ph_stream, pct(ph_stream, agg.ties_total),
    );
    println!(
        "pool takes: baseline={} -> tie_fresh={} (-{:.2}%) -> tie_full={} (-{:.2}%)",
        agg.baseline_takes,
        agg.fresh_takes, pct(agg.baseline_takes - agg.fresh_takes, agg.baseline_takes),
        agg.full_takes, pct(agg.baseline_takes - agg.full_takes, agg.baseline_takes),
    );
    println!(
        "pool gives: baseline={} -> tie_fresh={} (-{:.2}%) -> tie_full={} (-{:.2}%)",
        agg.baseline_gives,
        agg.fresh_gives, pct(agg.baseline_gives - agg.fresh_gives, agg.baseline_gives),
        agg.full_gives, pct(agg.baseline_gives - agg.full_gives, agg.baseline_gives),
    );
    println!(
        "summed lz.peak: baseline={} (max={}) -> tie_fresh={} (max={}, -{:.2}%) -> tie_full={} (max={}, -{:.2}%)",
        agg.baseline_peak, max_base_peak,
        agg.fresh_peak, max_fresh_peak, pct(agg.baseline_peak - agg.fresh_peak, agg.baseline_peak),
        agg.full_peak, max_full_peak, pct(agg.baseline_peak - agg.full_peak, agg.baseline_peak),
    );
    println!("self-loops: entry={} slot={}", agg.self_loops_entry, agg.self_loops_slot);
}

fn run_verify(path: &Path, min_rows: usize) {
    let blocks = load_blocks(path, min_rows, true);
    let mut k0 = ProbeKernel::default();
    let mut k1 = ProbeKernel::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut total_cells = 0u64;
    for b in &blocks {
        out0.clear();
        out0.extend(b.expected.iter().map(|x| !x));
        k0.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out0).unwrap();
        let (w0, l0, c0) = k0.induce_lazy_splice(b.n, &mut out0).unwrap();
        let peak0 = k0.lz_peak();
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        k0.write_owned(w0, l0, b.n, &mut out0);
        assert_eq!(out0, b.expected, "lazy_splice mismatch block {}", b.idx);

        for arm in [
            "lazy_tie_fresh",
            "lazy_tie_conserve",
            "lazy_cold_split",
            "lazy_regime_split",
            "lazy_tie_cold",
            "lazy_tie_full_cold",
            "lazy_v3_coldbump",
            "lazy_v3_tie_fresh",
            "lazy_v3_tie_full",
            "lazy_v3_regime_only",
            "lazy_v3_regime_tie",
            "lazy_v3_regime_tie_full",
            "lazy_v4_jt_only",
            "lazy_v4_leaf_clean",
            "lazy_v4_leaf_clean_v2",
            "lazy_v4_leaf_tie_sl_ls",
            "lazy_v4_leaf_tie_fresh",
            "lazy_v4_leaf_tie_full",
        ] {
            out1.clear();
            out1.extend(b.expected.iter().map(|x| !x));
            k1.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out1).unwrap();
            let (w1, l1, c1) = match arm {
                "lazy_tie_fresh" => k1.induce_lazy_tie_fresh(b.n, &mut out1).unwrap(),
                "lazy_tie_conserve" => k1.induce_lazy_tie_conserve(b.n, &mut out1).unwrap(),
                "lazy_cold_split" => k1.induce_lazy_cold_split(b.n, &mut out1).unwrap(),
                "lazy_regime_split" => k1.induce_lazy_regime_split(b.n, &mut out1).unwrap(),
                "lazy_tie_cold" => k1.induce_lazy_tie_cold(b.n, &mut out1).unwrap(),
                "lazy_tie_full_cold" => k1.induce_lazy_tie_full_cold(b.n, &mut out1).unwrap(),
                "lazy_v3_coldbump" => k1.induce_lazy_v3_coldbump(b.n, &mut out1).unwrap(),
                "lazy_v3_tie_fresh" => k1.induce_lazy_v3_tie_fresh(b.n, &mut out1).unwrap(),
                "lazy_v3_tie_full" => k1.induce_lazy_v3_tie_full(b.n, &mut out1).unwrap(),
                "lazy_v3_regime_only" => k1.induce_lazy_v3_regime_only(b.n, &mut out1).unwrap(),
                "lazy_v3_regime_tie" => k1.induce_lazy_v3_regime_tie(b.n, &mut out1).unwrap(),
                "lazy_v3_regime_tie_full" => k1.induce_lazy_v3_regime_tie_full(b.n, &mut out1).unwrap(),
                "lazy_v4_jt_only" => k1.induce_lazy_v4_jt_only(b.n, &mut out1).unwrap(),
                "lazy_v4_leaf_clean" => k1.induce_lazy_v4_leaf_clean(b.n, &mut out1).unwrap(),
                "lazy_v4_leaf_clean_v2" => k1.induce_lazy_v4_leaf_clean_v2(b.n, &mut out1).unwrap(),
                "lazy_v4_leaf_tie_sl_ls" => k1.induce_lazy_v4_leaf_tie_sl_ls(b.n, &mut out1).unwrap(),
                "lazy_v4_leaf_tie_fresh" => k1.induce_lazy_v4_leaf_tie_fresh(b.n, &mut out1).unwrap(),
                "lazy_v4_leaf_tie_full" => k1.induce_lazy_v4_leaf_tie_full(b.n, &mut out1).unwrap(),
                _ => unreachable!(),
            };
            assert_eq!((w1, l1, c1), (w0, l0, c0), "{arm} header mismatch block {}", b.idx);
            assert_eq!(k1.rule_bytes(), rules0.as_slice(), "{arm} rules mismatch block {}", b.idx);
            assert_eq!(k1.arena_bytes(), arena0.as_slice(), "{arm} arena mismatch block {}", b.idx);
            assert!(k1.lz_peak() <= peak0, "{arm} peak > baseline on block {}", b.idx);
            k1.write_owned(w1, l1, b.n, &mut out1);
            assert_eq!(out1, b.expected, "{arm} bytes mismatch block {}", b.idx);
        }
        total_cells += c0 as u64;
    }
    println!(
        "VERIFY PASS: {} ({} blocks, {} cells): all 19 lazy arms bit-exact rules+arena and byte-exact vs LF walk",
        path.display(),
        blocks.len(),
        total_cells
    );
}

#[derive(Clone, Copy)]
enum Arm {
    EagerSpliceGeo,
    LazyControl,
    LazySplice,
    LazyV4JtOnly,
    LazyV4LeafClean,
    LazyV4LeafTieFresh,
    LazyV4LeafTieSlLs,
    LazyV4LeafTieFull,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::EagerSpliceGeo => "eager_splice_geo",
            Arm::LazyControl => "lazy_control",
            Arm::LazySplice => "lazy_splice",
            Arm::LazyV4JtOnly => "lazy_v4_jt_only",
            Arm::LazyV4LeafClean => "lazy_v4_leaf_clean",
            Arm::LazyV4LeafTieFresh => "lazy_v4_leaf_tie_fresh",
            Arm::LazyV4LeafTieSlLs => "lazy_v4_leaf_tie_sl_ls",
            Arm::LazyV4LeafTieFull => "lazy_v4_leaf_tie_full",
        }
    }
}

fn time_arm(arm: Arm, blocks: &[Block], kern: &mut ProbeKernel, out: &mut Vec<u8>) -> (u128, u128, u64) {
    let mut slots_ns = 0u128;
    let mut induce_ns = 0u128;
    let mut fold = 0u64;
    for b in blocks {
        let t0 = Instant::now();
        match arm {
            Arm::EagerSpliceGeo => kern.slots(b.n, &b.recs, b.p, b.n, out).unwrap(),
            _ => kern.slots_lazy(b.n, &b.recs, b.p, b.n, out).unwrap(),
        }
        let t1 = Instant::now();
        let (w, l, c) = match arm {
            Arm::EagerSpliceGeo => black_box(kern.induce_cells_splice_geo(b.n, out).unwrap()),
            Arm::LazyControl => black_box(kern.induce_lazy_control(b.n, out).unwrap()),
            Arm::LazySplice => black_box(kern.induce_lazy_splice(b.n, out).unwrap()),
            Arm::LazyV4JtOnly => black_box(kern.induce_lazy_v4_jt_only(b.n, out).unwrap()),
            Arm::LazyV4LeafClean => black_box(kern.induce_lazy_v4_leaf_clean(b.n, out).unwrap()),
            Arm::LazyV4LeafTieFresh => black_box(kern.induce_lazy_v4_leaf_tie_fresh(b.n, out).unwrap()),
            Arm::LazyV4LeafTieSlLs => black_box(kern.induce_lazy_v4_leaf_tie_sl_ls(b.n, out).unwrap()),
            Arm::LazyV4LeafTieFull => black_box(kern.induce_lazy_v4_leaf_tie_full(b.n, out).unwrap()),
        };
        let t2 = Instant::now();
        slots_ns += (t1 - t0).as_nanos();
        induce_ns += (t2 - t1).as_nanos();
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64) ^ (c as u64));
    }
    (slots_ns, induce_ns, fold)
}

fn run_bench(path: &Path, min_rows: usize, rounds: usize) {
    let blocks = load_blocks(path, min_rows, false);
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    const N_ARMS: usize = 8;
    let arms: [Arm; N_ARMS] = [
        Arm::EagerSpliceGeo,
        Arm::LazyControl,
        Arm::LazySplice,
        Arm::LazyV4JtOnly,
        Arm::LazyV4LeafClean,
        Arm::LazyV4LeafTieFresh,
        Arm::LazyV4LeafTieSlLs,
        Arm::LazyV4LeafTieFull,
    ];
    for &arm in &arms {
        let _ = time_arm(arm, &blocks, &mut kern, &mut out);
    }

    let mut results: [Vec<f64>; N_ARMS] = Default::default();
    let mut ratios_vs_sp: [Vec<f64>; N_ARMS] = Default::default();

    println!(
        "=== CONTAINER PAIRED BENCH: {} ({} blocks, {} rounds; NOT workstation i9) ===",
        path.display(),
        blocks.len(),
        rounds
    );
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..N_ARMS).collect();
        order.rotate_left(r % N_ARMS);
        if r % 2 == 1 {
            order.reverse();
        }
        let mut round_ms = [0.0f64; N_ARMS];
        let mut folds = [0u64; N_ARMS];
        for &idx in &order {
            let (_s_ns, i_ns, fold) = time_arm(arms[idx], &blocks, &mut kern, &mut out);
            round_ms[idx] = i_ns as f64 / 1e6;
            folds[idx] = fold;
        }
        for idx in 2..N_ARMS {
            assert_eq!(folds[1], folds[idx], "fold mismatch for {}", arms[idx].name());
        }
        let base_sp = round_ms[2];
        for idx in 0..N_ARMS {
            results[idx].push(round_ms[idx]);
            ratios_vs_sp[idx].push(round_ms[idx] / base_sp);
        }
        println!(
            "round {:>2}: sp={:6.2}ms | jt={:.4}x  clean={:.4}x  tie_fr={:.4}x  sl_ls={:.4}x  tie_fl={:.4}x | ctrl={:.4}x  eager={:.4}x",
            r + 1,
            base_sp,
            round_ms[3] / base_sp,
            round_ms[4] / base_sp,
            round_ms[5] / base_sp,
            round_ms[6] / base_sp,
            round_ms[7] / base_sp,
            round_ms[1] / base_sp,
            round_ms[0] / base_sp,
        );
    }

    let stats = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        (v[v.len() / 2], v[0], v[v.len() - 1])
    };
    println!("--- summary (induce_ns median [min, max], paired ratio vs lazy_splice) ---");
    for (idx, arm) in arms.iter().enumerate() {
        let (m, lo, hi) = stats(&mut results[idx]);
        let (rm, rlo, rhi) = stats(&mut ratios_vs_sp[idx]);
        let wins = ratios_vs_sp[idx].iter().filter(|&&x| x < 1.0).count();
        println!(
            "{:<24} {:7.2} ms [{:6.2}, {:6.2}] | vs lazy_splice: median={:.4}x [{:.4}, {:.4}] ({}/{})",
            arm.name(), m, lo, hi, rm, rlo, rhi, wins, rounds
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
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut fold = 0u64;
    let mut cells = 0u64;
    for b in &blocks {
        if arm_name == "eager_splice_geo" {
            kern.slots(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        } else {
            kern.slots_lazy(b.n, &b.recs, b.p, b.n, &mut out).unwrap();
        }
        let (w, l, c) = match arm_name {
            "eager_splice_geo" => black_box(kern.induce_cells_splice_geo(b.n, &mut out).unwrap()),
            "lazy_control" => black_box(kern.induce_lazy_control(b.n, &mut out).unwrap()),
            "lazy_splice" => black_box(kern.induce_lazy_splice(b.n, &mut out).unwrap()),
            "lazy_tie_fresh" => black_box(kern.induce_lazy_tie_fresh(b.n, &mut out).unwrap()),
            "lazy_tie_conserve" => black_box(kern.induce_lazy_tie_conserve(b.n, &mut out).unwrap()),
            "lazy_cold_split" => black_box(kern.induce_lazy_cold_split(b.n, &mut out).unwrap()),
            "lazy_regime_split" => black_box(kern.induce_lazy_regime_split(b.n, &mut out).unwrap()),
            "lazy_tie_cold" => black_box(kern.induce_lazy_tie_cold(b.n, &mut out).unwrap()),
            "lazy_tie_full_cold" => black_box(kern.induce_lazy_tie_full_cold(b.n, &mut out).unwrap()),
            "lazy_v3_coldbump" => black_box(kern.induce_lazy_v3_coldbump(b.n, &mut out).unwrap()),
            "lazy_v3_tie_fresh" => black_box(kern.induce_lazy_v3_tie_fresh(b.n, &mut out).unwrap()),
            "lazy_v3_tie_full" => black_box(kern.induce_lazy_v3_tie_full(b.n, &mut out).unwrap()),
            "lazy_v3_regime_only" => black_box(kern.induce_lazy_v3_regime_only(b.n, &mut out).unwrap()),
            "lazy_v3_regime_tie" => black_box(kern.induce_lazy_v3_regime_tie(b.n, &mut out).unwrap()),
            "lazy_v3_regime_tie_full" => black_box(kern.induce_lazy_v3_regime_tie_full(b.n, &mut out).unwrap()),
            "lazy_v4_jt_only" => black_box(kern.induce_lazy_v4_jt_only(b.n, &mut out).unwrap()),
            "lazy_v4_leaf_clean" => black_box(kern.induce_lazy_v4_leaf_clean(b.n, &mut out).unwrap()),
            "lazy_v4_leaf_clean_v2" => black_box(kern.induce_lazy_v4_leaf_clean_v2(b.n, &mut out).unwrap()),
            "lazy_v4_leaf_tie_sl_ls" => black_box(kern.induce_lazy_v4_leaf_tie_sl_ls(b.n, &mut out).unwrap()),
            "lazy_v4_leaf_tie_fresh" => black_box(kern.induce_lazy_v4_leaf_tie_fresh(b.n, &mut out).unwrap()),
            "lazy_v4_leaf_tie_full" => black_box(kern.induce_lazy_v4_leaf_tie_full(b.n, &mut out).unwrap()),
            other => panic!("unknown arm {other}"),
        };
        cells += c as u64;
        fold = fold
            .wrapping_mul(31)
            .wrapping_add(((w as u64) << 32) ^ (l as u64));
    }
    println!("arm={arm_name} blocks={} cells={} fold={}", blocks.len(), cells, fold);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: cells-lazy-tie-conservation-spills <extract-wikidata|census|verify|bench|callgrind-target> ...");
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
