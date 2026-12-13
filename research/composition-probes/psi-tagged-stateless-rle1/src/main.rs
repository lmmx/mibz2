#![forbid(unsafe_code)]

#[path = "../../island-loans-i9/lap.rs"]
#[allow(dead_code)]
mod lap;
#[path = "../../island-loans-i9/tape.rs"]
#[allow(dead_code)]
mod tape;
#[path = "../../island-loans-i9/cursor.rs"]
#[allow(dead_code)]
mod cursor;

use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    bwt::{InverseBwt, OpenCells, Plain, Segmented},
    crc, mtf, rle, runs, ErrorKind, Kernels,
};
use psi_tagged_stateless_rle1::{
    acquire_counts_psi, build_psi_safe, fallback_decode_block, fold_slice, fold_slices_ordered,
    gather_slices, walk_psi_plain_safe, walk_psi_tagged_direct, AcquireOutcome, AcquireScratch,
    WalkScratch, WalkTaggedOutcome,
};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Exact nanosecond thread CPU and process RSS readers (safe Linux /proc)
// ---------------------------------------------------------------------------

fn thread_cpu_ns() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(tok) = s.split_whitespace().next() {
            if let Ok(ns) = tok.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

fn peak_rss_kib() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(kb) = tok.parse::<u64>() {
                        return kb;
                    }
                }
            }
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Synthetic BWT constructor for exhaustive small-word & adversarial tests
// ---------------------------------------------------------------------------

fn bwt_encode(text: &[u8]) -> (Vec<u8>, [u32; 256], u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = text[(a + k) % n];
            let cb = text[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut ll = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    let mut primary = 0u32;
    for (row, &start) in rots.iter().enumerate() {
        if start == 0 {
            primary = row as u32;
        }
        let b = text[(start + n - 1) % n];
        ll.push(b);
        counts[b as usize] += 1;
    }
    (ll, counts, primary)
}

fn verify_one_word(
    text: &[u8],
    k: Kernels,
    tt: &mut Vec<u32>,
    first: &mut [u32; 257],
    acq: &mut AcquireScratch,
    ws: &mut WalkScratch,
    pre: &mut Vec<u8>,
    post: &mut Vec<u8>,
    ref_post: &mut Vec<u8>,
) -> (bool, bool, bool) {
    // Reference RLE1 parse directly on `text`.
    ref_post.clear();
    let ref_res = rle::unrle_scalar(text, ref_post, 0);

    let (ll, counts, primary) = bwt_encode(text);
    assert!(build_psi_safe(&ll, &counts, tt, first));

    let outcome = acquire_counts_psi(tt, first, primary, acq);
    match outcome {
        AcquireOutcome::RunUnfinished => {
            assert_eq!(
                ref_res,
                Err(ErrorKind::RunUnfinished),
                "false RunUnfinished on {text:?}"
            );
            (false, true, false)
        }
        AcquireOutcome::Fallback => {
            // Periodic/multi-cycle word: fallback must still match exact output or error!
            let fb = fallback_decode_block(&ll, &counts, primary, k, pre, post);
            match (&ref_res, fb) {
                (Ok(()), Ok(got_crc)) => {
                    assert_eq!(post, ref_post, "fallback bytes mismatch on {text:?}");
                    assert_eq!(got_crc, crc::crc32(ref_post, k));
                }
                (Err(e1), Err(e2)) => assert_eq!(*e1, e2),
                other => panic!("fallback mismatch on {text:?}: {other:?}"),
            }
            (false, ref_res.is_err(), true)
        }
        AcquireOutcome::Ok(stats) => {
            assert_eq!(
                ref_res,
                Ok(()),
                "missed RunUnfinished on {text:?} (stats={stats:?})"
            );
            assert_eq!(
                stats.n_post,
                ref_post.len(),
                "n_post mismatch on {text:?}"
            );
            let want_crc = crc::crc32(ref_post, k);
            let want_fold = fold_slice(ref_post);

            // Check both FUSED_CRC=true and FUSED_CRC=false paths.
            match walk_psi_tagged_direct::<true>(tt, primary, &acq.count_rows, stats.n_post, k, ws)
            {
                WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                    assert_eq!(n_post, ref_post.len());
                    assert_eq!(got_crc, want_crc, "fused CRC mismatch on {text:?}");
                    assert_eq!(fold_slices_ordered(ws), want_fold, "slice fold mismatch on {text:?}");
                    gather_slices(ws, post);
                    assert_eq!(post, ref_post, "gathered bytes mismatch on {text:?}");
                }
                WalkTaggedOutcome::Fallback => {
                    let fb = fallback_decode_block(&ll, &counts, primary, k, pre, post);
                    assert_eq!(fb, Ok(want_crc));
                    assert_eq!(post, ref_post);
                    return (false, false, true);
                }
            }
            (true, false, false)
        }
    }
}

