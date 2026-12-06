#![forbid(unsafe_code)]
//! Standalone constructor-golf probe: Anytime & Selective Bucket/Width-Stratified
//! Conjugated Labelled Endpoint Induction (`protocol.md`, commit `d1243dfe`).
//!
//! Usage:
//!   anytime-endpoint-induction exact [WIKIDATA.bz2]
//!   anytime-endpoint-induction census WIKIDATA.bz2 [--split train|heldout]
//!   anytime-endpoint-induction bench WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--mode warm|evict64] [--raw-tsv PATH] [--arms a,b,...]
//!   anytime-endpoint-induction guards [--repeats N] [--raw-tsv PATH] [--arms a,b,...]
//!   anytime-endpoint-induction regret WIKIDATA.bz2 [--split train|heldout] [--out-tsv PATH]

mod anytime;
mod constructors;
mod endpoint_ind;
mod endpoint_v4b;
mod endpoint_v4c;
mod open_core;

use anytime::{
    construct_anytime_prefix_suffix, construct_bkt_aux, construct_hybrid_open_bkt,
    construct_open_pass1_stop, construct_sync_kgram, AnytimeMap, AnytimeScratch, AnytimeStats,
    AnytimeStop,
};
use constructors::{consume_flat_c32_1lane, ConstructScratch, FlatSpanMap, MAX_BLOCK_N};
use endpoint_v4b::construct_v4d_endpoint_direct7;
use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    emit_fwd, emit_fwd_4lane_online, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill,
    INLINE, PROD_LIMIT,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

/// Reads current thread CPU execution time in nanoseconds from `/proc/thread-self/schedstat`
/// (field 0) using `#![forbid(unsafe_code)]`.
fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(tok) = s.split_whitespace().next() {
            if let Ok(ns) = tok.parse::<u64>() {
                return ns;
            }
        }
    }
    0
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

struct BlockData {
    records: Vec<u16>,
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
        n: l.len(),
        p,
        admitted,
        walked,
    }
}

fn load_bz2_blocks(path: &str, need_walked_all: bool) -> Vec<BlockData> {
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
            n,
            p,
            admitted,
            walked,
        });
        syms = b.syms;
    }
    blocks
}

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
    // Width-stratified OpenCore ladder + cheap Pass-1 stop
    OpenL128,
    OpenL64,
    OpenL32,
    OpenL24,
    CtrlOpen4L, // L=16 shipped production control
    OpenL12,
    OpenL8,
    OpenL4,
    OpenPass1Stop,
    // Complete synchronized k-gram ladder
    SyncTop1g1L,
    SyncTop2g1L,
    V4dTop3,
    // Engine 1: True anytime prefix-suffix ladder
    AnytimeS0,
    AnytimeS2k,
    AnytimeS5k,
    AnytimeS10k,
    AnytimeS20k,
    AnytimeS40k,
    AnytimeLev8,
    AnytimeLev4,
    AnytimeLev2,
    // Engine 2: Zero-K->K auxiliary bucket ladder
    BktAuxLev16,
    BktAuxLev8,
    BktAuxLev4,
    BktAuxLev3,
    BktAuxLev2,
    BktAuxLev15,
    BktAuxLev1,
    // Engine 3: Hybrid thick-strip + high-leverage bucket ladder
    HybL32Lev64,
    HybL32Lev32,
    HybL16Lev32,
    HybL16Lev12,
    HybL16Lev4,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::OpenL128 => "open_L128",
            Arm::OpenL64 => "open_L64",
            Arm::OpenL32 => "open_L32",
            Arm::OpenL24 => "open_L24",
            Arm::CtrlOpen4L => "ctrl_open_fwd_4lane",
            Arm::OpenL12 => "open_L12",
            Arm::OpenL8 => "open_L8",
            Arm::OpenL4 => "open_L4",
            Arm::OpenPass1Stop => "open_pass1_stop",
            Arm::SyncTop1g1L => "sync_top1g_1lane",
            Arm::SyncTop2g1L => "sync_top2g_1lane",
            Arm::V4dTop3 => "v4d_endpoint_direct7",
            Arm::AnytimeS0 => "anytime_s0",
            Arm::AnytimeS2k => "anytime_s2k",
            Arm::AnytimeS5k => "anytime_s5k",
            Arm::AnytimeS10k => "anytime_s10k",
            Arm::AnytimeS20k => "anytime_s20k",
            Arm::AnytimeS40k => "anytime_s40k",
            Arm::AnytimeLev8 => "anytime_lev8",
            Arm::AnytimeLev4 => "anytime_lev4",
            Arm::AnytimeLev2 => "anytime_lev2",
            Arm::BktAuxLev16 => "bkt_aux_lev16",
            Arm::BktAuxLev8 => "bkt_aux_lev8",
            Arm::BktAuxLev4 => "bkt_aux_lev4",
            Arm::BktAuxLev3 => "bkt_aux_lev3",
            Arm::BktAuxLev2 => "bkt_aux_lev2",
            Arm::BktAuxLev15 => "bkt_aux_lev1_5",
            Arm::BktAuxLev1 => "bkt_aux_lev1",
            Arm::HybL32Lev64 => "hyb_L32_lev64",
            Arm::HybL32Lev32 => "hyb_L32_lev32",
            Arm::HybL16Lev32 => "hyb_L16_lev32",
            Arm::HybL16Lev12 => "hyb_L16_lev12",
            Arm::HybL16Lev4 => "hyb_L16_lev4",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        ALL_ARMS.iter().copied().find(|a| a.name() == s)
    }
}

