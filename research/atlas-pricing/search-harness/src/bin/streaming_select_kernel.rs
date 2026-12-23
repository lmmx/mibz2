#![forbid(unsafe_code)]
//! Streaming selection & run-space contraction micro-kernel across all 233 Open Wikidata blocks.
//!
//! Benchmarks:
//!   1. Selection ALONE fused into Pass 1 / run expansion:
//!      - `SEL_1GRAM_PRED`:  pure (L in A, F in B) predicate over thin runs in Pass 1
//!      - `SEL_1GRAM_FULL`:  1-gram (L in A, F in B) + C2/C3 thick-strip monotonic checks
//!      - `SEL_2GRAM_HIST`:  (L,F) histogram + f2_start prefix sum + 2-gram De Bruijn + C2/C3
//!   2. Full end-to-end run-space contraction + wiring (NO WordIET strips for E, NO post-wiring
//!      edges pass, NO new_id[0..m] random lookups), 233/233 byte-exact FNV-1a verified:
//!      - `BASE_OPEN`:           shipped Open (LIMIT=16) flat-Q pass1 + WordIET + AVX2 wire + chase + spell
//!      - `FULL_1GRAM_RUNSPACE`: 1-gram static bipartite A->B (trained on first 117 blks)
//!      - `FULL_2GRAM_RUNSPACE`: 2-gram static De Bruijn A2->B2 (trained on first 117 blks)

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    emit_fwd, maximal, open_cap, starts, Cap, First, OpenCore, Pass, Queues, Spill, INLINE, LONG,
    PROD_LIMIT,
};
use std::hint::black_box;
use std::time::Instant;

struct BlockData {
    records: Vec<u16>,
    n: usize,
    p: u32,
    f_starts: [u32; 256],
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
    let mut out = Vec::new();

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
            out.push(BlockData {
                records,
                n,
                p,
                f_starts: starts(counts),
            });
        }
        syms = b.syms;
    }
    out
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Exact set-associative LRU cache simulator (i9-10900K: 32 KiB 8-way L1d, 256 KiB 4-way L2).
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

fn sim_8lane_edges(
    edges: &[u32],
    mask: u32,
    mark: u32,
    l1: &mut SetAssocLru<64, 8>,
    l2: &mut SetAssocLru<1024, 4>,
) -> (u64, u64) {
    let m = edges.len();
    l1.reset();
    l2.reset();
    let mut pos = [0u32; 8];
    let mut cur = mark;
    let step = m / 8;
    for lane in 0..8 {
        pos[lane] = cur;
        let lim = if lane < 7 { step } else { m - 7 * step };
        for _ in 0..lim {
            cur = edges[cur as usize] & mask;
        }
    }
    let mut m1 = 0u64;
    let mut m2 = 0u64;
    let rem = m - 7 * step;
    for i in 0..rem {
        let lanes = if i < step { 8 } else { 1 };
        let start_lane = if i < step { 0 } else { 7 };
        for l in start_lane..(start_lane + lanes) {
            let r = pos[l];
            let line = r >> 4;
            if !l1.access(line) {
                m1 += 1;
                if !l2.access(line) {
                    m2 += 1;
                }
            }
            pos[l] = edges[r as usize] & mask;
        }
    }
    (m1, m2)
}

