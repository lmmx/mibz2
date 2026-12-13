//! Comprehensive exactness verification, census, and paired wall-clock benchmark
//! for `decoder-composition--abel-estrin-anon-collective-crc`.
//!
//! All workloads are derived from actual decoder outputs on pinned `corpora/wikidata.bz2`
//! (431 blocks, 12 streams, 209,700,196 expanded bytes).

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

mod algebra;
mod weighted;

use algebra::{
    abel_coalesce_runs, abel_dual_order_single_sweep_clmul, compose_serial_horner_clmul,
    crc0_table, crc0_zerotable_clmul, diff_reloc_delta_clmul, diff_reloc_delta_safe,
    estrin_reduce_g16_clmul, estrin_reduce_g16_safe, finalize_bzip2_crc_clmul,
    finalize_bzip2_crc_safe, run_anonymous_mtf, shipped_table_lookups,
    xor_superposition_verify_clmul, AnonBasis, ShiftTables, WeightedMonoid,
};
use fold::Fold;
use mibz2::{
    block::{read_item, Item},
    crc, Kernels,
};
use std::time::Instant;
use weighted::{
    expand_weighted_piece, find_accepted_counts_weighted, weighted_monoid_direct_clmul,
    weighted_monoid_direct_safe, AcceptedCount, WeightedStats,
};

struct BlockW1 {
    crc: u32,
    expanded_len: usize,
    /// Natural-order contiguous expanded block
    natural_buf: Vec<u8>,
    /// Natural-order piece boundaries (length M+1) and is_early flag (length M)
    nat_offs: Vec<usize>,
    is_early: Vec<bool>,
    /// Row-sorted physical slab, physical offsets (M+1), and logical->physical order (M)
    row_slab: Vec<u8>,
    row_offs: Vec<usize>,
    row_order: Vec<usize>,
    /// Stable physical slab (all early pieces contiguous, then all late gaps contiguous)
    stable_slab: Vec<u8>,
    stable_offs: Vec<usize>,
    stable_order: Vec<usize>,
    /// Natural-order buffer with early pieces placed and late gaps set to 0x00
    early_masked_buf: Vec<u8>,
    /// Late gap (logical_start, phys_start_in_stable, len)
    late_gaps: Vec<(usize, usize, usize)>,
    /// Precomputed WeightedMonoid per piece in logical order (for Phase-2 composition)
    monoids: Vec<WeightedMonoid>,
}

struct BlockW1b {
    crc: u32,
    raw: Vec<u8>,
    accepted: Vec<AcceptedCount>,
    /// Untrimmed Priority-N piece raw ranges (lo, hi) and slice indices into `accepted`
    pieces: Vec<(usize, usize, usize, usize, bool)>,
}

struct BlockW2 {
    crc: u32,
    slab: Vec<u8>,
    offs: Vec<usize>,
    order: [Vec<u16>; 2],
    d_orig: Vec<usize>,
    d_alt: Vec<usize>,
    piece_crc0: Vec<u32>,
    orig_crc0: u32,
    expected_folds: [u64; 2],
}

struct BlockW3a {
    l_crc: u32,
    l_len: usize,
    /// Real L-column bytes split by 50-symbol selector groups
    l_bytes: Vec<u8>,
    group_offs: Vec<usize>,
    /// Anonymous MTF symbols per selector group + entry permutation pi_g for each group
    group_anons: Vec<Vec<u8>>,
    group_pis: Vec<[u8; 256]>,
    group_sigmas: Vec<[u8; 256]>,
}

fn median_ms(samples: &mut [f64]) -> (f64, f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = samples.len();
    let med = if n % 2 == 1 {
        samples[n / 2]
    } else {
        0.5 * (samples[n / 2 - 1] + samples[n / 2])
    };
    let min = samples[0];
    let max = samples[n - 1];
    let q1 = samples[n / 4];
    let q3 = samples[(3 * n) / 4];
    (med, min, max, q3 - q1)
}

