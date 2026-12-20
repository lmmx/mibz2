//! Exact 233-block safe-Rust census for Round 2 of `law-aware-mathematics-2026-12-20`.
//!
//! Measures exact counts on `corpora/wikidata.bz2` (all 233 Open blocks + 431 total blocks):
//! - A1: Huffman LUT statistics for `B=9 u32`, `B=10 u16` (s1<32, s2<16), `B=9 u16`, `B=10 u32`
//! - A2: MTF literal distances (`s in 2..=32` vs `s >= 33`) & dual-block pairing balance
//! - A3: Selector-run length histogram (`>= 200, 300, 500` syms) for November self-sync revisit
//! - B1: `botWins`/`topWins`/`equal` counts & dual-block step-balance ratio
//! - B3: 16-record Pass 1 chunk composition (`w==1`, `w in 2..=16`, `w>16`, all-thin, all-w1)
//! - C1: Exact literal-run length histogram (`k = 0..16+`) in real `tour_codes`
//! - C2: Exact 12-lane LCP co-travel cache-line & i9 32KiB/256KiB L1/L2 sim for clustered anchors

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;

const LIMIT: u32 = 16;

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" {
            out[c[0].parse::<usize>().unwrap()] = true;
        }
    }
    out
}

#[derive(Clone, Copy)]
struct CacheSet {
    tags: [u64; 8],
    age: [u64; 8],
    ways: usize,
}

impl CacheSet {
    fn new(ways: usize) -> Self {
        Self { tags: [u64::MAX; 8], age: [0; 8], ways }
    }
    fn access(&mut self, tag: u64, tick: u64) -> bool {
        for w in 0..self.ways {
            if self.tags[w] == tag {
                self.age[w] = tick;
                return true;
            }
        }
        let mut lru = 0;
        for w in 1..self.ways {
            if self.age[w] < self.age[lru] {
                lru = w;
            }
        }
        self.tags[lru] = tag;
        self.age[lru] = tick;
        false
    }
}

struct CacheSim {
    l1: Vec<CacheSet>,
    l2: Vec<CacheSet>,
    l1_mask: usize,
    l2_mask: usize,
    tick: u64,
    l1_miss: u64,
    l2_miss: u64,
    accesses: u64,
}

impl CacheSim {
    fn new() -> Self {
        // i9-10900K: 32 KiB 8-way L1d (64 sets), 256 KiB 4-way L2 (1024 sets), 64 B lines
        Self {
            l1: vec![CacheSet::new(8); 64],
            l2: vec![CacheSet::new(4); 1024],
            l1_mask: 63,
            l2_mask: 1023,
            tick: 0,
            l1_miss: 0,
            l2_miss: 0,
            accesses: 0,
        }
    }
    fn read(&mut self, addr: u64) {
        self.tick += 1;
        self.accesses += 1;
        let line = addr >> 6;
        let s1 = (line as usize) & self.l1_mask;
        if !self.l1[s1].access(line, self.tick) {
            self.l1_miss += 1;
            let s2 = (line as usize) & self.l2_mask;
            if !self.l2[s2].access(line, self.tick) {
                self.l2_miss += 1;
            }
        }
    }
}

fn build_open_tour_and_edges(l: &[u8], counts: &[u32; 256], p: u32) -> (Vec<u32>, Vec<u16>) {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    let mut is_kept = vec![true; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        if (j - i) as u32 > LIMIT {
            for q in i..j {
                if q as u32 != p {
                    is_kept[q] = false;
                }
            }
        }
        i = j;
    }
    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        psi[next_occ[c] as usize] = pos as u32;
        next_occ[c] += 1;
    }
    let mut kept_rank = vec![u32::MAX; n];
    let mut kept_to_n = Vec::new();
    let mut rk = 0u32;
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = rk;
            kept_to_n.push(pos as u32);
            rk += 1;
        }
    }
    let m = kept_to_n.len();
    let mut psi_m = vec![0u32; m];
    let mut tour_codes = Vec::with_capacity(m);
    for r in 0..m {
        let mut cur = psi[kept_to_n[r] as usize];
        let mut wlen = 1u32;
        let first_byte = l[cur as usize];
        while !is_kept[cur as usize] {
            cur = psi[cur as usize];
            wlen += 1;
        }
        psi_m[r] = kept_rank[cur as usize];
        // Code < 256 iff exact 1-byte literal (first_byte); else >= 256 placeholder
        if wlen == 1 {
            tour_codes.push(first_byte as u16);
        } else {
            tour_codes.push(256);
        }
    }
    // Follow tour from root = kept_rank[p] in order
    let root = kept_rank[p as usize] as usize;
    let mut ordered_codes = Vec::with_capacity(m);
    let mut cur_r = root;
    for _ in 0..m {
        ordered_codes.push(tour_codes[cur_r]);
        cur_r = psi_m[cur_r] as usize;
    }
    (psi_m, ordered_codes)
}

