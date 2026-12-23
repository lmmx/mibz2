#![forbid(unsafe_code)]
//! 233-block Open Wikidata candidate search, cache-hierarchy counter, and primitive micro-kernel harness.
//! Research only: zero `src/` edits.

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    long_word, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill, INLINE,
    LAST_ELIM_PUTS, LAST_ELIM_STEPS, LONG, PROD_LIMIT,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::time::Instant;

struct BlockData {
    idx: usize,
    records: Vec<u16>,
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

fn load_open_blocks(path: &str) -> Vec<BlockData> {
    let data = std::fs::read(path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut probe_out = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_edges = Vec::new();
    let mut open_blocks = Vec::new();
    let mut blk_idx = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            open_blocks.push(BlockData {
                idx: blk_idx,
                records,
                n,
                p,
            });
        }
        blk_idx += 1;
        syms = b.syms;
    }
    open_blocks
}

/// Exact set-associative LRU cache simulator for 64-byte cache lines (16 u32s per line).
/// Models i9-10900K L1d (32 KiB = 64 sets x 8 ways) and L2 (256 KiB = 1024 sets x 4 ways).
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
                // Move to MRU (index 0)
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true; // hit
            }
        }
        // Miss: insert at MRU, evict LRU
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

struct BuiltBlock {
    idx: usize,
    m: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    first_byte: Vec<u8>,
    word_len: Vec<u32>,
    band_starts: Vec<u32>, // dst starts of bands covering 0..m
    band_spans: Vec<u32>,
}

fn word_first_byte_and_len(
    code: u32,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) -> (u8, u32) {
    let c = code as usize;
    let l = lens[c];
    if l == LONG {
        let w = long_word(&inline16[c], spelling);
        (w[0], w.len() as u32)
    } else {
        (inline16[c][0], u32::from(l))
    }
}

/// Apply permutation `sigma` (old_idx -> new_idx) to `edges[0..m]`:
///   new_edges[sigma[i]] = (code(i) << bits) | sigma[next(i)]
/// Returns (new_edges, new_mark).
fn conjugate_edges(edges: &[u32], mark: u32, bits: u32, sigma: &[u32]) -> (Vec<u32>, u32) {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let mut new_edges = vec![0u32; m];
    for (i, &e) in edges.iter().enumerate() {
        let code_hi = e & !mask;
        let nxt = (e & mask) as usize;
        let new_i = sigma[i] as usize;
        let new_nxt = sigma[nxt];
        new_edges[new_i] = code_hi | new_nxt;
    }
    (new_edges, sigma[mark as usize])
}

/// Simulate exact i9 L1d (32 KiB 8-way) and L2 (256 KiB 4-way) misses on 8-lane interleaved chase
/// (matching out_tail_tour: 8 lanes stepping 32 hops per quantum, plus 1-lane serial check).
#[derive(Default, Clone, Copy)]
struct ChaseMetrics {
    hops: u64,
    l1_misses_1l: u64,
    l2_misses_1l: u64,
    l1_misses_8l: u64,
    l2_misses_8l: u64,
    same_line: u64,
    seq_next_line: u64,
    abs_jump_sum: u64,
}

fn measure_chase_cache(
    edges: &[u32],
    mark: u32,
    bits: u32,
    l1: &mut SetAssocLru<64, 8>,
    l2: &mut SetAssocLru<1024, 4>,
    verify_codes: Option<&[u16]>,
) -> (ChaseMetrics, Vec<u16>) {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let mut cm = ChaseMetrics::default();

    // 1-lane chase + collect exact tour & code sequence for verification and 8-lane start points
    l1.reset();
    l2.reset();
    let mut cur = mark as usize;
    let mut tour = Vec::with_capacity(m);
    let mut codes = if verify_codes.is_none() {
        Vec::with_capacity(m)
    } else {
        Vec::new()
    };

    for step in 0..m {
        tour.push(cur as u32);
        let line = (cur >> 4) as u32; // 64B line = 16 u32s
        if !l1.access(line) {
            cm.l1_misses_1l += 1;
            if !l2.access(line) {
                cm.l2_misses_1l += 1;
            }
        }
        let e = edges[cur];
        let code = (e >> bits) as u16;
        if let Some(ref_codes) = verify_codes {
            assert_eq!(code, ref_codes[step], "code mismatch at step {step}");
        } else {
            codes.push(code);
        }
        let nxt = (e & mask) as usize;
        let nline = (nxt >> 4) as u32;
        if nline == line {
            cm.same_line += 1;
        } else if nline == line.wrapping_add(1) {
            cm.seq_next_line += 1;
        }
        cm.abs_jump_sum += cur.abs_diff(nxt) as u64;
        cur = nxt;
    }
    assert_eq!(cur, mark as usize, "not a single cycle of length m={m}");
    cm.hops = m as u64;

    // 8-lane interleaved chase (quantum=32, 8 lanes spaced by m/8 along the tour)
    l1.reset();
    l2.reset();
    let mut lane_pos = [0usize; 8];
    let mut lane_rem = [0usize; 8];
    let base_len = m / 8;
    let extra = m % 8;
    let mut off = 0usize;
    for lane in 0..8 {
        let len = base_len + usize::from(lane < extra);
        lane_pos[lane] = tour[off] as usize;
        lane_rem[lane] = len;
        off += len;
    }
    let mut done = 0usize;
    while done < m {
        for lane in 0..8 {
            let take = lane_rem[lane].min(32);
            let mut p = lane_pos[lane];
            for _ in 0..take {
                let line = (p >> 4) as u32;
                if !l1.access(line) {
                    cm.l1_misses_8l += 1;
                    if !l2.access(line) {
                        cm.l2_misses_8l += 1;
                    }
                }
                p = (edges[p] & mask) as usize;
            }
            lane_pos[lane] = p;
            lane_rem[lane] -= take;
            done += take;
        }
    }

    (cm, codes)
}