const ALL_ARMS: &[Arm] = &[
    Arm::OpenL128,
    Arm::OpenL64,
    Arm::OpenL32,
    Arm::OpenL24,
    Arm::CtrlOpen4L,
    Arm::OpenL12,
    Arm::OpenL8,
    Arm::OpenL4,
    Arm::OpenPass1Stop,
    Arm::SyncTop1g1L,
    Arm::SyncTop2g1L,
    Arm::V4dTop3,
    Arm::AnytimeS0,
    Arm::AnytimeS2k,
    Arm::AnytimeS5k,
    Arm::AnytimeS10k,
    Arm::AnytimeS20k,
    Arm::AnytimeS40k,
    Arm::AnytimeLev8,
    Arm::AnytimeLev4,
    Arm::AnytimeLev2,
    Arm::BktAuxLev16,
    Arm::BktAuxLev8,
    Arm::BktAuxLev4,
    Arm::BktAuxLev3,
    Arm::BktAuxLev2,
    Arm::BktAuxLev15,
    Arm::BktAuxLev1,
    Arm::HybL32Lev64,
    Arm::HybL32Lev32,
    Arm::HybL16Lev32,
    Arm::HybL16Lev12,
    Arm::HybL16Lev4,
];

/// Frozen Stage 3 held-out confirmation arm panel (compact, comprehensive across all 4 engines).
const CONFIRM_ARMS: &[Arm] = &[
    Arm::CtrlOpen4L,
    Arm::OpenL64,
    Arm::OpenL32,
    Arm::OpenL24,
    Arm::OpenL12,
    Arm::OpenPass1Stop,
    Arm::V4dTop3,
    Arm::SyncTop1g1L,
    Arm::SyncTop2g1L,
    Arm::AnytimeS0,
    Arm::AnytimeS5k,
    Arm::AnytimeS20k,
    Arm::AnytimeLev4,
    Arm::AnytimeLev2,
    Arm::BktAuxLev8,
    Arm::BktAuxLev3,
    Arm::BktAuxLev15,
    Arm::HybL32Lev64,
    Arm::HybL16Lev12,
];

#[derive(Default)]
struct RunnerState {
    open: OpenCore,
    v4_sc: ConstructScratch,
    v4_rep: FlatSpanMap,
    any_sc: AnytimeScratch,
    any_rep: AnytimeMap,
    lane_bufs: [Vec<u8>; 4],
    out: Vec<u8>,
}

#[derive(Default)]
struct RunMetrics {
    c_ns: u64,
    e_ns: u64,
    ce_wall_ns: u64,
    ce_cpu_ns: u64,
    pass1_ns: u64,
    build_ns: u64,
    elim_ns: u64,
    mat_ns: u64,
    steps: u64,
    nodes: u64,
    surviving: u64,
    kept_rows: u64,
    visits: u64,
    distinct_words: u64,
    u1_bytes: u64,
    persist_bytes: u64,
    peak_scratch_bytes: usize,
    wide_blocks: u64,
}