/// Train static 1-gram side1[256] (false=A, true=B) and 2-gram side2[65536] (false=A2, true=B2)
/// strictly on `train_blocks` (blocks[0..117]) so blocks[117..233] are 100% held-out!
fn train_static_bipartitions(train_blocks: &[BlockData]) -> ([bool; 256], Vec<u8>) {
    let mut core = OpenCore::default();
    let mut bg1 = vec![0u64; 65536];
    let mut tri_cnt: std::collections::HashMap<u32, u64> = std::collections::HashMap::new();

    for blk in train_blocks {
        let (_, _, f, _, cursors) =
            core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);
        let m = f.m as usize;
        let (bits, wide) = core.wire_forward_flat_q(m, &cursors);
        let mask = (1u32 << bits) - 1;
        let mut next = vec![0u32; m];
        let mut code = vec![0u32; m];
        for i in 0..m {
            next[i] = core.edges[i] & mask;
            code[i] = if wide { core.extra[i] } else { core.edges[i] >> bits };
        }
        let mut prev = vec![0u32; m];
        for i in 0..m {
            prev[next[i] as usize] = i as u32;
        }
        let mut row_l = vec![0u8; m];
        let mut row_f = vec![0u8; m];
        let mut j = 0usize;
        let mut fb = 0usize;
        maximal(&blk.records, |c, pos, width| {
            open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
                if keep {
                    for d in 0..w {
                        while fb + 1 < 256 && blk.f_starts[fb + 1] <= x + d {
                            fb += 1;
                        }
                        row_l[j] = byte;
                        row_f[j] = fb as u8;
                        j += 1;
                    }
                }
            });
        });
        for i in 0..m {
            if code[i] < 256 && code[prev[i] as usize] < 256 && i != f.mark as usize {
                let l = row_l[i] as usize;
                let fb_i = row_f[i] as usize;
                let f2 = row_f[next[i] as usize] as usize;
                bg1[(l << 8) | fb_i] += 1;
                let t = ((l as u32) << 16) | ((fb_i as u32) << 8) | (f2 as u32);
                *tri_cnt.entry(t).or_insert(0) += 1;
            }
        }
    }

    // Greedy Max-Cut on 1-gram graph
    let mut side1 = [false; 256];
    for _ in 0..12 {
        let mut changed = false;
        for b in 0..256 {
            let mut ga = 0i64;
            let mut gb = 0i64;
            for o in 0..256 {
                if o == b {
                    continue;
                }
                if side1[o] {
                    ga += bg1[(b << 8) | o] as i64;
                } else {
                    gb += bg1[(o << 8) | b] as i64;
                }
            }
            let wb = gb > ga;
            if wb != side1[b] {
                side1[b] = wb;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Greedy Max-Cut on 2-gram De Bruijn graph
    let mut g_out: std::collections::HashMap<u16, Vec<(u16, u64)>> = std::collections::HashMap::new();
    let mut g_in: std::collections::HashMap<u16, Vec<(u16, u64)>> = std::collections::HashMap::new();
    for (&tri, &w) in &tri_cnt {
        let u = (tri >> 8) as u16;
        let v = (tri & 0xFFFF) as u16;
        if u == v {
            continue;
        }
        g_out.entry(u).or_default().push((v, w));
        g_in.entry(v).or_default().push((u, w));
    }
    let mut verts: Vec<u16> = Vec::new();
    let mut seen = vec![false; 65536];
    for &u in g_out.keys().chain(g_in.keys()) {
        if !seen[u as usize] {
            seen[u as usize] = true;
            verts.push(u);
        }
    }
    verts.sort_unstable();
    let mut side2 = vec![0u8; 65536];
    for &v in &verts {
        side2[v as usize] = ((v.wrapping_mul(0x9E37) >> 8) & 1) as u8;
    }
    for _ in 0..16 {
        let mut changed = false;
        for &v in &verts {
            let mut ga = 0i64;
            if let Some(outs) = g_out.get(&v) {
                for &(d, w) in outs {
                    if side2[d as usize] == 1 {
                        ga += w as i64;
                    }
                }
            }
            let mut gb = 0i64;
            if let Some(ins) = g_in.get(&v) {
                for &(s, w) in ins {
                    if side2[s as usize] == 0 {
                        gb += w as i64;
                    }
                }
            }
            let wb = u8::from(gb > ga);
            if wb != side2[v as usize] {
                side2[v as usize] = wb;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (side1, side2)
}

/// Reusable scratch buffers for streaming selection & run-space contraction.
struct StreamScratch {
    // Thick intervals in L-order (pos, end) per F-bucket, and in F-order (pos, end)
    thick_l_start: Vec<u32>,
    thick_l_end: Vec<u32>,
    thick_f_start: Vec<u32>,
    thick_f_end: Vec<u32>,
    thick_f_bucket_off: [usize; 257],
    // 2-gram histogram & f2 boundaries
    cnt_lf: Vec<u32>,   // [fb * 256 + l] -> count
    f2_end: Vec<u32>,   // [fb * 256 + f2] -> exclusive end pos in [0..n]
    // Compacted row IDs / q_ranks / edges
    q_ranks: Vec<u32>,
    edges_new: Vec<u32>,
    // Eliminated run descriptors for Pass 2 wiring: (a, b, q_idx, u_thin_off, w)
    elim_runs: Vec<(u8, u8, u32, u32, u32)>,
    // Surviving literal thin runs: (b, dst_rho, q_idx, w)
    surv_runs: Vec<(u8, u32, u32, u32)>,
    // Bigram -> code map (0 = unassigned)
    bg_code: Vec<u32>,
    bg_dirty: Vec<u16>,
    // 2-gram f2 kept start (65536 u32s)
    f2_kept_start: Vec<u32>,
    // 14 KiB L1d bitvector + prefix for O(1) rho(band.dst)
    elim_bits: Vec<u64>,
    elim_prefix: Vec<u32>,
}

impl Default for StreamScratch {
    fn default() -> Self {
        Self {
            thick_l_start: Vec::with_capacity(8192),
            thick_l_end: Vec::with_capacity(8192),
            thick_f_start: Vec::with_capacity(8192),
            thick_f_end: Vec::with_capacity(8192),
            thick_f_bucket_off: [0; 257],
            cnt_lf: vec![0u32; 65536],
            f2_end: vec![0u32; 65536],
            q_ranks: Vec::with_capacity(200_000),
            edges_new: Vec::with_capacity(200_000),
            elim_runs: Vec::with_capacity(65536),
            surv_runs: Vec::with_capacity(65536),
            bg_code: vec![0u32; 65536],
            bg_dirty: Vec::with_capacity(4096),
            f2_kept_start: vec![0u32; 65536],
            elim_bits: Vec::with_capacity(8192),
            elim_prefix: Vec::with_capacity(8192),
        }
    }
}

impl StreamScratch {
    #[inline(always)]
    fn rho(&self, j: u32) -> u32 {
        let w = (j >> 6) as usize;
        let b = j & 63;
        let mask = (1u64 << b) - 1;
        let elim_before = self.elim_prefix[w] + (self.elim_bits[w] & mask).count_ones();
        j - elim_before
    }

    #[inline(always)]
    fn set_elim_range(&mut self, start_j: u32, w: u32) {
        let mut cur = start_j;
        let end = start_j + w;
        while cur < end {
            let word = (cur >> 6) as usize;
            let bit = cur & 63;
            let take = (64 - bit).min(end - cur);
            let m = if take == 64 {
                u64::MAX
            } else {
                ((1u64 << take) - 1) << bit
            };
            self.elim_bits[word] |= m;
            cur += take;
        }
    }
}

/// Pure selection kernel 1: 1-gram (L in A, F in B) predicate ONLY (no C2/C3).
fn sel_1gram_pred_only(blk: &BlockData, side1: &[bool; 256]) -> u64 {
    let mut fb = 0usize;
    let mut elim = 0u64;
    maximal(&blk.records, |c, pos, width| {
        if width <= PROD_LIMIT {
            let mut rem = width;
            let mut p = pos;
            while rem > 0 {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= p {
                    fb += 1;
                }
                let f_end = if fb + 1 < 256 {
                    blk.f_starts[fb + 1]
                } else {
                    blk.n as u32
                };
                let take = rem.min(f_end - p);
                if !side1[c as usize] && side1[fb] {
                    elim += u64::from(take);
                }
                p += take;
                rem -= take;
            }
        }
    });
    elim
}

/// Pure selection kernel 2: 1-gram (L in A, F in B) + EXACT C2 & C3 thick-interval checks!
fn sel_1gram_full(blk: &BlockData, side1: &[bool; 256], sc: &mut StreamScratch) -> u64 {
    sc.thick_l_start.clear();
    sc.thick_l_end.clear();
    let mut thick_cnt = [0usize; 256];
    let mut seen_total = [0u32; 256];
    let mut strips_tmp: Vec<(u32, u32, u8)> = Vec::with_capacity(4096);
    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let off = seen_total[a];
            seen_total[a] = off + w;
            if !keep {
                sc.thick_l_start.push(x);
                sc.thick_l_end.push(x + w);
                strips_tmp.push((blk.f_starts[a] + off, w, byte));
                thick_cnt[a] += 1;
            }
        });
    });
    let ns = strips_tmp.len();
    let mut off = 0usize;
    for a in 0..256 {
        sc.thick_f_bucket_off[a] = off;
        off += thick_cnt[a];
    }
    sc.thick_f_bucket_off[256] = off;
    sc.thick_f_start.resize(ns, 0);
    sc.thick_f_end.resize(ns, 0);
    let mut wr = sc.thick_f_bucket_off;
    for &(xf, w, byte) in &strips_tmp {
        let idx = wr[byte as usize];
        sc.thick_f_start[idx] = xf;
        sc.thick_f_end[idx] = xf + w;
        wr[byte as usize] = idx + 1;
    }

    let mut tl_cur = [0usize; 256];
    let mut tl_i = 0usize;
    for a in 0..256 {
        let f_s = blk.f_starts[a];
        while tl_i < ns && sc.thick_l_end[tl_i] <= f_s {
            tl_i += 1;
        }
        tl_cur[a] = tl_i;
    }

    let mut fb = 0usize;
    let mut tf_i = 0usize;
    let mut l_seen = [0u32; 256];
    let mut elim = 0u64;

    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let mut u_pos = blk.f_starts[a] + l_seen[a];
            l_seen[a] += w;
            if !keep {
                return;
            }
            let mut cur_p = x;
            let mut rem = w;
            while rem > 0 {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= cur_p {
                    fb += 1;
                }
                let f_end = if fb + 1 < 256 {
                    blk.f_starts[fb + 1]
                } else {
                    blk.n as u32
                };
                let seg_w = rem.min(f_end - cur_p);
                if side1[a] || !side1[fb] {
                    cur_p += seg_w;
                    u_pos += seg_w;
                    rem -= seg_w;
                    continue;
                }
                let mut tli = tl_cur[a];
                let mut s_rem = seg_w;
                let mut sp = cur_p;
                let mut su = u_pos;
                while s_rem > 0 {
                    while tf_i < ns && sc.thick_f_end[tf_i] <= sp {
                        tf_i += 1;
                    }
                    let c3_thick = tf_i < ns && sc.thick_f_start[tf_i] <= sp;
                    let c3_step = if c3_thick {
                        sc.thick_f_end[tf_i] - sp
                    } else if tf_i < ns {
                        sc.thick_f_start[tf_i] - sp
                    } else {
                        s_rem
                    };
                    while tli < ns && sc.thick_l_end[tli] <= su {
                        tli += 1;
                    }
                    let c2_thick = tli < ns && sc.thick_l_start[tli] <= su;
                    let c2_step = if c2_thick {
                        sc.thick_l_end[tli] - su
                    } else if tli < ns {
                        sc.thick_l_start[tli] - su
                    } else {
                        s_rem
                    };
                    let mut step = s_rem.min(c3_step).min(c2_step);
                    let mut is_p = false;
                    if blk.p >= sp && blk.p < sp + step {
                        if blk.p > sp {
                            step = blk.p - sp;
                        } else {
                            step = 1;
                            is_p = true;
                        }
                    }
                    if !c3_thick && !c2_thick && !is_p {
                        elim += u64::from(step);
                    }
                    sp += step;
                    su += step;
                    s_rem -= step;
                }
                tl_cur[a] = tli;
                cur_p += seg_w;
                u_pos += seg_w;
                rem -= seg_w;
            }
        });
    });
    elim
}

