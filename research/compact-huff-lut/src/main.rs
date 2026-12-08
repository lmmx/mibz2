#![forbid(unsafe_code)]
//! CLI harness for the compact `u16` multi-symbol Huffman root LUT capability investigation:
//! - `census <corpora_dir>`: Structural census (lookup counts, K=1/2/3 packing, slow%, sizes).
//! - `verify <corpora_dir>`: 100% symbol-for-symbol and end-bit exactness check across all 7
//!   corpora plus synthetic `alpha=258`, malformed-input, and false-magic rollback tests.
//! - `bench <corpora_dir> [--rounds 15] [--mode full|a2] [--out u8|u16] [--suite phase1|rescue] [--tsv PATH]`:
//!   Paired interleaved thread-CPU (`/proc/thread-self/schedstat` ns) benchmarks with hoisted
//!   reusable scratch and bootstrap 95% CIs.

mod bits;
mod huff_rescue;
mod huff_u16;
mod huff_u32;
mod huff_v7;
mod parse;

use crate::bits::Reg;
use crate::huff_rescue::{
    build_block_tables_u16_unpack, decode_block_1l_u16_unpack, decode_corpus_v5_u32,
    decode_corpus_v6b_u16_unpack, HuffU16Unpack, Scratch2LU16Unpack, Scratch2LU32,
    ScratchU16Unpack, UNPACK_U16,
};
use crate::huff_u16::{
    build_block_tables_u16, build_block_tables_u16z, decode_block_1l_u16, decode_block_1l_u16z,
    decode_corpus_2l_u16, decode_corpus_2l_u16z, HuffU16, ScratchU16, ScratchU16Z,
};
use crate::huff_u32::{
    build_block_tables, decode_block_1l, decode_corpus_2l_u32, HuffU32, ScratchU32,
};
use crate::huff_v7::{
    build_dyn_block, decode_block_v7c, decode_corpus_v7a, decode_corpus_v7b, DynBlock, ScratchV7a,
    ScratchV7b,
};
use crate::parse::{parse_corpus, OutSink, ParsedBlock, SymBuf, GROUP, MAX_GROUPS};
use mibz2::ErrorKind;
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::mem::size_of;
use std::path::Path;
use std::time::Instant;

const CORPORA: &[&str] = &[
    "wikidata", "text", "records", "random", "runs", "pattern", "onebyte",
];

const ARMS_PHASE1: &[&str] = &[
    "C0_u32_b10_1L",
    "V1_u32_b10_2L",
    "V2a_u16_b10_k3_1L",
    "V2b_u16_b10_k3_2L",
    "V3a_u16_b10_k2z_1L",
    "V3b_u16_b10_k2z_2L",
    "V4_u16_b11_k3_1L",
];

const ARMS_RESCUE: &[&str] = &[
    "C0_u32_b10_1L",
    "V5_u32_b10_2L_nosp",
    "V6a_u16_b10_unp_1L",
    "V6b_u16_b10_unp_2L",
    "V6c_u16_b11_unp_1L",
];

const ARMS_V7: &[&str] = &[
    "C0_u32_b10_1L",
    "V7a_u32_b10_2L_zbc",
    "V7b_u16_b10_2L_zbc",
    "V7c_u16_b10_dyn_1L",
    "V6a_u16_b10_unp_1L",
    "V6c_u16_b11_unp_1L",
];

/// Exact thread CPU execution time in nanoseconds via `/proc/thread-self/schedstat` field 0
/// (`sum_exec_runtime`), immune to shared-host wall-clock preemption jitter.
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("schedstat u64")
}

fn load_corpora(dir: &Path) -> Vec<(&'static str, Vec<u8>, Vec<ParsedBlock>)> {
    let mut out = Vec::new();
    for &name in CORPORA {
        let p = dir.join(format!("{name}.bz2"));
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let blocks = parse_corpus(&data);
        out.push((name, data, blocks));
    }
    out
}

