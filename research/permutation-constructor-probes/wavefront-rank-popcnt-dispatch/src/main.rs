#![forbid(unsafe_code)]
//! Standalone constructor-golf probe for `top_3gram_flat_c32_1lane`.
//!
//! Frozen pre-data protocol: `protocol.md` beside this crate (commit 56dc27ae).
//!
//! Usage:
//!   top3gram-flat-c32 exact [WIKIDATA.bz2]
//!   top3gram-flat-c32 bench WIKIDATA.bz2 [--repeats N] [--split heldout|train] [--raw-tsv PATH]
//!   top3gram-flat-c32 guards [--repeats N] [--raw-tsv PATH]

mod census;
mod constructors;
mod endpoint_ind;
mod endpoint_v4b;
mod endpoint_v4c;
mod factored;
mod open_core;
mod rle;
mod wavefront;

use constructors::{
    construct_v0_fl_chase, construct_v1_back_trie, construct_v2_back_trie_mlp4,
    construct_v3_level_bwt, consume_flat_c32_1lane, reference_top_3gram_from_column,
    ConstructScratch, FlatSpanMap, PhaseTimings,
};
use endpoint_ind::construct_v4a_endpoint_direct;
use endpoint_v4b::{
    construct_v4b_endpoint_compact, construct_v4d_endpoint_direct7, construct_v4e_bands_rle_u8,
};
use endpoint_v4c::construct_v4c_endpoint_staged;
use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    emit_fwd, emit_fwd_4lane_online, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill,
    INLINE, PROD_LIMIT,
};
use rle::consume_rle_u8;
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

struct BlockData {
    records: Vec<u16>,
    l_col: Vec<u8>,
    n: usize,
    p: u32,
    admitted: bool,
    walked: Vec<u8>,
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

fn load_bz2_blocks(path: &str, need_walked_all: bool, keep_l_col: bool) -> Vec<BlockData> {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();
    let mut blocks = Vec::new();
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();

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
        let mut walked = Vec::new();
        if (need_walked_all || admitted) && n > 0 && (p as usize) < n {
            build(&ll, &counts, &mut tt);
            walk(&tt, p, &mut walked);
        }
        blocks.push(BlockData {
            records,
            l_col: if keep_l_col { ll.clone() } else { Vec::new() },
            n,
            p,
            admitted,
            walked,
        });
        syms = b.syms;
    }
    blocks
}

fn forward_bwt(t: &[u8]) -> (Vec<u8>, u32) {
    let n = t.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = t[(a + k) % n];
            let cb = t[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig = 0u32;
    for (i, &r) in rots.iter().enumerate() {
        if r == 0 {
            orig = i as u32;
        }
        l.push(t[(r + n - 1) % n]);
    }
    (l, orig)
}

fn block_from_column(l: &[u8], p: u32) -> BlockData {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let recs = records_of(l);
    let mut tv = TVector::default();
    let mut walked = Vec::with_capacity(l.len());
    build(l, &counts, &mut tv);
    walk(&tv, p, &mut walked);
    let admitted = open_cap(recs.len(), l.len(), p, false).is_some();
    BlockData {
        records: recs,
        l_col: l.to_vec(),
        n: l.len(),
        p,
        admitted,
        walked,
    }
}

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn make_synthetic_suite() -> Vec<(&'static str, BlockData)> {
    let mut v = vec![
        ("n1", block_from_column(b"a", 0)),
        ("n2_p0", block_from_column(b"ba", 0)),
        ("n2_p1", block_from_column(b"ba", 1)),
        ("const64", block_from_column(&[b'z'; 64], 17)),
    ];

    let abac: Vec<u8> = b"abac".iter().copied().cycle().take(1024).collect();
    let (l, p) = forward_bwt(&abac);
    v.push(("periodic_abac256", block_from_column(&l, p)));

    let aaab: Vec<u8> = b"aaab".iter().copied().cycle().take(2048).collect();
    let (l, p) = forward_bwt(&aaab);
    v.push(("periodic_aaab512", block_from_column(&l, p)));

    let aba: Vec<u8> = b"aba".iter().copied().cycle().take(900).collect();
    let (l, p) = forward_bwt(&aba);
    v.push(("periodic_aba300", block_from_column(&l, p)));

    let ab500: Vec<u8> = b"ab".iter().copied().cycle().take(1000).collect();
    let (l, p) = forward_bwt(&ab500);
    v.push(("periodic_ab500", block_from_column(&l, p)));

    let mut rng = Rng(0xDEAD_BEEF_CAFE_1234);
    let dense: Vec<u8> = (0..4096).map(|_| (rng.next_u64() & 0xFF) as u8).collect();
    v.push(("dense_4k", block_from_column(&dense, 123)));

    let mut rh = Vec::with_capacity(4096);
    for i in 0..128 {
        let c = b'a' + (i % 16) as u8;
        rh.extend(std::iter::repeat_n(c, 32));
    }
    v.push(("run_heavy_4k", block_from_column(&rh, 37)));

    let mut json = Vec::new();
    for i in 0..160 {
        let s = format!(
            "{{\"id\":\"Q{}\",\"P31\":\"Q5\",\"P21\":\"Q{}\",\"lang\":\"en\"}},",
            1000 + i,
            6581000 + (i % 7)
        );
        json.extend_from_slice(s.as_bytes());
    }
    let (l, p) = forward_bwt(&json);
    v.push(("json_like_bwt", block_from_column(&l, p)));

    let mut mc64 = Vec::with_capacity(64);
    for i in 0..64 {
        mc64.push(b'a' + ((i * 7 + 3) % 13) as u8);
    }
    v.push(("non_bwt_multicycle_64", block_from_column(&mc64, 19)));

    let mut mc4k = Vec::with_capacity(4096);
    for i in 0..4096 {
        mc4k.push(((i * 31 + 17) % 53) as u8 + 33);
    }
    v.push(("non_bwt_multicycle_4k", block_from_column(&mc4k, 511)));

    let debruijn = b"0000001000011000101000111001001011001101001111010101110110111111";
    let (l, p) = forward_bwt(debruijn);
    v.push(("debruijn_2_6", block_from_column(&l, p)));

    v
}

/// Deterministic guard corpora matching `band-bipartite-f1a/src/main.rs` bit-for-bit.
fn make_guard_corpora() -> (Vec<BlockData>, Vec<BlockData>, Vec<BlockData>) {
    let mut rng = Rng(0x1111_2222_3333_4444);
    let mut runs_blocks = Vec::new();
    for b in 0..8 {
        let mut l = Vec::with_capacity(200_000);
        while l.len() < 200_000 {
            let c = (rng.next_u64() % 32) as u8 + b'A';
            let w = if (rng.next_u64() % 10) < 8 {
                20 + (rng.next_u64() % 120) as usize
            } else {
                1 + (rng.next_u64() % 8) as usize
            };
            let take = w.min(200_000 - l.len());
            l.extend(std::iter::repeat_n(c, take));
        }
        runs_blocks.push(block_from_column(&l, (b * 1337 + 17) as u32));
    }

    let mut text_blocks = Vec::new();
    let words = [
        "the ",
        "quick ",
        "brown ",
        "fox ",
        "jumps ",
        "over ",
        "lazy ",
        "dog ",
        "value ",
        "claim ",
        "entity ",
        "property ",
        "label ",
        "description ",
        "language ",
        "reference ",
    ];
    for _ in 0..8 {
        let mut t = Vec::with_capacity(40_000);
        while t.len() < 40_000 {
            let idx = (rng.next_u64() as usize) % words.len();
            let id = rng.next_u64() % 500;
            let chunk = format!("{{\"k\":\"{}\",\"v\":{}}}, ", words[idx].trim(), id);
            t.extend_from_slice(chunk.as_bytes());
        }
        t.truncate(40_000);
        let (l, p) = forward_bwt(&t);
        text_blocks.push(block_from_column(&l, p));
    }

    let mut rand_blocks = Vec::new();
    for b in 0..8 {
        let l: Vec<u8> = (0..100_000)
            .map(|_| (rng.next_u64() & 0xFF) as u8)
            .collect();
        rand_blocks.push(block_from_column(&l, (b * 997 + 11) as u32));
    }

    (runs_blocks, text_blocks, rand_blocks)
}

// ---------------------------------------------------------------------------
// Arm runners (full online construction + actual consumer emission)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    CtrlOpen1L,
    CtrlOpen4L,
    V0FlChase,
    V1BackTrie,
    V2BackTrieMlp4,
    V3LevelBwt,
    V4aEndpointDirect,
    V4bEndpointCompact,
    V4cEndpointStaged,
    V4dEndpointDirect7,
    V4eBandsRleU8,
    Wf0WavefrontDirect,
    Wf1WavefrontFused,
    Wf1bFusedBatched,
    CtrlDenseBwt,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpen1L => "ctrl_open_fwd_1lane",
            Arm::CtrlOpen4L => "ctrl_open_fwd_4lane",
            Arm::V0FlChase => "v0_fl_chase",
            Arm::V1BackTrie => "v1_back_trie",
            Arm::V2BackTrieMlp4 => "v2_back_trie_mlp4",
            Arm::V3LevelBwt => "v3_level_bwt",
            Arm::V4aEndpointDirect => "v4a_endpoint_direct",
            Arm::V4bEndpointCompact => "v4b_endpoint_compact",
            Arm::V4cEndpointStaged => "v4c_endpoint_staged",
            Arm::V4dEndpointDirect7 => "v4d_endpoint_direct7",
            Arm::V4eBandsRleU8 => "v4e_bands_rle_u8",
            Arm::Wf0WavefrontDirect => "wf0_wavefront_direct",
            Arm::Wf1WavefrontFused => "wf1_wavefront_fused",
            Arm::Wf1bFusedBatched => "wf1b_fused_batched_diag",
            Arm::CtrlDenseBwt => "ctrl_dense_bwt",
        }
    }
}

#[derive(Default, Clone)]
struct PassResult {
    timings: PhaseTimings,
    struct_bytes: usize,
    dict_bytes: usize,
    peak_scratch_sum: usize,
    visits: u64,
    distinct_words: u64,
    u1_visits: u64,
    u1_bytes: u64,
    declined_blks: usize,
    wide_blks: usize,
    singleton_steps: u64,
    multi_nodes: u64,
    pieces: u64,
    levels: u64,
}