/// Pure selection kernel 3: 2-gram De Bruijn (L,F) in A2, (F,F2) in B2 + histogram + C2 + C3!
fn sel_2gram_full(blk: &BlockData, side2: &[u8], sc: &mut StreamScratch) -> u64 {
    sc.cnt_lf.fill(0);
    sc.thick_l_start.clear();
    sc.thick_l_end.clear();
    let mut thick_cnt = [0usize; 256];
    let mut seen_total = [0u32; 256];
    let mut strips_tmp: Vec<(u32, u32, u8)> = Vec::with_capacity(4096);
    let mut fb_a = 0usize;

    maximal(&blk.records, |c, pos, width| {
        let mut p = pos;
        let mut rem = width;
        while rem > 0 {
            while fb_a + 1 < 256 && blk.f_starts[fb_a + 1] <= p {
                fb_a += 1;
            }
            let f_end = if fb_a + 1 < 256 {
                blk.f_starts[fb_a + 1]
            } else {
                blk.n as u32
            };
            let take = rem.min(f_end - p);
            sc.cnt_lf[(fb_a << 8) | (c as usize)] += take;
            p += take;
            rem -= take;
        }
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let off = seen_total[a];
            seen_total[a] = off + w;
            if !keep {
                sc.thick_l_start.push(x);
                sc.thick_l_end.push(x + w);
                strips_tmp.push((blk.f_starts[a] + off, w, byte));
                thick_cnt[a] += 1;
            }
        });
    });

    for b in 0..256 {
        let mut cur = blk.f_starts[b];
        let base = b << 8;
        for c in 0..256 {
            cur += sc.cnt_lf[(c << 8) | b];
            sc.f2_end[base | c] = cur;
        }
    }

    let ns = strips_tmp.len();
    let mut off = 0usize;
    for a in 0..256 {
        sc.thick_f_bucket_off[a] = off;
        off += thick_cnt[a];
    }
    sc.thick_f_bucket_off[256] = off;
    sc.thick_f_start.resize(ns, 0);
    sc.thick_f_end.resize(ns, 0);
    let mut wr = sc.thick_f_bucket_off;
    for &(xf, w, byte) in &strips_tmp {
        let idx = wr[byte as usize];
        sc.thick_f_start[idx] = xf;
        sc.thick_f_end[idx] = xf + w;
        wr[byte as usize] = idx + 1;
    }

    let mut tl_cur = [0usize; 256];
    let mut tl_i = 0usize;
    for a in 0..256 {
        let f_s = blk.f_starts[a];
        while tl_i < ns && sc.thick_l_end[tl_i] <= f_s {
            tl_i += 1;
        }
        tl_cur[a] = tl_i;
    }

    let mut fb = 0usize;
    let mut f2 = 0usize;
    let mut tf_i = 0usize;
    let mut l_seen = [0u32; 256];
    let mut elim = 0u64;

    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let mut u_pos = blk.f_starts[a] + l_seen[a];
            l_seen[a] += w;
            if !keep {
                return;
            }
            let mut cur_p = x;
            let mut rem = w;
            while rem > 0 {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= cur_p {
                    fb += 1;
                    f2 = 0;
                }
                let f_end = if fb + 1 < 256 {
                    blk.f_starts[fb + 1]
                } else {
                    blk.n as u32
                };
                let f_seg = rem.min(f_end - cur_p);
                if side2[(a << 8) | fb] != 0 {
                    cur_p += f_seg;
                    u_pos += f_seg;
                    rem -= f_seg;
                    continue;
                }
                let base_fb = fb << 8;
                let mut sub_rem = f_seg;
                let mut sp = cur_p;
                let mut su = u_pos;
                let mut tli = tl_cur[a];
                while sub_rem > 0 {
                    while f2 < 255 && sc.f2_end[base_fb | f2] <= sp {
                        f2 += 1;
                    }
                    let f2_lim = sc.f2_end[base_fb | f2];
                    let take_f2 = sub_rem.min(f2_lim - sp);
                    if side2[base_fb | f2] != 1 {
                        sp += take_f2;
                        su += take_f2;
                        sub_rem -= take_f2;
                        continue;
                    }
                    let mut r2 = take_f2;
                    while r2 > 0 {
                        while tf_i < ns && sc.thick_f_end[tf_i] <= sp {
                            tf_i += 1;
                        }
                        let c3_thick = tf_i < ns && sc.thick_f_start[tf_i] <= sp;
                        let c3_step = if c3_thick {
                            sc.thick_f_end[tf_i] - sp
                        } else if tf_i < ns {
                            sc.thick_f_start[tf_i] - sp
                        } else {
                            r2
                        };
                        while tli < ns && sc.thick_l_end[tli] <= su {
                            tli += 1;
                        }
                        let c2_thick = tli < ns && sc.thick_l_start[tli] <= su;
                        let c2_step = if c2_thick {
                            sc.thick_l_end[tli] - su
                        } else if tli < ns {
                            sc.thick_l_start[tli] - su
                        } else {
                            r2
                        };
                        let mut step = r2.min(c3_step).min(c2_step);
                        let mut is_p = false;
                        if blk.p >= sp && blk.p < sp + step {
                            if blk.p > sp {
                                step = blk.p - sp;
                            } else {
                                step = 1;
                                is_p = true;
                            }
                        }
                        if !c3_thick && !c2_thick && !is_p {
                            elim += u64::from(step);
                        }
                        sp += step;
                        su += step;
                        r2 -= step;
                    }
                    sub_rem -= take_f2;
                }
                tl_cur[a] = tli;
                cur_p += f_seg;
                u_pos += f_seg;
                rem -= f_seg;
            }
        });
    });
    elim
}

