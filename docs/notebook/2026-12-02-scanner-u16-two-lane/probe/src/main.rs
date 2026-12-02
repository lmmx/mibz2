#![deny(unsafe_op_in_unsafe_fn)]
mod bits;
mod block_common;
mod finder;
mod huff_u16;
mod huff_u2;
mod huff_u3;
mod huff_u32;
mod two_lane;

use crate::bits::Bits;
use crate::block_common::{
    parse_block_header, scan_single_u32, scan_single_u32_sink, ErrorKind, HeaderMeta,
    ScanScratchU32, SymBuf, SymSink, MAX_GROUPS, MAX_SELECTORS,
};
use crate::finder::{find_candidates, Candidate};
use crate::huff_u16::{HuffU16, CNT_SH_U16, SYM1_U16};
use crate::huff_u2::{HuffU2, HuffU2K4, CNT_SH_K4, K4_CNT, SYM1_U2};
use crate::huff_u3::{HuffU3, PackTable, SYM1_U3};
use crate::huff_u32::{Huff, CNT_SH, GROUP, LUT_BITS, SUB_PTR, SYM1};
use crate::two_lane::{
    scan_single_u1_pdep, scan_single_u2_pdep, scan_single_u2k4_pdep, scan_single_u3_side,
    scan_two_lane, scan_two_lane_sink, KindHybrid, KindU1Pdep, KindU2K4Pdep, KindU2Pdep, KindU32,
    KindU3Side, SingleScratch, TwoLaneScratch,
};
use std::path::Path;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}
#[inline(always)]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

const CORPORA: &[&str] = &[
    "wikidata", "text", "runs", "random", "records", "onebyte", "pattern",
];

fn load_corpora(dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    for &name in CORPORA {
        let p = dir.join(format!("{name}.bz2"));
        let data =
            std::fs::read(&p).unwrap_or_else(|e| panic!("failed to read {}: {e}", p.display()));
        out.push((name, data));
    }
    out
}

