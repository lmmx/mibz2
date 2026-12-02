#![forbid(unsafe_code)]
//! Paid decoder composition investigation: Open-run-skipping selective partial contraction
//! (`decoder-composition--open-runskip-selective-hybrid`).
//!
//! Frozen pre-data registration: `registration.md` beside this crate.
//!
//! Subcommands:
//!   exact [WIKIDATA.bz2]
//!   census WIKIDATA.bz2 [--split train|heldout]
//!   bench-q1 WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--raw-tsv PATH]
//!   bench-paid WIKIDATA.bz2 [--split train|heldout] [--repeats N] [--raw-tsv PATH]
//!   guards [--repeats N] [--raw-tsv PATH]

mod hybrid;
mod open_core;
mod selective_trie;

use hybrid::{
    apply_open_short_2hop_and_emit, emit_unified_1lane, emit_unified_4lane,
    patch_shortcuts_into_tables, CompleteTop3Map, HybridOpenMap, HybridTelemetry, TwoHopScratch,
};
use mibz2::bwt::{build, walk, InverseBwt, OpenCells, TVector};
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use open_core::{
    emit_fwd, emit_fwd_4lane_online, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill,
    INLINE, PROD_LIMIT,
};
use selective_trie::{
    build_pruned_top3_trie, discover_top_3gram_bnb, read_vm_hwm_kib, thread_cpu_ns,
    PrunedShortcuts, TrieScratch,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const FLUSH_BYTES: usize = 64 * 1024 * 1024;

#[allow(dead_code)]
struct BlockData {
    runs: Option<Runs>,
    records: Vec<u16>,
    n: usize,
    p: u32,
    expected_crc: u32,
    expected_decoded_len: usize,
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

fn load_bz2_blocks(path: &str, open_only: bool) -> Vec<BlockData> {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut tt = TVector::default();
    let mut blocks = Vec::new();
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut dec_buf = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).expect("runs::front");
        let p = b.orig_ptr;
        let expected_crc = b.crc;
        let records = r.records().to_vec();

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

        if open_only && !admitted {
            syms = b.syms;
            continue;
        }

        // Ground truth via verbatim mibz2::mtf + bwt::build + bwt::walk + unrle + crc32
        mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");
        assert_eq!(ll.len(), n);
        let mut walked = Vec::new();
        build(&ll, &counts, &mut tt);
        walk(&tt, p, &mut walked);
        dec_buf.clear();
        unrle(&walked, &mut dec_buf, k).expect("unrle ground truth");
        let got_crc = crc32(&dec_buf, k);
        assert_eq!(got_crc, expected_crc, "ground truth CRC mismatch");

        blocks.push(BlockData {
            runs: Some(r),
            records,
            n,
            p,
            expected_crc,
            expected_decoded_len: dec_buf.len(),
            admitted,
            walked,
        });
        syms = b.syms;
    }
    blocks
}

