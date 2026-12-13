#![forbid(unsafe_code)]
#![allow(dead_code)]

mod counts;
mod crc_combine;
mod csrf;
mod fused_endpoint;

use crc_combine::fold_contiguous;
use csrf::CsrfError;
use fused_endpoint::{median_f64, thread_cpu_ns, EmitMode, FusedEndpointWorker, FusedStats};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells},
    crc, mtf, rle, runs, Kernels,
};
use std::{sync::mpsc::sync_channel, time::Instant};

struct BlockRaw {
    syms: Symbols,
    stream_end_crc: Option<u32>,
}

fn scan_all_blocks(data: &[u8]) -> (Vec<BlockRaw>, f64) {
    let t0 = Instant::now();
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => blocks.push(BlockRaw {
                    syms: b,
                    stream_end_crc: None,
                }),
                Item::End(stream_crc) => {
                    if let Some(last) = blocks.last_mut() {
                        last.stream_end_crc = Some(stream_crc);
                    }
                    break;
                }
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, t0.elapsed().as_secs_f64() * 1e3)
}

fn bwt_from_text(text: &[u8]) -> (Vec<u8>, [u32; 256], Vec<u16>, u32) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    let mut orig_ptr = 0u32;
    for (row, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = row as u32;
        }
        let b = text[(rot + n - 1) % n];
        l.push(b);
        counts[b as usize] += 1;
    }
    let mut records = Vec::new();
    let mut i = 0usize;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        let mut left = j - i;
        while left > 0 {
            let chunk = left.min(127);
            records.push((u16::from(b) << 8) | (chunk as u16));
            left -= chunk;
        }
        i = j;
    }
    (l, counts, records, orig_ptr)
}

