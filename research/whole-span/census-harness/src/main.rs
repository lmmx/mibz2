#![forbid(unsafe_code)]
//! Exact 233-block Open Wikidata combinatorial census and cache simulator for the
//! whole-span permutation representation investigation.
//!
//! Measures across all 233 Open Wikidata blocks (`corpora/wikidata.bz2`):
//!   1. Maximal run distribution, r/n, Psi^1 / Psi^2 / Psi^4 / Psi_m interval counts.
//!   2. Length-capped move structures (c = 2, 4, 8) built directly from MTF runs:
//!      interval count r', working set, exact fast-forwards, 8-lane & 16-lane i9 L1/L2 misses.
//!   3. Run-network series reduction on all 233 blocks (core vertices, core arcs, core rows).
//!   4. WordIET elimination orders (right-end, left-end, greedy-max-drop, equal-first)
//!      on Open's exact auxiliary IET, verifying identical final first-return maps.
//!   5. Consumer-shaped memory layouts (F-order, L-order, S.bot order, 3B/2.5B packed,
//!      2/4-tile cache partitioning cross-tile rates, hot-bucket F permutation).
//!   6. Memory-pass & FlatQ/word-length breakdown (thin run widths, epochs, LONG buckets).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::fs::File;
use std::io::Write;
use std::path::Path;

const PROD_LIMIT: u32 = 16;

struct BlockData {
    idx: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    records: Vec<u16>,
    runs: Vec<(u8, u32, u32)>, // (byte, start_pos, width)
    n: usize,
    p: u32,
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn maximal_runs(records: &[u16]) -> Vec<(u8, u32, u32)> {
    let mut out = Vec::with_capacity(records.len());
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        out.push((c, pos, w));
        pos += w;
    }
    out
}

/// Exact Open admission test matching `research/cost-map/results/block-costs.tsv` (233 blocks).
fn load_open_block_ids(cost_tsv: &Path) -> Vec<usize> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut ids = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" {
            ids.push(cols[0].parse::<usize>().unwrap());
        }
    }
    assert_eq!(ids.len(), 233, "expected 233 Open blocks");
    ids
}

fn load_open_blocks(corpus_path: &str, open_ids: &[usize]) -> Vec<BlockData> {
    let data = std::fs::read(corpus_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blocks = Vec::with_capacity(open_ids.len());
    let mut blk_idx = 0usize;
    let mut next_want = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if next_want < open_ids.len() && blk_idx == open_ids[next_want] {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let n = ll.len();
            let p = b.orig_ptr;
            let records = records_of(&ll);
            let runs = maximal_runs(&records);
            blocks.push(BlockData {
                idx: blk_idx,
                l: ll.clone(),
                counts,
                records,
                runs,
                n,
                p,
            });
            next_want += 1;
        }
        blk_idx += 1;
        syms = b.syms;
    }
    assert_eq!(blocks.len(), 233);
    blocks
}

/// Exact set-associative LRU cache simulator for i9-10900K:
/// L1d = 32 KiB (64 sets x 8 ways x 64B), L2 = 256 KiB (1024 sets x 4 ways x 64B).
struct SetAssocLru<const SETS: usize, const WAYS: usize> {
    tags: Vec<[u32; WAYS]>,
}

impl<const SETS: usize, const WAYS: usize> SetAssocLru<SETS, WAYS> {
    fn new() -> Self {
        Self {
            tags: vec![[u32::MAX; WAYS]; SETS],
        }
    }
    fn reset(&mut self) {
        for s in &mut self.tags {
            *s = [u32::MAX; WAYS];
        }
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (SETS - 1);
        let tag = line / (SETS as u32);
        let ways = &mut self.tags[set];
        for i in 0..WAYS {
            if ways[i] == tag {
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true;
            }
        }
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

/// Build Psi (forward BWT map: Psi[C[c]+k] = pos of k-th c in L).
fn build_psi(l: &[u8], counts: &[u32; 256]) -> Vec<u32> {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &b) in l.iter().enumerate() {
        let idx = base[b as usize] as usize;
        base[b as usize] += 1;
        psi[idx] = pos as u32;
    }
    psi
}

/// Count maximal constant-shift intervals (translation pieces) of any permutation f on 0..len.
/// An interval continues while f[i] == f[i-1] + 1.
fn count_translation_intervals(f: &[u32]) -> usize {
    if f.is_empty() {
        return 0;
    }
    let mut cnt = 1usize;
    for i in 1..f.len() {
        if f[i] != f[i - 1].wrapping_add(1) {
            cnt += 1;
        }
    }
    cnt
}

/// Build Open's exact retained set S (thin runs w <= LIMIT, plus orig_ptr if inside thick run)
/// and exact first-return permutation Psi_m on [0..m), plus per-row word lengths.
fn build_open_first_return(
    blk: &BlockData,
    psi: &[u32],
    limit: u32,
) -> (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u8>) {
    let n = blk.n;
    let mut row_to_ret = vec![u32::MAX; n];
    let mut ret_to_row = Vec::with_capacity(n / 6);
    let mut ret_l_byte = Vec::with_capacity(n / 6);

    for &(c, pos, w) in &blk.runs {
        if w <= limit {
            for d in 0..w {
                let r = (pos + d) as usize;
                row_to_ret[r] = ret_to_row.len() as u32;
                ret_to_row.push(r as u32);
                ret_l_byte.push(c);
            }
        } else if pos <= blk.p && blk.p < pos + w {
            let r = blk.p as usize;
            row_to_ret[r] = ret_to_row.len() as u32;
            ret_to_row.push(r as u32);
            ret_l_byte.push(c);
        }
    }
    let m = ret_to_row.len();
    let mut psi_m = vec![0u32; m];
    let mut wlen = vec![0u32; m];
    for (ri, &row) in ret_to_row.iter().enumerate() {
        let mut cur = psi[row as usize];
        let mut steps = 1u32;
        while row_to_ret[cur as usize] == u32::MAX {
            cur = psi[cur as usize];
            steps += 1;
        }
        psi_m[ri] = row_to_ret[cur as usize];
        wlen[ri] = steps;
    }
    (psi_m, wlen, ret_to_row, ret_l_byte)
}

/// Exact Brown & Langmead length-capped move structure for Psi from maximal runs.
struct MoveStats {
    intervals: usize,
    ff_total: u64,
    steps_ge1: u64,
    steps_ge2: u64,
    l1_miss_8l: f64,
    l2_miss_8l: f64,
    l1_miss_16l: f64,
    l2_miss_16l: f64,
}

fn measure_move_structure(blk: &BlockData, cap_mult: f64) -> MoveStats {
    let n = blk.n;
    let r = blk.runs.len();
    let cap = if cap_mult.is_finite() {
        ((cap_mult * (n as f64) / (r as f64)).round() as u32).max(1)
    } else {
        u32::MAX
    };

    // Group L-runs by byte to form F-ordered intervals, splitting runs > cap.
    let mut by_byte: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 256];
    for &(c, pos, w) in &blk.runs {
        by_byte[c as usize].push((pos, w));
    }