/// Phase 0: Exact dynamic lookup & symbol-range census across all 7 corpora, including
/// actual built `HuffU16` (`U1`), `HuffU2` (`U2_10b`), `HuffU2K4` (`U2_k4`), and `HuffU3` (`U3_side`).
fn run_census(dir: &Path) {
    println!(
        "corpus\tblks\tsyms\tu32_lk\tu32_sl\tu32_sub%\tu1_over%\tu2_over%\tk4_over%\tk4_k4%\tu3_over%\tident_tbls"
    );
    let corpora = load_corpora(dir);
    let mut runs = Box::new([(0u8, 0u16); MAX_SELECTORS]);
    let mut t32: Box<[Huff; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| Huff::default()));
    let mut t16: Box<[HuffU16; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| HuffU16::default()));
    let mut tu2: Box<[HuffU2; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| HuffU2::default()));
    let mut tk4: Box<[HuffU2K4; MAX_GROUPS]> =
        Box::new(std::array::from_fn(|_| HuffU2K4::default()));
    let mut tu3: Box<[HuffU3; MAX_GROUPS]> = Box::new(std::array::from_fn(|_| HuffU3::default()));
    let mut pack3 = Box::new(PackTable::default());

    for (name, data) in &corpora {
        let mut blks = 0usize;
        let mut total_syms = 0u64;
        let mut u32_lk = 0u64;
        let mut u32_sub = 0u64;
        let mut u1_lk = 0u64;
        let mut u2_lk = 0u64;
        let mut k4_lk = 0u64;
        let mut k4_quads = 0u64;
        let mut u3_lk = 0u64;
        let mut total_used_tbls = 0u64;
        let mut ident_tbls = 0u64;

        let mut byte_off = 0usize;
        while byte_off < data.len() {
            let level = (data[byte_off + 3] - b'0') as u32;
            let mut br = Bits::at(data, ((byte_off + 4) as u64) * 8);
            loop {
                let mut saved_lens: Vec<Vec<u8>> = vec![Vec::new(); MAX_GROUPS];
                pack3.reset();
                let parsed = parse_block_header(&mut br, level, &mut runs, |g, lens, bp, bt| {
                    t32[g].build_into(lens, bp, bt);
                    t16[g].build_into(lens, bp, bt);
                    tu2[g].build_into(lens, bp, bt);
                    tk4[g].build_into(lens, bp, bt);
                    tu3[g].build_into(lens, bp, bt, &mut pack3);
                    saved_lens[g] = lens.to_vec();
                })
                .unwrap();
                let Some((meta, r_start)) = parsed else {
                    byte_off = ((br.bit_pos() + 7) / 8) as usize;
                    break;
                };
                blks += 1;
                let mut seen: Vec<&[u8]> = Vec::new();
                for g in 0..meta.n_groups {
                    if (meta.used_groups >> g) & 1 != 0 {
                        total_used_tbls += 1;
                        let l: &[u8] = &saved_lens[g];
                        if seen.iter().any(|&prev| prev == l) {
                            ident_tbls += 1;
                        } else {
                            seen.push(l);
                        }
                    }
                }

                // 1) u32
                let mut r = r_start;
                'b32: for &(g, n) in &runs[..meta.n_runs] {
                    let h = &t32[g as usize];
                    let mut rem = (n as usize) * GROUP;
                    while rem > 0 {
                        r.refill(data);
                        let e = h.lut[r.peek_live(LUT_BITS) as usize];
                        let c = (e >> CNT_SH) as usize;
                        u32_lk += 1;
                        if c != 0 && rem >= c {
                            r.skip_short_shl_low4(e);
                            rem -= c;
                            total_syms += c as u64;
                        } else if c != 0 {
                            let s = ((e >> SYM1) & 0xff) as usize;
                            r.skip_short(h.sym_len[s] as u32);
                            rem -= 1;
                            total_syms += 1;
                        } else {
                            if (e & SUB_PTR) != 0 {
                                u32_sub += 1;
                            }
                            let (s, after) = h.decode_entry_slow_pub(e, r, data);
                            r = after;
                            total_syms += 1;
                            if s.unwrap() == meta.eob {
                                break 'b32;
                            }
                            rem -= 1;
                        }
                    }
                }
                br.set(r);

                // 2) U1
                let mut r1 = r_start;
                'b1: for &(g, n) in &runs[..meta.n_runs] {
                    let h = &t16[g as usize];
                    let mut rem = (n as usize) * GROUP;
                    while rem > 0 {
                        r1.refill(data);
                        let e = h.lut[r1.peek_live(LUT_BITS) as usize];
                        let c = (e >> CNT_SH_U16) as usize;
                        u1_lk += 1;
                        if c != 0 && rem >= c {
                            r1.skip_short_shl_low4(e as u32);
                            rem -= c;
                        } else if c != 0 {
                            let s = match c {
                                1 => ((e >> SYM1_U16) & 0xff) as usize,
                                2 => ((e >> SYM1_U16) & 0x0f) as usize,
                                _ => ((e >> SYM1_U16) & 0x07) as usize,
                            };
                            r1.skip_short(h.sym_len[s] as u32);
                            rem -= 1;
                        } else {
                            let (s, after) = h.decode_entry_slow(e, r1, data);
                            r1 = after;
                            if s.unwrap() == meta.eob {
                                break 'b1;
                            }
                            rem -= 1;
                        }
                    }
                }
                assert_eq!(r.bit_pos(), r1.bit_pos());

                // 3) U2_10b
                let mut r2 = r_start;
                'b2: for &(g, n) in &runs[..meta.n_runs] {
                    let h = &tu2[g as usize];
                    let mut rem = (n as usize) * GROUP;
                    while rem > 0 {
                        r2.refill(data);
                        let e = h.lut[r2.peek_live(LUT_BITS) as usize];
                        let c = (e >> CNT_SH_U16) as usize;
                        u2_lk += 1;
                        if c != 0 && rem >= c {
                            let nb = (e & 15) as u32;
                            r2.buf <<= nb;
                            r2.live -= nb;
                            rem -= c;
                        } else if c != 0 {
                            let s = match c {
                                1 => ((e >> SYM1_U2) & 0xff) as usize,
                                2 => ((e >> SYM1_U2) & 0x1f) as usize,
                                _ => ((e >> SYM1_U2) & 0x0f) as usize,
                            };
                            r2.skip_short(h.sym_len[s] as u32);
                            rem -= 1;
                        } else {
                            let (s, after) = h.decode_entry_slow(e, r2, data);
                            r2 = after;
                            if s.unwrap() == meta.eob {
                                break 'b2;
                            }
                            rem -= 1;
                        }
                    }
                }
                assert_eq!(r.bit_pos(), r2.bit_pos());

                // 4) U2_k4
                let mut rk = r_start;
                'bk: for &(g, n) in &runs[..meta.n_runs] {
                    let h = &tk4[g as usize];
                    let mut rem = (n as usize) * GROUP;
                    while rem > 0 {
                        rk.refill(data);
                        let e = h.lut[rk.peek_live(LUT_BITS) as usize];
                        let tag = (e >> CNT_SH_K4) as usize;
                        let c = K4_CNT[tag] as usize;
                        k4_lk += 1;
                        if tag != 0 && rem >= c {
                            let nb = (e & 15) as u32;
                            rk.buf <<= nb;
                            rk.live -= nb;
                            if c == 4 {
                                k4_quads += 1;
                            }
                            rem -= c;
                        } else if tag != 0 {
                            let s = HuffU2K4::first_sym(e, tag) as usize;
                            rk.skip_short(h.sym_len[s] as u32);
                            rem -= 1;
                        } else {
                            let (s, after) = h.decode_entry_slow(e, rk, data);
                            rk = after;
                            if s.unwrap() == meta.eob {
                                break 'bk;
                            }
                            rem -= 1;
                        }
                    }
                }
                assert_eq!(r.bit_pos(), rk.bit_pos());

                // 5) U3_side
                let mut r3 = r_start;
                'b3: for &(g, n) in &runs[..meta.n_runs] {
                    let h = &tu3[g as usize];
                    let mut rem = (n as usize) * GROUP;
                    while rem > 0 {
                        r3.refill(data);
                        let e = h.lut[r3.peek_live(LUT_BITS) as usize];
                        let c = (e >> CNT_SH_U16) as usize;
                        u3_lk += 1;
                        if c != 0 && rem >= c {
                            r3.skip_short_shl_low4(e as u32);
                            rem -= c;
                        } else if c != 0 {
                            let s = (pack3.pack[(e >> SYM1_U3) as usize] & 0xff) as usize;
                            r3.skip_short(h.sym_len[s] as u32);
                            rem -= 1;
                        } else {
                            let (s, after) = h.decode_entry_slow(e, r3, data);
                            r3 = after;
                            if s.unwrap() == meta.eob {
                                break 'b3;
                            }
                            rem -= 1;
                        }
                    }
                }
                assert_eq!(r.bit_pos(), r3.bit_pos());
            }
        }

        let f32_lk = u32_lk as f64;
        println!(
            "{name}\t{blks}\t{total_syms}\t{u32_lk}\t{:.3}\t{:.2}%\t{:+.2}%\t{:+.2}%\t{:+.2}%\t{:.1}%\t{:+.2}%\t{ident_tbls}/{total_used_tbls}",
            total_syms as f64 / f32_lk,
            100.0 * u32_sub as f64 / f32_lk,
            (u1_lk as f64 / f32_lk - 1.0) * 100.0,
            (u2_lk as f64 / f32_lk - 1.0) * 100.0,
            (k4_lk as f64 / f32_lk - 1.0) * 100.0,
            100.0 * k4_quads as f64 / k4_lk as f64,
            (u3_lk as f64 / f32_lk - 1.0) * 100.0,
        );
    }
}

