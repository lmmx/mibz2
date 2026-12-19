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

    // Precompute block thick_f arrays and f2_end for isolated W3 measurement
    struct PreBlk {
        elim_spans_b1b2: Vec<(u8, u32, u32)>, // (b, start_pos, end_pos) contiguous intervals with b in B1, c in B2!
        rec_start_for_span: Vec<usize>,       // starting record index for each span
    }
    let mut pre: Vec<PreBlk> = Vec::with_capacity(blocks.len());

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
                    // Merge adjacent B2 intervals!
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
        // Count thin runs & rows inside spans (B1 -> B2)
        let mut si = 0usize;
        let mut rec_starts = vec![0usize; spans.len()];
        let mut pos = 0u32;
        for (ri, &rec) in blk.records.iter().enumerate() {
            let w = u32::from(rec & 127);
            while si < spans.len() && spans[si].2 <= pos {
                si += 1;
            }
            if si < spans.len() && pos < spans[si].2 && pos + w > spans[si].1 {
                if rec_starts[si] == 0 && pos <= spans[si].1 {
                    rec_starts[si] = ri;
                }
            }
            pos += w;
        }
        // Exact thin runs inside spans
        let mut si2 = 0usize;
        maximal(&blk.records, |_c, pos, width| {
            if width <= PROD_LIMIT {
                while si2 < spans.len() && spans[si2].2 <= pos {
                    si2 += 1;
                }
                if si2 < spans.len() && pos >= spans[si2].1 && pos < spans[si2].2 {
                    let take = width.min(spans[si2].2 - pos);
                    tot_elim_fonly_runs += 1;
                    tot_elim_fonly_rows += u64::from(take);
                }
            }
        });
        pre.push(PreBlk {
            elim_spans_b1b2: spans,
            rec_start_for_span: rec_starts,
        });
    }

    println!("=== STRUCTURAL COUNTS (233 Open Wikidata blocks) ===");
    println!("Total thin runs               : {tot_thin_runs:10}");
    println!("1-gram A->B (C1) runs / rows  : {tot_elim_1g_runs:10} / {tot_elim_1g_rows:10} (mean w = {:.2})", tot_elim_1g_rows as f64 / tot_elim_1g_runs as f64);
    println!("F-only B1->B2 intervals       : {tot_fonly_intervals:10} ({:.0}/blk)", tot_fonly_intervals as f64 / 233.0);
    println!("F-only B1->B2 thin runs/rows  : {tot_elim_fonly_runs:10} / {tot_elim_fonly_rows:10} (mean w = {:.2})", tot_elim_fonly_rows as f64 / tot_elim_fonly_runs as f64);

    // Multi-round isolated timings
    let mut t_outq_p1 = Vec::new();
    let mut t_wire = Vec::new();
    let mut t_bare_max = Vec::new();
    let mut t_max_1g = Vec::new();
    let mut t_max_hist = Vec::new();
    let mut t_f2_prefix = Vec::new();
    let mut t_w3_direct = Vec::new();
    let mut t_w3_tight_u32 = Vec::new();

    // Static packed bigram codes (L1d table: 256 u32s per b = 1 KiB)
    let mut bg_pack = [0u32; 65536];
    for i in 0..65536 {
        bg_pack[i] = ((256 + (i & 1023)) as u32) << 18;
    }

    for _ in 0..rounds {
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
        let mut acc = 0u64;
        for blk in &blocks {
            maximal(&blk.records, |c, pos, width| {
                acc = acc.wrapping_add(u64::from(c) ^ u64::from(pos) ^ u64::from(width));
            });
        }
        black_box(acc);
        t_bare_max.push(t0.elapsed().as_secs_f64() * 1e3);

        // 3. maximal() + 1-gram (L in A, F in B) predicate ONLY (fused delta!)
        let t0 = Instant::now();
        let mut acc = 0u64;
        for blk in &blocks {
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
        black_box(acc);
        t_max_1g.push(t0.elapsed().as_secs_f64() * 1e3);

        // 4. maximal() + cnt_lf[fb][c] += width (1 KiB L1d histogram fused!)
        let t0 = Instant::now();
        let mut acc = 0u64;
        for blk in &blocks {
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
        black_box(acc);
        t_max_hist.push(t0.elapsed().as_secs_f64() * 1e3);

        // 5. f2_end[256][256] prefix-sum + transpose alone (233 blocks x 256 KiB)
        let t0 = Instant::now();
        let mut acc = 0u64;
        for blk in &blocks {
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
        black_box(acc);
        t_f2_prefix.push(t0.elapsed().as_secs_f64() * 1e3);

        // 6. Tightest possible W3 scatter (ONLY the ~2.9M eliminated thin runs = ~5.2M rows!)
        //    Streams ONLY the records inside B1->B2 intervals, reading q_ranks[b] sequentially
        //    and scattering (bg_pack[b][a] | q_val) into 256 bucket cursors in edges[0..m']!
        //    (ZERO descriptor Vec, ZERO C2/C3 overhead, ZERO band lookup — pure irreducible W3 floor!)
        let t0 = Instant::now();
        let mut dst_cur = [0usize; 256];
        for (bi, blk) in blocks.iter().enumerate() {
            let pb = &pre[bi];
            for a in 0..256 {
                dst_cur[a] = (a * 700) & 0x3ffff;
            }
            let mut q_idx = 0usize;
            for (si, &(b, sp_lo, sp_hi)) in pb.elim_spans_b1b2.iter().enumerate() {
                let b_base = usize::from(b) << 8;
                let mut ri = pb.rec_start_for_span[si];
                let mut pos = sp_lo;
                while ri < blk.records.len() && pos < sp_hi {
                    let rec = blk.records[ri];
                    let a = (rec >> 8) as usize;
                    let w = usize::from(rec & 127);
                    ri += 1;
                    if w <= PROD_LIMIT as usize {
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
                    }
                    pos += w as u32;
                }
            }
            black_box(dummy_edges[0]);
        }
        t_w3_direct.push(t0.elapsed().as_secs_f64() * 1e3);

        // 7. Even tighter floor: pre-packed flat stream of 2.9M runs (a: u8, w: u8) -> 256-bucket scatter
        //    into 360 KiB edges_new (no record decoding at all — pure 256-stream L2/L3 write floor!)
        let mut flat_runs: Vec<u16> = Vec::with_capacity(30_000);
        let t0 = Instant::now();
        for blk in &blocks {
            flat_runs.clear();
            let mut fb = 0usize;
            for &rec in &blk.records {
                let w = rec & 127;
                let a = (rec >> 8) as usize;
                if w <= PROD_LIMIT as u16 && side1[a] == 0 && side1[fb] == 1 {
                    flat_runs.push(rec);
                }
                fb = (fb + usize::from(w == 127)) & 255;
            }
            for a in 0..256 {
                dst_cur[a] = (a * 700) & 0x3ffff;
            }
            let mut q_idx = 0usize;
            for &rec in &flat_runs {
                let a = (rec >> 8) as usize;
                let w = usize::from(rec & 127);
                let pack = bg_pack[a];
                let d = dst_cur[a];
                for t in 0..w {
                    dummy_edges[d + t] = pack | dummy_q[q_idx + t];
                }
                dst_cur[a] = (d + w) & 0x3ffff;
                q_idx = (q_idx + w) & 0x3ffff;
            }
            black_box(dummy_edges[0]);
        }
        t_w3_tight_u32.push(t0.elapsed().as_secs_f64() * 1e3);
    }

    let p1 = median(&mut t_outq_p1);
    let w = median(&mut t_wire);
    let bm = median(&mut t_bare_max);
    let m1g = median(&mut t_max_1g);
    let mhist = median(&mut t_max_hist);
    let f2p = median(&mut t_f2_prefix);
    let w3d = median(&mut t_w3_direct);
    let w3t = median(&mut t_w3_tight_u32);

    // Exact matched VM -> i9 10T ratios on THIS VM:
    //   i9 10T pass1 (incl. out.resize) = 30.57 ms
    //   i9 10T wire (outq)              = 12.02 ms
    let sc_p1 = 30.57 / p1;
    let sc_w = 12.02 / w;
    let sc = 0.5 * (sc_p1 + sc_w);

    let d_1g = (m1g - bm).max(0.0);
    let d_hist = (mhist - bm).max(0.0);

    println!("\n=== ISOLATED MICRO-BENCHMARK (median of {rounds} rounds, 233 Open Wikidata blocks) ===");
    println!("Anchors: prod OutQ pass1 = {p1:6.2} ms VM (i9 10T 30.57 ms -> {sc_p1:.3}x), wire_outq = {w:6.2} ms VM (i9 10T 12.02 ms -> {sc_w:.3}x), avg scale = {sc:.3}x");
    println!("Bare maximal() scan      = {bm:6.2} ms VM (i9 10T ~{:5.2} ms)", bm * sc);
    println!("Delta: +1-gram C1 pred   = {d_1g:+6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 5.13M)", d_1g * sc, d_1g * sc * 1e6 / 5_134_133.0);
    println!("Delta: +cnt_lf[F][L]     = {d_hist:+6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 6.81M)", d_hist * sc, d_hist * sc * 1e6 / 6_811_241.0);
    println!("Standalone: f2_end[256²] = {f2p:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 6.81M)", f2p * sc, f2p * sc * 1e6 / 6_811_241.0);
    println!("Tight W3 scatter (B1->B2)= {w3d:6.2} ms VM -> i9_10T ~{:5.2} ms ({:.2} ns/elim on 5.13M)", w3d * sc_w, w3d * sc_w * 1e6 / 5_134_133.0);
    println!("Pure 256-stream floor    = {w3t:6.2} ms VM -> i9_10T ~{:5.2} ms", w3t * sc_w);
}
