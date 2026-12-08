//! Standalone capability investigation crate for `decoder-composition--maxruns-fused-segmented`.
//!
//! Composes zero-`Vec<u16>`, zero-`CAP=127` `V4L2Scratch` L2-tiled `Huffman -> AVX2 MTF -> MaxRuns`
//! with:
//! 1. `maxruns_u32`: AVX2 8-wide monotonic `MaxRuns` `u32` LF builder + post-#2341 `512 B` flat
//!    chunk arena (`TILE = 256`) 32-lane software-prefetched `Segmented` walk.
//! 2. `coloc_u24`: Single-base co-located `[f_lut: 3072 B | tt_u24]` compact LF table (`-22.6%`
//!    working set, zero `f_lut_ptr` stack spill, hybrid short-run + AVX2 `v8_1store` MaxRuns
//!    builder, `TILE = 256` flat-arena walk).
//! 3. `safe_ref`: `#![forbid(unsafe_code)]` portable reference oracle.
//! 4. `pipeline`: Full paid end-to-end 1T & parallel magic-indexed decoders with exact multistream
//!    and `ErrorKind` parity vs `mibz2::decode`.

pub mod coloc_u24;
pub mod maxruns_u32;
pub mod pipeline;
pub mod safe_ref;
pub mod seg_arena;

