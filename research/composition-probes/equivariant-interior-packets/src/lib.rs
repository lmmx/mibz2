#![forbid(unsafe_code)]
//! `equivariant-interior-packets`: standalone `#![forbid(unsafe_code)]` research crate for
//! investigation `decoder-composition--equivariant-interior-packets`.
//!
//! Mechanisms:
//! - M1 (`equiv_mtf`, `direct_consume`): Exact associative Equivariant MTF+RLE2 monoid
//!   with single pending-word seam carry, `max_touched`-bounded permutation composition,
//!   and zero-relabel direct sequential/parallel `LF`, `ll`, and `Runs` consumption.
//! - M2 (`early_pipe`, `huff_pkt`): Progressive intra-block early-packet publication
//!   (`u8 + pos256` compact packets published before EOB).
//! - M3 (`spec_run`): Multi-core bounded speculative same-table selector-run decoding
//!   with exact monotone bit-rendezvous reconciliation and inexpensive fallback.

pub mod direct_consume;
pub mod early_pipe;
pub mod equiv_mtf;
pub mod huff_pkt;
pub mod sched;
pub mod spec_run;

#[cfg(test)]
mod tests {
    use super::direct_consume::*;
    use super::equiv_mtf::*;
    use super::huff_pkt::*;
    use mibz2::bits::Bits;
    use mibz2::block::{read_item, Symbols};
    use mibz2::mtf::mtf_scalar;
    use mibz2::ErrorKind;