fn open_core_rep_bytes(core: &OpenCore, m: usize, wide: bool) -> (usize, usize) {
    let struct_b = m * 4 + if wide { m * 4 } else { 0 };
    let dict_b = core.inline16.len() * 16 + core.lens.len() + core.spelling.len();
    (struct_b, dict_b)
}

fn run_open_control(
    blocks: &[&BlockData],
    four_lane: bool,
    core: &mut OpenCore,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    for b in blocks {
        let (a6a_ns, a6b_ns, f, heads, cursors) =
            core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
        let t_w0 = Instant::now();
        let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
        let t_w1 = Instant::now();
        let wire_ns = t_w1.duration_since(t_w0).as_nanos() as u64;

        let t_e0 = Instant::now();
        if four_lane {
            emit_fwd_4lane_online(
                &mut core.edges[..f.m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                b.n,
                f.mark,
                bits,
                lane_bufs,
                out,
            );
        } else {
            emit_fwd(
                &core.edges[..f.m as usize],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                b.n,
                f.mark,
                bits,
                out,
            );
        }
        let t_e1 = Instant::now();
        let emit_ns = t_e1.duration_since(t_e0).as_nanos() as u64;
        black_box(out.as_slice());

        pr.timings.discover_ns += a6a_ns;
        pr.timings.table_ns += a6b_ns;
        pr.timings.prop_ns += wire_ns;
        pr.timings.emit_ns += emit_ns;

        if collect_metrics {
            let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
            pr.struct_bytes += sb;
            pr.dict_bytes += db;
            pr.peak_scratch_sum += core.bands.len() * 8 + f.m as usize * 4;
            pr.visits += f.m as u64;
            pr.distinct_words += core.lens.len() as u64;
            if wide {
                pr.wide_blks += 1;
            }
        }
    }
    pr
}

fn run_dense_bwt_control(
    blocks: &[&BlockData],
    tt: &mut TVector,
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    let mut l_tmp = Vec::new();
    for b in blocks {
        let t0 = Instant::now();
        l_tmp.clear();
        let mut counts = [0u32; 256];
        maximal(&b.records, |c, _pos, w| {
            counts[usize::from(c)] += w;
            l_tmp.extend(std::iter::repeat_n(c, w as usize));
        });
        let t1 = Instant::now();
        build(&l_tmp, &counts, tt);
        let t2 = Instant::now();
        walk(tt, b.p, out);
        let t3 = Instant::now();
        black_box(out.as_slice());

        pr.timings.discover_ns += t1.duration_since(t0).as_nanos() as u64;
        pr.timings.table_ns += t2.duration_since(t1).as_nanos() as u64;
        pr.timings.emit_ns += t3.duration_since(t2).as_nanos() as u64;
        if collect_metrics {
            pr.struct_bytes += b.n * 4;
            pr.peak_scratch_sum += b.n;
        }
    }
    pr
}

#[allow(clippy::too_many_arguments)]
fn run_top3gram_arm(
    arm: Arm,
    blocks: &[&BlockData],
    enforce_guard: bool,
    force_open: bool,
    fallback_to_open: bool,
    scratch: &mut ConstructScratch,
    map: &mut FlatSpanMap,
    core: &mut OpenCore,
    lane_bufs: &mut [Vec<u8>; 4],
    tt: &mut TVector,
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    let mut l_tmp = Vec::new();
    for b in blocks {
        // Gate 1: Open-regime gate (r/n in [1/64, 0.21)) unless forced
        let open_ok =
            !enforce_guard || force_open || open_cap(b.records.len(), b.n, b.p, false).is_some();
        if !open_ok {
            pr.declined_blks += 1;
            if fallback_to_open {
                let (a6a_ns, a6b_ns, f, heads, cursors) =
                    core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
                let t_w0 = Instant::now();
                let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
                let t_w1 = Instant::now();
                let t_e0 = Instant::now();
                emit_fwd_4lane_online(
                    &mut core.edges[..f.m as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    b.n,
                    f.mark,
                    bits,
                    lane_bufs,
                    out,
                );
                let t_e1 = Instant::now();
                black_box(out.as_slice());
                pr.timings.discover_ns += a6a_ns;
                pr.timings.table_ns += a6b_ns;
                pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
                pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
                if collect_metrics {
                    let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
                    pr.struct_bytes += sb;
                    pr.dict_bytes += db;
                    pr.peak_scratch_sum += core.bands.len() * 8 + f.m as usize * 4;
                }
            } else {
                let t0 = Instant::now();
                l_tmp.clear();
                let mut counts = [0u32; 256];
                maximal(&b.records, |c, _pos, w| {
                    counts[usize::from(c)] += w;
                    l_tmp.extend(std::iter::repeat_n(c, w as usize));
                });
                let t1 = Instant::now();
                build(&l_tmp, &counts, tt);
                let t2 = Instant::now();
                walk(tt, b.p, out);
                let t3 = Instant::now();
                black_box(out.as_slice());
                pr.timings.discover_ns += t1.duration_since(t0).as_nanos() as u64;
                pr.timings.table_ns += t2.duration_since(t1).as_nanos() as u64;
                pr.timings.emit_ns += t3.duration_since(t2).as_nanos() as u64;
                if collect_metrics {
                    pr.struct_bytes += b.n * 4;
                    pr.peak_scratch_sum += b.n;
                }
            }
            continue;
        }

        let cs = match arm {
            Arm::V0FlChase => {
                construct_v0_fl_chase(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V1BackTrie => {
                construct_v1_back_trie(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V2BackTrieMlp4 => {
                construct_v2_back_trie_mlp4(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V3LevelBwt => {
                construct_v3_level_bwt(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4aEndpointDirect => {
                construct_v4a_endpoint_direct(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4bEndpointCompact => {
                construct_v4b_endpoint_compact(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4cEndpointStaged => {
                construct_v4c_endpoint_staged(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4dEndpointDirect7 => {
                construct_v4d_endpoint_direct7(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4eBandsRleU8 => {
                construct_v4e_bands_rle_u8(&b.records, b.n, b.p, enforce_guard, scratch, map, None)
            }
            Arm::Wf0WavefrontDirect => wavefront::construct_wf::<false, false, false>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                map,
            ),
            Arm::Wf1WavefrontFused => wavefront::construct_wf::<true, false, false>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                map,
            ),
            Arm::Wf1bFusedBatched => wavefront::construct_wf::<true, false, true>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                map,
            ),
            _ => unreachable!(),
        }
        .expect("construct top3gram");

        pr.timings.add(cs.timings);
        pr.singleton_steps += cs.singleton_steps;
        pr.multi_nodes += cs.multi_nodes;
        pr.pieces += cs.pieces;
        pr.levels += cs.levels;

        if cs.declined {
            pr.declined_blks += 1;
            if fallback_to_open {
                let (a6a_ns, a6b_ns, f, heads, cursors) =
                    core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
                let t_w0 = Instant::now();
                let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
                let t_w1 = Instant::now();
                let t_e0 = Instant::now();
                emit_fwd_4lane_online(
                    &mut core.edges[..f.m as usize],
                    &core.extra,
                    &core.spelling,
                    &core.inline16,
                    &core.lens,
                    b.n,
                    f.mark,
                    bits,
                    lane_bufs,
                    out,
                );
                let t_e1 = Instant::now();
                black_box(out.as_slice());
                pr.timings.discover_ns += a6a_ns;
                pr.timings.table_ns += a6b_ns;
                pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
                pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
                if collect_metrics {
                    let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
                    pr.struct_bytes += sb;
                    pr.dict_bytes += db;
                    pr.peak_scratch_sum += cs
                        .peak_scratch_bytes
                        .max(core.bands.len() * 8 + f.m as usize * 4);
                }
            } else {
                let t0 = Instant::now();
                l_tmp.clear();
                let mut counts = [0u32; 256];
                maximal(&b.records, |c, _pos, w| {
                    counts[usize::from(c)] += w;
                    l_tmp.extend(std::iter::repeat_n(c, w as usize));
                });
                let t1 = Instant::now();
                build(&l_tmp, &counts, tt);
                let t2 = Instant::now();
                walk(tt, b.p, out);
                let t3 = Instant::now();
                black_box(out.as_slice());
                pr.timings.discover_ns += t1.duration_since(t0).as_nanos() as u64;
                pr.timings.table_ns += t2.duration_since(t1).as_nanos() as u64;
                pr.timings.emit_ns += t3.duration_since(t2).as_nanos() as u64;
                if collect_metrics {
                    pr.struct_bytes += b.n * 4;
                    pr.peak_scratch_sum += cs.peak_scratch_bytes.max(b.n);
                }
            }
            continue;
        }

        if matches!(
            arm,
            Arm::V4eBandsRleU8
                | Arm::Wf0WavefrontDirect
                | Arm::Wf1WavefrontFused
                | Arm::Wf1bFusedBatched
        ) {
            let t_e0 = Instant::now();
            consume_rle_u8(&scratch.rle, map, out);
            let t_e1 = Instant::now();
            pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
            black_box(out.as_slice());
            if collect_metrics {
                pr.struct_bytes += scratch.rle.routing_bytes();
                pr.dict_bytes += map.dict_bytes();
                pr.peak_scratch_sum += cs.peak_scratch_bytes;
                pr.visits += scratch.rle.k as u64;
                pr.distinct_words += map.spans.len() as u64;
            }
            continue;
        }

        let t_e0 = Instant::now();
        consume_flat_c32_1lane(map, out);
        let t_e1 = Instant::now();
        pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
        black_box(out.as_slice());

        if collect_metrics {
            pr.struct_bytes += map.struct_bytes();
            pr.dict_bytes += map.dict_bytes();
            pr.peak_scratch_sum += cs.peak_scratch_bytes;
            if !map.extra.is_empty() {
                pr.wide_blks += 1;
            }
            let (vis, dist, u1v, u1b) = map.orbit_metrics();
            pr.visits += vis;
            pr.distinct_words += dist;
            pr.u1_visits += u1v;
            pr.u1_bytes += u1b;
        }
    }
    pr
}

// ---------------------------------------------------------------------------
// Exactness verification suite
// ---------------------------------------------------------------------------

fn verify_block_exact(
    label: &str,
    b: &BlockData,
    scratch: &mut ConstructScratch,
    core: &mut OpenCore,
) {
    let ref_iv = reference_top_3gram_from_column(&b.l_col);
    let mut m0 = FlatSpanMap::default();
    let mut m1 = FlatSpanMap::default();
    let mut m2 = FlatSpanMap::default();
    let mut out = Vec::new();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();

    construct_v0_fl_chase(&b.records, b.n, b.p, false, scratch, &mut m0).expect("v0");
    construct_v1_back_trie(&b.records, b.n, b.p, false, scratch, &mut m1).expect("v1");
    construct_v2_back_trie_mlp4(&b.records, b.n, b.p, false, scratch, &mut m2).expect("v2");
    let mut m3 = FlatSpanMap::default();
    construct_v3_level_bwt(&b.records, b.n, b.p, false, scratch, &mut m3).expect("v3");
    assert_eq!(
        (m3.l3 as usize, m3.r3 as usize),
        ref_iv,
        "{label}: v3 interval mismatch"
    );
    assert_eq!(m3.edges.len(), m0.edges.len(), "{label}: v3 m mismatch");
    assert_eq!(m3.mark, m0.mark, "{label}: v3 mark mismatch");
    assert_eq!(
        m3.spans.len(),
        m2.spans.len(),
        "{label}: v3 word count mismatch"
    );
    assert_eq!(
        m3.spelling.len(),
        m2.spelling.len(),
        "{label}: v3 spelling bytes mismatch"
    );

    let mut m4 = FlatSpanMap::default();
    construct_v4a_endpoint_direct(&b.records, b.n, b.p, false, scratch, &mut m4).expect("v4a");
    assert_eq!(
        (m4.l3 as usize, m4.r3 as usize),
        ref_iv,
        "{label}: v4a interval mismatch"
    );
    assert_eq!(m4.edges.len(), m0.edges.len(), "{label}: v4a m mismatch");
    assert_eq!(m4.mark, m0.mark, "{label}: v4a mark mismatch");

    let mut m4b = FlatSpanMap::default();
    construct_v4b_endpoint_compact(&b.records, b.n, b.p, false, scratch, &mut m4b).expect("v4b");
    assert_eq!(
        (m4b.l3 as usize, m4b.r3 as usize),
        ref_iv,
        "{label}: v4b interval mismatch"
    );
    assert_eq!(m4b.edges.len(), m0.edges.len(), "{label}: v4b m mismatch");
    assert_eq!(m4b.mark, m0.mark, "{label}: v4b mark mismatch");

    let mut m4c = FlatSpanMap::default();
    construct_v4c_endpoint_staged(&b.records, b.n, b.p, false, scratch, &mut m4c).expect("v4c");
    assert_eq!(
        (m4c.l3 as usize, m4c.r3 as usize),
        ref_iv,
        "{label}: v4c interval mismatch"
    );
    assert_eq!(m4c.edges.len(), m0.edges.len(), "{label}: v4c m mismatch");
    assert_eq!(m4c.mark, m0.mark, "{label}: v4c mark mismatch");

    let mut m4d = FlatSpanMap::default();
    construct_v4d_endpoint_direct7(&b.records, b.n, b.p, false, scratch, &mut m4d).expect("v4d");
    assert_eq!(
        (m4d.l3 as usize, m4d.r3 as usize),
        ref_iv,
        "{label}: v4d interval mismatch"
    );
    assert_eq!(m4d.edges.len(), m0.edges.len(), "{label}: v4d m mismatch");
    assert_eq!(m4d.mark, m0.mark, "{label}: v4d mark mismatch");

    assert_eq!(
        (m0.l3 as usize, m0.r3 as usize),
        ref_iv,
        "{label}: v0 interval mismatch"
    );
    assert_eq!(
        (m1.l3 as usize, m1.r3 as usize),
        ref_iv,
        "{label}: v1 interval mismatch"
    );
    assert_eq!(
        (m2.l3 as usize, m2.r3 as usize),
        ref_iv,
        "{label}: v2 interval mismatch"
    );

    assert_eq!(m1.edges.len(), m0.edges.len(), "{label}: v1 m mismatch");
    assert_eq!(m2.edges.len(), m0.edges.len(), "{label}: v2 m mismatch");
    assert_eq!(m1.mark, m0.mark, "{label}: v1 mark mismatch");
    assert_eq!(m2.mark, m0.mark, "{label}: v2 mark mismatch");

    for u in 0..m0.edges.len() {
        let e0 = m0.edge_at(u);
        assert_eq!(m1.edge_at(u), e0, "{label}: v1 edge mismatch at u={u}");
        assert_eq!(m2.edge_at(u), e0, "{label}: v2 edge mismatch at u={u}");
        assert_eq!(m3.edge_at(u), e0, "{label}: v3 edge mismatch at u={u}");
        assert_eq!(m4.edge_at(u), e0, "{label}: v4a edge mismatch at u={u}");
        assert_eq!(m4b.edge_at(u), e0, "{label}: v4b edge mismatch at u={u}");
        assert_eq!(m4c.edge_at(u), e0, "{label}: v4c edge mismatch at u={u}");
        assert_eq!(m4d.edge_at(u), e0, "{label}: v4d edge mismatch at u={u}");
    }

    for (name, m) in [
        ("v0", &m0),
        ("v1", &m1),
        ("v2", &m2),
        ("v3", &m3),
        ("v4a", &m4),
        ("v4b", &m4b),
        ("v4c", &m4c),
        ("v4d", &m4d),
    ] {
        out.clear();
        consume_flat_c32_1lane(m, &mut out);
        assert_eq!(out, b.walked, "{label}: {name} decoded bytes mismatch");
    }

    // Also verify enforce_guard=true on v4b, v4c, and v4d matches v2's decline decision identically
    let mut m_g2 = FlatSpanMap::default();
    let mut m_g4b = FlatSpanMap::default();
    let mut m_g4c = FlatSpanMap::default();
    let mut m_g4d = FlatSpanMap::default();
    let s_g2 =
        construct_v2_back_trie_mlp4(&b.records, b.n, b.p, true, scratch, &mut m_g2).expect("g2");
    let s_g4b = construct_v4b_endpoint_compact(&b.records, b.n, b.p, true, scratch, &mut m_g4b)
        .expect("g4b");
    let s_g4c = construct_v4c_endpoint_staged(&b.records, b.n, b.p, true, scratch, &mut m_g4c)
        .expect("g4c");
    let s_g4d = construct_v4d_endpoint_direct7(&b.records, b.n, b.p, true, scratch, &mut m_g4d)
        .expect("g4d");
    assert_eq!(
        s_g4b.declined, s_g2.declined,
        "{label}: v4b guard decline mismatch"
    );
    assert_eq!(
        s_g4c.declined, s_g2.declined,
        "{label}: v4c guard decline mismatch"
    );
    assert_eq!(
        s_g4d.declined, s_g2.declined,
        "{label}: v4d guard decline mismatch"
    );
    if !s_g4b.declined {
        assert_eq!(
            (m_g4b.l3, m_g4b.r3),
            (m_g2.l3, m_g2.r3),
            "{label}: v4b guarded interval mismatch"
        );
        assert_eq!(
            (m_g4c.l3, m_g4c.r3),
            (m_g2.l3, m_g2.r3),
            "{label}: v4c guarded interval mismatch"
        );
        assert_eq!(
            (m_g4d.l3, m_g4d.r3),
            (m_g2.l3, m_g2.r3),
            "{label}: v4d guarded interval mismatch"
        );
    }

    // Also verify ctrl_open_fwd_4lane on this block
    let (_a, _b, f, heads, cursors) =
        core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, &mut out);
    let (bits, _wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, &out);
    emit_fwd_4lane_online(
        &mut core.edges[..f.m as usize],
        &core.extra,
        &core.spelling,
        &core.inline16,
        &core.lens,
        b.n,
        f.mark,
        bits,
        &mut lane_bufs,
        &mut out,
    );
    assert_eq!(out, b.walked, "{label}: ctrl_open_fwd_4lane mismatch");
}

fn cmd_exact(wikidata_path: Option<&str>) {
    let mut scratch = ConstructScratch::default();
    let mut core = OpenCore::default();

    // 1. Exhaustive n=1..=6 permutations + invalid checks
    let mut map = FlatSpanMap::default();
    assert!(construct_v0_fl_chase(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v1_back_trie(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v2_back_trie_mlp4(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v3_level_bwt(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v3_level_bwt(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v3_level_bwt(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4a_endpoint_direct(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v4a_endpoint_direct(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4a_endpoint_direct(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4b_endpoint_compact(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v4b_endpoint_compact(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4b_endpoint_compact(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4c_endpoint_staged(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v4c_endpoint_staged(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4c_endpoint_staged(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4d_endpoint_direct7(&[], 0, 0, false, &mut scratch, &mut map).is_err());
    assert!(construct_v4d_endpoint_direct7(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    assert!(construct_v4d_endpoint_direct7(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut map
    )
    .is_err());
    println!(
        "invalid_inputs: 3/3 rejected PASS (v0/v1/v2), 3/3 rejected PASS (v3), 3/3 rejected PASS (v4a), 3/3 rejected PASS (v4b), 3/3 rejected PASS (v4c), 3/3 rejected PASS (v4d)"
    );

    fn next_perm(a: &mut [u8]) -> bool {
        let n = a.len();
        if n <= 1 {
            return false;
        }
        let mut i = n - 1;
        while i > 0 && a[i - 1] >= a[i] {
            i -= 1;
        }
        if i == 0 {
            return false;
        }
        let mut j = n - 1;
        while a[j] <= a[i - 1] {
            j -= 1;
        }
        a.swap(i - 1, j);
        a[i..].reverse();
        true
    }
    let mut exh_cases = 0usize;
    for n in 1..=6usize {
        let mut col: Vec<u8> = (0..n as u8).map(|i| b'a' + i).collect();
        loop {
            for p in 0..n as u32 {
                let blk = block_from_column(&col, p);
                verify_block_exact("exhaustive", &blk, &mut scratch, &mut core);
                exh_cases += 1;
            }
            if !next_perm(&mut col) {
                break;
            }
        }
    }
    println!("exhaustive_n1_to_6: {exh_cases}/{exh_cases} PASS (873 perms x all marks x 3 arms)");

    // Exhaustive binary strings n=1..=6 (self-overlapping 3-grams)
    let mut bin_cases = 0usize;
    for n in 1..=6usize {
        for mask in 0..(1u32 << n) {
            let col: Vec<u8> = (0..n)
                .map(|i| if ((mask >> i) & 1) == 0 { b'a' } else { b'b' })
                .collect();
            for p in 0..n as u32 {
                let blk = block_from_column(&col, p);
                verify_block_exact("binary", &blk, &mut scratch, &mut core);
                bin_cases += 1;
            }
        }
    }
    println!("exhaustive_binary_n1_to_6: {bin_cases}/{bin_cases} PASS");

    // 2. Synthetic BWT & multicycle suite
    let synth = make_synthetic_suite();
    for (name, blk) in &synth {
        verify_block_exact(name, blk, &mut scratch, &mut core);
    }
    println!("synthetic_suite: {}/{} PASS", synth.len(), synth.len());

    // 3. Guard corpora (forced exactness + gated admission check)
    let (g_runs, g_text, g_rand) = make_guard_corpora();
    for (gname, gblks) in [
        ("guard_runs", &g_runs),
        ("guard_text", &g_text),
        ("guard_random", &g_rand),
    ] {
        for (i, blk) in gblks.iter().enumerate() {
            verify_block_exact(&format!("{gname}[{i}]"), blk, &mut scratch, &mut core);
        }
        println!("{gname}_exact: {}/{} PASS", gblks.len(), gblks.len());
    }

    // 4. Full Wikidata exactness (233 admitted + 198 forced non-admitted)
    if let Some(path) = wikidata_path {
        let blocks = load_bz2_blocks(path, true, true);
        let mut admitted_cnt = 0usize;
        let mut non_admitted_cnt = 0usize;
        let mut guard_declined_on_admitted = 0usize;
        for (i, blk) in blocks.iter().enumerate() {
            verify_block_exact(&format!("wikidata[{i}]"), blk, &mut scratch, &mut core);
            if blk.admitted {
                admitted_cnt += 1;
                let mut m_tmp = FlatSpanMap::default();
                let st = construct_v1_back_trie(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    &mut scratch,
                    &mut m_tmp,
                )
                .unwrap();
                if st.declined {
                    guard_declined_on_admitted += 1;
                }
            } else {
                non_admitted_cnt += 1;
            }
        }
        println!(
            "wikidata_exact: {}/{} PASS (admitted={}, non_admitted={}, density_guard_declined_on_admitted={})",
            blocks.len(),
            blocks.len(),
            admitted_cnt,
            non_admitted_cnt,
            guard_declined_on_admitted
        );
    }
}

// ---------------------------------------------------------------------------
// Timing harness (interleaved rotating repeats, WARM + EVICT64, raw TSV)
// ---------------------------------------------------------------------------

fn flush_l3(buf: &mut [u8]) {
    let mut sum = 0u64;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(1);
        sum = sum.wrapping_add(u64::from(buf[i]));
    }
    black_box(sum);
}

fn median_min_max(vals: &[f64]) -> (f64, f64, f64) {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let med = if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    };
    (med, s[0], s[n - 1])
}

fn ns_to_ms(ns: u64) -> f64 {
    ns as f64 / 1_000_000.0
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

#[allow(clippy::too_many_arguments)]
fn run_suite(
    suite_name: &str,
    blocks: &[&BlockData],
    arms: &[Arm],
    repeats: usize,
    do_evict64: bool,
    enforce_guard: bool,
    force_open: bool,
    fallback_to_open: bool,
    mut raw_file: Option<&mut File>,
) {
    let mut flush_buf = if do_evict64 {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut scratch = ConstructScratch::default();
    let mut map = FlatSpanMap::default();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut tt = TVector::default();
    let mut out = Vec::new();
    let total_rows: usize = blocks.iter().map(|b| b.n).sum();

    // Warmup 1 pass per arm (not recorded)
    for &arm in arms {
        match arm {
            Arm::CtrlOpen1L => {
                run_open_control(blocks, false, &mut core, &mut lane_bufs, &mut out, false);
            }
            Arm::CtrlOpen4L => {
                run_open_control(blocks, true, &mut core, &mut lane_bufs, &mut out, false);
            }
            Arm::CtrlDenseBwt => {
                run_dense_bwt_control(blocks, &mut tt, &mut out, false);
            }
            _ => {
                run_top3gram_arm(
                    arm,
                    blocks,
                    enforce_guard,
                    force_open,
                    fallback_to_open,
                    &mut scratch,
                    &mut map,
                    &mut core,
                    &mut lane_bufs,
                    &mut tt,
                    &mut out,
                    false,
                );
            }
        }
    }

    let regimes: &[&str] = if do_evict64 {
        &["WARM", "EVICT64"]
    } else {
        &["WARM"]
    };

    for &regime in regimes {
        println!(
            "\n=== {suite_name} [{regime}] blocks={} rows={} repeats={} loadavg={} ===",
            blocks.len(),
            total_rows,
            repeats,
            read_loadavg()
        );
        let mut per_arm: Vec<Vec<PassResult>> = vec![Vec::with_capacity(repeats); arms.len()];

        for rep in 0..repeats {
            for step in 0..arms.len() {
                let ai = (rep + step) % arms.len();
                let arm = arms[ai];
                if regime == "EVICT64" {
                    flush_l3(&mut flush_buf);
                }
                let collect = rep == 0;
                let pr = match arm {
                    Arm::CtrlOpen1L => run_open_control(
                        blocks,
                        false,
                        &mut core,
                        &mut lane_bufs,
                        &mut out,
                        collect,
                    ),
                    Arm::CtrlOpen4L => {
                        run_open_control(blocks, true, &mut core, &mut lane_bufs, &mut out, collect)
                    }
                    Arm::CtrlDenseBwt => run_dense_bwt_control(blocks, &mut tt, &mut out, collect),
                    _ => run_top3gram_arm(
                        arm,
                        blocks,
                        enforce_guard,
                        force_open,
                        fallback_to_open,
                        &mut scratch,
                        &mut map,
                        &mut core,
                        &mut lane_bufs,
                        &mut tt,
                        &mut out,
                        collect,
                    ),
                };
                if let Some(f) = raw_file.as_deref_mut() {
                    let c_ms = ns_to_ms(pr.timings.total_c_ns());
                    let e_ms = ns_to_ms(pr.timings.emit_ns);
                    let ce_ms = c_ms + e_ms;
                    writeln!(
                        f,
                        "{suite_name}\t{regime}\t{rep}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
                        arm.name(),
                        ns_to_ms(pr.timings.discover_ns),
                        ns_to_ms(pr.timings.table_ns),
                        ns_to_ms(pr.timings.prop_ns),
                        ns_to_ms(pr.timings.pad_ns),
                        c_ms,
                        e_ms,
                        ce_ms
                    )
                    .unwrap();
                }
                per_arm[ai].push(pr);
            }
        }

        // Compute control medians for ratio reporting
        let mut ctrl4_ce_med = 0.0f64;
        let mut ctrl4_spread = 0.0f64;
        let mut v0_c_med = 0.0f64;
        for (ai, &arm) in arms.iter().enumerate() {
            let cs: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.total_c_ns()))
                .collect();
            let ces: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.total_c_ns() + r.timings.emit_ns))
                .collect();
            if arm == Arm::CtrlOpen4L {
                let (med, mn, mx) = median_min_max(&ces);
                ctrl4_ce_med = med;
                ctrl4_spread = mx / mn;
            }
            if arm == Arm::V0FlChase {
                let (med, _, _) = median_min_max(&cs);
                v0_c_med = med;
            }
        }

        println!(
            "{:<22} {:>24} {:>10} {:>24} {:>7} {:>7} | {:>6} {:>6} {:>6} {:>5} | {:>7} {:>7} {:>6} {:>6} {:>4}",
            "arm",
            "C_ms [min..max]",
            "E_ms",
            "C+E_ms [min..max]",
            "C/v0",
            "CE/c4",
            "disc",
            "tbl/fl",
            "prop",
            "pad",
            "tot_MB",
            "pk_KiB",
            "U1/n%",
            "vis_M",
            "dec"
        );
        for (ai, &arm) in arms.iter().enumerate() {
            let cs: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.total_c_ns()))
                .collect();
            let es: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.emit_ns))
                .collect();
            let ces: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.total_c_ns() + r.timings.emit_ns))
                .collect();
            let discs: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.discover_ns))
                .collect();
            let tbls: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.table_ns))
                .collect();
            let props: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.prop_ns))
                .collect();
            let pads: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.timings.pad_ns))
                .collect();

            let (c_med, c_mn, c_mx) = median_min_max(&cs);
            let (e_med, _, _) = median_min_max(&es);
            let (ce_med, ce_mn, ce_mx) = median_min_max(&ces);
            let (d_med, _, _) = median_min_max(&discs);
            let (t_med, _, _) = median_min_max(&tbls);
            let (p_med, _, _) = median_min_max(&props);
            let (pad_med, _, _) = median_min_max(&pads);

            let m = &per_arm[ai][0];
            let tot_mb = (m.struct_bytes + m.dict_bytes) as f64 / 1_000_000.0;
            let pk_kib = (m.peak_scratch_sum as f64 / blocks.len() as f64) / 1024.0;
            let u1_pct = if total_rows > 0 {
                (m.u1_bytes as f64 * 100.0) / total_rows as f64
            } else {
                0.0
            };
            let vis_m = m.visits as f64 / 1_000_000.0;
            let c_ratio = if v0_c_med > 0.0 {
                c_med / v0_c_med
            } else {
                0.0
            };
            let ce_ratio = if ctrl4_ce_med > 0.0 {
                ce_med / ctrl4_ce_med
            } else {
                0.0
            };
            println!(
                "{:<22} {:>7.2} [{:>6.2}..{:>6.2}] {:>10.2} {:>7.2} [{:>6.2}..{:>6.2}] {:>7.4} {:>7.4} | {:>6.2} {:>6.2} {:>6.2} {:>5.2} | {:>7.2} {:>7.1} {:>6.2} {:>6.3} {:>4}",
                arm.name(),
                c_med,
                c_mn,
                c_mx,
                e_med,
                ce_med,
                ce_mn,
                ce_mx,
                c_ratio,
                ce_ratio,
                d_med,
                t_med,
                p_med,
                pad_med,
                tot_mb,
                pk_kib,
                u1_pct,
                vis_m,
                m.declined_blks
            );
        }
        for (ai, &arm) in arms.iter().enumerate() {
            let m = &per_arm[ai][0];
            if matches!(arm, Arm::V0FlChase | Arm::V1BackTrie | Arm::V2BackTrieMlp4) {
                println!(
                    "  meta {:<18}: struct_B={} dict_B={} total_B={} distinct_V={} u1_vis={} u1_B={} wide={} sing_steps={} multi_nodes={}",
                    arm.name(),
                    m.struct_bytes,
                    m.dict_bytes,
                    m.struct_bytes + m.dict_bytes,
                    m.distinct_words,
                    m.u1_visits,
                    m.u1_bytes,
                    m.wide_blks,
                    m.singleton_steps,
                    m.multi_nodes
                );
            }
            if matches!(arm, Arm::V3LevelBwt) {
                println!(
                    "  meta {:<18}: struct_B={} dict_B={} total_B={} distinct_V={} u1_vis={} u1_B={} wide={} width1_pieces={} nodes={} pieces={} levels={}",
                    arm.name(),
                    m.struct_bytes,
                    m.dict_bytes,
                    m.struct_bytes + m.dict_bytes,
                    m.distinct_words,
                    m.u1_visits,
                    m.u1_bytes,
                    m.wide_blks,
                    m.singleton_steps,
                    m.multi_nodes,
                    m.pieces,
                    m.levels
                );
            }
            if matches!(
                arm,
                Arm::V4aEndpointDirect
                    | Arm::V4bEndpointCompact
                    | Arm::V4cEndpointStaged
                    | Arm::V4dEndpointDirect7
                    | Arm::V4eBandsRleU8
            ) {
                println!(
                    "  meta {:<18}: struct_B={} dict_B={} total_B={} distinct_V={} u1_vis={} u1_B={} wide={} steps={} rules={} surviving_bands={} spirals={}",
                    arm.name(),
                    m.struct_bytes,
                    m.dict_bytes,
                    m.struct_bytes + m.dict_bytes,
                    m.distinct_words,
                    m.u1_visits,
                    m.u1_bytes,
                    m.wide_blks,
                    m.singleton_steps,
                    m.multi_nodes,
                    m.pieces,
                    m.levels
                );
            }
        }
        if ctrl4_spread > 0.0 {
            let valid = if ctrl4_spread <= 1.25 {
                "VALID"
            } else {
                "VOID"
            };
            println!(
                "  control_validity: ctrl_open_fwd_4lane C+E spread max/min = {:.4} -> {valid} (gate <= 1.25)",
                ctrl4_spread
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:\n  exact [WIKIDATA.bz2]\n  bench|bench3|bench4|bench4b|bench4c|bench4d WIKIDATA.bz2 [--repeats N] [--split heldout|train] [--raw-tsv PATH]\n  guards|guards3|guards4|guards4b|guards4c|guards4d [--repeats N] [--raw-tsv PATH]\n  census4|census4b WIKIDATA.bz2 [--split train|heldout]");
        std::process::exit(2);
    }

    match args[1].as_str() {
        "census" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let tsv = args.get(3).expect("missing out TSV path");
            cmd_census(path, tsv);
        }
        "phasewf" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let reps = args.get(3).map_or(3, |s| s.parse().expect("repeats"));
            cmd_phasewf(path, reps);
        }
        "factoredwf" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let tsv = args.get(3).expect("missing out TSV path");
            cmd_factoredwf(path, tsv);
        }
        "irwf" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            cmd_irwf(path);
        }
        "exactwf" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            cmd_exactwf(path);
        }
        "censuswf" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let tsv = args.get(3).expect("missing out TSV path");
            cmd_censuswf(path, tsv);
        }
        "exact4e" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            cmd_exact4e(path);
        }
        "exact" => {
            let path = args.get(2).map(|s| s.as_str());
            cmd_exact(path);
        }
        "bench" | "bench3" | "bench4" | "bench4b" | "bench4c" | "bench4d" | "bench4e"
        | "benchwf" => {
            let cmd = args[1].as_str();
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let mut repeats = 7usize;
            let mut split = "heldout".to_string();
            let mut raw_tsv: Option<String> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().expect("repeats");
                        i += 2;
                    }
                    "--split" => {
                        split = args[i + 1].clone();
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            let blocks = load_bz2_blocks(path, false, false);
            let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
            let slice: &[&BlockData] = if split == "train" {
                &admitted[..TRAIN_SPLIT_BLOCKS]
            } else {
                &admitted[TRAIN_SPLIT_BLOCKS..]
            };
            let mut raw_file = raw_tsv.map(|p| {
                let mut f = File::create(p).expect("create raw tsv");
                writeln!(
                    f,
                    "suite\tregime\trepeat\tarm\tdiscover_ms\ttable_ms\tprop_ms\tpad_ms\tC_ms\tE_ms\tCE_ms"
                )
                .unwrap();
                f
            });
            let arms: Vec<Arm> = match cmd {
                "bench3" => vec![Arm::CtrlOpen4L, Arm::V2BackTrieMlp4, Arm::V3LevelBwt],
                "bench4" => vec![Arm::CtrlOpen4L, Arm::V2BackTrieMlp4, Arm::V4aEndpointDirect],
                "bench4b" => vec![
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                ],
                "bench4c" => vec![
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                    Arm::V4cEndpointStaged,
                ],
                "bench4d" => vec![
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                    Arm::V4dEndpointDirect7,
                ],
                "bench4e" => vec![Arm::CtrlOpen4L, Arm::V4dEndpointDirect7, Arm::V4eBandsRleU8],
                "benchwf" => vec![
                    Arm::CtrlOpen4L,
                    Arm::V4dEndpointDirect7,
                    Arm::V4eBandsRleU8,
                    Arm::Wf0WavefrontDirect,
                    Arm::Wf1WavefrontFused,
                    Arm::Wf1bFusedBatched,
                ],
                _ => vec![
                    Arm::CtrlOpen1L,
                    Arm::CtrlOpen4L,
                    Arm::V0FlChase,
                    Arm::V1BackTrie,
                    Arm::V2BackTrieMlp4,
                ],
            };
            run_suite(
                &format!("wikidata_{split}"),
                slice,
                &arms,
                repeats,
                true,
                true,
                false,
                true,
                raw_file.as_mut(),
            );
        }
        "guards" | "guards3" | "guards4" | "guards4b" | "guards4c" | "guards4d" | "guards4e" => {
            let cmd = args[1].as_str();
            let mut repeats = 5usize;
            let mut raw_tsv: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().expect("repeats");
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            let mut raw_file = raw_tsv.map(|p| {
                let mut f = File::create(p).expect("create raw tsv");
                writeln!(
                    f,
                    "suite\tregime\trepeat\tarm\tdiscover_ms\ttable_ms\tprop_ms\tpad_ms\tC_ms\tE_ms\tCE_ms"
                )
                .unwrap();
                f
            });
            let (g_runs, g_text, g_rand) = make_guard_corpora();
            let runs_ref: Vec<&BlockData> = g_runs.iter().collect();
            let text_ref: Vec<&BlockData> = g_text.iter().collect();
            let rand_ref: Vec<&BlockData> = g_rand.iter().collect();

            let arms: Vec<Arm> = match cmd {
                "guards3" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V3LevelBwt,
                ],
                "guards4" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4aEndpointDirect,
                ],
                "guards4b" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                ],
                "guards4c" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                    Arm::V4cEndpointStaged,
                ],
                "guards4d" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V2BackTrieMlp4,
                    Arm::V4bEndpointCompact,
                    Arm::V4dEndpointDirect7,
                ],
                "guards4e" => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V4dEndpointDirect7,
                    Arm::V4eBandsRleU8,
                ],
                _ => vec![
                    Arm::CtrlDenseBwt,
                    Arm::CtrlOpen4L,
                    Arm::V0FlChase,
                    Arm::V1BackTrie,
                    Arm::V2BackTrieMlp4,
                ],
            };
            run_suite(
                "guard_runs",
                &runs_ref,
                &arms,
                repeats,
                false,
                true,
                false,
                true,
                raw_file.as_mut(),
            );
            run_suite(
                "guard_text",
                &text_ref,
                &arms,
                repeats,
                false,
                true,
                false,
                true,
                raw_file.as_mut(),
            );
            run_suite(
                "guard_random",
                &rand_ref,
                &arms,
                repeats,
                false,
                true,
                true,
                true,
                raw_file.as_mut(),
            );
        }
        "census4" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let split = args.get(3).map_or("train", |s| s.as_str());
            let blocks = load_bz2_blocks(path, false, false);
            let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
            let slice: &[&BlockData] = if split == "heldout" {
                &admitted[TRAIN_SPLIT_BLOCKS..]
            } else {
                &admitted[..TRAIN_SPLIT_BLOCKS]
            };
            let mut scratch = ConstructScratch::default();
            let mut map = FlatSpanMap::default();
            let mut sum_n = 0u64;
            let mut sum_m = 0u64;
            let mut sum_init = 0u64;
            let mut sum_steps = 0u64;
            let mut sum_spirals = 0u64;
            let mut sum_sp_saved = 0u64;
            let mut sum_sc = 0u64;
            let mut sum_rules = 0u64;
            let mut sum_surv = 0u64;
            let mut max_arena_words = 0usize;
            let mut max_cap_bytes = 0usize;
            let mut sum_len_scratch = 0usize;
            let mut sum_dict_b = 0usize;
            let mut sum_struct_b = 0usize;
            let mut sum_spans = 0usize;
            let mut wide_links_blks = 0usize;
            let mut sum_disc_ns = 0u64;
            let mut sum_tbl_ns = 0u64;
            let mut sum_elim_ns = 0u64;
            let mut sum_mat_ns = 0u64;
            for b in slice {
                let cs = construct_v4a_endpoint_direct(
                    &b.records,
                    b.n,
                    b.p,
                    true,
                    &mut scratch,
                    &mut map,
                )
                .expect("v4a");
                assert!(!cs.declined);
                let d = scratch.ep.last_detail;
                sum_n += b.n as u64;
                sum_m += map.edges.len() as u64;
                sum_init += d.initial_nodes;
                sum_steps += d.steps;
                sum_spirals += d.spirals;
                sum_sp_saved += d.spiral_steps_saved;
                sum_sc += d.self_cycles;
                sum_rules += d.rules;
                sum_surv += d.surviving_nodes;
                max_arena_words = max_arena_words.max(d.arena_peak_words);
                max_cap_bytes = max_cap_bytes.max(d.peak_scratch_cap_bytes);
                sum_len_scratch += cs.peak_scratch_bytes;
                sum_dict_b += map.dict_bytes();
                sum_struct_b += map.struct_bytes();
                sum_spans += map.spans.len();
                sum_disc_ns += cs.timings.discover_ns;
                sum_tbl_ns += cs.timings.table_ns;
                sum_elim_ns += d.elim_ns;
                sum_mat_ns += d.mat_ns;
                if d.initial_nodes + 1 >= (1 << 16) {
                    wide_links_blks += 1;
                }
            }
            let nb = slice.len() as f64;
            let elim_rows = sum_n - sum_m;
            println!(
                "=== v4a_endpoint_direct structural census ({split}, {} blocks) ===",
                slice.len()
            );
            println!("total_rows={sum_n} anchors={sum_m} elim_rows={elim_rows}");
            println!(
                "initial_nodes={sum_init} ({:.1}/blk) wide_links_blks={wide_links_blks}",
                sum_init as f64 / nb
            );
            println!(
                "steps={sum_steps} ({:.1}/blk) avg_rows_per_step={:.3}",
                sum_steps as f64 / nb,
                elim_rows as f64 / sum_steps as f64
            );
            println!(
                "spirals={sum_spirals} spiral_steps_saved={sum_sp_saved} self_cycles={sum_sc}"
            );
            println!(
                "rules={sum_rules} ({:.1}/blk) surviving_bands={sum_surv} ({:.1}/blk)",
                sum_rules as f64 / nb,
                sum_surv as f64 / nb
            );
            println!("max_arena_words={max_arena_words} ({:.1} KiB) avg_len_scratch={:.1} KiB max_cap_scratch={:.1} KiB",
                max_arena_words as f64 * 4.0 / 1024.0,
                sum_len_scratch as f64 / nb / 1024.0,
                max_cap_bytes as f64 / 1024.0);
            println!(
                "rep: struct_B={sum_struct_b} dict_B={sum_dict_b} total_B={} spans={sum_spans}",
                sum_struct_b + sum_dict_b
            );
            println!(
                "phases_ms: disc={:.2} tbl={:.2} elim={:.2} mat={:.2} total_C={:.2}",
                sum_disc_ns as f64 / 1e6,
                sum_tbl_ns as f64 / 1e6,
                sum_elim_ns as f64 / 1e6,
                sum_mat_ns as f64 / 1e6,
                (sum_disc_ns + sum_tbl_ns + sum_elim_ns + sum_mat_ns) as f64 / 1e6
            );
        }
        "census4b" | "census4d" => {
            let is_d = args[1] == "census4d";
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let split = args.get(3).map_or("train", |s| s.as_str());
            let blocks = load_bz2_blocks(path, false, false);
            let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
            let slice: &[&BlockData] = if split == "heldout" {
                &admitted[TRAIN_SPLIT_BLOCKS..]
            } else {
                &admitted[..TRAIN_SPLIT_BLOCKS]
            };
            let mut scratch = ConstructScratch::default();
            let mut map = FlatSpanMap::default();
            let mut sum_n = 0u64;
            let mut sum_m = 0u64;
            let mut sum_init = 0u64;
            let mut sum_steps = 0u64;
            let mut sum_spirals = 0u64;
            let mut sum_rules = 0u64;
            let mut sum_surv = 0u64;
            let mut max_cap_bytes = 0usize;
            let mut max_len_bytes = 0usize;
            let mut sum_len_scratch = 0usize;
            let mut sum_dict_b = 0usize;
            let mut sum_struct_b = 0usize;
            let mut sum_spans = 0usize;
            let mut sum_disc_ns = 0u64;
            let mut sum_tbl_ns = 0u64;
            let mut sum_elim_ns = 0u64;
            let mut sum_mat_ns = 0u64;
            for b in slice {
                let cs = if is_d {
                    construct_v4d_endpoint_direct7(
                        &b.records,
                        b.n,
                        b.p,
                        true,
                        &mut scratch,
                        &mut map,
                    )
                    .expect("v4d")
                } else {
                    construct_v4b_endpoint_compact(
                        &b.records,
                        b.n,
                        b.p,
                        true,
                        &mut scratch,
                        &mut map,
                    )
                    .expect("v4b")
                };
                assert!(!cs.declined);
                let d = scratch.v4b.last_detail;
                sum_n += b.n as u64;
                sum_m += map.edges.len() as u64;
                sum_init += d.initial_nodes;
                sum_steps += d.steps;
                sum_spirals += d.spirals;
                sum_rules += d.rules;
                sum_surv += d.surviving_nodes;
                max_cap_bytes = max_cap_bytes.max(d.peak_scratch_cap_bytes);
                max_len_bytes = max_len_bytes.max(cs.peak_scratch_bytes);
                sum_len_scratch += cs.peak_scratch_bytes;
                sum_dict_b += map.dict_bytes();
                sum_struct_b += map.struct_bytes();
                sum_spans += map.spans.len();
                sum_disc_ns += cs.timings.discover_ns;
                sum_tbl_ns += cs.timings.table_ns;
                sum_elim_ns += d.elim_ns;
                sum_mat_ns += d.mat_ns;
            }
            let nb = slice.len() as f64;
            let elim_rows = sum_n - sum_m;
            let label = if is_d {
                "v4d_endpoint_direct7"
            } else {
                "v4b_endpoint_compact"
            };
            println!(
                "=== {label} structural census ({split}, {} blocks) ===",
                slice.len()
            );
            println!("total_rows={sum_n} anchors={sum_m} elim_rows={elim_rows}");
            println!("initial_nodes={sum_init} ({:.1}/blk)", sum_init as f64 / nb);
            println!(
                "steps={sum_steps} ({:.1}/blk) avg_rows_per_step={:.3} spirals={sum_spirals}",
                sum_steps as f64 / nb,
                elim_rows as f64 / sum_steps as f64
            );
            println!(
                "rules={sum_rules} ({:.1}/blk, {:.1}% of steps) surviving_bands={sum_surv}",
                sum_rules as f64 / nb,
                sum_rules as f64 * 100.0 / sum_steps as f64
            );
            println!(
                "avg_len_scratch={:.1} KiB max_len_scratch={:.1} KiB max_cap_scratch={:.1} KiB",
                sum_len_scratch as f64 / nb / 1024.0,
                max_len_bytes as f64 / 1024.0,
                max_cap_bytes as f64 / 1024.0
            );
            println!(
                "rep: struct_B={sum_struct_b} dict_B={sum_dict_b} total_B={} spans={sum_spans}",
                sum_struct_b + sum_dict_b
            );
            println!(
                "phases_ms: disc={:.2} tbl={:.2} elim={:.2} mat={:.2} total_C={:.2}",
                sum_disc_ns as f64 / 1e6,
                sum_tbl_ns as f64 / 1e6,
                sum_elim_ns as f64 / 1e6,
                sum_mat_ns as f64 / 1e6,
                (sum_disc_ns + sum_tbl_ns + sum_elim_ns + sum_mat_ns) as f64 / 1e6
            );
        }
        "diag_orders" => {
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let k: usize = args.get(3).map_or(20, |s| s.parse().expect("k"));
            let blocks = load_bz2_blocks(path, false, false);
            let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
            let slice = &admitted[..k.min(TRAIN_SPLIT_BLOCKS)];
            let mut scratch = ConstructScratch::default();
            let mut tot = [(0u64, 0u64, 0u64, 0u64, 0u64, 0u64); 4];
            for b in slice {
                let r = endpoint_ind::diagnose_block_orders(&b.records, b.n, b.p, &mut scratch);
                for m in 0..4 {
                    tot[m].0 += r[m].0;
                    tot[m].1 += r[m].1;
                    tot[m].2 += r[m].2;
                    tot[m].3 += r[m].3;
                    tot[m].4 += r[m].4;
                    tot[m].5 += r[m].5;
                }
            }
            let names = ["asc", "rot", "bkt_wide_tail", "bkt_thin_tail"];
            println!(
                "=== conjugation order diagnostic (first {} train blocks) ===",
                slice.len()
            );
            for m in 0..4 {
                let (st, w1, l3, l7, l15, lbig) = tot[m];
                let s = st as f64;
                println!(
                    "{:<15} steps={:>9} w1={:>5.1}% | len<=3:{:>5.1}% 4..7:{:>5.1}% 8..15:{:>5.1}% >15:{:>5.1}%",
                    names[m],
                    st,
                    w1 as f64 * 100.0 / s,
                    l3 as f64 * 100.0 / s,
                    l7 as f64 * 100.0 / s,
                    l15 as f64 * 100.0 / s,
                    lbig as f64 * 100.0 / s
                );
            }
        }
        "profile" => {
            // Untimed diagnostic for instruction-count profilers: construct only.
            let path = args.get(2).expect("missing WIKIDATA.bz2 path");
            let arm = args.get(3).expect("missing arm").as_str();
            let k: usize = args.get(4).map_or(117, |v| v.parse().expect("block count"));
            let blocks = load_bz2_blocks(path, false, false);
            let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
            let mut scratch = ConstructScratch::default();
            let mut map = FlatSpanMap::default();
            let mut words = 0usize;
            for b in &admitted[..k.min(TRAIN_SPLIT_BLOCKS)] {
                let cs = match arm {
                    "v2" => construct_v2_back_trie_mlp4(
                        &b.records,
                        b.n,
                        b.p,
                        true,
                        &mut scratch,
                        &mut map,
                    ),
                    "v3" => {
                        construct_v3_level_bwt(&b.records, b.n, b.p, true, &mut scratch, &mut map)
                    }
                    "v4a" => construct_v4a_endpoint_direct(
                        &b.records,
                        b.n,
                        b.p,
                        true,
                        &mut scratch,
                        &mut map,
                    ),
                    other => panic!("unknown arm {other}"),
                }
                .expect("construct");
                black_box(&cs);
                words += map.spans.len();
            }
            println!("profile arm={arm} blocks={k} words={words}");
        }
        other => panic!("unknown subcommand: {other}"),
    }
}

fn census_header() -> &'static str {
    "set\tblock\tcase\tn\tm\tk\tbands_v4d\tbands_A_max\tr_D\td_orig\td_split\td_merge\td_nonmax\tresidue\tsplit_band_w\tsplit_word_unique\tv4e_bands\tcanonical_equal\tdecode_exact"
}