fn run_census(dir: &Path) {
    println!("# Struct footprints (bytes)");
    println!(
        "HuffU32 (B=10):        lut={} B, total={} B, 6*lut={} KiB (2L={} KiB)",
        size_of::<[u32; 1024]>(),
        size_of::<HuffU32>(),
        6 * size_of::<[u32; 1024]>() / 1024,
        12 * size_of::<[u32; 1024]>() / 1024
    );
    println!(
        "HuffU16<10> (B=10):    lut={} B, total={} B, 6*lut={} KiB (2L={} KiB)",
        size_of::<[u16; 1024]>(),
        size_of::<HuffU16<10, 1024>>(),
        6 * size_of::<[u16; 1024]>() / 1024,
        12 * size_of::<[u16; 1024]>() / 1024
    );
    println!(
        "HuffU16Unpack<10>:     lut={} B, total={} B, 6*lut={} KiB (2L={} KiB + 3 KiB UNPACK = 27 KiB)",
        size_of::<[u16; 1024]>(),
        size_of::<HuffU16Unpack<10, 1024>>(),
        6 * size_of::<[u16; 1024]>() / 1024,
        12 * size_of::<[u16; 1024]>() / 1024
    );
    println!(
        "HuffU16Unpack<11>:     lut={} B, total={} B, 6*lut={} KiB (1L={} KiB + 3 KiB UNPACK = 27 KiB)",
        size_of::<[u16; 2048]>(),
        size_of::<HuffU16Unpack<11, 2048>>(),
        6 * size_of::<[u16; 2048]>() / 1024,
        6 * size_of::<[u16; 2048]>() / 1024
    );
    println!(
        "HuffU16Dyn<10>:        lut={} B, block_unpack={} B (1L=12+4=16 KiB)",
        size_of::<[u16; 1024]>(),
        size_of::<[u32; 1024]>()
    );
    println!();
    println!(
        "corpus\tblks\tsyms\tC0_lk/s\tV2_d%\tV6a_lk/s\tV6a_d%\tV6c_lk/s\tV6c_d%\tV6c_sl%\tV7c_lk/s\tV7c_d%"
    );

    let corpora = load_corpora(dir);
    let mut s32 = ScratchU32::default();
    let mut s16_10 = ScratchU16::<10, 1024>::default();
    let mut su10 = ScratchU16Unpack::<10, 1024>::default();
    let mut su11 = ScratchU16Unpack::<11, 2048>::default();
    let mut sdyn = huff_v7::DynBlock::default();

    for (name, data, blocks) in &corpora {
        let mut total_syms = 0u64;
        let mut c0_lk = 0u64;
        let mut v2_lk = 0u64;
        let mut v6a_lk = 0u64;
        let mut v6c_lk = 0u64;
        let mut v6c_sl = 0u64;
        let mut v7c_lk = 0u64;

        for blk in blocks {
            total_syms += blk.ref_syms.len() as u64;
            build_block_tables(blk, &mut s32.tables);
            build_block_tables_u16(blk, &mut s16_10.tables);
            build_block_tables_u16_unpack(blk, &mut su10.tables);
            build_block_tables_u16_unpack(blk, &mut su11.tables);
            huff_v7::build_dyn_block(blk, &mut sdyn);

            let (lk0, _) = count_lookups_u32(data, blk, &s32.tables);
            let (lk2, _) = count_lookups_u16::<10, 1024>(data, blk, &s16_10.tables);
            let (lk6a, _) = count_lookups_u16_unpack::<10, 1024>(data, blk, &su10.tables);
            let (lk6c, sl6c) = count_lookups_u16_unpack::<11, 2048>(data, blk, &su11.tables);
            let (lk7c, _) = count_lookups_u16_dyn(data, blk, &sdyn);
            c0_lk += lk0;
            v2_lk += lk2;
            v6a_lk += lk6a;
            v6c_lk += lk6c;
            v6c_sl += sl6c;
            v7c_lk += lk7c;
        }
        let fs = total_syms as f64;
        let r0 = c0_lk as f64 / fs;
        let r2 = v2_lk as f64 / fs;
        let r6a = v6a_lk as f64 / fs;
        let r6c = v6c_lk as f64 / fs;
        let r7c = v7c_lk as f64 / fs;
        println!(
            "{name:8}\t{}\t{total_syms}\t{r0:.4}\t{:+.2}%\t{r6a:.4}\t{:+.2}%\t{r6c:.4}\t{:+.2}%\t{:.3}%\t{r7c:.4}\t{:+.2}%",
            blocks.len(),
            100.0 * (r2 / r0 - 1.0),
            100.0 * (r6a / r0 - 1.0),
            100.0 * (r6c / r0 - 1.0),
            100.0 * v6c_sl as f64 / v6c_lk.max(1) as f64,
            100.0 * (r7c / r0 - 1.0)
        );
    }
}

fn count_lookups_u32(data: &[u8], blk: &ParsedBlock, tables: &[HuffU32; MAX_GROUPS]) -> (u64, u64) {
    let mut r = Reg::at(data, blk.payload_bit);
    let mut lk = 0u64;
    let mut slow = 0u64;
    for &(g, n) in &blk.runs {
        let t = &tables[g as usize];
        let mut rem = n as usize * GROUP;
        while rem > 0 {
            let e = t.lut[r.peek(data, 10) as usize];
            lk += 1;
            let c = (e >> 30) as usize;
            if c != 0 && c <= rem {
                r.skip_short_shl_low4(e);
                rem -= c;
            } else if c != 0 {
                let s = ((e >> 6) & 0xff) as usize;
                r.skip_short(t.sym_len[s] as u32);
                rem -= 1;
            } else {
                slow += 1;
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                if s.unwrap() == blk.eob {
                    return (lk, slow);
                }
                rem -= 1;
            }
        }
    }
    (lk, slow)
}

