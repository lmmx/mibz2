#![forbid(unsafe_code)]
//! Rank-3 retained-row selection search across all 233 Open Wikidata blocks.
//! Evaluates genuinely distinct choices of which rows `S ⊆ [0..n)` to keep, targeting
//! 25-40% reduction in `m` with low construction overhead (planner Rank 3), plus exact
//! set-associative L1/L2 cache simulation and real micro-kernel timing for non-WordIET
//! direct literal-bigram contraction.
//!
//! Research only: zero `src/` edits.

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    maximal, open_cap, starts, Cap, First, OpenCore, Pass, Queues, Spill, INLINE,
    LAST_ELIM_PUTS, LAST_ELIM_STEPS, LONG, PROD_LIMIT,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::time::Instant;

struct BlockData {
    records: Vec<u16>,
    n: usize,
    p: u32,
    f_starts: [u32; 256],
    top_bytes_order: [u8; 256], // sorted descending by byte frequency in block
    pair_rank: Vec<u16>,        // 256*256 -> rank (0 = most frequent (L, F) pair in block)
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
            let f_starts = starts(counts);
            let mut order: [u8; 256] = std::array::from_fn(|i| i as u8);
            order.sort_by(|&a, &b| counts[b as usize].cmp(&counts[a as usize]));

            // Compute exact (L, F) pair frequencies for this block
            let mut pair_cnt = vec![0u32; 65536];
            let mut fb = 0usize;
            maximal(&records, |c, pos, width| {
                while fb + 1 < 256 && f_starts[fb + 1] <= pos {
                    fb += 1;
                }
                pair_cnt[(usize::from(c) << 8) | fb] += width;
            });
            let mut pairs: Vec<(u32, usize)> = pair_cnt
                .iter()
                .enumerate()
                .filter(|(_, &cnt)| cnt > 0)
                .map(|(idx, &cnt)| (cnt, idx))
                .collect();
            pairs.sort_by(|a, b| b.0.cmp(&a.0));
            let mut pair_rank = vec![u16::MAX; 65536];
            for (rank, &(_, idx)) in pairs.iter().enumerate() {
                pair_rank[idx] = rank.min(u16::MAX as usize - 1) as u16;
            }

            open_blocks.push(BlockData {
                records,
                n,
                p,
                f_starts,
                top_bytes_order: order,
                pair_rank,
            });
        }
        syms = b.syms;
    }
    open_blocks
}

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

fn sim_8lane_cache(
    next: &[u32],
    start: u32,
    l1: &mut SetAssocLru<64, 8>,
    l2: &mut SetAssocLru<1024, 4>,
) -> (u64, u64) {
    let m = next.len();
    if m == 0 {
        return (0, 0);
    }
    let mut lane_starts = [start; 8];
    let stride = (m / 8).max(1);
    let mut cur = start;
    for step in 0..m {
        if step % stride == 0 {
            let lane = step / stride;
            if lane < 8 {
                lane_starts[lane] = cur;
            }
        }
        cur = next[cur as usize];
    }
    let mut lane_lens = [0usize; 8];
    for l in 0..7 {
        lane_lens[l] = stride;
    }
    lane_lens[7] = m.saturating_sub(7 * stride);

    l1.reset();
    l2.reset();
    let mut pos = lane_starts;
    let mut rem = lane_lens;
    let mut l1_miss = 0u64;
    let mut l2_miss = 0u64;
    loop {
        let mut any = false;
        for l in 0..8 {
            if rem[l] > 0 {
                any = true;
                let idx = pos[l];
                let line = idx >> 4;
                if !l1.access(line) {
                    l1_miss += 1;
                    if !l2.access(line) {
                        l2_miss += 1;
                    }
                }
                pos[l] = next[idx as usize];
                rem[l] -= 1;
            }
        }
        if !any {
            break;
        }
    }
    (l1_miss, l2_miss)
}

#[derive(Default)]
struct PolicyTotals {
    m: u64,
    strips: u64,
    steps: u64,
    puts: u64,
    spelling_bytes: u64,
    bands: u64,
    long_codes: u64,
    long_spells: u64,
    l1_miss: u64,
    l2_miss: u64,
    a6a_ns: u64,
    a6b_ns: u64,
    wire_ns: u64,
    exact_ok: usize,
}

