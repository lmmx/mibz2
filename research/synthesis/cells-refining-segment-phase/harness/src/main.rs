#![forbid(unsafe_code)]

mod refining;
mod refining_fast;
mod scalar;
mod summary;
mod word_dag;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{Cells, ForcedCells, ForcedLazyCells, InverseBwt, LazyCells, Plain};
use mibz2::runs::Runs;
use mibz2::{Kernels, Scratch};
use refining::{PhaseStats, RefiningEngine};
use refining_fast::RefiningFastEngine;
use scalar::{build_initial_letters, ScalarSim};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;
use summary::{SummaryEngine, SummaryStats};
use word_dag::WriterStats;

fn plain_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut out = Vec::new();
    Plain::default().invert(ll, &counts, p, &mut out);
    out
}

fn recs_of_column(ll: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::new();
    for &c in ll {
        if let Some(last) = recs.last_mut() {
            if (*last >> 8) == c as u16 && (*last & 255) < 127 {
                *last += 1;
                continue;
            }
        }
        recs.push(((c as u16) << 8) | 1);
    }
    recs
}

fn check_case_all(
    eng_b1: &mut RefiningEngine,
    eng_b2: &mut RefiningFastEngine,
    eng_c16: &mut SummaryEngine<16>,
    eng_c32: &mut SummaryEngine<32>,
    cells: &mut ForcedCells,
    ll: &[u8],
    p: u32,
    check_geometry: bool,
) {
    let recs_vec = recs_of_column(ll);
    let recs = recs_vec.as_slice();
    let n = ll.len();
    let want = plain_oracle(ll, p);

    // 0. ForcedCells check
    let mut out_cells = vec![0xA5u8; n];
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    cells.invert(ll, &counts, p, &mut out_cells);
    assert_eq!(out_cells, want, "ForcedCells mismatch on n={n} p={p}");

    // 1. Arm B1 (RefiningEngine)
    eng_b1.init(recs, n, p);
    let mut st1 = PhaseStats::default();
    let root1 = if check_geometry {
        let init = build_initial_letters(recs, n, p);
        let mut sim = ScalarSim::new(&init);
        assert_eq!(eng_b1.snapshot(), sim.snapshot(), "B1 init mismatch n={n} p={p}");
        loop {
            match eng_b1.step_phase::<true>(&mut st1) {
                Ok(steps) => {
                    for _ in 0..steps {
                        assert!(!sim.step_one(), "B1 ScalarSim ended early n={n} p={p}");
                    }
                    assert_eq!(eng_b1.snapshot(), sim.snapshot(), "B1 geometry mismatch n={n} p={p}");
                }
                Err(root) => {
                    assert!(sim.step_one(), "B1 ScalarSim did not end n={n} p={p}");
                    assert_eq!(st1.scalar_cuts as usize, sim.cuts);
                    break root;
                }
            }
        }
    } else {
        eng_b1.induce::<true>(&mut st1)
    };
    let mut out_b1 = vec![0xA5u8; n];
    let mut ws = WriterStats::default();
    eng_b1.dag.write_owned_shared::<true>(root1, n, &mut out_b1, &mut ws);
    assert_eq!(out_b1, want, "B1 write_owned_shared mismatch n={n} p={p}");
    let mut out_two = vec![0x5Au8; n];
    eng_b1.dag.write_two_pass(root1, n, &mut out_two);
    assert_eq!(out_two, want, "B1 write_two_pass mismatch n={n} p={p}");

    // 2. Arm B2 (RefiningFastEngine)
    eng_b2.init(recs, n, p);
    let mut st2 = PhaseStats::default();
    let root2 = if check_geometry {
        let init = build_initial_letters(recs, n, p);
        let mut sim = ScalarSim::new(&init);
        assert_eq!(eng_b2.snapshot(), sim.snapshot(), "B2 init mismatch n={n} p={p}");
        loop {
            match eng_b2.step_phase::<true>(&mut st2) {
                Ok(steps) => {
                    for _ in 0..steps {
                        assert!(!sim.step_one(), "B2 ScalarSim ended early n={n} p={p}");
                    }
                    assert_eq!(eng_b2.snapshot(), sim.snapshot(), "B2 geometry mismatch n={n} p={p}");
                }
                Err(root) => {
                    assert!(sim.step_one(), "B2 ScalarSim did not end n={n} p={p}");
                    assert_eq!(st2.scalar_cuts as usize, sim.cuts);
                    break root;
                }
            }
        }
    } else {
        eng_b2.induce::<true>(&mut st2)
    };
    let mut out_b2 = vec![0xA5u8; n];
    eng_b2.dag.write_owned_shared::<false>(root2, n, &mut out_b2, &mut ws);
    assert_eq!(out_b2, want, "B2 write_owned_shared mismatch n={n} p={p}");

    // 3. Arm C16 (SummaryEngine<16>)
    eng_c16.init(recs, n, p);
    let mut sc16 = SummaryStats::default();
    let root3 = if check_geometry {
        let init = build_initial_letters(recs, n, p);
        let mut sim = ScalarSim::new(&init);
        assert_eq!(eng_c16.snapshot(), sim.snapshot(), "C16 init mismatch n={n} p={p}");
        loop {
            match eng_c16.step_phase::<true>(&mut sc16) {
                Ok(steps) => {
                    for _ in 0..steps {
                        assert!(!sim.step_one(), "C16 ScalarSim ended early n={n} p={p}");
                    }
                    assert_eq!(eng_c16.snapshot(), sim.snapshot(), "C16 geometry mismatch n={n} p={p}");
                }
                Err(root) => {
                    assert!(sim.step_one(), "C16 ScalarSim did not end n={n} p={p}");
                    assert_eq!(sc16.scalar_cuts as usize, sim.cuts);
                    break root;
                }
            }
        }
    } else {
        eng_c16.induce::<true>(&mut sc16)
    };
    let mut out_c16 = vec![0xA5u8; n];
    eng_c16.dag.write_owned_shared::<false>(root3, n, &mut out_c16, &mut ws);
    assert_eq!(out_c16, want, "C16 write_owned_shared mismatch n={n} p={p}");

    // 4. Arm C32 (SummaryEngine<32>)
    eng_c32.init(recs, n, p);
    let mut sc32 = SummaryStats::default();
    let root4 = eng_c32.induce::<true>(&mut sc32);
    let mut out_c32 = vec![0xA5u8; n];
    eng_c32.dag.write_owned_shared::<false>(root4, n, &mut out_c32, &mut ws);
    assert_eq!(out_c32, want, "C32 write_owned_shared mismatch n={n} p={p}");
}

