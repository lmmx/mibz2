#![forbid(unsafe_code)]

use crate::bits::Bits;
use crate::block::{self, CompactItem, ScanScratch, SymBuf};
use crate::bwt::{InverseBwt, OpenCells};
use crate::joined::{self, Front, Job, Place};
use crate::pooled::{find_blocks, last_probe};
use crate::runs::ranks::{self, Ranks};
use crate::stream::{CompactEvent, Scanner, SliceSource};
use crate::{decode_owned, Kernels, Scratch};
use std::time::Instant;

#[test]
#[ignore]
fn measure_critpath_all_corpora() {
    let dir = std::env::var("CORPUS_DIR").expect("set CORPUS_DIR");
    let out_tsv = std::env::var("WIKIDATA_BLOCKS_TSV").ok();
    let k = Kernels::detect();

    // 1. Struct sizes and init latency
    eprintln!("=== STRUCT SIZES & INIT LATENCY ===");
    eprintln!("size_of::<Front>            = {} B", std::mem::size_of::<Front>());
    eprintln!("size_of::<ScanScratch>      = {} B", std::mem::size_of::<ScanScratch>());
    eprintln!("size_of::<Scratch<OpenCells>> = {} B", std::mem::size_of::<Scratch<OpenCells>>());
    eprintln!("size_of::<Ranks>            = {} B", std::mem::size_of::<Ranks>());
    #[cfg(all(feature = "settled-ranks", target_arch = "x86_64"))]
    eprintln!("ranks::ROOM                 = {} B ({:.2} KiB)", ranks::ROOM, ranks::ROOM as f64 / 1024.0);

    let t0 = Instant::now();
    for _ in 0..100 {
        let f = Front::new(k);
        std::hint::black_box(&f);
    }
    eprintln!("Front::new(k) avg           = {:.1} us", t0.elapsed().as_secs_f64() * 1e6 / 100.0);

    let t0 = Instant::now();
    for _ in 0..100 {
        let s = ScanScratch::default();
        std::hint::black_box(&s);
    }
    eprintln!("ScanScratch::default() avg  = {:.1} us", t0.elapsed().as_secs_f64() * 1e6 / 100.0);

    let corpora = [
        "wikidata",
        "distinct-400",
        "text",
        "records",
        "random",
        "pattern",
        "runs",
        "onebyte",
    ];

    eprintln!(
        "\n{:13} {:>6} {:>6} {:>6} {:>7} {:>6} {:>6} {:>6} {:>6} | {:>7} {:>7} {:>7} {:>7} | {:>7} {:>7} {:>7} | {:>6}",
        "corpus", "blks", "cands", "fp", "mag_ms", "lt4k", "4k_64k", "ge64k", "all256",
        "S_huff", "S_dec", "S_tot", "J_hit",
        "J_frnt", "J_back", "J_tot", "J/S"
    );

    for name in corpora {
        let path = format!("{dir}/{name}.bz2");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("skipping missing {path}");
            continue;
        };

        // Magic scan timing (median of 5)
        let mut mag_times = Vec::new();
        let mut cands = Vec::new();
        for _ in 0..5 {
            cands.clear();
            let t = Instant::now();
            find_blocks(&data, 0, last_probe(data.len()), &mut cands);
            mag_times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        mag_times.sort_by(|a, b| a.total_cmp(b));
        let mag_ms = mag_times[2];

        // True block boundaries via shipped Scanner
        struct BlkMeta {
            index: u64,
            stream: u64,
            bit: u64,
            end: u64,
            level: u32,
            syms_len: usize,
            all256: bool,
        }
        let mut metas = Vec::new();
        {
            let mut sc = Scanner::new(SliceSource(&data));
            let mut syms = SymBuf::default();
            loop {
                match sc.next_compact(syms).unwrap() {
                    CompactEvent::Done => break,
                    CompactEvent::Block {
                        index,
                        bit,
                        end,
                        stream,
                        level,
                        symbols,
                    } => {
                        let all256 = joined::all_bytes(&data, bit);
                        metas.push(BlkMeta {
                            index,
                            stream,
                            bit,
                            end,
                            level,
                            syms_len: symbols.syms.bytes.len(),
                            all256,
                        });
                        syms = symbols.syms;
                    }
                }
            }
        }
        let true_set: std::collections::HashSet<u64> = metas.iter().map(|m| m.bit).collect();
        let fp = cands.iter().filter(|b| !true_set.contains(b)).count();
        let mut lt4k = 0usize;
        let mut mid = 0usize;
        let mut ge64k = 0usize;
        let mut all256_cnt = 0usize;
        for m in &metas {
            let bits = m.end - m.bit;
            if bits < 4096 {
                lt4k += 1;
            } else if bits < joined::FULL {
                mid += 1;
            } else {
                ge64k += 1;
            }
            if m.all256 {
                all256_cnt += 1;
            }
        }

        // Measure Shipped path (S): read_item_compact_with_scratch + decode_owned
        let mut scan_sc = ScanScratch::default();
        let mut dec_sc = Scratch::<OpenCells>::default();
        let mut syms = SymBuf::default();
        let mut out_pool: Vec<u8> = Vec::new();
        let mut s_huff_us = vec![0.0f64; metas.len()];
        let mut s_dec_us = vec![0.0f64; metas.len()];
        let mut dec_lens = vec![0usize; metas.len()];

        // Warmup 1 pass if small, else measure directly on pass 2 (2 passes, take 2nd)
        let passes = if data.len() > 20_000_000 { 1 } else { 2 };
        let mut s_huff_ms = 0.0;
        let mut s_dec_ms = 0.0;
        for pass in 0..passes {
            s_huff_ms = 0.0;
            s_dec_ms = 0.0;
            for (i, m) in metas.iter().enumerate() {
                let t1 = Instant::now();
                let mut br = Bits::at(&data, m.bit);
                let item = block::read_item_compact_with_scratch(&mut br, m.level, std::mem::take(&mut syms), &mut scan_sc);
                let Ok((CompactItem::Block(mut b), _)) = item else {
                    panic!("expected block");
                };
                let d1 = t1.elapsed().as_secs_f64() * 1e6;

                let t2 = Instant::now();
                let bytes = decode_owned(&mut b, k, &mut dec_sc, |n, s| {
                    syms = s;
                    let mut v = std::mem::take(&mut out_pool);
                    if v.capacity() < n + 16 {
                        v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                    }
                    v
                })
                .unwrap();
                let d2 = t2.elapsed().as_secs_f64() * 1e6;
                if pass == passes - 1 {
                    s_huff_us[i] = d1;
                    s_dec_us[i] = d2;
                    dec_lens[i] = bytes.len();
                }
                s_huff_ms += d1 / 1000.0;
                s_dec_ms += d2 / 1000.0;
                out_pool = bytes;
            }
        }

        // Measure Joined path (J): joined::Front::read (with queues) + invert_ranks or fallback
        let mut front = Front::new(k).expect("AVX2/BMI2 host");
        let mut ranks = Ranks::default();
        let mut queues = vec![0u8; ranks::ROOM];
        ranks.strips.reserve(900_000 / 16 * 3);
        let mut j_dec_sc = Scratch::<OpenCells>::default();
        let mut j_syms = SymBuf::default();
        let mut j_out: Vec<u8> = Vec::new();
        let mut j_frnt_us = vec![0.0f64; metas.len()];
        let mut j_back_us = vec![0.0f64; metas.len()];
        let mut j_routes = vec![""; metas.len()];
        let mut j_hit = 0usize;
        let mut j_frnt_ms = 0.0;
        let mut j_back_ms = 0.0;

        for pass in 0..passes {
            j_hit = 0;
            j_frnt_ms = 0.0;
            j_back_ms = 0.0;
            for (i, m) in metas.iter().enumerate() {
                let until = m.end;
                let t1 = Instant::now();
                let mut route = "ship";
                let mut done_bytes: Option<Vec<u8>> = None;
                let mut fallback_b: Option<block::CompactSymbols> = None;
                let mut t_mid = t1;

                if until - m.bit >= 4096 && !m.all256 {
                    let job = Job {
                        data: &data,
                        bit: m.bit,
                        until,
                        level: m.level,
                    };
                    let place = Place {
                        queues: &mut queues,
                        ranks: &mut ranks,
                    };
                    match front.read(job, std::mem::take(&mut j_syms), place) {
                        Ok((b, _end)) => {
                            t_mid = Instant::now();
                            if b.max_len >= 65_536
                                && crate::runs::takes_runs_compact(&b)
                                && front.front(&b, &mut ranks, &mut queues, k).is_some_and(|n| n >= 65_536)
                            {
                                let mut take = |n: usize| {
                                    let mut v = std::mem::take(&mut j_out);
                                    if v.capacity() < n + 16 {
                                        v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                                    }
                                    v
                                };
                                if let Some((out, computed)) = j_dec_sc.inverse.invert_ranks(
                                    &ranks,
                                    &mut queues,
                                    &mut j_dec_sc.rle_runs,
                                    k,
                                    true,
                                    &mut take,
                                ) {
                                    assert_eq!(computed, Some(b.crc));
                                    j_syms = b.syms;
                                    done_bytes = Some(out);
                                    route = "joined-dense";
                                    j_hit += 1;
                                } else {
                                    fallback_b = Some(b);
                                    route = "lane-retry";
                                }
                            } else {
                                fallback_b = Some(b);
                                route = "lane-only";
                            }
                        }
                        Err(s) => {
                            j_syms = s;
                        }
                    }
                }
                let d1: f64;
                let d2: f64;
                if let Some(bytes) = done_bytes {
                    d1 = (t_mid - t1).as_secs_f64() * 1e6;
                    d2 = t_mid.elapsed().as_secs_f64() * 1e6;
                    j_out = bytes;
                } else {
                    let mut b = if let Some(b) = fallback_b {
                        d1 = (t_mid - t1).as_secs_f64() * 1e6;
                        b
                    } else {
                        let mut br = Bits::at(&data, m.bit);
                        let Ok((CompactItem::Block(b), _)) = block::read_item_compact_with_scratch(
                            &mut br,
                            m.level,
                            std::mem::take(&mut j_syms),
                            &mut scan_sc,
                        ) else {
                            panic!("expected block");
                        };
                        d1 = t1.elapsed().as_secs_f64() * 1e6;
                        t_mid = Instant::now();
                        b
                    };
                    let bytes = decode_owned(&mut b, k, &mut j_dec_sc, |n, s| {
                        j_syms = s;
                        let mut v = std::mem::take(&mut j_out);
                        if v.capacity() < n + 16 {
                            v.reserve((n + n / 16 + 64).saturating_sub(v.len()));
                        }
                        v
                    })
                    .unwrap();
                    d2 = t_mid.elapsed().as_secs_f64() * 1e6;
                    j_out = bytes;
                }
                if pass == passes - 1 {
                    j_frnt_us[i] = d1;
                    j_back_us[i] = d2;
                    j_routes[i] = route;
                }
                j_frnt_ms += d1 / 1000.0;
                j_back_ms += d2 / 1000.0;
            }
        }

        let s_tot = s_huff_ms + s_dec_ms;
        let j_tot = j_frnt_ms + j_back_ms;
        eprintln!(
            "{:13} {:>6} {:>6} {:>6} {:>7.2} {:>6} {:>6} {:>6} {:>6} | {:>7.2} {:>7.2} {:>7.2} {:>7} | {:>7.2} {:>7.2} {:>7.2} | {:>6.3}",
            name, metas.len(), cands.len(), fp, mag_ms, lt4k, mid, ge64k, all256_cnt,
            s_huff_ms, s_dec_ms, s_tot, j_hit,
            j_frnt_ms, j_back_ms, j_tot, j_tot / s_tot
        );

        if name == "wikidata" {
            if let Some(ref p) = out_tsv {
                let mut tsv = String::from(
                    "idx\tstream\tbit\tend\tcomp_bits\tsyms\tdec_bytes\troute\ts_huff_us\ts_dec_us\tj_frnt_us\tj_back_us\n",
                );
                for (i, m) in metas.iter().enumerate() {
                    tsv.push_str(&format!(
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\n",
                        m.index,
                        m.stream,
                        m.bit,
                        m.end,
                        m.end - m.bit,
                        m.syms_len,
                        dec_lens[i],
                        j_routes[i],
                        s_huff_us[i],
                        s_dec_us[i],
                        j_frnt_us[i],
                        j_back_us[i],
                    ));
                }
                std::fs::write(p, tsv).unwrap();
            }
        }
    }
}
