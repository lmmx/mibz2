//! Exhaustive, randomized, malformed-input, mutation, and real-corpus tests for
//! every primitive in `catalogue-kernels`.

use catalogue_kernels as ck;
use catalogue_kernels::reference as ref_impl;
use catalogue_kernels::simd;

/// Deterministic xorshift64* PRNG (zero external crate dependencies).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }
    fn next_u8(&mut self) -> u8 {
        (self.next_u64() >> 56) as u8
    }
    fn gen_range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            0
        } else {
            (self.next_u64() as usize) % upper
        }
    }
    fn fill_bytes(&mut self, buf: &mut [u8]) {
        for b in buf.iter_mut() {
            *b = self.next_u8();
        }
    }
}

const BOUNDARY_SIZES: &[usize] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 31, 32, 33, 34, 35, 36, 63, 64, 65, 127, 128, 129,
    255, 256, 512, 1024,
];

#[test]
fn test_prefix_xor_exhaustive_and_stress() {
    let mut rng = Rng::new(0x1111);
    let fixed = [
        0u64,
        1,
        u64::MAX,
        0x8000_0000_0000_0000,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
        0x0001_0001_0001_0001,
    ];
    let mut out_ref = vec![0u64; fixed.len()];
    let mut out_ck = vec![0u64; fixed.len()];
    ref_impl::prefix_xor_batch(&fixed, &mut out_ref);
    ck::prefix_xor_batch(&fixed, &mut out_ck);
    assert_eq!(out_ref, out_ck);

    // 10,000 random masks
    let masks: Vec<u64> = (0..10_000).map(|_| rng.next_u64()).collect();
    let mut r = vec![0u64; masks.len()];
    let mut g = vec![0u64; masks.len()];
    ref_impl::prefix_xor_batch(&masks, &mut r);
    ck::prefix_xor_batch(&masks, &mut g);
    assert_eq!(r, g);

    // Mutation sanity: flipping 1 bit in mask must change prefix_xor output
    let mut m_mut = masks[0];
    m_mut ^= 1u64 << 7;
    assert_ne!(ref_impl::prefix_xor_64(masks[0]), ref_impl::prefix_xor_64(m_mut));
}

#[test]
fn test_bitmask_to_indices_exhaustive_and_stress() {
    // All single-bit masks
    for b in 0..64 {
        let m = [1u64 << b];
        let (mut r, mut g) = (Vec::new(), Vec::new());
        assert_eq!(ref_impl::bitmask_to_indices(&m, &mut r), 1);
        assert_eq!(ck::bitmask_to_indices(&m, &mut g), 1);
        assert_eq!(r, g);
        assert_eq!(g, vec![b as u32]);
    }
    // 10,000 random words
    let mut rng = Rng::new(0x2222);
    let masks: Vec<u64> = (0..10_000).map(|_| rng.next_u64()).collect();
    let (mut r, mut g) = (Vec::new(), Vec::new());
    let nr = ref_impl::bitmask_to_indices(&masks, &mut r);
    let ng = ck::bitmask_to_indices(&masks, &mut g);
    assert_eq!(nr, ng);
    assert_eq!(r, g);
}

#[test]
fn test_nibble_classify_all_bytes_and_boundaries() {
    let mut rng = Rng::new(0x3333);
    let mut lo = [0u8; 16];
    let mut hi = [0u8; 16];
    rng.fill_bytes(&mut lo);
    rng.fill_bytes(&mut hi);

    // All 256 byte values
    let all: Vec<u8> = (0..=255).collect();
    let mut r = vec![0u8; 256];
    let mut g = vec![0u8; 256];
    ref_impl::nibble_classify(&all, &lo, &hi, &mut r);
    ck::nibble_classify(&all, &lo, &hi, &mut g);
    assert_eq!(r, g);

    for &n in BOUNDARY_SIZES {
        let mut bytes = vec![0u8; n];
        rng.fill_bytes(&mut bytes);
        let mut r = vec![0u8; n];
        let mut g = vec![0u8; n];
        ref_impl::nibble_classify(&bytes, &lo, &hi, &mut r);
        ck::nibble_classify(&bytes, &lo, &hi, &mut g);
        assert_eq!(r, g, "nibble_classify mismatch at n={n}");
    }
}

