#![forbid(unsafe_code)]
//! Measurement & verification driver for `decoder-composition--equivariant-interior-mtf-outq`.
//!
//! Modes:
//!   verify  — full byte-exact & CRC-exact parity across wikidata, text, random, records, runs
//!             + exact equivariance census & OutQ16 fragmentation table
//!   grid1   — Q1/Q2 balanced interleaved single-thread paid cost:
//!             Seq-Stock (detect/scalar), Seq-Fold (detect/scalar), EQ-Relabel(P), EQ-ZeroRevisit(P,C)
//!   grid2   — Q2 2-thread parallel within-block equivariant execution on Open (wikidata)
//!             and non-Open (text, random, records) blocks
//!   grid3   — Q3 live zero-oracle early-packet chunked Huffman -> equivariant MTF/OutQ16
//!             streaming pipeline vs monolithic Huff -> Seq-Stock and Huff -> Seq-Fold

use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, Symbols};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::eq_probe_api::{
    self as eq, alloc_relabel_segments, alloc_segments, eq_relabel_decode_open,
    eq_relabel_decode_segmented_par, eq_zero_revisit_decode, eq_zero_revisit_decode_par,
    finish_rle1_crc, open_fold_stock, open_try_run_stock, seq_to_unseq_injective,
    stream_huff_packets_pub,
};
use mibz2::open::OpenCells;
use mibz2::runs::{self, Runs};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::Instant;

