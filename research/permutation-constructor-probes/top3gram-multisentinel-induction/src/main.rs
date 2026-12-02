#![forbid(unsafe_code)]
//! Standalone constructor-golf probe for `top_3gram_flat_c32_1lane` (`v5`: Multi-Sentinel
//! K-Lane L2-Resident SoA Endpoint Induction).
//!
//! Draws on `research/permutation-constructor-probes/top3gram-flat-c32` for bit-identical
//! in-binary controls (`ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4d_endpoint_direct7`)
//! and guard corpora.
//!
//! Usage:
//!   top3gram-multisentinel-induction exact [WIKIDATA.bz2]
//!   top3gram-multisentinel-induction census WIKIDATA.bz2 [--split train|heldout] [--arms ...]
//!   top3gram-multisentinel-induction bench WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--arms ...] [--raw-tsv PATH]
//!   top3gram-multisentinel-induction guards [--repeats N] [--arms ...] [--raw-tsv PATH]

#[path = "../../top3gram-flat-c32/src/constructors.rs"]
mod constructors;
#[allow(dead_code)]
#[path = "../../top3gram-flat-c32/src/endpoint_ind.rs"]
mod endpoint_ind;
#[allow(dead_code)]
#[path = "../../top3gram-flat-c32/src/endpoint_v4b.rs"]
mod endpoint_v4b;
#[allow(dead_code)]
#[path = "../../top3gram-flat-c32/src/endpoint_v4c.rs"]
mod endpoint_v4c;
#[allow(dead_code)]
#[path = "../../top3gram-flat-c32/src/open_core.rs"]
mod open_core;

mod v5_fast;
mod v5_multisentinel;
mod v5_opt;