fn census_line(set: &str, name: &str, n: usize, r: &census::CensusRow) -> String {
    format!(
        "{set}\t{name}\t{}\t{n}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        if r.declined { "declined" } else { r.case },
        r.m,
        r.k,
        r.bands_v4d,
        r.bands_a_max,
        r.r_d,
        r.d_orig,
        r.d_split,
        r.d_merge,
        r.d_nonmax,
        r.residue,
        r.split_band_width,
        r.split_word_unique,
        r.v4e_bands,
        r.canonical_equal,
        r.decode_exact
    )
}

/// Stage 0 (registration.md): per-block band/run alignment on the 15 synthetic fixtures and the
/// 116 held-out blocks. Structural only; no timing.
fn cmd_census(path: &str, tsv: &str) {
    let mut f = File::create(tsv).expect("create census tsv");
    writeln!(f, "{}", census_header()).unwrap();
    let mut scratch = ConstructScratch::default();
    let mut v4e_map = FlatSpanMap::default();
    let mut v0_map = FlatSpanMap::default();
    let mut raw = Vec::new();
    let mut out = Vec::new();
    for (name, l, p) in census::synthetic15() {
        let b = block_from_column(&l, p as u32);
        let r = census::census_block(
            &b.records,
            b.n,
            b.p,
            &b.walked,
            &mut scratch,
            &mut v4e_map,
            &mut v0_map,
            &mut raw,
            &mut out,
        );
        writeln!(f, "{}", census_line("synthetic", &name, b.n, &r)).unwrap();
        assert!(r.declined || r.decode_exact, "{name}: decode mismatch");
    }
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233);
    let held = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(held.len(), 116);
    assert_eq!(held.iter().map(|b| b.n).sum::<usize>(), 104_398_845);
    let mut tot = [0i64; 9];
    for (i, b) in held.iter().enumerate() {
        let r = census::census_block(
            &b.records,
            b.n,
            b.p,
            &b.walked,
            &mut scratch,
            &mut v4e_map,
            &mut v0_map,
            &mut raw,
            &mut out,
        );
        writeln!(f, "{}", census_line("heldout", &format!("{i}"), b.n, &r)).unwrap();
        assert!(
            !r.declined && r.decode_exact,
            "heldout {i}: decode mismatch"
        );
        for (t, v) in tot.iter_mut().zip([
            r.k as i64,
            r.bands_v4d as i64,
            r.bands_a_max as i64,
            r.r_d as i64,
            r.d_orig,
            r.d_split,
            r.d_merge,
            r.d_nonmax,
            r.residue,
        ]) {
            *t += v;
        }
    }
    println!(
        "heldout totals: k={} bands_v4d={} bands_A_max={} r_D={} d_orig={} d_split={} d_merge={} d_nonmax={} residue={}",
        tot[0], tot[1], tot[2], tot[3], tot[4], tot[5], tot[6], tot[7], tot[8]
    );
}