fn run_arm_on_block(
    arm: Arm,
    blk: &BlockData,
    st: &mut RunnerState,
    collect_orbit: bool,
    verify: bool,
    acc: &mut RunMetrics,
) {
    let cpu0 = thread_cpu_ns();
    let t0 = Instant::now();
    match arm {
        Arm::OpenL128
        | Arm::OpenL64
        | Arm::OpenL32
        | Arm::OpenL24
        | Arm::CtrlOpen4L
        | Arm::OpenL12
        | Arm::OpenL8
        | Arm::OpenL4 => {
            let lim = match arm {
                Arm::OpenL128 => 128,
                Arm::OpenL64 => 64,
                Arm::OpenL32 => 32,
                Arm::OpenL24 => 24,
                Arm::CtrlOpen4L => PROD_LIMIT,
                Arm::OpenL12 => 12,
                Arm::OpenL8 => 8,
                Arm::OpenL4 => 4,
                _ => unreachable!(),
            };
            let (a6a_ns, a6b_ns, f, heads, cursors) =
                st.open
                    .run_a6a_a6b_outq(&blk.records, blk.n as u32, blk.p, lim, &mut st.out);
            let t_w0 = Instant::now();
            let m = f.m as usize;
            let (bits, wide) = st.open.wire_forward_outq(m, &heads, &cursors, &st.out[..]);
            let t_c1 = Instant::now();
            let wire_ns = t_c1.duration_since(t_w0).as_nanos() as u64;
            emit_fwd_4lane_online(
                &mut st.open.edges[..m],
                &st.open.extra,
                &st.open.spelling,
                &st.open.inline16,
                &st.open.lens,
                blk.n,
                f.mark,
                bits,
                &mut st.lane_bufs,
                &mut st.out,
            );
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            acc.c_ns += t_c1.duration_since(t0).as_nanos() as u64;
            acc.e_ns += t_e1.duration_since(t_c1).as_nanos() as u64;
            acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
            acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
            acc.build_ns += a6a_ns;
            acc.elim_ns += a6b_ns;
            acc.mat_ns += wire_ns;
            acc.kept_rows += u64::from(f.m);
            acc.surviving += st.open.bands.len() as u64;
            acc.persist_bytes += st.open.persistent_bytes(m) as u64;
            acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(st.open.scratch_bytes());
            if wide {
                acc.wide_blocks += 1;
            }
            if collect_orbit {
                acc.visits += u64::from(f.m);
                acc.distinct_words += st.open.lens.len() as u64;
            }
        }
        Arm::OpenPass1Stop => {
            let (stats, m, mark, bits, _lim) =
                construct_open_pass1_stop(&blk.records, blk.n, blk.p, &mut st.open, &mut st.out)
                    .expect("open_pass1_stop ok");
            let t_c1 = Instant::now();
            emit_fwd_4lane_online(
                &mut st.open.edges[..m],
                &st.open.extra,
                &st.open.spelling,
                &st.open.inline16,
                &st.open.lens,
                blk.n,
                mark,
                bits,
                &mut st.lane_bufs,
                &mut st.out,
            );
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            acc.c_ns += t_c1.duration_since(t0).as_nanos() as u64;
            acc.e_ns += t_e1.duration_since(t_c1).as_nanos() as u64;
            acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
            acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
            acc.pass1_ns += stats.pass1_ns;
            acc.build_ns += stats.build_ns;
            acc.elim_ns += stats.elim_ns;
            acc.mat_ns += stats.mat_ns;
            acc.nodes += stats.initial_nodes;
            acc.surviving += stats.surviving_nodes;
            acc.kept_rows += stats.kept_rows;
            acc.persist_bytes += st.open.persistent_bytes(m) as u64;
            acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(stats.peak_scratch_bytes);
            if stats.wide_edges {
                acc.wide_blocks += 1;
            }
            if collect_orbit {
                acc.visits += stats.kept_rows;
                acc.distinct_words += st.open.lens.len() as u64;
            }
        }
        Arm::SyncTop1g1L | Arm::SyncTop2g1L => {
            let kg = if arm == Arm::SyncTop1g1L { 1u8 } else { 2u8 };
            let stats = construct_sync_kgram(
                &blk.records,
                blk.n,
                blk.p,
                kg,
                u64::MAX,
                &mut st.any_sc,
                &mut st.any_rep,
            )
            .expect("sync ok");
            let t_c1 = Instant::now();
            st.any_rep.emit_1lane(&mut st.out);
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            record_anytime(
                acc,
                &stats,
                &st.any_rep,
                t0,
                t_c1,
                t_e1,
                cpu0,
                cpu1,
                collect_orbit,
            );
        }
        Arm::V4dTop3 => {
            let stats = construct_v4d_endpoint_direct7(
                &blk.records,
                blk.n,
                blk.p,
                true,
                &mut st.v4_sc,
                &mut st.v4_rep,
            )
            .expect("v4d ok");
            let t_c1 = Instant::now();
            if stats.declined {
                let (_a6a, _a6b, f, heads, cursors) = st.open.run_a6a_a6b_outq(
                    &blk.records,
                    blk.n as u32,
                    blk.p,
                    PROD_LIMIT,
                    &mut st.out,
                );
                let m = f.m as usize;
                let (bits, _) = st.open.wire_forward_outq(m, &heads, &cursors, &st.out[..]);
                let t_c2 = Instant::now();
                emit_fwd_4lane_online(
                    &mut st.open.edges[..m],
                    &st.open.extra,
                    &st.open.spelling,
                    &st.open.inline16,
                    &st.open.lens,
                    blk.n,
                    f.mark,
                    bits,
                    &mut st.lane_bufs,
                    &mut st.out,
                );
                let t_e1 = Instant::now();
                let cpu1 = thread_cpu_ns();
                acc.c_ns += t_c2.duration_since(t0).as_nanos() as u64;
                acc.e_ns += t_e1.duration_since(t_c2).as_nanos() as u64;
                acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
                acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
                acc.kept_rows += u64::from(f.m);
                acc.persist_bytes += st.open.persistent_bytes(m) as u64;
                acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(st.open.scratch_bytes());
            } else {
                consume_flat_c32_1lane(&st.v4_rep, &mut st.out);
                let t_e1 = Instant::now();
                let cpu1 = thread_cpu_ns();
                acc.c_ns += t_c1.duration_since(t0).as_nanos() as u64;
                acc.e_ns += t_e1.duration_since(t_c1).as_nanos() as u64;
                acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
                acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
                acc.pass1_ns += stats.timings.discover_ns;
                acc.build_ns += stats.timings.table_ns;
                acc.elim_ns += stats.timings.prop_ns;
                acc.kept_rows += st.v4_rep.edges.len() as u64;
                acc.persist_bytes += st.v4_rep.total_bytes() as u64;
                acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(stats.peak_scratch_bytes);
                if collect_orbit {
                    let (vis, dist, _u1v, u1b) = st.v4_rep.orbit_metrics();
                    acc.visits += vis;
                    acc.distinct_words += dist;
                    acc.u1_bytes += u1b;
                }
            }
        }
        Arm::AnytimeS0
        | Arm::AnytimeS2k
        | Arm::AnytimeS5k
        | Arm::AnytimeS10k
        | Arm::AnytimeS20k
        | Arm::AnytimeS40k
        | Arm::AnytimeLev8
        | Arm::AnytimeLev4
        | Arm::AnytimeLev2 => {
            let stop = match arm {
                Arm::AnytimeS0 => AnytimeStop::Steps(0),
                Arm::AnytimeS2k => AnytimeStop::Steps(2_000),
                Arm::AnytimeS5k => AnytimeStop::Steps(5_000),
                Arm::AnytimeS10k => AnytimeStop::Steps(10_000),
                Arm::AnytimeS20k => AnytimeStop::Steps(20_000),
                Arm::AnytimeS40k => AnytimeStop::Steps(40_000),
                Arm::AnytimeLev8 => AnytimeStop::Leverage(8, 1),
                Arm::AnytimeLev4 => AnytimeStop::Leverage(4, 1),
                Arm::AnytimeLev2 => AnytimeStop::Leverage(2, 1),
                _ => unreachable!(),
            };
            let stats = construct_anytime_prefix_suffix(
                &blk.records,
                blk.n,
                blk.p,
                stop,
                &mut st.any_sc,
                &mut st.any_rep,
            )
            .expect("anytime ok");
            let t_c1 = Instant::now();
            st.any_rep.emit_4lane(&mut st.lane_bufs, &mut st.out);
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            record_anytime(
                acc,
                &stats,
                &st.any_rep,
                t0,
                t_c1,
                t_e1,
                cpu0,
                cpu1,
                collect_orbit,
            );
        }
        Arm::BktAuxLev16
        | Arm::BktAuxLev8
        | Arm::BktAuxLev4
        | Arm::BktAuxLev3
        | Arm::BktAuxLev2
        | Arm::BktAuxLev15
        | Arm::BktAuxLev1 => {
            let (num, den) = match arm {
                Arm::BktAuxLev16 => (16, 1),
                Arm::BktAuxLev8 => (8, 1),
                Arm::BktAuxLev4 => (4, 1),
                Arm::BktAuxLev3 => (3, 1),
                Arm::BktAuxLev2 => (2, 1),
                Arm::BktAuxLev15 => (3, 2),
                Arm::BktAuxLev1 => (1, 1),
                _ => unreachable!(),
            };
            let stats = construct_bkt_aux(
                &blk.records,
                blk.n,
                blk.p,
                num,
                den,
                &mut st.any_sc,
                &mut st.any_rep,
            )
            .expect("bkt_aux ok");
            let t_c1 = Instant::now();
            st.any_rep.emit_4lane(&mut st.lane_bufs, &mut st.out);
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            record_anytime(
                acc,
                &stats,
                &st.any_rep,
                t0,
                t_c1,
                t_e1,
                cpu0,
                cpu1,
                collect_orbit,
            );
        }
        Arm::HybL32Lev64
        | Arm::HybL32Lev32
        | Arm::HybL16Lev32
        | Arm::HybL16Lev12
        | Arm::HybL16Lev4 => {
            let (lim, num, den) = match arm {
                Arm::HybL32Lev64 => (32, 64, 1),
                Arm::HybL32Lev32 => (32, 32, 1),
                Arm::HybL16Lev32 => (16, 32, 1),
                Arm::HybL16Lev12 => (16, 12, 1),
                Arm::HybL16Lev4 => (16, 4, 1),
                _ => unreachable!(),
            };
            let (stats, m, mark, bits) = construct_hybrid_open_bkt(
                &blk.records,
                blk.n,
                blk.p,
                lim,
                num,
                den,
                &mut st.any_sc,
                &mut st.open,
                &mut st.out,
            )
            .expect("hybrid ok");
            let t_c1 = Instant::now();
            emit_fwd_4lane_online(
                &mut st.open.edges[..m],
                &st.open.extra,
                &st.open.spelling,
                &st.open.inline16,
                &st.open.lens,
                blk.n,
                mark,
                bits,
                &mut st.lane_bufs,
                &mut st.out,
            );
            let t_e1 = Instant::now();
            let cpu1 = thread_cpu_ns();
            acc.c_ns += t_c1.duration_since(t0).as_nanos() as u64;
            acc.e_ns += t_e1.duration_since(t_c1).as_nanos() as u64;
            acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
            acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
            acc.pass1_ns += stats.pass1_ns;
            acc.build_ns += stats.build_ns;
            acc.elim_ns += stats.elim_ns;
            acc.mat_ns += stats.mat_ns;
            acc.nodes += stats.initial_nodes;
            acc.surviving += stats.surviving_nodes;
            acc.kept_rows += stats.kept_rows;
            acc.persist_bytes += st.open.persistent_bytes(m) as u64;
            acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(stats.peak_scratch_bytes);
            if stats.wide_edges {
                acc.wide_blocks += 1;
            }
            if collect_orbit {
                acc.visits += stats.kept_rows;
                acc.distinct_words += st.open.lens.len() as u64;
            }
        }
    }
    if verify {
        assert_eq!(
            st.out.as_slice(),
            blk.walked.as_slice(),
            "BYTE MISMATCH on arm={} n={} p={}",
            arm.name(),
            blk.n,
            blk.p
        );
    }
    black_box(&st.out);
}