fn forward_bwt(t: &[u8]) -> (Vec<u8>, u32) {
    let n = t.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = t[(a + off) % n];
            let cb = t[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0u32;
    for (row, &start) in idx.iter().enumerate() {
        if start == 0 {
            orig_ptr = row as u32;
        }
        l.push(t[(start + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn reference_walk_from_column(l: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut tt = TVector::default();
    build(l, &counts, &mut tt);
    let mut out = Vec::new();
    walk(&tt, p, &mut out);
    out
}

fn lcg(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed
}

fn make_guard_blocks(kind: &str) -> Vec<BlockData> {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    match kind {
        "guard_runs" => {
            for idx in 0..8usize {
                let n = 200_000usize;
                let mut l = Vec::with_capacity(n);
                let mut seed = 0x5151_0001u64 + idx as u64;
                let mut cur = (idx as u8).wrapping_mul(17).wrapping_add(33);
                while l.len() < n {
                    let run_len = (200 + (lcg(&mut seed) % 2400) as usize).min(n - l.len());
                    l.resize(l.len() + run_len, cur);
                    cur = cur.wrapping_add(1 + (lcg(&mut seed) % 7) as u8);
                }
                let p = (lcg(&mut seed) as usize % n) as u32;
                let records = records_of(&l);
                let walked = reference_walk_from_column(&l, p);
                let mut dec = Vec::new();
                let _ = unrle(&walked, &mut dec, k);
                let expected_crc = crc32(&dec, k);
                blocks.push(BlockData {
                    runs: None,
                    records,
                    n,
                    p,
                    expected_crc,
                    expected_decoded_len: dec.len(),
                    admitted: true,
                    walked,
                });
            }
        }
        "guard_random" => {
            for idx in 0..8usize {
                let n = 100_000usize;
                let mut l = Vec::with_capacity(n);
                let mut seed = 0x9988_0001u64 + idx as u64;
                for _ in 0..n {
                    l.push((lcg(&mut seed) >> 32) as u8);
                }
                let p = (lcg(&mut seed) as usize % n) as u32;
                let records = records_of(&l);
                let walked = reference_walk_from_column(&l, p);
                let mut dec = Vec::new();
                let _ = unrle(&walked, &mut dec, k);
                let expected_crc = crc32(&dec, k);
                blocks.push(BlockData {
                    runs: None,
                    records,
                    n,
                    p,
                    expected_crc,
                    expected_decoded_len: dec.len(),
                    admitted: true,
                    walked,
                });
            }
        }
        "guard_text" => {
            for idx in 0..8usize {
                let n = 40_000usize;
                let mut text = Vec::with_capacity(n);
                let mut seed = 0x7777_0001u64 + idx as u64;
                let keys = [
                    b"{\"id\":\"Q" as &[u8],
                    b"\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"",
                    b"\"},\"de\":{\"language\":\"de\",\"value\":\"",
                    b"\"}},\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"property\":\"P31\"}}]}}\n",
                ];
                while text.len() < n {
                    let s = format!(
                        "{}{}{}{}{}{}{}",
                        std::str::from_utf8(keys[0]).unwrap(),
                        10000 + (lcg(&mut seed) % 90000),
                        std::str::from_utf8(keys[1]).unwrap(),
                        (lcg(&mut seed) % 999999),
                        std::str::from_utf8(keys[2]).unwrap(),
                        (lcg(&mut seed) % 999999),
                        std::str::from_utf8(keys[3]).unwrap(),
                    );
                    let take = s.len().min(n - text.len());
                    text.extend_from_slice(&s.as_bytes()[..take]);
                }
                let (l, p) = forward_bwt(&text);
                let records = records_of(&l);
                let walked = reference_walk_from_column(&l, p);
                let mut dec = Vec::new();
                let _ = unrle(&walked, &mut dec, k);
                let expected_crc = crc32(&dec, k);
                blocks.push(BlockData {
                    runs: None,
                    records,
                    n,
                    p,
                    expected_crc,
                    expected_decoded_len: dec.len(),
                    admitted: true,
                    walked,
                });
            }
        }
        _ => panic!("unknown guard kind: {kind}"),
    }
    blocks
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

/// Run OpenCore(limit, optional extra_keep) and emit into `out`.
#[allow(clippy::too_many_arguments)]
fn run_open_core_block(
    core: &mut OpenCore,
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    extra_keep: Option<(u32, u32)>,
    top3_ranks: &mut Vec<u32>,
    out: &mut Vec<u8>,
    use_4lane: bool,
) -> (u64, u64, u64, u64, usize, usize) {
    let (t_p1, t_ind, f, heads, cursors) = core
        .run_a6a_a6b_outq_with_keep_range(records, n as u32, p, limit, extra_keep, top3_ranks, out);
    let m = f.m as usize;
    let tw0 = Instant::now();
    let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, out);
    let t_wire = tw0.elapsed().as_nanos() as u64;
    let scratch_b = core.scratch_len_bytes();
    let rep_b = core.rep_len_bytes(m);
    let te0 = Instant::now();
    if use_4lane {
        emit_fwd_4lane_online(
            &mut core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            f.mark,
            bits,
            &mut core.lane_bufs,
            out,
        );
    } else {
        emit_fwd(
            &core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            f.mark,
            bits,
            out,
        );
    }
    let t_emit = te0.elapsed().as_nanos() as u64;
    let _ = wide;
    (t_p1, t_ind, t_wire, t_emit, rep_b, scratch_b)
}

/// Build persistent `HybridOpenMap` for a block (used by V1 prebuilt & exactness).
#[allow(clippy::too_many_arguments)]
fn build_hybrid_for_block(
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    tau: u32,
    enforce_guard: bool,
    core: &mut OpenCore,
    trie_scratch: &mut TrieScratch,
    sc: &mut PrunedShortcuts,
    top3_ranks: &mut Vec<u32>,
    tmp_out: &mut Vec<u8>,
) -> Option<HybridOpenMap> {
    let disc = discover_top_3gram_bnb(records, n, p, enforce_guard, trie_scratch).ok()??;
    build_pruned_top3_trie(&disc, tau, trie_scratch, sc);
    let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
        records,
        n as u32,
        p,
        limit,
        Some((disc.l3, disc.r3)),
        top3_ranks,
        tmp_out,
    );
    let m = f.m as usize;
    let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, tmp_out);
    Some(HybridOpenMap::from_open_and_shortcuts(
        core, n, m, f.mark, bits, wide, top3_ranks, sc,
    ))
}

/// Paid online V3a: discover + pruned trie + Open(limit, keep top3) + patch + emit + optional unrle+crc.
#[allow(clippy::too_many_arguments)]
fn run_v3a_online_block(
    records: &[u16],
    n: usize,
    p: u32,
    limit: u32,
    tau: u32,
    enforce_guard: bool,
    use_4lane: bool,
    core: &mut OpenCore,
    trie_scratch: &mut TrieScratch,
    sc: &mut PrunedShortcuts,
    top3_ranks: &mut Vec<u32>,
    out: &mut Vec<u8>,
) -> (u64, u64, u64, u64, usize, usize, bool) {
    let td0 = Instant::now();
    let disc_opt =
        discover_top_3gram_bnb(records, n, p, enforce_guard, trie_scratch).expect("discover valid");
    let t_disc = td0.elapsed().as_nanos() as u64;

    let Some(disc) = disc_opt else {
        // Guard declined: fall back cleanly to OpenCore(limit) with zero Phase-2 trie work.
        let (tp1, tind, tw, te, rep_b, scr_b) =
            run_open_core_block(core, records, n, p, limit, None, top3_ranks, out, true);
        return (t_disc, tp1 + tind + tw, 0, te, rep_b, scr_b, true);
    };

    let tt0 = Instant::now();
    build_pruned_top3_trie(&disc, tau, trie_scratch, sc);
    let t_trie = tt0.elapsed().as_nanos() as u64;

    let to0 = Instant::now();
    let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
        records,
        n as u32,
        p,
        limit,
        Some((disc.l3, disc.r3)),
        top3_ranks,
        out,
    );
    let m = f.m as usize;
    let (bits, mut wide) = core.wire_forward_outq(m, &heads, &cursors, out);
    let mut sc_dict_b = 0usize;
    patch_shortcuts_into_tables(
        &mut core.edges[..m],
        &mut core.extra,
        &mut core.spelling,
        &mut core.inline16,
        &mut core.lens,
        m,
        bits,
        &mut wide,
        top3_ranks,
        sc,
        &mut sc_dict_b,
    );
    let t_open = to0.elapsed().as_nanos() as u64;

    let rep_b = core.rep_len_bytes(m);
    let scr_b = core
        .scratch_len_bytes()
        .max(sc.peak_scratch_bytes + sc.rep_bytes());

    let te0 = Instant::now();
    if use_4lane {
        emit_unified_4lane(
            &mut core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            top3_ranks,
            n,
            m,
            f.mark,
            bits,
            &mut core.lane_bufs,
            out,
        );
    } else {
        emit_unified_1lane(
            &core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            m,
            f.mark,
            bits,
            out,
        );
    }
    let t_emit = te0.elapsed().as_nanos() as u64;
    (t_disc, t_open, t_trie, t_emit, rep_b, scr_b, false)
}

fn cmd_exact(wiki_path: Option<&str>) {
    println!("=== Rule 0: Exhaustive, Synthetic, Guard, and Real-Corpus Exactness ===");
    let k = Kernels::detect();
    let mut core = OpenCore::default();
    let mut trie_scratch = TrieScratch::default();
    let mut sc = PrunedShortcuts::default();
    let mut top3_ranks = Vec::new();
    let mut twohop_scratch = TwoHopScratch::default();
    let mut out = Vec::new();
    let mut dec = Vec::new();

    // 1. Invalid contract rejection checks
    assert!(discover_top_3gram_bnb(&[], 0, 0, false, &mut trie_scratch).is_err());
    assert!(
        discover_top_3gram_bnb(&[(b'a' as u16) << 8 | 1], 1, 1, false, &mut trie_scratch).is_err()
    );
    assert!(
        discover_top_3gram_bnb(&[(b'a' as u16) << 8 | 2], 3, 0, false, &mut trie_scratch).is_err()
    );
    println!("invalid_rejections: 3/3 PASS");

    // 2. Exhaustive binary (n=1..=6) and ternary (n=1..=5) across every orig_ptr (includes multi-cycle & periodic!)
    let mut exh_cases = 0u64;
    let mut exh_checks = 0u64;
    for (alpha, max_n) in [(2u8, 6usize), (3u8, 5usize)] {
        for n in 1..=max_n {
            let total = (alpha as usize).pow(n as u32);
            let mut l = vec![0u8; n];
            for mask in 0..total {
                let mut x = mask;
                for slot in l.iter_mut() {
                    *slot = b'a' + (x % alpha as usize) as u8;
                    x /= alpha as usize;
                }
                let records = records_of(&l);
                for p in 0..n as u32 {
                    let expected = reference_walk_from_column(&l, p);
                    exh_cases += 1;

                    // Test V1/V3a for tau in {1, 2, 4} and limit in {0, 1, 2, 16}
                    for &limit in &[0u32, 1, 2, 16] {
                        for &tau in &[1u32, 2, 4] {
                            let h = build_hybrid_for_block(
                                &records,
                                n,
                                p,
                                limit,
                                tau,
                                false,
                                &mut core,
                                &mut trie_scratch,
                                &mut sc,
                                &mut top3_ranks,
                                &mut out,
                            )
                            .expect("exhaustive discovery");
                            h.emit_1lane(&mut out);
                            assert_eq!(
                                out, expected,
                                "V1 1lane mismatch n={n} p={p} limit={limit} tau={tau} l={l:?}"
                            );
                            exh_checks += 1;
                            if tau == 2 {
                                let mut assigned = vec![0u32; sc.spans.len()];
                                for &wc in &sc.word_code {
                                    if wc != u32::MAX {
                                        assigned[wc as usize] += 1;
                                    }
                                }
                                for &cnt in &assigned {
                                    assert!(cnt >= tau, "assigned reuse {cnt} < tau={tau}");
                                }
                            }
                        }
                    }

                    // Test V2 single-pass (limit = 0, 1, 3 with top3 kept)
                    let disc = discover_top_3gram_bnb(&records, n, p, false, &mut trie_scratch)
                        .unwrap()
                        .unwrap();
                    for &limit in &[0u32, 1, 3] {
                        run_open_core_block(
                            &mut core,
                            &records,
                            n,
                            p,
                            limit,
                            Some((disc.l3, disc.r3)),
                            &mut top3_ranks,
                            &mut out,
                            false,
                        );
                        assert_eq!(out, expected, "V2 mismatch n={n} p={p} limit={limit}");
                        exh_checks += 1;
                    }
                }
            }
        }
    }
    println!("exhaustive_binary_ternary: {exh_cases} cases, {exh_checks} checks, 0 failures PASS");

    // 3. Guard corpora (24/24 blocks across all arms)
    let mut guard_blocks_ok = 0usize;
    let mut guard_checks = 0usize;
    for kind in ["guard_runs", "guard_random", "guard_text"] {
        let blocks = make_guard_blocks(kind);
        for (bi, b) in blocks.iter().enumerate() {
            for &limit in &[16u32, 32] {
                for &tau in &[2u32, 4, 8] {
                    run_v3a_online_block(
                        &b.records,
                        b.n,
                        b.p,
                        limit,
                        tau,
                        true,
                        true,
                        &mut core,
                        &mut trie_scratch,
                        &mut sc,
                        &mut top3_ranks,
                        &mut out,
                    );
                    assert_eq!(out, b.walked, "{kind}[{bi}] V3a 4lane L={limit} tau={tau}");
                    guard_checks += 1;
                }
                // V3b 2-hop
                let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
                    &b.records,
                    b.n as u32,
                    b.p,
                    limit,
                    None,
                    &mut top3_ranks,
                    &mut out,
                );
                let m = f.m as usize;
                let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
                apply_open_short_2hop_and_emit(
                    &mut core,
                    b.n,
                    m,
                    f.mark,
                    bits,
                    wide,
                    16,
                    &mut twohop_scratch,
                    &mut out,
                );
                assert_eq!(out, b.walked, "{kind}[{bi}] V3b 2hop L={limit}");
                guard_checks += 1;
            }
            guard_blocks_ok += 1;
        }
    }
    println!("guards: {guard_blocks_ok}/24 blocks, {guard_checks} checks, 0 failures PASS");

    // 4. Canonical Wikidata 233 Open blocks (full end-to-end BWT + RLE1 + CRC32!)
    if let Some(path) = wiki_path {
        let blocks = load_bz2_blocks(path, true);
        let mut prod = OpenCells::default();
        let mut wiki_checks = 0usize;
        let mut u1_violations = 0usize;

        for (bi, b) in blocks.iter().enumerate() {
            // Verbatim production OpenCells
            let ok = prod.invert_runs(b.runs.as_ref().unwrap(), b.n, b.p, &mut out, k);
            assert!(ok, "prod OpenCells refused admitted block {bi}");
            assert_eq!(out, b.walked, "prod OpenCells mismatch blk {bi}");
            dec.clear();
            unrle(&out, &mut dec, k).expect("prod unrle");
            assert_eq!(crc32(&dec, k), b.expected_crc, "prod CRC mismatch blk {bi}");
            assert_eq!(dec.len(), b.expected_decoded_len);
            wiki_checks += 1;

            // V1 / V3a (L in {16, 32}, tau in {2, 4, 8}, both 1-lane & 4-lane)
            for &limit in &[16u32, 32] {
                for &tau in &[2u32, 4, 8] {
                    let mut h = build_hybrid_for_block(
                        &b.records,
                        b.n,
                        b.p,
                        limit,
                        tau,
                        true,
                        &mut core,
                        &mut trie_scratch,
                        &mut sc,
                        &mut top3_ranks,
                        &mut out,
                    )
                    .expect("wikidata admitted block passed discovery");
                    if bi < 20 {
                        let tel = h.orbit_telemetry();
                        if tel.u1_short_bytes != 0 {
                            u1_violations += 1;
                        }
                    }
                    h.emit_1lane(&mut out);
                    assert_eq!(out, b.walked, "V1 1lane blk {bi} L={limit} tau={tau}");
                    wiki_checks += 1;

                    h.emit_4lane(&mut core.lane_bufs, &mut out);
                    assert_eq!(out, b.walked, "V1 4lane blk {bi} L={limit} tau={tau}");
                    dec.clear();
                    unrle(&out, &mut dec, k).expect("V1 unrle");
                    assert_eq!(crc32(&dec, k), b.expected_crc, "V1 CRC blk {bi}");
                    wiki_checks += 1;

                    if limit == 16 && (tau == 2 || tau == 4) {
                        let mut hc = h.compact_active();
                        hc.emit_1lane(&mut out);
                        assert_eq!(out, b.walked, "V4a compact 1lane blk {bi} tau={tau}");
                        hc.emit_4lane(&mut core.lane_bufs, &mut out);
                        assert_eq!(out, b.walked, "V4a compact 4lane blk {bi} tau={tau}");
                        wiki_checks += 2;
                    }
                }
            }

            // Complete top_3gram tau=1 (1-lane c32)
            let disc = discover_top_3gram_bnb(&b.records, b.n, b.p, true, &mut trie_scratch)
                .unwrap()
                .unwrap();
            build_pruned_top3_trie(&disc, 1, &mut trie_scratch, &mut sc);
            let cmap = CompleteTop3Map::from_complete_shortcuts(&disc, &sc);
            cmap.emit_c32_1lane(&mut out);
            assert_eq!(out, b.walked, "complete_top3 blk {bi}");
            wiki_checks += 1;

            // V2 single-pass selective width-gated induction (limit = 0, 1, 3, 7 with top3; 16, 32 pure)
            for &(limit, keep_t3) in &[
                (0u32, true),
                (1, true),
                (3, true),
                (7, true),
                (16, false),
                (32, false),
            ] {
                let ek = if keep_t3 {
                    Some((disc.l3, disc.r3))
                } else {
                    None
                };
                run_open_core_block(
                    &mut core,
                    &b.records,
                    b.n,
                    b.p,
                    limit,
                    ek,
                    &mut top3_ranks,
                    &mut out,
                    true,
                );
                assert_eq!(out, b.walked, "V2 blk {bi} L={limit} t3={keep_t3}");
                wiki_checks += 1;
            }

            // V3b post-Open 2-hop inline contraction (L=16, L=32)
            for &limit in &[16u32, 32] {
                let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
                    &b.records,
                    b.n as u32,
                    b.p,
                    limit,
                    None,
                    &mut top3_ranks,
                    &mut out,
                );
                let m = f.m as usize;
                let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
                apply_open_short_2hop_and_emit(
                    &mut core,
                    b.n,
                    m,
                    f.mark,
                    bits,
                    wide,
                    16,
                    &mut twohop_scratch,
                    &mut out,
                );
                assert_eq!(out, b.walked, "V3b 2hop blk {bi} L={limit}");
                dec.clear();
                unrle(&out, &mut dec, k).expect("V3b unrle");
                assert_eq!(crc32(&dec, k), b.expected_crc, "V3b CRC blk {bi}");
                wiki_checks += 1;
            }
        }
        assert_eq!(u1_violations, 0, "U_1 violations detected!");
        println!(
            "wikidata_open: {}/{} blocks, {wiki_checks} checks, 0 mismatches, 0 U_1 violations PASS",
            blocks.len(),
            blocks.len()
        );
    }
    println!("RULE 0 OVERALL: PASS");
}

fn select_split<'a>(blocks: &'a [BlockData], split: &str) -> &'a [BlockData] {
    match split {
        "train" => &blocks[..TRAIN_SPLIT_BLOCKS.min(blocks.len())],
        "heldout" => &blocks[TRAIN_SPLIT_BLOCKS.min(blocks.len())..],
        "all" => blocks,
        _ => panic!("invalid split: {split}"),
    }
}