/// Real CPU chase micro-kernel (8-lane interleaved, matching out_tail_tour's access pattern)
#[inline(never)]
fn run_chase_8lane_kernel(edges: &[u32], starts: &[u32; 8], lens: &[usize; 8], bits: u32) -> u64 {
    let mask = (1u32 << bits) - 1;
    let mut pos = *starts;
    let mut rem = *lens;
    let mut acc = 0u64;
    let mut remaining: usize = rem.iter().sum();
    while remaining > 0 {
        // Interleave 8 lanes 1 step at a time (true 8-way MLP inside OoO window!)
        let min_rem = *rem.iter().min().unwrap();
        if min_rem >= 8 {
            let mut p0 = pos[0] as usize;
            let mut p1 = pos[1] as usize;
            let mut p2 = pos[2] as usize;
            let mut p3 = pos[3] as usize;
            let mut p4 = pos[4] as usize;
            let mut p5 = pos[5] as usize;
            let mut p6 = pos[6] as usize;
            let mut p7 = pos[7] as usize;
            for _ in 0..min_rem {
                let e0 = edges[p0];
                let e1 = edges[p1];
                let e2 = edges[p2];
                let e3 = edges[p3];
                let e4 = edges[p4];
                let e5 = edges[p5];
                let e6 = edges[p6];
                let e7 = edges[p7];
                acc = acc.wrapping_add(u64::from(
                    (e0 >> bits) ^ (e1 >> bits) ^ (e2 >> bits) ^ (e3 >> bits)
                        ^ (e4 >> bits) ^ (e5 >> bits) ^ (e6 >> bits) ^ (e7 >> bits),
                ));
                p0 = (e0 & mask) as usize;
                p1 = (e1 & mask) as usize;
                p2 = (e2 & mask) as usize;
                p3 = (e3 & mask) as usize;
                p4 = (e4 & mask) as usize;
                p5 = (e5 & mask) as usize;
                p6 = (e6 & mask) as usize;
                p7 = (e7 & mask) as usize;
            }
            pos = [
                p0 as u32, p1 as u32, p2 as u32, p3 as u32, p4 as u32, p5 as u32, p6 as u32,
                p7 as u32,
            ];
            for r in &mut rem {
                *r -= min_rem;
            }
            remaining -= min_rem * 8;
        } else {
            for lane in 0..8 {
                let mut p = pos[lane] as usize;
                for _ in 0..rem[lane] {
                    let e = edges[p];
                    acc = acc.wrapping_add(u64::from(e >> bits));
                    p = (e & mask) as usize;
                }
                pos[lane] = p as u32;
                remaining -= rem[lane];
                rem[lane] = 0;
            }
        }
    }
    acc
}

#[inline(never)]
fn run_chase_1lane_kernel(edges: &[u32], mark: u32, bits: u32) -> u64 {
    let mask = (1u32 << bits) - 1;
    let mut p = mark as usize;
    let mut acc = 0u64;
    for _ in 0..edges.len() {
        let e = edges[p];
        acc = acc.wrapping_add(u64::from(e >> bits));
        p = (e & mask) as usize;
    }
    acc
}

/// Build relabelling permutations sigma[old] = new
fn perm_byte_freq(blk: &BuiltBlock) -> Vec<u32> {
    let mut counts = [0u32; 256];
    for &b in &blk.first_byte {
        counts[b as usize] += 1;
    }
    let mut order: Vec<usize> = (0..256).collect();
    order.sort_by(|&a, &b| counts[b].cmp(&counts[a]).then(a.cmp(&b)));
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for &c in &order {
        base[c] = acc;
        acc += counts[c];
    }
    let mut sigma = vec![0u32; blk.m];
    for i in 0..blk.m {
        let c = blk.first_byte[i] as usize;
        sigma[i] = base[c];
        base[c] += 1;
    }
    sigma
}