/// Stage 1 exactness for `v4e_bands_rle_u8` against `v4d_endpoint_direct7` and `walk`: the 15
/// routing fixtures, this crate's synthetic suite, the three guard corpora (guarded: identical
/// decline decisions) and all 233 primary Wikidata blocks.
fn cmd_exact4e(path: &str) {
    let mut scratch = ConstructScratch::default();
    let mut m4d = FlatSpanMap::default();
    let mut m4e = FlatSpanMap::default();
    let mut out = Vec::new();
    let mut check = |label: &str, b: &BlockData, guard: bool, counts: &mut [usize; 3]| {
        let d = construct_v4d_endpoint_direct7(&b.records, b.n, b.p, guard, &mut scratch, &mut m4d)
            .expect("v4d");
        let e =
            construct_v4e_bands_rle_u8(&b.records, b.n, b.p, guard, &mut scratch, &mut m4e, None)
                .expect("v4e");
        assert_eq!(d.declined, e.declined, "{label}: decline decision differs");
        assert_eq!(d.pieces, e.pieces, "{label}: surviving bands differ");
        if e.declined {
            counts[1] += 1;
            return;
        }
        consume_rle_u8(&scratch.rle, &m4e, &mut out);
        assert_eq!(out, b.walked, "{label}: v4e decode mismatch");
        assert_eq!(m4e.spans, m4d.spans, "{label}: dictionary spans differ");
        assert_eq!(
            m4e.spelling, m4d.spelling,
            "{label}: dictionary spelling differs"
        );
        consume_flat_c32_1lane(&m4d, &mut out);
        assert_eq!(out, b.walked, "{label}: v4d decode mismatch");
        counts[0] += 1;
        counts[2] += scratch.rle.bands;
    };
    let mut c = [0usize; 3];
    for (name, l, p) in census::synthetic15() {
        check(&name, &block_from_column(&l, p as u32), false, &mut c);
    }
    println!("routing synthetic15: exact={} declined={}", c[0], c[1]);
    let mut c = [0usize; 3];
    for (name, b) in make_synthetic_suite() {
        check(name, &b, false, &mut c);
    }
    println!("crate synthetic suite: exact={} declined={}", c[0], c[1]);
    let (g_runs, g_text, g_rand) = make_guard_corpora();
    for (label, set) in [
        ("guard_runs", &g_runs),
        ("guard_text", &g_text),
        ("guard_random", &g_rand),
    ] {
        let mut c = [0usize; 3];
        for (i, b) in set.iter().enumerate() {
            check(&format!("{label}[{i}]"), b, true, &mut c);
        }
        println!("{label} (guarded): exact={} declined={}", c[0], c[1]);
    }
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233);
    let mut c = [0usize; 3];
    for (i, b) in admitted.iter().enumerate() {
        check(&format!("wikidata[{i}]"), b, false, &mut c);
    }
    let mut h = [0usize; 3];
    for (i, b) in admitted[TRAIN_SPLIT_BLOCKS..].iter().enumerate() {
        check(&format!("heldout[{i}]"), b, false, &mut h);
    }
    println!(
        "wikidata primary: exact={} declined={}; held-out: exact={} declined={} v4e_bands={}",
        c[0], c[1], h[0], h[1], h[2]
    );
}

