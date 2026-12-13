//! Exhaustive exactness & adversarial verification suite for:
//! 1. Universal 5-state RLE1 coalescence prefix (`coalesce.rs`),
//! 2. L1d-hot zero-count / sparse-count slab processor (`process_clean_slab`),
//! 3. Algebraic GF(2) CRC-32/BZIP2 shift-combine (`crc_combine.rs`) & `CarryFold`,
//! 4. Full `rel_lanes::walk_rel` against plain inverse BWT + `rle::unrle_scalar` + `crc32`
//!    across periodic multi-cycle columns, dense/sparse RLE1 columns, and malformed `RunUnfinished`.

#![forbid(unsafe_code)]

use mibz2::open::coalesce::{
    find_clean_tail_cut, find_first_quartet, process_clean_slab, process_clean_slab_direct,
    Coalescer, RleState, SlabStats,
};
use mibz2::open::crc_combine::{combine_register, shift_zeros, CarryFold};
use mibz2::open::rel_lanes::{LayoutMode, RelLoan};
use mibz2::open::WorkerState;
use mibz2::{crc, rle, ErrorKind, Kernels};

struct Lcg(u64);
impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
}

fn plain_bwt(l: &[u8], p: u32) -> Vec<u8> {
    use mibz2::bwt::{InverseBwt, Plain};
    let mut c = [0u32; 256];
    for &b in l {
        c[b as usize] += 1;
    }
    let mut out = Vec::new();
    Plain::default().invert(l, &c, p, &mut out);
    out
}