fn run_small_and_adversarial_tests(k: Kernels) {
    let mut tt = Vec::new();
    let mut first = [0u32; 257];
    let mut acq = AcquireScratch::default();
    let mut ws = WalkScratch::default();
    let mut pre = Vec::new();
    let mut post = Vec::new();
    let mut ref_post = Vec::new();

    let mut total = 0usize;
    let mut direct = 0usize;
    let mut unfinished = 0usize;
    let mut fallbacks = 0usize;

    // 1. Exhaustive small words: binary 1..=13, ternary 1..=8, quaternary {0,1,4,255} 1..=6.
    let specs: &[(&[u8], usize)] = &[
        (&[0u8, 1], 13),
        (&[0u8, 1, 2], 8),
        (&[0u8, 1, 4, 255], 6),
    ];
    let mut word = Vec::new();
    for &(alpha, max_len) in specs {
        for len in 1..=max_len {
            let mut count = 1usize;
            for _ in 0..len {
                count *= alpha.len();
            }
            for mut code in 0..count {
                word.clear();
                for _ in 0..len {
                    word.push(alpha[code % alpha.len()]);
                    code /= alpha.len();
                }
                let (d, u, f) = verify_one_word(
                    &word, k, &mut tt, &mut first, &mut acq, &mut ws, &mut pre, &mut post, &mut ref_post,
                );
                total += 1;
                direct += usize::from(d);
                unfinished += usize::from(u);
                fallbacks += usize::from(f);
            }
        }
    }
    println!(
        "PASS exhaustive small words: total={total} direct={direct} run_unfinished={unfinished} fallback_periodic={fallbacks}"
    );

    // 2. Adversarial & periodic torture suite (including > MIN_SEGMENTED = 4096 blocks!).
    let mut adv_cases: Vec<Vec<u8>> = vec![
        b"aaaa".to_vec(),
        b"aaaa\x00".to_vec(),
        b"aaaa\xff".to_vec(),
        b"aaaaa".to_vec(),
        b"aaaaaaaaa".to_vec(),
        b"aaaabbbb\x00".to_vec(),
        b"aaaabbbb\x05".to_vec(),
        b"aaaabbbb".to_vec(),
        b"abababab".to_vec(),
    ];
    for len in [1usize, 2, 3, 4, 5, 8, 9, 10, 16, 64, 512, 4096, 5000] {
        adv_cases.push(vec![b'a'; len]);
    }
    // Large valid and malformed blocks crossing MIN_SEGMENTED = 4096 with dense overlapping RLE1!
    let mut rng: u64 = 0x2026_1212_cafe_babe;
    let next_u64 = |s: &mut u64| -> u64 {
        *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *s
    };
    for case_id in 0..200 {
        let len = if case_id < 160 {
            100 + (next_u64(&mut rng) as usize % 2000)
        } else {
            4200 + (next_u64(&mut rng) as usize % 12000)
        };
        let mut buf = Vec::with_capacity(len + 10);
        while buf.len() < len {
            let r = (next_u64(&mut rng) >> 32) as usize % 100;
            if r < 18 {
                let c = (next_u64(&mut rng) >> 40) as u8 % 8;
                let cnt = ((next_u64(&mut rng) >> 48) as u8) % 25;
                buf.extend_from_slice(&[c, c, c, c, cnt]);
            } else if r < 24 {
                // Overlapping aaaaa or aaaabbbb
                let c = (next_u64(&mut rng) >> 40) as u8 % 4;
                buf.extend_from_slice(&[c, c, c, c, c]);
            } else {
                buf.push((next_u64(&mut rng) >> 40) as u8 % 32);
            }
        }
        // Make half valid and some intentionally RunUnfinished at EOF.
        if case_id % 7 == 0 {
            buf.extend_from_slice(b"zzzz");
        } else {
            buf.push(0xFE);
        }
        adv_cases.push(buf);
    }

    let mut adv_direct = 0usize;
    let mut adv_unfin = 0usize;
    let mut adv_fb = 0usize;
    for w in &adv_cases {
        // Use fast suffix-array-free BWT only for <= 20000; for > 6000 use suffix-sort via O(n log n) or keep <= 16000.
        // Note: `bwt_encode` is O(n^2) worst-case on monochromatic, so handle monochromatic directly!
        let (ll, counts, primary) = if w.iter().all(|&b| b == w[0]) {
            let mut c = [0u32; 256];
            c[w[0] as usize] = w.len() as u32;
            (w.clone(), c, 0u32)
        } else {
            bwt_encode(w)
        };
        ref_post.clear();
        let ref_res = rle::unrle_scalar(w, &mut ref_post, 0);
        assert!(build_psi_safe(&ll, &counts, &mut tt, &mut first));
        match acquire_counts_psi(&tt, &first, primary, &mut acq) {
            AcquireOutcome::RunUnfinished => {
                assert_eq!(ref_res, Err(ErrorKind::RunUnfinished));
                adv_unfin += 1;
            }
            AcquireOutcome::Fallback => {
                let fb = fallback_decode_block(&ll, &counts, primary, k, &mut pre, &mut post);
                match (&ref_res, fb) {
                    (Ok(()), Ok(c)) => {
                        assert_eq!(post, ref_post);
                        assert_eq!(c, crc::crc32(&ref_post, k));
                    }
                    (Err(e1), Err(e2)) => assert_eq!(*e1, e2),
                    other => panic!("adv fallback mismatch: {other:?}"),
                }
                adv_fb += 1;
            }
            AcquireOutcome::Ok(stats) => {
                assert_eq!(ref_res, Ok(()));
                assert_eq!(stats.n_post, ref_post.len());
                let want_crc = crc::crc32(&ref_post, k);
                let want_fold = fold_slice(&ref_post);
                match walk_psi_tagged_direct::<true>(
                    &mut tt,
                    primary,
                    &acq.count_rows,
                    stats.n_post,
                    k,
                    &mut ws,
                ) {
                    WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                        assert_eq!(n_post, ref_post.len());
                        assert_eq!(got_crc, want_crc);
                        assert_eq!(fold_slices_ordered(&ws), want_fold);
                        gather_slices(&ws, &mut post);
                        assert_eq!(post, ref_post);
                        adv_direct += 1;
                    }
                    WalkTaggedOutcome::Fallback => {
                        let fb = fallback_decode_block(&ll, &counts, primary, k, &mut pre, &mut post);
                        assert_eq!(fb, Ok(want_crc));
                        assert_eq!(post, ref_post);
                        adv_fb += 1;
                    }
                }
            }
        }
    }
    println!(
        "PASS adversarial & segmented torture: total={} direct={adv_direct} run_unfinished={adv_unfin} fallback={adv_fb}",
        adv_cases.len()
    );
}

// ---------------------------------------------------------------------------
// Parsed stream blocks (MTF column + Runs + orig_ptr + block CRC)
// ---------------------------------------------------------------------------

struct BlockInput {
    /// Pre-computed column + counts (used for pure post-MTF dissection & fair comparison)
    ll: Vec<u8>,
    counts: [u32; 256],
    /// Whether `OpenCells` admits this block via `runs::takes_runs`
    takes_runs: bool,
    runs_buf: runs::Runs,
    n_pre: usize,
    orig_ptr: u32,
    expected_crc: u32,
}