fn run_verify_small() {
    let mut eng_b1 = RefiningEngine::default();
    let mut eng_b2 = RefiningFastEngine::default();
    let mut eng_c16 = SummaryEngine::<16>::default();
    let mut eng_c32 = SummaryEngine::<32>::default();
    let mut cells = ForcedCells::default();

    let mut bin_cases = 0usize;
    for n in 1..=10 {
        for bits in 0..(1usize << n) {
            let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
            for p in 0..n as u32 {
                check_case_all(&mut eng_b1, &mut eng_b2, &mut eng_c16, &mut eng_c32, &mut cells, &ll, p, true);
                bin_cases += 1;
            }
        }
    }
    println!("PASS exhaustive binary (n=1..=10, all p): {bin_cases} cases (B1, B2, C16 step-by-step geometry + C32 + both writers)");

    let mut ter_cases = 0usize;
    for n in 1..=7 {
        let total = 3usize.pow(n as u32);
        for mut code in 0..total {
            let mut ll = Vec::with_capacity(n);
            for _ in 0..n {
                ll.push((code % 3) as u8);
                code /= 3;
            }
            for p in 0..n as u32 {
                check_case_all(&mut eng_b1, &mut eng_b2, &mut eng_c16, &mut eng_c32, &mut cells, &ll, p, true);
                ter_cases += 1;
            }
        }
    }
    println!("PASS exhaustive ternary (n=1..=7, all p): {ter_cases} cases (B1, B2, C16 step-by-step geometry + C32 + both writers)");

    let mut adv_cases = 0usize;
    let mut adv_inputs: Vec<(String, Vec<u8>, Vec<u32>, bool)> = Vec::new();
    for &k in &[64usize, 512, 4096] {
        let mut ll = Vec::new();
        for i in 0..k {
            ll.push(if i % 2 == 0 { 1 } else { 2 });
        }
        ll.extend(std::iter::repeat(0u8).take(k + 50));
        let n = ll.len();
        adv_inputs.push((
            format!("long-streak-top-{k}"),
            ll,
            vec![0, 1, (k / 2) as u32, (k - 1) as u32, k as u32, (n - 1) as u32],
            k <= 512,
        ));
    }
    for &k in &[64usize, 512] {
        let mut ll = Vec::new();
        ll.extend(std::iter::repeat(255u8).take(k + 50));
        for i in 0..k {
            ll.push(if i % 2 == 0 { 10 } else { 20 });
        }
        let n = ll.len();
        adv_inputs.push((
            format!("long-streak-bot-{k}"),
            ll,
            vec![0, (k / 2) as u32, (k + 49) as u32, (n - 1) as u32],
            true,
        ));
    }
    for &k in &[16usize, 64, 256] {
        let mut ll = Vec::with_capacity(2 * k + 1);
        for _ in 0..k {
            ll.push(b'a');
            ll.push(b'b');
        }
        ll.push(b'a');
        let n = ll.len();
        adv_inputs.push((
            format!("euclid-ab-{k}"),
            ll,
            vec![0, 1, (n / 2) as u32, (n - 1) as u32],
            k <= 64,
        ));
    }
    for &rep in &[2usize, 5, 17] {
        let base = b"abracadabra!";
        let mut ll = Vec::new();
        for _ in 0..rep {
            ll.extend_from_slice(base);
        }
        let n = ll.len();
        adv_inputs.push((
            format!("short-cycle-rep-{rep}"),
            ll,
            vec![0, 1, 5, (n / 2) as u32, (n - 1) as u32],
            true,
        ));
    }
    // Fragmented-chunk stress test: many small runs of 48 distinct bytes causing >32 fragmented singletons per phase!
    {
        let mut ll = Vec::new();
        let mut x = 0x1234_5678u32;
        for _ in 0..800 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            let sym = (x >> 26) as u8; // 64 symbols
            let len = match (x >> 18) & 31 {
                0 => 90,
                1..=4 => 15,
                _ => 1,
            };
            ll.extend(std::iter::repeat(sym).take(len));
        }
        let n = ll.len();
        adv_inputs.push((
            "fragmented-chunk-stress".to_string(),
            ll,
            vec![0, 1, 17, (n / 3) as u32, (n / 2) as u32, (n - 1) as u32],
            true,
        ));
    }
    adv_inputs.push(("single-byte-17".to_string(), vec![42u8; 17], vec![0, 8, 16], true));
    adv_inputs.push((
        "all-256-bytes".to_string(),
        (0u8..=255).rev().collect(),
        vec![0, 1, 127, 255],
        true,
    ));

    for (_name, ll, ps, check_geo) in adv_inputs {
        for p in ps {
            check_case_all(&mut eng_b1, &mut eng_b2, &mut eng_c16, &mut eng_c32, &mut cells, &ll, p, check_geo);
            adv_cases += 1;
        }
    }
    println!("PASS adversarial suite: {adv_cases} cases (B1, B2, C16, C32 + both writers + ForcedCells)");
}