fn span_bytes(dict: &FlatSpanMap, sp: u64) -> &[u8] {
    let s = sp as u32 as usize;
    &dict.spelling[s..s + (sp >> 32) as usize]
}

/// Registration exactness for `wf0`/`wf1`: decline decisions equal `v4d`'s, decode byte-identical
/// to `walk`, and the run-coded column equal to `v4e`'s (off_run, block bases, deltas, words by
/// bytes; the `r_split` band's code is unread and skipped) with equal primary-row rule bytes.
fn cmd_exactwf(path: &str) {
    use rle::{PrimaryRule, RleU8Map};
    let mut scratch = ConstructScratch::default();
    let mut m4d = FlatSpanMap::default();
    let mut m4e = FlatSpanMap::default();
    let mut mwf = FlatSpanMap::default();
    let mut out = Vec::new();
    let mut check = |label: &str, b: &BlockData, guard: bool, counts: &mut [usize; 3]| {
        let d = construct_v4d_endpoint_direct7(&b.records, b.n, b.p, guard, &mut scratch, &mut m4d)
            .expect("v4d");
        let e =
            construct_v4e_bands_rle_u8(&b.records, b.n, b.p, guard, &mut scratch, &mut m4e, None)
                .expect("v4e");
        assert_eq!(d.declined, e.declined, "{label}: v4e decline differs");
        let rle_e: RleU8Map = scratch.rle.clone();
        for variant in 0..3 {
            let (rec, n, p) = (&b.records, b.n, b.p);
            let w = match variant {
                0 => wavefront::construct_wf::<false, false, false>(
                    rec,
                    n,
                    p,
                    guard,
                    &mut scratch,
                    &mut mwf,
                ),
                1 => wavefront::construct_wf::<true, false, false>(
                    rec,
                    n,
                    p,
                    guard,
                    &mut scratch,
                    &mut mwf,
                ),
                _ => wavefront::construct_wf::<true, false, true>(
                    rec,
                    n,
                    p,
                    guard,
                    &mut scratch,
                    &mut mwf,
                ),
            }
            .expect("wf");
            let tag = ["wf0", "wf1", "wf1b"][variant];
            assert_eq!(d.declined, w.declined, "{label}: {tag} decline differs");
            if w.declined {
                if variant == 1 {
                    counts[1] += 1;
                }
                continue;
            }
            let rw = &scratch.rle;
            consume_rle_u8(rw, &mwf, &mut out);
            assert_eq!(out, b.walked, "{label}: {tag} decode mismatch");
            assert_eq!(rw.k, rle_e.k, "{label}: {tag} k");
            assert_eq!(rw.off_run, rle_e.off_run, "{label}: {tag} off_run");
            assert_eq!(rw.table.len(), rle_e.table.len(), "{label}: {tag} bands");
            let nblocks = rw.k.div_ceil(256).max(1);
            assert_eq!(
                rw.table[..nblocks],
                rle_e.table[..nblocks],
                "{label}: {tag} bases"
            );
            let skip_band = match (rw.rule, rle_e.rule) {
                (PrimaryRule::Inside { mark_r: a }, PrimaryRule::Inside { mark_r: b2 }) => {
                    assert_eq!(a, b2, "{label}: {tag} mark");
                    usize::MAX
                }
                (
                    PrimaryRule::OutsideMeeting {
                        r_split,
                        r_dest,
                        s1_span,
                        s2_span,
                    },
                    PrimaryRule::OutsideMeeting {
                        r_split: rs2,
                        r_dest: rd2,
                        s1_span: e1,
                        s2_span: e2,
                    },
                ) => {
                    assert_eq!((r_split, r_dest), (rs2, rd2), "{label}: {tag} split");
                    assert_eq!(
                        span_bytes(&mwf, s1_span),
                        span_bytes(&m4e, e1),
                        "{label}: s1"
                    );
                    assert_eq!(
                        span_bytes(&mwf, s2_span),
                        span_bytes(&m4e, e2),
                        "{label}: s2"
                    );
                    let r = r_split as usize;
                    rw.table[r >> 8] as usize + usize::from(rw.off_run[r])
                }
                (
                    PrimaryRule::OutsideDisjoint { self_span },
                    PrimaryRule::OutsideDisjoint { self_span: e1 },
                ) => {
                    assert_eq!(
                        span_bytes(&mwf, self_span),
                        span_bytes(&m4e, e1),
                        "{label}: self"
                    );
                    usize::MAX
                }
                _ => panic!("{label}: {tag} primary-row rule kind differs"),
            };
            for g in nblocks..rw.table.len() {
                let (a, b2) = (rw.table[g], rle_e.table[g]);
                assert_eq!(a & 0xFFFF, b2 & 0xFFFF, "{label}: {tag} delta at band {g}");
                if g == skip_band {
                    continue;
                }
                let wa = span_bytes(&mwf, mwf.spans[(a >> 16) as usize]);
                let wb = span_bytes(&m4e, m4e.spans[(b2 >> 16) as usize]);
                assert_eq!(wa, wb, "{label}: {tag} word at band {g}");
            }
            if variant == 1 {
                counts[0] += 1;
                counts[2] += rw.bands;
            }
        }
    };
    let mut c = [0usize; 3];
    for (name, l, p) in census::synthetic15() {
        check(&name, &block_from_column(&l, p as u32), false, &mut c);
    }
    println!("routing synthetic15: exact={} declined={}", c[0], c[1]);
    let mut c = [0usize; 3];
    for (name, b) in make_synthetic_suite() {
        check(name, &b, false, &mut c);
    }
    println!("crate synthetic suite: exact={} declined={}", c[0], c[1]);
    let (g_runs, g_text, g_rand) = make_guard_corpora();
    for (label, set) in [
        ("guard_runs", &g_runs),
        ("guard_text", &g_text),
        ("guard_random", &g_rand),
    ] {
        let mut c = [0usize; 3];
        for (i, b) in set.iter().enumerate() {
            check(&format!("{label}[{i}]"), b, true, &mut c);
        }
        println!("{label} (guarded): exact={} declined={}", c[0], c[1]);
    }
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233);
    let mut c = [0usize; 3];
    for (i, b) in admitted.iter().enumerate() {
        check(&format!("wikidata[{i}]"), b, false, &mut c);
    }
    println!(
        "wikidata primary (wf0, wf1, wf1b vs walk and v4e): exact={} declined={} bands={}",
        c[0], c[1], c[2]
    );
}

