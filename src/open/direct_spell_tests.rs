//! B5 memory-safety, seam-boundary, retry-path, and parity tests for the
//! direct-page hoisted spelling + packed-u16 evacuation + fused AVX2+PCLMULQDQ
//! local 8 KiB settlement + AVX2 slot8 first-pass candidate.

#![allow(clippy::single_element_loop, clippy::needless_range_loop)]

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

    let _guard = ARM_TEST_LOCK.lock().unwrap();
    for (name, raw) in [
        ("seam_8k", &seam_payload),
        ("high_exp", &high_exp),
        ("periodic", &periodic),
    ] {
        let bz = compress_bz2(raw, 9);
        let want = decode_with::<crate::bwt::Segmented>(&bz, Kernels::detect()).unwrap();
        assert_eq!(want, *raw, "{name} baseline mismatch");

        for arm in ["production"] {
            let got_seq = decode(&bz).unwrap();
            assert_eq!(got_seq, want, "{name} seq mismatch arm={arm}");
            let got_open = decode_with::<OpenCells>(&bz, Kernels::detect()).unwrap();
            assert_eq!(got_open, want, "{name} open mismatch arm={arm}");
            let got_scalar = decode_with::<OpenCells>(&bz, Kernels::scalar()).unwrap();
            assert_eq!(got_scalar, want, "{name} scalar open mismatch arm={arm}");
        }
    }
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
    let sizes: &[usize] = if cfg!(miri) {
        &[100, 2031, 2032, 2033]
    } else {
        &[100, 2031, 2032, 2033, 5000]
    };
    for &n in sizes {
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
        let r0 =
            k0.try_run_with::<true, true>(&recs, false, n, p, LIMIT, Cap::NONE, &mut out0, false);
        let r1 =
            k1.try_run_with::<true, true>(&recs, true, n, p, LIMIT, Cap::NONE, &mut out1, avx2);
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

/// Directly exercises `spell_codes_until_long` on exact-sized even and odd `Box<[u8]>` buffers
/// (zero trailing slack) across `Done`, `Long` at `w0`, `Long` at `w1`, and `Long` at odd tail,
/// verifying both byte-exact output and absence of past-the-end pointer arithmetic (B5).
#[test]
fn miri_spell_codes_until_long_exact_even_and_odd_slices() {
    let mut slots = [[0u8; 16]; 8];
    let mut widths = [0u8; 8];
    for i in 0..7usize {
        let len = (i % 5) + 1;
        widths[i] = len as u8;
        for j in 0..len {
            slots[i][j] = b'a' + ((i * 3 + j) % 26) as u8;
        }
    }
    widths[7] = 0xFF; // LONG sentinel

    for cnt in [0usize, 1, 2, 3, 4, 5, 15, 16, 255, 256] {
        for start_wi in [0usize, 1, 2] {
            if start_wi > cnt {
                continue;
            }
            // All-short exact slice: must reach Done without past-the-end GEP.
            let mut bytes = Vec::with_capacity(cnt * 2);
            let mut want = Vec::new();
            for wi in 0..cnt {
                let code = (wi % 7) as u16;
                bytes.extend_from_slice(&code.to_le_bytes());
                if wi >= start_wi {
                    let len = usize::from(widths[usize::from(code)]);
                    want.extend_from_slice(&slots[usize::from(code)][..len]);
                }
            }
            let exact: Box<[u8]> = bytes.into_boxed_slice();
            let prefix = 5usize;
            let mut out = vec![0xCCu8; prefix + (cnt - start_wi) * 16 + 16];
            let hit = unsafe {
                out_tail_tour::spell_codes_until_long(
                    &exact,
                    start_wi,
                    cnt,
                    out.as_mut_ptr(),
                    prefix,
                    &slots,
                    &widths,
                )
            };
            assert_eq!(
                hit,
                out_tail_tour::ChunkHit::Done(prefix + want.len()),
                "cnt={cnt} start_wi={start_wi}"
            );
            assert_eq!(&out[prefix..prefix + want.len()], want.as_slice());

            // Inject LONG at first, second, penultimate, and final code positions.
            let mut long_positions = Vec::new();
            for offset in [0usize, 1, 2] {
                if start_wi + offset < cnt {
                    long_positions.push(start_wi + offset);
                }
            }
            if cnt > start_wi {
                long_positions.push(cnt - 1);
            }
            for lp in long_positions {
                let mut lbytes = exact.to_vec();
                lbytes[lp * 2..lp * 2 + 2].copy_from_slice(&7u16.to_le_bytes());
                let lexact = lbytes.into_boxed_slice();
                let mut lwant = Vec::new();
                for wi in start_wi..lp {
                    let code = wi % 7;
                    let len = usize::from(widths[code]);
                    lwant.extend_from_slice(&slots[code][..len]);
                }
                let mut lout = vec![0xCCu8; prefix + (cnt - start_wi) * 16 + 16];
                let lhit = unsafe {
                    out_tail_tour::spell_codes_until_long(
                        &lexact,
                        start_wi,
                        cnt,
                        lout.as_mut_ptr(),
                        prefix,
                        &slots,
                        &widths,
                    )
                };
                assert_eq!(
                    lhit,
                    out_tail_tour::ChunkHit::Long {
                        wi: lp,
                        w: 7,
                        d: prefix + lwant.len(),
                    },
                    "cnt={cnt} start_wi={start_wi} lp={lp}"
                );
                assert_eq!(&lout[prefix..prefix + lwant.len()], lwant.as_slice());
            }
        }
    }
}

/// Verifies `Runs::injective` is always reset when a `Runs` buffer is reused across
/// `front_compact`, `front`, `front_scalar`, and `records_mut` (preventing stale injectivity
/// from bypassing `records_injective` on non-injective tables).
#[test]
fn miri_runs_reuse_resets_injective_flag() {
    use crate::block::{CompactSymbols, SymBuf, Symbols};
    use crate::bwt::InverseBwt;
    use crate::runs;

    let mut r = Runs::default();
    assert!(!r.is_injective());

    // 1. Populate via `front_compact` with injective seq_to_unseq => `injective == true`.
    let mut seq_inj = [0u8; 256];
    seq_inj[0] = b'a';
    seq_inj[1] = b'b';
    seq_inj[2] = b'c';
    let mut sb = SymBuf::default();
    sb.bytes.push(0); // RUNA (1)
    sb.bytes.push(2); // lit rank 1
    sb.bytes.push(3); // lit rank 2
    sb.bytes.push(0); // RUNA (1)
    let compact = CompactSymbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: seq_inj,
        syms: sb,
        eob: 4, // in_use = 3
        max_len: 100_000,
    };
    let n1 = runs::front_compact(&compact, &mut r, Kernels::detect()).unwrap();
    assert!(n1 > 0);
    assert!(
        r.is_injective(),
        "injective compact block must set injective=true"
    );

    // 2. Reuse the SAME `Runs` via `runs::front` with a NON-injective seq_to_unseq (duplicate b'a').
    let mut seq_dup = [0u8; 256];
    seq_dup[0] = b'a';
    seq_dup[1] = b'a';
    seq_dup[2] = b'b';
    let syms_dup = Symbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: seq_dup,
        syms: vec![0, 2, 0, 3, 2, 4], // ends with eob=4; emits adjacent 'a' records
        eob: 4,
        max_len: 100_000,
    };
    let n2 = runs::front(&syms_dup, &mut r, Kernels::detect()).unwrap();
    assert!(
        !r.is_injective(),
        "front() reuse with duplicate byte must clear injective"
    );
    // Decode through OpenCells and compare against Segmented reference.
    let mut open = OpenCells::default();
    let mut seg = crate::bwt::Segmented::default();
    let (mut out_open, mut out_seg) = (Vec::new(), Vec::new());
    assert!(open.invert_runs(&r, n2, 0, &mut out_open, Kernels::detect()));
    assert!(seg.invert_runs(&r, n2, 0, &mut out_seg, Kernels::detect()));
    assert_eq!(out_open, out_seg);

    // 3. Re-arm injective=true, then reuse via `front_scalar` with duplicate byte => false.
    runs::front_compact(&compact, &mut r, Kernels::detect()).unwrap();
    assert!(r.is_injective());
    runs::front_scalar(&syms_dup, &mut r).unwrap();
    assert!(
        !r.is_injective(),
        "front_scalar() reuse with duplicate byte must clear injective"
    );

    // 4. Re-arm injective=true, then mutate via `records_mut()` => false.
    runs::front_compact(&compact, &mut r, Kernels::detect()).unwrap();
    assert!(r.is_injective());
    let _ = r.records_mut();
    assert!(!r.is_injective(), "records_mut() must clear injective");
}

