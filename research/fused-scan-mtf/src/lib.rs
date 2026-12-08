//! Standalone capability investigation: L1d-chunk Huffman-to-MTF fusion (`V1`, `V2`) and
//! AVX2 48-bit bit-unaligned magic-indexed parallel scanning (`V3`).

pub mod corpora;
pub mod fused_huff;
pub mod fused_mtf;
pub mod l2_fused;
pub mod magic;
pub mod parallel_pool;

/// Ensure `v.capacity() >= min_cap`.
///
/// The column flushes write `ll` through raw pointers bounded only by `max_len`, so they need an
/// absolute capacity floor. `Vec::reserve(additional)` guarantees `capacity >= len + additional`,
/// i.e. it is relative to `len`, not to `capacity`: the former
/// `reserve(min_cap - capacity)` left `capacity < min_cap` whenever `0 < len` and
/// `capacity < min_cap`, and the unchecked writes then ran past the allocation.
#[inline]
pub fn ensure_capacity<T>(v: &mut Vec<T>, min_cap: usize) {
    if v.capacity() < min_cap {
        // `len <= capacity < min_cap`, so the subtraction cannot underflow.
        v.reserve(min_cap - v.len());
    }
    assert!(v.capacity() >= min_cap);
}

#[cfg(test)]
mod tests {
    use crate::corpora::{
        build_alpha258_fixture, build_cross_chunk_run_fixture, build_false_magic_stream,
        build_malformed_cases, build_multistream_fixture,
    };
    use crate::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
    use crate::fused_mtf::{RouteMode, V1RunsSink, V2MaximalSink};
    use crate::l2_fused::{read_item_v4_l2_with_scan, V4L2Scratch};
    use crate::magic::{find_magics, find_magics_scalar, MagicKind};
    use crate::parallel_pool::decode_v3_parallel;
    use mibz2::bits::Bits;
    use mibz2::block::{read_item_with_scratch, Item, ScanScratch};
    use mibz2::Kernels;

    fn assert_single_stream_parity(name: &str, raw: &[u8], bz2: &[u8]) {
        assert_eq!(mibz2::decode(bz2).unwrap(), raw, "{name}: shipped decode");
        assert_eq!(find_magics(bz2), find_magics_scalar(bz2), "{name}: magic");

        let level = (bz2[3] - b'0') as u32;
        let kernels = Kernels::detect();
        let mut br = Bits::at(bz2, 32);
        let mut c0_scratch = ScanScratch::default();
        let mut c0_syms = Vec::new();
        let mut c0_runs = mibz2::runs::Runs::default();
        let mut c0_ll = Vec::new();
        let mut c0_cnt = [0u32; 256];

        let mut f_scratch = FusedScanScratch::default();
        let mut v1 = V1RunsSink::new(RouteMode::ForceRuns);
        let mut v1s = V1RunsSink::new(RouteMode::ForceRuns);
        v1s.force_scalar = true;
        let mut v2 = V2MaximalSink::new(RouteMode::ForceRuns);
        let mut v4 = V4L2Scratch::new(RouteMode::ForceRuns, false);
        let mut v4s = V4L2Scratch::new(RouteMode::ForceRuns, false);
        v4s.force_scalar = true;
        let mut v4m = V4L2Scratch::new(RouteMode::ForceRuns, true);
        let mut v4c = V4L2Scratch::new(RouteMode::ForceColumn, false);

        let mut bit = 32u64;
        while let Item::Block(b) =
            read_item_with_scratch(&mut br, level, c0_syms, &mut c0_scratch).unwrap()
        {
            let c0_n = mibz2::runs::front(&b, &mut c0_runs, kernels).unwrap();
            c0_ll.clear();
            mibz2::mtf::mtf(&b, &mut c0_ll, &mut c0_cnt, kernels).unwrap();

            let FusedItem::Block(m1) =
                read_item_fused(bz2, bit, level, &mut f_scratch, &mut v1).unwrap()
            else {
                panic!("{name}: unexpected end");
            };
            let _ = read_item_fused(bz2, bit, level, &mut f_scratch, &mut v1s).unwrap();
            let _ = read_item_fused(bz2, bit, level, &mut f_scratch, &mut v2).unwrap();
            let _ = read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4).unwrap();
            let _ = read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4s).unwrap();
            let _ = read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4m).unwrap();
            let _ = read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4c).unwrap();

            assert_eq!(m1.end_bit, br.bit_pos());
            assert_eq!(v1.total_rows, c0_n);
            assert_eq!(v1.runs.as_slice(), c0_runs.records());
            assert_eq!(v1s.runs.as_slice(), c0_runs.records());
            assert_eq!(v2.expand_to_cap127().as_slice(), c0_runs.records());
            assert_eq!(v2.cap_127_recs, c0_runs.records().len());
            assert_eq!(v4.runs.as_slice(), c0_runs.records());
            assert_eq!(v4s.runs.as_slice(), c0_runs.records());
            assert_eq!(v4m.expand_to_cap127().as_slice(), c0_runs.records());
            assert_eq!(v4c.ll, c0_ll);
            assert_eq!(v4c.counts, c0_cnt);

            bit = m1.end_bit;
            c0_syms = b.syms;
        }
        let (out1, _) = decode_v3_parallel(bz2, 1).unwrap();
        let (out2, _) = decode_v3_parallel(bz2, 2).unwrap();
        assert_eq!(out1, raw);
        assert_eq!(out2, raw);
    }

    #[test]
    fn adversarial_alpha258_and_cross_chunk_exact() {
        let (r1, b1) = build_alpha258_fixture();
        assert_single_stream_parity("alpha258", &r1, &b1);
        let (r2, b2) = build_cross_chunk_run_fixture();
        assert_single_stream_parity("cross_chunk", &r2, &b2);
    }

    #[test]
    fn adversarial_false_magic_eight_alignments_zero_leaks() {
        let (raw, bz2) = build_false_magic_stream();
        let hits = find_magics(&bz2);
        assert!(hits.iter().filter(|h| h.kind == MagicKind::Block).count() >= 9);
        assert!(hits.iter().filter(|h| h.kind == MagicKind::End).count() >= 9);
        assert_single_stream_parity("false_magic_8x", &raw, &bz2);
        let (out, st) = decode_v3_parallel(&bz2, 2).unwrap();
        assert_eq!(out, raw);
        assert!(st.false_magics_rejected >= 8);
    }

    #[test]
    fn multistream_and_malformed_errorkind_parity() {
        let (raw, bz2) = build_multistream_fixture();
        let (out, st) = decode_v3_parallel(&bz2, 2).unwrap();
        assert_eq!(out, raw);
        assert_eq!(st.streams, 4);
        assert_eq!(st.real_blocks, 4);

        for (label, bytes) in build_malformed_cases() {
            let ship_err = mibz2::decode(&bytes).expect_err(label).kind;
            let v3_err = decode_v3_parallel(&bytes, 2).expect_err(label);
            assert_eq!(ship_err, v3_err, "{label}: ErrorKind mismatch");
        }
    }
}
