#![forbid(unsafe_code)]
//! Isolated micro-benchmark of streaming run-space selection and tight W3 scatter
//! across all 233 Open Wikidata blocks, anchored directly against production OutQ Pass 1
//! (i9 10T = 30.57 ms) and wire_forward_flat_q (i9 10T = 12.02 ms).

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    maximal, open_cap, starts, Cap, First, OpenCore, Pass, Queues, Spill, INLINE, PROD_LIMIT,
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

fn train_bipartition_1gram(blocks: &[BlockData]) -> [u8; 256] {
    let mut bg = vec![0u64; 65536];
    for blk in blocks {
        let mut fb = 0usize;
        maximal(&blk.records, |c, pos, width| {
            if width <= PROD_LIMIT {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= pos {
                    fb += 1;
                }
                bg[((c as usize) << 8) | fb] += u64::from(width);
            }
        });
    }
    let mut side = [0u8; 256];
    for _ in 0..12 {
        let mut changed = false;
        for b in 0..256 {
            let mut ga = 0i64;
            let mut gb = 0i64;
            for o in 0..256 {
                if o == b {
                    continue;
                }
                if side[o] == 1 {
                    ga += bg[(b << 8) | o] as i64;
                } else {
                    gb += bg[(o << 8) | b] as i64;
                }
            }
            let wb = u8::from(gb > ga);
            if wb != side[b] {
                side[b] = wb;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    side
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

struct PreBlk {
    elim_spans_b1b2: Vec<(u8, u32, u32)>, // (b, start_pos, end_pos) contiguous intervals with b in B1, c in B2
    rec_start_for_span: Vec<(usize, u32)>, // (starting maximal-run record index, true start_pos of that run)
    flat_b1b2_runs: Vec<(u8, u8, u8)>,    // exact maximal thin runs (b, a, take) inside B1->B2 spans
    flat_oracle_runs: Vec<(u8, u8, u8)>,  // exact D_alt_2step_lit_oracle eliminated runs (b, a, w)
    m_oracle_new: usize,                  // m - |E_oracle| for realistic destination stride
}

#[inline(never)]
fn bench_bare_maximal(blocks: &[BlockData]) -> u64 {
    let mut acc = 0u64;
    for blk in blocks {
        maximal(&blk.records, |c, pos, width| {
            acc = acc.wrapping_add(u64::from(c) ^ u64::from(pos) ^ u64::from(width));
        });
    }
    acc
}

#[inline(never)]
fn bench_maximal_1g(blocks: &[BlockData], side1: &[u8; 256]) -> u64 {
    let mut acc = 0u64;
    for blk in blocks {
        let mut fb = 0usize;
        let mut f_end = blk.f_starts[1];
        maximal(&blk.records, |c, pos, width| {
            if pos >= f_end {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= pos {
                    fb += 1;
                }
                f_end = if fb + 1 < 256 { blk.f_starts[fb + 1] } else { blk.n as u32 };
            }
            let el = (width <= PROD_LIMIT) & (side1[c as usize] == 0) & (side1[fb] == 1);
            acc += u64::from(el) * u64::from(width);
        });
    }
    acc
}

#[inline(never)]
fn bench_maximal_hist(blocks: &[BlockData], cnt_lf: &mut [u32]) -> u64 {
    let mut acc = 0u64;
    for blk in blocks {
        cnt_lf.fill(0);
        let mut fb = 0usize;
        let mut f_end = blk.f_starts[1];
        maximal(&blk.records, |c, pos, width| {
            if pos >= f_end {
                while fb + 1 < 256 && blk.f_starts[fb + 1] <= pos {
                    fb += 1;
                }
                f_end = if fb + 1 < 256 { blk.f_starts[fb + 1] } else { blk.n as u32 };
            }
            cnt_lf[(fb << 8) | (c as usize)] += width;
        });
        acc = acc.wrapping_add(u64::from(cnt_lf[0x2020]));
    }
    acc
}

#[inline(never)]
fn bench_f2_prefix(blocks: &[BlockData], cnt_lf: &[u32], f2_end: &mut [u32]) -> u64 {
    let mut acc = 0u64;
    for blk in blocks {
        for b in 0..256 {
            let mut cur = blk.f_starts[b];
            let base = b << 8;
            for c in 0..256 {
                cur += cnt_lf[(c << 8) | b];
                f2_end[base | c] = cur;
            }
        }
        acc = acc.wrapping_add(u64::from(f2_end[0x2020]));
    }
    acc
}

#[inline(never)]
fn bench_w3_streaming_records(
    blocks: &[BlockData],
    pre: &[PreBlk],
    bg_pack: &[u32; 65536],
    dummy_q: &[u32],
    dummy_edges: &mut [u32],
) -> u64 {
    let mut dst_cur = [0usize; 256];
    let mut scattered_rows = 0u64;
    for (bi, blk) in blocks.iter().enumerate() {
        let pb = &pre[bi];
        for a in 0..256 {
            dst_cur[a] = (a * 700) & 0x3ffff;
        }
        let mut q_idx = 0usize;
        for (si, &(b, sp_lo, sp_hi)) in pb.elim_spans_b1b2.iter().enumerate() {
            let b_base = usize::from(b) << 8;
            let (mut ri, mut pos) = pb.rec_start_for_span[si];
            while ri < blk.records.len() && pos < sp_hi {
                let rec = blk.records[ri];
                let a = (rec >> 8) as usize;
                let mut w = usize::from(rec & 127);
                ri += 1;
                while ri < blk.records.len() && ((blk.records[ri] >> 8) as usize) == a {
                    w += usize::from(blk.records[ri] & 127);
                    ri += 1;
                }
                if w <= PROD_LIMIT as usize && pos >= sp_lo {
                    let take = w.min((sp_hi - pos) as usize);
                    let pack = bg_pack[b_base | a];
                    let d = dst_cur[a];
                    let q = &dummy_q[q_idx..q_idx + take];
                    let e = &mut dummy_edges[d..d + take];
                    for (de, &qv) in e.iter_mut().zip(q.iter()) {
                        *de = pack | qv;
                    }
                    dst_cur[a] = (d + take) & 0x3ffff;
                    q_idx = (q_idx + take) & 0x3ffff;
                    scattered_rows += take as u64;
                }
                pos += w as u32;
            }
        }
        black_box(dummy_edges[0]);
    }
    scattered_rows
}

#[inline(never)]
fn bench_w3_flat_b1b2(
    pre: &[PreBlk],
    bg_pack: &[u32; 65536],
    dummy_q: &[u32],
    dummy_edges: &mut [u32],
) {
    let mut dst_cur = [0usize; 256];
    for pb in pre {
        for a in 0..256 {
            dst_cur[a] = (a * 700) & 0x3ffff;
        }
        let mut q_idx = 0usize;
        for &(b, a, w) in &pb.flat_b1b2_runs {
            let pack = bg_pack[(usize::from(b) << 8) | usize::from(a)];
            let d = dst_cur[usize::from(a)];
            let w = usize::from(w);
            let q = &dummy_q[q_idx..q_idx + w];
            let e = &mut dummy_edges[d..d + w];
            for (de, &qv) in e.iter_mut().zip(q.iter()) {
                *de = pack | qv;
            }
            dst_cur[usize::from(a)] = (d + w) & 0x3ffff;
            q_idx = (q_idx + w) & 0x3ffff;
        }
        black_box(dummy_edges[0]);
    }
}

#[inline(never)]
fn bench_w3_flat_oracle(
    pre: &[PreBlk],
    bg_pack: &[u32; 65536],
    dummy_q: &[u32],
    dummy_edges: &mut [u32],
) {
    let mut dst_cur = [0usize; 256];
    for pb in pre {
        let m_new = pb.m_oracle_new.max(1024);
        let stride = (m_new / 256).max(1);
        for a in 0..256 {
            dst_cur[a] = a * stride;
        }
        let mut q_idx = 0usize;
        for &(b, a, w) in &pb.flat_oracle_runs {
            let pack = bg_pack[(usize::from(b) << 8) | usize::from(a)];
            let mut d = dst_cur[usize::from(a)];
            let w = usize::from(w);
            if d + w >= m_new {
                d = 0;
            }
            let q = &dummy_q[q_idx..q_idx + w];
            let e = &mut dummy_edges[d..d + w];
            for (de, &qv) in e.iter_mut().zip(q.iter()) {
                *de = pack | qv;
            }
            dst_cur[usize::from(a)] = d + w;
            q_idx = (q_idx + w) & 0x3ffff;
        }
        black_box(dummy_edges[0]);
    }
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let rounds: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(9);

    let blocks = load_open_blocks(&corpus);
    let side1 = train_bipartition_1gram(&blocks[..117]);

    // Pre-build q_ranks and thick_f strips per block for isolated W3 / selection benchmarks
    let mut core = OpenCore::default();
    let mut out_buf = vec![0u8; 900_000 + INLINE];
    let mut cnt_lf = vec![0u32; 65536];
    let mut f2_end = vec![0u32; 65536];
    let mut dummy_q = vec![0u32; 500_000];
    let mut dummy_edges = vec![0u32; 500_000];
    for i in 0..dummy_q.len() {
        dummy_q[i] = (i as u32) & 0x3ffff;
    }

    // Measure exact thin-run counts & eliminated counts inside F in B1, F2 in B2
    let mut tot_thin_runs = 0u64;
    let mut tot_elim_1g_runs = 0u64;
    let mut tot_elim_1g_rows = 0u64;
    let mut tot_elim_fonly_runs = 0u64;
    let mut tot_elim_fonly_rows = 0u64;
    let mut tot_fonly_intervals = 0u64;

    let mut pre: Vec<PreBlk> = Vec::with_capacity(blocks.len());
    let mut tot_ora_runs = 0u64;
    let mut tot_ora_rows = 0u64;

    for blk in &blocks {
        cnt_lf.fill(0);
        let mut fb = 0usize;
        maximal(&blk.records, |c, pos, width| {
            let mut p = pos;
            let mut rem = width;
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
                cnt_lf[(fb << 8) | (c as usize)] += take;
                if width <= PROD_LIMIT {
                    tot_thin_runs += 1;
                    if side1[c as usize] == 0 && side1[fb] == 1 {
                        tot_elim_1g_runs += 1;
                        tot_elim_1g_rows += u64::from(take);
                    }
                }
                p += take;
                rem -= take;
            }
        });
        for b in 0..256 {
            let mut cur = blk.f_starts[b];
            let base = b << 8;
            for c in 0..256 {
                cur += cnt_lf[(c << 8) | b];
                f2_end[base | c] = cur;
            }
        }
        // Collect contiguous (b in B1, c in B2) intervals
        let mut spans = Vec::new();
        for b in 0..256 {
            if side1[b] != 0 {
                continue; // B1 = side 0, B2 = side 1
            }
            let base = b << 8;
            let mut cur = blk.f_starts[b];
            for c in 0..256 {
                let end = f2_end[base | c];
                if side1[c] == 1 && end > cur {
                    if let Some(last) = spans.last_mut() {
                        let (lb, _, le): &mut (u8, u32, u32) = last;
                        if *lb == b as u8 && *le == cur {
                            *le = end;
                            cur = end;
                            continue;
                        }
                    }
                    spans.push((b as u8, cur, end));
                }
                cur = end;
            }
        }
        tot_fonly_intervals += spans.len() as u64;
        // Record exact (maximal-run start record index, run start position) for each span
        let mut si = 0usize;
        let mut rec_starts = vec![(blk.records.len(), 0u32); spans.len()];
        let mut ri = 0usize;
        let mut pos = 0u32;
        while ri < blk.records.len() {
            let run_ri = ri;
            let c = (blk.records[ri] >> 8) as u8;
            let mut w = u32::from(blk.records[ri] & 127);
            ri += 1;
            while ri < blk.records.len() && (blk.records[ri] >> 8) as u8 == c {
                w += u32::from(blk.records[ri] & 127);
                ri += 1;
            }
            while si < spans.len() && spans[si].2 <= pos {
                si += 1;
            }
            let mut k = si;
            while k < spans.len() && spans[k].1 < pos + w {
                if rec_starts[k].0 == blk.records.len() {
                    rec_starts[k] = (run_ri, pos);
                }
                k += 1;
            }
            pos += w;
        }
        // Exact maximal thin runs inside B1->B2 spans
        let mut si2 = 0usize;
        let mut flat_b1b2_runs = Vec::new();
        maximal(&blk.records, |c, pos, width| {
            if width <= PROD_LIMIT {
                while si2 < spans.len() && spans[si2].2 <= pos {
                    si2 += 1;
                }
                if si2 < spans.len() && pos >= spans[si2].1 && pos < spans[si2].2 {
                    let take = width.min(spans[si2].2 - pos);
                    flat_b1b2_runs.push((spans[si2].0, c, take as u8));
                    tot_elim_fonly_runs += 1;
                    tot_elim_fonly_rows += u64::from(take);
                }
            }
        });
        // Exact D_alt_2step_lit_oracle eliminated runs (for absolute pre-extracted flat W3 lower bound)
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
        let mark = f.mark as usize;
        let mut is_elim = vec![0u8; m];
        let mut cur = mark;
        let mut prev_was_kept_lit = false;
        let mut blk_elim = 0usize;
        for _ in 0..m {
            let is_lit = code[cur] < 256;
            if is_lit && prev_was_kept_lit && cur != mark {
                is_elim[cur] = 1;
                blk_elim += 1;
                prev_was_kept_lit = false;
            } else {
                prev_was_kept_lit = is_lit;
            }
            cur = next[cur] as usize;
        }
        let mut flat_oracle_runs = Vec::new();
        let mut j = 0usize;
        let mut fb_o = 0usize;
        maximal(&blk.records, |c, pos, width| {
            open_core::split(c, pos, width, blk.p, PROD_LIMIT, |byte, x, w, keep| {
                if keep {
                    let mut cur_run = 0u8;
                    let mut cur_fb = 0u8;
                    for d in 0..w {
                        while fb_o + 1 < 256 && blk.f_starts[fb_o + 1] <= x + d {
                            fb_o += 1;
                        }
                        if is_elim[j] == 1 {
                            if cur_run > 0 && cur_fb == fb_o as u8 {
                                cur_run += 1;
                            } else {
                                if cur_run > 0 {
                                    flat_oracle_runs.push((cur_fb, byte, cur_run));
                                    tot_ora_runs += 1;
                                    tot_ora_rows += u64::from(cur_run);
                                }
                                cur_fb = fb_o as u8;
                                cur_run = 1;
                            }
                        } else if cur_run > 0 {
                            flat_oracle_runs.push((cur_fb, byte, cur_run));
                            tot_ora_runs += 1;
                            tot_ora_rows += u64::from(cur_run);
                            cur_run = 0;
                        }
                        j += 1;
                    }
                    if cur_run > 0 {
                        flat_oracle_runs.push((cur_fb, byte, cur_run));
                        tot_ora_runs += 1;
                        tot_ora_rows += u64::from(cur_run);
                    }
                }
            });
        });

        pre.push(PreBlk {
            elim_spans_b1b2: spans,
            rec_start_for_span: rec_starts,
            flat_b1b2_runs,
            flat_oracle_runs,
            m_oracle_new: m - blk_elim,
        });
    }

    println!("=== STRUCTURAL COUNTS (233 Open Wikidata blocks) ===");
    println!("Total thin runs               : {tot_thin_runs:10}");
    println!("1-gram A->B (C1) runs / rows  : {tot_elim_1g_runs:10} / {tot_elim_1g_rows:10} (mean w = {:.2})", tot_elim_1g_rows as f64 / tot_elim_1g_runs as f64);
    println!("F-only B1->B2 intervals       : {tot_fonly_intervals:10} ({:.0}/blk)", tot_fonly_intervals as f64 / 233.0);
    println!("F-only B1->B2 thin runs/rows  : {tot_elim_fonly_runs:10} / {tot_elim_fonly_rows:10} (mean w = {:.2})", tot_elim_fonly_rows as f64 / tot_elim_fonly_runs as f64);
    println!("Oracle eliminated runs / rows : {tot_ora_runs:10} / {tot_ora_rows:10} (mean w = {:.2})", tot_ora_rows as f64 / tot_ora_runs as f64);

    // Multi-round isolated timings
    let mut t_outq_p1 = Vec::new();
    let mut t_wire = Vec::new();
    let mut t_bare_max = Vec::new();
    let mut t_max_1g = Vec::new();
    let mut t_max_hist = Vec::new();
    let mut t_f2_prefix = Vec::new();
    let mut t_w3_direct = Vec::new();
    let mut t_w3_flat_b1b2 = Vec::new();
    let mut t_w3_flat_oracle = Vec::new();

    // Static packed bigram codes (L1d table: 256 u32s per b = 1 KiB)
    let mut bg_pack = [0u32; 65536];
    for i in 0..65536 {
        bg_pack[i] = ((256 + (i & 1023)) as u32) << 18;
    }

    let mut w3_direct_rows_check = 0u64;
    for r in 0..rounds {
        // 1. Production OutQ Pass 1 + wire anchor
        let mut p1_ns = 0u64;
        let mut w_ns = 0u64;
        for blk in &blocks {
            let (p1, _, f, heads, cursors) =
                core.run_a6a_a6b_outq(&blk.records, blk.n as u32, blk.p, PROD_LIMIT, &mut out_buf);
            p1_ns += p1;
            let tw = Instant::now();
            let _ = core.wire_forward_outq(f.m as usize, &heads, &cursors, &out_buf);
            w_ns += tw.elapsed().as_nanos() as u64;
            black_box(core.edges[0]);
        }
        t_outq_p1.push(p1_ns as f64 / 1e6);
        t_wire.push(w_ns as f64 / 1e6);

        // 2. Bare maximal() scan
        let t0 = Instant::now();
        black_box(bench_bare_maximal(&blocks));
        t_bare_max.push(t0.elapsed().as_secs_f64() * 1e3);

        // 3. maximal() + 1-gram (L in A, F in B) predicate ONLY
        let t0 = Instant::now();
        black_box(bench_maximal_1g(&blocks, &side1));
        t_max_1g.push(t0.elapsed().as_secs_f64() * 1e3);

        // 4. maximal() + cnt_lf[fb][c] += width
        let t0 = Instant::now();
        black_box(bench_maximal_hist(&blocks, &mut cnt_lf));
        t_max_hist.push(t0.elapsed().as_secs_f64() * 1e3);

        // 5. f2_end[256][256] prefix-sum + transpose alone
        let t0 = Instant::now();
        black_box(bench_f2_prefix(&blocks, &cnt_lf, &mut f2_end));
        t_f2_prefix.push(t0.elapsed().as_secs_f64() * 1e3);

        // 6. Streaming W3 scatter directly from blk.records over B1->B2 intervals (exact maximal runs)
        let t0 = Instant::now();
        let rows = bench_w3_streaming_records(&blocks, &pre, &bg_pack, &dummy_q, &mut dummy_edges);
        t_w3_direct.push(t0.elapsed().as_secs_f64() * 1e3);
        if r == 0 {
            w3_direct_rows_check = rows;
        }

        // 7a. Pre-extracted flat 256-stream scatter floor on exact B1->B2 maximal thin runs
        let t0 = Instant::now();
        bench_w3_flat_b1b2(&pre, &bg_pack, &dummy_q, &mut dummy_edges);
        t_w3_flat_b1b2.push(t0.elapsed().as_secs_f64() * 1e3);

        // 7b. Pre-extracted flat 256-stream scatter floor on exact D_alt_2step_lit_oracle runs
        let t0 = Instant::now();
        bench_w3_flat_oracle(&pre, &bg_pack, &dummy_q, &mut dummy_edges);
        t_w3_flat_oracle.push(t0.elapsed().as_secs_f64() * 1e3);
    }

    assert_eq!(w3_direct_rows_check, tot_elim_fonly_rows, "streaming W3 row count mismatch");

    let p1 = median(&mut t_outq_p1);
    let w = median(&mut t_wire);
    let bm = median(&mut t_bare_max);
    let m1g = median(&mut t_max_1g);
    let mhist = median(&mut t_max_hist);
    let f2p = median(&mut t_f2_prefix);
    let w3d = median(&mut t_w3_direct);
    let w3fb = median(&mut t_w3_flat_b1b2);
    let w3fo = median(&mut t_w3_flat_oracle);

    // Exact matched VM -> i9 10T ratios on THIS VM:
    //   i9 10T pass1 (incl. out.resize) = 30.57 ms
    //   i9 10T wire (outq)              = 12.02 ms
    let sc_p1 = 30.57 / p1;
    let sc_w = 12.02 / w;
    let sc = 0.5 * (sc_p1 + sc_w);

    let d_1g = (m1g - bm).max(0.0);
    let d_hist = (mhist - bm).max(0.0);

    // Deterministic 1-gram (5,134,133) and 2-gram (6,913,765) elim counts from streaming_select_kernel
    const ELIM_1G: f64 = 5_134_133.0;
    const ELIM_2G: f64 = 6_913_765.0;

    println!("\n=== ISOLATED MICRO-BENCHMARK (median of {rounds} rounds, 233 Open Wikidata blocks) ===");
    println!("Anchors: prod OutQ pass1 = {p1:6.2} ms VM (i9 10T 30.57 ms -> {sc_p1:.3}x), wire_outq = {w:6.2} ms VM (i9 10T 12.02 ms -> {sc_w:.3}x), avg scale = {sc:.3}x");
    println!("Bare maximal() scan           = {bm:6.2} ms VM (i9 10T ~{:5.2} ms)", bm * sc);
    println!("Delta: +1-gram C1 pred        = {d_1g:+6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 5,134,133)", d_1g * sc, d_1g * sc * 1e6 / ELIM_1G);
    println!("Delta: +cnt_lf[F][L]          = {d_hist:+6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 6,913,765)", d_hist * sc, d_hist * sc * 1e6 / ELIM_2G);
    println!("Standalone: f2_end[256²]      = {f2p:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 6,913,765)", f2p * sc, f2p * sc * 1e6 / ELIM_2G);
    println!("Streaming W3 (B1->B2 records) = {w3d:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/row on {w3_direct_rows_check} scattered rows)", w3d * sc_w, w3d * sc_w * 1e6 / w3_direct_rows_check as f64);
    println!("Flat W3 floor (B1->B2 runs)   = {w3fb:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/row on {tot_elim_fonly_rows} rows)", w3fb * sc_w, w3fb * sc_w * 1e6 / tot_elim_fonly_rows as f64);
    println!("Flat W3 floor (Oracle runs)   = {w3fo:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on {tot_ora_rows} rows)", w3fo * sc_w, w3fo * sc_w * 1e6 / tot_ora_rows as f64);
}
