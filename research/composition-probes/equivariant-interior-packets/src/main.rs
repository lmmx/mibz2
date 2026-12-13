#![forbid(unsafe_code)]
//! CLI driver for `decoder-composition--equivariant-interior-packets`.
//!
//! Subcommands:
//!   verify   <corpus_dir>
//!   census   <corpus_dir> <dev|heldout|all>
//!   bench-m1 <corpus_dir> <dev|heldout|all> <rounds>
//!   bench-m2 <corpus_dir> <dev|heldout|all> <rounds>
//!   bench-m3 <corpus_dir> <dev|heldout|all> <rounds>

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use equivariant_interior_packets::direct_consume::{
    fill_lf_direct_par, fill_lf_direct_seq, materialize_ll_direct, reference_lf_from_ll,
};
use equivariant_interior_packets::early_pipe::{
    run_early_packet_pipe, run_whole_block_pipe_control,
};
use equivariant_interior_packets::equiv_mtf::{
    equiv_mtf_packet_u8, equiv_mtf_u16, reconcile_packets, EquivPacket, SymPacket,
};
use equivariant_interior_packets::huff_pkt::{
    decode_payload_streaming, parse_block_header, BitReg, HeaderItem, GROUP,
};
use equivariant_interior_packets::sched::{vm_hwm_kib, Timer};
use equivariant_interior_packets::spec_run::{decode_same_table_run_spec_par, SpecRunStats};
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, Symbols};
use mibz2::mtf;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

struct LoadedCorpus {
    data: Vec<u8>,
    blocks: Vec<(u64, u32)>,
}

fn load_corpus(name: &str, path: &Path, split: &str) -> LoadedCorpus {
    let data = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let mut sc = Scanner::new(SliceSource(&data));
    let mut all_blocks = Vec::new();
    let mut syms = Vec::new();
    loop {
        match sc.next(syms).expect("valid corpus") {
            Event::Block {
                bit,
                level,
                symbols,
                ..
            } => {
                all_blocks.push((bit, level));
                syms = symbols.syms;
            }
            Event::Done => break,
        }
    }
    let blocks = if name == "wikidata" {
        match split {
            "dev" => all_blocks[..215.min(all_blocks.len())].to_vec(),
            "heldout" => all_blocks[215.min(all_blocks.len())..].to_vec(),
            _ => all_blocks,
        }
    } else {
        all_blocks
    };
    LoadedCorpus { data, blocks }
}

fn corpus_paths(dir: &Path) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("wikidata", dir.join("wikidata.bz2")),
        ("text", dir.join("gen/text.bz2")),
        ("runs", dir.join("gen/runs.bz2")),
        ("records", dir.join("gen/records.bz2")),
        ("random", dir.join("gen/random.bz2")),
        ("pattern", dir.join("gen/pattern.bz2")),
        ("onebyte", dir.join("gen/onebyte.bz2")),
    ]
}

