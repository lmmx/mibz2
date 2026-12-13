#![forbid(unsafe_code)]

mod diagonal;
mod firstuse;
mod firstuse_4lane;

use diagonal::{certify_counts, coalesce_records, CertResult, DiagonalScratch};
use firstuse::{CompactInk, InkStats, RefInk};
use firstuse_4lane::{thread_cpu_ns, FastFirstUseH, FastHStats};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells},
    runs::{front, Runs},
    ErrorKind, Kernels,
};
use std::time::{Duration, Instant};

#[inline(never)]
fn fold_u64(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

fn scan_blocks(data: &[u8]) -> (Vec<Symbols>, Vec<(usize, u32)>, u64, Duration) {
    let c0 = thread_cpu_ns();
    let t0 = Instant::now();
    let mut blocks = Vec::new();
    let mut stream_ends = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => blocks.push(b),
                Item::End(crc) => {
                    stream_ends.push((blocks.len(), crc));
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, stream_ends, thread_cpu_ns() - c0, t0.elapsed())
}

// ============================================================================
// Exhaustive Small-Word, Periodic, and Malformed-Input Verification Suite
// ============================================================================

fn bwt_from_text(x: &[u8]) -> (Vec<u32>, [u32; 256], u32) {
    let n = x.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = x[(a + k) % n];
            let cb = x[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut primary = 0u32;
    let mut l = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    for (row, &start) in order.iter().enumerate() {
        if start == 0 {
            primary = row as u32;
        }
        let ch = x[(start + n - 1) % n];
        l.push(ch);
        counts[ch as usize] += 1;
    }
    let mut max_runs = Vec::new();
    let mut i = 0;
    while i < n {
        let a = l[i];
        let mut j = i + 1;
        while j < n && l[j] == a {
            j += 1;
        }
        max_runs.push((((j - i) as u32) << 8) | u32::from(a));
        i = j;
    }
    (max_runs, counts, primary)
}

fn plain_lf_invert(max_runs: &[u32], counts: &[u32; 256], n: usize, primary: u32) -> Vec<u8> {
    let mut l = Vec::with_capacity(n);
    for &r in max_runs {
        let a = (r & 0xFF) as u8;
        let w = (r >> 8) as usize;
        l.extend(std::iter::repeat_n(a, w));
    }
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        base[a] = sum;
        sum += counts[a];
    }
    let mut psi = vec![0u32; n];
    for i in 0..n {
        let a = l[i] as usize;
        let dst = base[a];
        base[a] += 1;
        psi[dst as usize] = i as u32;
    }
    let mut out = Vec::with_capacity(n);
    let mut x = primary;
    for _ in 0..n {
        x = psi[x as usize];
        out.push(l[x as usize]);
    }
    out
}

#[derive(Default)]
struct TestCounters {
    total_cases: usize,
    certified_ok: usize,
    fallback_ok: usize,
    malformed_rejected: usize,
}

fn verify_one_column(
    max_runs: &[u32],
    counts: &[u32; 256],
    n: usize,
    primary: u32,
    ref_ink: &mut RefInk,
    compact_ink: &mut CompactInk,
    fast_h: &mut FastFirstUseH,
    diag: &mut DiagonalScratch,
    cert: &mut CertResult,
    k: Kernels,
    counters: &mut TestCounters,
) {
    let want_pre = plain_lf_invert(max_runs, counts, n, primary);
    let mut want_post = Vec::new();
    let want_res = mibz2::rle::unrle(&want_pre, &mut want_post, k);

    let mut buf1 = Vec::new();
    ref_ink.invert_pre_rle1(max_runs, counts, n, primary, &mut buf1, None);
    assert_eq!(buf1, want_pre, "RefInk mismatch n={n} p={primary}");

    let mut buf2 = Vec::new();
    for &min_w in &[2u32, 4u32] {
        let (s, e) = compact_ink.invert_pre_rle1::<4, false>(
            max_runs, counts, n, primary, min_w, &mut buf2, None,
        );
        assert_eq!(
            &buf2[s..e],
            &want_pre[..],
            "CompactInk mismatch n={n} p={primary} min_w={min_w}"
        );
    }

    // F3 pre-RLE1 at h=2
    let mut buf3 = Vec::new();
    fast_h.invert_pre_rle1::<4, false>(max_runs, counts, n, primary, 2, &mut buf3, None);
    assert_eq!(buf3, want_pre, "FastFirstUseH pre mismatch n={n} p={primary}");

    // F2 direct post-RLE1 (h=0)
    let mut buf4 = Vec::new();
    let got_f2 = compact_ink.invert_direct_rle1::<4, false>(
        max_runs, counts, n, primary, 2, diag, cert, &mut buf4, k, None,
    );
    match (&want_res, got_f2) {
        (Ok(()), Ok((s, e))) => {
            assert_eq!(&buf4[s..e], &want_post[..], "F2 bytes mismatch n={n} p={primary}");
            if cert.certified {
                counters.certified_ok += 1;
            } else {
                counters.fallback_ok += 1;
            }
        }
        (Err(e1), Err(e2)) => {
            assert_eq!(*e1, e2);
            assert_eq!(*e1, ErrorKind::RunUnfinished);
            counters.malformed_rejected += 1;
        }
        (w, g) => panic!("F2 result mismatch n={n} p={primary}: want={w:?} got={g:?}"),
    }

    // F3D direct post-RLE1 (h=2, count-baked bands)
    let mut buf5 = Vec::new();
    let got_f3d = fast_h.invert_direct_rle1::<4, false>(
        max_runs, counts, n, primary, 2, diag, cert, &mut buf5, k, None,
    );
    match (&want_res, got_f3d) {
        (Ok(()), Ok(())) => {
            assert_eq!(buf5, want_post, "F3D bytes mismatch n={n} p={primary}");
        }
        (Err(e1), Err(e2)) => {
            assert_eq!(*e1, e2);
        }
        (w, g) => panic!("F3D result mismatch n={n} p={primary}: want={w:?} got={g:?}"),
    }

    counters.total_cases += 1;
}

fn run_exhaustive_tests(k: Kernels) {
    let c0 = thread_cpu_ns();
    let mut ref_ink = RefInk::default();
    let mut compact_ink = CompactInk::default();
    let mut fast_h = FastFirstUseH::new();
    let mut diag = DiagonalScratch::default();
    let mut cert = CertResult::default();
    let mut counters = TestCounters::default();

    for &(alpha, max_n) in &[(&[0u8, 1][..], 12usize), (&[0u8, 1, 2][..], 7usize)] {
        for n in 1..=max_n {
            let total = alpha.len().pow(n as u32);
            let mut word = vec![0u8; n];
            for mut code in 0..total {
                for j in 0..n {
                    word[j] = alpha[code % alpha.len()];
                    code /= alpha.len();
                }
                let (max_runs, counts, primary) = bwt_from_text(&word);
                verify_one_column(
                    &max_runs, &counts, n, primary, &mut ref_ink, &mut compact_ink, &mut fast_h,
                    &mut diag, &mut cert, k, &mut counters,
                );
            }
        }
    }

    for n in 1..=8usize {
        for mask in 0..(1u32 << n) {
            let mut l = vec![0u8; n];
            let mut counts = [0u32; 256];
            for j in 0..n {
                let b = ((mask >> j) & 1) as u8;
                l[j] = b;
                counts[b as usize] += 1;
            }
            let mut max_runs = Vec::new();
            let mut i = 0;
            while i < n {
                let a = l[i];
                let mut j = i + 1;
                while j < n && l[j] == a {
                    j += 1;
                }
                max_runs.push((((j - i) as u32) << 8) | u32::from(a));
                i = j;
            }
            for p in 0..n as u32 {
                verify_one_column(
                    &max_runs, &counts, n, p, &mut ref_ink, &mut compact_ink, &mut fast_h,
                    &mut diag, &mut cert, k, &mut counters,
                );
            }
        }
    }

    for c in 0u8..=255 {
        for extra in 0..=5usize {
            let mut w = vec![
                10, 11, 5, 5, 5, 5, c, 12, 13, 2, 2, 2, 2, c, 14, 15, 3, 3, 3, 3, c,
            ];
            w.extend(std::iter::repeat_n(c, extra));
            let (mr, cnt, p) = bwt_from_text(&w);
            verify_one_column(
                &mr, &cnt, w.len(), p, &mut ref_ink, &mut compact_ink, &mut fast_h,
                &mut diag, &mut cert, k, &mut counters,
            );
            let mut bad = w.clone();
            bad.extend_from_slice(&[9, 9, 9, 9]);
            let (mr2, cnt2, p2) = bwt_from_text(&bad);
            verify_one_column(
                &mr2, &cnt2, bad.len(), p2, &mut ref_ink, &mut compact_ink, &mut fast_h,
                &mut diag, &mut cert, k, &mut counters,
            );
        }
    }

    for sample in [
        b"aaaab".as_slice(),
        b"aaaa\x00".as_slice(),
        b"aaaa\xff".as_slice(),
        b"aaaaa".as_slice(),
        b"aaaabbbb\x02".as_slice(),
        b"xyz1111\x00abc2222\x05".as_slice(),
        b"abcdeaaaa".as_slice(),
    ] {
        let (mr, cnt, p) = bwt_from_text(sample);
        verify_one_column(
            &mr, &cnt, sample.len(), p, &mut ref_ink, &mut compact_ink, &mut fast_h,
            &mut diag, &mut cert, k, &mut counters,
        );
    }

    println!(
        "UNIT_TESTS_PASS cases={} certified_ok={} fallback_ok={} malformed_rejected={} cpu_ms={:.1}",
        counters.total_cases,
        counters.certified_ok,
        counters.fallback_ok,
        counters.malformed_rejected,
        (thread_cpu_ns() - c0) as f64 / 1e6
    );
}

// ============================================================================
// Complete Acquisition-to-Delivery CPU-Time & Wall-Time Ledger
// ============================================================================

#[derive(Default, Clone, Copy, Debug)]
struct Ledger {
    front_cpu: u64,
    coal_cpu: u64,
    inv_cpu: u64,
    unrle_cpu: u64,
    crc_cpu: u64,
    total_cpu: u64,
    total_wall: u64,
    peak_scratch: usize,
    decoded_bytes: usize,
    fold: u64,
    direct_blocks: usize,
}

fn run_b0_open(
    blocks: &[Symbols],
    stream_ends: &[(usize, u32)],
    ref_bytes: Option<&[u8]>,
    k: Kernels,
    mut per_block_cpu: Option<&mut Vec<u64>>,
) -> Ledger {
    let mut open = OpenCells::default();
    let mut runs = Runs::default();
    let mut pre = Vec::with_capacity(900_000);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Ledger::default();
    let mut combined = 0u32;
    let mut end_idx = 0usize;
    let mut out_pos = 0usize;

    let w_all = Instant::now();
    let c_all = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        pre.clear();
        assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre, k));
        let c2 = thread_cpu_ns();
        post.clear();
        mibz2::rle::unrle(&pre, &mut post, k).unwrap();
        let c3 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc);
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c4 = thread_cpu_ns();

        led.front_cpu += c1 - c0;
        led.inv_cpu += c2 - c1;
        led.unrle_cpu += c3 - c2;
        led.crc_cpu += c4 - c3;
        led.decoded_bytes += post.len();
        if let Some(v) = per_block_cpu.as_deref_mut() {
            v[bi] = c4 - c0;
        }

        combined = combined.rotate_left(1) ^ crc;
        if end_idx < stream_ends.len() && stream_ends[end_idx].0 == bi + 1 {
            assert_eq!(combined, stream_ends[end_idx].1);
            combined = 0;
            end_idx += 1;
        }
        if let Some(ref_all) = ref_bytes {
            assert_eq!(&post[..], &ref_all[out_pos..out_pos + post.len()]);
            out_pos += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - c_all;
    led.total_wall = w_all.elapsed().as_nanos() as u64;
    led.peak_scratch = pre.capacity() + post.capacity();
    assert_eq!(combined, 0);
    led
}

