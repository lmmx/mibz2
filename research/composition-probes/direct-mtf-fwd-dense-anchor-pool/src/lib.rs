//! Standalone composition probe: `decoder-composition--direct-mtf-fwd-dense-anchor-pool`.
//!
//! Unites:
//! 1. `guard-clean-direct-mtf-fwd-zeroreplay`: deferred `OutQ16` init (`WorkerHot` persistent
//!    backing), `V2MaximalSink` `ColumnDirect` delegation, exact point-of-no-return chimeric
//!    bailout, and `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** (`0` replays).
//! 2. `dense-anchor-dual2inl-direct-mtf-composition`: `#2391` dense-anchor `CO-L1RC` (`A=32,
//!    K=12, InlLong/Dual2Inl`), `mibz2::bwt::LazyCells` non-Open fallback, separable
//!    `StreamDecoder::new_lazy_as::<DenseAnchorOpenCells>` adapter, and `D1_lf_repaired`
//!    diagnostic for `#2392`'s physical OpenLF regression.
//! 3. `bounded-lifo-zero-handover-pool`: cooperative inline chunked scanning, strictly bounded
//!    LIFO hot-slot recycling (`<= 16` slots), zero-alloc fixed-ring commit, and `<= 6` concurrent
//!    fallback-walk semaphore.
//!
//! Safety: `#![forbid(unsafe_code)]` is enforced on `open_core/*`, `pipeline.rs`, `pool.rs`, and
//! `stream_adapter.rs`. Only `direct_mtf.rs` uses the verbatim `#2392`/`#2404` AVX2 MTF loop
//! (`#![deny(unsafe_op_in_unsafe_fn)]`).

pub mod direct_mtf;
pub mod open_core;
pub mod pipeline;
pub mod pool;
pub mod stream_adapter;

