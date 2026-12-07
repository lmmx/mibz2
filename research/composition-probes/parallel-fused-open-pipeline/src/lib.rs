#![forbid(unsafe_code)]
//! Standalone paid decoder composition probe:
//! `decoder-composition--parallel-fused-open-pipeline`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

/// Construct a valid level-9 bzip2 block whose `est_syms < 0.32 * 900_000` (so it enters
/// `DirectOpenPass1` directly) while its actual block `r/n >= 0.21` overflows `OpenCells::cap`,
/// deterministically exercising `cold_chimeric_fallback`.
pub fn build_chimeric_open_to_random() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(280_000);
    // Low-byte repetitive prefix in BWT space (~80 KiB)
    for i in 0..20_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(3);
        raw.push(if (i & 31) == 0 { 4 } else { 2 });
    }
    // High-byte incompressible payload (~180 KiB -> total est_syms ~ 195k < 288k, r/n ~ 0.69 > 0.21!)
    let mut st = 0x1234_5678_9abc_def0u64;
    for _ in 0..180_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let b = 0x40 + (((st >> 33) as u8) % 180);
        raw.push(b);
    }
    let bz2 = fused_scan_mtf::corpora::bzip2_compress(&raw, 9);
    (raw, bz2)
}

/// Construct a valid level-9 bzip2 block whose BWT prefix passes the 32 KiB probe and whose
/// BWT suffix is dense prose (`m/n ~ 0.42`), exercising dense-`m` chimeric fallback.
pub fn build_chimeric_open_to_text() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(600_000);
    for i in 0..25_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(if (i & 15) == 0 { 3 } else { 1 });
        raw.push(2);
    }
    let words: &[&[u8]] = &[
        b"alpha ", b"beta ", b"gamma ", b"delta ", b"epsilon ", b"zeta ", b"theta ", b"lambda ",
        b"sigma ", b"omega ", b"permute ", b"interval ", b"return ", b"stream ", b"vector ",
        b"decode ", b"window ", b"anchor ", b"symbol ", b"prefix ", b"suffix ", b"kernel ",
        b"bridge ", b"matrix ", b"memory ", b"scalar ", b"buffer ", b"header ", b"footer ",
    ];
    let mut st = 0xfeed_face_cafe_beefu64;
    while raw.len() < 580_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let w = words[((st >> 32) as usize) % words.len()];
        raw.extend_from_slice(w);
        if ((st >> 24) & 7) == 0 {
            let num = format!("{} ", (st >> 16) % 997);
            raw.extend_from_slice(num.as_bytes());
        }
    }
    let bz2 = fused_scan_mtf::corpora::bzip2_compress(&raw, 9);
    (raw, bz2)
}