fn cmd_verify(dir: &Path) {
    println!("corpus\tblocks\tsyms\trows\tscan_ok\tm1_ok\tm2_ok\tm3_runs\tm3_ok");
    let k_avx = Kernels::detect();
    let mut total_blocks = 0usize;
    let mut total_syms = 0usize;
    let mut total_rows = 0usize;

    for (name, path) in corpus_paths(dir) {
        if !path.exists() {
            eprintln!("WARN: skipping missing {}", path.display());
            continue;
        }
        let corpus = load_corpus(name, &path, "all");
        let mut scan_scratch = ScanScratch::default();
        let mut syms_buf = Vec::new();
        let mut ref_ll = Vec::new();
        let mut ref_counts = [0u32; 256];
        let mut c_syms = 0usize;
        let mut c_rows = 0usize;
        let mut m3_runs = 0usize;
        let mut m3_stats = SpecRunStats::default();

        for (bi, &(bit, level)) in corpus.blocks.iter().enumerate() {
            // Production reference
            let mut br = Bits::at(&corpus.data, bit);
            let b = match read_item_with_scratch(&mut br, level, syms_buf, &mut scan_scratch) {
                Ok(Item::Block(b)) => b,
                other => panic!("{name} block {bi}: unexpected read_item result: {:?}", other.err()),
            };
            let prod_end_bit = br.bit_pos();
            let n_ref = mtf::mtf(&b, &mut ref_ll, &mut ref_counts, k_avx)
                .unwrap_or_else(|e| panic!("{name} block {bi}: mtf err {e:?}"));
            let ref_lf = reference_lf_from_ll(&ref_ll, &ref_counts);
            let payload_syms = &b.syms[..b.syms.len() - 1];
            c_syms += payload_syms.len();
            c_rows += n_ref;

            // 1) Verify huff_pkt streaming SymPacket parity + M1 EquivPacket + DirectRelabel LF/ll
            let hdr = match parse_block_header(&corpus.data, bit, level)
                .unwrap_or_else(|e| panic!("{name} block {bi}: header err {e:?}"))
            {
                HeaderItem::Block(h) => h,
                HeaderItem::End { .. } => panic!("unexpected End"),
            };
            let mut streamed_pkts: Vec<SymPacket> = Vec::new();
            let our_end_bit = decode_payload_streaming(&hdr, &corpus.data, 16_384, |pkt| {
                streamed_pkts.push(pkt);
            })
            .unwrap_or_else(|e| panic!("{name} block {bi}: stream err {e:?}"));
            assert_eq!(our_end_bit, prod_end_bit, "{name} block {bi}: end_bit mismatch");

            // Reconstruct u16 symbols from streamed packets and verify 100% symbol parity
            let mut flat = Vec::with_capacity(payload_syms.len());
            for pkt in &streamed_pkts {
                let mut pi = 0usize;
                for (i, &byte) in pkt.bytes.iter().enumerate() {
                    if pi < pkt.pos256.len() && pkt.pos256[pi] as usize == i {
                        flat.push(256u16);
                        pi += 1;
                    } else {
                        flat.push(u16::from(byte));
                    }
                }
            }
            assert_eq!(flat, payload_syms, "{name} block {bi}: symbol stream mismatch");

            // M1 EquivPacket + DirectRelabel verification
            let mut eq_pkts = Vec::with_capacity(streamed_pkts.len());
            for pkt in &streamed_pkts {
                let mut eq = EquivPacket::default();
                equiv_mtf_packet_u8(pkt, hdr.max_len, &mut eq)
                    .unwrap_or_else(|e| panic!("{name} block {bi}: equiv_mtf err {e:?}"));
                eq_pkts.push(eq);
            }
            let plan = reconcile_packets(&hdr.seq_to_unseq, hdr.max_len, &eq_pkts)
                .unwrap_or_else(|e| panic!("{name} block {bi}: reconcile err {e:?}"));
            assert_eq!(plan.total_rows, n_ref, "{name} block {bi}: row count mismatch");
            assert_eq!(plan.counts, ref_counts, "{name} block {bi}: counts mismatch");

            let mut ll_out = Vec::new();
            materialize_ll_direct(&eq_pkts, &plan, &mut ll_out);
            assert_eq!(ll_out, ref_ll, "{name} block {bi}: ll mismatch");

            let mut lf_seq = Vec::new();
            fill_lf_direct_seq(&eq_pkts, &plan, &mut lf_seq);
            assert_eq!(lf_seq, ref_lf, "{name} block {bi}: lf_seq mismatch");

            let mut lf_par = Vec::new();
            fill_lf_direct_par(&eq_pkts, &plan, 2, &mut lf_par);
            assert_eq!(lf_par, ref_lf, "{name} block {bi}: lf_par mismatch");

            // 3) Verify M3 SpecInteriorRun on every coalesced run >= 500 symbols
            let mut r = BitReg::at(&corpus.data, hdr.payload_bit);
            let mut sym_off = 0usize;
            for &(g, n_grp) in &hdr.runs {
                let n_syms = (n_grp as usize) * GROUP;
                let t = &hdr.tables[g as usize];
                let run_start_bit = r.bit_pos();
                if n_syms >= 500 {
                    m3_runs += 1;
                    let (got_syms, eq1, eq2, end_bit, hit_eob) = decode_same_table_run_spec_par(
                        t,
                        &corpus.data,
                        run_start_bit,
                        n_syms,
                        hdr.max_len,
                        0.45,
                        t.kraft_avg_bits,
                        true,
                        &mut m3_stats,
                    )
                    .unwrap_or_else(|e| panic!("{name} block {bi}: m3 err {e:?}"));
                    let expected_end = (sym_off + got_syms.len()).min(payload_syms.len());
                    assert_eq!(
                        got_syms,
                        &payload_syms[sym_off..expected_end],
                        "{name} block {bi}: M3 symbol mismatch at run_start={run_start_bit}"
                    );
                    // Also check EquivPacket reconciliation for this run's two halves!
                    let mut run_pkts = Vec::new();
                    if let Some(e1) = eq1 {
                        run_pkts.push(e1);
                    }
                    if let Some(e2) = eq2 {
                        run_pkts.push(e2);
                    }
                    let mut whole_eq = EquivPacket::default();
                    equiv_mtf_u16(&got_syms, hdr.max_len, &mut whole_eq).unwrap();
                    let id_s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
                    let p_split = reconcile_packets(&id_s2u, hdr.max_len, &run_pkts).unwrap();
                    let p_whole =
                        reconcile_packets(&id_s2u, hdr.max_len, std::slice::from_ref(&whole_eq))
                            .unwrap();
                    assert_eq!(p_split.counts, p_whole.counts, "{name} block {bi}: M3 equiv counts");
                    let mut ll_a = Vec::new();
                    let mut ll_b = Vec::new();
                    materialize_ll_direct(&run_pkts, &p_split, &mut ll_a);
                    materialize_ll_direct(std::slice::from_ref(&whole_eq), &p_whole, &mut ll_b);
                    assert_eq!(ll_a, ll_b, "{name} block {bi}: M3 equiv ll");

                    sym_off += got_syms.len();
                    r = BitReg::at(&corpus.data, end_bit);
                    if hit_eob {
                        assert_eq!(end_bit, prod_end_bit, "{name} block {bi}: M3 EOB end_bit");
                        break;
                    }
                } else {
                    // Authoritative advance for short runs
                    let mut hit_eob = false;
                    for _ in 0..n_syms {
                        let s = t.decode_one(&mut r, &corpus.data).unwrap();
                        if s == t.eob {
                            hit_eob = true;
                            break;
                        }
                        assert_eq!(s, payload_syms[sym_off]);
                        sym_off += 1;
                    }
                    if hit_eob {
                        break;
                    }
                }
            }
            assert_eq!(sym_off, payload_syms.len(), "{name} block {bi}: M3 sym count");

            syms_buf = b.syms;
        }

        // 2) Verify M2 EarlyPacketPipe across the whole corpus
        let (m2_out, _m2_stats) =
            run_early_packet_pipe(&corpus.data, &corpus.blocks, 16_384, 8).unwrap();
        let (ctrl_out, _ctrl_stats) =
            run_whole_block_pipe_control(&corpus.data, &corpus.blocks, k_avx, 8).unwrap();
        assert_eq!(m2_out.len(), ctrl_out.len());
        for (i, (m2b, &cn)) in m2_out.iter().zip(ctrl_out.iter()).enumerate() {
            assert_eq!(m2b.plan.total_rows, cn, "{name} M2 block {i} rows");
        }

        println!(
            "{name}\t{}\t{c_syms}\t{c_rows}\tPASS\tPASS\tPASS\t{m3_runs}\tPASS",
            corpus.blocks.len()
        );
        total_blocks += corpus.blocks.len();
        total_syms += c_syms;
        total_rows += c_rows;
    }

    // 4) Malformed bitstream ErrorKind parity checks against unmodified mibz2::block::read_item
    let wiki_path = dir.join("wikidata.bz2");
    if wiki_path.exists() {
        let wiki = fs::read(&wiki_path).unwrap();
        let mut checked_malformed = 0usize;
        for &trunc_len in &[1usize, 6, 12, 32, 128, 1024, 4096] {
            let slice = &wiki[..trunc_len.min(wiki.len())];
            // Skip stream header BZh9 (32 bits)
            if slice.len() > 4 {
                let mut br = Bits::at(slice, 32);
                let prod = read_item_with_scratch(&mut br, 9, Vec::new(), &mut ScanScratch::default());
                let prod_overran = br.overran();
                let ours = match parse_block_header(slice, 32, 9) {
                    Ok(HeaderItem::Block(h)) => decode_payload_streaming(&h, slice, 4096, |_| ()).err(),
                    Ok(HeaderItem::End { .. }) => None,
                    Err(e) => Some(e),
                };
                if prod_overran {
                    assert_eq!(ours, Some(mibz2::ErrorKind::Truncated), "trunc_len={trunc_len}");
                    checked_malformed += 1;
                } else if let Err((pe, _)) = prod {
                    assert_eq!(ours, Some(pe), "trunc_len={trunc_len}");
                    checked_malformed += 1;
                }
            }
        }
        println!("malformed_trunc_parity\tchecked={checked_malformed}\tPASS");
    }

    println!(
        "VERIFY_ALL_PASS\tblocks={total_blocks}\tsyms={total_syms}\trows={total_rows}"
    );
}