#[test]
fn test_count_eq_u8_boundaries_and_stress() {
    let mut rng = Rng::new(0x4444);
    for &n in BOUNDARY_SIZES {
        let mut bytes = vec![0u8; n];
        rng.fill_bytes(&mut bytes);
        for target in [0u8, 1, 127, 255] {
            assert_eq!(
                ref_impl::count_eq_u8(&bytes, target),
                ck::count_eq_u8(&bytes, target),
                "count_eq_u8 mismatch at n={n}, target={target}"
            );
        }
    }
    // 10,000 small random checks
    for _ in 0..10_000 {
        let n = rng.gen_range(96);
        let mut buf = vec![0u8; n];
        rng.fill_bytes(&mut buf);
        let target = rng.next_u8();
        assert_eq!(ref_impl::count_eq_u8(&buf, target), ck::count_eq_u8(&buf, target));
    }
}

#[test]
fn test_zero_run_scan_exhaustive_and_stress() {
    // Exhaustive over all 2^8 = 256 binary strings of length 8
    for mask in 0..256u32 {
        let data: Vec<u8> = (0..8).map(|i| ((mask >> i) & 1) as u8).collect();
        let (mut r, mut g) = (Vec::new(), Vec::new());
        let nr = ref_impl::zero_run_scan(&data, &mut r);
        let ng = ck::zero_run_scan(&data, &mut g);
        assert_eq!(nr, ng);
        assert_eq!(r, g, "zero_run_scan mismatch on mask={mask:#x}");
    }
    // Boundary sizes with all-zero, all-nonzero, and alternating chunks
    for &n in BOUNDARY_SIZES {
        for mode in 0..4 {
            let data: Vec<u8> = (0..n)
                .map(|i| match mode {
                    0 => 0,
                    1 => 1,
                    2 => if (i / 17) % 2 == 0 { 0 } else { 7 },
                    _ => if i % 3 == 0 { 0 } else { 1 },
                })
                .collect();
            let (mut r, mut g) = (Vec::new(), Vec::new());
            ref_impl::zero_run_scan(&data, &mut r);
            ck::zero_run_scan(&data, &mut g);
            assert_eq!(r, g, "zero_run_scan mismatch n={n} mode={mode}");
        }
    }
    // 10,000 random stress tests crossing 32B boundaries
    let mut rng = Rng::new(0x5555);
    for _ in 0..10_000 {
        let n = rng.gen_range(129);
        let data: Vec<u8> = (0..n)
            .map(|_| if rng.gen_range(3) == 0 { 0 } else { 1 })
            .collect();
        let (mut r, mut g) = (Vec::new(), Vec::new());
        ref_impl::zero_run_scan(&data, &mut r);
        ck::zero_run_scan(&data, &mut g);
        assert_eq!(r, g);
    }
}