#[cfg(test)]
mod tests {
    use super::{build_chimeric_open_to_random, build_chimeric_open_to_text};
    use crate::pipeline::{
        decode_parallel_sink, decode_parallel_vec, decode_seq, decode_seq_sink, BlockEngine,
        MagicFinder,
    };
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, bzip2_compress,
        sha256_hex,
    };

    fn assert_all_engines_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: shipped decode mismatch");
        let want_hash = sha256_hex(raw);

        for engine in [
            BlockEngine::UnfusedOpen,
            BlockEngine::P1MaxRunsOpen,
            BlockEngine::P2StreamOpenBailout,
        ] {
            let (out_seq, _) = decode_seq(bz2, engine).expect(name);
            assert_eq!(sha256_hex(&out_seq), want_hash, "{name}: seq {engine:?}");

            let mut sink_out = Vec::with_capacity(raw.len());
            decode_seq_sink(bz2, engine, |c| sink_out.extend_from_slice(c)).expect(name);
            assert_eq!(sha256_hex(&sink_out), want_hash, "{name}: seq_sink {engine:?}");

            for finder in [MagicFinder::Avx2, MagicFinder::SafeF4] {
                for threads in [1usize, 2usize] {
                    let (out_par, _) =
                        decode_parallel_vec(bz2, threads, engine, finder).expect(name);
                    assert_eq!(
                        sha256_hex(&out_par),
                        want_hash,
                        "{name}: par_vec {engine:?} {finder:?} t={threads}"
                    );
                    let mut par_sink = Vec::with_capacity(raw.len());
                    decode_parallel_sink(bz2, threads, engine, finder, |c| {
                        par_sink.extend_from_slice(c)
                    })
                    .expect(name);
                    assert_eq!(
                        sha256_hex(&par_sink),
                        want_hash,
                        "{name}: par_sink {engine:?} {finder:?} t={threads}"
                    );
                }
            }
        }
    }

    #[test]
    fn exactness_all_eight_corpora() {
        let corpora = build_corpora();
        for c in &corpora {
            assert_all_engines_exact(c.name, &c.raw, &c.bz2);
        }
    }

    #[test]
    fn adversarial_alpha258_cross_chunk_multistream_false_magic() {
        let (r1, b1) = build_alpha258_fixture();
        assert_all_engines_exact("alpha258", &r1, &b1);

        let (r2, b2) = build_cross_chunk_run_fixture();
        assert_all_engines_exact("cross_chunk", &r2, &b2);

        let (r3, b3) = build_multistream_fixture();
        assert_all_engines_exact("multistream_4x", &r3, &b3);
        let (_, st3) = decode_parallel_vec(
            &b3,
            2,
            BlockEngine::P2StreamOpenBailout,
            MagicFinder::Avx2,
        )
        .unwrap();
        assert_eq!(st3.streams, 4);
        assert_eq!(st3.real_blocks, 4);

        let (r4, b4) = build_false_magic_stream();
        assert_all_engines_exact("false_magic_8x", &r4, &b4);
        for finder in [MagicFinder::Avx2, MagicFinder::SafeF4] {
            let (out, st) =
                decode_parallel_vec(&b4, 2, BlockEngine::P2StreamOpenBailout, finder).unwrap();
            assert_eq!(out, r4);
            assert!(
                st.false_magics_rejected >= 8,
                "{finder:?}: expected >= 8 false magics rejected, got {}",
                st.false_magics_rejected
            );
        }
    }

    #[test]
    fn adversarial_chimeric_open_to_random_and_text_trigger_cold_fallback() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_engines_exact("chimeric_open_to_random", &r1, &b1);
        let (_, st1) = decode_seq(&b1, BlockEngine::P2StreamOpenBailout).unwrap();
        assert!(
            st1.routes.blocks_chimeric_fallback >= 1,
            "chimeric_open_to_random must trigger cold_chimeric_fallback; got {:?}",
            st1.routes
        );

        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_engines_exact("chimeric_open_to_text", &r2, &b2);
        let (_, st2) = decode_seq(&b2, BlockEngine::P2StreamOpenBailout).unwrap();
        assert!(
            st2.routes.blocks_chimeric_fallback >= 1 || st2.routes.blocks_col_early_bailout >= 1,
            "chimeric_open_to_text must trigger fallback or bailout; got {:?}",
            st2.routes
        );
    }

    #[test]
    fn boundary_block_sizes_and_periodic_cycles() {
        for &sz in &[1usize, 2, 17, 255, 256, 1000, 32767, 32768, 32769] {
            // Periodic 1-byte cycle
            let periodic = vec![b'A'; sz];
            let bz_p = bzip2_compress(&periodic, 1);
            assert_all_engines_exact(&format!("periodic_{sz}"), &periodic, &bz_p);

            // Structured non-periodic around probe boundary
            let mut mixed = Vec::with_capacity(sz);
            for i in 0..sz {
                mixed.push(b'a' + ((i * 7 + (i >> 4)) % 26) as u8);
            }
            let bz_m = bzip2_compress(&mixed, 9);
            assert_all_engines_exact(&format!("mixed_{sz}"), &mixed, &bz_m);
        }
    }

    #[test]
    fn malformed_errorkind_parity_all_thirteen_cases() {
        for (label, bytes) in build_malformed_cases() {
            let want = mibz2::decode(&bytes).expect_err(label).kind;
            for engine in [
                BlockEngine::UnfusedOpen,
                BlockEngine::P1MaxRunsOpen,
                BlockEngine::P2StreamOpenBailout,
            ] {
                let got_seq = decode_seq(&bytes, engine).expect_err(label);
                assert_eq!(want, got_seq, "{label}: seq {engine:?}");
                for finder in [MagicFinder::Avx2, MagicFinder::SafeF4] {
                    let got_par = decode_parallel_vec(&bytes, 2, engine, finder).expect_err(label);
                    assert_eq!(want, got_par, "{label}: par {engine:?} {finder:?}");
                }
            }
        }
    }
}