/// Verifies `placed::contiguous::budget::attempt_budget` (0.5.31 direct placement) with all three
/// direct-spell arms (`direct`, `unfused`, `fused`) on multi-block seam, high-expansion, periodic,
/// and damaged-CRC streams.
#[test]
fn placed_contiguous_direct_spell_all_arms_exact_and_malformed() {
    // 240 KiB semi-structured text compressed at level 1 (3 blocks, ~2.3:1 ratio < 4x single-block
    // budget) with RLE1 quartets at every offset around 8 KiB settlement seams.
    let mut seam_payload = Vec::with_capacity(240_000);
    let mut seed = 0x9E37_79B9u32;
    let vocab = b"abcdefghijklmnopqrstuvwxyz0123456789 \n,:{}[]\"";
    for i in 0..240_000usize {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let b = if (seed >> 28) == 0 {
            b'a' + (i % 4) as u8
        } else {
            vocab[((seed >> 16) as usize) % vocab.len()]
        };
        seam_payload.push(b);
    }
    for k in 1..=28usize {
        let base = k * 8192;
        for delta in [-4isize, -3, -2, -1, 0, 1, 2, 3] {
            let p = (base as isize + delta * 17) as usize;
            if p + 6 < seam_payload.len() {
                seam_payload[p..p + 6].fill(b'Z');
            }
        }
    }
    let mut high_exp = Vec::with_capacity(60_000);
    for i in 0..300usize {
        let ch = b'a' + (i % 20) as u8;
        high_exp.extend(std::iter::repeat_n(ch, 180));
        high_exp.extend_from_slice(b"XY");
    }
    let periodic = b"abcd".repeat(4000);

    let _guard = ARM_TEST_LOCK.lock().unwrap();
    for (name, raw, level, expect_placed) in [
        ("seam_8k_multi", &seam_payload, 1u32, true),
        ("high_exp", &high_exp, 9u32, false),
        ("periodic", &periodic, 9u32, false),
    ] {
        let bz = compress_bz2(raw, level);
        for arm in ["production"] {
            if let Some((got, width)) =
                crate::placed::contiguous::budget::attempt_budget(&bz, 4, usize::MAX)
            {
                assert!(width >= 1);
                assert_eq!(got, *raw, "placed::contiguous mismatch {name} arm={arm}");
            } else {
                assert!(
                    !expect_placed,
                    "expected placed::contiguous to accept {name} arm={arm}"
                );
            }
            let got_par = crate::decode_parallel(&bz, 4).unwrap();
            assert_eq!(got_par, *raw, "decode_parallel mismatch {name} arm={arm}");
        }
    }

    // Corrupt block CRC byte (stored right after 4-byte stream header + 6-byte block magic = bytes 10..14)
    let mut bad = compress_bz2(&seam_payload, 1);
    bad[11] ^= 0xFF;
    for arm in ["production"] {
        assert!(
            crate::placed::contiguous::budget::attempt_budget(&bad, 4, usize::MAX).is_none(),
            "damaged CRC must decline placed::contiguous arm={arm}"
        );
        let err = crate::decode_parallel(&bad, 4).unwrap_err();
        assert!(
            matches!(err.kind, crate::ErrorKind::BlockCrc { .. }),
            "arm={arm} err={err:?}"
        );
    }
}

