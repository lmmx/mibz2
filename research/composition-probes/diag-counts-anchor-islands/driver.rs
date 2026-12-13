//! Stage 1 structural census and Stage 2 frozen 7-round paired timing driver
//! for `decoder-composition--diag-counts-anchor-islands`.
//!
//! Uses Linux `/proc/thread-self/schedstat` for exact nanosecond thread CPU time
//! (zero unsafe code) alongside monotonic wall time.

#![forbid(unsafe_code)]

use mibz2::bits::Bits;
use mibz2::block::{self, Item, Symbols};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::open::anchor_islands::{open_admits, AnchorScratch, ExportedTape};
use mibz2::open::diag_counts::{records_from_column, DiagScratch};
use mibz2::open::Kernel;
use mibz2::runs::{self, Runs};
use mibz2::{crc, mtf, rle, Kernels};
use std::collections::HashMap;
use std::time::Instant;

#[inline]
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").expect("schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("u64")
}

struct PreparedBlock {
    idx: usize,
    is_open: bool,
    takes_runs: bool,
    injective: bool,
    orig_ptr: u32,
    crc: u32,
    n: u32,
    records: Vec<u16>,
    counts: [u32; 256],
    /// Raw pre-RLE1 bytes (populated once for Q1 `unrle_shipped` and `R_ref_tape` validation).
    pre_rle1: Vec<u8>,
    expected_out_len: usize,
    /// Last column `L` (populated only for non-Open blocks and `R_ref_tape` reference).
    last_col: Vec<u8>,
}

/// Full 256-letter run-index baseline (exact T7/#3101 `Index::build + acquire` over `Runs`),
/// priced directly from already-paid `records: &[u16]` (without paying `runs_from_column`).
mod full_index_ref {
    #[derive(Clone, Copy, Default)]
    struct Run {
        src: u32,
        dest: u32,
        len: u32,
        sym: u8,
    }

    pub fn acquire_from_records(
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        primary: u32,
    ) -> (usize, usize) {
        if n < 4 {
            return (0, n as usize);
        }
        // Build maximal L-order runs from `records`
        let mut l_runs: Vec<Run> = Vec::with_capacity(records.len());
        let mut nruns = [0u32; 256];
        let mut pos = 0u32;
        let mut i = 0usize;
        while i < records.len() {
            let sym = (records[i] >> 8) as u8;
            let mut len = u32::from(records[i] & 0xFF);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == sym {
                len += u32::from(records[i] & 0xFF);
                i += 1;
            }
            l_runs.push(Run {
                src: pos,
                dest: 0,
                len,
                sym,
            });
            nruns[sym as usize] += 1;
            pos += len;
        }
        let mut first = [0u32; 257];
        let mut bucket = [0u32; 257];
        for c in 0..256 {
            first[c + 1] = first[c] + counts[c];
            bucket[c + 1] = bucket[c] + nruns[c];
        }
        let mut next_row = [0u32; 256];
        let mut next_run = [0u32; 256];
        next_row.copy_from_slice(&first[..256]);
        next_run.copy_from_slice(&bucket[..256]);
        let mut runs = vec![Run::default(); l_runs.len()];
        for r in &l_runs {
            let c = r.sym as usize;
            let k = next_run[c] as usize;
            next_run[c] += 1;
            runs[k] = Run {
                dest: next_row[c],
                ..*r
            };
            next_row[c] += r.len;
        }
        let dests: Vec<u32> = runs.iter().map(|r| r.dest).collect();
        let srcs: Vec<u32> = runs.iter().map(|r| r.src).collect();

        let rank_end = |c: u8, row: u32| -> u32 {
            let lo = bucket[c as usize] as usize;
            let hi = bucket[c as usize + 1] as usize;
            let k = srcs[lo..hi].partition_point(|&s| s <= row);
            if k == 0 {
                return first[c as usize];
            }
            let r = runs[lo + k - 1];
            r.dest + (row - r.src).min(r.len)
        };
        let psi = |row: u32| -> (u32, u8) {
            let k = dests.partition_point(|&d| d <= row) - 1;
            let r = runs[k];
            (r.src + (row - r.dest), r.sym)
        };

        let mut accepted = 0usize;
        let mut count_sum = 0usize;
        for c in 0..=255u8 {
            let (mut lo, mut hi) = (first[c as usize], first[c as usize + 1]);
            if lo == hi {
                continue;
            }
            for _ in 0..3 {
                lo = rank_end(c, lo);
                hi = rank_end(c, hi);
                if lo >= hi {
                    break;
                }
            }
            if lo >= hi {
                continue;
            }
            'rows: for x in lo..hi {
                let mut row = x;
                for _ in 0..4 {
                    let (to, sym) = psi(row);
                    debug_assert_eq!(sym, c);
                    row = to;
                    if row == primary {
                        continue 'rows;
                    }
                }
                let (_after, val) = psi(row);
                accepted += 1;
                count_sum += val as usize;
            }
        }
        let extent = (n as isize - accepted as isize + count_sum as isize) as usize;
        (accepted, extent)
    }
}