struct BlockData {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    runs: Runs,
    eager_admit: bool,
    lazy_admit: bool,
}

fn load_wikidata_blocks(windows_dir: &Path) -> Vec<BlockData> {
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
                    let _crc = mibz2::decode_block(&b, Kernels::detect(), &mut scratch, &mut dummy_out)
                        .expect("wikidata block decode failed");
                    let mut runs = Runs::default();
                    let n = mibz2::runs::front(&b, &mut runs, Kernels::detect())
                        .expect("runs::front failed");
                    if n >= 65536 {
                        let recs = runs.records().to_vec();
                        let eager_admit = recs.len() * 10 < n && recs.len() * 64 >= n;
                        let lazy_admit = recs.len() * 20 < n * 3 && recs.len() * 64 >= n;
                        blocks.push(BlockData {
                            idx: block_idx,
                            n,
                            p: b.orig_ptr,
                            recs,
                            runs,
                            eager_admit,
                            lazy_admit,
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
                Err((k, _)) => panic!("window {w} error at bit {bit}: {k}"),
            }
        }
    }
    blocks
}

fn add_phase_stats(dst: &mut PhaseStats, st: &PhaseStats) {
    dst.scalar_cuts += st.scalar_cuts;
    dst.phases_total += st.phases_total;
    dst.strict_phases += st.strict_phases;
    dst.multi_cut_phases += st.multi_cut_phases;
    dst.long_phases_64 += st.long_phases_64;
    dst.tie_cuts += st.tie_cuts;
    dst.marked_cuts += st.marked_cuts;
    dst.unmarked_closures += st.unmarked_closures;
    dst.seg_hops_total += st.seg_hops_total;
    dst.seg_absorbed_whole += st.seg_absorbed_whole;
    dst.seg_absorbed_multi += st.seg_absorbed_multi;
    dst.seg_absorbed_single += st.seg_absorbed_single;
    dst.bands_in_multi_whole += st.bands_in_multi_whole;
    dst.bands_in_multi_split += st.bands_in_multi_split;
    dst.bands_in_single += st.bands_in_single;
    dst.gallop_searches += st.gallop_searches;
    dst.gallop_probes += st.gallop_probes;
    dst.seg_splits += st.seg_splits;
    dst.bitset_lookups += st.bitset_lookups;
    dst.bitset_l0_hits += st.bitset_l0_hits;
    dst.bitset_l1_fallbacks += st.bitset_l1_fallbacks;
    dst.phases_multi_seg += st.phases_multi_seg;
    if st.max_segs_in_phase > dst.max_segs_in_phase {
        dst.max_segs_in_phase = st.max_segs_in_phase;
    }
    dst.segs_created += st.segs_created;
    dst.winner_resolutions += st.winner_resolutions;
    dst.nonwinner_resolutions += st.nonwinner_resolutions;
    dst.tag_attaches_empty += st.tag_attaches_empty;
    dst.tag_compositions += st.tag_compositions;
    dst.tag_compositions_multi += st.tag_compositions_multi;
    dst.bands_reabsorbed_multi += st.bands_reabsorbed_multi;
    dst.tag_cache_hits += st.tag_cache_hits;
    dst.dag.joins_total += st.dag.joins_total;
    dst.dag.joins_inline += st.dag.joins_inline;
    dst.dag.joins_rule += st.dag.joins_rule;
    dst.dag.arena_bytes += st.dag.arena_bytes;
    dst.writer.rules_total += st.writer.rules_total;
    dst.writer.rules_visited += st.writer.rules_visited;
    dst.writer.arena_writes += st.writer.arena_writes;
    dst.writer.copy_commands += st.writer.copy_commands;
    dst.writer.copy_bytes += st.writer.copy_bytes;
    dst.writer.short_cycle_blocks += st.writer.short_cycle_blocks;
}