fn perm_byte_greedy_tsp(blk: &BuiltBlock) -> Vec<u32> {
    let mask = (1u32 << blk.bits) - 1;
    let mut counts = [0u32; 256];
    let mut trans = vec![[0u32; 256]; 256];
    for i in 0..blk.m {
        let a = blk.first_byte[i] as usize;
        let nxt = (blk.edges[i] & mask) as usize;
        let b = blk.first_byte[nxt] as usize;
        counts[a] += 1;
        trans[a][b] += 1;
    }
    // Greedy nearest-neighbor TSP on symmetric transition weight W[a][b] + W[b][a]
    let mut used = [false; 256];
    let mut order = Vec::with_capacity(256);
    let start = (0..256).max_by_key(|&c| counts[c]).unwrap();
    order.push(start);
    used[start] = true;
    while order.len() < 256 {
        let last = *order.last().unwrap();
        let next_c = (0..256)
            .filter(|&c| !used[c])
            .max_by_key(|&c| (trans[last][c] + trans[c][last], counts[c]))
            .unwrap();
        order.push(next_c);
        used[next_c] = true;
    }
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for &c in &order {
        base[c] = acc;
        acc += counts[c];
    }
    let mut sigma = vec![0u32; blk.m];
    for i in 0..blk.m {
        let c = blk.first_byte[i] as usize;
        sigma[i] = base[c];
        base[c] += 1;
    }
    sigma
}

fn perm_band_greedy(blk: &BuiltBlock) -> Vec<u32> {
    // Reorder the dst-bands (~3,553/block) by greedy transition affinity using band endpoints!
    let nb = blk.band_starts.len();
    let mask = (1u32 << blk.bits) - 1;
    // Sort bands by dst start so they partition 0..m
    let mut b_idx: Vec<usize> = (0..nb).collect();
    b_idx.sort_unstable_by_key(|&i| blk.band_starts[i]);

    // Map each row to its band id (only for computing band-to-band graph; online can use binary search on starts)
    let mut row_to_band = vec![0u32; blk.m];
    for (rank, &bi) in b_idx.iter().enumerate() {
        let s = blk.band_starts[bi] as usize;
        let len = blk.band_spans[bi] as usize;
        for r in s..s + len {
            row_to_band[r] = rank as u32;
        }
    }

    // For each band, sample its dominant target band (first, mid, last row — O(1) per band!)
    let mut target = vec![0usize; nb];
    let mut weight = vec![0u32; nb];
    for (rank, &bi) in b_idx.iter().enumerate() {
        let s = blk.band_starts[bi] as usize;
        let len = blk.band_spans[bi] as usize;
        weight[rank] = len as u32;
        let mid = s + len / 2;
        let nxt = (blk.edges[mid] & mask) as usize;
        target[rank] = row_to_band[nxt] as usize;
    }

    // Build greedy chains following target[u]
    let mut visited = vec![false; nb];
    let mut order_by_size: Vec<usize> = (0..nb).collect();
    order_by_size.sort_by(|&a, &b| weight[b].cmp(&weight[a]));
    let mut new_band_order = Vec::with_capacity(nb);
    for seed in order_by_size {
        if visited[seed] {
            continue;
        }
        let mut cur = seed;
        while !visited[cur] {
            visited[cur] = true;
            new_band_order.push(cur);
            cur = target[cur];
        }
    }

    let mut sigma = vec![0u32; blk.m];
    let mut out_pos = 0u32;
    for rank in new_band_order {
        let bi = b_idx[rank];
        let s = blk.band_starts[bi] as usize;
        let len = blk.band_spans[bi] as usize;
        for r in s..s + len {
            sigma[r] = out_pos;
            out_pos += 1;
        }
    }
    assert_eq!(out_pos as usize, blk.m);
    sigma
}

fn perm_radix_next(blk: &BuiltBlock, n_buckets: usize) -> Vec<u32> {
    let mask = (1u32 << blk.bits) - 1;
    let mut counts = vec![0u32; n_buckets];
    let shift = blk.bits.saturating_sub(n_buckets.trailing_zeros());
    let bmask = n_buckets - 1;
    for &e in &blk.edges {
        let b = (((e & mask) >> shift) as usize) & bmask;
        counts[b] += 1;
    }
    let mut base = vec![0u32; n_buckets];
    let mut acc = 0u32;
    for b in 0..n_buckets {
        base[b] = acc;
        acc += counts[b];
    }
    let mut sigma = vec![0u32; blk.m];
    for (i, &e) in blk.edges.iter().enumerate() {
        let b = (((e & mask) >> shift) as usize) & bmask;
        sigma[i] = base[b];
        base[b] += 1;
    }
    sigma
}

