#![forbid(unsafe_code)]
//! CLI driver for `collective-entropy-reader-topology` experiments:
//! - `census <file>...`: exact structural census + LUT bit-exactness + symbol/bit-pos parity
//! - `bench-entropy <file> [--rounds N] [--cold]`: paired alternating Part A entropy timings
//! - `bench-reader <file> --workers W --arm ARM [--rounds N]`: fresh-process Part B reader topology timings
//! - `verify-readers <file> [--workers W]`: full exactness parity across R0..R4 + P

use collective_entropy_reader_topology::entropy::{
    census_corpus, read_item_u16, read_item_u8_direct, CompactItem, EntropyArm, LocalScanScratch,
    SymBuf,
};
use collective_entropy_reader_topology::reader::{
    read_thread_schedstat, CallerScannerReader, ScannerBackend, TopologyStats, ZeroFeederReader,
};
use collective_entropy_reader_topology::{
    drain_bufread_fold, fold_sum_u64, read_proc_snap, verify_entropy_parity, verify_reader_parity,
};
use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch};
use mibz2::BzReader;
use std::env;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::time::Instant;

fn flush_l3(buf: &mut [u8]) -> u64 {
    let mut acc = 0u64;
    for chunk in buf.chunks_exact_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    std::hint::black_box(acc)
}

fn scan_all_mibz2(data: &[u8], sc: &mut ScanScratch, syms: &mut Vec<u16>) -> (u64, u64) {
    let mut bit = 0u64;
    let mut blocks = 0u64;
    let mut total_syms = 0u64;
    loop {
        let at = (bit / 8) as usize;
        if at >= data.len() {
            break;
        }
        let level = (data[at + 3] - b'0') as u32;
        bit += 32;
        loop {
            let mut br = Bits::at(data, bit);
            let it = block::read_item_with_scratch(&mut br, level, std::mem::take(syms), sc);
            let end = br.bit_pos();
            match it {
                Ok(Item::End(_)) => {
                    bit = end.div_ceil(8) * 8;
                    break;
                }
                Ok(Item::Block(b)) => {
                    total_syms += b.syms.len() as u64;
                    *syms = b.syms;
                    bit = end;
                    blocks += 1;
                }
                Err((e, s)) => {
                    *syms = s;
                    panic!("mibz2 scan err {e:?} at bit {bit}");
                }
            }
        }
    }
    (blocks, total_syms)
}

fn scan_all_local(
    data: &[u8],
    arm: EntropyArm,
    sc: &mut LocalScanScratch,
    syms_u16: &mut Vec<u16>,
    syms_u8: &mut SymBuf,
) -> (u64, u64) {
    let mut bit = 0u64;
    let mut blocks = 0u64;
    let mut total_syms = 0u64;
    let u8_mode = arm.uses_u8_direct();
    loop {
        let at = (bit / 8) as usize;
        if at >= data.len() {
            break;
        }
        let level = (data[at + 3] - b'0') as u32;
        bit += 32;
        loop {
            if u8_mode {
                let (it, r) =
                    read_item_u8_direct(data, bit, level, std::mem::take(syms_u8), sc, arm);
                let end = r.bit_pos();
                match it {
                    Ok(CompactItem::End(_)) => {
                        bit = end.div_ceil(8) * 8;
                        break;
                    }
                    Ok(CompactItem::Block(b)) => {
                        total_syms += b.syms.bytes.len() as u64 + 1;
                        *syms_u8 = b.syms;
                        bit = end;
                        blocks += 1;
                    }
                    Err((e, s)) => {
                        *syms_u8 = s;
                        panic!("{arm:?} scan err {e:?} at bit {bit}");
                    }
                }
            } else {
                let (it, r) = read_item_u16(data, bit, level, std::mem::take(syms_u16), sc, arm);
                let end = r.bit_pos();
                match it {
                    Ok(Item::End(_)) => {
                        bit = end.div_ceil(8) * 8;
                        break;
                    }
                    Ok(Item::Block(b)) => {
                        total_syms += b.syms.len() as u64;
                        *syms_u16 = b.syms;
                        bit = end;
                        blocks += 1;
                    }
                    Err((e, s)) => {
                        *syms_u16 = s;
                        panic!("{arm:?} scan err {e:?} at bit {bit}");
                    }
                }
            }
        }
    }
    (blocks, total_syms)
}