#[cfg(test)]
mod tests {
    use super::open_core::{CycleWalkMode, FwdStreamPass, OpenFwdKernel, OutQBacking};
    use super::pipeline::{decode_seq_sink, ProbeEngine};
    use super::pool::{decode_bounded_lifo_sink, PoolConfig};
    use super::stream_adapter::decode_stream_adapter_into;
    use mibz2::ErrorKind;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn compress_bz2(raw: &[u8], level: u32) -> Vec<u8> {
        let mut child = Command::new("python3")
            .arg("-c")
            .arg(format!(
                "import bz2, sys; sys.stdout.buffer.write(bz2.compress(sys.stdin.buffer.read(), compresslevel={level}))"
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn python3 bz2");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(raw)
            .expect("write stdin");
        let out = child.wait_with_output().expect("wait python3");
        assert!(out.status.success(), "python3 bz2 failed");
        out.stdout
    }

    /// Exhaustive verification of the `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge**
    /// across all-thin, all-thick, interleaved thin+thick, `orig_ptr` inside thin/thick runs,
    /// multi-epoch (`m > 70_000`), and forced overflow chunks (`SlotOut` with tiny buffer).
    #[test]
    fn zero_replay_outq16_to_ll_exact() {
        for &(backing, seed_len, orig_ptr_case) in &[
            (OutQBacking::WorkerHot, 100usize, 0usize),
            (OutQBacking::WorkerHot, 100, 50),
            (OutQBacking::WorkerHot, 100, 99),
            (OutQBacking::WorkerHot, 80_000, 17), // crosses 65,536 epoch boundary!
            (OutQBacking::WorkerHot, 80_000, 65_536),
            (OutQBacking::WorkerHot, 80_000, 79_999),
            (OutQBacking::SlotOut, 70_000, 12_345),
        ] {
            let mut truth_ll = Vec::with_capacity(seed_len);
            let mut truth_counts = [0u32; 256];
            let mut state = 0x1234_5678_9abc_def0u64 ^ (seed_len as u64) ^ (orig_ptr_case as u64);
            let mut runs: Vec<(u8, u32)> = Vec::new();
            while truth_ll.len() < seed_len {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let c = ((state >> 24) & 0x1F) as u8;
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let w = if (state >> 40).is_multiple_of(7) {
                    // thick run (w in 17..=60)
                    17 + ((state >> 16) % 44) as u32
                } else {
                    // thin run (w in 1..=16)
                    1 + ((state >> 16) % 16) as u32
                };
                let w = w.min((seed_len - truth_ll.len()) as u32);
                runs.push((c, w));
                truth_ll.resize(truth_ll.len() + w as usize, c);
                truth_counts[usize::from(c)] += w;
            }
            let p = orig_ptr_case.min(truth_ll.len() - 1) as u32;

            // Test both `reconstruct_ll_inplace` (at is_final) and `reconstruct_ll_and_finish` (mid-block).
            let mut kernel = OpenFwdKernel::default();
            let mut slot_out = Vec::new();
            let done = {
                let parts = kernel.stream_parts(backing, &mut slot_out, truth_ll.len());
                let mut pass =
                    FwdStreamPass::new(parts, p, truth_ll.len() as u32, truth_ll.len() / 17 + 4);
                for &(c, w) in &runs {
                    pass.push_run_direct(c, w);
                }
                pass.finish()
            };
            let mut got_ll = Vec::new();
            let mut got_counts = [0u32; 256];
            kernel.reconstruct_ll_inplace(&done, backing, &slot_out, &mut got_ll, &mut got_counts);
            assert_eq!(
                got_ll, truth_ll,
                "reconstruct_ll_inplace mismatch (len={seed_len}, p={p})"
            );
            assert_eq!(got_counts, truth_counts);

            // Also test `reconstruct_ll_and_finish` directly on `FwdStreamPass`!
            let mut got_ll2 = Vec::new();
            let mut got_counts2 = [0u32; 256];
            {
                let parts = kernel.stream_parts(backing, &mut slot_out, truth_ll.len());
                let mut pass =
                    FwdStreamPass::new(parts, p, truth_ll.len() as u32, truth_ll.len() / 17 + 4);
                for &(c, w) in &runs {
                    pass.push_run_direct(c, w);
                }
                pass.reconstruct_ll_and_finish(&mut got_ll2, &mut got_counts2);
            }
            assert_eq!(got_ll2, truth_ll, "reconstruct_ll_and_finish mismatch");
            assert_eq!(got_counts2, truth_counts);
        }

        // Edge cases: all-thick (`m == 1` only from orig_ptr, and `m == 0` when `p` is past prefix)
        let mut kernel = OpenFwdKernel::default();
        let mut slot_out = Vec::new();
        let mut got_ll = Vec::new();
        let mut got_counts = [0u32; 256];
        {
            let parts = kernel.stream_parts(OutQBacking::WorkerHot, &mut slot_out, 500);
            let mut pass = FwdStreamPass::new(parts, 499, 500, 64);
            pass.push_run_direct(b'A', 100);
            pass.push_run_direct(b'B', 100);
            pass.reconstruct_ll_and_finish(&mut got_ll, &mut got_counts);
        }
        assert_eq!(got_ll.len(), 200);
        assert!(got_ll[..100].iter().all(|&b| b == b'A'));
        assert!(got_ll[100..200].iter().all(|&b| b == b'B'));
        assert_eq!(got_counts[usize::from(b'A')], 100);
        assert_eq!(got_counts[usize::from(b'B')], 100);
    }

    #[test]
    fn differential_avx2_vs_scalar_and_all_engines_exact() {
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("onebyte", vec![b'X'; 200_000]),
            ("rle1_c_eq_count", vec![4u8; 150_000]),
            ("periodic_17", b"0123456789abcdef\n".repeat(12_000)),
        ];
        // Sparse Open + chimeric tail + dense non-Open multi-block stream
        let mut chimeric = Vec::new();
        for i in 0..4_000u32 {
            chimeric.extend_from_slice(
                format!(
                    "{{\"id\":\"Q{i:06}\",\"type\":\"item\",\"lang\":\"en\",\"v\":{}}}\n",
                    i % 19
                )
                .as_bytes(),
            );
        }
        let mut rng = 0xdead_beef_cafe_babeu64;
        for _ in 0..350_000 {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            chimeric.push((rng >> 24) as u8);
        }
        cases.push(("chimeric_open_then_random", chimeric));

        // Concatenated multi-stream with different block levels (level 1 + level 9)
        let mut multi_bz2 = compress_bz2(&b"alpha beta gamma delta\n".repeat(8_000), 1);
        multi_bz2.extend_from_slice(&compress_bz2(
            &b"{\"k\":\"v\",\"x\":12345}\n".repeat(15_000),
            9,
        ));

        let engines = [
            ProbeEngine::V1_INLLONG,
            ProbeEngine::V2_DUAL2INL,
            ProbeEngine::V3_BATCHED_INLLONG,
            ProbeEngine::V3_BATCHED_DUAL2INL,
            ProbeEngine::V3_BATCHED_DUAL2INL_SLOTOUT,
            ProbeEngine::V2_DUAL2INL_SLOTOUT,
            ProbeEngine::V2_DUAL2INL_SEG,
            ProbeEngine::D1_LF_REPAIRED,
            ProbeEngine::GuardCleanFwd {
                mode: CycleWalkMode::COMP_A32_K12_DUAL2INL,
                backing: OutQBacking::WorkerHot,
                use_lazy_cells: true,
                force_scalar: true,
            },
            ProbeEngine::RepairedLf {
                use_lazy_cells: true,
                force_scalar: true,
            },
        ];

        for (name, raw) in &cases {
            let bz2 = compress_bz2(raw, 9);
            let oracle = mibz2::decode(&bz2).expect("oracle decode");
            assert_eq!(&oracle, raw, "oracle mismatch on {name}");

            for &eng in &engines {
                let mut out = Vec::new();
                let stats = decode_seq_sink(&bz2, eng, |c| out.extend_from_slice(c))
                    .unwrap_or_else(|e| panic!("seq failed on {name} {eng:?}: {e:?}"));
                assert_eq!(out, oracle, "seq byte mismatch on {name} {eng:?}");
                assert_eq!(
                    stats.routes.blocks_replays, 0,
                    "unexpected replay on {name}"
                );
            }

            for eng in [ProbeEngine::V2_DUAL2INL, ProbeEngine::V3_BATCHED_DUAL2INL] {
                let mut par_out = Vec::new();
                decode_bounded_lifo_sink(&bz2, 2, eng, PoolConfig::default(), |c| {
                    par_out.extend_from_slice(c)
                })
                .unwrap_or_else(|e| panic!("pool failed on {name} {eng:?}: {e:?}"));
                assert_eq!(par_out, oracle, "pool byte mismatch on {name} {eng:?}");
            }

            let mut ad_out = Vec::new();
            decode_stream_adapter_into(&bz2, 2, &mut ad_out)
                .unwrap_or_else(|e| panic!("stream adapter failed on {name}: {e:?}"));
            assert_eq!(ad_out, oracle, "stream adapter mismatch on {name}");
        }

        // Multi-stream level switch parity
        let multi_oracle = mibz2::decode(&multi_bz2).expect("multi oracle");
        for threads in [1usize, 2, 4] {
            for eng in [ProbeEngine::V2_DUAL2INL, ProbeEngine::V3_BATCHED_DUAL2INL] {
                let mut out = Vec::new();
                decode_bounded_lifo_sink(&multi_bz2, threads, eng, PoolConfig::default(), |c| {
                    out.extend_from_slice(c)
                })
                .expect("multi-stream decode");
                assert_eq!(
                    out, multi_oracle,
                    "multi-stream mismatch at t={threads} {eng:?}"
                );
            }
        }
    }

    #[test]
    fn malformed_13_errorkind_parity() {
        let valid = compress_bz2(&b"hello world bzip2 error parity test!\n".repeat(400), 9);

        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        let mut bad_level = valid.clone();
        bad_level[3] = b'0';
        let mut trunc_hdr = valid[..2].to_vec();
        trunc_hdr.truncate(2);
        let trunc_body = valid[..valid.len() / 2].to_vec();
        let mut bad_block_magic = valid.clone();
        bad_block_magic[4] ^= 0xFF;
        let mut bad_block_crc = valid.clone();
        bad_block_crc[10] ^= 0x80;
        let mut bad_stream_crc = valid.clone();
        let n = bad_stream_crc.len();
        bad_stream_crc[n - 2] ^= 0xFF;

        let mut bad_trail_stream = valid.clone();
        bad_trail_stream.extend_from_slice(b"BZh0");

        let mut bad_trail_magic = valid.clone();
        bad_trail_magic.extend_from_slice(b"NOPE");

        let mut bad_empty = Vec::new();
        bad_empty.clear();

        // Corrupt orig_ptr past block length
        let mut bad_orig_ptr = valid.clone();
        bad_orig_ptr[14] = 0xFF;
        bad_orig_ptr[15] = 0xFF;
        bad_orig_ptr[16] = 0xFF;

        let mut trunc_end_crc = valid.clone();
        trunc_end_crc.truncate(valid.len() - 2);

        let mut bad_rand_bit = valid.clone();
        bad_rand_bit[14] ^= 0x80;

        let cases: [(&str, &[u8]); 13] = [
            ("empty", &bad_empty),
            ("bad_magic", &bad_magic),
            ("bad_level", &bad_level),
            ("trunc_hdr", &trunc_hdr),
            ("trunc_body", &trunc_body),
            ("bad_block_magic", &bad_block_magic),
            ("bad_block_crc", &bad_block_crc),
            ("bad_stream_crc", &bad_stream_crc),
            ("bad_trail_stream", &bad_trail_stream),
            ("bad_trail_magic", &bad_trail_magic),
            ("bad_orig_ptr", &bad_orig_ptr),
            ("trunc_end_crc", &trunc_end_crc),
            ("bad_rand_bit", &bad_rand_bit),
        ];

        for (name, input) in cases {
            let expected: ErrorKind = mibz2::decode(input)
                .expect_err(&format!("oracle must fail on {name}"))
                .kind;
            for eng in [ProbeEngine::V2_DUAL2INL, ProbeEngine::V3_BATCHED_DUAL2INL] {
                let got_seq = decode_seq_sink(input, eng, |_| {})
                    .expect_err(&format!("seq must fail on {name} {eng:?}"));
                assert_eq!(
                    got_seq, expected,
                    "seq ErrorKind mismatch on {name} {eng:?}"
                );

                let got_par =
                    decode_bounded_lifo_sink(input, 2, eng, PoolConfig::default(), |_| {})
                        .expect_err(&format!("pool must fail on {name} {eng:?}"));
                assert_eq!(
                    got_par, expected,
                    "pool ErrorKind mismatch on {name} {eng:?}"
                );
            }

            let got_lf = decode_seq_sink(input, ProbeEngine::D1_LF_REPAIRED, |_| {})
                .expect_err(&format!("lf must fail on {name}"));
            assert_eq!(got_lf, expected, "lf ErrorKind mismatch on {name}");
        }
    }
}