#[test]
fn test_compact_u8_and_u32_exhaustive_and_stress() {
    let lut8 = ck::build_compact_u8_lut();
    let lut32 = ck::build_compact_u32_lut();
    // Exhaustive over all 256 8-bit masks
    let vals8: Vec<u8> = (0..8).map(|i| (i * 17 + 3) as u8).collect();
    let vals32: Vec<u32> = (0..8).map(|i| 0x1000 + i * 7919).collect();
    for m in 0..256u64 {
        let (mut r8, mut g8) = (Vec::new(), Vec::new());
        let nr8 = ref_impl::compact_u8(&vals8, &[m], &mut r8);
        let ng8 = ck::compact_u8(&vals8, &[m], &lut8, &mut g8);
        assert_eq!(nr8, ng8);
        assert_eq!(r8, g8);

        let (mut r32, mut g32) = (Vec::new(), Vec::new());
        let nr32 = ref_impl::compact_u32(&vals32, &[m], &mut r32);
        let ng32 = ck::compact_u32(&vals32, &[m], &lut32, &mut g32);
        assert_eq!(nr32, ng32);
        assert_eq!(r32, g32);
    }
    let mut rng = Rng::new(0x6666);
    for &n in BOUNDARY_SIZES {
        let mut v8 = vec![0u8; n];
        rng.fill_bytes(&mut v8);
        let v32: Vec<u32> = (0..n).map(|_| rng.next_u32()).collect();
        let nw = n.div_ceil(64);
        let masks: Vec<u64> = (0..nw).map(|_| rng.next_u64()).collect();
        let (mut r8, mut g8) = (Vec::new(), Vec::new());
        ref_impl::compact_u8(&v8, &masks, &mut r8);
        ck::compact_u8(&v8, &masks, &lut8, &mut g8);
        assert_eq!(r8, g8, "compact_u8 n={n}");

        let (mut r32, mut g32) = (Vec::new(), Vec::new());
        ref_impl::compact_u32(&v32, &masks, &mut r32);
        ck::compact_u32(&v32, &masks, &lut32, &mut g32);
        assert_eq!(r32, g32, "compact_u32 n={n}");
    }
}

#[test]
fn test_prefix_sums_and_bigrams() {
    let mut rng = Rng::new(0x7777);
    for &n in BOUNDARY_SIZES {
        let vals: Vec<u32> = (0..n).map(|_| rng.next_u32() & 0x000f_ffff).collect();
        let mut r = vec![0u32; n];
        let mut g = vec![0u32; n];
        let sr = ref_impl::exclusive_prefix_sum_u32(&vals, &mut r);
        let sg = ck::exclusive_prefix_sum_u32(&vals, &mut g);
        assert_eq!(sr, sg, "prefix sum total n={n}");
        assert_eq!(r, g, "prefix sum array n={n}");
    }
    // 10,000 random 16-lane prefix_bigrams_16 checks including all-zero
    for t in 0..10_000 {
        let mut vals = [0u32; 16];
        if t > 0 {
            for v in vals.iter_mut() {
                *v = if rng.gen_range(2) == 0 { 0 } else { rng.next_u32() & 0x00ff_ffff };
            }
        }
        let mut sr = rng.next_u32();
        let mut sg = sr;
        let mut or = [0u32; 16];
        let mut og = [0u32; 16];
        let mr = ref_impl::prefix_bigrams_16(&vals, &mut sr, &mut or);
        let mg = ck::prefix_bigrams_16(&vals, &mut sg, &mut og);
        assert_eq!(mr, mg);
        assert_eq!(sr, sg);
        assert_eq!(or, og);
    }
}

#[test]
fn test_select64_pdep_pext_stress() {
    let mut rng = Rng::new(0x8888);
    // All 65 k values on edge words
    for word in [0u64, 1, u64::MAX, 0x8000_0000_0000_0000, 0x0101_0101_0101_0101] {
        for k in 0..=65 {
            assert_eq!(ref_impl::select64(word, k), ck::select64(word, k));
        }
    }
    let srcs: Vec<u64> = (0..10_000).map(|_| rng.next_u64()).collect();
    let masks: Vec<u64> = (0..10_000).map(|_| rng.next_u64()).collect();
    let mut out_d = vec![0u64; srcs.len()];
    let mut out_e = vec![0u64; srcs.len()];
    ck::pdep64_batch(&srcs, &masks, &mut out_d);
    ck::pext64_batch(&srcs, &masks, &mut out_e);
    for i in 0..srcs.len() {
        assert_eq!(out_d[i], ref_impl::pdep64(srcs[i], masks[i]));
        assert_eq!(out_e[i], ref_impl::pext64(srcs[i], masks[i]));
    }
}

