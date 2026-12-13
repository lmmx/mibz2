#![forbid(unsafe_code)]

use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    bwt::{InverseBwt, OpenCells, Plain, Segmented},
    crc, mtf, rle, runs, ErrorKind, Kernels,
};
use psi_tagged_stateless_rle1::{
    fallback_decode_block, fold_slice, fold_slices_ordered, gather_slices,
    lf_tag::{
        build_lf_and_acquire_counts, build_lf_safe, walk_lf_plain_safe, walk_lf_tagged_direct,
        walk_lf_tagged_direct_with_starts, LfAcquireScratch, LfWalkScratch,
    },
    AcquireOutcome, WalkScratch, WalkTaggedOutcome,
};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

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

fn verify_one_word_lf(
    text: &[u8],
    k: Kernels,
    lf: &mut Vec<u32>,
    first: &mut [u32; 257],
    acq: &mut LfAcquireScratch,
    lws: &mut LfWalkScratch,
    plain_ws: &mut WalkScratch,
    pre: &mut Vec<u8>,
    post: &mut Vec<u8>,
    ref_post: &mut Vec<u8>,
) -> (bool, bool, bool) {
    ref_post.clear();
    let ref_res = rle::unrle_scalar(text, ref_post, 0);

    let (ll, counts, primary) = if text.iter().all(|&b| b == text[0]) {
        let mut c = [0u32; 256];
        c[text[0] as usize] = text.len() as u32;
        (text.to_vec(), c, 0u32)
    } else {
        bwt_encode(text)
    };

    // Also verify `build_lf_safe` + `walk_lf_plain_safe` matches exact pre-RLE1 `text`.
    assert!(build_lf_safe(&ll, &counts, lf, first));
    walk_lf_plain_safe(lf, primary, plain_ws, pre);
    assert_eq!(pre, text, "walk_lf_plain_safe mismatch on len={}", text.len());

    let outcome = build_lf_and_acquire_counts(&ll, &counts, primary, lf, first, acq)
        .expect("build_lf_and_acquire_counts failed");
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
            let fb = fallback_decode_block(&ll, &counts, primary, k, pre, post);
            match (&ref_res, fb) {
                (Ok(()), Ok(got_crc)) => {
                    assert_eq!(post, ref_post, "fallback bytes mismatch on len={}", text.len());
                    assert_eq!(got_crc, crc::crc32(ref_post, k));
                }
                (Err(e1), Err(e2)) => assert_eq!(*e1, e2),
                other => panic!("fallback mismatch: {other:?}"),
            }
            (false, ref_res.is_err(), true)
        }
        AcquireOutcome::Ok(_stats) => {
            assert_eq!(
                ref_res,
                Ok(()),
                "missed RunUnfinished on {text:?}"
            );
            let want_crc = crc::crc32(ref_post, k);
            let want_fold = fold_slice(ref_post);

            match walk_lf_tagged_direct::<true>(lf, primary, &acq.count_rows, k, lws) {
                WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                    assert_eq!(n_post, ref_post.len());
                    assert_eq!(got_crc, want_crc, "fused CRC mismatch on {text:?}");
                    assert_eq!(
                        fold_slices_ordered(&lws.ws),
                        want_fold,
                        "slice fold mismatch on {text:?}"
                    );
                    gather_slices(&lws.ws, post);
                    assert_eq!(post, ref_post, "gathered bytes mismatch on {text:?}");
                    (true, false, false)
                }
                WalkTaggedOutcome::Fallback => {
                    let fb = fallback_decode_block(&ll, &counts, primary, k, pre, post);
                    assert_eq!(fb, Ok(want_crc));
                    assert_eq!(post, ref_post);
                    (false, false, true)
                }
            }
        }
    }
}

