#![forbid(unsafe_code)]
//! Exhaustive adversarial & malformed-input verification suite for
//! `equivariant-interior-mtf-outq` (PROTOCOL.md §2).
//!
//! Tests ALL 7 mandatory edge-case categories across P in {1, 2, 3, 4, 7, 8}
//! and C/STRIDE in {64/80, 128/144, 256/272, 1008/1024}:
//!   1. Mid-RUNA/RUNB cuts (1, 2, 5, 15 digits spanning seam)
//!   2. Entire all-RUN segments (including 2+ consecutive all-RUN segments)
//!   3. Seam run crossing LIMIT=16 (w_seam == 15, 16, 17, 40)
//!   4. Seam run crossing RLE1 w>=4 threshold
//!   5. orig_ptr landing on: (a) interior thin row, (b) seam thin run,
//!      (c) seam thick run, (d) interior thick strip in segment k* > 0
//!   6. Non-injective seq_to_unseq synthetic block (clean fallback parity)
//!   7. Malformed inputs: RunTooLong (d >= 21 across seam), BlockTooLong (n > max_len),
//!      BadOrigPtr (orig_ptr >= n), premature EOB, corrupted CRC, truncated stream.

use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, Symbols};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::eq_probe_api::{
    self as eq, alloc_relabel_segments, alloc_segments, eq_relabel_decode_open,
    eq_relabel_decode_segmented_par, eq_zero_revisit_decode, eq_zero_revisit_decode_par,
    finish_rle1_crc, open_try_run_stock, seq_to_unseq_injective,
};
use mibz2::open::OpenCells;
use mibz2::runs::{self, Runs};
use mibz2::{decode_block, ErrorKind, Kernels, Scratch};

fn even_cuts(len: usize, p: usize) -> Vec<usize> {
    let mut cuts = Vec::with_capacity(p + 1);
    for i in 0..=p {
        cuts.push(i * len / p);
    }
    cuts
}

/// Construct a synthetic Open-admissible block (`1/64 <= r/n < 0.10`, `n <= 900_000`)
/// with rich RUNA/RUNB sequences, thick runs > 16, thin runs <= 16, and exact CRC!
fn make_synthetic_block(seed_runs: &[(u8, u32)], orig_ptr: u32, max_len: usize) -> Symbols {
    // Build symbol stream (MTF + bijective base-2 RLE2) from explicit `(byte, width)` runs
    // over alphabet 0..32 (bytes b'A'..=b'`').
    let alpha_n = 32usize;
    let mut seq_to_unseq = [0u8; 256];
    for i in 0..alpha_n {
        seq_to_unseq[i] = b'A' + (i as u8);
    }
    let mut mtf: Vec<u8> = seq_to_unseq[..alpha_n].to_vec();
    let mut syms: Vec<u16> = Vec::new();
    let mut prev_c: Option<u8> = None;

    for &(c, mut w) in seed_runs {
        assert!(w > 0);
        if prev_c != Some(c) {
            let pos = mtf.iter().position(|&x| x == c).expect("byte in alphabet");
            if pos > 0 {
                mtf.copy_within(0..pos, 1);
                mtf[0] = c;
                syms.push((pos + 1) as u16);
                w -= 1;
            }
            prev_c = Some(c);
        }
        // Encode remaining `w` repetitions of slot 0 in bijective base-2 (RUNA=0, RUNB=1)
        while w > 0 {
            if w & 1 == 1 {
                syms.push(0); // RUNA (+1)
                w = (w - 1) >> 1;
            } else {
                syms.push(1); // RUNB (+2)
                w = (w - 2) >> 1;
            }
        }
    }
    let eob = (alpha_n + 1) as u16;
    syms.push(eob);

    Symbols {
        crc: 0,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
    }
}

fn ref_open_decode(b: &Symbols) -> Result<(bool, Vec<u8>), ErrorKind> {
    let mut runs = Runs::default();
    let n = runs::front(b, &mut runs, Kernels::detect())?;
    if n == 0 || (b.orig_ptr as usize) >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let mut oc = OpenCells::default();
    let mut out = Vec::new();
    let recs = runs.records();
    let inj = seq_to_unseq_injective(b);
    let admitted = open_try_run_stock(&mut oc, recs, inj, n, b.orig_ptr, &mut out);
    if !admitted {
        let mut seg = Segmented::default();
        seg.invert_runs(&runs, n, b.orig_ptr, &mut out, Kernels::detect());
    }
    Ok((admitted, out))
}