#[test]
fn test_streamvbyte_roundtrip_and_bounds() {
    let (shuf_lut, len_lut) = ck::build_svb_decode_lut();
    let mut rng = Rng::new(0x9999);
    for &n in BOUNDARY_SIZES {
        let vals: Vec<u32> = (0..n)
            .map(|_| match rng.gen_range(4) {
                0 => rng.next_u32() & 0xff,
                1 => rng.next_u32() & 0xffff,
                2 => rng.next_u32() & 0x00ff_ffff,
                _ => rng.next_u32(),
            })
            .collect();
        let (mut keys, mut data) = (Vec::new(), Vec::new());
        ck::streamvbyte_pack(&vals, &mut keys, &mut data);
        let mut out_ref = vec![0u32; n];
        let mut out_ck = vec![0u32; n];
        ref_impl::streamvbyte_unpack(&keys, &data, n, &mut out_ref);
        ck::streamvbyte_unpack(&keys, &data, n, &shuf_lut, &len_lut, &mut out_ck);
        assert_eq!(out_ref, vals, "svb ref roundtrip n={n}");
        assert_eq!(out_ck, vals, "svb simd roundtrip n={n}");
    }
}

#[test]
#[should_panic(expected = "truncated streamvbyte data")]
fn test_streamvbyte_truncated_panics_safely() {
    let (shuf_lut, len_lut) = ck::build_svb_decode_lut();
    let keys = [0xffu8]; // four 4-byte ints => needs 16 bytes
    let data = [1u8, 2, 3];
    let mut out = [0u32; 4];
    ck::streamvbyte_unpack(&keys, &data, 4, &shuf_lut, &len_lut, &mut out);
}

#[test]
fn test_rle1_quartet_scan_boundaries_and_stress() {
    for &n in BOUNDARY_SIZES {
        for pat in [b"aaaa".as_slice(), b"aaab", b"abba", b"abbb"] {
            let bytes: Vec<u8> = (0..n).map(|i| pat[i % pat.len()]).collect();
            let (mut r, mut g) = (Vec::new(), Vec::new());
            ref_impl::rle1_quartet_scan(&bytes, &mut r);
            ck::rle1_quartet_scan(&bytes, &mut g);
            assert_eq!(r, g, "rle1 quartet mismatch n={n}");
        }
    }
    let mut rng = Rng::new(0xaaaa);
    for _ in 0..10_000 {
        let n = rng.gen_range(80);
        let bytes: Vec<u8> = (0..n).map(|_| (rng.gen_range(2)) as u8).collect();
        let (mut r, mut g) = (Vec::new(), Vec::new());
        ref_impl::rle1_quartet_scan(&bytes, &mut r);
        ck::rle1_quartet_scan(&bytes, &mut g);
        assert_eq!(r, g);
    }
}

#[test]
fn test_crc32_bzip2_boundaries_and_seeds() {
    let mut rng = Rng::new(0xbbbb);
    for &n in BOUNDARY_SIZES {
        let mut bytes = vec![0u8; n];
        rng.fill_bytes(&mut bytes);
        for seed in [0u32, !0u32, 0x1234_5678] {
            let r = ref_impl::crc32_bzip2(&bytes, seed);
            let g = ck::crc32_bzip2(&bytes, seed);
            assert_eq!(r, g, "crc32_bzip2 mismatch n={n} seed={seed:#x}");
        }
    }
    // Check known standard check vector for CRC-32/BZIP2 ("123456789" -> 0xFC891918)
    let c = !ck::crc32_bzip2(b"123456789", !0u32);
    assert_eq!(c, 0xFC89_1918);
    // Larger buffer (64 KiB) verifying multi-iteration 512-bit fold
    let mut big = vec![0u8; 65_537];
    rng.fill_bytes(&mut big);
    assert_eq!(ref_impl::crc32_bzip2(&big, !0), ck::crc32_bzip2(&big, !0));
}

