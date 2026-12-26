//! Comprehensive Rust semantic twin & differential tests linking Lean 4 `CfeLanes`
//! definitions/theorems directly to `cfe-lanes` (`lanes.s` / `three.s` / `lanes.rs`)
//! and shipped `mibz2::cfe::Stage`.

use cfe_lanes::{differ, Block, Decoder, GROUP};
use cfe_lanes_twin::*;
use mibz2::cfe::Stage;

/// Exhaustive check of all Lean 4 `PackedAcc` identities over boundary `place` values and all `k in 0..64`.
#[test]
fn packed_acc_identities_match_lean() {
    let places: &[i64] = &[-(MAX_OUT as i64), -900_099, -100, -50, -3, -2, -1, 0, 1, 2];
    for &place in places {
        for k in 0..64u32 {
            let acc = pack_acc(place, k);
            assert_eq!(acc_sarx6(acc), place, "sarx6 failed for place={place} k={k}");
            assert_eq!((acc & 63) as u32, k, "and63 failed for place={place} k={k}");
            assert_eq!(acc_andn_neg1_low6(acc), 63 - k, "andn(-1)&63 failed for place={place} k={k}");
            assert_eq!(acc_rorx3_and7(acc), (k / 8) as usize, "rorx3&7 failed for place={place} k={k}");
            assert_eq!(acc_and_neg57(acc), pack_acc(place, k % 8), "and(-57) failed for place={place} k={k}");
            assert_eq!(acc < 0, place < 0, "isNeg failed for place={place} k={k}");
            if place < 0 {
                for nsym in 1..=3u32 {
                    for bits in 0..=(63 - k) {
                        let (acc2, carry) = acc_add_with_carry(acc, nsym, bits);
                        assert_eq!(acc2, pack_acc(place + nsym as i64, k + bits));
                        assert_eq!(carry, place + nsym as i64 >= 0, "carry mismatch place={place} k={k} nsym={nsym} bits={bits}");
                    }
                }
            }
        }
    }
    // `RUNEND` `sub accd, giveback` exactness
    for k in 0..64u32 {
        for gb in 0..=k {
            let res = (k.wrapping_sub(gb)) as u64;
            assert_eq!(res as i64, pack_acc(0, k - gb));
        }
    }
    // `ODD` `_256` `lea acc, [acc + len + 64]`
    for place in [-50i64, -1, 0] {
        for k in 0..=7u32 {
            for len in 11..=20u32 {
                let acc = pack_acc(place, k);
                let acc2 = acc.wrapping_add(len as i64).wrapping_add(64);
                assert_eq!(acc2, pack_acc(place + 1, k + len));
            }
        }
    }
}

/// Exhaustive check of all 6 carrying `(place, nsym)` pairs of `RUNEND` giveback (Lean `runEndGiveback_exact`).
#[test]
fn runend_giveback_all_carrying_pairs_match_lean() {
    let mut lens = [0u8; 256];
    for i in 0..256 {
        lens[i] = ((i % 10) + 1) as u8;
    }
    let s0 = 10u8;
    let s1 = 23u8;
    let s2 = 35u8;
    let l0 = 2u32;
    let l1 = 3u32;
    let l2 = 4u32;
    lens[s0 as usize] = l0 as u8;
    lens[s1 as usize] = l1 as u8;
    lens[s2 as usize] = l2 as u8;

    let cases: &[(i64, u32, u32, u32)] = &[
        (-1, 1, 0, l0),
        (-1, 2, l1, l0),
        (-1, 3, l1 + l2, l0),
        (-2, 2, 0, l0 + l1),
        (-2, 3, l2, l0 + l1),
        (-3, 3, 0, l0 + l1 + l2),
    ];
    for &(place, nsym, want_surplus, want_kept) in cases {
        let total = match nsym {
            1 => l0,
            2 => l0 + l1,
            3 => l0 + l1 + l2,
            _ => unreachable!(),
        };
        let meta = (nsym << 6) | total;
        let root_e = ((s0 as u32) << 24) | ((s1 as u32) << 16) | ((s2 as u32) << 8) | meta;
        let bswapped = root_e.swap_bytes();
        let surplus = (place + nsym as i64) as u32;
        for k_before in 0..=(53 - total) {
            let k_after = k_before + total;
            let acc = pack_acc(surplus as i64, k_after);
            let gb = run_end_giveback(&lens, bswapped, place, acc);
            assert_eq!(gb, want_surplus, "place={place} nsym={nsym} k_before={k_before}");
            assert_eq!(k_after - gb, k_before + want_kept);
            assert!(k_before <= k_after - gb && k_after - gb <= 53);
        }
    }

    // `ODD` exit safety: arbitrary stale `eax`, `surplus = 0`, `k_after <= 27` -> giveback == 0
    for any_eax in [0u32, 0xffff_ffff, 0x1234_5678, 0x00ab_cd00] {
        for k_after in 0..=27u32 {
            assert_eq!(run_end_giveback(&lens, any_eax, -1, pack_acc(0, k_after)), 0);
        }
    }
}