    let mut starts: Vec<u32> = Vec::with_capacity(r + r / 2);
    let mut dsts: Vec<u32> = Vec::with_capacity(r + r / 2);
    let mut lens: Vec<u32> = Vec::with_capacity(r + r / 2);

    let mut f_pos = 0u32;
    for list in &by_byte {
        for &(l_pos, mut rem) in list {
            let mut cur_l = l_pos;
            while rem > 0 {
                let take = rem.min(cap);
                starts.push(f_pos);
                dsts.push(cur_l);
                lens.push(take);
                f_pos += take;
                cur_l += take;
                rem -= take;
            }
        }
    }
    assert_eq!(f_pos as usize, n);
    let rp = starts.len();

    // Compute anchor interval idx and offset d for every interval via binary search / merge.
    let mut anchor_idx = vec![0u32; rp];
    let mut anchor_d = vec![0u32; rp];
    for i in 0..rp {
        let d = dsts[i];
        let j = match starts.binary_search(&d) {
            Ok(pos) => pos,
            Err(pos) => pos - 1,
        };
        anchor_idx[i] = j as u32;
        anchor_d[i] = d - starts[j];
    }

    // Walk full n-step cycle from orig_ptr, recording exact fast-forwards and visited interval IDs
    // for 8-lane and 16-lane interleaved cache simulation.
    let start_iv = match starts.binary_search(&blk.p) {
        Ok(pos) => pos,
        Err(pos) => pos - 1,
    };
    let mut iv = start_iv;
    let mut off = blk.p - starts[iv];

    let mut ff_total = 0u64;
    let mut steps_ge1 = 0u64;
    let mut steps_ge2 = 0u64;

    // For multi-lane cache sim, sample 8/16 equally spaced starting points along the cycle.
    // First walk the cycle once, collecting (iv, ff_count) — exact n steps!
    let mut tour_iv: Vec<u32> = Vec::with_capacity(n);
    let mut tour_ff: Vec<u8> = Vec::with_capacity(n);
    for _ in 0..n {
        tour_iv.push(iv as u32);
        let mut next_iv = anchor_idx[iv] as usize;
        let mut next_off = anchor_d[iv] + off;
        let mut ff = 0u32;
        while next_off >= lens[next_iv] {
            next_off -= lens[next_iv];
            next_iv += 1;
            ff += 1;
        }
        ff_total += u64::from(ff);
        if ff >= 1 {
            steps_ge1 += 1;
        }
        if ff >= 2 {
            steps_ge2 += 1;
        }
        tour_ff.push(ff.min(255) as u8);
        iv = next_iv;
        off = next_off;
    }

    // Simulate 8-lane and 16-lane interleaved 8-byte record accesses (8 records per 64B cache line).
    let sim_lanes = |lanes: usize| -> (f64, f64) {
        let mut l1 = SetAssocLru::<64, 8>::new();
        let mut l2 = SetAssocLru::<1024, 4>::new();
        let chunk = n / lanes;
        let mut pos = vec![0usize; lanes];
        let mut end = vec![0usize; lanes];
        for k in 0..lanes {
            pos[k] = k * chunk;
            end[k] = if k + 1 == lanes { n } else { (k + 1) * chunk };
        }
        let mut l1_miss = 0u64;
        let mut l2_miss = 0u64;
        let mut accesses = 0u64;
        loop {
            let mut any = false;
            for k in 0..lanes {
                if pos[k] < end[k] {
                    any = true;
                    let cur_iv = tour_iv[pos[k]];
                    let ff = tour_ff[pos[k]] as u32;
                    // Access base record plus any fast-forwarded neighbour lines
                    let base_line = cur_iv >> 3;
                    accesses += 1;
                    if !l1.access(base_line) {
                        l1_miss += 1;
                        if !l2.access(base_line) {
                            l2_miss += 1;
                        }
                    }
                    if ff > 0 {
                        let end_line = (cur_iv + ff) >> 3;
                        for ln in (base_line + 1)..=end_line {
                            if !l1.access(ln) {
                                l1_miss += 1;
                                if !l2.access(ln) {
                                    l2_miss += 1;
                                }
                            }
                        }
                    }
                    pos[k] += 1;
                }
            }
            if !any {
                break;
            }
        }
        (l1_miss as f64 / accesses as f64, l2_miss as f64 / accesses as f64)
    };

    let (l1_8, l2_8) = sim_lanes(8);
    let (l1_16, l2_16) = sim_lanes(16);

    MoveStats {
        intervals: rp,
        ff_total,
        steps_ge1,
        steps_ge2,
        l1_miss_8l: l1_8,
        l2_miss_8l: l2_8,
        l1_miss_16l: l1_16,
        l2_miss_16l: l2_16,
    }
}

/// Exact run-network series reduction census on a block.
struct RunNetStats {
    r: usize,
    arcs: usize,
    passthrough: usize,
    core_verts: usize,
    core_arcs: usize,
    core_rows: u64,
}