struct BlockRec {
    bit_start: u64,
    bit_end: u64,
    level: u32,
    syms: Symbols,
    ref_bwt_len: usize,
    ref_bwt_hash: u64,
    ref_final_crc: u32,
    is_open: bool,
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn read_vm_hwm_kib() -> u64 {
    let Ok(txt) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn read_proc_cpu_ms() -> f64 {
    // /proc/self/stat fields 14 (utime) + 15 (stime) in clock ticks (100 Hz on Linux x86_64)
    let Ok(txt) = std::fs::read_to_string("/proc/self/stat") else {
        return 0.0;
    };
    let Some(rp) = txt.rfind(')') else {
        return 0.0;
    };
    let fields: Vec<&str> = txt[rp + 2..].split_whitespace().collect();
    if fields.len() < 13 {
        return 0.0;
    }
    let utime: u64 = fields[11].parse().unwrap_or(0);
    let stime: u64 = fields[12].parse().unwrap_or(0);
    (utime + stime) as f64 * 10.0
}

fn even_cuts(len: usize, p: usize) -> Vec<usize> {
    (0..=p).map(|i| i * len / p).collect()
}

fn load_corpus(path: &str) -> (Vec<u8>, Vec<BlockRec>) {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let mut blocks = Vec::new();
    let mut scan = ScanScratch::default();
    let mut scratch = Scratch::<OpenCells>::default();
    let mut oc_ref = OpenCells::default();
    let mut runs = Runs::default();
    let mut bit = 0u64;
    let total_bits = (data.len() as u64) * 8;
    let mut level = 9u32;

    while bit + 32 <= total_bits {
        let byte_pos = bit.div_ceil(8) as usize;
        if byte_pos + 4 <= data.len()
            && &data[byte_pos..byte_pos + 3] == b"BZh"
            && (b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            level = (data[byte_pos + 3] - b'0') as u32;
            bit = ((byte_pos + 4) as u64) * 8;
        } else {
            break;
        }

        loop {
            let start = bit;
            let mut br = Bits::at(&data, bit);
            match read_item_with_scratch(&mut br, level, Vec::new(), &mut scan) {
                Ok(Item::Block(b)) => {
                    let end = br.bit_pos();
                    let mut final_out = Vec::new();
                    let final_crc =
                        decode_block(&b, Kernels::detect(), &mut scratch, &mut final_out)
                            .expect("ref decode_block");
                    assert_eq!(final_crc, b.crc);

                    let mut bwt_out = Vec::new();
                    let n = runs::front(&b, &mut runs, Kernels::detect()).expect("ref runs::front");
                    let recs = runs.records();
                    let inj = seq_to_unseq_injective(&b);
                    let is_open = if runs::takes_runs(&b) {
                        open_try_run_stock(&mut oc_ref, recs, inj, n, b.orig_ptr, &mut bwt_out)
                    } else {
                        false
                    };
                    if !is_open {
                        let mut seg = Segmented::default();
                        seg.invert_runs(&runs, n, b.orig_ptr, &mut bwt_out, Kernels::detect());
                    }
                    let ref_bwt_hash = fnv1a64(&bwt_out);
                    blocks.push(BlockRec {
                        bit_start: start,
                        bit_end: end,
                        level,
                        syms: b,
                        ref_bwt_len: n,
                        ref_bwt_hash,
                        ref_final_crc: final_crc,
                        is_open,
                    });
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    bit = br.bit_pos();
                    break;
                }
                Err((k, _)) => panic!("{path} at bit {start}: {k:?}"),
            }
        }
    }
    (data, blocks)
}

fn run_verify() {
    let corpora = [
        ("wikidata", "target/corpus/wikidata.bz2"),
        ("text", "target/corpus/text.bz2"),
        ("random", "target/corpus/random.bz2"),
        ("records", "target/corpus/records.bz2"),
        ("runs", "target/corpus/runs.bz2"),
    ];
    println!("=== VERIFY: 100% BYTE & ADMISSION PARITY ===");
    println!("corpus\tblocks\topen\tnon_open\tOpen_EQ_exact\tRelabel_exact\tSeg_EQ_exact\tLive_EQ_exact\tint_rle1\tseam_rle1\tp_thick_splits");

    let mut wiki_blocks: Option<Vec<BlockRec>> = None;

    for (name, path) in corpora {
        let (raw, blocks) = load_corpus(path);
        let mut oc = OpenCells::default();
        let mut seg_bwt = Segmented::default();
        let mut runs = Runs::default();
        let mut rsegs = alloc_relabel_segments(8);
        let mut rbuf = Vec::new();
        let mut out = Vec::new();
        let mut scan = ScanScratch::default();

        let mut open_cnt = 0usize;
        let mut non_open_cnt = 0usize;
        let mut eq_ok = 0usize;
        let mut rel_ok = 0usize;
        let mut seg_ok = 0usize;
        let mut live_ok = 0usize;
        let mut int_rle1 = 0u64;
        let mut seam_rle1 = 0u64;
        let mut p_splits = 0u64;

        let mut segs64 = alloc_segments::<64, 80>(8);
        let mut segs128 = alloc_segments::<128, 144>(8);
        let mut segs256 = alloc_segments::<256, 272>(8);
        let mut segs1008 = alloc_segments::<1008, 1024>(8);

        for (bi, blk) in blocks.iter().enumerate() {
            if blk.is_open {
                open_cnt += 1;
            } else {
                non_open_cnt += 1;
            }
            let syms_len = blk.syms.syms.len();

            // Check EQ-ZeroRevisit across P in {1, 2, 4, 8} and C in {64, 128, 256, 1008}
            for &p in &[1usize, 2, 4, 8] {
                let cuts = even_cuts(syms_len, p);
                macro_rules! verify_c {
                    ($segs:expr, $c:expr, $s:expr, $record:expr) => {{
                        out.clear();
                        let (st, _) =
                            eq_zero_revisit_decode::<$c, $s>(&blk.syms, &cuts, &mut oc, $segs, &mut out)
                                .unwrap_or_else(|e| panic!("{name} blk {bi} P={p} C={}: {e:?}", $c));
                        assert_eq!(st.n, blk.ref_bwt_len, "{name} blk {bi} P={p} C={}: len", $c);
                        if blk.is_open {
                            assert!(st.admitted_open, "{name} blk {bi} P={p} C={}: admission", $c);
                            assert_eq!(
                                fnv1a64(&out),
                                blk.ref_bwt_hash,
                                "{name} blk {bi} P={p} C={}: hash",
                                $c
                            );
                            if $record {
                                int_rle1 += u64::from(st.interior_rle1_sites);
                                seam_rle1 += u64::from(st.seam_rle1_sites);
                                p_splits += u64::from(st.orig_ptr_thick_split);
                            }
                        }
                    }};
                }
                verify_c!(&mut segs64, 64, 80, false);
                verify_c!(&mut segs128, 128, 144, p == 4);
                verify_c!(&mut segs256, 256, 272, false);
                verify_c!(&mut segs1008, 1008, 1024, false);

                // Verify 2-thread parallel path on P=4 C=128
                if p == 4 {
                    out.clear();
                    let (st, _) = eq_zero_revisit_decode_par::<128, 144>(
                        &blk.syms,
                        &cuts,
                        &mut oc,
                        &mut segs128,
                        &mut out,
                    )
                    .unwrap();
                    if blk.is_open {
                        assert_eq!(fnv1a64(&out), blk.ref_bwt_hash);
                    }
                    let _ = st;
                }
            }
            eq_ok += 1;

            // Check EQ-Relabel (Open) & EQ-Runs (Segmented) at P=4
            let cuts4 = even_cuts(syms_len, 4);
            out.clear();
            let (adm, n_rel, _, _) =
                eq_relabel_decode_open(&blk.syms, &cuts4, &mut oc, &mut rsegs, &mut rbuf, &mut out)
                    .unwrap();
            assert_eq!(n_rel, blk.ref_bwt_len);
            if blk.is_open {
                assert!(adm);
                assert_eq!(fnv1a64(&out), blk.ref_bwt_hash);
            }
            rel_ok += 1;

            out.clear();
            let (n_seg, _, _) = eq_relabel_decode_segmented_par(
                &blk.syms,
                &cuts4,
                &mut seg_bwt,
                &mut runs,
                &mut rsegs,
                Kernels::detect(),
                true,
                &mut out,
            )
            .unwrap();
            assert_eq!(n_seg, blk.ref_bwt_len);
            assert_eq!(fnv1a64(&out), blk.ref_bwt_hash);
            seg_ok += 1;

            // Check Live-Stream-EQ (zero-oracle chunked Huffman -> equivariant MTF -> Open -> RLE1+CRC)
            if blk.is_open {
                let mut lsegs = alloc_segments::<128, 144>(0);
                let mut pkts: Vec<(usize, Vec<u16>)> = Vec::new();
                let (end_bit, hdr) =
                    stream_huff_packets_pub(&raw, blk.bit_start, blk.level, &mut scan, 16384, |id, buf| {
                        pkts.push((id, buf));
                    })
                    .expect("live stream huff");
                assert_eq!(end_bit, blk.bit_end);
                for (id, buf) in &pkts {
                    while lsegs.len() <= *id {
                        lsegs.push(Default::default());
                    }
                    eq::exec_one_segment(&mut lsegs[*id], buf, hdr.eob, hdr.max_len, *id == 0);
                }
                let stub = Symbols {
                    crc: hdr.crc,
                    orig_ptr: hdr.orig_ptr,
                    seq_to_unseq: hdr.seq_to_unseq,
                    syms: Vec::new(),
                    eob: hdr.eob,
                    max_len: hdr.max_len,
                };
                out.clear();
                let st = eq::settle_segments_pub(&lsegs, &stub, &mut oc, &mut out).unwrap();
                assert!(st.admitted_open);
                assert_eq!(fnv1a64(&out), blk.ref_bwt_hash);
                let crc = finish_rle1_crc(&mut out, hdr.crc, Kernels::detect()).unwrap();
                assert_eq!(crc, blk.ref_final_crc);
                live_ok += 1;
            }
        }

        println!(
            "{name}\t{}\t{open_cnt}\t{non_open_cnt}\t{eq_ok}/{}\t{rel_ok}/{}\t{seg_ok}/{}\t{live_ok}/{open_cnt}\t{int_rle1}\t{seam_rle1}\t{p_splits}",
            blocks.len(),
            blocks.len(),
            blocks.len(),
            blocks.len()
        );
        if name == "wikidata" {
            wiki_blocks = Some(blocks);
        }
    }

    // Print exact OutQ16 Fragmentation Matrix on all 233 Wikidata Open blocks!
    if let Some(blocks) = wiki_blocks {
        let open_blks: Vec<&BlockRec> = blocks.iter().filter(|b| b.is_open).collect();
        println!("\n=== FRAGMENTATION MATRIX (233 Wikidata Open blocks) ===");
        println!("P\tC\tSTRIDE\tavg_chunks\tmax_chunks\tavg_active_slots\tavg_alloc_KiB\tmax_alloc_KiB\tavg_used_KiB\tutil_pct\tratio_vs_900KiB");
        let mut oc = OpenCells::default();
        let mut out = Vec::new();
        for &p in &[1usize, 2, 4, 8] {
            macro_rules! frag_row {
                ($c:expr, $s:expr) => {{
                    let mut segs = alloc_segments::<$c, $s>(p);
                    let mut sum_ch = 0u64;
                    let mut max_ch = 0u32;
                    let mut sum_act = 0u64;
                    let mut sum_alloc = 0u64;
                    let mut max_alloc = 0usize;
                    let mut sum_used = 0u64;
                    for blk in &open_blks {
                        let cuts = even_cuts(blk.syms.syms.len(), p);
                        out.clear();
                        let (st, _) =
                            eq_zero_revisit_decode::<$c, $s>(&blk.syms, &cuts, &mut oc, &mut segs, &mut out)
                                .unwrap();
                        sum_ch += u64::from(st.total_chunks);
                        max_ch = max_ch.max(st.total_chunks);
                        sum_act += u64::from(st.total_active_slots);
                        sum_alloc += st.outq_bytes_alloc as u64;
                        max_alloc = max_alloc.max(st.outq_bytes_alloc);
                        sum_used += st.outq_bytes_used as u64;
                    }
                    let nb = open_blks.len() as f64;
                    let avg_alloc_kib = (sum_alloc as f64 / nb) / 1024.0;
                    let max_alloc_kib = (max_alloc as f64) / 1024.0;
                    let avg_used_kib = (sum_used as f64 / nb) / 1024.0;
                    let util = 100.0 * (sum_used as f64) / (sum_alloc as f64);
                    let ratio_900 = avg_alloc_kib / 900.0;
                    println!(
                        "{p}\t{}\t{}\t{:.1}\t{max_ch}\t{:.1}\t{avg_alloc_kib:.1}\t{max_alloc_kib:.1}\t{avg_used_kib:.1}\t{util:.1}\t{ratio_900:.3}",
                        $c,
                        $s,
                        sum_ch as f64 / nb,
                        sum_act as f64 / nb,
                    );
                }};
            }
            frag_row!(64, 80);
            frag_row!(128, 144);
            frag_row!(256, 272);
            frag_row!(512, 528);
            frag_row!(1008, 1024);
        }
    }
}

fn run_grid1(rounds: usize) {
    let (_, mut blocks) = load_corpus("target/corpus/wikidata.bz2");
    blocks.retain(|b| b.is_open);
    let nb = blocks.len();
    println!("=== GRID 1: SINGLE-THREAD PAID COST (233 Wikidata Open blocks, {rounds} interleaved rounds) ===");
    println!("round\tarm\twall_ms\tmtf_ms\tseam_or_rel_ms\tinduce_ms\twire_ms\twalk_ms\talloc_KiB\tVmHWM_KiB");

    let mut oc = OpenCells::default();
    let mut runs = Runs::default();
    let mut out = Vec::with_capacity(1_000_000);
    let mut rsegs = alloc_relabel_segments(8);
    let mut rbuf = Vec::with_capacity(200_000);

    let mut segs64 = alloc_segments::<64, 80>(8);
    let mut segs128 = alloc_segments::<128, 144>(8);
    let mut segs256 = alloc_segments::<256, 272>(8);
    let mut segs512 = alloc_segments::<512, 528>(8);
    let mut segs1008 = alloc_segments::<1008, 1024>(8);

    // 1 warmup round across all arms
    for round in 0..=rounds {
        let label_round = round; // 0 = warmup (printed with round=0)

        // Arm 1: Seq-Stock (AVX2 detect)
        {
            let t0 = Instant::now();
            let mut mtf_ns = 0u64;
            for blk in &blocks {
                let tm = Instant::now();
                let n = runs::front(&blk.syms, &mut runs, Kernels::detect()).unwrap();
                mtf_ns += tm.elapsed().as_nanos() as u64;
                let recs = runs.records();
                let ok = open_try_run_stock(&mut oc, recs, true, n, blk.syms.orig_ptr, &mut out);
                debug_assert!(ok);
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{label_round}\tSeq-Stock-AVX2\t{wall_ms:.3}\t{:.3}\t0.000\t0.000\t0.000\t0.000\t0.0\t{}",
                mtf_ns as f64 / 1e6,
                read_vm_hwm_kib()
            );
        }

        // Arm 2: Seq-Stock (Scalar — apples-to-apples zero-unsafe MTF baseline)
        {
            let t0 = Instant::now();
            let mut mtf_ns = 0u64;
            for blk in &blocks {
                let tm = Instant::now();
                let n = runs::front_scalar(&blk.syms, &mut runs).unwrap();
                mtf_ns += tm.elapsed().as_nanos() as u64;
                let recs = runs.records();
                let ok = open_try_run_stock(&mut oc, recs, true, n, blk.syms.orig_ptr, &mut out);
                debug_assert!(ok);
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{label_round}\tSeq-Stock-Scalar\t{wall_ms:.3}\t{:.3}\t0.000\t0.000\t0.000\t0.000\t0.0\t{}",
                mtf_ns as f64 / 1e6,
                read_vm_hwm_kib()
            );
        }

        // Arm 3: Seq-Fold (mtf-fold AVX2 detect)
        {
            let t0 = Instant::now();
            for blk in &mut blocks {
                let res = open_fold_stock(&mut oc, &mut blk.syms, &mut runs, Kernels::detect(), &mut out);
                assert!(matches!(res, mibz2::runs::fold::Outcome::Done(_)));
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{label_round}\tSeq-Fold-AVX2\t{wall_ms:.3}\t0.000\t0.000\t0.000\t0.000\t0.000\t0.0\t{}",
                read_vm_hwm_kib()
            );
        }

        // Arm 4: Seq-Fold (mtf-fold Scalar)
        {
            let t0 = Instant::now();
            for blk in &mut blocks {
                let res = open_fold_stock(&mut oc, &mut blk.syms, &mut runs, Kernels::scalar(), &mut out);
                assert!(matches!(res, mibz2::runs::fold::Outcome::Done(_)));
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{label_round}\tSeq-Fold-Scalar\t{wall_ms:.3}\t0.000\t0.000\t0.000\t0.000\t0.000\t0.0\t{}",
                read_vm_hwm_kib()
            );
        }

        // Arm 5: EQ-Relabel(P=2, 4)
        for &p in &[2usize, 4] {
            let t0 = Instant::now();
            let (mut seg_ns, mut rel_ns) = (0u64, 0u64);
            for blk in &blocks {
                let cuts = even_cuts(blk.syms.syms.len(), p);
                let (adm, _, sn, rn) =
                    eq_relabel_decode_open(&blk.syms, &cuts, &mut oc, &mut rsegs, &mut rbuf, &mut out)
                        .unwrap();
                debug_assert!(adm);
                seg_ns += sn;
                rel_ns += rn;
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!(
                "{label_round}\tEQ-Relabel-P{p}\t{wall_ms:.3}\t{:.3}\t{:.3}\t0.000\t0.000\t0.000\t0.0\t{}",
                seg_ns as f64 / 1e6,
                rel_ns as f64 / 1e6,
                read_vm_hwm_kib()
            );
        }

        // Arm 6: EQ-ZeroRevisit across P in {1, 2, 4, 8} and C in {64, 128, 256, 512, 1008}
        macro_rules! bench_eq {
            ($arm:expr, $p:expr, $segs:expr, $c:expr, $s:expr) => {{
                let t0 = Instant::now();
                let (mut seg_ns, mut seam_ns, mut ind_ns, mut wire_ns, mut walk_ns) =
                    (0u64, 0u64, 0u64, 0u64, 0u64);
                let mut sum_alloc = 0u64;
                for blk in &blocks {
                    let cuts = even_cuts(blk.syms.syms.len(), $p);
                    let (st, sn) =
                        eq_zero_revisit_decode::<$c, $s>(&blk.syms, &cuts, &mut oc, $segs, &mut out)
                            .unwrap();
                    debug_assert!(st.admitted_open);
                    seg_ns += sn;
                    seam_ns += st.seam_ns;
                    ind_ns += st.induce_ns;
                    wire_ns += st.wire_ns;
                    walk_ns += st.walk_ns;
                    sum_alloc += st.outq_bytes_alloc as u64;
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "{label_round}\t{}\t{wall_ms:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{}",
                    $arm,
                    seg_ns as f64 / 1e6,
                    seam_ns as f64 / 1e6,
                    ind_ns as f64 / 1e6,
                    wire_ns as f64 / 1e6,
                    walk_ns as f64 / 1e6,
                    (sum_alloc as f64 / nb as f64) / 1024.0,
                    read_vm_hwm_kib()
                );
            }};
        }

        bench_eq!("EQ-ZR-P1-C128", 1, &mut segs128, 128, 144);
        bench_eq!("EQ-ZR-P1-C1008", 1, &mut segs1008, 1008, 1024);
        bench_eq!("EQ-ZR-P2-C64", 2, &mut segs64, 64, 80);
        bench_eq!("EQ-ZR-P2-C128", 2, &mut segs128, 128, 144);
        bench_eq!("EQ-ZR-P2-C256", 2, &mut segs256, 256, 272);
        bench_eq!("EQ-ZR-P2-C512", 2, &mut segs512, 512, 528);
        bench_eq!("EQ-ZR-P2-C1008", 2, &mut segs1008, 1008, 1024);
        bench_eq!("EQ-ZR-P4-C64", 4, &mut segs64, 64, 80);
        bench_eq!("EQ-ZR-P4-C128", 4, &mut segs128, 128, 144);
        bench_eq!("EQ-ZR-P4-C256", 4, &mut segs256, 256, 272);
        bench_eq!("EQ-ZR-P4-C512", 4, &mut segs512, 512, 528);
        bench_eq!("EQ-ZR-P4-C1008", 4, &mut segs1008, 1008, 1024);
        bench_eq!("EQ-ZR-P8-C64", 8, &mut segs64, 64, 80);
        bench_eq!("EQ-ZR-P8-C128", 8, &mut segs128, 128, 144);
    }
}

fn run_grid2(rounds: usize) {
    println!("=== GRID 2: 2-THREAD PARALLEL WITHIN-BLOCK EQUIVARIANT EXECUTION ({rounds} rounds) ===");
    println!("corpus\tround\tarm\twall_ms\tcpu_ms\tmtf_stage_ms\tseam_ms\tVmHWM_KiB");

    // Part A: 233 Wikidata Open blocks (1T vs 2T parallel EQ-ZeroRevisit at C=128 and C=256)
    {
        let (_, mut blocks) = load_corpus("target/corpus/wikidata.bz2");
        blocks.retain(|b| b.is_open);
        let mut oc = OpenCells::default();
        let mut segs128 = alloc_segments::<128, 144>(8);
        let mut out = Vec::with_capacity(1_000_000);

        for round in 0..=rounds {
            for &(arm, p, par) in &[
                ("EQ-ZR-1T-P2-C128", 2usize, false),
                ("EQ-ZR-2T-P2-C128", 2, true),
                ("EQ-ZR-2T-P4-C128", 4, true),
                ("EQ-ZR-2T-P8-C128", 8, true),
            ] {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                let (mut seg_ns, mut seam_ns) = (0u64, 0u64);
                for blk in &blocks {
                    let cuts = even_cuts(blk.syms.syms.len(), p);
                    let (st, sn) = if par {
                        eq_zero_revisit_decode_par::<128, 144>(&blk.syms, &cuts, &mut oc, &mut segs128, &mut out).unwrap()
                    } else {
                        eq_zero_revisit_decode::<128, 144>(&blk.syms, &cuts, &mut oc, &mut segs128, &mut out).unwrap()
                    };
                    seg_ns += sn;
                    seam_ns += st.seam_ns;
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                println!(
                    "wikidata_open\t{round}\t{arm}\t{wall_ms:.3}\t{cpu_ms:.1}\t{:.3}\t{:.3}\t{}",
                    seg_ns as f64 / 1e6,
                    seam_ns as f64 / 1e6,
                    read_vm_hwm_kib()
                );
            }
        }
    }

    // Part B: Non-Open guard corpora (text, random, records) — Seq-Runs vs EQ-Runs 1T vs 2T!
    for (name, path) in [
        ("text", "target/corpus/text.bz2"),
        ("random", "target/corpus/random.bz2"),
        ("records", "target/corpus/records.bz2"),
    ] {
        let (_, blocks) = load_corpus(path);
        let mut seg_bwt = Segmented::default();
        let mut runs = Runs::default();
        let mut rsegs = alloc_relabel_segments(4);
        let mut out = Vec::with_capacity(1_000_000);

        for round in 0..=rounds {
            // Seq-Runs (AVX2 detect)
            {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                let mut mtf_ns = 0u64;
                for blk in &blocks {
                    let tm = Instant::now();
                    let n = runs::front(&blk.syms, &mut runs, Kernels::detect()).unwrap();
                    mtf_ns += tm.elapsed().as_nanos() as u64;
                    seg_bwt.invert_runs(&runs, n, blk.syms.orig_ptr, &mut out, Kernels::detect());
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                println!(
                    "{name}\t{round}\tSeq-Runs-AVX2\t{wall_ms:.3}\t{cpu_ms:.1}\t{:.3}\t0.000\t{}",
                    mtf_ns as f64 / 1e6,
                    read_vm_hwm_kib()
                );
            }

            // Seq-Runs (Scalar)
            {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                let mut mtf_ns = 0u64;
                for blk in &blocks {
                    let tm = Instant::now();
                    let n = runs::front_scalar(&blk.syms, &mut runs).unwrap();
                    mtf_ns += tm.elapsed().as_nanos() as u64;
                    seg_bwt.invert_runs(&runs, n, blk.syms.orig_ptr, &mut out, Kernels::detect());
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                println!(
                    "{name}\t{round}\tSeq-Runs-Scalar\t{wall_ms:.3}\t{cpu_ms:.1}\t{:.3}\t0.000\t{}",
                    mtf_ns as f64 / 1e6,
                    read_vm_hwm_kib()
                );
            }

            // EQ-Runs 1T and 2T (P=2)
            for &(arm, par) in &[("EQ-Runs-1T-P2", false), ("EQ-Runs-2T-P2", true)] {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                let (mut seg_ns, mut inv_ns) = (0u64, 0u64);
                for blk in &blocks {
                    let cuts = even_cuts(blk.syms.syms.len(), 2);
                    let (_, sn, iv) = eq_relabel_decode_segmented_par(
                        &blk.syms,
                        &cuts,
                        &mut seg_bwt,
                        &mut runs,
                        &mut rsegs,
                        Kernels::detect(),
                        par,
                        &mut out,
                    )
                    .unwrap();
                    seg_ns += sn;
                    inv_ns += iv;
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                let _ = inv_ns;
                println!(
                    "{name}\t{round}\t{arm}\t{wall_ms:.3}\t{cpu_ms:.1}\t{:.3}\t0.000\t{}",
                    seg_ns as f64 / 1e6,
                    read_vm_hwm_kib()
                );
            }
        }
    }
}

fn run_grid3(rounds: usize) {
    println!("=== GRID 3: LIVE ZERO-ORACLE EARLY-PACKET CHUNKED HUFFMAN -> EQUIVARIANT MTF/OutQ16 ({rounds} rounds) ===");
    println!("corpus\tround\tarm\twall_ms\tcpu_ms\tpackets\tseam_ms\tVmHWM_KiB");

    for (name, path) in [
        ("wikidata_open", "target/corpus/wikidata.bz2"),
        ("runs", "target/corpus/runs.bz2"),
    ] {
        let (raw, mut blocks) = load_corpus(path);
        blocks.retain(|b| b.is_open);
        if blocks.is_empty() {
            continue;
        }
        let mut scan = ScanScratch::default();
        let mut scratch = Scratch::<OpenCells>::default();
        let mut oc = OpenCells::default();
        let mut runs_sc = Runs::default();
        let mut out = Vec::with_capacity(1_000_000);
        let mut syms_buf = Vec::with_capacity(200_000);

        for round in 0..=rounds {
            // Arm A: Mono-Stock (full Huff -> runs::front -> OpenCells -> RLE1+CRC)
            {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                for blk in &blocks {
                    let mut br = Bits::at(&raw, blk.bit_start);
                    let Item::Block(b) = read_item_with_scratch(&mut br, blk.level, std::mem::take(&mut syms_buf), &mut scan).unwrap() else {
                        unreachable!();
                    };
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut out).unwrap();
                    debug_assert_eq!(crc, blk.ref_final_crc);
                    syms_buf = b.syms;
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                println!(
                    "{name}\t{round}\tMono-Stock\t{wall_ms:.3}\t{cpu_ms:.1}\t0\t0.000\t{}",
                    read_vm_hwm_kib()
                );
            }

            // Arm B: Mono-Fold (full Huff -> OpenCells::fold -> RLE1+CRC)
            {
                let c0 = read_proc_cpu_ms();
                let t0 = Instant::now();
                for blk in &blocks {
                    let mut br = Bits::at(&raw, blk.bit_start);
                    let Item::Block(mut b) = read_item_with_scratch(&mut br, blk.level, std::mem::take(&mut syms_buf), &mut scan).unwrap() else {
                        unreachable!();
                    };
                    let res = open_fold_stock(&mut oc, &mut b, &mut runs_sc, Kernels::detect(), &mut out);
                    assert!(matches!(res, mibz2::runs::fold::Outcome::Done(_)));
                    let crc = finish_rle1_crc(&mut out, b.crc, Kernels::detect()).unwrap();
                    debug_assert_eq!(crc, blk.ref_final_crc);
                    syms_buf = b.syms;
                }
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let cpu_ms = read_proc_cpu_ms() - c0;
                println!(
                    "{name}\t{round}\tMono-Fold\t{wall_ms:.3}\t{cpu_ms:.1}\t0\t0.000\t{}",
                    read_vm_hwm_kib()
                );
            }

            // Arm C: Live-EQ-Sync(K) (per-block barrier: isolates true within-block Huffman||MTF overlap)
            // and Live-EQ-Pipe(K) (continuous 2-thread streaming pipeline).
            for &(mode_name, sync_block) in &[("Live-EQ-Sync", true), ("Live-EQ-Pipe", false)] {
                for &pkt_k in &[8192usize, 16384, 32768] {
                    let c0 = read_proc_cpu_ms();
                    let t0 = Instant::now();

                    enum Msg {
                        BlockStart { eob: u16, max_len: usize },
                        Packet { id: usize, syms: Vec<u16> },
                        BlockEnd { hdr: mibz2::block::EqBlockHeader, expected_crc: u32 },
                        Shutdown,
                    }
                    let (msg_tx, msg_rx) = std::sync::mpsc::sync_channel::<Msg>(16);
                    let (done_tx, done_rx) = std::sync::mpsc::channel::<(u64, u64)>();

                    let handle = std::thread::spawn(move || {
                        let mut segs = alloc_segments::<128, 144>(32);
                        let mut oc_w = OpenCells::default();
                        let mut out_w = Vec::with_capacity(1_000_000);
                        let mut cur_eob = 0u16;
                        let mut cur_max = 0usize;
                        let mut cur_n_segs = 0usize;
                        let mut seam_ns_acc = 0u64;
                        let mut pkt_acc = 0u64;

                        while let Ok(msg) = msg_rx.recv() {
                            match msg {
                                Msg::BlockStart { eob, max_len } => {
                                    cur_eob = eob;
                                    cur_max = max_len;
                                    cur_n_segs = 0;
                                }
                                Msg::Packet { id, syms } => {
                                    while segs.len() <= id {
                                        segs.push(Default::default());
                                    }
                                    eq::exec_one_segment(&mut segs[id], &syms, cur_eob, cur_max, id == 0);
                                    cur_n_segs = cur_n_segs.max(id + 1);
                                    pkt_acc += 1;
                                }
                                Msg::BlockEnd { hdr, expected_crc } => {
                                    let stub = Symbols {
                                        crc: hdr.crc,
                                        orig_ptr: hdr.orig_ptr,
                                        seq_to_unseq: hdr.seq_to_unseq,
                                        syms: Vec::new(),
                                        eob: hdr.eob,
                                        max_len: hdr.max_len,
                                    };
                                    out_w.clear();
                                    let st = eq::settle_segments_pub(
                                        &segs[..cur_n_segs],
                                        &stub,
                                        &mut oc_w,
                                        &mut out_w,
                                    )
                                    .unwrap();
                                    assert!(st.admitted_open);
                                    seam_ns_acc += st.seam_ns;
                                    let crc = finish_rle1_crc(&mut out_w, expected_crc, Kernels::detect()).unwrap();
                                    debug_assert_eq!(crc, expected_crc);
                                    let _ = done_tx.send((pkt_acc, seam_ns_acc));
                                    pkt_acc = 0;
                                    seam_ns_acc = 0;
                                }
                                Msg::Shutdown => break,
                            }
                        }
                    });

                    let mut total_pkts = 0u64;
                    let mut total_seam_ns = 0u64;
                    for blk in &blocks {
                        let _ = msg_tx.send(Msg::BlockStart {
                            eob: blk.syms.eob,
                            max_len: blk.syms.max_len,
                        });
                        let (_end_bit, hdr) = stream_huff_packets_pub(
                            &raw,
                            blk.bit_start,
                            blk.level,
                            &mut scan,
                            pkt_k,
                            |id, syms| {
                                let _ = msg_tx.send(Msg::Packet { id, syms });
                            },
                        )
                        .expect("stream huff");
                        let _ = msg_tx.send(Msg::BlockEnd {
                            hdr,
                            expected_crc: blk.ref_final_crc,
                        });
                        if sync_block {
                            let (p, sn) = done_rx.recv().unwrap();
                            total_pkts += p;
                            total_seam_ns += sn;
                        }
                    }
                    let _ = msg_tx.send(Msg::Shutdown);
                    if !sync_block {
                        for _ in 0..blocks.len() {
                            let (p, sn) = done_rx.recv().unwrap();
                            total_pkts += p;
                            total_seam_ns += sn;
                        }
                    }
                    let _ = handle.join();
                    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let cpu_ms = read_proc_cpu_ms() - c0;
                    println!(
                        "{name}\t{round}\t{mode_name}-K{pkt_k}\t{wall_ms:.3}\t{cpu_ms:.1}\t{total_pkts}\t{:.3}\t{}",
                        total_seam_ns as f64 / 1e6,
                        read_vm_hwm_kib()
                    );
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("verify");
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    match mode {
        "verify" => run_verify(),
        "grid1" => run_grid1(rounds),
        "grid2" => run_grid2(rounds),
        "grid3" => run_grid3(rounds),
        _ => panic!("unknown mode: {mode}"),
    }
}