fn cmd_census(dir: &Path, split: &str) {
    println!(
        "corpus\tsplit\tblocks\truns_admitted\ttotal_syms\ttotal_rows\tcoal_runs\tge250_pct\tge500_pct\tge1000_pct\tge2000_pct\tge4000_pct\tpkt16k_mean_max_touched\tpkt16k_p90_max_touched\tpkt16k_allruns_cnt"
    );

    for (name, path) in corpus_paths(dir) {
        if !path.exists() {
            continue;
        }
        let corpus = load_corpus(name, &path, split);
        let mut scan_scratch = ScanScratch::default();
        let mut syms_buf = Vec::new();
        let mut total_syms = 0usize;
        let mut total_rows = 0usize;
        let mut runs_admitted = 0usize;
        let mut coal_runs = 0usize;
        let mut sym_ge = [0usize; 5]; // 250, 500, 1000, 2000, 4000
        let thresholds = [250usize, 500, 1000, 2000, 4000];
        let mut max_touched_list: Vec<usize> = Vec::new();
        let mut allruns_cnt = 0usize;
        let mut r_scratch = Runs::default();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let k_avx = Kernels::detect();

        for &(bit, level) in &corpus.blocks {
            let hdr = match parse_block_header(&corpus.data, bit, level).unwrap() {
                HeaderItem::Block(h) => h,
                _ => continue,
            };
            let mut br = Bits::at(&corpus.data, bit);
            let b = match read_item_with_scratch(&mut br, level, syms_buf, &mut scan_scratch).unwrap() {
                Item::Block(b) => b,
                _ => unreachable!(),
            };
            let payload = &b.syms[..b.syms.len() - 1];
            total_syms += payload.len();
            let tr = runs::takes_runs(&b);
            if tr {
                runs_admitted += 1;
                total_rows += runs::front(&b, &mut r_scratch, k_avx).unwrap();
            } else {
                total_rows += mtf::mtf(&b, &mut ll, &mut counts, k_avx).unwrap();
            }

            // Count actual symbols per coalesced selector run (capped by block's actual payload length!)
            let mut rem = payload.len();
            for &(_g, n_grp) in &hdr.runs {
                if rem == 0 {
                    break;
                }
                let actual = ((n_grp as usize) * GROUP).min(rem);
                coal_runs += 1;
                for (ti, &th) in thresholds.iter().enumerate() {
                    if actual >= th {
                        sym_ge[ti] += actual;
                    }
                }
                rem -= actual;
            }

            // Measure max_touched for 16K packets
            let mut eq = EquivPacket::default();
            for ch in payload.chunks(16_384) {
                equiv_mtf_u16(ch, b.max_len, &mut eq).unwrap();
                max_touched_list.push(eq.max_touched);
                if eq.all_runs {
                    allruns_cnt += 1;
                }
            }

            syms_buf = b.syms;
        }

        max_touched_list.sort_unstable();
        let mean_mt = if max_touched_list.is_empty() {
            0.0
        } else {
            max_touched_list.iter().sum::<usize>() as f64 / max_touched_list.len() as f64
        };
        let p90_mt = if max_touched_list.is_empty() {
            0
        } else {
            max_touched_list[(max_touched_list.len() * 9 / 10).min(max_touched_list.len() - 1)]
        };
        let pct = |x: usize| {
            if total_syms == 0 {
                0.0
            } else {
                100.0 * (x as f64) / (total_syms as f64)
            }
        };

        println!(
            "{name}\t{split}\t{}\t{runs_admitted}\t{total_syms}\t{total_rows}\t{coal_runs}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{p90_mt}\t{allruns_cnt}",
            corpus.blocks.len(),
            pct(sym_ge[0]),
            pct(sym_ge[1]),
            pct(sym_ge[2]),
            pct(sym_ge[3]),
            pct(sym_ge[4]),
            mean_mt,
        );
    }
}