#[allow(dead_code)]
struct StreamMeta {
    end_crc: u32,
    block_count: usize,
}

fn load_corpus(data: &[u8], k: Kernels) -> (Vec<BlockInput>, Vec<StreamMeta>, u64) {
    let t0 = Instant::now();
    let mut blocks = Vec::new();
    let mut streams = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms_buf = Vec::new();
        let mut count_in_stream = 0usize;
        loop {
            match read_item(&mut br, level, syms_buf).unwrap() {
                Item::Block(b) => {
                    let mut ll = Vec::new();
                    let mut counts = [0u32; 256];
                    mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
                    let mut runs_buf = runs::Runs::default();
                    let takes_runs = runs::takes_runs(&b);
                    if takes_runs {
                        let rn = runs::front(&b, &mut runs_buf, k).unwrap();
                        assert_eq!(rn, ll.len());
                    }
                    let n_pre = ll.len();
                    let orig_ptr = b.orig_ptr;
                    let expected_crc = b.crc;
                    blocks.push(BlockInput {
                        ll,
                        counts,
                        takes_runs,
                        runs_buf,
                        n_pre,
                        orig_ptr,
                        expected_crc,
                    });
                    syms_buf = b.syms;
                    syms_buf.clear();
                    count_in_stream += 1;
                }
                Item::End(end_crc) => {
                    streams.push(StreamMeta {
                        end_crc,
                        block_count: count_in_stream,
                    });
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    let scan_mtf_ns = t0.elapsed().as_nanos() as u64;
    (blocks, streams, scan_mtf_ns)
}

// ---------------------------------------------------------------------------
// Synthetic High-RLE1 block generator (encoded directly as BWT columns -> no external bzip2 needed!)
// ---------------------------------------------------------------------------

fn build_high_rle1_blocks(k: Kernels) -> Vec<BlockInput> {
    // 16 blocks of ~200,000 pre-RLE1 bytes (~3.2 MB pre-RLE1, ~10-30% RLE1 expansion!)
    // Built as fast synthetic structured blocks with known BWT via MTF-like valid columns.
    // Even better: compress via `bzip2` CLI (`bzip2 -9`) from deterministic high-RLE1 byte streams!
    let mut raw = Vec::with_capacity(4 * 1024 * 1024);
    let mut rng: u64 = 0x1337_b219_2026_1212;
    let mut next_u64 = || -> u64 {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        rng
    };
    while raw.len() < 8_000_000 {
        let pick = (next_u64() >> 32) % 100;
        if pick < 35 {
            // Long run (triggers RLE1 with count 4..180)
            let c = b'A' + ((next_u64() >> 40) % 26) as u8;
            let rlen = 4 + ((next_u64() >> 48) % 140) as usize;
            raw.resize(raw.len() + rlen, c);
        } else if pick < 65 {
            // Exact length-4 run (count = 0 in RLE1!)
            let c = b'0' + ((next_u64() >> 40) % 10) as u8;
            raw.extend_from_slice(&[c, c, c, c]);
            raw.push(b'|');
        } else {
            // Irregular high-entropy literal chunk
            let llen = 8 + ((next_u64() >> 48) % 48) as usize;
            for _ in 0..llen {
                raw.push((next_u64() >> 40) as u8);
            }
        }
    }
    // Compress using system `bzip2 -9` (standard tool on Linux).
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("bzip2")
        .arg("-9")
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("bzip2 binary available");
    let mut stdin = child.stdin.take().unwrap();
    let feeder = std::thread::spawn(move || {
        stdin.write_all(&raw).unwrap();
    });
    let out = child.wait_with_output().unwrap();
    feeder.join().unwrap();
    assert!(out.status.success());
    let (blocks, _, _) = load_corpus(&out.stdout, k);
    blocks
}

// ---------------------------------------------------------------------------
// Arm runners with stage-by-stage dissection
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy, Debug)]
struct ArmTiming {
    wall_ns: u64,
    cpu_ns: u64,
    build_ns: u64,
    acquire_ns: u64,
    walk_ns: u64,
    gather_ns: u64,
    rle_ns: u64,
    crc_ns: u64,
    fold_ns: u64,
    total_post_bytes: usize,
    total_fold: u64,
    open_admitted: usize,
    fallbacks: usize,
    total_counts: u64,
    total_rank_queries: u64,
    total_psi_steps: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Arm {
    StockSegShipped,
    StockSegPsi,
    PsiTagContigPostCrc,
    PsiTagContigFusedCrc,
    PsiTagSliceFusedCrc,
    StockOpen,
    HybridOpenPsiTagSlice,
    HybridOpenPsiTagContig,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::StockSegShipped => "Stock-Seg-Shipped",
            Arm::StockSegPsi => "Stock-Seg-Psi",
            Arm::PsiTagContigPostCrc => "PsiTag-Contig-PostCRC",
            Arm::PsiTagContigFusedCrc => "PsiTag-Contig-FusedCRC",
            Arm::PsiTagSliceFusedCrc => "PsiTag-Slice-FusedCRC",
            Arm::StockOpen => "Stock-Open",
            Arm::HybridOpenPsiTagSlice => "Hybrid-Open-PsiTag-Slice",
            Arm::HybridOpenPsiTagContig => "Hybrid-Open-PsiTag-Contig",
        }
    }
}

struct ArmState {
    seg_shipped: Segmented,
    open_cells: OpenCells,
    tt: Vec<u32>,
    first: [u32; 257],
    acq: AcquireScratch,
    ws: WalkScratch,
    pre: Vec<u8>,
    post: Vec<u8>,
}

impl Default for ArmState {
    fn default() -> Self {
        Self {
            seg_shipped: Segmented::default(),
            open_cells: OpenCells::default(),
            tt: Vec::new(),
            first: [0u32; 257],
            acq: AcquireScratch::default(),
            ws: WalkScratch::default(),
            pre: Vec::new(),
            post: Vec::new(),
        }
    }
}

