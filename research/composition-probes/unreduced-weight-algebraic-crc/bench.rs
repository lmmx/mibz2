//! Comprehensive exactness & paid-cost benchmark harness for collective algebraic
//! CRC-32/BZIP2 verification on actual decoder-derived Wikidata pieces (PR #3103,
//! PR #3102, and Persistent III untrimmed weighted vertices).

mod algebra;

#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
#[path = "../deferred-placement/fold.rs"]
mod fold;
#[path = "../island-loans-i9/lap.rs"]
mod lap;
#[path = "../deferred-placement/layout.rs"]
mod layout;
#[path = "../deferred-placement/price.rs"]
mod price;
#[path = "../deferred-placement/priority.rs"]
mod priority;
#[path = "../island-loans-i9/tape.rs"]
mod tape;

use algebra::{simd, RawEdit};
use fold::Fold;
use mibz2::{block::Symbols, crc, Kernels};
use std::hint::black_box;
use std::time::Instant;

/// Expand a raw BWT block via bzip2 RLE1 (4 identical bytes followed by count byte).
fn expand_rle1(raw: &[u8]) -> (Vec<u8>, Vec<(usize, u8, u8)>) {
    let mut out = Vec::with_capacity(raw.len() + raw.len() / 16);
    let mut edits = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        if i + 4 < raw.len()
            && raw[i] == raw[i + 1]
            && raw[i] == raw[i + 2]
            && raw[i] == raw[i + 3]
        {
            let a = raw[i];
            let c = raw[i + 4];
            out.extend_from_slice(&[a, a, a, a]);
            out.resize(out.len() + c as usize, a);
            edits.push((i + 4, a, c));
            i += 5;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    (out, edits)
}

/// Workload A block: PR #3103 Priority-N trimmed expanded pieces stored in physical row order.
struct PriorityBlock {
    crc: u32,
    total_len: usize,
    /// Contiguous logical buffer (for oracle `A0` only).
    logical_full: Vec<u8>,
    /// Physical row-ordered buffer with 64-byte slack at end.
    phys: Vec<u8>,
    /// `phys_offs[p]..phys_offs[p+1]` is physical piece `p`.
    phys_offs: Vec<u32>,
    /// Logical traversal order: `order[log_i] = phys_id`.
    order: Vec<u32>,
}

/// Workload B block: Persistent III untrimmed Priority-N raw pieces + sparse weighted count vertices.
struct RawUntrimmedBlock {
    crc: u32,
    total_exp_len: usize,
    raw_phys: Vec<u8>,
    raw_offs: Vec<u32>,
    piece_exp_lens: Vec<u32>,
    edit_ranges: Vec<u32>,
    edits: Vec<RawEdit>,
    order: Vec<u32>,
}

/// Workload C block: PR #3102 dual-order deferred-placement pieces stored in row order.
struct DualOrderBlock {
    crc: u32,
    total_len: usize,
    phys: Vec<u8>,
    phys_offs: Vec<u32>,
    order: [Vec<u32>; 2],
}

/// Reconstruct exact Priority-N link states (same selector mask as `priority.rs`) to build
/// untrimmed raw pieces with Persistent III weighted vertices (including byte-0 count edits).
fn build_untrimmed_block(
    b: &Symbols,
    active: &[bool],
    raw: &[u8],
    edits_global: &[(usize, u8, u8)],
    total_exp_len: usize,
) -> (RawUntrimmedBlock, usize, usize, usize, usize) {
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    let n = l.len();
    assert_eq!(n, raw.len());
    let mut selected = Vec::with_capacity(n);
    let mut factor = 1usize;
    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
        selected.resize(selected.len() + width, active[j / 50]);
        factor = if s < 2 { factor * 2 } else { 1 };
    }
    let mut head = 0u32;
    for c in &mut counts {
        let prev = *c;
        *c = head;
        head += prev;
    }
    let mut psi = vec![0u32; n];
    for (i, &a) in l.iter().enumerate() {
        let v = &mut counts[a as usize];
        psi[*v as usize] = i as u32;
        *v += 1;
    }
    let mut x = b.orig_ptr as usize;
    let mut rows = Vec::with_capacity(n);
    let mut bought = Vec::with_capacity(n);
    for i in 0..n {
        rows.push(x as u32);
        bought.push(i != 0 && selected[x]);
        x = psi[x] as usize;
    }

    // Untrimmed spans: keep every run of bought links with length >= 32 (NO trimming at edits!).
    let mut entries: Vec<(usize, usize, Option<u32>)> = Vec::new();
    let (mut start, mut unpaid) = (0usize, 0usize);
    let mut early_raw_mass = 0usize;
    for stop in 1..=n {
        if stop < n && bought[stop] {
            continue;
        }
        if stop - start >= 32 {
            early_raw_mass += stop - start;
            if start > unpaid {
                entries.push((unpaid, start, None));
            }
            entries.push((start, stop, Some(rows[start])));
            unpaid = stop;
        }
        start = stop;
    }
    if unpaid < n {
        entries.push((unpaid, n, None));
    }

    // Physical row order (matching Storage::Row)
    let k = entries.len();
    let mut ids: Vec<usize> = (0..k).collect();
    ids.sort_by_key(|&i| entries[i].2.unwrap_or(u32::MAX));
    let mut order = vec![0u32; k];
    let mut raw_phys = Vec::with_capacity(n + 64);
    let mut raw_offs = Vec::with_capacity(k + 1);
    raw_offs.push(0u32);
    let mut piece_exp_lens = Vec::with_capacity(k);
    let mut edit_ranges = Vec::with_capacity(k + 1);
    edit_ranges.push(0u32);
    let mut edits = Vec::new();

    let mut byte0_edits = 0usize;
    let mut c0_edits = 0usize;
    let mut c1_edits = 0usize;

    for (phys_id, log_id) in ids.into_iter().enumerate() {
        order[log_id] = phys_id as u32;
        let (s0, s1, _) = entries[log_id];
        raw_phys.extend_from_slice(&raw[s0..s1]);
        raw_offs.push(raw_phys.len() as u32);

        // Locate edits inside [s0, s1) via binary search
        let e_start = edits_global.partition_point(|&(pos, _, _)| pos < s0);
        let mut exp_len = (s1 - s0) as isize;
        let mut idx = e_start;
        while idx < edits_global.len() && edits_global[idx].0 < s1 {
            let (epos, prev_byte, count) = edits_global[idx];
            let rel = (epos - s0) as u32;
            if rel == 0 {
                byte0_edits += 1;
            }
            if count == 0 {
                c0_edits += 1;
            } else if count == 1 {
                c1_edits += 1;
            }
            edits.push(RawEdit {
                pos_in_piece: rel,
                byte: prev_byte,
                count,
            });
            exp_len += count as isize - 1;
            idx += 1;
        }
        piece_exp_lens.push(exp_len as u32);
        edit_ranges.push(edits.len() as u32);
    }
    raw_phys.resize(n + 64, 0);
    assert_eq!(
        piece_exp_lens.iter().map(|&v| v as usize).sum::<usize>(),
        total_exp_len
    );
    (
        RawUntrimmedBlock {
            crc: b.crc,
            total_exp_len,
            raw_phys,
            raw_offs,
            piece_exp_lens,
            edit_ranges,
            edits,
            order,
        },
        early_raw_mass,
        byte0_edits,
        c0_edits,
        c1_edits,
    )
}