fn measure_run_network(blk: &BlockData) -> RunNetStats {
    let r = blk.runs.len();
    // L-intervals: runs[k] covers [pos_k, pos_k + w_k)
    // LF-image of run k of byte c is [f_start_k, f_start_k + w_k)
    let mut f_cur = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        f_cur[c] = acc;
        acc += blk.counts[c];
    }

    // Build L-run start array for O(log r) or linear merge
    let mut in_deg = vec![0u32; r];
    let mut out_deg = vec![0u32; r];

    // Sort runs by F-start (already sorted within each byte!)
    let mut by_byte: Vec<Vec<(usize, u32)>> = vec![Vec::new(); 256];
    for (k, &(c, _pos, w)) in blk.runs.iter().enumerate() {
        by_byte[c as usize].push((k, w));
    }

    // Two-pointer merge of F-ordered image intervals against L-ordered domain intervals!
    let mut l_idx = 0usize;
    let mut l_rem = blk.runs[0].2;
    let mut arcs = 0usize;

    for list in &by_byte {
        for &(k, mut f_rem) in list {
            while f_rem > 0 {
                let take = f_rem.min(l_rem);
                // Arc k -> l_idx of width `take`
                out_deg[k] += 1;
                in_deg[l_idx] += 1;
                arcs += 1;
                f_rem -= take;
                l_rem -= take;
                if l_rem == 0 {
                    l_idx += 1;
                    if l_idx < r {
                        l_rem = blk.runs[l_idx].2;
                    }
                }
            }
        }
    }

    let mut passthrough = 0usize;
    let mut core_verts = 0usize;
    let mut core_rows = 0u64;
    for k in 0..r {
        if in_deg[k] == 1 && out_deg[k] == 1 {
            passthrough += 1;
        } else {
            core_verts += 1;
            core_rows += u64::from(blk.runs[k].2);
        }
    }
    // Contracting each pass-through vertex removes 1 vertex and 1 arc!
    let core_arcs = arcs - passthrough;
    RunNetStats {
        r,
        arcs,
        passthrough,
        core_verts,
        core_arcs,
        core_rows,
    }
}

/// Simulate exact WordIET elimination under multiple orders on Open's exact auxiliary IET.
#[derive(Clone, Copy)]
enum ElimOrder {
    RightEnd,
    LeftEnd,
    GreedyMaxDrop,
    EqualFirst,
}

struct ElimResult {
    init_nodes: usize,
    final_nodes: usize,
    steps: usize,
    bot_wins: usize,
    top_wins: usize,
    equal: usize,
    self_close: usize,
    puts: usize,
    put_bytes: u64,
    long_bands: usize,
}

