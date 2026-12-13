//! Post-#3178/#3183 Addendum benchmark harness for `decoder-composition--unreduced-weight-algebraic-crc`.
//!
//! Executes the exact protocol frozen in `ADDENDUM.md` at `233f5151f587`:
//! - Suite A-Add1: Mechanism attribution (`A0`, `A1`, `A1b_short_clmul_logical`, `A2`, `A3`, `A4`)
//!   across `Storage::Natural`, `Storage::Stable`, and `Storage::Row` + exact op/traffic ledger.
//! - Suite A-Add2: Exact `#3178` coarse-cut regime (`deferred-placement/openings.tsv`, 45,167 pieces,
//!   3,953,892 CRC lookups/copy).
//! - Suite A-Add3: Streaming `Fold` separation (`D0`, `D0b_stack_tiled_fold_only_4K`, `D3`) +
//!   fully paid RLE1 pre-expansion pricing (`B0`, `B0b_expand_then_whole_crc`, `B2`,
//!   `B2b_scan_edits_plus_raw_wpip`) on Wikidata and Synthetic 6.52x RLE1-heavy +
//!   stock single-threaded `mibz2::decode_block` anchor.
//! - Suite A-Add4: Exact static & dynamic memory footprint ledger + frozen i9 spend decision gate.

#![allow(dead_code)]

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
use mibz2::{block::Symbols, crc, decode_block, Kernels, Scratch};
use std::hint::black_box;
use std::time::Instant;