/// Evict L3 cache cleanly by streaming through a 64 MiB buffer.
fn flush_llc(buf: &mut [u8]) {
    let mut s = 0u64;
    for chunk in buf.chunks_exact_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        s = s.wrapping_add(chunk[0] as u64);
    }
    black_box(s);
}

#[derive(Clone, Debug)]
struct Stats {
    name: &'static str,
    samples_ms: Vec<f64>,
}

impl Stats {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            samples_ms: Vec::new(),
        }
    }
    fn median(&self) -> f64 {
        let mut s = self.samples_ms.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    }
    fn iqr(&self) -> f64 {
        let mut s = self.samples_ms.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let q1 = s[s.len() / 4];
        let q3 = s[(3 * s.len()) / 4];
        q3 - q1
    }
    fn min(&self) -> f64 {
        self.samples_ms
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min)
    }
    fn max(&self) -> f64 {
        self.samples_ms
            .iter()
            .copied()
            .fold(0.0f64, f64::max)
    }
}

fn print_table(title: &str, total_bytes: usize, baseline_idx: usize, stats: &[Stats]) {
    let base_med = stats[baseline_idx].median();
    println!("\n=== {title} ({total_bytes} B) ===");
    println!(
        "{:<34} {:>9} {:>8} {:>9} {:>9} {:>9} {:>8}",
        "Arm", "Med(ms)", "IQR(ms)", "Min(ms)", "Max(ms)", "GB/s", "vs Base"
    );
    println!("{}", "-".repeat(92));
    for st in stats {
        let med = st.median();
        let gbs = (total_bytes as f64) / (med * 1e6);
        let ratio = base_med / med;
        println!(
            "{:<34} {:>9.3} {:>8.3} {:>9.3} {:>9.3} {:>9.3} {:>7.2}x",
            st.name,
            med,
            st.iqr(),
            st.min(),
            st.max(),
            gbs,
            ratio
        );
    }
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    assert!(
        simd::supported(),
        "x86_64 pclmulqdq + sse4.1 + ssse3 required for SIMD benchmark"
    );
    let data = std::fs::read(&corpus_path).expect("failed to read wikidata.bz2");
    let kernels = Kernels::detect();
    assert!(kernels.clmul(), "mibz2 Kernels::detect() must enable clmul");

    println!("Building actual decoder-derived pieces from {corpus_path}...");
    let t_build = Instant::now();

    let mut prio_blocks: Vec<PriorityBlock> = Vec::with_capacity(431);
    let mut raw_blocks: Vec<RawUntrimmedBlock> = Vec::with_capacity(431);
    let mut dual_blocks: Vec<DualOrderBlock> = Vec::with_capacity(431);

    let choices = layout::selections();
    let mut totals = priority::Totals::default();
    let mut total_expanded = 0usize;
    let mut total_raw = 0usize;
    let mut total_table_lookups = 0usize;
    let mut total_whole_lookups = 0usize;
    let mut max_block_exp = 0usize;
    let mut untrimmed_early_raw = 0usize;
    let mut untrimmed_pieces = 0usize;
    let mut total_edits = 0usize;
    let mut total_byte0_edits = 0usize;
    let mut total_c0_edits = 0usize;
    let mut total_c1_edits = 0usize;
    let mut pieces_with_edits = 0usize;
    let mut prio_len_hist = [0usize; 6]; // <=16, 17..32, 33..48, 49..64, 65..127, >=128
    let mut block_id = 0usize;

    priority::scan(
        &data,
        |b, active| {
            let l = lap::Lap::new(b);
            let (exp_full, edits_global) = expand_rle1(&l.bytes);
            assert_eq!(crc::crc32(&exp_full, kernels), b.crc);
            total_raw += l.bytes.len();
            total_expanded += exp_full.len();
            max_block_exp = max_block_exp.max(exp_full.len());

            // 1. Workload A: PR #3103 Priority-N trimmed pieces in row order
            let part = priority::Partition::select(b, active, &l.bytes, &mut totals);
            let row_layout = part.layout(priority::Storage::Row);
            let k = row_layout.spans.len();
            let mut phys = Vec::with_capacity(exp_full.len() + 64);
            let mut phys_offs = Vec::with_capacity(k + 1);
            phys_offs.push(0u32);
            // Map raw span -> expanded slice by expanding each raw piece (trimmed pieces never split an RLE1 edit!)
            for span in &row_layout.spans {
                let (exp_piece, _) = expand_rle1(&l.bytes[span.clone()]);
                let plen = exp_piece.len();
                if plen <= 16 {
                    prio_len_hist[0] += 1;
                } else if plen <= 32 {
                    prio_len_hist[1] += 1;
                } else if plen <= 48 {
                    prio_len_hist[2] += 1;
                } else if plen <= 64 {
                    prio_len_hist[3] += 1;
                } else if plen < 128 {
                    prio_len_hist[4] += 1;
                } else {
                    prio_len_hist[5] += 1;
                }
                total_table_lookups += price::table(plen);
                phys.extend_from_slice(&exp_piece);
                phys_offs.push(phys.len() as u32);
            }
            total_whole_lookups += price::table(exp_full.len());
            assert_eq!(phys.len(), exp_full.len());
            phys.resize(exp_full.len() + 64, 0);
            let order: Vec<u32> = row_layout.order[0].iter().map(|&x| x as u32).collect();
            prio_blocks.push(PriorityBlock {
                crc: b.crc,
                total_len: exp_full.len(),
                logical_full: exp_full,
                phys,
                phys_offs,
                order,
            });

            // 2. Workload B: Persistent III untrimmed Priority-N raw pieces + weighted count vertices
            let (rb, early_mass, b0, c0, c1) =
                build_untrimmed_block(b, active, &l.bytes, &edits_global, prio_blocks.last().unwrap().total_len);
            untrimmed_early_raw += early_mass;
            untrimmed_pieces += rb.order.len();
            total_edits += rb.edits.len();
            total_byte0_edits += b0;
            total_c0_edits += c0;
            total_c1_edits += c1;
            for p in 0..rb.order.len() {
                if rb.edit_ranges[p] < rb.edit_ranges[p + 1] {
                    pieces_with_edits += 1;
                }
            }
            raw_blocks.push(rb);

            // 3. Workload C: PR #3102 dual-order deferred-placement pieces in row order
            let (dlap, dpart) = layout::Pieces::from(b, &choices[block_id]);
            let dspell = dpart.spelling(&dlap, b.crc);
            let mut dout = Vec::new();
            let mut doffs = Vec::new();
            dspell.render(&mut dout, &mut doffs);
            let dlen = dout.len();
            assert_eq!(dlen, prio_blocks.last().unwrap().total_len);
            dout.resize(dlen + 64, 0);
            dual_blocks.push(DualOrderBlock {
                crc: b.crc,
                total_len: dlen,
                phys: dout,
                phys_offs: doffs.into_iter().map(|x| x as u32).collect(),
                order: [
                    dpart.order[0].iter().map(|&x| x as u32).collect(),
                    dpart.order[1].iter().map(|&x| x as u32).collect(),
                ],
            });

            block_id += 1;
        },
        |_| {},
    );

    // Exact PR #3103 census verification!
    assert_eq!(block_id, 431);
    assert_eq!(total_expanded, 209_700_196);
    assert_eq!(totals.pieces, 3_992_660);
    assert_eq!(total_table_lookups, 191_735_268);
    assert_eq!(total_whole_lookups, 28_004);
    assert_eq!(untrimmed_early_raw, 125_153_425);
    println!(
        "Built 431 blocks in {:.2}s | raw={} B | expanded={} B | max_block={} B",
        t_build.elapsed().as_secs_f64(),
        total_raw,
        total_expanded,
        max_block_exp
    );
    println!(
        "Workload A (PR #3103): pieces={} | table_lookups={} vs whole={} | len_hist [<=16,17..32,33..48,49..64,65..127,>=128]={:?}",
        totals.pieces, total_table_lookups, total_whole_lookups, prio_len_hist
    );
    println!(
        "Workload B (Persistent III untrimmed): pieces={} | early_raw={} | total_edits={} | pieces_with_edits={} ({:.3}%) | byte0_edits={} | c0_del={} | c1_neutral={}",
        untrimmed_pieces,
        untrimmed_early_raw,
        total_edits,
        pieces_with_edits,
        100.0 * pieces_with_edits as f64 / untrimmed_pieces as f64,
        total_byte0_edits,
        total_c0_edits,
        total_c1_edits
    );
    let dual_total_pieces: usize = dual_blocks.iter().map(|b| b.order[0].len()).sum();
    let dual_changed_pieces: usize = dual_blocks
        .iter()
        .filter(|b| b.order[0].len() > 1)
        .map(|b| b.order[0].len())
        .sum();
    println!(
        "Workload C (PR #3102): total_pieces={} | changed_blocks_pieces={} (expected 12068)",
        dual_total_pieces, dual_changed_pieces
    );
    assert_eq!(dual_changed_pieces, 12_068);

    // =========================================================================
    // FULL EXACTNESS VERIFICATION ACROSS ALL 431 BLOCKS & ALL MECHANISMS
    // =========================================================================
    println!("\nVerifying 100% bit-exact CRC-32/BZIP2 and Fold parity across all 431 blocks...");
    let mut suf_buf = Vec::with_capacity(32_768);
    let mut dst_buf = vec![0u8; max_block_exp + 64];
    let mut dig_buf = Vec::with_capacity(32_768);
    let mut dual_folds = [0u64; 2];

    for (bi, ((pb, rb), db)) in prio_blocks
        .iter()
        .zip(&raw_blocks)
        .zip(&dual_blocks)
        .enumerate()
    {
        // Workload A: all verification + delivery arms
        let c_whole = crc::crc32(&pb.logical_full, kernels);
        assert_eq!(c_whole, pb.crc, "A0 block {bi}");

        let mut st = !0u32;
        for &id in &pb.order {
            let p = id as usize;
            st = crc::update_with(st, &pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize], kernels);
        }
        assert_eq!(!st, pb.crc, "A1 block {bi}");

        assert_eq!(
            algebra::wpip_verify_physical_safe(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, &mut suf_buf),
            pb.crc,
            "A5 safe block {bi}"
        );
        unsafe {
            assert_eq!(
                simd::wpip_verify_logical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len),
                pb.crc,
                "A2 logical block {bi}"
            );
            assert_eq!(
                simd::wpip_verify_physical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, &mut suf_buf),
                pb.crc,
                "A3 phys block {bi}"
            );
            assert_eq!(
                simd::wpip_verify_physical_branchless(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, &mut suf_buf),
                pb.crc,
                "A4b branchless block {bi}"
            );
            assert_eq!(
                simd::wpip_verify_physical_2x(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, &mut suf_buf),
                pb.crc,
                "A4 phys2x block {bi}"
            );
            let dst = &mut dst_buf[..pb.total_len];
            let c_tiled = simd::tiled_gather_clmul(&pb.phys, &pb.phys_offs, &pb.order, dst, 8192);
            assert_eq!(c_tiled, pb.crc, "C4 tiled crc block {bi}");
            assert_eq!(dst, pb.logical_full.as_slice(), "C4 tiled bytes block {bi}");

            let mut f_ref = Fold::default();
            for &id in &pb.order {
                let p = id as usize;
                f_ref.feed(&pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize]);
            }
            let want_fold = f_ref.finish();
            let (scrc, sfold) = simd::stack_tiled_clmul_fold(&pb.phys, &pb.phys_offs, &pb.order);
            assert_eq!(scrc, pb.crc, "D3 stack crc block {bi}");
            assert_eq!(sfold, want_fold, "D3 stack fold block {bi}");

            // Workload B: raw pre-expansion untrimmed weighted vertices!
            assert_eq!(
                algebra::raw_edit_verify_physical_safe(
                    &rb.raw_phys,
                    &rb.raw_offs,
                    &rb.piece_exp_lens,
                    &rb.edit_ranges,
                    &rb.edits,
                    &rb.order,
                    rb.total_exp_len,
                    &mut suf_buf,
                ),
                rb.crc,
                "B2 safe block {bi}"
            );
            assert_eq!(
                simd::raw_edit_wpip_verify_physical(
                    &rb.raw_phys,
                    &rb.raw_offs,
                    &rb.piece_exp_lens,
                    &rb.edit_ranges,
                    &rb.edits,
                    &rb.order,
                    rb.total_exp_len,
                    &mut suf_buf,
                ),
                rb.crc,
                "B2 simd block {bi}"
            );

            // Workload C: dual-order pre-placement re-verification
            simd::compute_piece_digests_clmul(&db.phys, &db.phys_offs, db.total_len, &mut dig_buf);
            for side in 0..2 {
                assert_eq!(
                    simd::wpip_verify_physical(
                        &db.phys,
                        &db.phys_offs,
                        &db.order[side],
                        db.total_len,
                        &mut suf_buf
                    ),
                    db.crc,
                    "E2 block {bi} side {side}"
                );
                assert_eq!(
                    simd::reverify_from_digests(
                        &dig_buf,
                        &db.phys_offs,
                        &db.order[side],
                        db.total_len
                    ),
                    db.crc,
                    "E3 block {bi} side {side}"
                );
                let (dcrc, dfold) =
                    simd::stack_tiled_clmul_fold(&db.phys, &db.phys_offs, &db.order[side]);
                assert_eq!(dcrc, db.crc, "Dual stack crc block {bi} side {side}");
                dual_folds[side] = dual_folds[side].wrapping_add(dfold);
            }
        }
    }
    assert_eq!(dual_folds[0].wrapping_mul(4), 2_207_528_678_264_994_632);
    println!("ALL 431/431 BLOCKS BIT-EXACT across Workloads A, B, C (PR #3102 fold[0]*4 = {} exact)!", dual_folds[0].wrapping_mul(4));

    // =========================================================================
    // INTERLEAVED BENCHMARKS (WARM N=7 + L3-COLD N=5)
    // =========================================================================
    let warm_rounds = 7usize;
    let cold_rounds = 5usize;
    let mut llc_flush = vec![0u8; 64 * 1024 * 1024];

    // --- Suite 1: Workload A Standalone Verification (3,992,660 Priority-N pieces) ---
    let mut s1_warm = vec![
        Stats::new("A0_whole_oracle"),
        Stats::new("A1_frag_baseline_update_with"),
        Stats::new("A2_wpip_logical_rev"),
        Stats::new("A3_wpip_physical"),
        Stats::new("A4_wpip_physical_branchless"),
        Stats::new("A5_wpip_physical_2x"),
        Stats::new("A6_wpip_phys_suffix_pass_only"),
        Stats::new("A7_wpip_physical_safe_scalar"),
    ];
    let mut s1_cold = s1_warm.clone();

    let run_s1_arm = |arm: usize, suf_buf: &mut Vec<u32>| -> u32 {
        let mut xor_crc = 0u32;
        match arm {
            0 => {
                for pb in &prio_blocks {
                    xor_crc ^= crc::crc32(&pb.logical_full, kernels);
                }
            }
            1 => {
                for pb in &prio_blocks {
                    let mut st = !0u32;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        st = crc::update_with(st, &pb.phys[a..b], kernels);
                    }
                    xor_crc ^= !st;
                }
            }
            2 => unsafe {
                for pb in &prio_blocks {
                    xor_crc ^= simd::wpip_verify_logical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len);
                }
            },
            3 => unsafe {
                for pb in &prio_blocks {
                    xor_crc ^= simd::wpip_verify_physical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, suf_buf);
                }
            },
            4 => unsafe {
                for pb in &prio_blocks {
                    xor_crc ^= simd::wpip_verify_physical_branchless(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, suf_buf);
                }
            },
            5 => unsafe {
                for pb in &prio_blocks {
                    xor_crc ^= simd::wpip_verify_physical_2x(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, suf_buf);
                }
            },
            6 => {
                for pb in &prio_blocks {
                    let k = pb.order.len();
                    suf_buf.resize(k, 0);
                    let mut s = 0u32;
                    for &id in pb.order.iter().rev() {
                        let p = id as usize;
                        unsafe {
                            *suf_buf.get_unchecked_mut(p) = s;
                            s += *pb.phys_offs.get_unchecked(p + 1) - *pb.phys_offs.get_unchecked(p);
                        }
                    }
                    xor_crc ^= s;
                }
            }
            7 => {
                for pb in &prio_blocks {
                    xor_crc ^= algebra::wpip_verify_physical_safe(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len, suf_buf);
                }
            }
            _ => unreachable!(),
        }
        black_box(xor_crc)
    };

    // Warmup
    for arm in 0..s1_warm.len() {
        black_box(run_s1_arm(arm, &mut suf_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..s1_warm.len() {
            let t0 = Instant::now();
            black_box(run_s1_arm(arm, &mut suf_buf));
            s1_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..s1_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_s1_arm(arm, &mut suf_buf));
            s1_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table("Suite 1 WARM — Standalone Verification (Workload A: 3.99M Priority-N pieces)", total_expanded, 1, &s1_warm);
    print_table("Suite 1 L3-COLD — Standalone Verification (Workload A: 3.99M Priority-N pieces)", total_expanded, 1, &s1_cold);

    // --- Suite 2: Workload B Pre-Expansion Verification (Persistent III untrimmed raw pieces + edits) ---
    let mut s2_warm = vec![
        Stats::new("B0_whole_expanded_oracle"),
        Stats::new("B1_frag_baseline_trimmed"),
        Stats::new("B2_raw_edit_wpip_physical"),
        Stats::new("B3_raw_edit_safe_scalar"),
    ];
    let mut s2_cold = s2_warm.clone();

    let run_s2_arm = |arm: usize, suf_buf: &mut Vec<u32>| -> u32 {
        let mut xor_crc = 0u32;
        match arm {
            0 => {
                for pb in &prio_blocks {
                    xor_crc ^= crc::crc32(&pb.logical_full, kernels);
                }
            }
            1 => {
                for pb in &prio_blocks {
                    let mut st = !0u32;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        st = crc::update_with(st, &pb.phys[a..b], kernels);
                    }
                    xor_crc ^= !st;
                }
            }
            2 => unsafe {
                for rb in &raw_blocks {
                    xor_crc ^= simd::raw_edit_wpip_verify_physical(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        &rb.piece_exp_lens,
                        &rb.edit_ranges,
                        &rb.edits,
                        &rb.order,
                        rb.total_exp_len,
                        suf_buf,
                    );
                }
            },
            3 => {
                for rb in &raw_blocks {
                    xor_crc ^= algebra::raw_edit_verify_physical_safe(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        &rb.piece_exp_lens,
                        &rb.edit_ranges,
                        &rb.edits,
                        &rb.order,
                        rb.total_exp_len,
                        suf_buf,
                    );
                }
            }
            _ => unreachable!(),
        }
        black_box(xor_crc)
    };
    for arm in 0..s2_warm.len() {
        black_box(run_s2_arm(arm, &mut suf_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..s2_warm.len() {
            let t0 = Instant::now();
            black_box(run_s2_arm(arm, &mut suf_buf));
            s2_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..s2_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_s2_arm(arm, &mut suf_buf));
            s2_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table("Suite 2 WARM — Pre-Expansion Raw+Edit Verification (Workload B: Persistent III untrimmed)", total_expanded, 1, &s2_warm);
    print_table("Suite 2 L3-COLD — Pre-Expansion Raw+Edit Verification (Workload B: Persistent III untrimmed)", total_expanded, 1, &s2_cold);

    // --- Suite 3: Contiguous Output Delivery (dst[0..N] + exact CRC on Workload A) ---
    let mut s3_warm = vec![
        Stats::new("C0_gather_only_no_crc"),
        Stats::new("C1_gather_then_whole_crc"),
        Stats::new("C2_gather_fused_frag_crc"),
        Stats::new("C3_phys_wpip_then_gather"),
        Stats::new("C4a_tiled_gather_clmul_4KiB"),
        Stats::new("C4b_tiled_gather_clmul_8KiB"),
        Stats::new("C4c_tiled_gather_clmul_16KiB"),
    ];
    let mut s3_cold = s3_warm.clone();

    let run_s3_arm = |arm: usize, suf_buf: &mut Vec<u32>, dst_buf: &mut [u8]| -> u32 {
        let mut xor_crc = 0u32;
        match arm {
            0 => {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    let mut pos = 0;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        let len = b - a;
                        dst[pos..pos + len].copy_from_slice(&pb.phys[a..b]);
                        pos += len;
                    }
                    xor_crc ^= dst[pos - 1] as u32;
                }
            }
            1 => {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    let mut pos = 0;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        let len = b - a;
                        dst[pos..pos + len].copy_from_slice(&pb.phys[a..b]);
                        pos += len;
                    }
                    xor_crc ^= crc::crc32(dst, kernels);
                }
            }
            2 => {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    let mut pos = 0;
                    let mut st = !0u32;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        let len = b - a;
                        let slice = &pb.phys[a..b];
                        dst[pos..pos + len].copy_from_slice(slice);
                        st = crc::update_with(st, slice, kernels);
                        pos += len;
                    }
                    xor_crc ^= !st;
                }
            }
            3 => unsafe {
                for pb in &prio_blocks {
                    let c = simd::wpip_verify_physical_branchless(
                        &pb.phys,
                        &pb.phys_offs,
                        &pb.order,
                        pb.total_len,
                        suf_buf,
                    );
                    let dst = &mut dst_buf[..pb.total_len];
                    let mut pos = 0;
                    for &id in &pb.order {
                        let p = id as usize;
                        let a = pb.phys_offs[p] as usize;
                        let b = pb.phys_offs[p + 1] as usize;
                        let len = b - a;
                        dst[pos..pos + len].copy_from_slice(&pb.phys[a..b]);
                        pos += len;
                    }
                    xor_crc ^= c ^ (dst[pos - 1] as u32);
                }
            },
            4 => unsafe {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    xor_crc ^= simd::tiled_gather_clmul(&pb.phys, &pb.phys_offs, &pb.order, dst, 4096);
                }
            },
            5 => unsafe {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    xor_crc ^= simd::tiled_gather_clmul(&pb.phys, &pb.phys_offs, &pb.order, dst, 8192);
                }
            },
            6 => unsafe {
                for pb in &prio_blocks {
                    let dst = &mut dst_buf[..pb.total_len];
                    xor_crc ^= simd::tiled_gather_clmul(&pb.phys, &pb.phys_offs, &pb.order, dst, 16384);
                }
            },
            _ => unreachable!(),
        }
        black_box(xor_crc)
    };
    for arm in 0..s3_warm.len() {
        black_box(run_s3_arm(arm, &mut suf_buf, &mut dst_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..s3_warm.len() {
            let t0 = Instant::now();
            black_box(run_s3_arm(arm, &mut suf_buf, &mut dst_buf));
            s3_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..s3_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_s3_arm(arm, &mut suf_buf, &mut dst_buf));
            s3_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table("Suite 3 WARM — Contiguous Delivery + CRC (Workload A: 3.99M pieces)", total_expanded, 2, &s3_warm);
    print_table("Suite 3 L3-COLD — Contiguous Delivery + CRC (Workload A: 3.99M pieces)", total_expanded, 2, &s3_cold);

    // --- Suite 4: Streaming Fold Delivery (PR #3102 Fold + CRC, no full contiguous copy) ---
    let mut s4_warm = vec![
        Stats::new("D0_fold_only_logical"),
        Stats::new("D1_frag_crc_and_fold"),
        Stats::new("D2_phys_wpip_and_fold"),
        Stats::new("D3_stack_tiled_clmul_fold_4K"),
    ];
    let mut s4_cold = s4_warm.clone();

    let run_s4_arm = |arm: usize, suf_buf: &mut Vec<u32>| -> u64 {
        let mut acc = 0u64;
        match arm {
            0 => {
                for pb in &prio_blocks {
                    let mut f = Fold::default();
                    for &id in &pb.order {
                        let p = id as usize;
                        f.feed(&pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize]);
                    }
                    acc = acc.wrapping_add(f.finish());
                }
            }
            1 => {
                for pb in &prio_blocks {
                    let mut st = !0u32;
                    let mut f = Fold::default();
                    for &id in &pb.order {
                        let p = id as usize;
                        let s = &pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize];
                        st = crc::update_with(st, s, kernels);
                        f.feed(s);
                    }
                    acc = acc.wrapping_add(f.finish() ^ (!st as u64));
                }
            }
            2 => unsafe {
                for pb in &prio_blocks {
                    let c = simd::wpip_verify_physical_branchless(
                        &pb.phys,
                        &pb.phys_offs,
                        &pb.order,
                        pb.total_len,
                        suf_buf,
                    );
                    let mut f = Fold::default();
                    for &id in &pb.order {
                        let p = id as usize;
                        f.feed(&pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize]);
                    }
                    acc = acc.wrapping_add(f.finish() ^ (c as u64));
                }
            },
            3 => unsafe {
                for pb in &prio_blocks {
                    let (c, fv) = simd::stack_tiled_clmul_fold(&pb.phys, &pb.phys_offs, &pb.order);
                    acc = acc.wrapping_add(fv ^ (c as u64));
                }
            },
            _ => unreachable!(),
        }
        black_box(acc)
    };
    for arm in 0..s4_warm.len() {
        black_box(run_s4_arm(arm, &mut suf_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..s4_warm.len() {
            let t0 = Instant::now();
            black_box(run_s4_arm(arm, &mut suf_buf));
            s4_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..s4_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_s4_arm(arm, &mut suf_buf));
            s4_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table("Suite 4 WARM — Streaming Fold + CRC (Workload A: 3.99M pieces)", total_expanded, 1, &s4_warm);
    print_table("Suite 4 L3-COLD — Streaming Fold + CRC (Workload A: 3.99M pieces)", total_expanded, 1, &s4_cold);

    // --- Suite 5: Dual-Order Pre-Placement Re-Verification (Workload C: PR #3102 12,068 pieces, 2 orders) ---
    let mut s5_warm = vec![
        Stats::new("E1_both_orders_frag_update"),
        Stats::new("E2_both_orders_wpip_phys"),
        Stats::new("E3_digest_once_reverify_2ord"),
        Stats::new("E4_reverify_alt_order_only"),
    ];
    let mut s5_cold = s5_warm.clone();

    // Precompute digests ONLY for E4 (to isolate marginal cost of verifying a 2nd/Nth order!)
    let precomputed_digests: Vec<Vec<u32>> = dual_blocks
        .iter()
        .map(|db| {
            let mut d = Vec::new();
            unsafe {
                simd::compute_piece_digests_clmul(&db.phys, &db.phys_offs, db.total_len, &mut d);
            }
            d
        })
        .collect();

    let run_s5_arm = |arm: usize, suf_buf: &mut Vec<u32>, dig_buf: &mut Vec<u32>| -> u32 {
        let mut xor_crc = 0u32;
        match arm {
            0 => {
                for db in &dual_blocks {
                    for side in 0..2 {
                        let mut st = !0u32;
                        for &id in &db.order[side] {
                            let p = id as usize;
                            let s = &db.phys[db.phys_offs[p] as usize..db.phys_offs[p + 1] as usize];
                            st = crc::update_with(st, s, kernels);
                        }
                        xor_crc ^= !st;
                    }
                }
            }
            1 => unsafe {
                for db in &dual_blocks {
                    for side in 0..2 {
                        xor_crc ^= simd::wpip_verify_physical(
                            &db.phys,
                            &db.phys_offs,
                            &db.order[side],
                            db.total_len,
                            suf_buf,
                        );
                    }
                }
            },
            2 => unsafe {
                for db in &dual_blocks {
                    simd::compute_piece_digests_clmul(&db.phys, &db.phys_offs, db.total_len, dig_buf);
                    xor_crc ^= simd::reverify_from_digests(dig_buf, &db.phys_offs, &db.order[0], db.total_len);
                    xor_crc ^= simd::reverify_from_digests(dig_buf, &db.phys_offs, &db.order[1], db.total_len);
                }
            },
            3 => unsafe {
                for (db, digs) in dual_blocks.iter().zip(&precomputed_digests) {
                    xor_crc ^= simd::reverify_from_digests(digs, &db.phys_offs, &db.order[1], db.total_len);
                }
            },
            _ => unreachable!(),
        }
        black_box(xor_crc)
    };
    for arm in 0..s5_warm.len() {
        black_box(run_s5_arm(arm, &mut suf_buf, &mut dig_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..s5_warm.len() {
            let t0 = Instant::now();
            black_box(run_s5_arm(arm, &mut suf_buf, &mut dig_buf));
            s5_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..s5_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_s5_arm(arm, &mut suf_buf, &mut dig_buf));
            s5_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table("Suite 5 WARM — Dual-Order Re-Verification (Workload C: PR #3102, 2x 209.7 MB)", total_expanded * 2, 0, &s5_warm);
    print_table("Suite 5 L3-COLD — Dual-Order Re-Verification (Workload C: PR #3102, 2x 209.7 MB)", total_expanded * 2, 0, &s5_cold);

    // --- Suite 6: Synthetic RLE1-Heavy Scaling Contrast (Workload D: ~4x RLE1 expansion) ---
    let mut seed = 0x51a7_9921_abcd_ef01u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut syn_raw_blocks = Vec::new();
    let mut syn_exp_fulls = Vec::new();
    let mut syn_total_raw = 0usize;
    let mut syn_total_exp = 0usize;
    for _ in 0..64 {
        let mut raw = Vec::with_capacity(65_536);
        while raw.len() < 65_500 {
            if next_u64() % 28 == 0 {
                let a = (next_u64() & 0xFF) as u8;
                let c = (100 + (next_u64() % 156)) as u8; // heavy RLE1 run (100..255 copies)
                raw.extend_from_slice(&[a, a, a, a, c]);
            } else {
                raw.push((next_u64() & 0xFF) as u8);
            }
        }
        let (exp, g_edits) = expand_rle1(&raw);
        let want_crc = crc::crc32(&exp, kernels);
        // Fragment raw into ~52-byte pieces including byte-0 count edits
        let mut cuts = vec![0usize];
        let mut pos = 0usize;
        while pos < raw.len() {
            let step = (24 + (next_u64() % 57)) as usize;
            pos = (pos + step).min(raw.len());
            cuts.push(pos);
        }
        let k = cuts.len() - 1;
        let mut perm: Vec<usize> = (0..k).collect();
        for i in (1..k).rev() {
            let j = (next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        let mut raw_phys = Vec::with_capacity(raw.len() + 64);
        let mut raw_offs = vec![0u32];
        let mut piece_exp_lens = Vec::with_capacity(k);
        let mut edit_ranges = vec![0u32];
        let mut edits = Vec::new();
        let mut order = vec![0u32; k];
        for (phys_id, &log_id) in perm.iter().enumerate() {
            order[log_id] = phys_id as u32;
            let s0 = cuts[log_id];
            let s1 = cuts[log_id + 1];
            raw_phys.extend_from_slice(&raw[s0..s1]);
            raw_offs.push(raw_phys.len() as u32);
            let mut el = (s1 - s0) as isize;
            let e0 = g_edits.partition_point(|&(ep, _, _)| ep < s0);
            let mut idx = e0;
            while idx < g_edits.len() && g_edits[idx].0 < s1 {
                let (ep, a, c) = g_edits[idx];
                edits.push(RawEdit {
                    pos_in_piece: (ep - s0) as u32,
                    byte: a,
                    count: c,
                });
                el += c as isize - 1;
                idx += 1;
            }
            piece_exp_lens.push(el as u32);
            edit_ranges.push(edits.len() as u32);
        }
        raw_phys.resize(raw.len() + 64, 0);
        // Verify exact!
        unsafe {
            assert_eq!(
                simd::raw_edit_wpip_verify_physical(
                    &raw_phys,
                    &raw_offs,
                    &piece_exp_lens,
                    &edit_ranges,
                    &edits,
                    &order,
                    exp.len(),
                    &mut suf_buf,
                ),
                want_crc
            );
        }
        syn_total_raw += raw.len();
        syn_total_exp += exp.len();
        syn_raw_blocks.push(RawUntrimmedBlock {
            crc: want_crc,
            total_exp_len: exp.len(),
            raw_phys,
            raw_offs,
            piece_exp_lens,
            edit_ranges,
            edits,
            order,
        });
        syn_exp_fulls.push(exp);
    }
    println!(
        "\nWorkload D (Synthetic RLE1-heavy 64 blocks): raw={} B -> expanded={} B ({:.2}x expansion)",
        syn_total_raw,
        syn_total_exp,
        syn_total_exp as f64 / syn_total_raw as f64
    );
    let mut s6_warm = vec![
        Stats::new("F0_whole_expanded_oracle"),
        Stats::new("F1_raw_edit_wpip_physical"),
    ];
    let mut s6_cold = s6_warm.clone();
    for _ in 0..warm_rounds {
        let t0 = Instant::now();
        let mut x = 0u32;
        for exp in &syn_exp_fulls {
            x ^= crc::crc32(exp, kernels);
        }
        black_box(x);
        s6_warm[0].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);

        let t1 = Instant::now();
        let mut y = 0u32;
        unsafe {
            for rb in &syn_raw_blocks {
                y ^= simd::raw_edit_wpip_verify_physical(
                    &rb.raw_phys,
                    &rb.raw_offs,
                    &rb.piece_exp_lens,
                    &rb.edit_ranges,
                    &rb.edits,
                    &rb.order,
                    rb.total_exp_len,
                    &mut suf_buf,
                );
            }
        }
        black_box(y);
        s6_warm[1].samples_ms.push(t1.elapsed().as_secs_f64() * 1e3);
    }
    for _ in 0..cold_rounds {
        flush_llc(&mut llc_flush);
        let t0 = Instant::now();
        let mut x = 0u32;
        for exp in &syn_exp_fulls {
            x ^= crc::crc32(exp, kernels);
        }
        black_box(x);
        s6_cold[0].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);

        flush_llc(&mut llc_flush);
        let t1 = Instant::now();
        let mut y = 0u32;
        unsafe {
            for rb in &syn_raw_blocks {
                y ^= simd::raw_edit_wpip_verify_physical(
                    &rb.raw_phys,
                    &rb.raw_offs,
                    &rb.piece_exp_lens,
                    &rb.edit_ranges,
                    &rb.edits,
                    &rb.order,
                    rb.total_exp_len,
                    &mut suf_buf,
                );
            }
        }
        black_box(y);
        s6_cold[1].samples_ms.push(t1.elapsed().as_secs_f64() * 1e3);
    }
    print_table("Suite 6 WARM — Synthetic RLE1-Heavy (6x expansion, expanded GB/s)", syn_total_exp, 0, &s6_warm);
    print_table("Suite 6 L3-COLD — Synthetic RLE1-Heavy (6x expansion, expanded GB/s)", syn_total_exp, 0, &s6_cold);
}