fn run_census(files: &[String]) {
    println!(
        "corpus\tbytes\tblocks\trunts\ttotal_syms\ttotal_runs\trun50_pct\ttables\tmin1_tables\tcold_k3_skip\tcold_k2_skip\te0_lookups\tzstreak_hits\tzstreak_syms\tzstreak_max\tzstreak_lkps_saved\tsublut_hits\tsym256_hits\ttail_syms\tlut_mismatches\tparity_blocks"
    );
    for path in files {
        let data = fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        let c = census_corpus(&data).unwrap_or_else(|e| panic!("census {path}: {e}"));
        let p_blocks = verify_entropy_parity(&data).unwrap_or_else(|e| panic!("parity {path}: {e}"));
        assert_eq!(c.lut_bit_mismatches, 0, "LUT bit mismatch on {path}!");
        let name = Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path);
        let run50_pct = if c.total_runs > 0 {
            100.0 * (c.run50_count as f64) / (c.total_runs as f64)
        } else {
            0.0
        };
        println!(
            "{name}\t{}\t{}\t{}\t{}\t{}\t{run50_pct:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{p_blocks}",
            data.len(),
            c.blocks,
            c.runt_blocks,
            c.total_syms,
            c.total_runs,
            c.tables_built,
            c.tables_min_len_1,
            c.cold_tables_k3_skipped,
            c.cold_tables_k2_skipped,
            c.total_lookups_e0,
            c.zstreak_hits,
            c.zstreak_syms,
            c.zstreak_max_len,
            c.zstreak_lookups_saved,
            c.sublut_hits,
            c.sym256_hits,
            c.tail_syms,
            c.lut_bit_mismatches,
        );
    }
}

fn run_bench_entropy(file: &str, rounds: usize, cold: bool) {
    let data = fs::read(file).unwrap_or_else(|e| panic!("read {file}: {e}"));
    let corpus = Path::new(file)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(file);
    let mut flush_buf = if cold { vec![0u8; 64 << 20] } else { Vec::new() };

    let arms: [(&str, Option<EntropyArm>); 8] = [
        ("E0_mibz2", None),
        ("E0_shipped", Some(EntropyArm::E0Shipped)),
        ("E1_zstreak", Some(EntropyArm::E1ZStreak)),
        ("E2_build_gate", Some(EntropyArm::E2BuildGate)),
        ("E3_tail_ov4_sub", Some(EntropyArm::E3TailOv4Sub)),
        ("E4_u8_direct", Some(EntropyArm::E4U8Direct)),
        ("E5_full_u16", Some(EntropyArm::E5FullU16)),
        ("E6_full_u8", Some(EntropyArm::E6FullU8)),
    ];

    let mut mib_sc = ScanScratch::default();
    let mut loc_sc = LocalScanScratch::default();
    let mut syms_u16 = Vec::new();
    let mut syms_u8 = SymBuf::default();

    // Untimed warmup & exactness reference
    let (ref_blocks, ref_syms) = scan_all_mibz2(&data, &mut mib_sc, &mut syms_u16);
    for &(_, opt_arm) in &arms[1..] {
        let (b, s) = scan_all_local(&data, opt_arm.unwrap(), &mut loc_sc, &mut syms_u16, &mut syms_u8);
        assert_eq!((b, s), (ref_blocks, ref_syms), "warmup mismatch");
    }

    println!("corpus\tcache\tround\tarm\twall_ms\tcpu_run_ms\twait_ms\tblocks\tsyms");
    let cache_lbl = if cold { "cold64" } else { "warm" };
    for round in 0..rounds {
        let mut order: Vec<usize> = (0..arms.len()).collect();
        if round % 2 == 1 {
            order.reverse();
        }
        for idx in order {
            if cold {
                let _ = flush_l3(&mut flush_buf);
            }
            let (name, opt_arm) = arms[idx];
            let ss0 = read_thread_schedstat();
            let t0 = Instant::now();
            let (b, s) = match opt_arm {
                None => scan_all_mibz2(&data, &mut mib_sc, &mut syms_u16),
                Some(arm) => scan_all_local(&data, arm, &mut loc_sc, &mut syms_u16, &mut syms_u8),
            };
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let ss = read_thread_schedstat().delta(ss0);
            assert_eq!((b, s), (ref_blocks, ref_syms));
            println!(
                "{corpus}\t{cache_lbl}\t{round}\t{name}\t{wall_ms:.4}\t{:.4}\t{:.4}\t{b}\t{s}",
                ss.run_ns as f64 / 1e6,
                ss.wait_ns as f64 / 1e6
            );
        }
    }
}

