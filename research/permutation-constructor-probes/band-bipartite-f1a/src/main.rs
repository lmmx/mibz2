#![forbid(unsafe_code)]
//! Standalone constructor-golf probe for atlas product `f1a`:
//! Band-Space Disjoint-Class Contraction (`BandBipartite`).
//!
//! Usage:
//!   band-bipartite-f1a exact [WIKIDATA.bz2]
//!   band-bipartite-f1a train WIKIDATA.bz2 [--repeats N]
//!   band-bipartite-f1a bench WIKIDATA.bz2 [--repeats N] [--min-cut F]

mod band_bipartite;
mod open_core;

use band_bipartite::{
    contract_generic_bijection, run_band_bipartite, run_band_bipartite_v10, run_band_bipartite_v2,
    run_band_bipartite_v3, run_band_bipartite_v4, run_band_bipartite_v5, run_band_bipartite_v6,
    run_band_bipartite_v7, run_band_bipartite_v8, run_band_bipartite_v9, BandBipConfig,
    BandBipScratch, BlockMetrics, BuildTimings, DigramMode,
};
use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    emit_fwd, emit_fwd_4lane_online, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill,
    INLINE, PROD_LIMIT,
};
use std::hint::black_box;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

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

/// Deterministic xorshift64* PRNG for reproducible synthetic and guard blocks.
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
    let mut v = Vec::new();
    // Edge cases
    v.push(("n1", block_from_column(b"a", 0)));
    v.push(("n2_p0", block_from_column(b"ba", 0)));
    v.push(("n2_p1", block_from_column(b"ba", 1)));
    v.push(("const64", block_from_column(&[b'z'; 64], 17)));

    // Periodic & repeated BWTs
    let abac: Vec<u8> = b"abac".iter().copied().cycle().take(1024).collect();
    let (l, p) = forward_bwt(&abac);
    v.push(("periodic_abac256", block_from_column(&l, p)));

    let aaab: Vec<u8> = b"aaab".iter().copied().cycle().take(2048).collect();
    let (l, p) = forward_bwt(&aaab);
    v.push(("periodic_aaab512", block_from_column(&l, p)));

    let ab500: Vec<u8> = b"ab".iter().copied().cycle().take(1000).collect();
    let (l, p) = forward_bwt(&ab500);
    v.push(("periodic_ab500", block_from_column(&l, p)));

    // Dense 4k
    let mut rng = Rng(0xDEAD_BEEF_CAFE_1234);
    let dense: Vec<u8> = (0..4096).map(|_| (rng.next_u64() & 0xFF) as u8).collect();
    v.push(("dense_4k", block_from_column(&dense, 123)));

    // Run-heavy 4k
    let mut rh = Vec::with_capacity(4096);
    for i in 0..128 {
        let c = b'a' + (i % 16) as u8;
        rh.extend(std::iter::repeat(c).take(32));
    }
    v.push(("run_heavy_4k", block_from_column(&rh, 37)));

    // Structured JSON-like BWT (small Wikidata-like)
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

    // Non-BWT arbitrary multicycle columns (LF of arbitrary column has multiple cycles!)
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

    // De Bruijn B(2, 6) = 64-byte word BWT (structured low-factor-complexity specimen)
    let debruijn = b"0000001000011000101000111001001011001101001111010101110110111111";
    let (l, p) = forward_bwt(debruijn);
    v.push(("debruijn_2_6", block_from_column(&l, p)));

    v
}

/// Deterministic guard corpora (fixed seed, independent of Wikidata):
/// `guard_runs` (thick-run dominated), `guard_text` (structured ASCII), `guard_random` (high entropy).
fn make_guard_corpora() -> (Vec<BlockData>, Vec<BlockData>, Vec<BlockData>) {
    // 1. guard_runs: 8 blocks of 200k rows, mostly thick runs (> 16)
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
            l.extend(std::iter::repeat(c).take(take));
        }
        runs_blocks.push(block_from_column(&l, (b * 1337 + 17) as u32));
    }

    // 2. guard_text: 8 blocks of 120k structured repetitive JSON/prose BWT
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
    for b in 0..8 {
        let mut t = Vec::with_capacity(40_000);
        while t.len() < 40_000 {
            let idx = (rng.next_u64() as usize) % words.len();
            let id = rng.next_u64() % 500;
            let chunk = format!("{{\"k\":\"{}\",\"v\":{}}}, ", words[idx].trim(), id);
            t.extend_from_slice(chunk.as_bytes());
        }
        t.truncate(40_000);
        let (l, p) = forward_bwt(&t);
        let _ = b;
        text_blocks.push(block_from_column(&l, p));
    }

    // 3. guard_random: 8 blocks of 100k high-entropy bytes (forced Open guard)
    let mut rand_blocks = Vec::new();
    for b in 0..8 {
        let l: Vec<u8> = (0..100_000)
            .map(|_| (rng.next_u64() & 0xFF) as u8)
            .collect();
        rand_blocks.push(block_from_column(&l, (b * 997 + 11) as u32));
    }

    (runs_blocks, text_blocks, rand_blocks)
}