/// Reference `#3053` dense-LF + HashMap + `Cursor::classify` builder (from `island-loans-i9/lap.rs`,
/// `tape.rs`, `cursor.rs`), priced cleanly in the same process for direct acquisition comparison.
fn build_ref_3053_tape(
    last: &[u8],
    counts: &[u32; 256],
    orig_ptr: u32,
    exact_out_len: usize,
) -> ExportedTape {
    let n = last.len();
    let mut c = [0u32; 256];
    let mut sum = 0u32;
    for i in 0..256 {
        c[i] = sum;
        sum += counts[i];
    }
    let mut f = vec![(0u32, 0u32, 0u8); n];
    let mut i = 0;
    while i < n {
        let a = last[i];
        let mut j = i + 1;
        while j < n && last[j] == a {
            j += 1;
        }
        let r = &mut c[a as usize];
        let w = (j - i) as u32;
        for row in &mut f[i..j] {
            *row = (*r, w, a);
            *r += 1;
        }
        i = j;
    }
    let mut bytes = vec![0u8; n];
    let mut widths = vec![0u32; n];
    let mut p = orig_ptr as usize;
    for idx in (0..n).rev() {
        let (q, w, a) = f[p];
        p = q as usize;
        bytes[idx] = a;
        widths[idx] = w;
    }

    // Build Tape (kind=2: h=8, min=8) with HashMap interning
    let mut pool = Vec::new();
    let mut ops = Vec::new();
    let mut dict: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut put = |w: &[u8], literal: bool| {
        if w.is_empty() {
            return;
        }
        let mut pos = if !literal {
            if let Some(&existing) = dict.get(w) {
                existing
            } else {
                let p = pool.len();
                pool.extend_from_slice(w);
                dict.insert(w.to_vec(), p);
                p
            }
        } else {
            let p = pool.len();
            pool.extend_from_slice(w);
            p
        };
        for chunk in w.chunks(32) {
            ops.push(((pos << 6) | chunk.len()) as u32);
            pos += chunk.len();
        }
    };
    let mut k = 0;
    let mut from = 0;
    while k < n {
        if widths[k] <= 8 {
            k += 1;
            continue;
        }
        let start = k;
        k += 1;
        while k < n && widths[k] > 8 {
            k += 1;
        }
        if k - start >= 8 {
            put(&bytes[from..start], true);
            put(&bytes[start..k], false);
            from = k;
        }
    }
    if from < n {
        put(&bytes[from..], true);
    }
    pool.extend_from_slice(&[0u8; 32]);

    // Dense Cursor::classify + attach
    let mut cuts = Vec::new();
    let mut ci = 0;
    while ci + 3 < bytes.len() {
        let a = bytes[ci];
        if bytes[ci + 1] == a && bytes[ci + 2] == a && bytes[ci + 3] == a {
            ci += 4;
            cuts.push(ci);
        }
        ci += 1;
    }
    let mut stops = Vec::new();
    if !cuts.is_empty() {
        let mut new_ops = Vec::with_capacity(ops.len() + cuts.len());
        let mut cur = 0usize;
        for &op in &ops {
            let mut off = op >> 6;
            let end = cur + (op & 63) as usize;
            while stops.len() < cuts.len() && cuts[stops.len()] < end {
                let len = (cuts[stops.len()] - cur) as u32;
                if len > 0 {
                    new_ops.push((off << 6) | len);
                }
                off += len;
                stops.push((new_ops.len() as u32, off));
                cur += len as usize + 1;
                off += 1;
            }
            if cur < end {
                new_ops.push((off << 6) | ((end - cur) as u32));
            }
            cur = end;
        }
        ops = new_ops;
    }

    ExportedTape {
        pool,
        ops,
        stops,
        n,
        exact_out_len,
    }
}

fn prepare_corpus(data: &[u8], kernels: Kernels) -> (Vec<PreparedBlock>, Vec<Symbols>) {
    let mut blocks = Vec::new();
    let mut raw_syms = Vec::new();
    let mut runs_buf = Runs::default();
    let mut kernel = Kernel::default();
    let mut seg = Segmented::default();

    let mut pos = 0usize;
    let mut idx = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match block::read_item(&mut br, level, Vec::new()).expect("read_item") {
                Item::Block(b) => {
                    let takes_r = runs::takes_runs(&b);
                    let (records, counts, n, injective);
                    let mut last_col = Vec::new();
                    let mut col_counts = [0u32; 256];
                    mtf::mtf(&b, &mut last_col, &mut col_counts, kernels).expect("mtf");
                    if takes_r {
                        let n_u = runs::front(&b, &mut runs_buf, kernels).expect("runs::front");
                        records = runs_buf.probe_records().to_vec();
                        counts = *runs_buf.probe_counts();
                        n = n_u as u32;
                        injective = true;
                    } else {
                        let (ro, _) = records_from_column(&last_col);
                        records = ro;
                        counts = col_counts;
                        n = last_col.len() as u32;
                        injective = false;
                    }
                    let is_open = takes_r && open_admits(records.len(), n as usize, b.orig_ptr);
                    let mut pre_rle1 = Vec::new();
                    if is_open {
                        kernel.run_stock_open(
                            &records,
                            injective,
                            n as usize,
                            b.orig_ptr,
                            &mut pre_rle1,
                        );
                    } else {
                        seg.invert(&last_col, &counts, b.orig_ptr, &mut pre_rle1);
                    }
                    let mut dec = Vec::new();
                    rle::unrle(&pre_rle1, &mut dec, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&dec, kernels), b.crc);

                    blocks.push(PreparedBlock {
                        idx,
                        is_open,
                        takes_runs: takes_r,
                        injective,
                        orig_ptr: b.orig_ptr,
                        crc: b.crc,
                        n,
                        records,
                        counts,
                        pre_rle1,
                        expected_out_len: dec.len(),
                        last_col,
                    });
                    raw_syms.push(b);
                    idx += 1;
                }
                Item::End(_) => break,
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, raw_syms)
}