fn run_arm_once(arm: Arm, blocks: &[BlockInput], k: Kernels, st: &mut ArmState, verify_bytes: Option<&[Vec<u8>]>) -> ArmTiming {
    let mut tm = ArmTiming::default();
    let w0 = Instant::now();
    let c0 = thread_cpu_ns();

    for (bi, blk) in blocks.iter().enumerate() {
        match arm {
            Arm::StockSegShipped => {
                let t0 = Instant::now();
                st.seg_shipped.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut st.pre);
                tm.walk_ns += t0.elapsed().as_nanos() as u64;

                let t1 = Instant::now();
                st.post.clear();
                rle::unrle(&st.pre, &mut st.post, k).unwrap();
                tm.rle_ns += t1.elapsed().as_nanos() as u64;

                let t2 = Instant::now();
                let got_crc = crc::crc32(&st.post, k);
                tm.crc_ns += t2.elapsed().as_nanos() as u64;
                assert_eq!(got_crc, blk.expected_crc);

                let t3 = Instant::now();
                tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                tm.fold_ns += t3.elapsed().as_nanos() as u64;
                tm.total_post_bytes += st.post.len();
                if let Some(ref_blocks) = verify_bytes {
                    assert_eq!(st.post, ref_blocks[bi]);
                }
            }
            Arm::StockSegPsi => {
                let t0 = Instant::now();
                assert!(build_psi_safe(&blk.ll, &blk.counts, &mut st.tt, &mut st.first));
                tm.build_ns += t0.elapsed().as_nanos() as u64;

                let t1 = Instant::now();
                walk_psi_plain_safe(&mut st.tt, blk.orig_ptr, &mut st.ws, &mut st.pre);
                tm.walk_ns += t1.elapsed().as_nanos() as u64;

                let t2 = Instant::now();
                st.post.clear();
                rle::unrle(&st.pre, &mut st.post, k).unwrap();
                tm.rle_ns += t2.elapsed().as_nanos() as u64;

                let t3 = Instant::now();
                let got_crc = crc::crc32(&st.post, k);
                tm.crc_ns += t3.elapsed().as_nanos() as u64;
                assert_eq!(got_crc, blk.expected_crc);

                let t4 = Instant::now();
                tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                tm.fold_ns += t4.elapsed().as_nanos() as u64;
                tm.total_post_bytes += st.post.len();
                if let Some(ref_blocks) = verify_bytes {
                    assert_eq!(st.post, ref_blocks[bi]);
                }
            }
            Arm::PsiTagContigPostCrc | Arm::PsiTagContigFusedCrc | Arm::PsiTagSliceFusedCrc => {
                let t0 = Instant::now();
                assert!(build_psi_safe(&blk.ll, &blk.counts, &mut st.tt, &mut st.first));
                tm.build_ns += t0.elapsed().as_nanos() as u64;

                let t1 = Instant::now();
                let acq_res = acquire_counts_psi(&st.tt, &st.first, blk.orig_ptr, &mut st.acq);
                tm.acquire_ns += t1.elapsed().as_nanos() as u64;

                match acq_res {
                    AcquireOutcome::Ok(stats) => {
                        tm.total_counts += stats.counts;
                        tm.total_rank_queries += stats.rank_queries;
                        tm.total_psi_steps += stats.psi_steps;
                        let fused = arm != Arm::PsiTagContigPostCrc;
                        let t2 = Instant::now();
                        let walk_res = if fused {
                            walk_psi_tagged_direct::<true>(
                                &mut st.tt,
                                blk.orig_ptr,
                                &st.acq.count_rows,
                                stats.n_post,
                                k,
                                &mut st.ws,
                            )
                        } else {
                            walk_psi_tagged_direct::<false>(
                                &mut st.tt,
                                blk.orig_ptr,
                                &st.acq.count_rows,
                                stats.n_post,
                                k,
                                &mut st.ws,
                            )
                        };
                        tm.walk_ns += t2.elapsed().as_nanos() as u64;

                        match walk_res {
                            WalkTaggedOutcome::Direct { crc: fused_crc, n_post } => {
                                match arm {
                                    Arm::PsiTagContigPostCrc => {
                                        let t3 = Instant::now();
                                        gather_slices(&st.ws, &mut st.post);
                                        tm.gather_ns += t3.elapsed().as_nanos() as u64;

                                        let t4 = Instant::now();
                                        let got_crc = crc::crc32(&st.post, k);
                                        tm.crc_ns += t4.elapsed().as_nanos() as u64;
                                        assert_eq!(got_crc, blk.expected_crc);

                                        let t5 = Instant::now();
                                        tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                                        tm.fold_ns += t5.elapsed().as_nanos() as u64;
                                        if let Some(ref_blocks) = verify_bytes {
                                            assert_eq!(st.post, ref_blocks[bi]);
                                        }
                                    }
                                    Arm::PsiTagContigFusedCrc => {
                                        assert_eq!(fused_crc, blk.expected_crc);
                                        let t3 = Instant::now();
                                        gather_slices(&st.ws, &mut st.post);
                                        tm.gather_ns += t3.elapsed().as_nanos() as u64;

                                        let t4 = Instant::now();
                                        tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                                        tm.fold_ns += t4.elapsed().as_nanos() as u64;
                                        if let Some(ref_blocks) = verify_bytes {
                                            assert_eq!(st.post, ref_blocks[bi]);
                                        }
                                    }
                                    Arm::PsiTagSliceFusedCrc => {
                                        assert_eq!(fused_crc, blk.expected_crc);
                                        let t3 = Instant::now();
                                        tm.total_fold = tm.total_fold.wrapping_add(fold_slices_ordered(&st.ws));
                                        tm.fold_ns += t3.elapsed().as_nanos() as u64;
                                        if let Some(ref_blocks) = verify_bytes {
                                            gather_slices(&st.ws, &mut st.post);
                                            assert_eq!(st.post, ref_blocks[bi]);
                                        }
                                    }
                                    _ => unreachable!(),
                                }
                                tm.total_post_bytes += n_post;
                            }
                            WalkTaggedOutcome::Fallback => {
                                tm.fallbacks += 1;
                                let got_crc = fallback_decode_block(
                                    &blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut st.post,
                                ).unwrap();
                                assert_eq!(got_crc, blk.expected_crc);
                                tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                                tm.total_post_bytes += st.post.len();
                            }
                        }
                    }
                    AcquireOutcome::Fallback => {
                        tm.fallbacks += 1;
                        let got_crc = fallback_decode_block(
                            &blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut st.post,
                        ).unwrap();
                        assert_eq!(got_crc, blk.expected_crc);
                        tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                        tm.total_post_bytes += st.post.len();
                    }
                    AcquireOutcome::RunUnfinished => panic!("unexpected RunUnfinished on valid block {bi}"),
                }
            }
            Arm::StockOpen => {
                let t0 = Instant::now();
                let mut used_runs = false;
                if blk.takes_runs {
                    used_runs = st.open_cells.invert_runs(&blk.runs_buf, blk.n_pre, blk.orig_ptr, &mut st.pre, k);
                }
                if used_runs {
                    tm.open_admitted += 1;
                } else {
                    st.open_cells.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut st.pre);
                }
                tm.walk_ns += t0.elapsed().as_nanos() as u64;

                let t1 = Instant::now();
                st.post.clear();
                rle::unrle(&st.pre, &mut st.post, k).unwrap();
                tm.rle_ns += t1.elapsed().as_nanos() as u64;

                let t2 = Instant::now();
                let got_crc = crc::crc32(&st.post, k);
                tm.crc_ns += t2.elapsed().as_nanos() as u64;
                assert_eq!(got_crc, blk.expected_crc);

                let t3 = Instant::now();
                tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                tm.fold_ns += t3.elapsed().as_nanos() as u64;
                tm.total_post_bytes += st.post.len();
                if let Some(ref_blocks) = verify_bytes {
                    assert_eq!(st.post, ref_blocks[bi]);
                }
            }
            Arm::HybridOpenPsiTagSlice | Arm::HybridOpenPsiTagContig => {
                let mut used_runs = false;
                if blk.takes_runs {
                    let t0 = Instant::now();
                    used_runs = st.open_cells.invert_runs(&blk.runs_buf, blk.n_pre, blk.orig_ptr, &mut st.pre, k);
                    tm.walk_ns += t0.elapsed().as_nanos() as u64;
                }
                if used_runs {
                    tm.open_admitted += 1;
                    let t1 = Instant::now();
                    st.post.clear();
                    rle::unrle(&st.pre, &mut st.post, k).unwrap();
                    tm.rle_ns += t1.elapsed().as_nanos() as u64;

                    let t2 = Instant::now();
                    let got_crc = crc::crc32(&st.post, k);
                    tm.crc_ns += t2.elapsed().as_nanos() as u64;
                    assert_eq!(got_crc, blk.expected_crc);

                    let t3 = Instant::now();
                    tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                    tm.fold_ns += t3.elapsed().as_nanos() as u64;
                    tm.total_post_bytes += st.post.len();
                    if let Some(ref_blocks) = verify_bytes {
                        assert_eq!(st.post, ref_blocks[bi]);
                    }
                } else {
                    // Non-Open block routed directly to PsiTag!
                    let t0 = Instant::now();
                    assert!(build_psi_safe(&blk.ll, &blk.counts, &mut st.tt, &mut st.first));
                    tm.build_ns += t0.elapsed().as_nanos() as u64;

                    let t1 = Instant::now();
                    let acq_res = acquire_counts_psi(&st.tt, &st.first, blk.orig_ptr, &mut st.acq);
                    tm.acquire_ns += t1.elapsed().as_nanos() as u64;

                    match acq_res {
                        AcquireOutcome::Ok(stats) => {
                            tm.total_counts += stats.counts;
                            let t2 = Instant::now();
                            let walk_res = walk_psi_tagged_direct::<true>(
                                &mut st.tt,
                                blk.orig_ptr,
                                &st.acq.count_rows,
                                stats.n_post,
                                k,
                                &mut st.ws,
                            );
                            tm.walk_ns += t2.elapsed().as_nanos() as u64;
                            match walk_res {
                                WalkTaggedOutcome::Direct { crc: fused_crc, n_post } => {
                                    assert_eq!(fused_crc, blk.expected_crc);
                                    if arm == Arm::HybridOpenPsiTagContig {
                                        let t3 = Instant::now();
                                        gather_slices(&st.ws, &mut st.post);
                                        tm.gather_ns += t3.elapsed().as_nanos() as u64;
                                        let t4 = Instant::now();
                                        tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                                        tm.fold_ns += t4.elapsed().as_nanos() as u64;
                                    } else {
                                        let t3 = Instant::now();
                                        tm.total_fold = tm.total_fold.wrapping_add(fold_slices_ordered(&st.ws));
                                        tm.fold_ns += t3.elapsed().as_nanos() as u64;
                                    }
                                    tm.total_post_bytes += n_post;
                                }
                                WalkTaggedOutcome::Fallback => {
                                    tm.fallbacks += 1;
                                    let got_crc = fallback_decode_block(
                                        &blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut st.post,
                                    ).unwrap();
                                    assert_eq!(got_crc, blk.expected_crc);
                                    tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                                    tm.total_post_bytes += st.post.len();
                                }
                            }
                        }
                        _ => {
                            tm.fallbacks += 1;
                            let got_crc = fallback_decode_block(
                                &blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut st.post,
                            ).unwrap();
                            assert_eq!(got_crc, blk.expected_crc);
                            tm.total_fold = tm.total_fold.wrapping_add(fold_slice(&st.post));
                            tm.total_post_bytes += st.post.len();
                        }
                    }
                }
            }
        }
    }

    tm.cpu_ns = thread_cpu_ns().saturating_sub(c0);
    tm.wall_ns = w0.elapsed().as_nanos() as u64;
    tm
}