#[allow(clippy::too_many_arguments)]
fn record_anytime(
    acc: &mut RunMetrics,
    stats: &AnytimeStats,
    rep: &AnytimeMap,
    t0: Instant,
    t_c1: Instant,
    t_e1: Instant,
    cpu0: u64,
    cpu1: u64,
    collect_orbit: bool,
) {
    acc.c_ns += t_c1.duration_since(t0).as_nanos() as u64;
    acc.e_ns += t_e1.duration_since(t_c1).as_nanos() as u64;
    acc.ce_wall_ns += t_e1.duration_since(t0).as_nanos() as u64;
    acc.ce_cpu_ns += cpu1.saturating_sub(cpu0);
    acc.pass1_ns += stats.pass1_ns;
    acc.build_ns += stats.build_ns;
    acc.elim_ns += stats.elim_ns;
    acc.mat_ns += stats.mat_ns;
    acc.steps += stats.steps;
    acc.nodes += stats.initial_nodes;
    acc.surviving += stats.surviving_nodes;
    acc.kept_rows += stats.kept_rows;
    acc.persist_bytes += rep.total_bytes() as u64;
    acc.peak_scratch_bytes = acc.peak_scratch_bytes.max(stats.peak_scratch_bytes);
    if stats.wide_edges {
        acc.wide_blocks += 1;
    }
    if collect_orbit {
        let (vis, dist, _u1v, u1b) = rep.orbit_metrics();
        acc.visits += vis;
        acc.distinct_words += dist;
        acc.u1_bytes += u1b;
    }
}

