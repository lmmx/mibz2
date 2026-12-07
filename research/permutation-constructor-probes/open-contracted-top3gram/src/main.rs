#![forbid(unsafe_code)]
//! Standalone constructor-golf probe for `Open(L)`-contracted `top_3gram_flat_c32_1lane` (`v5a`–`v5e`).
//!
//! Frozen pre-data protocol: `protocol.md` beside this crate (`96257912`).
//!
//! Usage:
//!   open-contracted-top3gram exact [WIKIDATA.bz2]
//!   open-contracted-top3gram census WIKIDATA.bz2 [--split train|heldout]
//!   open-contracted-top3gram bench WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--evict64] [--arms a,b,...] [--raw-tsv PATH]
//!   open-contracted-top3gram guards [--repeats N] [--arms a,b,...] [--raw-prefix PATH]
//!   open-contracted-top3gram single WIKIDATA.bz2 ARM [--split heldout|train] [--c-only]

#[path = "../../top3gram-flat-c32/src/constructors.rs"]
#[allow(dead_code, clippy::all)]
mod constructors;
#[path = "../../top3gram-flat-c32/src/endpoint_ind.rs"]
#[allow(dead_code, clippy::all)]
mod endpoint_ind;
#[path = "../../top3gram-flat-c32/src/endpoint_v4b.rs"]
#[allow(dead_code, clippy::all)]
mod endpoint_v4b;
#[path = "../../top3gram-flat-c32/src/endpoint_v4c.rs"]
#[allow(dead_code, clippy::all)]
mod endpoint_v4c;
#[path = "../../top3gram-flat-c32/src/open_core.rs"]
#[allow(dead_code, clippy::all)]
mod open_core;
mod open_stage;
mod v5;

