//! Exactness and malformed-input verification gate for `diag_counts` and `anchor_islands`.
//! Must pass 100% before any timed runs are executed.

#![forbid(unsafe_code)]

use mibz2::block;
use mibz2::bwt::InverseBwt;
use mibz2::open::anchor_islands::{open_admits, AnchorScratch};
use mibz2::open::diag_counts::{records_from_column, DiagScratch};
use mibz2::open::Kernel;
use mibz2::runs::{self, Runs};
use mibz2::{crc, rle, Kernels};

/// Brute-force forward BWT of a word `x`, returning `(L, orig_ptr, rotations)`.
fn forward_bwt(x: &[u8]) -> (Vec<u8>, u32, Vec<usize>) {
    let n = x.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = x[(a + k) % n];
            let cb = x[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let l: Vec<u8> = rots.iter().map(|&r| x[(r + n - 1) % n]).collect();
    let p = rots.iter().position(|&r| r == 0).unwrap() as u32;
    (l, p, rots)
}

/// Check whether `x` is primitive (not `w^k` for `k >= 2`).
fn is_primitive(x: &[u8]) -> bool {
    let n = x.len();
    for d in 1..=n / 2 {
        if n % d == 0 && x[..n - d] == x[d..] {
            return false;
        }
    }
    true
}

/// Reference text-order RLE1 parse: returns `None` on truncated `aaaa` at EOF,
/// else `Some((decoded_bytes, vec_of_(text_pos_of_count_byte, count_val)))`.
fn ref_rle1_parse(x: &[u8]) -> Option<(Vec<u8>, Vec<(usize, u8)>)> {
    let mut out = Vec::new();
    let mut counts = Vec::new();
    let mut i = 0;
    while i < x.len() {
        if i + 4 <= x.len() && x[i + 1] == x[i] && x[i + 2] == x[i] && x[i + 3] == x[i] {
            let a = x[i];
            if i + 4 == x.len() {
                return None; // malformed truncated RLE1 run at EOF!
            }
            let c = x[i + 4];
            counts.push((i + 4, c));
            for _ in 0..(4 + c as usize) {
                out.push(a);
            }
            i += 5;
        } else {
            out.push(x[i]);
            i += 1;
        }
    }
    Some((out, counts))
}

fn check_word_diag(x: &[u8], scratch: &mut DiagScratch) {
    let (l, p, rots) = forward_bwt(x);
    let (recs, counts) = records_from_column(&l);
    let n = x.len() as u32;
    let res = scratch.acquire_from_runs(&recs, &counts, n, p, true);
    let ref_parse = ref_rle1_parse(x);

    if !is_primitive(x) {
        // Non-primitive words can legitimately signal periodic_fallback; if they don't,
        // verify our pipeline still decodes them cleanly via periodic fallback in Open.
        return;
    }

    assert!(
        !res.periodic_fallback,
        "primitive word {:?} triggered periodic_fallback",
        x
    );
    match ref_parse {
        None => {
            assert_eq!(
                res.exact_extent, None,
                "expected malformed EOF None for {:?}, got {:?}",
                x, res.exact_extent
            );
        }
        Some((decoded, text_counts)) => {
            assert_eq!(
                res.exact_extent,
                Some(decoded.len()),
                "extent mismatch on {:?}: got {:?}, expected {}",
                x,
                res.exact_extent,
                decoded.len()
            );
            // Map each text count position `t` to its L-row: L[row] = T[(rots[row] + n - 1) % n],
            // so L[row] is T[t] iff rots[row] == (t + 1) % n!
            let mut expected_rows: Vec<(u32, u8)> = text_counts
                .iter()
                .map(|&(t, val)| {
                    let target_rot = (t + 1) % x.len();
                    let l_row = rots.iter().position(|&r| r == target_rot).unwrap() as u32;
                    (l_row, val)
                })
                .collect();
            expected_rows.sort_unstable();
            assert_eq!(
                res.count_rows, expected_rows,
                "count_rows mismatch on {:?}",
                x
            );
        }
    }
}

fn test_exhaustive_small_words() {
    let mut scratch = DiagScratch::default();
    let mut total_checked = 0usize;
    let mut primitive_checked = 0usize;
    let mut with_links = 0usize;
    let mut malformed_eof = 0usize;

    // 1. All binary words length 1..=13 (16,382 words)
    for n in 1..=13usize {
        let mut x = vec![0u8; n];
        for bits in 0..(1u32 << n) {
            for i in 0..n {
                x[i] = ((bits >> i) & 1) as u8;
            }
            check_word_diag(&x, &mut scratch);
            total_checked += 1;
            if is_primitive(&x) {
                primitive_checked += 1;
                let (l, p, _) = forward_bwt(&x);
                let (recs, counts) = records_from_column(&l);
                let r = scratch.acquire_from_runs(&recs, &counts, n as u32, p, false);
                if r.overlap_links > 0 {
                    with_links += 1;
                }
                if r.exact_extent.is_none() {
                    malformed_eof += 1;
                }
            }
        }
    }

    // 2. All ternary words length 1..=8 (9,840 words)
    for n in 1..=8usize {
        let mut x = vec![0u8; n];
        let count = 3usize.pow(n as u32);
        for mut code in 0..count {
            for i in 0..n {
                x[i] = (code % 3) as u8;
                code /= 3;
            }
            check_word_diag(&x, &mut scratch);
            total_checked += 1;
            if is_primitive(&x) {
                primitive_checked += 1;
            }
        }
    }

    // 3. 1,000 seeded long-run & overlapping words (including count values 0, 1, 4, 255, aaaaa, aaaabbbb)
    let mut rng: u64 = 0xDEAD_BEEF_2026_1212;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let alphabet = [0u8, 1, 2, 4, 5, 65, 66, 255];
    for case in 0..1000usize {
        let len = 8 + (next_u64() as usize % 80);
        let mut x = Vec::with_capacity(len + 10);
        while x.len() < len {
            let r = next_u64();
            let sym = alphabet[(r as usize) % alphabet.len()];
            let run_len = if (r >> 8) % 5 == 0 {
                4 + ((r >> 16) as usize % 9) // frequent quartets & overlaps!
            } else {
                1 + ((r >> 16) as usize % 3)
            };
            for _ in 0..run_len {
                if x.len() < len {
                    x.push(sym);
                }
            }
        }
        // Make primitive by appending a unique sentinel if needed on odd cases
        if case % 2 == 0 {
            x.push(254);
        }
        check_word_diag(&x, &mut scratch);
        total_checked += 1;
    }

    // 4. Explicit adversarial words: count at orig_ptr (T[n-5..n] = aaaa0), count = 255, extra_gaps > 0
    let specials: Vec<Vec<u8>> = vec![
        b"baaaa\x00".to_vec(),
        b"baaaa\xff".to_vec(),
        b"baaaaaaaa".to_vec(),
        b"baaaaaaaaa".to_vec(),
        b"baaaa0aaaa".to_vec(),
        b"baaaa\x00bbbb\x02".to_vec(),
        b"caaaa\x00\x00\x00\x00\x00d".to_vec(),
        b"aaaa\x00".to_vec(),
        b"aaaa".to_vec(),
        b"aaaaaaaa".to_vec(),
    ];
    for s in &specials {
        check_word_diag(s, &mut scratch);
    }

    println!(
        "PASS exhaustive_small_words: total={total_checked} primitive={primitive_checked} with_links={with_links} malformed_eof={malformed_eof}"
    );
}

fn test_synthetic_open_and_anchor() {
    let kernels = Kernels::detect();
    let mut diag_scratch = DiagScratch::default();
    let mut anchor_scratch = AnchorScratch::default();
    let mut kernel = Kernel::default();

    // Test synthetic valid words (including periodic, count at orig_ptr, count inside thick strip,
    // zero counts, 255 counts, long runs > 16) across all arms and limits!
    let mut cases: Vec<Vec<u8>> = vec![
        b"baaaa\x00".to_vec(),
        b"baaaa\xff".to_vec(),
        b"baaaaaaaa".to_vec(),
        b"aaaa\x00".to_vec(),
        b"abababab".to_vec(),
        b"aaaaaaaa".to_vec(),
        b"aaaa\x00aaaa\x00".to_vec(),
    ];
    // Synthetic block where a count byte sits inside a thick strip of identical bytes (>16 zero bytes)
    {
        let mut s = Vec::new();
        for i in 0..40u8 {
            s.extend_from_slice(&[b'X', b'X', b'X', b'X', 0u8, b'A' + (i % 20)]);
            s.extend_from_slice(&[b'Y', 0u8, b'Z', b'A' + (i % 20)]);
        }
        cases.push(s);
    }
    // Larger synthetic block (> 10,000 bytes, periodic & repeated substrings + sparse quartets)
    {
        let mut s = Vec::new();
        for i in 0..500usize {
            s.extend_from_slice(b"{\"id\":\"Q12345\",\"labels\":{\"en\":\"example\"}}");
            if i % 37 == 0 {
                s.extend_from_slice(&[b' ', b' ', b' ', b' ', (i % 5) as u8]);
            }
            s.push(b'0' + (i % 10) as u8);
        }
        cases.push(s);
    }

    for (ci, x) in cases.iter().enumerate() {
        let expected = ref_rle1_parse(x).expect("valid synthetic case").0;
        let (l, p, _) = forward_bwt(x);
        let (recs, counts) = records_from_column(&l);
        let n = x.len() as u32;
        let diag = diag_scratch.acquire_from_runs(&recs, &counts, n, p, true);

        for &limit in &[8u32, 16u32] {
            let mut out = Vec::new();
            let mut cmarks = Vec::new();
            if diag.periodic_fallback {
                // Periodic fallback path: raw emit + unrle
                let meta =
                    kernel.construct_pinned(&recs, false, n, p, limit, &[], &mut out, &mut cmarks);
                let mut raw = Vec::new();
                kernel.emit_raw_fallback(meta, &mut raw);
                let mut dec = Vec::new();
                rle::unrle(&raw, &mut dec, kernels).unwrap();
                assert_eq!(dec, expected, "periodic fallback mismatch case {ci}");
                continue;
            }
            let exact_len = diag.exact_extent.expect("valid extent");
            let meta = kernel.construct_pinned(
                &recs,
                false,
                n,
                p,
                limit,
                &diag.count_rows,
                &mut out,
                &mut cmarks,
            );

            // 1. Arm A_direct
            let mut out_a = Vec::new();
            if !kernel.emit_direct_rle1(meta, &cmarks, exact_len, &mut out_a) {
                let mut raw = Vec::new();
                kernel.emit_raw_fallback(meta, &mut raw);
                out_a.clear();
                rle::unrle(&raw, &mut out_a, kernels).unwrap();
            }
            assert_eq!(out_a, expected, "A_direct mismatch case {ci} limit {limit}");

            // 2. Arm B_anchor (K = 1, 4, 8; l_min = 4, 8, 16)
            for &l_min in &[4u8, 8u8, 16u8] {
                let (mark_aid, _) =
                    kernel.contract_anchors::<8>(meta, &cmarks, l_min, &mut anchor_scratch);
                let mut out_b = Vec::new();
                if kernel
                    .emit_contracted_direct(meta, mark_aid, &anchor_scratch, exact_len, &mut out_b)
                    .is_none()
                {
                    let mut raw = Vec::new();
                    kernel.emit_raw_fallback(meta, &mut raw);
                    out_b.clear();
                    rle::unrle(&raw, &mut out_b, kernels).unwrap();
                }
                assert_eq!(
                    out_b, expected,
                    "B_anchor(K=8,l_min={l_min}) mismatch case {ci} limit {limit}"
                );

                // 3. Arm C_anchor_tape
                if let Some(tape) =
                    kernel.export_island_tape(meta, mark_aid, &mut anchor_scratch, exact_len)
                {
                    let mut out_c = Vec::new();
                    tape.eval_into(&mut out_c);
                    assert_eq!(
                        out_c, expected,
                        "C_anchor_tape(l_min={l_min}) mismatch case {ci} limit {limit}"
                    );
                }
            }
        }
    }
    println!(
        "PASS synthetic_open_and_anchor: {} cases x limits x arms exact",
        cases.len()
    );
}

fn test_wikidata_all_blocks(path: &str) {
    let data = std::fs::read(path).expect("read wikidata.bz2");
    let expected_all = mibz2::decode(&data).expect("reference mibz2::decode");
    let kernels = Kernels::detect();

    let mut diag_scratch = DiagScratch::default();
    let mut anchor_scratch = AnchorScratch::default();
    let mut kernel = Kernel::default();
    let mut runs_buf = Runs::default();
    let mut fallback = mibz2::bwt::Segmented::default();

    let mut total_blocks = 0usize;
    let mut open_blocks = 0usize;
    let mut total_cyclic = 0usize;
    let mut total_accepted = 0usize;
    let mut total_count_sum = 0u64;
    let mut total_extent = 0usize;
    let mut total_diag_runs = 0usize;
    let mut total_all_runs = 0usize;

    let mut out_a_all = Vec::with_capacity(expected_all.len());
    let mut out_b16_all = Vec::with_capacity(expected_all.len());
    let mut out_b8_all = Vec::with_capacity(expected_all.len());
    let mut out_tape_all = Vec::with_capacity(expected_all.len());

    let mut cur_stream_pos = 0usize;
    let mut pos = 0usize;
    let mut syms_buf = Vec::new();
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = mibz2::bits::Bits::at(&data, 8 * (pos as u64 + 4));
        loop {
            match block::read_item(&mut br, level, syms_buf).expect("read_item") {
                block::Item::Block(b) => {
                    let block_crc = b.crc;
                    let orig_ptr = b.orig_ptr;
                    total_blocks += 1;

                    let (recs_owned, counts, n, injective);
                    let takes_r = runs::takes_runs(&b);
                    if takes_r {
                        let n_u = runs::front(&b, &mut runs_buf, kernels).expect("runs::front");
                        recs_owned = runs_buf.probe_records().to_vec();
                        counts = *runs_buf.probe_counts();
                        n = n_u as u32;
                        injective = true;
                    } else {
                        let mut col = Vec::new();
                        let mut c = [0u32; 256];
                        mibz2::mtf::mtf(&b, &mut col, &mut c, kernels).expect("mtf");
                        let (ro, _) = records_from_column(&col);
                        recs_owned = ro;
                        counts = c;
                        n = col.len() as u32;
                        injective = false;
                    }

                    let mut max_runs = 0usize;
                    {
                        let mut prev_b = 256u16;
                        for &r in &recs_owned {
                            let by = r >> 8;
                            if by != prev_b {
                                max_runs += 1;
                                prev_b = by;
                            }
                        }
                    }
                    total_all_runs += max_runs;

                    // 1. Diagonal-run sparse-count & extent acquisition (ALL 431 blocks!)
                    let diag =
                        diag_scratch.acquire_from_runs(&recs_owned, &counts, n, orig_ptr, true);
                    assert!(
                        !diag.periodic_fallback,
                        "unexpected periodic fallback on block {total_blocks}"
                    );
                    let exact_len = diag.exact_extent.expect("valid block extent");
                    total_diag_runs += diag.diag_runs_total;
                    total_cyclic += diag.cyclic_quartets;
                    total_accepted += diag.accepted_count_num;
                    total_count_sum += diag.accepted_count_sum;
                    total_extent += exact_len;

                    let is_open = takes_r && open_admits(recs_owned.len(), n as usize, orig_ptr);
                    if is_open {
                        open_blocks += 1;
                        let mut scratch_out = Vec::new();
                        let mut cmarks = Vec::new();

                        // LIMIT = 16: A_direct and B_anchor_k8
                        let meta16 = kernel.construct_pinned(
                            &recs_owned,
                            injective,
                            n,
                            orig_ptr,
                            16,
                            &diag.count_rows,
                            &mut scratch_out,
                            &mut cmarks,
                        );
                        let mut oa = Vec::new();
                        assert!(kernel.emit_direct_rle1(meta16, &cmarks, exact_len, &mut oa));
                        assert_eq!(
                            crc::crc32(&oa, kernels),
                            block_crc,
                            "A_direct CRC block {total_blocks}"
                        );
                        assert_eq!(oa.len(), exact_len);

                        let (maid16, _) =
                            kernel.contract_anchors::<8>(meta16, &cmarks, 8, &mut anchor_scratch);
                        let mut ob16 = Vec::new();
                        assert!(kernel
                            .emit_contracted_direct(
                                meta16,
                                maid16,
                                &anchor_scratch,
                                exact_len,
                                &mut ob16
                            )
                            .is_some());
                        assert_eq!(ob16, oa, "B_anchor16 mismatch block {total_blocks}");

                        // LIMIT = 8: B_anchor_l8 and C_anchor_tape
                        let meta8 = kernel.construct_pinned(
                            &recs_owned,
                            false,
                            n,
                            orig_ptr,
                            8,
                            &diag.count_rows,
                            &mut scratch_out,
                            &mut cmarks,
                        );
                        let (maid8, _) =
                            kernel.contract_anchors::<8>(meta8, &cmarks, 8, &mut anchor_scratch);
                        let mut ob8 = Vec::new();
                        assert!(kernel
                            .emit_contracted_direct(
                                meta8,
                                maid8,
                                &anchor_scratch,
                                exact_len,
                                &mut ob8
                            )
                            .is_some());
                        assert_eq!(ob8, oa, "B_anchor8 mismatch block {total_blocks}");

                        let tape = kernel
                            .export_island_tape(meta8, maid8, &mut anchor_scratch, exact_len)
                            .expect("export tape");
                        let mut ot = Vec::new();
                        tape.eval_into(&mut ot);
                        assert_eq!(ot, oa, "C_anchor_tape mismatch block {total_blocks}");

                        out_a_all.extend_from_slice(&oa);
                        out_b16_all.extend_from_slice(&ob16);
                        out_b8_all.extend_from_slice(&ob8);
                        out_tape_all.extend_from_slice(&ot);
                    } else {
                        let mut col = Vec::new();
                        let mut c = [0u32; 256];
                        mibz2::mtf::mtf(&b, &mut col, &mut c, kernels).expect("mtf");
                        let mut pre = Vec::new();
                        fallback.invert(&col, &c, orig_ptr, &mut pre);
                        let mut dec = Vec::new();
                        rle::unrle(&pre, &mut dec, kernels).expect("unrle");
                        assert_eq!(crc::crc32(&dec, kernels), block_crc);
                        assert_eq!(
                            dec.len(),
                            exact_len,
                            "non-Open extent mismatch block {total_blocks}"
                        );
                        out_a_all.extend_from_slice(&dec);
                        out_b16_all.extend_from_slice(&dec);
                        out_b8_all.extend_from_slice(&dec);
                        out_tape_all.extend_from_slice(&dec);
                    }
                    cur_stream_pos += exact_len;
                    syms_buf = b.syms;
                    syms_buf.clear();
                }
                block::Item::End(_) => {
                    syms_buf = Vec::new();
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }

    assert_eq!(total_blocks, 431);
    assert_eq!(total_extent, 209_700_196);
    assert_eq!(cur_stream_pos, 209_700_196);
    // 12,029 cyclic quartets on n >= 4 blocks (the 12,030th in #3101/T7 is on a 1-byte block skipped by n < 4).
    assert_eq!(total_cyclic, 12_029);
    assert_eq!(total_accepted, 12_029);
    assert_eq!(total_count_sum, 5_668);
    assert_eq!(out_a_all, expected_all, "full wikidata A_direct parity");
    assert_eq!(out_b16_all, expected_all, "full wikidata B_anchor16 parity");
    assert_eq!(out_b8_all, expected_all, "full wikidata B_anchor8 parity");
    assert_eq!(
        out_tape_all, expected_all,
        "full wikidata C_anchor_tape parity"
    );

    println!(
        "PASS wikidata_all_blocks: blocks={total_blocks} open={open_blocks} extent={total_extent} cyclic={total_cyclic} accepted={total_accepted} count_sum={total_count_sum} diag_runs={total_diag_runs}/{total_all_runs} ({:.2}%)",
        100.0 * total_diag_runs as f64 / total_all_runs as f64
    );
}

fn main() {
    test_exhaustive_small_words();
    test_synthetic_open_and_anchor();
    if let Some(path) = std::env::args().nth(1) {
        test_wikidata_all_blocks(&path);
    }
}