/// Stage 1: M1 Equivariant MTF+RLE2 + DirectRelabel LF benchmark vs unmodified mibz2 controls.
fn cmd_bench_m1(dir: &Path, split: &str, rounds: usize) {
    println!(
        "corpus\tsplit\tround\tarm\twall_ms\tproc_cpu_ms\tmtf_ms\treconcile_ms\tlf_ms\trows\tvmhwm_kib"
    );
    let k_avx = Kernels::detect();
    let k_sca = Kernels::scalar();
    let arms = [
        "C_prod_avx2",
        "C_prod_scalar",
        "M1_1t_p16k",
        "M1_1t_p8k",
        "M1_2t_p16k",
    ];

    for (name, path) in corpus_paths(dir) {
        if !path.exists() {
            continue;
        }
        let corpus = load_corpus(name, &path, split);
        // Pre-scan blocks once into Symbols AND compact SymPackets (M1 measures MTF+reconcile+LF;
        // M2 measures end-to-end Scan+MTF!)
        let mut scan_scratch = ScanScratch::default();
        let mut blocks_syms: Vec<Symbols> = Vec::with_capacity(corpus.blocks.len());
        let mut blocks_pkts16: Vec<Vec<SymPacket>> = Vec::with_capacity(corpus.blocks.len());
        let mut blocks_pkts8: Vec<Vec<SymPacket>> = Vec::with_capacity(corpus.blocks.len());
        for &(bit, level) in &corpus.blocks {
            let mut br = Bits::at(&corpus.data, bit);
            let b = match read_item_with_scratch(&mut br, level, Vec::new(), &mut scan_scratch).unwrap() {
                Item::Block(b) => b,
                _ => unreachable!(),
            };
            let payload = &b.syms[..b.syms.len() - 1];
            let p16: Vec<SymPacket> = payload.chunks(16_384).map(SymPacket::from_u16_slice).collect();
            let p8: Vec<SymPacket> = payload.chunks(8_192).map(SymPacket::from_u16_slice).collect();
            blocks_pkts16.push(p16);
            blocks_pkts8.push(p8);
            blocks_syms.push(b);
        }

        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut lf_buf: Vec<u32> = Vec::new();
        let mut tt = mibz2::bwt::TVector::new();
        let mut r_scratch = Runs::default();

        // Warmup
        for b in &blocks_syms {
            let _ = mtf::mtf(b, &mut ll, &mut counts, k_avx).unwrap();
        }

        for r in 0..rounds {
            for off in 0..arms.len() {
                let arm = arms[(r + off) % arms.len()];
                let t_all = Timer::start();
                let mut mtf_ns = 0u64;
                let mut rec_ns = 0u64;
                let mut lf_ns = 0u64;
                let mut total_rows = 0usize;
                let mut checksum: u64 = 0;

                match arm {
                    "C_prod_avx2" | "C_prod_scalar" => {
                        let k = if arm == "C_prod_avx2" { k_avx } else { k_sca };
                        for b in &blocks_syms {
                            let t0 = Instant::now();
                            let n = if runs::takes_runs(b) {
                                let n = runs::front(b, &mut r_scratch, k).unwrap();
                                mtf_ns += t0.elapsed().as_nanos() as u64;
                                let t1 = Instant::now();
                                let ok = runs::fill(&r_scratch, n, &mut tt, k);
                                assert!(ok);
                                lf_ns += t1.elapsed().as_nanos() as u64;
                                checksum ^= tt.len() as u64;
                                n
                            } else {
                                let n = mtf::mtf(b, &mut ll, &mut counts, k).unwrap();
                                mtf_ns += t0.elapsed().as_nanos() as u64;
                                let t1 = Instant::now();
                                let lf = reference_lf_from_ll(&ll, &counts);
                                lf_buf = lf;
                                lf_ns += t1.elapsed().as_nanos() as u64;
                                checksum ^= lf_buf.first().copied().unwrap_or(0) as u64
                                    ^ (lf_buf.last().copied().unwrap_or(0) as u64);
                                n
                            };
                            total_rows += n;
                        }
                    }
                    "M1_1t_p16k" | "M1_1t_p8k" => {
                        let pkt_lists = if arm == "M1_1t_p16k" {
                            &blocks_pkts16
                        } else {
                            &blocks_pkts8
                        };
                        let mut eq_pkts: Vec<EquivPacket> = Vec::new();
                        for (b, pkts) in blocks_syms.iter().zip(pkt_lists.iter()) {
                            let t0 = Instant::now();
                            eq_pkts.resize_with(pkts.len(), EquivPacket::default);
                            for (sp, eq) in pkts.iter().zip(eq_pkts.iter_mut()) {
                                equiv_mtf_packet_u8(sp, b.max_len, eq).unwrap();
                            }
                            mtf_ns += t0.elapsed().as_nanos() as u64;

                            let t1 = Instant::now();
                            let plan = reconcile_packets(&b.seq_to_unseq, b.max_len, &eq_pkts[..pkts.len()]).unwrap();
                            rec_ns += t1.elapsed().as_nanos() as u64;

                            let t2 = Instant::now();
                            fill_lf_direct_seq(&eq_pkts[..pkts.len()], &plan, &mut lf_buf);
                            lf_ns += t2.elapsed().as_nanos() as u64;

                            total_rows += plan.total_rows;
                            checksum ^= lf_buf.first().copied().unwrap_or(0) as u64
                                ^ (lf_buf.last().copied().unwrap_or(0) as u64);
                        }
                    }
                    "M1_2t_p16k" => {
                        for (b, pkts) in blocks_syms.iter().zip(blocks_pkts16.iter()) {
                            let t0 = Instant::now();
                            let np = pkts.len();
                            let eq_pkts: Vec<EquivPacket> = if np >= 2 {
                                let mid = np / 2;
                                let (left, right) = pkts.split_at(mid);
                                let max_len = b.max_len;
                                let (mut v1, v2) = std::thread::scope(|s| {
                                    let h = s.spawn(|| {
                                        let mut out = Vec::with_capacity(right.len());
                                        for sp in right {
                                            let mut eq = EquivPacket::default();
                                            equiv_mtf_packet_u8(sp, max_len, &mut eq).unwrap();
                                            out.push(eq);
                                        }
                                        out
                                    });
                                    let mut out = Vec::with_capacity(left.len());
                                    for sp in left {
                                        let mut eq = EquivPacket::default();
                                        equiv_mtf_packet_u8(sp, max_len, &mut eq).unwrap();
                                        out.push(eq);
                                    }
                                    (out, h.join().unwrap())
                                });
                                v1.extend(v2);
                                v1
                            } else {
                                let mut out = Vec::with_capacity(np);
                                for sp in pkts {
                                    let mut eq = EquivPacket::default();
                                    equiv_mtf_packet_u8(sp, b.max_len, &mut eq).unwrap();
                                    out.push(eq);
                                }
                                out
                            };
                            mtf_ns += t0.elapsed().as_nanos() as u64;

                            let t1 = Instant::now();
                            let plan = reconcile_packets(&b.seq_to_unseq, b.max_len, &eq_pkts).unwrap();
                            rec_ns += t1.elapsed().as_nanos() as u64;

                            let t2 = Instant::now();
                            fill_lf_direct_par(&eq_pkts, &plan, 2, &mut lf_buf);
                            lf_ns += t2.elapsed().as_nanos() as u64;

                            total_rows += plan.total_rows;
                            checksum ^= lf_buf.first().copied().unwrap_or(0) as u64
                                ^ (lf_buf.last().copied().unwrap_or(0) as u64);
                        }
                    }
                    _ => unreachable!(),
                }

                let el = t_all.stop();
                std::hint::black_box(checksum);
                println!(
                    "{name}\t{split}\t{r}\t{arm}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{total_rows}\t{}",
                    el.wall_ns as f64 / 1e6,
                    el.proc_run_ns as f64 / 1e6,
                    mtf_ns as f64 / 1e6,
                    rec_ns as f64 / 1e6,
                    lf_ns as f64 / 1e6,
                    vm_hwm_kib(),
                );
            }
        }
    }
}