fn cmd_census(wiki_path: &str, split: &str) {
    let all = load_bz2_blocks(wiki_path, true);
    let blocks = select_split(&all, split);
    let total_n: u64 = blocks.iter().map(|b| b.n as u64).sum();
    println!(
        "# Census split={split} blocks={} total_bytes={total_n}",
        blocks.len()
    );

    let mut core = OpenCore::default();
    let mut trie_scratch = TrieScratch::default();
    let mut sc = PrunedShortcuts::default();
    let mut top3_ranks = Vec::new();
    let mut twohop_scratch = TwoHopScratch::default();
    let mut out = Vec::new();

    // Part A: V1 / V3a Open-fallback selective hybrid census
    println!(
        "arm\tlimit\ttau\tm_base\tshort_hits\tshort_cov_pct\topen_fb_steps\ttotal_visits\tmean_fb_B\ttrie_steps\tu1_short_B\trep_MB\tbase_MB\tsc_dict_MB\twide_blks"
    );

    // Control OpenCore L=16 and L=32 visits
    for &limit in &[16u32, 32] {
        let mut tot_m = 0u64;
        let mut tot_rep = 0u64;
        let mut wide_blks = 0u64;
        for b in blocks {
            let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
                &b.records,
                b.n as u32,
                b.p,
                limit,
                None,
                &mut top3_ranks,
                &mut out,
            );
            let m = f.m as usize;
            let (_bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
            tot_m += m as u64;
            tot_rep += core.rep_len_bytes(m) as u64;
            if wide {
                wide_blks += 1;
            }
        }
        println!(
            "ctrl_open_l{limit}\t{limit}\t0\t{tot_m}\t0\t0.00\t{tot_m}\t{tot_m}\t{:.2}\t0\t0\t{:.2}\t{:.2}\t0.00\t{wide_blks}",
            total_n as f64 / tot_m as f64,
            tot_rep as f64 / 1e6,
            tot_rep as f64 / 1e6,
        );
    }

    // Complete top_3gram tau=1
    {
        let mut tot_m = 0u64;
        let mut tot_trie = 0u64;
        let mut tot_rep = 0u64;
        for b in blocks {
            let disc = discover_top_3gram_bnb(&b.records, b.n, b.p, true, &mut trie_scratch)
                .unwrap()
                .unwrap();
            build_pruned_top3_trie(&disc, 1, &mut trie_scratch, &mut sc);
            let cmap = CompleteTop3Map::from_complete_shortcuts(&disc, &sc);
            tot_m += cmap.m as u64;
            tot_trie += sc.trie_steps;
            tot_rep += cmap.rep_bytes() as u64;
        }
        println!(
            "complete_top3_t1\t0\t1\t{tot_m}\t{tot_m}\t100.00\t0\t{tot_m}\t0.00\t{tot_trie}\t0\t{:.2}\t0.00\t{:.2}\t0",
            tot_rep as f64 / 1e6,
            tot_rep as f64 / 1e6,
        );
    }

    // V1 HybridOpenMap across limit in {16, 32} and tau in {2, 4, 8, 16}
    for &limit in &[16u32, 32] {
        for &tau in &[2u32, 4, 8, 16] {
            let mut sum = HybridTelemetry::default();
            let mut tot_trie = 0u64;
            let mut wide_blks = 0u64;
            for b in blocks {
                let h = build_hybrid_for_block(
                    &b.records,
                    b.n,
                    b.p,
                    limit,
                    tau,
                    true,
                    &mut core,
                    &mut trie_scratch,
                    &mut sc,
                    &mut top3_ranks,
                    &mut out,
                )
                .unwrap();
                let tel = h.orbit_telemetry();
                sum.m_base += tel.m_base;
                sum.short_hits += tel.short_hits;
                sum.short_bytes += tel.short_bytes;
                sum.open_fb_steps += tel.open_fb_steps;
                sum.open_fb_bytes += tel.open_fb_bytes;
                sum.total_visits += tel.total_visits;
                sum.u1_short_bytes += tel.u1_short_bytes;
                sum.rep_bytes += tel.rep_bytes;
                sum.open_base_bytes += tel.open_base_bytes;
                sum.shortcut_dict_bytes += tel.shortcut_dict_bytes;
                if tel.wide {
                    wide_blks += 1;
                }
                tot_trie += sc.trie_steps;
            }
            let cov = 100.0 * sum.short_bytes as f64 / total_n as f64;
            let mean_fb = if sum.open_fb_steps > 0 {
                sum.open_fb_bytes as f64 / sum.open_fb_steps as f64
            } else {
                0.0
            };
            println!(
                "v1_open{limit}_t{tau}\t{limit}\t{tau}\t{}\t{}\t{cov:.2}\t{}\t{}\t{mean_fb:.2}\t{tot_trie}\t{}\t{:.2}\t{:.2}\t{:.2}\t{wide_blks}",
                sum.m_base,
                sum.short_hits,
                sum.open_fb_steps,
                sum.total_visits,
                sum.u1_short_bytes,
                sum.rep_bytes as f64 / 1e6,
                sum.open_base_bytes as f64 / 1e6,
                sum.shortcut_dict_bytes as f64 / 1e6,
            );
        }
    }

    // Part B: V2 single-pass selective width-gated induction & V3b 2-hop contraction
    println!("\n# V2 Single-Pass Width-Gated Induction & V3b Short-2Hop Census");
    println!("arm\tlimit\tkeep_top3\tm_anchors\tthick_strips\tbands\tdict_words\trep_MB\twide_blks\tcontracted_2hop");
    for &(label, limit, keep_t3) in &[
        ("v2_l0_top3", 0u32, true),
        ("v2_l1_top3", 1, true),
        ("v2_l2_top3", 2, true),
        ("v2_l3_top3", 3, true),
        ("v2_l7_top3", 7, true),
        ("v2_l16_top3", 16, true),
        ("v2_l1_pure", 1, false),
        ("v2_l3_pure", 3, false),
        ("v2_l7_pure", 7, false),
        ("v2_l16_pure", 16, false),
        ("v2_l32_pure", 32, false),
    ] {
        let mut tot_m = 0u64;
        let mut tot_thick = 0u64;
        let mut tot_bands = 0u64;
        let mut tot_words = 0u64;
        let mut tot_rep = 0u64;
        let mut wide_blks = 0u64;
        for b in blocks {
            let ek = if keep_t3 {
                let disc = discover_top_3gram_bnb(&b.records, b.n, b.p, true, &mut trie_scratch)
                    .unwrap()
                    .unwrap();
                Some((disc.l3, disc.r3))
            } else {
                None
            };
            let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
                &b.records,
                b.n as u32,
                b.p,
                limit,
                ek,
                &mut top3_ranks,
                &mut out,
            );
            let m = f.m as usize;
            let (_bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
            tot_m += m as u64;
            tot_thick += f.thick.iter().map(|&x| u64::from(x)).sum::<u64>();
            tot_bands += core.bands.len() as u64;
            tot_words += core.lens.len() as u64;
            tot_rep += core.rep_len_bytes(m) as u64;
            if wide {
                wide_blks += 1;
            }
        }
        println!(
            "{label}\t{limit}\t{keep_t3}\t{tot_m}\t{tot_thick}\t{tot_bands}\t{tot_words}\t{:.2}\t{wide_blks}\t0",
            tot_rep as f64 / 1e6
        );
    }

    for &limit in &[16u32, 32] {
        let mut tot_m = 0u64;
        let mut tot_contracted = 0u64;
        let mut tot_new_words = 0u64;
        let mut tot_rep = 0u64;
        for b in blocks {
            let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
                &b.records,
                b.n as u32,
                b.p,
                limit,
                None,
                &mut top3_ranks,
                &mut out,
            );
            let m = f.m as usize;
            let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
            let (c2, nw) = apply_open_short_2hop_and_emit(
                &mut core,
                b.n,
                m,
                f.mark,
                bits,
                wide,
                16,
                &mut twohop_scratch,
                &mut out,
            );
            tot_m += m as u64;
            tot_contracted += c2;
            tot_new_words += nw;
            tot_rep += core.rep_len_bytes(m) as u64;
        }
        println!(
            "v3b_open{limit}_2hop\t{limit}\tfalse\t{tot_m}\t0\t0\t{tot_new_words}\t{:.2}\t0\t{tot_contracted}",
            tot_rep as f64 / 1e6
        );
    }
}

