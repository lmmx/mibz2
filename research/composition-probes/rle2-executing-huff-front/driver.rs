//! Benchmark, census, and exactness/malformed-parity driver for rle2-executing-huff-front.

use mibz2::huff2l_pool::{
    bench_huff_s0, decode_pooled_h2l_with, decode_seq_h2l, run_huff_or_stage, verify_h2l_parity,
    HuffArm, LutPolicy,
};
use mibz2::p32_ymm_leaf::{
    bench_stage_ymm_leaf, decode_seq_ymm_leaf, verify_ymm_leaf_parity,
};
use mibz2::pair32_front::{
    bench_stage_pair, decode_seq_pair, verify_pair_parity, FrontArm,
};
use mibz2::rle_huff::{
    bench_stage_rle, bench_stage_s0, census_corpus, decode_seq_rle, verify_runs_parity, Mode,
};
use std::env;
use std::fs;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[repr(C)]
struct Rusage {
    ru_utime: [i64; 2],
    ru_stime: [i64; 2],
    ru_maxrss: i64,
    _pad: [i64; 13],
}

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
const RUSAGE_SELF: i32 = 0;

fn proc_cpu_ns() -> u64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe {
        clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn max_rss_kib() -> i64 {
    let mut ru = Rusage {
        ru_utime: [0; 2],
        ru_stime: [0; 2],
        ru_maxrss: 0,
        _pad: [0; 13],
    };
    unsafe {
        getrusage(RUSAGE_SELF, &mut ru);
    }
    ru.ru_maxrss
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn check_malformed(base_bz2: &[u8]) -> Result<usize, String> {
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("short_not_bz2", b"BZ".to_vec()),
        ("bad_magic_stream", b"BZh0".to_vec()),
        ("bad_block_magic", b"BZh9\x00\x00\x00\x00\x00\x00".to_vec()),
        ("truncated_mid_hdr", base_bz2[..base_bz2.len().min(20)].to_vec()),
        ("truncated_mid_pay", base_bz2[..base_bz2.len() / 2].to_vec()),
        ("truncated_tail_1", base_bz2[..base_bz2.len() - 1].to_vec()),
        ("truncated_tail_5", base_bz2[..base_bz2.len() - 5].to_vec()),
    ];

    if base_bz2.len() > 20 {
        let mut bad_bcrc = base_bz2.to_vec();
        bad_bcrc[10] ^= 0xff;
        cases.push(("bad_block_crc", bad_bcrc));

        let mut rand_bit = base_bz2.to_vec();
        rand_bit[14] |= 0x80;
        cases.push(("randomised", rand_bit));

        let mut bad_orig = base_bz2.to_vec();
        bad_orig[14] = 0x7f;
        bad_orig[15] = 0xff;
        bad_orig[16] = 0xff;
        cases.push(("bad_orig_ptr", bad_orig));

        let mut bad_scrc = base_bz2.to_vec();
        let n = bad_scrc.len();
        bad_scrc[n - 1] ^= 0xff;
        cases.push(("bad_stream_crc", bad_scrc));

        for &(tag, frac) in &[("corrupt_1_4", 4usize), ("corrupt_1_3", 3), ("corrupt_2_3", 2)] {
            let mut c = base_bz2.to_vec();
            let at = (c.len() / frac).max(20);
            if at + 4 < c.len() {
                c[at] ^= 0xa5;
                c[at + 1] ^= 0x5a;
                c[at + 2] ^= 0xff;
                c[at + 3] ^= 0x3c;
                cases.push((tag, c));
            }
        }
    }

    for (name, buf) in &cases {
        let s0 = mibz2::decode(buf);
        for &(mname, got_fn) in &[
            ("r1", (|b: &[u8]| decode_seq_rle(b, Mode::R1)) as fn(&[u8]) -> Result<Vec<u8>, mibz2::Error>),
            ("p32_xmm", |b: &[u8]| decode_seq_pair(b, FrontArm::P32Xmm)),
            ("p32_ymm", |b: &[u8]| decode_seq_pair(b, FrontArm::P32Ymm)),
            ("p24_xmm", |b: &[u8]| decode_seq_pair(b, FrontArm::P24Xmm)),
            ("p32_leaf", |b: &[u8]| decode_seq_ymm_leaf(b)),
            ("h2l_u10", |b: &[u8]| decode_seq_h2l(b, HuffArm::H2lU10)),
            ("h2l_reg", |b: &[u8]| decode_seq_h2l(b, HuffArm::H2lReg)),
            ("pshl_2l_reg", |b: &[u8]| {
                let mut v = Vec::new();
                decode_pooled_h2l_with(b, 2, 1, LutPolicy::RegimeAware, |c| v.extend_from_slice(c))?;
                Ok(v)
            }),
        ] {
            let got = got_fn(buf);
            match (&s0, &got) {
                (Ok(a), Ok(b)) if a == b => {}
                (Err(e1), Err(e2)) if e1.kind == e2.kind => {}
                _ => {
                    return Err(format!(
                        "malformed case {name} ({mname}) mismatch: S0={:?} got={:?}",
                        s0.as_ref().map(|v| v.len()),
                        got.as_ref().map(|v| v.len())
                    ));
                }
            }
        }
    }
    Ok(cases.len())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: driver <verify|census|huff|stage|seq|pool> ...");
        std::process::exit(2);
    }

    match args[1].as_str() {
        "verify" => {
            let mut first_buf = Vec::new();
            for path in &args[2..] {
                let data = fs::read(path).expect("read corpus");
                if first_buf.is_empty() {
                    first_buf = data.clone();
                }
                let s0 = mibz2::decode(&data).expect("S0 decode");
                let h0 = fnv64(&s0);
                let (blks, recs, rows) =
                    verify_runs_parity(&data, Mode::R1).expect("verify_runs_parity r1");
                let out_r1 = decode_seq_rle(&data, Mode::R1).expect("decode_seq_rle r1");
                assert_eq!(out_r1, s0);
                println!("VERIFY PASS corpus={path} arm=r1 blocks={blks} recs={recs} rows={rows} fnv64={h0:016x}");
                for &(aname, arm) in &[
                    ("p32_xmm", FrontArm::P32Xmm),
                    ("p32_ymm", FrontArm::P32Ymm),
                    ("p24_xmm", FrontArm::P24Xmm),
                ] {
                    let (blks, recs, rows) = verify_pair_parity(&data, arm).expect("verify_pair_parity");
                    let out = decode_seq_pair(&data, arm).expect("decode_seq_pair");
                    assert_eq!(out, s0, "{path} {aname} byte mismatch");
                    println!(
                        "VERIFY PASS corpus={path} arm={aname} blocks={blks} recs={recs} rows={rows} fnv64={h0:016x}"
                    );
                }
                let (blks, recs, rows) = verify_ymm_leaf_parity(&data).expect("verify_ymm_leaf_parity");
                let out_l = decode_seq_ymm_leaf(&data).expect("decode_seq_ymm_leaf");
                assert_eq!(out_l, s0, "{path} p32_leaf byte mismatch");
                println!(
                    "VERIFY PASS corpus={path} arm=p32_leaf blocks={blks} recs={recs} rows={rows} fnv64={h0:016x}"
                );
                let (hblks, hsyms) = verify_h2l_parity(&data).expect("verify_h2l_parity");
                println!(
                    "VERIFY PASS corpus={path} arm=h2l_all blocks={hblks} syms={hsyms} fnv64={h0:016x}"
                );
            }
            let n_mal = check_malformed(&first_buf).expect("malformed parity");
            println!("MALFORMED PASS cases={n_mal}");
        }
        "census" => {
            for path in &args[2..] {
                let data = fs::read(path).expect("read corpus");
                let line = census_corpus(&data).expect("census");
                println!("CENSUS corpus={path} {line}");
            }
        }
        "huff" => {
            let arm = args[2].as_str();
            let path = &args[3];
            let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let data = fs::read(path).expect("read corpus");
            let t0 = Instant::now();
            let c0 = proc_cpu_ns();
            let mut last = (0usize, 0usize, 0u64);
            for _ in 0..reps {
                last = match arm {
                    "s0" => bench_huff_s0(&data).expect("huff s0"),
                    "h1l_u10" => run_huff_or_stage::<false>(&data, HuffArm::H1lU10).expect("huff h1l_u10"),
                    "h2l_u10" => run_huff_or_stage::<false>(&data, HuffArm::H2lU10).expect("huff h2l_u10"),
                    "h2l_reg" => run_huff_or_stage::<false>(&data, HuffArm::H2lReg).expect("huff h2l_reg"),
                    _ => panic!("unknown huff arm {arm}"),
                };
            }
            let cpu_ms = (proc_cpu_ns() - c0) as f64 / 1e6;
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let rss = max_rss_kib();
            println!(
                "arm={arm} mode=huff reps={reps} blocks={} syms={} hash={:016x} cpu_ms={cpu_ms:.3} wall_ms={wall_ms:.3} rss_kib={rss}",
                last.0, last.1, last.2
            );
        }
        "stage" => {
            let arm = args[2].as_str();
            let path = &args[3];
            let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let data = fs::read(path).expect("read corpus");
            let t0 = Instant::now();
            let c0 = proc_cpu_ns();
            let mut last = (0usize, 0usize, 0u64);
            for _ in 0..reps {
                last = match arm {
                    "s0" => bench_stage_s0(&data).expect("stage s0"),
                    "r1" => bench_stage_rle(&data, Mode::R1).expect("stage r1"),
                    "r2" => bench_stage_rle(&data, Mode::R2).expect("stage r2"),
                    "p32_xmm" => bench_stage_pair(&data, FrontArm::P32Xmm).expect("stage p32_xmm"),
                    "p32_ymm" => bench_stage_pair(&data, FrontArm::P32Ymm).expect("stage p32_ymm"),
                    "p24_xmm" => bench_stage_pair(&data, FrontArm::P24Xmm).expect("stage p24_xmm"),
                    "p32_leaf" => bench_stage_ymm_leaf(&data).expect("stage p32_leaf"),
                    "h1l_u10" => run_huff_or_stage::<true>(&data, HuffArm::H1lU10).expect("stage h1l_u10"),
                    "h2l_u10" => run_huff_or_stage::<true>(&data, HuffArm::H2lU10).expect("stage h2l_u10"),
                    "h2l_reg" => run_huff_or_stage::<true>(&data, HuffArm::H2lReg).expect("stage h2l_reg"),
                    _ => panic!("unknown arm {arm}"),
                };
            }
            let cpu_ms = (proc_cpu_ns() - c0) as f64 / 1e6;
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let rss = max_rss_kib();
            println!(
                "arm={arm} mode=stage reps={reps} blocks={} recs={} hash={:016x} cpu_ms={cpu_ms:.3} wall_ms={wall_ms:.3} rss_kib={rss}",
                last.0, last.1, last.2
            );
        }
        "seq" => {
            let arm = args[2].as_str();
            let path = &args[3];
            let reps: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let data = fs::read(path).expect("read corpus");
            let t0 = Instant::now();
            let c0 = proc_cpu_ns();
            let mut out_len = 0usize;
            let mut h = 0u64;
            for _ in 0..reps {
                let out = match arm {
                    "s0" => mibz2::decode(&data).expect("seq s0"),
                    "r1" => decode_seq_rle(&data, Mode::R1).expect("seq r1"),
                    "r2" => decode_seq_rle(&data, Mode::R2).expect("seq r2"),
                    "p32_xmm" => decode_seq_pair(&data, FrontArm::P32Xmm).expect("seq p32_xmm"),
                    "p32_ymm" => decode_seq_pair(&data, FrontArm::P32Ymm).expect("seq p32_ymm"),
                    "p24_xmm" => decode_seq_pair(&data, FrontArm::P24Xmm).expect("seq p24_xmm"),
                    "p32_leaf" => decode_seq_ymm_leaf(&data).expect("seq p32_leaf"),
                    "h2l_u10" => decode_seq_h2l(&data, HuffArm::H2lU10).expect("seq h2l_u10"),
                    "h2l_reg" => decode_seq_h2l(&data, HuffArm::H2lReg).expect("seq h2l_reg"),
                    _ => panic!("unknown arm {arm}"),
                };
                out_len = out.len();
                h ^= out.first().copied().unwrap_or(0) as u64
                    ^ ((out.last().copied().unwrap_or(0) as u64) << 8);
            }
            let cpu_ms = (proc_cpu_ns() - c0) as f64 / 1e6;
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let rss = max_rss_kib();
            println!(
                "arm={arm} mode=seq reps={reps} bytes={out_len} chk={h:04x} cpu_ms={cpu_ms:.3} wall_ms={wall_ms:.3} rss_kib={rss}"
            );
        }
        "pool" => {
            let arm = args[2].as_str();
            let path = &args[3];
            let workers: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
            let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
            let data = fs::read(path).expect("read corpus");
            let t0 = Instant::now();
            let c0 = proc_cpu_ns();
            let mut out_bytes = 0usize;
            let mut chk = 0u64;
            for _ in 0..reps {
                let mut total = 0usize;
                let mut h = 0u64;
                let mut sink = |b: &[u8]| {
                    total += b.len();
                    if let Some(&f) = b.first() {
                        h = h.rotate_left(5) ^ (f as u64);
                    }
                    if let Some(&l) = b.last() {
                        h = h.rotate_left(3) ^ (l as u64);
                    }
                };
                match arm {
                    "s0" => mibz2::pooled::decode_pooled_with(&data, workers + 1, workers, &mut sink)
                        .expect("pool s0"),
                    "pshl_2l_u10" => decode_pooled_h2l_with(
                        &data,
                        workers + 1,
                        workers,
                        LutPolicy::Uniform10,
                        &mut sink,
                    )
                    .expect("pool pshl_2l_u10"),
                    "pshl_2l_reg" => decode_pooled_h2l_with(
                        &data,
                        workers + 1,
                        workers,
                        LutPolicy::RegimeAware,
                        &mut sink,
                    )
                    .expect("pool pshl_2l_reg"),
                    _ => panic!("unknown pool arm {arm}"),
                }
                out_bytes = total;
                chk ^= h;
            }
            let cpu_ms = (proc_cpu_ns() - c0) as f64 / 1e6;
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let rss = max_rss_kib();
            println!(
                "arm={arm} mode=pool workers={workers} reps={reps} bytes={out_bytes} chk={chk:016x} cpu_ms={cpu_ms:.3} wall_ms={wall_ms:.3} rss_kib={rss}"
            );
        }
        other => panic!("unknown command {other}"),
    }
}

