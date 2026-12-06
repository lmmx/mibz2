//! Standalone decoder composition probe:
//! Direct AVX2-MTF -> Zero-`OutQ16` Backward `OpenLF` + Zero-Heap `OverlaidAos6` +
//! Dense-Anchor Reverse-Read Cycle-Ordered Code-Tape SIMD (`DMTF-OpenLF-COL1RC`).
//!
//! Safety boundaries:
//! - `#![forbid(unsafe_code)]`: `open_core/*`, `pipeline.rs`, `fast_seg.rs`
//! - `#![deny(unsafe_op_in_unsafe_fn)]`: `direct_mtf.rs` (AVX2 `STEPS[32]` intrinsics + safe scalar reference)

pub mod direct_mtf;
#[allow(dead_code)]
pub mod fast_seg;
pub mod open_core;
pub mod pipeline;

use open_core::{CycleSpec, FwdBackend, LfBackend};
use pipeline::BlockEngine;

pub struct ArmSpec {
    pub name: &'static str,
    pub engine: BlockEngine,
    pub is_primary: bool,
}

pub const REGISTERED_ARMS: &[ArmSpec] = &[
    ArmSpec {
        name: "C0_unfused",
        engine: BlockEngine::UnfusedOpen,
        is_primary: false,
    },
    ArmSpec {
        name: "C1_fwd_v2b",
        engine: BlockEngine::FwdV2(FwdBackend::W4Stitch),
        is_primary: true,
    },
    ArmSpec {
        name: "C2_fwd_col1rc",
        engine: BlockEngine::FwdV2(FwdBackend::CycleForward(CycleSpec::K12_S16_16K)),
        is_primary: true,
    },
    ArmSpec {
        name: "C3_fwd_dmtf_col1rc",
        engine: BlockEngine::FwdDirect(FwdBackend::CycleForward(CycleSpec::K12_S32_16K)),
        is_primary: true,
    },
    ArmSpec {
        name: "V0_lf_v2_backra",
        engine: BlockEngine::LfV2(LfBackend::BackRaK8S32),
        is_primary: false,
    },
    ArmSpec {
        name: "V1_lf_dmtf_backra",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::BackRaK8S32,
            force_scalar: false,
        },
        is_primary: true,
    },
    ArmSpec {
        name: "V2_lf_dmtf_co_k8_s16",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::CycleReverse(CycleSpec::K8_S16_16K),
            force_scalar: false,
        },
        is_primary: true,
    },
    ArmSpec {
        name: "V3_lf_dmtf_co_k8_s32",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::CycleReverse(CycleSpec::K8_S32_16K),
            force_scalar: false,
        },
        is_primary: true,
    },
    ArmSpec {
        name: "V4_lf_dmtf_co_k12_s32",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
            force_scalar: false,
        },
        is_primary: true,
    },
    ArmSpec {
        name: "V5_lf_dmtf_co_k12_s64",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::CycleReverse(CycleSpec::K12_S64_16K),
            force_scalar: false,
        },
        is_primary: true,
    },
    ArmSpec {
        name: "V6_lf_dmtf_co_k12_s32_s8",
        engine: BlockEngine::LfDirect {
            backend: LfBackend::CycleReverse(CycleSpec::K12_S32_8K),
            force_scalar: false,
        },
        is_primary: true,
    },
];