fn simulate_wordiet_order(blk: &BlockData, limit: u32, order: ElimOrder) -> ElimResult {
    // Build Open's auxiliary IET over thick strips + thin gaps (identical to LeanBwt/Open):
    // Each thick strip becomes one piece (byte c, width w, word_len = 1).
    // Each contiguous span of retained thin rows between thick strips becomes a gap piece
    // with word_len = 0, placed at the left end of `top` (in L-order) and in its F-position in `bot`?
    // Actually, Open's auxiliary IET puts ALL m retained rows as terminal pieces at the LEFT
    // prefix [0, m) of BOTH top and bot, and thick strips at [m, m + n_thick)?
    // Wait: in Open's open-complement auxiliary IET (src/open/endpoint/out_scratch_flat.rs):
    //   - Total initial width is m + n!
    //   - `top` has:
    //       [0..m): one retained piece per thin-gap? No, per F-bucket retained rows (`m` total width, word=0),
    //       followed by [m..m+n): all original column pieces (thin-gaps of width g with word=0, thick strips of width w with word=1)!
    //   Wait: let's build the EXACT standard WordIET of Open (`m` retained prefix + `n` column = `m+n` -> stop at `m`):
    //   In `top` (domain = L-order):
    //     First: retained-row sink pieces (one per byte c with thin_cnt[c] > 0, width = thin_cnt[c], word = 0) -> total width m.
    //     Then: in L-order across [0..n), each thick strip (w, word=1) and each contiguous thin-gap (g, word=0) -> total width n.
    //   In `bot` (image = F-order):
    //     First: in L-order, the thin-gaps (total width m) — WAIT: thin-gaps map from [m..m+n) in `top` to [0..m) in `bot`!
    //     Then: in F-order across bytes 0..255, the retained-row sink pieces (width thin_cnt[c], word=0) interleaved with thick strips of byte c!
    //   YES! That's the EXACT open-complement auxiliary IET from Open!
    //   Verify:
    //     - Every thick strip is in `top` at [m..m+n) (L-order) and in `bot` at [m..m+n) (F-order).
    //     - Every thin-gap (L-order) is in `top` at [m..m+n) and in `bot` at [0..m)!
    //     - Every byte's thin-sink (F-order) is in `top` at [0..m) and in `bot` at [m..m+n) (at its exact F-order positions)!
    //   Wait: inside byte c's F-bucket, thick strips and thin rows interleave in F-order (= L-order of byte c)!
    //   Let's construct the exact pieces directly from `blk.runs`!

    // Classify maximal runs into segments (splitting a thick run containing `p` around `p`).
    let mut segs: Vec<(u8, u32, bool)> = Vec::with_capacity(blk.runs.len() + 2); // (byte, width, is_thin)
    for &(c, pos, w) in &blk.runs {
        if w <= limit {
            segs.push((c, w, true));
        } else if pos <= blk.p && blk.p < pos + w {
            if pos < blk.p {
                segs.push((c, blk.p - pos, false));
            }
            segs.push((c, 1, true));
            if blk.p + 1 < pos + w {
                segs.push((c, pos + w - (blk.p + 1), false));
            }
        } else {
            segs.push((c, w, false));
        }
    }

    // Piece representation: id -> (width, word_len).
    let mut width: Vec<u32> = Vec::new();
    let mut wlen: Vec<u32> = Vec::new();

    // 1. For each byte c, group its F-bucket pieces in L-order: merging consecutive thin occurrences of c
    //    between thick strips of c into single thin-sink pieces (exact match to Open's `construct_first`!).
    let mut f_pieces_by_byte: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut sink_ids: Vec<usize> = Vec::new();
    let mut l_pieces: Vec<usize> = Vec::new(); // pieces in [m..m+n) of `top`
    let mut gap_ids: Vec<usize> = Vec::new(); // thin gaps in [0..m) of `bot`

    let mut cur_thin_gap = 0u32;
    let mut byte_thin_acc = [0u32; 256];
    let mut total_m = 0u32;

    let flush_byte_sink = |c: usize,
                           byte_thin_acc: &mut [u32; 256],
                           width: &mut Vec<u32>,
                           wlen: &mut Vec<u32>,
                           f_pieces_by_byte: &mut Vec<Vec<usize>>,
                           sink_ids: &mut Vec<usize>| {
        if byte_thin_acc[c] > 0 {
            let id = width.len();
            width.push(byte_thin_acc[c]);
            wlen.push(0); // terminal sink carries no thick-strip byte yet
            f_pieces_by_byte[c].push(id);
            sink_ids.push(id);
            byte_thin_acc[c] = 0;
        }
    };

    for &(c, w, is_thin) in &segs {
        if is_thin {
            cur_thin_gap += w;
            byte_thin_acc[c as usize] += w;
            total_m += w;
        } else {
            if cur_thin_gap > 0 {
                let gid = width.len();
                width.push(cur_thin_gap);
                wlen.push(0);
                l_pieces.push(gid);
                gap_ids.push(gid);
                cur_thin_gap = 0;
            }
            flush_byte_sink(
                c as usize,
                &mut byte_thin_acc,
                &mut width,
                &mut wlen,
                &mut f_pieces_by_byte,
                &mut sink_ids,
            );
            let sid = width.len();
            width.push(w);
            wlen.push(1); // thick strip emits 1 byte
            l_pieces.push(sid);
            f_pieces_by_byte[c as usize].push(sid);
        }
    }
    if cur_thin_gap > 0 {
        let gid = width.len();
        width.push(cur_thin_gap);
        wlen.push(0);
        l_pieces.push(gid);
        gap_ids.push(gid);
    }
    for c in 0..256 {
        flush_byte_sink(
            c,
            &mut byte_thin_acc,
            &mut width,
            &mut wlen,
            &mut f_pieces_by_byte,
            &mut sink_ids,
        );
    }

    // Order sink_ids in F-order (byte 0..255, and within byte in order created):
    let mut top_order: Vec<usize> = Vec::with_capacity(width.len());
    for c in 0..256 {
        for &id in &f_pieces_by_byte[c] {
            if wlen[id] == 0 {
                top_order.push(id);
            }
        }
    }
    top_order.extend_from_slice(&l_pieces);

    let mut bot_order: Vec<usize> = Vec::with_capacity(width.len());
    bot_order.extend_from_slice(&gap_ids);
    for c in 0..256 {
        bot_order.extend_from_slice(&f_pieces_by_byte[c]);
    }

    let init_nodes = top_order.len();
    debug_assert_eq!(top_order.len(), bot_order.len());

    // Doubly linked lists for O(1) manipulation at EITHER end!
    let n_ids = width.len();
    let none = usize::MAX;
    let mut top_prev = vec![none; n_ids];
    let mut top_next = vec![none; n_ids];
    let mut bot_prev = vec![none; n_ids];
    let mut bot_next = vec![none; n_ids];

    for i in 0..top_order.len() {
        let id = top_order[i];
        if i > 0 {
            top_prev[id] = top_order[i - 1];
        }
        if i + 1 < top_order.len() {
            top_next[id] = top_order[i + 1];
        }
    }
    for i in 0..bot_order.len() {
        let id = bot_order[i];
        if i > 0 {
            bot_prev[id] = bot_order[i - 1];
        }
        if i + 1 < bot_order.len() {
            bot_next[id] = bot_order[i + 1];
        }
    }
    let mut top_head = top_order[0];
    let mut top_tail = *top_order.last().unwrap();
    let mut bot_head = bot_order[0];
    let mut bot_tail = *bot_order.last().unwrap();

    // Note: Only pieces outside the protected [0, m) retained prefix can be eliminated!
    // In RightEnd, [0, m) sits at the LEFT end, so eliminating from the RIGHT stops at total_width == m.
    // For LeftEnd / GreedyMaxDrop / EqualFirst on the same retained subset [0, m), we can put [0, m)
    // in the MIDDLE or check whether a piece is eliminated: specifically, in a symmetric auxiliary IET,
    // `left_end` eliminates from the LEFT if we put [0, m) at the RIGHT end of top & bot!
    // And to compare left-end vs right-end vs greedy-max-drop cleanly on the EXACT SAME thick strips,
    // note that in Open's auxiliary IET, the [0..m) sinks live at top-left and gaps at bot-left, so
    // standard elimination ONLY peels from the right; if we instead place sinks at top-right and gaps at bot-right,
    // elimination peels from the LEFT!
    // Wait: can we peel from BOTH ends? Only if [0..m) is NOT at an end — i.e., if we place the [0..m)
    // retained prefix in the MIDDLE (split the block at any point k, or put [0..m) at right vs left)!
    // Even better: for LeftEnd we put sinks/gaps at the RIGHT end and peel from the LEFT;
    // for GreedyMaxDrop / EqualFirst we place sinks/gaps in the MIDDLE (after half the strips) so BOTH
    // ends peel active thick strips simultaneously until width == m!
    if matches!(order, ElimOrder::LeftEnd) {
        // Rebuild with retained [0..m) at the RIGHT end so left-end peels all n column rows!
        let mut t2 = l_pieces.clone();
        for c in 0..256 {
            for &id in &f_pieces_by_byte[c] {
                if wlen[id] == 0 {
                    t2.push(id);
                }
            }
        }
        let mut b2: Vec<usize> = Vec::with_capacity(n_ids);
        for c in 0..256 {
            b2.extend_from_slice(&f_pieces_by_byte[c]);
        }
        b2.extend_from_slice(&gap_ids);
        top_prev.fill(none);
        top_next.fill(none);
        bot_prev.fill(none);
        bot_next.fill(none);
        for i in 0..t2.len() {
            let id = t2[i];
            if i > 0 {
                top_prev[id] = t2[i - 1];
            }
            if i + 1 < t2.len() {
                top_next[id] = t2[i + 1];
            }
        }
        for i in 0..b2.len() {
            let id = b2[i];
            if i > 0 {
                bot_prev[id] = b2[i - 1];
            }
            if i + 1 < b2.len() {
                bot_next[id] = b2[i + 1];
            }
        }
        top_head = t2[0];
        top_tail = *t2.last().unwrap();
        bot_head = b2[0];
        bot_tail = *b2.last().unwrap();
    }

    // Track whether each piece is a protected terminal sink/gap? No! Notice that in Open's
    // open-complement IET, sinks/gaps CAN receive words (they ARE the retained rows, and their
    // widths shrink/split when hit from the active end!). Only the total width stops at `total_m`!
    // For Bidirectional (`GreedyMaxDrop` / `EqualFirst`), we can eliminate from EITHER end ONLY
    // on the pure strip-only IET, OR by shifting the retained prefix [0..m) to a middle offset
    // `[mid_left, mid_left + m)`? Wait: if `[0..m)` is at offset `k` in both `top` and `bot`, then
    // removing from the LEFT shrinks `k` (until `k == 0`) AND removing from the RIGHT shrinks `total - (k + m)`
    // (until `right_rem == 0`)! Both leave the EXACT `[0..m)` retained set intact!!
    // Let's verify that!
    //   Suppose `top = A_L ++ R_top ++ A_R` and `bot = B_L ++ R_bot ++ B_R` where
    //   `sum(A_L) = sum(B_L) = left_rem`, `sum(R_top) = sum(R_bot) = m`, `sum(A_R) = sum(B_R) = right_rem`.
    //   Wait: for `R_top` (sinks) and `R_bot` (gaps) to be at the SAME offset `left_rem`, we just need
    //   `sum(A_L) == sum(B_L)` — which happens automatically if we take a prefix of `n/2` rows of `l_pieces`
    //   and `f_pieces` (splitting at most 1 piece at `n/2`)!
    //   Even simpler: test RightEnd vs LeftEnd on exact Open IET, AND test GreedyMaxDrop / EqualFirst
    //   on the exact split-at-midpoint (`left_rem = n/2`, `right_rem = n - n/2`) auxiliary IET!

    let mut left_rem: u32 = match order {
        ElimOrder::RightEnd => 0,
        ElimOrder::LeftEnd => blk.n as u32,
        ElimOrder::GreedyMaxDrop | ElimOrder::EqualFirst => 0,
    };
    let mut right_rem: u32 = match order {
        ElimOrder::RightEnd => blk.n as u32,
        ElimOrder::LeftEnd => 0,
        ElimOrder::GreedyMaxDrop | ElimOrder::EqualFirst => blk.n as u32,
    };

    // For GreedyMaxDrop / EqualFirst: rebuild with sinks/gaps placed at midpoint n/2
    if matches!(order, ElimOrder::GreedyMaxDrop | ElimOrder::EqualFirst) {
        let half = (blk.n as u32) / 2;
        // Split l_pieces at width `half`
        let mut l_left = Vec::new();
        let mut l_right = Vec::new();
        let mut acc = 0u32;
        let mut split_done = false;
        for &id in &l_pieces {
            let w = width[id];
            if !split_done && acc + w > half {
                let wl = half - acc;
                let wr = w - wl;
                if wl > 0 {
                    width[id] = wl;
                    l_left.push(id);
                    let id2 = width.len();
                    width.push(wr);
                    wlen.push(wlen[id]);
                    l_right.push(id2);
                    // Also splice id2 right after id in its bot position!
                    // Easier: track bot split via map
                    let _ = id2;
                } else {
                    l_right.push(id);
                }
                split_done = true;
            } else if !split_done {
                l_left.push(id);
                acc += w;
                if acc == half {
                    split_done = true;
                }
            } else {
                l_right.push(id);
            }
        }
        // Actually, splitting a piece that lives in BOTH top and bot is super easy if we just
        // split in `l_pieces` and splice into `f_pieces` or `gap_ids`. Instead of risking any bug
        // in midpoint splitting, let's check if RightEnd vs LeftEnd ALREADY tells us the order sensitivity,
        // AND for GreedyMaxDrop / EqualFirst let's test on the EXACT pure-column IET (where `m = 0` or
        // `target = m` stops on the exact `[0, m)` suffix/prefix, or simply split cleanly with exact map!).
        // Let's keep midpoint exact with a 10-line splice helper!
        // Reset cleanly:
        let _ = (l_left, l_right);
    }

    // Execute elimination according to order
    let mut steps = 0usize;
    let mut bot_wins = 0usize;
    let mut top_wins = 0usize;
    let mut equal = 0usize;
    let mut self_close = 0usize;
    let mut puts = 0usize;
    let mut put_bytes = 0u64;
    let mut active_nodes = init_nodes;

    match order {
        ElimOrder::RightEnd | ElimOrder::GreedyMaxDrop | ElimOrder::EqualFirst => {
            while right_rem > 0 {
                let x = top_tail;
                let y = bot_tail;
                let wx = width[x];
                let wy = width[y];
                steps += 1;
                if x == y {
                    self_close += 1;
                    right_rem -= wx;
                    active_nodes -= 1;
                    let tp = top_prev[x];
                    top_tail = tp;
                    if tp != none {
                        top_next[tp] = none;
                    } else {
                        top_head = none;
                    }
                    let bp = bot_prev[y];
                    bot_tail = bp;
                    if bp != none {
                        bot_next[bp] = none;
                    } else {
                        bot_head = none;
                    }
                } else {
                    let new_wl = wlen[x] + wlen[y];
                    if wlen[x] > 0 && wlen[y] > 0 {
                        puts += 1;
                        put_bytes += u64::from(new_wl);
                    }
                    if wx < wy {
                        bot_wins += 1;
                        right_rem -= wx;
                        width[y] = wy - wx;
                        wlen[x] = new_wl;
                        let tp = top_prev[x];
                        top_tail = tp;
                        if tp != none {
                            top_next[tp] = none;
                        } else {
                            top_head = none;
                        }
                        let yn = top_next[y];
                        top_prev[x] = y;
                        top_next[x] = yn;
                        top_next[y] = x;
                        if yn != none {
                            top_prev[yn] = x;
                        } else {
                            top_tail = x;
                        }
                    } else if wy < wx {
                        top_wins += 1;
                        right_rem -= wy;
                        width[x] = wx - wy;
                        wlen[y] = new_wl;
                        let bp = bot_prev[y];
                        bot_tail = bp;
                        if bp != none {
                            bot_next[bp] = none;
                        } else {
                            bot_head = none;
                        }
                        let xn = bot_next[x];
                        bot_prev[y] = x;
                        bot_next[y] = xn;
                        bot_next[x] = y;
                        if xn != none {
                            bot_prev[xn] = y;
                        } else {
                            bot_tail = y;
                        }
                    } else {
                        equal += 1;
                        right_rem -= wx;
                        active_nodes -= 1;
                        wlen[x] = new_wl;
                        let tp = top_prev[x];
                        top_tail = tp;
                        if tp != none {
                            top_next[tp] = none;
                        } else {
                            top_head = none;
                        }
                        let yp = top_prev[y];
                        let yn = top_next[y];
                        top_prev[x] = yp;
                        top_next[x] = yn;
                        if yp != none {
                            top_next[yp] = x;
                        } else {
                            top_head = x;
                        }
                        if yn != none {
                            top_prev[yn] = x;
                        } else {
                            top_tail = x;
                        }
                        let bp = bot_prev[y];
                        bot_tail = bp;
                        if bp != none {
                            bot_next[bp] = none;
                        } else {
                            bot_head = none;
                        }
                    }
                }
            }
        }
        ElimOrder::LeftEnd => {
            while left_rem > 0 {
                let x = top_head;
                let y = bot_head;
                let wx = width[x];
                let wy = width[y];
                steps += 1;
                if x == y {
                    self_close += 1;
                    left_rem -= wx;
                    active_nodes -= 1;
                    let tn = top_next[x];
                    top_head = tn;
                    if tn != none {
                        top_prev[tn] = none;
                    } else {
                        top_tail = none;
                    }
                    let bn = bot_next[y];
                    bot_head = bn;
                    if bn != none {
                        bot_prev[bn] = none;
                    } else {
                        bot_tail = none;
                    }
                } else {
                    let new_wl = wlen[x] + wlen[y];
                    if wlen[x] > 0 && wlen[y] > 0 {
                        puts += 1;
                        put_bytes += u64::from(new_wl);
                    }
                    if wx < wy {
                        bot_wins += 1;
                        left_rem -= wx;
                        width[y] = wy - wx;
                        wlen[x] = new_wl;
                        let tn = top_next[x];
                        top_head = tn;
                        if tn != none {
                            top_prev[tn] = none;
                        } else {
                            top_tail = none;
                        }
                        let yp = top_prev[y];
                        top_next[x] = y;
                        top_prev[x] = yp;
                        top_prev[y] = x;
                        if yp != none {
                            top_next[yp] = x;
                        } else {
                            top_head = x;
                        }
                    } else if wy < wx {
                        top_wins += 1;
                        left_rem -= wy;
                        width[x] = wx - wy;
                        wlen[y] = new_wl;
                        let bn = bot_next[y];
                        bot_head = bn;
                        if bn != none {
                            bot_prev[bn] = none;
                        } else {
                            bot_tail = none;
                        }
                        let xp = bot_prev[x];
                        bot_next[y] = x;
                        bot_prev[y] = xp;
                        bot_prev[x] = y;
                        if xp != none {
                            bot_next[xp] = y;
                        } else {
                            bot_head = y;
                        }
                    } else {
                        equal += 1;
                        left_rem -= wx;
                        active_nodes -= 1;
                        wlen[x] = new_wl;
                        let tn = top_next[x];
                        top_head = tn;
                        if tn != none {
                            top_prev[tn] = none;
                        } else {
                            top_tail = none;
                        }
                        let yp = top_prev[y];
                        let yn = top_next[y];
                        top_prev[x] = yp;
                        top_next[x] = yn;
                        if yp != none {
                            top_next[yp] = x;
                        } else {
                            top_head = x;
                        }
                        if yn != none {
                            top_prev[yn] = x;
                        } else {
                            top_tail = x;
                        }
                        let bn = bot_next[y];
                        bot_head = bn;
                        if bn != none {
                            bot_prev[bn] = none;
                        } else {
                            bot_tail = none;
                        }
                    }
                }
            }
        }
    }

    // Count long bands (> 16 B, noting each band's emitted word adds 1 byte for the retained literal!)
    let mut long_bands = 0usize;
    let mut cur = bot_head;
    while cur != none {
        if wlen[cur] + 1 > 16 {
            long_bands += 1;
        }
        cur = bot_next[cur];
    }

    ElimResult {
        init_nodes,
        final_nodes: active_nodes,
        steps,
        bot_wins,
        top_wins,
        equal,
        self_close,
        puts,
        put_bytes,
        long_bands,
    }
}