#[test]
fn test_periodic_repeat_fill_all_periods_1_to_15() {
    let tbl = ck::build_repeat_table();
    let mut rng = Rng::new(0xcccc);
    for p in 1..=15usize {
        let mut pat = vec![0u8; p];
        rng.fill_bytes(&mut pat);
        for &len in BOUNDARY_SIZES {
            let mut r = vec![0u8; len];
            let mut g = vec![0u8; len];
            ref_impl::periodic_repeat_fill(&pat, len, &mut r);
            ck::periodic_repeat_fill(&pat, len, &tbl, &mut g);
            assert_eq!(r, g, "periodic_repeat_fill mismatch p={p} len={len}");
        }
    }
}

#[test]
fn test_wildcopy_bytes_with_slack() {
    let mut rng = Rng::new(0xdddd);
    for &len in BOUNDARY_SIZES {
        let mut src = vec![0u8; len + 64];
        rng.fill_bytes(&mut src);
        let mut dst_ref = vec![0u8; len + 64];
        let mut dst_ck = vec![0u8; len + 64];
        ref_impl::wildcopy_bytes(&src, &mut dst_ref, len);
        ck::wildcopy_bytes(&src, &mut dst_ck, len);
        assert_eq!(&dst_ref[..len], &dst_ck[..len], "wildcopy len={len}");
    }
}

#[test]
fn test_run_lanes_scatter_boundaries_and_stress() {
    let mut rng = Rng::new(0xeeee);
    for &n in BOUNDARY_SIZES {
        let ll: Vec<u8> = match n % 3 {
            0 => vec![42u8; n], // triggers uniform 16-byte run fast path
            1 => (0..n).map(|i| (i / 16 % 4) as u8).collect(),
            _ => (0..n).map(|_| rng.next_u8()).collect(),
        };
        let mut counts = [0u32; 256];
        ref_impl::tiled_histogram_u8(&ll, &mut counts);
        let mut tt_ref = vec![0u32; n];
        let mut tt_ck = vec![0u32; n];
        ref_impl::run_lanes_scatter(&ll, &counts, &mut tt_ref);
        ck::run_lanes_scatter(&ll, &counts, &mut tt_ck);
        assert_eq!(tt_ref, tt_ck, "run_lanes_scatter mismatch n={n}");
    }
}

#[test]
#[should_panic(expected = "counts underflow")]
fn test_run_lanes_scatter_malformed_counts_panics() {
    let ll = vec![7u8; 32];
    let mut counts = [0u32; 256];
    counts[7] = 16; // undercounts 32 occurrences
    let mut tt = vec![0u32; 32];
    ck::run_lanes_scatter(&ll, &counts, &mut tt);
}

#[test]
fn test_chase_k8_matches_two_k4() {
    let mut rng = Rng::new(0xffff);
    let mask = 1023u32;
    let edges: Vec<u32> = (0..1024).map(|_| rng.next_u32()).collect();
    let starts: [u32; 8] = std::array::from_fn(|_| rng.next_u32() & mask);
    let a = ref_impl::chase_k4(&edges, [starts[0], starts[1], starts[2], starts[3]], 500, mask);
    let b = ref_impl::chase_k4(&edges, [starts[4], starts[5], starts[6], starts[7]], 500, mask);
    assert_eq!(a ^ b, ck::chase_k8(&edges, starts, 500, mask));
    assert_eq!(0, ck::chase_k8(&edges, starts, 0, mask));
}