#[allow(dead_code)]
struct PrebuiltOpenBlock {
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
}

fn cmd_bench_q1(
    wiki_path: &str,
    split: &str,
    repeats: usize,
    raw_tsv: Option<&str>,
    cache_filter: &str,
) {
    let all = load_bz2_blocks(wiki_path, true);
    let blocks = select_split(&all, split);
    let mut core = OpenCore::default();
    let mut trie_scratch = TrieScratch::default();
    let mut sc = PrunedShortcuts::default();
    let mut top3_ranks = Vec::new();
    let mut tmp_out = Vec::new();

    // Prebuild all Q1 representations before timing!
    let mut open16_blks = Vec::with_capacity(blocks.len());
    let mut complete_blks = Vec::with_capacity(blocks.len());
    let mut v1_16_t2 = Vec::with_capacity(blocks.len());
    let mut v1_16_t4 = Vec::with_capacity(blocks.len());
    let mut v1_16_t8 = Vec::with_capacity(blocks.len());
    let mut v1_32_t2 = Vec::with_capacity(blocks.len());
    let mut v4_cmp_t2 = Vec::with_capacity(blocks.len());
    let mut v4_cmp_t4 = Vec::with_capacity(blocks.len());

    for b in blocks {
        let (_t1, _t2, f, heads, cursors) = core.run_a6a_a6b_outq_with_keep_range(
            &b.records,
            b.n as u32,
            b.p,
            16,
            None,
            &mut top3_ranks,
            &mut tmp_out,
        );
        let m = f.m as usize;
        let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &tmp_out);
        open16_blks.push(PrebuiltOpenBlock {
            n: b.n,
            m,
            mark: f.mark,
            bits,
            edges: core.edges[..m].to_vec(),
            extra: if wide {
                core.extra[..m].to_vec()
            } else {
                Vec::new()
            },
            spelling: core.spelling.clone(),
            inline16: core.inline16.clone(),
            lens: core.lens.clone(),
        });

        let disc = discover_top_3gram_bnb(&b.records, b.n, b.p, true, &mut trie_scratch)
            .unwrap()
            .unwrap();
        build_pruned_top3_trie(&disc, 1, &mut trie_scratch, &mut sc);
        complete_blks.push(CompleteTop3Map::from_complete_shortcuts(&disc, &sc));

        for (limit, tau, vec_out) in [
            (16u32, 2u32, &mut v1_16_t2),
            (16, 4, &mut v1_16_t4),
            (16, 8, &mut v1_16_t8),
            (32, 2, &mut v1_32_t2),
        ] {
            let h = build_hybrid_for_block(
                &b.records,
                b.n,
                b.p,
                limit,
                tau,
                true,
                &mut core,
                &mut trie_scratch,
                &mut sc,
                &mut top3_ranks,
                &mut tmp_out,
            )
            .unwrap();
            vec_out.push(h);
        }
        v4_cmp_t2.push(v1_16_t2.last().unwrap().compact_active());
        v4_cmp_t4.push(v1_16_t4.last().unwrap().compact_active());
    }

    let arms: &[&str] = &[
        "ctrl_open16_4lane",
        "complete_top3_c32_1lane",
        "v1_open16_t2_1lane",
        "v1_open16_t2_4lane",
        "v4_compact_t2_1lane",
        "v4_compact_t2_4lane",
        "v1_open16_t4_4lane",
        "v4_compact_t4_4lane",
        "v1_open16_t8_4lane",
        "v1_open32_t2_4lane",
    ];

    let mut tsv = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw tsv");
        writeln!(f, "cache\trepeat\tarm\tcpu_ms\twall_ms\tchecksum\trep_MB").unwrap();
        f
    });

    let mut flush_buf = vec![0u8; FLUSH_BYTES];
    let mut lane_bufs: [Vec<u8>; 4] = Default::default();
    let mut out = Vec::with_capacity(900_032);

    let q1_caches: &[&str] = match cache_filter {
        "warm" => &["WARM"],
        "cold" => &["COLD64M"],
        _ => &["WARM", "COLD64M"],
    };
    for &cache in q1_caches {
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];

        for r in 0..repeats {
            for step in 0..arms.len() {
                let ai = (step + r) % arms.len();
                let arm = arms[ai];
                if cache == "COLD64M" {
                    flush_l3(&mut flush_buf);
                }

                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let mut cksum = 0u64;
                let mut rep_b = 0usize;

                match arm {
                    "ctrl_open16_4lane" => {
                        for blk in open16_blks.iter_mut() {
                            rep_b += blk.edges.len() * 4
                                + blk.extra.len() * 4
                                + blk.spelling.len()
                                + blk.inline16.len() * INLINE
                                + blk.lens.len();
                            emit_fwd_4lane_online(
                                &mut blk.edges,
                                &blk.extra,
                                &blk.spelling,
                                &blk.inline16,
                                &blk.lens,
                                blk.n,
                                blk.mark,
                                blk.bits,
                                &mut lane_bufs,
                                &mut out,
                            );
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "complete_top3_c32_1lane" => {
                        for blk in &complete_blks {
                            rep_b += blk.rep_bytes();
                            blk.emit_c32_1lane(&mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v1_open16_t2_1lane" => {
                        for blk in &v1_16_t2 {
                            rep_b += blk.rep_bytes();
                            blk.emit_1lane(&mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v1_open16_t2_4lane" => {
                        for blk in v1_16_t2.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v4_compact_t2_1lane" => {
                        for blk in &v4_cmp_t2 {
                            rep_b += blk.rep_bytes();
                            blk.emit_1lane(&mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v4_compact_t2_4lane" => {
                        for blk in v4_cmp_t2.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v1_open16_t4_4lane" => {
                        for blk in v1_16_t4.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v4_compact_t4_4lane" => {
                        for blk in v4_cmp_t4.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v1_open16_t8_4lane" => {
                        for blk in v1_16_t8.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    "v1_open32_t2_4lane" => {
                        for blk in v1_32_t2.iter_mut() {
                            rep_b += blk.rep_bytes();
                            blk.emit_4lane(&mut lane_bufs, &mut out);
                            cksum ^= out.len() as u64
                                ^ u64::from(out[0])
                                ^ u64::from(out[out.len() - 1]);
                        }
                    }
                    _ => unreachable!(),
                }

                let wall_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let cpu_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                black_box(cksum);
                cpu_samples[ai].push(cpu_ms);
                wall_samples[ai].push(wall_ms);
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{cache}\t{r}\t{arm}\t{cpu_ms:.3}\t{wall_ms:.3}\t{cksum}\t{:.2}",
                        rep_b as f64 / 1e6
                    )
                    .unwrap();
                }
            }
        }

        // Print summary
        let ctrl_med = median(&cpu_samples[0]);
        let ctrl_spread = spread(&cpu_samples[0]);
        println!(
            "\n=== Q1 Prebuilt Summary ({split}, {cache}, n={repeats}, ctrl_spread={ctrl_spread:.4} {}) ===",
            if ctrl_spread <= 1.25 { "VALID" } else { "VOID" }
        );
        println!(
            "arm\tcpu_med_ms\tcpu_min\tcpu_max\tspread\tratio_vs_open16\tzero_overlap\twall_med_ms"
        );
        let ctrl_min = min_v(&cpu_samples[0]);
        let ctrl_max = max_v(&cpu_samples[0]);
        for (ai, arm) in arms.iter().enumerate() {
            let med = median(&cpu_samples[ai]);
            let mn = min_v(&cpu_samples[ai]);
            let mx = max_v(&cpu_samples[ai]);
            let sp = spread(&cpu_samples[ai]);
            let wmed = median(&wall_samples[ai]);
            let zo = mx < ctrl_min || mn > ctrl_max;
            println!(
                "{arm}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{sp:.4}\t{:.4}x\t{zo}\t{wmed:.2}",
                med / ctrl_med
            );
        }
    }
}

fn cmd_bench_paid(
    wiki_path: &str,
    split: &str,
    repeats: usize,
    raw_tsv: Option<&str>,
    cache_filter: &str,
) {
    let all = load_bz2_blocks(wiki_path, true);
    let blocks = select_split(&all, split);
    run_paid_suite(
        blocks,
        &format!("wikidata_{split}"),
        repeats,
        raw_tsv,
        true,
        cache_filter,
    );
}

fn cmd_guards(repeats: usize, raw_tsv: Option<&str>) {
    for kind in ["guard_runs", "guard_random", "guard_text"] {
        let blocks = make_guard_blocks(kind);
        let path_owned = raw_tsv.map(|p| format!("{p}.{kind}.tsv"));
        run_paid_suite(&blocks, kind, repeats, path_owned.as_deref(), false, "warm");
    }
}

fn run_paid_suite(
    blocks: &[BlockData],
    label: &str,
    repeats: usize,
    raw_tsv: Option<&str>,
    has_prod_runs: bool,
    cache_filter: &str,
) {
    let k = Kernels::detect();
    let mut arms: Vec<&str> = Vec::new();
    if has_prod_runs {
        arms.push("ctrl_open_prod");
    }
    arms.extend_from_slice(&[
        "ctrl_open_core_l16",
        "ctrl_open_core_l32",
        "v2_sel_l0_top3",
        "v2_sel_l1_top3",
        "v2_sel_l3_top3",
        "v2_sel_l7_top3",
        "v3a_open16_t4_4lane",
        "v3a_open32_t4_4lane",
        "v3a_open32_t8_4lane",
        "v3b_open16_2hop",
        "v3b_open32_2hop",
    ]);

    let mut tsv = raw_tsv.map(|p| {
        let mut f = File::create(p).expect("create raw tsv");
        writeln!(
            f,
            "corpus\tcache\trepeat\tarm\tcpu_ms\twall_ms\tdisc_ms\tc_ms\taux_ms\temit_ms\trle_crc_ms\tpeak_blk_kib\tvm_hwm_kib\tdeclined"
        )
        .unwrap();
        f
    });

    let mut flush_buf = vec![0u8; FLUSH_BYTES];
    let mut prod = OpenCells::default();
    let mut core = OpenCore::default();
    let mut trie_scratch = TrieScratch::default();
    let mut sc = PrunedShortcuts::default();
    let mut top3_ranks = Vec::new();
    let mut twohop_scratch = TwoHopScratch::default();
    let mut rle_out = Vec::with_capacity(900_032);
    let mut dec_out = Vec::with_capacity(1_048_576);

    let caches: &[&str] = if has_prod_runs {
        match cache_filter {
            "warm" => &["WARM"],
            "cold" => &["COLD64M"],
            _ => &["WARM", "COLD64M"],
        }
    } else {
        &["WARM"]
    };

    for &cache in caches {
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(repeats); arms.len()];
        let mut last_breakdown = vec![(0.0f64, 0.0, 0.0, 0.0, 0.0, 0usize, 0usize); arms.len()];

        for r in 0..repeats {
            for step in 0..arms.len() {
                let ai = (step + r) % arms.len();
                let arm = arms[ai];
                if cache == "COLD64M" {
                    flush_l3(&mut flush_buf);
                }

                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let mut sum_disc = 0u64;
                let mut sum_c = 0u64;
                let mut sum_aux = 0u64;
                let mut sum_emit = 0u64;
                let mut sum_rle_crc = 0u64;
                let mut peak_blk_b = 0usize;
                let mut declined_cnt = 0usize;
                let mut crc_xor = 0u32;

                for b in blocks {
                    match arm {
                        "ctrl_open_prod" => {
                            let tc0 = Instant::now();
                            let ok = prod.invert_runs(
                                b.runs.as_ref().unwrap(),
                                b.n,
                                b.p,
                                &mut rle_out,
                                k,
                            );
                            assert!(ok);
                            sum_c += tc0.elapsed().as_nanos() as u64;
                        }
                        "ctrl_open_core_l16" | "ctrl_open_core_l32" => {
                            let limit = if arm.ends_with("32") { 32 } else { 16 };
                            let (tp1, tind, tw, te, rep_b, scr_b) = run_open_core_block(
                                &mut core,
                                &b.records,
                                b.n,
                                b.p,
                                limit,
                                None,
                                &mut top3_ranks,
                                &mut rle_out,
                                true,
                            );
                            sum_c += tp1 + tind + tw;
                            sum_emit += te;
                            peak_blk_b = peak_blk_b.max(rep_b + scr_b);
                        }
                        "v2_sel_l0_top3" | "v2_sel_l1_top3" | "v2_sel_l3_top3"
                        | "v2_sel_l7_top3" => {
                            let limit = match arm {
                                "v2_sel_l0_top3" => 0,
                                "v2_sel_l1_top3" => 1,
                                "v2_sel_l3_top3" => 3,
                                _ => 7,
                            };
                            let td0 = Instant::now();
                            let disc_opt = discover_top_3gram_bnb(
                                &b.records,
                                b.n,
                                b.p,
                                true,
                                &mut trie_scratch,
                            )
                            .unwrap();
                            sum_disc += td0.elapsed().as_nanos() as u64;
                            let (use_lim, ek) = if let Some(d) = disc_opt {
                                (limit, Some((d.l3, d.r3)))
                            } else {
                                declined_cnt += 1;
                                (16, None)
                            };
                            let (tp1, tind, tw, te, rep_b, scr_b) = run_open_core_block(
                                &mut core,
                                &b.records,
                                b.n,
                                b.p,
                                use_lim,
                                ek,
                                &mut top3_ranks,
                                &mut rle_out,
                                true,
                            );
                            sum_c += tp1 + tind + tw;
                            sum_emit += te;
                            peak_blk_b =
                                peak_blk_b.max(rep_b + scr_b + trie_scratch.scratch_len_bytes());
                        }
                        "v3a_open16_t4_4lane" | "v3a_open32_t4_4lane" | "v3a_open32_t8_4lane" => {
                            let (limit, tau) = match arm {
                                "v3a_open16_t4_4lane" => (16, 4),
                                "v3a_open32_t4_4lane" => (32, 4),
                                _ => (32, 8),
                            };
                            let (td, to, tt, te, rep_b, scr_b, dec_flag) = run_v3a_online_block(
                                &b.records,
                                b.n,
                                b.p,
                                limit,
                                tau,
                                true,
                                true,
                                &mut core,
                                &mut trie_scratch,
                                &mut sc,
                                &mut top3_ranks,
                                &mut rle_out,
                            );
                            sum_disc += td;
                            sum_c += to;
                            sum_aux += tt;
                            sum_emit += te;
                            peak_blk_b = peak_blk_b.max(rep_b + scr_b);
                            if dec_flag {
                                declined_cnt += 1;
                            }
                        }
                        "v3b_open16_2hop" | "v3b_open32_2hop" => {
                            let limit = if arm.contains("32") { 32 } else { 16 };
                            let (tp1, tind, f, heads, cursors) = core
                                .run_a6a_a6b_outq_with_keep_range(
                                    &b.records,
                                    b.n as u32,
                                    b.p,
                                    limit,
                                    None,
                                    &mut top3_ranks,
                                    &mut rle_out,
                                );
                            let m = f.m as usize;
                            let tw0 = Instant::now();
                            let (bits, wide) =
                                core.wire_forward_outq(m, &heads, &cursors, &rle_out);
                            let tw = tw0.elapsed().as_nanos() as u64;
                            sum_c += tp1 + tind + tw;
                            let te0 = Instant::now();
                            apply_open_short_2hop_and_emit(
                                &mut core,
                                b.n,
                                m,
                                f.mark,
                                bits,
                                wide,
                                16,
                                &mut twohop_scratch,
                                &mut rle_out,
                            );
                            sum_emit += te0.elapsed().as_nanos() as u64;
                            peak_blk_b = peak_blk_b.max(
                                core.rep_len_bytes(m)
                                    + core.scratch_len_bytes()
                                    + twohop_scratch.scratch_bytes(),
                            );
                        }
                        _ => unreachable!(),
                    }

                    // Full paid consumer: verbatim RLE1 + CRC32 verification on every block!
                    let tr0 = Instant::now();
                    dec_out.clear();
                    if has_prod_runs {
                        unrle(&rle_out, &mut dec_out, k).expect("unrle");
                        let c = crc32(&dec_out, k);
                        assert_eq!(c, b.expected_crc, "paid CRC mismatch in {arm}");
                        crc_xor ^= c;
                    } else {
                        let _ = unrle(&rle_out, &mut dec_out, k);
                        let c = crc32(&dec_out, k);
                        crc_xor ^= c;
                    }
                    sum_rle_crc += tr0.elapsed().as_nanos() as u64;
                }

                let wall_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let cpu_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                let vm_hwm = read_vm_hwm_kib();
                black_box(crc_xor);
                cpu_samples[ai].push(cpu_ms);
                wall_samples[ai].push(wall_ms);
                last_breakdown[ai] = (
                    sum_disc as f64 / 1e6,
                    sum_c as f64 / 1e6,
                    sum_aux as f64 / 1e6,
                    sum_emit as f64 / 1e6,
                    sum_rle_crc as f64 / 1e6,
                    peak_blk_b / 1024,
                    declined_cnt,
                );

                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{label}\t{cache}\t{r}\t{arm}\t{cpu_ms:.3}\t{wall_ms:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{vm_hwm}\t{declined_cnt}",
                        sum_disc as f64 / 1e6,
                        sum_c as f64 / 1e6,
                        sum_aux as f64 / 1e6,
                        sum_emit as f64 / 1e6,
                        sum_rle_crc as f64 / 1e6,
                        peak_blk_b / 1024,
                    )
                    .unwrap();
                }
            }
        }

        let ctrl_med = median(&cpu_samples[0]);
        let ctrl_min = min_v(&cpu_samples[0]);
        let ctrl_max = max_v(&cpu_samples[0]);
        let ctrl_spread = spread(&cpu_samples[0]);
        println!(
            "\n=== Paid End-to-End Summary ({label}, {cache}, n={repeats}, ctrl_spread={ctrl_spread:.4} {}) ===",
            if ctrl_spread <= 1.25 { "VALID" } else { "VOID" }
        );
        println!("arm\tcpu_med_ms\tcpu_min\tcpu_max\tspread\tratio_vs_ctrl\tzo\twall_med\tdisc\tc_open\taux\temit\trle_crc\tpeak_KiB\tdecl");
        for (ai, arm) in arms.iter().enumerate() {
            let med = median(&cpu_samples[ai]);
            let mn = min_v(&cpu_samples[ai]);
            let mx = max_v(&cpu_samples[ai]);
            let sp = spread(&cpu_samples[ai]);
            let wmed = median(&wall_samples[ai]);
            let zo = mx < ctrl_min || mn > ctrl_max;
            let (d, c, a, e, rc, pk, decl) = last_breakdown[ai];
            println!(
                "{arm}\t{med:.2}\t{mn:.2}\t{mx:.2}\t{sp:.4}\t{:.4}x\t{zo}\t{wmed:.2}\t{d:.1}\t{c:.1}\t{a:.1}\t{e:.1}\t{rc:.1}\t{pk}\t{decl}",
                med / ctrl_med
            );
        }
    }
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[s.len() / 2]
}

fn min_v(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max_v(v: &[f64]) -> f64 {
    v.iter().copied().fold(0.0, f64::max)
}

fn spread(v: &[f64]) -> f64 {
    let mn = min_v(v);
    let mx = max_v(v);
    if mn > 0.0 {
        mx / mn
    } else {
        f64::INFINITY
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: open-runskip-selective-hybrid <exact|census|bench-q1|bench-paid|guards> ..."
        );
        std::process::exit(2);
    }
    let mut split = "train".to_string();
    let mut cache_filter = "both".to_string();
    let mut repeats = 7usize;
    let mut raw_tsv: Option<String> = None;
    let mut i = 2;
    let mut positional = Vec::new();
    while i < args.len() {
        match args[i].as_str() {
            "--split" => {
                i += 1;
                split = args[i].clone();
            }
            "--cache" => {
                i += 1;
                cache_filter = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            "--raw-tsv" => {
                i += 1;
                raw_tsv = Some(args[i].clone());
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    match args[1].as_str() {
        "exact" => cmd_exact(positional.first().map(|s| s.as_str())),
        "census" => cmd_census(&positional[0], &split),
        "bench-q1" => cmd_bench_q1(
            &positional[0],
            &split,
            repeats,
            raw_tsv.as_deref(),
            &cache_filter,
        ),
        "bench-paid" => cmd_bench_paid(
            &positional[0],
            &split,
            repeats,
            raw_tsv.as_deref(),
            &cache_filter,
        ),
        "guards" => cmd_guards(repeats, raw_tsv.as_deref()),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