/// Exact `ValidBuf` preservation across `go`, `shift`, `refill`, and `RUNEND` reload,
/// plus the tight `k = 53` witness and the `len = 17` no-refill counterexample!
#[test]
fn valid_buf_transitions_and_k53_tightness() {
    let data: Vec<u8> = (0..128u32).map(|i| (i.wrapping_mul(73).wrapping_add(19)) as u8).collect();
    for start_bit in 192..260usize {
        let (mut buf, inp, mut k) = lane_go_init(&data, start_bit);
        assert!(7 <= k && k <= 14);
        assert_eq!(lane_bit_pos(inp, k), start_bit);
        assert!(valid_buf(&data, inp, k, buf));

        // Shift and refill
        buf = buf.wrapping_shl(10);
        k += 10;
        assert!(valid_buf(&data, inp, k, buf));
        assert_eq!(lane_bit_pos(inp, k), start_bit + 10);

        let (buf2, acc2, inp2) = lane_refill(&data, buf, pack_acc(-10, k), inp);
        let k2 = (acc2 & 63) as u32;
        assert!(k2 <= 7);
        assert_eq!(lane_bit_pos(inp2, k2), start_bit + 10);
        assert!(valid_buf(&data, inp2, k2, buf2));

        // RUNEND reload at k = 0, k = 7, k = 23, k = 53
        for &kr in &[0u32, 7, 23, 53] {
            let b_re = lane_runend_reload(&data, inp2, kr);
            assert!(valid_buf(&data, inp2, kr, b_re));
            assert_eq!(b_re & ((1u64 << (kr + 1)) - 1), 0, "low kr+1 bits must be zero");
            // Check step 3 peek at k = 53 has all 10 bits exact
            let top10 = (b_re >> 54) as u32;
            let bit_pos = lane_bit_pos(inp2, kr);
            let want10 = (0..10).fold(0u32, |v, i| (v << 1) | u32::from(stream_bit(&data, bit_pos + i)));
            assert_eq!(top10, want10, "k={kr} top 10 mismatch");
        }
    }

    // Tight witness: k_odd=7, len=16 (no refill) -> k0=23 -> 33 -> 43 -> k3=53 (10 bits available)
    let k0 = 7 + 16;
    let k3 = k0 + 10 + 10 + 10;
    assert_eq!(k3, 53);
    assert_eq!(63 - k3, 10);

    // Counterexample: if len=17 skipped refill -> k0=24 -> 34 -> 44 -> k3=54 (only 9 < 10 bits available!)
    let bad_k0 = 7 + 17;
    let bad_k3 = bad_k0 + 10 + 10 + 10;
    assert_eq!(bad_k3, 54);
    assert!(63 - bad_k3 < 10);
    let (b, i, k_init) = lane_go_init(&data, 256);
    let (_b_ref, a_ref, i_ref) = lane_refill(&data, b, pack_acc(-10, k_init), i);
    let _k_ref = (a_ref & 63) as u32;
    let bad_shift = 17 + 10 + 10 + 10;
    // If bit `bad_pos + 9` is `1`, `got_top10` MUST differ because its LSB is forced `0`!
    let mut found_concrete_mismatch = false;
    for off in 0..64 {
        let b2 = lane_runend_reload(&data, i_ref + off, 7).wrapping_shl(bad_shift);
        let p2 = lane_bit_pos(i_ref + off, 7) + bad_shift as usize;
        let g2 = (b2 >> 54) as u32;
        let w2 = (0..10).fold(0u32, |v, j| (v << 1) | u32::from(stream_bit(&data, p2 + j)));
        if g2 != w2 {
            assert_eq!(g2 & 1, 0);
            assert_eq!(w2 & 1, 1);
            found_concrete_mismatch = true;
            break;
        }
    }
    assert!(found_concrete_mismatch, "expected concrete bit-9 mismatch for len=17 no-refill counterexample");
}