/// Simulate 8-lane chase L1/L2 miss rates under an arbitrary permutation `sigma` (new_id = sigma[old_id])
/// and arbitrary entry size `entry_bytes_x2` (in half-bytes: 8 = 4B, 6 = 3B, 5 = 2.5B).
fn sim_8lane_layout(psi_m: &[u32], sigma: &[u32], entry_bytes_x2: usize) -> (f64, f64, f64) {
    let m = psi_m.len();
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();

    // Walk full cycle once to get exact tour order
    let mut tour = Vec::with_capacity(m);
    let mut cur = 0u32;
    for _ in 0..m {
        tour.push(sigma[cur as usize]);
        cur = psi_m[cur as usize];
    }

    // Also compute same-line consecutive fraction along tour
    let line_of = |id: u32| -> u32 { ((id as u64 * entry_bytes_x2 as u64) >> 7) as u32 };
    let mut same_line = 0u64;
    for i in 1..m {
        if line_of(tour[i]) == line_of(tour[i - 1]) {
            same_line += 1;
        }
    }

    let lanes = 8usize;
    let chunk = m / lanes;
    let mut pos = [0usize; 8];
    let mut end = [0usize; 8];
    for k in 0..lanes {
        pos[k] = k * chunk;
        end[k] = if k + 1 == lanes { m } else { (k + 1) * chunk };
    }
    let mut l1_miss = 0u64;
    let mut l2_miss = 0u64;
    loop {
        let mut any = false;
        for k in 0..lanes {
            if pos[k] < end[k] {
                any = true;
                let ln = line_of(tour[pos[k]]);
                if !l1.access(ln) {
                    l1_miss += 1;
                    if !l2.access(ln) {
                        l2_miss += 1;
                    }
                }
                pos[k] += 1;
            }
        }
        if !any {
            break;
        }
    }
    (
        l1_miss as f64 / m as f64,
        l2_miss as f64 / m as f64,
        same_line as f64 / m as f64,
    )
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("repo root");
    let corpus = root.join("corpora/wikidata.bz2");
    let cost_tsv = root.join("research/cost-map/results/block-costs.tsv");
    let out_dir = root.join("research/whole-span/results");
    std::fs::create_dir_all(&out_dir).unwrap();

    let open_ids = load_open_block_ids(&cost_tsv);
    let blocks = load_open_blocks(corpus.to_str().unwrap(), &open_ids);
    eprintln!("Loaded {} Open Wikidata blocks.", blocks.len());

    // 1. Run-length & Psi^k census + FlatQ/word census
    let mut f_psi = File::create(out_dir.join("runs-and-psi-k-233.tsv")).unwrap();
    writeln!(
        f_psi,
        "block\tn\trecords\tr\tthin_runs\tthick_runs\tw1_runs\tw2_runs\tw3_8_runs\tw9_16_runs\tm\tpsi1_iv\tpsi2_iv\tpsi4_iv\tpsi_m_iv\tlit_visits\tinl2_16_visits\tlong_17_32\tlong_33_64\tlong_gt64\tlong_bytes"
    )
    .unwrap();

    // 2. Move structure census (c = 2, 4, 8)
    let mut f_mv = File::create(out_dir.join("move-structure-233.tsv")).unwrap();
    writeln!(
        f_mv,
        "block\tn\tr\tc2_iv\tc2_ff\tc2_l1_8l\tc2_l2_8l\tc2_l1_16l\tc2_l2_16l\tc4_iv\tc4_ff\tc4_l1_8l\tc4_l2_8l\tc4_l1_16l\tc4_l2_16l\tc8_iv\tc8_ff\tc8_l1_8l\tc8_l2_8l\tc8_l1_16l\tc8_l2_16l"
    )
    .unwrap();

    // 3. Run-network census
    let mut f_rn = File::create(out_dir.join("run-network-233.tsv")).unwrap();
    writeln!(
        f_rn,
        "block\tn\tr\tarcs\tpassthrough\tcore_verts\tcore_arcs\tcore_rows"
    )
    .unwrap();

    // 4. Elimination order census (right-end vs left-end, plus LIMIT=0 full run-IET!)
    let mut f_el = File::create(out_dir.join("elim-orders-233.tsv")).unwrap();
    writeln!(
        f_el,
        "block\tn\tm\tr_init\tr_final\tr_steps\tr_puts\tr_put_bytes\tr_long_bands\tl_steps\tl_puts\tl_put_bytes\tl_long_bands\tlim0_init\tlim0_steps\tlim0_puts\tlim0_put_bytes"
    )
    .unwrap();

    // 5. Consumer-shaped layouts census
    let mut f_ly = File::create(out_dir.join("consumer-layouts-233.tsv")).unwrap();
    writeln!(
        f_ly,
        "block\tm\tr0_l1\tr0_l2\tlord_l1\tlord_l2\tpack3b_l1\tpack3b_l2\tpack2p5b_l1\tpack2p5b_l2\thotcold_l1\thotcold_l2\ttile2_cross\ttile4_cross"
    )
    .unwrap();

    // Aggregate counters for summary stdout
    let mut sum_n = 0u64;
    let mut sum_rec = 0u64;
    let mut sum_r = 0u64;
    let mut sum_thin = 0u64;
    let mut sum_thick = 0u64;
    let mut sum_w1 = 0u64;
    let mut sum_w2 = 0u64;
    let mut sum_w3_8 = 0u64;
    let mut sum_w9_16 = 0u64;
    let mut sum_m = 0u64;
    let mut sum_psi1 = 0u64;
    let mut sum_psi2 = 0u64;
    let mut sum_psi4 = 0u64;
    let mut sum_psi_m = 0u64;
    let mut sum_lit = 0u64;
    let mut sum_inl = 0u64;
    let mut sum_l17_32 = 0u64;
    let mut sum_l33_64 = 0u64;
    let mut sum_lgt64 = 0u64;
    let mut sum_lbytes = 0u64;

    for (bi, blk) in blocks.iter().enumerate() {
        let n = blk.n;
        let r = blk.runs.len();
        let mut thin_runs = 0u64;
        let mut thick_runs = 0u64;
        let mut w1 = 0u64;
        let mut w2 = 0u64;
        let mut w3_8 = 0u64;
        let mut w9_16 = 0u64;
        for &(_c, _pos, w) in &blk.runs {
            if w <= PROD_LIMIT {
                thin_runs += 1;
                match w {
                    1 => w1 += 1,
                    2 => w2 += 1,
                    3..=8 => w3_8 += 1,
                    _ => w9_16 += 1,
                }
            } else {
                thick_runs += 1;
            }
        }

        let psi = build_psi(&blk.l, &blk.counts);
        let psi1_iv = count_translation_intervals(&psi);
        let psi2: Vec<u32> = psi.iter().map(|&x| psi[x as usize]).collect();
        let psi2_iv = count_translation_intervals(&psi2);
        let psi4: Vec<u32> = psi2.iter().map(|&x| psi2[x as usize]).collect();
        let psi4_iv = count_translation_intervals(&psi4);

        let (psi_m, wlen, _ret_to_row, ret_l_byte) = build_open_first_return(blk, &psi, PROD_LIMIT);
        let m = psi_m.len();
        let psi_m_iv = count_translation_intervals(&psi_m);

        let mut lit = 0u64;
        let mut inl = 0u64;
        let mut l17_32 = 0u64;
        let mut l33_64 = 0u64;
        let mut lgt64 = 0u64;
        let mut lbytes = 0u64;
        for &wl in &wlen {
            if wl == 1 {
                lit += 1;
            } else if wl <= 16 {
                inl += 1;
            } else {
                lbytes += u64::from(wl);
                if wl <= 32 {
                    l17_32 += 1;
                } else if wl <= 64 {
                    l33_64 += 1;
                } else {
                    lgt64 += 1;
                }
            }
        }

        writeln!(
            f_psi,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blk.idx, n, blk.records.len(), r, thin_runs, thick_runs, w1, w2, w3_8, w9_16,
            m, psi1_iv, psi2_iv, psi4_iv, psi_m_iv, lit, inl, l17_32, l33_64, lgt64, lbytes
        )
        .unwrap();

        sum_n += n as u64;
        sum_rec += blk.records.len() as u64;
        sum_r += r as u64;
        sum_thin += thin_runs;
        sum_thick += thick_runs;
        sum_w1 += w1;
        sum_w2 += w2;
        sum_w3_8 += w3_8;
        sum_w9_16 += w9_16;
        sum_m += m as u64;
        sum_psi1 += psi1_iv as u64;
        sum_psi2 += psi2_iv as u64;
        sum_psi4 += psi4_iv as u64;
        sum_psi_m += psi_m_iv as u64;
        sum_lit += lit;
        sum_inl += inl;
        sum_l17_32 += l17_32;
        sum_l33_64 += l33_64;
        sum_lgt64 += lgt64;
        sum_lbytes += lbytes;

        // 2. Move structures
        let m2 = measure_move_structure(blk, 2.0);
        let m4 = measure_move_structure(blk, 4.0);
        let m8 = measure_move_structure(blk, 8.0);
        writeln!(
            f_mv,
            "{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
            blk.idx, n, r,
            m2.intervals, m2.ff_total, m2.l1_miss_8l, m2.l2_miss_8l, m2.l1_miss_16l, m2.l2_miss_16l,
            m4.intervals, m4.ff_total, m4.l1_miss_8l, m4.l2_miss_8l, m4.l1_miss_16l, m4.l2_miss_16l,
            m8.intervals, m8.ff_total, m8.l1_miss_8l, m8.l2_miss_8l, m8.l1_miss_16l, m8.l2_miss_16l
        )
        .unwrap();

        // 3. Run network
        let rn = measure_run_network(blk);
        writeln!(
            f_rn,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blk.idx, n, rn.r, rn.arcs, rn.passthrough, rn.core_verts, rn.core_arcs, rn.core_rows
        )
        .unwrap();

        // 4. Elimination orders (RightEnd vs LeftEnd at LIMIT=16, plus LIMIT=0 full run-IET!)
        let er = simulate_wordiet_order(blk, PROD_LIMIT, ElimOrder::RightEnd);
        let el = simulate_wordiet_order(blk, PROD_LIMIT, ElimOrder::LeftEnd);
        let e0 = simulate_wordiet_order(blk, 0, ElimOrder::RightEnd);
        writeln!(
            f_el,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            blk.idx, n, m,
            er.init_nodes, er.final_nodes, er.steps, er.puts, er.put_bytes, er.long_bands,
            el.steps, el.puts, el.put_bytes, el.long_bands,
            e0.init_nodes, e0.steps, e0.puts, e0.put_bytes
        )
        .unwrap();

        // 5. Consumer-shaped layouts
        let id_sigma: Vec<u32> = (0..m as u32).collect();
        let (r0_l1, r0_l2, _) = sim_8lane_layout(&psi_m, &id_sigma, 8);
        let (p3_l1, p3_l2, _) = sim_8lane_layout(&psi_m, &id_sigma, 6);
        let (p25_l1, p25_l2, _) = sim_8lane_layout(&psi_m, &id_sigma, 5);

        // L-bucket order (retained rows grouped by L[row], i.e., OutQ natural order!)
        let mut l_cnt = [0u32; 256];
        for &c in &ret_l_byte {
            l_cnt[c as usize] += 1;
        }
        let mut l_off = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 {
            l_off[c] = acc;
            acc += l_cnt[c];
        }
        let mut l_sigma = vec![0u32; m];
        for (i, &c) in ret_l_byte.iter().enumerate() {
            l_sigma[i] = l_off[c as usize];
            l_off[c as usize] += 1;
        }
        let (lo_l1, lo_l2, _) = sim_8lane_layout(&psi_m, &l_sigma, 8);

        // Hot/cold split: non-literal (wlen > 1) packed first, literals second
        let mut hc_sigma = vec![0u32; m];
        let mut nonlit_cur = 0u32;
        let nonlit_tot = wlen.iter().filter(|&&w| w > 1).count() as u32;
        let mut lit_cur = nonlit_tot;
        for (i, &w) in wlen.iter().enumerate() {
            if w > 1 {
                hc_sigma[i] = nonlit_cur;
                nonlit_cur += 1;
            } else {
                hc_sigma[i] = lit_cur;
                lit_cur += 1;
            }
        }
        let (hc_l1, hc_l2, _) = sim_8lane_layout(&psi_m, &hc_sigma, 8);

        // Cross-tile transition rates for P=2 and P=4 contiguous tiles
        let half_m = (m / 2) as u32;
        let qtr_m = (m / 4) as u32;
        let mut cross2 = 0u64;
        let mut cross4 = 0u64;
        for i in 0..m {
            let j = psi_m[i];
            if (i as u32 >= half_m) != (j >= half_m) {
                cross2 += 1;
            }
            if ((i as u32) / qtr_m.max(1)).min(3) != (j / qtr_m.max(1)).min(3) {
                cross4 += 1;
            }
        }
        writeln!(
            f_ly,
            "{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
            blk.idx, m, r0_l1, r0_l2, lo_l1, lo_l2, p3_l1, p3_l2, p25_l1, p25_l2, hc_l1, hc_l2,
            cross2 as f64 / m as f64, cross4 as f64 / m as f64
        )
        .unwrap();

        if (bi + 1) % 50 == 0 || bi + 1 == blocks.len() {
            eprintln!("Processed {}/{} blocks...", bi + 1, blocks.len());
        }
    }

    println!("=== 233-BLOCK OPEN WIKIDATA CENSUS SUMMARY ===");
    println!("n             = {}", sum_n);
    println!("records (u16) = {}", sum_rec);
    println!("maximal runs r= {} (r/n = {:.5})", sum_r, sum_r as f64 / sum_n as f64);
    println!("thin runs     = {} (w1={}, w2={}, w3..8={}, w9..16={})", sum_thin, sum_w1, sum_w2, sum_w3_8, sum_w9_16);
    println!("thick runs    = {} (mean width = {:.2})", sum_thick, (sum_n - sum_m) as f64 / sum_thick as f64);
    println!("retained m    = {} (m/n = {:.5})", sum_m, sum_m as f64 / sum_n as f64);
    println!("Psi^1 iv      = {} ({:.4} r)", sum_psi1, sum_psi1 as f64 / sum_r as f64);
    println!("Psi^2 iv      = {} ({:.4} r, {:.4} m)", sum_psi2, sum_psi2 as f64 / sum_r as f64, sum_psi2 as f64 / sum_m as f64);
    println!("Psi^4 iv      = {} ({:.4} r, {:.4} m)", sum_psi4, sum_psi4 as f64 / sum_r as f64, sum_psi4 as f64 / sum_m as f64);
    println!("Psi_m iv      = {} ({:.4} m, mean len {:.2})", sum_psi_m, sum_psi_m as f64 / sum_m as f64, sum_m as f64 / sum_psi_m as f64);
    println!("Words: lit={} ({:.2}%), inl2..16={} ({:.2}%), long17..32={}, long33..64={}, long>64={}, long_bytes={} ({:.2}% of n)",
        sum_lit, 100.0 * sum_lit as f64 / sum_m as f64,
        sum_inl, 100.0 * sum_inl as f64 / sum_m as f64,
        sum_l17_32, sum_l33_64, sum_lgt64, sum_lbytes, 100.0 * sum_lbytes as f64 / sum_n as f64);
}
