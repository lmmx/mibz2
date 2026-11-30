use mibz2::block::Symbols;
use mibz2::bwt::{ForcedOpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::env;
use std::fs;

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
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn scan_all_blocks(data: &[u8]) -> Vec<Symbols> {
    let mut blocks = Vec::new();
    let mut scanner = Scanner::new(SliceSource(data));
    loop {
        match scanner.next(Vec::new()) {
            Ok(Event::Block { symbols, .. }) => blocks.push(symbols),
            Ok(Event::Done) => break,
            Err(e) => panic!("scan error: {e:?}"),
        }
    }
    blocks
}

fn flush_cache(buf: &mut [u8]) {
    let mut acc: u8 = 0;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0]);
    }
    std::hint::black_box(acc);
}

#[cfg(feature = "census")]
fn run_census(corpus: &str, blocks: &[Symbols]) {
    use mibz2::bwt::OpenCells;
    let k = Kernels::detect();
    let mut s_seg: Scratch<Segmented> = Scratch::default();
    let mut s_open: Scratch<OpenCells> = Scratch::default();
    let mut s_forced: Scratch<ForcedOpenCells> = Scratch::default();
    let mut out_seg = Vec::new();
    let mut out_open = Vec::new();
    let mut out_forced = Vec::new();

    for (bi, b) in blocks.iter().enumerate() {
        let tr = runs::takes_runs(b);

        out_seg.clear();
        let crc_seg = decode_block(b, k, &mut s_seg, &mut out_seg).expect("seg");
        let n_out = out_seg.len();

        let _ = mibz2::census::take();
        out_open.clear();
        let crc_open = decode_block(b, k, &mut s_open, &mut out_open).expect("open");
        assert_eq!(crc_seg, crc_open);
        assert_eq!(out_seg, out_open);
        let open_recs = mibz2::census::take();
        let shipped_open = !open_recs.is_empty();

        out_forced.clear();
        let crc_forced = decode_block(b, k, &mut s_forced, &mut out_forced).expect("forced");
        assert_eq!(crc_seg, crc_forced);
        assert_eq!(out_seg, out_forced);
        let forced_recs = mibz2::census::take();

        if let Some(rec) = forced_recs.last() {
            let m = rec.m;
            let r = rec.records;
            let words = rec.words as usize;
            let bits = if m <= 1 {
                1u32
            } else {
                (u32::BITS - (m - 1).leading_zeros()).max(1)
            };
            let wide = words.saturating_sub(1) > (u32::MAX >> bits) as usize;
            let lanes_fits =
                !wide && m >= 256 && words.saturating_sub(1) <= ((u32::MAX >> 1) >> bits) as usize;
            let edges_bytes = if wide { 8 * m as usize } else { 4 * m as usize };
            let seg_t_bytes = 4 * rec.n as usize;
            let syms_len = b.syms.len();
            println!(
                "{corpus}\t{bi}\t{}\t{}\t{n_out}\t{syms_len}\t{r}\t{:.5}\t{m}\t{:.5}\t{}\t{words}\t{}\t{bits}\t{}\t{}\t{}\t{edges_bytes}\t{seg_t_bytes}",
                rec.n,
                if tr { 1 } else { 0 },
                r as f64 / rec.n.max(1) as f64,
                m as f64 / rec.n.max(1) as f64,
                rec.strips,
                rec.bands,
                if wide { 1 } else { 0 },
                if lanes_fits { 1 } else { 0 },
                if shipped_open { 1 } else { 0 },
            );
        } else {
            let syms_len = b.syms.len();
            println!(
                "{corpus}\t{bi}\t0\t{}\t{n_out}\t{syms_len}\t0\t0.00000\t0\t0.00000\t0\t0\t0\t0\t0\t0\t0\t0\t0",
                if tr { 1 } else { 0 },
            );
        }
    }
}