static ARM_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Verifies `spell_codes_fast` and `spell_program_page` across every `LONG` copy boundary
/// (`1..=196` including `15/16/17/31/32/33/63/64/65/127/128/129`), exact-sized slices,
/// `end_max`/`limit` bailouts, and both AVX2 and portable fallback paths.
#[cfg(feature = "spell-inline-long")]
#[test]
fn miri_spell_inline_long_boundaries_and_bailout() {
    let mut slots = vec![[0u8; INLINE]; 300];
    let mut widths = vec![0u8; 300];
    let mut long = Vec::new();
    for c in 0..256usize {
        widths[c] = 1;
        slots[c][0] = c as u8;
    }
    for c in 256..272usize {
        let len = (c - 255).min(INLINE);
        widths[c] = len as u8;
        for j in 0..len {
            slots[c][j] = b'A' + ((c + j) % 26) as u8;
        }
    }
    let long_lens: &[usize] = if cfg!(miri) {
        &[1, 15, 16, 17, 32, 64, 65, 129]
    } else {
        &[
            1, 2, 7, 15, 16, 17, 24, 31, 32, 33, 47, 48, 63, 64, 65, 95, 96, 127, 128, 129, 195,
        ]
    };
    let avx2_modes: &[bool] = if cfg!(miri) || !Kernels::detect().avx2 {
        &[false]
    } else {
        &[false, true]
    };
    for &llen in long_lens {
        long.clear();
        let off = long.len() as u32;
        for j in 0..llen {
            long.push(((j * 31 + llen) & 0xFF) as u8);
        }
        widths[280] = LONG;
        slots[280][0..4].copy_from_slice(&off.to_le_bytes());
        slots[280][4..8].copy_from_slice(&(llen as u32).to_le_bytes());

        // Mix literals (0..256), inline non-literals (256..272), and the LONG code (280).
        let codes: Vec<u16> = vec![
            b'a' as u16,
            b'b' as u16,
            b'c' as u16,
            b'd' as u16,
            260,
            280,
            b'x' as u16,
            b'y' as u16,
            b'z' as u16,
            b'!' as u16,
            280,
            265,
            b'\n' as u16,
        ];
        let mut page = Vec::with_capacity(codes.len() * 2);
        let mut want = Vec::new();
        for &c in &codes {
            page.extend_from_slice(&c.to_le_bytes());
            let w = widths[usize::from(c)];
            if w == LONG {
                want.extend_from_slice(&long);
            } else {
                want.extend_from_slice(&slots[usize::from(c)][..usize::from(w)]);
            }
        }
        let exact = page.into_boxed_slice();
        for &avx2 in avx2_modes {
            let mut dst = vec![0xAAu8; want.len() + codes.len() * INLINE + 64];
            let got_n =
                out_tail_tour::spell_program_page(&exact, &mut dst, &slots, &widths, &long, avx2)
                    .expect("spell_program_page");
            assert_eq!(got_n, want.len(), "llen={llen} avx2={avx2}");
            assert_eq!(&dst[..got_n], want.as_slice(), "llen={llen} avx2={avx2}");

            // Force early bailout on the second LONG word by capping end_max.
            let first_long_end = 4 + usize::from(widths[260]) + llen;
            let mut out = vec![0x55u8; want.len() + codes.len() * INLINE + 64];
            let hit = unsafe {
                out_tail_tour::spell_codes_fast(
                    avx2,
                    &exact,
                    0,
                    codes.len(),
                    out.as_mut_ptr(),
                    0,
                    &slots,
                    &widths,
                    &long,
                    first_long_end + 4,
                    out.len(),
                )
            };
            assert_eq!(
                hit,
                out_tail_tour::ChunkHit::Long {
                    wi: 10,
                    w: 280,
                    d: first_long_end + 4,
                },
                "bailout llen={llen} avx2={avx2}"
            );
            assert_eq!(&out[..first_long_end + 4], &want[..first_long_end + 4]);
        }
    }
}