    fn make_symbols(syms: Vec<u16>, eob: u16, max_len: usize) -> Symbols {
        let mut s = syms;
        s.push(eob);
        Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: std::array::from_fn(|i| ((i * 73 + 19) & 255) as u8),
            syms: s,
            eob,
            max_len,
        }
    }

    fn verify_cuts_against_mibz2(b: &Symbols, cuts: &[usize]) {
        let mut ref_ll = Vec::new();
        let mut ref_counts = [0u32; 256];
        let ref_res = mtf_scalar(b, &mut ref_ll, &mut ref_counts);
        let payload = &b.syms[..b.syms.len() - 1]; // excluding EOB

        for &p in cuts {
            let chunks: Vec<&[u16]> = if payload.is_empty() {
                vec![&[][..]]
            } else {
                payload.chunks(p).collect()
            };

            // 1) Test u16 path
            let mut pkts_u16 = Vec::with_capacity(chunks.len());
            let mut err_u16 = None;
            for ch in &chunks {
                let mut eq = EquivPacket::default();
                if let Err(e) = equiv_mtf_u16(ch, b.max_len, &mut eq) {
                    err_u16 = Some(e);
                    break;
                }
                // Check against textbook reference on every packet
                let eq_ref = equiv_mtf_ref(ch, b.max_len).unwrap();
                assert_eq!(eq.lead_digits, eq_ref.lead_digits);
                assert_eq!(eq.lead_val, eq_ref.lead_val);
                assert_eq!(eq.all_runs, eq_ref.all_runs);
                assert_eq!(eq.trail_digits, eq_ref.trail_digits);
                assert_eq!(eq.trail_val, eq_ref.trail_val);
                assert_eq!(eq.runs, eq_ref.runs);
                assert_eq!(eq.slot_counts, eq_ref.slot_counts);
                assert_eq!(eq.max_touched, eq_ref.max_touched);
                assert_eq!(eq.exit_perm, eq_ref.exit_perm);
                pkts_u16.push(eq);
            }

            // 2) Test compact u8+pos256 bitmap path
            let mut pkts_u8 = Vec::with_capacity(chunks.len());
            let mut err_u8 = None;
            for ch in &chunks {
                let sp = SymPacket::from_u16_slice(ch);
                let mut eq = EquivPacket::default();
                if let Err(e) = equiv_mtf_packet_u8(&sp, b.max_len, &mut eq) {
                    err_u8 = Some(e);
                    break;
                }
                pkts_u8.push(eq);
            }

            let res_u16 = match err_u16 {
                Some(e) => Err(e),
                None => reconcile_packets(&b.seq_to_unseq, b.max_len, &pkts_u16),
            };
            let res_u8 = match err_u8 {
                Some(e) => Err(e),
                None => reconcile_packets(&b.seq_to_unseq, b.max_len, &pkts_u8),
            };

            match &ref_res {
                Err(expected_err) => {
                    assert_eq!(res_u16.as_ref().err(), Some(expected_err), "cut={p}");
                    assert_eq!(res_u8.as_ref().err(), Some(expected_err), "cut={p}");
                }
                Ok(expected_n) => {
                    let expected_n = *expected_n;
                    let plan16 = res_u16.unwrap_or_else(|e| panic!("cut={p} err={e:?}"));
                    let plan8 = res_u8.unwrap_or_else(|e| panic!("cut={p} err={e:?}"));
                    assert_eq!(plan16.total_rows, expected_n, "cut={p}");
                    assert_eq!(plan8.total_rows, expected_n, "cut={p}");
                    assert_eq!(plan16.counts, ref_counts, "cut={p}");
                    assert_eq!(plan8.counts, ref_counts, "cut={p}");

                    let mut ll16 = Vec::new();
                    let mut ll8 = Vec::new();
                    materialize_ll_direct(&pkts_u16, &plan16, &mut ll16);
                    materialize_ll_direct(&pkts_u8, &plan8, &mut ll8);
                    assert_eq!(ll16, ref_ll, "ll mismatch u16 cut={p}");
                    assert_eq!(ll8, ref_ll, "ll mismatch u8 cut={p}");

                    let ref_lf = reference_lf_from_ll(&ref_ll, &ref_counts);
                    let mut lf_seq = Vec::new();
                    let mut lf_par = Vec::new();
                    fill_lf_direct_seq(&pkts_u8, &plan8, &mut lf_seq);
                    fill_lf_direct_par(&pkts_u8, &plan8, 2, &mut lf_par);
                    assert_eq!(lf_seq, ref_lf, "lf_seq mismatch cut={p}");
                    assert_eq!(lf_par, ref_lf, "lf_par mismatch cut={p}");
                }
            }
        }
    }

    #[test]
    fn test_all_runs_monoid_and_run_too_long_boundaries() {
        // 21 run digits (legal max): split across 1, 2, 3, 5, 7 packets
        let syms_21: Vec<u16> = (0..21).map(|i| (i % 2) as u16).collect();
        let b21 = make_symbols(syms_21, 257, 5_000_000);
        verify_cuts_against_mibz2(&b21, &[1, 2, 3, 4, 7, 10, 21]);

        // 22 run digits -> exact RunTooLong across seams
        let syms_22: Vec<u16> = (0..22).map(|i| (i % 2) as u16).collect();
        let b22 = make_symbols(syms_22, 257, 10_000_000);
        verify_cuts_against_mibz2(&b22, &[1, 3, 7, 10, 11, 22]);

        // Literal followed by 21 run digits (valid) vs 22 run digits (RunTooLong)
        let mut s_ok = vec![5u16, 2, 0, 1, 3];
        s_ok.extend((0..21).map(|i| (i & 1) as u16));
        s_ok.push(4);
        let b_ok = make_symbols(s_ok, 257, 5_000_000);
        verify_cuts_against_mibz2(&b_ok, &[1, 2, 3, 5, 7, 11, 17]);

        let mut s_bad = vec![5u16, 2, 0, 1, 3];
        s_bad.extend((0..22).map(|i| (i & 1) as u16));
        s_bad.push(4);
        let b_bad = make_symbols(s_bad, 257, 10_000_000);
        verify_cuts_against_mibz2(&b_bad, &[1, 3, 7, 10, 13, 30]);
    }

    #[test]
    fn test_alpha258_sym256_and_block_too_long_at_seams() {
        // Mix of RUNA/RUNB, low MTF indices, high MTF indices, and SYM256 (nn=255)
        let mut syms = Vec::new();
        let mut rng: u64 = 0x1234_5678_9abc_def0;
        for i in 0..1024 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let r = (rng % 100) as u16;
            let s = if i % 37 == 0 {
                256
            } else if r < 55 {
                r % 2
            } else if r < 85 {
                2 + (r % 16)
            } else {
                2 + (rng % 255) as u16
            };
            syms.push(s);
        }
        let b = make_symbols(syms.clone(), 257, 900_000);
        verify_cuts_against_mibz2(&b, &[1, 2, 3, 7, 17, 50, 64, 128, 300, 1024]);

        // BlockTooLong triggered at a seam carry
        let b_short = make_symbols(vec![0, 0, 0, 0, 0, 0, 0, 0, 2], 257, 200);
        verify_cuts_against_mibz2(&b_short, &[1, 2, 3, 4, 5, 9]);
    }

    #[test]
    fn test_malformed_header_error_parity() {
        // BadBlockMagic
        let bad_magic = [0u8; 32];
        let mut br = Bits::at(&bad_magic, 0);
        let prod_err = read_item(&mut br, 9, Vec::new()).err().map(|(e, _)| e);
        let our_err = parse_block_header(&bad_magic, 0, 9).err();
        assert_eq!(our_err, prod_err);
        assert_eq!(our_err, Some(ErrorKind::BadBlockMagic));

        // Truncated header
        let trunc = [0x31, 0x41, 0x59];
        let our_t = parse_block_header(&trunc, 0, 9).err();
        assert_eq!(our_t, Some(ErrorKind::Truncated));

        // Randomised flag set (bit 80 = 1)
        let mut rand_blk = [0u8; 32];
        rand_blk[0..6].copy_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
        rand_blk[10] = 0x80;
        let mut br2 = Bits::at(&rand_blk, 0);
        let p2 = read_item(&mut br2, 9, Vec::new()).err().map(|(e, _)| e);
        let o2 = parse_block_header(&rand_blk, 0, 9).err();
        assert_eq!(o2, p2);
        assert_eq!(o2, Some(ErrorKind::Randomised));
    }
}