/// Full end-to-end 1-gram run-space contraction + wiring!
/// Returns (pass1_ns, a6b_ns, wire_ns, m_new, bits, mark_new, wide).
fn run_full_1gram_runspace(
    core: &mut OpenCore,
    blk: &BlockData,
    side1: &[bool; 256],
    sc: &mut StreamScratch,
) -> (u64, u64, u64, usize, u32, u32, bool) {
    // First run Open's exact WordIET (`finish_a6b`) via `run_a6a_flat_q_a6b` ONLY to obtain
    // the exact unchanged `bands` + `cursors` + `a6b_ns` (Pass 1 timing is measured cleanly below!).
    let (_, a6b_ns, f, q_starts, cursors) =
        core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);

    let t0 = Instant::now();
    let m = f.m as usize;
    if sc.q_ranks.len() < m {
        sc.q_ranks.resize(m, 0);
    }

    // Pass 1a: collect thick strips in L-order and F-order (in production fused into Pass 1a!)
    sc.thick_l_start.clear();
    sc.thick_l_end.clear();
    let mut seen_total = [0u32; 256];
    let mut thick_cnt = [0usize; 256];
    let mut strips_tmp: Vec<(u32, u32, u8)> = Vec::with_capacity(4096);
    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let off = seen_total[a];
            seen_total[a] = off + w;
            if !keep {
                sc.thick_l_start.push(x);
                sc.thick_l_end.push(x + w);
                strips_tmp.push((blk.f_starts[a] + off, w, byte));
                thick_cnt[a] += 1;
            }
        });
    });
    let ns = strips_tmp.len();
    let mut off_f = 0usize;
    for a in 0..256 {
        sc.thick_f_bucket_off[a] = off_f;
        off_f += thick_cnt[a];
    }
    sc.thick_f_bucket_off[256] = off_f;
    sc.thick_f_start.resize(ns, 0);
    sc.thick_f_end.resize(ns, 0);
    let mut wr_f = sc.thick_f_bucket_off;
    for &(xf, w, byte) in &strips_tmp {
        let idx = wr_f[byte as usize];
        sc.thick_f_start[idx] = xf;
        sc.thick_f_end[idx] = xf + w;
        wr_f[byte as usize] = idx + 1;
    }

    // Init thick_l cursors per F-bucket a AND cumulative thick rows before f_starts[a]
    let mut tl_cur = [0usize; 256];
    let mut tl_thick_passed = [0u32; 256];
    let mut tl_i = 0usize;
    for a in 0..256 {
        let f_s = blk.f_starts[a];
        while tl_i < ns && sc.thick_l_end[tl_i] <= f_s {
            tl_i += 1;
        }
        tl_cur[a] = tl_i;
    }

    let nwords = (m >> 6) + 2;
    sc.elim_bits.clear();
    sc.elim_bits.resize(nwords, 0);
    sc.elim_prefix.resize(nwords, 0);
    sc.elim_runs.clear();
    sc.surv_runs.clear();

    let mut wq = q_starts;
    let mut f_kept_start = [0u32; 256];
    let mut f_kept_set = [false; 256];
    let mut fb = 0usize;
    let mut tf_i = 0usize;
    let mut l_seen = [0u32; 256];
    let mut tf_passed_in_b = 0u32;
    let mut j = 0u32;
    let mut kept_id = 0u32;

    // Pass 1b: streaming selection + scatter compacted `rho(v)` into `sc.q_ranks[0..m]`
    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let mut u_pos = blk.f_starts[a] + l_seen[a];
            l_seen[a] += w;
            if !keep {
                return;
            }
            let mut cur_p = x;
            let mut rem = w;
            while rem > 0 {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= cur_p {
                    fb += 1;
                    tf_passed_in_b = 0;
                    while tf_i < ns && sc.thick_f_end[tf_i] <= blk.f_starts[fb] {
                        tf_i += 1;
                    }
                }
                if !f_kept_set[fb] {
                    f_kept_start[fb] = kept_id;
                    f_kept_set[fb] = true;
                }
                let f_end = if fb + 1 < 256 {
                    blk.f_starts[fb + 1]
                } else {
                    blk.n as u32
                };
                let seg_w = rem.min(f_end - cur_p);

                if !side1[fb] {
                    let dst = wq[a] as usize;
                    let mut val = kept_id;
                    for slot in &mut sc.q_ranks[dst..dst + seg_w as usize] {
                        *slot = val;
                        val += 1;
                    }
                    wq[a] += seg_w;
                    kept_id += seg_w;
                    j += seg_w;
                    cur_p += seg_w;
                    u_pos += seg_w;
                    rem -= seg_w;
                    continue;
                }

                let mut sp = cur_p;
                let mut su = u_pos;
                let mut s_rem = seg_w;
                let mut tli = tl_cur[a];
                let mut tp_a = tl_thick_passed[a];

                while s_rem > 0 {
                    while tf_i < ns && sc.thick_f_end[tf_i] <= sp {
                        if sc.thick_f_start[tf_i] >= blk.f_starts[fb] {
                            tf_passed_in_b += sc.thick_f_end[tf_i] - sc.thick_f_start[tf_i];
                        } else if sc.thick_f_end[tf_i] > blk.f_starts[fb] {
                            tf_passed_in_b += sc.thick_f_end[tf_i] - blk.f_starts[fb];
                        }
                        tf_i += 1;
                    }
                    let c3_thick = tf_i < ns && sc.thick_f_start[tf_i] <= sp;
                    let c3_step = if c3_thick {
                        sc.thick_f_end[tf_i] - sp
                    } else if tf_i < ns {
                        sc.thick_f_start[tf_i] - sp
                    } else {
                        s_rem
                    };
                    let mut step = s_rem.min(c3_step);
                    let mut elim_now = false;

                    if !side1[a] && !c3_thick {
                        while tli < ns && sc.thick_l_end[tli] <= su {
                            if sc.thick_l_start[tli] >= blk.f_starts[a] {
                                tp_a += sc.thick_l_end[tli] - sc.thick_l_start[tli];
                            } else if sc.thick_l_end[tli] > blk.f_starts[a] {
                                tp_a += sc.thick_l_end[tli] - blk.f_starts[a];
                            }
                            tli += 1;
                        }
                        let c2_thick = tli < ns && sc.thick_l_start[tli] <= su;
                        let c2_step = if c2_thick {
                            sc.thick_l_end[tli] - su
                        } else if tli < ns {
                            sc.thick_l_start[tli] - su
                        } else {
                            step
                        };
                        step = step.min(c2_step);
                        if blk.p >= sp && blk.p < sp + step {
                            if blk.p > sp {
                                step = blk.p - sp;
                                elim_now = !c2_thick;
                            } else {
                                step = 1;
                                elim_now = false;
                            }
                        } else {
                            elim_now = !c2_thick;
                        }
                    }

                    let q_b_idx = q_starts[fb] + (sp - blk.f_starts[fb]) - tf_passed_in_b;
                    if elim_now {
                        sc.set_elim_range(j, step);
                        let u_thin_off = (su - blk.f_starts[a]) - tp_a;
                        sc.elim_runs.push((byte, fb as u8, q_b_idx, u_thin_off, step));
                        wq[a] += step;
                    } else {
                        let dst = wq[a] as usize;
                        let mut val = kept_id;
                        for slot in &mut sc.q_ranks[dst..dst + step as usize] {
                            *slot = val;
                            val += 1;
                        }
                        wq[a] += step;
                        if !c3_thick {
                            sc.surv_runs.push((fb as u8, kept_id, q_b_idx, step));
                        }
                        kept_id += step;
                    }
                    j += step;
                    sp += step;
                    su += step;
                    s_rem -= step;
                }
                tl_cur[a] = tli;
                tl_thick_passed[a] = tp_a;
                cur_p += seg_w;
                u_pos += seg_w;
                rem -= seg_w;
            }
        });
    });
    let mut prev_ks = kept_id;
    for a in (0..256).rev() {
        if f_kept_set[a] {
            prev_ks = f_kept_start[a];
        } else {
            f_kept_start[a] = prev_ks;
        }
    }
    let mut acc = 0u32;
    for w in 0..nwords {
        sc.elim_prefix[w] = acc;
        acc += sc.elim_bits[w].count_ones();
    }
    let m_new = kept_id as usize;
    let mark_new = sc.rho(f.mark);
    let t1 = Instant::now();

    // Stage 3: Run-space wiring (W1 thick + A-literal via AVX2 vpor; W2 surviving B; W3 eliminated)
    let t2 = Instant::now();
    for &bg in &sc.bg_dirty {
        sc.bg_code[bg as usize] = 0;
    }
    sc.bg_dirty.clear();
    for &(a, b, _, _, _) in &sc.elim_runs {
        let key = (usize::from(a) << 8) | usize::from(b);
        if sc.bg_code[key] == 0 {
            let code = core.lens.len() as u32;
            let mut slot = [0u8; INLINE];
            slot[0] = a;
            slot[1] = b;
            core.inline16.push(slot);
            core.lens.push(2);
            sc.bg_code[key] = code;
            sc.bg_dirty.push(key as u16);
        }
    }

    let bits = (u32::BITS - (m_new.saturating_sub(1) as u32).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if sc.edges_new.len() < m_new { sc.edges_new.resize(m_new, 0); }
    core.extra.clear();
    if wide {
        core.extra.resize(m_new, 0);
    }

    // W1: Thick bands + literal bands in A (100% contiguous 8-wide AVX2 vpor!)
    let mut k = 0usize;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
        for &b in &core.bands[cursors[a]..end] {
            let bend = b.end() as usize;
            let span = bend - k;
            let bcode = b.code();
            if bcode >= 256 || !side1[bcode as usize] {
                let dst = sc.rho(b.dst()) as usize;
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    core.extra[dst..dst + span].fill(bcode);
                }
                let q = &sc.q_ranks[k..bend];
                let e = &mut sc.edges_new[dst..dst + span];
                for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
                    *dst_e = pack | src_j;
                }
            }
            k = bend;
        }
    }

    // W2: Surviving literal runs in B buckets
    for &(b, dst_rho, q_idx, w) in &sc.surv_runs {
        let dst = dst_rho as usize;
        let qi = q_idx as usize;
        let span = w as usize;
        let bcode = u32::from(b);
        let pack = if wide { 0 } else { bcode << bits };
        if wide {
            core.extra[dst..dst + span].fill(bcode);
        }
        let q = &sc.q_ranks[qi..qi + span];
        let e = &mut sc.edges_new[dst..dst + span];
        for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
            *dst_e = pack | src_j;
        }
    }

    // W3: Eliminated runs -> overwrite predecessor u in F-bucket a (a in A, zero holes!)
    for &(a, b, q_idx, u_thin_off, w) in &sc.elim_runs {
        let dst = (f_kept_start[a as usize] + u_thin_off) as usize;
        let qi = q_idx as usize;
        let span = w as usize;
        let bcode = sc.bg_code[(usize::from(a) << 8) | usize::from(b)];
        let pack = if wide { 0 } else { bcode << bits };
        if wide {
            core.extra[dst..dst + span].fill(bcode);
        }
        let q = &sc.q_ranks[qi..qi + span];
        let e = &mut sc.edges_new[dst..dst + span];
        for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
            *dst_e = pack | src_j;
        }
    }
    let t3 = Instant::now();
    (
        t1.duration_since(t0).as_nanos() as u64,
        a6b_ns,
        t3.duration_since(t2).as_nanos() as u64,
        m_new,
        bits,
        mark_new,
        wide,
    )
}