fn run_one_reader(data: &[u8], workers: usize, arm: &str) -> (u64, u64, f64, TopologyStats, u64, u64) {
    let caller_ss0 = read_thread_schedstat();
    let t0 = Instant::now();
    let (bytes, fold, stats) = match arm {
        "R0_bz_shipped" => {
            let mut r = BzReader::parallel_workers(
                Cursor::new(data.to_vec()),
                workers,
                4 * workers,
                mibz2::Kernels::detect(),
                true,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R0 decode");
            (n, f, TopologyStats::default())
        }
        "R0_bz_2w" => {
            let mut r = BzReader::parallel_workers(
                Cursor::new(data.to_vec()),
                workers,
                2 * workers,
                mibz2::Kernels::detect(),
                true,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R0_2w decode");
            (n, f, TopologyStats::default())
        }
        "R0_local_w3" => {
            let mut r = ZeroFeederReader::new(
                collective_entropy_reader_topology::reader::FeederPipe::new(Cursor::new(
                    data.to_vec(),
                )),
                workers,
                4 * workers,
                ScannerBackend::Mibz2Shipped,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R0_local_w3 decode");
            let st = r.finish_and_stats();
            (n, f, st)
        }
        "R1_zero_feeder" => {
            let mut r = ZeroFeederReader::new(
                Cursor::new(data.to_vec()),
                workers,
                2 * workers,
                ScannerBackend::Mibz2Shipped,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R1 decode");
            let st = r.finish_and_stats();
            (n, f, st)
        }
        "R2_caller_scanner" => {
            let mut r = CallerScannerReader::new(
                Cursor::new(data.to_vec()),
                workers,
                2 * workers,
                ScannerBackend::Mibz2Shipped,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R2 decode");
            let st = r.finish_and_stats();
            (n, f, st)
        }
        "R3_zf_collective" => {
            let mut r = ZeroFeederReader::new(
                Cursor::new(data.to_vec()),
                workers,
                2 * workers,
                ScannerBackend::LocalE5Collective,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R3 decode");
            let st = r.finish_and_stats();
            (n, f, st)
        }
        "R4_cs_collective" => {
            let mut r = CallerScannerReader::new(
                Cursor::new(data.to_vec()),
                workers,
                2 * workers,
                ScannerBackend::LocalE5Collective,
            );
            let (n, f) = drain_bufread_fold(&mut r).expect("R4 decode");
            let st = r.finish_and_stats();
            (n, f, st)
        }
        "P_pooled" => {
            let mut n = 0u64;
            let mut f = 0u64;
            mibz2::pooled::decode_pooled_with(data, workers, workers, |blk| {
                f = fold_sum_u64(f, blk);
                n += blk.len() as u64;
            })
            .expect("P_pooled decode");
            (n, f, TopologyStats::default())
        }
        other => panic!("unknown arm: {other}"),
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let caller_ss = read_thread_schedstat().delta(caller_ss0);
    (bytes, fold, wall_ms, stats, caller_ss.run_ns, caller_ss.wait_ns)
}

fn run_bench_reader(file: &str, workers: usize, arm: &str, rounds: usize) {
    let data = fs::read(file).unwrap_or_else(|e| panic!("read {file}: {e}"));
    let corpus = Path::new(file)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(file);

    // 1 untimed warmup
    let (w_bytes, w_fold, _, _, _, _) = run_one_reader(&data, workers, arm);

    for round in 0..rounds {
        let p0 = read_proc_snap();
        let (bytes, fold, wall_ms, st, c_run_ns, c_wait_ns) = run_one_reader(&data, workers, arm);
        let p1 = read_proc_snap();
        assert_eq!((bytes, fold), (w_bytes, w_fold), "fold mismatch!");
        let user_ms = (p1.utime_ticks.saturating_sub(p0.utime_ticks)) as f64 * 10.0;
        let sys_ms = (p1.stime_ticks.saturating_sub(p0.stime_ticks)) as f64 * 10.0;
        let minflt = p1.minflt.saturating_sub(p0.minflt);
        println!(
            "{corpus}\t{workers}\t{arm}\t{round}\t{wall_ms:.3}\t{user_ms:.1}\t{sys_ms:.1}\t{minflt}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{bytes}\t{fold}",
            p1.vm_hwm_kib,
            st.scanner_run_ns as f64 / 1e6,
            st.scanner_wait_ns as f64 / 1e6,
            st.workers_run_ns as f64 / 1e6,
            st.workers_wait_ns as f64 / 1e6,
            st.workers_job_wait_ns as f64 / 1e6,
            c_run_ns as f64 / 1e6,
            c_wait_ns as f64 / 1e6,
            st.caller_scan_ns as f64 / 1e6,
            st.workers_empty_waits,
        );
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: probe <census|bench-entropy|bench-reader|verify-readers> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "census" => run_census(&args[2..]),
        "bench-entropy" => {
            let file = &args[2];
            let mut rounds = 11usize;
            let mut cold = false;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold" => {
                        cold = true;
                        i += 1;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            run_bench_entropy(file, rounds, cold);
        }
        "bench-reader" => {
            let file = &args[2];
            let mut workers = 2usize;
            let mut arm = "R0_bz_shipped".to_string();
            let mut rounds = 1usize;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--workers" => {
                        workers = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--arm" => {
                        arm = args[i + 1].clone();
                        i += 2;
                    }
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            run_bench_reader(file, workers, &arm, rounds);
        }
        "verify-readers" => {
            let file = &args[2];
            let workers: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
            let data = fs::read(file).unwrap();
            verify_reader_parity(&data, workers).expect("reader parity failed");
            println!("PASS verify-readers {file} w={workers} ({} B)", data.len());
        }
        other => panic!("unknown subcommand {other}"),
    }
}