fn run_b1_ref(
    blocks: &[Symbols],
    stream_ends: &[(usize, u32)],
    ref_bytes: Option<&[u8]>,
    k: Kernels,
) -> (Ledger, InkStats) {
    let mut ink = RefInk::default();
    let mut runs = Runs::default();
    let mut max_runs = Vec::with_capacity(200_000);
    let mut counts = [0u32; 256];
    let mut pre = Vec::with_capacity(900_000);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Ledger::default();
    let mut agg = InkStats::default();
    let mut combined = 0u32;
    let mut end_idx = 0usize;
    let mut out_pos = 0usize;

    let w_all = Instant::now();
    let c_all = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        coalesce_records(runs.records(), &mut max_runs, &mut counts);
        let c2 = thread_cpu_ns();
        let mut st = InkStats::default();
        ink.invert_pre_rle1(&max_runs, &counts, n, b.orig_ptr, &mut pre, Some(&mut st));
        let c3 = thread_cpu_ns();
        post.clear();
        mibz2::rle::unrle(&pre, &mut post, k).unwrap();
        let c4 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc);
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c5 = thread_cpu_ns();

        led.front_cpu += c1 - c0;
        led.coal_cpu += c2 - c1;
        led.inv_cpu += c3 - c2;
        led.unrle_cpu += c4 - c3;
        led.crc_cpu += c5 - c4;
        led.decoded_bytes += post.len();
        led.peak_scratch = led.peak_scratch.max(
            st.peak_scratch_bytes + max_runs.capacity() * 4 + pre.capacity() + post.capacity(),
        );
        agg.literals += st.literals;
        agg.copies += st.copies;

        combined = combined.rotate_left(1) ^ crc;
        if end_idx < stream_ends.len() && stream_ends[end_idx].0 == bi + 1 {
            assert_eq!(combined, stream_ends[end_idx].1);
            combined = 0;
            end_idx += 1;
        }
        if let Some(ref_all) = ref_bytes {
            assert_eq!(&post[..], &ref_all[out_pos..out_pos + post.len()]);
            out_pos += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - c_all;
    led.total_wall = w_all.elapsed().as_nanos() as u64;
    assert_eq!(combined, 0);
    (led, agg)
}