fn run_census(blocks: &[PreparedBlock], out_dir: &str) {
    let mut diag_scratch = DiagScratch::default();
    let mut anchor_scratch = AnchorScratch::default();
    let mut kernel = Kernel::default();

    let mut total_blocks = 0usize;
    let mut open_blocks = 0usize;
    let mut quartet_blocks = 0usize;
    let mut open_quartet_blocks = 0usize;
    let mut total_runs = 0usize;
    let mut total_diag_runs = 0usize;
    let mut open_runs = 0usize;
    let mut open_diag_runs = 0usize;
    let mut total_active_alpha = 0usize;
    let mut max_active_alpha = 0usize;
    let mut total_accepted = 0usize;

    let mut per_block_tsv = String::from(
        "block\tis_open\tn\tout_len\tmax_runs\tdiag_runs\tactive_alpha\taccepted_counts\n",
    );
    let mut diag_results = Vec::with_capacity(blocks.len());

    for b in blocks {
        total_blocks += 1;
        let mut max_runs = 0usize;
        let mut prev = 256u16;
        for &r in &b.records {
            let sym = r >> 8;
            if sym != prev {
                max_runs += 1;
                prev = sym;
            }
        }
        let d = diag_scratch.acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
        assert_eq!(d.exact_extent, Some(b.expected_out_len));
        total_runs += max_runs;
        total_diag_runs += d.diag_runs_total;
        if b.is_open {
            open_blocks += 1;
            open_runs += max_runs;
            open_diag_runs += d.diag_runs_total;
            if d.accepted_count_num > 0 {
                open_quartet_blocks += 1;
            }
        }
        if d.accepted_count_num > 0 {
            quartet_blocks += 1;
            total_active_alpha += d.active_quartet_bytes;
            max_active_alpha = max_active_alpha.max(d.active_quartet_bytes);
        }
        total_accepted += d.accepted_count_num;
        per_block_tsv.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            b.idx,
            b.is_open as u8,
            b.n,
            b.expected_out_len,
            max_runs,
            d.diag_runs_total,
            d.active_quartet_bytes,
            d.accepted_count_num
        ));
        diag_results.push(d);
    }

    std::fs::write(format!("{out_dir}/census_blocks.tsv"), per_block_tsv).expect("write census");

    println!("=== STAGE 1: DIAGONAL-RUN CENSUS (ALL 431 BLOCKS) ===");
    println!(
        "blocks={total_blocks} open={open_blocks} non_open={}",
        total_blocks - open_blocks
    );
    println!(
        "maximal_runs={total_runs} diag_runs={total_diag_runs} ({:.2}% of all runs)",
        100.0 * total_diag_runs as f64 / total_runs as f64
    );
    println!(
        "open_runs={open_runs} open_diag_runs={open_diag_runs} ({:.2}% of Open runs)",
        100.0 * open_diag_runs as f64 / open_runs as f64
    );
    println!(
        "quartet_blocks={quartet_blocks}/{total_blocks} (open={open_quartet_blocks}/{open_blocks}) mean_active_alpha={:.2} max_active_alpha={max_active_alpha} accepted_counts={total_accepted}",
        total_active_alpha as f64 / quartet_blocks.max(1) as f64
    );

    // Structural sweep over (LIMIT in {8, 16}) x (L_min in {4, 8, 16}) on all 233 Open blocks!
    let mut sweep_tsv = String::from(
        "limit\tl_min\topen_blocks\ttotal_m\ttotal_anchors\tdyn_cont\treduction_x\tliteral_bytes\tdict_bytes\tpeak_blk_anchors_b\tpeak_blk_lit_b\ttape_total_b\ttape_ops\ttape_stops\n",
    );
    println!("\n=== STAGE 1: ANCHOR CONTRACTION STRUCTURAL SWEEP (233 OPEN BLOCKS) ===");
    println!(
        "{:>5} {:>5} {:>10} {:>10} {:>7} {:>7} {:>10} {:>10} {:>10} {:>10}",
        "LIMIT",
        "L_min",
        "total_m",
        "anchors",
        "dyn_ct",
        "m/|S|",
        "lit_MB",
        "dict_MB",
        "tape_MB",
        "tape_ops"
    );

    let mut scratch_out = Vec::new();
    let mut cmarks = Vec::new();
    for &limit in &[16u32, 8u32] {
        for &l_min in &[4u8, 8u8, 16u8] {
            let mut sum_m = 0usize;
            let mut sum_anchors = 0usize;
            let mut sum_dyn = 0usize;
            let mut sum_lit = 0usize;
            let mut sum_dict = 0usize;
            let mut peak_anc_b = 0usize;
            let mut peak_lit_b = 0usize;
            let mut sum_tape_b = 0usize;
            let mut sum_tape_ops = 0usize;
            let mut sum_tape_stops = 0usize;

            for (b, d) in blocks.iter().zip(&diag_results) {
                if !b.is_open {
                    continue;
                }
                let meta = kernel.construct_pinned(
                    &b.records,
                    b.injective && limit == 16,
                    b.n,
                    b.orig_ptr,
                    limit,
                    &d.count_rows,
                    &mut scratch_out,
                    &mut cmarks,
                );
                let (maid, st) =
                    kernel.contract_anchors::<8>(meta, &cmarks, l_min, &mut anchor_scratch);
                sum_m += st.m;
                sum_anchors += st.num_anchors;
                sum_dyn += st.dynamic_continuations;
                sum_lit += st.literal_bytes;
                sum_dict += st.dict_bytes;
                peak_anc_b = peak_anc_b.max(st.num_anchors * 16);
                peak_lit_b = peak_lit_b.max(st.literal_bytes);

                let tape = kernel
                    .export_island_tape(meta, maid, &mut anchor_scratch, b.expected_out_len)
                    .expect("tape");
                sum_tape_b += tape.total_bytes();
                sum_tape_ops += tape.ops.len();
                sum_tape_stops += tape.stops.len();
            }

            let red = sum_m as f64 / sum_anchors as f64;
            println!(
                "{:>5} {:>5} {:>10} {:>10} {:>7} {:>7.2}x {:>10.2} {:>10.2} {:>10.2} {:>10}",
                limit,
                l_min,
                sum_m,
                sum_anchors,
                sum_dyn,
                red,
                sum_lit as f64 / 1e6,
                sum_dict as f64 / 1e6,
                sum_tape_b as f64 / 1e6,
                sum_tape_ops
            );
            sweep_tsv.push_str(&format!(
                "{limit}\t{l_min}\t{open_blocks}\t{sum_m}\t{sum_anchors}\t{sum_dyn}\t{red:.4}\t{sum_lit}\t{sum_dict}\t{peak_anc_b}\t{peak_lit_b}\t{sum_tape_b}\t{sum_tape_ops}\t{sum_tape_stops}\n"
            ));
        }
    }
    std::fs::write(format!("{out_dir}/census_sweep.tsv"), sweep_tsv).expect("write sweep");
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn shuffle<T>(&mut self, s: &mut [T]) {
        for i in (1..s.len()).rev() {
            let j = (self.next() as usize) % (i + 1);
            s.swap(i, j);
        }
    }
}