use constructors::{
    construct_v0_fl_chase, construct_v2_back_trie_mlp4, consume_flat_c32_1lane, ConstructScratch,
    FlatSpanMap, PhaseTimings,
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
use v5_fast::{construct_v5e_reg_soa, construct_v5f_u128_inline, V5FastScratch};
use v5_multisentinel::{
    construct_v5a_soa_k1, construct_v5b_ms_k2, construct_v5c_ms_k4, construct_v5d_ms_k8, V5Scratch,
};
use v5_opt::{construct_v5g_opt_soa, construct_v5h_fused_surgical, V5OptScratch};

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

use std::os::unix::fs::FileExt;

/// Safe nanosecond thread CPU timer via Linux `/proc/thread-self/schedstat` field 0 (`pread`).
struct SchedClock {
    file: File,
    buf: [u8; 64],
}

impl SchedClock {
    fn new() -> Self {
        let file =
            File::open("/proc/thread-self/schedstat").expect("open /proc/thread-self/schedstat");
        Self {
            file,
            buf: [0u8; 64],
        }
    }

    #[inline(always)]
    fn ns(&mut self) -> u64 {
        let n = self
            .file
            .read_at(&mut self.buf, 0)
            .expect("pread schedstat");
        let mut v = 0u64;
        for &b in &self.buf[..n] {
            if b.is_ascii_digit() {
                v = v * 10 + u64::from(b - b'0');
            } else {
                break;
            }
        }
        v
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

    for (name, pat, len) in [
        ("periodic_abac256", &b"abac"[..], 1024usize),
        ("periodic_aaab512", &b"aaab"[..], 2048),
        ("periodic_aba300", &b"aba"[..], 900),
        ("periodic_ab500", &b"ab"[..], 1000),
    ] {
        let text: Vec<u8> = pat.iter().copied().cycle().take(len).collect();
        let (l, p) = forward_bwt(&text);
        v.push((name, block_from_column(&l, p)));
    }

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

    let mc64: Vec<u8> = (0..64).map(|i| b'a' + ((i * 7 + 3) % 13) as u8).collect();
    v.push(("non_bwt_multicycle_64", block_from_column(&mc64, 19)));

    let mc4k: Vec<u8> = (0..4096).map(|i| ((i * 31 + 17) % 53) as u8 + 33).collect();
    v.push(("non_bwt_multicycle_4k", block_from_column(&mc4k, 511)));

    let debruijn = b"0000001000011000101000111001001011001101001111010101110110111111";
    let (l, p) = forward_bwt(debruijn);
    v.push(("debruijn_2_6", block_from_column(&l, p)));

    v
}

/// Deterministic guard corpora matching `top3gram-flat-c32/src/main.rs` bit-for-bit.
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    CtrlOpen4L,
    V2BackTrieMlp4,
    V4dEndpointDirect7,
    V5aSoaK1,
    V5bMsK2,
    V5cMsK4,
    V5dMsK8,
    V5eRegSoa,
    V5fU128Inline,
    V5gOptSoa,
    V5hFusedSurgical,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpen4L => "ctrl_open_fwd_4lane",
            Arm::V2BackTrieMlp4 => "v2_back_trie_mlp4",
            Arm::V4dEndpointDirect7 => "v4d_endpoint_direct7",
            Arm::V5aSoaK1 => "v5a_soa_k1",
            Arm::V5bMsK2 => "v5b_ms_k2",
            Arm::V5cMsK4 => "v5c_ms_k4",
            Arm::V5dMsK8 => "v5d_ms_k8",
            Arm::V5eRegSoa => "v5e_reg_soa",
            Arm::V5fU128Inline => "v5f_u128_inline",
            Arm::V5gOptSoa => "v5g_opt_soa",
            Arm::V5hFusedSurgical => "v5h_fused_surgical",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        match s {
            "ctrl_open_fwd_4lane" | "ctrl4" => Some(Arm::CtrlOpen4L),
            "v2_back_trie_mlp4" | "v2" => Some(Arm::V2BackTrieMlp4),
            "v4d_endpoint_direct7" | "v4d" => Some(Arm::V4dEndpointDirect7),
            "v5a_soa_k1" | "v5a" => Some(Arm::V5aSoaK1),
            "v5b_ms_k2" | "v5b" => Some(Arm::V5bMsK2),
            "v5c_ms_k4" | "v5c" => Some(Arm::V5cMsK4),
            "v5d_ms_k8" | "v5d" => Some(Arm::V5dMsK8),
            "v5e_reg_soa" | "v5e" => Some(Arm::V5eRegSoa),
            "v5f_u128_inline" | "v5f" => Some(Arm::V5fU128Inline),
            "v5g_opt_soa" | "v5g" => Some(Arm::V5gOptSoa),
            "v5h_fused_surgical" | "v5h" => Some(Arm::V5hFusedSurgical),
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
    elim_ns: u64,
    mat_ns: u64,
    struct_bytes: usize,
    dict_bytes: usize,
    peak_scratch_sum: usize,
    peak_scratch_max: usize,
    peak_cap_max: usize,
    visits: u64,
    distinct_words: u64,
    declined_blks: usize,
    wide_blks: usize,
    steps: u64,
    rules: u64,
    surviving: u64,
    spirals: u64,
}

fn open_core_rep_bytes(core: &OpenCore, m: usize, wide: bool) -> (usize, usize) {
    let struct_b = m * 4 + if wide { m * 4 } else { 0 };
    let dict_b = core.inline16.len() * 16 + core.lens.len() + core.spelling.len();
    (struct_b, dict_b)
}

#[allow(clippy::too_many_arguments)]
fn run_arm_pass(
    arm: Arm,
    blocks: &[&BlockData],
    enforce_guard: bool,
    clk: &mut SchedClock,
    core: &mut OpenCore,
    lane_bufs: &mut [Vec<u8>; 4],
    scratch_v4: &mut ConstructScratch,
    scratch_v5: &mut V5Scratch,
    scratch_v5f: &mut V5FastScratch,
    scratch_v5o: &mut V5OptScratch,
    rep: &mut FlatSpanMap,
    out: &mut Vec<u8>,
    collect_metrics: bool,
) -> PassResult {
    let mut pr = PassResult::default();
    for b in blocks {
        if arm == Arm::CtrlOpen4L {
            let cpu0 = clk.ns();
            let w0 = Instant::now();
            let (a6a_ns, a6b_ns, f, heads, cursors) =
                core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
            let t_w0 = Instant::now();
            let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
            let t_w1 = Instant::now();
            let cpu1 = clk.ns();

            let e_w0 = Instant::now();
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
            let e_w1 = Instant::now();
            let cpu2 = clk.ns();
            black_box(out.as_slice());

            pr.c_cpu_ns += cpu1.saturating_sub(cpu0);
            pr.e_cpu_ns += cpu2.saturating_sub(cpu1);
            pr.c_wall_ns += t_w1.duration_since(w0).as_nanos() as u64;
            pr.e_wall_ns += e_w1.duration_since(e_w0).as_nanos() as u64;
            pr.timings.discover_ns += a6a_ns;
            pr.timings.table_ns += a6b_ns;
            pr.timings.prop_ns += t_w1.duration_since(t_w0).as_nanos() as u64;
            pr.timings.emit_ns += e_w1.duration_since(e_w0).as_nanos() as u64;
            if collect_metrics {
                let (sb, db) = open_core_rep_bytes(core, f.m as usize, wide);
                pr.struct_bytes += sb;
                pr.dict_bytes += db;
                let pk = core.bands.len() * 8 + f.m as usize * 4;
                pr.peak_scratch_sum += pk;
                pr.peak_scratch_max = pr.peak_scratch_max.max(pk);
                if wide {
                    pr.wide_blks += 1;
                }
            }
            continue;
        }

        let cpu0 = clk.ns();
        let c_w0 = Instant::now();
        let st = match arm {
            Arm::V2BackTrieMlp4 => {
                construct_v2_back_trie_mlp4(&b.records, b.n, b.p, enforce_guard, scratch_v4, rep)
                    .unwrap()
            }
            Arm::V4dEndpointDirect7 => {
                construct_v4d_endpoint_direct7(&b.records, b.n, b.p, enforce_guard, scratch_v4, rep)
                    .unwrap()
            }
            Arm::V5aSoaK1 => {
                construct_v5a_soa_k1(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep).unwrap()
            }
            Arm::V5bMsK2 => {
                construct_v5b_ms_k2(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep).unwrap()
            }
            Arm::V5cMsK4 => {
                construct_v5c_ms_k4(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep).unwrap()
            }
            Arm::V5dMsK8 => {
                construct_v5d_ms_k8(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep).unwrap()
            }
            Arm::V5eRegSoa => {
                construct_v5e_reg_soa(&b.records, b.n, b.p, enforce_guard, scratch_v5f, rep)
                    .unwrap()
            }
            Arm::V5fU128Inline => {
                construct_v5f_u128_inline(&b.records, b.n, b.p, enforce_guard, scratch_v5f, rep)
                    .unwrap()
            }
            Arm::V5gOptSoa => {
                construct_v5g_opt_soa(&b.records, b.n, b.p, enforce_guard, scratch_v5o, rep)
                    .unwrap()
            }
            Arm::V5hFusedSurgical => {
                construct_v5h_fused_surgical(&b.records, b.n, b.p, enforce_guard, scratch_v5o, rep)
                    .unwrap()
            }
            Arm::CtrlOpen4L => unreachable!(),
        };

        if st.declined {
            let (a6a_ns, a6b_ns, f, heads, cursors) =
                core.run_a6a_a6b_outq(&b.records, b.n as u32, b.p, PROD_LIMIT, out);
            let t_w0 = Instant::now();
            let (bits, _wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
            let c_w1 = Instant::now();
            let cpu1 = clk.ns();

            let e_w0 = Instant::now();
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
            let e_w1 = Instant::now();
            let cpu2 = clk.ns();
            black_box(out.as_slice());

            pr.declined_blks += 1;
            pr.c_cpu_ns += cpu1.saturating_sub(cpu0);
            pr.e_cpu_ns += cpu2.saturating_sub(cpu1);
            pr.c_wall_ns += c_w1.duration_since(c_w0).as_nanos() as u64;
            pr.e_wall_ns += e_w1.duration_since(e_w0).as_nanos() as u64;
            pr.timings.discover_ns += st.timings.discover_ns + a6a_ns;
            pr.timings.table_ns += a6b_ns;
            pr.timings.prop_ns += c_w1.duration_since(t_w0).as_nanos() as u64;
            pr.timings.emit_ns += e_w1.duration_since(e_w0).as_nanos() as u64;
            let open_pk = core.bands.len() * 8 + f.m as usize * 4;
            pr.peak_scratch_sum += st.peak_scratch_bytes.max(open_pk);
            continue;
        }

        let c_w1 = Instant::now();
        let cpu1 = clk.ns();
        let e_w0 = Instant::now();
        consume_flat_c32_1lane(rep, out);
        let e_w1 = Instant::now();
        let cpu2 = clk.ns();
        black_box(out.as_slice());

        pr.c_cpu_ns += cpu1.saturating_sub(cpu0);
        pr.e_cpu_ns += cpu2.saturating_sub(cpu1);
        pr.c_wall_ns += c_w1.duration_since(c_w0).as_nanos() as u64;
        pr.e_wall_ns += e_w1.duration_since(e_w0).as_nanos() as u64;
        pr.timings.discover_ns += st.timings.discover_ns;
        pr.timings.table_ns += st.timings.table_ns;
        pr.timings.prop_ns += st.timings.prop_ns;
        pr.timings.pad_ns += st.timings.pad_ns;
        pr.timings.emit_ns += e_w1.duration_since(e_w0).as_nanos() as u64;

        match arm {
            Arm::V4dEndpointDirect7 => {
                pr.elim_ns += scratch_v4.v4b.last_detail.elim_ns;
                pr.mat_ns += scratch_v4.v4b.last_detail.mat_ns;
                pr.peak_cap_max = pr
                    .peak_cap_max
                    .max(scratch_v4.v4b.last_detail.peak_scratch_cap_bytes);
            }
            Arm::V5aSoaK1 | Arm::V5bMsK2 | Arm::V5cMsK4 | Arm::V5dMsK8 => {
                pr.elim_ns += scratch_v5.last_detail.elim_ns;
                pr.mat_ns += scratch_v5.last_detail.mat_ns;
                pr.peak_cap_max = pr
                    .peak_cap_max
                    .max(scratch_v5.last_detail.peak_scratch_cap_bytes);
            }
            Arm::V5eRegSoa | Arm::V5fU128Inline => {
                pr.elim_ns += scratch_v5f.last_detail.elim_ns;
                pr.mat_ns += scratch_v5f.last_detail.mat_ns;
                pr.peak_cap_max = pr
                    .peak_cap_max
                    .max(scratch_v5f.last_detail.peak_scratch_cap_bytes);
            }
            Arm::V5gOptSoa | Arm::V5hFusedSurgical => {
                pr.elim_ns += scratch_v5o.last_detail.elim_ns;
                pr.mat_ns += scratch_v5o.last_detail.mat_ns;
                pr.peak_cap_max = pr
                    .peak_cap_max
                    .max(scratch_v5o.last_detail.peak_scratch_cap_bytes);
            }
            _ => {}
        }

        pr.steps += st.singleton_steps;
        pr.rules += st.multi_nodes;
        pr.surviving += st.pieces;
        pr.spirals += st.levels;
        pr.peak_scratch_sum += st.peak_scratch_bytes;
        pr.peak_scratch_max = pr.peak_scratch_max.max(st.peak_scratch_bytes);
        if collect_metrics {
            pr.visits += rep.edges.len() as u64;
            pr.struct_bytes += rep.struct_bytes();
            pr.dict_bytes += rep.dict_bytes();
            pr.distinct_words += rep.spans.len() as u64;
            if !rep.extra.is_empty() {
                pr.wide_blks += 1;
            }
        }
    }
    pr
}

fn check_rep_parity(got: &FlatSpanMap, want: &FlatSpanMap, label: &str) {
    assert_eq!(got.n, want.n, "{label}: n");
    assert_eq!(got.mark, want.mark, "{label}: mark");
    assert_eq!(got.l3, want.l3, "{label}: l3");
    assert_eq!(got.r3, want.r3, "{label}: r3");
    assert_eq!(got.edges.len(), want.edges.len(), "{label}: m");
    let m = want.edges.len();
    let got_mask = (1u32 << got.bits) - 1;
    let want_mask = (1u32 << want.bits) - 1;
    let got_wide = !got.extra.is_empty();
    let want_wide = !want.extra.is_empty();
    for a in 0..m {
        let (ga, gc) = if got_wide {
            (got.edges[a], got.extra[a] as usize)
        } else {
            (got.edges[a] & got_mask, (got.edges[a] >> got.bits) as usize)
        };
        let (wa, wc) = if want_wide {
            (want.edges[a], want.extra[a] as usize)
        } else {
            (
                want.edges[a] & want_mask,
                (want.edges[a] >> want.bits) as usize,
            )
        };
        assert_eq!(ga, wa, "{label}: next_anchor mismatch at anchor {a}");
        let gsp = got.spans[gc];
        let gs = gsp as u32 as usize;
        let gl = (gsp >> 32) as usize;
        let wsp = want.spans[wc];
        let ws = wsp as u32 as usize;
        let wl = (wsp >> 32) as usize;
        assert_eq!(
            &got.spelling[gs..gs + gl],
            &want.spelling[ws..ws + wl],
            "{label}: word mismatch at anchor {a}"
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn check_all_v5_on_block(
    b: &BlockData,
    enforce_guard: bool,
    label: &str,
    scratch_v4: &mut ConstructScratch,
    scratch_v5: &mut V5Scratch,
    scratch_v5f: &mut V5FastScratch,
    scratch_v5o: &mut V5OptScratch,
    rep_ref: &mut FlatSpanMap,
    rep_got: &mut FlatSpanMap,
    out: &mut Vec<u8>,
) {
    let st_ref =
        construct_v0_fl_chase(&b.records, b.n, b.p, enforce_guard, scratch_v4, rep_ref).unwrap();
    for arm in [
        Arm::V5aSoaK1,
        Arm::V5bMsK2,
        Arm::V5cMsK4,
        Arm::V5dMsK8,
        Arm::V5eRegSoa,
        Arm::V5fU128Inline,
        Arm::V5gOptSoa,
        Arm::V5hFusedSurgical,
    ] {
        let st_got = match arm {
            Arm::V5aSoaK1 => {
                construct_v5a_soa_k1(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep_got)
                    .unwrap()
            }
            Arm::V5bMsK2 => {
                construct_v5b_ms_k2(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep_got)
                    .unwrap()
            }
            Arm::V5cMsK4 => {
                construct_v5c_ms_k4(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep_got)
                    .unwrap()
            }
            Arm::V5dMsK8 => {
                construct_v5d_ms_k8(&b.records, b.n, b.p, enforce_guard, scratch_v5, rep_got)
                    .unwrap()
            }
            Arm::V5eRegSoa => {
                construct_v5e_reg_soa(&b.records, b.n, b.p, enforce_guard, scratch_v5f, rep_got)
                    .unwrap()
            }
            Arm::V5fU128Inline => {
                construct_v5f_u128_inline(&b.records, b.n, b.p, enforce_guard, scratch_v5f, rep_got)
                    .unwrap()
            }
            Arm::V5gOptSoa => {
                construct_v5g_opt_soa(&b.records, b.n, b.p, enforce_guard, scratch_v5o, rep_got)
                    .unwrap()
            }
            Arm::V5hFusedSurgical => construct_v5h_fused_surgical(
                &b.records,
                b.n,
                b.p,
                enforce_guard,
                scratch_v5o,
                rep_got,
            )
            .unwrap(),
            _ => unreachable!(),
        };
        assert_eq!(
            st_got.declined,
            st_ref.declined,
            "{label}/{}: declined mismatch",
            arm.name()
        );
        if !st_ref.declined {
            check_rep_parity(rep_got, rep_ref, &format!("{label}/{}", arm.name()));
            consume_flat_c32_1lane(rep_got, out);
            assert_eq!(
                out.as_slice(),
                b.walked.as_slice(),
                "{label}/{}: walked replay mismatch",
                arm.name()
            );
        }
    }
}

fn cmd_exact(wikidata_path: Option<&str>) {
    let mut s4 = ConstructScratch::default();
    let mut s5 = V5Scratch::default();
    let mut s5f = V5FastScratch::default();
    let mut s5o = V5OptScratch::default();
    let mut rep_ref = FlatSpanMap::default();
    let mut rep_got = FlatSpanMap::default();
    let mut out = Vec::new();

    let invalid_cases: [(&str, Vec<u16>, usize, u32); 3] = [
        ("n0", vec![], 0, 0),
        ("orig_oob", vec![(u16::from(b'a') << 8) | 1], 1, 1),
        ("len_mismatch", vec![(u16::from(b'a') << 8) | 2], 3, 0),
    ];
    for (name, recs, n, p) in &invalid_cases {
        for arm in [
            Arm::V5aSoaK1,
            Arm::V5bMsK2,
            Arm::V5cMsK4,
            Arm::V5dMsK8,
            Arm::V5eRegSoa,
            Arm::V5fU128Inline,
            Arm::V5gOptSoa,
            Arm::V5hFusedSurgical,
        ] {
            let res = match arm {
                Arm::V5aSoaK1 => construct_v5a_soa_k1(recs, *n, *p, false, &mut s5, &mut rep_got),
                Arm::V5bMsK2 => construct_v5b_ms_k2(recs, *n, *p, false, &mut s5, &mut rep_got),
                Arm::V5cMsK4 => construct_v5c_ms_k4(recs, *n, *p, false, &mut s5, &mut rep_got),
                Arm::V5dMsK8 => construct_v5d_ms_k8(recs, *n, *p, false, &mut s5, &mut rep_got),
                Arm::V5eRegSoa => {
                    construct_v5e_reg_soa(recs, *n, *p, false, &mut s5f, &mut rep_got)
                }
                Arm::V5fU128Inline => {
                    construct_v5f_u128_inline(recs, *n, *p, false, &mut s5f, &mut rep_got)
                }
                Arm::V5gOptSoa => {
                    construct_v5g_opt_soa(recs, *n, *p, false, &mut s5o, &mut rep_got)
                }
                Arm::V5hFusedSurgical => {
                    construct_v5h_fused_surgical(recs, *n, *p, false, &mut s5o, &mut rep_got)
                }
                _ => unreachable!(),
            };
            assert!(res.is_err(), "invalid {name}/{} must fail", arm.name());
        }
    }
    println!("invalid_inputs: 3/3 rejected across 8 v5 arms (PASS)");

    fn next_perm(a: &mut [u8]) -> bool {
        let n = a.len();
        if n < 2 {
            return false;
        }
        let mut i = n - 2;
        while a[i] >= a[i + 1] {
            if i == 0 {
                return false;
            }
            i -= 1;
        }
        let mut j = n - 1;
        while a[j] <= a[i] {
            j -= 1;
        }
        a.swap(i, j);
        a[i + 1..].reverse();
        true
    }
    let mut exh_n = 0usize;
    for n in 1..=6usize {
        let mut col: Vec<u8> = (0..n as u8).collect();
        loop {
            for p in 0..n as u32 {
                let b = block_from_column(&col, p);
                check_all_v5_on_block(
                    &b,
                    false,
                    &format!("exh_n{n}_p{p}"),
                    &mut s4,
                    &mut s5,
                    &mut s5f,
                    &mut s5o,
                    &mut rep_ref,
                    &mut rep_got,
                    &mut out,
                );
                exh_n += 1;
            }
            if !next_perm(&mut col) {
                break;
            }
        }
    }
    println!("exhaustive_perm_n1_6: {exh_n}/{exh_n} PASS (all 8 v5 arms)");

    let mut bin_n = 0usize;
    for n in 1..=6usize {
        for mask in 0..(1usize << n) {
            let col: Vec<u8> = (0..n)
                .map(|i| if (mask >> i) & 1 != 0 { b'b' } else { b'a' })
                .collect();
            for p in 0..n as u32 {
                let b = block_from_column(&col, p);
                check_all_v5_on_block(
                    &b,
                    false,
                    &format!("bin_n{n}_m{mask}_p{p}"),
                    &mut s4,
                    &mut s5,
                    &mut s5f,
                    &mut s5o,
                    &mut rep_ref,
                    &mut rep_got,
                    &mut out,
                );
                bin_n += 1;
            }
        }
    }
    println!("exhaustive_binary_n1_6: {bin_n}/{bin_n} PASS (all 8 v5 arms)");

    let synth = make_synthetic_suite();
    for (name, b) in &synth {
        check_all_v5_on_block(
            b,
            false,
            name,
            &mut s4,
            &mut s5,
            &mut s5f,
            &mut s5o,
            &mut rep_ref,
            &mut rep_got,
            &mut out,
        );
    }
    println!("synthetic_multicycle: {}/{} PASS", synth.len(), synth.len());

    let (gr, gt, grand) = make_guard_corpora();
    let mut g_cnt = 0usize;
    for (tag, list) in [
        ("guard_runs", &gr),
        ("guard_text", &gt),
        ("guard_rand", &grand),
    ] {
        for (i, b) in list.iter().enumerate() {
            check_all_v5_on_block(
                b,
                true,
                &format!("{tag}_{i}_g1"),
                &mut s4,
                &mut s5,
                &mut s5f,
                &mut s5o,
                &mut rep_ref,
                &mut rep_got,
                &mut out,
            );
            check_all_v5_on_block(
                b,
                false,
                &format!("{tag}_{i}_g0"),
                &mut s4,
                &mut s5,
                &mut s5f,
                &mut s5o,
                &mut rep_ref,
                &mut rep_got,
                &mut out,
            );
            g_cnt += 1;
        }
    }
    println!("guards: {g_cnt}/{g_cnt} PASS (enforce_guard true & false)");

    if let Some(path) = wikidata_path {
        let blocks = load_bz2_blocks(path, true);
        let mut adm = 0usize;
        let mut non_adm = 0usize;
        for (i, b) in blocks.iter().enumerate() {
            let eg = b.admitted;
            if b.admitted {
                adm += 1;
            } else {
                non_adm += 1;
            }
            check_all_v5_on_block(
                b,
                eg,
                &format!("wiki_{i}"),
                &mut s4,
                &mut s5,
                &mut s5f,
                &mut s5o,
                &mut rep_ref,
                &mut rep_got,
                &mut out,
            );
        }
        println!(
            "wikidata: {}/{} PASS ({adm} admitted, {non_adm} forced non-admitted, 0 mismatches)",
            blocks.len(),
            blocks.len()
        );
    }
}

fn flush_caches(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    black_box(acc);
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn cmd_census(wikidata_path: &str, split: &str, limit: Option<usize>, arms: &[Arm]) {
    let all = load_bz2_blocks(wikidata_path, false);
    let admitted: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let full_slice: &[&BlockData] = match split {
        "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
        _ => panic!("unknown split {split}"),
    };
    let slice = match limit {
        Some(k) => &full_slice[..k.min(full_slice.len())],
        None => full_slice,
    };
    let n_blks = slice.len();
    let tot_bytes: usize = slice.iter().map(|b| b.n).sum();
    println!(
        "# census split={split} blocks={n_blks} total_bytes={tot_bytes} ({:.2} MB)",
        tot_bytes as f64 / 1e6
    );
    println!(
        "{:<22} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>10} {:>10} {:>9} {:>9} {:>9}",
        "arm",
        "C_cpu",
        "E_cpu",
        "CE_cpu",
        "disc",
        "tbl",
        "elim",
        "mat",
        "steps",
        "rules",
        "tot_MB",
        "pk_KiB",
        "cap_KiB"
    );

    let mut clk = SchedClock::new();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut s4 = ConstructScratch::default();
    let mut s5 = V5Scratch::default();
    let mut s5f = V5FastScratch::default();
    let mut s5o = V5OptScratch::default();
    let mut rep = FlatSpanMap::default();
    let mut out = Vec::new();

    if limit.is_none() {
        let _ = run_arm_pass(
            arms[0],
            slice,
            true,
            &mut clk,
            &mut core,
            &mut lane_bufs,
            &mut s4,
            &mut s5,
            &mut s5f,
            &mut s5o,
            &mut rep,
            &mut out,
            false,
        );
    }

    for &arm in arms {
        let pr = run_arm_pass(
            arm,
            slice,
            true,
            &mut clk,
            &mut core,
            &mut lane_bufs,
            &mut s4,
            &mut s5,
            &mut s5f,
            &mut s5o,
            &mut rep,
            &mut out,
            true,
        );
        let c_ms = pr.c_cpu_ns as f64 / 1e6;
        let e_ms = pr.e_cpu_ns as f64 / 1e6;
        println!(
            "{:<22} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>10} {:>10} {:>9.2} {:>9.1} {:>9.1}",
            arm.name(),
            c_ms,
            e_ms,
            c_ms + e_ms,
            pr.timings.discover_ns as f64 / 1e6,
            pr.timings.table_ns as f64 / 1e6,
            pr.elim_ns as f64 / 1e6,
            pr.mat_ns as f64 / 1e6,
            pr.steps,
            pr.rules,
            (pr.struct_bytes + pr.dict_bytes) as f64 / 1e6,
            pr.peak_scratch_sum as f64 / (n_blks as f64 * 1024.0),
            pr.peak_cap_max as f64 / 1024.0,
        );
    }
}

fn cmd_bench(
    wikidata_path: &str,
    split: &str,
    repeats: usize,
    arms: &[Arm],
    raw_tsv: Option<&str>,
) {
    let all = load_bz2_blocks(wikidata_path, false);
    let admitted: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let slice: &[&BlockData] = match split {
        "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
        _ => panic!("unknown split {split}"),
    };
    let n_blks = slice.len();
    let mut raw_file = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw tsv");
        writeln!(
            f,
            "mode\trepeat\tarm\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tc_wall_ms\te_wall_ms\tce_wall_ms\tdisc_ms\ttbl_ms\telim_ms\tmat_ms\ttot_bytes\tpk_avg_kib\tpk_max_kib\tcap_max_kib\tsteps\trules\tsurviving\tspirals\tdeclined"
        )
        .unwrap();
        f
    });

    let mut clk = SchedClock::new();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut s4 = ConstructScratch::default();
    let mut s5 = V5Scratch::default();
    let mut s5f = V5FastScratch::default();
    let mut s5o = V5OptScratch::default();
    let mut rep = FlatSpanMap::default();
    let mut out = Vec::new();
    let mut flush_buf = vec![0u8; FLUSH_BYTES];

    for &arm in arms {
        let _ = run_arm_pass(
            arm,
            slice,
            true,
            &mut clk,
            &mut core,
            &mut lane_bufs,
            &mut s4,
            &mut s5,
            &mut s5f,
            &mut s5o,
            &mut rep,
            &mut out,
            false,
        );
    }

    for mode in ["WARM", "EVICT64"] {
        let mut c_cpus: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut e_cpus: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut ce_cpus: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut c_walls: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut ce_walls: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut last_pr: Vec<Option<PassResult>> = vec![None; arms.len()];

        for r in 0..repeats {
            for off in 0..arms.len() {
                let idx = (r + off) % arms.len();
                let arm = arms[idx];
                if mode == "EVICT64" {
                    flush_caches(&mut flush_buf);
                }
                let pr = run_arm_pass(
                    arm,
                    slice,
                    true,
                    &mut clk,
                    &mut core,
                    &mut lane_bufs,
                    &mut s4,
                    &mut s5,
                    &mut s5f,
                    &mut s5o,
                    &mut rep,
                    &mut out,
                    r == 0,
                );
                let c_cpu = pr.c_cpu_ns as f64 / 1e6;
                let e_cpu = pr.e_cpu_ns as f64 / 1e6;
                let ce_cpu = c_cpu + e_cpu;
                let c_wall = pr.c_wall_ns as f64 / 1e6;
                let e_wall = pr.e_wall_ns as f64 / 1e6;
                let ce_wall = c_wall + e_wall;
                c_cpus[idx].push(c_cpu);
                e_cpus[idx].push(e_cpu);
                ce_cpus[idx].push(ce_cpu);
                c_walls[idx].push(c_wall);
                ce_walls[idx].push(ce_wall);
                if let Some(f) = raw_file.as_mut() {
                    let tot_b = if r == 0 {
                        pr.struct_bytes + pr.dict_bytes
                    } else {
                        last_pr[idx]
                            .as_ref()
                            .map(|x| x.struct_bytes + x.dict_bytes)
                            .unwrap_or(0)
                    };
                    writeln!(
                        f,
                        "{mode}\t{r}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}",
                        arm.name(),
                        c_cpu,
                        e_cpu,
                        ce_cpu,
                        c_wall,
                        e_wall,
                        ce_wall,
                        pr.timings.discover_ns as f64 / 1e6,
                        pr.timings.table_ns as f64 / 1e6,
                        pr.elim_ns as f64 / 1e6,
                        pr.mat_ns as f64 / 1e6,
                        tot_b,
                        pr.peak_scratch_sum as f64 / (n_blks as f64 * 1024.0),
                        pr.peak_scratch_max as f64 / 1024.0,
                        pr.peak_cap_max as f64 / 1024.0,
                        pr.steps,
                        pr.rules,
                        pr.surviving,
                        pr.spirals,
                        pr.declined_blks,
                    )
                    .unwrap();
                }
                if r == 0 {
                    last_pr[idx] = Some(pr);
                }
            }
        }

        let ctrl_idx = arms.iter().position(|&a| a == Arm::CtrlOpen4L);
        let v4d_idx = arms.iter().position(|&a| a == Arm::V4dEndpointDirect7);
        let ctrl_spread = ctrl_idx.map(|i| {
            let mn = ce_cpus[i].iter().copied().fold(f64::INFINITY, f64::min);
            let mx = ce_cpus[i].iter().copied().fold(0.0, f64::max);
            mx / mn
        });
        let ctrl_ce_med = ctrl_idx.map(|i| median(ce_cpus[i].clone()));
        let v4d_c_med = v4d_idx.map(|i| median(c_cpus[i].clone()));

        println!(
            "\n=== {mode} (split={split}, blocks={n_blks}, repeats={repeats}, ctrl4_cpu_spread={:.4}) ===",
            ctrl_spread.unwrap_or(0.0)
        );
        println!(
            "{:<22} {:>9} {:>19} {:>8} {:>9} {:>8} {:>8} {:>8} {:>9} {:>9}",
            "arm",
            "C_cpu_ms",
            "[min..max]",
            "E_cpu",
            "CE_cpu",
            "C/v4d",
            "CE/ctrl",
            "CE_wall",
            "tot_MB",
            "pk_KiB"
        );
        for (i, &arm) in arms.iter().enumerate() {
            let cm = median(c_cpus[i].clone());
            let cmin = c_cpus[i].iter().copied().fold(f64::INFINITY, f64::min);
            let cmax = c_cpus[i].iter().copied().fold(0.0, f64::max);
            let em = median(e_cpus[i].clone());
            let cem = median(ce_cpus[i].clone());
            let cew = median(ce_walls[i].clone());
            let rv4 = v4d_c_med.map(|v| cm / v).unwrap_or(0.0);
            let rct = ctrl_ce_med.map(|v| cem / v).unwrap_or(0.0);
            let pr0 = last_pr[i].as_ref().unwrap();
            println!(
                "{:<22} {:>9.2} [{:>7.2}..{:>7.2}] {:>8.2} {:>9.2} {:>8.4} {:>8.4} {:>8.2} {:>9.2} {:>9.1}",
                arm.name(),
                cm,
                cmin,
                cmax,
                em,
                cem,
                rv4,
                rct,
                cew,
                (pr0.struct_bytes + pr0.dict_bytes) as f64 / 1e6,
                pr0.peak_scratch_sum as f64 / (n_blks as f64 * 1024.0),
            );
        }
    }
}

fn cmd_guards(repeats: usize, arms: &[Arm], raw_tsv: Option<&str>) {
    let (gr, gt, grand) = make_guard_corpora();
    let mut raw_file = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create guard tsv");
        writeln!(
            f,
            "corpus\trepeat\tarm\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tc_wall_ms\te_wall_ms\tce_wall_ms\tdeclined\ttot_bytes"
        )
        .unwrap();
        f
    });

    let mut clk = SchedClock::new();
    let mut core = OpenCore::default();
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut s4 = ConstructScratch::default();
    let mut s5 = V5Scratch::default();
    let mut s5f = V5FastScratch::default();
    let mut s5o = V5OptScratch::default();
    let mut rep = FlatSpanMap::default();
    let mut out = Vec::new();

    for (cname, list, inner) in [
        ("guard_runs", &gr, 12usize),
        ("guard_random", &grand, 6usize),
        ("guard_text", &gt, 40usize),
    ] {
        let refs: Vec<&BlockData> = list.iter().collect();
        for &arm in arms {
            let _ = run_arm_pass(
                arm,
                &refs,
                true,
                &mut clk,
                &mut core,
                &mut lane_bufs,
                &mut s4,
                &mut s5,
                &mut s5f,
                &mut s5o,
                &mut rep,
                &mut out,
                false,
            );
        }
        let mut ce_cpus: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut c_cpus: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut ce_walls: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
        let mut declined: Vec<usize> = vec![0; arms.len()];

        for r in 0..repeats {
            for off in 0..arms.len() {
                let idx = (r + off) % arms.len();
                let arm = arms[idx];
                let mut sum_c_cpu = 0u64;
                let mut sum_e_cpu = 0u64;
                let mut sum_c_wall = 0u64;
                let mut sum_e_wall = 0u64;
                let mut dec = 0usize;
                let mut tot_b = 0usize;
                for it in 0..inner {
                    let pr = run_arm_pass(
                        arm,
                        &refs,
                        true,
                        &mut clk,
                        &mut core,
                        &mut lane_bufs,
                        &mut s4,
                        &mut s5,
                        &mut s5f,
                        &mut s5o,
                        &mut rep,
                        &mut out,
                        r == 0 && it == 0,
                    );
                    sum_c_cpu += pr.c_cpu_ns;
                    sum_e_cpu += pr.e_cpu_ns;
                    sum_c_wall += pr.c_wall_ns;
                    sum_e_wall += pr.e_wall_ns;
                    if it == 0 {
                        dec = pr.declined_blks;
                        tot_b = pr.struct_bytes + pr.dict_bytes;
                    }
                }
                let div = inner as f64 * 1e6;
                let cc = sum_c_cpu as f64 / div;
                let ec = sum_e_cpu as f64 / div;
                let cw = sum_c_wall as f64 / div;
                let ew = sum_e_wall as f64 / div;
                c_cpus[idx].push(cc);
                ce_cpus[idx].push(cc + ec);
                ce_walls[idx].push(cw + ew);
                if r == 0 {
                    declined[idx] = dec;
                }
                if let Some(f) = raw_file.as_mut() {
                    writeln!(
                        f,
                        "{cname}\t{r}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}",
                        arm.name(),
                        cc,
                        ec,
                        cc + ec,
                        cw,
                        ew,
                        cw + ew,
                        dec,
                        tot_b,
                    )
                    .unwrap();
                }
            }
        }
        let ctrl_idx = arms.iter().position(|&a| a == Arm::CtrlOpen4L);
        let ctrl_med = ctrl_idx.map(|i| median(ce_cpus[i].clone()));
        let ctrl_spread = ctrl_idx.map(|i| {
            let mn = ce_cpus[i].iter().copied().fold(f64::INFINITY, f64::min);
            let mx = ce_cpus[i].iter().copied().fold(0.0, f64::max);
            mx / mn
        });
        println!(
            "\n=== {cname} (blocks={}, inner={inner}, repeats={repeats}, ctrl4_cpu_spread={:.4}) ===",
            refs.len(),
            ctrl_spread.unwrap_or(0.0)
        );
        for (i, &arm) in arms.iter().enumerate() {
            let cm = median(c_cpus[i].clone());
            let cem = median(ce_cpus[i].clone());
            let cew = median(ce_walls[i].clone());
            let rct = ctrl_med.map(|v| cem / v).unwrap_or(0.0);
            println!(
                "  {:<22} C_cpu={:>6.2}ms  CE_cpu={:>6.2}ms ({:.4}x ctrl4)  CE_wall={:>6.2}ms  declined={}/{}",
                arm.name(),
                cm,
                cem,
                rct,
                cew,
                declined[i],
                refs.len(),
            );
        }
    }
}

fn parse_arms(arg: Option<&str>) -> Vec<Arm> {
    match arg {
        None => vec![
            Arm::CtrlOpen4L,
            Arm::V2BackTrieMlp4,
            Arm::V4dEndpointDirect7,
            Arm::V5aSoaK1,
            Arm::V5bMsK2,
            Arm::V5cMsK4,
            Arm::V5dMsK8,
            Arm::V5eRegSoa,
            Arm::V5fU128Inline,
            Arm::V5gOptSoa,
            Arm::V5hFusedSurgical,
        ],
        Some(s) => s
            .split(',')
            .map(|tok| Arm::from_name(tok.trim()).unwrap_or_else(|| panic!("unknown arm {tok}")))
            .collect(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: exact | census | bench | guards");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "exact" => {
            let path = args.get(2).map(String::as_str);
            cmd_exact(path);
        }
        "census" => {
            let path = &args[2];
            let mut split = "train";
            let mut limit = None;
            let mut arms_arg = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = &args[i + 1];
                        i += 2;
                    }
                    "--limit" => {
                        limit = Some(args[i + 1].parse().unwrap());
                        i += 2;
                    }
                    "--arms" => {
                        arms_arg = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            let arms = parse_arms(arms_arg);
            cmd_census(path, split, limit, &arms);
        }
        "bench" => {
            let path = &args[2];
            let mut split = "train";
            let mut repeats = 5usize;
            let mut arms_arg = None;
            let mut raw_tsv = None;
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
                    "--arms" => {
                        arms_arg = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            let arms = parse_arms(arms_arg);
            cmd_bench(path, split, repeats, &arms, raw_tsv);
        }
        "guards" => {
            let mut repeats = 5usize;
            let mut arms_arg = None;
            let mut raw_tsv = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--arms" => {
                        arms_arg = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].as_str());
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            let arms = parse_arms(arms_arg);
            cmd_guards(repeats, &arms, raw_tsv);
        }
        other => panic!("unknown subcommand {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_synthetic_and_guards() {
        let mut s4 = ConstructScratch::default();
        let mut s5 = V5Scratch::default();
        let mut s5f = V5FastScratch::default();
        let mut s5o = V5OptScratch::default();
        let mut rep_ref = FlatSpanMap::default();
        let mut rep_got = FlatSpanMap::default();
        let mut out = Vec::new();
        for (name, b) in make_synthetic_suite() {
            check_all_v5_on_block(
                &b,
                false,
                name,
                &mut s4,
                &mut s5,
                &mut s5f,
                &mut s5o,
                &mut rep_ref,
                &mut rep_got,
                &mut out,
            );
        }
    }
}