fn count_lookups_u16<const B: u32, const LEN: usize>(
    data: &[u8],
    blk: &ParsedBlock,
    tables: &[HuffU16<B, LEN>; MAX_GROUPS],
) -> (u64, u64) {
    const M0: [u32; 4] = [0, 0xff, 0x1f, 0x07];
    let mut r = Reg::at(data, blk.payload_bit);
    let mut lk = 0u64;
    let mut slow = 0u64;
    for &(g, n) in &blk.runs {
        let t = &tables[g as usize];
        let mut rem = n as usize * GROUP;
        while rem > 0 {
            let e = t.lut[r.peek(data, B) as usize];
            lk += 1;
            let eu = e as u32;
            let c = (eu >> 14) as usize;
            if c != 0 && c <= rem {
                r.skip_short_mask15(eu);
                rem -= c;
            } else if c != 0 {
                let s = ((eu >> 4) & M0[c]) as usize;
                r.skip_short(t.sym_len[s] as u32);
                rem -= 1;
            } else {
                slow += 1;
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                if s.unwrap() == blk.eob {
                    return (lk, slow);
                }
                rem -= 1;
            }
        }
    }
    (lk, slow)
}

fn count_lookups_u16_unpack<const B: u32, const LEN: usize>(
    data: &[u8],
    blk: &ParsedBlock,
    tables: &[HuffU16Unpack<B, LEN>; MAX_GROUPS],
) -> (u64, u64) {
    let mut r = Reg::at(data, blk.payload_bit);
    let mut lk = 0u64;
    let mut slow = 0u64;
    for &(g, n) in &blk.runs {
        let t = &tables[g as usize];
        let mut rem = n as usize * GROUP;
        while rem > 0 {
            let e = t.lut[r.peek(data, B) as usize];
            lk += 1;
            let eu = e as u32;
            let c = (eu >> 14) as usize;
            if c != 0 && c <= rem {
                r.skip_short_shl_low4(eu);
                rem -= c;
            } else if c != 0 {
                let s = (UNPACK_U16[(eu >> 6) as usize] & 0xff) as usize;
                r.skip_short(t.sym_len[s] as u32);
                rem -= 1;
            } else {
                slow += 1;
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                if s.unwrap() == blk.eob {
                    return (lk, slow);
                }
                rem -= 1;
            }
        }
    }
    (lk, slow)
}

fn count_lookups_u16_dyn(data: &[u8], blk: &ParsedBlock, db: &huff_v7::DynBlock) -> (u64, u64) {
    let mut r = Reg::at(data, blk.payload_bit);
    let mut lk = 0u64;
    let mut slow = 0u64;
    for &(g, n) in &blk.runs {
        let t = &db.tables[g as usize];
        let mut rem = n as usize * GROUP;
        while rem > 0 {
            let e = t.lut[r.peek(data, 10) as usize];
            lk += 1;
            let eu = e as u32;
            let c = (eu >> 14) as usize;
            if c != 0 && c <= rem {
                r.skip_short_shl_low4(eu);
                rem -= c;
            } else if c != 0 {
                let s = (db.unpack[(eu >> 6) as usize] & 0xff) as usize;
                r.skip_short(t.sym_len[s] as u32);
                rem -= 1;
            } else {
                slow += 1;
                let (s, after) = t.decode_entry_slow(e, r, data);
                r = after;
                if s.unwrap() == blk.eob {
                    return (lk, slow);
                }
                rem -= 1;
            }
        }
    }
    (lk, slow)
}