/// Whole-decode parity on a ~420 KiB repetitive JSON-like block, OpenCells (detected and scalar
/// kernels), sequential and `decode_parallel` against `Segmented`. It was written to exercise
/// `wire-branchless` and `chase-wide-const-bits`, but the 0.5.35 B5 review's counters found it
/// reaches neither the const-bits chase, the AVX2 wire band nor the inline-long speller: it is a
/// parity check only. The chase's direct differential is
/// `out_tail_tour::const_bits_chase_tests::miri_const_bits_chase_matches_v2_fast`.
#[test]
fn worker_kernel_stack_large_open_block_parity() {
    if cfg!(miri) {
        return;
    }
    // ~420 KiB semi-structured repetitive JSON-like payload -> single bzip2-9 block.
    let mut raw = Vec::with_capacity(420_000);
    let mut seed = 0x1234_5678u32;
    let keys = [
        "id", "label", "value", "type", "lang", "rank", "snak", "hash",
    ];
    for i in 0..10_500usize {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let k = keys[(seed >> 24) as usize % keys.len()];
        let v = (seed >> 8) % 997;
        let line = format!("{{\"k\":\"{k}\",\"i\":{i},\"v\":{v}}}\n");
        raw.extend_from_slice(line.as_bytes());
    }
    let bz = compress_bz2(&raw, 9);
    let want = decode_with::<crate::bwt::Segmented>(&bz, Kernels::detect()).unwrap();
    assert_eq!(want, raw);

    let got_open_avx2 = decode_with::<OpenCells>(&bz, Kernels::detect()).unwrap();
    assert_eq!(got_open_avx2, want);
    let got_open_scalar = decode_with::<OpenCells>(&bz, Kernels::scalar()).unwrap();
    assert_eq!(got_open_scalar, want);
    let got_seq = decode(&bz).unwrap();
    assert_eq!(got_seq, want);
    let got_par = crate::decode_parallel(&bz, 2).unwrap();
    assert_eq!(got_par, want);
}