fn run_f1_compact<const SHIFT: usize>(
    blocks: &[Symbols],
    stream_ends: &[(usize, u32)],
    min_w: u32,
    ref_bytes: Option<&[u8]>,
    k: Kernels,
) -> Ledger {
    let mut ink = CompactInk::default();
    let mut runs = Runs::default();
    let mut max_runs = Vec::with_capacity(200_000);
    let mut counts = [0u32; 256];
    let mut pre = Vec::with_capacity(900_032);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Ledger::default();
    let mut combined = 0u32;
    let mut end_idx = 0usize;
    let mut out_pos = 0usize;

    let w_all = Instant::now();
    let c_all = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        coalesce_records(runs.records(), &mut max_runs, &mut counts);
        let c2 = thread_cpu_ns();
        let mut st = InkStats::default();
        let (s, e) = ink.invert_pre_rle1::<SHIFT, false>(
            &max_runs, &counts, n, b.orig_ptr, min_w, &mut pre, Some(&mut st),
        );
        let c3 = thread_cpu_ns();
        post.clear();
        mibz2::rle::unrle(&pre[s..e], &mut post, k).unwrap();
        let c4 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc);
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c5 = thread_cpu_ns();

        led.front_cpu += c1 - c0;
        led.coal_cpu += c2 - c1;
        led.inv_cpu += c3 - c2;
        led.unrle_cpu += c4 - c3;
        led.crc_cpu += c5 - c4;
        led.decoded_bytes += post.len();
        led.peak_scratch = led.peak_scratch.max(
            st.peak_scratch_bytes + max_runs.capacity() * 4 + pre.capacity() + post.capacity(),
        );

        combined = combined.rotate_left(1) ^ crc;
        if end_idx < stream_ends.len() && stream_ends[end_idx].0 == bi + 1 {
            assert_eq!(combined, stream_ends[end_idx].1);
            combined = 0;
            end_idx += 1;
        }
        if let Some(ref_all) = ref_bytes {
            assert_eq!(&post[..], &ref_all[out_pos..out_pos + post.len()]);
            out_pos += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - c_all;
    led.total_wall = w_all.elapsed().as_nanos() as u64;
    assert_eq!(combined, 0);
    led
}