fn check_exact_on_block(blk: &BlockData, st: &mut RunnerState) {
    let stops = [
        AnytimeStop::Steps(0),
        AnytimeStop::Steps(1),
        AnytimeStop::Steps(3),
        AnytimeStop::ElimFrac(1, 2),
        AnytimeStop::Leverage(2, 1),
        AnytimeStop::AllButOrig,
    ];
    for stop in stops {
        construct_anytime_prefix_suffix(
            &blk.records,
            blk.n,
            blk.p,
            stop,
            &mut st.any_sc,
            &mut st.any_rep,
        )
        .expect("anytime ok");
        st.any_rep.emit_1lane(&mut st.out);
        assert_eq!(
            st.out, blk.walked,
            "anytime 1L mismatch stop={stop:?} n={}",
            blk.n
        );
        st.any_rep.emit_4lane(&mut st.lane_bufs, &mut st.out);
        assert_eq!(
            st.out, blk.walked,
            "anytime 4L mismatch stop={stop:?} n={}",
            blk.n
        );
    }
    for (num, den) in [(1000, 1), (4, 1), (2, 1), (1, 1), (0, 1)] {
        construct_bkt_aux(
            &blk.records,
            blk.n,
            blk.p,
            num,
            den,
            &mut st.any_sc,
            &mut st.any_rep,
        )
        .expect("bkt_aux ok");
        st.any_rep.emit_1lane(&mut st.out);
        assert_eq!(
            st.out, blk.walked,
            "bkt_aux 1L mismatch {num}/{den} n={}",
            blk.n
        );
        st.any_rep.emit_4lane(&mut st.lane_bufs, &mut st.out);
        assert_eq!(
            st.out, blk.walked,
            "bkt_aux 4L mismatch {num}/{den} n={}",
            blk.n
        );
    }
    for kg in [1u8, 2u8] {
        construct_sync_kgram(
            &blk.records,
            blk.n,
            blk.p,
            kg,
            u64::MAX,
            &mut st.any_sc,
            &mut st.any_rep,
        )
        .expect("sync ok");
        st.any_rep.emit_1lane(&mut st.out);
        assert_eq!(st.out, blk.walked, "sync_k{kg} 1L mismatch n={}", blk.n);
        st.any_rep.emit_4lane(&mut st.lane_bufs, &mut st.out);
        assert_eq!(st.out, blk.walked, "sync_k{kg} 4L mismatch n={}", blk.n);
    }
    for (lim, num, den) in [(16, 4, 1), (32, 2, 1), (4, 1, 1)] {
        let (_, m, mark, bits) = construct_hybrid_open_bkt(
            &blk.records,
            blk.n,
            blk.p,
            lim,
            num,
            den,
            &mut st.any_sc,
            &mut st.open,
            &mut st.out,
        )
        .expect("hybrid ok");
        emit_fwd(
            &st.open.edges[..m],
            &st.open.extra,
            &st.open.spelling,
            &st.open.inline16,
            &st.open.lens,
            blk.n,
            mark,
            bits,
            &mut st.out,
        );
        assert_eq!(st.out, blk.walked, "hybrid 1L mismatch n={}", blk.n);
        emit_fwd_4lane_online(
            &mut st.open.edges[..m],
            &st.open.extra,
            &st.open.spelling,
            &st.open.inline16,
            &st.open.lens,
            blk.n,
            mark,
            bits,
            &mut st.lane_bufs,
            &mut st.out,
        );
        assert_eq!(st.out, blk.walked, "hybrid 4L mismatch n={}", blk.n);
    }
    // Check Pass-1 2-regime width selector
    let (_, m, mark, bits, _) =
        construct_open_pass1_stop(&blk.records, blk.n, blk.p, &mut st.open, &mut st.out)
            .expect("open_pass1_stop ok");
    emit_fwd_4lane_online(
        &mut st.open.edges[..m],
        &st.open.extra,
        &st.open.spelling,
        &st.open.inline16,
        &st.open.lens,
        blk.n,
        mark,
        bits,
        &mut st.lane_bufs,
        &mut st.out,
    );
    assert_eq!(st.out, blk.walked, "open_pass1_stop mismatch n={}", blk.n);
}

fn run_exact(wiki_path: Option<&str>) {
    let mut st = RunnerState::default();

    // 1. Invalid inputs (3/3 rejected)
    assert!(construct_anytime_prefix_suffix(
        &[],
        0,
        0,
        AnytimeStop::Steps(0),
        &mut st.any_sc,
        &mut st.any_rep
    )
    .is_err());
    assert!(construct_bkt_aux(
        &[((b'a' as u16) << 8) | 1],
        1,
        1,
        2,
        1,
        &mut st.any_sc,
        &mut st.any_rep
    )
    .is_err());
    assert!(construct_hybrid_open_bkt(
        &[((b'a' as u16) << 8) | 1],
        MAX_BLOCK_N + 1,
        0,
        16,
        2,
        1,
        &mut st.any_sc,
        &mut st.open,
        &mut st.out
    )
    .is_err());
    println!("invalid_rejected: 3/3 PASS");

    // 2. Exhaustive binary BWT columns n = 1..=6 (642 cases)
    let mut bin_cases = 0usize;
    for n in 1..=6usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n)
                .map(|i| if (mask >> i) & 1 == 1 { b'b' } else { b'a' })
                .collect();
            for p in 0..n as u32 {
                let blk = block_from_column(&l, p);
                check_exact_on_block(&blk, &mut st);
                bin_cases += 1;
            }
        }
    }
    println!("exhaustive_binary_n1_6: {bin_cases}/{bin_cases} PASS");

    // 3. Exhaustive ternary columns n = 1..=5 (1,641 cases)
    let mut tern_cases = 0usize;
    for n in 1..=5usize {
        let total = 3usize.pow(n as u32);
        for mut code in 0..total {
            let mut l = Vec::with_capacity(n);
            for _ in 0..n {
                l.push(b'a' + (code % 3) as u8);
                code /= 3;
            }
            for p in 0..n as u32 {
                let blk = block_from_column(&l, p);
                check_exact_on_block(&blk, &mut st);
                tern_cases += 1;
            }
        }
    }
    println!("exhaustive_ternary_n1_5: {tern_cases}/{tern_cases} PASS");

    // 4. Synthetic spirals, periodic, multicycle, n=1, all-same, large spiral > CERTIFIED_WIDTH
    let syn_cols: Vec<(Vec<u8>, u32)> = vec![
        (vec![b'z'], 0),
        (vec![b'a'; 100], 37),
        (vec![b'a'; 35_000], 17_000),
        (
            {
                let mut v = vec![b'a'; 35_000];
                v[0] = b'b';
                v
            },
            0,
        ),
        (
            {
                let mut v = vec![b'a'; 1024];
                v[0] = b'b';
                v
            },
            512,
        ),
        (b"abababababab".to_vec(), 3),
        (b"abcabcabcabcabc".to_vec(), 7),
        (b"baaabbbcccaaa".to_vec(), 5),
    ];
    let mut syn_cases = 0usize;
    for (col, p) in syn_cols {
        let blk = block_from_column(&col, p);
        check_exact_on_block(&blk, &mut st);
        syn_cases += 1;
    }
    println!("synthetic_stress_spirals: {syn_cases}/{syn_cases} PASS");

    // 5. All 24 guard blocks
    let (g_runs, g_text, g_rand) = make_guard_corpora();
    let mut guard_ok = 0usize;
    for blks in [&g_runs, &g_text, &g_rand] {
        for blk in blks {
            check_exact_on_block(blk, &mut st);
            guard_ok += 1;
        }
    }
    println!("guards_exact: {guard_ok}/24 PASS");

    // 6. All 431 canonical Wikidata blocks (if given)
    if let Some(path) = wiki_path {
        let blocks = load_bz2_blocks(path, true);
        let mut ok = 0usize;
        for blk in &blocks {
            for arm in [
                Arm::OpenL24,
                Arm::OpenPass1Stop,
                Arm::SyncTop1g1L,
                Arm::SyncTop2g1L,
                Arm::AnytimeS0,
                Arm::AnytimeS5k,
                Arm::AnytimeLev4,
                Arm::BktAuxLev8,
                Arm::BktAuxLev3,
                Arm::HybL32Lev64,
                Arm::HybL16Lev12,
            ] {
                let mut acc = RunMetrics::default();
                run_arm_on_block(arm, blk, &mut st, false, true, &mut acc);
            }
            ok += 1;
        }
        println!("wikidata_all_blocks: {ok}/{} PASS", blocks.len());
    }
}