fn median_u64(vals: &mut [u64]) -> u64 {
    vals.sort_unstable();
    vals[vals.len() / 2]
}

fn bench_corpus(name: &str, blocks: &[BlockInput], k: Kernels, rounds: usize, include_island: bool) {
    println!("\n==================== CORPUS: {name} (blocks={}, pre_bytes={}) ====================",
        blocks.len(),
        blocks.iter().map(|b| b.n_pre).sum::<usize>());

    // Build exact reference outputs once for pre-timing parity verification.
    let mut ref_plain = Plain::default();
    let mut pre_tmp = Vec::new();
    let mut ref_blocks: Vec<Vec<u8>> = Vec::with_capacity(blocks.len());
    let mut ref_fold = 0u64;
    let mut ref_post_bytes = 0usize;
    for blk in blocks {
        ref_plain.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut pre_tmp);
        let mut post_tmp = Vec::new();
        rle::unrle(&pre_tmp, &mut post_tmp, k).unwrap();
        assert_eq!(crc::crc32(&post_tmp, k), blk.expected_crc);
        ref_fold = ref_fold.wrapping_add(fold_slice(&post_tmp));
        ref_post_bytes += post_tmp.len();
        ref_blocks.push(post_tmp);
    }

    let arms = [
        Arm::StockSegShipped,
        Arm::StockSegPsi,
        Arm::PsiTagContigPostCrc,
        Arm::PsiTagContigFusedCrc,
        Arm::PsiTagSliceFusedCrc,
        Arm::StockOpen,
        Arm::HybridOpenPsiTagSlice,
        Arm::HybridOpenPsiTagContig,
    ];

    let mut states: Vec<ArmState> = (0..arms.len()).map(|_| ArmState::default()).collect();

    // Warmup + exact byte-for-byte verification on all arms.
    for (idx, &arm) in arms.iter().enumerate() {
        let tm = run_arm_once(arm, blocks, k, &mut states[idx], Some(&ref_blocks));
        assert_eq!(tm.total_post_bytes, ref_post_bytes, "bytes mismatch on {}", arm.name());
        assert_eq!(tm.total_fold, ref_fold, "fold mismatch on {}", arm.name());
    }
    println!(
        "PASS exact parity ({name}): post_bytes={ref_post_bytes} fold={ref_fold} across all {} arms",
        arms.len()
    );

    // Paired interleaved shuffled rounds.
    let mut results: HashMap<Arm, Vec<ArmTiming>> = HashMap::new();
    for &arm in &arms {
        results.insert(arm, Vec::with_capacity(rounds));
    }
    for round in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        let mut rng: u64 = 2026121201u64.wrapping_add(round as u64 * 0x9e37_79b9);
        for i in (1..order.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = (rng >> 32) as usize % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let arm = arms[idx];
            let tm = run_arm_once(arm, blocks, k, &mut states[idx], None);
            assert_eq!(tm.total_fold, ref_fold);
            results.get_mut(&arm).unwrap().push(tm);
        }
    }

    println!(
        "{:<26} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9} {:>8} {:>8} {:>8} {:>8} {:>7} {:>6}",
        "Arm", "Wall_ms", "CPU_ms", "Build_ms", "Acq_ms", "Walk_ms", "Gath_ms", "RLE_ms", "CRC_ms", "Fold_ms", "OpenBlk", "Counts", "FB"
    );
    for &arm in &arms {
        let v = &results[&arm];
        let med = |f: fn(&ArmTiming) -> u64| -> f64 {
            let mut vals: Vec<u64> = v.iter().map(f).collect();
            median_u64(&mut vals) as f64 / 1e6
        };
        let last = v[0];
        println!(
            "{:<26} {:>9.2} {:>9.2} {:>9.2} {:>8.2} {:>8.2} {:>9.2} {:>8.2} {:>8.2} {:>8.2} {:>8} {:>7} {:>6}",
            arm.name(),
            med(|t| t.wall_ns),
            med(|t| t.cpu_ns),
            med(|t| t.build_ns),
            med(|t| t.acquire_ns),
            med(|t| t.walk_ns),
            med(|t| t.gather_ns),
            med(|t| t.rle_ns),
            med(|t| t.crc_ns),
            med(|t| t.fold_ns),
            last.open_admitted,
            last.total_counts,
            last.fallbacks,
        );
    }

    // Paired within-round CPU & Wall ratios vs Stock-Seg-Psi and Stock-Seg-Shipped.
    let base_psi = &results[&Arm::StockSegPsi];
    let base_ship = &results[&Arm::StockSegShipped];
    println!("-- Paired ratios (median [min, max], wins/rounds) --");
    for &arm in &[
        Arm::PsiTagContigPostCrc,
        Arm::PsiTagContigFusedCrc,
        Arm::PsiTagSliceFusedCrc,
        Arm::StockOpen,
        Arm::HybridOpenPsiTagSlice,
    ] {
        let v = &results[&arm];
        let mut r_psi_cpu: Vec<f64> = v.iter().zip(base_psi).map(|(a, b)| a.cpu_ns as f64 / b.cpu_ns.max(1) as f64).collect();
        let mut r_ship_cpu: Vec<f64> = v.iter().zip(base_ship).map(|(a, b)| a.cpu_ns as f64 / b.cpu_ns.max(1) as f64).collect();
        let wins_psi = r_psi_cpu.iter().filter(|&&r| r < 1.0).count();
        let wins_ship = r_ship_cpu.iter().filter(|&&r| r < 1.0).count();
        r_psi_cpu.sort_by(|a, b| a.total_cmp(b));
        r_ship_cpu.sort_by(|a, b| a.total_cmp(b));
        println!(
            "  {:<26} vs Stock-Seg-Psi CPU: {:.4} [{:.4}, {:.4}] ({}/{}) | vs Shipped-Seg CPU: {:.4} [{:.4}, {:.4}] ({}/{})",
            arm.name(),
            r_psi_cpu[rounds / 2], r_psi_cpu[0], r_psi_cpu[rounds - 1], wins_psi, rounds,
            r_ship_cpu[rounds / 2], r_ship_cpu[0], r_ship_cpu[rounds - 1], wins_ship, rounds,
        );
    }

    // Optional: Island-loans-i9 reference acquisition + supplied evaluation C & I in same process!
    if include_island {
        let acq_t0 = Instant::now();
        let acq_c0 = thread_cpu_ns();
        let mut tapes_c = Vec::with_capacity(blocks.len());
        let mut cursors_c = Vec::with_capacity(blocks.len());
        let mut pool_bytes = 0usize;
        let mut ops_bytes = 0usize;
        let mut stops_bytes = 0usize;
        for blk in blocks {
            let l = lap::Lap::column(&blk.ll, blk.counts, blk.orig_ptr as usize);
            let mut t = tape::Tape::from(&l, 2, blk.expected_crc);
            let cuts = cursor::Cursor::classify(&l.bytes);
            let cur = cursor::Cursor::attach(&mut t, &cuts);
            pool_bytes += t.pool.len();
            ops_bytes += t.ops.len() * 4;
            stops_bytes += cur.stops.len() * 8;
            tapes_c.push(t);
            cursors_c.push(cur);
        }
        let acq_cpu_ms = thread_cpu_ns().saturating_sub(acq_c0) as f64 / 1e6;
        let acq_wall_ms = acq_t0.elapsed().as_nanos() as f64 / 1e6;

        // Warmup + parity check for supplied evaluator C.
        let mut out_buf = Vec::new();
        let mut eval_c_cpu = Vec::new();
        let mut eval_c_wall = Vec::new();
        for rep in 0..=rounds {
            let w0 = Instant::now();
            let c0 = thread_cpu_ns();
            let mut fold = 0u64;
            let mut post_bytes = 0usize;
            for (bi, (t, cur)) in tapes_c.iter().zip(&cursors_c).enumerate() {
                cur.direct(t, &mut out_buf);
                assert_eq!(crc::crc32(&out_buf, k), t.crc);
                if rep == 0 {
                    assert_eq!(out_buf, ref_blocks[bi]);
                }
                fold = fold.wrapping_add(fold_slice(&out_buf));
                post_bytes += out_buf.len();
            }
            assert_eq!(fold, ref_fold);
            assert_eq!(post_bytes, ref_post_bytes);
            if rep > 0 {
                eval_c_cpu.push(thread_cpu_ns().saturating_sub(c0));
                eval_c_wall.push(w0.elapsed().as_nanos() as u64);
            }
        }
        println!(
            "  Island-Supplied-C (eval+CRC+fold ONLY): wall={:.2} ms cpu={:.2} ms | Dense-Ref-Acq: wall={:.2} ms cpu={:.2} ms | Programme={:.2} MB (pool={:.2} ops={:.2} stops={:.3})",
            median_u64(&mut eval_c_wall) as f64 / 1e6,
            median_u64(&mut eval_c_cpu) as f64 / 1e6,
            acq_wall_ms,
            acq_cpu_ms,
            (pool_bytes + ops_bytes + stops_bytes) as f64 / 1e6,
            pool_bytes as f64 / 1e6,
            ops_bytes as f64 / 1e6,
            stops_bytes as f64 / 1e6,
        );
    }
    println!("  Process Peak RSS (VmHWM): {:.2} MiB", peak_rss_kib() as f64 / 1024.0);
}

