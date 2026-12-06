//! Independent B5 adversarial safety, Miri, exhaustive-boundary, differential, and bounded-fuzz
//! tests for `avx2-rle2-collapsed-huff-mtf-open`.
//!
//! Covers all 4 safe-API soundness repairs (unaligned `chunk` load, out-of-range `patches`,
//! `runs.len() < lits.len()`, and `ColumnDirect` `ll`/`total_rows` invariants) plus exhaustive
//! `nn in 0..=255` XMM/YMM MTF parity, `[MaybeUninit<u32>; 512]` batch boundaries, cross-word
//! bit extraction across all 64 bit offsets, `RunTooLong`/`BlockTooLong` edges, and a bounded
//! deterministic fuzz sweep executable natively and under Miri (`+avx2,+bmi1,+bmi2,+lzcnt,+popcnt`).

use avx2_rle2_collapsed_huff_mtf_open::avx2_rle2_mtf::{
    M1EmitMode, Rle2Avx2MtfScratch, Rle2Avx2OpenSink,
};
use avx2_rle2_collapsed_huff_mtf_open::bmi2_rle2_huff::{TokenSink, RUN_BIG};
use avx2_rle2_collapsed_huff_mtf_open::zvu_mtf::{ZvuMtfScratch, ZvuOpenSink};
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use mibz2::ErrorKind;
use zero_outq_forward_dense_anchor::open_core::{BuildMode, CycleWalkMode, Kernel, OpenConfig};
use zero_outq_forward_dense_anchor::stream_open::StreamMode;

fn test_cfg() -> OpenConfig {
    OpenConfig::with_cycle_walk(
        CycleWalkMode::COMP_A32_K12_DUAL2INL,
        BuildMode::Slot4OutqNoClear,
    )
}

fn identity_seq() -> [u8; 256] {
    let mut seq = [0u8; 256];
    for (i, b) in seq.iter_mut().enumerate() {
        *b = i as u8;
    }
    seq
}

#[repr(C, align(64))]
struct AlignedBuf([u8; CHUNK_LEN]);

#[repr(C, align(32))]
struct MisalignedBuf {
    _pad: u8,
    chunk: [u8; CHUNK_LEN],
}

/// Defect 1 witness: `ZvuOpenSink::flush_chunk` accepts `&[u8; CHUNK_LEN]` (align 1) in safe Rust.
/// Calling it with a deliberately misaligned (odd-address) array must not trigger `_mm256_load_si256`
/// alignment UB / SIGSEGV.
#[test]
fn b5_zvu_unaligned_chunk_is_sound() {
    let mut m = MisalignedBuf {
        _pad: 0,
        chunk: [2u8; CHUNK_LEN],
    };
    assert_ne!(
        (m.chunk.as_ptr() as usize) % 32,
        0,
        "chunk must be misaligned"
    );
    for i in 0..128 {
        m.chunk[i] = match i % 5 {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => 35,
            _ => 200,
        };
    }

    let seq = identity_seq();
    for force_col in [false, true] {
        let mut s_simd = ZvuMtfScratch::default();
        let mut sink_simd = ZvuOpenSink::new(&mut s_simd, None, 0, test_cfg(), force_col);
        sink_simd.begin_block(&seq, 256, 4096, 100);
        sink_simd
            .flush_chunk(&m.chunk, 128, &[], true)
            .expect("SIMD unaligned chunk must succeed");
        let _ = sink_simd.finish();

        let mut s_scalar = ZvuMtfScratch::default();
        s_scalar.force_scalar = true;
        let mut sink_scalar = ZvuOpenSink::new(&mut s_scalar, None, 0, test_cfg(), force_col);
        sink_scalar.begin_block(&seq, 256, 4096, 100);
        sink_scalar
            .flush_chunk(&m.chunk, 128, &[], true)
            .expect("scalar unaligned chunk must succeed");
        let _ = sink_scalar.finish();

        assert_eq!(s_simd.total_rows, s_scalar.total_rows);
        assert_eq!(s_simd.counts, s_scalar.counts);
        if force_col {
            assert_eq!(s_simd.ll, s_scalar.ll);
        } else {
            assert_eq!(s_simd.maximal, s_scalar.maximal);
        }
    }
}