/// Exhaustive check of ALL 873 finite permutations for n = 1..=6 across ALL marks p in 0..n,
/// plus explicit invalid-input checks.
fn verify_exhaustive_small_permutations() -> usize {
    // Invalid input checks
    assert!(contract_generic_bijection(&[], &[], 0).is_err());
    assert!(contract_generic_bijection(&[0], &[b'a'], 1).is_err());
    assert!(contract_generic_bijection(&[0, 1], &[b'a'], 0).is_err());
    assert!(contract_generic_bijection(&[0, 2], &[b'a', b'b'], 0).is_err());
    assert!(contract_generic_bijection(&[0, 0], &[b'a', b'b'], 0).is_err());

    fn next_perm(a: &mut [u32]) -> bool {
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

    let mut total_perms = 0usize;
    let mut total_checks = 0usize;
    for n in 1..=6usize {
        let mut perm: Vec<u32> = (0..n as u32).collect();
        let labels: Vec<u8> = (0..n as u8).map(|i| b'a' + i).collect();
        loop {
            total_perms += 1;
            for mark in 0..n as u32 {
                // Direct reference orbit from mark
                let mut expected = Vec::new();
                let mut cur = mark;
                for _ in 0..n {
                    expected.push(labels[cur as usize]);
                    cur = perm[cur as usize];
                    if cur == mark {
                        break;
                    }
                }
                let (c_next, c_words, c_mark) =
                    contract_generic_bijection(&perm, &labels, mark).expect("valid bijection");
                let mut got = Vec::new();
                let mut c = c_mark;
                for _ in 0..c_next.len() {
                    got.extend_from_slice(&c_words[c as usize]);
                    c = c_next[c as usize];
                    if c == c_mark {
                        break;
                    }
                }
                assert_eq!(
                    got, expected,
                    "exhaustive mismatch n={n} perm={perm:?} mark={mark}"
                );
                total_checks += 1;
            }
            if !next_perm(&mut perm) {
                break;
            }
        }
    }
    assert_eq!(total_perms, 873);
    total_checks
}

#[derive(Clone, Copy)]
enum ArmKind {
    CtrlFwd,
    CtrlFwd4Lane,
    BandBip(BandBipConfig),
    BandBipV2(BandBipConfig),
    BandBipV3(BandBipConfig),
    BandBipV4(BandBipConfig, u32),
    BandBipV5(BandBipConfig, u32),
    BandBipV6(BandBipConfig, u32, u32),
    BandBipV7(BandBipConfig, u32, u32),
    BandBipV8(BandBipConfig, u32, u32),
    BandBipV9(BandBipConfig, u32, u32),
    BandBipV10(BandBipConfig, u32, u32),
}

struct ArmSpec {
    name: &'static str,
    kind: ArmKind,
}

fn run_ctrl(
    core: &mut OpenCore,
    blk: &BlockData,
    four_lane: bool,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    let mut tm = BuildTimings::default();
    let (a6a_ns, a6b_ns, f, heads, cursors) =
        core.run_a6a_a6b_outq(&blk.records, blk.n as u32, blk.p, PROD_LIMIT, out);
    tm.a6a_ns = a6a_ns;
    tm.a6b_ns = a6b_ns;
    let tw0 = Instant::now();
    let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
    tm.wire_ns = tw0.elapsed().as_nanos() as u64;

    let te0 = Instant::now();
    if four_lane {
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
    } else {
        emit_fwd(
            &core.edges[..f.m as usize],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            blk.n,
            f.mark,
            bits,
            out,
        );
    }
    tm.emit_ns = te0.elapsed().as_nanos() as u64;

    let met = if collect_metrics {
        let edges = &core.edges[..f.m as usize];
        let mask = (1u32 << bits) - 1;
        let mut visits = 0u64;
        let mut lit_visits = 0u64;
        let mut long_visits = 0u64;
        let mut cur = f.mark;
        let mut emitted = 0usize;
        for _ in 0..edges.len() {
            let e = edges[cur as usize];
            let code = if wide {
                core.extra[cur as usize] as usize
            } else {
                (e >> bits) as usize
            };
            cur = e & mask;
            visits += 1;
            let len = core.lens[code];
            if len == 1 {
                lit_visits += 1;
                emitted += 1;
            } else if len == open_core::LONG {
                long_visits += 1;
                emitted += open_core::long_word(&core.inline16[code], &core.spelling).len();
            } else {
                emitted += usize::from(len);
            }
            if cur == f.mark || emitted >= blk.n {
                break;
            }
        }
        Some(BlockMetrics {
            m_orig: u64::from(f.m),
            m_final: u64::from(f.m),
            visits,
            lit_visits,
            long_visits,
            bands: core.bands.len() as u64,
            thin_runs: 0,
            isect_intervals: 0,
            fused_codes_minted: 0,
            one_use_fused_visits: 0,
            fallback_blocks: 0,
            wide_blocks: u64::from(wide),
            edges_bytes: (edges.len() + core.extra.len()) as u64 * 4,
            dict_bytes: (core.inline16.len() * (INLINE + 1) + core.spelling.len()) as u64,
            peak_scratch_bytes: (core.edges.capacity() * 4) as u64,
        })
    } else {
        None
    };

    (tm, met)
}

fn run_one_arm(
    arm: &ArmSpec,
    core: &mut OpenCore,
    scratch: &mut BandBipScratch,
    blk: &BlockData,
    collect_metrics: bool,
    out: &mut Vec<u8>,
) -> (BuildTimings, Option<BlockMetrics>) {
    match arm.kind {
        ArmKind::CtrlFwd => run_ctrl(core, blk, false, collect_metrics, out),
        ArmKind::CtrlFwd4Lane => run_ctrl(core, blk, true, collect_metrics, out),
        ArmKind::BandBip(cfg) => run_band_bipartite(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV2(cfg) => run_band_bipartite_v2(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV3(cfg) => run_band_bipartite_v3(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV4(cfg, min_reuse) => run_band_bipartite_v4(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV5(cfg, min_reuse) => run_band_bipartite_v5(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV6(cfg, min_reuse, sample_stride) => run_band_bipartite_v6(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            sample_stride,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV7(cfg, min_reuse, sample_stride) => run_band_bipartite_v7(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            sample_stride,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV8(cfg, min_reuse, sample_stride) => run_band_bipartite_v8(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            sample_stride,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV9(cfg, min_reuse, sample_stride) => run_band_bipartite_v9(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            sample_stride,
            collect_metrics,
            out,
        ),
        ArmKind::BandBipV10(cfg, min_reuse, sample_stride) => run_band_bipartite_v10(
            core,
            scratch,
            &blk.records,
            blk.n,
            blk.p,
            PROD_LIMIT,
            cfg,
            min_reuse,
            sample_stride,
            collect_metrics,
            out,
        ),
    }
}

fn flush_caches(buf: &mut [u8]) {
    let mut sum = 0u8;
    for chunk in buf.iter_mut().step_by(64) {
        *chunk = chunk.wrapping_add(1);
        sum = sum.wrapping_add(*chunk);
    }
    black_box(sum);
}

fn median_min_max(xs: &[f64]) -> (f64, f64, f64) {
    let mut s = xs.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = s[s.len() / 2];
    (mid, s[0], *s.last().unwrap())
}

fn all_exact_arms() -> Vec<ArmSpec> {
    let mut arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
        ArmSpec {
            name: "v1_B1_uncompact",
            kind: ArmKind::BandBip(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: false,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v1_B2_compact",
            kind: ArmKind::BandBip(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v2_B1_uncompact",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: false,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v2_B2_compact",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v2_B3_compact_4l",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: true,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v2_B4_lit_only",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v3_B1_uncompact",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: false,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v3_B2_compact",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v3_B3_compact_4l",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: true,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v3_B4_lit_only",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v3_B4_lit_only_4l",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: true,
                min_cut_frac: 0.0,
            }),
        },
        ArmSpec {
            name: "v4_B1_uncompact",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: false,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v4_B2_compact",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v4_B3_compact_4l",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only_4l",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v5_B1_uncompact",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: false,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v5_B2_compact",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v5_B3_compact_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
            ),
        },
        ArmSpec {
            name: "v6_B1_uncompact",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: false,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B2_compact",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B3_compact_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.0,
                },
                0,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.0,
                },
                0,
                16,
            ),
        },
    ];
    let mut candidates = Vec::new();
    for arm in &arms {
        if let ArmKind::BandBipV6(cfg, reuse, stride) = arm.kind {
            candidates.push(ArmSpec {
                name: v7_name(arm.name),
                kind: ArmKind::BandBipV7(cfg, reuse, stride),
            });
            candidates.push(ArmSpec {
                name: v8_name(arm.name),
                kind: ArmKind::BandBipV8(cfg, reuse, stride),
            });
            candidates.push(ArmSpec {
                name: v9_name(arm.name),
                kind: ArmKind::BandBipV9(cfg, reuse, stride),
            });
        }
    }
    arms.extend(candidates);
    arms
}

fn verify_exact_blocks(
    label: &str,
    blocks: &[&BlockData],
    arms: &[ArmSpec],
    check_zero_one_use: bool,
) -> usize {
    let mut core = OpenCore::default();
    let mut scratch = BandBipScratch::default();
    let mut out = Vec::new();
    let mut checked = 0usize;
    for (bi, blk) in blocks.iter().enumerate() {
        for arm in arms {
            let (_, met) = run_one_arm(
                arm,
                &mut core,
                &mut scratch,
                blk,
                check_zero_one_use,
                &mut out,
            );
            assert_eq!(
                out, blk.walked,
                "EXACTNESS MISMATCH on {label} block {bi} (n={}, p={}) arm {}",
                blk.n, blk.p, arm.name
            );
            if let Some(m) = met {
                if check_zero_one_use && m.visits == m.m_final && m.one_use_fused_visits > 0 {
                    panic!(
                        "ONE-USE FUSED VIOLATION on {label} block {bi} arm {}: {}",
                        arm.name, m.one_use_fused_visits
                    );
                }
            }
            checked += 1;
        }
    }
    checked
}

fn bench_suite(label: &str, blocks: &[&BlockData], arms: &[ArmSpec], repeats: usize, cold: bool) {
    bench_suite_with_state(label, blocks, arms, repeats, cold, false);
}

fn bench_suite_with_state(
    label: &str,
    blocks: &[&BlockData],
    arms: &[ArmSpec],
    repeats: usize,
    cold: bool,
    isolated: bool,
) {
    let nb = blocks.len();
    let total_rows: usize = blocks.iter().map(|b| b.n).sum();
    // Separate buffers avoid reporting v7 with v6's larger retained directory.
    // Legacy suites retain their original shared-buffer regime.
    let mut states: Vec<_> = (0..if isolated { arms.len() } else { 1 })
        .map(|_| (OpenCore::default(), BandBipScratch::default(), Vec::new()))
        .collect();
    let mut flush_buf = if cold {
        vec![0u8; FLUSH_BYTES]
    } else {
        Vec::new()
    };

    // Collect metrics once (outside timed repeats) + verify exactness
    let mut metrics: Vec<BlockMetrics> = vec![BlockMetrics::default(); arms.len()];
    for (ai, arm) in arms.iter().enumerate() {
        let (core, scratch, out) = &mut states[if isolated { ai } else { 0 }];
        for blk in blocks {
            let (_, met) = run_one_arm(arm, core, scratch, blk, true, out);
            assert_eq!(*out, blk.walked, "bench exactness mismatch {}", arm.name);
            metrics[ai].add(met.unwrap());
        }
    }

    // Warmup pass for warm mode
    if !cold {
        for (ai, arm) in arms.iter().enumerate() {
            let (core, scratch, out) = &mut states[if isolated { ai } else { 0 }];
            for blk in blocks {
                let _ = run_one_arm(arm, core, scratch, blk, false, out);
                black_box(out.as_ptr());
            }
        }
    }

    let mut rep_timings: Vec<Vec<BuildTimings>> = vec![Vec::with_capacity(repeats); arms.len()];
    for r in 0..repeats {
        // Interleaved rotation across arms per repeat
        for step in 0..arms.len() {
            let ai = (step + r) % arms.len();
            let (core, scratch, out) = &mut states[if isolated { ai } else { 0 }];
            if cold {
                flush_caches(&mut flush_buf);
            }
            let mut sum = BuildTimings::default();
            for blk in blocks {
                let (tm, _) = run_one_arm(&arms[ai], core, scratch, blk, false, out);
                black_box(out.as_ptr());
                sum.add(tm);
            }
            rep_timings[ai].push(sum);
        }
    }

    let mode_tag = if cold && isolated {
        "EVICT64"
    } else if cold {
        "COLD"
    } else {
        "WARM"
    };
    println!(
        "\n=== {label} [{mode_tag}] ({nb} blocks, {total_rows} rows, {repeats} interleaved repeats) ==="
    );
    println!(
        "{:<22} {:>8} {:>8} {:>8} {:>17} {:>8} {:>17} {:>8} {:>8} {:>8} {:>7} {:>7} {:>8}",
        "arm",
        "C_ms",
        "E_ms",
        "C+E_ms",
        "C+E(min..max)",
        "dC_ms",
        "C(min..max)",
        "vis_M",
        "lit%",
        "rep_KiB",
        "edg_KiB",
        "1use",
        "pk_KiB"
    );

    let ctrl_c_med = {
        let xs: Vec<f64> = rep_timings[0]
            .iter()
            .map(|t| t.total_c_ns() as f64 / 1e6)
            .collect();
        median_min_max(&xs).0
    };

    for (ai, arm) in arms.iter().enumerate() {
        let c_xs: Vec<f64> = rep_timings[ai]
            .iter()
            .map(|t| t.total_c_ns() as f64 / 1e6)
            .collect();
        let e_xs: Vec<f64> = rep_timings[ai]
            .iter()
            .map(|t| t.emit_ns as f64 / 1e6)
            .collect();
        let ce_xs: Vec<f64> = rep_timings[ai]
            .iter()
            .map(|t| t.total_ce_ns() as f64 / 1e6)
            .collect();
        let (c_med, c_min, c_max) = median_min_max(&c_xs);
        let (e_med, _, _) = median_min_max(&e_xs);
        let (ce_med, ce_min, ce_max) = median_min_max(&ce_xs);
        let dc = c_med - ctrl_c_med;
        let m = &metrics[ai];
        let lit_pct = 100.0 * (m.lit_visits as f64) / (m.visits.max(1) as f64);
        let edg_kib = (m.edges_bytes as f64) / (nb as f64 * 1024.0);
        let rep_kib = ((m.edges_bytes + m.dict_bytes) as f64) / (nb as f64 * 1024.0);
        let pk_kib = (m.peak_scratch_bytes as f64) / 1024.0;
        println!(
            "{:<22} {:>8.2} {:>8.2} {:>8.2} ({:>6.2}..{:>6.2}) {:>+8.2} ({:>6.2}..{:>6.2}) {:>8.3} {:>7.1}% {:>8.1} {:>7.1} {:>7} {:>8.1}",
            arm.name,
            c_med,
            e_med,
            ce_med,
            ce_min,
            ce_max,
            dc,
            c_min,
            c_max,
            m.visits as f64 / 1e6,
            lit_pct,
            rep_kib,
            edg_kib,
            m.one_use_fused_visits,
            pk_kib,
        );
    }

    if isolated {
        println!("RAW_HEADER,label,mode,arm,repeat,a6a_ns,a6b_ns,band_sort_ns,census_cut_ns,dict_mat_ns,rank_build_ns,wire_ns,emit_ns,qdec_ns");
        for (ai, arm) in arms.iter().enumerate() {
            for (r, t) in rep_timings[ai].iter().enumerate() {
                println!(
                    "RAW,{label},{mode_tag},{},{r},{},{},{},{},{},{},{},{},{}",
                    arm.name,
                    t.a6a_ns,
                    t.a6b_ns,
                    t.band_sort_ns,
                    t.census_cut_ns,
                    t.dict_mat_ns,
                    t.rank_build_ns,
                    t.wire_ns,
                    t.emit_ns,
                    t.qdec_ns
                );
            }
        }
    }

    println!("\n--- Phase breakdown (median ms across {repeats} repeats) ---");
    println!(
        "{:<22} {:>7} {:>7} {:>7} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>6}",
        "arm",
        "a6a",
        "a6b",
        "bsort",
        "cens+cut",
        "dict",
        "rank",
        "qdec",
        "wire",
        "emit",
        "isect/b",
        "f_cd/b",
        "fb_blk"
    );
    for (ai, arm) in arms.iter().enumerate() {
        let med = |f: fn(&BuildTimings) -> u64| -> f64 {
            let xs: Vec<f64> = rep_timings[ai].iter().map(|t| f(t) as f64 / 1e6).collect();
            median_min_max(&xs).0
        };
        let m = &metrics[ai];
        println!(
            "{:<22} {:>7.2} {:>7.2} {:>7.2} {:>8.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.0} {:>6.0} {:>6}",
            arm.name,
            med(|t| t.a6a_ns),
            med(|t| t.a6b_ns),
            med(|t| t.band_sort_ns),
            med(|t| t.census_cut_ns),
            med(|t| t.dict_mat_ns),
            med(|t| t.rank_build_ns),
            med(|t| t.qdec_ns),
            med(|t| t.wire_ns),
            med(|t| t.emit_ns),
            m.isect_intervals as f64 / nb as f64,
            m.fused_codes_minted as f64 / nb as f64,
            m.fallback_blocks,
        );
    }
}

fn cmd_exact(wiki_path: Option<&str>) {
    let ex_checks = verify_exhaustive_small_permutations();
    println!("Exhaustive small permutations (n=1..=6, 873 perms): {ex_checks}/{ex_checks} EXACT + 5/5 invalid rejected");

    let arms = all_exact_arms();
    let synth = make_synthetic_suite();
    let synth_refs: Vec<&BlockData> = synth.iter().map(|(_, b)| b).collect();
    let s_chk = verify_exact_blocks("synthetic", &synth_refs, &arms, false);
    println!(
        "Synthetic BWT + non-BWT multicycle ({} cases x {} arms): {s_chk}/{s_chk} EXACT",
        synth.len(),
        arms.len()
    );

    let (gr, gt, grand) = make_guard_corpora();
    let gr_refs: Vec<&BlockData> = gr.iter().collect();
    let gt_refs: Vec<&BlockData> = gt.iter().collect();
    let grand_refs: Vec<&BlockData> = grand.iter().collect();
    let g1 = verify_exact_blocks("guard_runs", &gr_refs, &arms, false);
    let g2 = verify_exact_blocks("guard_text", &gt_refs, &arms, true);
    let g3 = verify_exact_blocks("guard_random", &grand_refs, &arms, false);
    println!("Guard corpora: runs={g1}, text={g2}, random={g3} ALL EXACT");

    if let Some(path) = wiki_path {
        let blocks = load_bz2_blocks(path, true);
        let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
        let non_adm: Vec<&BlockData> = blocks.iter().filter(|b| !b.admitted).collect();
        let c1 = verify_exact_blocks("wikidata_admitted", &admitted, &arms, true);
        let c2 = verify_exact_blocks("wikidata_forced_non_admitted", &non_adm, &arms, false);
        println!(
            "Wikidata: admitted={} ({c1}/{c1} EXACT, 0 one-use violations), forced_non_admitted={} ({c2}/{c2} EXACT)",
            admitted.len(),
            non_adm.len()
        );
    }
}

fn cmd_train(wiki_path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(wiki_path, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    assert!(
        admitted.len() > TRAIN_SPLIT_BLOCKS,
        "expected > {} admitted blocks, got {}",
        TRAIN_SPLIT_BLOCKS,
        admitted.len()
    );
    let train = &admitted[..TRAIN_SPLIT_BLOCKS];
    let arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
        ArmSpec {
            name: "v2_B2_compact",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.15,
            }),
        },
        ArmSpec {
            name: "v2_B4_lit_only",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.15,
            }),
        },
        ArmSpec {
            name: "v3_B2_compact",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.15,
            }),
        },
        ArmSpec {
            name: "v3_B4_lit_only",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: 0.15,
            }),
        },
        ArmSpec {
            name: "v4_B2_compact",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v4_B3_compact_4l",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only_4l",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B2_compact",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B3_compact_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v6_B2_compact",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B3_compact_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: 0.15,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: 0.15,
                },
                8,
                16,
            ),
        },
    ];
    bench_suite("TRAIN wikidata[0..117]", train, &arms, repeats, false);
    bench_suite("TRAIN wikidata[0..117]", train, &arms, repeats, true);
}