use constructors::{
    construct_v0_fl_chase, construct_v2_back_trie_mlp4, consume_flat_c32_1lane, ConstructScratch,
    ConstructStats, FlatSpanMap, PhaseTimings,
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
use std::io::{BufReader, BufWriter, Read, Write};
use std::time::Instant;
use v5::{
    construct_v5a_open16_chase1, construct_v5de_split, construct_v5e_direct_soa, V5Census,
    V5Scratch,
};

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

struct BlockData {
    records: Vec<u16>,
    n: usize,
    p: u32,
    admitted: bool,
    walked: Vec<u8>,
}

fn save_block_cache(path: &str, blocks: &[BlockData]) {
    let mut w = BufWriter::new(File::create(path).expect("create cache"));
    w.write_all(&(blocks.len() as u32).to_le_bytes()).unwrap();
    for b in blocks {
        w.write_all(&(b.n as u32).to_le_bytes()).unwrap();
        w.write_all(&b.p.to_le_bytes()).unwrap();
        w.write_all(&[u8::from(b.admitted)]).unwrap();
        w.write_all(&(b.records.len() as u32).to_le_bytes())
            .unwrap();
        for &r in &b.records {
            w.write_all(&r.to_le_bytes()).unwrap();
        }
    }
    w.flush().unwrap();
}

fn load_block_cache(path: &str) -> Vec<BlockData> {
    let mut r = BufReader::new(File::open(path).expect("open cache"));
    let mut b4 = [0u8; 4];
    r.read_exact(&mut b4).unwrap();
    let count = u32::from_le_bytes(b4) as usize;
    let mut blocks = Vec::with_capacity(count);
    for _ in 0..count {
        r.read_exact(&mut b4).unwrap();
        let n = u32::from_le_bytes(b4) as usize;
        r.read_exact(&mut b4).unwrap();
        let p = u32::from_le_bytes(b4);
        let mut b1 = [0u8; 1];
        r.read_exact(&mut b1).unwrap();
        let admitted = b1[0] != 0;
        r.read_exact(&mut b4).unwrap();
        let rlen = u32::from_le_bytes(b4) as usize;
        let mut raw = vec![0u8; rlen * 2];
        r.read_exact(&mut raw).unwrap();
        let records: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        blocks.push(BlockData {
            records,
            n,
            p,
            admitted,
            walked: Vec::new(),
        });
    }
    blocks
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

fn load_bz2_blocks(path: &str, need_walked: bool) -> Vec<BlockData> {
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
        if need_walked && n > 0 && (p as usize) < n {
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
    V5aOpen16Chase1,
    V5dSplit4K4,
    V5dSplit6K4,
    V5dSplit8K4,
    V5dSplit8K8,
    V5dSplit12K4,
    V5dSplit16K4,
    V5eSoa4K4,
    V5eSoa6K4,
    V5eSoa8K4,
    V5eSoa8K8,
    V5eSoa8K4T3,
    V5eSoa12K4,
    V5eSoa16K4,
    V5eDir8,
    V5eDir12,
    V5eDir16,
    V5eDir12NoPair,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpen4L => "ctrl_open_fwd_4lane",
            Arm::V2BackTrieMlp4 => "v2_back_trie_mlp4",
            Arm::V4dEndpointDirect7 => "v4d_endpoint_direct7",
            Arm::V5aOpen16Chase1 => "v5a_open16_chase1",
            Arm::V5dSplit4K4 => "v5d_split4_k4",
            Arm::V5dSplit6K4 => "v5d_split6_k4",
            Arm::V5dSplit8K4 => "v5d_split8_k4",
            Arm::V5dSplit8K8 => "v5d_split8_k8",
            Arm::V5dSplit12K4 => "v5d_split12_k4",
            Arm::V5dSplit16K4 => "v5d_split16_k4",
            Arm::V5eSoa4K4 => "v5e_soa4_k4",
            Arm::V5eSoa6K4 => "v5e_soa6_k4",
            Arm::V5eSoa8K4 => "v5e_soa8_k4",
            Arm::V5eSoa8K8 => "v5e_soa8_k8",
            Arm::V5eSoa8K4T3 => "v5e_soa8_k4_t3",
            Arm::V5eSoa12K4 => "v5e_soa12_k4",
            Arm::V5eSoa16K4 => "v5e_soa16_k4",
            Arm::V5eDir8 => "v5e_dir8",
            Arm::V5eDir12 => "v5e_dir12",
            Arm::V5eDir16 => "v5e_dir16",
            Arm::V5eDir12NoPair => "v5e_dir12_nopair",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "ctrl_open_fwd_4lane" | "ctrl4" => Some(Arm::CtrlOpen4L),
            "v2_back_trie_mlp4" | "v2" => Some(Arm::V2BackTrieMlp4),
            "v4d_endpoint_direct7" | "v4d" => Some(Arm::V4dEndpointDirect7),
            "v5a_open16_chase1" | "v5a" => Some(Arm::V5aOpen16Chase1),
            "v5d_split4_k4" => Some(Arm::V5dSplit4K4),
            "v5d_split6_k4" => Some(Arm::V5dSplit6K4),
            "v5d_split8_k4" | "v5d" => Some(Arm::V5dSplit8K4),
            "v5d_split8_k8" => Some(Arm::V5dSplit8K8),
            "v5d_split12_k4" => Some(Arm::V5dSplit12K4),
            "v5d_split16_k4" => Some(Arm::V5dSplit16K4),
            "v5e_soa4_k4" => Some(Arm::V5eSoa4K4),
            "v5e_soa6_k4" => Some(Arm::V5eSoa6K4),
            "v5e_soa8_k4" | "v5e" => Some(Arm::V5eSoa8K4),
            "v5e_soa8_k8" => Some(Arm::V5eSoa8K8),
            "v5e_soa8_k4_t3" => Some(Arm::V5eSoa8K4T3),
            "v5e_soa12_k4" => Some(Arm::V5eSoa12K4),
            "v5e_soa16_k4" => Some(Arm::V5eSoa16K4),
            "v5e_dir8" => Some(Arm::V5eDir8),
            "v5e_dir12" => Some(Arm::V5eDir12),
            "v5e_dir16" => Some(Arm::V5eDir16),
            "v5e_dir12_nopair" => Some(Arm::V5eDir12NoPair),
            _ => None,
        }
    }
}

#[derive(Default)]
struct ArmScratch {
    c_scratch: ConstructScratch,
    v5_scratch: V5Scratch,
    open_core: OpenCore,
    map: FlatSpanMap,
    out: Vec<u8>,
}

#[derive(Default, Clone, Copy)]
struct PassSummary {
    timings: PhaseTimings,
    total_bytes: usize,
    peak_scratch_sum: usize,
    peak_scratch_max: usize,
    declined: usize,
    blocks: usize,
    words: usize,
    u1_bytes: u64,
    total_n: u64,
}

fn run_ctrl_open_4lane_block(
    blk: &BlockData,
    core: &mut OpenCore,
    out: &mut Vec<u8>,
    c_only: bool,
) -> (PhaseTimings, usize, usize) {
    let (a6a_ns, a6b_ns, f, heads, cursors) =
        core.run_a6a_a6b_outq(&blk.records, blk.n as u32, blk.p, PROD_LIMIT, out);
    let tw0 = Instant::now();
    let (bits, _wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
    let tw1 = Instant::now();
    let wire_ns = tw1.duration_since(tw0).as_nanos() as u64;
    let rep_bytes = core.edges.len().min(f.m as usize) * 4
        + core.extra.len() * 4
        + core.inline16.len() * INLINE
        + core.lens.len()
        + core.spelling.len();
    let peak = core.edges.len() * 4 + core.bands.len() * 8 + core.stack.len() * 4;
    let emit_ns = if c_only {
        0
    } else {
        let te0 = Instant::now();
        emit_fwd_4lane_online(
            &mut core.edges[..f.m as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            blk.n,
            f.mark,
            bits,
            &mut core.lane_bufs,
            out,
        );
        let te1 = Instant::now();
        te1.duration_since(te0).as_nanos() as u64
    };
    (
        PhaseTimings {
            discover_ns: a6a_ns,
            table_ns: a6b_ns,
            prop_ns: wire_ns,
            pad_ns: 0,
            emit_ns,
        },
        rep_bytes,
        peak,
    )
}

fn run_arm_on_block(
    arm: Arm,
    blk: &BlockData,
    enforce_guard: bool,
    c_only: bool,
    sc: &mut ArmScratch,
    verify_bytes: bool,
) -> (PhaseTimings, usize, usize, bool, usize, u64) {
    if arm == Arm::CtrlOpen4L {
        let (t, rep_b, pk) = run_ctrl_open_4lane_block(blk, &mut sc.open_core, &mut sc.out, c_only);
        if verify_bytes && !c_only {
            assert_eq!(sc.out, blk.walked, "ctrl_open_fwd_4lane mismatch");
        }
        return (t, rep_b, pk, false, 0, 0);
    }

    let st: ConstructStats = match arm {
        Arm::V2BackTrieMlp4 => construct_v2_back_trie_mlp4(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            &mut sc.c_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V4dEndpointDirect7 => construct_v4d_endpoint_direct7(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            &mut sc.c_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V5aOpen16Chase1 => construct_v5a_open16_chase1(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            &mut sc.v5_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V5dSplit4K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            4,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5dSplit6K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            6,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5dSplit8K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5dSplit8K8 => construct_v5de_split::<8>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5dSplit12K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            12,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5dSplit16K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            16,
            false,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa4K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            4,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa6K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            6,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa8K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa8K8 => construct_v5de_split::<8>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa8K4T3 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            true,
            true,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa12K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            12,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eSoa16K4 => construct_v5de_split::<4>(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            16,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
            None,
        )
        .unwrap(),
        Arm::V5eDir8 => construct_v5e_direct_soa(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            8,
            true,
            true,
            &mut sc.v5_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V5eDir12 => construct_v5e_direct_soa(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            12,
            true,
            true,
            &mut sc.v5_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V5eDir16 => construct_v5e_direct_soa(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            16,
            true,
            true,
            &mut sc.v5_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::V5eDir12NoPair => construct_v5e_direct_soa(
            &blk.records,
            blk.n,
            blk.p,
            enforce_guard,
            12,
            true,
            false,
            &mut sc.v5_scratch,
            &mut sc.map,
        )
        .unwrap(),
        Arm::CtrlOpen4L => unreachable!(),
    };

    if st.declined {
        let (fb_t, rep_b, fb_pk) =
            run_ctrl_open_4lane_block(blk, &mut sc.open_core, &mut sc.out, c_only);
        if verify_bytes && !c_only {
            assert_eq!(sc.out, blk.walked, "fallback ctrl_open_fwd_4lane mismatch");
        }
        let mut t = st.timings;
        t.discover_ns += fb_t.discover_ns;
        t.table_ns += fb_t.table_ns;
        t.prop_ns += fb_t.prop_ns;
        t.emit_ns += fb_t.emit_ns;
        return (t, rep_b, st.peak_scratch_bytes.max(fb_pk), true, 0, 0);
    }

    let mut t = st.timings;
    if !c_only {
        let te0 = Instant::now();
        consume_flat_c32_1lane(&sc.map, &mut sc.out);
        let te1 = Instant::now();
        t.emit_ns = te1.duration_since(te0).as_nanos() as u64;
        if verify_bytes {
            assert_eq!(sc.out, blk.walked, "decode mismatch on arm {}", arm.name());
        }
    }
    let (_, _, _, u1_b) = if verify_bytes {
        sc.map.orbit_metrics()
    } else {
        (0, 0, 0, 0)
    };
    (
        t,
        sc.map.total_bytes(),
        st.peak_scratch_bytes,
        false,
        sc.map.spans.len(),
        u1_b,
    )
}

fn assert_map_parity(ref_map: &FlatSpanMap, cand_map: &FlatSpanMap, label: &str, arm_name: &str) {
    assert_eq!(ref_map.n, cand_map.n, "{arm_name} {label}: n mismatch");
    assert_eq!(ref_map.l3, cand_map.l3, "{arm_name} {label}: l3 mismatch");
    assert_eq!(ref_map.r3, cand_map.r3, "{arm_name} {label}: r3 mismatch");
    assert_eq!(
        ref_map.mark, cand_map.mark,
        "{arm_name} {label}: mark mismatch"
    );
    assert_eq!(
        ref_map.edges.len(),
        cand_map.edges.len(),
        "{arm_name} {label}: m mismatch"
    );
    assert_eq!(
        ref_map.spans.len(),
        cand_map.spans.len(),
        "{arm_name} {label}: unique word count mismatch"
    );
    for u in 0..ref_map.edges.len() {
        let (rv, rw) = ref_map.edge_at(u);
        let (cv, cw) = cand_map.edge_at(u);
        assert_eq!(
            rv, cv,
            "{arm_name} {label}: anchor {u} next_anchor mismatch ({rv} vs {cv})"
        );
        assert_eq!(
            rw,
            cw,
            "{arm_name} {label}: anchor {u} word mismatch (len {} vs {})",
            rw.len(),
            cw.len()
        );
    }
}

fn check_exact_block(
    blk: &BlockData,
    label: &str,
    arms: &[Arm],
    ref_scratch: &mut ConstructScratch,
    ref_map: &mut FlatSpanMap,
    sc: &mut ArmScratch,
) {
    construct_v0_fl_chase(&blk.records, blk.n, blk.p, false, ref_scratch, ref_map)
        .expect("v0_fl_chase failed");
    for &arm in arms {
        let _ = run_arm_on_block(arm, blk, false, false, sc, true);
        assert_map_parity(ref_map, &sc.map, label, arm.name());
    }
}

fn next_permutation(a: &mut [usize]) -> bool {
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

fn cmd_exact(wiki_path: Option<&str>) {
    let arms = [
        Arm::V5aOpen16Chase1,
        Arm::V5dSplit4K4,
        Arm::V5dSplit8K4,
        Arm::V5dSplit16K4,
        Arm::V5eSoa8K4,
        Arm::V5eSoa8K8,
        Arm::V5eSoa8K4T3,
        Arm::V5eDir8,
        Arm::V5eDir12,
        Arm::V5eDir16,
        Arm::V5eDir12NoPair,
    ];
    let mut ref_scratch = ConstructScratch::default();
    let mut ref_map = FlatSpanMap::default();
    let mut sc = ArmScratch::default();

    // 1. Malformed input rejection (3/3)
    for &arm in &arms {
        let bad_cases: &[(&str, &[u16], usize, u32)] = &[
            ("n0", &[], 0, 0),
            ("p_oob", &[(u16::from(b'a') << 8) | 4], 4, 4),
            ("sum_mismatch", &[(u16::from(b'a') << 8) | 3], 4, 0),
        ];
        for &(name, recs, n, p) in bad_cases {
            let res = match arm {
                Arm::V5aOpen16Chase1 => {
                    construct_v5a_open16_chase1(recs, n, p, false, &mut sc.v5_scratch, &mut sc.map)
                }
                Arm::V5dSplit4K4 => construct_v5de_split::<4>(
                    recs,
                    n,
                    p,
                    false,
                    4,
                    false,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5dSplit8K4 => construct_v5de_split::<4>(
                    recs,
                    n,
                    p,
                    false,
                    8,
                    false,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5dSplit16K4 => construct_v5de_split::<4>(
                    recs,
                    n,
                    p,
                    false,
                    16,
                    false,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5eSoa8K4 => construct_v5de_split::<4>(
                    recs,
                    n,
                    p,
                    false,
                    8,
                    true,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5eSoa8K8 => construct_v5de_split::<8>(
                    recs,
                    n,
                    p,
                    false,
                    8,
                    true,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5eSoa8K4T3 => construct_v5de_split::<4>(
                    recs,
                    n,
                    p,
                    false,
                    8,
                    true,
                    true,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                ),
                Arm::V5eDir8 => construct_v5e_direct_soa(
                    recs,
                    n,
                    p,
                    false,
                    8,
                    true,
                    true,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                ),
                Arm::V5eDir12 => construct_v5e_direct_soa(
                    recs,
                    n,
                    p,
                    false,
                    12,
                    true,
                    true,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                ),
                Arm::V5eDir16 => construct_v5e_direct_soa(
                    recs,
                    n,
                    p,
                    false,
                    16,
                    true,
                    true,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                ),
                Arm::V5eDir12NoPair => construct_v5e_direct_soa(
                    recs,
                    n,
                    p,
                    false,
                    12,
                    true,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                ),
                _ => unreachable!(),
            };
            assert!(
                res.is_err(),
                "{} failed to reject malformed {}",
                arm.name(),
                name
            );
        }
    }
    println!("malformed_rejected=3/3 (all {} arms)", arms.len());

    // 2. Exhaustive permutations n=1..=6 (5,039 cases)
    let mut exh = 0usize;
    for n in 1..=6usize {
        let mut perm: Vec<usize> = (0..n).collect();
        loop {
            let l: Vec<u8> = perm.iter().map(|&x| b'a' + x as u8).collect();
            for p in 0..n as u32 {
                let blk = block_from_column(&l, p);
                check_exact_block(&blk, "exh", &arms, &mut ref_scratch, &mut ref_map, &mut sc);
                exh += 1;
            }
            if !next_permutation(&mut perm) {
                break;
            }
        }
    }
    println!("exhaustive_n1_6={exh}/5039 PASS");

    // 3. Binary columns n=1..=6 (642 cases)
    let mut bin = 0usize;
    for n in 1..=6usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n)
                .map(|i| if (mask >> i) & 1 == 1 { b'b' } else { b'a' })
                .collect();
            for p in 0..n as u32 {
                let blk = block_from_column(&l, p);
                check_exact_block(&blk, "bin", &arms, &mut ref_scratch, &mut ref_map, &mut sc);
                bin += 1;
            }
        }
    }
    println!("binary_n1_6={bin}/642 PASS");

    // 4. Synthetic & multicycle suite (14 cases)
    let synth = make_synthetic_suite();
    for (name, blk) in &synth {
        check_exact_block(blk, name, &arms, &mut ref_scratch, &mut ref_map, &mut sc);
    }
    println!("synthetic={}/14 PASS", synth.len());

    // 5. Guard corpora (24 blocks)
    let (runs_b, text_b, rand_b) = make_guard_corpora();
    for (tag, list) in [
        ("guard_runs", &runs_b),
        ("guard_text", &text_b),
        ("guard_random", &rand_b),
    ] {
        for (i, blk) in list.iter().enumerate() {
            let label = format!("{tag}_{i}");
            check_exact_block(blk, &label, &arms, &mut ref_scratch, &mut ref_map, &mut sc);
        }
    }
    println!("guards=24/24 PASS");

    // 6. All 431 Wikidata blocks (233 admitted + 198 forced non-admitted)
    if let Some(path) = wiki_path {
        let blocks = load_bz2_blocks(path, true);
        let mut admitted_cnt = 0usize;
        let mut non_admitted_cnt = 0usize;
        let mut declined_on_admitted = 0usize;
        for (i, blk) in blocks.iter().enumerate() {
            let label = format!("wiki_{i}");
            check_exact_block(blk, &label, &arms, &mut ref_scratch, &mut ref_map, &mut sc);
            if blk.admitted {
                admitted_cnt += 1;
                let st = construct_v5de_split::<4>(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    8,
                    true,
                    false,
                    &mut sc.v5_scratch,
                    &mut sc.map,
                    None,
                )
                .unwrap();
                if st.declined {
                    declined_on_admitted += 1;
                }
            } else {
                non_admitted_cnt += 1;
            }
        }
        println!(
            "wikidata={}/{} PASS (admitted={} non_admitted={} declined_on_admitted={})",
            blocks.len(),
            blocks.len(),
            admitted_cnt,
            non_admitted_cnt,
            declined_on_admitted
        );
    }
}

fn cmd_census(wiki_path: &str, split: &str) {
    let all = load_bz2_blocks(wiki_path, false);
    let open: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let subset: &[&BlockData] = match split {
        "train" => &open[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &open[TRAIN_SPLIT_BLOCKS..],
        _ => &open[..],
    };
    println!(
        "split={split} blocks={} total_bytes={}",
        subset.len(),
        subset.iter().map(|b| b.n).sum::<usize>()
    );
    println!("variant\tL\tm1_pct\tns_avg\tsteps_M\thop1_pct\thop2_pct\thop3_pct\thop4p_pct\th1_hit\th2_hit\th3_hit\tdisc_ms\tpass1_ms\tinduce_ms\twire_ms\tchase_ms\tC_ms\tpk_avg_kib\tpk_max_kib");
    let mut sc = V5Scratch::default();
    let mut map = FlatSpanMap::default();
    for &(tag, limit, use_soa, use_triple, k8) in &[
        ("v5d_k4", 4u32, false, false, false),
        ("v5d_k4", 6, false, false, false),
        ("v5d_k4", 8, false, false, false),
        ("v5d_k4", 12, false, false, false),
        ("v5d_k4", 16, false, false, false),
        ("v5e_soa_k4", 4, true, false, false),
        ("v5e_soa_k4", 6, true, false, false),
        ("v5e_soa_k4", 8, true, false, false),
        ("v5e_soa_k8", 8, true, false, true),
        ("v5e_soa_k4_t3", 8, true, true, false),
        ("v5e_soa_k4", 12, true, false, false),
        ("v5e_soa_k4", 16, true, false, false),
    ] {
        let mut cs = V5Census::default();
        for blk in subset {
            if k8 {
                construct_v5de_split::<8>(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    limit,
                    use_soa,
                    use_triple,
                    &mut sc,
                    &mut map,
                    Some(&mut cs),
                )
                .unwrap();
            } else {
                construct_v5de_split::<4>(
                    &blk.records,
                    blk.n,
                    blk.p,
                    true,
                    limit,
                    use_soa,
                    use_triple,
                    &mut sc,
                    &mut map,
                    Some(&mut cs),
                )
                .unwrap();
            }
        }
        let c_ms = (cs.disc_ns + cs.pass1_ns + cs.induce_ns + cs.wire_ns + cs.chase_ns + cs.pad_ns)
            as f64
            / 1e6;
        println!(
            "{tag}\t{limit}\t{:.2}\t{:.1}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.1}",
            100.0 * cs.total_m1 as f64 / cs.total_n as f64,
            cs.total_ns as f64 / cs.blocks as f64,
            cs.total_chase_steps as f64 / 1e6,
            100.0 * cs.hops_1 as f64 / cs.total_m3 as f64,
            100.0 * cs.hops_2 as f64 / cs.total_m3 as f64,
            100.0 * cs.hops_3 as f64 / cs.total_m3 as f64,
            100.0 * cs.hops_4p as f64 / cs.total_m3 as f64,
            100.0 * cs.hop1_memo_hits as f64 / cs.hops_1.max(1) as f64,
            100.0 * cs.hop2_memo_hits as f64 / cs.hops_2.max(1) as f64,
            100.0 * cs.hop3_memo_hits as f64 / cs.hops_3.max(1) as f64,
            cs.disc_ns as f64 / 1e6,
            cs.pass1_ns as f64 / 1e6,
            cs.induce_ns as f64 / 1e6,
            cs.wire_ns as f64 / 1e6,
            cs.chase_ns as f64 / 1e6,
            c_ms,
            (cs.peak_scratch_sum as f64 / cs.blocks as f64) / 1024.0,
            cs.peak_scratch_max as f64 / 1024.0,
        );
    }
}

fn evict_cache(buf: &mut [u8], rep: usize) {
    let mut acc = 0u8;
    let step = 64;
    let mut i = (rep * 13) & 63;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc ^= buf[i];
        i += step;
    }
    black_box(acc);
}

fn run_bench_blocks(
    tag: &str,
    blocks: &[&BlockData],
    arms: &[Arm],
    repeats: usize,
    evict64: bool,
    enforce_guard: bool,
    raw_tsv: Option<&str>,
) {
    let mut scratches: Vec<ArmScratch> = (0..arms.len()).map(|_| ArmScratch::default()).collect();
    let mut flush_buf = if evict64 {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };

    // Warmup + exactness verify on round 0 (not timed)
    let mut u1_verified: Vec<u64> = vec![0; arms.len()];
    for (ai, &arm) in arms.iter().enumerate() {
        for blk in blocks {
            let (_, _, _, _, _, u1_b) =
                run_arm_on_block(arm, blk, enforce_guard, false, &mut scratches[ai], true);
            u1_verified[ai] += u1_b;
        }
    }

    let mut tsv_file = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw tsv");
        writeln!(
            f,
            "cell\trepeat\torder\tarm\tc_ms\te_ms\tce_ms\tdisc_ms\ttbl_ms\tprop_ms\tpad_ms\ttot_bytes\tpk_avg_kib\tpk_max_kib\tdeclined\twords\tu1_bytes"
        )
        .unwrap();
        f
    });

    let mut c_runs: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut e_runs: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut ce_runs: Vec<Vec<f64>> = vec![Vec::new(); arms.len()];
    let mut last_sum: Vec<PassSummary> = vec![PassSummary::default(); arms.len()];

    for rep in 0..repeats {
        for off in 0..arms.len() {
            let ai = (rep + off) % arms.len();
            let arm = arms[ai];
            if evict64 {
                evict_cache(&mut flush_buf, rep * arms.len() + off);
            }
            let mut sum = PassSummary {
                blocks: blocks.len(),
                ..PassSummary::default()
            };
            for blk in blocks {
                let (t, rep_b, pk, dec, words, _) =
                    run_arm_on_block(arm, blk, enforce_guard, false, &mut scratches[ai], false);
                sum.timings.add(t);
                sum.total_bytes += rep_b;
                sum.peak_scratch_sum += pk;
                sum.peak_scratch_max = sum.peak_scratch_max.max(pk);
                if dec {
                    sum.declined += 1;
                }
                sum.words += words;
                sum.total_n += blk.n as u64;
            }
            sum.u1_bytes = u1_verified[ai];
            let c_ms = sum.timings.total_c_ns() as f64 / 1e6;
            let e_ms = sum.timings.emit_ns as f64 / 1e6;
            let ce_ms = c_ms + e_ms;
            c_runs[ai].push(c_ms);
            e_runs[ai].push(e_ms);
            ce_runs[ai].push(ce_ms);
            last_sum[ai] = sum;
            if let Some(ref mut f) = tsv_file {
                writeln!(
                    f,
                    "{tag}\t{rep}\t{off}\t{}\t{c_ms:.4}\t{e_ms:.4}\t{ce_ms:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.2}\t{:.2}\t{}\t{}\t{}",
                    arm.name(),
                    sum.timings.discover_ns as f64 / 1e6,
                    sum.timings.table_ns as f64 / 1e6,
                    sum.timings.prop_ns as f64 / 1e6,
                    sum.timings.pad_ns as f64 / 1e6,
                    sum.total_bytes,
                    (sum.peak_scratch_sum as f64 / sum.blocks.max(1) as f64) / 1024.0,
                    sum.peak_scratch_max as f64 / 1024.0,
                    sum.declined,
                    sum.words,
                    sum.u1_bytes,
                )
                .unwrap();
            }
        }
    }

    println!(
        "=== {tag} (blocks={}, repeats={repeats}, evict64={evict64}) ===",
        blocks.len()
    );
    println!("arm\tC_med_ms\tC_min..max\tE_med_ms\tCE_med_ms\tCE_min..max\tspread\ttot_MB\tpk_avg_KiB\tpk_max_KiB\tdecl\tu1_pct");
    for (ai, &arm) in arms.iter().enumerate() {
        let mut cs = c_runs[ai].clone();
        let mut es = e_runs[ai].clone();
        let mut ces = ce_runs[ai].clone();
        cs.sort_by(|a, b| a.total_cmp(b));
        es.sort_by(|a, b| a.total_cmp(b));
        ces.sort_by(|a, b| a.total_cmp(b));
        let mid = repeats / 2;
        let spread = ces[repeats - 1] / ces[0];
        let s = last_sum[ai];
        println!(
            "{}\t{:.2}\t[{:.2}..{:.2}]\t{:.2}\t{:.2}\t[{:.2}..{:.2}]\t{:.4}\t{:.2}\t{:.1}\t{:.1}\t{}\t{:.2}",
            arm.name(),
            cs[mid],
            cs[0],
            cs[repeats - 1],
            es[mid],
            ces[mid],
            ces[0],
            ces[repeats - 1],
            spread,
            s.total_bytes as f64 / 1e6,
            (s.peak_scratch_sum as f64 / s.blocks.max(1) as f64) / 1024.0,
            s.peak_scratch_max as f64 / 1024.0,
            s.declined,
            100.0 * s.u1_bytes as f64 / s.total_n.max(1) as f64,
        );
    }
}

#[inline(never)]
fn single_timed_loop(
    subset: &[&BlockData],
    arm: Arm,
    c_only: bool,
    sc: &mut ArmScratch,
) -> (PhaseTimings, usize, usize, usize) {
    let mut tot_b = 0usize;
    let mut tot_pk = 0usize;
    let mut max_pk = 0usize;
    let mut timings = PhaseTimings::default();
    for blk in subset {
        let (t, rep_b, pk, _, _, _) = run_arm_on_block(arm, blk, true, c_only, sc, false);
        timings.add(t);
        tot_b += rep_b;
        tot_pk += pk;
        max_pk = max_pk.max(pk);
    }
    (timings, tot_b, tot_pk, max_pk)
}

fn cmd_single(path: &str, arm: Arm, split: &str, c_only: bool) {
    let all = if path.ends_with(".bin") {
        load_block_cache(path)
    } else {
        load_bz2_blocks(path, false)
    };
    let open: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
    let subset: &[&BlockData] = match split {
        "train" => &open[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &open[TRAIN_SPLIT_BLOCKS..],
        _ => &open[..],
    };
    let mut sc = ArmScratch::default();
    let (timings, tot_b, tot_pk, max_pk) = single_timed_loop(subset, arm, c_only, &mut sc);
    println!(
        "arm={} split={} c_only={} blocks={} C_ms={:.2} E_ms={:.2} disc_ms={:.2} tbl_ms={:.2} prop_ms={:.2} tot_B={} pk_avg_KiB={:.1} pk_max_KiB={:.1}",
        arm.name(),
        split,
        c_only,
        subset.len(),
        timings.total_c_ns() as f64 / 1e6,
        timings.emit_ns as f64 / 1e6,
        timings.discover_ns as f64 / 1e6,
        timings.table_ns as f64 / 1e6,
        timings.prop_ns as f64 / 1e6,
        tot_b,
        (tot_pk as f64 / subset.len() as f64) / 1024.0,
        max_pk as f64 / 1024.0,
    );
}

fn parse_arms(arg: &str) -> Vec<Arm> {
    arg.split(',')
        .map(|s| Arm::parse(s.trim()).unwrap_or_else(|| panic!("unknown arm: {s}")))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: {} <exact|census|bench|guards|single|dump-cache> ...",
            args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "dump-cache" => {
            let wiki = &args[2];
            let out = &args[3];
            let blocks = load_bz2_blocks(wiki, false);
            save_block_cache(out, &blocks);
            println!("saved {} blocks to {out}", blocks.len());
        }
        "exact" => {
            let wiki = args.get(2).map(|s| s.as_str());
            cmd_exact(wiki);
        }
        "census" => {
            let wiki = &args[2];
            let mut split = "train";
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--split" {
                    split = &args[i + 1];
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cmd_census(wiki, split);
        }
        "bench" => {
            let wiki = &args[2];
            let mut split = "train";
            let mut repeats = 5usize;
            let mut evict64 = false;
            let mut raw_tsv: Option<String> = None;
            let mut arms = vec![
                Arm::CtrlOpen4L,
                Arm::V2BackTrieMlp4,
                Arm::V4dEndpointDirect7,
                Arm::V5aOpen16Chase1,
                Arm::V5dSplit8K4,
                Arm::V5eSoa6K4,
                Arm::V5eSoa8K4,
                Arm::V5eSoa8K8,
                Arm::V5eSoa12K4,
            ];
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
                    "--evict64" => {
                        evict64 = true;
                        i += 1;
                    }
                    "--raw-tsv" => {
                        raw_tsv = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--arms" => {
                        arms = parse_arms(&args[i + 1]);
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            let all = load_bz2_blocks(wiki, true);
            let open: Vec<&BlockData> = all.iter().filter(|b| b.admitted).collect();
            let subset: &[&BlockData] = match split {
                "train" => &open[..TRAIN_SPLIT_BLOCKS],
                "heldout" => &open[TRAIN_SPLIT_BLOCKS..],
                _ => &open[..],
            };
            let cell = format!("{}_{}", split, if evict64 { "EVICT64" } else { "WARM" });
            run_bench_blocks(
                &cell,
                subset,
                &arms,
                repeats,
                evict64,
                true,
                raw_tsv.as_deref(),
            );
        }
        "guards" => {
            let mut repeats = 5usize;
            let mut raw_prefix: Option<String> = None;
            let mut arms = vec![
                Arm::CtrlOpen4L,
                Arm::V2BackTrieMlp4,
                Arm::V4dEndpointDirect7,
                Arm::V5eSoa8K4,
            ];
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--repeats" => {
                        repeats = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--raw-prefix" => {
                        raw_prefix = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--arms" => {
                        arms = parse_arms(&args[i + 1]);
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            let (runs_b, text_b, rand_b) = make_guard_corpora();
            for (tag, list) in [
                ("guard_runs", &runs_b),
                ("guard_random", &rand_b),
                ("guard_text", &text_b),
            ] {
                let refs: Vec<&BlockData> = list.iter().collect();
                let tsv = raw_prefix.as_ref().map(|p| format!("{p}_{tag}.tsv"));
                run_bench_blocks(tag, &refs, &arms, repeats, false, true, tsv.as_deref());
            }
        }
        "single" => {
            let wiki = &args[2];
            let arm = Arm::parse(&args[3]).expect("unknown arm");
            let mut split = "heldout";
            let mut c_only = false;
            let mut i = 4;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = &args[i + 1];
                        i += 2;
                    }
                    "--c-only" => {
                        c_only = true;
                        i += 1;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_single(wiki, arm, split, c_only);
        }
        other => panic!("unknown command: {other}"),
    }
}