/// Defect 2 witness: out-of-range `patches` (`p >= len`) passed to safe `ZvuOpenSink::flush_chunk`
/// must panic cleanly instead of overflowing `maximal.reserve(len + 2)` or underflowing `tail_syms`.
#[test]
#[should_panic]
fn b5_zvu_oob_patches_panics_cleanly() {
    let chunk = AlignedBuf([0u8; CHUNK_LEN]);
    let patches: Vec<u16> = (1u16..64u16).collect();
    let seq = identity_seq();
    let mut scratch = ZvuMtfScratch::default();
    let mut sink = ZvuOpenSink::new(&mut scratch, None, 0, test_cfg(), false);
    // KeepMaxRuns mode (`est_syms = 1500` >= 32% of 4096, < 42% of 4096).
    sink.begin_block(&seq, 256, 4096, 30);
    let _ = sink.flush_chunk(&chunk.0, 1, &patches, false);
}

/// Defect 3 witness (ColumnDirect): `runs.len() < lits.len()` with `has_runs = true` must panic.
#[test]
#[should_panic]
fn b5_m1_short_runs_slice_column_panics_cleanly() {
    let seq = identity_seq();
    let mut scratch = Rle2Avx2MtfScratch::default();
    let mut sink = Rle2Avx2OpenSink::new(
        &mut scratch,
        None,
        0,
        test_cfg(),
        M1EmitMode::VecBuffered,
        false,
        true,
    );
    sink.begin_block(&seq, 256, 4096, 100);
    let _ = sink.flush_tokens(&[1, 2, 3, 4], &[], &[], 0, true, false);
}

/// Defect 3 witness (KeepMaxRuns): `runs.len() < lits.len()` with `has_runs = true` must panic.
#[test]
#[should_panic]
fn b5_m1_short_runs_slice_maximal_panics_cleanly() {
    let seq = identity_seq();
    let mut scratch = Rle2Avx2MtfScratch::default();
    let mut sink = Rle2Avx2OpenSink::new(
        &mut scratch,
        None,
        0,
        test_cfg(),
        M1EmitMode::VecBuffered,
        false,
        false,
    );
    sink.begin_block(&seq, 256, 4096, 30);
    let _ = sink.flush_tokens(&[1, 2, 3, 4], &[0, 0], &[], 0, true, false);
}

/// Defect 4 witness (M1): mutating `pub scratch.ll` to shrink below `max_len + 16` before calling
/// safe `flush_tokens` in `ColumnDirect` mode must panic cleanly instead of overflowing the heap.
#[test]
#[should_panic]
fn b5_m1_shrunk_ll_panics_cleanly() {
    let seq = identity_seq();
    let mut scratch = Rle2Avx2MtfScratch::default();
    let mut sink = Rle2Avx2OpenSink::new(
        &mut scratch,
        None,
        0,
        test_cfg(),
        M1EmitMode::VecBuffered,
        false,
        true,
    );
    sink.begin_block(&seq, 256, 4096, 100);
    sink.scratch.ll.clear();
    sink.scratch.ll.shrink_to_fit();
    let _ = sink.flush_tokens(&[1, 2, 3, 4], &[0, 0, 0, 0], &[], 0, true, true);
}

/// Defect 4 witness (M2 wide): mutating `pub scratch.ll` before `flush_col_wide_avx2` must panic.
#[test]
#[should_panic]
fn b5_zvu_shrunk_ll_wide_panics_cleanly() {
    let mut chunk = AlignedBuf([0u8; CHUNK_LEN]);
    chunk.0[..64].fill(2u8);
    let seq = identity_seq();
    let mut scratch = ZvuMtfScratch::default();
    let mut sink = ZvuOpenSink::new(&mut scratch, None, 0, test_cfg(), true);
    sink.begin_block(&seq, 256, 4096, 100);
    sink.scratch.ll.clear();
    sink.scratch.ll.shrink_to_fit();
    let _ = sink.flush_chunk(&chunk.0, 64, &[], true);
}