fn bench_2w_ordered(name: &str, blocks: &[BlockInput], k: Kernels, rounds: usize) {
    use std::sync::mpsc;
    println!("\n==================== 2-WORKER ORDERED DELIVERY: {name} ====================");
    // Reference fold
    let mut ref_plain = Plain::default();
    let mut pre = Vec::new();
    let mut post = Vec::new();
    let mut ref_fold = 0u64;
    let mut ref_bytes = 0usize;
    for blk in blocks {
        ref_plain.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut pre);
        post.clear();
        rle::unrle(&pre, &mut post, k).unwrap();
        ref_fold = ref_fold.wrapping_add(fold_slice(&post));
        ref_bytes += post.len();
    }

    let arms = [
        Arm::StockSegShipped,
        Arm::StockSegPsi,
        Arm::PsiTagContigFusedCrc,
        Arm::PsiTagSliceFusedCrc,
        Arm::StockOpen,
    ];
    let mut wall_map: HashMap<Arm, Vec<u64>> = HashMap::new();
    for &a in &arms {
        wall_map.insert(a, Vec::with_capacity(rounds));
    }

    for rep in 0..=rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        let mut rng: u64 = 2026121299u64.wrapping_add(rep as u64 * 0x9e37_79b9);
        for i in (1..order.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = (rng >> 32) as usize % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let arm = arms[idx];
            let t0 = Instant::now();
            let (got_fold, got_bytes) = std::thread::scope(|scope| {
                // 2 workers decode interleaved blocks (even/odd) with 2 reusable zero-copy loans per worker.
                let mut rxs = Vec::with_capacity(2);
                let mut rets = Vec::with_capacity(2);
                for w in 0..2usize {
                    let (tx, rx) = mpsc::sync_channel::<(usize, WalkScratch, Vec<u8>, bool)>(2);
                    let (ret_tx, ret_rx) = mpsc::sync_channel::<(WalkScratch, Vec<u8>)>(2);
                    // Pre-seed 2 reusable loan slots per worker
                    ret_tx.send((WalkScratch::default(), Vec::new())).unwrap();
                    ret_tx.send((WalkScratch::default(), Vec::new())).unwrap();
                    rxs.push(rx);
                    rets.push(ret_tx);
                    scope.spawn(move || {
                        let mut st = ArmState::default();
                        for (bi, blk) in blocks.iter().enumerate() {
                            if bi % 2 != w {
                                continue;
                            }
                            let (mut loan_ws, mut loan_out) = ret_rx.recv().unwrap();
                            let is_slices: bool;
                            match arm {
                                Arm::StockSegShipped => {
                                    st.seg_shipped.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut st.pre);
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                Arm::StockSegPsi => {
                                    assert!(build_psi_safe(&blk.ll, &blk.counts, &mut st.tt, &mut st.first));
                                    walk_psi_plain_safe(&mut st.tt, blk.orig_ptr, &mut st.ws, &mut st.pre);
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                Arm::PsiTagContigFusedCrc | Arm::PsiTagSliceFusedCrc => {
                                    assert!(build_psi_safe(&blk.ll, &blk.counts, &mut st.tt, &mut st.first));
                                    match acquire_counts_psi(&st.tt, &st.first, blk.orig_ptr, &mut st.acq) {
                                        AcquireOutcome::Ok(stats) => {
                                            match walk_psi_tagged_direct::<true>(
                                                &mut st.tt, blk.orig_ptr, &st.acq.count_rows, stats.n_post, k, &mut loan_ws,
                                            ) {
                                                WalkTaggedOutcome::Direct { crc: c, .. } => {
                                                    assert_eq!(c, blk.expected_crc);
                                                    if arm == Arm::PsiTagContigFusedCrc {
                                                        gather_slices(&loan_ws, &mut loan_out);
                                                        is_slices = false;
                                                    } else {
                                                        is_slices = true;
                                                    }
                                                }
                                                WalkTaggedOutcome::Fallback => {
                                                    let c = fallback_decode_block(&blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut loan_out).unwrap();
                                                    assert_eq!(c, blk.expected_crc);
                                                    is_slices = false;
                                                }
                                            }
                                        }
                                        _ => {
                                            let c = fallback_decode_block(&blk.ll, &blk.counts, blk.orig_ptr, k, &mut st.pre, &mut loan_out).unwrap();
                                            assert_eq!(c, blk.expected_crc);
                                            is_slices = false;
                                        }
                                    }
                                }
                                Arm::StockOpen => {
                                    let used = blk.takes_runs && st.open_cells.invert_runs(&blk.runs_buf, blk.n_pre, blk.orig_ptr, &mut st.pre, k);
                                    if !used {
                                        st.open_cells.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut st.pre);
                                    }
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                _ => unreachable!(),
                            }
                            tx.send((bi, loan_ws, loan_out, is_slices)).unwrap();
                        }
                    });
                }
                let mut fold = 0u64;
                let mut bytes = 0usize;
                for bi in 0..blocks.len() {
                    let w = bi % 2;
                    let (got_bi, loan_ws, loan_out, is_slices) = rxs[w].recv().unwrap();
                    assert_eq!(got_bi, bi);
                    if is_slices {
                        fold = fold.wrapping_add(fold_slices_ordered(&loan_ws));
                        bytes += loan_ws.total_post_bytes;
                    } else {
                        fold = fold.wrapping_add(fold_slice(&loan_out));
                        bytes += loan_out.len();
                    }
                    let _ = rets[w].send((loan_ws, loan_out));
                }
                (fold, bytes)
            });
            let elapsed = t0.elapsed().as_nanos() as u64;
            assert_eq!(got_fold, ref_fold);
            assert_eq!(got_bytes, ref_bytes);
            if rep > 0 {
                wall_map.get_mut(&arm).unwrap().push(elapsed);
            }
        }
    }
    for &arm in &arms {
        let mut vals = wall_map[&arm].clone();
        vals.sort_unstable();
        println!(
            "  2W {:<24} wall_med={:.2} ms [{:.2}, {:.2}]",
            arm.name(),
            vals[rounds / 2] as f64 / 1e6,
            vals[0] as f64 / 1e6,
            vals[rounds - 1] as f64 / 1e6,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("all");
    let filter = args.get(2).map(String::as_str).unwrap_or("all");
    let k = Kernels::detect();
    println!("Kernels: avx2={} clmul={}", k.avx2(), k.clmul());

    if mode == "verify" || mode == "all" {
        run_small_and_adversarial_tests(k);
    }

    if mode == "bench" || mode == "all" {
        let rounds = 7usize;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");

        if filter == "all" || filter == "synth" {
            let high_rle_blocks = build_high_rle1_blocks(k);
            bench_corpus("high-rle1-synth", &high_rle_blocks, k, rounds, false);
        }

        if filter == "all" || filter == "random" {
            let rand_path = root.join("research/pooled-division/corpora/random.bz2");
            if rand_path.exists() {
                let data = fs::read(&rand_path).unwrap();
                let (blocks, _, scan_ns) = load_corpus(&data, k);
                println!("Loaded random.bz2: {} blocks, scan+MTF={:.2} ms", blocks.len(), scan_ns as f64 / 1e6);
                bench_corpus("random.bz2", &blocks, k, rounds, false);
            }
        }

        if filter == "all" || filter == "records" {
            let rec_path = root.join("research/pooled-division/corpora/records.bz2");
            if rec_path.exists() {
                let data = fs::read(&rec_path).unwrap();
                let (blocks, _, scan_ns) = load_corpus(&data, k);
                println!("Loaded records.bz2: {} blocks, scan+MTF={:.2} ms", blocks.len(), scan_ns as f64 / 1e6);
                bench_corpus("records.bz2", &blocks, k, rounds, false);
            }
        }

        if filter == "all" || filter == "wikidata" {
            let wiki_path = root.join("corpora/wikidata.bz2");
            if wiki_path.exists() {
                let data = fs::read(&wiki_path).unwrap();
                let (blocks, streams, scan_ns) = load_corpus(&data, k);
                println!(
                    "Loaded wikidata.bz2: {} blocks across {} streams, scan+MTF={:.2} ms",
                    blocks.len(),
                    streams.len(),
                    scan_ns as f64 / 1e6
                );
                bench_corpus("wikidata-x1", &blocks, k, rounds, true);
                bench_2w_ordered("wikidata-x1", &blocks, k, 5);
            }
        }
    }
}