fn run_census(wiki_path: &str, split: &str) {
    let all = load_bz2_blocks(wiki_path, false);
    let admitted: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let slice: &[&BlockData] = match split {
        "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
        _ => &admitted[..],
    };
    let total_bytes: usize = slice.iter().map(|b| b.n).sum();
    println!(
        "# Census split={split} blocks={} total_bytes={total_bytes}",
        slice.len()
    );
    println!(
        "arm\tC_ms\tE_ms\tCE_ms\tCE_cpu_ms\tpass1_ms\tbld_ms\telim_ms\tmat_ms\tsteps\tnodes\tsurv\tkept_M\tvisits_M\twords\tu1_pct\tpers_MB\tscratch_KiB\twide_blks"
    );
    let mut st = RunnerState::default();
    for &arm in ALL_ARMS {
        let mut acc = RunMetrics::default();
        for blk in slice {
            run_arm_on_block(arm, blk, &mut st, true, true, &mut acc);
        }
        let u1_pct = 100.0 * (acc.u1_bytes as f64) / (total_bytes as f64);
        println!(
            "{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}\t{:.2}\t{:.2}\t{:.1}\t{}",
            arm.name(),
            acc.c_ns as f64 / 1e6,
            acc.e_ns as f64 / 1e6,
            acc.ce_wall_ns as f64 / 1e6,
            acc.ce_cpu_ns as f64 / 1e6,
            acc.pass1_ns as f64 / 1e6,
            acc.build_ns as f64 / 1e6,
            acc.elim_ns as f64 / 1e6,
            acc.mat_ns as f64 / 1e6,
            acc.steps,
            acc.nodes,
            acc.surviving,
            acc.kept_rows as f64 / 1e6,
            acc.visits as f64 / 1e6,
            acc.distinct_words,
            u1_pct,
            acc.persist_bytes as f64 / 1e6,
            acc.peak_scratch_bytes as f64 / 1024.0,
            acc.wide_blocks
        );
    }
}

fn flush_cache(buf: &mut [u8], seed: u8) {
    let mut sum = 0u8;
    for (i, b) in buf.iter_mut().step_by(64).enumerate() {
        *b = b.wrapping_add(seed).wrapping_add(i as u8);
        sum = sum.wrapping_add(*b);
    }
    black_box(sum);
}

fn run_bench(
    suite: &str,
    blocks: &[&BlockData],
    arms: &[Arm],
    repeats: usize,
    evict: bool,
    mut out_file: Option<&mut File>,
) {
    let mut st = RunnerState::default();
    let mut flush_buf = if evict {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };
    let mode = if evict { "EVICT64" } else { "WARM" };

    // Warmup + exactness check
    for &arm in arms {
        let mut acc = RunMetrics::default();
        for blk in blocks {
            run_arm_on_block(arm, blk, &mut st, false, true, &mut acc);
        }
    }

    let mut per_arm_cpu: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut per_arm_wall: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut per_arm_c: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut per_arm_e: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];

    for rep in 0..repeats {
        for rot in 0..arms.len() {
            let idx = (rep + rot) % arms.len();
            let arm = arms[idx];
            if evict {
                flush_cache(&mut flush_buf, (rep * 31 + idx) as u8);
            }
            let mut acc = RunMetrics::default();
            for blk in blocks {
                run_arm_on_block(arm, blk, &mut st, false, false, &mut acc);
            }
            let c_ms = acc.c_ns as f64 / 1e6;
            let e_ms = acc.e_ns as f64 / 1e6;
            let w_ms = acc.ce_wall_ns as f64 / 1e6;
            let cpu_ms = acc.ce_cpu_ns as f64 / 1e6;
            per_arm_c[idx].push(c_ms);
            per_arm_e[idx].push(e_ms);
            per_arm_wall[idx].push(w_ms);
            per_arm_cpu[idx].push(cpu_ms);
            if let Some(f) = out_file.as_deref_mut() {
                writeln!(
                    f,
                    "{suite}\t{mode}\t{rep}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}",
                    arm.name(),
                    c_ms,
                    e_ms,
                    w_ms,
                    cpu_ms,
                    acc.pass1_ns as f64 / 1e6,
                    acc.build_ns as f64 / 1e6,
                    acc.elim_ns as f64 / 1e6,
                    acc.mat_ns as f64 / 1e6,
                    acc.steps,
                    acc.kept_rows,
                    acc.persist_bytes,
                    acc.peak_scratch_bytes,
                    acc.wide_blocks
                )
                .unwrap();
            }
        }
    }

    println!(
        "# Summary suite={suite} mode={mode} blocks={} repeats={repeats}",
        blocks.len()
    );
    println!("arm\tmed_cpu_ms\tmin_cpu\tmax_cpu\tspread_cpu\tmed_wall_ms\tmed_C_ms\tmed_E_ms");
    for (i, &arm) in arms.iter().enumerate() {
        let mut cpu = per_arm_cpu[i].clone();
        let mut wall = per_arm_wall[i].clone();
        let mut cs = per_arm_c[i].clone();
        let mut es = per_arm_e[i].clone();
        cpu.sort_by(|a, b| a.total_cmp(b));
        wall.sort_by(|a, b| a.total_cmp(b));
        cs.sort_by(|a, b| a.total_cmp(b));
        es.sort_by(|a, b| a.total_cmp(b));
        let mid = cpu.len() / 2;
        let spread = if cpu[0] > 0.0 {
            cpu[cpu.len() - 1] / cpu[0]
        } else {
            0.0
        };
        println!(
            "{}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.2}\t{:.2}\t{:.2}",
            arm.name(),
            cpu[mid],
            cpu[0],
            cpu[cpu.len() - 1],
            spread,
            wall[mid],
            cs[mid],
            es[mid]
        );
    }
}