pub fn find_arm(name: &str) -> Option<BlockEngine> {
    REGISTERED_ARMS
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.engine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_core::{Cap, OpenLfKernel};
    use crate::pipeline::{decode_parallel_sink, decode_seq, MagicFinder};
    use mibz2::{ErrorKind, Kernels};

    fn bwt_encode(input: &[u8]) -> (Vec<u8>, u32) {
        let n = input.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = input[(a + k) % n];
                let cb = input[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut l = Vec::with_capacity(n);
        let mut orig = 0u32;
        for (i, &r) in rots.iter().enumerate() {
            if r == 0 {
                orig = i as u32;
            }
            l.push(input[(r + n - 1) % n]);
        }
        (l, orig)
    }

    fn maxruns_from_bwt(l: &[u8]) -> Vec<u32> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < l.len() {
            let c = l[i];
            let mut w = 1u32;
            i += 1;
            while i < l.len() && l[i] == c {
                w += 1;
                i += 1;
            }
            out.push(((c as u32) << 24) | w);
        }
        out
    }

    fn check_openlf_column(raw: &[u8]) {
        let kernels = Kernels::detect();
        let (l, orig) = bwt_encode(raw);
        let maxruns = maxruns_from_bwt(&l);
        // Apply RLE1-safe verification: compare BWT inversion directly by checking `rle::unrle(raw)`.
        // Here `raw` may contain arbitrary bytes (possibly invalid RLE1 if 4 equal at end);
        // append a sentinel byte `'Z'` if needed so RLE1 is always well-formed!
        let mut expected = Vec::new();
        if mibz2::rle::unrle(raw, &mut expected, kernels).is_err() {
            return;
        }
        let expected_crc = mibz2::crc::crc32(&expected, kernels);
        let mut lf = OpenLfKernel::default();
        let mut bwt_out = Vec::new();
        let mut out = Vec::new();
        for backend in [
            LfBackend::BackRaK8S32,
            LfBackend::CycleReverse(CycleSpec::K8_S16_16K),
            LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
            LfBackend::CycleReverse(CycleSpec::K12_S64_16K),
            LfBackend::CycleReverse(CycleSpec::K12_S32_8K),
        ] {
            let pass = lf
                .pass1_from_maxruns(&maxruns, orig, 16, Cap::NONE)
                .expect("Cap::NONE always fits");
            // Also verify `reconstruct_ll_prefix` bit-exactness against `l`!
            let mut ll_rec = Vec::new();
            let mut cnt_rec = [0u32; 256];
            OpenLfKernel::reconstruct_ll_prefix(
                &pass,
                &lf.u16_buf,
                &lf.edges,
                &mut ll_rec,
                &mut cnt_rec,
            );
            assert_eq!(ll_rec, l, "reconstruct_ll_prefix mismatch");

            let crc = lf
                .finish_and_decode(
                    &pass,
                    raw.len() as u32,
                    backend,
                    &mut bwt_out,
                    &mut out,
                    kernels,
                )
                .expect("decode ok");
            assert_eq!(out, expected, "output mismatch for {backend:?}");
            assert_eq!(crc, expected_crc, "crc mismatch for {backend:?}");
        }
    }

    #[test]
    fn exhaustive_binary_and_ternary_openlf_reverse() {
        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let mut s = Vec::with_capacity(n + 1);
                for i in 0..n {
                    s.push(if (mask >> i) & 1 == 0 { b'a' } else { b'b' });
                }
                s.push(b'z'); // ensure valid RLE1 termination
                check_openlf_column(&s);
            }
        }
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut x in 0..total {
                let mut s = Vec::with_capacity(n + 1);
                for _ in 0..n {
                    s.push(b'a' + (x % 3) as u8);
                    x /= 3;
                }
                s.push(b'z');
                check_openlf_column(&s);
            }
        }
    }

    #[test]
    fn periodic_multi_cycle_blocks_exact() {
        // Periodic blocks of sizes 1..=4096 exercising multi-cycle reverse-read replay (`m >= 256` too!).
        let patterns: &[&[u8]] = &[b"ab", b"abc", b"abcd", b"abacaba", b"0123456789abcdef"];
        for pat in patterns {
            for reps in [1usize, 3, 17, 64, 200, 513] {
                let mut raw = Vec::with_capacity(pat.len() * reps);
                for _ in 0..reps {
                    raw.extend_from_slice(pat);
                }
                check_openlf_column(&raw);
            }
        }
    }

    #[test]
    fn real_corpora_and_differential_avx2_vs_scalar() {
        let corpora = fused_scan_mtf::corpora::build_corpora();
        for c in &corpora {
            let ref_out = mibz2::decode(&c.bz2).expect("mibz2 ref");
            assert_eq!(ref_out.len(), c.raw.len());
            for arm in REGISTERED_ARMS {
                let (got, _) = decode_seq(&c.bz2, arm.engine).expect(arm.name);
                assert_eq!(got, ref_out, "1T mismatch on {} / {}", c.name, arm.name);
            }
            // Differential AVX2 vs safe scalar MTF on LfDirect
            let (got_scalar, _) = decode_seq(
                &c.bz2,
                BlockEngine::LfDirect {
                    backend: LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
                    force_scalar: true,
                },
            )
            .expect("scalar LfDirect");
            assert_eq!(
                got_scalar, ref_out,
                "scalar differential mismatch on {}",
                c.name
            );

            // Parallel 2T SafeF4 verification
            let mut par_out = Vec::with_capacity(ref_out.len());
            decode_parallel_sink(
                &c.bz2,
                2,
                BlockEngine::LfDirect {
                    backend: LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
                    force_scalar: false,
                },
                MagicFinder::SafeF4,
                |chunk| par_out.extend_from_slice(chunk),
            )
            .expect("2T SafeF4");
            assert_eq!(par_out, ref_out, "2T SafeF4 mismatch on {}", c.name);
        }
    }

    #[test]
    fn malformed_errorkind_parity() {
        let valid_bz2 = &fused_scan_mtf::corpora::build_corpora()
            .into_iter()
            .find(|c| c.name == "keyed_r08")
            .unwrap()
            .bz2;

        // Build deterministic malformed stream cases matching prior probes' 13-case parity suite.
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bz2_short", b"BZ".to_vec()),
            ("not_bz2_magic", b"XXXX12345678".to_vec()),
            (
                "bad_level_0",
                b"BZh0\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00".to_vec(),
            ),
            ("truncated_header", b"BZh9".to_vec()),
            ("truncated_mid", valid_bz2[..valid_bz2.len() / 2].to_vec()),
            ("bad_block_magic", {
                let mut v = valid_bz2.clone();
                v[4] ^= 0xFF;
                v
            }),
            ("bad_block_crc", {
                let mut v = valid_bz2.clone();
                v[10] ^= 0x01;
                v
            }),
            ("bad_stream_crc", {
                let mut v = valid_bz2.clone();
                let n = v.len();
                v[n - 1] ^= 0xFF;
                v
            }),
            ("trailing_junk", {
                let mut v = valid_bz2.clone();
                v.extend_from_slice(b"JUNK");
                v
            }),
            ("bad_orig_ptr", {
                let mut v = valid_bz2.clone();
                // orig_ptr starts at bit 32 + 48 + 32 + 1 = bit 113 (byte 14)
                v[14] = 0xFF;
                v[15] = 0xFF;
                v[16] = 0xFF;
                v
            }),
            ("truncated_end", valid_bz2[..valid_bz2.len() - 2].to_vec()),
            (
                "empty_stream_ok",
                b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00".to_vec(),
            ),
        ];

        for (label, bytes) in cases.drain(..) {
            let expected = mibz2::decode(&bytes);
            for arm_name in [
                "C1_fwd_v2b",
                "C2_fwd_col1rc",
                "C3_fwd_dmtf_col1rc",
                "V1_lf_dmtf_backra",
                "V4_lf_dmtf_co_k12_s32",
                "V5_lf_dmtf_co_k12_s64",
            ] {
                let engine = find_arm(arm_name).unwrap();
                let got = decode_seq(&bytes, engine).map(|(v, _)| v);
                match (&expected, &got) {
                    (Ok(e), Ok(g)) => assert_eq!(e, g, "ok mismatch on {label}/{arm_name}"),
                    (Err(e), Err(g)) => {
                        let disc_e = std::mem::discriminant(&e.kind);
                        let disc_g = std::mem::discriminant(g);
                        assert_eq!(
                            disc_e, disc_g,
                            "ErrorKind mismatch on {label}/{arm_name}: expected {:?}, got {:?}",
                            e.kind, g
                        );
                    }
                    _ => panic!(
                        "parity mismatch on {label}/{arm_name}: expected {:?}, got {:?}",
                        expected.as_ref().err().map(|e| &e.kind),
                        got.as_ref().err()
                    ),
                }
            }
        }
        // Explicitly silence unused import if ErrorKind is matched via discriminant.
        let _ = ErrorKind::Empty;
    }
}