/// Mirror Lean `split_restore_exact` and `mid_run_reentry_exact`.
#[test]
fn go_split_cut_restore_conservation() {
    for active in [50usize, 100, 150, 250, 500, 900_100] {
        for room in [0usize, 1, 2, 3, 5, 100] {
            let p = split_run(active, 3, room);
            assert_eq!(restore_run(p), active);
            assert_eq!(p.tab, 3);
            if room < active / GROUP {
                assert_eq!(p.active, room * GROUP + active % GROUP);
                assert_eq!(p.deferred % GROUP, 0);
            }
            for consumed in [0, 1, 17, 49, 50, p.active] {
                if consumed <= p.active {
                    let paused = RunPair { active: p.active - consumed, deferred: p.deferred, tab: p.tab };
                    let restored = restore_run(paused);
                    assert_eq!(restored, active - consumed);
                    for room2 in [0usize, 1, 2, 4] {
                        let resplit = split_run(restored, paused.tab, room2);
                        assert_eq!(restore_run(resplit), active - consumed);
                        assert_eq!(resplit.tab, 3);
                    }
                }
            }
        }
    }
}

/// Mirror Lean `pos256_wrapping_sub_exact` and `three_lane2_recover_place` across 4 GiB boundary.
#[test]
fn wrapping_32bit_pointer_arithmetic_across_4gb() {
    let base: u64 = 0x0000_0000_ffff_fff0; // 16 bytes below 4 GiB boundary
    for n in [0usize, 1, 15, 16, 17, 100_000, MAX_OUT - 1] {
        let ptr_lo = (base.wrapping_add(n as u64)) as u32;
        let first_lo = base as u32;
        assert_eq!(ptr_lo.wrapping_sub(first_lo) as usize, n);
    }
    for place in [-3i64, -2, -1] {
        let rbx = base.wrapping_add(place as u64);
        let recovered = (rbx as u32).wrapping_sub(base as u32) as i32;
        assert_eq!(recovered as i64, place);
    }
}

/// Boundary tests against actual `cfe-lanes` assembly and shipped `mibz2::cfe::Stage`.
#[test]
fn boundary_delegation_and_truncation_parity() {
    let mut stage = Stage::default();
    let mut dec = Decoder::<cfe_lanes::tree::Plain>::default();
    let mut blk = Block::default();

    // 1. Short input (< 8 and 8..16 bytes, where `MARGIN=16` saturates `end` to 0)
    for len in [0usize, 1, 7, 8, 12, 15, 16] {
        let buf = vec![0x31u8; len];
        let want = stage.read(&buf, 0, 9);
        dec.one(&buf, 0, 9, &mut blk);
        assert!(differ(&blk, &want).is_none(), "short len={len}: {:?}", differ(&blk, &want));
    }

    // 2. Real Wikidata blocks: verify semantic twin matches shipped Stage bit-for-bit on first 10 blocks
    let wiki = std::fs::read("/home/antigravity/shared-corpora/wikidata.bz2").expect("wikidata.bz2");
    let blocks = scan_blocks(&wiki);
    assert!(blocks.len() >= 10);
    for (i, &(level, bit, end_bit)) in blocks.iter().take(10).enumerate() {
        let (twin_end, stats) = run_instrumented_twin(&wiki, bit, level, i < 3);
        let (want, want_end) = stage.read(&wiki, bit, level);
        let want_syms = want.unwrap().unwrap();
        match twin_end {
            TwinEnd::Whole { bit: got_end, bytes, pos256 } => {
                assert_eq!(got_end, end_bit, "block {i} end bit");
                assert_eq!(got_end, want_end, "block {i} shipped end bit");
                assert_eq!(bytes.as_slice(), want_syms.bytes(), "block {i} bytes");
                assert_eq!(pos256.as_slice(), want_syms.pos256(), "block {i} pos256");
            }
            TwinEnd::Bad => panic!("twin returned Bad on valid wikidata block {i}"),
        }
        assert_eq!(stats.valid_buf_failures, 0, "block {i} ValidBuf failed!");
        assert!(stats.max_k_step3_peek <= 53, "block {i} step3 k={}", stats.max_k_step3_peek);
        assert!(stats.max_k_batch_start <= 23, "block {i} batch start k={}", stats.max_k_batch_start);
        assert!(stats.min_inp_minus_8 >= 23, "block {i} min inp-8={}", stats.min_inp_minus_8);
        stage.give(want_syms);
    }

    // 3. Synthetic 208-bit-like block truncated in header / last group (verifying exact delegation)
    let (level, bit, end_bit) = blocks[0];
    let own = wiki[(bit / 8) as usize..end_bit.div_ceil(8) as usize].to_vec();
    let b0 = bit % 8;
    for cut in [0usize, 1, 7, 8, 15, 16, 23, 24, 25, 26, 27, 28, 30, own.len() / 2, own.len() - 10, own.len() - 1, own.len()] {
        let slice = &own[..cut.min(own.len())];
        let want = stage.read(slice, b0, level);
        dec.one(slice, b0, level, &mut blk);
        assert!(differ(&blk, &want).is_none(), "cut={cut}: {:?}", differ(&blk, &want));
        if let Some(Ok(b)) = want.0 {
            stage.give(b);
        }
    }
}