/// Measures per-block median CPU time across both ladders (Width-stratified OpenCore &
/// True Anytime Prefix-Suffix) and computes exact regret against offline per-block ideal stopping.
fn run_regret(wiki_path: &str, split: &str, out_tsv: Option<&str>) {
    let all = load_bz2_blocks(wiki_path, false);
    let admitted: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let slice: &[&BlockData] = match split {
        "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
        _ => &admitted[..],
    };

    let width_ladder = [
        Arm::OpenL128,
        Arm::OpenL64,
        Arm::OpenL32,
        Arm::OpenL24,
        Arm::CtrlOpen4L,
        Arm::OpenL12,
        Arm::OpenL8,
    ];
    let anytime_ladder = [
        Arm::AnytimeS0,
        Arm::AnytimeS2k,
        Arm::AnytimeS5k,
        Arm::AnytimeS10k,
        Arm::AnytimeS20k,
        Arm::AnytimeS40k,
        Arm::AnytimeLev8,
        Arm::AnytimeLev4,
        Arm::AnytimeLev2,
    ];

    let mut f = out_tsv.map(|p| {
        let mut file = File::create(p).expect("create regret tsv");
        writeln!(
            file,
            "ladder\tblock_idx\tn\tarm\tmed_cpu_us\tmed_wall_us\tkept_rows\tsteps\tpers_B"
        )
        .unwrap();
        file
    });

    let mut st = RunnerState::default();

    // Evaluate each ladder with 3 inner repeats per (block, arm) for median CPU time.
    for (ladder_name, arms, extra_rule) in [
        (
            "width_open",
            width_ladder.as_slice(),
            Some(Arm::OpenPass1Stop),
        ),
        ("anytime_bkt", anytime_ladder.as_slice(), None),
    ] {
        let mut oracle_sum = 0.0f64;
        let mut arm_sums = vec![0.0f64; arms.len()];
        let mut arm_matches = vec![0usize; arms.len()];
        let mut rule_sum = 0.0f64;
        let mut rule_regrets = Vec::new();
        let mut per_arm_regrets: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];

        for (bi, blk) in slice.iter().enumerate() {
            let mut best_cpu = f64::INFINITY;
            let mut best_idx = 0usize;
            let mut block_cpus = vec![0.0f64; arms.len()];

            for (ai, &arm) in arms.iter().enumerate() {
                let mut cpus = [0.0f64; 3];
                let mut walls = [0.0f64; 3];
                let mut last_kept = 0u64;
                let mut last_steps = 0u64;
                let mut last_pers = 0u64;
                for r in 0..3 {
                    let mut acc = RunMetrics::default();
                    run_arm_on_block(arm, blk, &mut st, false, r == 0, &mut acc);
                    cpus[r] = acc.ce_cpu_ns as f64 / 1e3;
                    walls[r] = acc.ce_wall_ns as f64 / 1e3;
                    last_kept = acc.kept_rows;
                    last_steps = acc.steps;
                    last_pers = acc.persist_bytes;
                }
                cpus.sort_by(|a, b| a.total_cmp(b));
                walls.sort_by(|a, b| a.total_cmp(b));
                let med_c = if cpus[1] > 0.0 { cpus[1] } else { walls[1] };
                block_cpus[ai] = med_c;
                arm_sums[ai] += med_c;
                if med_c < best_cpu {
                    best_cpu = med_c;
                    best_idx = ai;
                }
                if let Some(file) = f.as_mut() {
                    writeln!(
                        file,
                        "{ladder_name}\t{bi}\t{}\t{}\t{:.2}\t{:.2}\t{last_kept}\t{last_steps}\t{last_pers}",
                        blk.n,
                        arm.name(),
                        med_c,
                        walls[1]
                    )
                    .unwrap();
                }
            }
            oracle_sum += best_cpu;
            arm_matches[best_idx] += 1;
            for ai in 0..arms.len() {
                let reg = if best_cpu > 0.0 {
                    100.0 * (block_cpus[ai] - best_cpu) / best_cpu
                } else {
                    0.0
                };
                per_arm_regrets[ai].push(reg);
            }
            if let Some(rule_arm) = extra_rule {
                let mut cpus = [0.0f64; 3];
                let mut walls = [0.0f64; 3];
                let mut last_kept = 0u64;
                let mut last_pers = 0u64;
                for r in 0..3 {
                    let mut acc = RunMetrics::default();
                    run_arm_on_block(rule_arm, blk, &mut st, false, r == 0, &mut acc);
                    cpus[r] = acc.ce_cpu_ns as f64 / 1e3;
                    walls[r] = acc.ce_wall_ns as f64 / 1e3;
                    last_kept = acc.kept_rows;
                    last_pers = acc.persist_bytes;
                }
                cpus.sort_by(|a, b| a.total_cmp(b));
                walls.sort_by(|a, b| a.total_cmp(b));
                let med_c = if cpus[1] > 0.0 { cpus[1] } else { walls[1] };
                rule_sum += med_c;
                let reg = if best_cpu > 0.0 {
                    100.0 * (med_c - best_cpu) / best_cpu
                } else {
                    0.0
                };
                rule_regrets.push(reg);
                if let Some(file) = f.as_mut() {
                    writeln!(
                        file,
                        "{ladder_name}\t{bi}\t{}\t{}\t{:.2}\t{:.2}\t{last_kept}\t0\t{last_pers}",
                        blk.n,
                        rule_arm.name(),
                        med_c,
                        walls[1]
                    )
                    .unwrap();
                }
            }
        }

        println!(
            "# Regret summary ladder={ladder_name} split={split} blocks={} oracle_sum_ms={:.2}",
            slice.len(),
            oracle_sum / 1e3
        );
        println!("arm\tsum_ms\tagg_regret_pct\tp95_regret_pct\tmax_regret_pct\toracle_wins");
        for (ai, &arm) in arms.iter().enumerate() {
            let mut r = per_arm_regrets[ai].clone();
            r.sort_by(|a, b| a.total_cmp(b));
            let agg = 100.0 * (arm_sums[ai] - oracle_sum) / oracle_sum;
            let p95 = r[(r.len() * 95 / 100).min(r.len() - 1)];
            let max_r = r[r.len() - 1];
            println!(
                "{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}",
                arm.name(),
                arm_sums[ai] / 1e3,
                agg,
                p95,
                max_r,
                arm_matches[ai]
            );
        }
        if let Some(rule_arm) = extra_rule {
            rule_regrets.sort_by(|a, b| a.total_cmp(b));
            let agg = 100.0 * (rule_sum - oracle_sum) / oracle_sum;
            let p95 = rule_regrets[(rule_regrets.len() * 95 / 100).min(rule_regrets.len() - 1)];
            let max_r = rule_regrets[rule_regrets.len() - 1];
            println!(
                "{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t-",
                rule_arm.name(),
                rule_sum / 1e3,
                agg,
                p95,
                max_r
            );
        }
    }
}