fn run_bench(
    data: &[u8],
    blocks: &[PreparedBlock],
    raw_syms: &[Symbols],
    rounds: usize,
    out_dir: &str,
) {
    let kernels = Kernels::detect();
    let mut rng = Rng(2026121205);

    // Pre-build R_ref_tape ONCE (warm) across all 233 Open blocks to measure reference #3053 acquisition cost
    // and retain its tapes for 7-round evaluation comparison!
    let t_ref_cpu0 = thread_cpu_ns();
    let t_ref_wall0 = Instant::now();
    let mut ref_tapes: Vec<ExportedTape> = Vec::new();
    let mut ref_tape_bytes = 0usize;
    let mut ref_tape_ops = 0usize;
    let mut ref_tape_stops = 0usize;
    for b in blocks {
        if !b.is_open {
            continue;
        }
        let tape = build_ref_3053_tape(&b.last_col, &b.counts, b.orig_ptr, b.expected_out_len);
        ref_tape_bytes += tape.total_bytes();
        ref_tape_ops += tape.ops.len();
        ref_tape_stops += tape.stops.len();
        ref_tapes.push(tape);
    }
    let ref_acq_cpu_ns = thread_cpu_ns() - t_ref_cpu0;
    let ref_acq_wall_ns = t_ref_wall0.elapsed().as_nanos() as u64;
    println!(
        "\n=== REFERENCE #3053 DENSE BUILDER (233 OPEN BLOCKS, 1 PASS) ===\ncpu_ms={:.2} wall_ms={:.2} tape_MB={:.2} ops={} stops={}",
        ref_acq_cpu_ns as f64 / 1e6,
        ref_acq_wall_ns as f64 / 1e6,
        ref_tape_bytes as f64 / 1e6,
        ref_tape_ops,
        ref_tape_stops
    );

    let mut q1_tsv = String::from("round\tarm\tcpu_ns\twall_ns\tchecksum\n");
    let mut q2_tsv = String::from("round\tarm\ttotal_cpu_ns\ttotal_wall_ns\tchecksum\n");
    let mut ledger_tsv = String::from("round\tstage\tcpu_ns\twall_ns\n");

    let mut diag_scratch = DiagScratch::default();
    let mut anchor_scratch = AnchorScratch::default();
    let mut kernel = Kernel::default();
    let mut seg = Segmented::default();
    let mut runs_buf = Runs::default();
    let mut out = Vec::with_capacity(950_000);
    let mut pre = Vec::with_capacity(950_000);
    let mut cmarks = Vec::new();

    // Warmup pass
    {
        for b in blocks {
            let _ = diag_scratch.acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
            out.clear();
            rle::unrle(&b.pre_rle1, &mut out, kernels).unwrap();
        }
    }

    // 7 balanced shuffled rounds for Q1, Q2, and full upstream/fallback ledger
    let mut q1_arms = [
        "unrle_shipped",
        "full_run_index",
        "diag_extent",
        "diag_full",
    ];
    let mut q2_arms = [
        "Stock",
        "A_direct",
        "B_anchor_k8",
        "B_anchor_k4",
        "B_anchor_k1",
        "B_anchor_l8",
        "C_anchor_tape",
        "R_ref_tape_eval",
    ];

    for round in 1..=rounds {
        // --- Upstream & non-Open ledger stages ---
        {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut pos = 0usize;
            let mut cnt = 0usize;
            let mut syms_buf = Vec::new();
            while pos < data.len() {
                let level = u32::from(data[pos + 3] - b'0');
                let mut br = Bits::at(data, 8 * (pos as u64 + 4));
                loop {
                    match block::read_item(&mut br, level, syms_buf).unwrap() {
                        Item::Block(b) => {
                            cnt += 1;
                            syms_buf = b.syms;
                            syms_buf.clear();
                        }
                        Item::End(_) => {
                            syms_buf = Vec::new();
                            break;
                        }
                    }
                }
                pos = br.bit_pos().div_ceil(8) as usize;
            }
            assert_eq!(cnt, 431);
            let cpu = thread_cpu_ns() - c0;
            let wall = w0.elapsed().as_nanos() as u64;
            ledger_tsv.push_str(&format!("{round}\tupstream_scan\t{cpu}\t{wall}\n"));
        }
        {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut col = Vec::new();
            let mut cnts = [0u32; 256];
            let mut tot = 0usize;
            for (b, syms) in blocks.iter().zip(raw_syms) {
                if b.takes_runs {
                    tot += runs::front(syms, &mut runs_buf, kernels).unwrap();
                } else {
                    mtf::mtf(syms, &mut col, &mut cnts, kernels).unwrap();
                    tot += col.len();
                }
            }
            assert_eq!(tot, 209_706_557);
            let cpu = thread_cpu_ns() - c0;
            let wall = w0.elapsed().as_nanos() as u64;
            ledger_tsv.push_str(&format!("{round}\tupstream_mtf\t{cpu}\t{wall}\n"));
        }
        {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut tot_bytes = 0usize;
            for b in blocks {
                if b.is_open {
                    continue;
                }
                seg.invert(&b.last_col, &b.counts, b.orig_ptr, &mut pre);
                out.clear();
                rle::unrle(&pre, &mut out, kernels).unwrap();
                assert_eq!(crc::crc32(&out, kernels), b.crc);
                tot_bytes += out.len();
            }
            assert!(tot_bytes > 0);
            let cpu = thread_cpu_ns() - c0;
            let wall = w0.elapsed().as_nanos() as u64;
            ledger_tsv.push_str(&format!("{round}\tnon_open_198\t{cpu}\t{wall}\n"));
        }

        // --- Q1 arms (all 431 blocks) ---
        rng.shuffle(&mut q1_arms);
        for &arm in &q1_arms {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut chk = 0usize;
            match arm {
                "unrle_shipped" => {
                    for b in blocks {
                        out.clear();
                        rle::unrle(&b.pre_rle1, &mut out, kernels).unwrap();
                        chk += out.len();
                    }
                    assert_eq!(chk, 209_700_196);
                }
                "full_run_index" => {
                    for b in blocks {
                        let (_acc, ext) = full_index_ref::acquire_from_records(
                            &b.records, &b.counts, b.n, b.orig_ptr,
                        );
                        chk += ext;
                    }
                    assert_eq!(chk, 209_700_196);
                }
                "diag_extent" => {
                    for b in blocks {
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, false);
                        chk += d.exact_extent.unwrap();
                    }
                    assert_eq!(chk, 209_700_196);
                }
                "diag_full" => {
                    for b in blocks {
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        chk += d.exact_extent.unwrap() + d.count_rows.len();
                    }
                    assert_eq!(chk, 209_700_196 + 12_029);
                }
                _ => unreachable!(),
            }
            let cpu = thread_cpu_ns() - c0;
            let wall = w0.elapsed().as_nanos() as u64;
            q1_tsv.push_str(&format!("{round}\t{arm}\t{cpu}\t{wall}\t{chk}\n"));
        }

        // --- Q2/Q3 arms (all 233 Open blocks; CLEAN outer timing, zero per-block /proc opens!) ---
        rng.shuffle(&mut q2_arms);
        for &arm in &q2_arms {
            let t_all_c0 = thread_cpu_ns();
            let t_all_w0 = Instant::now();
            let mut chk = 0usize;

            match arm {
                "Stock" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        kernel.run_stock_open(
                            &b.records,
                            b.injective,
                            b.n as usize,
                            b.orig_ptr,
                            &mut pre,
                        );
                        out.clear();
                        rle::unrle(&pre, &mut out, kernels).unwrap();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "A_direct" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        assert!(kernel.emit_direct_rle1(meta, &cmarks, ext, &mut out));
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "B_anchor_k8" | "B_anchor_k4" | "B_anchor_k1" | "B_anchor_l8" => {
                    let limit = if arm == "B_anchor_l8" { 8 } else { 16 };
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            b.injective && limit == 16,
                            b.n,
                            b.orig_ptr,
                            limit,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        let (maid, _) = match arm {
                            "B_anchor_k1" => {
                                kernel.contract_anchors::<1>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                            "B_anchor_k4" => {
                                kernel.contract_anchors::<4>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                            _ => {
                                kernel.contract_anchors::<8>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                        };
                        assert!(kernel
                            .emit_contracted_direct(meta, maid, &anchor_scratch, ext, &mut out)
                            .is_some());
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "C_anchor_tape" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            false,
                            b.n,
                            b.orig_ptr,
                            8,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        let (maid, _) =
                            kernel.contract_anchors::<8>(meta, &cmarks, 8, &mut anchor_scratch);
                        let tape = kernel
                            .export_island_tape(meta, maid, &mut anchor_scratch, ext)
                            .unwrap();
                        tape.eval_into(&mut out);
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "R_ref_tape_eval" => {
                    let mut ri = 0usize;
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        ref_tapes[ri].eval_into(&mut out);
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                        ri += 1;
                    }
                }
                _ => unreachable!(),
            }

            let tot_cpu = thread_cpu_ns() - t_all_c0;
            let tot_wall = t_all_w0.elapsed().as_nanos() as u64;
            q2_tsv.push_str(&format!("{round}\t{arm}\t{tot_cpu}\t{tot_wall}\t{chk}\n"));
        }
        eprintln!("completed round {round}/{rounds}");
    }

    // --- Separate 3-rep stage-by-stage dissection (using Instant per block, zero /proc opens!) ---
    let mut stage_tsv =
        String::from("rep\tarm\tdiag_ns\topen_ns\tcontract_ns\temit_ns\tcrc_ns\ttotal_ns\n");
    for rep in 1..=3usize {
        for &arm in &[
            "Stock",
            "A_direct",
            "B_anchor_k8",
            "B_anchor_k4",
            "B_anchor_k1",
            "B_anchor_l8",
            "C_anchor_tape",
            "R_ref_tape_eval",
        ] {
            let mut diag_ns = 0u64;
            let mut open_ns = 0u64;
            let mut contract_ns = 0u64;
            let mut emit_ns = 0u64;
            let mut crc_ns = 0u64;
            match arm {
                "Stock" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        kernel.run_stock_open(
                            &b.records,
                            b.injective,
                            b.n as usize,
                            b.orig_ptr,
                            &mut pre,
                        );
                        let t1 = Instant::now();
                        out.clear();
                        rle::unrle(&pre, &mut out, kernels).unwrap();
                        let t2 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t3 = Instant::now();
                        open_ns += (t1 - t0).as_nanos() as u64;
                        emit_ns += (t2 - t1).as_nanos() as u64;
                        crc_ns += (t3 - t2).as_nanos() as u64;
                    }
                }
                "A_direct" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let t1 = Instant::now();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        let t2 = Instant::now();
                        assert!(kernel.emit_direct_rle1(meta, &cmarks, ext, &mut out));
                        let t3 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t4 = Instant::now();
                        diag_ns += (t1 - t0).as_nanos() as u64;
                        open_ns += (t2 - t1).as_nanos() as u64;
                        emit_ns += (t3 - t2).as_nanos() as u64;
                        crc_ns += (t4 - t3).as_nanos() as u64;
                    }
                }
                "B_anchor_k8" | "B_anchor_k4" | "B_anchor_k1" | "B_anchor_l8" => {
                    let limit = if arm == "B_anchor_l8" { 8 } else { 16 };
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let t1 = Instant::now();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            b.injective && limit == 16,
                            b.n,
                            b.orig_ptr,
                            limit,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        let t2 = Instant::now();
                        let (maid, _) = match arm {
                            "B_anchor_k1" => {
                                kernel.contract_anchors::<1>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                            "B_anchor_k4" => {
                                kernel.contract_anchors::<4>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                            _ => {
                                kernel.contract_anchors::<8>(meta, &cmarks, 8, &mut anchor_scratch)
                            }
                        };
                        let t3 = Instant::now();
                        assert!(kernel
                            .emit_contracted_direct(meta, maid, &anchor_scratch, ext, &mut out)
                            .is_some());
                        let t4 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t5 = Instant::now();
                        diag_ns += (t1 - t0).as_nanos() as u64;
                        open_ns += (t2 - t1).as_nanos() as u64;
                        contract_ns += (t3 - t2).as_nanos() as u64;
                        emit_ns += (t4 - t3).as_nanos() as u64;
                        crc_ns += (t5 - t4).as_nanos() as u64;
                    }
                }
                "C_anchor_tape" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let d = diag_scratch
                            .acquire_from_runs(&b.records, &b.counts, b.n, b.orig_ptr, true);
                        let ext = d.exact_extent.unwrap();
                        let t1 = Instant::now();
                        let meta = kernel.construct_pinned(
                            &b.records,
                            false,
                            b.n,
                            b.orig_ptr,
                            8,
                            &d.count_rows,
                            &mut pre,
                            &mut cmarks,
                        );
                        let t2 = Instant::now();
                        let (maid, _) =
                            kernel.contract_anchors::<8>(meta, &cmarks, 8, &mut anchor_scratch);
                        let tape = kernel
                            .export_island_tape(meta, maid, &mut anchor_scratch, ext)
                            .unwrap();
                        let t3 = Instant::now();
                        tape.eval_into(&mut out);
                        let t4 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t5 = Instant::now();
                        diag_ns += (t1 - t0).as_nanos() as u64;
                        open_ns += (t2 - t1).as_nanos() as u64;
                        contract_ns += (t3 - t2).as_nanos() as u64;
                        emit_ns += (t4 - t3).as_nanos() as u64;
                        crc_ns += (t5 - t4).as_nanos() as u64;
                    }
                }
                "R_ref_tape_eval" => {
                    let mut ri = 0usize;
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        ref_tapes[ri].eval_into(&mut out);
                        let t1 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t2 = Instant::now();
                        emit_ns += (t1 - t0).as_nanos() as u64;
                        crc_ns += (t2 - t1).as_nanos() as u64;
                        ri += 1;
                    }
                }
                _ => unreachable!(),
            }
            let tot = diag_ns + open_ns + contract_ns + emit_ns + crc_ns;
            stage_tsv.push_str(&format!(
                "{rep}\t{arm}\t{diag_ns}\t{open_ns}\t{contract_ns}\t{emit_ns}\t{crc_ns}\t{tot}\n"
            ));
        }
    }
    std::fs::write(format!("{out_dir}/stage_dissection.tsv"), stage_tsv).expect("write stages");

    std::fs::write(format!("{out_dir}/q1_rounds.tsv"), q1_tsv).expect("write q1");
    std::fs::write(format!("{out_dir}/q2_rounds.tsv"), q2_tsv).expect("write q2");
    std::fs::write(format!("{out_dir}/ledger_rounds.tsv"), ledger_tsv).expect("write ledger");
    std::fs::write(
        format!("{out_dir}/ref_3053_build.tsv"),
        format!(
            "cpu_ns\twall_ns\ttape_bytes\ttape_ops\ttape_stops\n{ref_acq_cpu_ns}\t{ref_acq_wall_ns}\t{ref_tape_bytes}\t{ref_tape_ops}\t{ref_tape_stops}\n"
        ),
    )
    .expect("write ref");
}