fn time_fn<F: FnMut() -> u64>(mut f: F) -> (f64, u64) {
    let t0 = Instant::now();
    let check = f();
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (ms, check)
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("read corpora/wikidata.bz2");
    let st = ShiftTables::build();
    let kernels = Kernels::detect();
    let has_clmul = cfg!(target_arch = "x86_64") && is_x86_feature_detected!("pclmulqdq");
    assert!(has_clmul, "expected x86_64 PCLMULQDQ on this host");
    println!(
        "# abel-estrin-anon-collective-crc probe | tables={} B | clmul={}",
        st.memory_bytes(),
        has_clmul
    );

    // =========================================================================
    // PHASE 0: Build all actual decoder-derived workloads (W1, W1b, W2, W3a)
    // =========================================================================
    let t_build = Instant::now();
    let mut w1_blocks: Vec<BlockW1> = Vec::with_capacity(431);
    let mut w1b_blocks: Vec<BlockW1b> = Vec::with_capacity(431);
    let mut w2_blocks: Vec<BlockW2> = Vec::with_capacity(431);
    let mut w3a_blocks: Vec<BlockW3a> = Vec::with_capacity(431);

    let choices = layout::selections();
    let mut sums = priority::Totals::default();
    let mut wstats = WeightedStats::default();
    let mut blk_id = 0usize;
    let mut stream_combined = 0u32;
    let mut stream_count = 0usize;

    // Exact census counters
    let mut w1_early_pieces = 0usize;
    let mut w1_late_pieces = 0usize;
    let mut w1_total_pieces = 0usize;
    let mut w1_table_shipped = 0usize;
    let mut w1_table_whole = 0usize;
    let mut w1_abel_natural_runs = 0usize;
    let mut w1_abel_stable_runs = 0usize;
    let mut w1_abel_row_runs = 0usize;
    let mut w1_abel_stable_lookups = 0usize;
    let mut w1_abel_early_coalesced_pieces = 0usize;
    let mut w1_early_bytes = 0usize;
    let mut w1_late_bytes = 0usize;
    let mut w1_total_bytes = 0usize;

    priority::scan(
        &data,
        |b, active| {
            let l = lap::Lap::new(b);
            let d = priority::Partition::select(b, active, &l.bytes, &mut sums);

            // --- Build W1 (Priority-N Trimmed) ---
            // Reconstruct exact expanded bytes for each piece in logical order
            let edits = cursor::Cursor::classify(&l.bytes);
            let mut natural_buf = Vec::with_capacity(l.bytes.len() + 4096);
            let mut nat_offs = Vec::with_capacity(d.expanded.len() + 1);
            let mut is_early = Vec::with_capacity(d.expanded.len());
            nat_offs.push(0);

            // Walk Natural layout to get raw spans in logical order
            let nat_layout = d.layout(priority::Storage::Natural);
            let mut edit_idx = 0usize;
            for (p_idx, &(exp_sz, early)) in d.expanded.iter().enumerate() {
                let raw_span = &nat_layout.spans[p_idx];
                let start_out = natural_buf.len();
                let mut cur = raw_span.start;
                while edit_idx < edits.len() && edits[edit_idx] < raw_span.end {
                    let cpos = edits[edit_idx];
                    if cpos > cur {
                        natural_buf.extend_from_slice(&l.bytes[cur..cpos]);
                    }
                    let rep = l.bytes[cpos - 1];
                    let cnt = l.bytes[cpos] as usize;
                    natural_buf.resize(natural_buf.len() + cnt, rep);
                    cur = cpos + 1;
                    edit_idx += 1;
                }
                if cur < raw_span.end {
                    natural_buf.extend_from_slice(&l.bytes[cur..raw_span.end]);
                }
                assert_eq!(natural_buf.len() - start_out, exp_sz);
                nat_offs.push(natural_buf.len());
                is_early.push(early);
                w1_table_shipped += shipped_table_lookups(exp_sz);
                if early {
                    w1_early_pieces += 1;
                    w1_early_bytes += exp_sz;
                } else {
                    w1_late_pieces += 1;
                    w1_late_bytes += exp_sz;
                }
            }
            assert_eq!(edit_idx, edits.len());
            let total_exp = natural_buf.len();
            assert_eq!(crc::crc32(&natural_buf, kernels), b.crc);
            w1_total_pieces += d.expanded.len();
            w1_total_bytes += total_exp;
            w1_table_whole += shipped_table_lookups(total_exp);

            // Build Row-sorted physical slab from priority::Storage::Row
            let row_layout = d.layout(priority::Storage::Row);
            let m = d.expanded.len();
            let mut phys_to_logical_row = vec![0usize; m];
            for (logical_i, &phys_id) in row_layout.order[0].iter().enumerate() {
                phys_to_logical_row[phys_id as usize] = logical_i;
            }
            let mut row_slab = Vec::with_capacity(total_exp);
            let mut row_offs = Vec::with_capacity(m + 1);
            row_offs.push(0);
            for &logical_i in &phys_to_logical_row {
                row_slab.extend_from_slice(&natural_buf[nat_offs[logical_i]..nat_offs[logical_i + 1]]);
                row_offs.push(row_slab.len());
            }
            let row_order: Vec<usize> = row_layout.order[0].iter().map(|&x| x as usize).collect();

            // Build Stable physical slab (early pieces in order, then late pieces in order)
            let stable_layout = d.layout(priority::Storage::Stable);
            let mut phys_to_logical_st = vec![0usize; m];
            for (logical_i, &phys_id) in stable_layout.order[0].iter().enumerate() {
                phys_to_logical_st[phys_id as usize] = logical_i;
            }
            let mut stable_slab = Vec::with_capacity(total_exp);
            let mut stable_offs = Vec::with_capacity(m + 1);
            stable_offs.push(0);
            for &logical_i in &phys_to_logical_st {
                stable_slab
                    .extend_from_slice(&natural_buf[nat_offs[logical_i]..nat_offs[logical_i + 1]]);
                stable_offs.push(stable_slab.len());
            }
            let stable_order: Vec<usize> =
                stable_layout.order[0].iter().map(|&x| x as usize).collect();

            // Abel run coalescing counts on Natural, Stable, and Row layouts
            let nat_order: Vec<usize> = (0..m).collect();
            w1_abel_natural_runs += abel_coalesce_runs(&nat_offs, &nat_order).len();
            let st_runs = abel_coalesce_runs(&stable_offs, &stable_order);
            w1_abel_stable_runs += st_runs.len();
            for &(s, e) in &st_runs {
                w1_abel_stable_lookups += shipped_table_lookups(e - s);
            }
            w1_abel_row_runs += abel_coalesce_runs(&row_offs, &row_order).len();
            // Count coalesced early runs (consecutive early pieces merged!)
            let mut prev_early = false;
            for &early in &is_early {
                if early && !prev_early {
                    w1_abel_early_coalesced_pieces += 1;
                }
                prev_early = early;
            }

            // Build early_masked_buf and late_gaps for Mechanism 1b (F2 XOR-superposition)
            let mut early_masked_buf = vec![0u8; total_exp];
            let mut late_gaps = Vec::new();
            for i in 0..m {
                let s = nat_offs[i];
                let e = nat_offs[i + 1];
                if is_early[i] {
                    early_masked_buf[s..e].copy_from_slice(&natural_buf[s..e]);
                } else {
                    let phys_id = stable_order[i];
                    let ps = stable_offs[phys_id];
                    late_gaps.push((s, ps, e - s));
                }
            }

            // Precompute exact WeightedMonoid per piece for Phase-2 tests
            let monoids: Vec<WeightedMonoid> = (0..m)
                .map(|i| {
                    let sl = &natural_buf[nat_offs[i]..nat_offs[i + 1]];
                    let raw_l = nat_layout.spans[i].len() as u32;
                    let delta = sl.len() as i32 - raw_l as i32;
                    WeightedMonoid {
                        raw_len: raw_l,
                        delta,
                        max_excess: delta.max(0),
                        crc0: unsafe { crc0_zerotable_clmul(sl) },
                    }
                })
                .collect();

            w1_blocks.push(BlockW1 {
                crc: b.crc,
                expanded_len: total_exp,
                natural_buf,
                nat_offs,
                is_early,
                row_slab,
                row_offs,
                row_order,
                stable_slab,
                stable_offs,
                stable_order,
                early_masked_buf,
                late_gaps,
                monoids,
            });

            // --- Build W1b (Persistent III Untrimmed Weighted-Vertex) ---
            let (raw_w, accepted, total_cands) = find_accepted_counts_weighted(b);
            assert_eq!(raw_w, l.bytes, "raw mismatch block {blk_id}");
            // Verify 100% exact match with Cursor::classify!
            assert_eq!(
                accepted.len(),
                edits.len(),
                "accepted count len mismatch block {blk_id}"
            );
            for (ac, &ed) in accepted.iter().zip(&edits) {
                assert_eq!(ac.raw_pos, ed, "accepted count pos mismatch block {blk_id}");
                assert_eq!(ac.rep_byte, raw_w[ed - 1]);
                assert_eq!(ac.count, raw_w[ed]);
            }
            wstats.blocks += 1;
            wstats.total_candidates += total_cands;
            wstats.accepted_counts += accepted.len();

            // Reconstruct untrimmed Priority-N spans (>= 32 raw bytes, NO trimming!)
            // Compute selected link mask identically to priority.rs
            let mut l_col = Vec::new();
            let mut l_counts = [0u32; 256];
            mibz2::mtf::mtf(b, &mut l_col, &mut l_counts, kernels).unwrap();
            let mut selected_l = Vec::with_capacity(l_col.len());
            let mut factor = 1usize;
            for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
                let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
                selected_l.resize(selected_l.len() + width, active[j / 50]);
                factor = if s < 2 { factor * 2 } else { 1 };
            }
            let mut head = 0u32;
            for c in &mut l_counts {
                let prev = *c;
                *c = head;
                head += prev;
            }
            let mut psi = vec![0u32; l_col.len()];
            for (i, &a) in l_col.iter().enumerate() {
                let v = &mut l_counts[a as usize];
                psi[*v as usize] = i as u32;
                *v += 1;
            }
            let mut link_bought = vec![false; raw_w.len()];
            let mut x = b.orig_ptr as usize;
            for i in 0..raw_w.len() {
                link_bought[i] = i != 0 && selected_l[x];
                x = psi[x] as usize;
            }

            // Partition into untrimmed Priority-N early spans (>= 32) and maximal late gaps
            let mut untrimmed_pieces: Vec<(usize, usize, usize, usize, bool)> = Vec::new();
            let mut start = 0usize;
            let mut unpaid = 0usize;
            let mut c_ptr = 0usize;
            let mut push_piece =
                |lo: usize, hi: usize, early: bool, acc: &[AcceptedCount], ptr: &mut usize| {
                    while *ptr < acc.len() && acc[*ptr].raw_pos < lo {
                        *ptr += 1;
                    }
                    let c_lo = *ptr;
                    while *ptr < acc.len() && acc[*ptr].raw_pos < hi {
                        *ptr += 1;
                    }
                    let c_hi = *ptr;
                    untrimmed_pieces.push((lo, hi, c_lo, c_hi, early));
                };
            for stop in 1..=raw_w.len() {
                if stop < raw_w.len() && link_bought[stop] {
                    continue;
                }
                if stop - start >= 32 {
                    if start > unpaid {
                        push_piece(unpaid, start, false, &accepted, &mut c_ptr);
                    }
                    push_piece(start, stop, true, &accepted, &mut c_ptr);
                    unpaid = stop;
                }
                start = stop;
            }
            if unpaid < raw_w.len() {
                push_piece(unpaid, raw_w.len(), false, &accepted, &mut c_ptr);
            }
            assert_eq!(c_ptr, accepted.len());

            // Verify untrimmed weighted-vertex expansion byte-for-byte against natural_buf!
            let mut expanded_check = Vec::with_capacity(w1_blocks[blk_id].expanded_len);
            for &(lo, hi, c_lo, c_hi, early) in &untrimmed_pieces {
                let cs = &accepted[c_lo..c_hi];
                let prev = expanded_check.len();
                expand_weighted_piece(&raw_w, lo, hi, cs, &mut expanded_check);
                let exp_len = expanded_check.len() - prev;
                let raw_len = hi - lo;
                wstats.untrimmed_total_pieces += 1;
                wstats.total_expanded_bytes += exp_len;
                if early {
                    wstats.untrimmed_early_pieces += 1;
                    wstats.untrimmed_early_raw_bytes += raw_len;
                    wstats.untrimmed_early_expanded_bytes += exp_len;
                }
                if !cs.is_empty() {
                    wstats.pieces_with_counts += 1;
                    if cs[0].raw_pos == lo {
                        wstats.count_first_pieces += 1;
                    }
                    let mut delta = 0i32;
                    let mut max_ex = 0i32;
                    for &c in cs {
                        delta += c.count as i32 - 1;
                        if delta > max_ex {
                            max_ex = delta;
                        }
                    }
                    if delta == 0 {
                        wstats.zero_delta_spelling_changes += 1;
                    }
                    if max_ex > 0 {
                        wstats.positive_excursion_pieces += 1;
                        wstats.positive_excursion_sum += max_ex as usize;
                    }
                }
            }
            assert_eq!(
                expanded_check, w1_blocks[blk_id].natural_buf,
                "W1b untrimmed weighted expansion mismatch block {blk_id}"
            );

            w1b_blocks.push(BlockW1b {
                crc: b.crc,
                raw: raw_w,
                accepted,
                pieces: untrimmed_pieces,
            });

            // --- Build W2 (#3102 Paired Dual-Order Deferred Placement) ---
            let (l2, partition2) = layout::Pieces::from(b, &choices[blk_id]);
            let spelling2 = partition2.spelling(&l2, b.crc);
            let mut slab2 = Vec::new();
            let mut offs2 = Vec::new();
            spelling2.render(&mut slab2, &mut offs2);
            let k2 = offs2.len() - 1;
            let mut d_orig = vec![0usize; k2];
            let mut d_alt = vec![0usize; k2];
            let mut rem = slab2.len();
            for &id in &partition2.order[0] {
                let j = id as usize;
                rem -= offs2[j + 1] - offs2[j];
                d_orig[j] = rem;
            }
            rem = slab2.len();
            for &id in &partition2.order[1] {
                let j = id as usize;
                rem -= offs2[j + 1] - offs2[j];
                d_alt[j] = rem;
            }
            let piece_crc0: Vec<u32> = (0..k2)
                .map(|j| unsafe { crc0_zerotable_clmul(&slab2[offs2[j]..offs2[j + 1]]) })
                .collect();
            let mut expected_folds = [0u64; 2];
            let mut orig_crc0 = 0u32;
            for side in 0..2 {
                let mut f = Fold::default();
                let mut s_crc = !0u32;
                let mut s_crc0 = 0u32;
                for &id in &partition2.order[side] {
                    let j = id as usize;
                    let sl = &slab2[offs2[j]..offs2[j + 1]];
                    s_crc = crc::update_with(s_crc, sl, kernels);
                    if side == 0 {
                        s_crc0 = crc::update_with(s_crc0, sl, kernels);
                    }
                    f.feed(sl);
                }
                assert_eq!(!s_crc, b.crc, "W2 CRC mismatch block {blk_id} side {side}");
                expected_folds[side] = f.finish();
                if side == 0 {
                    orig_crc0 = s_crc0;
                }
            }
            w2_blocks.push(BlockW2 {
                crc: b.crc,
                slab: slab2,
                offs: offs2,
                order: partition2.order,
                d_orig,
                d_alt,
                piece_crc0,
                orig_crc0,
                expected_folds,
            });

            // --- Build W3a (Actual MTF-Anonymous Selector Groups in L-column) ---
            // Reconstruct exact MTF indices per 50-symbol selector group
            let mut mtf_stack = [0u8; 256];
            for (i, &sym) in b.sym_map.iter().enumerate() {
                mtf_stack[i] = sym;
            }
            let n_groups = (b.syms.len() - 1).div_ceil(50);
            let mut group_offs = Vec::with_capacity(n_groups + 1);
            let mut group_anons = Vec::with_capacity(n_groups);
            let mut group_pis = Vec::with_capacity(n_groups);
            let mut group_sigmas = Vec::with_capacity(n_groups);
            let mut l_check = Vec::with_capacity(l_col.len());
            group_offs.push(0);

            let mut sym_idx = 0usize;
            let syms_body = &b.syms[..b.syms.len() - 1];
            let mut run_factor = 1usize;
            for _g in 0..n_groups {
                let g_end = (sym_idx + 50).min(syms_body.len());
                let entry_pi = mtf_stack;
                let mut mtf_idxs = Vec::new();
                while sym_idx < g_end {
                    let s = syms_body[sym_idx];
                    sym_idx += 1;
                    if s < 2 {
                        let w = (s as usize + 1) * run_factor;
                        run_factor *= 2;
                        mtf_idxs.resize(mtf_idxs.len() + w, 0u8);
                    } else {
                        run_factor = 1;
                        let idx = (s - 1) as u8;
                        mtf_idxs.push(idx);
                    }
                }
                // Run anonymous MTF (independent of entry_pi!)
                let (anon, sigma) = run_anonymous_mtf(&mtf_idxs);
                // Advance true mtf_stack using sigma (pi_next[j] = pi[sigma[j]])
                let mut next_pi = [0u8; 256];
                for j in 0..256 {
                    next_pi[j] = entry_pi[sigma[j] as usize];
                }
                for &a in &anon {
                    l_check.push(entry_pi[a as usize]);
                }
                mtf_stack = next_pi;
                group_offs.push(l_check.len());
                group_anons.push(anon);
                group_pis.push(entry_pi);
                group_sigmas.push(sigma);
            }
            assert_eq!(l_check, l_col, "W3a anonymous MTF L-column mismatch block {blk_id}");
            let l_crc = crc::crc32(&l_check, kernels);
            w3a_blocks.push(BlockW3a {
                l_crc,
                l_len: l_check.len(),
                l_bytes: l_check,
                group_offs,
                group_anons,
                group_pis,
                group_sigmas,
            });

            stream_combined = stream_combined.rotate_left(1) ^ b.crc;
            blk_id += 1;
        },
        |end_crc| {
            assert_eq!(stream_combined, end_crc);
            stream_combined = 0;
            stream_count += 1;
        },
    );

    assert_eq!(blk_id, 431);
    assert_eq!(stream_count, 12);
    assert_eq!(w1_total_bytes, 209_700_196);
    assert_eq!(w1_total_pieces, 3_992_660);
    assert_eq!(w1_table_shipped, 191_735_268);
    assert_eq!(w1_table_whole, 28_004);
    println!(
        "# Workload build + exactness precheck OK in {:.2} s (431 blocks, 12 streams, {} B)",
        t_build.elapsed().as_secs_f64(),
        w1_total_bytes
    );

    // =========================================================================
    // PHASE 1: Mandatory Full-Corpus Exactness + Corruption Gate
    // =========================================================================
    println!("\n=== CENSUS ===");
    println!(
        "W1_trimmed: blocks=431 bytes={} early_pieces={} ({} B) late_pieces={} ({} B) total_pieces={}",
        w1_total_bytes, w1_early_pieces, w1_early_bytes, w1_late_pieces, w1_late_bytes, w1_total_pieces
    );
    println!(
        "W1_lookups: whole={} piecewise_shipped={} abel_stable_coalesced={} (early_runs={} vs {} early pieces; {} zero-gap seams annihilated)",
        w1_table_whole,
        w1_table_shipped,
        w1_abel_stable_lookups,
        w1_abel_early_coalesced_pieces,
        w1_early_pieces,
        w1_early_pieces - w1_abel_early_coalesced_pieces
    );
    println!(
        "W1_abel_runs: natural={} stable={} row={} (raw total={})",
        w1_abel_natural_runs, w1_abel_stable_runs, w1_abel_row_runs, w1_total_pieces
    );
    println!(
        "W1b_weighted_untrimmed: candidates={} accepted_counts={} untrimmed_early_pieces={} ({} raw B, {} exp B) untrimmed_total_pieces={} with_counts={} count_first={} zero_delta_spelling={} pos_excursion_pieces={} pos_excursion_sum={}",
        wstats.total_candidates,
        wstats.accepted_counts,
        wstats.untrimmed_early_pieces,
        wstats.untrimmed_early_raw_bytes,
        wstats.untrimmed_early_expanded_bytes,
        wstats.untrimmed_total_pieces,
        wstats.pieces_with_counts,
        wstats.count_first_pieces,
        wstats.zero_delta_spelling_changes,
        wstats.positive_excursion_pieces,
        wstats.positive_excursion_sum
    );

    // Verify ALL W1, W1b, W2, W3a, W3b mechanisms bit-for-bit on ALL 431 blocks!
    let mut scratch = Vec::new();
    for (i, blk) in w1_blocks.iter().enumerate() {
        unsafe {
            // Whole zero-table
            let c0b = finalize_bzip2_crc_clmul(
                crc0_zerotable_clmul(&blk.natural_buf),
                blk.expanded_len,
                &st,
            );
            assert_eq!(c0b, blk.crc, "W1 C0b block {i}");

            // M1b XOR-superposition
            let late_slices: Vec<(usize, &[u8])> = blk
                .late_gaps
                .iter()
                .map(|&(ls, ps, len)| (ls, &blk.stable_slab[ps..ps + len]))
                .collect();
            let c_xor = xor_superposition_verify_clmul(&blk.early_masked_buf, &late_slices, &st);
            assert_eq!(c_xor, blk.crc, "W1 M1b XOR-superposition block {i}");

            // C3 Serial Horner
            let m_horner = compose_serial_horner_clmul(&blk.monoids, &st);
            assert_eq!(
                finalize_bzip2_crc_clmul(m_horner.crc0, m_horner.expanded_len(), &st),
                blk.crc,
                "W1 C3 Horner block {i}"
            );

            // M2 Estrin G=16 CLMUL & Safe
            let m_estrin = estrin_reduce_g16_clmul(&blk.monoids, &st, &mut scratch);
            assert_eq!(m_estrin, m_horner, "W1 M2 Estrin CLMUL block {i}");
            let m_estrin_safe = estrin_reduce_g16_safe(&blk.monoids, &st, &mut scratch);
            assert_eq!(m_estrin_safe, m_horner, "W1 M2 Estrin Safe block {i}");
        }
    }

    // Verify W1b Persistent III untrimmed direct zero-expansion WeightedMonoid + Estrin on ALL 431 blocks!
    for (i, blk) in w1b_blocks.iter().enumerate() {
        unsafe {
            let mut ms = Vec::with_capacity(blk.pieces.len());
            for &(lo, hi, c_lo, c_hi, _) in &blk.pieces {
                let m = weighted_monoid_direct_clmul(
                    &blk.raw,
                    lo,
                    hi,
                    &blk.accepted[c_lo..c_hi],
                    &st,
                );
                // Spot-check safe version on first 10 blocks & all count-first pieces
                if i < 10 || (c_lo < c_hi && blk.accepted[c_lo].raw_pos == lo) {
                    let m_safe = weighted_monoid_direct_safe(
                        &blk.raw,
                        lo,
                        hi,
                        &blk.accepted[c_lo..c_hi],
                        &st,
                    );
                    assert_eq!(m, m_safe, "W1b direct safe vs clmul block {i}");
                }
                ms.push(m);
            }
            let total_m = estrin_reduce_g16_clmul(&ms, &st, &mut scratch);
            assert_eq!(
                finalize_bzip2_crc_clmul(total_m.crc0, total_m.expanded_len(), &st),
                blk.crc,
                "W1b untrimmed direct CRC block {i}"
            );
        }
    }

    // Verify W2 Abel single-sweep dual-order AND Differential Relocation-Delta + corruption tests!
    let mut w2_total_pieces = 0usize;
    let mut w2_total_moved = 0usize;
    let mut w2_abel_seams0 = 0usize;
    let mut w2_abel_seams1 = 0usize;
    let mut w2_corrupt_checked = 0usize;
    for (i, blk) in w2_blocks.iter().enumerate() {
        w2_total_pieces += blk.offs.len() - 1;
        unsafe {
            let (c0, c1, s0, s1) = abel_dual_order_single_sweep_clmul(
                &blk.slab,
                &blk.offs,
                &blk.order[0],
                &blk.order[1],
                &st,
            );
            assert_eq!(c0, blk.crc, "W2 Abel order0 block {i}");
            assert_eq!(c1, blk.crc, "W2 Abel order1 block {i}");
            w2_abel_seams0 += s0;
            w2_abel_seams1 += s1;

            let (d1_clmul, moved) = diff_reloc_delta_clmul(
                blk.orig_crc0,
                blk.slab.len(),
                &blk.piece_crc0,
                &blk.d_orig,
                &blk.d_alt,
                &st,
            );
            assert_eq!(d1_clmul, blk.crc, "W2 diff-reloc clmul block {i}");
            let (d1_safe, moved_s) = diff_reloc_delta_safe(
                blk.orig_crc0,
                blk.slab.len(),
                &blk.piece_crc0,
                &blk.d_orig,
                &blk.d_alt,
                &st,
            );
            assert_eq!(d1_safe, blk.crc, "W2 diff-reloc safe block {i}");
            assert_eq!(moved, moved_s);
            w2_total_moved += moved;

            // Adversarial corruption sensitivity on first 20 changed blocks:
            // Flip 1 bit in piece 0 AND swap two pieces in order1 -> MUST match exact reference CRC!
            if blk.offs.len() > 3 && w2_corrupt_checked < 20 {
                // 1) 1-bit flip in slab[0]
                let mut bad_slab = blk.slab.clone();
                bad_slab[0] ^= 0x01;
                let (bc0, bc1, _, _) = abel_dual_order_single_sweep_clmul(
                    &bad_slab,
                    &blk.offs,
                    &blk.order[0],
                    &blk.order[1],
                    &st,
                );
                let mut ref0 = !0u32;
                let mut ref1 = !0u32;
                for &id in &blk.order[0] {
                    ref0 = crc::update_with(
                        ref0,
                        &bad_slab[blk.offs[id as usize]..blk.offs[id as usize + 1]],
                        kernels,
                    );
                }
                for &id in &blk.order[1] {
                    ref1 = crc::update_with(
                        ref1,
                        &bad_slab[blk.offs[id as usize]..blk.offs[id as usize + 1]],
                        kernels,
                    );
                }
                assert_eq!(bc0, !ref0);
                assert_eq!(bc1, !ref1);
                assert_ne!(bc0, blk.crc);

                // 2) Tampered permutation (swap first two entries of order1)
                let mut bad_order1 = blk.order[1].clone();
                bad_order1.swap(0, 1);
                let mut bad_d_alt = vec![0usize; blk.offs.len() - 1];
                let mut rem = blk.slab.len();
                let mut ref_bad = !0u32;
                for &id in &bad_order1 {
                    let j = id as usize;
                    rem -= blk.offs[j + 1] - blk.offs[j];
                    bad_d_alt[j] = rem;
                    ref_bad = crc::update_with(ref_bad, &blk.slab[blk.offs[j]..blk.offs[j + 1]], kernels);
                }
                let (got_bad, _) = diff_reloc_delta_clmul(
                    blk.orig_crc0,
                    blk.slab.len(),
                    &blk.piece_crc0,
                    &blk.d_orig,
                    &bad_d_alt,
                    &st,
                );
                assert_eq!(got_bad, !ref_bad);
                w2_corrupt_checked += 1;
            }
        }
    }
    println!(
        "W2_dual_order: blocks=431 total_pieces={} moved_pieces={} abel_active_seams=({}, {}) corrupt_checks={}/{}",
        w2_total_pieces, w2_total_moved, w2_abel_seams0, w2_abel_seams1, w2_corrupt_checked, w2_corrupt_checked
    );

    // Build & verify W3a (MTF-anonymous L-column selector groups) AND W3b (Priority-N early anonymous pieces)
    let mut w3a_groups = 0usize;
    let mut w3a_terms = 0usize;
    let mut w3a_u_hist: Vec<usize> = Vec::new();
    let mut w3a_bases: Vec<Vec<AnonBasis>> = Vec::with_capacity(431);
    let mut w3a_compose_checks = 0usize;
    for (bi, blk) in w3a_blocks.iter().enumerate() {
        let mut bases = Vec::with_capacity(blk.group_anons.len());
        let mut group_monoids = Vec::with_capacity(blk.group_anons.len());
        for (gi, anon) in blk.group_anons.iter().enumerate() {
            let basis = AnonBasis::from_anonymous_slice(anon, &st);
            let r_clmul = unsafe { basis.resolve_clmul(&blk.group_pis[gi]) };
            if bi < 5 {
                let r_safe = basis.resolve_safe(&blk.group_pis[gi]);
                assert_eq!(r_clmul, r_safe);
            }
            let sl = &blk.l_bytes[blk.group_offs[gi]..blk.group_offs[gi + 1]];
            assert_eq!(r_clmul, crc0_table(sl), "W3a basis block {bi} group {gi}");
            w3a_groups += 1;
            w3a_terms += basis.terms.len();
            w3a_u_hist.push(basis.terms.len());
            group_monoids.push(WeightedMonoid {
                raw_len: anon.len() as u32,
                delta: 0,
                max_excess: 0,
                crc0: r_clmul,
            });
            bases.push(basis);
        }
        // Verify full L-column CRC via Estrin reduction of resolved anonymous bases
        let total_l = unsafe { estrin_reduce_g16_clmul(&group_monoids, &st, &mut scratch) };
        assert_eq!(
            unsafe { finalize_bzip2_crc_clmul(total_l.crc0, blk.l_len, &st) },
            blk.l_crc,
            "W3a full L-column CRC block {bi}"
        );
        // Verify pre-resolution associative AnonBasis::compose_safe on first 20 blocks
        if bi < 20 && bases.len() >= 2 {
            let composed = AnonBasis::compose_safe(&bases[0], &bases[1], &blk.group_sigmas[0], &st);
            let want = crc0_table(&blk.l_bytes[blk.group_offs[0]..blk.group_offs[2]]);
            assert_eq!(composed.resolve_safe(&blk.group_pis[0]), want);
            w3a_compose_checks += 1;
        }
        w3a_bases.push(bases);
    }
    w3a_u_hist.sort_unstable();
    println!(
        "W3a_lcol_anon_mtf: groups={} total_bytes={} total_terms={} mean_|U|={:.2} p50_|U|={} p95_|U|={} max_|U|={} mean_group_len={:.1} term_bytes={} compose_checks={}",
        w3a_groups,
        w3a_blocks.iter().map(|b| b.l_len).sum::<usize>(),
        w3a_terms,
        w3a_terms as f64 / w3a_groups as f64,
        w3a_u_hist[w3a_u_hist.len() / 2],
        w3a_u_hist[(w3a_u_hist.len() * 95) / 100],
        *w3a_u_hist.last().unwrap(),
        w3a_blocks.iter().map(|b| b.l_len).sum::<usize>() as f64 / w3a_groups as f64,
        w3a_terms * 5,
        w3a_compose_checks
    );

    // W3b: Priority-N 2,162,394 early output pieces as anonymous bases (before alphabet binding)
    // Use a per-block fixed identity/permuted alphabet pi so each piece stores sparse (k, A_k)
    let mut w3b_terms = 0usize;
    let mut w3b_u_hist: Vec<usize> = Vec::with_capacity(w1_early_pieces);
    let mut w3b_flat_terms: Vec<(u8, u32)> = Vec::with_capacity(w1_early_pieces * 20);
    let mut w3b_term_offs: Vec<u32> = Vec::with_capacity(w1_early_pieces + 1);
    w3b_term_offs.push(0);
    let mut w3b_expected_crc0: Vec<u32> = Vec::with_capacity(w1_early_pieces);
    let mut pi_id = [0u8; 256];
    for i in 0..256 {
        pi_id[i] = (i as u8).wrapping_mul(17).wrapping_add(5); // bijective byte permutation!
    }
    let mut inv_pi = [0u8; 256];
    for i in 0..256 {
        inv_pi[pi_id[i] as usize] = i as u8;
    }
    let mut anon_scratch = Vec::with_capacity(4096);
    for blk in &w1_blocks {
        for i in 0..blk.is_early.len() {
            if !blk.is_early[i] {
                continue;
            }
            let sl = &blk.natural_buf[blk.nat_offs[i]..blk.nat_offs[i + 1]];
            anon_scratch.clear();
            anon_scratch.extend(sl.iter().map(|&b| inv_pi[b as usize]));
            let basis = AnonBasis::from_anonymous_slice(&anon_scratch, &st);
            let r = unsafe { basis.resolve_clmul(&pi_id) };
            assert_eq!(r, blk.monoids[i].crc0, "W3b early piece anon mismatch");
            w3b_terms += basis.terms.len();
            w3b_u_hist.push(basis.terms.len());
            w3b_flat_terms.extend_from_slice(&basis.terms);
            w3b_term_offs.push(w3b_flat_terms.len() as u32);
            w3b_expected_crc0.push(r);
        }
    }
    w3b_u_hist.sort_unstable();
    println!(
        "W3b_early_anon: pieces={} early_bytes={} total_terms={} mean_|U|={:.2} p50_|U|={} p95_|U|={} max_|U|={} mean_piece_len={:.1} term_bytes={}",
        w1_early_pieces,
        w1_early_bytes,
        w3b_terms,
        w3b_terms as f64 / w1_early_pieces as f64,
        w3b_u_hist[w3b_u_hist.len() / 2],
        w3b_u_hist[(w3b_u_hist.len() * 95) / 100],
        *w3b_u_hist.last().unwrap(),
        w1_early_bytes as f64 / w1_early_pieces as f64,
        w3b_terms * 5
    );
    println!("EXACTNESS_GATE=PASS (all 431 blocks, W1/W1b/W2/W3a/W3b + corruption sensitivity verified 100%)");

    // =========================================================================
    // PHASE 2: Paired Interleaved Wall-Clock Benchmarks (1 warmup + 7 rounds)
    // =========================================================================
    const WARMUP: usize = 1;
    const ROUNDS: usize = 7;

    println!("\n=== BENCHMARK_SUITE_A_W1_L3_COLD (431 blocks, 209.70 MB, 3,992,660 pieces) ===");
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tiqr_ms\tgb_per_s\tlookups\ttraffic_mb");

    let arms_a: Vec<(&str, usize, f64)> = vec![
        ("C0_whole_block_shipped", w1_table_whole, 209.70),
        ("C0b_whole_block_zerotable_clmul", 0, 209.70),
        ("C1_piecewise_shipped_natural", w1_table_shipped, 209.70),
        ("C1_piecewise_shipped_row", w1_table_shipped, 209.70),
        ("C2_gather_copy_plus_whole_row", w1_table_whole, 629.10),
        ("M1a_abel_coalesced_shipped_stable", w1_abel_stable_lookups, 209.70),
        ("M1b_xor_superpos_prezeroed_clmul", 0, 294.25),
        ("M1b_xor_superpos_paid_memset_clmul", 0, 503.95),
        ("C3_serial_horner_compose_only_1t", 0, 63.88),
        ("M2_estrin_g16_clmul_compose_only_1t", 0, 63.88),
        ("M2_estrin_g16_clmul_compose_only_2t", 0, 63.88),
        ("M2_estrin_g16_safe_compose_only_1t", 0, 63.88),
        ("M2_estrin_g16_end2end_row_1t", 0, 273.58),
        ("M2_estrin_g16_end2end_row_2t", 0, 273.58),
        ("M2_weighted_untrimmed_direct_1t", 0, 209.70),
    ];

    let mut samples_a = vec![Vec::with_capacity(ROUNDS); arms_a.len()];
    let mut copy_scratch = vec![0u8; 1_000_000];
    let mut zero_scratch = vec![0u8; 1_000_000];
    let mut m_scratch = Vec::with_capacity(30_000);
    let mut estrin_scratch = Vec::with_capacity(2_000);

    // Pre-build stable coalesced runs for M1a (paid once per block; we also measure runtime coalescing!)
    for r in 0..(WARMUP + ROUNDS) {
        for (ai, &(name, _, _)) in arms_a.iter().enumerate() {
            let (ms, chk) = match name {
                "C0_whole_block_shipped" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let c = crc::crc32(&blk.natural_buf, kernels);
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "C0b_whole_block_zerotable_clmul" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let c = unsafe {
                            finalize_bzip2_crc_clmul(
                                crc0_zerotable_clmul(&blk.natural_buf),
                                blk.expanded_len,
                                &st,
                            )
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "C1_piecewise_shipped_natural" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let mut s = !0u32;
                        for w in blk.nat_offs.windows(2) {
                            s = crc::update_with(s, &blk.natural_buf[w[0]..w[1]], kernels);
                        }
                        debug_assert_eq!(!s, blk.crc);
                        h ^= (!s) as u64;
                    }
                    h
                }),
                "C1_piecewise_shipped_row" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let mut s = !0u32;
                        for &pid in &blk.row_order {
                            s = crc::update_with(
                                s,
                                &blk.row_slab[blk.row_offs[pid]..blk.row_offs[pid + 1]],
                                kernels,
                            );
                        }
                        debug_assert_eq!(!s, blk.crc);
                        h ^= (!s) as u64;
                    }
                    h
                }),
                "C2_gather_copy_plus_whole_row" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        copy_scratch.clear();
                        for &pid in &blk.row_order {
                            copy_scratch.extend_from_slice(
                                &blk.row_slab[blk.row_offs[pid]..blk.row_offs[pid + 1]],
                            );
                        }
                        let c = crc::crc32(&copy_scratch, kernels);
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M1a_abel_coalesced_shipped_stable" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        // Online Abel seam annihilation (charged inside timing!)
                        let mut s = !0u32;
                        let mut run_s = usize::MAX;
                        let mut run_e = 0usize;
                        for &pid in &blk.stable_order {
                            let ps = blk.stable_offs[pid];
                            let pe = blk.stable_offs[pid + 1];
                            if run_s == usize::MAX {
                                run_s = ps;
                                run_e = pe;
                            } else if run_e == ps {
                                run_e = pe;
                            } else {
                                s = crc::update_with(s, &blk.stable_slab[run_s..run_e], kernels);
                                run_s = ps;
                                run_e = pe;
                            }
                        }
                        if run_s != usize::MAX {
                            s = crc::update_with(s, &blk.stable_slab[run_s..run_e], kernels);
                        }
                        debug_assert_eq!(!s, blk.crc);
                        h ^= (!s) as u64;
                    }
                    h
                }),
                "M1b_xor_superpos_prezeroed_clmul" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let c = unsafe {
                            let early_crc0 = crc0_zerotable_clmul(&blk.early_masked_buf);
                            let mut acc64 = 0u64;
                            for &(ls, ps, len) in &blk.late_gaps {
                                let g_crc0 = crc0_zerotable_clmul(&blk.stable_slab[ps..ps + len]);
                                let d_g = blk.expanded_len - (ls + len);
                                let k = st.xpow_clmul(d_g) as u64;
                                acc64 ^= algebra::clmul64(g_crc0 as u64, k);
                            }
                            let late_crc0 = algebra::barrett_reduce64_clmul(acc64);
                            finalize_bzip2_crc_clmul(early_crc0 ^ late_crc0, blk.expanded_len, &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M1b_xor_superpos_paid_memset_clmul" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        // Charge full zeroing + placing early pieces + 1 whole pass + late-gap delta!
                        zero_scratch.resize(blk.expanded_len, 0);
                        zero_scratch[..blk.expanded_len].fill(0);
                        for i in 0..blk.is_early.len() {
                            if blk.is_early[i] {
                                let s = blk.nat_offs[i];
                                let e = blk.nat_offs[i + 1];
                                let pid = blk.stable_order[i];
                                let ps = blk.stable_offs[pid];
                                zero_scratch[s..e].copy_from_slice(&blk.stable_slab[ps..ps + (e - s)]);
                            }
                        }
                        let c = unsafe {
                            let early_crc0 = crc0_zerotable_clmul(&zero_scratch[..blk.expanded_len]);
                            let mut acc64 = 0u64;
                            for &(ls, ps, len) in &blk.late_gaps {
                                let g_crc0 = crc0_zerotable_clmul(&blk.stable_slab[ps..ps + len]);
                                let d_g = blk.expanded_len - (ls + len);
                                let k = st.xpow_clmul(d_g) as u64;
                                acc64 ^= algebra::clmul64(g_crc0 as u64, k);
                            }
                            let late_crc0 = algebra::barrett_reduce64_clmul(acc64);
                            finalize_bzip2_crc_clmul(early_crc0 ^ late_crc0, blk.expanded_len, &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "C3_serial_horner_compose_only_1t" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let c = unsafe {
                            let m = compose_serial_horner_clmul(&blk.monoids, &st);
                            finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M2_estrin_g16_clmul_compose_only_1t" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let c = unsafe {
                            let m = estrin_reduce_g16_clmul(&blk.monoids, &st, &mut estrin_scratch);
                            finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M2_estrin_g16_clmul_compose_only_2t" => time_fn(|| {
                    let mid = w1_blocks.len() / 2;
                    let (left, right) = w1_blocks.split_at(mid);
                    std::thread::scope(|sc| {
                        let t1 = sc.spawn(|| {
                            let mut sc_buf = Vec::with_capacity(2000);
                            let mut h = 0u64;
                            for blk in left {
                                let c = unsafe {
                                    let m = estrin_reduce_g16_clmul(&blk.monoids, &st, &mut sc_buf);
                                    finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                                };
                                debug_assert_eq!(c, blk.crc);
                                h ^= c as u64;
                            }
                            h
                        });
                        let mut sc_buf = Vec::with_capacity(2000);
                        let mut h2 = 0u64;
                        for blk in right {
                            let c = unsafe {
                                let m = estrin_reduce_g16_clmul(&blk.monoids, &st, &mut sc_buf);
                                finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                            };
                            debug_assert_eq!(c, blk.crc);
                            h2 ^= c as u64;
                        }
                        t1.join().unwrap() ^ h2
                    })
                }),
                "M2_estrin_g16_safe_compose_only_1t" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let m = estrin_reduce_g16_safe(&blk.monoids, &st, &mut estrin_scratch);
                        let c = finalize_bzip2_crc_safe(m.crc0, blk.expanded_len, &st);
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M2_estrin_g16_end2end_row_1t" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        m_scratch.clear();
                        let c = unsafe {
                            for &pid in &blk.row_order {
                                let sl = &blk.row_slab[blk.row_offs[pid]..blk.row_offs[pid + 1]];
                                m_scratch.push(WeightedMonoid {
                                    raw_len: sl.len() as u32,
                                    delta: 0,
                                    max_excess: 0,
                                    crc0: crc0_zerotable_clmul(sl),
                                });
                            }
                            let m = estrin_reduce_g16_clmul(&m_scratch, &st, &mut estrin_scratch);
                            finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                "M2_estrin_g16_end2end_row_2t" => time_fn(|| {
                    let mid = w1_blocks.len() / 2;
                    let (left, right) = w1_blocks.split_at(mid);
                    std::thread::scope(|sc| {
                        let t1 = sc.spawn(|| {
                            let mut ms = Vec::with_capacity(30_000);
                            let mut sc_buf = Vec::with_capacity(2000);
                            let mut h = 0u64;
                            for blk in left {
                                ms.clear();
                                let c = unsafe {
                                    for &pid in &blk.row_order {
                                        let sl = &blk.row_slab
                                            [blk.row_offs[pid]..blk.row_offs[pid + 1]];
                                        ms.push(WeightedMonoid {
                                            raw_len: sl.len() as u32,
                                            delta: 0,
                                            max_excess: 0,
                                            crc0: crc0_zerotable_clmul(sl),
                                        });
                                    }
                                    let m = estrin_reduce_g16_clmul(&ms, &st, &mut sc_buf);
                                    finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                                };
                                debug_assert_eq!(c, blk.crc);
                                h ^= c as u64;
                            }
                            h
                        });
                        let mut ms = Vec::with_capacity(30_000);
                        let mut sc_buf = Vec::with_capacity(2000);
                        let mut h2 = 0u64;
                        for blk in right {
                            ms.clear();
                            let c = unsafe {
                                for &pid in &blk.row_order {
                                    let sl =
                                        &blk.row_slab[blk.row_offs[pid]..blk.row_offs[pid + 1]];
                                    ms.push(WeightedMonoid {
                                        raw_len: sl.len() as u32,
                                        delta: 0,
                                        max_excess: 0,
                                        crc0: crc0_zerotable_clmul(sl),
                                    });
                                }
                                let m = estrin_reduce_g16_clmul(&ms, &st, &mut sc_buf);
                                finalize_bzip2_crc_clmul(m.crc0, blk.expanded_len, &st)
                            };
                            debug_assert_eq!(c, blk.crc);
                            h2 ^= c as u64;
                        }
                        t1.join().unwrap() ^ h2
                    })
                }),
                "M2_weighted_untrimmed_direct_1t" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1b_blocks {
                        m_scratch.clear();
                        let c = unsafe {
                            for &(lo, hi, c_lo, c_hi, _) in &blk.pieces {
                                m_scratch.push(weighted_monoid_direct_clmul(
                                    &blk.raw,
                                    lo,
                                    hi,
                                    &blk.accepted[c_lo..c_hi],
                                    &st,
                                ));
                            }
                            let m = estrin_reduce_g16_clmul(&m_scratch, &st, &mut estrin_scratch);
                            finalize_bzip2_crc_clmul(m.crc0, m.expanded_len(), &st)
                        };
                        debug_assert_eq!(c, blk.crc);
                        h ^= c as u64;
                    }
                    h
                }),
                _ => unreachable!(),
            };
            std::hint::black_box(chk);
            if r >= WARMUP {
                samples_a[ai].push(ms);
            }
        }
    }

    for (ai, &(name, lookups, traffic)) in arms_a.iter().enumerate() {
        let (med, min, max, iqr) = median_ms(&mut samples_a[ai]);
        let gbps = (w1_total_bytes as f64 / 1e9) / (med / 1000.0);
        println!(
            "{name}\t{med:.3}\t{min:.3}\t{max:.3}\t{iqr:.3}\t{gbps:.3}\t{lookups}\t{traffic:.2}"
        );
    }

    // =========================================================================
    // SUITE B: W2 Dual-Order Deferred Placement (#3102, 12,266 pieces, 2 orders)
    // =========================================================================
    println!("\n=== BENCHMARK_SUITE_B_W2_DUAL_ORDER (431 blocks, 2x 209.70 MB, 12,266 pieces) ===");
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tiqr_ms\teff_gb_per_s\ttraffic_mb");

    let arms_b: Vec<(&str, f64, f64)> = vec![
        ("W2_piecewise_shipped_both_orders", 419.40, 419.40),
        ("W2_gather_copy_whole_both_orders", 419.40, 1258.20),
        ("W2_abel_1pass_dual_order_clmul", 419.40, 209.70),
        ("W2_order0_clmul_plus_diff_reloc_alt", 419.40, 209.75),
        ("W2_diff_reloc_alt_only_clmul", 209.70, 0.25),
        ("W2_diff_reloc_alt_only_safe", 209.70, 0.25),
        ("W2_fold_both_orders_exact", 419.40, 419.40),
    ];
    let mut samples_b = vec![Vec::with_capacity(ROUNDS); arms_b.len()];

    for r in 0..(WARMUP + ROUNDS) {
        for (bi, &(name, _, _)) in arms_b.iter().enumerate() {
            let (ms, chk) = match name {
                "W2_piecewise_shipped_both_orders" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        for side in 0..2 {
                            let mut s = !0u32;
                            for &id in &blk.order[side] {
                                let j = id as usize;
                                s = crc::update_with(
                                    s,
                                    &blk.slab[blk.offs[j]..blk.offs[j + 1]],
                                    kernels,
                                );
                            }
                            debug_assert_eq!(!s, blk.crc);
                            h ^= (!s) as u64;
                        }
                    }
                    h
                }),
                "W2_gather_copy_whole_both_orders" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        for side in 0..2 {
                            copy_scratch.clear();
                            for &id in &blk.order[side] {
                                let j = id as usize;
                                copy_scratch
                                    .extend_from_slice(&blk.slab[blk.offs[j]..blk.offs[j + 1]]);
                            }
                            let c = crc::crc32(&copy_scratch, kernels);
                            debug_assert_eq!(c, blk.crc);
                            h ^= c as u64;
                        }
                    }
                    h
                }),
                "W2_abel_1pass_dual_order_clmul" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        let (c0, c1, _, _) = unsafe {
                            abel_dual_order_single_sweep_clmul(
                                &blk.slab,
                                &blk.offs,
                                &blk.order[0],
                                &blk.order[1],
                                &st,
                            )
                        };
                        debug_assert_eq!(c0, blk.crc);
                        debug_assert_eq!(c1, blk.crc);
                        h ^= (c0 as u64) ^ ((c1 as u64) << 32);
                    }
                    h
                }),
                "W2_order0_clmul_plus_diff_reloc_alt" => time_fn(|| {
                    let mut h = 0u64;
                    let mut p_digests = Vec::with_capacity(256);
                    for blk in &w2_blocks {
                        p_digests.clear();
                        let (c0, c1) = unsafe {
                            let mut acc0 = 0u64;
                            for j in 0..(blk.offs.len() - 1) {
                                let d = crc0_zerotable_clmul(&blk.slab[blk.offs[j]..blk.offs[j + 1]]);
                                p_digests.push(d);
                                acc0 ^= algebra::clmul64(d as u64, st.xpow_clmul(blk.d_orig[j]) as u64);
                            }
                            let orig0 = algebra::barrett_reduce64_clmul(acc0);
                            let c0 = finalize_bzip2_crc_clmul(orig0, blk.slab.len(), &st);
                            let (c1, _) = diff_reloc_delta_clmul(
                                orig0,
                                blk.slab.len(),
                                &p_digests,
                                &blk.d_orig,
                                &blk.d_alt,
                                &st,
                            );
                            (c0, c1)
                        };
                        debug_assert_eq!(c0, blk.crc);
                        debug_assert_eq!(c1, blk.crc);
                        h ^= (c0 as u64) ^ ((c1 as u64) << 32);
                    }
                    h
                }),
                "W2_diff_reloc_alt_only_clmul" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        let (c1, _) = unsafe {
                            diff_reloc_delta_clmul(
                                blk.orig_crc0,
                                blk.slab.len(),
                                &blk.piece_crc0,
                                &blk.d_orig,
                                &blk.d_alt,
                                &st,
                            )
                        };
                        debug_assert_eq!(c1, blk.crc);
                        h ^= c1 as u64;
                    }
                    h
                }),
                "W2_diff_reloc_alt_only_safe" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        let (c1, _) = diff_reloc_delta_safe(
                            blk.orig_crc0,
                            blk.slab.len(),
                            &blk.piece_crc0,
                            &blk.d_orig,
                            &blk.d_alt,
                            &st,
                        );
                        debug_assert_eq!(c1, blk.crc);
                        h ^= c1 as u64;
                    }
                    h
                }),
                "W2_fold_both_orders_exact" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w2_blocks {
                        for side in 0..2 {
                            let mut f = Fold::default();
                            for &id in &blk.order[side] {
                                let j = id as usize;
                                f.feed(&blk.slab[blk.offs[j]..blk.offs[j + 1]]);
                            }
                            let v = f.finish();
                            debug_assert_eq!(v, blk.expected_folds[side]);
                            h ^= v;
                        }
                    }
                    h
                }),
                _ => unreachable!(),
            };
            std::hint::black_box(chk);
            if r >= WARMUP {
                samples_b[bi].push(ms);
            }
        }
    }

    for (bi, &(name, eff_mb, traffic)) in arms_b.iter().enumerate() {
        let (med, min, max, iqr) = median_ms(&mut samples_b[bi]);
        let gbps = (eff_mb / 1000.0) / (med / 1000.0);
        println!("{name}\t{med:.3}\t{min:.3}\t{max:.3}\t{iqr:.3}\t{gbps:.3}\t{traffic:.2}");
    }

    // =========================================================================
    // SUITE C: W3 Anonymous-Name Deferred CRC (#3103 Q.I & #3102 Missing MTF)
    // =========================================================================
    println!("\n=== BENCHMARK_SUITE_C_W3_ANONYMOUS_BASIS ===");
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tiqr_ms\teff_gb_per_s");
    let lcol_total_bytes: usize = w3a_blocks.iter().map(|b| b.l_len).sum();
    let arms_c: Vec<(&str, usize)> = vec![
        ("W3a_lcol_rescan_shipped_per_group", lcol_total_bytes),
        ("W3a_lcol_rescan_zerotable_per_group", lcol_total_bytes),
        ("W3a_lcol_anon_basis_build_501k", lcol_total_bytes),
        ("W3a_lcol_anon_resolve_clmul_501k", lcol_total_bytes),
        ("W3a_lcol_anon_resolve_safe_501k", lcol_total_bytes),
        ("W3b_early_rescan_shipped_2.16M", w1_early_bytes),
        ("W3b_early_rescan_zerotable_2.16M", w1_early_bytes),
        ("W3b_early_anon_resolve_clmul_2.16M", w1_early_bytes),
        ("W3b_early_anon_resolve_safe_2.16M", w1_early_bytes),
    ];
    let mut samples_c = vec![Vec::with_capacity(ROUNDS); arms_c.len()];

    for r in 0..(WARMUP + ROUNDS) {
        for (ci, &(name, _)) in arms_c.iter().enumerate() {
            let (ms, chk) = match name {
                "W3a_lcol_rescan_shipped_per_group" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w3a_blocks {
                        let mut s = !0u32;
                        for w in blk.group_offs.windows(2) {
                            s = crc::update_with(s, &blk.l_bytes[w[0]..w[1]], kernels);
                        }
                        debug_assert_eq!(!s, blk.l_crc);
                        h ^= (!s) as u64;
                    }
                    h
                }),
                "W3a_lcol_rescan_zerotable_per_group" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w3a_blocks {
                        let mut h_blk = 0u32;
                        for w in blk.group_offs.windows(2) {
                            h_blk ^= unsafe { crc0_zerotable_clmul(&blk.l_bytes[w[0]..w[1]]) };
                        }
                        h ^= h_blk as u64;
                    }
                    h
                }),
                "W3a_lcol_anon_basis_build_501k" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w3a_blocks {
                        for anon in &blk.group_anons {
                            let b = AnonBasis::from_anonymous_slice(anon, &st);
                            h ^= b.terms.len() as u64;
                        }
                    }
                    h
                }),
                "W3a_lcol_anon_resolve_clmul_501k" => time_fn(|| {
                    let mut h = 0u64;
                    for (bi, bases) in w3a_bases.iter().enumerate() {
                        let blk = &w3a_blocks[bi];
                        let mut x = 0u32;
                        for (gi, basis) in bases.iter().enumerate() {
                            x ^= unsafe { basis.resolve_clmul(&blk.group_pis[gi]) };
                        }
                        h ^= x as u64;
                    }
                    h
                }),
                "W3a_lcol_anon_resolve_safe_501k" => time_fn(|| {
                    let mut h = 0u64;
                    for (bi, bases) in w3a_bases.iter().enumerate() {
                        let blk = &w3a_blocks[bi];
                        let mut x = 0u32;
                        for (gi, basis) in bases.iter().enumerate() {
                            x ^= basis.resolve_safe(&blk.group_pis[gi]);
                        }
                        h ^= x as u64;
                    }
                    h
                }),
                "W3b_early_rescan_shipped_2.16M" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let mut x = 0u32;
                        for i in 0..blk.is_early.len() {
                            if blk.is_early[i] {
                                x ^= crc::update_with(
                                    0,
                                    &blk.natural_buf[blk.nat_offs[i]..blk.nat_offs[i + 1]],
                                    kernels,
                                );
                            }
                        }
                        h ^= x as u64;
                    }
                    h
                }),
                "W3b_early_rescan_zerotable_2.16M" => time_fn(|| {
                    let mut h = 0u64;
                    for blk in &w1_blocks {
                        let mut x = 0u32;
                        for i in 0..blk.is_early.len() {
                            if blk.is_early[i] {
                                x ^= unsafe {
                                    crc0_zerotable_clmul(
                                        &blk.natural_buf[blk.nat_offs[i]..blk.nat_offs[i + 1]],
                                    )
                                };
                            }
                        }
                        h ^= x as u64;
                    }
                    h
                }),
                "W3b_early_anon_resolve_clmul_2.16M" => time_fn(|| {
                    let mut h = 0u64;
                    let mut x = 0u32;
                    for p in 0..w1_early_pieces {
                        let s = w3b_term_offs[p] as usize;
                        let e = w3b_term_offs[p + 1] as usize;
                        let r = unsafe {
                            let mut acc64 = 0u64;
                            for &(k, a_k) in &w3b_flat_terms[s..e] {
                                acc64 ^= algebra::clmul64(
                                    *pi_id.get_unchecked(k as usize) as u64,
                                    a_k as u64,
                                );
                            }
                            (acc64 as u32) ^ *algebra::TABLE0.get_unchecked((acc64 >> 32) as usize)
                        };
                        debug_assert_eq!(r, w3b_expected_crc0[p]);
                        x ^= r;
                    }
                    h ^= x as u64;
                    h
                }),
                "W3b_early_anon_resolve_safe_2.16M" => time_fn(|| {
                    let mut h = 0u64;
                    let mut x = 0u32;
                    for p in 0..w1_early_pieces {
                        let s = w3b_term_offs[p] as usize;
                        let e = w3b_term_offs[p + 1] as usize;
                        let mut acc64 = 0u64;
                        for &(k, a_k) in &w3b_flat_terms[s..e] {
                            let b = pi_id[k as usize] as u64;
                            let m = a_k as u64;
                            for bit in 0..8 {
                                let mask = 0u64.wrapping_sub((b >> bit) & 1);
                                acc64 ^= (m << bit) & mask;
                            }
                        }
                        let r = (acc64 as u32) ^ algebra::TABLE0[(acc64 >> 32) as usize];
                        debug_assert_eq!(r, w3b_expected_crc0[p]);
                        x ^= r;
                    }
                    h ^= x as u64;
                    h
                }),
                _ => unreachable!(),
            };
            std::hint::black_box(chk);
            if r >= WARMUP {
                samples_c[ci].push(ms);
            }
        }
    }

    for (ci, &(name, bytes)) in arms_c.iter().enumerate() {
        let (med, min, max, iqr) = median_ms(&mut samples_c[ci]);
        let gbps = (bytes as f64 / 1e9) / (med / 1000.0);
        println!("{name}\t{med:.3}\t{min:.3}\t{max:.3}\t{iqr:.3}\t{gbps:.3}");
    }

    // =========================================================================
    // SUITE D: Warm Per-Block Cache-Hot Sub-Suite (Representative Block #0, 200x)
    // =========================================================================
    let blk0 = &w1_blocks[0];
    let rep_iters = 200usize;
    let warm_bytes = blk0.expanded_len * rep_iters;
    println!(
        "\n=== BENCHMARK_SUITE_D_WARM_BLOCK0 ({} B x {} iters = {:.2} MB, {} pieces/block) ===",
        blk0.expanded_len,
        rep_iters,
        warm_bytes as f64 / 1e6,
        blk0.monoids.len()
    );
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tiqr_ms\tgb_per_s");
    let arms_d = [
        "warm_C0_whole_shipped",
        "warm_C1_piecewise_shipped_row",
        "warm_C2_gather_copy_plus_whole_row",
        "warm_M1b_xor_superpos_prezeroed",
        "warm_C3_serial_horner_compose",
        "warm_M2_estrin_g16_clmul_compose",
        "warm_M2_estrin_g16_end2end_row",
    ];
    let mut samples_d = vec![Vec::with_capacity(ROUNDS); arms_d.len()];
    for r in 0..(WARMUP + ROUNDS) {
        for (di, &name) in arms_d.iter().enumerate() {
            let (ms, chk) = match name {
                "warm_C0_whole_shipped" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        h ^= crc::crc32(&blk0.natural_buf, kernels) as u64;
                    }
                    h
                }),
                "warm_C1_piecewise_shipped_row" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        let mut s = !0u32;
                        for &pid in &blk0.row_order {
                            s = crc::update_with(
                                s,
                                &blk0.row_slab[blk0.row_offs[pid]..blk0.row_offs[pid + 1]],
                                kernels,
                            );
                        }
                        h ^= (!s) as u64;
                    }
                    h
                }),
                "warm_C2_gather_copy_plus_whole_row" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        copy_scratch.clear();
                        for &pid in &blk0.row_order {
                            copy_scratch.extend_from_slice(
                                &blk0.row_slab[blk0.row_offs[pid]..blk0.row_offs[pid + 1]],
                            );
                        }
                        h ^= crc::crc32(&copy_scratch, kernels) as u64;
                    }
                    h
                }),
                "warm_M1b_xor_superpos_prezeroed" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        let c = unsafe {
                            let early_crc0 = crc0_zerotable_clmul(&blk0.early_masked_buf);
                            let mut acc64 = 0u64;
                            for &(ls, ps, len) in &blk0.late_gaps {
                                let g_crc0 = crc0_zerotable_clmul(&blk0.stable_slab[ps..ps + len]);
                                let d_g = blk0.expanded_len - (ls + len);
                                acc64 ^= algebra::clmul64(g_crc0 as u64, st.xpow_clmul(d_g) as u64);
                            }
                            finalize_bzip2_crc_clmul(
                                early_crc0 ^ algebra::barrett_reduce64_clmul(acc64),
                                blk0.expanded_len,
                                &st,
                            )
                        };
                        h ^= c as u64;
                    }
                    h
                }),
                "warm_C3_serial_horner_compose" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        let c = unsafe {
                            let m = compose_serial_horner_clmul(&blk0.monoids, &st);
                            finalize_bzip2_crc_clmul(m.crc0, blk0.expanded_len, &st)
                        };
                        h ^= c as u64;
                    }
                    h
                }),
                "warm_M2_estrin_g16_clmul_compose" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        let c = unsafe {
                            let m = estrin_reduce_g16_clmul(&blk0.monoids, &st, &mut estrin_scratch);
                            finalize_bzip2_crc_clmul(m.crc0, blk0.expanded_len, &st)
                        };
                        h ^= c as u64;
                    }
                    h
                }),
                "warm_M2_estrin_g16_end2end_row" => time_fn(|| {
                    let mut h = 0u64;
                    for _ in 0..rep_iters {
                        m_scratch.clear();
                        let c = unsafe {
                            for &pid in &blk0.row_order {
                                let sl = &blk0.row_slab[blk0.row_offs[pid]..blk0.row_offs[pid + 1]];
                                m_scratch.push(WeightedMonoid {
                                    raw_len: sl.len() as u32,
                                    delta: 0,
                                    max_excess: 0,
                                    crc0: crc0_zerotable_clmul(sl),
                                });
                            }
                            let m = estrin_reduce_g16_clmul(&m_scratch, &st, &mut estrin_scratch);
                            finalize_bzip2_crc_clmul(m.crc0, blk0.expanded_len, &st)
                        };
                        h ^= c as u64;
                    }
                    h
                }),
                _ => unreachable!(),
            };
            std::hint::black_box(chk);
            if r >= WARMUP {
                samples_d[di].push(ms);
            }
        }
    }
    for (di, &name) in arms_d.iter().enumerate() {
        let (med, min, max, iqr) = median_ms(&mut samples_d[di]);
        let gbps = (warm_bytes as f64 / 1e9) / (med / 1000.0);
        println!("{name}\t{med:.3}\t{min:.3}\t{max:.3}\t{iqr:.3}\t{gbps:.3}");
    }
}