fn cmd_bench(wiki_path: &str, repeats: usize, min_cut: f64) {
    let blocks = load_bz2_blocks(wiki_path, false);
    let admitted: Vec<&BlockData> = blocks.iter().filter(|b| b.admitted).collect();
    let heldout = &admitted[TRAIN_SPLIT_BLOCKS..];
    let arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
        ArmSpec {
            name: "v2_B2_compact",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: min_cut,
            }),
        },
        ArmSpec {
            name: "v2_B4_lit_only",
            kind: ArmKind::BandBipV2(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: min_cut,
            }),
        },
        ArmSpec {
            name: "v3_B2_compact",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::FullShort,
                compact: true,
                four_lane: false,
                min_cut_frac: min_cut,
            }),
        },
        ArmSpec {
            name: "v3_B4_lit_only",
            kind: ArmKind::BandBipV3(BandBipConfig {
                mode: DigramMode::LitOnly,
                compact: true,
                four_lane: false,
                min_cut_frac: min_cut,
            }),
        },
        ArmSpec {
            name: "v4_B2_compact",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v4_B4_lit_only_4l",
            kind: ArmKind::BandBipV4(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B2_compact",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B3_compact_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v5_B4_lit_only_4l",
            kind: ArmKind::BandBipV5(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: min_cut,
                },
                8,
            ),
        },
        ArmSpec {
            name: "v6_B2_compact",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B3_compact_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::FullShort,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: min_cut,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: false,
                    min_cut_frac: min_cut,
                },
                8,
                16,
            ),
        },
        ArmSpec {
            name: "v6_B4_lit_only_4l",
            kind: ArmKind::BandBipV6(
                BandBipConfig {
                    mode: DigramMode::LitOnly,
                    compact: true,
                    four_lane: true,
                    min_cut_frac: min_cut,
                },
                8,
                16,
            ),
        },
    ];
    bench_suite("HELDOUT wikidata[117..233]", heldout, &arms, repeats, false);
    bench_suite("HELDOUT wikidata[117..233]", heldout, &arms, repeats, true);

    let (gr, gt, grand) = make_guard_corpora();
    let gr_refs: Vec<&BlockData> = gr.iter().collect();
    let gt_refs: Vec<&BlockData> = gt.iter().collect();
    let grand_refs: Vec<&BlockData> = grand.iter().collect();
    bench_suite("GUARD runs (8x200k)", &gr_refs, &arms, 5, false);
    bench_suite("GUARD text (8x40k BWT)", &gt_refs, &arms, 5, false);
    bench_suite("GUARD random (8x100k forced)", &grand_refs, &arms, 5, false);
}