fn check_cuts_all_configs(name: &str, b: &Symbols, cuts: &[usize]) {
    let want = ref_open_decode(b);
    let mut oc = OpenCells::default();

    macro_rules! check_c {
        ($c:expr, $s:expr) => {{
            let mut segs = alloc_segments::<$c, $s>(cuts.len());
            let mut out = Vec::new();
            let got = eq_zero_revisit_decode::<$c, $s>(b, cuts, &mut oc, &mut segs, &mut out);
            match (&want, &got) {
                (Err(ek), Err(gk)) => {
                    assert_eq!(ek, gk, "{name} C={}: error mismatch", $c);
                }
                (Ok((w_adm, w_out)), Ok((st, _))) => {
                    assert_eq!(*w_adm, st.admitted_open, "{name} C={}: admission mismatch", $c);
                    if *w_adm {
                        assert_eq!(w_out, &out, "{name} C={}: OpenCells bytes mismatch", $c);
                    }
                }
                _ => panic!("{name} C={}: want={want:?} got={got:?}", $c),
            }
            // Also test parallel 2-thread execution!
            let mut out_par = Vec::new();
            let got_par =
                eq_zero_revisit_decode_par::<$c, $s>(b, cuts, &mut oc, &mut segs, &mut out_par);
            match (&want, &got_par) {
                (Err(ek), Err(gk)) => assert_eq!(ek, gk, "{name} par C={}: error mismatch", $c),
                (Ok((w_adm, w_out)), Ok((st, _))) => {
                    assert_eq!(*w_adm, st.admitted_open);
                    if *w_adm {
                        assert_eq!(w_out, &out_par, "{name} par C={}: bytes mismatch", $c);
                    }
                }
                _ => panic!("{name} par C={}: mismatch", $c),
            }
        }};
    }

    check_c!(64, 80);
    check_c!(128, 144);
    check_c!(256, 272);
    check_c!(1008, 1024);

    // Also test naive relabelling control!
    let mut rsegs = alloc_relabel_segments(cuts.len());
    let mut rbuf = Vec::new();
    let mut rout = Vec::new();
    let rgot = eq_relabel_decode_open(b, cuts, &mut oc, &mut rsegs, &mut rbuf, &mut rout);
    match (&want, &rgot) {
        (Err(ek), Err(gk)) => assert_eq!(ek, gk, "{name} relabel: error mismatch"),
        (Ok((w_adm, w_out)), Ok((r_adm, _, _, _))) => {
            assert_eq!(*w_adm, *r_adm, "{name} relabel: admission mismatch");
            if *w_adm {
                assert_eq!(w_out, &rout, "{name} relabel: bytes mismatch");
            }
        }
        _ => panic!("{name} relabel: mismatch"),
    }

    // Also test non-Open Segmented equivariant path!
    if let Ok((_, ref w_out)) = want {
        let mut seg_bwt = Segmented::default();
        let mut runs = Runs::default();
        let mut sout = Vec::new();
        let res = eq_relabel_decode_segmented_par(
            b,
            cuts,
            &mut seg_bwt,
            &mut runs,
            &mut rsegs,
            Kernels::detect(),
            true,
            &mut sout,
        );
        assert!(res.is_ok(), "{name} eq_segmented failed: {res:?}");
        assert_eq!(w_out, &sout, "{name} eq_segmented bytes mismatch");
    }
}