/// Stage 2: M2 Progressive Intra-Block Early-Packet Pipe vs Whole-Block 2T Pipeline & Serial Control.
fn cmd_bench_m2(dir: &Path, split: &str, rounds: usize) {
    println!(
        "corpus\tsplit\tmode\tround\tarm\twall_ms\tscan_cpu_ms\twork_cpu_ms\ttot_cpu_ms\tpost_eob_ms\treconcile_ms\thandover_kb\tpeak_inflight_kb"
    );
    let k_avx = Kernels::detect();
    let k_sca = Kernels::scalar();
    let arms = [
        "C_serial_avx2",
        "C_whole2t_avx2",
        "C_whole2t_scalar",
        "M2_early_p8k",
        "M2_early_p16k",
    ];

    for (name, path) in corpus_paths(dir) {
        if !path.exists() {
            continue;
        }
        let corpus = load_corpus(name, &path, split);
        if corpus.blocks.is_empty() {
            continue;
        }

        // Test both (a) full split streaming AND (b) single-block latency (first large block)
        // for wikidata & text!
        let mut modes: Vec<(&str, Vec<(u64, u32)>)> = vec![("stream", corpus.blocks.clone())];
        if name == "wikidata" || name == "text" {
            // Find the largest single block in this split for single-block latency test
            let mut best = corpus.blocks[0];
            let mut best_syms = 0usize;
            let mut sc = ScanScratch::default();
            for &(bit, level) in &corpus.blocks {
                let mut br = Bits::at(&corpus.data, bit);
                if let Ok(Item::Block(b)) = read_item_with_scratch(&mut br, level, Vec::new(), &mut sc) {
                    if b.syms.len() > best_syms {
                        best_syms = b.syms.len();
                        best = (bit, level);
                    }
                }
            }
            // Repeat 8 sequential single-block decodes (isolated per-block latency without
            // cross-block overlap) so timing resolution is clean (~20-50 ms).
            modes.push(("single_x8", vec![best]));
        }

        for (mode, blks) in &modes {
            let reps_per_round = if *mode == "single_x8" { 8 } else { 1 };
            for r in 0..rounds {
                for off in 0..arms.len() {
                    let arm = arms[(r + off) % arms.len()];
                    let mut wall_ns = 0u64;
                    let mut scan_cpu = 0u64;
                    let mut work_cpu = 0u64;
                    let mut post_eob = 0u64;
                    let mut rec_ns = 0u64;
                    let mut ho_bytes = 0usize;
                    let mut peak_bytes = 0usize;

                    for _ in 0..reps_per_round {
                        match arm {
                            "C_serial_avx2" => {
                                let t0 = Timer::start();
                                let mut sc = ScanScratch::default();
                                let mut r_scr = Runs::default();
                                let mut ll = Vec::new();
                                let mut counts = [0u32; 256];
                                let mut sbuf = Vec::new();
                                let mut local_post = 0u64;
                                for &(bit, level) in blks {
                                    let mut br = Bits::at(&corpus.data, bit);
                                    let b = match read_item_with_scratch(&mut br, level, sbuf, &mut sc).unwrap() {
                                        Item::Block(b) => b,
                                        _ => unreachable!(),
                                    };
                                    ho_bytes += b.syms.len() * 2;
                                    peak_bytes = peak_bytes.max(b.syms.capacity() * 2);
                                    let te = Instant::now();
                                    if runs::takes_runs(&b) {
                                        let _ = runs::front(&b, &mut r_scr, k_avx).unwrap();
                                    } else {
                                        let _ = mtf::mtf(&b, &mut ll, &mut counts, k_avx).unwrap();
                                    }
                                    local_post += te.elapsed().as_nanos() as u64;
                                    sbuf = b.syms;
                                }
                                let el = t0.stop();
                                wall_ns += el.wall_ns;
                                scan_cpu += el.thread_run_ns;
                                post_eob += local_post;
                            }
                            "C_whole2t_avx2" => {
                                let (_, st) =
                                    run_whole_block_pipe_control(&corpus.data, blks, k_avx, 8)
                                        .unwrap();
                                wall_ns += st.wall_ns;
                                scan_cpu += st.scanner_cpu_ns;
                                work_cpu += st.worker_cpu_ns;
                                post_eob += st.post_eob_wait_ns;
                                ho_bytes += st.handover_bytes;
                                peak_bytes = peak_bytes.max(st.peak_inflight_bytes);
                            }
                            "C_whole2t_scalar" => {
                                let (_, st) =
                                    run_whole_block_pipe_control(&corpus.data, blks, k_sca, 8)
                                        .unwrap();
                                wall_ns += st.wall_ns;
                                scan_cpu += st.scanner_cpu_ns;
                                work_cpu += st.worker_cpu_ns;
                                post_eob += st.post_eob_wait_ns;
                                ho_bytes += st.handover_bytes;
                                peak_bytes = peak_bytes.max(st.peak_inflight_bytes);
                            }
                            "M2_early_p8k" => {
                                let (_, st) =
                                    run_early_packet_pipe(&corpus.data, blks, 8_192, 8).unwrap();
                                wall_ns += st.wall_ns;
                                scan_cpu += st.scanner_cpu_ns;
                                work_cpu += st.worker_cpu_ns;
                                post_eob += st.post_eob_wait_ns;
                                rec_ns += st.reconcile_ns;
                                ho_bytes += st.handover_bytes;
                                peak_bytes = peak_bytes.max(st.peak_inflight_bytes);
                            }
                            "M2_early_p16k" => {
                                let (_, st) =
                                    run_early_packet_pipe(&corpus.data, blks, 16_384, 8).unwrap();
                                wall_ns += st.wall_ns;
                                scan_cpu += st.scanner_cpu_ns;
                                work_cpu += st.worker_cpu_ns;
                                post_eob += st.post_eob_wait_ns;
                                rec_ns += st.reconcile_ns;
                                ho_bytes += st.handover_bytes;
                                peak_bytes = peak_bytes.max(st.peak_inflight_bytes);
                            }
                            _ => unreachable!(),
                        }
                    }

                    println!(
                        "{name}\t{split}\t{mode}\t{r}\t{arm}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{:.1}",
                        wall_ns as f64 / 1e6,
                        scan_cpu as f64 / 1e6,
                        work_cpu as f64 / 1e6,
                        (scan_cpu + work_cpu) as f64 / 1e6,
                        post_eob as f64 / 1e6,
                        rec_ns as f64 / 1e6,
                        ho_bytes as f64 / 1024.0,
                        peak_bytes as f64 / 1024.0,
                    );
                }
            }
        }
    }
}