fn run_verify(dir: &Path) {
    let corpora = load_corpora(dir);
    let mut total_blocks = 0usize;
    let mut total_syms = 0usize;

    let mut s32 = ScratchU32::default();
    let mut s16_10 = ScratchU16::<10, 1024>::default();
    let mut s16_11 = ScratchU16::<11, 2048>::default();
    let mut s16z = ScratchU16Z::default();
    let mut su10 = ScratchU16Unpack::<10, 1024>::default();
    let mut su11 = ScratchU16Unpack::<11, 2048>::default();
    let mut s2_32 = Scratch2LU32::default();
    let mut s2_u16 = Scratch2LU16Unpack::default();
    let mut sv7a = ScratchV7a::default();
    let mut sv7b = ScratchV7b::default();
    let mut db = DynBlock::default();

    for (name, data, blocks) in &corpora {
        total_blocks += blocks.len();
        total_syms += blocks.iter().map(|b| b.ref_syms.len()).sum::<usize>();

        for &use_u16 in &[false, true] {
            let sink_label = if use_u16 { "u16" } else { "u8" };
            let mut sb = SymBuf::default();
            let mut vu16 = Vec::new();

            for blk in blocks {
                let check_one = |arm: &str, got_end: u64, sb: &SymBuf, vu16: &Vec<u16>| {
                    assert_eq!(
                        got_end, blk.end_bit,
                        "{name} blk {} {arm} ({sink_label}): end_bit mismatch",
                        blk.block_idx
                    );
                    if use_u16 {
                        assert_eq!(
                            vu16.as_slice(),
                            blk.ref_syms.as_slice(),
                            "{name} blk {} {arm} (u16): syms mismatch",
                            blk.block_idx
                        );
                    } else {
                        assert_eq!(
                            sb.to_u16_vec(),
                            blk.ref_syms,
                            "{name} blk {} {arm} (u8): syms mismatch",
                            blk.block_idx
                        );
                    }
                };

                // C0
                build_block_tables(blk, &mut s32.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l(data, blk, &mut s32, &mut sink).expect("C0")
                };
                check_one("C0", end, &sb, &vu16);

                // V2a
                build_block_tables_u16(blk, &mut s16_10.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l_u16(data, blk, &mut s16_10, &mut sink).expect("V2a")
                };
                check_one("V2a", end, &sb, &vu16);

                // V3a
                build_block_tables_u16z(blk, &mut s16z.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l_u16z(data, blk, &mut s16z, &mut sink).expect("V3a")
                };
                check_one("V3a", end, &sb, &vu16);

                // V4
                build_block_tables_u16(blk, &mut s16_11.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l_u16(data, blk, &mut s16_11, &mut sink).expect("V4")
                };
                check_one("V4", end, &sb, &vu16);

                // V6a
                build_block_tables_u16_unpack(blk, &mut su10.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l_u16_unpack(data, blk, &mut su10, &mut sink).expect("V6a")
                };
                check_one("V6a", end, &sb, &vu16);

                // V6c
                build_block_tables_u16_unpack(blk, &mut su11.tables);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_1l_u16_unpack(data, blk, &mut su11, &mut sink).expect("V6c")
                };
                check_one("V6c", end, &sb, &vu16);

                // V7c
                build_dyn_block(blk, &mut db);
                sb.clear_keep();
                vu16.clear();
                let end = {
                    let mut sink = if use_u16 {
                        OutSink::U16(&mut vu16)
                    } else {
                        OutSink::U8(&mut sb)
                    };
                    decode_block_v7c(data, blk, &mut db, &mut sink).expect("V7c")
                };
                check_one("V7c", end, &sb, &vu16);
            }

            let check_2l = |arm: &str, idx: usize, sb: &SymBuf, vu16: &Vec<u16>| {
                if use_u16 {
                    assert_eq!(
                        vu16.as_slice(),
                        blocks[idx].ref_syms.as_slice(),
                        "{name} blk {idx} {arm} u16"
                    );
                } else {
                    assert_eq!(
                        sb.to_u16_vec(),
                        blocks[idx].ref_syms,
                        "{name} blk {idx} {arm} u8"
                    );
                }
            };

            for (arm_name, ends) in [
                ("V1", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_2l_u32(data, blocks, use_u16, |idx, sb, vu16| {
                        seen[idx] = true;
                        check_2l("V1", idx, sb, vu16);
                    })
                    .expect("V1");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V2b", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_2l_u16(data, blocks, use_u16, |idx, sb, vu16| {
                        seen[idx] = true;
                        check_2l("V2b", idx, sb, vu16);
                    })
                    .expect("V2b");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V3b", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_2l_u16z(data, blocks, use_u16, |idx, sb, vu16| {
                        seen[idx] = true;
                        check_2l("V3b", idx, sb, vu16);
                    })
                    .expect("V3b");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V5", {
                    let mut seen = vec![false; blocks.len()];
                    let e =
                        decode_corpus_v5_u32(data, blocks, &mut s2_32, use_u16, |idx, sb, vu16| {
                            seen[idx] = true;
                            check_2l("V5", idx, sb, vu16);
                        })
                        .expect("V5");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V6b", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_v6b_u16_unpack(
                        data,
                        blocks,
                        &mut s2_u16,
                        use_u16,
                        |idx, sb, vu16| {
                            seen[idx] = true;
                            check_2l("V6b", idx, sb, vu16);
                        },
                    )
                    .expect("V6b");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V7a", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_v7a(data, blocks, &mut sv7a, use_u16, |idx, sb, vu16| {
                        seen[idx] = true;
                        check_2l("V7a", idx, sb, vu16);
                    })
                    .expect("V7a");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
                ("V7b", {
                    let mut seen = vec![false; blocks.len()];
                    let e = decode_corpus_v7b(data, blocks, &mut sv7b, use_u16, |idx, sb, vu16| {
                        seen[idx] = true;
                        check_2l("V7b", idx, sb, vu16);
                    })
                    .expect("V7b");
                    assert!(seen.iter().all(|&x| x));
                    e
                }),
            ] {
                for (i, &e) in ends.iter().enumerate() {
                    assert_eq!(e, blocks[i].end_bit, "{name} blk {i} {arm_name} end_bit");
                }
            }
        }
        println!(
            "VERIFY PASS: {name:10} ({:3} blocks, {:9} syms) — all 14 arms x 2 sinks 100% bit-exact",
            blocks.len(),
            blocks.iter().map(|b| b.ref_syms.len()).sum::<usize>()
        );
    }

    verify_synthetic_adversarial();
    println!(
        "ALL VERIFY PASSED: {total_blocks} real blocks ({total_syms} syms) x 14 arms + synthetic adversarial"
    );
}