/// Exact operation counts per held-out block for `wf0` and `wf1` (CENSUS builds), as TSV.
fn cmd_censuswf(path: &str, tsv: &str) {
    let mut scratch = ConstructScratch::default();
    let mut m = FlatSpanMap::default();
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    let mut f = File::create(tsv).expect("create census tsv");
    writeln!(
        f,
        "block\tn\tr\tk\tseeds\thit_step0\tmoves\tdied\thits\tlevels\tb_wave\tactivations\tr_D\tspell_wf0\tspell_wf1\tcopied_wf1\tstraddles\tsigma_D\tpieces"
    )
    .unwrap();
    let mut tot = [0u64; 16];
    for (i, b) in admitted[TRAIN_SPLIT_BLOCKS..].iter().enumerate() {
        wavefront::construct_wf::<false, true, false>(
            &b.records,
            b.n,
            b.p,
            false,
            &mut scratch,
            &mut m,
        )
        .expect("wf0");
        let d0 = scratch.wf.last;
        wavefront::construct_wf::<true, true, false>(
            &b.records,
            b.n,
            b.p,
            false,
            &mut scratch,
            &mut m,
        )
        .expect("wf1");
        let d1 = scratch.wf.last;
        assert_eq!(d0.r_d, d1.r_d);
        wavefront::construct_wf::<true, true, true>(
            &b.records,
            b.n,
            b.p,
            false,
            &mut scratch,
            &mut m,
        )
        .expect("wf1b");
        let db = scratch.wf.last;
        assert_eq!((db.moves, db.b_wave, db.r_d), (d1.moves, d1.b_wave, d1.r_d));
        let k = scratch.rle.k as u64;
        let row = [
            b.n as u64,
            scratch.run_byte.len() as u64,
            k,
            d1.seeds,
            d1.hit_step0,
            d1.moves,
            d1.died,
            d1.hits,
            d1.levels,
            d1.b_wave,
            db.activations,
            d1.r_d,
            d0.spell_steps,
            d1.spell_steps,
            d1.copied,
            d1.straddles,
        ];
        for (t, v) in tot.iter_mut().zip(row.iter()) {
            *t += v;
        }
        let cells: Vec<String> = row.iter().map(|v| v.to_string()).collect();
        writeln!(
            f,
            "{i}\t{}\t{}\t{}",
            cells.join("\t"),
            d1.sigma_d,
            d1.pieces
        )
        .unwrap();
    }
    println!(
        "heldout totals: n={} r={} k={} seeds={} hit_step0={} moves={} died={} hits={} levels(sum)={} b_wave={} activations_paid={} r_D={} spell_wf0={} spell_wf1={} copied_wf1={} straddles={}",
        tot[0], tot[1], tot[2], tot[3], tot[4], tot[5], tot[6], tot[7], tot[8], tot[9], tot[10], tot[11], tot[12], tot[13], tot[14], tot[15]
    );
}