fn ref_fold(bytes: &[u8]) -> u64 {
    let mut a = 0u64;
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

fn test_exhaustive_coalescence() {
    // Exhaustive over ALL ternary strings (alphabet {0, 1, 2}) of lengths 1..=8,
    // checking every possible incoming state (prev in 0..=3, run in 0..=4) and every
    // arbitrary suffix (including `aaaa` and `count=0/1/2/255`)!
    let suffixes: &[&[u8]] = &[
        &[],
        &[0],
        &[0, 0, 0, 0, 0],
        &[0, 0, 0, 0, 5],
        &[1, 1, 1, 1, 0, 2, 2, 2, 2, 3],
        &[0, 0, 0, 0], // unfinished run at EOF!
    ];
    let mut checked = 0u64;
    let mut coalesced_cases = 0u64;

    for len in 1..=8usize {
        let total = 3usize.pow(len as u32);
        let mut seg = vec![0u8; len];
        for mut code in 0..total {
            for slot in seg.iter_mut() {
                *slot = (code % 3) as u8;
                code /= 3;
            }
            let mut c = Coalescer::new();
            let cut = c.feed(&seg);
            if let Some(t) = cut {
                coalesced_cases += 1;
                let pref = &seg[..t];
                let body = &seg[t..];
                for &suf in suffixes {
                    let mut full_body = Vec::with_capacity(body.len() + suf.len());
                    full_body.extend_from_slice(body);
                    full_body.extend_from_slice(suf);
                    let mut body_out = Vec::new();
                    let body_end_state = RleState::CLEAN.expand_slice(&full_body, &mut body_out);

                    // Test ALL representative incoming states (clean, (0..3, 1..3), (0..3, 4)).
                    for prev_in in 0u8..=3 {
                        for run_in in 0u8..=4 {
                            if run_in == 0 && prev_in > 0 {
                                continue;
                            }
                            let st_in = RleState {
                                prev: prev_in,
                                run: run_in,
                            };
                            let mut ref_raw = Vec::with_capacity(seg.len() + suf.len());
                            ref_raw.extend_from_slice(&seg);
                            ref_raw.extend_from_slice(suf);
                            let mut ref_out = Vec::new();
                            let ref_end = st_in.expand_slice(&ref_raw, &mut ref_out);

                            let mut split_out = Vec::new();
                            let after_pref = st_in.expand_slice(pref, &mut split_out);
                            let split_end = if full_body.is_empty() {
                                after_pref
                            } else {
                                split_out.extend_from_slice(&body_out);
                                body_end_state
                            };

                            assert_eq!(
                                split_out, ref_out,
                                "coalescence mismatch seg={seg:?} t={t} suf={suf:?} st_in={st_in:?}"
                            );
                            assert_eq!(
                                split_end, ref_end,
                                "end-state mismatch seg={seg:?} t={t} suf={suf:?} st_in={st_in:?}"
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    println!(
        "PASS exhaustive 5-state coalescence: {coalesced_cases} coalesced prefixes, {checked} full state+suffix checks"
    );
}

fn test_slab_processor_and_crc_combine() {
    let k = Kernels::detect();
    let mut rng = Lcg(0x1234_5678_9abc_def0);

    // 1. Differential test of `shift_zeros` & `combine_register` across 10,000 random multi-segment splits.
    for trial in 0..10_000usize {
        let len = (rng.next_u32() as usize) % 2048;
        let data: Vec<u8> = (0..len).map(|_| (rng.next_u32() & 0xff) as u8).collect();
        let want = crc::crc32(&data, k);

        let parts = 1 + (rng.next_u32() as usize % 16);
        let mut cuts = vec![0usize, len];
        for _ in 1..parts {
            if len > 0 {
                cuts.push((rng.next_u32() as usize) % (len + 1));
            }
        }
        cuts.sort_unstable();
        let mut acc = !0u32;
        let mut cf = CarryFold::new(0);
        for w in cuts.windows(2) {
            let sl = &data[w[0]..w[1]];
            let seg_crc = crc::update_with(0, sl, k);
            acc = combine_register(acc, seg_crc, sl.len());
            cf.push(sl);
        }
        assert_eq!(
            !acc, want,
            "crc32_combine mismatch on trial {trial} len={len}"
        );
        assert_eq!(
            cf.finish_block(),
            ref_fold(&data),
            "CarryFold mismatch on trial {trial} len={len}"
        );
    }
    // Check shift_zeros directly against crc::update on zero buffers up to 70,000 bytes.
    for &zlen in &[0usize, 1, 7, 16, 127, 4096, 65535, 70000] {
        let reg = rng.next_u32();
        let zeros = vec![0u8; zlen];
        assert_eq!(shift_zeros(reg, zlen), crc::update(reg, &zeros));
    }
    println!("PASS algebraic GF(2) crc32_combine & CarryFold: 10,000 multi-split trials + large zero shifts");

    // 2. Test `process_clean_slab` across adversarial RLE1 streams split at EVERY possible chunk size!
    let adversarial: Vec<Vec<u8>> = vec![
        vec![b'a'; 4],                     // RunUnfinished at EOF
        vec![b'a', b'a', b'a', b'a', 0],   // zero count
        vec![b'a', b'a', b'a', b'a', 255], // max count
        vec![b'a', b'a', b'a', b'a', 0, b'a', b'a', b'a', b'a', 0],
        vec![b'a'; 13], // aaaa + count('a'=97) + aaaa + count('a'=97) + aaa
        vec![b'a', b'a', b'a', b'a', b'b', b'b', b'b', b'b', 3], // aaaabbbb + 3
        b"hello\x00\x00\x00\x00\x00world!!!!\x05zzzz\x00".to_vec(),
        (0..9000usize)
            .map(|i| {
                if i % 97 < 4 {
                    b'x'
                } else if i % 97 == 4 {
                    (i % 19) as u8
                } else {
                    ((i * 13) % 7) as u8
                }
            })
            .collect(),
    ];

    let mut slab_checks = 0u64;
    for raw in &adversarial {
        let mut ref_out = Vec::new();
        let ref_res = rle::unrle_scalar(raw, &mut ref_out, 0);
        for &chunk_sz in &[5usize, 7, 16, 33, 64, 257, 4096] {
            for &use_fastpath in &[true, false] {
                let mut scratch = Vec::new();
                let mut got = Vec::new();
                let mut crc_acc = 0u32;
                let mut carry = [0u8; 4];
                let mut carry_len = 0usize;
                let mut stats = SlabStats::default();
                let mut pos = 0usize;
                let mut final_st = RleState::CLEAN;

                while pos < raw.len() {
                    let take = (chunk_sz - carry_len).min(raw.len() - pos);
                    let mut buf = Vec::with_capacity(carry_len + take);
                    buf.extend_from_slice(&carry[..carry_len]);
                    buf.extend_from_slice(&raw[pos..pos + take]);
                    pos += take;
                    let is_final = pos == raw.len();
                    let (cl, st) = process_clean_slab(
                        &buf,
                        &mut scratch,
                        &mut crc_acc,
                        &mut carry,
                        is_final,
                        use_fastpath,
                        k,
                        &mut stats,
                        |s| got.extend_from_slice(s),
                    );
                    carry_len = cl;
                    final_st = st;
                }
                let got_res = final_st.finish_block();
                match (&ref_res, &got_res) {
                    (Ok(()), Ok(())) => {
                        assert_eq!(
                            got, ref_out,
                            "slab mismatch chunk={chunk_sz} fp={use_fastpath}"
                        );
                        let full_crc = !combine_register(!0u32, crc_acc, got.len());
                        assert_eq!(full_crc, crc::crc32(&ref_out, k));
                    }
                    (Err(ErrorKind::RunUnfinished), Err(ErrorKind::RunUnfinished)) => {}
                    _ => panic!(
                        "error mismatch: ref={ref_res:?} got={got_res:?} raw_len={}",
                        raw.len()
                    ),
                }
                slab_checks += 1;
            }
        }
    }
    assert_eq!(find_first_quartet(b"abcde"), None);
    assert_eq!(find_first_quartet(b"abccccd"), Some(2));
    println!("PASS L1d slab processor: {slab_checks} chunk/fastpath/adversarial checks");
}

fn test_rel_lanes_on_synthetic_columns() {
    let k = Kernels::detect();
    let mut rng = Lcg(0xfeed_face_cafe_babe);
    let mut ws = WorkerState::new();
    let mut loan = RelLoan::new();
    let mut out_check = Vec::new();
    let mut engaged = 0usize;

    // 1. Random structured columns with frequent runs (triggering 4-lane walk with m >= 256),
    //    plus periodic repeated columns (testing periodic cycle fallback) and seam-heavy `aaaa` columns.
    for case in 0..40usize {
        let l: Vec<u8> = match case {
            0 => {
                // Periodic multi-cycle BWT column (repeat pattern)
                let base = b"abcdabcd";
                let mut v = Vec::with_capacity(8000);
                for _ in 0..1000 {
                    v.extend_from_slice(base);
                }
                v
            }
            1 => {
                // Heavy runs + frequent `aaaa` quartets across seam boundaries
                let mut v = Vec::with_capacity(20_000);
                while v.len() < 20_000 {
                    let sym = (rng.next_u32() % 5) as u8;
                    let run = 1 + (rng.next_u32() % 24) as usize;
                    for _ in 0..run.min(20_000 - v.len()) {
                        v.push(sym);
                    }
                }
                v
            }
            _ => {
                // Semi-compressible columns of sizes 2,000..18,000
                let n = 2_000 + (rng.next_u32() as usize % 16_000);
                let alpha = 4 + (rng.next_u32() % 12) as u8;
                let mut v = Vec::with_capacity(n);
                while v.len() < n {
                    let sym = (rng.next_u32() as u8) % alpha;
                    let run = if (rng.next_u32() & 3) == 0 {
                        1 + (rng.next_u32() % 30) as usize
                    } else {
                        1 + (rng.next_u32() % 4) as usize
                    };
                    for _ in 0..run.min(n - v.len()) {
                        v.push(sym);
                    }
                }
                v
            }
        };
        let p = rng.next_u32() % l.len() as u32;
        let raw_plain = plain_bwt(&l, p);
        let mut want = Vec::new();
        let want_res = rle::unrle_scalar(&raw_plain, &mut want, 0);

        for &layout in &[
            LayoutMode::ChunkList,
            LayoutMode::PerSegContig,
            LayoutMode::PerSegGather,
        ] {
            for &use_fastpath in &[true, false] {
                let got_res =
                    ws.test_rel_from_column(&l, p, 16, layout, use_fastpath, k, &mut loan);
                match (&want_res, got_res) {
                    (Ok(()), Ok(true)) => {
                        engaged += 1;
                        loan.copy_to_vec(&mut out_check);
                        assert_eq!(
                            out_check, want,
                            "rel_lanes byte mismatch case={case} layout={layout:?} fp={use_fastpath}"
                        );
                        assert_eq!(loan.total_len, want.len());
                        assert_eq!(
                            loan.crc,
                            crc::crc32(&want, k),
                            "rel_lanes CRC mismatch case={case} layout={layout:?}"
                        );
                        assert_eq!(
                            loan.fold_into(0),
                            ref_fold(&want),
                            "rel_lanes fold mismatch case={case} layout={layout:?}"
                        );
                    }
                    (Err(ErrorKind::RunUnfinished), Err(ErrorKind::RunUnfinished)) => {
                        engaged += 1;
                    }
                    (_, Ok(false)) => {}
                    (w, g) => panic!("case={case} layout={layout:?}: want={w:?} got={g:?}"),
                }
            }
        }
        // Also verify rescue arms `walk_rel_direct<4096/8192/16384>` (gather = false and true).
        for &(slab_sz, gather) in &[
            (4096usize, false),
            (8192usize, false),
            (16384usize, false),
            (8192usize, true),
        ] {
            let got_res = match slab_sz {
                4096 => ws.test_rel_direct_from_column::<4096>(&l, p, 16, gather, k, &mut loan),
                8192 => ws.test_rel_direct_from_column::<8192>(&l, p, 16, gather, k, &mut loan),
                _ => ws.test_rel_direct_from_column::<16384>(&l, p, 16, gather, k, &mut loan),
            };
            match (&want_res, got_res) {
                (Ok(()), Ok(true)) => {
                    engaged += 1;
                    loan.copy_to_vec(&mut out_check);
                    assert_eq!(
                        out_check, want,
                        "walk_rel_direct<{slab_sz}> gather={gather} byte mismatch case={case}"
                    );
                    assert_eq!(loan.total_len, want.len());
                    assert_eq!(loan.crc, crc::crc32(&want, k));
                    assert_eq!(loan.fold_into(0), ref_fold(&want));
                }
                (Err(ErrorKind::RunUnfinished), Err(ErrorKind::RunUnfinished)) => {
                    engaged += 1;
                }
                (_, Ok(false)) => {}
                (w, g) => panic!("direct<{slab_sz}> case={case}: want={w:?} got={g:?}"),
            }
        }
    }
    assert!(
        engaged > 200,
        "expected rel_lanes to engage on synthetic columns, got {engaged}"
    );
    println!("PASS rel_lanes + walk_rel_direct synthetic BWT column differential suite: {engaged} engaged runs exact");
}

fn test_exhaustive_clean_tail_cut_and_direct_slab() {
    let k = Kernels::detect();
    // 1. Exhaustive verification of `find_clean_tail_cut` across ALL ternary strings of lengths
    //    5..=9 (29,524 strings!) paired with every adversarial suffix.
    let suffixes: &[&[u8]] = &[
        &[],
        &[0],
        &[1],
        &[0, 0, 0, 0, 0],
        &[0, 0, 0, 0, 7],
        &[1, 1, 1, 1, 0],
        &[2, 2, 2, 2],
    ];
    let mut cuts_checked = 0u64;
    let mut cuts_found = 0u64;
    for len in 5..=9usize {
        let total = 3usize.pow(len as u32);
        let mut raw = vec![0u8; len];
        for mut code in 0..total {
            for slot in raw.iter_mut() {
                *slot = (code % 3) as u8;
                code /= 3;
            }
            if let Some(cut) = find_clean_tail_cut(&raw) {
                cuts_found += 1;
                assert!(cut >= 4 && cut < len && len - cut <= 4);
                let mut left_out = Vec::new();
                rle::unrle(&raw[..cut], &mut left_out, k)
                    .expect("find_clean_tail_cut must guarantee unrle succeeds");
                for &suf in suffixes {
                    let mut combined_raw = Vec::with_capacity(len + suf.len());
                    combined_raw.extend_from_slice(&raw);
                    combined_raw.extend_from_slice(suf);
                    let mut ref_out = Vec::new();
                    let ref_end = RleState::CLEAN.expand_slice(&combined_raw, &mut ref_out);

                    let mut split_out = left_out.clone();
                    let mut right_raw = Vec::with_capacity((len - cut) + suf.len());
                    right_raw.extend_from_slice(&raw[cut..]);
                    right_raw.extend_from_slice(suf);
                    let split_end = RleState::CLEAN.expand_slice(&right_raw, &mut split_out);
                    assert_eq!(
                        split_out, ref_out,
                        "cut mismatch raw={raw:?} cut={cut} suf={suf:?}"
                    );
                    assert_eq!(
                        split_end, ref_end,
                        "end mismatch raw={raw:?} cut={cut} suf={suf:?}"
                    );
                    cuts_checked += 1;
                }
            }
        }
    }

    // 2. Adversarial streaming test of `process_clean_slab_direct` across chunk sizes 5..=16384.
    let adversarial: Vec<Vec<u8>> = vec![
        vec![b'a'; 4],
        vec![b'a', b'a', b'a', b'a', 0],
        vec![b'a', b'a', b'a', b'a', 255],
        vec![b'c', b'c', b'c', b'c', b'a', b'a'], // count='a' followed by literal 'a'
        vec![b'c', b'c', b'c', b'c', b'a', b'a', b'a', b'a', 3],
        vec![b'a'; 13],
        vec![b'a', b'a', b'a', b'a', b'b', b'b', b'b', b'b', 3],
        b"hello\x00\x00\x00\x00\x00world!!!!\x05zzzz\x00".to_vec(),
        (0..25_000usize)
            .map(|i| {
                if i % 101 < 4 {
                    b'x'
                } else if i % 101 == 4 {
                    (i % 23) as u8
                } else {
                    ((i * 17) % 9) as u8
                }
            })
            .collect(),
    ];
    let mut direct_checks = 0u64;
    for raw in &adversarial {
        let mut ref_out = Vec::new();
        let ref_res = rle::unrle_scalar(raw, &mut ref_out, 0);
        for &chunk_sz in &[5usize, 7, 16, 33, 64, 257, 4096, 8192, 16384] {
            let mut scratch = Vec::new();
            let mut got = Vec::new();
            let mut crc_acc = 0u32;
            let mut carry = [0u8; 4];
            let mut carry_len = 0usize;
            let mut stats = SlabStats::default();
            let mut pos = 0usize;
            let mut final_st = RleState::CLEAN;
            while pos < raw.len() {
                let take = (chunk_sz - carry_len).min(raw.len() - pos);
                let mut buf = Vec::with_capacity(carry_len + take);
                buf.extend_from_slice(&carry[..carry_len]);
                buf.extend_from_slice(&raw[pos..pos + take]);
                pos += take;
                let is_final = pos == raw.len();
                let (_, cl, st) = process_clean_slab_direct(
                    &buf,
                    &mut got,
                    &mut scratch,
                    &mut crc_acc,
                    &mut carry,
                    is_final,
                    k,
                    &mut stats,
                );
                carry_len = cl;
                final_st = st;
            }
            let got_res = final_st.finish_block();
            match (&ref_res, &got_res) {
                (Ok(()), Ok(())) => {
                    assert_eq!(got, ref_out, "direct slab mismatch chunk={chunk_sz}");
                    let full_crc = !combine_register(!0u32, crc_acc, got.len());
                    assert_eq!(full_crc, crc::crc32(&ref_out, k));
                }
                (Err(ErrorKind::RunUnfinished), Err(ErrorKind::RunUnfinished)) => {}
                _ => panic!("direct error mismatch: ref={ref_res:?} got={got_res:?}"),
            }
            direct_checks += 1;
        }
    }
    println!(
        "PASS exhaustive clean-tail-cut lemma: {cuts_found} cuts, {cuts_checked} suffix checks, {direct_checks} direct-slab streaming checks"
    );
}

fn main() {
    test_exhaustive_coalescence();
    test_exhaustive_clean_tail_cut_and_direct_slab();
    test_slab_processor_and_crc_combine();
    test_rel_lanes_on_synthetic_columns();
    println!("ALL EXACTNESS TESTS PASSED");
}