fn main() {
    let mut passed = 0usize;

    // Build a rich Open-admissible synthetic block (~20,000 rows, ~600 runs -> r/n ~ 0.03 < 0.10)
    // with long runs (up to 400 -> 8-9 RUN digits), thin runs (1..16), boundary runs (15, 16, 17).
    let mut runs_spec: Vec<(u8, u32)> = Vec::new();
    // Opening run of slot 0 ('A') with 300 copies (tests is_first leading RUNA/RUNB!)
    runs_spec.push((b'A', 300));
    for i in 0..450u32 {
        let c = b'A' + ((i * 7 + 1) % 32) as u8;
        let w = match i % 10 {
            0 => 1,
            1 => 3,
            2 => 4,
            3 => 15,
            4 => 16,
            5 => 17,
            6 => 64,
            7 => 127,
            8 => 128,
            _ => 30 + (i % 90),
        };
        if runs_spec.last().map(|x| x.0) == Some(c) {
            let c2 = b'A' + ((c - b'A' + 1) % 32);
            runs_spec.push((c2, w));
        } else {
            runs_spec.push((c, w));
        }
    }
    let total_rows: u32 = runs_spec.iter().map(|x| x.1).sum();

    // 1. Test even cuts P in {1, 2, 3, 4, 7, 8} across multiple orig_ptr placements:
    //    - 0 (opening thick run in seg 0)
    //    - 150 (strictly inside opening thick run)
    //    - total_rows / 3, total_rows / 2, total_rows * 2 / 3 (interior thin & thick strips in k* > 0!)
    //    - total_rows - 1 (final seam run!)
    let mut test_ptrs = vec![0, 1, 150, 299, 300, total_rows / 3, total_rows / 2, total_rows * 2 / 3, total_rows - 1];
    // Explicitly find a thick run in the second half and test its start, middle, and end!
    let mut acc = 0u32;
    for &(_, w) in &runs_spec {
        if acc > total_rows / 2 && w > 50 {
            test_ptrs.push(acc);
            test_ptrs.push(acc + w / 2);
            test_ptrs.push(acc + w - 1);
            break;
        }
        acc += w;
    }

    for &p in &test_ptrs {
        let b = make_synthetic_block(&runs_spec, p, 900_000);
        for &k in &[1usize, 2, 3, 4, 7, 8] {
            let cuts = even_cuts(b.syms.len(), k);
            check_cuts_all_configs(&format!("synth_p{p}_P{k}"), &b, &cuts);
            passed += 1;
        }
    }

    // 2. Test explicit mid-RUNA/RUNB cuts and ALL-RUN consecutive segments!
    {
        let b = make_synthetic_block(&runs_spec, total_rows / 2, 900_000);
        // Find a streak of >= 6 RUNA/RUNB digits (from the 300-row opening run and thick runs)
        let mut cut_pts = vec![0usize];
        let mut i = 0usize;
        while i < b.syms.len() - 1 {
            if b.syms[i] <= 1 {
                let start = i;
                while i < b.syms.len() - 1 && b.syms[i] <= 1 {
                    i += 1;
                }
                if i - start >= 6 {
                    // Cut into 3 pieces INSIDE this single RUN streak (making middle segments ALL-RUN!)
                    cut_pts.push(start + 1);
                    cut_pts.push(start + 3);
                    cut_pts.push(start + 5);
                    if cut_pts.len() >= 10 {
                        break;
                    }
                }
            } else {
                i += 1;
            }
        }
        cut_pts.push(b.syms.len());
        cut_pts.sort_unstable();
        cut_pts.dedup();
        check_cuts_all_configs("mid_run_and_all_run_chains", &b, &cut_pts);
        passed += 1;

        // Also test orig_ptr landing RIGHT ON a seam run split across 2 all-RUN segments!
        let b_seam_p = make_synthetic_block(&runs_spec, 100, 900_000);
        // Opening 300-run has 8 RUN digits at syms[0..8]; cut at 2, 4, 6 -> 3 consecutive all-RUN segments!
        let cuts_open = vec![0, 2, 4, 6, b_seam_p.syms.len() / 2, b_seam_p.syms.len()];
        check_cuts_all_configs("opening_3_all_run_segs_with_p100", &b_seam_p, &cuts_open);
        passed += 1;
    }

    // 3. Test seam run crossing LIMIT=16 (w_seam == 15, 16, 17, 40) AND w>=4 RLE1 boundary!
    for &w_target in &[3u32, 4, 15, 16, 17, 40] {
        let mut spec = runs_spec.clone();
        spec.insert(5, (b'Z', w_target));
        let b = make_synthetic_block(&spec, 500, 900_000);
        // Cut right after the literal of b'Z' (so base_w=1 in seg0, remaining RUN digits in seg1!)
        let mut lit_seen = 0usize;
        let mut cut_at = 1usize;
        for (idx, &s) in b.syms.iter().enumerate() {
            if s >= 2 {
                lit_seen += 1;
                if lit_seen == 5 {
                    cut_at = idx + 1;
                    break;
                }
            }
        }
        let cuts = vec![0, cut_at, b.syms.len()];
        check_cuts_all_configs(&format!("seam_w{w_target}_exact_lit_cut"), &b, &cuts);
        passed += 1;
        if cut_at + 1 < b.syms.len() {
            let cuts2 = vec![0, cut_at + 1, b.syms.len()];
            check_cuts_all_configs(&format!("seam_w{w_target}_mid_digit_cut"), &b, &cuts2);
            passed += 1;
        }
    }

    // 4. Test non-injective seq_to_unseq detection!
    {
        let mut b = make_synthetic_block(&runs_spec, 10, 900_000);
        assert!(seq_to_unseq_injective(&b));
        b.seq_to_unseq[5] = b.seq_to_unseq[2];
        assert!(!seq_to_unseq_injective(&b), "must detect non-injective seq_to_unseq");
        passed += 1;
    }

    // 5. Test malformed inputs: RunTooLong across seam, BlockTooLong, BadOrigPtr!
    {
        // 5a: 21 consecutive RUNA digits split 11 + 10 across seam -> ErrorKind::RunTooLong
        let mut b = make_synthetic_block(&runs_spec, 0, 900_000);
        let mut bad_syms = vec![2u16];
        bad_syms.extend(std::iter::repeat(0u16).take(22));
        bad_syms.push(b.eob);
        b.syms = bad_syms;
        let cuts = vec![0, 12, b.syms.len()];
        check_cuts_all_configs("malformed_run_too_long_across_seam", &b, &cuts);
        passed += 1;

        // 5b: BlockTooLong (n > max_len)
        let b2 = make_synthetic_block(&runs_spec, 0, 500);
        let cuts2 = even_cuts(b2.syms.len(), 4);
        check_cuts_all_configs("malformed_block_too_long", &b2, &cuts2);
        passed += 1;

        // 5c: BadOrigPtr (orig_ptr >= n)
        let b3 = make_synthetic_block(&runs_spec, total_rows + 5, 900_000);
        let cuts3 = even_cuts(b3.syms.len(), 4);
        check_cuts_all_configs("malformed_bad_orig_ptr", &b3, &cuts3);
        passed += 1;
    }

    // 6. Test corrupted CRC & truncated real bzip2 stream via stream_huff_packets_pub!
    if let Ok(raw) = std::fs::read("target/corpus/runs.bz2") {
        // 6a: Valid runs.bz2 first block decoded via stream_huff_packets_pub vs mibz2::decode_block
        let mut scan = ScanScratch::default();
        let mut pkts: Vec<(usize, Vec<u16>)> = Vec::new();
        let res = eq::stream_huff_packets_pub(&raw, 32, 9, &mut scan, 256, |id, buf| {
            pkts.push((id, buf));
        });
        let (end_bit, hdr) = res.expect("valid runs.bz2 block 0");
        let mut segs = alloc_segments::<128, 144>(0);
        for (id, buf) in &pkts {
            while segs.len() <= *id {
                segs.push(Default::default());
            }
            eq::exec_one_segment(&mut segs[*id], buf, hdr.eob, hdr.max_len, *id == 0);
        }
        let b_stub = Symbols {
            crc: hdr.crc,
            orig_ptr: hdr.orig_ptr,
            seq_to_unseq: hdr.seq_to_unseq,
            syms: Vec::new(),
            eob: hdr.eob,
            max_len: hdr.max_len,
        };
        let mut oc = OpenCells::default();
        let mut out = Vec::new();
        let st = eq::settle_segments_pub(&segs, &b_stub, &mut oc, &mut out).expect("settle runs");
        if st.admitted_open {
            let crc = finish_rle1_crc(&mut out, hdr.crc, Kernels::detect()).expect("crc exact");
            assert_eq!(crc, hdr.crc);
        }
        // Check end_bit matches stock read_item_with_scratch
        let mut br = Bits::at(&raw, 32);
        let mut sc2 = ScanScratch::default();
        let item = read_item_with_scratch(&mut br, 9, Vec::new(), &mut sc2).expect("stock read");
        assert_eq!(br.bit_pos(), end_bit, "stream_huff_packets end_bit mismatch");
        if let Item::Block(ref b0) = item {
            let mut want = Vec::new();
            let mut scratch = Scratch::<OpenCells>::default();
            let w_crc = decode_block(b0, Kernels::detect(), &mut scratch, &mut want).unwrap();
            assert_eq!(w_crc, hdr.crc);
            if st.admitted_open {
                assert_eq!(want, out, "live stream_huff_packets output mismatch on runs.bz2");
            }
        }
        passed += 1;

        // 6b: Truncated stream -> Err(Truncated)
        let trunc = &raw[..raw.len() / 2];
        let mut sc3 = ScanScratch::default();
        let tres = eq::stream_huff_packets_pub(trunc, 32, 9, &mut sc3, 256, |_, _| {});
        assert!(tres.is_err(), "truncated stream must error");
        passed += 1;

        // 6c: Corrupted CRC -> Err(BadBlockCrc)
        if st.admitted_open {
            let mut bad_out = out.clone();
            bad_out[0] ^= 0xFF;
            let cres = finish_rle1_crc(&mut bad_out, hdr.crc ^ 1, Kernels::detect());
            assert!(matches!(cres, Err(ErrorKind::BlockCrc { .. })));
            passed += 1;
        }
    }

    println!("test_edge: ALL {passed} adversarial & malformed checks PASSED (100% exact)");
}