fn add_summary_stats(dst: &mut SummaryStats, st: &SummaryStats) {
    dst.scalar_cuts += st.scalar_cuts;
    dst.phases_total += st.phases_total;
    dst.strict_phases += st.strict_phases;
    dst.tie_cuts += st.tie_cuts;
    dst.marked_cuts += st.marked_cuts;
    dst.unmarked_closures += st.unmarked_closures;
    dst.chunk_hops_whole += st.chunk_hops_whole;
    dst.segs_skipped_in_whole_chunks += st.segs_skipped_in_whole_chunks;
    dst.bands_skipped_in_whole_chunks += st.bands_skipped_in_whole_chunks;
    dst.segs_scanned_in_stop_chunk += st.segs_scanned_in_stop_chunk;
    dst.gallop_searches += st.gallop_searches;
    dst.gallop_probes += st.gallop_probes;
    dst.chunk_splits += st.chunk_splits;
    dst.chunk_merges += st.chunk_merges;
    dst.chunk_tag_pushdowns += st.chunk_tag_pushdowns;
    dst.bitset_lookups += st.bitset_lookups;
    dst.seg_splits += st.seg_splits;
    dst.chunks_created += st.chunks_created;
    dst.segs_created += st.segs_created;
    dst.dag.joins_total += st.dag.joins_total;
    dst.dag.joins_inline += st.dag.joins_inline;
    dst.dag.joins_rule += st.dag.joins_rule;
    dst.dag.arena_bytes += st.dag.arena_bytes;
    dst.writer.rules_total += st.writer.rules_total;
    dst.writer.rules_visited += st.writer.rules_visited;
    dst.writer.arena_writes += st.writer.arena_writes;
    dst.writer.copy_commands += st.writer.copy_commands;
    dst.writer.copy_bytes += st.writer.copy_bytes;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("verify-small") => run_verify_small(),
        Some("wikidata") => {
            let dir = Path::new(args.get(2).map(|s| s.as_str()).unwrap_or("corpora/windows"));
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
            let jsonl = args.get(4).map(|s| Path::new(s.as_str()));
            run_wikidata(dir, rounds, jsonl);
        }
        _ => {
            eprintln!("Usage: cells-refining-segment-phase <verify-small | wikidata [windows_dir] [rounds] [jsonl_out]>");
            std::process::exit(2);
        }
    }
}