fn run_bench(corpus: &str, blocks: &[Symbols], rounds: usize, cold: bool) {
    let k = Kernels::detect();
    let arm_tag = if cfg!(feature = "lanes") {
        "lanes"
    } else {
        "bidi"
    };
    let mut s_seg: Scratch<Segmented> = Scratch::default();
    let mut s_forced: Scratch<ForcedOpenCells> = Scratch::default();
    let mut out_seg = Vec::with_capacity(1_000_000);
    let mut out_open = Vec::with_capacity(1_000_000);
    let mut runs_buf = Runs::default();
    let mut flush_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let mut meta: Vec<(usize, usize, bool)> = Vec::new();
    for (bi, b) in blocks.iter().enumerate() {
        let tr = runs::takes_runs(b);
        let n = if tr {
            runs::front(b, &mut runs_buf, k).expect("runs::front")
        } else {
            0
        };
        out_seg.clear();
        let c1 = decode_block(b, k, &mut s_seg, &mut out_seg).expect("seg");
        out_open.clear();
        let c2 = decode_block(b, k, &mut s_forced, &mut out_open).expect("forced");
        assert_eq!(c1, c2, "CRC mismatch on {corpus} blk {bi}");
        assert_eq!(out_seg, out_open, "Byte mismatch on {corpus} blk {bi}");
        meta.push((bi, n, tr));
    }

    let nb = blocks.len();
    let mut seg_ns = vec![vec![0u64; rounds]; nb];
    let mut open_ns = vec![vec![0u64; rounds]; nb];

    for round in 0..rounds {
        let open_first = (round & 1) == 1;
        for &(bi, n, tr) in &meta {
            if !tr || n < 65_536 {
                continue;
            }
            let b = &blocks[bi];
            if open_first {
                if cold {
                    flush_cache(&mut flush_buf);
                }
                out_open.clear();
                let t0 = thread_cpu_ns();
                let c = decode_block(b, k, &mut s_forced, &mut out_open).unwrap();
                let dt = thread_cpu_ns().saturating_sub(t0);
                std::hint::black_box(c);
                open_ns[bi][round] = dt;

                if cold {
                    flush_cache(&mut flush_buf);
                }
                out_seg.clear();
                let t0 = thread_cpu_ns();
                let c = decode_block(b, k, &mut s_seg, &mut out_seg).unwrap();
                let dt = thread_cpu_ns().saturating_sub(t0);
                std::hint::black_box(c);
                seg_ns[bi][round] = dt;
            } else {
                if cold {
                    flush_cache(&mut flush_buf);
                }
                out_seg.clear();
                let t0 = thread_cpu_ns();
                let c = decode_block(b, k, &mut s_seg, &mut out_seg).unwrap();
                let dt = thread_cpu_ns().saturating_sub(t0);
                std::hint::black_box(c);
                seg_ns[bi][round] = dt;

                if cold {
                    flush_cache(&mut flush_buf);
                }
                out_open.clear();
                let t0 = thread_cpu_ns();
                let c = decode_block(b, k, &mut s_forced, &mut out_open).unwrap();
                let dt = thread_cpu_ns().saturating_sub(t0);
                std::hint::black_box(c);
                open_ns[bi][round] = dt;
            }
        }
    }

    for &(bi, n, tr) in &meta {
        if !tr || n < 65_536 {
            continue;
        }
        let mut sv = seg_ns[bi].clone();
        let mut ov = open_ns[bi].clone();
        sv.sort_unstable();
        ov.sort_unstable();
        let sm = sv[rounds / 2];
        let om = ov[rounds / 2];
        let mut ratios: Vec<f64> = (0..rounds)
            .map(|rd| open_ns[bi][rd] as f64 / seg_ns[bi][rd].max(1) as f64)
            .collect();
        ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let rmed = ratios[rounds / 2];
        println!(
            "{arm_tag}\t{}\t{corpus}\t{bi}\t{n}\t{sm}\t{om}\t{:.5}\t{:.5}\t{:.5}",
            if cold { "cold" } else { "warm" },
            rmed,
            ratios[0],
            ratios[rounds - 1],
        );
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("census");
    match mode {
        "census" => {
            #[cfg(feature = "census")]
            {
                println!("corpus\tbi\tn\ttakes_runs\tn_out\tsyms_len\tr\tr_over_n\tm\tm_over_n\tstrips\twords\tbands\tbits\twide\tlanes_fits\tshipped_open\tedges_bytes\tseg_t_bytes");
                for arg in &args[1..] {
                    let (name, path) = arg.split_once('=').expect("name=path");
                    let data = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
                    let blocks = scan_all_blocks(&data);
                    run_census(name, &blocks);
                }
            }
            #[cfg(not(feature = "census"))]
            panic!("build with --features census");
        }
        "bench" | "bench-cold" => {
            let cold = mode == "bench-cold";
            let rounds: usize = args[1].parse().expect("rounds");
            println!("arm\tcache\tcorpus\tbi\tn\tseg_med_ns\topen_med_ns\tratio_med\tratio_min\tratio_max");
            for arg in &args[2..] {
                let (name, path) = arg.split_once('=').expect("name=path");
                let data = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
                let blocks = scan_all_blocks(&data);
                run_bench(name, &blocks, rounds, cold);
            }
        }
        other => panic!("unknown mode: {other}"),
    }
}