fn create_raw_tsv(path: &str) -> File {
    let mut f = File::create(path).expect("create raw tsv");
    writeln!(
        f,
        "suite\tmode\trepeat\tarm\tc_ms\te_ms\tce_wall_ms\tce_cpu_ms\tpass1_ms\tbld_ms\telim_ms\tmat_ms\tsteps\tkept_rows\tpers_B\tpeak_scratch_B\twide_blks"
    )
    .unwrap();
    f
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: anytime-endpoint-induction <exact|census|bench|guards|regret> ...");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "exact" => {
            let wiki = args.get(2).map(|s| s.as_str());
            run_exact(wiki);
        }
        "census" => {
            let wiki = args.get(2).expect("need wikidata.bz2 path");
            let mut split = "train";
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--split" && i + 1 < args.len() {
                    split = &args[i + 1];
                    i += 2;
                } else {
                    i += 1;
                }
            }
            run_census(wiki, split);
        }
        "bench" => {
            let wiki = args.get(2).expect("need wikidata.bz2 path");
            let mut split = "heldout";
            let mut repeats = 7usize;
            let mut evict = false;
            let mut raw_tsv: Option<String> = None;
            let mut arms: Vec<Arm> = CONFIRM_ARMS.to_vec();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = &args[i + 1];
                        i += 2;
                    }
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--mode" => {
                        evict = args[i + 1].eq_ignore_ascii_case("evict64");
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--arms" => {
                        arms = args[i + 1]
                            .split(',')
                            .map(|s| Arm::from_name(s).unwrap_or_else(|| panic!("unknown arm {s}")))
                            .collect();
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let all = load_bz2_blocks(wiki, false);
            let admitted: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
            let slice: &[&BlockData] = match split {
                "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
                "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
                _ => &admitted[..],
            };
            let mut out_f = raw_tsv.as_deref().map(create_raw_tsv);
            run_bench(split, slice, &arms, repeats, evict, out_f.as_mut());
        }
        "guards" => {
            let mut repeats = 5usize;
            let mut raw_tsv: Option<String> = None;
            let mut arms: Vec<Arm> = vec![
                Arm::CtrlOpen4L,
                Arm::OpenL32,
                Arm::OpenL24,
                Arm::OpenPass1Stop,
                Arm::V4dTop3,
                Arm::AnytimeS0,
                Arm::AnytimeLev4,
                Arm::BktAuxLev3,
                Arm::HybL32Lev64,
                Arm::HybL16Lev12,
            ];
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--arms" => {
                        arms = args[i + 1]
                            .split(',')
                            .map(|s| Arm::from_name(s).unwrap_or_else(|| panic!("unknown arm {s}")))
                            .collect();
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let (g_runs, g_text, g_rand) = make_guard_corpora();
            let r_ref: Vec<&BlockData> = g_runs.iter().collect();
            let t_ref: Vec<&BlockData> = g_text.iter().collect();
            let rnd_ref: Vec<&BlockData> = g_rand.iter().collect();
            let mut out_f = raw_tsv.as_deref().map(create_raw_tsv);
            run_bench("guard_runs", &r_ref, &arms, repeats, false, out_f.as_mut());
            run_bench("guard_text", &t_ref, &arms, repeats, false, out_f.as_mut());
            run_bench(
                "guard_random",
                &rnd_ref,
                &arms,
                repeats,
                false,
                out_f.as_mut(),
            );
        }
        "regret" => {
            let wiki = args.get(2).expect("need wikidata.bz2 path");
            let mut split = "heldout";
            let mut out_tsv: Option<String> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = &args[i + 1];
                        i += 2;
                    }
                    "--out-tsv" => {
                        out_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            run_regret(wiki, split, out_tsv.as_deref());
        }
        other => {
            eprintln!("unknown command: {other}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_small_and_guards() {
        run_exact(None);
    }
}