/// Stage 3: M3 Multi-Core Bounded Speculative Same-Table Selector-Run Interiors benchmark.
fn cmd_bench_m3(dir: &Path, split: &str, rounds: usize) {
    println!(
        "corpus\tsplit\tthresh\tround\tarm\twall_ms\tproc_cpu_ms\telig_runs\tsynced_runs\tadopted_syms\twasted_syms\tmean_sync_bits\tmean_sync_syms"
    );

    for (name, path) in corpus_paths(dir) {
        if !path.exists() {
            continue;
        }
        let corpus = load_corpus(name, &path, split);

        // Pre-locate exact `(block_idx, run_start_bit, group, n_syms)` for all eligible runs
        // >= 500 symbols by parsing headers and walking authoritative runs once (for the
        // run-level isolation bench; corpus-wide Amdahl impact uses Stage 0's exact eligible share!).
        struct EligRun {
            hdr_idx: usize,
            g: usize,
            b_start: u64,
            n_syms: usize,
        }
        let mut hdrs = Vec::with_capacity(corpus.blocks.len());
        let mut elig_runs: Vec<EligRun> = Vec::new();
        for &(bit, level) in &corpus.blocks {
            let hdr = match parse_block_header(&corpus.data, bit, level).unwrap() {
                HeaderItem::Block(h) => h,
                _ => continue,
            };
            let hdr_idx = hdrs.len();
            let mut r = BitReg::at(&corpus.data, hdr.payload_bit);
            for &(g, n_grp) in &hdr.runs {
                let n_syms = (n_grp as usize) * GROUP;
                let t = &hdr.tables[g as usize];
                let b_start = r.bit_pos();
                if n_syms >= 500 {
                    elig_runs.push(EligRun {
                        hdr_idx,
                        g: g as usize,
                        b_start,
                        n_syms,
                    });
                }
                let mut hit_eob = false;
                for _ in 0..n_syms {
                    let s = t.decode_one(&mut r, &corpus.data).unwrap();
                    if s == t.eob {
                        hit_eob = true;
                        break;
                    }
                }
                if hit_eob {
                    break;
                }
            }
            hdrs.push(hdr);
        }

        if elig_runs.is_empty() {
            println!("{name}\t{split}\t500\t0\tNO_ELIGIBLE_RUNS\t0\t0\t0\t0\t0\t0\t0\t0");
            continue;
        }

        for &thresh in &[500usize, 1000, 2000] {
            let active: Vec<&EligRun> = elig_runs.iter().filter(|e| e.n_syms >= thresh).collect();
            if active.is_empty() {
                continue;
            }
            let arms = ["C_auth_1t", "M3_spec_2t_huff", "M3_spec_2t_huff_mtf"];
            for r in 0..rounds {
                for off in 0..arms.len() {
                    let arm = arms[(r + off) % arms.len()];
                    let t_all = Timer::start();
                    let mut st = SpecRunStats::default();
                    let mut checksum = 0u64;

                    match arm {
                        "C_auth_1t" => {
                            let mut syms = Vec::new();
                            for er in &active {
                                let hdr = &hdrs[er.hdr_idx];
                                let t = &hdr.tables[er.g];
                                let mut br = BitReg::at(&corpus.data, er.b_start);
                                syms.clear();
                                for _ in 0..er.n_syms {
                                    let s = t.decode_one(&mut br, &corpus.data).unwrap();
                                    if s == t.eob {
                                        break;
                                    }
                                    syms.push(s);
                                }
                                st.eligible_runs += 1;
                                st.eligible_syms += syms.len();
                                checksum ^= syms.len() as u64 ^ br.bit_pos();
                            }
                        }
                        "M3_spec_2t_huff" | "M3_spec_2t_huff_mtf" => {
                            let do_mtf = arm == "M3_spec_2t_huff_mtf";
                            for er in &active {
                                let hdr = &hdrs[er.hdr_idx];
                                let t = &hdr.tables[er.g];
                                let (syms, _e1, _e2, eb, _) = decode_same_table_run_spec_par(
                                    t,
                                    &corpus.data,
                                    er.b_start,
                                    er.n_syms,
                                    hdr.max_len,
                                    0.45,
                                    t.kraft_avg_bits,
                                    do_mtf,
                                    &mut st,
                                )
                                .unwrap();
                                checksum ^= syms.len() as u64 ^ eb;
                            }
                        }
                        _ => unreachable!(),
                    }

                    let el = t_all.stop();
                    std::hint::black_box(checksum);
                    let mean_sb = if st.synced_runs > 0 {
                        st.total_sync_bits as f64 / st.synced_runs as f64
                    } else {
                        0.0
                    };
                    let mean_ss = if st.synced_runs > 0 {
                        st.total_sync_syms as f64 / st.synced_runs as f64
                    } else {
                        0.0
                    };
                    println!(
                        "{name}\t{split}\t{thresh}\t{r}\t{arm}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}",
                        el.wall_ns as f64 / 1e6,
                        el.proc_run_ns as f64 / 1e6,
                        st.eligible_runs,
                        st.synced_runs,
                        st.adopted_syms,
                        st.wasted_syms,
                        mean_sb,
                        mean_ss,
                    );
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} <verify|census|bench-m1|bench-m2|bench-m3> <corpus_dir> [split] [rounds]", args[0]);
        std::process::exit(2);
    }
    let dir = PathBuf::from(&args[2]);
    match args[1].as_str() {
        "verify" => cmd_verify(&dir),
        "census" => {
            let split = args.get(3).map(String::as_str).unwrap_or("dev");
            cmd_census(&dir, split);
        }
        "bench-m1" => {
            let split = args.get(3).map(String::as_str).unwrap_or("dev");
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
            cmd_bench_m1(&dir, split, rounds);
        }
        "bench-m2" => {
            let split = args.get(3).map(String::as_str).unwrap_or("dev");
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
            cmd_bench_m2(&dir, split, rounds);
        }
        "bench-m3" => {
            let split = args.get(3).map(String::as_str).unwrap_or("dev");
            let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
            cmd_bench_m3(&dir, split, rounds);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