fn v7_name(name: &str) -> &'static str {
    match name {
        "v6_B1_uncompact" => "v7_B1_uncompact",
        "v6_B2_compact" => "v7_B2_compact",
        "v6_B3_compact_4l" => "v7_B3_compact_4l",
        "v6_B4_lit_only" => "v7_B4_lit_only",
        "v6_B4_lit_only_4l" => "v7_B4_lit_only_4l",
        _ => unreachable!(),
    }
}

fn verify_v7_parity(blocks: &[BlockData]) {
    let mut left = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let mut right = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let arms = all_exact_arms();
    let mut checks = 0;
    for block in blocks {
        for arm in &arms {
            if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
                for (cut, reuse) in [(0.0, 0), (0.15, 8)] {
                    cfg.min_cut_frac = cut;
                    let a = ArmSpec {
                        name: arm.name,
                        kind: ArmKind::BandBipV6(cfg, reuse, stride),
                    };
                    let b = ArmSpec {
                        name: v7_name(arm.name),
                        kind: ArmKind::BandBipV7(cfg, reuse, stride),
                    };
                    let (_, ma) =
                        run_one_arm(&a, &mut left.0, &mut left.1, block, true, &mut left.2);
                    let (_, mb) =
                        run_one_arm(&b, &mut right.0, &mut right.1, block, true, &mut right.2);
                    assert_eq!(left.2, block.walked);
                    assert_eq!(left.2, right.2);
                    let (mut ma, mut mb) = (ma.unwrap(), mb.unwrap());
                    // Scratch is the intended difference; every product metric must agree.
                    ma.peak_scratch_bytes = 0;
                    mb.peak_scratch_bytes = 0;
                    assert_eq!(ma, mb, "product mismatch {}", arm.name);
                    checks += 1;
                }
            }
        }
    }
    println!("v6/v7 parity: {checks} exact output and complete product-metric comparisons");
}