fn verify_synthetic_adversarial() {
    let mut lens = vec![9u8; 258];
    lens[0] = 2;
    lens[1] = 3;
    lens[2] = 3;
    lens[256] = 19;
    lens[257] = 20;

    let mut code_of = [(0u32, 0u32); 258];
    let mut next_code = [0u32; 23];
    let mut counts = [0u32; 23];
    for &l in &lens {
        counts[l as usize] += 1;
    }
    let mut c = 0u32;
    for l in 1..=20 {
        next_code[l] = c;
        c = (c + counts[l]) << 1;
    }
    for (s, &l) in lens.iter().enumerate() {
        let lu = l as usize;
        code_of[s] = (next_code[lu], l as u32);
        next_code[lu] += 1;
    }
    let seq: Vec<u16> = vec![
        0, 0, 0, 1, 2, 0, 5, 6, 7, 8, 15, 16, 31, 32, 255, 256, 0, 1, 256, 255, 2, 1, 256, 0, 0, 0,
        257,
    ];
    let mut bits_vec = Vec::new();
    for &s in &seq {
        let (code, len) = code_of[s as usize];
        for b in (0..len).rev() {
            bits_vec.push(((code >> b) & 1) as u8);
        }
    }
    let mut raw = vec![0u8; bits_vec.len().div_ceil(8) + 32];
    for (i, &b) in bits_vec.iter().enumerate() {
        raw[i / 8] |= b << (7 - (i % 8));
    }
    let synth_blk = ParsedBlock {
        block_idx: 0,
        start_bit: 0,
        payload_bit: 0,
        end_bit: bits_vec.len() as u64,
        alpha: 258,
        eob: 257,
        n_groups: 2,
        n_sel: 1024,
        used_groups: 1,
        runs: vec![(0, 1)],
        lens: vec![lens.clone(), lens.clone()],
        ref_syms: seq.clone(),
    };

    let mut s32 = ScratchU32::default();
    let mut s16_10 = ScratchU16::<10, 1024>::default();
    let mut s16_11 = ScratchU16::<11, 2048>::default();
    let mut s16z = ScratchU16Z::default();
    let mut su10 = ScratchU16Unpack::<10, 1024>::default();
    let mut su11 = ScratchU16Unpack::<11, 2048>::default();
    build_block_tables(&synth_blk, &mut s32.tables);
    build_block_tables_u16(&synth_blk, &mut s16_10.tables);
    build_block_tables_u16(&synth_blk, &mut s16_11.tables);
    build_block_tables_u16z(&synth_blk, &mut s16z.tables);
    build_block_tables_u16_unpack(&synth_blk, &mut su10.tables);
    build_block_tables_u16_unpack(&synth_blk, &mut su11.tables);

    let mut sb = SymBuf::default();
    macro_rules! check_ok {
        ($call:expr) => {{
            sb.clear_keep();
            assert_eq!($call.unwrap(), synth_blk.end_bit);
            assert_eq!(sb.to_u16_vec(), seq);
        }};
    }
    check_ok!(decode_block_1l(
        &raw,
        &synth_blk,
        &mut s32,
        &mut OutSink::U8(&mut sb)
    ));
    check_ok!(decode_block_1l_u16(
        &raw,
        &synth_blk,
        &mut s16_10,
        &mut OutSink::U8(&mut sb)
    ));
    check_ok!(decode_block_1l_u16(
        &raw,
        &synth_blk,
        &mut s16_11,
        &mut OutSink::U8(&mut sb)
    ));
    check_ok!(decode_block_1l_u16z(
        &raw,
        &synth_blk,
        &mut s16z,
        &mut OutSink::U8(&mut sb)
    ));
    check_ok!(decode_block_1l_u16_unpack(
        &raw,
        &synth_blk,
        &mut su10,
        &mut OutSink::U8(&mut sb)
    ));
    check_ok!(decode_block_1l_u16_unpack(
        &raw,
        &synth_blk,
        &mut su11,
        &mut OutSink::U8(&mut sb)
    ));

    let bad_raw = vec![0xffu8; 64];
    assert_eq!(
        decode_block_1l(&bad_raw, &synth_blk, &mut s32, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );
    assert_eq!(
        decode_block_1l_u16(&bad_raw, &synth_blk, &mut s16_10, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );
    assert_eq!(
        decode_block_1l_u16(&bad_raw, &synth_blk, &mut s16_11, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );
    assert_eq!(
        decode_block_1l_u16z(&bad_raw, &synth_blk, &mut s16z, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(&bad_raw, &synth_blk, &mut su10, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(&bad_raw, &synth_blk, &mut su11, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::BadHuffmanCode)
    );

    let trunc_raw = vec![0x00u8; 1];
    assert_eq!(
        decode_block_1l(&trunc_raw, &synth_blk, &mut s32, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::Truncated)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(&trunc_raw, &synth_blk, &mut su10, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::Truncated)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(&trunc_raw, &synth_blk, &mut su11, &mut OutSink::U8(&mut sb)),
        Err(ErrorKind::Truncated)
    );

    let overrun_raw = vec![0x00u8; 64];
    assert_eq!(
        decode_block_1l(
            &overrun_raw,
            &synth_blk,
            &mut s32,
            &mut OutSink::U8(&mut sb)
        ),
        Err(ErrorKind::SelectorOverrun)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(
            &overrun_raw,
            &synth_blk,
            &mut su10,
            &mut OutSink::U8(&mut sb)
        ),
        Err(ErrorKind::SelectorOverrun)
    );
    assert_eq!(
        decode_block_1l_u16_unpack(
            &overrun_raw,
            &synth_blk,
            &mut su11,
            &mut OutSink::U8(&mut sb)
        ),
        Err(ErrorKind::SelectorOverrun)
    );
}

struct AllScratch {
    s32: ScratchU32,
    s16_10: ScratchU16<10, 1024>,
    s16_11: ScratchU16<11, 2048>,
    s16z: ScratchU16Z,
    su10: ScratchU16Unpack<10, 1024>,
    su11: ScratchU16Unpack<11, 2048>,
    s2_32: Scratch2LU32,
    s2_u16: Scratch2LU16Unpack,
    sv7a: ScratchV7a,
    sv7b: ScratchV7b,
    db: DynBlock,
    sb: SymBuf,
    vu16: Vec<u16>,
}

impl Default for AllScratch {
    fn default() -> Self {
        let mut sb = SymBuf::default();
        sb.reserve_block(900_100);
        Self {
            s32: ScratchU32::default(),
            s16_10: ScratchU16::default(),
            s16_11: ScratchU16::default(),
            s16z: ScratchU16Z::default(),
            su10: ScratchU16Unpack::default(),
            su11: ScratchU16Unpack::default(),
            s2_32: Scratch2LU32::default(),
            s2_u16: Scratch2LU16Unpack::default(),
            sv7a: ScratchV7a::default(),
            sv7b: ScratchV7b::default(),
            db: DynBlock::default(),
            sb,
            vu16: Vec::with_capacity(900_100),
        }
    }
}

fn time_arm(
    arm: &str,
    data: &[u8],
    blocks: &[ParsedBlock],
    mode: &str,
    use_u16_out: bool,
    sc: &mut AllScratch,
) -> (f64, f64, u64) {
    let mut checksum = 0u64;
    let c0 = thread_cpu_ns();
    let w0 = Instant::now();

    match (arm, mode) {
        ("C0_u32_b10_1L", "full") => {
            for blk in blocks {
                build_block_tables(blk, &mut sc.s32.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l(data, blk, &mut sc.s32, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("C0_u32_b10_1L", "a2") => {
            for blk in blocks {
                build_block_tables(blk, &mut sc.s32.tables);
                checksum = checksum.wrapping_add(sc.s32.tables[0].lut[0] as u64);
            }
        }
        ("V1_u32_b10_2L", "full") => {
            let ends = decode_corpus_2l_u32(data, blocks, use_u16_out, |_i, sb, vu16| {
                checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
            })
            .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V2a_u16_b10_k3_1L", "full") => {
            for blk in blocks {
                build_block_tables_u16(blk, &mut sc.s16_10.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l_u16(data, blk, &mut sc.s16_10, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V2b_u16_b10_k3_2L", "full") => {
            let ends = decode_corpus_2l_u16(data, blocks, use_u16_out, |_i, sb, vu16| {
                checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
            })
            .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V3a_u16_b10_k2z_1L", "full") => {
            for blk in blocks {
                build_block_tables_u16z(blk, &mut sc.s16z.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l_u16z(data, blk, &mut sc.s16z, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V3b_u16_b10_k2z_2L", "full") => {
            let ends = decode_corpus_2l_u16z(data, blocks, use_u16_out, |_i, sb, vu16| {
                checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
            })
            .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V4_u16_b11_k3_1L", "full") => {
            for blk in blocks {
                build_block_tables_u16(blk, &mut sc.s16_11.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l_u16(data, blk, &mut sc.s16_11, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V5_u32_b10_2L_nosp", "full") => {
            let ends =
                decode_corpus_v5_u32(data, blocks, &mut sc.s2_32, use_u16_out, |_i, sb, vu16| {
                    checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
                })
                .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V6a_u16_b10_unp_1L", "full") => {
            for blk in blocks {
                build_block_tables_u16_unpack(blk, &mut sc.su10.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l_u16_unpack(data, blk, &mut sc.su10, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V6a_u16_b10_unp_1L", "a2") => {
            for blk in blocks {
                build_block_tables_u16_unpack(blk, &mut sc.su10.tables);
                checksum = checksum.wrapping_add(sc.su10.tables[0].lut[0] as u64);
            }
        }
        ("V6b_u16_b10_unp_2L", "full") => {
            let ends = decode_corpus_v6b_u16_unpack(
                data,
                blocks,
                &mut sc.s2_u16,
                use_u16_out,
                |_i, sb, vu16| {
                    checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
                },
            )
            .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V6c_u16_b11_unp_1L", "full") => {
            for blk in blocks {
                build_block_tables_u16_unpack(blk, &mut sc.su11.tables);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_1l_u16_unpack(data, blk, &mut sc.su11, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V6c_u16_b11_unp_1L", "a2") => {
            for blk in blocks {
                build_block_tables_u16_unpack(blk, &mut sc.su11.tables);
                checksum = checksum.wrapping_add(sc.su11.tables[0].lut[0] as u64);
            }
        }
        ("V7a_u32_b10_2L_zbc", "full") => {
            let ends =
                decode_corpus_v7a(data, blocks, &mut sc.sv7a, use_u16_out, |_i, sb, vu16| {
                    checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
                })
                .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V7b_u16_b10_2L_zbc", "full") => {
            let ends =
                decode_corpus_v7b(data, blocks, &mut sc.sv7b, use_u16_out, |_i, sb, vu16| {
                    checksum = checksum.wrapping_add((sb.bytes.len() as u64) ^ (vu16.len() as u64));
                })
                .unwrap();
            for e in ends {
                checksum = checksum.wrapping_add(e);
            }
        }
        ("V7c_u16_b10_dyn_1L", "full") => {
            for blk in blocks {
                build_dyn_block(blk, &mut sc.db);
                sc.sb.clear_keep();
                sc.vu16.clear();
                let mut sink = if use_u16_out {
                    OutSink::U16(&mut sc.vu16)
                } else {
                    OutSink::U8(&mut sc.sb)
                };
                let eb = decode_block_v7c(data, blk, &mut sc.db, &mut sink).unwrap();
                checksum =
                    checksum.wrapping_add(eb ^ (sc.sb.bytes.len() as u64) ^ (sc.vu16.len() as u64));
            }
        }
        ("V7c_u16_b10_dyn_1L", "a2") => {
            for blk in blocks {
                build_dyn_block(blk, &mut sc.db);
                checksum = checksum.wrapping_add(sc.db.tables[0].lut[0] as u64);
            }
        }
        _ => panic!("unsupported arm/mode: {arm}/{mode}"),
    }

    let cpu_ms = (thread_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;
    let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
    (cpu_ms, wall_ms, black_box(checksum))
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

fn bootstrap_ci(ratios: &[f64]) -> (f64, f64) {
    let n = ratios.len();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut meds = Vec::with_capacity(2000);
    let mut sample = vec![0.0; n];
    for _ in 0..2000 {
        for slot in &mut sample {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *slot = ratios[(state as usize) % n];
        }
        meds.push(median(sample.clone()));
    }
    meds.sort_by(|a, b| a.total_cmp(b));
    (meds[50], meds[1950])
}

fn run_bench(
    dir: &Path,
    rounds: usize,
    mode: &str,
    use_u16_out: bool,
    suite: &str,
    tsv_path: Option<&Path>,
) {
    let corpora = load_corpora(dir);
    let arms: Vec<&str> = match (suite, mode) {
        ("v7", "a2") => vec![
            "C0_u32_b10_1L",
            "V6a_u16_b10_unp_1L",
            "V7c_u16_b10_dyn_1L",
            "V6c_u16_b11_unp_1L",
        ],
        ("v7", _) => ARMS_V7.to_vec(),
        ("rescue", "a2") => vec!["C0_u32_b10_1L", "V6a_u16_b10_unp_1L", "V6c_u16_b11_unp_1L"],
        ("rescue", _) => ARMS_RESCUE.to_vec(),
        (_, "a2") => vec![
            "C0_u32_b10_1L",
            "V2a_u16_b10_k3_1L",
            "V3a_u16_b10_k2z_1L",
            "V4_u16_b11_k3_1L",
        ],
        _ => ARMS_PHASE1.to_vec(),
    };

    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(f, "corpus\tmode\tout\tround\tarm\tcpu_ms\twall_ms").unwrap();
        f
    });

    let out_label = if use_u16_out { "u16" } else { "u8" };
    println!(
        "# suite={suite} mode={mode} out={out_label} rounds={rounds} primary=wall_ms (cpu_ms also in TSV)"
    );
    println!("corpus\tarm\tmed_wall_ms\tratio_vs_C0\tci95_lo\tci95_hi\tmin_r\tmax_r\twins");

    let mut sc = AllScratch::default();
    for (name, data, blocks) in &corpora {
        let inner_reps = match *name {
            "onebyte" => 2000,
            "pattern" => 200,
            "runs" => 20,
            _ => 1,
        };
        for &arm in &arms {
            let _ = time_arm(arm, data, blocks, mode, use_u16_out, &mut sc);
        }
        let mut times: Vec<Vec<f64>> = vec![vec![0.0; rounds]; arms.len()];
        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            for k in 0..arms.len() {
                let ai = (r + k) % arms.len();
                let mut sum_cpu = 0.0;
                let mut sum_wall = 0.0;
                for _ in 0..inner_reps {
                    let (cms, wms, chk) =
                        time_arm(arms[ai], data, blocks, mode, use_u16_out, &mut sc);
                    black_box(chk);
                    sum_cpu += cms;
                    sum_wall += wms;
                }
                let val_c = sum_cpu / inner_reps as f64;
                let val_w = sum_wall / inner_reps as f64;
                times[ai][r] = val_w;
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{name}\t{mode}\t{out_label}\t{r}\t{}\t{val_c:.6}\t{val_w:.6}",
                        arms[ai]
                    )
                    .unwrap();
                }
            }
        }
        let c0 = &times[0];
        for (ai, &arm) in arms.iter().enumerate() {
            let med_ms = median(times[ai].clone());
            let ratios: Vec<f64> = times[ai]
                .iter()
                .zip(c0.iter())
                .map(|(a, b)| a / b)
                .collect();
            let med_r = median(ratios.clone());
            let (lo, hi) = bootstrap_ci(&ratios);
            let min_r = ratios.iter().copied().fold(f64::INFINITY, f64::min);
            let max_r = ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let wins = ratios.iter().filter(|&&x| x < 1.0).count();
            println!(
                "{name:8}\t{arm:19}\t{med_ms:9.3}\t{med_r:.4}\t{lo:.4}\t{hi:.4}\t{min_r:.4}\t{max_r:.4}\t{wins}/{rounds}"
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: compact-huff-lut <census|verify|bench> <corpora_dir> [--rounds N] [--mode full|a2] [--out u8|u16] [--suite phase1|rescue] [--tsv PATH]");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let dir = Path::new(&args[2]);
    let mut rounds = 15usize;
    let mut mode = "full".to_string();
    let mut use_u16_out = false;
    let mut suite = "rescue".to_string();
    let mut tsv_path: Option<String> = None;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                rounds = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--mode" => {
                mode = args[i + 1].clone();
                i += 2;
            }
            "--out" => {
                use_u16_out = args[i + 1] == "u16";
                i += 2;
            }
            "--suite" => {
                suite = args[i + 1].clone();
                i += 2;
            }
            "--tsv" => {
                tsv_path = Some(args[i + 1].clone());
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }
    match cmd {
        "census" => run_census(dir),
        "verify" => run_verify(dir),
        "bench" => run_bench(
            dir,
            rounds,
            &mode,
            use_u16_out,
            &suite,
            tsv_path.as_deref().map(Path::new),
        ),
        other => panic!("unknown cmd: {other}"),
    }
}