fn eval_wordiet_policy<F>(
    blocks: &[BlockData],
    ref_lens: &[usize],
    mut make_pred: F,
) -> PolicyTotals
where
    F: FnMut(&BlockData) -> Box<dyn FnMut(u8, u32, u32, u8) -> bool>,
{
    let mut core = OpenCore::default();
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut next_buf = Vec::new();
    let mut tot = PolicyTotals::default();

    for (bi, blk) in blocks.iter().enumerate() {
        let mut pred = make_pred(blk);
        LAST_ELIM_STEPS.store(0, Ordering::Relaxed);
        LAST_ELIM_PUTS.store(0, Ordering::Relaxed);
        let (t_a6a, t_a6b, f, _q_starts, cursors) =
            core.run_a6a_flat_q_a6b_pred(&blk.records, blk.n as u32, blk.p, &blk.f_starts, |c, x, w, fb| {
                pred(c, x, w, fb)
            });
        let steps = LAST_ELIM_STEPS.load(Ordering::Relaxed);
        let puts = LAST_ELIM_PUTS.load(Ordering::Relaxed);
        let m = f.m as usize;
        let tw = Instant::now();
        let (bits, wide) = core.wire_forward_flat_q(m, &cursors);
        let t_wire = tw.elapsed().as_nanos() as u64;

        let mask = (1u32 << bits) - 1;
        next_buf.resize(m, 0);
        let mut cur = f.mark;
        let mut long_visits = 0u64;
        let mut spelled_bytes = 0usize;
        for i in 0..m {
            let e = core.edges[i];
            next_buf[i] = e & mask;
        }
        // Walk cycle to verify exact length & count long_spells
        for _ in 0..m {
            let e = core.edges[cur as usize];
            let code = if wide {
                core.extra[cur as usize] as usize
            } else {
                (e >> bits) as usize
            };
            let len = core.lens[code];
            if len == LONG {
                long_visits += 1;
                let slot = &core.inline16[code];
                let s = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]) as usize;
                let en = u32::from_le_bytes([slot[4], slot[5], slot[6], slot[7]]) as usize;
                spelled_bytes += en - s;
            } else {
                spelled_bytes += len as usize;
            }
            cur = e & mask;
        }
        let ok = cur == f.mark && spelled_bytes == ref_lens[bi];
        if ok {
            tot.exact_ok += 1;
        }

        let (m1, m2) = sim_8lane_cache(&next_buf, f.mark, &mut l1, &mut l2);
        let strips: u64 = f.thick.iter().map(|&x| u64::from(x)).sum();
        let bands = core.bands.len() as u64;
        let long_codes = core.lens.iter().skip(256).filter(|&&l| l == LONG).count() as u64;
        let spelling_bytes = core.spelling.len() as u64;

        tot.m += m as u64;
        tot.strips += strips;
        tot.steps += steps;
        tot.puts += puts;
        tot.spelling_bytes += spelling_bytes;
        tot.bands += bands;
        tot.long_codes += long_codes;
        tot.long_spells += long_visits;
        tot.l1_miss += m1;
        tot.l2_miss += m2;
        tot.a6a_ns += t_a6a;
        tot.a6b_ns += t_a6b;
        tot.wire_ns += t_wire;
    }
    tot
}

/// Evaluate non-WordIET direct literal-bigram contraction on top of shipped Open (LIMIT=16):
/// Given an alphabet subset `elim_set[256]`:
///   - Mode `indep = true`: eliminate retained literal row `u` iff `byte(u) in elim_set` AND
///     its unique predecessor `p` is a retained literal with `byte(p) not in elim_set` (and `u != mark`).
///     Every eliminated row folds cleanly into a static 2-byte literal `(byte(p), byte(u))`:
///     ZERO chains, ZERO dynamic dictionary, ZERO WordIET!
///   - Mode `indep = false`: eliminate EVERY retained literal row `u` with `byte(u) in elim_set`
///     (except `u == mark` or self-cycle), resolving chains `b1 -> b2 -> ...` up to length 16.
/// Also measures the ACTUAL VM micro-kernel time for (a) contracting + compacting `edges[0..m] -> edges'[0..m']`,
/// and (b) 8-lane chase on `edges'[0..m']` vs `edges[0..m]`, so we price the real new primitive (Zorich rule).
struct DirectContractResult {
    name: &'static str,
    m_new: u64,
    elim_rows: u64,
    l1_miss: u64,
    l2_miss: u64,
    max_chain: usize,
    mean_chain: f64,
    vm_contract_ms: f64,
    vm_chase_base_ms: f64,
    vm_chase_new_ms: f64,
    exact_ok: usize,
}