/// Defect 4 witness (M2 narrow runs + mutated `pub mode`): switching `pub mode` to `ColumnDirect`
/// without allocated `ll` must panic cleanly in `flush_col_runs_xmm`.
#[test]
#[should_panic]
fn b5_zvu_mutated_mode_shrunk_ll_runs_panics_cleanly() {
    let mut chunk = AlignedBuf([0u8; CHUNK_LEN]);
    chunk.0[..64].fill(2u8);
    let seq = identity_seq();
    let mut scratch = ZvuMtfScratch::default();
    let mut sink = ZvuOpenSink::new(&mut scratch, None, 0, test_cfg(), false);
    // Low est_syms -> ProbePrefix (`wide_column == false`, `ll` never allocated).
    sink.begin_block(&seq, 256, 4096, 10);
    sink.mode = StreamMode::ColumnDirect;
    let _ = sink.flush_chunk(&chunk.0, 64, &[], true);
}

/// Exhaustive MTF parity across every `nn in 0..=255` (covering `nn == 0`, `1..16`, `16..32`,
/// `32..48`, `48..64`, `64..255`, and `255` via patch) for BOTH M1 (`avx2_rle2_mtf`) and M2
/// (`zvu_mtf`) across `ColumnDirect` (narrow XMM and wide YMM) and `KeepMaxRuns`.
#[test]
fn b5_exhaustive_mtf_0_to_255_xmm_and_ymm_parity() {
    let seq = identity_seq();

    // 1. M1: all 256 MTF indices repeated twice in a row (immediately reading back every
    // shifted `front[nn]`/`tail[t]` lane to kill off-by-one SIMD blend-mask mutations).
    let lits: Vec<u8> = (0u8..=255u8).flat_map(|x| [x, x]).collect();
    let runs: Vec<u8> = (0..lits.len())
        .map(|i| if i % 7 == 0 { 9 } else { (i % 4) as u8 })
        .collect();
    for &(force_col, n_sel, has_runs) in &[
        (true, 150usize, false), // wide_column YMM (`4 * 7500 > 3 * 8192`, !has_runs)
        (true, 150usize, true),  // wide_column YMM (`4 * 7500 > 3 * 8192`, has_runs)
        (true, 10usize, true),   // narrow XMM runs (total <= 8 and > 8)
        (false, 30usize, false), // KeepMaxRuns XMM (!has_runs)
        (false, 30usize, true),  // KeepMaxRuns XMM (has_runs)
    ] {
        let mut s_simd = Rle2Avx2MtfScratch::default();
        let mut sink_simd = Rle2Avx2OpenSink::new(
            &mut s_simd,
            None,
            0,
            test_cfg(),
            M1EmitMode::VecBuffered,
            false,
            force_col,
        );
        sink_simd.begin_block(&seq, 256, 8192, n_sel);
        sink_simd
            .flush_tokens(&lits, &runs, &[], 0, has_runs, true)
            .expect("M1 SIMD exhaustive MTF failed");
        let _ = sink_simd.finish();

        let mut s_scalar = Rle2Avx2MtfScratch::default();
        s_scalar.force_scalar = true;
        let mut sink_scalar = Rle2Avx2OpenSink::new(
            &mut s_scalar,
            None,
            0,
            test_cfg(),
            M1EmitMode::VecBuffered,
            false,
            force_col,
        );
        sink_scalar.begin_block(&seq, 256, 8192, n_sel);
        sink_scalar
            .flush_tokens(&lits, &runs, &[], 0, has_runs, true)
            .expect("M1 scalar exhaustive MTF failed");
        let _ = sink_scalar.finish();

        assert_eq!(s_simd.total_rows, s_scalar.total_rows);
        assert_eq!(s_simd.counts, s_scalar.counts);
        if force_col {
            assert_eq!(s_simd.ll, s_scalar.ll);
        } else {
            assert_eq!(s_simd.maximal, s_scalar.maximal);
        }
    }

    // 2. M2 (`zvu_mtf`): all 255 non-zero MTF indices `1..=255` repeated twice in a row (chunk
    // bytes `2..=255` plus patched `0` -> `nn = 255`) interleaved with RUNA/RUNB runs across XMM
    // and YMM paths.
    let mut m = MisalignedBuf {
        _pad: 0,
        chunk: [0u8; CHUNK_LEN],
    };
    let mut patches = Vec::new();
    let mut pos = 0usize;
    for nn in 1usize..=255usize {
        for _ in 0..2 {
            if nn == 255 {
                m.chunk[pos] = 0;
                patches.push(pos as u16);
            } else {
                m.chunk[pos] = (nn + 1) as u8;
            }
            pos += 1;
        }
        if nn % 13 == 0 {
            // Insert a 4-symbol RLE2 run (`total > 8` exercises `write_bytes` path).
            m.chunk[pos] = 1;
            m.chunk[pos + 1] = 0;
            m.chunk[pos + 2] = 1;
            m.chunk[pos + 3] = 0;
            pos += 4;
        } else if nn % 5 == 0 {
            m.chunk[pos] = 0;
            pos += 1;
        }
    }
    for &(force_col, n_sel) in &[
        (true, 150usize), // wide_column YMM (`4 * 7500 > 3 * 8192`, `flush_col_wide_avx2`)
        (true, 10usize),  // narrow XMM (`flush_col_runs_xmm`)
        (false, 60usize), // KeepMaxRuns XMM (`32% <= 3000/8192 < 42%`, `flush_maximal_xmm`)
    ] {
        let mut s_simd = ZvuMtfScratch::default();
        let mut sink_simd = ZvuOpenSink::new(&mut s_simd, None, 0, test_cfg(), force_col);
        sink_simd.begin_block(&seq, 256, 8192, n_sel);
        sink_simd
            .flush_chunk(&m.chunk, pos, &patches, true)
            .expect("ZVU SIMD exhaustive MTF failed");
        let _ = sink_simd.finish();

        let mut s_scalar = ZvuMtfScratch::default();
        s_scalar.force_scalar = true;
        let mut sink_scalar = ZvuOpenSink::new(&mut s_scalar, None, 0, test_cfg(), force_col);
        sink_scalar.begin_block(&seq, 256, 8192, n_sel);
        sink_scalar
            .flush_chunk(&m.chunk, pos, &patches, true)
            .expect("ZVU scalar exhaustive MTF failed");
        let _ = sink_scalar.finish();

        assert_eq!(s_simd.total_rows, s_scalar.total_rows);
        assert_eq!(s_simd.counts, s_scalar.counts);
        if force_col {
            assert_eq!(s_simd.ll, s_scalar.ll);
        } else {
            assert_eq!(s_simd.maximal, s_scalar.maximal);
        }
    }
}