fn cmd_directory_exact(path: &str) {
    let blocks = load_bz2_blocks(path, true);
    verify_v7_parity(&blocks);
    let (runs, text, random) = make_guard_corpora();
    verify_v7_parity(&runs);
    verify_v7_parity(&text);
    verify_v7_parity(&random);
}

fn cmd_directory_bench(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let mut arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
    ];
    for arm in all_exact_arms() {
        if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
            if !cfg.compact {
                continue;
            }
            cfg.min_cut_frac = 0.15;
            arms.push(ArmSpec {
                name: arm.name,
                kind: ArmKind::BandBipV6(cfg, 8, stride),
            });
            arms.push(ArmSpec {
                name: v7_name(arm.name),
                kind: ArmKind::BandBipV7(cfg, 8, stride),
            });
        }
    }
    for cold in [false, true] {
        bench_suite_with_state(
            "DIRECTORY HELDOUT wikidata[117..233]",
            &admitted[TRAIN_SPLIT_BLOCKS..],
            &arms,
            repeats,
            cold,
            true,
        );
    }
    let (runs, text, random) = make_guard_corpora();
    for (label, blocks) in [
        ("GUARD runs", runs),
        ("GUARD text", text),
        ("GUARD random", random),
    ] {
        let refs: Vec<_> = blocks.iter().collect();
        bench_suite_with_state(label, &refs, &arms, 5, false, true);
    }
}