fn perm_hot_cold_lit(blk: &BuiltBlock) -> Vec<u32> {
    // Pack 1-byte literal rows (81.6%) vs multi-byte word rows (18.4%) together, with hot bytes first
    let mut lit_cnt = [0u32; 256];
    let mut nonlit_cnt = 0u32;
    for i in 0..blk.m {
        if blk.word_len[i] == 1 {
            lit_cnt[blk.first_byte[i] as usize] += 1;
        } else {
            nonlit_cnt += 1;
        }
    }
    let mut order: Vec<usize> = (0..256).collect();
    order.sort_by(|&a, &b| lit_cnt[b].cmp(&lit_cnt[a]));
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for &c in &order {
        base[c] = acc;
        acc += lit_cnt[c];
    }
    let mut nonlit_pos = acc;
    assert_eq!((acc + nonlit_cnt) as usize, blk.m);
    let mut sigma = vec![0u32; blk.m];
    for i in 0..blk.m {
        if blk.word_len[i] == 1 {
            let c = blk.first_byte[i] as usize;
            sigma[i] = base[c];
            base[c] += 1;
        } else {
            sigma[i] = nonlit_pos;
            nonlit_pos += 1;
        }
    }
    sigma
}

fn perm_oracle_tour(blk: &BuiltBlock) -> Vec<u32> {
    let mask = (1u32 << blk.bits) - 1;
    let mut sigma = vec![0u32; blk.m];
    let mut cur = blk.mark as usize;
    for t in 0..blk.m {
        sigma[cur] = t as u32;
        cur = (blk.edges[cur] & mask) as usize;
    }
    sigma
}