/// `[MaybeUninit<u32>; 512]` stack batch boundary test (`blen` crossing 511, 512, 513, 1024, 1025)
/// for BOTH `Rle2Avx2OpenSink::flush_direct_open_xmm` and `ZvuOpenSink::flush_open_direct_xmm`.
#[test]
fn b5_direct_open_maybeuninit_batch_boundaries_parity() {
    let seq = identity_seq();
    let cfg = test_cfg();

    #[cfg(miri)]
    let counts: &[usize] = &[513];
    #[cfg(not(miri))]
    let counts: &[usize] = &[511, 512, 513, 1024, 1025];

    // M1 DirectOpenPass1 with batch-boundary literals (has_runs = false and true).
    for &has_runs in &[false, true] {
        for &count in counts {
            let lits: Vec<u8> = (0..count).map(|i| ((i * 37) % 255 + 1) as u8).collect();
            let runs: Vec<u8> = (0..count)
                .map(|i| if has_runs && i % 11 == 0 { 2 } else { 0 })
                .collect();

            let mut s_simd = Rle2Avx2MtfScratch::default();
            let mut open_simd = Kernel::default();
            let mut out_simd = Vec::new();
            let parts_simd = open_simd.deferred_stream_parts(&mut out_simd, 8_192);
            let mut sink_simd = Rle2Avx2OpenSink::new(
                &mut s_simd,
                Some(parts_simd),
                0,
                cfg,
                M1EmitMode::DirectL1Batch,
                false,
                false,
            );
            sink_simd.begin_block(&seq, 256, 8_192, 10);
            // Chunk 1: low run density (`r/n < 28%`) triggers promotion to DirectOpenPass1.
            sink_simd
                .flush_tokens(&[1, 2], &[20, 20], &[], 0, true, false)
                .unwrap();
            assert_eq!(sink_simd.mode, StreamMode::DirectOpenPass1);
            // Chunk 2: exercises `flush_direct_open_xmm` across exact 512-element batch edges.
            sink_simd
                .flush_tokens(&lits, &runs, &[], 0, has_runs, true)
                .unwrap();
            let _ = sink_simd.finish();

            let mut s_scalar = Rle2Avx2MtfScratch::default();
            s_scalar.force_scalar = true;
            let mut open_scalar = Kernel::default();
            let mut out_scalar = Vec::new();
            let parts_scalar = open_scalar.deferred_stream_parts(&mut out_scalar, 8_192);
            let mut sink_scalar = Rle2Avx2OpenSink::new(
                &mut s_scalar,
                Some(parts_scalar),
                0,
                cfg,
                M1EmitMode::DirectL1Batch,
                false,
                false,
            );
            sink_scalar.begin_block(&seq, 256, 8_192, 10);
            sink_scalar
                .flush_tokens(&[1, 2], &[20, 20], &[], 0, true, false)
                .unwrap();
            assert_eq!(sink_scalar.mode, StreamMode::DirectOpenPass1);
            sink_scalar
                .flush_tokens(&lits, &runs, &[], 0, has_runs, true)
                .unwrap();
            let _ = sink_scalar.finish();

            assert_eq!(s_simd.total_rows, s_scalar.total_rows);
            assert_eq!(s_simd.counts, s_scalar.counts);
            assert_eq!(s_simd.cap_127_recs, s_scalar.cap_127_recs);
        }
    }

    // M2 (`zvu_mtf`) DirectOpenPass1 across batch-boundary literals (unaligned chunks).
    for &count in counts {
        let mut p1 = MisalignedBuf {
            _pad: 0,
            chunk: [0u8; CHUNK_LEN],
        };
        // Chunk 1: literal + 5 RUNB symbols (`1 + 62 = 63` rows, `r/n = 1.6% < 28%` -> DirectOpenPass1).
        p1.chunk[0] = 2;
        p1.chunk[1..6].fill(1);
        p1.chunk[6] = 3;

        let mut p2 = MisalignedBuf {
            _pad: 0,
            chunk: [0u8; CHUNK_LEN],
        };
        let mut patches2 = Vec::new();
        for i in 0..count {
            let nn = (i * 53) % 255 + 1;
            if nn == 255 {
                p2.chunk[i] = 0;
                patches2.push(i as u16);
            } else {
                p2.chunk[i] = (nn + 1) as u8;
            }
        }

        let mut s_simd = ZvuMtfScratch::default();
        let mut open_simd = Kernel::default();
        let mut out_simd = Vec::new();
        let parts_simd = open_simd.deferred_stream_parts(&mut out_simd, 8_192);
        let mut sink_simd = ZvuOpenSink::new(&mut s_simd, Some(parts_simd), 0, cfg, false);
        sink_simd.begin_block(&seq, 256, 8_192, 10);
        sink_simd.flush_chunk(&p1.chunk, 7, &[], false).unwrap();
        assert_eq!(sink_simd.mode, StreamMode::DirectOpenPass1);
        sink_simd
            .flush_chunk(&p2.chunk, count, &patches2, true)
            .unwrap();
        let _ = sink_simd.finish();

        let mut s_scalar = ZvuMtfScratch::default();
        s_scalar.force_scalar = true;
        let mut open_scalar = Kernel::default();
        let mut out_scalar = Vec::new();
        let parts_scalar = open_scalar.deferred_stream_parts(&mut out_scalar, 8_192);
        let mut sink_scalar = ZvuOpenSink::new(&mut s_scalar, Some(parts_scalar), 0, cfg, false);
        sink_scalar.begin_block(&seq, 256, 8_192, 10);
        sink_scalar.flush_chunk(&p1.chunk, 7, &[], false).unwrap();
        assert_eq!(sink_scalar.mode, StreamMode::DirectOpenPass1);
        sink_scalar
            .flush_chunk(&p2.chunk, count, &patches2, true)
            .unwrap();
        let _ = sink_scalar.finish();

        assert_eq!(s_simd.total_rows, s_scalar.total_rows);
        assert_eq!(s_simd.counts, s_scalar.counts);
        assert_eq!(s_simd.cap_127_recs, s_scalar.cap_127_recs);
    }
}