fn run_pending_seam_torture(k: Kernels) {
    // Construct blocks with counts v in {0, 1, 2, 17, 255}, multiple counts, and force START
    // onto `row(p+3)` (and also simultaneously onto `row(p+4)` so `prev_seg.len() == 1`!).
    let mut cases: Vec<Vec<u8>> = Vec::new();
    for v in [0u8, 1, 2, 17, 255] {
        let mut s = b"prefix-header-0123456789-".to_vec();
        s.extend_from_slice(&[b'A', b'A', b'A', b'A', v]);
        s.extend_from_slice(b"-middle-");
        s.extend_from_slice(&[b'B', b'B', b'B', b'B', v]);
        s.extend_from_slice(b"-suffix-end!");
        cases.push(s);
    }
    // Larger segmented (> 4096 bytes) block with dense counts where we force START on row(p+3)
    // AND row(p+4) for multiple counts!
    let mut big = Vec::with_capacity(6000);
    for idx in 0..400u16 {
        big.extend_from_slice(format!("k{idx:03}_").as_bytes());
        if idx % 7 == 0 {
            let v = match (idx / 7) % 5 {
                0 => 0u8,
                1 => 1,
                2 => 2,
                3 => 25,
                _ => 255,
            };
            let ch = b'a' + ((idx / 7) % 10) as u8;
            big.extend_from_slice(&[ch, ch, ch, ch, v]);
        }
        big.push(b'|');
    }
    cases.push(big);

    let mut lf = Vec::new();
    let mut first = [0u32; 257];
    let mut acq = LfAcquireScratch::default();
    let mut lws = LfWalkScratch::default();
    let mut post = Vec::new();
    let mut ref_post = Vec::new();
    let mut total_seams_tested = 0usize;

    for (ci, text) in cases.iter().enumerate() {
        ref_post.clear();
        rle::unrle_scalar(text, &mut ref_post, 0).unwrap();
        let want_crc = crc::crc32(&ref_post, k);
        let want_fold = fold_slice(&ref_post);

        let (ll, counts, primary) = bwt_encode(text);
        let out = build_lf_and_acquire_counts(&ll, &counts, primary, &mut lf, &mut first, &mut acq)
            .unwrap();
        assert!(matches!(out, AcquireOutcome::Ok(_)));
        assert!(!acq.count_rows.is_empty());

        // Invert LF once on this test block to locate exact `row(p+3)` and `row(p+4)` for each `r2`.
        let mut psi = vec![0u32; lf.len()];
        for (i, &e) in lf.iter().enumerate() {
            psi[(e >> 8) as usize] = i as u32;
        }
        let mut forced_r3 = Vec::new();
        let mut forced_r3_r4 = Vec::new();
        for &r2 in &acq.count_rows {
            let r3 = psi[r2 as usize];
            let r4 = psi[r3 as usize];
            forced_r3.push(r3);
            forced_r3_r4.push(r3);
            forced_r3_r4.push(r4);
        }
        // Also add extra starts so `big` hits the full 32-lane tiled loop AND tail loop!
        for step in (0..lf.len()).step_by((lf.len() / 48).max(1)) {
            forced_r3.push(step as u32);
            forced_r3_r4.push(step as u32);
        }

        for (mode, fstarts) in [("r3-only", &forced_r3), ("r3+r4-len1", &forced_r3_r4)] {
            let res = walk_lf_tagged_direct_with_starts::<true>(
                &mut lf,
                primary,
                &acq.count_rows,
                k,
                &mut lws,
                Some(fstarts),
            );
            match res {
                WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                    assert!(
                        !lws.pending_seam.is_empty(),
                        "expected pending_seam to trigger on case {ci} ({mode})"
                    );
                    total_seams_tested += lws.pending_seam.len();
                    assert_eq!(n_post, ref_post.len(), "n_post mismatch case {ci} ({mode})");
                    assert_eq!(got_crc, want_crc, "crc mismatch case {ci} ({mode})");
                    assert_eq!(
                        fold_slices_ordered(&lws.ws),
                        want_fold,
                        "fold mismatch case {ci} ({mode})"
                    );
                    gather_slices(&lws.ws, &mut post);
                    assert_eq!(post, ref_post, "bytes mismatch case {ci} ({mode})");
                }
                WalkTaggedOutcome::Fallback => {
                    panic!("unexpected Fallback on primitive seam torture case {ci} ({mode})");
                }
            }
        }
    }
    println!(
        "PASS pending_seam torture: cases={} total_forced_seams_repaired={total_seams_tested}",
        cases.len() * 2
    );
}

fn run_stage2_verify(k: Kernels) {
    let mut lf = Vec::new();
    let mut first = [0u32; 257];
    let mut acq = LfAcquireScratch::default();
    let mut lws = LfWalkScratch::default();
    let mut plain_ws = WalkScratch::default();
    let mut pre = Vec::new();
    let mut post = Vec::new();
    let mut ref_post = Vec::new();

    let mut total = 0usize;
    let mut direct = 0usize;
    let mut unfinished = 0usize;
    let mut fallbacks = 0usize;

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
                let (d, u, f) = verify_one_word_lf(
                    &word,
                    k,
                    &mut lf,
                    &mut first,
                    &mut acq,
                    &mut lws,
                    &mut plain_ws,
                    &mut pre,
                    &mut post,
                    &mut ref_post,
                );
                total += 1;
                direct += usize::from(d);
                unfinished += usize::from(u);
                fallbacks += usize::from(f);
            }
        }
    }
    println!(
        "PASS LF exhaustive small words: total={total} direct={direct} run_unfinished={unfinished} fallback_periodic={fallbacks}"
    );

    // Adversarial + segmented torture (> MIN_SEGMENTED)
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
        // Periodic words with terminal aaaa
        b"baaaabaaaa".to_vec(),
        b"baaaaabaaaaa".to_vec(),
        b"aaabaaaaaa".repeat(2),
        b"aaaabaaaa".repeat(2),
        b"aaaaabaaaa".repeat(2),
    ];
    for len in [1usize, 2, 3, 4, 5, 8, 9, 10, 16, 64, 512, 4096, 5000] {
        adv_cases.push(vec![b'a'; len]);
    }
    let mut rng: u64 = 0x2026_1212_cafe_babe;
    let next_u64 = |s: &mut u64| -> u64 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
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
                let c = (next_u64(&mut rng) >> 40) as u8 % 4;
                buf.extend_from_slice(&[c, c, c, c, c]);
            } else {
                buf.push((next_u64(&mut rng) >> 40) as u8 % 32);
            }
        }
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
        let (d, u, f) = verify_one_word_lf(
            w,
            k,
            &mut lf,
            &mut first,
            &mut acq,
            &mut lws,
            &mut plain_ws,
            &mut pre,
            &mut post,
            &mut ref_post,
        );
        adv_direct += usize::from(d);
        adv_unfin += usize::from(u);
        adv_fb += usize::from(f);
    }
    println!(
        "PASS LF adversarial & segmented torture: total={} direct={adv_direct} run_unfinished={adv_unfin} fallback={adv_fb}",
        adv_cases.len()
    );

    run_pending_seam_torture(k);
}