/// Phase 1: 100% block-by-block, symbol-by-symbol exactness parity across all 7 corpora + adversarial tests.
fn run_verify(dir: &Path) {
    let corpora = load_corpora(dir);
    let mut s32 = ScanScratchU32::default();
    let mut su1 = SingleScratch::<HuffU16>::default();
    let mut su2 = SingleScratch::<HuffU2>::default();
    let mut sk4 = SingleScratch::<HuffU2K4>::default();
    let mut su3 = SingleScratch::<HuffU3, PackTable>::default();
    let mut t32 = TwoLaneScratch::<KindU32>::default();
    let mut tu1 = TwoLaneScratch::<KindU1Pdep>::default();
    let mut tu2 = TwoLaneScratch::<KindU2Pdep>::default();
    let mut tk4 = TwoLaneScratch::<KindU2K4Pdep>::default();
    let mut tu3 = TwoLaneScratch::<KindU3Side>::default();
    let mut syms = Vec::new();

    for (name, data) in &corpora {
        let mut ref_blocks: Vec<(u32, u32, u16, u64, Vec<u16>)> = Vec::new();
        let (nb, ns) = scan_single_u32(data, &mut s32, &mut syms, |m, eb, sv| {
            ref_blocks.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap_or_else(|e| panic!("C0 failed on {name}: {e:?}"));

        let check_arm = |arm: &str, got: &[(u32, u32, u16, u64, Vec<u16>)]| {
            assert_eq!(got.len(), ref_blocks.len(), "{arm} block count on {name}");
            for (i, (g, r)) in got.iter().zip(&ref_blocks).enumerate() {
                assert_eq!(g.0, r.0, "{arm} crc blk {i} on {name}");
                assert_eq!(g.1, r.1, "{arm} orig_ptr blk {i} on {name}");
                assert_eq!(g.2, r.2, "{arm} eob blk {i} on {name}");
                assert_eq!(g.3, r.3, "{arm} end_bit blk {i} on {name}");
                assert_eq!(g.4, r.4, "{arm} syms blk {i} on {name}");
            }
        };

        let cands = find_candidates(data);
        let mut got = Vec::new();

        scan_single_u1_pdep(data, &mut su1, &mut syms, |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U1_1L_pdep", &got);

        got.clear();
        scan_single_u2_pdep(data, &mut su2, &mut syms, |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U2_1L_pdep", &got);

        got.clear();
        scan_single_u2k4_pdep(data, &mut sk4, &mut syms, |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U2K4_1L_pdep", &got);

        got.clear();
        scan_single_u3_side(data, &mut su3, &mut syms, |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U3_1L_side", &got);

        got.clear();
        scan_two_lane(data, &mut t32, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("C2L_u32_hlp", &got);

        got.clear();
        scan_two_lane(data, &mut tu1, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U1_2L_pdep_hlp", &got);

        got.clear();
        scan_two_lane(data, &mut tu2, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U2_2L_pdep_hlp", &got);

        got.clear();
        scan_two_lane(data, &mut tk4, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U2K4_2L_pdep_hlp", &got);

        got.clear();
        scan_two_lane(data, &mut tu3, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U3_2L_side_hlp", &got);

        got.clear();
        scan_two_lane(data, &mut tu3, None, |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        check_arm("U3_2L_side_inl", &got);

        println!(
            "EXACT PASS {name:10}: {nb:3} blks, {ns:10} syms, {} candidates (10/10 arms bit-exact)",
            cands.len()
        );
    }

    let mut th = TwoLaneScratch::<KindHybrid>::default();
    let mut s32_u8 = ScanScratchU32::default();
    let mut t32_u8 = TwoLaneScratch::<KindU32, SymBuf>::default();
    let mut th_u8 = TwoLaneScratch::<KindHybrid, SymBuf>::default();
    let mut sym_u8 = SymBuf::default();

    // Verify H_2L_hybrid + SymBuf u8 parity across all 7 corpora
    for (name, data) in &corpora {
        let mut ref_blocks: Vec<(u32, u32, u16, u64, Vec<u16>)> = Vec::new();
        scan_single_u32(data, &mut s32, &mut syms, |m, eb, sv| {
            ref_blocks.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        let cands = find_candidates(data);
        let mut got = Vec::new();
        scan_two_lane(data, &mut th, Some(&cands), |m, eb, sv| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sv.to_vec()));
        })
        .unwrap();
        assert_eq!(got, ref_blocks, "H_2L_hybrid_hlp failed on {name}");
        got.clear();
        scan_single_u32_sink(data, &mut s32_u8, &mut sym_u8, |m, eb, sb| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sb.to_u16_vec()));
        })
        .unwrap();
        assert_eq!(got, ref_blocks, "C0_single_u32_u8 failed on {name}");
        got.clear();
        scan_two_lane_sink(data, &mut t32_u8, Some(&cands), |m, eb, sb| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sb.to_u16_vec()));
        })
        .unwrap();
        assert_eq!(got, ref_blocks, "C2L_u32_u8_hlp failed on {name}");
        got.clear();
        scan_two_lane_sink(data, &mut th_u8, Some(&cands), |m, eb, sb| {
            got.push((m.crc, m.orig_ptr, m.eob, eb, sb.to_u16_vec()));
        })
        .unwrap();
        assert_eq!(got, ref_blocks, "H_2L_hybrid_u8_hlp failed on {name}");
    }
    println!("EXACT PASS hybrid + u8 SymBuf: 7/7 corpora bit-exact (4/4 arms)");

    // Adversarial tests: planted false candidates + truncation parity
    let (_, text_data) = &corpora[1];
    let mut bad_cands = find_candidates(text_data);
    bad_cands.push(Candidate { bit_pos: 32 + 500, level: 9 });
    bad_cands.push(Candidate { bit_pos: 32 + 12345, level: 9 });
    bad_cands.sort_by_key(|c| c.bit_pos);
    let mut ref_b = Vec::new();
    scan_single_u32(text_data, &mut s32, &mut syms, |m, eb, sv| {
        ref_b.push((m.crc, eb, sv.len()));
    })
    .unwrap();
    let mut got_b = Vec::new();
    scan_two_lane(text_data, &mut tu2, Some(&bad_cands), |m, eb, sv| {
        got_b.push((m.crc, eb, sv.len()));
    })
    .unwrap();
    assert_eq!(got_b, ref_b, "U2 planted false candidate parity failed");
    got_b.clear();
    scan_two_lane(text_data, &mut tu3, Some(&bad_cands), |m, eb, sv| {
        got_b.push((m.crc, eb, sv.len()));
    })
    .unwrap();
    assert_eq!(got_b, ref_b, "U3 planted false candidate parity failed");
    got_b.clear();
    scan_two_lane(text_data, &mut th, Some(&bad_cands), |m, eb, sv| {
        got_b.push((m.crc, eb, sv.len()));
    })
    .unwrap();
    assert_eq!(got_b, ref_b, "Hybrid planted false candidate parity failed");

    let trunc = &text_data[..text_data.len() / 2];
    let err_ref = scan_single_u32(trunc, &mut s32, &mut syms, |_, _, _| {}).unwrap_err();
    assert_eq!(err_ref, scan_single_u2_pdep(trunc, &mut su2, &mut syms, |_, _, _| {}).unwrap_err());
    assert_eq!(err_ref, scan_single_u3_side(trunc, &mut su3, &mut syms, |_, _, _| {}).unwrap_err());
    assert_eq!(err_ref, scan_two_lane(trunc, &mut tu2, None, |_, _, _| {}).unwrap_err());
    assert_eq!(err_ref, scan_two_lane(trunc, &mut tu3, None, |_, _, _| {}).unwrap_err());
    assert_eq!(err_ref, scan_two_lane(trunc, &mut th, None, |_, _, _| {}).unwrap_err());
    assert_eq!(err_ref, ErrorKind::Truncated);
    println!("ADVERSARIAL PASS: planted false candidates & truncated stream parity exact ({err_ref:?})");
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn ci95_bounds(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    // Exact order-statistic sign interval for the median:
    // n=17 -> indices [4, 12] (95.1% exact binomial coverage); n=7 -> [0, 6] (98.4%).
    let (lo, hi) = if n >= 17 {
        (4, n - 5)
    } else if n >= 11 {
        (2, n - 3)
    } else {
        (0, n - 1)
    };
    (sorted[lo], sorted[hi])
}

fn run_bench(dir: &Path, repeats: usize) {
    let corpora = load_corpora(dir);
    let mut s32 = ScanScratchU32::default();
    let mut su1 = SingleScratch::<HuffU16>::default();
    let mut su2 = SingleScratch::<HuffU2>::default();
    let mut sk4 = SingleScratch::<HuffU2K4>::default();
    let mut su3 = SingleScratch::<HuffU3, PackTable>::default();
    let mut t32 = TwoLaneScratch::<KindU32>::default();
    let mut tu1 = TwoLaneScratch::<KindU1Pdep>::default();
    let mut tu2 = TwoLaneScratch::<KindU2Pdep>::default();
    let mut tk4 = TwoLaneScratch::<KindU2K4Pdep>::default();
    let mut tu3 = TwoLaneScratch::<KindU3Side>::default();
    let mut th = TwoLaneScratch::<KindHybrid>::default();
    let mut syms = Vec::new();

    const ARMS: &[&str] = &[
        "C0_single_u32",
        "U1_1L_pdep",
        "U2_1L_pdep",
        "U2K4_1L_pdep",
        "U3_1L_side",
        "C2L_u32_hlp",
        "C2L_u32_inl",
        "U1_2L_pdep_hlp",
        "U2_2L_pdep_hlp",
        "U2K4_2L_pdep_hlp",
        "U3_2L_side_hlp",
        "H_2L_hybrid_hlp",
        "H_2L_hybrid_inl",
    ];

    println!("=== SUMMARY (repeats={repeats}, median thread-CPU ratio vs C0_single_u32) ===");
    println!(
        "corpus\tarm\tc0_cpu_ms\tarm_cpu_ms\tcpu_ratio\tci95_lo\tci95_hi\tcpu_min\tcpu_max\twins\twall_ratio"
    );

    for (name, data) in &corpora {
        let cands = find_candidates(data);
        let iters: usize = match *name {
            "onebyte" => 400,
            "pattern" => 80,
            "runs" => 20,
            _ => 1,
        };

        let mut cpu_ns = vec![vec![0u64; repeats]; ARMS.len()];
        let mut wall_ns = vec![vec![0u64; repeats]; ARMS.len()];
        let mut sink = 0u64;

        for arm in 0..ARMS.len() {
            let mut acc = 0u64;
            let mut cb = |_m: &HeaderMeta, eb: u64, sv: &[u16]| {
                acc = acc.wrapping_add(eb ^ (sv.len() as u64));
            };
            match arm {
                0 => { let _ = scan_single_u32(data, &mut s32, &mut syms, &mut cb).unwrap(); }
                1 => { let _ = scan_single_u1_pdep(data, &mut su1, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                2 => { let _ = scan_single_u2_pdep(data, &mut su2, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                3 => { let _ = scan_single_u2k4_pdep(data, &mut sk4, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                4 => { let _ = scan_single_u3_side(data, &mut su3, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                5 => { let _ = scan_two_lane(data, &mut t32, Some(&cands), &mut cb).unwrap(); }
                6 => { let _ = scan_two_lane(data, &mut t32, None, &mut cb).unwrap(); }
                7 => { let _ = scan_two_lane(data, &mut tu1, Some(&cands), &mut cb).unwrap(); }
                8 => { let _ = scan_two_lane(data, &mut tu2, Some(&cands), &mut cb).unwrap(); }
                9 => { let _ = scan_two_lane(data, &mut tk4, Some(&cands), &mut cb).unwrap(); }
                10 => { let _ = scan_two_lane(data, &mut tu3, Some(&cands), &mut cb).unwrap(); }
                11 => { let _ = scan_two_lane(data, &mut th, Some(&cands), &mut cb).unwrap(); }
                12 => { let _ = scan_two_lane(data, &mut th, None, &mut cb).unwrap(); }
                _ => unreachable!(),
            }
            sink ^= acc;
        }

        for r in 0..repeats {
            for k in 0..ARMS.len() {
                let arm = (r + k) % ARMS.len();
                let mut acc = 0u64;
                let w0 = Instant::now();
                let c0 = thread_cpu_ns();
                for _ in 0..iters {
                    let mut cb = |_m: &HeaderMeta, eb: u64, sv: &[u16]| {
                        acc = acc.wrapping_add(eb ^ (sv.len() as u64));
                    };
                    match arm {
                        0 => { let _ = scan_single_u32(data, &mut s32, &mut syms, &mut cb).unwrap(); }
                        1 => { let _ = scan_single_u1_pdep(data, &mut su1, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                        2 => { let _ = scan_single_u2_pdep(data, &mut su2, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                        3 => { let _ = scan_single_u2k4_pdep(data, &mut sk4, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                        4 => { let _ = scan_single_u3_side(data, &mut su3, &mut syms, |m, eb, sv| cb(m, eb, sv)).unwrap(); }
                        5 => { let _ = scan_two_lane(data, &mut t32, Some(&cands), &mut cb).unwrap(); }
                        6 => { let _ = scan_two_lane(data, &mut t32, None, &mut cb).unwrap(); }
                        7 => { let _ = scan_two_lane(data, &mut tu1, Some(&cands), &mut cb).unwrap(); }
                        8 => { let _ = scan_two_lane(data, &mut tu2, Some(&cands), &mut cb).unwrap(); }
                        9 => { let _ = scan_two_lane(data, &mut tk4, Some(&cands), &mut cb).unwrap(); }
                        10 => { let _ = scan_two_lane(data, &mut tu3, Some(&cands), &mut cb).unwrap(); }
                        11 => { let _ = scan_two_lane(data, &mut th, Some(&cands), &mut cb).unwrap(); }
                        12 => { let _ = scan_two_lane(data, &mut th, None, &mut cb).unwrap(); }
                        _ => unreachable!(),
                    }
                }
                let c1 = thread_cpu_ns();
                let w1 = w0.elapsed().as_nanos() as u64;
                cpu_ns[arm][r] = c1 - c0;
                wall_ns[arm][r] = w1;
                sink ^= acc;
            }
        }
        std::hint::black_box(sink);

        let c0_med = median(cpu_ns[0].iter().map(|&x| x as f64 / 1e6 / iters as f64).collect());
        for arm in 1..ARMS.len() {
            let a_med = median(cpu_ns[arm].iter().map(|&x| x as f64 / 1e6 / iters as f64).collect());
            let mut pratios: Vec<f64> = (0..repeats)
                .map(|r| cpu_ns[arm][r] as f64 / cpu_ns[0][r] as f64)
                .collect();
            let wratios: Vec<f64> = (0..repeats)
                .map(|r| wall_ns[arm][r] as f64 / wall_ns[0][r] as f64)
                .collect();
            let wins = pratios.iter().filter(|&&x| x < 1.0).count();
            pratios.sort_by(|a, b| a.total_cmp(b));
            let r_med = median(pratios.clone());
            let (ci_lo, ci_hi) = ci95_bounds(&pratios);
            let r_min = pratios[0];
            let r_max = pratios[repeats - 1];
            let w_med = median(wratios);
            println!(
                "{name}\t{}\t{c0_med:.3}\t{a_med:.3}\t{r_med:.4}\t{ci_lo:.4}\t{ci_hi:.4}\t{r_min:.4}\t{r_max:.4}\t{wins}/{repeats}\t{w_med:.4}",
                ARMS[arm]
            );
        }
    }
}

fn run_bench_u8(dir: &Path, repeats: usize) {
    let corpora = load_corpora(dir);
    let mut s32 = ScanScratchU32::default();
    let mut t32 = TwoLaneScratch::<KindU32, SymBuf>::default();
    let mut tu2 = TwoLaneScratch::<KindU2Pdep, SymBuf>::default();
    let mut tu3 = TwoLaneScratch::<KindU3Side, SymBuf>::default();
    let mut th = TwoLaneScratch::<KindHybrid, SymBuf>::default();
    let mut sym = SymBuf::default();

    const ARMS: &[&str] = &[
        "C0_single_u32_u8",
        "C2L_u32_u8_hlp",
        "U2_2L_u8_hlp",
        "U3_2L_u8_hlp",
        "H_2L_hybrid_u8_hlp",
    ];

    println!("=== SUMMARY U8 SymBuf (repeats={repeats}, median thread-CPU ratio vs C0_single_u32_u8) ===");
    println!(
        "corpus\tarm\tc0_cpu_ms\tarm_cpu_ms\tcpu_ratio\tci95_lo\tci95_hi\tcpu_min\tcpu_max\twins\twall_ratio"
    );

    for (name, data) in &corpora {
        let cands = find_candidates(data);
        let iters: usize = match *name {
            "onebyte" => 400,
            "pattern" => 80,
            "runs" => 20,
            _ => 1,
        };
        let mut cpu_ns = vec![vec![0u64; repeats]; ARMS.len()];
        let mut wall_ns = vec![vec![0u64; repeats]; ARMS.len()];
        let mut sink = 0u64;

        for arm in 0..ARMS.len() {
            let mut acc = 0u64;
            let mut cb = |_m: &HeaderMeta, eb: u64, sb: &SymBuf| {
                acc = acc.wrapping_add(eb ^ (sb.sym_len() as u64));
            };
            match arm {
                0 => { let _ = scan_single_u32_sink(data, &mut s32, &mut sym, &mut cb).unwrap(); }
                1 => { let _ = scan_two_lane_sink(data, &mut t32, Some(&cands), &mut cb).unwrap(); }
                2 => { let _ = scan_two_lane_sink(data, &mut tu2, Some(&cands), &mut cb).unwrap(); }
                3 => { let _ = scan_two_lane_sink(data, &mut tu3, Some(&cands), &mut cb).unwrap(); }
                4 => { let _ = scan_two_lane_sink(data, &mut th, Some(&cands), &mut cb).unwrap(); }
                _ => unreachable!(),
            }
            sink ^= acc;
        }

        for r in 0..repeats {
            for k in 0..ARMS.len() {
                let arm = (r + k) % ARMS.len();
                let mut acc = 0u64;
                let w0 = Instant::now();
                let c0 = thread_cpu_ns();
                for _ in 0..iters {
                    let mut cb = |_m: &HeaderMeta, eb: u64, sb: &SymBuf| {
                        acc = acc.wrapping_add(eb ^ (sb.sym_len() as u64));
                    };
                    match arm {
                        0 => { let _ = scan_single_u32_sink(data, &mut s32, &mut sym, &mut cb).unwrap(); }
                        1 => { let _ = scan_two_lane_sink(data, &mut t32, Some(&cands), &mut cb).unwrap(); }
                        2 => { let _ = scan_two_lane_sink(data, &mut tu2, Some(&cands), &mut cb).unwrap(); }
                        3 => { let _ = scan_two_lane_sink(data, &mut tu3, Some(&cands), &mut cb).unwrap(); }
                        4 => { let _ = scan_two_lane_sink(data, &mut th, Some(&cands), &mut cb).unwrap(); }
                        _ => unreachable!(),
                    }
                }
                let c1 = thread_cpu_ns();
                let w1 = w0.elapsed().as_nanos() as u64;
                cpu_ns[arm][r] = c1 - c0;
                wall_ns[arm][r] = w1;
                sink ^= acc;
            }
        }
        std::hint::black_box(sink);

        let c0_med = median(cpu_ns[0].iter().map(|&x| x as f64 / 1e6 / iters as f64).collect());
        for arm in 1..ARMS.len() {
            let a_med = median(cpu_ns[arm].iter().map(|&x| x as f64 / 1e6 / iters as f64).collect());
            let mut pratios: Vec<f64> = (0..repeats)
                .map(|r| cpu_ns[arm][r] as f64 / cpu_ns[0][r] as f64)
                .collect();
            let wratios: Vec<f64> = (0..repeats)
                .map(|r| wall_ns[arm][r] as f64 / wall_ns[0][r] as f64)
                .collect();
            let wins = pratios.iter().filter(|&&x| x < 1.0).count();
            pratios.sort_by(|a, b| a.total_cmp(b));
            let r_med = median(pratios.clone());
            let (ci_lo, ci_hi) = ci95_bounds(&pratios);
            let r_min = pratios[0];
            let r_max = pratios[repeats - 1];
            let w_med = median(wratios);
            println!(
                "{name}\t{}\t{c0_med:.3}\t{a_med:.3}\t{r_med:.4}\t{ci_lo:.4}\t{ci_hi:.4}\t{r_min:.4}\t{r_max:.4}\t{wins}/{repeats}\t{w_med:.4}",
                ARMS[arm]
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} <census|verify|bench|bench_u8> <corpora_dir> [repeats]", args[0]);
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let dir = Path::new(&args[2]);
    match cmd {
        "census" => run_census(dir),
        "verify" => run_verify(dir),
        "bench" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(17);
            run_bench(dir, repeats);
        }
        "bench_u8" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(17);
            run_bench_u8(dir, repeats);
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            std::process::exit(2);
        }
    }
}