#[cfg(test)]
mod tests {
    use crate::coloc_u24::{
        build_u24_coloc_col, build_u24_coloc_maxruns, walk_u24_coloc_flat, walk_u24_ref_2ptr,
        RefVecScratch,
    };
    use crate::maxruns_u32::{build_u32_col, fill_from_maxruns_u32, walk_u32_flat};
    use crate::pipeline::{decode_1t, decode_parallel_magic, Backend, WorkerState};
    use crate::safe_ref::{
        build_u24_coloc_col_safe, build_u24_coloc_maxruns_safe, walk_u24_coloc_safe,
    };
    use crate::seg_arena::SegArena;
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture,
    };

    fn compress_to_maxruns(ll: &[u8]) -> (Vec<u32>, [u32; 256]) {
        let mut counts = [0u32; 256];
        let mut maxruns = Vec::new();
        let mut i = 0;
        while i < ll.len() {
            let c = ll[i];
            let mut j = i + 1;
            while j < ll.len() && ll[j] == c {
                j += 1;
            }
            let w = (j - i) as u32;
            counts[c as usize] += w;
            maxruns.push(((c as u32) << 24) | w);
            i = j;
        }
        (maxruns, counts)
    }

    fn verify_column_all_arms(label: &str, ll: &[u8], orig_ptr: u32) {
        let n = ll.len();
        let (maxruns, counts) = compress_to_maxruns(ll);

        // Reference: shipped mibz2::bwt::Segmented::invert (exact libbzip2 parity, including
        // non-BWT multi-cycle permutations whose period does not divide n).
        let mut seg = mibz2::bwt::Segmented::default();
        let mut expected = Vec::new();
        mibz2::bwt::InverseBwt::invert(&mut seg, ll, &counts, orig_ptr, &mut expected);

        // Safe co-located u24 (Column + MaxRuns)
        let mut buf_safe_col = Vec::new();
        let l_safe_col = build_u24_coloc_col_safe(ll, &counts, &mut buf_safe_col);
        let mut out = Vec::new();
        walk_u24_coloc_safe(&buf_safe_col, n, orig_ptr, &counts, &l_safe_col, &mut out);
        assert_eq!(out, expected, "{label}: safe_col");

        let mut buf_safe_mr = Vec::new();
        let l_safe_mr = build_u24_coloc_maxruns_safe(&maxruns, &counts, &mut buf_safe_mr);
        assert_eq!(
            &buf_safe_mr[..l_safe_mr.total_bytes],
            &buf_safe_col[..l_safe_col.total_bytes],
            "{label}: safe_mr table vs safe_col"
        );
        walk_u24_coloc_safe(&buf_safe_mr, n, orig_ptr, &counts, &l_safe_mr, &mut out);
        assert_eq!(out, expected, "{label}: safe_mr");

        // Fast u32 (Column, MaxRuns AVX2, MaxRuns Hybrid)
        let mut arena = SegArena::default();
        let mut tt = Vec::new();
        build_u32_col(ll, &counts, &mut tt);
        walk_u32_flat(&mut tt, n, orig_ptr, &mut arena, &mut out);
        assert_eq!(out, expected, "{label}: u32_col");

        for hybrid in [false, true] {
            fill_from_maxruns_u32(&maxruns, &counts, n, hybrid, &mut tt);
            walk_u32_flat(&mut tt, n, orig_ptr, &mut arena, &mut out);
            assert_eq!(out, expected, "{label}: u32_maxruns(hybrid={hybrid})");
        }

        // Fast co-located u24 (Column, MaxRuns v8, MaxRuns hybrid; UNROLL=4 & 8; C1_ref_2ptr)
        let mut buf = Vec::new();
        let l_col = build_u24_coloc_col(ll, &counts, &mut buf);
        walk_u24_coloc_flat::<8>(&mut buf, n, orig_ptr, &counts, &l_col, &mut arena, &mut out);
        assert_eq!(out, expected, "{label}: u24_col_u8");

        for hybrid in [false, true] {
            let l_mr = build_u24_coloc_maxruns(&maxruns, &counts, hybrid, &mut buf);
            walk_u24_coloc_flat::<4>(&mut buf, n, orig_ptr, &counts, &l_mr, &mut arena, &mut out);
            assert_eq!(out, expected, "{label}: u24_mr(hyb={hybrid})_u4");

            let l_mr2 = build_u24_coloc_maxruns(&maxruns, &counts, hybrid, &mut buf);
            walk_u24_coloc_flat::<8>(&mut buf, n, orig_ptr, &counts, &l_mr2, &mut arena, &mut out);
            assert_eq!(out, expected, "{label}: u24_mr(hyb={hybrid})_u8");
        }

        let l_ref = build_u24_coloc_maxruns(&maxruns, &counts, false, &mut buf);
        let mut ref_s = RefVecScratch::default();
        walk_u24_ref_2ptr(&mut buf, n, orig_ptr, &counts, &l_ref, &mut ref_s, &mut out);
        assert_eq!(out, expected, "{label}: ref_u24_2ptr");
    }

    #[test]
    fn boundary_sizes_page_multiples_and_chunk_multiples() {
        let sizes = [
            1, 2, 3, 4, 7, 15, 16, 31, 32, 33, 63, 64, 127, 128, 340, 341, 342, 511, 512, 513,
            1023, 1024, 1025, 1500, 4096,
        ];
        // Sigma = 1 (periodic single byte)
        for &n in &sizes {
            let ll = vec![0x41u8; n];
            verify_column_all_arms(&format!("sigma1_n{n}_p0"), &ll, 0);
            if n > 1 {
                verify_column_all_arms(&format!("sigma1_n{n}_plast"), &ll, (n - 1) as u32);
            }
        }
        // Sigma = 2 with varying run lengths
        for &n in &sizes {
            let mut ll = Vec::with_capacity(n);
            let mut x = 0x1234_5678_9abc_def0u64 ^ (n as u64);
            for i in 0..n {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                ll.push(if ((x ^ (i as u64)) & 3) == 0 {
                    b'a'
                } else {
                    b'b'
                });
            }
            verify_column_all_arms(&format!("sigma2_n{n}_p0"), &ll, 0);
            verify_column_all_arms(&format!("sigma2_n{n}_pmid"), &ll, (n / 2) as u32);
            verify_column_all_arms(&format!("sigma2_n{n}_plast"), &ll, (n - 1) as u32);
        }
        // Exact page-boundary multiple: 3 * 1024 = 3072 bytes (exact 3 pages) for bucket 0 and 255
        let mut exact_page = Vec::with_capacity(2048);
        for i in 0..1024 {
            exact_page.push(0u8);
            exact_page.push(255u8);
            let _ = i;
        }
        verify_column_all_arms("exact_page_mult_p0", &exact_page, 0);
        verify_column_all_arms("exact_page_mult_p1023", &exact_page, 1023);
        verify_column_all_arms("exact_page_mult_p1024", &exact_page, 1024);
        verify_column_all_arms("exact_page_mult_p2047", &exact_page, 2047);

        // Sigma = 256 with all 256 buckets active and >= 2 * SEGS rows
        let mut all256 = Vec::with_capacity(256 * 8);
        for rep in 0..8 {
            for b in 0..=255u8 {
                all256.push(b.wrapping_add((rep * 13) as u8));
            }
        }
        verify_column_all_arms("sigma256_p0", &all256, 0);
        verify_column_all_arms("sigma256_p1025", &all256, 1025);
        verify_column_all_arms("sigma256_plast", &all256, (all256.len() - 1) as u32);
    }

    #[test]
    fn seeded_random_multicycle_and_periodic_columns() {
        let mut x = 0xfeed_face_cafe_babeu64;
        for seed in 0..100u64 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let n = 1024 + ((x as usize) % 6000);
            let alpha = match seed % 5 {
                0 => 2,
                1 => 4,
                2 => 16,
                3 => 64,
                _ => 256,
            };
            let mut ll = Vec::with_capacity(n);
            while ll.len() < n {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let b = ((x >> 8) as usize % alpha) as u8;
                let run_len = (1 + ((x & 15) as usize)).min(n - ll.len());
                ll.resize(ll.len() + run_len, b);
            }
            let orig_ptr = ((x >> 16) as usize % n) as u32;
            verify_column_all_arms(&format!("seed{seed}_n{n}_a{alpha}"), &ll, orig_ptr);
        }
    }

    #[test]
    fn end_to_end_corpora_adversarial_and_malformed_parity() {
        let mut ws = WorkerState::default();
        // 1. All 8 deterministic corpora
        for c in build_corpora() {
            for backend in [Backend::L2U32, Backend::L2U24, Backend::Bailout2316] {
                let out1 = decode_1t(&c.bz2, backend, &mut ws).unwrap();
                assert_eq!(out1, c.raw, "{}: 1t {:?}", c.name, backend);
            }
            for backend in [Backend::L2U32, Backend::L2U24] {
                for scalar_finder in [false, true] {
                    let out2 = decode_parallel_magic(&c.bz2, 2, backend, scalar_finder).unwrap();
                    assert_eq!(
                        out2, c.raw,
                        "{}: par2 {:?} scalar_finder={}",
                        c.name, backend, scalar_finder
                    );
                }
            }
        }

        // 2. Adversarial valid streams
        let adversarial = [
            ("alpha258_patch", build_alpha258_fixture()),
            ("cross_chunk_run", build_cross_chunk_run_fixture()),
            ("multistream_4x", build_multistream_fixture()),
            ("false_magic_8x", build_false_magic_stream()),
        ];
        for (name, (raw, bz2)) in adversarial {
            for backend in [Backend::L2U32, Backend::L2U24, Backend::Bailout2316] {
                let out1 = decode_1t(&bz2, backend, &mut ws)
                    .unwrap_or_else(|e| panic!("{name}: 1t {backend:?} failed: {e:?}"));
                assert_eq!(out1, raw, "{name}: 1t {backend:?}");
            }
            for backend in [Backend::L2U32, Backend::L2U24] {
                let out2 = decode_parallel_magic(&bz2, 2, backend, false)
                    .unwrap_or_else(|e| panic!("{name}: par2 {backend:?} failed: {e:?}"));
                assert_eq!(out2, raw, "{name}: par2 {backend:?}");
                let out2s = decode_parallel_magic(&bz2, 2, backend, true)
                    .unwrap_or_else(|e| panic!("{name}: par2_scalar {backend:?} failed: {e:?}"));
                assert_eq!(out2s, raw, "{name}: par2_scalar {backend:?}");
            }
        }

        // 3. All 13 malformed/corrupt streams: exact ErrorKind parity vs mibz2::decode
        for (name, bad) in build_malformed_cases() {
            let expected_err = mibz2::decode(&bad).unwrap_err().kind;
            for backend in [Backend::L2U32, Backend::L2U24, Backend::Bailout2316] {
                let got1 = decode_1t(&bad, backend, &mut ws).unwrap_err();
                assert_eq!(got1, expected_err, "{name}: 1t {backend:?}");
            }
            for backend in [Backend::L2U32, Backend::L2U24] {
                let got2 = decode_parallel_magic(&bad, 2, backend, false).unwrap_err();
                assert_eq!(got2, expected_err, "{name}: par2 {backend:?}");
            }
        }
    }
}