fn run_rescue(blocks: &[PreparedBlock], rounds: usize, out_dir: &str) {
    let kernels = Kernels::detect();
    let mut rng = Rng(2026121299);
    let mut diag_scratch = DiagScratch::default();
    let mut anchor_scratch = AnchorScratch::default();
    let mut kernel = Kernel::default();
    let mut out = Vec::with_capacity(950_000);
    let mut pre = Vec::with_capacity(950_000);
    let mut cmarks = Vec::new();

    // 1. Pre-timing exactness gate across ALL 233 Open blocks + count thick-strip fallbacks!
    let mut fallback_blocks = 0usize;
    let mut checked_open = 0usize;
    for b in blocks {
        if !b.is_open {
            continue;
        }
        checked_open += 1;
        let (meta, ext, fell_back) = kernel.construct_fused_pinned(
            &b.records,
            &b.counts,
            b.injective,
            b.n,
            b.orig_ptr,
            16,
            &mut pre,
            &mut diag_scratch,
            &mut cmarks,
        );
        if fell_back {
            fallback_blocks += 1;
        }
        assert_eq!(
            ext, b.expected_out_len,
            "fused extent mismatch block {}",
            b.idx
        );

        // Verify R1_fused_direct
        assert!(kernel.emit_direct_rle1(meta, &cmarks, ext, &mut out));
        assert_eq!(
            crc::crc32(&out, kernels),
            b.crc,
            "R1_fused_direct CRC block {}",
            b.idx
        );

        // Verify R2_tagged_k8
        let (maid, _) = kernel.contract_anchors_tagged::<8>(meta, &cmarks, 8, &mut anchor_scratch);
        let mut ob = Vec::new();
        assert!(kernel
            .emit_contracted_direct(meta, maid, &anchor_scratch, ext, &mut ob)
            .is_some());
        assert_eq!(ob, out, "R2_tagged_k8 byte mismatch block {}", b.idx);

        // Verify R2_tagged_tape
        let tape = kernel
            .export_island_tape(meta, maid, &mut anchor_scratch, ext)
            .expect("export tape");
        let mut ot = Vec::new();
        tape.eval_into(&mut ot);
        assert_eq!(ot, out, "R2_tagged_tape byte mismatch block {}", b.idx);
    }
    println!(
        "PASS rescue exactness: open_blocks={checked_open} fused_thick_fallbacks={fallback_blocks}/{checked_open}"
    );

    // 2. 7 balanced shuffled rounds comparing Stock vs Rescue 1 & Rescue 2
    let mut rescue_arms = [
        "Stock",
        "R1_fused_direct",
        "R2_tagged_k4",
        "R2_tagged_k8",
        "R2_tagged_k12",
        "R2_tagged_tape",
    ];
    let mut rescue_tsv = String::from("round\tarm\ttotal_cpu_ns\ttotal_wall_ns\tchecksum\n");

    for round in 1..=rounds {
        rng.shuffle(&mut rescue_arms);
        for &arm in &rescue_arms {
            let c0 = thread_cpu_ns();
            let w0 = Instant::now();
            let mut chk = 0usize;
            match arm {
                "Stock" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        kernel.run_stock_open(
                            &b.records,
                            b.injective,
                            b.n as usize,
                            b.orig_ptr,
                            &mut pre,
                        );
                        out.clear();
                        rle::unrle(&pre, &mut out, kernels).unwrap();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "R1_fused_direct" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        assert!(kernel.emit_direct_rle1(meta, &cmarks, ext, &mut out));
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "R2_tagged_k4" | "R2_tagged_k8" | "R2_tagged_k12" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        let (maid, _) = match arm {
                            "R2_tagged_k4" => kernel.contract_anchors_tagged::<4>(
                                meta,
                                &cmarks,
                                8,
                                &mut anchor_scratch,
                            ),
                            "R2_tagged_k12" => kernel.contract_anchors_tagged::<12>(
                                meta,
                                &cmarks,
                                8,
                                &mut anchor_scratch,
                            ),
                            _ => kernel.contract_anchors_tagged::<8>(
                                meta,
                                &cmarks,
                                8,
                                &mut anchor_scratch,
                            ),
                        };
                        assert!(kernel
                            .emit_contracted_direct(meta, maid, &anchor_scratch, ext, &mut out)
                            .is_some());
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                "R2_tagged_tape" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        let (maid, _) = kernel.contract_anchors_tagged::<8>(
                            meta,
                            &cmarks,
                            8,
                            &mut anchor_scratch,
                        );
                        let tape = kernel
                            .export_island_tape(meta, maid, &mut anchor_scratch, ext)
                            .unwrap();
                        tape.eval_into(&mut out);
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        chk += out.len();
                    }
                }
                _ => unreachable!(),
            }
            let cpu = thread_cpu_ns() - c0;
            let wall = w0.elapsed().as_nanos() as u64;
            rescue_tsv.push_str(&format!("{round}\t{arm}\t{cpu}\t{wall}\t{chk}\n"));
        }
        eprintln!("rescue round {round}/{rounds}");
    }

    // 3. 3-rep stage dissection for Rescue arms vs Stock (wall ns, Instant per block)
    let mut stage_tsv =
        String::from("rep\tarm\tfused_open_ns\tcontract_ns\temit_ns\tcrc_ns\ttotal_ns\n");
    for rep in 1..=3usize {
        for &arm in &["Stock", "R1_fused_direct", "R2_tagged_k8", "R2_tagged_tape"] {
            let mut open_ns = 0u64;
            let mut contract_ns = 0u64;
            let mut emit_ns = 0u64;
            let mut crc_ns = 0u64;
            match arm {
                "Stock" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        kernel.run_stock_open(
                            &b.records,
                            b.injective,
                            b.n as usize,
                            b.orig_ptr,
                            &mut pre,
                        );
                        let t1 = Instant::now();
                        out.clear();
                        rle::unrle(&pre, &mut out, kernels).unwrap();
                        let t2 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t3 = Instant::now();
                        open_ns += (t1 - t0).as_nanos() as u64;
                        emit_ns += (t2 - t1).as_nanos() as u64;
                        crc_ns += (t3 - t2).as_nanos() as u64;
                    }
                }
                "R1_fused_direct" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        let t1 = Instant::now();
                        assert!(kernel.emit_direct_rle1(meta, &cmarks, ext, &mut out));
                        let t2 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t3 = Instant::now();
                        open_ns += (t1 - t0).as_nanos() as u64;
                        emit_ns += (t2 - t1).as_nanos() as u64;
                        crc_ns += (t3 - t2).as_nanos() as u64;
                    }
                }
                "R2_tagged_k8" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        let t1 = Instant::now();
                        let (maid, _) = kernel.contract_anchors_tagged::<8>(
                            meta,
                            &cmarks,
                            8,
                            &mut anchor_scratch,
                        );
                        let t2 = Instant::now();
                        assert!(kernel
                            .emit_contracted_direct(meta, maid, &anchor_scratch, ext, &mut out)
                            .is_some());
                        let t3 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t4 = Instant::now();
                        open_ns += (t1 - t0).as_nanos() as u64;
                        contract_ns += (t2 - t1).as_nanos() as u64;
                        emit_ns += (t3 - t2).as_nanos() as u64;
                        crc_ns += (t4 - t3).as_nanos() as u64;
                    }
                }
                "R2_tagged_tape" => {
                    for b in blocks {
                        if !b.is_open {
                            continue;
                        }
                        let t0 = Instant::now();
                        let (meta, ext, _) = kernel.construct_fused_pinned(
                            &b.records,
                            &b.counts,
                            b.injective,
                            b.n,
                            b.orig_ptr,
                            16,
                            &mut pre,
                            &mut diag_scratch,
                            &mut cmarks,
                        );
                        let t1 = Instant::now();
                        let (maid, _) = kernel.contract_anchors_tagged::<8>(
                            meta,
                            &cmarks,
                            8,
                            &mut anchor_scratch,
                        );
                        let tape = kernel
                            .export_island_tape(meta, maid, &mut anchor_scratch, ext)
                            .unwrap();
                        let t2 = Instant::now();
                        tape.eval_into(&mut out);
                        let t3 = Instant::now();
                        assert_eq!(crc::crc32(&out, kernels), b.crc);
                        let t4 = Instant::now();
                        open_ns += (t1 - t0).as_nanos() as u64;
                        contract_ns += (t2 - t1).as_nanos() as u64;
                        emit_ns += (t3 - t2).as_nanos() as u64;
                        crc_ns += (t4 - t3).as_nanos() as u64;
                    }
                }
                _ => unreachable!(),
            }
            let tot = open_ns + contract_ns + emit_ns + crc_ns;
            stage_tsv.push_str(&format!(
                "{rep}\t{arm}\t{open_ns}\t{contract_ns}\t{emit_ns}\t{crc_ns}\t{tot}\n"
            ));
        }
    }
    std::fs::write(format!("{out_dir}/rescue_rounds.tsv"), rescue_tsv).expect("write rescue");
    std::fs::write(format!("{out_dir}/rescue_stages.tsv"), stage_tsv).expect("write rescue stages");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: driver <wikidata.bz2> <out_dir> [--census | --bench <rounds> | --rescue <rounds>]");
        std::process::exit(2);
    }
    let bz2_path = &args[1];
    let out_dir = &args[2];
    let mode = &args[3];
    std::fs::create_dir_all(out_dir).expect("mkdir out_dir");

    let data = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let kernels = Kernels::detect();
    let (blocks, raw_syms) = prepare_corpus(&data, kernels);
    assert_eq!(blocks.len(), 431);

    match mode.as_str() {
        "--census" => run_census(&blocks, out_dir),
        "--bench" => {
            let rounds = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(7);
            run_bench(&data, &blocks, &raw_syms, rounds, out_dir);
        }
        "--rescue" => {
            let rounds = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(7);
            run_rescue(&blocks, rounds, out_dir);
        }
        _ => {
            eprintln!("unknown mode: {mode}");
            std::process::exit(2);
        }
    }
}