/// Diagnostic phase split for `wf0`/`wf1` (timed builds, held-out blocks, `--repeats`).
/// Amendment §4: `wf1` construction plus `consume_rle_u8` over the held-out blocks, once, in one
/// non-inlined function so callgrind can collect exactly this pass (`--toggle-collect`).
#[inline(never)]
fn wf1_heldout_pass(
    blocks: &[&BlockData],
    scratch: &mut ConstructScratch,
    m: &mut FlatSpanMap,
    out: &mut Vec<u8>,
) -> usize {
    let mut bytes = 0;
    for b in blocks {
        wavefront::construct_wf::<true, false, false>(&b.records, b.n, b.p, false, scratch, m)
            .expect("wf");
        consume_rle_u8(&scratch.rle, m, out);
        bytes += black_box(out.as_slice()).len();
    }
    bytes
}

fn cmd_irwf(path: &str) {
    let mut scratch = ConstructScratch::default();
    let mut m = FlatSpanMap::default();
    let mut out = Vec::new();
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    let held = &admitted[TRAIN_SPLIT_BLOCKS..];
    let bytes = wf1_heldout_pass(held, &mut scratch, &mut m, &mut out);
    println!("irwf: blocks={} bytes={bytes}", held.len());
}

fn cmd_phasewf(path: &str, repeats: usize) {
    let mut scratch = ConstructScratch::default();
    let mut m = FlatSpanMap::default();
    let mut out = Vec::new();
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    for rep in 0..repeats {
        for fused in [false, true] {
            let mut t = [0u64; 7];
            for b in &admitted[TRAIN_SPLIT_BLOCKS..] {
                let cs = if fused {
                    wavefront::construct_wf::<true, false, false>(
                        &b.records,
                        b.n,
                        b.p,
                        false,
                        &mut scratch,
                        &mut m,
                    )
                } else {
                    wavefront::construct_wf::<false, false, false>(
                        &b.records,
                        b.n,
                        b.p,
                        false,
                        &mut scratch,
                        &mut m,
                    )
                }
                .expect("wf");
                let d = scratch.wf.last;
                let e0 = Instant::now();
                consume_rle_u8(&scratch.rle, &m, &mut out);
                t[5] += e0.elapsed().as_nanos() as u64;
                black_box(out.as_slice());
                t[0] += cs.timings.discover_ns;
                t[1] += d.rank_ns;
                t[2] += d.wave_ns;
                t[3] += d.spell_ns;
                t[4] += d.rle_ns;
                t[6] += d.asm_ns;
            }
            let ms = |x: u64| x as f64 / 1e6;
            println!(
                "rep {rep} {}: disc {:.2} rank {:.2} wave {:.2} walk {:.2} asm {:.2} rle {:.2} | E {:.2} | C+E {:.2}",
                if fused { "wf1" } else { "wf0" },
                ms(t[0]), ms(t[1]), ms(t[2]), ms(t[3]), ms(t[6]), ms(t[4]), ms(t[5]),
                ms(t.iter().sum())
            );
        }
    }
}