/// Cross-word bit extraction (`onep` unaligned `u64` read + `_bzhi_u64`), `RunTooLong` (`22` run
/// symbols), and `BlockTooLong` parity across word-crossing bit offsets.
#[test]
fn b5_zvu_cross_word_bit_extraction_and_error_edges() {
    let seq = identity_seq();

    #[cfg(miri)]
    let starts: &[usize] = &[50, 56, 61, 63, 64, 65];
    #[cfg(not(miri))]
    let starts: &[usize] = &[
        50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67,
    ];
    #[cfg(miri)]
    let run_lens: &[usize] = &[1, 7, 21];
    #[cfg(not(miri))]
    let run_lens: &[usize] = &[1, 7, 11, 21];

    // Test cross-word start offsets spanning the 64-bit word boundary across bit-shift classes.
    for &start in starts {
        for &run_len in run_lens {
            let mut buf = MisalignedBuf {
                _pad: 0,
                chunk: [0u8; CHUNK_LEN],
            };
            buf.chunk[..start].fill(2);
            buf.chunk[start] = 5;
            for k in 0..run_len {
                buf.chunk[start + 1 + k] = ((start + k) & 1) as u8;
            }
            let end_lit = start + 1 + run_len;
            buf.chunk[end_lit] = 40;
            let len = end_lit + 1;

            // Stay within real bzip2 `max_len <= 900_000`: `run_len == 19` succeeds on
            // `KeepMaxRuns`, `run_len == 21` exercises the `BlockTooLong` guard, and
            // `run_len <= 11` fits compact `8_192` in `ColumnDirect`.
            for force_col in [false, true] {
                let col_max = if !force_col && run_len >= 19 {
                    900_000
                } else {
                    8_192
                };
                let n_sel = if force_col { 100 } else { 10 };
                let mut s_simd = ZvuMtfScratch::default();
                let mut sink_simd = ZvuOpenSink::new(&mut s_simd, None, 0, test_cfg(), force_col);
                sink_simd.begin_block(&seq, 256, col_max, n_sel);
                if !force_col {
                    sink_simd.mode = StreamMode::KeepMaxRuns;
                }
                let r_simd = sink_simd.flush_chunk(&buf.chunk, len, &[], true);
                let _ = sink_simd.finish();

                let mut s_scalar = ZvuMtfScratch::default();
                s_scalar.force_scalar = true;
                let mut sink_scalar =
                    ZvuOpenSink::new(&mut s_scalar, None, 0, test_cfg(), force_col);
                sink_scalar.begin_block(&seq, 256, col_max, n_sel);
                if !force_col {
                    sink_scalar.mode = StreamMode::KeepMaxRuns;
                }
                let r_scalar = sink_scalar.flush_chunk(&buf.chunk, len, &[], true);
                let _ = sink_scalar.finish();

                assert_eq!(r_simd, r_scalar, "start={start} run_len={run_len}");
                if r_simd.is_ok() {
                    assert_eq!(s_simd.total_rows, s_scalar.total_rows);
                    assert_eq!(s_simd.counts, s_scalar.counts);
                    if force_col {
                        assert_eq!(s_simd.ll, s_scalar.ll);
                    }
                }
            }
        }
    }

    // `22` consecutive RUNA symbols across a word boundary must return `Err(ErrorKind::RunTooLong)`.
    let mut bad = MisalignedBuf {
        _pad: 0,
        chunk: [0u8; CHUNK_LEN],
    };
    bad.chunk[..55].fill(2);
    bad.chunk[55] = 3;
    bad.chunk[56..78].fill(0); // 22 RUNA symbols (> MAX_RUN_SYMS = 21)
    bad.chunk[78] = 4;
    for &(force_col, n_sel) in &[(true, 100usize), (true, 10usize), (false, 30usize)] {
        let mut s = ZvuMtfScratch::default();
        let mut sink = ZvuOpenSink::new(&mut s, None, 0, test_cfg(), force_col);
        sink.begin_block(&seq, 256, 4096, n_sel);
        assert_eq!(
            sink.flush_chunk(&bad.chunk, 79, &[], true),
            Err(ErrorKind::RunTooLong)
        );
    }
}

