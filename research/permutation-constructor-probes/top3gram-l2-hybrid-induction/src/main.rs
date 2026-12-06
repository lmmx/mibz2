#![forbid(unsafe_code)]
//! Standalone constructor-golf probe for `top_3gram_flat_c32_1lane` (`v5`):
//!   - Mechanism 1 (`soa-l2-endpoint-induction`): `v5a_soa_l2_direct7`
//!   - Mechanism 2 (`open-precontracted-first-return`): `v5c_open_precontract_l16`, `v5c_open_precontract_l8`
//!   - Matched controls: `ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4d_endpoint_direct7`
//!
//! Usage:
//!   top3gram-l2-hybrid-induction exact [WIKIDATA.bz2]
//!   top3gram-l2-hybrid-induction census WIKIDATA.bz2 [--split train|heldout]
//!   top3gram-l2-hybrid-induction bench WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--evict64] [--arms a,b,...] [--raw-tsv PATH]
//!   top3gram-l2-hybrid-induction guards [--repeats N] [--arms a,b,...] [--raw-tsv PATH]

mod constructors;
mod endpoint_ind;
mod endpoint_v4b;
mod endpoint_v4c;
mod open_core;
mod v5_open_hybrid;
mod v5_soa;

use constructors::{
    construct_v2_back_trie_mlp4, consume_flat_c32_1lane, reference_top_3gram_from_column,
    ConstructScratch, FlatSpanMap, PhaseTimings,
};
use endpoint_v4b::construct_v4d_endpoint_direct7;
use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    emit_fwd_4lane_online, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill, INLINE,
    PROD_LIMIT,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;
use v5_open_hybrid::{
    construct_v5_open_band, construct_v5_open_pre8, construct_v5_open_precontract, V5OpenScratch,
};
use v5_soa::{construct_v5_soa, V5SoaScratch};

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

/// Nanosecond thread CPU time via `/proc/thread-self/schedstat` field 0 (`#![forbid(unsafe_code)]`).
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|_| "?".to_string())
}