/// Registered factored and multi-context pricing (exact counts, held-out blocks).
fn cmd_factoredwf(path: &str, tsv: &str) {
    const KS: [usize; 5] = [1, 2, 4, 8, 16];
    let mut scratch = ConstructScratch::default();
    let blocks = load_bz2_blocks(path, false, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    let mut f = File::create(tsv).expect("create factored tsv");
    writeln!(
        f,
        "block\tn\tseeds\tc_len\tmoves_to_c\tr_LC\tB_C\tctx_sizes\tdirect_moves\tfactored_moves2"
    )
    .unwrap();
    let mut seeds_t = 0u64;
    let mut to_c_t = 0u64;
    let mut bc_t = 0u64;
    let mut rlc_t = 0u64;
    let mut dk = [0u64; 5];
    let mut fk = [0u64; 5];
    let mut nblk = 0usize;
    for (bi, b) in admitted[TRAIN_SPLIT_BLOCKS..].iter().enumerate() {
        let disc = endpoint_v4b::discover_top_3gram_bnb(&b.records, b.n, b.p, false, &mut scratch)
            .expect("discover")
            .expect("discovery");
        let mut l = Vec::with_capacity(b.n);
        open_core::maximal(&b.records, |c, _pos, w| {
            l.extend(std::iter::repeat_n(c, w as usize));
        });
        let row = factored::price_block(&l, disc.l3, disc.r3, 16);
        assert!(
            row.ctx.len() >= 16,
            "block {bi}: fewer than 16 trigrams in C"
        );
        seeds_t += row.seeds;
        to_c_t += row.moves_to_c;
        bc_t += row.b_c;
        rlc_t += row.r_lc;
        for (ki, &k) in KS.iter().enumerate() {
            let direct: u64 = row.ctx[..k].iter().map(|c| row.seeds + c.1).sum();
            let fact: u64 = row.seeds
                + row.moves_to_c
                + row.b_c
                + row.ctx[..k].iter().map(|c| c.2).sum::<u64>();
            dk[ki] += direct;
            fk[ki] += fact;
        }
        let j = |v: Vec<u64>| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        writeln!(
            f,
            "{bi}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.n,
            row.seeds,
            row.c_len,
            row.moves_to_c,
            row.r_lc,
            row.b_c,
            j(row.ctx.iter().map(|c| c.0).collect()),
            j(row.ctx.iter().map(|c| c.1).collect()),
            j(row.ctx.iter().map(|c| c.2).collect()),
        )
        .unwrap();
        nblk += 1;
    }
    println!(
        "factored census: blocks={nblk} seeds={seeds_t} moves_to_C={to_c_t} r_LC={rlc_t} B_C={bc_t}"
    );
    for (ki, &k) in KS.iter().enumerate() {
        println!(
            "K={k}: D{k}={} F{k}={} F/D={:.4} {}",
            dk[ki],
            fk[ki],
            fk[ki] as f64 / dk[ki] as f64,
            if fk[ki] * 10 <= dk[ki] * 9 {
                "PAYS (<=0.90)"
            } else {
                "does not pay"
            }
        );
    }
}