fn build_base_open_graphs(blocks: &[BlockData]) -> Vec<(Vec<u32>, Vec<u32>, u32, Vec<u8>)> {
    // Returns per-block (next, code, mark, lens) for shipped Open LIMIT=16
    let mut core = OpenCore::default();
    let mut out = Vec::with_capacity(blocks.len());
    for blk in blocks {
        let (_ta, _tb, f, _qs, cursors) =
            core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);
        let m = f.m as usize;
        let (bits, wide) = core.wire_forward_flat_q(m, &cursors);
        let mask = (1u32 << bits) - 1;
        let mut next = vec![0u32; m];
        let mut code = vec![0u32; m];
        for i in 0..m {
            let e = core.edges[i];
            next[i] = e & mask;
            code[i] = if wide { core.extra[i] } else { e >> bits };
        }
        out.push((next, code, f.mark, core.lens.clone()));
    }
    out
}

fn bench_8lane_chase_graphs(graphs: &[(Vec<u32>, u32)], rounds: usize) -> f64 {
    let mut times = Vec::with_capacity(rounds);
    let mut sink = 0u64;
    for _ in 0..rounds {
        let t0 = Instant::now();
        for (next, start) in graphs {
            let m = next.len();
            if m < 16 {
                continue;
            }
            let stride = m / 8;
            // Deterministic 8 starting points evenly spaced by index (for throughput benchmark)
            let mut p0 = *start;
            let mut p1 = (p0 + stride as u32) % (m as u32);
            let mut p2 = (p1 + stride as u32) % (m as u32);
            let mut p3 = (p2 + stride as u32) % (m as u32);
            let mut p4 = (p3 + stride as u32) % (m as u32);
            let mut p5 = (p4 + stride as u32) % (m as u32);
            let mut p6 = (p5 + stride as u32) % (m as u32);
            let mut p7 = (p6 + stride as u32) % (m as u32);
            for _ in 0..stride {
                p0 = next[p0 as usize];
                p1 = next[p1 as usize];
                p2 = next[p2 as usize];
                p3 = next[p3 as usize];
                p4 = next[p4 as usize];
                p5 = next[p5 as usize];
                p6 = next[p6 as usize];
                p7 = next[p7 as usize];
            }
            sink ^= u64::from(p0 ^ p1 ^ p2 ^ p3 ^ p4 ^ p5 ^ p6 ^ p7);
        }
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    black_box(sink);
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    times[times.len() / 2]
}

fn greedy_max_cut_256(trans: &[[u64; 256]; 256]) -> [bool; 256] {
    // Partition {0..255} into A (false) and B (true) to maximize sum_{a in A, b in B} trans[a][b]
    // (directed A -> B edges, which are the exact eliminated literal rows in independent bigram contraction!)
    let mut in_b = [false; 256];
    let mut deg: Vec<(u64, usize)> = (0..256)
        .map(|i| {
            let s: u64 = (0..256).map(|j| trans[i][j] + trans[j][i]).sum();
            (s, i)
        })
        .collect();
    deg.sort_by(|a, b| b.0.cmp(&a.0));
    // Greedy init + 6 rounds of Kernighan-Lin single-vertex flips
    for (rank, &(_, v)) in deg.iter().enumerate() {
        in_b[v] = (rank & 1) == 1;
    }
    for _ in 0..8 {
        let mut improved = false;
        for &(_, v) in &deg {
            // Gain of putting v in B vs A:
            // If v in B: we win sum_{u in A} trans[u][v]
            // If v in A: we win sum_{u in B} trans[v][u]
            let mut score_b = 0u64;
            let mut score_a = 0u64;
            for u in 0..256 {
                if u == v {
                    continue;
                }
                if !in_b[u] {
                    score_b += trans[u][v];
                } else {
                    score_a += trans[v][u];
                }
            }
            let want_b = score_b > score_a;
            if want_b != in_b[v] {
                in_b[v] = want_b;
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    in_b
}

fn eval_direct_contraction(
    name: &'static str,
    base_graphs: &[(Vec<u32>, Vec<u32>, u32, Vec<u8>)],
    elim_sets: &[[bool; 256]],
    indep: bool,
    vm_chase_base_ms: f64,
) -> DirectContractResult {
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();

    let mut m_new_tot = 0u64;
    let mut elim_tot = 0u64;
    let mut l1_tot = 0u64;
    let mut l2_tot = 0u64;
    let mut max_chain = 1usize;
    let mut chain_sum = 0u64;
    let mut chain_cnt = 0u64;
    let mut exact_ok = 0usize;
    let mut new_graphs: Vec<(Vec<u32>, u32)> = Vec::with_capacity(base_graphs.len());

    // Measure actual contraction + compaction time (median of 5 rounds)
    let mut contract_rounds = Vec::with_capacity(5);
    for round in 0..5 {
        let t0 = Instant::now();
        let mut round_sink = 0u64;
        if round == 0 {
            new_graphs.clear();
        }
        for (bi, (next, code, mark, _lens)) in base_graphs.iter().enumerate() {
            let m = next.len();
            let elim_b = &elim_sets[bi];
            // Step 1: mark eliminated rows `is_elim[u]` (only literal codes < 256, never mark)
            let mut is_elim = vec![0u8; m];
            if indep {
                // Independent A -> B: scan i in 0..m; if code[i] is literal in A, check u = next[i]:
                // if code[u] is literal in B and u != mark, eliminate u!
                for i in 0..m {
                    let ci = code[i];
                    if ci < 256 && !elim_b[ci as usize] {
                        let u = next[i] as usize;
                        let cu = code[u];
                        if cu < 256 && elim_b[cu as usize] && u != *mark as usize {
                            is_elim[u] = 1;
                        }
                    }
                }
            } else {
                // Eliminate all literals in elim_b (except mark and self-loops u->u)
                for u in 0..m {
                    let cu = code[u];
                    if cu < 256 && elim_b[cu as usize] && u != *mark as usize && next[u] as usize != u {
                        is_elim[u] = 1;
                    }
                }
            }
            // Step 2: prefix sum -> dense new IDs 0..m_new (1 sequential pass)
            let mut new_id = vec![0u32; m];
            let mut nid = 0u32;
            for i in 0..m {
                new_id[i] = nid;
                nid += u32::from(is_elim[i] == 0);
            }
            let m_new = nid as usize;
            // Step 3: compact edges'[0..m_new] by following skipped edges & remapping via new_id
            let mut next_new = vec![0u32; m_new];
            let mut out_i = 0usize;
            for i in 0..m {
                if is_elim[i] != 0 {
                    continue;
                }
                let mut dst = next[i] as usize;
                let mut hops = 0usize;
                while is_elim[dst] != 0 && hops < 16 {
                    dst = next[dst] as usize;
                    hops += 1;
                }
                if round == 0 && hops > 0 {
                    if hops > max_chain {
                        max_chain = hops;
                    }
                    chain_sum += hops as u64;
                    chain_cnt += 1;
                }
                next_new[out_i] = new_id[dst];
                out_i += 1;
            }
            let new_mark = new_id[*mark as usize];
            round_sink ^= u64::from(next_new[new_mark as usize]);

            if round == 0 {
                // Verify exact single cycle of length m_new
                let mut cur = new_mark;
                let mut steps = 0usize;
                for _ in 0..m_new {
                    cur = next_new[cur as usize];
                    steps += 1;
                }
                if cur == new_mark && steps == m_new {
                    exact_ok += 1;
                }
                let (m1, m2) = sim_8lane_cache(&next_new, new_mark, &mut l1, &mut l2);
                m_new_tot += m_new as u64;
                elim_tot += (m - m_new) as u64;
                l1_tot += m1;
                l2_tot += m2;
                new_graphs.push((next_new, new_mark));
            }
        }
        black_box(round_sink);
        contract_rounds.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    contract_rounds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let vm_contract_ms = contract_rounds[contract_rounds.len() / 2];
    let vm_chase_new_ms = bench_8lane_chase_graphs(&new_graphs, 5);

    DirectContractResult {
        name,
        m_new: m_new_tot,
        elim_rows: elim_tot,
        l1_miss: l1_tot,
        l2_miss: l2_tot,
        max_chain,
        mean_chain: if chain_cnt > 0 {
            chain_sum as f64 / chain_cnt as f64
        } else {
            0.0
        },
        vm_contract_ms,
        vm_chase_base_ms,
        vm_chase_new_ms,
        exact_ok,
    }
}

fn eval_alternating_2step_oracle(
    base_graphs: &[(Vec<u32>, Vec<u32>, u32, Vec<u8>)],
    vm_chase_base_ms: f64,
) -> DirectContractResult {
    // Upper bound on ALL 2-byte literal-pair contractions: walk tour and skip every 2nd consecutive literal!
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut m_new_tot = 0u64;
    let mut elim_tot = 0u64;
    let mut l1_tot = 0u64;
    let mut l2_tot = 0u64;
    let mut exact_ok = 0usize;
    let mut new_graphs = Vec::with_capacity(base_graphs.len());

    for (next, code, mark, _) in base_graphs {
        let m = next.len();
        let mut is_elim = vec![0u8; m];
        let mut cur = *mark as usize;
        let mut prev_was_kept_lit = false;
        for _ in 0..m {
            let is_lit = code[cur] < 256;
            if is_lit && prev_was_kept_lit && cur != *mark as usize {
                is_elim[cur] = 1;
                prev_was_kept_lit = false;
            } else {
                prev_was_kept_lit = is_lit;
            }
            cur = next[cur] as usize;
        }
        let mut new_id = vec![0u32; m];
        let mut nid = 0u32;
        for i in 0..m {
            new_id[i] = nid;
            nid += u32::from(is_elim[i] == 0);
        }
        let m_new = nid as usize;
        let mut next_new = vec![0u32; m_new];
        let mut out_i = 0usize;
        for i in 0..m {
            if is_elim[i] != 0 {
                continue;
            }
            let mut dst = next[i] as usize;
            if is_elim[dst] != 0 {
                dst = next[dst] as usize;
            }
            next_new[out_i] = new_id[dst];
            out_i += 1;
        }
        let new_mark = new_id[*mark as usize];
        let mut c2 = new_mark;
        for _ in 0..m_new {
            c2 = next_new[c2 as usize];
        }
        if c2 == new_mark {
            exact_ok += 1;
        }
        let (m1, m2) = sim_8lane_cache(&next_new, new_mark, &mut l1, &mut l2);
        m_new_tot += m_new as u64;
        elim_tot += (m - m_new) as u64;
        l1_tot += m1;
        l2_tot += m2;
        new_graphs.push((next_new, new_mark));
    }
    let vm_chase_new_ms = bench_8lane_chase_graphs(&new_graphs, 5);
    DirectContractResult {
        name: "D_alt_2step_lit_oracle",
        m_new: m_new_tot,
        elim_rows: elim_tot,
        l1_miss: l1_tot,
        l2_miss: l2_tot,
        max_chain: 1,
        mean_chain: 1.0,
        vm_contract_ms: 0.0,
        vm_chase_base_ms,
        vm_chase_new_ms,
        exact_ok,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("corpora/wikidata.bz2");
    let out_dir = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("research/atlas-pricing/results");

    eprintln!("Loading 233 Open Wikidata blocks from {corpus}...");
    let blocks = load_open_blocks(corpus);
    eprintln!("Loaded {} Open blocks.", blocks.len());
    assert_eq!(blocks.len(), 233);
    let ref_lens: Vec<usize> = blocks.iter().map(|b| b.n).collect();

    // ------------------------------------------------------------------
    // PART 1: WordIET row-selection policies (all 233 Open blocks exact)
    // ------------------------------------------------------------------
    let mut f_wiet = File::create(format!("{out_dir}/rank3-wordiet-233.tsv")).unwrap();
    writeln!(
        f_wiet,
        "policy\tm\tstrips\tsteps\tputs\tspelling_bytes\tbands\tlong_codes\tlong_spells\tl1_miss_8l\tl2_miss_8l\tvm_a6a_ms\tvm_a6b_ms\tvm_wire_ms\texact_ok"
    )
    .unwrap();

    // Precompute median block m for per-block adaptive policy
    let mut block_m16 = vec![0u32; blocks.len()];
    {
        let mut core = OpenCore::default();
        for (i, blk) in blocks.iter().enumerate() {
            let (_, _, f, _, _) = core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, 16);
            block_m16[i] = f.m;
        }
    }
    let mut sorted_m16 = block_m16.clone();
    sorted_m16.sort_unstable();
    let med_m16 = sorted_m16[sorted_m16.len() / 2];

    // Precompute thick-adjacent run flags per block (for w_gt{2,4,8}_thick_adj)
    let mut thick_adj_flags: Vec<Vec<bool>> = Vec::with_capacity(blocks.len());
    for blk in &blocks {
        let mut widths = Vec::new();
        maximal(&blk.records, |_, _, w| widths.push(w));
        let mut adj = vec![false; widths.len()];
        for i in 0..widths.len() {
            if widths[i] <= 16 {
                let left_thick = i > 0 && widths[i - 1] > 16;
                let right_thick = i + 1 < widths.len() && widths[i + 1] > 16;
                adj[i] = left_thick || right_thick;
            }
        }
        thick_adj_flags.push(adj);
    }

    let mut run_policy = |name: &str, pred_factory: Box<dyn FnMut(&BlockData) -> Box<dyn FnMut(u8, u32, u32, u8) -> bool>>| {
        let mut factory = pred_factory;
        let t = eval_wordiet_policy(&blocks, &ref_lens, |b| factory(b));
        let l1r = t.l1_miss as f64 / t.m as f64;
        let l2r = t.l2_miss as f64 / t.m as f64;
        eprintln!(
            "{name:24} m={:10} ({:+5.1}%) strips={:8} steps={:9} bands={:8} long={:8} L2={:4.1}% exact={}/233",
            t.m,
            100.0 * (t.m as f64 / 26_567_581.0 - 1.0),
            t.strips,
            t.steps,
            t.bands,
            t.long_spells,
            l2r * 100.0,
            t.exact_ok
        );
        writeln!(
            f_wiet,
            "{name}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.2}\t{:.2}\t{:.2}\t{}",
            t.m,
            t.strips,
            t.steps,
            t.puts,
            t.spelling_bytes,
            t.bands,
            t.long_codes,
            t.long_spells,
            l1r,
            l2r,
            t.a6a_ns as f64 / 1e6,
            t.a6b_ns as f64 / 1e6,
            t.wire_ns as f64 / 1e6,
            t.exact_ok
        )
        .unwrap();
    };

    // Baseline & width windows
    run_policy("baseline_L16", Box::new(|_| Box::new(|_c, _x, w, _fb| w <= 16)));
    run_policy("ref_L12", Box::new(|_| Box::new(|_c, _x, w, _fb| w <= 12)));
    run_policy("ref_L8", Box::new(|_| Box::new(|_c, _x, w, _fb| w <= 8)));
    run_policy("ref_L4", Box::new(|_| Box::new(|_c, _x, w, _fb| w <= 4)));
    run_policy("W_elim_5_8_only", Box::new(|_| Box::new(|_c, _x, w, _fb| w <= 4 || (w >= 9 && w <= 16))));
    run_policy("W_elim_2_4_only", Box::new(|_| Box::new(|_c, _x, w, _fb| w == 1 || (w >= 5 && w <= 16))));

    // Per-byte asymmetric LIMIT[L-byte]
    for &(k, l_hot, l_cold, nm) in &[
        (4usize, 4u32, 16u32, "L_top4_L4_cold16"),
        (8, 4, 16, "L_top8_L4_cold16"),
        (16, 4, 16, "L_top16_L4_cold16"),
        (16, 4, 24, "L_top16_L4_cold24"),
        (4, 2, 16, "L_top4_L2_cold16"),
        (8, 2, 16, "L_top8_L2_cold16"),
        (16, 2, 16, "L_top16_L2_cold16"),
        (2, 0, 16, "L_top2_L0_cold16"),
        (4, 0, 16, "L_top4_L0_cold16"),
        (8, 0, 16, "L_top8_L0_cold16"),
        (12, 0, 16, "L_top12_L0_cold16"),
    ] {
        run_policy(
            nm,
            Box::new(move |blk| {
                let mut lim = [l_cold; 256];
                for &b in &blk.top_bytes_order[..k] {
                    lim[b as usize] = l_hot;
                }
                Box::new(move |c, _x, w, _fb| w <= lim[c as usize])
            }),
        );
    }

    // Per-byte asymmetric LIMIT[F-byte] (whole F-bucket / hot F-bucket elimination)
    for &(k, l_hot, nm) in &[
        (4usize, 4u32, "F_top4_L4_cold16"),
        (8, 4, "F_top8_L4_cold16"),
        (16, 4, "F_top16_L4_cold16"),
        (2, 0, "F_top2_L0_cold16"),
        (4, 0, "F_top4_L0_cold16"),
        (8, 0, "F_top8_L0_cold16"),
    ] {
        run_policy(
            nm,
            Box::new(move |blk| {
                let mut lim = [16u32; 256];
                for &b in &blk.top_bytes_order[..k] {
                    lim[b as usize] = l_hot;
                }
                Box::new(move |_c, _x, w, fb| w <= lim[fb as usize])
            }),
        );
    }

    // Self-loop (L == F) elimination
    run_policy("self_loop_L0", Box::new(|_| Box::new(|c, _x, w, fb| w <= 16 && c != fb)));
    run_policy("self_loop_L2", Box::new(|_| Box::new(|c, _x, w, fb| w <= 16 && !(c == fb && w >= 2))));

    // (L, F) Bigram-pair selective elimination
    for &(top_p, w_min, nm) in &[
        (16u16, 1u32, "LF_pair_top16_L0"),
        (64, 1, "LF_pair_top64_L0"),
        (128, 1, "LF_pair_top128_L0"),
        (256, 1, "LF_pair_top256_L0"),
        (64, 2, "LF_pair_top64_L2"),
        (256, 2, "LF_pair_top256_L2"),
        (256, 4, "LF_pair_top256_L4"),
    ] {
        run_policy(
            nm,
            Box::new(move |blk| {
                let pr = blk.pair_rank.clone();
                Box::new(move |c, _x, w, fb| {
                    if w > 16 {
                        return false;
                    }
                    if w >= w_min && pr[(usize::from(c) << 8) | usize::from(fb)] < top_p {
                        return false;
                    }
                    true
                })
            }),
        );
    }

    // Thick-adjacent thin-run elimination
    for &(w_min, nm) in &[(2u32, "thick_adj_w2_16"), (4, "thick_adj_w4_16"), (8, "thick_adj_w8_16")] {
        let mut bi = 0usize;
        let flags_ref = &thick_adj_flags;
        // Run directly via eval_wordiet_policy without capturing ref in 'static Box
        let t = eval_wordiet_policy(&blocks, &ref_lens, |_| {
            let adj = flags_ref[bi].clone();
            bi += 1;
            let mut ri = 0usize;
            let len = adj.len();
            Box::new(move |_c, _x, w, _fb| {
                let is_adj = adj[ri % len];
                ri += 1;
                if w > 16 {
                    false
                } else if is_adj && w >= w_min {
                    false
                } else {
                    true
                }
            })
        });
        let l1r = t.l1_miss as f64 / t.m as f64;
        let l2r = t.l2_miss as f64 / t.m as f64;
        eprintln!(
            "{nm:24} m={:10} ({:+5.1}%) strips={:8} steps={:9} bands={:8} long={:8} L2={:4.1}% exact={}/233",
            t.m,
            100.0 * (t.m as f64 / 26_567_581.0 - 1.0),
            t.strips,
            t.steps,
            t.bands,
            t.long_spells,
            l2r * 100.0,
            t.exact_ok
        );
        writeln!(
            f_wiet,
            "{nm}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.2}\t{:.2}\t{:.2}\t{}",
            t.m, t.strips, t.steps, t.puts, t.spelling_bytes, t.bands, t.long_codes, t.long_spells,
            l1r, l2r, t.a6a_ns as f64 / 1e6, t.a6b_ns as f64 / 1e6, t.wire_ns as f64 / 1e6, t.exact_ok
        ).unwrap();
    }

    // Per-block adaptive LIMIT (8 on heavy-m blocks, 20 on light-m blocks)
    {
        let mut bi = 0usize;
        let bm = &block_m16;
        let t = eval_wordiet_policy(&blocks, &ref_lens, |_| {
            let lim = if bm[bi] > med_m16 { 8u32 } else { 20u32 };
            bi += 1;
            Box::new(move |_c, _x, w, _fb| w <= lim)
        });
        let l1r = t.l1_miss as f64 / t.m as f64;
        let l2r = t.l2_miss as f64 / t.m as f64;
        let nm = "adaptive_blk_L8_L20";
        eprintln!(
            "{nm:24} m={:10} ({:+5.1}%) strips={:8} steps={:9} bands={:8} long={:8} L2={:4.1}% exact={}/233",
            t.m, 100.0 * (t.m as f64 / 26_567_581.0 - 1.0), t.strips, t.steps, t.bands, t.long_spells, l2r * 100.0, t.exact_ok
        );
        writeln!(
            f_wiet,
            "{nm}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.2}\t{:.2}\t{:.2}\t{}",
            t.m, t.strips, t.steps, t.puts, t.spelling_bytes, t.bands, t.long_codes, t.long_spells,
            l1r, l2r, t.a6a_ns as f64 / 1e6, t.a6b_ns as f64 / 1e6, t.wire_ns as f64 / 1e6, t.exact_ok
        ).unwrap();
    }

    // ------------------------------------------------------------------
    // PART 2: Non-WordIET direct literal-bigram & Max-Cut bipartite contraction
    // ------------------------------------------------------------------
    eprintln!("\nBuilding base Open LIMIT=16 graphs for non-WordIET direct contraction...");
    let base_graphs = build_base_open_graphs(&blocks);
    let base_chase_pairs: Vec<(Vec<u32>, u32)> = base_graphs
        .iter()
        .map(|(n, _, m, _)| (n.clone(), *m))
        .collect();
    let vm_chase_base_ms = bench_8lane_chase_graphs(&base_chase_pairs, 5);
    eprintln!("Base Open 8-lane chase VM median: {vm_chase_base_ms:.2} ms");

    // Build global literal transition matrix for static Max-Cut AND per-block Max-Cut
    let mut global_trans = [[0u64; 256]; 256];
    let mut per_blk_maxcut: Vec<[bool; 256]> = Vec::with_capacity(blocks.len());
    for (next, code, _, _) in &base_graphs {
        let mut bt = [[0u64; 256]; 256];
        for i in 0..next.len() {
            let ci = code[i];
            if ci < 256 {
                let cu = code[next[i] as usize];
                if cu < 256 {
                    bt[ci as usize][cu as usize] += 1;
                    global_trans[ci as usize][cu as usize] += 1;
                }
            }
        }
        per_blk_maxcut.push(greedy_max_cut_256(&bt));
    }
    let static_maxcut = greedy_max_cut_256(&global_trans);
    let static_maxcut_sets = vec![static_maxcut; blocks.len()];

    let make_top_k_sets = |k: usize| -> Vec<[bool; 256]> {
        blocks
            .iter()
            .map(|blk| {
                let mut s = [false; 256];
                for &b in &blk.top_bytes_order[..k] {
                    s[b as usize] = true;
                }
                s
            })
            .collect()
    };

    let direct_results = vec![
        eval_direct_contraction("D_maxcut_static_indep", &base_graphs, &static_maxcut_sets, true, vm_chase_base_ms),
        eval_direct_contraction("D_maxcut_perblk_indep", &base_graphs, &per_blk_maxcut, true, vm_chase_base_ms),
        eval_direct_contraction("D_hot4_chain_all", &base_graphs, &make_top_k_sets(4), false, vm_chase_base_ms),
        eval_direct_contraction("D_hot8_chain_all", &base_graphs, &make_top_k_sets(8), false, vm_chase_base_ms),
        eval_direct_contraction("D_hot12_chain_all", &base_graphs, &make_top_k_sets(12), false, vm_chase_base_ms),
        eval_direct_contraction("D_hot16_chain_all", &base_graphs, &make_top_k_sets(16), false, vm_chase_base_ms),
        eval_alternating_2step_oracle(&base_graphs, vm_chase_base_ms),
    ];

    let mut f_dir = File::create(format!("{out_dir}/rank3-direct-233.tsv")).unwrap();
    writeln!(
        f_dir,
        "policy\tm_new\telim_rows\tdelta_m_pct\tl1_miss_8l\tl2_miss_8l\tmax_chain\tmean_chain\tvm_contract_ms\tvm_chase_base_ms\tvm_chase_new_ms\texact_ok"
    )
    .unwrap();
    for r in &direct_results {
        let dm_pct = -100.0 * (r.elim_rows as f64 / 26_567_581.0);
        let l1r = r.l1_miss as f64 / r.m_new as f64;
        let l2r = r.l2_miss as f64 / r.m_new as f64;
        eprintln!(
            "{:24} m={:10} ({:+5.1}%) L1={:4.1}% L2={:4.1}% chain={:.2}(max {}) vm_C={:6.1}ms vm_chase={:5.1}->{:5.1}ms exact={}/233",
            r.name, r.m_new, dm_pct, l1r * 100.0, l2r * 100.0, r.mean_chain, r.max_chain,
            r.vm_contract_ms, r.vm_chase_base_ms, r.vm_chase_new_ms, r.exact_ok
        );
        writeln!(
            f_dir,
            "{}\t{}\t{}\t{:.3}\t{:.6}\t{:.6}\t{}\t{:.3}\t{:.2}\t{:.2}\t{:.2}\t{}",
            r.name, r.m_new, r.elim_rows, dm_pct, l1r, l2r, r.max_chain, r.mean_chain,
            r.vm_contract_ms, r.vm_chase_base_ms, r.vm_chase_new_ms, r.exact_ok
        )
        .unwrap();
    }
    eprintln!("Done! Wrote rank3-wordiet-233.tsv and rank3-direct-233.tsv.");
}