/// Bounded fixed-seed fuzz sweep (32 randomized multi-chunk streams) verifying SIMD == scalar
/// bit-exact parity across M1 (`avx2_rle2_mtf`) and M2 (`zvu_mtf`) under both native and Miri.
#[test]
fn b5_bounded_fuzz_simd_vs_scalar_parity() {
    let seq = identity_seq();
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    let next_u64 = |st: &mut u64| -> u64 {
        let mut x = *st;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *st = x;
        x
    };

    #[cfg(miri)]
    let n_cases = 8usize;
    #[cfg(not(miri))]
    let n_cases = 32usize;

    for case in 0..n_cases {
        // --- M1 fuzz ---
        let n_chunks = 1 + (next_u64(&mut rng) as usize % 3);
        let force_col = (case & 1) != 0;
        let n_sel = if (case & 2) != 0 { 150 } else { 20 };
        let has_runs = (case & 4) != 0;

        let mut chunks_m1 = Vec::with_capacity(n_chunks);
        for _ in 0..n_chunks {
            let n = 1 + (next_u64(&mut rng) as usize % 96);
            let mut lits = Vec::with_capacity(n);
            let mut runs = Vec::with_capacity(n);
            let mut big_runs = Vec::new();
            for _ in 0..n {
                let r = next_u64(&mut rng);
                lits.push((r % 256) as u8);
                if has_runs {
                    let kind = (r >> 8) % 20;
                    if kind == 0 {
                        runs.push(RUN_BIG);
                        big_runs.push(260 + ((r >> 16) as u32 % 40));
                    } else if kind < 5 {
                        runs.push(((r >> 16) % 12) as u8);
                    } else {
                        runs.push(0);
                    }
                } else {
                    runs.push(0);
                }
            }
            let lead = if (next_u64(&mut rng) & 7) == 0 {
                1 + (next_u64(&mut rng) % 10)
            } else {
                0
            };
            chunks_m1.push((lits, runs, big_runs, lead));
        }

        let mut s1_simd = Rle2Avx2MtfScratch::default();
        let mut s1_scal = Rle2Avx2MtfScratch::default();
        s1_scal.force_scalar = true;
        let mut k1_simd = Rle2Avx2OpenSink::new(
            &mut s1_simd,
            None,
            0,
            test_cfg(),
            M1EmitMode::VecBuffered,
            false,
            force_col,
        );
        let mut k1_scal = Rle2Avx2OpenSink::new(
            &mut s1_scal,
            None,
            0,
            test_cfg(),
            M1EmitMode::VecBuffered,
            false,
            force_col,
        );
        k1_simd.begin_block(&seq, 256, 8_192, n_sel);
        k1_scal.begin_block(&seq, 256, 8_192, n_sel);
        if !force_col {
            k1_simd.mode = StreamMode::KeepMaxRuns;
            k1_scal.mode = StreamMode::KeepMaxRuns;
        }
        for (ci, (lits, runs, big_runs, lead)) in chunks_m1.iter().enumerate() {
            let is_final = ci + 1 == chunks_m1.len();
            let a = k1_simd.flush_tokens(lits, runs, big_runs, *lead, has_runs, is_final);
            let b = k1_scal.flush_tokens(lits, runs, big_runs, *lead, has_runs, is_final);
            assert_eq!(a, b, "M1 fuzz case {case} chunk {ci}");
            if a.is_err() {
                break;
            }
        }
        let _ = k1_simd.finish();
        let _ = k1_scal.finish();
        assert_eq!(s1_simd.total_rows, s1_scal.total_rows);
        assert_eq!(s1_simd.counts, s1_scal.counts);
        if force_col {
            assert_eq!(s1_simd.ll, s1_scal.ll);
        } else {
            assert_eq!(s1_simd.maximal, s1_scal.maximal);
        }

        // --- M2 (`zvu_mtf`) fuzz with unaligned chunks, patches, and cross-chunk runs ---
        let mut s2_simd = ZvuMtfScratch::default();
        let mut s2_scal = ZvuMtfScratch::default();
        s2_scal.force_scalar = true;
        let mut k2_simd = ZvuOpenSink::new(&mut s2_simd, None, 0, test_cfg(), force_col);
        let mut k2_scal = ZvuOpenSink::new(&mut s2_scal, None, 0, test_cfg(), force_col);
        k2_simd.begin_block(&seq, 256, 8_192, n_sel);
        k2_scal.begin_block(&seq, 256, 8_192, n_sel);
        if !force_col {
            k2_simd.mode = StreamMode::KeepMaxRuns;
            k2_scal.mode = StreamMode::KeepMaxRuns;
        }
        let mut run_streak = 0usize;
        for ci in 0..n_chunks {
            let mut m = MisalignedBuf {
                _pad: 0,
                chunk: [0u8; CHUNK_LEN],
            };
            let len = 1 + (next_u64(&mut rng) as usize % 180);
            let mut patches = Vec::new();
            for i in 0..len {
                let r = next_u64(&mut rng);
                let mode_roll = r % 10;
                if mode_roll < 3 && run_streak < 6 {
                    m.chunk[i] = ((r >> 8) & 1) as u8; // RUNA / RUNB
                    run_streak += 1;
                } else if mode_roll == 9 {
                    m.chunk[i] = 0;
                    patches.push(i as u16); // nn == 255
                    run_streak = 0;
                } else {
                    m.chunk[i] = (2 + ((r >> 8) % 254)) as u8;
                    run_streak = 0;
                }
            }
            let is_final = ci + 1 == n_chunks;
            let a = k2_simd.flush_chunk(&m.chunk, len, &patches, is_final);
            let b = k2_scal.flush_chunk(&m.chunk, len, &patches, is_final);
            assert_eq!(a, b, "ZVU fuzz case {case} chunk {ci}");
            if a.is_err() {
                break;
            }
        }
        let _ = k2_simd.finish();
        let _ = k2_scal.finish();
        assert_eq!(s2_simd.total_rows, s2_scal.total_rows);
        assert_eq!(s2_simd.counts, s2_scal.counts);
        if force_col {
            assert_eq!(s2_simd.ll, s2_scal.ll);
        } else {
            assert_eq!(s2_simd.maximal, s2_scal.maximal);
        }
    }
}