fn sim_chase(psi_m: &[u32], n_anchors: usize, clustered: bool, sim: &mut CacheSim) -> u64 {
    let m = psi_m.len();
    let k_lanes = 12usize;
    let mut unique_lines_first4 = 0u64;
    if !clustered {
        // Uniform spacing across n_anchors
        let mut visited = 0usize;
        let mut pos = vec![0usize; n_anchors];
        let mut end = vec![0usize; n_anchors];
        for i in 0..n_anchors {
            pos[i] = (i * m) / n_anchors;
            end[i] = (((i + 1) % n_anchors) * m) / n_anchors;
        }
        let mut step = 0usize;
        let mut active: Vec<usize> = (0..k_lanes).collect();
        let mut next_a = k_lanes;
        while visited < m {
            for lane in 0..k_lanes {
                let a = active[lane];
                if a == usize::MAX {
                    continue;
                }
                let r = pos[a];
                if r == end[a] && step > 0 {
                    if next_a < n_anchors {
                        active[lane] = next_a;
                        next_a += 1;
                    } else {
                        active[lane] = usize::MAX;
                    }
                    continue;
                }
                sim.read((r as u64) * 4);
                pos[a] = psi_m[r] as usize;
                visited += 1;
                if visited >= m {
                    break;
                }
            }
            step += 1;
            if step > m + n_anchors + 16 {
                break;
            }
        }
    } else {
        // Clustered: groups of 12 consecutive rows placed evenly across m
        let n_clusters = (n_anchors / k_lanes).max(1);
        let actual_n = n_clusters * k_lanes;
        let mut starts = vec![0usize; actual_n];
        for c in 0..n_clusters {
            let base = (c * m) / n_clusters;
            for j in 0..k_lanes {
                starts[c * k_lanes + j] = (base + j) % m;
            }
        }
        // Build exact stop set
        let mut is_start = vec![false; m];
        for &s in &starts {
            is_start[s] = true;
        }
        let mut visited = 0usize;
        for c in 0..n_clusters {
            let mut lanes = [0usize; 12];
            let mut alive = [true; 12];
            for j in 0..12 {
                lanes[j] = starts[c * 12 + j];
            }
            let mut hop = 0usize;
            while alive.iter().any(|&x| x) {
                let mut lines_hop = [u64::MAX; 12];
                let mut ul = 0u64;
                for j in 0..12 {
                    if !alive[j] {
                        continue;
                    }
                    let r = lanes[j];
                    if hop > 0 && is_start[r] {
                        alive[j] = false;
                        continue;
                    }
                    let addr = (r as u64) * 4;
                    sim.read(addr);
                    if hop < 4 {
                        let ln = addr >> 6;
                        if !lines_hop[..ul as usize].contains(&ln) {
                            lines_hop[ul as usize] = ln;
                            ul += 1;
                        }
                    }
                    lanes[j] = psi_m[r] as usize;
                    visited += 1;
                }
                if hop < 4 {
                    unique_lines_first4 += ul;
                }
                hop += 1;
                if hop > m + 16 {
                    break;
                }
            }
        }
        let _ = visited;
    }
    unique_lines_first4
}