#[test]
fn test_real_corpora_bytes_if_present() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let paths = [
        root.join("corpora/wikidata.bz2"),
        root.join("target/breadth-corpora/text.bz2"),
        root.join("target/breadth-corpora/random.bz2"),
        root.join("target/breadth-corpora/onebyte.bz2"),
        root.join("target/breadth-corpora/pattern.bz2"),
        root.join("target/breadth-corpora/runs.bz2"),
        root.join("target/breadth-corpora/records.bz2"),
    ];
    let mut tested = 0usize;
    for p in paths {
        if !p.exists() {
            continue;
        }
        let data = std::fs::read(&p).unwrap();
        let slice = &data[..data.len().min(65_536)];
        assert_eq!(ref_impl::crc32_bzip2(slice, !0), ck::crc32_bzip2(slice, !0));
        let (mut r, mut g) = (Vec::new(), Vec::new());
        ref_impl::zero_run_scan(slice, &mut r);
        ck::zero_run_scan(slice, &mut g);
        assert_eq!(r, g);
        let (mut r1, mut g1) = (Vec::new(), Vec::new());
        ref_impl::rle1_quartet_scan(slice, &mut r1);
        ck::rle1_quartet_scan(slice, &mut g1);
        assert_eq!(r1, g1);
        assert_eq!(ref_impl::count_eq_u8(slice, 0), ck::count_eq_u8(slice, 0));
        let mut counts = [0u32; 256];
        ref_impl::tiled_histogram_u8(slice, &mut counts);
        let mut tt_r = vec![0u32; slice.len()];
        let mut tt_g = vec![0u32; slice.len()];
        ref_impl::run_lanes_scatter(slice, &counts, &mut tt_r);
        ck::run_lanes_scatter(slice, &counts, &mut tt_g);
        assert_eq!(tt_r, tt_g);
        tested += 1;
    }
    assert!(tested > 0, "expected at least one corpus file to be present on disk");
}