fn cmd_dev_rank_profile(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert!(admitted.len() >= TRAIN_SPLIT_BLOCKS);
    let train = &admitted[..TRAIN_SPLIT_BLOCKS];
    for (name, mode) in [
        ("v6_B2_compact", DigramMode::FullShort),
        ("v6_B4_lit_only", DigramMode::LitOnly),
    ] {
        let cfg = BandBipConfig {
            mode,
            compact: true,
            four_lane: false,
            min_cut_frac: 0.15,
        };
        let mut core = OpenCore::default();
        let mut scratch = band_bipartite::BandBipScratch::default();
        let mut out = Vec::new();
        // warmup
        for blk in train {
            let _ = band_bipartite::profile_v6_rank_dev(
                &mut core,
                &mut scratch,
                &blk.records,
                blk.n,
                blk.p,
                PROD_LIMIT,
                cfg,
                8,
                16,
                &mut out,
            );
        }
        let mut totals = Vec::new();
        for _ in 0..repeats {
            let mut sum = band_bipartite::RankProfile::default();
            for blk in train {
                let p = band_bipartite::profile_v6_rank_dev(
                    &mut core,
                    &mut scratch,
                    &blk.records,
                    blk.n,
                    blk.p,
                    PROD_LIMIT,
                    cfg,
                    8,
                    16,
                    &mut out,
                );
                sum.add(p);
            }
            totals.push(sum);
        }
        let med = |f: fn(&band_bipartite::RankProfile) -> u64| -> f64 {
            let xs: Vec<f64> = totals.iter().map(|t| f(t) as f64 / 1e6).collect();
            median_min_max(&xs).0
        };
        let p0 = totals[0];
        let rank_sum = med(|t| t.kept_init_ns)
            + med(|t| t.elim_walk_ns)
            + med(|t| t.rank_tbl_ns)
            + med(|t| t.elim_pack_ns);
        let wire_sum = med(|t| t.wire_r0_ns) + med(|t| t.wire_r1_ns) + med(|t| t.wire_r2_ns);
        println!(
            "\n=== DEV-SPLIT RANK PROFILE: {name} (wikidata[0..117], {repeats} warm reps) ==="
        );
        println!(
            "rank_sub (ms): kept_init={:.2}  elim_walk={:.2}  rank_tbl={:.2}  elim_pack={:.2}  (sum={:.2})",
            med(|t| t.kept_init_ns),
            med(|t| t.elim_walk_ns),
            med(|t| t.rank_tbl_ns),
            med(|t| t.elim_pack_ns),
            rank_sum
        );
        println!(
            "wire_sub (ms): r0={:.2}  r1={:.2}  r2={:.2}  (sum={:.2})",
            med(|t| t.wire_r0_ns),
            med(|t| t.wire_r1_ns),
            med(|t| t.wire_r2_ns),
            wire_sum
        );
        println!(
            "counts: m={}  thin_runs={} (skip={:.1}%)  inner_iters={}  band_adv={}  elim_spans={}  elim_total={} ({:.1}%)",
            p0.m_total,
            p0.thin_runs_total,
            100.0 * p0.thin_runs_skip as f64 / p0.thin_runs_total.max(1) as f64,
            p0.inner_iters,
            p0.band_advances,
            p0.elim_spans,
            p0.elim_total,
            100.0 * p0.elim_total as f64 / p0.m_total.max(1) as f64
        );
        println!(
            "bands/rows: r0={}/{}  r1={}/{}  r2={}/{}  flat_ab={} hybrid_ab={} reallocs={}",
            p0.bands_r0,
            p0.rows_r0,
            p0.bands_r1,
            p0.rows_r1,
            p0.bands_r2,
            p0.rows_r2,
            p0.flat_ab_blocks,
            p0.hybrid_ab_blocks,
            p0.elim_v_reallocs
        );
    }
}

fn v8_name(name: &str) -> &'static str {
    match name {
        "v6_B1_uncompact" => "v8_B1_uncompact",
        "v6_B2_compact" => "v8_B2_compact",
        "v6_B3_compact_4l" => "v8_B3_compact_4l",
        "v6_B4_lit_only" => "v8_B4_lit_only",
        "v6_B4_lit_only_4l" => "v8_B4_lit_only_4l",
        _ => unreachable!(),
    }
}

fn verify_v8_parity(blocks: &[BlockData]) {
    let mut left = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let mut right = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let arms = all_exact_arms();
    let mut checks = 0;
    for block in blocks {
        for arm in &arms {
            if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
                for (cut, reuse) in [(0.0, 0), (0.15, 8)] {
                    cfg.min_cut_frac = cut;
                    let a = ArmSpec {
                        name: arm.name,
                        kind: ArmKind::BandBipV6(cfg, reuse, stride),
                    };
                    let b = ArmSpec {
                        name: v8_name(arm.name),
                        kind: ArmKind::BandBipV8(cfg, reuse, stride),
                    };
                    let (_, ma) =
                        run_one_arm(&a, &mut left.0, &mut left.1, block, true, &mut left.2);
                    let (_, mb) =
                        run_one_arm(&b, &mut right.0, &mut right.1, block, true, &mut right.2);
                    assert_eq!(left.2, block.walked);
                    assert_eq!(left.2, right.2);
                    let (mut ma, mut mb) = (ma.unwrap(), mb.unwrap());
                    // Exact contracted edge-table bit-for-bit equality (not just decoded bytes)
                    let mf = ma.m_final as usize;
                    assert_eq!(
                        left.0.edges[..mf],
                        right.0.edges[..mf],
                        "edge table mismatch {}",
                        arm.name
                    );
                    assert_eq!(left.0.extra, right.0.extra, "extra mismatch {}", arm.name);
                    assert_eq!(left.0.lens, right.0.lens, "lens mismatch {}", arm.name);
                    ma.peak_scratch_bytes = 0;
                    mb.peak_scratch_bytes = 0;
                    assert_eq!(ma, mb, "product mismatch {}", arm.name);
                    checks += 1;
                }
            }
        }
    }
    println!(
        "v6/v8 parity: {checks} exact output, edge-table, and complete product-metric comparisons"
    );
}

fn cmd_v8_exact(path: &str) {
    let blocks = load_bz2_blocks(path, true);
    verify_v8_parity(&blocks);
    let (runs, text, random) = make_guard_corpora();
    verify_v8_parity(&runs);
    verify_v8_parity(&text);
    verify_v8_parity(&random);
}

fn v8_comparison_arms() -> Vec<ArmSpec> {
    let mut arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
    ];
    for arm in all_exact_arms() {
        if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
            if !cfg.compact {
                continue;
            }
            cfg.min_cut_frac = 0.15;
            arms.push(ArmSpec {
                name: arm.name,
                kind: ArmKind::BandBipV6(cfg, 8, stride),
            });
            arms.push(ArmSpec {
                name: v8_name(arm.name),
                kind: ArmKind::BandBipV8(cfg, 8, stride),
            });
        }
    }
    arms
}

fn cmd_v8_train(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v8_comparison_arms();
    bench_suite_with_state(
        "V8 DEV-SPLIT wikidata[0..117]",
        &admitted[..TRAIN_SPLIT_BLOCKS],
        &arms,
        repeats,
        false,
        true,
    );
}