fn verify_exhaustive_short_words(k: Kernels) {
    let mut worker = FusedEndpointWorker::new();
    let mut stats = FusedStats::default();
    let mut checked = 0usize;
    let mut malformed = 0usize;
    let mut expanded_cases = 0usize;
    let mut suppressed_cases = 0usize;

    for (alphabet, max_n) in [(&[0u8, 1, 2, 4][..], 7usize), (&[0u8, 1][..], 13usize)] {
        let base = alphabet.len();
        for n in 1..=max_n {
            let total = base.pow(n as u32);
            for mut code in 0..total {
                let mut text = Vec::with_capacity(n);
                for _ in 0..n {
                    text.push(alphabet[code % base]);
                    code /= base;
                }
                let (_l, counts, records, orig_ptr) = bwt_from_text(&text);
                let mut ref_out = Vec::new();
                let ref_res = rle::unrle_scalar(&text, &mut ref_out, 0);

                match ref_res {
                    Err(_) => {
                        malformed += 1;
                        for mode in [EmitMode::CsrfSeg, EmitMode::CsrfL1Slab] {
                            let r1 = worker.decode_from_runs(
                                &records,
                                Some(&counts),
                                n as u32,
                                orig_ptr,
                                0,
                                k,
                                mode,
                                false,
                                &mut stats,
                                false,
                            );
                            assert_eq!(r1.unwrap_err(), CsrfError::TruncatedRle1);
                            let r2 = worker.decode_from_runs(
                                &records,
                                Some(&counts),
                                n as u32,
                                orig_ptr,
                                0,
                                k,
                                mode,
                                true,
                                &mut stats,
                                false,
                            );
                            assert_eq!(r2.unwrap_err(), CsrfError::TruncatedRle1);
                        }
                    }
                    Ok(()) => {
                        let ref_crc = crc::crc32(&ref_out, k);
                        let ref_fold = fold_contiguous(0, &ref_out);
                        if ref_out.len() != n {
                            expanded_cases += 1;
                        }
                        for (mode, force_open) in [
                            (EmitMode::CsrfSeg, false),
                            (EmitMode::CsrfSeg, true),
                            (EmitMode::CsrfL1Slab, true),
                        ] {
                            let prev_sup = stats.suppressed_counts;
                            let exp = worker
                                .decode_from_runs(
                                    &records,
                                    Some(&counts),
                                    n as u32,
                                    orig_ptr,
                                    ref_crc,
                                    k,
                                    mode,
                                    force_open,
                                    &mut stats,
                                    false,
                                )
                                .unwrap_or_else(|e| panic!("failed on {text:?}: {e:?}"));
                            assert_eq!(exp, ref_out.len());
                            assert_eq!(worker.deliver_slice_fold(0), ref_fold);
                            worker.scatter_contiguous(exp);
                            assert_eq!(worker.contig_out, ref_out);
                            if stats.suppressed_counts > prev_sup {
                                suppressed_cases += 1;
                            }
                        }
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(malformed > 0 && expanded_cases > 0 && suppressed_cases > 0);
    println!(
        "PHASE2_EXHAUSTIVE PASS: words={checked} malformed={malformed} expanded_or_shrunk={expanded_cases} overlap_suppressions={suppressed_cases}"
    );
}

fn verify_adversarial_thick_strip_blocks(k: Kernels) {
    let mut worker = FusedEndpointWorker::new();
    let mut stats = FusedStats::default();

    // Build repetitive blocks (> 4096 B) so Open thick strips (w > 16) are heavily populated AND
    // contain: (a) single count inside thick strip, (b) multiple counts inside the SAME thick
    // excursion word (e.g., "AAAA\x03BBBB\x00CCCC\x05" repeated 40x -> thick strip of width 40!),
    // (c) overlapping "AAAAA\x02" and "AAAA\xFF", (d) primary inside AAAA, (e) truncated tail!
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();

    // Case 1: Multi-count thick excursion word repeated 50x + varying suffixes
    {
        let mut t = Vec::new();
        for i in 0..50u8 {
            t.extend_from_slice(b"PRE_AAAA");
            t.push(i % 7); // count byte
            t.extend_from_slice(b"BBBB");
            t.push(0); // zero count
            t.extend_from_slice(b"CCCCC"); // 5-run -> count = 'C' (67)
            t.extend_from_slice(b"_MID_");
            t.push(b'0' + (i % 10));
            t.push(b'a' + (i / 10));
            t.extend_from_slice(b"ZZZZ");
            t.push(if i == 25 { 255 } else { 3 });
        }
        cases.push(("multi_count_thick_excursion", t));
    }

    // Case 2: Dense overlapping chains AAAAA... inside repeated thick motifs
    {
        let mut t = Vec::new();
        for i in 0..40u8 {
            t.extend_from_slice(b"AAAAAAAAA"); // 9 A's: AAAA + 'A'(65) + AAAA (suppressed/accepted)
            t.push(i % 5);
            t.extend_from_slice(b"XYZW_AAAA");
            t.push(0);
            t.extend_from_slice(b"AAAA");
            t.push(2);
            t.extend_from_slice(&[b'K', b'0' + (i % 10), b'A' + (i % 26)]);
        }
        cases.push(("overlapping_thick_boundary", t));
    }

    // Case 3: Primary directly at start of AAAA (cyclic wrap) and truncated RLE1 tail
    {
        let mut t = Vec::new();
        t.extend_from_slice(b"AAAA\x04");
        for i in 0..40u8 {
            t.extend_from_slice(b"BLOCK_MOTIF_QQQQ\x02_END_");
            t.push(b'a' + (i % 26));
            t.push(b'0' + (i % 10));
        }
        t.extend_from_slice(b"AAAA"); // truncated RLE1 tail!
        cases.push(("truncated_tail_with_thick_strips", t));
    }

    // Case 4: Primary on a count byte (rotated so text starts with count byte? No, starts with "AAAA\x00" and ends with "BBBB\x01")
    {
        let mut t = Vec::new();
        for i in 0..60u8 {
            t.extend_from_slice(b"TAG_DDDD\x00EEEE\x01FFFF\x04_");
            t.push(b'0' + (i % 10));
            t.push(b'a' + (i % 26));
        }
        cases.push(("zero_and_small_counts_thick", t));
    }

    for (name, text) in &cases {
        let (_l, _counts, records, orig_ptr) = bwt_from_text(text);
        let mut ref_out = Vec::new();
        let ref_res = rle::unrle_scalar(text, &mut ref_out, 0);
        let prev_thick = stats.thick_cands;
        let prev_multi = stats.multi_count_words;
        match ref_res {
            Err(_) => {
                for mode in [EmitMode::CsrfSeg, EmitMode::CsrfL1Slab] {
                    let r = worker.decode_from_runs(
                        &records,
                        None,
                        text.len() as u32,
                        orig_ptr,
                        0,
                        k,
                        mode,
                        true,
                        &mut stats,
                        false,
                    );
                    assert_eq!(
                        r.unwrap_err(),
                        CsrfError::TruncatedRle1,
                        "adversarial {name} missed TruncatedRle1"
                    );
                }
            }
            Ok(()) => {
                let ref_crc = crc::crc32(&ref_out, k);
                let ref_fold = fold_contiguous(0, &ref_out);
                for mode in [EmitMode::CsrfSeg, EmitMode::CsrfL1Slab] {
                    let exp = worker
                        .decode_from_runs(
                            &records,
                            None,
                            text.len() as u32,
                            orig_ptr,
                            ref_crc,
                            k,
                            mode,
                            true,
                            &mut stats,
                            false,
                        )
                        .unwrap_or_else(|e| panic!("adversarial {name} failed: {e:?}"));
                    assert_eq!(exp, ref_out.len(), "len mismatch on {name}");
                    assert_eq!(
                        worker.deliver_slice_fold(0),
                        ref_fold,
                        "fold mismatch on {name}"
                    );
                    worker.scatter_contiguous(exp);
                    assert_eq!(worker.contig_out, ref_out, "bytes mismatch on {name}");
                }
            }
        }
        println!(
            "  ADVERSARIAL {name}: len={} thick_cands_hit={} multi_count_words_hit={} max_hops={}",
            text.len(),
            stats.thick_cands - prev_thick,
            stats.multi_count_words - prev_multi,
            stats.max_thick_hops
        );
    }
    assert!(
        stats.thick_cands > 0,
        "must exercise thick-strip count candidates!"
    );
    assert!(
        stats.multi_count_words > 0,
        "must exercise multi-count thick excursion words!"
    );
    println!(
        "PHASE2_ADVERSARIAL PASS (thick_cands={}, multi_count_words={}, max_hops={})",
        stats.thick_cands, stats.multi_count_words, stats.max_thick_hops
    );
}

struct PreparedBlock {
    syms: Symbols,
    stream_end_crc: Option<u32>,
    is_runs: bool,
    is_open: bool,
    records: Vec<u16>,
    counts: [u32; 256],
    l_col: Vec<u8>,
    n: u32,
    expected_crc: u32,
    expected_len: usize,
    expected_fold: u64,
}

fn run_high_count_density_stress(k: Kernels) {
    println!("\n=== PART 4: HIGH-COUNT-DENSITY SYNTHETIC STRESS SWEEP (500 KiB Open-admissible blocks) ===");
    println!("Density%   Raw_B    Exp_B  Counts  ThickC  MultiW  Shipped_ms  DenseCtrl_ms  CsrfSeg_ms  CsrfL1_ms  Seg/Ship  L1/Ship");

    let mut ship_open = OpenCells::default();
    let mut fused = FusedEndpointWorker::new();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut r_obj = runs::Runs::default();
    let _ = &mut r_obj;

    // Generate 500 KiB repetitive-motif blocks with controlled count-site density.
    // Note: use `FusedEndpointWorker::decode_open_dense_ctrl` + `rle::unrle` + `crc32` + `fold`
    // and compare directly against `CsrfSeg` and `CsrfL1Slab` (and shipped `OpenCells::invert`).
    for &density_bps in &[5usize, 25, 100, 250, 500] {
        // Build a 120 KiB compressible block with `density_bps / 10000` count-site fraction.
        let n_target = 120_000usize;
        let mut text = Vec::with_capacity(n_target + 64);
        let mut rng = 0x1234_5678_9ABC_DEF0u64 ^ (density_bps as u64);
        let motifs: [&[u8]; 8] = [
            b"{\"id\":\"Q12345\",\"type\":\"item\",\"labels\":",
            b"{\"en\":{\"language\":\"en\",\"value\":\"Alpha",
            b"\"},\"de\":{\"language\":\"de\",\"value\":\"Beta",
            b"\"}},\"descriptions\":{\"fr\":\"Gamma_Delta",
            b"\"},\"claims\":{\"P31\":[{\"mainsnak\":{\"snak",
            b"type\":\"value\",\"property\":\"P31\",\"dataval",
            b"ue\":{\"value\":{\"entity-type\":\"item\",\"nu",
            b"meric-id\":5},\"type\":\"wikibase-entityid\"}}",
        ];
        let mut step = 0usize;
        while text.len() < n_target {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let m = motifs[((rng >> 32) as usize) & 7];
            text.extend_from_slice(m);
            text.push(b'0' + ((step % 10) as u8));
            step += 1;
            // Inject an RLE1 run `aaaa + count` with probability `density_bps / 10000` per byte (~40 bytes/step)
            let p_step = (density_bps * m.len()) / 10_000;
            let roll = ((rng >> 16) as usize) % 10_000;
            if roll < density_bps * m.len() {
                let rep = b'A' + (((rng >> 48) as u8) % 8);
                let cnt = ((rng >> 24) as u8) % 5; // small counts (0..4) keep expanded_len ~ raw_len
                text.extend_from_slice(&[rep, rep, rep, rep, cnt]);
            }
            let _ = p_step;
        }
        text.truncate(n_target);
        // Ensure valid non-truncated tail
        text.extend_from_slice(b"END!");

        let (l_col, counts, records, orig_ptr) = bwt_from_text(&text);
        let n = text.len() as u32;
        let mut ref_out = Vec::new();
        rle::unrle(&text, &mut ref_out, k).unwrap();
        let ref_crc = crc::crc32(&ref_out, k);
        let ref_fold = fold_contiguous(0, &ref_out);

        let mut st = FusedStats::default();
        let exp = fused
            .decode_from_runs(
                &records,
                Some(&counts),
                n,
                orig_ptr,
                ref_crc,
                k,
                EmitMode::CsrfSeg,
                true,
                &mut st,
                false,
            )
            .unwrap();
        assert_eq!(exp, ref_out.len());
        assert_eq!(fused.deliver_slice_fold(0), ref_fold);

        const REPS: usize = 9;
        let mut t_ship = Vec::with_capacity(REPS);
        let mut t_ctrl = Vec::with_capacity(REPS);
        let mut t_seg = Vec::with_capacity(REPS);
        let mut t_l1 = Vec::with_capacity(REPS);
        for _ in 0..REPS {
            let c0 = thread_cpu_ns();
            pre.clear();
            out.clear();
            ship_open.invert(&l_col, &counts, orig_ptr, &mut pre);
            rle::unrle(&pre, &mut out, k).unwrap();
            assert_eq!(crc::crc32(&out, k), ref_crc);
            assert_eq!(fold_contiguous(0, std::hint::black_box(&out)), ref_fold);
            t_ship.push((thread_cpu_ns() - c0) as f64 / 1e6);

            let c1 = thread_cpu_ns();
            let mut s0 = FusedStats::default();
            pre.clear();
            out.clear();
            assert!(fused.decode_open_dense_ctrl(&records, n, orig_ptr, &mut pre, &mut s0, false));
            rle::unrle(&pre, &mut out, k).unwrap();
            assert_eq!(crc::crc32(&out, k), ref_crc);
            assert_eq!(fold_contiguous(0, std::hint::black_box(&out)), ref_fold);
            t_ctrl.push((thread_cpu_ns() - c1) as f64 / 1e6);

            let c2 = thread_cpu_ns();
            let mut s1 = FusedStats::default();
            let e1 = fused
                .decode_from_runs(
                    &records,
                    Some(&counts),
                    n,
                    orig_ptr,
                    ref_crc,
                    k,
                    EmitMode::CsrfSeg,
                    true,
                    &mut s1,
                    false,
                )
                .unwrap();
            assert_eq!(e1, ref_out.len());
            assert_eq!(std::hint::black_box(fused.deliver_slice_fold(0)), ref_fold);
            t_seg.push((thread_cpu_ns() - c2) as f64 / 1e6);

            let c3 = thread_cpu_ns();
            let mut s2 = FusedStats::default();
            let e2 = fused
                .decode_from_runs(
                    &records,
                    Some(&counts),
                    n,
                    orig_ptr,
                    ref_crc,
                    k,
                    EmitMode::CsrfL1Slab,
                    true,
                    &mut s2,
                    false,
                )
                .unwrap();
            assert_eq!(e2, ref_out.len());
            assert_eq!(std::hint::black_box(fused.deliver_slice_fold(0)), ref_fold);
            t_l1.push((thread_cpu_ns() - c3) as f64 / 1e6);
        }
        let ms_ship = median_f64(t_ship);
        let ms_ctrl = median_f64(t_ctrl);
        let ms_seg = median_f64(t_seg);
        let ms_l1 = median_f64(t_l1);
        println!(
            "{:7.3}%  {:7}  {:7}  {:6}  {:6}  {:6}  {:10.3}  {:12.3}  {:10.3}  {:9.3}  {:7.3}x  {:6.3}x",
            density_bps as f64 / 100.0,
            n,
            ref_out.len(),
            st.accepted_counts,
            st.thick_cands,
            st.multi_count_words,
            ms_ship,
            ms_ctrl,
            ms_seg,
            ms_l1,
            ms_seg / ms_ctrl,
            ms_l1 / ms_ctrl,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let corpus_path = args
        .get(2)
        .map(|s| s.as_str())
        .unwrap_or("target/wikidata.bz2");
    let k = Kernels::detect();
    println!("Kernels: avx2={} clmul={}", k.avx2(), k.clmul());

    crc_combine::self_test(k);
    println!("CRC_COMBINE_SELF_TEST PASS");

    if mode == "test" || mode == "all" {
        verify_exhaustive_short_words(k);
        verify_adversarial_thick_strip_blocks(k);
        if mode == "test" {
            return;
        }
    }

    let data = std::fs::read(corpus_path).expect("read corpus");
    let ref_decoded = mibz2::decode(&data).expect("mibz2::decode oracle");
    assert_eq!(ref_decoded.len(), 209_700_196);
    let (blocks, scan_ms) = scan_all_blocks(&data);
    assert_eq!(blocks.len(), 431);
    println!(
        "Loaded {} ({} B compressed, {} blocks, {} B decoded); scan={:.2} ms",
        corpus_path,
        data.len(),
        blocks.len(),
        ref_decoded.len(),
        scan_ms
    );

    // Prepare blocks + verify exact parity across ALL 431 blocks on ALL Phase 2 arms!
    let mut prepared = Vec::with_capacity(blocks.len());
    let mut open_inv = OpenCells::default();
    let mut r = runs::Runs::default();
    let mut fused = FusedEndpointWorker::new();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut off = 0usize;
    let mut ref_x1_fold = 0u64;
    let mut open_only_fold = 0u64;
    let mut open_block_count = 0usize;
    let mut parity_stats_seg = FusedStats::default();
    let mut parity_stats_l1 = FusedStats::default();
    let mut combined_crc = 0u32;

    for blk in blocks {
        let b = &blk.syms;
        pre.clear();
        out.clear();
        let is_runs = runs::takes_runs(b);
        let (records, counts, l_col, n) = if is_runs {
            let n = runs::front(b, &mut r, k).unwrap();
            let recs = r.records().to_vec();
            let mut c = [0u32; 256];
            for &rec in &recs {
                c[(rec >> 8) as usize] += u32::from(rec & 0xFF);
            }
            open_inv.invert_runs(&r, n, b.orig_ptr, &mut pre, k);
            (recs, c, Vec::new(), n as u32)
        } else {
            let mut l = Vec::new();
            let mut c = [0u32; 256];
            mtf::mtf(b, &mut l, &mut c, k).unwrap();
            let n = l.len() as u32;
            open_inv.invert(&l, &c, b.orig_ptr, &mut pre);
            (Vec::new(), c, l, n)
        };
        rle::unrle(&pre, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        assert_eq!(&out[..], &ref_decoded[off..off + out.len()]);
        combined_crc = combined_crc.rotate_left(1) ^ b.crc;
        if let Some(end) = blk.stream_end_crc {
            assert_eq!(combined_crc, end);
            combined_crc = 0;
        }
        let bf = fold_contiguous(0, &out);
        ref_x1_fold = fold_contiguous(ref_x1_fold, &out);

        let is_open =
            is_runs && fused_endpoint::open_cap(records.len(), n as usize, b.orig_ptr).is_some();
        if is_open {
            open_block_count += 1;
            open_only_fold = fold_contiguous(open_only_fold, &out);
            // Check FUSED-DENSE-CTRL parity
            let mut ctrl_pre = Vec::new();
            let mut ctrl_out = Vec::new();
            let mut cs = FusedStats::default();
            assert!(fused.decode_open_dense_ctrl(
                &records,
                n,
                b.orig_ptr,
                &mut ctrl_pre,
                &mut cs,
                false
            ));
            rle::unrle(&ctrl_pre, &mut ctrl_out, k).unwrap();
            assert_eq!(ctrl_out, out, "FUSED-DENSE-CTRL byte mismatch");
        }

        // Check FUSED-CSRF-SLICE-SEG and FUSED-CSRF-SLICE-L1 exact byte & fold parity
        for (mode, st) in [
            (EmitMode::CsrfSeg, &mut parity_stats_seg),
            (EmitMode::CsrfL1Slab, &mut parity_stats_l1),
        ] {
            let exp = if is_runs {
                fused
                    .decode_from_runs(
                        &records,
                        Some(&counts),
                        n,
                        b.orig_ptr,
                        b.crc,
                        k,
                        mode,
                        false,
                        st,
                        false,
                    )
                    .expect("CSRF decode_from_runs failed")
            } else {
                fused
                    .decode_from_column(&l_col, &counts, b.orig_ptr, b.crc, k, st)
                    .expect("CSRF decode_from_column failed")
            };
            assert_eq!(exp, out.len(), "expanded len mismatch");
            assert_eq!(fused.deliver_slice_fold(0), bf, "slice fold mismatch");
            fused.scatter_contiguous(exp);
            assert_eq!(fused.contig_out, out, "contiguous bytes mismatch");
        }

        off += out.len();
        prepared.push(PreparedBlock {
            expected_crc: b.crc,
            expected_len: out.len(),
            expected_fold: bf,
            syms: blk.syms,
            stream_end_crc: blk.stream_end_crc,
            is_runs,
            is_open,
            records,
            counts,
            l_col,
            n,
        });
    }
    assert_eq!(off, 209_700_196);
    assert_eq!(ref_x1_fold, 9775254206421024466);
    assert_eq!(ref_x1_fold.wrapping_mul(4), 2207528678264994632);
    let peak_scratch_kib = fused.peak_scratch_bytes() as f64 / 1024.0;
    println!(
        "WIKIDATA_431_PARITY PASS: x1_fold={} x4_fold={} open_blocks={} non_open_blocks={}",
        ref_x1_fold,
        ref_x1_fold.wrapping_mul(4),
        open_block_count,
        prepared.len() - open_block_count
    );
    println!(
        "FUSED_COUNT_ANATOMY (233 Open blocks): thin_cands={} thick_cands={} ({:.2}%) max_thick_hops={} multi_count_words={} avg_bytes_with_targets={:.2}/256",
        parity_stats_seg.thin_cands,
        parity_stats_seg.thick_cands,
        100.0 * parity_stats_seg.thick_cands as f64
            / (parity_stats_seg.thin_cands + parity_stats_seg.thick_cands).max(1) as f64,
        parity_stats_seg.max_thick_hops,
        parity_stats_seg.multi_count_words,
        parity_stats_seg.bytes_with_targets as f64 / open_block_count as f64,
    );
    println!(
        "FUSED_CSRF_SEGMENTS (431 blocks): total_segs={} total_pieces={} ({:.2} pieces/open-block) accepted={} suppressed={} ambig_seam={} worker_peak_scratch={:.1} KiB",
        parity_stats_seg.num_segments,
        parity_stats_seg.num_pieces,
        parity_stats_seg.num_pieces as f64 / open_block_count as f64,
        parity_stats_seg.accepted_counts,
        parity_stats_seg.suppressed_counts,
        parity_stats_seg.ambig_seam_counts,
        peak_scratch_kib,
    );

    // ========================================================================
    // PART 1: 1T SHUFFLED PAIRED BENCHMARK (1 warmup + 7 rounds, ALL 431 blocks)
    // Charging full MTF -> delivery AND separately post-MTF (from prepared Runs)
    // ========================================================================
    const ROUNDS: usize = 7;
    // Arms:
    // 0: SHIPPED-BASE-OPEN (from Symbols: MTF + OpenCells + unrle + crc32 + fold)
    // 1: FUSED-DENSE-CTRL (from Symbols: MTF + ported OutQ/endpoint/lanes + unrle + crc32 + fold)
    // 2: FUSED-CSRF-SLICE-SEG (PAID-HIST, from Symbols)
    // 3: FUSED-CSRF-SLICE-L1  (PAID-HIST, from Symbols)
    // 4: FUSED-CSRF-CONTIG-L1 (PAID-HIST, from Symbols)
    // 5: FUSED-CSRF-SLICE-SEG (FUSED-HIST, from Symbols + pre-paid MTF counts)
    // 6: FUSED-CSRF-SLICE-L1  (FUSED-HIST, from Symbols + pre-paid MTF counts)
    // 7: FUSED-CSRF-CONTIG-SEG (FUSED-HIST, from Symbols + pre-paid MTF counts)
    let arm_names = [
        "SHIPPED-BASE-OPEN",
        "FUSED-DENSE-CTRL",
        "CSRF-SEG-SLICE(paidH)",
        "CSRF-L1-SLICE(paidH)",
        "CSRF-L1-CONTIG(paidH)",
        "CSRF-SEG-SLICE(fusedH)",
        "CSRF-L1-SLICE(fusedH)",
        "CSRF-L1-CONTIG(fusedH)",
    ];
    let n_arms = arm_names.len();
    let mut cpu_full = vec![Vec::<f64>::with_capacity(ROUNDS); n_arms];
    let mut wall_full = vec![Vec::<f64>::with_capacity(ROUNDS); n_arms];
    let mut cpu_post_mtf = vec![Vec::<f64>::with_capacity(ROUNDS); n_arms];

    // Measure MTF-only thread CPU once per round (zero per-block /proc syscalls inside arm loops!)
    let mut mtf_cpu_rounds = Vec::<f64>::with_capacity(ROUNDS);
    let mut r_mtf = runs::Runs::default();
    let mut run_mtf_only = || -> f64 {
        let c0 = thread_cpu_ns();
        let mut tot_n = 0usize;
        for blk in &prepared {
            if blk.is_runs {
                tot_n += runs::front(&blk.syms, &mut r_mtf, k).unwrap();
            } else {
                let mut l = Vec::new();
                let mut c = [0u32; 256];
                mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                tot_n += l.len();
            }
        }
        std::hint::black_box(tot_n);
        thread_cpu_ns().saturating_sub(c0) as f64 / 1e6
    };

    let mut run_arm_1t = |arm: usize| -> (f64, f64) {
        let w0 = Instant::now();
        let c0 = thread_cpu_ns();
        let mut fold_acc = 0u64;
        let mut st = FusedStats::default();
        for blk in &prepared {
            match arm {
                0 => {
                    pre.clear();
                    out.clear();
                    if blk.is_runs {
                        let n = runs::front(&blk.syms, &mut r, k).unwrap();
                        open_inv.invert_runs(&r, n, blk.syms.orig_ptr, &mut pre, k);
                    } else {
                        let mut l = Vec::new();
                        let mut c = [0u32; 256];
                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                        open_inv.invert(&l, &c, blk.syms.orig_ptr, &mut pre);
                    }
                    rle::unrle(&pre, &mut out, k).unwrap();
                    assert_eq!(crc::crc32(&out, k), blk.expected_crc);
                    fold_acc = fold_contiguous(fold_acc, std::hint::black_box(&out));
                }
                1 => {
                    pre.clear();
                    out.clear();
                    if blk.is_runs {
                        let n = runs::front(&blk.syms, &mut r, k).unwrap();
                        let recs = r.records();
                        if !fused.decode_open_dense_ctrl(
                            recs,
                            n as u32,
                            blk.syms.orig_ptr,
                            &mut pre,
                            &mut st,
                            false,
                        ) {
                            open_inv.invert_runs(&r, n, blk.syms.orig_ptr, &mut pre, k);
                        }
                    } else {
                        let mut l = Vec::new();
                        let mut c = [0u32; 256];
                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                        open_inv.invert(&l, &c, blk.syms.orig_ptr, &mut pre);
                    }
                    rle::unrle(&pre, &mut out, k).unwrap();
                    assert_eq!(crc::crc32(&out, k), blk.expected_crc);
                    fold_acc = fold_contiguous(fold_acc, std::hint::black_box(&out));
                }
                2 | 3 | 4 | 5 | 6 | 7 => {
                    let (em, paid_hist, contig) = match arm {
                        2 => (EmitMode::CsrfSeg, true, false),
                        3 => (EmitMode::CsrfL1Slab, true, false),
                        4 => (EmitMode::CsrfL1Slab, true, true),
                        5 => (EmitMode::CsrfSeg, false, false),
                        6 => (EmitMode::CsrfL1Slab, false, false),
                        7 => (EmitMode::CsrfL1Slab, false, true),
                        _ => unreachable!(),
                    };
                    let exp = if blk.is_runs {
                        let n = runs::front(&blk.syms, &mut r, k).unwrap();
                        let recs = r.records();
                        let copt = if paid_hist { None } else { Some(&blk.counts) };
                        fused
                            .decode_from_runs(
                                recs,
                                copt,
                                n as u32,
                                blk.syms.orig_ptr,
                                blk.expected_crc,
                                k,
                                em,
                                false,
                                &mut st,
                                false,
                            )
                            .unwrap()
                    } else {
                        let mut l = Vec::new();
                        let mut c = [0u32; 256];
                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                        fused
                            .decode_from_column(
                                &l,
                                &c,
                                blk.syms.orig_ptr,
                                blk.expected_crc,
                                k,
                                &mut st,
                            )
                            .unwrap()
                    };
                    if contig {
                        fused.scatter_contiguous(exp);
                        fold_acc =
                            fold_contiguous(fold_acc, std::hint::black_box(&fused.contig_out));
                    } else {
                        fold_acc = std::hint::black_box(fused.deliver_slice_fold(fold_acc));
                    }
                }
                _ => unreachable!(),
            }
        }
        let cpu_ns = thread_cpu_ns().saturating_sub(c0);
        let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
        assert_eq!(fold_acc, ref_x1_fold);
        (cpu_ns as f64 / 1e6, wall_ms)
    };

    // Warmup 1 pass over all arms
    let _ = run_mtf_only();
    for arm in 0..n_arms {
        let _ = run_arm_1t(arm);
    }

    // 7 shuffled paired rounds
    let mut rng = 0xCAFE_BABE_1234_5678u64;
    for _round in 0..ROUNDS {
        let mtf_ms = run_mtf_only();
        mtf_cpu_rounds.push(mtf_ms);
        let mut order: Vec<usize> = (0..n_arms).collect();
        for i in (1..order.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = ((rng >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for arm in order {
            let (c_ms, w_ms) = run_arm_1t(arm);
            cpu_full[arm].push(c_ms);
            wall_full[arm].push(w_ms);
            cpu_post_mtf[arm].push((c_ms - mtf_ms).max(0.1));
        }
    }

    println!("\n=== PART 1: 1T SHUFFLED PAIRED BENCHMARK (431 blocks, 209.70 MB, 1 warmup + {ROUNDS} rounds; MTF_only_med={:.2} ms CPU) ===",
        median_f64(mtf_cpu_rounds.clone()));
    println!(
        "{:<25} {:>8} {:>8} {:>9} {:>24} {:>24}",
        "Arm", "Wall_ms", "CPU_ms", "PostMTF", "PostMTF / SHIPPED (wins)", "PostMTF / CTRL (wins)"
    );
    for arm in 0..n_arms {
        let w_med = median_f64(wall_full[arm].clone());
        let c_med = median_f64(cpu_full[arm].clone());
        let p_med = median_f64(cpu_post_mtf[arm].clone());
        let mut r_ship = Vec::with_capacity(ROUNDS);
        let mut r_ctrl = Vec::with_capacity(ROUNDS);
        let mut wins_ship = 0usize;
        let mut wins_ctrl = 0usize;
        for rd in 0..ROUNDS {
            let rs = cpu_post_mtf[arm][rd] / cpu_post_mtf[0][rd];
            let rc = cpu_post_mtf[arm][rd] / cpu_post_mtf[1][rd];
            if rs < 1.0 {
                wins_ship += 1;
            }
            if rc < 1.0 {
                wins_ctrl += 1;
            }
            r_ship.push(rs);
            r_ctrl.push(rc);
        }
        r_ship.sort_by(|a, b| a.total_cmp(b));
        r_ctrl.sort_by(|a, b| a.total_cmp(b));
        println!(
            "{:<25} {:8.2} {:8.2} {:9.2}  {:.4} [{:.4},{:.4}] ({}/7)  {:.4} [{:.4},{:.4}] ({}/7)",
            arm_names[arm],
            w_med,
            c_med,
            p_med,
            r_ship[ROUNDS / 2],
            r_ship[0],
            r_ship[ROUNDS - 1],
            wins_ship,
            r_ctrl[ROUNDS / 2],
            r_ctrl[0],
            r_ctrl[ROUNDS - 1],
            wins_ctrl,
        );
    }

    // ========================================================================
    // PART 2: EXACT SUB-STAGE BREAKDOWN (233 Open blocks, 5-rep avg, vDSO Instant)
    // ========================================================================
    {
        const S_REPS: usize = 5;
        let mut ship_mtf = 0u64;
        let mut ship_inv = 0u64;
        let mut ship_rle = 0u64;
        let mut ship_crc = 0u64;
        let mut ship_fold = 0u64;

        let mut ctrl_st = FusedStats::default();
        let mut ctrl_rle = 0u64;
        let mut ctrl_crc = 0u64;
        let mut ctrl_fold = 0u64;

        let mut seg_st_paid = FusedStats::default();
        let mut seg_fold_ns = 0u64;
        let mut seg_scat_ns = 0u64;
        let mut seg_cfold_ns = 0u64;

        let mut l1_st_paid = FusedStats::default();
        let mut l1_fold_ns = 0u64;

        for _ in 0..S_REPS {
            for blk in prepared.iter().filter(|b| b.is_open) {
                // Shipped
                pre.clear();
                out.clear();
                let t0 = Instant::now();
                let n = runs::front(&blk.syms, &mut r, k).unwrap();
                let t1 = Instant::now();
                open_inv.invert_runs(&r, n, blk.syms.orig_ptr, &mut pre, k);
                let t2 = Instant::now();
                rle::unrle(&pre, &mut out, k).unwrap();
                let t3 = Instant::now();
                assert_eq!(crc::crc32(&out, k), blk.expected_crc);
                let t4 = Instant::now();
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&out)),
                    blk.expected_fold
                );
                let t5 = Instant::now();
                ship_mtf += (t1 - t0).as_nanos() as u64;
                ship_inv += (t2 - t1).as_nanos() as u64;
                ship_rle += (t3 - t2).as_nanos() as u64;
                ship_crc += (t4 - t3).as_nanos() as u64;
                ship_fold += (t5 - t4).as_nanos() as u64;

                // Fused Dense Ctrl (from prepared records, exact stage split)
                pre.clear();
                out.clear();
                assert!(fused.decode_open_dense_ctrl(
                    &blk.records,
                    blk.n,
                    blk.syms.orig_ptr,
                    &mut pre,
                    &mut ctrl_st,
                    true
                ));
                let tc0 = Instant::now();
                rle::unrle(&pre, &mut out, k).unwrap();
                let tc1 = Instant::now();
                assert_eq!(crc::crc32(&out, k), blk.expected_crc);
                let tc2 = Instant::now();
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&out)),
                    blk.expected_fold
                );
                let tc3 = Instant::now();
                ctrl_rle += (tc1 - tc0).as_nanos() as u64;
                ctrl_crc += (tc2 - tc1).as_nanos() as u64;
                ctrl_fold += (tc3 - tc2).as_nanos() as u64;

                // Fused CSRF-SEG (paid-hist, exact stage split + slice_fold + scatter + contig_fold)
                let exp = fused
                    .decode_from_runs(
                        &blk.records,
                        None,
                        blk.n,
                        blk.syms.orig_ptr,
                        blk.expected_crc,
                        k,
                        EmitMode::CsrfSeg,
                        false,
                        &mut seg_st_paid,
                        true,
                    )
                    .unwrap();
                let ts0 = Instant::now();
                assert_eq!(
                    std::hint::black_box(fused.deliver_slice_fold(0)),
                    blk.expected_fold
                );
                let ts1 = Instant::now();
                fused.scatter_contiguous(exp);
                let ts2 = Instant::now();
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&fused.contig_out)),
                    blk.expected_fold
                );
                let ts3 = Instant::now();
                seg_fold_ns += (ts1 - ts0).as_nanos() as u64;
                seg_scat_ns += (ts2 - ts1).as_nanos() as u64;
                seg_cfold_ns += (ts3 - ts2).as_nanos() as u64;

                // Fused CSRF-L1 (paid-hist, exact stage split + slice_fold)
                let _exp2 = fused
                    .decode_from_runs(
                        &blk.records,
                        None,
                        blk.n,
                        blk.syms.orig_ptr,
                        blk.expected_crc,
                        k,
                        EmitMode::CsrfL1Slab,
                        false,
                        &mut l1_st_paid,
                        true,
                    )
                    .unwrap();
                let tl0 = Instant::now();
                assert_eq!(
                    std::hint::black_box(fused.deliver_slice_fold(0)),
                    blk.expected_fold
                );
                let tl1 = Instant::now();
                l1_fold_ns += (tl1 - tl0).as_nanos() as u64;
            }
        }
        let d = (S_REPS as f64) * 1e6;
        println!("\n=== PART 2: EXACT SUB-STAGE THREAD-CPU BREAKDOWN (233 Open blocks, {S_REPS}-rep avg, ms) ===");
        println!(
            "SHIPPED-BASE-OPEN : mtf={:6.2} | open_inv={:6.2} | unrle={:5.2} | crc={:5.2} | fold={:5.2} | postMTF={:6.2}",
            ship_mtf as f64 / d,
            ship_inv as f64 / d,
            ship_rle as f64 / d,
            ship_crc as f64 / d,
            ship_fold as f64 / d,
            (ship_inv + ship_rle + ship_crc + ship_fold) as f64 / d,
        );
        let ctrl_bld = ctrl_st.pass1_ns + ctrl_st.induce_ns + ctrl_st.wire_ns;
        println!(
            "FUSED-DENSE-CTRL  : pass1={:5.2} ind={:5.2} wire={:5.2} (bld={:6.2}) | emit={:6.2} | unrle={:5.2} crc={:5.2} fold={:5.2} | postMTF={:6.2}",
            ctrl_st.pass1_ns as f64 / d,
            ctrl_st.induce_ns as f64 / d,
            ctrl_st.wire_ns as f64 / d,
            ctrl_bld as f64 / d,
            ctrl_st.emit_ns as f64 / d,
            ctrl_rle as f64 / d,
            ctrl_crc as f64 / d,
            ctrl_fold as f64 / d,
            (ctrl_bld + ctrl_st.emit_ns + ctrl_rle + ctrl_crc + ctrl_fold) as f64 / d,
        );
        let seg_bld_fused = seg_st_paid.pass1_ns
            + seg_st_paid.targets_ns
            + seg_st_paid.induce_ns
            + seg_st_paid.wire_ns;
        let seg_bld_paid = seg_bld_fused + seg_st_paid.hist_ns;
        println!(
            "CSRF-SEG-SLICE    : hist={:5.2} pass1={:5.2} tgt={:5.2} ind={:5.2} wire={:5.2} (bld_f={:6.2} bld_p={:6.2}) | emit+crc={:6.2} set={:4.2} sfold={:5.2} | postMTF_f={:6.2} postMTF_p={:6.2}",
            seg_st_paid.hist_ns as f64 / d,
            seg_st_paid.pass1_ns as f64 / d,
            seg_st_paid.targets_ns as f64 / d,
            seg_st_paid.induce_ns as f64 / d,
            seg_st_paid.wire_ns as f64 / d,
            seg_bld_fused as f64 / d,
            seg_bld_paid as f64 / d,
            seg_st_paid.emit_ns as f64 / d,
            seg_st_paid.settle_ns as f64 / d,
            seg_fold_ns as f64 / d,
            (seg_bld_fused + seg_st_paid.emit_ns + seg_st_paid.settle_ns + seg_fold_ns) as f64 / d,
            (seg_bld_paid + seg_st_paid.emit_ns + seg_st_paid.settle_ns + seg_fold_ns) as f64 / d,
        );
        println!(
            "CSRF-SEG-CONTIG   : scatter={:5.2} cfold={:5.2} | postMTF_f={:6.2} postMTF_p={:6.2}",
            seg_scat_ns as f64 / d,
            seg_cfold_ns as f64 / d,
            (seg_bld_fused
                + seg_st_paid.emit_ns
                + seg_st_paid.settle_ns
                + seg_scat_ns
                + seg_cfold_ns) as f64
                / d,
            (seg_bld_paid
                + seg_st_paid.emit_ns
                + seg_st_paid.settle_ns
                + seg_scat_ns
                + seg_cfold_ns) as f64
                / d,
        );
        let l1_bld_fused =
            l1_st_paid.pass1_ns + l1_st_paid.targets_ns + l1_st_paid.induce_ns + l1_st_paid.wire_ns;
        let l1_bld_paid = l1_bld_fused + l1_st_paid.hist_ns;
        println!(
            "CSRF-L1-SLICE     : hist={:5.2} pass1={:5.2} tgt={:5.2} ind={:5.2} wire={:5.2} (bld_f={:6.2} bld_p={:6.2}) | emit+crc={:6.2} set={:4.2} sfold={:5.2} | postMTF_f={:6.2} postMTF_p={:6.2}",
            l1_st_paid.hist_ns as f64 / d,
            l1_st_paid.pass1_ns as f64 / d,
            l1_st_paid.targets_ns as f64 / d,
            l1_st_paid.induce_ns as f64 / d,
            l1_st_paid.wire_ns as f64 / d,
            l1_bld_fused as f64 / d,
            l1_bld_paid as f64 / d,
            l1_st_paid.emit_ns as f64 / d,
            l1_st_paid.settle_ns as f64 / d,
            l1_fold_ns as f64 / d,
            (l1_bld_fused + l1_st_paid.emit_ns + l1_st_paid.settle_ns + l1_fold_ns) as f64 / d,
            (l1_bld_paid + l1_st_paid.emit_ns + l1_st_paid.settle_ns + l1_fold_ns) as f64 / d,
        );
    }

    // ========================================================================
    // PART 3: 2T ORDERED-LOAN PIPELINE (2 workers x 2 reusable loans -> 1 ordered reader)
    // 1 warmup + 7 shuffled paired rounds, full MTF -> delivery!
    // ========================================================================
    {
        const W_CNT: usize = 2;
        let p_arms = [
            "2T SHIPPED-BASE-OPEN",
            "2T FUSED-DENSE-CTRL",
            "2T CSRF-SEG-SLICE(paidH)",
            "2T CSRF-SEG-SLICE(fusedH)",
            "2T CSRF-L1-SLICE(fusedH)",
            "2T CSRF-SEG-CONTIG(fusedH)",
        ];
        let mut p_wall = vec![Vec::<f64>::with_capacity(ROUNDS); p_arms.len()];

        enum LoanPayload {
            Contig(Vec<u8>),
            SliceLoan {
                frag_bufs: Vec<Vec<u8>>,
                ops: Vec<csrf::DeliveryOp>,
            },
        }

        let run_2t = |arm: usize| -> f64 {
            let t0 = Instant::now();
            let mut to_reader = Vec::with_capacity(W_CNT);
            let mut from_reader = Vec::with_capacity(W_CNT);
            let mut r_rx = Vec::with_capacity(W_CNT);
            let mut r_tx = Vec::with_capacity(W_CNT);
            for _ in 0..W_CNT {
                let (tx_w, rx_r) = sync_channel::<(usize, LoanPayload)>(2);
                let (tx_r, rx_w) = sync_channel::<LoanPayload>(2);
                // Pre-populate 2 reusable loans per worker!
                for _ in 0..2 {
                    let init = if arm == 2 || arm == 3 || arm == 4 {
                        LoanPayload::SliceLoan {
                            frag_bufs: (0..16).map(|_| Vec::with_capacity(65_536)).collect(),
                            ops: Vec::with_capacity(32),
                        }
                    } else {
                        LoanPayload::Contig(Vec::with_capacity(900_000))
                    };
                    tx_r.send(init).unwrap();
                }
                to_reader.push(tx_w);
                from_reader.push(rx_w);
                r_rx.push(rx_r);
                r_tx.push(tx_r);
            }

            let n_blocks = prepared.len();
            let pref = &prepared;
            let got_fold = std::thread::scope(|sc| {
                for wid in 0..W_CNT {
                    let tx = to_reader.remove(0);
                    let rx = from_reader.remove(0);
                    sc.spawn(move || {
                        let mut open_w = OpenCells::default();
                        let mut r_w = runs::Runs::default();
                        let mut fw = FusedEndpointWorker::new();
                        let mut pre_w = Vec::new();
                        let mut st = FusedStats::default();
                        let mut idx = wid;
                        while idx < n_blocks {
                            let blk = &pref[idx];
                            let mut loan = rx.recv().unwrap();
                            match arm {
                                0 => {
                                    let LoanPayload::Contig(ref mut out_w) = loan else {
                                        unreachable!()
                                    };
                                    pre_w.clear();
                                    out_w.clear();
                                    if blk.is_runs {
                                        let n = runs::front(&blk.syms, &mut r_w, k).unwrap();
                                        open_w.invert_runs(
                                            &r_w,
                                            n,
                                            blk.syms.orig_ptr,
                                            &mut pre_w,
                                            k,
                                        );
                                    } else {
                                        let mut l = Vec::new();
                                        let mut c = [0u32; 256];
                                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                                        open_w.invert(&l, &c, blk.syms.orig_ptr, &mut pre_w);
                                    }
                                    rle::unrle(&pre_w, out_w, k).unwrap();
                                    assert_eq!(crc::crc32(out_w, k), blk.expected_crc);
                                }
                                1 => {
                                    let LoanPayload::Contig(ref mut out_w) = loan else {
                                        unreachable!()
                                    };
                                    pre_w.clear();
                                    out_w.clear();
                                    if blk.is_runs {
                                        let n = runs::front(&blk.syms, &mut r_w, k).unwrap();
                                        let recs = r_w.records();
                                        if !fw.decode_open_dense_ctrl(
                                            recs,
                                            n as u32,
                                            blk.syms.orig_ptr,
                                            &mut pre_w,
                                            &mut st,
                                            false,
                                        ) {
                                            open_w.invert_runs(
                                                &r_w,
                                                n,
                                                blk.syms.orig_ptr,
                                                &mut pre_w,
                                                k,
                                            );
                                        }
                                    } else {
                                        let mut l = Vec::new();
                                        let mut c = [0u32; 256];
                                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                                        open_w.invert(&l, &c, blk.syms.orig_ptr, &mut pre_w);
                                    }
                                    rle::unrle(&pre_w, out_w, k).unwrap();
                                    assert_eq!(crc::crc32(out_w, k), blk.expected_crc);
                                }
                                2 | 3 | 4 => {
                                    let LoanPayload::SliceLoan {
                                        ref mut frag_bufs,
                                        ref mut ops,
                                    } = loan
                                    else {
                                        unreachable!()
                                    };
                                    std::mem::swap(&mut fw.frag_bufs, frag_bufs);
                                    std::mem::swap(&mut fw.ops, ops);
                                    let (em, paid_h) = match arm {
                                        2 => (EmitMode::CsrfSeg, true),
                                        3 => (EmitMode::CsrfSeg, false),
                                        4 => (EmitMode::CsrfL1Slab, false),
                                        _ => unreachable!(),
                                    };
                                    if blk.is_runs {
                                        let n = runs::front(&blk.syms, &mut r_w, k).unwrap();
                                        let recs = r_w.records();
                                        let copt = if paid_h { None } else { Some(&blk.counts) };
                                        let _ = fw
                                            .decode_from_runs(
                                                recs,
                                                copt,
                                                n as u32,
                                                blk.syms.orig_ptr,
                                                blk.expected_crc,
                                                k,
                                                em,
                                                false,
                                                &mut st,
                                                false,
                                            )
                                            .unwrap();
                                    } else {
                                        let mut l = Vec::new();
                                        let mut c = [0u32; 256];
                                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                                        let _ = fw
                                            .decode_from_column(
                                                &l,
                                                &c,
                                                blk.syms.orig_ptr,
                                                blk.expected_crc,
                                                k,
                                                &mut st,
                                            )
                                            .unwrap();
                                    }
                                    std::mem::swap(&mut fw.frag_bufs, frag_bufs);
                                    std::mem::swap(&mut fw.ops, ops);
                                }
                                5 => {
                                    let LoanPayload::Contig(ref mut out_w) = loan else {
                                        unreachable!()
                                    };
                                    std::mem::swap(&mut fw.contig_out, out_w);
                                    let exp = if blk.is_runs {
                                        let n = runs::front(&blk.syms, &mut r_w, k).unwrap();
                                        let recs = r_w.records();
                                        fw.decode_from_runs(
                                            recs,
                                            Some(&blk.counts),
                                            n as u32,
                                            blk.syms.orig_ptr,
                                            blk.expected_crc,
                                            k,
                                            EmitMode::CsrfSeg,
                                            false,
                                            &mut st,
                                            false,
                                        )
                                        .unwrap()
                                    } else {
                                        let mut l = Vec::new();
                                        let mut c = [0u32; 256];
                                        mtf::mtf(&blk.syms, &mut l, &mut c, k).unwrap();
                                        fw.decode_from_column(
                                            &l,
                                            &c,
                                            blk.syms.orig_ptr,
                                            blk.expected_crc,
                                            k,
                                            &mut st,
                                        )
                                        .unwrap()
                                    };
                                    fw.scatter_contiguous(exp);
                                    std::mem::swap(&mut fw.contig_out, out_w);
                                }
                                _ => unreachable!(),
                            }
                            tx.send((idx, loan)).unwrap();
                            idx += W_CNT;
                        }
                    });
                }

                // Ordered reader consumes blocks 0..n_blocks strictly in order
                let mut acc = 0u64;
                for idx in 0..n_blocks {
                    let wid = idx % W_CNT;
                    let (got_idx, loan) = r_rx[wid].recv().unwrap();
                    debug_assert_eq!(got_idx, idx);
                    match &loan {
                        LoanPayload::Contig(buf) => {
                            acc = fold_contiguous(acc, std::hint::black_box(buf));
                        }
                        LoanPayload::SliceLoan { frag_bufs, ops } => {
                            let mut cf = crc_combine::CarryFold::new(acc);
                            for &op in ops {
                                match op {
                                    csrf::DeliveryOp::Slice { buf_idx, off, len } => {
                                        let b = &frag_bufs[buf_idx as usize];
                                        let s = off as usize;
                                        cf.push_slice(&b[s..s + len as usize]);
                                    }
                                    csrf::DeliveryOp::Byte(byte) => cf.push_slice(&[byte]),
                                    csrf::DeliveryOp::Fill { byte, count } => {
                                        cf.push_repeat(byte, count as usize)
                                    }
                                }
                            }
                            acc = std::hint::black_box(cf.finish_block());
                        }
                    }
                    let _ = r_tx[wid].send(loan);
                }
                acc
            });
            assert_eq!(got_fold, ref_x1_fold);
            t0.elapsed().as_secs_f64() * 1e3
        };

        for arm in 0..p_arms.len() {
            let _ = run_2t(arm);
        }
        for _rd in 0..ROUNDS {
            let mut order: Vec<usize> = (0..p_arms.len()).collect();
            for i in (1..order.len()).rev() {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                let j = ((rng >> 32) as usize) % (i + 1);
                order.swap(i, j);
            }
            for arm in order {
                p_wall[arm].push(run_2t(arm));
            }
        }
        println!("\n=== PART 3: 2T ORDERED-LOAN PIPELINE (2W x 2 loans -> 1 ordered reader, 431 blocks, {ROUNDS} shuffled rounds) ===");
        println!(
            "{:<28} {:>9} {:>25} {:>25}",
            "Arm", "Wall_ms", "vs SHIPPED (wins)", "vs CTRL (wins)"
        );
        for arm in 0..p_arms.len() {
            let med = median_f64(p_wall[arm].clone());
            let mut rs = Vec::with_capacity(ROUNDS);
            let mut rc = Vec::with_capacity(ROUNDS);
            let (mut ws, mut wc) = (0usize, 0usize);
            for rd in 0..ROUNDS {
                let s = p_wall[arm][rd] / p_wall[0][rd];
                let c = p_wall[arm][rd] / p_wall[1][rd];
                if s < 1.0 {
                    ws += 1;
                }
                if c < 1.0 {
                    wc += 1;
                }
                rs.push(s);
                rc.push(c);
            }
            rs.sort_by(|a, b| a.total_cmp(b));
            rc.sort_by(|a, b| a.total_cmp(b));
            println!(
                "{:<28} {:9.2}  {:.4} [{:.4},{:.4}] ({}/7)  {:.4} [{:.4},{:.4}] ({}/7)",
                p_arms[arm],
                med,
                rs[ROUNDS / 2],
                rs[0],
                rs[ROUNDS - 1],
                ws,
                rc[ROUNDS / 2],
                rc[0],
                rc[ROUNDS - 1],
                wc,
            );
        }
    }

    run_high_count_density_stress(k);
}