fn ns_to_ms(ns: u64) -> f64 {
    ns as f64 * 1e-6
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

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

fn block_from_column(l: &[u8], p: u32) -> BlockData {
    let n = l.len();
    let records = records_of(l);
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut tt = TVector::default();
    let mut walked = Vec::new();
    if n > 0 && (p as usize) < n {
        build(l, &counts, &mut tt);
        walk(&tt, p, &mut walked);
    }
    BlockData {
        records,
        l_col: l.to_vec(),
        n,
        p,
        admitted: true,
        walked,
    }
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

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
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

fn make_synthetic_cases() -> Vec<(&'static str, BlockData)> {
    let mut v = vec![
        ("n1_a", block_from_column(b"a", 0)),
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

    // Wide-node (> 65_535 maximal runs) synthetic block exercising Wide SoA path
    let mut wide_l = Vec::with_capacity(70_000);
    for i in 0..70_000 {
        wide_l.push(b'a' + (i % 26) as u8);
    }
    v.push(("wide_nodes_70k", block_from_column(&wide_l, 12345)));

    v
}

/// Deterministic guard corpora matching `#2132` / `#2278` bit-for-bit.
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arm {
    CtrlOpen4L,
    V2BackTrieMlp4,
    V4dEndpointDirect7,
    V5aSoaL2Direct7,
    V5cOpenPreL16,
    V5cOpenPreL8,
    V5cOpenPreL24,
    V5dBandL16,
    V5dBandL24,
    V5dBandL32,
    V5dBandL48,
    V5dBandL64,
    V5ePre8L16,
    V5ePre8L24,
    V5ePre8L32,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpen4L => "ctrl_open_fwd_4lane",
            Arm::V2BackTrieMlp4 => "v2_back_trie_mlp4",
            Arm::V4dEndpointDirect7 => "v4d_endpoint_direct7",
            Arm::V5aSoaL2Direct7 => "v5a_soa_l2_direct7",
            Arm::V5cOpenPreL16 => "v5c_open_pre_l16",
            Arm::V5cOpenPreL8 => "v5c_open_pre_l8",
            Arm::V5cOpenPreL24 => "v5c_open_pre_l24",
            Arm::V5dBandL16 => "v5d_open_band_l16",
            Arm::V5dBandL24 => "v5d_open_band_l24",
            Arm::V5dBandL32 => "v5d_open_band_l32",
            Arm::V5dBandL48 => "v5d_open_band_l48",
            Arm::V5dBandL64 => "v5d_open_band_l64",
            Arm::V5ePre8L16 => "v5e_open_pre8_l16",
            Arm::V5ePre8L24 => "v5e_open_pre8_l24",
            Arm::V5ePre8L32 => "v5e_open_pre8_l32",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "ctrl_open_fwd_4lane" | "ctrl4" => Some(Arm::CtrlOpen4L),
            "v2_back_trie_mlp4" | "v2" => Some(Arm::V2BackTrieMlp4),
            "v4d_endpoint_direct7" | "v4d" => Some(Arm::V4dEndpointDirect7),
            "v5a_soa_l2_direct7" | "v5a" => Some(Arm::V5aSoaL2Direct7),
            "v5c_open_pre_l16" | "v5c_l16" | "v5c" => Some(Arm::V5cOpenPreL16),
            "v5c_open_pre_l8" | "v5c_l8" => Some(Arm::V5cOpenPreL8),
            "v5c_open_pre_l24" | "v5c_l24" => Some(Arm::V5cOpenPreL24),
            "v5d_open_band_l16" | "v5d_l16" => Some(Arm::V5dBandL16),
            "v5d_open_band_l24" | "v5d_l24" => Some(Arm::V5dBandL24),
            "v5d_open_band_l32" | "v5d_l32" | "v5d" => Some(Arm::V5dBandL32),
            "v5d_open_band_l48" | "v5d_l48" => Some(Arm::V5dBandL48),
            "v5d_open_band_l64" | "v5d_l64" => Some(Arm::V5dBandL64),
            "v5e_open_pre8_l16" | "v5e_l16" => Some(Arm::V5ePre8L16),
            "v5e_open_pre8_l24" | "v5e_l24" | "v5e" => Some(Arm::V5ePre8L24),
            "v5e_open_pre8_l32" | "v5e_l32" => Some(Arm::V5ePre8L32),
            _ => None,
        }
    }
}

#[derive(Default, Clone)]
struct PassResult {
    timings: PhaseTimings,
    c_cpu_ns: u64,
    e_cpu_ns: u64,
    c_wall_ns: u64,
    e_wall_ns: u64,
    struct_bytes: usize,
    dict_bytes: usize,
    peak_scratch_sum: usize,
    peak_scratch_max: usize,
    peak_cap_max: usize,
    declined_blks: usize,
    visits: u64,
    distinct_words: u64,
    u1_bytes: u64,
    steps: u64,
    aux_a_ns: u64,
    aux_b_ns: u64,
}

fn open_core_rep_bytes(core: &OpenCore, m: usize, wide: bool) -> (usize, usize) {
    let sb = m * 4 + if wide { m * 4 } else { 0 };
    let db = core.inline16.len() * INLINE + core.lens.len() + core.spelling.len();
    (sb, db)
}

fn run_open_control(
    blocks: &[&BlockData],
    core: &mut OpenCore,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    let cpu0 = thread_cpu_ns();
    let wall0 = Instant::now();
    let mut c_cpu = 0u64;
    let mut e_cpu = 0u64;
    let mut c_wall = 0u64;
    let mut e_wall = 0u64;

    for b in blocks {
        let tc0 = thread_cpu_ns();
        let tw0 = Instant::now();
        let (a6a_ns, a6b_ns, f, heads, cursors) =
            core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
        let t_w0 = Instant::now();
        let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
        let t_w1 = Instant::now();
        let tc1 = thread_cpu_ns();
        c_cpu += tc1.saturating_sub(tc0);
        c_wall += t_w1.duration_since(tw0).as_nanos() as u64;

        let te_cpu0 = tc1;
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
        let te_cpu1 = thread_cpu_ns();
        black_box(out.as_slice());
        e_cpu += te_cpu1.saturating_sub(te_cpu0);
        e_wall += t_e1.duration_since(t_e0).as_nanos() as u64;

        pr.timings.discover_ns += a6a_ns;
        pr.timings.table_ns += a6b_ns;
        pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
        pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
        if collect_metrics {
            let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
            pr.struct_bytes += sb;
            pr.dict_bytes += db;
            let pk = core.bands.len() * 8 + f.m as usize * 4;
            pr.peak_scratch_sum += pk;
            pr.peak_scratch_max = pr.peak_scratch_max.max(pk);
        }
    }
    let _ = (cpu0, wall0);
    pr.c_cpu_ns = c_cpu;
    pr.e_cpu_ns = e_cpu;
    pr.c_wall_ns = c_wall;
    pr.e_wall_ns = e_wall;
    pr
}

#[allow(clippy::too_many_arguments)]
fn run_top3gram_arm(
    arm: Arm,
    blocks: &[&BlockData],
    enforce_guard: bool,
    force_open: bool,
    scratch: &mut ConstructScratch,
    v5_soa: &mut V5SoaScratch,
    v5_open: &mut V5OpenScratch,
    map: &mut FlatSpanMap,
    core: &mut OpenCore,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    let mut c_cpu = 0u64;
    let mut e_cpu = 0u64;
    let mut c_wall = 0u64;
    let mut e_wall = 0u64;

    for b in blocks {
        let open_ok =
            !enforce_guard || force_open || open_cap(b.records.len(), b.n, b.p, false).is_some();
        if !open_ok {
            pr.declined_blks += 1;
            let tc0 = thread_cpu_ns();
            let tw0 = Instant::now();
            let (a6a_ns, a6b_ns, f, heads, cursors) =
                core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
            let t_w0 = Instant::now();
            let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
            let t_w1 = Instant::now();
            let tc1 = thread_cpu_ns();
            c_cpu += tc1.saturating_sub(tc0);
            c_wall += t_w1.duration_since(tw0).as_nanos() as u64;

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
            let te1 = thread_cpu_ns();
            black_box(out.as_slice());
            e_cpu += te1.saturating_sub(tc1);
            e_wall += t_e1.duration_since(t_e0).as_nanos() as u64;
            pr.timings.discover_ns += a6a_ns;
            pr.timings.table_ns += a6b_ns;
            pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
            pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
            if collect_metrics {
                let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
                pr.struct_bytes += sb;
                pr.dict_bytes += db;
                let pk = core.bands.len() * 8 + f.m as usize * 4;
                pr.peak_scratch_sum += pk;
                pr.peak_scratch_max = pr.peak_scratch_max.max(pk);
            }
            continue;
        }

        let tc0 = thread_cpu_ns();
        let tw0 = Instant::now();
        let cs = match arm {
            Arm::V2BackTrieMlp4 => {
                construct_v2_back_trie_mlp4(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V4dEndpointDirect7 => {
                construct_v4d_endpoint_direct7(&b.records, b.n, b.p, enforce_guard, scratch, map)
            }
            Arm::V5aSoaL2Direct7 => {
                construct_v5_soa::<false>(&b.records, b.n, b.p, enforce_guard, scratch, v5_soa, map)
            }
            Arm::V5cOpenPreL16 => construct_v5_open_precontract::<16>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5cOpenPreL8 => construct_v5_open_precontract::<8>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5cOpenPreL24 => construct_v5_open_precontract::<24>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5dBandL16 => construct_v5_open_band::<16>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5dBandL24 => construct_v5_open_band::<24>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5dBandL32 => construct_v5_open_band::<32>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5dBandL48 => construct_v5_open_band::<48>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5dBandL64 => construct_v5_open_band::<64>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5ePre8L16 => construct_v5_open_pre8::<16>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5ePre8L24 => construct_v5_open_pre8::<24>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::V5ePre8L32 => construct_v5_open_pre8::<32>(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch,
                v5_open,
                map,
            ),
            Arm::CtrlOpen4L => unreachable!(),
        }
        .expect("construct top3gram");
        let tw1 = Instant::now();
        let tc1 = thread_cpu_ns();
        c_cpu += tc1.saturating_sub(tc0);
        c_wall += tw1.duration_since(tw0).as_nanos() as u64;
        pr.timings.add(cs.timings);
        pr.steps += cs.singleton_steps;

        if cs.declined {
            pr.declined_blks += 1;
            let fc0 = thread_cpu_ns();
            let fw0 = Instant::now();
            let (a6a_ns, a6b_ns, f, heads, cursors) =
                core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
            let t_w0 = Instant::now();
            let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
            let t_w1 = Instant::now();
            let fc1 = thread_cpu_ns();
            c_cpu += fc1.saturating_sub(fc0);
            c_wall += t_w1.duration_since(fw0).as_nanos() as u64;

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
            let fe1 = thread_cpu_ns();
            black_box(out.as_slice());
            e_cpu += fe1.saturating_sub(fc1);
            e_wall += t_e1.duration_since(t_e0).as_nanos() as u64;
            pr.timings.discover_ns += a6a_ns;
            pr.timings.table_ns += a6b_ns;
            pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
            pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;
            if collect_metrics {
                let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
                pr.struct_bytes += sb;
                pr.dict_bytes += db;
                let pk = cs
                    .peak_scratch_bytes
                    .max(core.bands.len() * 8 + f.m as usize * 4);
                pr.peak_scratch_sum += pk;
                pr.peak_scratch_max = pr.peak_scratch_max.max(pk);
            }
            continue;
        }

        match arm {
            Arm::V4dEndpointDirect7 => {
                pr.aux_a_ns += scratch.v4b.last_detail.elim_ns;
                pr.aux_b_ns += scratch.v4b.last_detail.mat_ns;
                pr.peak_cap_max = pr
                    .peak_cap_max
                    .max(scratch.v4b.last_detail.peak_scratch_cap_bytes);
            }
            Arm::V5aSoaL2Direct7 => {
                pr.aux_a_ns += v5_soa.last_elim_ns;
                pr.aux_b_ns += v5_soa.last_mat_ns;
                pr.peak_cap_max = pr.peak_cap_max.max(v5_soa.last_peak_cap_bytes);
            }
            Arm::V5cOpenPreL16
            | Arm::V5cOpenPreL8
            | Arm::V5cOpenPreL24
            | Arm::V5dBandL16
            | Arm::V5dBandL24
            | Arm::V5dBandL32
            | Arm::V5dBandL48
            | Arm::V5dBandL64
            | Arm::V5ePre8L16
            | Arm::V5ePre8L24
            | Arm::V5ePre8L32 => {
                pr.aux_a_ns += v5_open.last_stage_a_ns;
                pr.aux_b_ns += v5_open.last_stage_b_ns;
                pr.peak_cap_max = pr.peak_cap_max.max(v5_open.last_peak_cap_bytes);
            }
            _ => {}
        }

        let te_cpu0 = thread_cpu_ns();
        let t_e0 = Instant::now();
        consume_flat_c32_1lane(map, out);
        let t_e1 = Instant::now();
        let te_cpu1 = thread_cpu_ns();
        black_box(out.as_slice());
        e_cpu += te_cpu1.saturating_sub(te_cpu0);
        e_wall += t_e1.duration_since(t_e0).as_nanos() as u64;
        pr.timings.emit_ns += t_e1.duration_since(t_e0).as_nanos() as u64;

        if collect_metrics {
            pr.struct_bytes += map.struct_bytes();
            pr.dict_bytes += map.dict_bytes();
            pr.peak_scratch_sum += cs.peak_scratch_bytes;
            pr.peak_scratch_max = pr.peak_scratch_max.max(cs.peak_scratch_bytes);
            let (vis, dw, _u1v, u1b) = map.orbit_metrics();
            pr.visits += vis;
            pr.distinct_words += dw;
            pr.u1_bytes += u1b;
        }
    }

    pr.c_cpu_ns = c_cpu;
    pr.e_cpu_ns = e_cpu;
    pr.c_wall_ns = c_wall;
    pr.e_wall_ns = e_wall;
    pr
}

fn verify_block_exact(
    label: &str,
    b: &BlockData,
    scratch: &mut ConstructScratch,
    v5_soa: &mut V5SoaScratch,
    v5_open: &mut V5OpenScratch,
    check_ref_interval: bool,
) {
    let mut m_v4d = FlatSpanMap::default();
    let mut m_v5a = FlatSpanMap::default();
    let mut m_v5c16 = FlatSpanMap::default();
    let mut m_v5d16 = FlatSpanMap::default();
    let mut m_v5e16 = FlatSpanMap::default();
    let mut m_v5e24 = FlatSpanMap::default();

    construct_v4d_endpoint_direct7(&b.records, b.n, b.p, false, scratch, &mut m_v4d).expect("v4d");
    construct_v5_soa::<false>(&b.records, b.n, b.p, false, scratch, v5_soa, &mut m_v5a)
        .expect("v5a");
    construct_v5_open_precontract::<16>(
        &b.records,
        b.n,
        b.p,
        false,
        scratch,
        v5_open,
        &mut m_v5c16,
    )
    .expect("v5c_l16");
    construct_v5_open_band::<16>(&b.records, b.n, b.p, false, scratch, v5_open, &mut m_v5d16)
        .expect("v5d_l16");
    construct_v5_open_pre8::<16>(&b.records, b.n, b.p, false, scratch, v5_open, &mut m_v5e16)
        .expect("v5e_l16");
    construct_v5_open_pre8::<24>(&b.records, b.n, b.p, false, scratch, v5_open, &mut m_v5e24)
        .expect("v5e_l24");

    if check_ref_interval && !b.l_col.is_empty() {
        let ref_iv = reference_top_3gram_from_column(&b.l_col);
        assert_eq!(
            (m_v4d.l3 as usize, m_v4d.r3 as usize),
            ref_iv,
            "{label}: v4d interval mismatch"
        );
    }

    let mut out = Vec::new();
    for (name, m) in [
        ("v5a", &m_v5a),
        ("v5c_l16", &m_v5c16),
        ("v5d_l16", &m_v5d16),
        ("v5e_l16", &m_v5e16),
        ("v5e_l24", &m_v5e24),
    ] {
        assert_eq!(
            (m.l3, m.r3, m.mark, m.edges.len()),
            (m_v4d.l3, m_v4d.r3, m_v4d.mark, m_v4d.edges.len()),
            "{label}: {name} header mismatch"
        );
        for u in 0..m_v4d.edges.len() {
            assert_eq!(
                m.edge_at(u),
                m_v4d.edge_at(u),
                "{label}: {name} edge mismatch at anchor u={u}"
            );
        }
        out.clear();
        consume_flat_c32_1lane(m, &mut out);
        assert_eq!(out, b.walked, "{label}: {name} decoded bytes mismatch");
    }

    // Verify enforce_guard=true decline parity against v4d
    let mut mg4 = FlatSpanMap::default();
    let mut mg5a = FlatSpanMap::default();
    let mut mg5c = FlatSpanMap::default();
    let s4 =
        construct_v4d_endpoint_direct7(&b.records, b.n, b.p, true, scratch, &mut mg4).expect("g4d");
    let s5a = construct_v5_soa::<false>(&b.records, b.n, b.p, true, scratch, v5_soa, &mut mg5a)
        .expect("g5a");
    let s5c = construct_v5_open_precontract::<16>(
        &b.records, b.n, b.p, true, scratch, v5_open, &mut mg5c,
    )
    .expect("g5c");
    assert_eq!(s5a.declined, s4.declined, "{label}: v5a decline mismatch");
    assert_eq!(s5c.declined, s4.declined, "{label}: v5c decline mismatch");
}

fn next_permutation(a: &mut [u8]) -> bool {
    if a.len() < 2 {
        return false;
    }
    let mut i = a.len() - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = a.len() - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

fn cmd_exact(wikidata_path: Option<&str>) {
    let mut scratch = ConstructScratch::default();
    let mut v5_soa = V5SoaScratch::default();
    let mut v5_open = V5OpenScratch::default();
    let mut map = FlatSpanMap::default();

    // 1. Invalid inputs (3/3)
    assert!(
        construct_v5_soa::<false>(&[], 0, 0, false, &mut scratch, &mut v5_soa, &mut map).is_err()
    );
    assert!(construct_v5_soa::<false>(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut v5_soa,
        &mut map
    )
    .is_err());
    assert!(construct_v5_soa::<false>(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut v5_soa,
        &mut map
    )
    .is_err());
    assert!(construct_v5_open_precontract::<16>(
        &[],
        0,
        0,
        false,
        &mut scratch,
        &mut v5_open,
        &mut map
    )
    .is_err());
    assert!(construct_v5_open_precontract::<16>(
        &[(u16::from(b'a') << 8) | 1],
        1,
        1,
        false,
        &mut scratch,
        &mut v5_open,
        &mut map
    )
    .is_err());
    assert!(construct_v5_open_precontract::<16>(
        &[(u16::from(b'a') << 8) | 2],
        1,
        0,
        false,
        &mut scratch,
        &mut v5_open,
        &mut map
    )
    .is_err());
    println!("PASS invalid_inputs (3/3 per mechanism)");

    // 2. Exhaustive n=1..=6 permutations (5,039 cases)
    let mut perm_cases = 0usize;
    for n in 1..=6usize {
        let mut perm: Vec<u8> = (0..n as u8).collect();
        loop {
            for p in 0..n as u32 {
                let b = block_from_column(&perm, p);
                verify_block_exact("perm", &b, &mut scratch, &mut v5_soa, &mut v5_open, true);
                perm_cases += 1;
            }
            if !next_permutation(&mut perm) {
                break;
            }
        }
    }
    println!("PASS exhaustive_permutations ({perm_cases} cases)");

    // 3. Exhaustive binary BWT strings n=1..=6 (642 cases)
    let mut bin_cases = 0usize;
    for n in 1..=6usize {
        for mask in 0..(1u32 << n) {
            let t: Vec<u8> = (0..n).map(|i| b'a' + ((mask >> i) & 1) as u8).collect();
            let (l, p) = forward_bwt(&t);
            let b = block_from_column(&l, p);
            verify_block_exact("bin_bwt", &b, &mut scratch, &mut v5_soa, &mut v5_open, true);
            bin_cases += 1;
            for p2 in 0..n as u32 {
                if p2 != p {
                    let b2 = block_from_column(&l, p2);
                    verify_block_exact("bin_l", &b2, &mut scratch, &mut v5_soa, &mut v5_open, true);
                    bin_cases += 1;
                }
            }
        }
    }
    println!("PASS binary_exhaustive ({bin_cases} cases)");

    // 4. Synthetic + multicycle + wide-node cases (15 cases)
    let synths = make_synthetic_cases();
    for (name, b) in &synths {
        verify_block_exact(
            name,
            b,
            &mut scratch,
            &mut v5_soa,
            &mut v5_open,
            b.n <= 4096,
        );
    }
    println!("PASS synthetic_cases ({} cases)", synths.len());

    // 5. Guard blocks (24 cases)
    let (runs, text, rand) = make_guard_corpora();
    for (i, b) in runs.iter().enumerate() {
        verify_block_exact(
            &format!("guard_runs[{i}]"),
            b,
            &mut scratch,
            &mut v5_soa,
            &mut v5_open,
            false,
        );
    }
    for (i, b) in text.iter().enumerate() {
        verify_block_exact(
            &format!("guard_text[{i}]"),
            b,
            &mut scratch,
            &mut v5_soa,
            &mut v5_open,
            false,
        );
    }
    for (i, b) in rand.iter().enumerate() {
        verify_block_exact(
            &format!("guard_rand[{i}]"),
            b,
            &mut scratch,
            &mut v5_soa,
            &mut v5_open,
            false,
        );
    }
    println!("PASS guard_corpora (24/24 blocks)");

    // 6. Full canonical wikidata.bz2 (431/431 blocks)
    if let Some(path) = wikidata_path {
        let blocks = load_bz2_blocks(path, true, false);
        let admitted_cnt = blocks.iter().filter(|b| b.admitted).count();
        for (i, b) in blocks.iter().enumerate() {
            verify_block_exact(
                &format!("wikidata[{i}]"),
                b,
                &mut scratch,
                &mut v5_soa,
                &mut v5_open,
                false,
            );
        }
        println!(
            "PASS wikidata ({}/{} blocks, {} Open-admitted)",
            blocks.len(),
            blocks.len(),
            admitted_cnt
        );
    }
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

fn min_max(vals: &[f64]) -> (f64, f64) {
    let mut mn = f64::INFINITY;
    let mut mx = f64::NEG_INFINITY;
    for &v in vals {
        mn = mn.min(v);
        mx = mx.max(v);
    }
    (mn, mx)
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
    mut raw_file: Option<&mut File>,
) {
    let mut flush_buf = if do_evict64 {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mut scratch = ConstructScratch::default();
    let mut v5_soa = V5SoaScratch::default();
    let mut v5_open = V5OpenScratch::default();
    let mut map = FlatSpanMap::default();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut out = Vec::new();
    let total_rows: usize = blocks.iter().map(|b| b.n).sum();

    // Unrecorded warmup pass
    for &arm in arms {
        if arm == Arm::CtrlOpen4L {
            run_open_control(blocks, &mut core, &mut lane_bufs, &mut out, false);
        } else {
            run_top3gram_arm(
                arm,
                blocks,
                enforce_guard,
                force_open,
                &mut scratch,
                &mut v5_soa,
                &mut v5_open,
                &mut map,
                &mut core,
                &mut lane_bufs,
                &mut out,
                false,
            );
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
                let pr = if arm == Arm::CtrlOpen4L {
                    run_open_control(blocks, &mut core, &mut lane_bufs, &mut out, collect)
                } else {
                    run_top3gram_arm(
                        arm,
                        blocks,
                        enforce_guard,
                        force_open,
                        &mut scratch,
                        &mut v5_soa,
                        &mut v5_open,
                        &mut map,
                        &mut core,
                        &mut lane_bufs,
                        &mut out,
                        collect,
                    )
                };
                if let Some(f) = raw_file.as_deref_mut() {
                    let c_cpu = ns_to_ms(pr.c_cpu_ns);
                    let e_cpu = ns_to_ms(pr.e_cpu_ns);
                    let ce_cpu = c_cpu + e_cpu;
                    let c_wall = ns_to_ms(pr.c_wall_ns);
                    let e_wall = ns_to_ms(pr.e_wall_ns);
                    let ce_wall = c_wall + e_wall;
                    writeln!(
                        f,
                        "{suite_name}\t{regime}\t{rep}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
                        arm.name(),
                        c_cpu,
                        e_cpu,
                        ce_cpu,
                        c_wall,
                        e_wall,
                        ce_wall,
                        ns_to_ms(pr.timings.discover_ns),
                        ns_to_ms(pr.timings.table_ns),
                        ns_to_ms(pr.timings.prop_ns),
                        ns_to_ms(pr.timings.pad_ns),
                        ns_to_ms(pr.aux_a_ns),
                        ns_to_ms(pr.aux_b_ns),
                    )
                    .unwrap();
                }
                per_arm[ai].push(pr);
            }
        }

        // Control reference stats
        let mut ctrl4_ce_cpu_med = 0.0;
        let mut ctrl4_ce_cpu_spread = 0.0;
        let mut ctrl4_ce_cpu_min = 0.0;
        let mut ctrl4_ce_wall_spread = 0.0;
        let mut v4d_c_cpu_med = 0.0;
        let mut v4d_c_cpu_min = 0.0;
        for (ai, &arm) in arms.iter().enumerate() {
            let ce_cpus: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.c_cpu_ns + r.e_cpu_ns))
                .collect();
            let c_cpus: Vec<f64> = per_arm[ai].iter().map(|r| ns_to_ms(r.c_cpu_ns)).collect();
            let ce_walls: Vec<f64> = per_arm[ai]
                .iter()
                .map(|r| ns_to_ms(r.c_wall_ns + r.e_wall_ns))
                .collect();
            if arm == Arm::CtrlOpen4L {
                let (mn, mx) = min_max(&ce_cpus);
                let (wmn, wmx) = min_max(&ce_walls);
                ctrl4_ce_cpu_med = median(&ce_cpus);
                ctrl4_ce_cpu_min = mn;
                ctrl4_ce_cpu_spread = mx / mn.max(1e-9);
                ctrl4_ce_wall_spread = wmx / wmn.max(1e-9);
            }
            if arm == Arm::V4dEndpointDirect7 {
                let (mn, _) = min_max(&c_cpus);
                v4d_c_cpu_med = median(&c_cpus);
                v4d_c_cpu_min = mn;
            }
        }
        println!(
            "validity: ctrl4_cpu_spread={:.4} ({}) | ctrl4_wall_spread={:.4}",
            ctrl4_ce_cpu_spread,
            if ctrl4_ce_cpu_spread <= 1.25 {
                "VALID"
            } else {
                "VOID"
            },
            ctrl4_ce_wall_spread
        );
        println!(
            "{:<22} {:>9} {:>17} {:>7} {:>9} {:>8} {:>6} {:>8} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>4}",
            "arm",
            "C_cpu",
            "[min..max]",
            "E_cpu",
            "CE_cpu",
            "C/v4d",
            "zo_v4",
            "CE/c4",
            "zo_c4",
            "disc",
            "tbl/A",
            "prop/B",
            "totMB",
            "pkKiB",
            "capKiB",
            "decl"
        );
        for (ai, &arm) in arms.iter().enumerate() {
            let rs = &per_arm[ai];
            let c_cpus: Vec<f64> = rs.iter().map(|r| ns_to_ms(r.c_cpu_ns)).collect();
            let e_cpus: Vec<f64> = rs.iter().map(|r| ns_to_ms(r.e_cpu_ns)).collect();
            let ce_cpus: Vec<f64> = rs
                .iter()
                .map(|r| ns_to_ms(r.c_cpu_ns + r.e_cpu_ns))
                .collect();
            let discs: Vec<f64> = rs.iter().map(|r| ns_to_ms(r.timings.discover_ns)).collect();
            let tbls: Vec<f64> = rs.iter().map(|r| ns_to_ms(r.timings.table_ns)).collect();
            let props: Vec<f64> = rs.iter().map(|r| ns_to_ms(r.timings.prop_ns)).collect();
            let (cmn, cmx) = min_max(&c_cpus);
            let (_, cemx) = min_max(&ce_cpus);
            let c_med = median(&c_cpus);
            let e_med = median(&e_cpus);
            let ce_med = median(&ce_cpus);
            let c_vs_v4d = if v4d_c_cpu_med > 0.0 {
                c_med / v4d_c_cpu_med
            } else {
                0.0
            };
            let ce_vs_c4 = if ctrl4_ce_cpu_med > 0.0 {
                ce_med / ctrl4_ce_cpu_med
            } else {
                0.0
            };
            let zo_v4 = v4d_c_cpu_min > 0.0 && cmx < v4d_c_cpu_min;
            let zo_c4 = ctrl4_ce_cpu_min > 0.0 && cemx < ctrl4_ce_cpu_min;
            let m0 = &rs[0];
            let tot_mb = (m0.struct_bytes + m0.dict_bytes) as f64 / 1e6;
            let pk_kib = (m0.peak_scratch_sum as f64 / blocks.len().max(1) as f64) / 1024.0;
            let cap_kib = m0.peak_cap_max as f64 / 1024.0;
            println!(
                "{:<22} {:>9.2} [{:>7.2}..{:>7.2}] {:>7.2} {:>9.2} {:>8.4} {:>6} {:>8.4} {:>6} {:>7.1} {:>7.1} {:>7.1} {:>7.2} {:>7.1} {:>7.1} {:>4}",
                arm.name(),
                c_med,
                cmn,
                cmx,
                e_med,
                ce_med,
                c_vs_v4d,
                zo_v4,
                ce_vs_c4,
                zo_c4,
                median(&discs),
                median(&tbls),
                median(&props),
                tot_mb,
                pk_kib,
                cap_kib,
                m0.declined_blks
            );
        }
    }
}

fn cmd_census(wikidata_path: &str, split: &str) {
    let all = load_bz2_blocks(wikidata_path, false, false);
    let open_blocks: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let blocks: &[&BlockData] = if split == "train" {
        &open_blocks[..TRAIN_SPLIT_BLOCKS]
    } else {
        &open_blocks[TRAIN_SPLIT_BLOCKS..]
    };
    let total_rows: usize = blocks.iter().map(|b| b.n).sum();
    println!(
        "=== census [{split}] blocks={} rows={} ===",
        blocks.len(),
        total_rows
    );

    let mut scratch = ConstructScratch::default();
    let mut v5_soa = V5SoaScratch::default();
    let mut v5_open = V5OpenScratch::default();
    let mut map = FlatSpanMap::default();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut out = Vec::new();

    for arm in [
        Arm::CtrlOpen4L,
        Arm::V4dEndpointDirect7,
        Arm::V5aSoaL2Direct7,
        Arm::V5cOpenPreL16,
        Arm::V5dBandL16,
        Arm::V5dBandL24,
        Arm::V5dBandL32,
        Arm::V5dBandL48,
        Arm::V5dBandL64,
    ] {
        let pr = if arm == Arm::CtrlOpen4L {
            run_open_control(blocks, &mut core, &mut lane_bufs, &mut out, true)
        } else {
            run_top3gram_arm(
                arm,
                blocks,
                true,
                false,
                &mut scratch,
                &mut v5_soa,
                &mut v5_open,
                &mut map,
                &mut core,
                &mut lane_bufs,
                &mut out,
                true,
            )
        };
        println!(
            "{:<22} C_cpu={:7.2}ms E_cpu={:6.2}ms CE_cpu={:7.2}ms | disc={:6.1} tbl/A={:6.1} prop/B={:6.1} (auxA={:6.1} auxB={:6.1}) | steps={:9} tot={:.2}MB pk_avg={:.1}KiB pk_max={:.1}KiB cap_max={:.1}KiB vis={} dw={} U1={:.2}%",
            arm.name(),
            ns_to_ms(pr.c_cpu_ns),
            ns_to_ms(pr.e_cpu_ns),
            ns_to_ms(pr.c_cpu_ns + pr.e_cpu_ns),
            ns_to_ms(pr.timings.discover_ns),
            ns_to_ms(pr.timings.table_ns),
            ns_to_ms(pr.timings.prop_ns),
            ns_to_ms(pr.aux_a_ns),
            ns_to_ms(pr.aux_b_ns),
            pr.steps,
            (pr.struct_bytes + pr.dict_bytes) as f64 / 1e6,
            (pr.peak_scratch_sum as f64 / blocks.len() as f64) / 1024.0,
            pr.peak_scratch_max as f64 / 1024.0,
            pr.peak_cap_max as f64 / 1024.0,
            pr.visits,
            pr.distinct_words,
            100.0 * pr.u1_bytes as f64 / total_rows as f64
        );
    }
}

fn parse_arms(spec: &str) -> Vec<Arm> {
    spec.split(',')
        .map(|s| Arm::parse(s.trim()).unwrap_or_else(|| panic!("unknown arm: {s}")))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <exact|census|bench|guards> ...", args[0]);
        std::process::exit(2);
    }
    match args[1].as_str() {
        "exact" => {
            let wikidata = args.get(2).map(|s| s.as_str());
            cmd_exact(wikidata);
        }
        "census" => {
            let wikidata = args.get(2).expect("wikidata path");
            let mut split = "train";
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--split" {
                    split = args[i + 1].as_str();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cmd_census(wikidata, split);
        }
        "bench" => {
            let wikidata = args.get(2).expect("wikidata path");
            let mut split = "train";
            let mut repeats = 5usize;
            let mut do_evict64 = false;
            let mut raw_tsv: Option<String> = None;
            let mut arms = vec![
                Arm::CtrlOpen4L,
                Arm::V2BackTrieMlp4,
                Arm::V4dEndpointDirect7,
                Arm::V5aSoaL2Direct7,
                Arm::V5cOpenPreL16,
                Arm::V5cOpenPreL8,
            ];
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = args[i + 1].as_str();
                        i += 2;
                    }
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--evict64" => {
                        do_evict64 = true;
                        i += 1;
                    }
                    "--arms" => {
                        arms = parse_arms(&args[i + 1]);
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    other => panic!("unknown flag: {other}"),
                }
            }
            let all = load_bz2_blocks(wikidata, false, false);
            let open_blocks: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
            let blocks: &[&BlockData] = if split == "train" {
                &open_blocks[..TRAIN_SPLIT_BLOCKS]
            } else {
                &open_blocks[TRAIN_SPLIT_BLOCKS..]
            };
            let mut raw_file = raw_tsv.map(|p| {
                let mut f = File::create(p).expect("create raw tsv");
                writeln!(f, "suite\tregime\trep\tarm\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tc_wall_ms\te_wall_ms\tce_wall_ms\tdisc_ms\ttbl_a_ms\tprop_b_ms\tpad_ms\taux_a_ms\taux_b_ms").unwrap();
                f
            });
            run_suite(
                &format!("wikidata_{split}"),
                blocks,
                &arms,
                repeats,
                do_evict64,
                true,
                false,
                raw_file.as_mut(),
            );
        }
        "guards" => {
            let mut repeats = 5usize;
            let mut raw_tsv: Option<String> = None;
            let mut arms = vec![
                Arm::CtrlOpen4L,
                Arm::V4dEndpointDirect7,
                Arm::V5aSoaL2Direct7,
                Arm::V5cOpenPreL16,
            ];
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--arms" => {
                        arms = parse_arms(&args[i + 1]);
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    other => panic!("unknown flag: {other}"),
                }
            }
            let (runs, text, rand) = make_guard_corpora();
            let runs_ref: Vec<&BlockData> = runs.iter().collect();
            let text_ref: Vec<&BlockData> = text.iter().collect();
            let rand_ref: Vec<&BlockData> = rand.iter().collect();
            let mut raw_file = raw_tsv.map(|p| {
                let mut f = File::create(p).expect("create raw tsv");
                writeln!(f, "suite\tregime\trep\tarm\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tc_wall_ms\te_wall_ms\tce_wall_ms\tdisc_ms\ttbl_a_ms\tprop_b_ms\tpad_ms\taux_a_ms\taux_b_ms").unwrap();
                f
            });
            run_suite(
                "guard_runs",
                &runs_ref,
                &arms,
                repeats,
                false,
                true,
                false,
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
                raw_file.as_mut(),
            );
        }
        other => panic!("unknown command: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_small_and_synthetic() {
        cmd_exact(None);
    }
}