fn perm_chunked_oracle_tour(blk: &BuiltBlock, stride: usize) -> Vec<u32> {
    // Strided partial-locality oracle: simulates K-way interleaved tour order (each K-step slice sequential)
    let mask = (1u32 << blk.bits) - 1;
    let mut tour = Vec::with_capacity(blk.m);
    let mut cur = blk.mark as usize;
    for _ in 0..blk.m {
        tour.push(cur);
        cur = (blk.edges[cur] & mask) as usize;
    }
    // Permute chunks of size `stride` pseudo-randomly (keeps intra-chunk sequential, breaks inter-chunk)
    let n_chunks = (blk.m + stride - 1) / stride;
    let mut c_ord: Vec<usize> = (0..n_chunks).collect();
    // Deterministic permutation of chunks
    let mut rng = 0x9e3779b97f4a7c15u64 ^ (blk.idx as u64);
    for i in (1..n_chunks).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (rng as usize) % (i + 1);
        c_ord.swap(i, j);
    }
    let mut sigma = vec![0u32; blk.m];
    let mut pos = 0u32;
    for &c in &c_ord {
        let s = c * stride;
        let e = (s + stride).min(blk.m);
        for &row in &tour[s..e] {
            sigma[row] = pos;
            pos += 1;
        }
    }
    sigma
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let out_dir = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "research/atlas-pricing/results".to_string());
    std::fs::create_dir_all(&out_dir).expect("mkdir results");

    eprintln!("Loading 233 Open Wikidata blocks from {corpus}...");
    let open_blocks = load_open_blocks(&corpus);
    assert_eq!(open_blocks.len(), 233, "expected 233 Open blocks");
    eprintln!("Loaded {} Open blocks.", open_blocks.len());

    let mut core = OpenCore::default();
    let mut out = Vec::new();
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();

    // =========================================================================
    // Build LIMIT=16 Open blocks for Experiment 1 (Relabelling), 3 (WordCap), 4 (HotByteFold)
    // =========================================================================
    eprintln!("Building 233 baseline Open (LIMIT=16) blocks...");
    let mut built_blocks: Vec<BuiltBlock> = Vec::with_capacity(233);
    let mut len_hist = [0u64; 8]; // 1, 2..4, 5..8, 9..16, 17..32, 33..64, 65..128, >128
    let mut len_bytes_hist = [0u64; 8];
    let wcaps = [8u32, 16, 32, 64, 128];
    let mut wcap_added_visits = [0u64; 5];
    let mut wcap_removed_long = [0u64; 5];
    let mut total_long_spells = 0u64;
    let mut total_visits = 0u64;
    let mut total_bytes = 0u64;

    // Also measure whether current edges[0..m] are sorted by first_byte
    let mut sorted_by_first_byte_pairs = 0u64;
    let mut total_adj_pairs = 0u64;

    for b in &open_blocks {
        let (_, _, f, heads, cursors) =
            core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, &mut out);
        let m = f.m as usize;
        let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
        assert!(!wide, "expected narrow codes on Wikidata");
        let edges = core.edges[..m].to_vec();
        let mut first_byte = vec![0u8; m];
        let mut word_len = vec![0u32; m];
        for (i, &e) in edges.iter().enumerate() {
            let code = e >> bits;
            let (fb, wl) = word_first_byte_and_len(code, &core.inline16, &core.lens, &core.spelling);
            first_byte[i] = fb;
            word_len[i] = wl;
            total_visits += 1;
            total_bytes += u64::from(wl);
            let bin = match wl {
                1 => 0,
                2..=4 => 1,
                5..=8 => 2,
                9..=16 => 3,
                17..=32 => 4,
                33..=64 => 5,
                65..=128 => 6,
                _ => 7,
            };
            len_hist[bin] += 1;
            len_bytes_hist[bin] += u64::from(wl);
            if wl > 16 {
                total_long_spells += 1;
            }
            for (wi, &wmax) in wcaps.iter().enumerate() {
                if wl > wmax {
                    let pieces = (wl + wmax - 1) / wmax;
                    wcap_added_visits[wi] += u64::from(pieces - 1);
                    if wmax <= 16 && wl > 16 {
                        wcap_removed_long[wi] += 1;
                    }
                }
            }
        }
        for i in 1..m {
            total_adj_pairs += 1;
            if first_byte[i] >= first_byte[i - 1] {
                sorted_by_first_byte_pairs += 1;
            }
        }

        // Record bands (dst, span)
        let mut band_starts = Vec::with_capacity(core.bands.len());
        let mut band_spans = Vec::with_capacity(core.bands.len());
        let mut k = 0u32;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
            for &bd in &core.bands[cursors[a]..end] {
                let bend = bd.end();
                let span = bend - k;
                if span > 0 {
                    band_starts.push(bd.dst());
                    band_spans.push(span);
                }
                k = bend;
            }
        }

        built_blocks.push(BuiltBlock {
            idx: b.idx,
            m,
            mark: f.mark,
            bits,
            edges,
            first_byte,
            word_len,
            band_starts,
            band_spans,
        });
    }

    eprintln!(
        "Built 233 blocks: total_visits={total_visits}, total_bytes={total_bytes}, total_long_spells={total_long_spells}, first_byte_sorted_adj={:.2}%",
        100.0 * sorted_by_first_byte_pairs as f64 / total_adj_pairs as f64
    );

    // =========================================================================
    // EXPERIMENT 1: Row Relabelling of Retained Rows (R0..R8) + Micro-Kernels
    // =========================================================================
    eprintln!("\n=== EXPERIMENT 1: ROW RELABELLING ON ALL 233 OPEN BLOCKS ===");
    // Reference code sequences for 100% exact verification on all 233 blocks!
    let mut ref_codes_all: Vec<Vec<u16>> = Vec::with_capacity(233);
    for blk in &built_blocks {
        let (_, codes) = measure_chase_cache(&blk.edges, blk.mark, blk.bits, &mut l1, &mut l2, None);
        ref_codes_all.push(codes);
    }

    type PermFn = fn(&BuiltBlock) -> Vec<u32>;
    let strategies: Vec<(&str, PermFn)> = vec![
        ("R0_control", |b| (0..b.m as u32).collect()),
        ("R1_byte_freq", perm_byte_freq),
        ("R2_byte_greedy_tsp", perm_byte_greedy_tsp),
        ("R3_band_greedy", perm_band_greedy),
        ("R4_radix_next_256", |b| perm_radix_next(b, 256)),
        ("R5_radix_next_4096", |b| perm_radix_next(b, 4096)),
        ("R6_hot_cold_lit", perm_hot_cold_lit),
        ("R7_chunk16_oracle", |b| perm_chunked_oracle_tour(b, 16)),
        ("R8_oracle_tour", perm_oracle_tour),
    ];

    let mut relab_file =
        File::create(format!("{out_dir}/relabel-233.tsv")).expect("create relabel-233.tsv");
    writeln!(
        relab_file,
        "strategy\thops\tl1_miss_1l\tl2_miss_1l\tl1_miss_8l\tl2_miss_8l\tsame_line_pct\tseq_line_pct\tmean_abs_jump\tvm_1l_ms\tvm_8l_ms\tvm_build_sigma_ms\tvm_apply_conj_ms"
    )
    .unwrap();

    for (name, pfn) in &strategies {
        let mut tot = ChaseMetrics::default();
        let mut conj_blocks: Vec<(Vec<u32>, u32, u32, [u32; 8], [usize; 8])> =
            Vec::with_capacity(233);
        let t_sigma0 = Instant::now();
        let mut sigmas = Vec::with_capacity(233);
        for blk in &built_blocks {
            sigmas.push(pfn(blk));
        }
        let build_sigma_ms = t_sigma0.elapsed().as_secs_f64() * 1000.0;

        let t_conj0 = Instant::now();
        for (bi, blk) in built_blocks.iter().enumerate() {
            let (ne, nmark) = if *name == "R0_control" {
                (blk.edges.clone(), blk.mark)
            } else {
                conjugate_edges(&blk.edges, blk.mark, blk.bits, &sigmas[bi])
            };
            // Precompute 8-lane start points from exact tour
            let mask = (1u32 << blk.bits) - 1;
            let mut starts = [0u32; 8];
            let mut lens = [0usize; 8];
            let base_len = blk.m / 8;
            let extra = blk.m % 8;
            let mut cur = nmark as usize;
            for lane in 0..8 {
                let len = base_len + usize::from(lane < extra);
                starts[lane] = cur as u32;
                lens[lane] = len;
                for _ in 0..len {
                    cur = (ne[cur] & mask) as usize;
                }
            }
            conj_blocks.push((ne, nmark, blk.bits, starts, lens));
        }
        let apply_conj_ms = t_conj0.elapsed().as_secs_f64() * 1000.0;

        // Verify exactness on 233/233 blocks & simulate exact L1d/L2 caches
        for (bi, (ne, nmark, bits, _, _)) in conj_blocks.iter().enumerate() {
            let (cm, _) = measure_chase_cache(
                ne,
                *nmark,
                *bits,
                &mut l1,
                &mut l2,
                Some(&ref_codes_all[bi]),
            );
            tot.hops += cm.hops;
            tot.l1_misses_1l += cm.l1_misses_1l;
            tot.l2_misses_1l += cm.l2_misses_1l;
            tot.l1_misses_8l += cm.l1_misses_8l;
            tot.l2_misses_8l += cm.l2_misses_8l;
            tot.same_line += cm.same_line;
            tot.seq_next_line += cm.seq_next_line;
            tot.abs_jump_sum += cm.abs_jump_sum;
        }

        // Measure 1-lane and 8-lane real chase micro-kernel (5 rounds, median ms across all 233 blocks)
        let mut t1_runs = Vec::with_capacity(5);
        let mut t8_runs = Vec::with_capacity(5);
        let mut chk = 0u64;
        for _ in 0..5 {
            let t0 = Instant::now();
            for (ne, nmark, bits, _, _) in &conj_blocks {
                chk ^= run_chase_1lane_kernel(ne, *nmark, *bits);
            }
            t1_runs.push(t0.elapsed().as_secs_f64() * 1000.0);

            let t1 = Instant::now();
            for (ne, _, bits, starts, lens) in &conj_blocks {
                chk ^= run_chase_8lane_kernel(ne, starts, lens, *bits);
            }
            t8_runs.push(t1.elapsed().as_secs_f64() * 1000.0);
        }
        black_box(chk);
        t1_runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        t8_runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let vm_1l = t1_runs[2];
        let vm_8l = t8_runs[2];

        let h = tot.hops as f64;
        let l1_1 = tot.l1_misses_1l as f64 / h;
        let l2_1 = tot.l2_misses_1l as f64 / h;
        let l1_8 = tot.l1_misses_8l as f64 / h;
        let l2_8 = tot.l2_misses_8l as f64 / h;
        let same_p = 100.0 * tot.same_line as f64 / h;
        let seq_p = 100.0 * (tot.same_line + tot.seq_next_line) as f64 / h;
        let mean_jmp = tot.abs_jump_sum as f64 / h;

        eprintln!(
            "  {name:20} | L1(8L)={:.1}% L2(8L)={:.1}% | L1(1L)={:.1}% L2(1L)={:.1}% | seq={:.1}% | jmp={:7.0} | VM 1L={:6.1}ms 8L={:5.1}ms | build={:5.1}ms conj={:5.1}ms",
            100.0 * l1_8, 100.0 * l2_8, 100.0 * l1_1, 100.0 * l2_1, seq_p, mean_jmp, vm_1l, vm_8l, build_sigma_ms, apply_conj_ms
        );
        writeln!(
            relab_file,
            "{name}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.3}\t{:.3}\t{:.1}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            tot.hops, l1_1, l2_1, l1_8, l2_8, same_p, seq_p, mean_jmp, vm_1l, vm_8l, build_sigma_ms, apply_conj_ms
        )
        .unwrap();
    }

    // =========================================================================
    // EXPERIMENT 2: LIMIT Sweep (4, 8, 12, 16, 20, 24, 32, 48, 64) on 233 Open blocks
    // =========================================================================
    eprintln!("\n=== EXPERIMENT 2: THICK-RUN LIMIT SWEEP ON ALL 233 OPEN BLOCKS ===");
    let mut lim_file =
        File::create(format!("{out_dir}/limit-sweep-233.tsv")).expect("create limit-sweep-233.tsv");
    writeln!(
        lim_file,
        "limit\tm\tstrips\tsteps\tputs\tbands\tbands_long\tlong_spells\tlit_visits\tinline_visits\tspelling_bytes\tl1_miss_8l\tl2_miss_8l"
    )
    .unwrap();

    for &lim in &[4u32, 8, 12, 16, 20, 24, 32, 48, 64] {
        let mut tot_m = 0u64;
        let mut tot_strips = 0u64;
        let mut tot_steps = 0u64;
        let mut tot_puts = 0u64;
        let mut tot_bands = 0u64;
        let mut tot_bands_long = 0u64;
        let mut tot_long_spells = 0u64;
        let mut tot_lit = 0u64;
        let mut tot_inl = 0u64;
        let mut tot_sp_bytes = 0u64;
        let mut tot_l1_8 = 0u64;
        let mut tot_l2_8 = 0u64;

        for b in &open_blocks {
            LAST_ELIM_STEPS.store(0, Ordering::Relaxed);
            LAST_ELIM_PUTS.store(0, Ordering::Relaxed);
            let (_, _, f, heads, cursors) =
                core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, lim, &mut out);
            let st = LAST_ELIM_STEPS.load(Ordering::Relaxed);
            let pt = LAST_ELIM_PUTS.load(Ordering::Relaxed);
            let m = f.m as usize;
            let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
            tot_m += m as u64;
            tot_strips += f.thick.iter().map(|&x| u64::from(x)).sum::<u64>();
            tot_steps += st;
            tot_puts += pt;
            tot_bands += core.bands.len() as u64;
            for &bd in &core.bands {
                if core.lens[bd.code() as usize] == LONG {
                    tot_bands_long += 1;
                }
            }
            tot_sp_bytes += core.spelling.len() as u64;
            for i in 0..m {
                let code = if wide {
                    core.extra[i] as usize
                } else {
                    (core.edges[i] >> bits) as usize
                };
                let l = core.lens[code];
                if l == LONG {
                    tot_long_spells += 1;
                } else if l == 1 {
                    tot_lit += 1;
                } else {
                    tot_inl += 1;
                }
            }
            // Simulate 8-lane cache on edges[..m]
            let (cm, _) = measure_chase_cache(&core.edges[..m], f.mark, bits, &mut l1, &mut l2, None);
            tot_l1_8 += cm.l1_misses_8l;
            tot_l2_8 += cm.l2_misses_8l;
        }
        let l1r = tot_l1_8 as f64 / tot_m as f64;
        let l2r = tot_l2_8 as f64 / tot_m as f64;
        eprintln!(
            "  LIMIT={lim:2} | m={tot_m:10} | strips={tot_strips:8} | steps={tot_steps:9} | puts={tot_puts:8} | bands={tot_bands:8} (long={tot_bands_long:6}) | long_sp={tot_long_spells:7} | L1={:.1}% L2={:.1}%",
            100.0 * l1r, 100.0 * l2r
        );
        writeln!(
            lim_file,
            "{lim}\t{tot_m}\t{tot_strips}\t{tot_steps}\t{tot_puts}\t{tot_bands}\t{tot_bands_long}\t{tot_long_spells}\t{tot_lit}\t{tot_inl}\t{tot_sp_bytes}\t{:.6}\t{:.6}",
            l1r, l2r
        )
        .unwrap();
    }

    // =========================================================================
    // EXPERIMENT 3: Word-Length Distribution & Word-Cap Trade-off (233 Open blocks)
    // =========================================================================
    eprintln!("\n=== EXPERIMENT 3: WORD-LENGTH DISTRIBUTION & WORD-CAP TRADE-OFF ===");
    let mut wcap_file =
        File::create(format!("{out_dir}/wordcap-233.tsv")).expect("create wordcap-233.tsv");
    writeln!(wcap_file, "bin\tvisits\tvisit_pct\tbytes\tbyte_pct").unwrap();
    let bin_names = ["1B", "2..4B", "5..8B", "9..16B", "17..32B", "33..64B", "65..128B", ">128B"];
    for i in 0..8 {
        eprintln!(
            "  {:8}: {:10} visits ({:5.2}%) | {:11} bytes ({:5.2}%)",
            bin_names[i],
            len_hist[i],
            100.0 * len_hist[i] as f64 / total_visits as f64,
            len_bytes_hist[i],
            100.0 * len_bytes_hist[i] as f64 / total_bytes as f64
        );
        writeln!(
            wcap_file,
            "{}\t{}\t{:.4}\t{}\t{:.4}",
            bin_names[i],
            len_hist[i],
            100.0 * len_hist[i] as f64 / total_visits as f64,
            len_bytes_hist[i],
            100.0 * len_bytes_hist[i] as f64 / total_bytes as f64
        )
        .unwrap();
    }
    writeln!(wcap_file, "\n# wcap\tadded_visits\tremoved_long_spells").unwrap();
    for (i, &wmax) in wcaps.iter().enumerate() {
        eprintln!(
            "  W_max={wmax:3}B: added_visits=+{:10} (+{:5.1}% m) | removed_long_spells={:9}",
            wcap_added_visits[i],
            100.0 * wcap_added_visits[i] as f64 / total_visits as f64,
            wcap_removed_long[i]
        );
        writeln!(
            wcap_file,
            "wcap_{wmax}\t{}\t{}",
            wcap_added_visits[i], wcap_removed_long[i]
        )
        .unwrap();
    }

    // =========================================================================
    // EXPERIMENT 4: Selective Independent Hot-Byte Thin-Row Folding (233 Open blocks)
    // =========================================================================
    eprintln!("\n=== EXPERIMENT 4: SELECTIVE INDEPENDENT HOT-BYTE FOLDING (K=1,2,4,8,16) ===");
    let mut hb_file =
        File::create(format!("{out_dir}/hotbyte-fold-233.tsv")).expect("create hotbyte-fold-233.tsv");
    writeln!(
        hb_file,
        "k_bytes\ttot_m\telim_visits\telim_pct\tnew_codes\tone_use_codes\tlong_created\trows_touched"
    )
    .unwrap();

    for &k_bytes in &[1usize, 2, 4, 8, 16] {
        let mut tot_m = 0u64;
        let mut tot_elim = 0u64;
        let mut tot_new_codes = 0u64;
        let mut tot_one_use = 0u64;
        let mut tot_long_created = 0u64;
        let mut tot_touched = 0u64;

        for blk in &built_blocks {
            let mask = (1u32 << blk.bits) - 1;
            tot_m += blk.m as u64;
            // Count 1-byte literal rows per byte
            let mut lit_cnt = [0u32; 256];
            for i in 0..blk.m {
                if blk.word_len[i] == 1 && i as u32 != blk.mark {
                    lit_cnt[blk.first_byte[i] as usize] += 1;
                }
            }
            // Pick top k_bytes by literal count
            let mut ord: Vec<usize> = (0..256).collect();
            ord.sort_by(|&a, &b| lit_cnt[b].cmp(&lit_cnt[a]));
            let mut is_hot = [false; 256];
            for &c in ord.iter().take(k_bytes) {
                is_hot[c] = true;
            }
            // A row `j` is eliminated if:
            //   pred(j) is NOT eliminated (independent set!), word_len[j] == 1, is_hot[first_byte[j]],
            //   j != mark, and word_len[pred(j)] + 1 <= 16 (no new LONG words!)
            // Compute pred[nxt] = i (actually we check forward: if i is NOT hot-lit and next(i) IS hot-lit, fold next(i) into i!)
            let mut folded_pairs: std::collections::HashMap<(u32, u8), u32> =
                std::collections::HashMap::new();
            for i in 0..blk.m {
                let i_hot = blk.word_len[i] == 1
                    && is_hot[blk.first_byte[i] as usize]
                    && i as u32 != blk.mark;
                if i_hot {
                    continue;
                }
                let nxt = (blk.edges[i] & mask) as usize;
                let nxt_hot = blk.word_len[nxt] == 1
                    && is_hot[blk.first_byte[nxt] as usize]
                    && nxt as u32 != blk.mark;
                if nxt_hot {
                    tot_touched += 1;
                    if blk.word_len[i] + 1 <= 16 {
                        tot_elim += 1;
                        let code_i = blk.edges[i] >> blk.bits;
                        let b_nxt = blk.first_byte[nxt];
                        *folded_pairs.entry((code_i, b_nxt)).or_insert(0) += 1;
                    } else {
                        tot_long_created += 1;
                    }
                }
            }
            tot_new_codes += folded_pairs.len() as u64;
            tot_one_use += folded_pairs.values().filter(|&&c| c == 1).count() as u64;
        }
        eprintln!(
            "  K={k_bytes:2} hot bytes | elim={tot_elim:9} ({:5.2}% of m) | new_codes={tot_new_codes:7} (1-use={tot_one_use:6}, {:.1}%) | skipped_long={tot_long_created:6}",
            100.0 * tot_elim as f64 / tot_m as f64,
            100.0 * tot_one_use as f64 / tot_new_codes.max(1) as f64
        );
        writeln!(
            hb_file,
            "{k_bytes}\t{tot_m}\t{tot_elim}\t{:.4}\t{tot_new_codes}\t{tot_one_use}\t{tot_long_created}\t{tot_touched}",
            100.0 * tot_elim as f64 / tot_m as f64
        )
        .unwrap();
    }

    eprintln!("\nAll 4 experiment TSVs written to {out_dir}/.");
}