// ---------------------------------------------------------------------------
// Corpus loading & Stage 2 Arms
// ---------------------------------------------------------------------------

struct BlockInput {
    ll: Vec<u8>,
    counts: [u32; 256],
    takes_runs: bool,
    runs_buf: runs::Runs,
    n_pre: usize,
    orig_ptr: u32,
    expected_crc: u32,
}

fn load_corpus(data: &[u8], k: Kernels) -> (Vec<BlockInput>, usize, u64) {
    let t0 = Instant::now();
    let mut blocks = Vec::new();
    let mut streams = 0usize;
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms_buf = Vec::new();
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
                    blocks.push(BlockInput {
                        n_pre: ll.len(),
                        orig_ptr: b.orig_ptr,
                        expected_crc: b.crc,
                        ll,
                        counts,
                        takes_runs,
                        runs_buf,
                    });
                    syms_buf = b.syms;
                    syms_buf.clear();
                }
                Item::End(_end_crc) => {
                    streams += 1;
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, streams, t0.elapsed().as_nanos() as u64)
}

fn build_high_rle1_blocks(k: Kernels) -> Vec<BlockInput> {
    let mut raw = Vec::with_capacity(8 * 1024 * 1024);
    let mut rng: u64 = 0x1337_b219_2026_1212;
    let mut next_u64 = || -> u64 {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        rng
    };
    while raw.len() < 8_000_000 {
        let pick = (next_u64() >> 32) % 100;
        if pick < 35 {
            let c = b'A' + ((next_u64() >> 40) % 26) as u8;
            let rlen = 4 + ((next_u64() >> 48) % 140) as usize;
            raw.resize(raw.len() + rlen, c);
        } else if pick < 65 {
            let c = b'0' + ((next_u64() >> 40) % 10) as u8;
            raw.extend_from_slice(&[c, c, c, c]);
            raw.push(b'|');
        } else {
            let llen = 8 + ((next_u64() >> 48) % 48) as usize;
            for _ in 0..llen {
                raw.push((next_u64() >> 40) as u8);
            }
        }
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Arm2 {
    StockSegShipped,
    StockSegLfSafe,
    LfTagContigFusedCrc,
    LfTagSliceFusedCrc,
    StockOpen,
    HybridOpenLfTagSlice,
}

impl Arm2 {
    fn name(self) -> &'static str {
        match self {
            Arm2::StockSegShipped => "Stock-Seg-Shipped",
            Arm2::StockSegLfSafe => "Stock-Seg-LF-Safe",
            Arm2::LfTagContigFusedCrc => "LfTag-Contig-FusedCRC",
            Arm2::LfTagSliceFusedCrc => "LfTag-Slice-FusedCRC",
            Arm2::StockOpen => "Stock-Open",
            Arm2::HybridOpenLfTagSlice => "Hybrid-Open-LfTag-Slice",
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Arm2Timing {
    wall_ns: u64,
    cpu_ns: u64,
    build_acq_ns: u64,
    walk_ns: u64,
    gather_ns: u64,
    rle_ns: u64,
    crc_ns: u64,
    fold_ns: u64,
    total_post_bytes: usize,
    total_fold: u64,
    open_admitted: usize,
    zero_count_blocks: usize,
    seam_repairs: usize,
    total_counts: u64,
    fallbacks: usize,
}

struct Arm2State {
    seg_shipped: Segmented,
    open_cells: OpenCells,
    lf: Vec<u32>,
    first: [u32; 257],
    acq: LfAcquireScratch,
    lws: LfWalkScratch,
    plain_ws: WalkScratch,
    pre: Vec<u8>,
    post: Vec<u8>,
}

impl Default for Arm2State {
    fn default() -> Self {
        Self {
            seg_shipped: Segmented::default(),
            open_cells: OpenCells::default(),
            lf: Vec::new(),
            first: [0u32; 257],
            acq: LfAcquireScratch::default(),
            lws: LfWalkScratch::default(),
            plain_ws: WalkScratch::default(),
            pre: Vec::new(),
            post: Vec::new(),
        }
    }
}

fn run_arm2_once(
    arm: Arm2,
    blocks: &[BlockInput],
    k: Kernels,
    reps: usize,
    st: &mut Arm2State,
    verify_bytes: Option<&[Vec<u8>]>,
) -> Arm2Timing {
    let mut tm = Arm2Timing::default();
    let w0 = Instant::now();
    let c0 = thread_cpu_ns();

    for rep in 0..reps {
        let check_ref = if rep == 0 { verify_bytes } else { None };
        let mut pass_fold = 0u64;
        let mut pass_post = 0usize;
        for (bi, blk) in blocks.iter().enumerate() {
            match arm {
                Arm2::StockSegShipped => {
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
                    pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                    tm.fold_ns += t3.elapsed().as_nanos() as u64;
                    pass_post += st.post.len();
                    if let Some(rb) = check_ref {
                        assert_eq!(st.post, rb[bi]);
                    }
                }
                Arm2::StockSegLfSafe => {
                    let t0 = Instant::now();
                    assert!(build_lf_safe(&blk.ll, &blk.counts, &mut st.lf, &mut st.first));
                    tm.build_acq_ns += t0.elapsed().as_nanos() as u64;

                    let t1 = Instant::now();
                    walk_lf_plain_safe(&mut st.lf, blk.orig_ptr, &mut st.plain_ws, &mut st.pre);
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
                    pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                    tm.fold_ns += t4.elapsed().as_nanos() as u64;
                    pass_post += st.post.len();
                    if let Some(rb) = check_ref {
                        assert_eq!(st.post, rb[bi]);
                    }
                }
                Arm2::LfTagContigFusedCrc | Arm2::LfTagSliceFusedCrc => {
                    let t0 = Instant::now();
                    let acq_res = build_lf_and_acquire_counts(
                        &blk.ll,
                        &blk.counts,
                        blk.orig_ptr,
                        &mut st.lf,
                        &mut st.first,
                        &mut st.acq,
                    )
                    .unwrap();
                    tm.build_acq_ns += t0.elapsed().as_nanos() as u64;

                    match acq_res {
                        AcquireOutcome::Ok(stats) => {
                            if rep == 0 {
                                tm.total_counts += stats.counts;
                                if st.acq.count_rows.is_empty() {
                                    tm.zero_count_blocks += 1;
                                }
                            }
                            let t1 = Instant::now();
                            let walk_res = walk_lf_tagged_direct::<true>(
                                &mut st.lf,
                                blk.orig_ptr,
                                &st.acq.count_rows,
                                k,
                                &mut st.lws,
                            );
                            tm.walk_ns += t1.elapsed().as_nanos() as u64;
                            match walk_res {
                                WalkTaggedOutcome::Direct { crc: fused_crc, n_post } => {
                                    assert_eq!(fused_crc, blk.expected_crc);
                                    if rep == 0 {
                                        tm.seam_repairs += st.lws.pending_seam.len();
                                    }
                                    if arm == Arm2::LfTagContigFusedCrc {
                                        let t2 = Instant::now();
                                        gather_slices(&st.lws.ws, &mut st.post);
                                        tm.gather_ns += t2.elapsed().as_nanos() as u64;
                                        let t3 = Instant::now();
                                        pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                                        tm.fold_ns += t3.elapsed().as_nanos() as u64;
                                        if let Some(rb) = check_ref {
                                            assert_eq!(st.post, rb[bi]);
                                        }
                                    } else {
                                        let t2 = Instant::now();
                                        pass_fold =
                                            pass_fold.wrapping_add(fold_slices_ordered(&st.lws.ws));
                                        tm.fold_ns += t2.elapsed().as_nanos() as u64;
                                        if let Some(rb) = check_ref {
                                            gather_slices(&st.lws.ws, &mut st.post);
                                            assert_eq!(st.post, rb[bi]);
                                        }
                                    }
                                    pass_post += n_post;
                                }
                                WalkTaggedOutcome::Fallback => {
                                    if rep == 0 {
                                        tm.fallbacks += 1;
                                    }
                                    let c = fallback_decode_block(
                                        &blk.ll,
                                        &blk.counts,
                                        blk.orig_ptr,
                                        k,
                                        &mut st.pre,
                                        &mut st.post,
                                    )
                                    .unwrap();
                                    assert_eq!(c, blk.expected_crc);
                                    pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                                    pass_post += st.post.len();
                                    if let Some(rb) = check_ref {
                                        assert_eq!(st.post, rb[bi]);
                                    }
                                }
                            }
                        }
                        AcquireOutcome::Fallback => {
                            if rep == 0 {
                                tm.fallbacks += 1;
                            }
                            let c = fallback_decode_block(
                                &blk.ll,
                                &blk.counts,
                                blk.orig_ptr,
                                k,
                                &mut st.pre,
                                &mut st.post,
                            )
                            .unwrap();
                            assert_eq!(c, blk.expected_crc);
                            pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                            pass_post += st.post.len();
                            if let Some(rb) = check_ref {
                                assert_eq!(st.post, rb[bi]);
                            }
                        }
                        AcquireOutcome::RunUnfinished => {
                            panic!("unexpected RunUnfinished on valid block {bi}");
                        }
                    }
                }
                Arm2::StockOpen => {
                    let t0 = Instant::now();
                    let used = blk.takes_runs
                        && st.open_cells.invert_runs(
                            &blk.runs_buf,
                            blk.n_pre,
                            blk.orig_ptr,
                            &mut st.pre,
                            k,
                        );
                    if used {
                        if rep == 0 {
                            tm.open_admitted += 1;
                        }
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
                    pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                    tm.fold_ns += t3.elapsed().as_nanos() as u64;
                    pass_post += st.post.len();
                    if let Some(rb) = check_ref {
                        assert_eq!(st.post, rb[bi]);
                    }
                }
                Arm2::HybridOpenLfTagSlice => {
                    let mut used = false;
                    if blk.takes_runs {
                        let t0 = Instant::now();
                        used = st.open_cells.invert_runs(
                            &blk.runs_buf,
                            blk.n_pre,
                            blk.orig_ptr,
                            &mut st.pre,
                            k,
                        );
                        tm.walk_ns += t0.elapsed().as_nanos() as u64;
                    }
                    if used {
                        if rep == 0 {
                            tm.open_admitted += 1;
                        }
                        let t1 = Instant::now();
                        st.post.clear();
                        rle::unrle(&st.pre, &mut st.post, k).unwrap();
                        tm.rle_ns += t1.elapsed().as_nanos() as u64;

                        let t2 = Instant::now();
                        let got_crc = crc::crc32(&st.post, k);
                        tm.crc_ns += t2.elapsed().as_nanos() as u64;
                        assert_eq!(got_crc, blk.expected_crc);

                        let t3 = Instant::now();
                        pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                        tm.fold_ns += t3.elapsed().as_nanos() as u64;
                        pass_post += st.post.len();
                        if let Some(rb) = check_ref {
                            assert_eq!(st.post, rb[bi]);
                        }
                    } else {
                        let t0 = Instant::now();
                        let acq_res = build_lf_and_acquire_counts(
                            &blk.ll,
                            &blk.counts,
                            blk.orig_ptr,
                            &mut st.lf,
                            &mut st.first,
                            &mut st.acq,
                        )
                        .unwrap();
                        tm.build_acq_ns += t0.elapsed().as_nanos() as u64;
                        match acq_res {
                            AcquireOutcome::Ok(stats) => {
                                if rep == 0 {
                                    tm.total_counts += stats.counts;
                                    if st.acq.count_rows.is_empty() {
                                        tm.zero_count_blocks += 1;
                                    }
                                }
                                let t1 = Instant::now();
                                let walk_res = walk_lf_tagged_direct::<true>(
                                    &mut st.lf,
                                    blk.orig_ptr,
                                    &st.acq.count_rows,
                                    k,
                                    &mut st.lws,
                                );
                                tm.walk_ns += t1.elapsed().as_nanos() as u64;
                                match walk_res {
                                    WalkTaggedOutcome::Direct { crc: c, n_post } => {
                                        assert_eq!(c, blk.expected_crc);
                                        if rep == 0 {
                                            tm.seam_repairs += st.lws.pending_seam.len();
                                        }
                                        let t2 = Instant::now();
                                        pass_fold =
                                            pass_fold.wrapping_add(fold_slices_ordered(&st.lws.ws));
                                        tm.fold_ns += t2.elapsed().as_nanos() as u64;
                                        pass_post += n_post;
                                        if let Some(rb) = check_ref {
                                            gather_slices(&st.lws.ws, &mut st.post);
                                            assert_eq!(st.post, rb[bi]);
                                        }
                                    }
                                    WalkTaggedOutcome::Fallback => {
                                        if rep == 0 {
                                            tm.fallbacks += 1;
                                        }
                                        let c = fallback_decode_block(
                                            &blk.ll,
                                            &blk.counts,
                                            blk.orig_ptr,
                                            k,
                                            &mut st.pre,
                                            &mut st.post,
                                        )
                                        .unwrap();
                                        assert_eq!(c, blk.expected_crc);
                                        pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                                        pass_post += st.post.len();
                                        if let Some(rb) = check_ref {
                                            assert_eq!(st.post, rb[bi]);
                                        }
                                    }
                                }
                            }
                            _ => {
                                if rep == 0 {
                                    tm.fallbacks += 1;
                                }
                                let c = fallback_decode_block(
                                    &blk.ll,
                                    &blk.counts,
                                    blk.orig_ptr,
                                    k,
                                    &mut st.pre,
                                    &mut st.post,
                                )
                                .unwrap();
                                assert_eq!(c, blk.expected_crc);
                                pass_fold = pass_fold.wrapping_add(fold_slice(&st.post));
                                pass_post += st.post.len();
                                if let Some(rb) = check_ref {
                                    assert_eq!(st.post, rb[bi]);
                                }
                            }
                        }
                    }
                }
            }
        }
        if rep == 0 {
            tm.total_fold = pass_fold;
            tm.total_post_bytes = pass_post;
        } else {
            assert_eq!(pass_fold, tm.total_fold);
            assert_eq!(pass_post, tm.total_post_bytes);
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

fn bench_stage2_corpus(name: &str, blocks: &[BlockInput], k: Kernels, rounds: usize, reps: usize) {
    let pre_sum: usize = blocks.iter().map(|b| b.n_pre).sum();
    println!(
        "\n==================== STAGE 2 CORPUS: {name} (blocks={}, reps={reps}, pre_bytes={pre_sum}) ====================",
        blocks.len()
    );

    let mut ref_plain = Plain::default();
    let mut pre_tmp = Vec::new();
    let mut ref_blocks = Vec::with_capacity(blocks.len());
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
        Arm2::StockSegShipped,
        Arm2::StockSegLfSafe,
        Arm2::LfTagContigFusedCrc,
        Arm2::LfTagSliceFusedCrc,
        Arm2::StockOpen,
        Arm2::HybridOpenLfTagSlice,
    ];
    let mut states: Vec<Arm2State> = (0..arms.len()).map(|_| Arm2State::default()).collect();

    // Warmup + exact byte-for-byte parity gate across every arm.
    for (idx, &arm) in arms.iter().enumerate() {
        let tm = run_arm2_once(arm, blocks, k, 1, &mut states[idx], Some(&ref_blocks));
        assert_eq!(tm.total_post_bytes, ref_post_bytes, "bytes mismatch on {}", arm.name());
        assert_eq!(tm.total_fold, ref_fold, "fold mismatch on {}", arm.name());
    }
    println!(
        "PASS exact parity ({name}): post_bytes={ref_post_bytes} fold={ref_fold} across all {} arms",
        arms.len()
    );

    let mut results: HashMap<Arm2, Vec<Arm2Timing>> = HashMap::new();
    for &arm in &arms {
        results.insert(arm, Vec::with_capacity(rounds));
    }
    for round in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        let mut rng: u64 = 2026121301u64.wrapping_add(round as u64 * 0x9e37_79b9);
        for i in (1..order.len()).rev() {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = (rng >> 32) as usize % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let arm = arms[idx];
            let tm = run_arm2_once(arm, blocks, k, reps, &mut states[idx], None);
            assert_eq!(tm.total_fold, ref_fold);
            results.get_mut(&arm).unwrap().push(tm);
        }
    }

    let div = (reps as f64) * 1e6;
    println!(
        "{:<24} {:>8} {:>8} {:>9} {:>8} {:>8} {:>7} {:>7} {:>7} {:>6} {:>6} {:>7} {:>5} {:>4}",
        "Arm",
        "Wall/p",
        "CPU/p",
        "BldAcq/p",
        "Walk/p",
        "Gath/p",
        "RLE/p",
        "CRC/p",
        "Fold/p",
        "OpenB",
        "ZeroQ",
        "Counts",
        "Seam",
        "FB"
    );
    for &arm in &arms {
        let v = &results[&arm];
        let med = |f: fn(&Arm2Timing) -> u64| -> f64 {
            let mut vals: Vec<u64> = v.iter().map(f).collect();
            median_u64(&mut vals) as f64 / div
        };
        let s0 = v[0];
        println!(
            "{:<24} {:>8.2} {:>8.2} {:>9.2} {:>8.2} {:>8.2} {:>7.2} {:>7.2} {:>7.2} {:>6} {:>6} {:>7} {:>5} {:>4}",
            arm.name(),
            med(|t| t.wall_ns),
            med(|t| t.cpu_ns),
            med(|t| t.build_acq_ns),
            med(|t| t.walk_ns),
            med(|t| t.gather_ns),
            med(|t| t.rle_ns),
            med(|t| t.crc_ns),
            med(|t| t.fold_ns),
            s0.open_admitted,
            s0.zero_count_blocks,
            s0.total_counts,
            s0.seam_repairs,
            s0.fallbacks,
        );
    }

    let base_safe = &results[&Arm2::StockSegLfSafe];
    let base_ship = &results[&Arm2::StockSegShipped];
    println!("-- Paired ratios (median [min, max], wins/{rounds}) --");
    for &arm in &[
        Arm2::LfTagContigFusedCrc,
        Arm2::LfTagSliceFusedCrc,
        Arm2::StockSegLfSafe,
        Arm2::StockOpen,
        Arm2::HybridOpenLfTagSlice,
    ] {
        let v = &results[&arm];
        let mut r_safe_cpu: Vec<f64> = v
            .iter()
            .zip(base_safe)
            .map(|(a, b)| a.cpu_ns as f64 / b.cpu_ns.max(1) as f64)
            .collect();
        let mut r_safe_wall: Vec<f64> = v
            .iter()
            .zip(base_safe)
            .map(|(a, b)| a.wall_ns as f64 / b.wall_ns.max(1) as f64)
            .collect();
        let mut r_ship_cpu: Vec<f64> = v
            .iter()
            .zip(base_ship)
            .map(|(a, b)| a.cpu_ns as f64 / b.cpu_ns.max(1) as f64)
            .collect();
        let w_sc = r_safe_cpu.iter().filter(|&&r| r < 1.0).count();
        let w_sw = r_safe_wall.iter().filter(|&&r| r < 1.0).count();
        let w_sh = r_ship_cpu.iter().filter(|&&r| r < 1.0).count();
        r_safe_cpu.sort_by(|a, b| a.total_cmp(b));
        r_safe_wall.sort_by(|a, b| a.total_cmp(b));
        r_ship_cpu.sort_by(|a, b| a.total_cmp(b));
        println!(
            "  {:<24} vs LF-Safe CPU: {:.4} [{:.4}, {:.4}] ({}/{}) | Wall: {:.4} [{:.4}, {:.4}] ({}/{}) | vs Shipped CPU: {:.4} [{:.4}, {:.4}] ({}/{})",
            arm.name(),
            r_safe_cpu[rounds / 2], r_safe_cpu[0], r_safe_cpu[rounds - 1], w_sc, rounds,
            r_safe_wall[rounds / 2], r_safe_wall[0], r_safe_wall[rounds - 1], w_sw, rounds,
            r_ship_cpu[rounds / 2], r_ship_cpu[0], r_ship_cpu[rounds - 1], w_sh, rounds,
        );
    }
    println!("  Process Peak RSS (VmHWM): {:.2} MiB", peak_rss_kib() as f64 / 1024.0);
}

fn bench_stage2_2w(name: &str, blocks: &[BlockInput], k: Kernels, rounds: usize, reps: usize) {
    use std::sync::mpsc;
    println!("\n==================== STAGE 2 2-WORKER ORDERED DELIVERY: {name} (reps={reps}) ====================");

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
    let total_items = blocks.len() * reps;
    let want_fold = ref_fold.wrapping_mul(reps as u64);
    let want_bytes = ref_bytes * reps;

    let arms = [
        Arm2::StockSegShipped,
        Arm2::StockSegLfSafe,
        Arm2::LfTagContigFusedCrc,
        Arm2::LfTagSliceFusedCrc,
        Arm2::StockOpen,
    ];
    let mut wall_map: HashMap<Arm2, Vec<u64>> = HashMap::new();
    for &a in &arms {
        wall_map.insert(a, Vec::with_capacity(rounds));
    }

    for rep in 0..=rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        let mut rng: u64 = 2026121399u64.wrapping_add(rep as u64 * 0x9e37_79b9);
        for i in (1..order.len()).rev() {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = (rng >> 32) as usize % (i + 1);
            order.swap(i, j);
        }
        for idx in order {
            let arm = arms[idx];
            let t0 = Instant::now();
            let (got_fold, got_bytes) = std::thread::scope(|scope| {
                let mut rxs = Vec::with_capacity(2);
                let mut rets = Vec::with_capacity(2);
                for w in 0..2usize {
                    let (tx, rx) = mpsc::sync_channel::<(usize, LfWalkScratch, Vec<u8>, bool)>(2);
                    let (ret_tx, ret_rx) = mpsc::sync_channel::<(LfWalkScratch, Vec<u8>)>(2);
                    ret_tx.send((LfWalkScratch::default(), Vec::new())).unwrap();
                    ret_tx.send((LfWalkScratch::default(), Vec::new())).unwrap();
                    rxs.push(rx);
                    rets.push(ret_tx);
                    scope.spawn(move || {
                        let mut st = Arm2State::default();
                        for seq in 0..total_items {
                            if seq % 2 != w {
                                continue;
                            }
                            let blk = &blocks[seq % blocks.len()];
                            let (mut loan_lws, mut loan_out) = ret_rx.recv().unwrap();
                            let is_slices: bool;
                            match arm {
                                Arm2::StockSegShipped => {
                                    st.seg_shipped.invert(
                                        &blk.ll,
                                        &blk.counts,
                                        blk.orig_ptr,
                                        &mut st.pre,
                                    );
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                Arm2::StockSegLfSafe => {
                                    assert!(build_lf_safe(
                                        &blk.ll,
                                        &blk.counts,
                                        &mut st.lf,
                                        &mut st.first
                                    ));
                                    walk_lf_plain_safe(
                                        &mut st.lf,
                                        blk.orig_ptr,
                                        &mut st.plain_ws,
                                        &mut st.pre,
                                    );
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                Arm2::LfTagContigFusedCrc | Arm2::LfTagSliceFusedCrc => {
                                    match build_lf_and_acquire_counts(
                                        &blk.ll,
                                        &blk.counts,
                                        blk.orig_ptr,
                                        &mut st.lf,
                                        &mut st.first,
                                        &mut st.acq,
                                    )
                                    .unwrap()
                                    {
                                        AcquireOutcome::Ok(_) => {
                                            match walk_lf_tagged_direct::<true>(
                                                &mut st.lf,
                                                blk.orig_ptr,
                                                &st.acq.count_rows,
                                                k,
                                                &mut loan_lws,
                                            ) {
                                                WalkTaggedOutcome::Direct { crc: c, .. } => {
                                                    assert_eq!(c, blk.expected_crc);
                                                    if arm == Arm2::LfTagContigFusedCrc {
                                                        gather_slices(&loan_lws.ws, &mut loan_out);
                                                        is_slices = false;
                                                    } else {
                                                        is_slices = true;
                                                    }
                                                }
                                                WalkTaggedOutcome::Fallback => {
                                                    let c = fallback_decode_block(
                                                        &blk.ll,
                                                        &blk.counts,
                                                        blk.orig_ptr,
                                                        k,
                                                        &mut st.pre,
                                                        &mut loan_out,
                                                    )
                                                    .unwrap();
                                                    assert_eq!(c, blk.expected_crc);
                                                    is_slices = false;
                                                }
                                            }
                                        }
                                        _ => {
                                            let c = fallback_decode_block(
                                                &blk.ll,
                                                &blk.counts,
                                                blk.orig_ptr,
                                                k,
                                                &mut st.pre,
                                                &mut loan_out,
                                            )
                                            .unwrap();
                                            assert_eq!(c, blk.expected_crc);
                                            is_slices = false;
                                        }
                                    }
                                }
                                Arm2::StockOpen => {
                                    let used = blk.takes_runs
                                        && st.open_cells.invert_runs(
                                            &blk.runs_buf,
                                            blk.n_pre,
                                            blk.orig_ptr,
                                            &mut st.pre,
                                            k,
                                        );
                                    if !used {
                                        st.open_cells.invert(
                                            &blk.ll,
                                            &blk.counts,
                                            blk.orig_ptr,
                                            &mut st.pre,
                                        );
                                    }
                                    loan_out.clear();
                                    rle::unrle(&st.pre, &mut loan_out, k).unwrap();
                                    assert_eq!(crc::crc32(&loan_out, k), blk.expected_crc);
                                    is_slices = false;
                                }
                                _ => unreachable!(),
                            }
                            tx.send((seq, loan_lws, loan_out, is_slices)).unwrap();
                        }
                    });
                }
                let mut fold = 0u64;
                let mut bytes = 0usize;
                for seq in 0..total_items {
                    let w = seq % 2;
                    let (got_seq, loan_lws, loan_out, is_slices) = rxs[w].recv().unwrap();
                    assert_eq!(got_seq, seq);
                    if is_slices {
                        fold = fold.wrapping_add(fold_slices_ordered(&loan_lws.ws));
                        bytes += loan_lws.ws.total_post_bytes;
                    } else {
                        fold = fold.wrapping_add(fold_slice(&loan_out));
                        bytes += loan_out.len();
                    }
                    let _ = rets[w].send((loan_lws, loan_out));
                }
                (fold, bytes)
            });
            let elapsed = t0.elapsed().as_nanos() as u64;
            assert_eq!(got_fold, want_fold);
            assert_eq!(got_bytes, want_bytes);
            if rep > 0 {
                wall_map.get_mut(&arm).unwrap().push(elapsed);
            }
        }
    }

    let div = (reps as f64) * 1e6;
    let base_safe = &wall_map[&Arm2::StockSegLfSafe];
    for &arm in &arms {
        let mut vals = wall_map[&arm].clone();
        vals.sort_unstable();
        let mut ratios: Vec<f64> = wall_map[&arm]
            .iter()
            .zip(base_safe)
            .map(|(&a, &b)| a as f64 / b.max(1) as f64)
            .collect();
        let wins = ratios.iter().filter(|&&r| r < 1.0).count();
        ratios.sort_by(|a, b| a.total_cmp(b));
        println!(
            "  2W {:<24} wall/p_med={:>7.2} ms [{:>7.2}, {:>7.2}] | vs LF-Safe: {:.4} [{:.4}, {:.4}] ({}/{})",
            arm.name(),
            vals[rounds / 2] as f64 / div,
            vals[0] as f64 / div,
            vals[rounds - 1] as f64 / div,
            ratios[rounds / 2],
            ratios[0],
            ratios[rounds - 1],
            wins,
            rounds,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("all");
    let filter = args.get(2).map(String::as_str).unwrap_or("all");
    let k = Kernels::detect();
    println!("Stage 2 Kernels: avx2={} clmul={}", k.avx2(), k.clmul());

    if mode == "verify" || mode == "all" {
        run_stage2_verify(k);
    }

    if mode == "bench" || mode == "all" {
        let rounds = 7usize;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");

        if filter == "all" || filter == "synth" {
            let high_rle = build_high_rle1_blocks(k);
            bench_stage2_corpus("high-rle1-synth", &high_rle, k, rounds, 10);
        }

        if filter == "all" || filter == "random" {
            let p = root.join("research/pooled-division/corpora/random.bz2");
            let data = fs::read(&p).unwrap();
            let (blocks, _, scan_ns) = load_corpus(&data, k);
            println!(
                "Loaded random.bz2: {} blocks, scan+MTF={:.2} ms",
                blocks.len(),
                scan_ns as f64 / 1e6
            );
            bench_stage2_corpus("random.bz2", &blocks, k, rounds, 10);
            bench_stage2_2w("random.bz2", &blocks, k, 5, 10);
        }

        if filter == "all" || filter == "records" {
            let p = root.join("research/pooled-division/corpora/records.bz2");
            let data = fs::read(&p).unwrap();
            let (blocks, _, scan_ns) = load_corpus(&data, k);
            println!(
                "Loaded records.bz2: {} blocks, scan+MTF={:.2} ms",
                blocks.len(),
                scan_ns as f64 / 1e6
            );
            bench_stage2_corpus("records.bz2", &blocks, k, rounds, 10);
            bench_stage2_2w("records.bz2", &blocks, k, 5, 10);
        }

        if filter == "all" || filter == "wikidata" {
            let p = root.join("corpora/wikidata.bz2");
            let data = fs::read(&p).unwrap();
            let (blocks, streams, scan_ns) = load_corpus(&data, k);
            println!(
                "Loaded wikidata.bz2: {} blocks across {} streams, scan+MTF={:.2} ms",
                blocks.len(),
                streams,
                scan_ns as f64 / 1e6
            );
            bench_stage2_corpus("wikidata-x1", &blocks, k, rounds, 1);
            bench_stage2_2w("wikidata-x1", &blocks, k, 5, 1);
        }
    }
}