fn cmd_v8_bench(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v8_comparison_arms();
    for cold in [false, true] {
        bench_suite_with_state(
            "V8 HELDOUT wikidata[117..233]",
            &admitted[TRAIN_SPLIT_BLOCKS..],
            &arms,
            repeats,
            cold,
            true,
        );
    }
    let (runs, text, random) = make_guard_corpora();
    for (label, blocks) in [
        ("GUARD runs", runs),
        ("GUARD text", text),
        ("GUARD random", random),
    ] {
        let refs: Vec<_> = blocks.iter().collect();
        bench_suite_with_state(label, &refs, &arms, 5, false, true);
    }
}

fn v9_name(name: &str) -> &'static str {
    match name {
        "v6_B1_uncompact" => "v9_B1_uncompact",
        "v6_B2_compact" => "v9_B2_compact",
        "v6_B3_compact_4l" => "v9_B3_compact_4l",
        "v6_B4_lit_only" => "v9_B4_lit_only",
        "v6_B4_lit_only_4l" => "v9_B4_lit_only_4l",
        _ => unreachable!(),
    }
}

fn verify_v9_parity(blocks: &[BlockData]) {
    let mut left = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let mut right = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let arms = all_exact_arms();
    let mut checks = 0;
    for block in blocks {
        for arm in &arms {
            if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
                for (cut, reuse) in [(0.0, 0), (0.15, 8)] {
                    cfg.min_cut_frac = cut;
                    let a = ArmSpec {
                        name: v8_name(arm.name),
                        kind: ArmKind::BandBipV8(cfg, reuse, stride),
                    };
                    let b = ArmSpec {
                        name: v9_name(arm.name),
                        kind: ArmKind::BandBipV9(cfg, reuse, stride),
                    };
                    let (_, ma) =
                        run_one_arm(&a, &mut left.0, &mut left.1, block, true, &mut left.2);
                    let (_, mb) =
                        run_one_arm(&b, &mut right.0, &mut right.1, block, true, &mut right.2);
                    assert_eq!(left.2, block.walked);
                    assert_eq!(left.2, right.2);
                    let (mut ma, mut mb) = (ma.unwrap(), mb.unwrap());
                    let mf = ma.m_final as usize;
                    assert_eq!(
                        left.0.edges[..mf],
                        right.0.edges[..mf],
                        "edge table mismatch {}",
                        arm.name
                    );
                    assert_eq!(left.0.extra, right.0.extra, "extra mismatch {}", arm.name);
                    assert_eq!(left.0.lens, right.0.lens, "lens mismatch {}", arm.name);
                    ma.peak_scratch_bytes = 0;
                    mb.peak_scratch_bytes = 0;
                    assert_eq!(ma, mb, "product mismatch {}", arm.name);
                    checks += 1;
                }
            }
        }
    }
    println!(
        "v8/v9 parity: {checks} exact output, edge-table, and complete product-metric comparisons"
    );
}

fn cmd_v9_exact(path: &str) {
    let blocks = load_bz2_blocks(path, true);
    verify_v9_parity(&blocks);
    let (runs, text, random) = make_guard_corpora();
    verify_v9_parity(&runs);
    verify_v9_parity(&text);
    verify_v9_parity(&random);
}

fn cmd_v9_train(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v9_comparison_arms();
    bench_suite_with_state(
        "V9 DEV-SPLIT wikidata[0..117]",
        &admitted[..TRAIN_SPLIT_BLOCKS],
        &arms,
        repeats,
        false,
        true,
    );
}

fn v9_comparison_arms() -> Vec<ArmSpec> {
    let mut arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
    ];
    for arm in all_exact_arms() {
        if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
            if !cfg.compact {
                continue;
            }
            cfg.min_cut_frac = 0.15;
            arms.push(ArmSpec {
                name: v8_name(arm.name),
                kind: ArmKind::BandBipV8(cfg, 8, stride),
            });
            arms.push(ArmSpec {
                name: v9_name(arm.name),
                kind: ArmKind::BandBipV9(cfg, 8, stride),
            });
        }
    }
    arms
}

fn cmd_v9_bench(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v9_comparison_arms();
    for cold in [false, true] {
        bench_suite_with_state(
            "V9 HELDOUT wikidata[117..233]",
            &admitted[TRAIN_SPLIT_BLOCKS..],
            &arms,
            repeats,
            cold,
            true,
        );
    }
    let (runs, text, random) = make_guard_corpora();
    for (label, blocks) in [
        ("GUARD runs", runs),
        ("GUARD text", text),
        ("GUARD random", random),
    ] {
        let refs: Vec<_> = blocks.iter().collect();
        bench_suite_with_state(label, &refs, &arms, 5, false, true);
    }
}

fn v10_name(name: &str) -> &'static str {
    match name {
        "v6_B1_uncompact" => "v10_B1_uncompact",
        "v6_B2_compact" => "v10_B2_compact",
        "v6_B3_compact_4l" => "v10_B3_compact_4l",
        "v6_B4_lit_only" => "v10_B4_lit_only",
        "v6_B4_lit_only_4l" => "v10_B4_lit_only_4l",
        _ => unreachable!(),
    }
}

fn verify_v10_parity(blocks: &[BlockData]) {
    let mut left = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let mut right = (OpenCore::default(), BandBipScratch::default(), Vec::new());
    let arms = all_exact_arms();
    let mut checks = 0;
    for block in blocks {
        for arm in &arms {
            if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
                for (cut, reuse) in [(0.0, 0), (0.15, 8)] {
                    cfg.min_cut_frac = cut;
                    let a = ArmSpec {
                        name: v9_name(arm.name),
                        kind: ArmKind::BandBipV9(cfg, reuse, stride),
                    };
                    let b = ArmSpec {
                        name: v10_name(arm.name),
                        kind: ArmKind::BandBipV10(cfg, reuse, stride),
                    };
                    let (_, ma) =
                        run_one_arm(&a, &mut left.0, &mut left.1, block, true, &mut left.2);
                    let (_, mb) =
                        run_one_arm(&b, &mut right.0, &mut right.1, block, true, &mut right.2);
                    assert_eq!(left.2, block.walked);
                    assert_eq!(left.2, right.2);
                    let (mut ma, mut mb) = (ma.unwrap(), mb.unwrap());
                    let mf = ma.m_final as usize;
                    assert_eq!(
                        left.0.edges[..mf],
                        right.0.edges[..mf],
                        "edge table mismatch {}",
                        arm.name
                    );
                    assert_eq!(left.0.extra, right.0.extra, "extra mismatch {}", arm.name);
                    assert_eq!(left.0.lens, right.0.lens, "lens mismatch {}", arm.name);
                    ma.peak_scratch_bytes = 0;
                    mb.peak_scratch_bytes = 0;
                    assert_eq!(ma, mb, "product mismatch {}", arm.name);
                    checks += 1;
                }
            }
        }
    }
    println!(
        "v9/v10 parity: {checks} exact output, edge-table, and complete product-metric comparisons"
    );
}