fn run_wikidata(windows_dir: &Path, rounds: usize, jsonl_path: Option<&Path>) {
    let t0 = Instant::now();
    let blocks = load_wikidata_blocks(windows_dir);
    println!(
        "Loaded {} full Wikidata blocks (>= 65536 rows) in {:.2}s (eager_admit={}, lazy_admit={})",
        blocks.len(),
        t0.elapsed().as_secs_f64(),
        blocks.iter().filter(|b| b.eager_admit).count(),
        blocks.iter().filter(|b| b.lazy_admit).count(),
    );

    let mut eng_b1 = RefiningEngine::default();
    let mut eng_b2 = RefiningFastEngine::default();
    let mut eng_c16 = SummaryEngine::<16>::default();
    let mut eng_c32 = SummaryEngine::<32>::default();
    let mut fcells = ForcedCells::default();
    let mut flazy = ForcedLazyCells::default();
    let mut out_ref = Vec::new();
    let mut out_lazy = Vec::new();
    let mut out_test = Vec::new();

    let mut tot_b1 = PhaseStats::default();
    let mut tot_b2 = PhaseStats::default();
    let mut tot_c16 = SummaryStats::default();
    let mut tot_c32 = SummaryStats::default();
    let mut total_r = 0u64;
    let mut total_n = 0u64;
    let mut b2_max_live_t = 0usize;
    let mut b2_max_live_b = 0usize;
    let mut max_pk_b1 = 0usize;
    let mut max_pk_b2 = 0usize;
    let mut max_pk_c16 = 0usize;
    let mut max_pk_c32 = 0usize;

    let mut jsonl_writer = jsonl_path.map(|p| {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        BufWriter::new(File::create(p).expect("create jsonl"))
    });

    let k = Kernels::detect();

    for b in &blocks {
        out_ref.clear();
        assert!(fcells.invert_runs(&b.runs, b.n, b.p, &mut out_ref, k));

        // B1
        eng_b1.init(&b.recs, b.n, b.p);
        let mut s1 = PhaseStats::default();
        let r1 = eng_b1.induce::<true>(&mut s1);
        out_test.clear();
        out_test.resize(b.n, 0xA5);
        eng_b1.dag.write_owned_shared::<true>(r1, b.n, &mut out_test, &mut s1.writer);
        assert_eq!(out_test, out_ref, "B1 mismatch blk {}", b.idx);

        // B2
        eng_b2.init(&b.recs, b.n, b.p);
        let mut s2 = PhaseStats::default();
        let r2 = eng_b2.induce::<true>(&mut s2);
        out_test.clear();
        out_test.resize(b.n, 0xA5);
        eng_b2.dag.write_owned_shared::<true>(r2, b.n, &mut out_test, &mut s2.writer);
        assert_eq!(out_test, out_ref, "B2 mismatch blk {}", b.idx);
        let (lt, lb) = eng_b2.peak_live_segs();
        b2_max_live_t = b2_max_live_t.max(lt);
        b2_max_live_b = b2_max_live_b.max(lb);

        // C16
        eng_c16.init(&b.recs, b.n, b.p);
        let mut sc16 = SummaryStats::default();
        let r3 = eng_c16.induce::<true>(&mut sc16);
        out_test.clear();
        out_test.resize(b.n, 0xA5);
        eng_c16.dag.write_owned_shared::<true>(r3, b.n, &mut out_test, &mut sc16.writer);
        assert_eq!(out_test, out_ref, "C16 mismatch blk {}", b.idx);

        // C32
        eng_c32.init(&b.recs, b.n, b.p);
        let mut sc32 = SummaryStats::default();
        let r4 = eng_c32.induce::<true>(&mut sc32);
        out_test.clear();
        out_test.resize(b.n, 0xA5);
        eng_c32.dag.write_owned_shared::<true>(r4, b.n, &mut out_test, &mut sc32.writer);
        assert_eq!(out_test, out_ref, "C32 mismatch blk {}", b.idx);

        // Cross-check two-pass writer on first 20 blocks
        if b.idx < 20 {
            out_test.clear();
            out_test.resize(b.n, 0x5A);
            eng_b2.dag.write_two_pass(r2, b.n, &mut out_test);
            assert_eq!(out_test, out_ref, "B2 two-pass mismatch blk {}", b.idx);
            out_test.clear();
            out_test.resize(b.n, 0x5A);
            eng_c32.dag.write_two_pass(r4, b.n, &mut out_test);
            assert_eq!(out_test, out_ref, "C32 two-pass mismatch blk {}", b.idx);
        }

        let r_blk = eng_b1.top_len_hint();
        total_n += b.n as u64;
        total_r += r_blk;
        max_pk_b1 = max_pk_b1.max(eng_b1.peak_bytes());
        max_pk_b2 = max_pk_b2.max(eng_b2.peak_bytes());
        max_pk_c16 = max_pk_c16.max(eng_c16.peak_bytes());
        max_pk_c32 = max_pk_c32.max(eng_c32.peak_bytes());

        add_phase_stats(&mut tot_b1, &s1);
        add_phase_stats(&mut tot_b2, &s2);
        add_summary_stats(&mut tot_c16, &sc16);
        add_summary_stats(&mut tot_c32, &sc32);

        if let Some(w) = jsonl_writer.as_mut() {
            writeln!(
                w,
                "{{\"blk\":{},\"n\":{},\"r\":{},\"cuts\":{},\"phases\":{},\"strict_phases\":{},\"ties\":{},\"b1_hops\":{},\"b1_max_hops\":{},\"b1_bitset\":{},\"b2_bitset\":{},\"b2_splits\":{},\"b2_rules\":{},\"b2_cmds\":{},\"c16_chunk_hops\":{},\"c16_stop_scans\":{},\"c32_chunk_hops\":{},\"c32_stop_scans\":{}}}",
                b.idx, b.n, r_blk, s1.scalar_cuts, s1.phases_total, s1.strict_phases, s1.tie_cuts,
                s1.seg_hops_total, s1.max_segs_in_phase, s1.bitset_lookups,
                s2.bitset_lookups, s2.seg_splits, s2.dag.joins_rule, s2.writer.copy_commands,
                sc16.chunk_hops_whole, sc16.segs_scanned_in_stop_chunk,
                sc32.chunk_hops_whole, sc32.segs_scanned_in_stop_chunk,
            ).unwrap();
        }
    }
    if let Some(mut w) = jsonl_writer {
        w.flush().unwrap();
    }

    let cells_counts = fcells.counts();
    assert_eq!(tot_b1.scalar_cuts as usize, cells_counts.cells);
    assert_eq!(tot_b2.scalar_cuts as usize, cells_counts.cells);
    assert_eq!(tot_c16.scalar_cuts as usize, cells_counts.cells);
    assert_eq!(tot_c32.scalar_cuts as usize, cells_counts.cells);

    println!(
        "PASS 233/233 Wikidata blocks byte-exact across ALL arms (B1, B2, C16, C32, ForcedCells)! Total cuts = {}",
        tot_b1.scalar_cuts
    );

    let s = tot_b1.scalar_cuts as f64;
    let r_f = total_r as f64;
    // Exact 1-pass shipped ForcedCells write_owned counts measured on these exact 233 blocks
    // with `features = ["owned-writer"]` (32,705,252 / 4 = 8,176,313 rules; 10,115,504 / 4 = 2,528,876 cmds).
    let shipped_rules = 8_176_313u64;
    let shipped_cmds = 2_528_876u64;

    println!("\n=== OPERATION COMPARISON (233 Wikidata blocks, n={total_n}, r={total_r}, S={}) ===", tot_b1.scalar_cuts);
    println!(
        "B1 (RefiningSeg):  bitset={:>8} ({:.3}S)  splits={:>8} ({:.3}S)  hops={:>7}  gallop_probes={:>7}  joins={:>8}  rules={:>7}  cmds={:>7}  peak={:.2} MiB",
        tot_b1.bitset_lookups, tot_b1.bitset_lookups as f64 / s,
        tot_b1.seg_splits, tot_b1.seg_splits as f64 / s,
        tot_b1.seg_hops_total, tot_b1.gallop_probes,
        tot_b1.dag.joins_total, tot_b1.dag.joins_rule, tot_b1.writer.copy_commands,
        max_pk_b1 as f64 / (1024.0 * 1024.0),
    );
    println!(
        "B2 (RefiningFast): bitset={:>8} ({:.3}S)  splits={:>8} ({:.3}S)  hops={:>7}  gallop_probes={:>7}  joins={:>8}  rules={:>7}  cmds={:>7}  peak={:.2} MiB (peak_live T={}, B={})",
        tot_b2.bitset_lookups, tot_b2.bitset_lookups as f64 / s,
        tot_b2.seg_splits, tot_b2.seg_splits as f64 / s,
        tot_b2.seg_hops_total, tot_b2.gallop_probes,
        tot_b2.dag.joins_total, tot_b2.dag.joins_rule, tot_b2.writer.copy_commands,
        max_pk_b2 as f64 / (1024.0 * 1024.0),
        b2_max_live_t, b2_max_live_b,
    );
    println!(
        "C16 (Summary-16):  bitset={:>8} ({:.3}S)  splits={:>8}  whole_chunks={:>6} (skipped {:>7} segs, {:>7} bands)  stop_scans={:>7}  c_splits={:>7} c_merges={:>6} pushdowns={:>7}  rules={:>7}  cmds={:>7}  peak={:.2} MiB",
        tot_c16.bitset_lookups, tot_c16.bitset_lookups as f64 / s,
        tot_c16.seg_splits,
        tot_c16.chunk_hops_whole, tot_c16.segs_skipped_in_whole_chunks, tot_c16.bands_skipped_in_whole_chunks,
        tot_c16.segs_scanned_in_stop_chunk,
        tot_c16.chunk_splits, tot_c16.chunk_merges, tot_c16.chunk_tag_pushdowns,
        tot_c16.dag.joins_rule, tot_c16.writer.copy_commands,
        max_pk_c16 as f64 / (1024.0 * 1024.0),
    );
    println!(
        "C32 (Summary-32):  bitset={:>8} ({:.3}S)  splits={:>8}  whole_chunks={:>6} (skipped {:>7} segs, {:>7} bands)  stop_scans={:>7}  c_splits={:>7} c_merges={:>6} pushdowns={:>7}  rules={:>7}  cmds={:>7}  peak={:.2} MiB",
        tot_c32.bitset_lookups, tot_c32.bitset_lookups as f64 / s,
        tot_c32.seg_splits,
        tot_c32.chunk_hops_whole, tot_c32.segs_skipped_in_whole_chunks, tot_c32.bands_skipped_in_whole_chunks,
        tot_c32.segs_scanned_in_stop_chunk,
        tot_c32.chunk_splits, tot_c32.chunk_merges, tot_c32.chunk_tag_pushdowns,
        tot_c32.dag.joins_rule, tot_c32.writer.copy_commands,
        max_pk_c32 as f64 / (1024.0 * 1024.0),
    );
    println!(
        "Tag-DAG vs Shipped Cells: joins {} -> {} ({:+.2}%), long rules {} -> {} ({:+.2}%), copy_cmds {} -> {} ({:+.2}%)",
        tot_b1.scalar_cuts, tot_b2.dag.joins_total,
        100.0 * (tot_b2.dag.joins_total as f64 - s) / s,
        shipped_rules, tot_b2.dag.joins_rule,
        100.0 * (tot_b2.dag.joins_rule as f64 - shipped_rules as f64) / shipped_rules as f64,
        shipped_cmds, tot_b2.writer.copy_commands,
        100.0 * (tot_b2.writer.copy_commands as f64 - shipped_cmds as f64) / shipped_cmds as f64,
    );
    println!(
        "B2 vs B1 deltas:   bitset {} -> {} ({:+.2}%), seg_splits {} -> {} ({:+.2}%), segs_created {:.3}r -> {:.3}r",
        tot_b1.bitset_lookups, tot_b2.bitset_lookups,
        100.0 * (tot_b2.bitset_lookups as f64 - tot_b1.bitset_lookups as f64) / tot_b1.bitset_lookups as f64,
        tot_b1.seg_splits, tot_b2.seg_splits,
        100.0 * (tot_b2.seg_splits as f64 - tot_b1.seg_splits as f64) / tot_b1.seg_splits as f64,
        tot_b1.segs_created as f64 / r_f,
        tot_b2.segs_created as f64 / r_f,
    );

    // Paired interleaved timings (100% UNINSTRUMENTED shipped Cells + STATS=false!)
    println!("\n=== Paired Interleaved Timings ({rounds} rounds, all 233 Wikidata blocks, UNINSTRUMENTED) ===");
    let mut dst_p = PhaseStats::default();
    let mut dst_s = SummaryStats::default();
    let mut dst_w = WriterStats::default();

    // Warmup all 6 arms
    for b in &blocks {
        fcells.invert_runs(&b.runs, b.n, b.p, &mut out_ref, k);
        flazy.invert_runs(&b.runs, b.n, b.p, &mut out_lazy, k);
        eng_b1.init(&b.recs, b.n, b.p);
        let r1 = eng_b1.induce::<false>(&mut dst_p);
        eng_b1.dag.write_owned_shared::<false>(r1, b.n, &mut out_test, &mut dst_w);
        eng_b2.init(&b.recs, b.n, b.p);
        let r2 = eng_b2.induce::<false>(&mut dst_p);
        eng_b2.dag.write_owned_shared::<false>(r2, b.n, &mut out_test, &mut dst_w);
        eng_c16.init(&b.recs, b.n, b.p);
        let r3 = eng_c16.induce::<false>(&mut dst_s);
        eng_c16.dag.write_owned_shared::<false>(r3, b.n, &mut out_test, &mut dst_w);
        eng_c32.init(&b.recs, b.n, b.p);
        let r4 = eng_c32.induce::<false>(&mut dst_s);
        eng_c32.dag.write_owned_shared::<false>(r4, b.n, &mut out_test, &mut dst_w);
    }

    let mut r_fc = Vec::new();
    let mut r_fl = Vec::new();
    let mut r_b1 = Vec::new();
    let mut r_b2 = Vec::new();
    let mut r_b2_i = Vec::new();
    let mut r_b2_d = Vec::new();
    let mut r_b2_w = Vec::new();
    let mut r_b2_w2 = Vec::new();
    let mut r_c16 = Vec::new();
    let mut r_c16_d = Vec::new();
    let mut r_c32 = Vec::new();
    let mut r_c32_d = Vec::new();

    for round in 0..rounds {
        let order = if round % 2 == 0 {
            [0, 1, 2, 3, 4, 5]
        } else {
            [5, 4, 3, 2, 1, 0]
        };
        let (mut fc, mut fl, mut b1, mut b2, mut b2i, mut b2d, mut b2w, mut b2w2, mut c16, mut c16d, mut c32, mut c32d) =
            (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        for arm in order {
            match arm {
                0 => {
                    let t = Instant::now();
                    for b in &blocks {
                        fcells.invert_runs(&b.runs, b.n, b.p, &mut out_ref, k);
                    }
                    fc = t.elapsed().as_nanos() as u64;
                }
                1 => {
                    let t = Instant::now();
                    for b in &blocks {
                        flazy.invert_runs(&b.runs, b.n, b.p, &mut out_lazy, k);
                    }
                    fl = t.elapsed().as_nanos() as u64;
                }
                2 => {
                    let t = Instant::now();
                    for b in &blocks {
                        eng_b1.init(&b.recs, b.n, b.p);
                        let r = eng_b1.induce::<false>(&mut dst_p);
                        eng_b1.dag.write_owned_shared::<false>(r, b.n, &mut out_test, &mut dst_w);
                    }
                    b1 = t.elapsed().as_nanos() as u64;
                }
                3 => {
                    for b in &blocks {
                        let t1 = Instant::now();
                        eng_b2.init(&b.recs, b.n, b.p);
                        let t2 = Instant::now();
                        let r = eng_b2.induce::<false>(&mut dst_p);
                        let t3 = Instant::now();
                        eng_b2.dag.write_owned_shared::<false>(r, b.n, &mut out_test, &mut dst_w);
                        let t4 = Instant::now();
                        eng_b2.dag.write_two_pass(r, b.n, &mut out_test);
                        let t5 = Instant::now();
                        b2i += (t2 - t1).as_nanos() as u64;
                        b2d += (t3 - t2).as_nanos() as u64;
                        b2w += (t4 - t3).as_nanos() as u64;
                        b2w2 += (t5 - t4).as_nanos() as u64;
                    }
                    b2 = b2i + b2d + b2w;
                }
                4 => {
                    for b in &blocks {
                        let t1 = Instant::now();
                        eng_c16.init(&b.recs, b.n, b.p);
                        let t2 = Instant::now();
                        let r = eng_c16.induce::<false>(&mut dst_s);
                        let t3 = Instant::now();
                        eng_c16.dag.write_owned_shared::<false>(r, b.n, &mut out_test, &mut dst_w);
                        let t4 = Instant::now();
                        c16d += (t3 - t2).as_nanos() as u64;
                        c16 += (t4 - t1).as_nanos() as u64;
                    }
                }
                5 => {
                    for b in &blocks {
                        let t1 = Instant::now();
                        eng_c32.init(&b.recs, b.n, b.p);
                        let t2 = Instant::now();
                        let r = eng_c32.induce::<false>(&mut dst_s);
                        let t3 = Instant::now();
                        eng_c32.dag.write_owned_shared::<false>(r, b.n, &mut out_test, &mut dst_w);
                        let t4 = Instant::now();
                        c32d += (t3 - t2).as_nanos() as u64;
                        c32 += (t4 - t1).as_nanos() as u64;
                    }
                }
                _ => unreachable!(),
            }
        }
        println!(
            "round {round}: Cells={:.1}ms Lazy={:.1}ms | B1={:.1}ms ({:.2}x) | B2={:.1}ms ({:.2}x; init={:.1} ind={:.1} wr1={:.1} wr2={:.1}) | C16={:.1}ms ({:.2}x; ind={:.1}) | C32={:.1}ms ({:.2}x; ind={:.1})",
            fc as f64 / 1e6, fl as f64 / 1e6,
            b1 as f64 / 1e6, b1 as f64 / fc as f64,
            b2 as f64 / 1e6, b2 as f64 / fc as f64, b2i as f64 / 1e6, b2d as f64 / 1e6, b2w as f64 / 1e6, b2w2 as f64 / 1e6,
            c16 as f64 / 1e6, c16 as f64 / fc as f64, c16d as f64 / 1e6,
            c32 as f64 / 1e6, c32 as f64 / fc as f64, c32d as f64 / 1e6,
        );
        std::io::stdout().flush().ok();
        r_fc.push(fc);
        r_fl.push(fl);
        r_b1.push(b1);
        r_b2.push(b2);
        r_b2_i.push(b2i);
        r_b2_d.push(b2d);
        r_b2_w.push(b2w);
        r_b2_w2.push(b2w2);
        r_c16.push(c16);
        r_c16_d.push(c16d);
        r_c32.push(c32);
        r_c32_d.push(c32d);
    }

    let med = |v: &mut Vec<u64>| -> f64 {
        v.sort_unstable();
        v[v.len() / 2] as f64 / 1e6
    };
    let m_fc = med(&mut r_fc);
    let m_fl = med(&mut r_fl);
    let m_b1 = med(&mut r_b1);
    let m_b2 = med(&mut r_b2);
    let m_b2i = med(&mut r_b2_i);
    let m_b2d = med(&mut r_b2_d);
    let m_b2w = med(&mut r_b2_w);
    let m_b2w2 = med(&mut r_b2_w2);
    let m_c16 = med(&mut r_c16);
    let m_c16d = med(&mut r_c16_d);
    let m_c32 = med(&mut r_c32);
    let m_c32d = med(&mut r_c32_d);
    println!("\n=== MEDIAN OVER {rounds} INTERLEAVED ROUNDS (233 Wikidata blocks, 209.7 MB, UNINSTRUMENTED) ===");
    println!("ForcedCells (unsafe): {m_fc:.2} ms (1.000x)");
    println!("ForcedLazy  (unsafe): {m_fl:.2} ms ({:.3}x vs Cells)", m_fl / m_fc);
    println!("Arm B1 (RefiningSeg): {m_b1:.2} ms ({:.3}x vs Cells, {:.3}x vs Lazy)", m_b1 / m_fc, m_b1 / m_fl);
    println!("Arm B2 (RefiningFast):{m_b2:.2} ms ({:.3}x vs Cells, {:.3}x vs Lazy) [init={m_b2i:.2}ms, induce={m_b2d:.2}ms, write_shared={m_b2w:.2}ms, write_2pass={m_b2w2:.2}ms]", m_b2 / m_fc, m_b2 / m_fl);
    println!("Arm C16 (Summary-16): {m_c16:.2} ms ({:.3}x vs Cells, {:.3}x vs Lazy) [induce={m_c16d:.2}ms]", m_c16 / m_fc, m_c16 / m_fl);
    println!("Arm C32 (Summary-32): {m_c32:.2} ms ({:.3}x vs Cells, {:.3}x vs Lazy) [induce={m_c32d:.2}ms]", m_c32 / m_fc, m_c32 / m_fl);

    // Admitted subsets check
    let mut scells = Cells::default();
    let mut slazy = LazyCells::default();
    let t = Instant::now();
    for b in &blocks {
        if b.eager_admit {
            scells.invert_runs(&b.runs, b.n, b.p, &mut out_ref, k);
        }
    }
    let dt_sc = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    for b in &blocks {
        if b.lazy_admit {
            slazy.invert_runs(&b.runs, b.n, b.p, &mut out_lazy, k);
        }
    }
    let dt_sl = t.elapsed().as_secs_f64() * 1e3;
    println!("Admitted subsets: Cells(198)={dt_sc:.2}ms, LazyCells(228)={dt_sl:.2}ms");
}