fn run_f2_direct<const SHIFT: usize>(
    blocks: &[Symbols],
    stream_ends: &[(usize, u32)],
    min_w: u32,
    ref_bytes: Option<&[u8]>,
    k: Kernels,
    mut per_block_cpu: Option<&mut Vec<u64>>,
) -> Ledger {
    let mut ink = CompactInk::default();
    let mut runs = Runs::default();
    let mut max_runs = Vec::with_capacity(200_000);
    let mut counts = [0u32; 256];
    let mut diag = DiagonalScratch::default();
    let mut cert = CertResult::default();
    let mut post_guard = Vec::with_capacity(950_032);
    let mut led = Ledger::default();
    let mut combined = 0u32;
    let mut end_idx = 0usize;
    let mut out_pos = 0usize;

    let w_all = Instant::now();
    let c_all = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        coalesce_records(runs.records(), &mut max_runs, &mut counts);
        let c2 = thread_cpu_ns();
        let mut st = InkStats::default();
        let (s, e) = ink
            .invert_direct_rle1::<SHIFT, false>(
                &max_runs, &counts, n, b.orig_ptr, min_w, &mut diag, &mut cert, &mut post_guard, k,
                Some(&mut st),
            )
            .unwrap();
        let c3 = thread_cpu_ns();
        let post = &post_guard[s..e];
        let crc = mibz2::crc::crc32(post, k);
        assert_eq!(crc, b.crc);
        led.fold = fold_u64(led.fold, std::hint::black_box(post));
        let c4 = thread_cpu_ns();

        led.front_cpu += c1 - c0;
        led.coal_cpu += c2 - c1;
        led.inv_cpu += c3 - c2;
        led.crc_cpu += c4 - c3;
        led.decoded_bytes += post.len();
        if cert.certified {
            led.direct_blocks += 1;
        }
        led.peak_scratch = led
            .peak_scratch
            .max(st.peak_scratch_bytes + max_runs.capacity() * 4 + post_guard.capacity());
        if let Some(v) = per_block_cpu.as_deref_mut() {
            v[bi] = c4 - c0;
        }

        combined = combined.rotate_left(1) ^ crc;
        if end_idx < stream_ends.len() && stream_ends[end_idx].0 == bi + 1 {
            assert_eq!(combined, stream_ends[end_idx].1);
            combined = 0;
            end_idx += 1;
        }
        if let Some(ref_all) = ref_bytes {
            assert_eq!(post, &ref_all[out_pos..out_pos + post.len()]);
            out_pos += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - c_all;
    led.total_wall = w_all.elapsed().as_nanos() as u64;
    assert_eq!(combined, 0);
    led
}

fn run_f3_4lane<const SHIFT: usize, const DIRECT: bool, const TIME_STAGES: bool>(
    blocks: &[Symbols],
    stream_ends: &[(usize, u32)],
    h: u32,
    ref_bytes: Option<&[u8]>,
    k: Kernels,
    mut per_block_cpu: Option<&mut Vec<u64>>,
) -> (Ledger, FastHStats) {
    let mut eng = FastFirstUseH::new();
    let mut runs = Runs::default();
    let mut max_runs = Vec::with_capacity(200_000);
    let mut counts = [0u32; 256];
    let mut diag = DiagonalScratch::default();
    let mut cert = CertResult::default();
    let mut pre = Vec::with_capacity(900_000);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Ledger::default();
    let mut agg = FastHStats::default();
    let mut combined = 0u32;
    let mut end_idx = 0usize;
    let mut out_pos = 0usize;

    let w_all = Instant::now();
    let c_all = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        coalesce_records(runs.records(), &mut max_runs, &mut counts);
        let c2 = thread_cpu_ns();
        if DIRECT {
            eng.invert_direct_rle1::<SHIFT, TIME_STAGES>(
                &max_runs, &counts, n, b.orig_ptr, h, &mut diag, &mut cert, &mut post, k,
                Some(&mut agg),
            )
            .unwrap();
        } else {
            eng.invert_pre_rle1::<SHIFT, TIME_STAGES>(
                &max_runs, &counts, n, b.orig_ptr, h, &mut pre, Some(&mut agg),
            );
        }
        let c3 = thread_cpu_ns();
        if !DIRECT {
            post.clear();
            mibz2::rle::unrle(&pre, &mut post, k).unwrap();
        }
        let c4 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc, "F3(h={h},direct={DIRECT}) CRC mismatch block {bi}");
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c5 = thread_cpu_ns();

        led.front_cpu += c1 - c0;
        led.coal_cpu += c2 - c1;
        led.inv_cpu += c3 - c2;
        led.unrle_cpu += c4 - c3;
        led.crc_cpu += c5 - c4;
        led.decoded_bytes += post.len();
        led.peak_scratch = led.peak_scratch.max(
            agg.peak_scratch_bytes
                + max_runs.capacity() * 4
                + if DIRECT { post.capacity() } else { pre.capacity() + post.capacity() },
        );
        if let Some(v) = per_block_cpu.as_deref_mut() {
            v[bi] = c5 - c0;
        }

        combined = combined.rotate_left(1) ^ crc;
        if end_idx < stream_ends.len() && stream_ends[end_idx].0 == bi + 1 {
            assert_eq!(combined, stream_ends[end_idx].1);
            combined = 0;
            end_idx += 1;
        }
        if let Some(ref_all) = ref_bytes {
            assert_eq!(
                &post[..],
                &ref_all[out_pos..out_pos + post.len()],
                "F3(h={h},direct={DIRECT}) byte mismatch block {bi}"
            );
            out_pos += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - c_all;
    led.total_wall = w_all.elapsed().as_nanos() as u64;
    led.direct_blocks = agg.direct_rle1_blocks;
    assert_eq!(combined, 0);
    (led, agg)
}

fn measure_diag_cert_cpu(blocks: &[Symbols], k: Kernels) -> (u64, usize, usize, usize) {
    let mut runs = Runs::default();
    let mut max_runs = Vec::with_capacity(200_000);
    let mut counts = [0u32; 256];
    let mut diag = DiagonalScratch::default();
    let mut cert = CertResult::default();
    let mut cert_cpu = 0u64;
    let mut cert_ok = 0usize;
    let mut total_cand = 0usize;
    let mut total_diags = 0usize;
    for b in blocks {
        let n = front(b, &mut runs, k).unwrap();
        coalesce_records(runs.records(), &mut max_runs, &mut counts);
        let c0 = thread_cpu_ns();
        certify_counts(&max_runs, &counts, n, b.orig_ptr, &mut diag, &mut cert);
        cert_cpu += thread_cpu_ns() - c0;
        if cert.certified {
            cert_ok += 1;
        }
        total_cand += cert.candidates;
        total_diags += cert.diagonals;
    }
    (cert_cpu, cert_ok, total_cand, total_diags)
}

fn median_u64(v: &mut [u64]) -> u64 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn print_cpu_ledger(name: &str, rounds: &[Ledger], b0_med_cpu: f64) {
    let mut tc: Vec<u64> = rounds.iter().map(|r| r.total_cpu).collect();
    let mut tw: Vec<u64> = rounds.iter().map(|r| r.total_wall).collect();
    let mut fr: Vec<u64> = rounds.iter().map(|r| r.front_cpu).collect();
    let mut co: Vec<u64> = rounds.iter().map(|r| r.coal_cpu).collect();
    let mut inv: Vec<u64> = rounds.iter().map(|r| r.inv_cpu).collect();
    let mut unr: Vec<u64> = rounds.iter().map(|r| r.unrle_cpu).collect();
    let mut crc: Vec<u64> = rounds.iter().map(|r| r.crc_cpu).collect();
    let min_c = *tc.iter().min().unwrap() as f64 / 1e6;
    let max_c = *tc.iter().max().unwrap() as f64 / 1e6;
    let med_c = median_u64(&mut tc) as f64 / 1e6;
    let med_w = median_u64(&mut tw) as f64 / 1e6;
    let med_fr = median_u64(&mut fr) as f64 / 1e6;
    let med_co = median_u64(&mut co) as f64 / 1e6;
    let med_inv = median_u64(&mut inv) as f64 / 1e6;
    let med_unr = median_u64(&mut unr) as f64 / 1e6;
    let med_crc = median_u64(&mut crc) as f64 / 1e6;
    let ratio = med_c / b0_med_cpu;
    println!(
        "{name:<22} cpu={med_c:7.2}ms [{min_c:6.2}..{max_c:6.2}] ({ratio:4.2}x) wall={med_w:7.2}ms | fr={med_fr:5.1} coal={med_co:4.1} inv={med_inv:6.1} unrle={med_unr:4.1} crc={med_crc:4.1} | scratch={:.2}MB",
        rounds[0].peak_scratch as f64 / (1024.0 * 1024.0)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = args
        .get(1)
        .expect("usage: probe <wikidata.bz2> [census_out.tsv]");
    let census_out = args.get(2).cloned();
    let k = Kernels::detect();

    run_exhaustive_tests(k);

    let data = std::fs::read(bz2_path).expect("read bz2");
    let c_ref = thread_cpu_ns();
    let ref_decoded = mibz2::decode(&data).expect("mibz2::decode reference");
    let full_decode_cpu_ms = (thread_cpu_ns() - c_ref) as f64 / 1e6;
    assert_eq!(ref_decoded.len(), 209_700_196);

    let (blocks, stream_ends, scan_cpu_ns, scan_wall) = scan_blocks(&data);
    assert_eq!(blocks.len(), 431);
    println!(
        "CORPUS blocks={} decoded_bytes={} scan_cpu_ms={:.2} scan_wall_ms={:.2} full_mibz2_decode_1T_cpu_ms={:.2}",
        blocks.len(),
        ref_decoded.len(),
        scan_cpu_ns as f64 / 1e6,
        scan_wall.as_secs_f64() * 1e3,
        full_decode_cpu_ms
    );

    // Warm-up + full byte-exact parity verification across ALL 9 arms!
    let b0_w = run_b0_open(&blocks, &stream_ends, Some(&ref_decoded), k, None);
    let (b1_w, _) = run_b1_ref(&blocks, &stream_ends, Some(&ref_decoded), k);
    let f1_w = run_f1_compact::<5>(&blocks, &stream_ends, 2, Some(&ref_decoded), k);
    let f2_w = run_f2_direct::<5>(&blocks, &stream_ends, 2, Some(&ref_decoded), k, None);
    let (f3_8_w, st_f3_8) =
        run_f3_4lane::<6, false, true>(&blocks, &stream_ends, 8, Some(&ref_decoded), k, None);
    let (f3_16_w, st_f3_16) =
        run_f3_4lane::<6, false, true>(&blocks, &stream_ends, 16, Some(&ref_decoded), k, None);
    let (f3_32_w, st_f3_32) =
        run_f3_4lane::<6, false, true>(&blocks, &stream_ends, 32, Some(&ref_decoded), k, None);
    let (f3d_8_w, st_f3d_8) =
        run_f3_4lane::<6, true, true>(&blocks, &stream_ends, 8, Some(&ref_decoded), k, None);
    let (f3d_16_w, st_f3d_16) =
        run_f3_4lane::<6, true, true>(&blocks, &stream_ends, 16, Some(&ref_decoded), k, None);

    for (lbl, f) in [
        ("B1", b1_w.fold),
        ("F1", f1_w.fold),
        ("F2", f2_w.fold),
        ("F3_8", f3_8_w.fold),
        ("F3_16", f3_16_w.fold),
        ("F3_32", f3_32_w.fold),
        ("F3D_8", f3d_8_w.fold),
        ("F3D_16", f3d_16_w.fold),
    ] {
        assert_eq!(b0_w.fold, f, "fold mismatch on {lbl}");
    }

    let (diag_cpu_ns, cert_ok, total_cand, total_diags) = measure_diag_cert_cpu(&blocks, k);
    println!(
        "PARITY_ALL_9_ARMS_PASS fold={} certified={}/431 candidates={} diagonals={} diag_cert_cpu_ms={:.2}",
        b0_w.fold, cert_ok, total_cand, total_diags, diag_cpu_ns as f64 / 1e6
    );

    println!("\n=== F3 FIRST-USE 4-LANE INTERNAL CPU STAGE BREAKDOWN (WARM-UP PASS) ===");
    for (lbl, st) in [
        ("F3_4lane_h8", st_f3_8),
        ("F3_4lane_h16", st_f3_16),
        ("F3_4lane_h32", st_f3_32),
        ("F3D_direct_h8", st_f3d_8),
        ("F3D_direct_h16", st_f3d_16),
    ] {
        println!(
            "{lbl:<16} m={:8} strips={:7} bands={:7} pool={:5.2}MB 4lane={:3}/431 direct={:3}/431 | cert={:5.1} setup={:5.1} acq={:5.1} tbl={:5.1} emit={:5.1} ms",
            st.m, st.strips, st.bands, st.pool_bytes as f64 / 1e6,
            st.four_lane_blocks, st.direct_rle1_blocks,
            st.cert_ns as f64 / 1e6, st.setup_ns as f64 / 1e6,
            st.acq_ns as f64 / 1e6, st.table_ns as f64 / 1e6, st.emit_ns as f64 / 1e6
        );
    }

    // 5 interleaved paired rounds across all key arms (measuring exact CPU time AND wall time!)
    println!("\n=== 5 INTERLEAVED PAIRED ROUNDS (EXACT THREAD CPU MS, 431 WIKIDATA BLOCKS) ===");
    let mut r_b0 = Vec::new();
    let mut r_b1 = Vec::new();
    let mut r_f1 = Vec::new();
    let mut r_f2 = Vec::new();
    let mut r_f3_8 = Vec::new();
    let mut r_f3_16 = Vec::new();
    let mut r_f3_32 = Vec::new();
    let mut r_f3d_8 = Vec::new();
    let mut r_f3d_16 = Vec::new();

    for round in 0..5 {
        let b0 = run_b0_open(&blocks, &stream_ends, None, k, None);
        let (b1, _) = run_b1_ref(&blocks, &stream_ends, None, k);
        let f1 = run_f1_compact::<5>(&blocks, &stream_ends, 2, None, k);
        let f2 = run_f2_direct::<5>(&blocks, &stream_ends, 2, None, k, None);
        let (f3_8, _) = run_f3_4lane::<6, false, false>(&blocks, &stream_ends, 8, None, k, None);
        let (f3_16, _) = run_f3_4lane::<6, false, false>(&blocks, &stream_ends, 16, None, k, None);
        let (f3_32, _) = run_f3_4lane::<6, false, false>(&blocks, &stream_ends, 32, None, k, None);
        let (f3d_8, _) = run_f3_4lane::<6, true, false>(&blocks, &stream_ends, 8, None, k, None);
        let (f3d_16, _) = run_f3_4lane::<6, true, false>(&blocks, &stream_ends, 16, None, k, None);
        println!(
            "round {round} CPU_ms: B0={:.1} B1={:.1} F1={:.1} F2={:.1} | F3(h8)={:.1} F3(h16)={:.1} F3(h32)={:.1} | F3D(h8)={:.1} F3D(h16)={:.1}",
            b0.total_cpu as f64 / 1e6,
            b1.total_cpu as f64 / 1e6,
            f1.total_cpu as f64 / 1e6,
            f2.total_cpu as f64 / 1e6,
            f3_8.total_cpu as f64 / 1e6,
            f3_16.total_cpu as f64 / 1e6,
            f3_32.total_cpu as f64 / 1e6,
            f3d_8.total_cpu as f64 / 1e6,
            f3d_16.total_cpu as f64 / 1e6,
        );
        r_b0.push(b0);
        r_b1.push(b1);
        r_f1.push(f1);
        r_f2.push(f2);
        r_f3_8.push(f3_8);
        r_f3_16.push(f3_16);
        r_f3_32.push(f3_32);
        r_f3d_8.push(f3d_8);
        r_f3d_16.push(f3d_16);
    }

    let mut b0_cpus: Vec<u64> = r_b0.iter().map(|r| r.total_cpu).collect();
    let b0_med_cpu = median_u64(&mut b0_cpus) as f64 / 1e6;

    println!("\n=== COMPLETE ACQUISITION-TO-DELIVERY CPU LEDGER (MEDIAN OF 5 ROUNDS, 1T) ===");
    print_cpu_ledger("B0_open_paid", &r_b0, b0_med_cpu);
    print_cpu_ledger("B1_ref_firstuse_h0", &r_b1, b0_med_cpu);
    print_cpu_ledger("F1_compact_h0", &r_f1, b0_med_cpu);
    print_cpu_ledger("F2_direct_rle1_h0", &r_f2, b0_med_cpu);
    print_cpu_ledger("F3_4lane_h8", &r_f3_8, b0_med_cpu);
    print_cpu_ledger("F3_4lane_h16", &r_f3_16, b0_med_cpu);
    print_cpu_ledger("F3_4lane_h32", &r_f3_32, b0_med_cpu);
    print_cpu_ledger("F3D_direct_4lane_h8", &r_f3d_8, b0_med_cpu);
    print_cpu_ledger("F3D_direct_4lane_h16", &r_f3d_16, b0_med_cpu);

    // Per-block exact CPU-time census (3 runs median: B0 vs F2 vs F3_4lane_h16 vs F3D_direct_4lane_h16)
    let mut b0_blk = vec![vec![0u64; 431]; 3];
    let mut f2_blk = vec![vec![0u64; 431]; 3];
    let mut f3_blk = vec![vec![0u64; 431]; 3];
    let mut f3d_blk = vec![vec![0u64; 431]; 3];
    for r in 0..3 {
        run_b0_open(&blocks, &stream_ends, None, k, Some(&mut b0_blk[r]));
        run_f2_direct::<5>(&blocks, &stream_ends, 2, None, k, Some(&mut f2_blk[r]));
        run_f3_4lane::<6, false, false>(&blocks, &stream_ends, 16, None, k, Some(&mut f3_blk[r]));
        run_f3_4lane::<6, true, false>(&blocks, &stream_ends, 16, None, k, Some(&mut f3d_blk[r]));
    }

    let mut runs_tmp = Runs::default();
    let mut mr_tmp = Vec::new();
    let mut cnt_tmp = [0u32; 256];
    let (mut b0_sum, mut f2_sum, mut f3_sum, mut f3d_sum, mut oracle_sum) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut f2_wins, mut f3_wins, mut f3d_wins) = (0usize, 0usize, 0usize);
    let (mut f3_win_bytes, mut f3d_win_bytes) = (0usize, 0usize);
    let mut census = String::from(
        "block\tn\truns\tmean_w\tthick_gt16_share\tb0_cpu_ns\tf2_cpu_ns\tf3_h16_cpu_ns\tf3d_h16_cpu_ns\tratio_f3_b0\tratio_f3d_b0\n",
    );

    for bi in 0..431 {
        let n = front(&blocks[bi], &mut runs_tmp, k).unwrap();
        coalesce_records(runs_tmp.records(), &mut mr_tmp, &mut cnt_tmp);
        let nr = mr_tmp.len();
        let thick16: usize = mr_tmp
            .iter()
            .map(|&r| {
                let w = (r >> 8) as usize;
                if w > 16 { w } else { 0 }
            })
            .sum();
        let mut a0 = [b0_blk[0][bi], b0_blk[1][bi], b0_blk[2][bi]];
        let mut a2 = [f2_blk[0][bi], f2_blk[1][bi], f2_blk[2][bi]];
        let mut a3 = [f3_blk[0][bi], f3_blk[1][bi], f3_blk[2][bi]];
        let mut a3d = [f3d_blk[0][bi], f3d_blk[1][bi], f3d_blk[2][bi]];
        let m0 = median_u64(&mut a0);
        let m2 = median_u64(&mut a2);
        let m3 = median_u64(&mut a3);
        let m3d = median_u64(&mut a3d);
        b0_sum += m0;
        f2_sum += m2;
        f3_sum += m3;
        f3d_sum += m3d;
        oracle_sum += m0.min(m2).min(m3).min(m3d);
        if m2 < m0 { f2_wins += 1; }
        if m3 < m0 { f3_wins += 1; f3_win_bytes += n; }
        if m3d < m0 { f3d_wins += 1; f3d_win_bytes += n; }
        census.push_str(&format!(
            "{bi}\t{n}\t{nr}\t{:.2}\t{:.4}\t{m0}\t{m2}\t{m3}\t{m3d}\t{:.3}\t{:.3}\n",
            if nr > 0 { n as f64 / nr as f64 } else { 0.0 },
            if n > 0 { thick16 as f64 / n as f64 } else { 0.0 },
            m3 as f64 / m0.max(1) as f64,
            m3d as f64 / m0.max(1) as f64,
        ));
    }

    println!(
        "\n=== PER-BLOCK EXACT CPU-TIME HYBRID CEILING (MEDIAN OF 3) ===\nF2_wins={f2_wins}/431 | F3_h16_wins={f3_wins}/431 ({:.1}% B) | F3D_h16_wins={f3d_wins}/431 ({:.1}% B)\nSums CPU_ms: B0={:.2} F2={:.2} F3_h16={:.2} F3D_h16={:.2} | Oracle_Hybrid={:.2} ({:+.2}% vs B0)",
        100.0 * f3_win_bytes as f64 / 209_706_557.0,
        100.0 * f3d_win_bytes as f64 / 209_706_557.0,
        b0_sum as f64 / 1e6,
        f2_sum as f64 / 1e6,
        f3_sum as f64 / 1e6,
        f3d_sum as f64 / 1e6,
        oracle_sum as f64 / 1e6,
        100.0 * (oracle_sum as f64 / b0_sum as f64 - 1.0),
    );

    if let Some(path) = census_out {
        std::fs::write(&path, census).expect("write census tsv");
        println!("Wrote CPU-time per-block census to {path}");
    }
}