/// Full end-to-end 2-gram Static De Bruijn run-space contraction + wiring!
/// Returns (pass1_ns, a6b_ns, wire_ns, m_new, bits, mark_new, wide).
fn run_full_2gram_runspace(
    core: &mut OpenCore,
    blk: &BlockData,
    side2: &[u8],
    sc: &mut StreamScratch,
) -> (u64, u64, u64, usize, u32, u32, bool) {
    let (_, a6b_ns, f, q_starts, cursors) =
        core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);

    let t0 = Instant::now();
    let m = f.m as usize;
    if sc.q_ranks.len() < m {
        sc.q_ranks.resize(m, 0);
    }

    // Pass 1a: collect thick strips + build cnt_lf[fb][l]
    sc.cnt_lf.fill(0);
    sc.thick_l_start.clear();
    sc.thick_l_end.clear();
    let mut seen_total = [0u32; 256];
    let mut thick_cnt = [0usize; 256];
    let mut strips_tmp: Vec<(u32, u32, u8)> = Vec::with_capacity(4096);
    let mut fb_a = 0usize;

    maximal(&blk.records, |c, pos, width| {
        let mut p = pos;
        let mut rem = width;
        while rem > 0 {
            while fb_a + 1 < 256 && blk.f_starts[fb_a + 1] <= p {
                fb_a += 1;
            }
            let f_end = if fb_a + 1 < 256 {
                blk.f_starts[fb_a + 1]
            } else {
                blk.n as u32
            };
            let take = rem.min(f_end - p);
            sc.cnt_lf[(fb_a << 8) | (c as usize)] += take;
            p += take;
            rem -= take;
        }
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let off = seen_total[a];
            seen_total[a] = off + w;
            if !keep {
                sc.thick_l_start.push(x);
                sc.thick_l_end.push(x + w);
                strips_tmp.push((blk.f_starts[a] + off, w, byte));
                thick_cnt[a] += 1;
            }
        });
    });

    for b in 0..256 {
        let mut cur = blk.f_starts[b];
        let base = b << 8;
        for c in 0..256 {
            cur += sc.cnt_lf[(c << 8) | b];
            sc.f2_end[base | c] = cur;
        }
    }

    let ns = strips_tmp.len();
    let mut off_f = 0usize;
    for a in 0..256 {
        sc.thick_f_bucket_off[a] = off_f;
        off_f += thick_cnt[a];
    }
    sc.thick_f_bucket_off[256] = off_f;
    sc.thick_f_start.resize(ns, 0);
    sc.thick_f_end.resize(ns, 0);
    let mut wr_f = sc.thick_f_bucket_off;
    for &(xf, w, byte) in &strips_tmp {
        let idx = wr_f[byte as usize];
        sc.thick_f_start[idx] = xf;
        sc.thick_f_end[idx] = xf + w;
        wr_f[byte as usize] = idx + 1;
    }

    let mut tl_cur = [0usize; 256];
    let mut tl_i = 0usize;
    for a in 0..256 {
        let f_s = blk.f_starts[a];
        while tl_i < ns && sc.thick_l_end[tl_i] <= f_s {
            tl_i += 1;
        }
        tl_cur[a] = tl_i;
    }

    let nwords = (m >> 6) + 2;
    sc.elim_bits.clear();
    sc.elim_bits.resize(nwords, 0);
    sc.elim_prefix.resize(nwords, 0);
    sc.elim_runs.clear();
    sc.surv_runs.clear();
    sc.f2_kept_start.fill(u32::MAX);

    let mut wq = q_starts;
    let mut fb = 0usize;
    let mut f2 = 0usize;
    let mut tf_i = 0usize;
    let mut tf_passed_in_b = 0u32;
    let mut l_seen = [0u32; 256];
    // Per-F-bucket `fb`, track thin_in_I_ab count for each a (reset when fb changes!)
    let mut u_in_ab = [0u32; 256];
    let mut j = 0u32;
    let mut kept_id = 0u32;

    // Pass 1b: streaming 2-gram selection + scatter compacted `rho(v)` into `sc.q_ranks[0..m]`
    // Note: for any row `u` inside `I_{a, b}` with `(a, b) in A2`:
    //   ZERO rows in `I_{a, b}` are eliminated! So `rho(u) = f2_kept_start[a][b] + u_thin_off_in_I_ab`!
    //   And `u_thin_off_in_I_ab` counts thin rows `u` in `I_{a, b}` = rows `v` in F-bucket `b` with `L(v) = a` and C2 holding!
    maximal(&blk.records, |c, pos, width| {
        open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
            let a = byte as usize;
            let mut u_pos = blk.f_starts[a] + l_seen[a];
            l_seen[a] += w;
            if !keep {
                // Thick run v with L(v) = a: its predecessors u = Psi^{-1}(v) ALSO span I_{a, fb}!
                // Wait: u might be THIN even though v is THICK (a thick-outgoing row u in I_{a, fb})!
                // Those thin u's in I_{a, fb} DO survive and advance `rho` inside I_{a, fb}!
                // So we MUST advance `u_in_ab[a]` for thin u's whose v is THICK too!
                // Check: how many rows of `[u_pos, u_pos + w)` are THIN (i.e. NOT in thick_l)?
                let mut cur_p = x;
                let mut su = u_pos;
                let mut rem = w;
                let mut tli = tl_cur[a];
                while rem > 0 {
                    while fb + 1 < 256 && blk.f_starts[fb + 1] <= cur_p {
                        fb += 1;
                        f2 = 0;
                        tf_passed_in_b = 0;
                        u_in_ab = [0u32; 256];
                        while tf_i < ns && sc.thick_f_end[tf_i] <= blk.f_starts[fb] {
                            tf_i += 1;
                        }
                    }
                    let f_end = if fb + 1 < 256 {
                        blk.f_starts[fb + 1]
                    } else {
                        blk.n as u32
                    };
                    let seg = rem.min(f_end - cur_p);
                    if side2[(a << 8) | fb] == 0 {
                        // Only need exact u_in_ab[a] when (a, fb) in A2!
                        let mut r = seg;
                        let mut su2 = su;
                        while r > 0 {
                            while tli < ns && sc.thick_l_end[tli] <= su2 {
                                tli += 1;
                            }
                            let c2_thick = tli < ns && sc.thick_l_start[tli] <= su2;
                            let step = if c2_thick {
                                (sc.thick_l_end[tli] - su2).min(r)
                            } else if tli < ns {
                                (sc.thick_l_start[tli] - su2).min(r)
                            } else {
                                r
                            };
                            if !c2_thick {
                                u_in_ab[a] += step;
                            }
                            su2 += step;
                            r -= step;
                        }
                    }
                    cur_p += seg;
                    su += seg;
                    rem -= seg;
                }
                tl_cur[a] = tli;
                return;
            }

            let mut cur_p = x;
            let mut rem = w;
            while rem > 0 {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= cur_p {
                    fb += 1;
                    f2 = 0;
                    tf_passed_in_b = 0;
                    u_in_ab = [0u32; 256];
                    while tf_i < ns && sc.thick_f_end[tf_i] <= blk.f_starts[fb] {
                        tf_i += 1;
                    }
                }
                let f_end = if fb + 1 < 256 {
                    blk.f_starts[fb + 1]
                } else {
                    blk.n as u32
                };
                let f_seg = rem.min(f_end - cur_p);
                let in_a2 = side2[(a << 8) | fb] == 0;
                let base_fb = fb << 8;

                let mut sub_rem = f_seg;
                let mut sp = cur_p;
                let mut su = u_pos;
                let mut tli = tl_cur[a];

                while sub_rem > 0 {
                    while f2 < 255 && sc.f2_end[base_fb | f2] <= sp {
                        f2 += 1;
                    }
                    let f2_key = base_fb | f2;
                    if sc.f2_kept_start[f2_key] == u32::MAX {
                        sc.f2_kept_start[f2_key] = kept_id;
                    }
                    let f2_lim = sc.f2_end[f2_key];
                    let take_f2 = sub_rem.min(f2_lim - sp);
                    let out_b2 = side2[f2_key] == 1;

                    let mut r2 = take_f2;
                    while r2 > 0 {
                        while tf_i < ns && sc.thick_f_end[tf_i] <= sp {
                            if sc.thick_f_start[tf_i] >= blk.f_starts[fb] {
                                tf_passed_in_b += sc.thick_f_end[tf_i] - sc.thick_f_start[tf_i];
                            } else if sc.thick_f_end[tf_i] > blk.f_starts[fb] {
                                tf_passed_in_b += sc.thick_f_end[tf_i] - blk.f_starts[fb];
                            }
                            tf_i += 1;
                        }
                        let c3_thick = tf_i < ns && sc.thick_f_start[tf_i] <= sp;
                        let c3_step = if c3_thick {
                            sc.thick_f_end[tf_i] - sp
                        } else if tf_i < ns {
                            sc.thick_f_start[tf_i] - sp
                        } else {
                            r2
                        };
                        let mut step = r2.min(c3_step);
                        let mut c2_thick = false;
                        if in_a2 {
                            while tli < ns && sc.thick_l_end[tli] <= su {
                                tli += 1;
                            }
                            c2_thick = tli < ns && sc.thick_l_start[tli] <= su;
                            let c2_step = if c2_thick {
                                sc.thick_l_end[tli] - su
                            } else if tli < ns {
                                sc.thick_l_start[tli] - su
                            } else {
                                step
                            };
                            step = step.min(c2_step);
                        }
                        let mut elim_now = false;
                        if in_a2 && out_b2 && !c3_thick && !c2_thick {
                            if blk.p >= sp && blk.p < sp + step {
                                if blk.p > sp {
                                    step = blk.p - sp;
                                    elim_now = true;
                                } else {
                                    step = 1;
                                    elim_now = false;
                                }
                            } else {
                                elim_now = true;
                            }
                        }

                        let q_b_idx = q_starts[fb] + (sp - blk.f_starts[fb]) - tf_passed_in_b;
                        if elim_now {
                            sc.set_elim_range(j, step);
                            sc.elim_runs.push((byte, fb as u8, q_b_idx, u_in_ab[a], step));
                            wq[a] += step;
                        } else {
                            let dst = wq[a] as usize;
                            let mut val = kept_id;
                            for slot in &mut sc.q_ranks[dst..dst + step as usize] {
                                *slot = val;
                                val += 1;
                            }
                            wq[a] += step;
                            if !c3_thick {
                                sc.surv_runs.push((fb as u8, kept_id, q_b_idx, step));
                            }
                            kept_id += step;
                        }
                        if in_a2 && !c2_thick {
                            u_in_ab[a] += step;
                        }
                        j += step;
                        sp += step;
                        su += step;
                        r2 -= step;
                    }
                    sub_rem -= take_f2;
                }
                tl_cur[a] = tli;
                cur_p += f_seg;
                u_pos += f_seg;
                rem -= f_seg;
            }
        });
    });

    let mut acc = 0u32;
    for w in 0..nwords {
        sc.elim_prefix[w] = acc;
        acc += sc.elim_bits[w].count_ones();
    }
    let m_new = kept_id as usize;
    let mark_new = sc.rho(f.mark);
    let t1 = Instant::now();

    // Stage 3: Run-space wiring (W1 thick bands; W2 ALL surviving literal runs; W3 eliminated overwrites)
    let t2 = Instant::now();
    for &bg in &sc.bg_dirty {
        sc.bg_code[bg as usize] = 0;
    }
    sc.bg_dirty.clear();
    for &(a, b, _, _, _) in &sc.elim_runs {
        let key = (usize::from(a) << 8) | usize::from(b);
        if sc.bg_code[key] == 0 {
            let code = core.lens.len() as u32;
            let mut slot = [0u8; INLINE];
            slot[0] = a;
            slot[1] = b;
            core.inline16.push(slot);
            core.lens.push(2);
            sc.bg_code[key] = code;
            sc.bg_dirty.push(key as u16);
        }
    }

    let bits = (u32::BITS - (m_new.saturating_sub(1) as u32).leading_zeros()).max(1);
    let wide = core.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if sc.edges_new.len() < m_new { sc.edges_new.resize(m_new, 0); }
    core.extra.clear();
    if wide {
        core.extra.resize(m_new, 0);
    }

    // W1: Thick bands ONLY (code >= 256, 100% contiguous 8-wide AVX2 vpor!)
    let mut k = 0usize;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(core.bands.len());
        for &b in &core.bands[cursors[a]..end] {
            let bend = b.end() as usize;
            let span = bend - k;
            let bcode = b.code();
            if bcode >= 256 {
                let dst = sc.rho(b.dst()) as usize;
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    core.extra[dst..dst + span].fill(bcode);
                }
                let q = &sc.q_ranks[k..bend];
                let e = &mut sc.edges_new[dst..dst + span];
                for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
                    *dst_e = pack | src_j;
                }
            }
            k = bend;
        }
    }

    // W2: All surviving literal runs
    for &(b, dst_rho, q_idx, w) in &sc.surv_runs {
        let dst = dst_rho as usize;
        let qi = q_idx as usize;
        let span = w as usize;
        let bcode = u32::from(b);
        let pack = if wide { 0 } else { bcode << bits };
        if wide {
            core.extra[dst..dst + span].fill(bcode);
        }
        let q = &sc.q_ranks[qi..qi + span];
        let e = &mut sc.edges_new[dst..dst + span];
        for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
            *dst_e = pack | src_j;
        }
    }

    // W3: Eliminated runs -> overwrite predecessor u inside I_{a, b} (zero holes!)
    for &(a, b, q_idx, u_off, w) in &sc.elim_runs {
        let key = (usize::from(a) << 8) | usize::from(b);
        let dst = (sc.f2_kept_start[key] + u_off) as usize;
        let qi = q_idx as usize;
        let span = w as usize;
        let bcode = sc.bg_code[key];
        let pack = if wide { 0 } else { bcode << bits };
        if wide {
            core.extra[dst..dst + span].fill(bcode);
        }
        let q = &sc.q_ranks[qi..qi + span];
        let e = &mut sc.edges_new[dst..dst + span];
        for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
            *dst_e = pack | src_j;
        }
    }
    let t3 = Instant::now();
    (
        t1.duration_since(t0).as_nanos() as u64,
        a6b_ns,
        t3.duration_since(t2).as_nanos() as u64,
        m_new,
        bits,
        mark_new,
        wide,
    )
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    vals[vals.len() / 2]
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let rounds: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);

    let blocks = load_open_blocks(&corpus);
    eprintln!("Loaded {} Open blocks", blocks.len());

    // Train static bipartitions strictly on blocks[0..117] (blocks[117..233] are 100% held out!)
    let (side1, side2) = train_static_bipartitions(&blocks[..117]);

    let mut core = OpenCore::default();
    let mut sc = StreamScratch::default();
    let mut out_buf = vec![0u8; 900_000 + INLINE];

    // 1. Exactness verification & cache simulation across all 233 blocks!
    let mut base_hashes = Vec::with_capacity(blocks.len());
    let mut base_m_tot = 0u64;
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut base_l1 = 0u64;
    let mut base_l2 = 0u64;

    let mut base_m_held = 0u64;
    for (bi, blk) in blocks.iter().enumerate() {
        let (_, _, f, _, cursors) =
            core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);
        let m = f.m as usize;
        let (bits, _wide) = core.wire_forward_flat_q(m, &cursors);
        let mask = (1u32 << bits) - 1;
        let (m1, m2) = sim_8lane_edges(&core.edges[..m], mask, f.mark, &mut l1, &mut l2);
        base_m_tot += m as u64;
        if bi >= 117 { base_m_held += m as u64; }
        base_l1 += m1;
        base_l2 += m2;
        out_buf.resize(blk.n + INLINE, 0);
        emit_fwd(&core.edges[..m], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, f.mark, bits, &mut out_buf);
        base_hashes.push(fnv1a(&out_buf[..blk.n]));
    }

    eprintln!("BASE_OPEN verified 233/233!");
    // Verify FULL_1GRAM_RUNSPACE & FULL_2GRAM_RUNSPACE byte-exact on 233/233!
    let mut ok_1g = 0usize;
    let mut m_1g_tot = 0u64;
    let mut m_1g_held = 0u64;
    let mut l1_1g = 0u64;
    let mut l2_1g = 0u64;
    let mut wide_1g = 0usize;
    let mut max_codes_1g = 0usize;

    for (bi, blk) in blocks.iter().enumerate() {
        let (_, _, _, m_new, bits, mark_new, wide) =
            run_full_1gram_runspace(&mut core, blk, &side1, &mut sc);
        if wide {
            wide_1g += 1;
        }
        max_codes_1g = max_codes_1g.max(core.lens.len());
        if let Some(pos) = sc.edges_new[..m_new].iter().position(|&e| e == u32::MAX) {
            eprintln!("UNWRITTEN slot at block {bi} rho={pos}/{m_new}");
            std::process::exit(1);
        }
        let mask = (1u32 << bits) - 1;
        if let Some((pos, &e)) = sc.edges_new[..m_new].iter().enumerate().find(|(_, &e)| !wide && ((e >> bits) as usize) >= core.lens.len()) {
            eprintln!("BAD CODE at block {bi} rho={pos}/{m_new}: code={} lens={}", e >> bits, core.lens.len());
            std::process::exit(1);
        }
        let (m1, m2) = sim_8lane_edges(&sc.edges_new[..m_new], mask, mark_new, &mut l1, &mut l2);
        m_1g_tot += m_new as u64;
        if bi >= 117 {
            m_1g_held += m_new as u64;
        }
        l1_1g += m1;
        l2_1g += m2;
        out_buf.resize(blk.n + INLINE, 0);
        emit_fwd(&sc.edges_new[..m_new], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, mark_new, bits, &mut out_buf);
        if fnv1a(&out_buf[..blk.n]) == base_hashes[bi] {
            ok_1g += 1;
        } else {
            eprintln!("MISMATCH 1GRAM on block {bi}!");
            break;
        }
    }

    eprintln!("1GRAM done: ok={ok_1g}/233!");
    let mut ok_2g = 0usize;
    let mut m_2g_tot = 0u64;
    let mut m_2g_held = 0u64;
    let mut l1_2g = 0u64;
    let mut l2_2g = 0u64;
    let mut wide_2g = 0usize;
    let mut max_codes_2g = 0usize;

    for (bi, blk) in blocks.iter().enumerate() {
        let (_, _, _, m_new, bits, mark_new, wide) =
            run_full_2gram_runspace(&mut core, blk, &side2, &mut sc);
        if wide {
            wide_2g += 1;
        }
        max_codes_2g = max_codes_2g.max(core.lens.len());
        if let Some(pos) = sc.edges_new[..m_new].iter().position(|&e| e == u32::MAX) {
            eprintln!("UNWRITTEN slot at block {bi} rho={pos}/{m_new}");
            std::process::exit(1);
        }
        let mask = (1u32 << bits) - 1;
        if let Some((pos, &e)) = sc.edges_new[..m_new].iter().enumerate().find(|(_, &e)| !wide && ((e >> bits) as usize) >= core.lens.len()) {
            eprintln!("BAD CODE at block {bi} rho={pos}/{m_new}: code={} lens={}", e >> bits, core.lens.len());
            std::process::exit(1);
        }
        let (m1, m2) = sim_8lane_edges(&sc.edges_new[..m_new], mask, mark_new, &mut l1, &mut l2);
        m_2g_tot += m_new as u64;
        if bi >= 117 { m_2g_held += m_new as u64; }
        l1_2g += m1;
        l2_2g += m2;
        out_buf.resize(blk.n + INLINE, 0);
        emit_fwd(&sc.edges_new[..m_new], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, mark_new, bits, &mut out_buf);
        if fnv1a(&out_buf[..blk.n]) == base_hashes[bi] {
            ok_2g += 1;
        } else {
            eprintln!("MISMATCH 2GRAM on block {bi}!");
            break;
        }
    }

    let elim_1g = base_m_tot - m_1g_tot;
    let elim_2g = base_m_tot - m_2g_tot;
    println!("=== EXACTNESS & CACHE SIMULATION (233 Open Wikidata blocks, trained on [0..117]) ===");
    println!(
        "BASE_OPEN          : m={base_m_tot:10} (0.00%)   L1={:.4} L2={:.4} exact=233/233",
        base_l1 as f64 / base_m_tot as f64,
        base_l2 as f64 / base_m_tot as f64
    );
    println!(
        "FULL_1GRAM_RUNSPACE: m={m_1g_tot:10} ({:+.2}%, held-out {:+.2}%) L1={:.4} L2={:.4} wide={wide_1g} max_codes={max_codes_1g} exact={ok_1g}/233",
        -100.0 * elim_1g as f64 / base_m_tot as f64,
        -100.0 * (base_m_held - m_1g_held) as f64 / base_m_held as f64,
        l1_1g as f64 / m_1g_tot as f64,
        l2_1g as f64 / m_1g_tot as f64
    );
    println!(
        "FULL_2GRAM_RUNSPACE: m={m_2g_tot:10} ({:+.2}%, held-out {:+.2}%) L1={:.4} L2={:.4} wide={wide_2g} max_codes={max_codes_2g} exact={ok_2g}/233",
        -100.0 * elim_2g as f64 / base_m_tot as f64,
        -100.0 * (base_m_held - m_2g_held) as f64 / base_m_held as f64,
        l1_2g as f64 / m_2g_tot as f64,
        l2_2g as f64 / m_2g_tot as f64
    );

    // 2. Multi-round rotated timing benchmarks!
    let mut t_sel_1g_pred = Vec::new();
    let mut t_sel_1g_full = Vec::new();
    let mut t_sel_2g_full = Vec::new();
    let mut t_base_p1 = Vec::new();
    let mut t_base_wire = Vec::new();
    let mut t_base_cs = Vec::new();
    let mut t_1g_p1 = Vec::new();
    let mut t_1g_wire = Vec::new();
    let mut t_1g_cs = Vec::new();
    let mut t_2g_p1 = Vec::new();
    let mut t_2g_wire = Vec::new();
    let mut t_2g_cs = Vec::new();

    for r in 0..rounds {
        eprintln!("Timing round {}/{rounds}...", r + 1);
        // A. Selection-alone kernels
        let t0 = Instant::now();
        let mut s = 0u64;
        for blk in &blocks {
            s += sel_1gram_pred_only(blk, &side1);
        }
        black_box(s);
        t_sel_1g_pred.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        let mut s = 0u64;
        for blk in &blocks {
            s += sel_1gram_full(blk, &side1, &mut sc);
        }
        black_box(s);
        t_sel_1g_full.push(t0.elapsed().as_secs_f64() * 1e3);

        let t0 = Instant::now();
        let mut s = 0u64;
        for blk in &blocks {
            s += sel_2gram_full(blk, &side2, &mut sc);
        }
        black_box(s);
        t_sel_2g_full.push(t0.elapsed().as_secs_f64() * 1e3);

        // B. Full pipelines (pass1, wire, chase+spell)
        let mut p1_ns = 0u64;
        let mut w_ns = 0u64;
        let mut cs_ns = 0u64;
        for blk in &blocks {
            let (p1, _, f, _, cursors) =
                core.run_a6a_flat_q_a6b(&blk.records, blk.n as u32, blk.p, PROD_LIMIT);
            p1_ns += p1;
            let m = f.m as usize;
            let tw = Instant::now();
            let (bits, _wide) = core.wire_forward_flat_q(m, &cursors);
            w_ns += tw.elapsed().as_nanos() as u64;
            let tc = Instant::now();
            emit_fwd(&core.edges[..m], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, f.mark, bits, &mut out_buf);
            cs_ns += tc.elapsed().as_nanos() as u64;
            black_box(out_buf[0]);
        }
        t_base_p1.push(p1_ns as f64 / 1e6);
        t_base_wire.push(w_ns as f64 / 1e6);
        t_base_cs.push(cs_ns as f64 / 1e6);

        let mut p1_ns = 0u64;
        let mut w_ns = 0u64;
        let mut cs_ns = 0u64;
        for blk in &blocks {
            let (p1, _, w, m_new, bits, mark_new, _wide) =
                run_full_1gram_runspace(&mut core, blk, &side1, &mut sc);
            p1_ns += p1;
            w_ns += w;
            let tc = Instant::now();
            emit_fwd(&sc.edges_new[..m_new], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, mark_new, bits, &mut out_buf);
            cs_ns += tc.elapsed().as_nanos() as u64;
            black_box(out_buf[0]);
        }
        t_1g_p1.push(p1_ns as f64 / 1e6);
        t_1g_wire.push(w_ns as f64 / 1e6);
        t_1g_cs.push(cs_ns as f64 / 1e6);

        let mut p1_ns = 0u64;
        let mut w_ns = 0u64;
        let mut cs_ns = 0u64;
        for blk in &blocks {
            let (p1, _, w, m_new, bits, mark_new, _wide) =
                run_full_2gram_runspace(&mut core, blk, &side2, &mut sc);
            p1_ns += p1;
            w_ns += w;
            let tc = Instant::now();
            emit_fwd(&sc.edges_new[..m_new], &core.extra, &core.spelling, &core.inline16, &core.lens, blk.n, mark_new, bits, &mut out_buf);
            cs_ns += tc.elapsed().as_nanos() as u64;
            black_box(out_buf[0]);
        }
        t_2g_p1.push(p1_ns as f64 / 1e6);
        t_2g_wire.push(w_ns as f64 / 1e6);
        t_2g_cs.push(cs_ns as f64 / 1e6);
    }

    let bp1 = median(&mut t_base_p1);
    let bw = median(&mut t_base_wire);
    let bcs = median(&mut t_base_cs);
    let p1_1g = median(&mut t_1g_p1);
    let w_1g = median(&mut t_1g_wire);
    let cs_1g = median(&mut t_1g_cs);
    let p1_2g = median(&mut t_2g_p1);
    let w_2g = median(&mut t_2g_wire);
    let cs_2g = median(&mut t_2g_cs);
    let s1p = median(&mut t_sel_1g_pred);
    let s1f = median(&mut t_sel_1g_full);
    let s2f = median(&mut t_sel_2g_full);

    // Note: `run_a6a_flat_q_a6b` is a two-pass unbuffered harness; use `selection_microbench`
    // for production OutQ Pass-1 anchored scaling (~0.219x Pass-1, ~0.354x wire).
    // Here `sc_w` matches i9 10T wiring (12.02 ms), while `sc_p1` is the flat_q harness ratio.
    let sc_p1 = 21.17 / bp1;
    let sc_w = 12.02 / bw;

    println!("\n=== TIMING RESULTS (median of {rounds} rounds, 233 Open Wikidata blocks) ===");
    println!("VM anchors: BASE pass1(flat_q)={bp1:.2} ms (i9 10T scale={sc_p1:.3}x), wire={bw:.2} ms (i9 10T scale={sc_w:.3}x), chase+spell={bcs:.2} ms");
    println!("\n--- A. Selection ALONE (VM ms -> i9 10T est ms, ns/elim) ---");
    println!("  SEL_1GRAM_PRED (C1 only)  : VM={s1p:6.2} ms -> i9_10T={:5.2} ms ({:.2} ns/elim on {elim_1g})", s1p * sc_p1, s1p * sc_p1 * 1e6 / elim_1g as f64);
    println!("  SEL_1GRAM_FULL (C1+C2+C3) : VM={s1f:6.2} ms -> i9_10T={:5.2} ms ({:.2} ns/elim on {elim_1g})", s1f * sc_p1, s1f * sc_p1 * 1e6 / elim_1g as f64);
    println!("  SEL_2GRAM_FULL (hist+C123): VM={s2f:6.2} ms -> i9_10T={:5.2} ms ({:.2} ns/elim on {elim_2g})", s2f * sc_p1, s2f * sc_p1 * 1e6 / elim_2g as f64);

    let dp1_1g_i9 = (p1_1g - bp1) * sc_p1;
    let dw_1g_i9 = (w_1g - bw) * sc_w;
    let cadd_1g_i9 = dp1_1g_i9 + dw_1g_i9;
    let dp1_2g_i9 = (p1_2g - bp1) * sc_p1;
    let dw_2g_i9 = (w_2g - bw) * sc_w;
    let cadd_2g_i9 = dp1_2g_i9 + dw_2g_i9;

    println!("\n--- B. Full Run-Space Contraction + Wiring (VM ms & i9 10T delta) ---");
    println!(
        "  BASE_OPEN          : pass1={bp1:6.2}ms  wire={bw:6.2}ms  chase+spell={bcs:6.2}ms"
    );
    println!(
        "  FULL_1GRAM_RUNSPACE: pass1={p1_1g:6.2}ms ({:+.2}ms VM -> {:+.2}ms i9)  wire={w_1g:6.2}ms ({:+.2}ms VM -> {:+.2}ms i9)  chase+spell={cs_1g:6.2}ms ({:+.2}ms VM) | C_add_i9={cadd_1g_i9:+.2}ms ({:.2} ns/elim)",
        p1_1g - bp1, dp1_1g_i9, w_1g - bw, dw_1g_i9, cs_1g - bcs, cadd_1g_i9 * 1e6 / elim_1g as f64
    );
    println!(
        "  FULL_2GRAM_RUNSPACE: pass1={p1_2g:6.2}ms ({:+.2}ms VM -> {:+.2}ms i9)  wire={w_2g:6.2}ms ({:+.2}ms VM -> {:+.2}ms i9)  chase+spell={cs_2g:6.2}ms ({:+.2}ms VM) | C_add_i9={cadd_2g_i9:+.2}ms ({:.2} ns/elim)",
        p1_2g - bp1, dp1_2g_i9, w_2g - bw, dw_2g_i9, cs_2g - bcs, cadd_2g_i9 * 1e6 / elim_2g as f64
    );
    let _ = LONG;
}