fn cmd_v10_exact(path: &str) {
    let blocks = load_bz2_blocks(path, true);
    verify_v10_parity(&blocks);
    let (runs, text, random) = make_guard_corpora();
    verify_v10_parity(&runs);
    verify_v10_parity(&text);
    verify_v10_parity(&random);
}

fn cmd_v10_train(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v10_comparison_arms();
    bench_suite_with_state(
        "V10 DEV-SPLIT wikidata[0..117]",
        &admitted[..TRAIN_SPLIT_BLOCKS],
        &arms,
        repeats,
        false,
        true,
    );
}

fn v10_comparison_arms() -> Vec<ArmSpec> {
    let mut arms = vec![
        ArmSpec {
            name: "ctrl_fwd",
            kind: ArmKind::CtrlFwd,
        },
        ArmSpec {
            name: "ctrl_fwd_4lane",
            kind: ArmKind::CtrlFwd4Lane,
        },
    ];
    for arm in all_exact_arms() {
        if let ArmKind::BandBipV6(mut cfg, _, stride) = arm.kind {
            if !cfg.compact {
                continue;
            }
            cfg.min_cut_frac = 0.15;
            arms.push(ArmSpec {
                name: v9_name(arm.name),
                kind: ArmKind::BandBipV9(cfg, 8, stride),
            });
            arms.push(ArmSpec {
                name: v10_name(arm.name),
                kind: ArmKind::BandBipV10(cfg, 8, stride),
            });
        }
    }
    arms
}

fn cmd_v10_bench(path: &str, repeats: usize) {
    let blocks = load_bz2_blocks(path, false);
    let admitted: Vec<_> = blocks.iter().filter(|b| b.admitted).collect();
    assert_eq!(admitted.len(), 233, "canonical admitted corpus count");
    let arms = v10_comparison_arms();
    for cold in [false, true] {
        bench_suite_with_state(
            "V10 HELDOUT wikidata[117..233]",
            &admitted[TRAIN_SPLIT_BLOCKS..],
            &arms,
            repeats,
            cold,
            true,
        );
    }
    let (runs, text, random) = make_guard_corpora();
    for (label, blocks) in [
        ("GUARD runs", runs),
        ("GUARD text", text),
        ("GUARD random", random),
    ] {
        let refs: Vec<_> = blocks.iter().collect();
        bench_suite_with_state(label, &refs, &arms, 5, false, true);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: {} exact|train|bench|directory-exact|directory-bench|dev-rank-profile|v8-exact|v8-train|v8-bench|v9-exact|v9-train|v9-bench [WIKIDATA.bz2] [--repeats N] [--min-cut F]",
            args[0]
        );
        std::process::exit(1);
    }
    let mut repeats = 7usize;
    let mut min_cut = 0.15f64;
    let mut i = 2;
    let mut path: Option<&str> = None;
    while i < args.len() {
        if args[i] == "--repeats" && i + 1 < args.len() {
            repeats = args[i + 1].parse().expect("repeats");
            i += 2;
        } else if args[i] == "--min-cut" && i + 1 < args.len() {
            min_cut = args[i + 1].parse().expect("min-cut");
            i += 2;
        } else if path.is_none() {
            path = Some(&args[i]);
            i += 1;
        } else {
            i += 1;
        }
    }
    match args[1].as_str() {
        "exact" => cmd_exact(path),
        "directory-exact" => cmd_directory_exact(path.expect("directory-exact requires corpus")),
        "directory-bench" => {
            cmd_directory_bench(path.expect("directory-bench requires corpus"), repeats)
        }
        "dev-rank-profile" => cmd_dev_rank_profile(
            path.expect("dev-rank-profile requires corpus"),
            repeats.min(3),
        ),
        "v8-exact" => cmd_v8_exact(path.expect("v8-exact requires corpus")),
        "v8-train" => cmd_v8_train(path.expect("v8-train requires corpus"), repeats.min(3)),
        "v8-bench" => cmd_v8_bench(path.expect("v8-bench requires corpus"), repeats),
        "v9-exact" => cmd_v9_exact(path.expect("v9-exact requires corpus")),
        "v10-exact" => cmd_v10_exact(path.expect("v10-exact requires corpus")),
        "v10-train" => cmd_v10_train(path.expect("v10-train requires corpus"), repeats.min(3)),
        "v10-bench" => cmd_v10_bench(path.expect("v10-bench requires corpus"), repeats),
        "v9-train" => cmd_v9_train(path.expect("v9-train requires corpus"), repeats.min(3)),
        "v9-bench" => cmd_v9_bench(path.expect("v9-bench requires corpus"), repeats),
        "train" => cmd_train(path.expect("train needs wikidata.bz2"), repeats.min(3)),
        "bench" => cmd_bench(path.expect("bench needs wikidata.bz2"), repeats, min_cut),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_census_synthetic_and_guard_parity() {
        let synth: Vec<_> = make_synthetic_suite().into_iter().map(|(_, b)| b).collect();
        verify_v10_parity(&synth);
        let (runs, text, random) = make_guard_corpora();
        verify_v10_parity(&runs);
        verify_v10_parity(&text);
        verify_v10_parity(&random);
    }

    #[test]
    fn exhaustive_small_permutations_and_invalid_inputs() {
        let checks = verify_exhaustive_small_permutations();
        assert!(checks > 4000);
    }

    #[test]
    fn synthetic_bwt_and_multicycle_exactness() {
        let arms = all_exact_arms();
        let synth = make_synthetic_suite();
        let refs: Vec<&BlockData> = synth.iter().map(|(_, b)| b).collect();
        let checked = verify_exact_blocks("unit_synthetic", &refs, &arms, false);
        assert_eq!(checked, synth.len() * arms.len());
    }

    #[test]
    fn guard_corpora_exactness() {
        let arms = all_exact_arms();
        let (gr, gt, grand) = make_guard_corpora();
        let gr_refs: Vec<&BlockData> = gr.iter().collect();
        let gt_refs: Vec<&BlockData> = gt.iter().collect();
        let grand_refs: Vec<&BlockData> = grand.iter().collect();
        verify_exact_blocks("unit_guard_runs", &gr_refs, &arms, false);
        verify_exact_blocks("unit_guard_text", &gt_refs, &arms, true);
        verify_exact_blocks("unit_guard_random", &grand_refs, &arms, false);
    }
}