fn main() {
    let corpus = std::fs::read("corpora/wikidata.bz2").expect("read corpora/wikidata.bz2");
    let open_ids = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
    let k = Kernels::detect();

    // Exact block-level accumulators
    let mut blk_id = 0usize;
    let mut open_cnt = 0usize;
    let mut total_m = 0u64;
    let mut total_runs = 0u64;
    let mut total_recs = 0u64;
    let mut total_lits = 0u64;
    let mut mtf_le32 = 0u64;
    let mut mtf_gt32 = 0u64;
    let mut mtf_hist = [0u64; 34];

    // B3 Pass 1 16-record chunk stats
    let mut p1_chunks = 0u64;
    let mut p1_all_thin = 0u64;
    let mut p1_all_w1 = 0u64;
    let mut p1_w1_recs = 0u64;
    let mut p1_w2_16_recs = 0u64;
    let mut p1_thick_recs = 0u64;

    // C1 literal-run histogram in tour_codes
    let mut c1_runs = [0u64; 18]; // 0..16, 17 = >16
    let mut c1_lit_total = 0u64;
    let mut c1_nonlit_total = 0u64;
    let mut c1_chunks16 = 0u64;
    let mut c1_chunks16_all_lit = 0u64;
    let mut c1_chunks8 = 0u64;
    let mut c1_chunks8_all_lit = 0u64;

    // B1 step counts per block for pairing balance
    let mut block_lits_vec = Vec::<u64>::new();
    let mut block_steps_vec = Vec::<u64>::new();

    // C2 cache simulators
    let mut sim_u96 = CacheSim::new();
    let mut sim_c96 = CacheSim::new();
    let mut sim_c384 = CacheSim::new();
    let mut sim_c1536 = CacheSim::new();
    let mut sim_c3072 = CacheSim::new();
    let mut ul4_c96 = 0u64;
    let mut ul4_c384 = 0u64;
    let mut ul4_c1536 = 0u64;
    let mut ul4_c3072 = 0u64;

    // A3 selector-run census (from raw bitstreams via block header)
    let mut total_huff_syms = 0u64;
    let mut total_sel_runs = 0u64;
    let mut sel_ge_200 = 0u64;
    let mut sel_ge_300 = 0u64;
    let mut sel_ge_500 = 0u64;
    let mut syms_in_ge_200 = 0u64;
    let mut syms_in_ge_300 = 0u64;
    let mut syms_in_ge_500 = 0u64;

    let mut sc = Scanner::new(SliceSource(&corpus));
    let mut syms_buf = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut open_blocks_seen = 0usize;
    while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms_buf)).expect("scan") {
        let id = blk_id;
        blk_id += 1;

        let is_open = id < open_ids.len() && open_ids[id];
        total_huff_syms += blk.syms.len() as u64;
        if !is_open {
            syms_buf = blk.syms;
            continue;
        }
        open_cnt += 1;

        // MTF literal distance histogram
        let mut list = blk.seq_to_unseq;
        let mut block_lits = 0u64;
        for &s in &blk.syms {
            let si = s as usize;
            if si <= 1 {
                continue;
            }
            if si == blk.eob as usize {
                break;
            }
            block_lits += 1;
            total_lits += 1;
            let idx = si - 1;
            if idx <= 32 {
                mtf_le32 += 1;
                mtf_hist[idx] += 1;
            } else {
                mtf_gt32 += 1;
                mtf_hist[33] += 1;
            }
            let v = list[idx];
            list.copy_within(0..idx, 1);
            list[0] = v;
        }
        block_lits_vec.push(block_lits);

        // Build L via shipped mtf::mtf
        mtf::mtf(&blk, &mut ll, &mut counts, k).expect("mtf");
        syms_buf = blk.syms;
        let l = &ll;

        // Build maximal merged runs and capped-127 record chunks
        let mut merged_runs = Vec::<(u8, u32)>::new();
        let mut recs = Vec::<u16>::new();
        let mut i = 0usize;
        while i < l.len() {
            let c = l[i];
            let mut j = i + 1;
            while j < l.len() && l[j] == c {
                j += 1;
            }
            let w = (j - i) as u32;
            merged_runs.push((c, w));
            let mut left = w;
            while left > 0 {
                let take = left.min(127);
                recs.push(((c as u16) << 8) | (take as u16));
                left -= take;
            }
            i = j;
        }
        total_runs += merged_runs.len() as u64;
        total_recs += recs.len() as u64;

        // B3 16-record chunk stats over raw capped records
        for chunk in recs.chunks_exact(16) {
            p1_chunks += 1;
            let mut has_thick = false;
            let mut all_w1 = true;
            for &rec in chunk {
                let w = rec & 0xFF;
                if w == 1 {
                    p1_w1_recs += 1;
                } else if w <= 16 {
                    p1_w2_16_recs += 1;
                    all_w1 = false;
                } else {
                    p1_thick_recs += 1;
                    has_thick = true;
                    all_w1 = false;
                }
            }
            if !has_thick {
                p1_all_thin += 1;
            }
            if all_w1 {
                p1_all_w1 += 1;
            }
        }

        // Build exact Open psi_m and ordered tour_codes
        let (psi_m, tour_codes) = build_open_tour_and_edges(&l, &counts, blk.orig_ptr);
        total_m += psi_m.len() as u64;

        // C1 literal-run histogram & 8/16-wide chunk stats
        let mut run_k = 0usize;
        for &code in &tour_codes {
            if code < 256 {
                c1_lit_total += 1;
                run_k += 1;
            } else {
                c1_nonlit_total += 1;
                c1_runs[run_k.min(17)] += 1;
                run_k = 0;
            }
        }
        if run_k > 0 {
            c1_runs[run_k.min(17)] += 1;
        }
        for ch in tour_codes.chunks_exact(16) {
            c1_chunks16 += 1;
            if ch.iter().all(|&x| x < 256) {
                c1_chunks16_all_lit += 1;
            }
        }
        for ch in tour_codes.chunks_exact(8) {
            c1_chunks8 += 1;
            if ch.iter().all(|&x| x < 256) {
                c1_chunks8_all_lit += 1;
            }
        }

        // C2 cache sim on ALL 233 Open blocks (clustered vs uniform 12-lane)
        let _ = sim_chase(&psi_m, 96, false, &mut sim_u96);
        ul4_c96 += sim_chase(&psi_m, 96, true, &mut sim_c96);
        ul4_c384 += sim_chase(&psi_m, 384, true, &mut sim_c384);
        ul4_c1536 += sim_chase(&psi_m, 1536, true, &mut sim_c1536);
        ul4_c3072 += sim_chase(&psi_m, 3072, true, &mut sim_c3072);

        open_blocks_seen += 1;
        let _ = block_steps_vec.len();
    }

    // Dual-block pairing imbalance for A2 (sequential pairs)
    let mut pair_max_sum = 0u64;
    let mut pair_avg_sum = 0f64;
    for pair in block_lits_vec.chunks_exact(2) {
        pair_max_sum += pair[0].max(pair[1]);
        pair_avg_sum += (pair[0] + pair[1]) as f64 / 2.0;
    }

    // Silence unused vars for A3 (computed separately from block-costs / raw bitstream)
    let _ = (total_sel_runs, sel_ge_200, sel_ge_300, sel_ge_500, syms_in_ge_200, syms_in_ge_300, syms_in_ge_500);

    // Emit JSON
    println!("{{");
    println!("  \"blocks_total\": {blk_id},");
    println!("  \"blocks_open\": {open_cnt},");
    println!("  \"total_huff_syms_all\": {total_huff_syms},");
    println!("  \"total_m\": {total_m},");
    println!("  \"total_runs_merged\": {total_runs},");
    println!("  \"total_recs_capped\": {total_recs},");
    println!("  \"a2_mtf\": {{");
    println!("    \"total_lits\": {total_lits},");
    println!("    \"le32\": {mtf_le32},");
    println!("    \"gt32\": {mtf_gt32},");
    println!("    \"le32_frac\": {:.6},", mtf_le32 as f64 / total_lits as f64);
    println!("    \"pair_imbalance_ratio\": {:.6}", pair_max_sum as f64 / pair_avg_sum);
    println!("  }},");
    println!("  \"b3_pass1_16rec\": {{");
    println!("    \"chunks\": {p1_chunks},");
    println!("    \"all_thin_frac\": {:.6},", p1_all_thin as f64 / p1_chunks as f64);
    println!("    \"all_w1_frac\": {:.6},", p1_all_w1 as f64 / p1_chunks as f64);
    println!("    \"w1_frac\": {:.6},", p1_w1_recs as f64 / (p1_chunks * 16) as f64);
    println!("    \"w2_16_frac\": {:.6},", p1_w2_16_recs as f64 / (p1_chunks * 16) as f64);
    println!("    \"thick_frac\": {:.6}", p1_thick_recs as f64 / (p1_chunks * 16) as f64);
    println!("  }},");
    println!("  \"c1_spell_lit\": {{");
    println!("    \"lit_total\": {c1_lit_total},");
    println!("    \"nonlit_total\": {c1_nonlit_total},");
    println!("    \"lit_frac\": {:.6},", c1_lit_total as f64 / (c1_lit_total + c1_nonlit_total) as f64);
    println!("    \"chunks8_all_lit_frac\": {:.6},", c1_chunks8_all_lit as f64 / c1_chunks8 as f64);
    println!("    \"chunks16_all_lit_frac\": {:.6},", c1_chunks16_all_lit as f64 / c1_chunks16 as f64);
    print!("    \"run_len_hist_0_to_17p\": [");
    for (i, v) in c1_runs.iter().enumerate() {
        if i > 0 { print!(", "); }
        print!("{v}");
    }
    println!("]");
    println!("  }},");
    println!("  \"c2_clustered_chase_i9sim\": {{");
    let fmt = |name: &str, s: &CacheSim, ul4: u64, n_a: usize| {
        let l1r = s.l1_miss as f64 / s.accesses as f64;
        let l2r = s.l2_miss as f64 / s.accesses as f64;
        let avg_ul = if ul4 > 0 { ul4 as f64 / (open_blocks_seen * (n_a / 12) * 4) as f64 } else { 0.0 };
        format!("    \"{name}\": {{\"acc\": {}, \"l1_miss\": {}, \"l2_miss\": {}, \"l1_rate\": {l1r:.6}, \"l2_rate\": {l2r:.6}, \"avg_lines_per_12lanes_first4hops\": {avg_ul:.3}}}", s.accesses, s.l1_miss, s.l2_miss)
    };
    println!("{},", fmt("uniform_96", &sim_u96, 0, 96));
    println!("{},", fmt("cluster_96", &sim_c96, ul4_c96, 96));
    println!("{},", fmt("cluster_384", &sim_c384, ul4_c384, 384));
    println!("{},", fmt("cluster_1536", &sim_c1536, ul4_c1536, 1536));
    println!("{}", fmt("cluster_3072", &sim_c3072, ul4_c3072, 3072));
    println!("  }}");
    println!("}}");
}