#[cfg(target_arch = "x86_64")]
#[test]
fn test_direct_simd_entry_points_when_supported() {
    if std::arch::is_x86_feature_detected!("avx2")
        && std::arch::is_x86_feature_detected!("bmi1")
        && std::arch::is_x86_feature_detected!("bmi2")
        && std::arch::is_x86_feature_detected!("pclmulqdq")
    {
        let vals = [1u32, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let mut out_r = [0u32; 10];
        let mut out_s = [0u32; 10];
        let sr = ref_impl::exclusive_prefix_sum_u32(&vals, &mut out_r);
        let ss = unsafe { simd::exclusive_prefix_sum_u32_avx2(&vals, &mut out_s) };
        assert_eq!(sr, ss);
        assert_eq!(out_r, out_s);
    }
}

#[test]
fn test_reference_only_algorithms_sanity() {
    // Segmented scan (Blelloch 1990)
    let vals = [3u32, 1, 4, 1, 5, 9, 2];
    let heads = [1u8, 0, 0, 1, 0, 1, 0];
    let mut out = [0u32; 7];
    ref_impl::segmented_scan_add(&vals, &heads, &mut out);
    assert_eq!(out, [3, 4, 8, 1, 6, 9, 11]);

    // Rank512 + wavelet step
    let words = [0b1011_0101u64, 0xffff_0000_ffff_0000u64];
    let dir = ref_impl::Rank512Dir::build(&words);
    assert_eq!(dir.rank1(&words, 0), 0);
    assert_eq!(dir.rank1(&words, 8), 5);
    assert_eq!(dir.rank1(&words, 64), 5);
    assert_eq!(dir.rank1(&words, 128), 37);
    let (bit, pos) = ref_impl::wavelet_step(&words, &dir, 100, 4);
    assert_eq!(bit, 1);
    assert_eq!(pos, 102);

    // Merge path diagonal
    let a = [1u32, 3, 5, 7, 9];
    let b = [2u32, 4, 6, 8, 10];
    let (i, j) = ref_impl::merge_path_diagonal(&a, &b, 5);
    assert_eq!(i + j, 5);
    assert_eq!((i, j), (3, 2));

    // Multisplit 256
    let keys = [3u8, 1, 3, 0, 2, 1];
    let mvals = [30u32, 10, 31, 0, 20, 11];
    let mut offsets = [0u32; 256];
    let mut mout = [0u32; 6];
    ref_impl::multisplit_256(&keys, &mvals, &mut offsets, &mut mout);
    assert_eq!(mout, [0, 10, 11, 20, 30, 31]);

    // Bigram histogram + transpose + bipsi
    let ll = b"abracadabra";
    let mut counts = [0u32; 256];
    ref_impl::tiled_histogram_u8(ll, &mut counts);
    let mut b1 = [0u32; 256];
    ref_impl::exclusive_prefix_sum_u32(&counts, &mut b1);
    let mut b2 = vec![0u32; 65_536];
    ref_impl::bigram_histogram(ll, &b1, b2.as_mut_slice().try_into().unwrap());
    let mut b2t = vec![0u32; 65_536];
    ref_impl::transpose_256_u32(
        b2.as_slice().try_into().unwrap(),
        b2t.as_mut_slice().try_into().unwrap(),
    );
    assert_eq!(b2[(b'a' as usize) << 8 | (b'r' as usize)], b2t[(b'r' as usize) << 8 | (b'a' as usize)]);
    let mut bipsi = vec![0u32; ll.len()];
    ref_impl::build_bipsi_symbol_rows(ll, &counts, &mut bipsi);
    assert_eq!(bipsi.len(), ll.len());

    // First symbols coarse lookup
    let mut first = Vec::new();
    let mut ends = [0u32; 256];
    ref_impl::build_first_symbols_coarse(&b1, ll.len(), &mut first, &mut ends);
    for (c, &cnt) in counts.iter().enumerate() {
        for off in 0..cnt {
            assert_eq!(ref_impl::lookup_first_symbol_coarse(&first, &ends, b1[c] + off), c as u8);
        }
    }

    // MTF shift byte
    let mut mtf_st: [u8; 256] = std::array::from_fn(|i| i as u8);
    assert_eq!(ref_impl::mtf_shift_byte(&mut mtf_st, 3), 3);
    assert_eq!(mtf_st[0..4], [3, 0, 1, 2]);
}

#[test]
fn test_mtf_front_shift_ssse3_exhaustive_and_stream() {
    let lut = ck::build_mtf_shuf_lut();
    // Exhaustive single-move test for every index 0..=255
    for idx in 0..=255u8 {
        let mut r: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut s = r;
        let sr = ref_impl::mtf_shift_byte(&mut r, idx);
        let ss = ck::mtf_front_shift(&mut s, idx, &lut);
        assert_eq!(sr, ss, "mtf return mismatch idx={idx}");
        assert_eq!(r, s, "mtf state mismatch idx={idx}");
    }
    // 10,000-step mixed near/far stream
    let mut rng = Rng::new(0x1234_5678);
    let mut r: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut s = r;
    for step in 0..10_000 {
        let idx = match rng.gen_range(10) {
            0..=4 => rng.gen_range(16) as u8,
            5..=8 => (16 + rng.gen_range(16)) as u8,
            _ => rng.next_u8(),
        };
        assert_eq!(
            ref_impl::mtf_shift_byte(&mut r, idx),
            ck::mtf_front_shift(&mut s, idx, &lut),
            "mtf stream sym mismatch step={step}"
        );
        assert_eq!(r, s, "mtf stream state mismatch step={step}");
    }
}

#[test]
fn test_remaining_reference_primitives() {
    // FSE decode stream
    let table = [
        ref_impl::FseEntry { new_state_base: 0, symbol: b'A', nb_bits: 1 },
        ref_impl::FseEntry { new_state_base: 0, symbol: b'B', nb_bits: 1 },
    ];
    let mut fse_out = [0u8; 4];
    let end_state = ref_impl::fse_decode_stream(&table, 0, &[0b0000_1010], 4, &mut fse_out);
    assert_eq!(fse_out, [b'A', b'A', b'B', b'A']);
    assert_eq!(end_state, 1);

    // Two-level Huffman decode (all root entries return sym 7 len 2)
    let root = [ref_impl::HuffEntry { sym: 7, len: 2, is_sub: false }; 1024];
    let mut hout = [0u16; 4];
    ref_impl::huff_two_level_decode(&root, &[], &[0xAA, 0xBB], 4, &mut hout);
    assert_eq!(hout, [7, 7, 7, 7]);

    // Huffman DTableX2 decode
    let x2 = [ref_impl::HuffX2Entry { seq: [b'x', b'y'], nb_bits: 3, len: 2 }; 1024];
    let mut xout = [0u8; 5];
    assert_eq!(ref_impl::huff_dtable_x2_decode(&x2, &[0xFF, 0xFF, 0xFF], 5, &mut xout), 5);
    assert_eq!(xout, *b"xyxyx");

    // fib_chain_marks
    let mut marks = Vec::new();
    ref_impl::fib_chain_marks(1024, 8, 3, &mut marks);
    assert_eq!(marks.len(), 5);
    for (m, &pos) in marks.iter().enumerate() {
        assert!((pos >> 8) == m as u32);
    }

    // pointer_jump_step
    let next = [1u32, 2, 3, 4, 4];
    let mut next2 = [0u32; 5];
    ref_impl::pointer_jump_step(&next, &mut next2);
    assert_eq!(next2, [2, 3, 4, 4, 4]);

    // Pass 1 helpers
    let syms = [b'a', b'b', b'c', b'd'];
    let widths = [2u32, 20, 5, 16];
    let mut thick = [0u8; 4];
    ref_impl::pass1_classify_thick(&widths, 16, &mut thick);
    assert_eq!(thick, [0, 1, 0, 0]);
    let mut gaps = Vec::new();
    ref_impl::pass1_gap_profile(&widths, 16, &mut gaps);
    assert_eq!(gaps, vec![2, 21]);
    let mut tord = Vec::new();
    ref_impl::pass1_thin_order(&syms, &widths, 16, &mut tord);
    assert_eq!(tord, vec![(b'a', 2), (b'c', 5), (b'd', 16)]);
    let mut thist = [0u32; 256];
    ref_impl::pass1_thin_hist(&syms, &widths, 16, &mut thist);
    assert_eq!(thist[b'a' as usize], 2);
    assert_eq!(thist[b'b' as usize], 0);
    assert_eq!(thist[b'd' as usize], 16);

    // merge_sorted_u32
    let mut mout = [0u32; 6];
    ref_impl::merge_sorted_u32(&[1, 4, 7], &[2, 3, 9], &mut mout);
    assert_eq!(mout, [1, 2, 3, 4, 7, 9]);
}

#[test]
#[should_panic(expected = "corrupt repeat table step")]
fn test_periodic_repeat_corrupt_table_panics() {
    let mut tbl = ck::build_repeat_table();
    tbl[0][3] = 0; // would infinite-loop in release without fix
    let mut out = [0u8; 32];
    ck::periodic_repeat_fill(b"abc", 32, &tbl, &mut out);
}

#[test]
#[should_panic(expected = "i32::MAX")]
fn test_chase_k8_high_bit_index_panics() {
    let edges = [0u32; 16];
    let _ = ck::chase_k8(&edges, [0x8000_0000; 8], 1, 15);
}

#[test]
#[should_panic(expected = "wildcopy slice too short")]
fn test_wildcopy_short_dst_panics() {
    let src = [1u8; 64];
    let mut dst = [0u8; 4];
    ck::wildcopy_bytes(&src, &mut dst, 16);
}

#[test]
#[should_panic(expected = "huffman x2 entry len")]
fn test_huff_x2_zero_len_panics() {
    let x2 = [ref_impl::HuffX2Entry { seq: [0, 0], nb_bits: 1, len: 0 }; 1024];
    let mut out = [0u8; 4];
    let _ = ref_impl::huff_dtable_x2_decode(&x2, &[0], 4, &mut out);
}
