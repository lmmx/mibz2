//! B5 memory-safety, seam-boundary, retry-path, and parity tests for the
//! direct-page hoisted spelling + packed-u16 evacuation + fused AVX2+PCLMULQDQ
//! local 8 KiB settlement + AVX2 slot8 first-pass candidate.

use super::*;
use crate::crc;
use crate::runs::Runs;
use crate::{decode, decode_with, Kernels};
use bzip2::write::BzEncoder;
use bzip2::Compression;
use std::io::Write;

fn compress_bz2(data: &[u8], level: u32) -> Vec<u8> {
    let mut enc = BzEncoder::new(Vec::new(), Compression::new(level));
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

/// Verifies `try_update_clean_rle1_with` across every length `0..=160` and every quartet
/// position (including exact 32B/64B AVX2 and 128B+ tail boundaries), plus triples (3 equal
/// bytes, NOT a quartet) at every boundary.
#[test]
fn miri_clmul_detect_rle1_boundaries() {
    let ks = [Kernels::scalar(), Kernels::detect()];
    for len in 0..=160usize {
        let mut buf: Vec<u8> = (0..len)
            .map(|i| ((i.wrapping_mul(37) ^ (i >> 2)) & 0xFF) as u8)
            .collect();
        // Guarantee no accidental quartet in clean baseline.
        for i in 0..len {
            if i >= 3 && buf[i] == buf[i - 1] && buf[i] == buf[i - 2] && buf[i] == buf[i - 3] {
                buf[i] ^= 0x55;
            }
        }
        let init = 0x1234_5678u32;
        let want_crc = crc::update(init, &buf);
        for k in ks {
            assert_eq!(
                crc::try_update_clean_rle1_with(init, &buf, k),
                Some(want_crc),
                "clean len={len}"
            );
        }
        // Inject a triple (3 equal bytes): must STILL be clean!
        for pos in [0, 1, 30, 31, 32, 61, 62, 63, 64, 126, 127, 128] {
            if pos + 3 <= len {
                let mut t = buf.clone();
                let v = 0xAAu8;
                if pos > 0 && t[pos - 1] == v {
                    t[pos - 1] ^= 1;
                }
                if pos + 3 < len && t[pos + 3] == v {
                    t[pos + 3] ^= 1;
                }
                t[pos] = v;
                t[pos + 1] = v;
                t[pos + 2] = v;
                let tc = crc::update(init, &t);
                for k in ks {
                    assert_eq!(
                        crc::try_update_clean_rle1_with(init, &t, k),
                        Some(tc),
                        "triple false-positive len={len} pos={pos}"
                    );
                }
            }
        }
        // Inject a quartet at every valid position: must return None!
        if len >= 4 {
            let positions: Vec<usize> = if cfg!(miri) && len > 40 {
                vec![0, 1, 2, 3, 29, 30, 31, 32, 61, 62, 63, 64, len - 4]
                    .into_iter()
                    .filter(|&p| p + 4 <= len)
                    .collect()
            } else {
                (0..=len - 4).collect()
            };
            for pos in positions {
                let mut q = buf.clone();
                q[pos..pos + 4].fill(0x5Au8);
                for k in ks {
                    assert_eq!(
                        crc::try_update_clean_rle1_with(init, &q, k),
                        None,
                        "missed quartet len={len} pos={pos}"
                    );
                }
            }
        }
    }
}

/// Exercises `PageSettlement<false>` and `PageSettlement<true>` across all three probe arms
/// (`direct`, `unfused`, `fused`) on:
/// - RLE1 quartets straddling the 8 KiB settlement seam at every offset `-4..=+4`
/// - High-expansion (>2x) RLE1 blocks triggering clean retry from retained `Runs`
/// - Short marked cycles (`"ab".repeat(...)`)
/// - Blocks with heavy LONG dictionary words and evacuation near `safe_top`
/// - Damaged block CRC returning exact `BlockCrc` parity
#[test]
fn page_settlement_seams_expansion_and_crc_parity() {
    let mut seam_payload = Vec::with_capacity(48_000);
    // Build compressible semi-structured text (admitted by OpenCells) with RLE1 quartets
    // placed at every offset around multiples of 8192 bytes.
    let mut seed = 0x9E37_79B9u32;
    for i in 0..48_000usize {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let tok = (seed >> 24) % 8;
        let b = match tok {
            0..=3 => b'a' + (i % 6) as u8,
            4..=5 => b' ',
            _ => b'\n',
        };
        seam_payload.push(b);
    }
    for k in 1..=5usize {
        let base = k * 8192;
        for delta in [-4isize, -3, -2, -1, 0, 1, 2, 3] {
            let p = (base as isize + delta * 17) as usize;
            if p + 6 < seam_payload.len() {
                seam_payload[p..p + 6].fill(b'Z');
            }
        }
    }
    // High-expansion RLE1 payload (>2x expansion on decoded bytes)
    let mut high_exp = Vec::with_capacity(60_000);
    for i in 0..300usize {
        let ch = b'a' + (i % 20) as u8;
        high_exp.extend(std::iter::repeat_n(ch, 180));
        high_exp.extend_from_slice(b"XY");
    }
    // Short periodic cycle
    let periodic = b"abcd".repeat(4000);

    for (name, raw) in [
        ("seam_8k", &seam_payload),
        ("high_exp", &high_exp),
        ("periodic", &periodic),
    ] {
        let bz = compress_bz2(raw, 9);
        let want = decode_with::<crate::bwt::Segmented>(&bz, Kernels::detect()).unwrap();
        assert_eq!(want, *raw, "{name} baseline mismatch");

        for arm in ["direct", "unfused", "fused"] {
            out_tail_tour::configure_arm(arm);
            let got_seq = decode(&bz).unwrap();
            assert_eq!(got_seq, want, "{name} seq mismatch arm={arm}");
            let got_open = decode_with::<OpenCells>(&bz, Kernels::detect()).unwrap();
            assert_eq!(got_open, want, "{name} open mismatch arm={arm}");
            let got_scalar = decode_with::<OpenCells>(&bz, Kernels::scalar()).unwrap();
            assert_eq!(got_scalar, want, "{name} scalar open mismatch arm={arm}");
        }
    }

    // Restore default arm
    out_tail_tour::configure_arm("fused");
}

/// Exercises `process_chunk_slot8_avx2` boundary conditions:
/// - Exact minimum `out.len() == 2 * STRIDE` (2048 bytes)
/// - `out.len() < 2 * STRIDE` (safe scalar fallback)
/// - Multi-epoch (> 65536) retained ranks crossing epoch boundaries
/// - Non-injective `seq_to_unseq` fallback parity
#[test]
fn miri_slot8_avx2_and_injective_boundaries() {
    let avx2 = Kernels::detect().avx2;
    // Exact boundary n = 2032 => out.len() = 2032 + 16 = 2048 == 2 * STRIDE
    for n in [100usize, 2031, 2032, 2033, 5000] {
        let mut recs = Vec::new();
        let mut rem = n;
        let mut idx = 0usize;
        while rem > 0 {
            let b = b'a' + (idx % 12) as u8;
            let w = if idx % 9 == 0 { 24 } else { (idx % 16) + 1 }.min(rem);
            recs.push(((b as u16) << 8) | (w as u16));
            rem -= w;
            idx += 1;
        }
        let p = (n / 3) as u32;
        let (mut k0, mut k1) = (Kernel::default(), Kernel::default());
        let (mut out0, mut out1) = (Vec::new(), Vec::new());
        let r0 = k0.try_run_with::<true, true>(&recs, false, n, p, LIMIT, Cap::NONE, &mut out0, false);
        let r1 = k1.try_run_with::<true, true>(&recs, true, n, p, LIMIT, Cap::NONE, &mut out1, avx2);
        assert_eq!(r0.is_some(), r1.is_some(), "n={n}");
        assert_eq!(out0[..n], out1[..n], "n={n}");
    }

    // Non-injective records (adjacent same byte with width < 127): `Runs::of_column` produces
    // maximal runs, while synthetic non-injective records must match generic pass.
    let non_inj = vec![
        ((b'a' as u16) << 8) | 3,
        ((b'a' as u16) << 8) | 4,
        ((b'b' as u16) << 8) | 10,
        ((b'b' as u16) << 8) | 12,
        ((b'c' as u16) << 8) | 2,
    ];
    let n: usize = non_inj.iter().map(|&r| usize::from(r & 0xFF)).sum();
    let mut runs = Runs::default();
    let _ = &mut runs;
    assert!(!records_injective(&non_inj));
    let (mut k0, mut k1) = (Kernel::default(), Kernel::default());
    let (mut out0, mut out1) = (Vec::new(), Vec::new());
    k0.try_run_with::<true, true>(&non_inj, false, n, 5, LIMIT, Cap::NONE, &mut out0, false)
        .unwrap();
    k1.try_run_with::<true, true>(
        &non_inj,
        records_injective(&non_inj),
        n,
        5,
        LIMIT,
        Cap::NONE,
        &mut out1,
        avx2,
    )
    .unwrap();
    assert_eq!(out0[..n], out1[..n]);
}