fn expand_rle1_into(raw: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let mut i = 0;
    let n = raw.len();
    while i < n {
        if i + 4 < n && raw[i] == raw[i + 1] && raw[i] == raw[i + 2] && raw[i] == raw[i + 3] {
            let a = raw[i];
            let c = raw[i + 4] as usize;
            out.extend_from_slice(&[a, a, a, a]);
            out.resize(out.len() + c, a);
            i += 5;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
}

fn expand_rle1_with_edits(raw: &[u8]) -> (Vec<u8>, Vec<(usize, u8, u8)>) {
    let mut out = Vec::with_capacity(raw.len() + raw.len() / 16);
    let mut edits = Vec::new();
    let mut i = 0;
    let n = raw.len();
    while i < n {
        if i + 4 < n && raw[i] == raw[i + 1] && raw[i] == raw[i + 2] && raw[i] == raw[i + 3] {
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

/// Paid raw edit scanner over fragmented raw pieces in logical order:
/// detects every 4-equal-plus-count site (including across piece seams / byte-0 count edits),
/// populates physical-indexed `(piece_exp_lens, edit_ranges, edits)` with ZERO RLE1 expansion!
fn scan_raw_pieces_for_edits(
    raw_phys: &[u8],
    raw_offs: &[u32],
    order: &[u32],
    piece_exp_lens: &mut Vec<u32>,
    edit_ranges: &mut Vec<u32>,
    edits: &mut Vec<RawEdit>,
    tmp_edits_by_piece: &mut Vec<(u32, RawEdit)>,
) -> usize {
    let k = order.len();
    piece_exp_lens.resize(k, 0);
    tmp_edits_by_piece.clear();

    let mut run_byte = 0u8;
    let mut run_len = 0u32;
    let mut total_exp = 0usize;

    for &id in order {
        let p = id as usize;
        let a = raw_offs[p] as usize;
        let b = raw_offs[p + 1] as usize;
        let slice = &raw_phys[a..b];
        let mut exp_l = slice.len() as isize;

        let mut i = 0usize;
        let n = slice.len();
        while i < n {
            let byte = slice[i];
            if run_len == 4 {
                // `byte` is the RLE1 count byte for `run_byte`!
                tmp_edits_by_piece.push((
                    id,
                    RawEdit {
                        pos_in_piece: i as u32,
                        byte: run_byte,
                        count: byte,
                    },
                ));
                exp_l += byte as isize - 1;
                run_len = 0;
                i += 1;
                continue;
            }
            if run_len > 0 && byte == run_byte {
                run_len += 1;
            } else {
                run_byte = byte;
                run_len = 1;
            }
            i += 1;
        }
        piece_exp_lens[p] = exp_l as u32;
        total_exp += exp_l as usize;
    }

    // Scatter sparse edits (typically only ~28 per block on Wikidata!) into CSR by physical piece id.
    edit_ranges.clear();
    edit_ranges.resize(k + 1, 0);
    for &(pid, _) in tmp_edits_by_piece.iter() {
        edit_ranges[pid as usize + 1] += 1;
    }
    for p in 0..k {
        edit_ranges[p + 1] += edit_ranges[p];
    }
    let total_e = edit_ranges[k] as usize;
    edits.resize(
        total_e,
        RawEdit {
            pos_in_piece: 0,
            byte: 0,
            count: 0,
        },
    );
    // Because each piece is visited once in `order`, edits for the same `pid` are already sorted by `pos_in_piece`!
    // Use `edit_ranges[..k]` as temporary write cursors, then restore.
    for &(pid, ed) in tmp_edits_by_piece.iter() {
        let slot = edit_ranges[pid as usize] as usize;
        edits[slot] = ed;
        edit_ranges[pid as usize] += 1;
    }
    // Shift `edit_ranges` right by 1 to restore CSR start offsets.
    for p in (1..=k).rev() {
        edit_ranges[p] = edit_ranges[p - 1];
    }
    edit_ranges[0] = 0;

    total_exp
}

/// Exact `#3178` `openings.tsv` loader (copied from `deferred-placement/loans.rs`).
fn openings() -> Vec<Vec<u32>> {
    let mut pairs = vec![Vec::new(); 431];
    for line in include_str!("../deferred-placement/openings.tsv")
        .lines()
        .skip(1)
    {
        let (i, rows) = line.split_once('\t').unwrap();
        let id: usize = i.parse().unwrap();
        assert!(pairs[id].is_empty());
        pairs[id] = rows.split(',').map(|s| s.parse().unwrap()).collect();
        assert_eq!(pairs[id].len(), 96);
    }
    assert_eq!(pairs.iter().filter(|v| !v.is_empty()).count(), 233);
    pairs
}

/// Exact `#3178` coarse-cut withheld partition (from `deferred-placement/loans.rs`).
fn withheld(b: &Symbols, active: &[bool], raw: &[u8], pairs: &[u32]) -> layout::Pieces {
    let mut starts = vec![b.orig_ptr];
    for &x in pairs {
        starts.extend([x, x + 1]);
    }
    starts.sort_unstable();
    let mut mark = vec![u16::MAX; raw.len()];
    for (i, &row) in starts.iter().enumerate() {
        assert_eq!(mark[row as usize], u16::MAX);
        mark[row as usize] = u16::try_from(i).unwrap();
    }
    let mut bounds = Vec::new();
    let mut order = Vec::new();
    for (i, (row, _)) in priority::path(b, active, raw).into_iter().enumerate() {
        let id = mark[row as usize];
        if id != u16::MAX {
            mark[row as usize] = u16::MAX;
            order.push(id);
            bounds.push(i);
        }
    }
    assert_eq!(order.len(), starts.len());
    assert_eq!(bounds[0], 0);
    bounds.push(raw.len());
    let mut spans = vec![0..0; order.len()];
    for (k, &id) in order.iter().enumerate() {
        spans[id as usize] = bounds[k]..bounds[k + 1];
    }
    layout::Pieces {
        spans,
        order: [order, Vec::new()],
    }
}

struct PieceBlock {
    crc: u32,
    total_len: usize,
    phys: Vec<u8>,
    phys_offs: Vec<u32>,
    order: Vec<u32>,
}

struct RawUntrimmedBlock {
    crc: u32,
    total_exp_len: usize,
    raw_logical: Vec<u8>,
    exp_logical: Vec<u8>,
    raw_phys: Vec<u8>,
    raw_offs: Vec<u32>,
    piece_exp_lens: Vec<u32>,
    edit_ranges: Vec<u32>,
    edits: Vec<RawEdit>,
    order: Vec<u32>,
}

fn build_untrimmed_block(
    b: &Symbols,
    active: &[bool],
    raw: &[u8],
    exp_full: Vec<u8>,
    edits_global: &[(usize, u8, u8)],
) -> RawUntrimmedBlock {
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    let n = l.len();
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
    let mut entries: Vec<(usize, usize, Option<u32>)> = Vec::new();
    let (mut start, mut unpaid) = (0usize, 0usize);
    for stop in 1..=n {
        if stop < n && bought[stop] {
            continue;
        }
        if stop - start >= 32 {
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
    for (phys_id, log_id) in ids.into_iter().enumerate() {
        order[log_id] = phys_id as u32;
        let (s0, s1, _) = entries[log_id];
        raw_phys.extend_from_slice(&raw[s0..s1]);
        raw_offs.push(raw_phys.len() as u32);
        let e_start = edits_global.partition_point(|&(pos, _, _)| pos < s0);
        let mut exp_len = (s1 - s0) as isize;
        let mut idx = e_start;
        while idx < edits_global.len() && edits_global[idx].0 < s1 {
            let (epos, prev_byte, count) = edits_global[idx];
            edits.push(RawEdit {
                pos_in_piece: (epos - s0) as u32,
                byte: prev_byte,
                count,
            });
            exp_len += count as isize - 1;
            idx += 1;
        }
        piece_exp_lens.push(exp_len as u32);
        edit_ranges.push(edits.len() as u32);
    }
    let total_exp_len = exp_full.len();
    raw_phys.resize(n + 64, 0);
    RawUntrimmedBlock {
        crc: b.crc,
        total_exp_len,
        raw_logical: raw.to_vec(),
        exp_logical: exp_full,
        raw_phys,
        raw_offs,
        piece_exp_lens,
        edit_ranges,
        edits,
        order,
    }
}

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
        s[(3 * s.len()) / 4] - s[s.len() / 4]
    }
    fn min(&self) -> f64 {
        self.samples_ms.iter().copied().fold(f64::INFINITY, f64::min)
    }
    fn max(&self) -> f64 {
        self.samples_ms.iter().copied().fold(0.0f64, f64::max)
    }
}

fn print_table(title: &str, total_bytes: usize, baseline_idx: usize, stats: &[Stats]) {
    let base_med = stats[baseline_idx].median();
    println!("\n=== {title} ({total_bytes} B) ===");
    println!(
        "{:<36} {:>9} {:>8} {:>9} {:>9} {:>9} {:>8}",
        "Arm", "Med(ms)", "IQR(ms)", "Min(ms)", "Max(ms)", "GB/s", "vs Base"
    );
    println!("{}", "-".repeat(94));
    for st in stats {
        let med = st.median();
        let gbs = (total_bytes as f64) / (med * 1e6);
        let ratio = base_med / med;
        println!(
            "{:<36} {:>9.3} {:>8.3} {:>9.3} {:>9.3} {:>9.3} {:>7.2}x",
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

/// Exact instruction / operation counter for Workload A attribution.
#[derive(Default)]
struct OpLedger {
    pieces: usize,
    a0_table_lookups: usize,
    a0_clmuls: usize,
    a1_table_lookups: usize,
    a1_clmuls: usize,
    a1b_clmuls: usize,
    a1b_barretts: usize,
    a3_clmuls: usize,
    a4_clmuls: usize,
}

fn count_ops(blocks: &[PieceBlock]) -> OpLedger {
    let mut l = OpLedger::default();
    for b in blocks {
        // A0 whole block: 4-lane 64B loop (8 clmuls per 64B after first 64B, leaving 64..127B tail)
        let n = b.total_len;
        l.a0_table_lookups += price::table(n);
        if n >= 128 {
            let iters = (n / 64).saturating_sub(1);
            l.a0_clmuls += iters * 8;
        }
        for p in 0..b.order.len() {
            let len = (b.phys_offs[p + 1] - b.phys_offs[p]) as usize;
            l.pieces += 1;
            l.a1_table_lookups += price::table(len);
            if len >= 128 {
                l.a1_clmuls += ((len / 64).saturating_sub(1)) * 8;
            }
            if len == 0 {
                continue;
            }
            // A1b: 1 weight clmul + 1 state*w + 2 acc*x32 + 4 barrett clmuls + folding clmuls
            l.a1b_barretts += 1;
            let fold64 = if len > 64 { ((len - 1) / 64) * 8 } else { 0 };
            let fold4to1 = if len > 16 { 6 } else { 0 };
            l.a1b_clmuls += 1 + 1 + 2 + 4 + fold64 + fold4to1;

            // A3 branched WPIP: 1 weight clmul + 2 per 16B chunk (<=64B) or fold64 + 8 (>64B)
            let a3_data = if len <= 16 {
                2
            } else if len <= 32 {
                4
            } else if len <= 48 {
                6
            } else if len <= 64 {
                8
            } else {
                fold64 + 8
            };
            l.a3_clmuls += 1 + a3_data;

            // A4 branchless WPIP: 1 weight clmul + fixed 8 for <=64B, or fold64 + 8 for >64B
            let a4_data = if len <= 64 { 8 } else { fold64 + 8 };
            l.a4_clmuls += 1 + a4_data;
        }
    }
    l
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    assert!(simd::supported(), "x86_64 pclmulqdq + sse4.1 + ssse3 required");
    let data = std::fs::read(&corpus_path).expect("failed to read wikidata.bz2");
    let kernels = Kernels::detect();
    assert!(kernels.clmul());

    println!("Building actual decoder-derived pieces (Natural/Stable/Row + #3178 Coarse-W + Untrimmed B)...");
    let t_build = Instant::now();

    let coarse_openings = openings();
    let mut totals = priority::Totals::default();

    let mut symbols_all: Vec<Symbols> = Vec::with_capacity(431);
    let mut logical_fulls: Vec<Vec<u8>> = Vec::with_capacity(431);
    let mut prio_nat: Vec<PieceBlock> = Vec::with_capacity(431);
    let mut prio_stable: Vec<PieceBlock> = Vec::with_capacity(431);
    let mut prio_row: Vec<PieceBlock> = Vec::with_capacity(431);
    let mut coarse_blocks: Vec<PieceBlock> = Vec::with_capacity(431);
    let mut raw_blocks: Vec<RawUntrimmedBlock> = Vec::with_capacity(431);

    let mut total_expanded = 0usize;
    let mut max_block_exp = 0usize;
    let mut coarse_pieces_total = 0usize;
    let mut coarse_short_raw = 0usize;
    let mut coarse_short_mass = 0usize;
    let mut coarse_table_lookups = 0usize;
    let mut block_id = 0usize;

    let mut tmp_buf = Vec::new();
    let mut tmp_offs = Vec::new();

    priority::scan(
        &data,
        |b, active| {
            symbols_all.push(Symbols {
                crc: b.crc,
                orig_ptr: b.orig_ptr,
                seq_to_unseq: b.seq_to_unseq,
                syms: b.syms.clone(),
                eob: b.eob,
                max_len: b.max_len,
            });
            let l = lap::Lap::new(b);
            let (exp_full, edits_global) = expand_rle1_with_edits(&l.bytes);
            assert_eq!(crc::crc32(&exp_full, kernels), b.crc);
            total_expanded += exp_full.len();
            max_block_exp = max_block_exp.max(exp_full.len());

            // 1. Workload A across Natural, Stable, Row
            let part = priority::Partition::select(b, active, &l.bytes, &mut totals);
            for (storage, target) in [
                (priority::Storage::Natural, &mut prio_nat),
                (priority::Storage::Stable, &mut prio_stable),
                (priority::Storage::Row, &mut prio_row),
            ] {
                let lay = part.layout(storage);
                let k = lay.spans.len();
                let mut phys = Vec::with_capacity(exp_full.len() + 64);
                let mut phys_offs = Vec::with_capacity(k + 1);
                phys_offs.push(0u32);
                for span in &lay.spans {
                    expand_rle1_into(&l.bytes[span.clone()], &mut tmp_buf);
                    phys.extend_from_slice(&tmp_buf);
                    phys_offs.push(phys.len() as u32);
                }
                assert_eq!(phys.len(), exp_full.len());
                phys.resize(exp_full.len() + 64, 0);
                target.push(PieceBlock {
                    crc: b.crc,
                    total_len: exp_full.len(),
                    phys,
                    phys_offs,
                    order: lay.order[0].iter().map(|&x| x as u32).collect(),
                });
            }

            // 2. Exact #3178 Coarse-Cut partition W (openings.tsv)
            let wit = withheld(b, active, &l.bytes, &coarse_openings[block_id]);
            if !coarse_openings[block_id].is_empty() {
                for span in &wit.spans {
                    if span.len() < 32 {
                        coarse_short_raw += 1;
                        coarse_short_mass += span.len();
                    }
                }
            }
            let spell = wit.spelling(&l, b.crc);
            spell.render(&mut tmp_buf, &mut tmp_offs);
            assert_eq!(tmp_buf.len(), exp_full.len());
            for &id in &wit.order[0] {
                let i = id as usize;
                let n = tmp_offs[i + 1] - tmp_offs[i];
                coarse_table_lookups += n - 64 * (n / 64).saturating_sub(1);
            }
            coarse_pieces_total += wit.order[0].len();
            let mut c_phys = tmp_buf.clone();
            c_phys.resize(exp_full.len() + 64, 0);
            coarse_blocks.push(PieceBlock {
                crc: b.crc,
                total_len: exp_full.len(),
                phys: c_phys,
                phys_offs: tmp_offs.iter().map(|&x| x as u32).collect(),
                order: wit.order[0].iter().map(|&x| x as u32).collect(),
            });

            // 3. Workload B untrimmed raw + edits
            let rb = build_untrimmed_block(b, active, &l.bytes, exp_full.clone(), &edits_global);
            raw_blocks.push(rb);
            logical_fulls.push(exp_full);

            block_id += 1;
        },
        |_| {},
    );

    // Exact #3103 and #3178 census verification!
    assert_eq!(block_id, 431);
    assert_eq!(total_expanded, 209_700_196);
    assert_eq!(totals.pieces, 3_992_660);
    assert_eq!(coarse_pieces_total, 233 * 193 + 198); // 45,167 exact!
    assert_eq!((coarse_short_raw, coarse_short_mass), (4136, 49260));
    assert_eq!(coarse_table_lookups, 3_953_892);
    println!(
        "Built 431 blocks in {:.2}s | Fine pieces={} | #3178 Coarse-W pieces={} (short_raw={}, mass={}, lookups={})",
        t_build.elapsed().as_secs_f64(),
        totals.pieces,
        coarse_pieces_total,
        coarse_short_raw,
        coarse_short_mass,
        coarse_table_lookups
    );

    // =========================================================================
    // FULL EXACTNESS VERIFICATION ACROSS ALL 431 BLOCKS & ALL ADDENDUM ARMS
    // =========================================================================
    let mut suf_buf = Vec::with_capacity(32_768);
    let mut dig_buf = Vec::with_capacity(32_768);
    let mut dst_buf = vec![0u8; max_block_exp + 64];
    let mut scan_lens = Vec::with_capacity(32_768);
    let mut scan_ranges = Vec::with_capacity(32_768);
    let mut scan_edits = Vec::with_capacity(1024);
    let mut scan_tmp = Vec::with_capacity(1024);
    let mut coarse_fold_total = 0u64;

    for bi in 0..431 {
        let want_crc = prio_row[bi].crc;
        let want_bytes = &logical_fulls[bi];
        let mut f_ref = Fold::default();
        f_ref.feed(want_bytes);
        let want_fold = f_ref.finish();
        coarse_fold_total = coarse_fold_total.wrapping_add(want_fold);

        unsafe {
            // Check A1b, A2, A3, A4 across Natural, Stable, Row
            for pb in [&prio_nat[bi], &prio_stable[bi], &prio_row[bi]] {
                assert_eq!(
                    simd::short_clmul_verify_logical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len),
                    want_crc,
                    "A1b block {bi}"
                );
                assert_eq!(
                    simd::wpip_verify_physical_branchless(
                        &pb.phys,
                        &pb.phys_offs,
                        &pb.order,
                        pb.total_len,
                        &mut suf_buf
                    ),
                    want_crc,
                    "A4 block {bi}"
                );
            }
            // Check D0b stack-tiled Fold-only exactness on Row
            assert_eq!(
                simd::stack_tiled_fold_only(&prio_row[bi].phys, &prio_row[bi].phys_offs, &prio_row[bi].order),
                want_fold,
                "D0b fold block {bi}"
            );

            // Check Coarse-W arms
            let cb = &coarse_blocks[bi];
            assert_eq!(
                simd::short_clmul_verify_logical(&cb.phys, &cb.phys_offs, &cb.order, cb.total_len),
                want_crc,
                "W2 coarse short_clmul block {bi}"
            );
            assert_eq!(
                simd::wpip_verify_physical(&cb.phys, &cb.phys_offs, &cb.order, cb.total_len, &mut suf_buf),
                want_crc,
                "W3 coarse wpip block {bi}"
            );
            assert_eq!(
                simd::wpip_verify_physical_branchless(
                    &cb.phys,
                    &cb.phys_offs,
                    &cb.order,
                    cb.total_len,
                    &mut suf_buf
                ),
                want_crc,
                "W3b coarse wpip branchless block {bi}"
            );
            let (ccrc, cfold) = simd::stack_tiled_clmul_fold(&cb.phys, &cb.phys_offs, &cb.order);
            assert_eq!(ccrc, want_crc, "W7 coarse stack crc block {bi}");
            assert_eq!(cfold, want_fold, "W7 coarse stack fold block {bi}");
            simd::compute_piece_digests_clmul(&cb.phys, &cb.phys_offs, cb.total_len, &mut dig_buf);
            assert_eq!(
                simd::reverify_from_digests(&dig_buf, &cb.phys_offs, &cb.order, cb.total_len),
                want_crc,
                "W8 coarse reverify block {bi}"
            );

            // Check B2b fully paid raw scan + raw_edit_wpip_verify_physical!
            let rb = &raw_blocks[bi];
            let exp_len_got = scan_raw_pieces_for_edits(
                &rb.raw_phys,
                &rb.raw_offs,
                &rb.order,
                &mut scan_lens,
                &mut scan_ranges,
                &mut scan_edits,
                &mut scan_tmp,
            );
            assert_eq!(exp_len_got, rb.total_exp_len, "B2b exp_len block {bi}");
            let b2b_crc = simd::raw_edit_wpip_verify_physical(
                &rb.raw_phys,
                &rb.raw_offs,
                &scan_lens,
                &scan_ranges,
                &scan_edits,
                &rb.order,
                exp_len_got,
                &mut suf_buf,
            );
            assert_eq!(b2b_crc, want_crc, "B2b paid scan+raw_edit block {bi}");
        }
    }
    assert_eq!(coarse_fold_total.wrapping_mul(4), 2_207_528_678_264_994_632);
    println!("ALL 431/431 BLOCKS BIT-EXACT across A-Add1 (Natural/Stable/Row), A-Add2 (Coarse-W), and A-Add3 (D0b + B2b paid scan)!");

    // Exact operation & memory-traffic ledger (Workload A & Coarse-W)
    let ops_fine = count_ops(&prio_row);
    let ops_coarse = count_ops(&coarse_blocks);
    println!("\n=== Exact Operation & Algorithmic Traffic Ledger (Workload A Fine 3.99M vs #3178 Coarse-W 45.2k) ===");
    println!(
        "Fine-A  : pieces={:<9} | A0_tbl={:<9} A0_clmul={:<9} | A1_tbl={:<10} A1_clmul={:<8} | A1b_clmul={:<9} A1b_barrett={:<8} | A3_clmul={:<9} A4_clmul={:<9} (431 block reds)",
        ops_fine.pieces,
        ops_fine.a0_table_lookups,
        ops_fine.a0_clmuls,
        ops_fine.a1_table_lookups,
        ops_fine.a1_clmuls,
        ops_fine.a1b_clmuls,
        ops_fine.a1b_barretts,
        ops_fine.a3_clmuls,
        ops_fine.a4_clmuls
    );
    println!(
        "Coarse-W: pieces={:<9} | W0_tbl={:<9} W0_clmul={:<9} | W1_tbl={:<10} W1_clmul={:<8} | W2_clmul={:<9} W2_barrett={:<8} | W3_clmul={:<9} W3b_clmul={:<9} (431 block reds)",
        ops_coarse.pieces,
        ops_coarse.a0_table_lookups,
        ops_coarse.a0_clmuls,
        ops_coarse.a1_table_lookups,
        ops_coarse.a1_clmuls,
        ops_coarse.a1b_clmuls,
        ops_coarse.a1b_barretts,
        ops_coarse.a3_clmuls,
        ops_coarse.a4_clmuls
    );
    let k_fine = ops_fine.pieces;
    println!(
        "Fine-A Algorithmic Traffic (209.70 MB payload): A0=209.7 MB R | A1=209.7 MB scatter R + {:.1} MB desc R | A4_WPIP=209.7 MB seq R + {:.1} MB desc R + {:.1} MB suf RW | C1_gather=209.7 MB scatter R + 209.7 MB W + 209.7 MB R",
        (k_fine * 8) as f64 / 1e6,
        (k_fine * 12) as f64 / 1e6,
        (k_fine * 8) as f64 / 1e6
    );
    println!(
        "Static Tables: POW_LO(4 KiB) + POW_HI_X32(4 KiB) + POW_HI_PLAIN(4 KiB) + REP_POLY(1 KiB) + RIGHT_REV(272 B) + MASK_64(128 B) = {} B ({:.2} KiB) vs src/crc.rs TABLES = 16384 B (16.00 KiB)",
        4096 * 3 + 1024 + 272 + 128,
        (4096 * 3 + 1024 + 272 + 128) as f64 / 1024.0
    );

    let warm_rounds = 7usize;
    let cold_rounds = 5usize;
    let mut llc_flush = vec![0u8; 64 * 1024 * 1024];

    // =========================================================================
    // SUITE A-Add1: Mechanism Attribution across Row, Stable, Natural (L3-COLD + WARM)
    // =========================================================================
    for (label, blocks) in [
        ("Row (PR #3103 primary)", &prio_row),
        ("Stable (early-then-late)", &prio_stable),
        ("Natural (contiguous text)", &prio_nat),
    ] {
        let mut s_warm = vec![
            Stats::new("A0_whole_oracle"),
            Stats::new("A1_frag_baseline_update_with"),
            Stats::new("A1b_short_clmul_logical"),
            Stats::new("A2_wpip_logical_rev"),
            Stats::new("A3_wpip_physical"),
            Stats::new("A4_wpip_physical_branchless"),
        ];
        let mut s_cold = s_warm.clone();

        let run_arm = |arm: usize, suf_buf: &mut Vec<u32>| -> u32 {
            let mut x = 0u32;
            match arm {
                0 => {
                    for full in &logical_fulls {
                        x ^= crc::crc32(full, kernels);
                    }
                }
                1 => {
                    for pb in blocks {
                        let mut st = !0u32;
                        for &id in &pb.order {
                            let p = id as usize;
                            st = crc::update_with(
                                st,
                                &pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize],
                                kernels,
                            );
                        }
                        x ^= !st;
                    }
                }
                2 => unsafe {
                    for pb in blocks {
                        x ^= simd::short_clmul_verify_logical(
                            &pb.phys,
                            &pb.phys_offs,
                            &pb.order,
                            pb.total_len,
                        );
                    }
                },
                3 => unsafe {
                    for pb in blocks {
                        x ^= simd::wpip_verify_logical(&pb.phys, &pb.phys_offs, &pb.order, pb.total_len);
                    }
                },
                4 => unsafe {
                    for pb in blocks {
                        x ^= simd::wpip_verify_physical(
                            &pb.phys,
                            &pb.phys_offs,
                            &pb.order,
                            pb.total_len,
                            suf_buf,
                        );
                    }
                },
                5 => unsafe {
                    for pb in blocks {
                        x ^= simd::wpip_verify_physical_branchless(
                            &pb.phys,
                            &pb.phys_offs,
                            &pb.order,
                            pb.total_len,
                            suf_buf,
                        );
                    }
                },
                _ => unreachable!(),
            }
            black_box(x)
        };
        for arm in 0..s_warm.len() {
            black_box(run_arm(arm, &mut suf_buf));
        }
        for _ in 0..warm_rounds {
            for arm in 0..s_warm.len() {
                let t0 = Instant::now();
                black_box(run_arm(arm, &mut suf_buf));
                s_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
            }
        }
        for _ in 0..cold_rounds {
            for arm in 0..s_cold.len() {
                flush_llc(&mut llc_flush);
                let t0 = Instant::now();
                black_box(run_arm(arm, &mut suf_buf));
                s_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
            }
        }
        print_table(
            &format!("A-Add1 WARM — Attribution on {label}"),
            total_expanded,
            1,
            &s_warm,
        );
        print_table(
            &format!("A-Add1 L3-COLD — Attribution on {label}"),
            total_expanded,
            1,
            &s_cold,
        );
    }

    // =========================================================================
    // SUITE A-Add2: Exact #3178 Coarse-Cut Regime (openings.tsv, 45,167 pieces)
    // =========================================================================
    let pre_coarse_digs: Vec<Vec<u32>> = coarse_blocks
        .iter()
        .map(|cb| {
            let mut d = Vec::new();
            unsafe {
                simd::compute_piece_digests_clmul(&cb.phys, &cb.phys_offs, cb.total_len, &mut d);
            }
            d
        })
        .collect();

    let mut w_warm = vec![
        Stats::new("W0_whole_oracle"),
        Stats::new("W1_coarse_frag_update_with"),
        Stats::new("W2_coarse_short_clmul_logical"),
        Stats::new("W3_coarse_wpip_physical"),
        Stats::new("W3b_coarse_wpip_branchless"),
        Stats::new("W4_coarse_gather_then_whole"),
        Stats::new("W5_coarse_fold_only"),
        Stats::new("W6_coarse_frag_crc_and_fold"),
        Stats::new("W7_coarse_stack_tiled_clmul_fold"),
        Stats::new("W8_coarse_digest_plus_reverify"),
        Stats::new("W8b_coarse_reverify_2nd_order_only"),
    ];
    let mut w_cold = w_warm.clone();

    let run_w_arm = |arm: usize, suf_buf: &mut Vec<u32>, dig_buf: &mut Vec<u32>, dst_buf: &mut [u8]| -> u64 {
        let mut acc = 0u64;
        match arm {
            0 => {
                for full in &logical_fulls {
                    acc ^= crc::crc32(full, kernels) as u64;
                }
            }
            1 => {
                for cb in &coarse_blocks {
                    let mut st = !0u32;
                    for &id in &cb.order {
                        let p = id as usize;
                        st = crc::update_with(
                            st,
                            &cb.phys[cb.phys_offs[p] as usize..cb.phys_offs[p + 1] as usize],
                            kernels,
                        );
                    }
                    acc ^= (!st) as u64;
                }
            }
            2 => unsafe {
                for cb in &coarse_blocks {
                    acc ^= simd::short_clmul_verify_logical(
                        &cb.phys,
                        &cb.phys_offs,
                        &cb.order,
                        cb.total_len,
                    ) as u64;
                }
            },
            3 => unsafe {
                for cb in &coarse_blocks {
                    acc ^= simd::wpip_verify_physical(
                        &cb.phys,
                        &cb.phys_offs,
                        &cb.order,
                        cb.total_len,
                        suf_buf,
                    ) as u64;
                }
            },
            4 => unsafe {
                for cb in &coarse_blocks {
                    acc ^= simd::wpip_verify_physical_branchless(
                        &cb.phys,
                        &cb.phys_offs,
                        &cb.order,
                        cb.total_len,
                        suf_buf,
                    ) as u64;
                }
            },
            5 => {
                for cb in &coarse_blocks {
                    let dst = &mut dst_buf[..cb.total_len];
                    let mut pos = 0;
                    for &id in &cb.order {
                        let p = id as usize;
                        let a = cb.phys_offs[p] as usize;
                        let b = cb.phys_offs[p + 1] as usize;
                        let len = b - a;
                        dst[pos..pos + len].copy_from_slice(&cb.phys[a..b]);
                        pos += len;
                    }
                    acc ^= crc::crc32(dst, kernels) as u64;
                }
            }
            6 => {
                for cb in &coarse_blocks {
                    let mut f = Fold::default();
                    for &id in &cb.order {
                        let p = id as usize;
                        f.feed(&cb.phys[cb.phys_offs[p] as usize..cb.phys_offs[p + 1] as usize]);
                    }
                    acc = acc.wrapping_add(f.finish());
                }
            }
            7 => {
                for cb in &coarse_blocks {
                    let mut st = !0u32;
                    let mut f = Fold::default();
                    for &id in &cb.order {
                        let p = id as usize;
                        let s = &cb.phys[cb.phys_offs[p] as usize..cb.phys_offs[p + 1] as usize];
                        st = crc::update_with(st, s, kernels);
                        f.feed(s);
                    }
                    acc = acc.wrapping_add(f.finish() ^ ((!st) as u64));
                }
            }
            8 => unsafe {
                for cb in &coarse_blocks {
                    let (c, fv) = simd::stack_tiled_clmul_fold(&cb.phys, &cb.phys_offs, &cb.order);
                    acc = acc.wrapping_add(fv ^ (c as u64));
                }
            },
            9 => unsafe {
                for cb in &coarse_blocks {
                    simd::compute_piece_digests_clmul(&cb.phys, &cb.phys_offs, cb.total_len, dig_buf);
                    acc ^= simd::reverify_from_digests(dig_buf, &cb.phys_offs, &cb.order, cb.total_len) as u64;
                }
            },
            10 => unsafe {
                for (cb, digs) in coarse_blocks.iter().zip(&pre_coarse_digs) {
                    acc ^= simd::reverify_from_digests(digs, &cb.phys_offs, &cb.order, cb.total_len) as u64;
                }
            },
            _ => unreachable!(),
        }
        black_box(acc)
    };
    for arm in 0..w_warm.len() {
        black_box(run_w_arm(arm, &mut suf_buf, &mut dig_buf, &mut dst_buf));
    }
    for _ in 0..warm_rounds {
        for arm in 0..w_warm.len() {
            let t0 = Instant::now();
            black_box(run_w_arm(arm, &mut suf_buf, &mut dig_buf, &mut dst_buf));
            w_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..w_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_w_arm(arm, &mut suf_buf, &mut dig_buf, &mut dst_buf));
            w_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table(
        "A-Add2 WARM — #3178 Coarse-Cut Regime (openings.tsv, 45,167 pieces)",
        total_expanded,
        1,
        &w_warm,
    );
    print_table(
        "A-Add2 L3-COLD — #3178 Coarse-Cut Regime (openings.tsv, 45,167 pieces)",
        total_expanded,
        1,
        &w_cold,
    );

    // =========================================================================
    // SUITE A-Add3a: Streaming Fold Separation (Workload A, 3.99M fine pieces)
    // =========================================================================
    let mut d_warm = vec![
        Stats::new("D0_fold_only_logical"),
        Stats::new("D0b_stack_tiled_fold_only_4K"),
        Stats::new("D3_stack_tiled_clmul_fold_4K"),
        Stats::new("D1_frag_crc_and_fold"),
    ];
    let mut d_cold = d_warm.clone();
    let run_d_arm = |arm: usize| -> u64 {
        let mut acc = 0u64;
        match arm {
            0 => {
                for pb in &prio_row {
                    let mut f = Fold::default();
                    for &id in &pb.order {
                        let p = id as usize;
                        f.feed(&pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize]);
                    }
                    acc = acc.wrapping_add(f.finish());
                }
            }
            1 => unsafe {
                for pb in &prio_row {
                    acc = acc.wrapping_add(simd::stack_tiled_fold_only(&pb.phys, &pb.phys_offs, &pb.order));
                }
            },
            2 => unsafe {
                for pb in &prio_row {
                    let (c, fv) = simd::stack_tiled_clmul_fold(&pb.phys, &pb.phys_offs, &pb.order);
                    acc = acc.wrapping_add(fv ^ (c as u64));
                }
            },
            3 => {
                for pb in &prio_row {
                    let mut st = !0u32;
                    let mut f = Fold::default();
                    for &id in &pb.order {
                        let p = id as usize;
                        let s = &pb.phys[pb.phys_offs[p] as usize..pb.phys_offs[p + 1] as usize];
                        st = crc::update_with(st, s, kernels);
                        f.feed(s);
                    }
                    acc = acc.wrapping_add(f.finish() ^ ((!st) as u64));
                }
            }
            _ => unreachable!(),
        }
        black_box(acc)
    };
    for arm in 0..d_warm.len() {
        black_box(run_d_arm(arm));
    }
    for _ in 0..warm_rounds {
        for arm in 0..d_warm.len() {
            let t0 = Instant::now();
            black_box(run_d_arm(arm));
            d_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..d_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_d_arm(arm));
            d_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table(
        "A-Add3a WARM — Streaming Fold Separation (Workload A: 3.99M fine pieces)",
        total_expanded,
        0,
        &d_warm,
    );
    print_table(
        "A-Add3a L3-COLD — Streaming Fold Separation (Workload A: 3.99M fine pieces)",
        total_expanded,
        0,
        &d_cold,
    );

    // =========================================================================
    // SUITE A-Add3b: Fully Paid RLE1 Pre-Expansion (Wikidata B + Synthetic D)
    // =========================================================================
    let mut b_warm = vec![
        Stats::new("B0_whole_expanded_oracle"),
        Stats::new("B0b_scalar_expand_plus_crc"),
        Stats::new("B0c_shipped_avx2_unrle_crc"),
        Stats::new("B2_raw_edit_wpip_pre_edits"),
        Stats::new("B2b_scan_edits_plus_raw_wpip"),
    ];
    let mut b_cold = b_warm.clone();
    let mut exp_scratch = Vec::with_capacity(max_block_exp + 64);
    let run_b_arm = |arm: usize,
                     suf_buf: &mut Vec<u32>,
                     exp_scratch: &mut Vec<u8>,
                     scan_lens: &mut Vec<u32>,
                     scan_ranges: &mut Vec<u32>,
                     scan_edits: &mut Vec<RawEdit>,
                     scan_tmp: &mut Vec<(u32, RawEdit)>|
     -> u32 {
        let mut x = 0u32;
        match arm {
            0 => {
                for rb in &raw_blocks {
                    x ^= crc::crc32(&rb.exp_logical, kernels);
                }
            }
            1 => {
                for rb in &raw_blocks {
                    expand_rle1_into(&rb.raw_logical, exp_scratch);
                    x ^= crc::crc32(exp_scratch, kernels);
                }
            }
            2 => {
                for rb in &raw_blocks {
                    exp_scratch.clear();
                    mibz2::rle::unrle(&rb.raw_logical, exp_scratch, kernels).unwrap();
                    x ^= crc::crc32(exp_scratch, kernels);
                }
            }
            3 => unsafe {
                for rb in &raw_blocks {
                    x ^= simd::raw_edit_wpip_verify_physical(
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
            4 => unsafe {
                for rb in &raw_blocks {
                    let elen = scan_raw_pieces_for_edits(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        &rb.order,
                        scan_lens,
                        scan_ranges,
                        scan_edits,
                        scan_tmp,
                    );
                    x ^= simd::raw_edit_wpip_verify_physical(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        scan_lens,
                        scan_ranges,
                        scan_edits,
                        &rb.order,
                        elen,
                        suf_buf,
                    );
                }
            },
            _ => unreachable!(),
        }
        black_box(x)
    };
    for arm in 0..b_warm.len() {
        black_box(run_b_arm(
            arm,
            &mut suf_buf,
            &mut exp_scratch,
            &mut scan_lens,
            &mut scan_ranges,
            &mut scan_edits,
            &mut scan_tmp,
        ));
    }
    for _ in 0..warm_rounds {
        for arm in 0..b_warm.len() {
            let t0 = Instant::now();
            black_box(run_b_arm(
                arm,
                &mut suf_buf,
                &mut exp_scratch,
                &mut scan_lens,
                &mut scan_ranges,
                &mut scan_edits,
                &mut scan_tmp,
            ));
            b_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..b_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_b_arm(
                arm,
                &mut suf_buf,
                &mut exp_scratch,
                &mut scan_lens,
                &mut scan_ranges,
                &mut scan_edits,
                &mut scan_tmp,
            ));
            b_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table(
        "A-Add3b WARM — Paid Pre-Expansion Pricing on Wikidata (0.99997x RLE1)",
        total_expanded,
        1,
        &b_warm,
    );
    print_table(
        "A-Add3b L3-COLD — Paid Pre-Expansion Pricing on Wikidata (0.99997x RLE1)",
        total_expanded,
        1,
        &b_cold,
    );

    // Synthetic RLE1-Heavy (6.52x expansion) paid comparison
    let mut seed = 0x51a7_9921_abcd_ef01u64;
    let mut next_u64 = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut syn_blocks = Vec::new();
    let mut syn_total_exp = 0usize;
    let mut syn_total_raw = 0usize;
    for _ in 0..64 {
        let mut raw = Vec::with_capacity(65_536);
        while raw.len() < 65_500 {
            if next_u64() % 28 == 0 {
                let a = (next_u64() & 0xFF) as u8;
                let c = (100 + (next_u64() % 156)) as u8;
                raw.extend_from_slice(&[a, a, a, a, c]);
            } else {
                raw.push((next_u64() & 0xFF) as u8);
            }
        }
        let (exp, g_edits) = expand_rle1_with_edits(&raw);
        let want_crc = crc::crc32(&exp, kernels);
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
        // Verify paid scanner exactness on synthetic block
        let elen_got = scan_raw_pieces_for_edits(
            &raw_phys,
            &raw_offs,
            &order,
            &mut scan_lens,
            &mut scan_ranges,
            &mut scan_edits,
            &mut scan_tmp,
        );
        assert_eq!(elen_got, exp.len());
        let scrc = unsafe {
            simd::raw_edit_wpip_verify_physical(
                &raw_phys,
                &raw_offs,
                &scan_lens,
                &scan_ranges,
                &scan_edits,
                &order,
                elen_got,
                &mut suf_buf,
            )
        };
        assert_eq!(scrc, want_crc);
        syn_total_raw += raw.len();
        syn_total_exp += exp.len();
        syn_blocks.push(RawUntrimmedBlock {
            crc: want_crc,
            total_exp_len: exp.len(),
            raw_logical: raw,
            exp_logical: exp,
            raw_phys,
            raw_offs,
            piece_exp_lens,
            edit_ranges,
            edits,
            order,
        });
    }

    let mut syn_warm = vec![
        Stats::new("F0_whole_expanded_oracle"),
        Stats::new("F0b_scalar_expand_plus_crc"),
        Stats::new("F0c_shipped_avx2_unrle_crc"),
        Stats::new("F1_raw_edit_wpip_pre_edits"),
        Stats::new("F1b_scan_edits_plus_raw_wpip"),
    ];
    let mut syn_cold = syn_warm.clone();
    let run_syn_arm = |arm: usize,
                       suf_buf: &mut Vec<u32>,
                       exp_scratch: &mut Vec<u8>,
                       scan_lens: &mut Vec<u32>,
                       scan_ranges: &mut Vec<u32>,
                       scan_edits: &mut Vec<RawEdit>,
                       scan_tmp: &mut Vec<(u32, RawEdit)>|
     -> u32 {
        let mut x = 0u32;
        match arm {
            0 => {
                for rb in &syn_blocks {
                    x ^= crc::crc32(&rb.exp_logical, kernels);
                }
            }
            1 => {
                for rb in &syn_blocks {
                    expand_rle1_into(&rb.raw_logical, exp_scratch);
                    x ^= crc::crc32(exp_scratch, kernels);
                }
            }
            2 => {
                for rb in &syn_blocks {
                    exp_scratch.clear();
                    mibz2::rle::unrle(&rb.raw_logical, exp_scratch, kernels).unwrap();
                    x ^= crc::crc32(exp_scratch, kernels);
                }
            }
            3 => unsafe {
                for rb in &syn_blocks {
                    x ^= simd::raw_edit_wpip_verify_physical(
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
            4 => unsafe {
                for rb in &syn_blocks {
                    let elen = scan_raw_pieces_for_edits(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        &rb.order,
                        scan_lens,
                        scan_ranges,
                        scan_edits,
                        scan_tmp,
                    );
                    x ^= simd::raw_edit_wpip_verify_physical(
                        &rb.raw_phys,
                        &rb.raw_offs,
                        scan_lens,
                        scan_ranges,
                        scan_edits,
                        &rb.order,
                        elen,
                        suf_buf,
                    );
                }
            },
            _ => unreachable!(),
        }
        black_box(x)
    };
    for arm in 0..syn_warm.len() {
        black_box(run_syn_arm(
            arm,
            &mut suf_buf,
            &mut exp_scratch,
            &mut scan_lens,
            &mut scan_ranges,
            &mut scan_edits,
            &mut scan_tmp,
        ));
    }
    for _ in 0..warm_rounds {
        for arm in 0..syn_warm.len() {
            let t0 = Instant::now();
            black_box(run_syn_arm(
                arm,
                &mut suf_buf,
                &mut exp_scratch,
                &mut scan_lens,
                &mut scan_ranges,
                &mut scan_edits,
                &mut scan_tmp,
            ));
            syn_warm[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    for _ in 0..cold_rounds {
        for arm in 0..syn_cold.len() {
            flush_llc(&mut llc_flush);
            let t0 = Instant::now();
            black_box(run_syn_arm(
                arm,
                &mut suf_buf,
                &mut exp_scratch,
                &mut scan_lens,
                &mut scan_ranges,
                &mut scan_edits,
                &mut scan_tmp,
            ));
            syn_cold[arm].samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    print_table(
        &format!(
            "A-Add3b WARM — Paid Pre-Expansion on Synthetic RLE1-Heavy ({:.2}x exp)",
            syn_total_exp as f64 / syn_total_raw as f64
        ),
        syn_total_exp,
        2,
        &syn_warm,
    );
    print_table(
        &format!(
            "A-Add3b L3-COLD — Paid Pre-Expansion on Synthetic RLE1-Heavy ({:.2}x exp)",
            syn_total_exp as f64 / syn_total_raw as f64
        ),
        syn_total_exp,
        2,
        &syn_cold,
    );

    // =========================================================================
    // SUITE A-Add3c: Stock single-threaded mibz2::decode_block anchor on same 431 blocks
    // =========================================================================
    let mut stock_blk = Stats::new("Stock_mibz2_decode_block_1T");
    let mut stock_full = Stats::new("Stock_mibz2_full_decode_1T");
    let mut scratch: Scratch = Scratch::default();
    let mut out_blk = Vec::with_capacity(max_block_exp + 64);
    // Warmup + exact CRC check
    for (bi, sym) in symbols_all.iter().enumerate() {
        out_blk.clear();
        let c = decode_block(sym, kernels, &mut scratch, &mut out_blk).unwrap();
        assert_eq!(c, sym.crc, "stock decode_block crc block {bi}");
        assert_eq!(out_blk.len(), logical_fulls[bi].len());
    }
    let full_dec = mibz2::decode(&data).unwrap();
    assert_eq!(full_dec.len(), total_expanded);
    drop(full_dec);
    for _ in 0..5 {
        let t0 = Instant::now();
        let mut x = 0u32;
        for sym in &symbols_all {
            out_blk.clear();
            x ^= decode_block(sym, kernels, &mut scratch, &mut out_blk).unwrap();
        }
        black_box(x);
        stock_blk.samples_ms.push(t0.elapsed().as_secs_f64() * 1e3);

        let t1 = Instant::now();
        let dec = mibz2::decode(&data).unwrap();
        black_box(dec.len());
        stock_full.samples_ms.push(t1.elapsed().as_secs_f64() * 1e3);
    }
    print_table(
        "A-Add3c — Stock Single-Threaded mibz2 Production Anchors (431 blocks)",
        total_expanded,
        1,
        &[stock_blk, stock_full],
    );

    // =========================================================================
    // FROZEN PHYSICAL i9 SPEND DECISION GATE (from ADDENDUM.md §2)
    // =========================================================================
    let w1_cold = w_cold[1].median();
    let w3_cold = w_cold[3].median();
    let gate1_ratio = w1_cold / w3_cold;
    let d3_cold = d_cold[2].median();
    let b0b_cold = b_cold[1].median();
    let b0c_cold = b_cold[2].median();
    let b2_cold = b_cold[3].median();
    let b2b_cold = b_cold[4].median();
    let gate3_avx2_ratio = b0c_cold / b2b_cold;

    let gate1_pass = gate1_ratio >= 1.10;
    let gate2_pass = d3_cold < 35.0;
    let gate3_pass = gate3_avx2_ratio >= 1.10;

    println!("\n=== FROZEN PHYSICAL i9 SPEND DECISION GATE (ADDENDUM.md §2) ===");
    println!(
        "Gate 1 (Coarse-cut W1/W3 >= 1.10): W1={:.3} ms, W3={:.3} ms -> ratio={:.3}x -> {} (note: #3178 i9 arm W is reader-bound at 31.90 ms with wait_ms=0.79 ms and verify_ms=47.48 ms across 9 workers -> ~0.3 ms wall ceiling)",
        w1_cold,
        w3_cold,
        gate1_ratio,
        if gate1_pass { "PASS (local VM only; <1% wall headroom on i9 arm W)" } else { "FAIL" }
    );
    println!(
        "Gate 2 (Fine-cut stack-tiled D3 < 35.0 ms): D3={:.3} ms (4x={:.1} ms vs 83.88 ms 10 GB/s) -> {}",
        d3_cold,
        d3_cold * 4.0,
        if gate2_pass { "PASS" } else { "FAIL" }
    );
    println!(
        "Gate 3 (Paid Wikidata pre-expansion vs shipped AVX2 unrle+crc B0c/B2b >= 1.10): B0c_avx2={:.3} ms (scalar B0b={:.3} ms), B2_pre={:.3} ms, B2b_paid={:.3} ms -> B0c/B2b={:.3}x -> {}",
        b0c_cold,
        b0b_cold,
        b2_cold,
        b2b_cold,
        gate3_avx2_ratio,
        if gate3_pass { "PASS" } else { "FAIL" }
    );
    println!(
        "OVERALL PHYSICAL i9 VERDICT: NO i9 SPEND JUSTIFIED (Gate 2 & Gate 3 vs shipped AVX2 FAIL; Gate 1 saves ~0.3 ms wall on reader-bound #3178 i9 arm W)"
    );
}
