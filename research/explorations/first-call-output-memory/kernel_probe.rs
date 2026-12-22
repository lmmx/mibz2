//! Multi-arm benchmark & verifier for K0_stock, K1_chunked_mpw_128k, K2_tile_nt_stream.
//! Usage:
//!   kernel_probe verify <workers> <file>
//!   kernel_probe refusal <workers> <file>
//!   kernel_probe mutants <workers> <seed> <count> <file1> [file2 ...]
//!   kernel_probe <K0_stock|K1_chunked_mpw_128k|K2_tile_nt_stream> <workers> <file>
//!   kernel_probe <K0_reuse|K1_reuse|K2_reuse> <workers> <file>
use mibz2::placed::contiguous::budget::probe_kernel_attempt;
use mibz2::placed::contiguous::MAX_OUTPUT;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Usage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Usage) -> i32;
}
fn usage() -> (f64, f64, i64, i64, i64) {
    let mut r = Usage::default();
    // SAFETY: plain out-parameter matching Linux LP64 struct rusage.
    unsafe { getrusage(0, &mut r) };
    let t = |v: [i64; 2]| v[0] as f64 * 1e3 + v[1] as f64 * 1e-3;
    (t(r.utime), t(r.stime), r.rest[0], r.rest[4], r.rest[5])
}

fn hash256(b: &[u8]) -> [u64; 4] {
    let mut h = [
        0xcbf2_9ce4_8422_2325u64,
        0x9e37_79b9_7f4a_7c15u64,
        0xbf58_476d_1ce4_e5b9u64,
        0x94d0_49bb_1331_11ebu64,
    ];
    let mut it = b.chunks_exact(32);
    for c in &mut it {
        for (slot, w) in h.iter_mut().zip(c.chunks_exact(8)) {
            let x = u64::from_le_bytes(w.try_into().unwrap());
            *slot = (*slot ^ x)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(29);
        }
    }
    let mut acc = b.len() as u64;
    for &byte in it.remainder() {
        acc = (acc ^ byte as u64)
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(13);
    }
    for slot in &mut h {
        *slot ^= acc;
    }
    h
}

fn fmt_hash(h: [u64; 4]) -> String {
    format!("{:016x}{:016x}{:016x}{:016x}", h[0], h[1], h[2], h[3])
}

fn anon_huge_kib() -> i64 {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("AnonHugePages:")?
                    .split_whitespace()
                    .next()?
                    .parse::<i64>()
                    .ok()
            })
        })
        .unwrap_or(-1)
}

fn decode_with_fallback(data: &[u8], workers: usize, arm: u8) -> Result<Vec<u8>, mibz2::Error> {
    if let Some((Some(out), _, _)) = probe_kernel_attempt(data, workers, MAX_OUTPUT, arm, None) {
        return Ok(out);
    }
    mibz2::decode_parallel_fallback(data, workers)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: kernel_probe <mode> <workers> <file...>");
        std::process::exit(2);
    }
    let mode = args[0].as_str();
    let workers: usize = args[1].parse().unwrap();

    if mode == "verify" {
        let file = &args[2];
        let data = std::fs::read(file).expect("read");
        let want = mibz2::decode(&data).expect("seq decode");
        let wh = hash256(&want);
        for &(name, arm) in &[
            ("K0_stock", 0u8),
            ("K1_chunked_mpw_128k", 1u8),
            ("K2_tile_nt_stream", 2u8),
        ] {
            let got = decode_with_fallback(&data, workers, arm).expect("decode failed");
            assert_eq!(got.len(), want.len(), "{name} fresh len");
            assert_eq!(hash256(&got), wh, "{name} fresh hash");
            // Reuse pass 0 and pass 1
            let mut buf = Vec::new();
            for pass in 0..2 {
                if let Some((_, len, _)) =
                    probe_kernel_attempt(&data, workers, MAX_OUTPUT, arm, Some(&mut buf))
                {
                    assert_eq!(len, want.len(), "{name} reuse p{pass} len");
                    assert_eq!(hash256(&buf[..len]), wh, "{name} reuse p{pass} hash");
                }
            }
        }
        println!(
            "{{\"verify\":\"PASS\",\"file\":\"{file}\",\"len\":{},\"hash\":\"{}\"}}",
            want.len(),
            fmt_hash(wh)
        );
        return;
    }

    if mode == "refusal" {
        let file = &args[2];
        let data = std::fs::read(file).expect("read");
        let want = mibz2::decode(&data).expect("seq decode");
        mibz2::kmem::SIMULATE_MPW_FAIL.store(true, Relaxed);
        let (out, len, wu) =
            probe_kernel_attempt(&data, workers, MAX_OUTPUT, 1, None).expect("refusal decode");
        let out = out.expect("vec");
        let calls = mibz2::kmem::MPW_CALLS.load(Relaxed);
        let bytes = mibz2::kmem::MPW_BYTES.load(Relaxed);
        let fails = mibz2::kmem::MPW_FAILS.load(Relaxed);
        assert_eq!(len, want.len());
        assert_eq!(hash256(&out), hash256(&want));
        assert!(calls > 0 && fails == calls && bytes == 0, "calls={calls} fails={fails} bytes={bytes}");
        println!(
            "{{\"refusal\":\"PASS\",\"file\":\"{file}\",\"workers_used\":{wu},\"mpw_calls\":{calls},\"mpw_fails\":{fails},\"mpw_bytes\":{bytes}}}"
        );
        return;
    }

    if mode == "mutants" {
        let mut seed: u64 = args[2].parse().unwrap();
        let count: usize = args[3].parse().unwrap();
        let sources: Vec<Vec<u8>> = args[4..]
            .iter()
            .map(|p| std::fs::read(p).expect("read src"))
            .collect();
        let next = |s: &mut u64| -> u64 {
            *s ^= *s << 13;
            *s ^= *s >> 7;
            *s ^= *s << 17;
            *s
        };
        let mut ok_count = 0usize;
        let mut err_count = 0usize;
        let mut k1_mpw_hits = 0u64;
        for i in 0..count {
            let src = &sources[(next(&mut seed) as usize) % sources.len()];
            let kind = i % 6;
            let mut m = match kind {
                0 => Vec::new(),
                1 => {
                    let n = (next(&mut seed) as usize) % 16.min(src.len().max(1));
                    src[..n].to_vec()
                }
                2 => {
                    let n = (next(&mut seed) as usize) % src.len();
                    src[..n].to_vec()
                }
                3 | 4 => {
                    let mut v = src.clone();
                    let flips = 1 + ((next(&mut seed) as usize) % 3);
                    for _ in 0..flips {
                        let at = (next(&mut seed) as usize) % v.len();
                        v[at] ^= 1u8 << ((next(&mut seed) as u32) % 8);
                    }
                    v
                }
                _ => {
                    let mut v = src.clone();
                    let pad = 1 + ((next(&mut seed) as usize) % 17);
                    for _ in 0..pad {
                        v.push((next(&mut seed) & 0xFF) as u8);
                    }
                    v
                }
            };
            // Ensure edge case single-byte corruption doesn't exceed time: keep wikidata truncated to ~1 MB when large
            if m.len() > 1_500_000 && kind >= 3 {
                m.truncate(1_000_000 + (next(&mut seed) as usize % 200_000));
            }
            let seq = mibz2::decode(&m);
            for arm in [0u8, 1u8, 2u8] {
                let got = decode_with_fallback(&m, workers, arm);
                if arm == 1 {
                    k1_mpw_hits += mibz2::kmem::MPW_CALLS.load(Relaxed);
                }
                match (&seq, &got) {
                    (Ok(w), Ok(g)) => {
                        assert_eq!(hash256(g), hash256(w), "mutant {i} arm {arm} Ok mismatch");
                        if arm == 0 {
                            ok_count += 1;
                        }
                    }
                    (Err(se), Err(ge)) => {
                        assert_eq!(
                            std::mem::discriminant(&ge.kind),
                            std::mem::discriminant(&se.kind),
                            "mutant {i} arm {arm} Err kind mismatch: {:?} vs {:?}",
                            ge,
                            se
                        );
                        assert_eq!(ge.block, se.block, "mutant {i} arm {arm} block mismatch");
                        assert_eq!(ge.bit, se.bit, "mutant {i} arm {arm} bit mismatch");
                        if arm == 0 {
                            err_count += 1;
                        }
                    }
                    _ => panic!("mutant {i} arm {arm} Ok/Err mismatch: seq={:?} got={:?}", seq.is_ok(), got.is_ok()),
                }
            }
        }
        println!(
            "{{\"mutants\":\"PASS\",\"count\":{count},\"ok\":{ok_count},\"err\":{err_count},\"k1_mpw_calls\":{k1_mpw_hits}}}"
        );
        return;
    }

    let file = &args[2];
    let data = std::fs::read(file).expect("read");

    if mode == "K0_reuse" || mode == "K1_reuse" || mode == "K2_reuse" {
        let arm = match mode {
            "K0_reuse" => 0u8,
            "K1_reuse" => 1u8,
            "K2_reuse" => 2u8,
            _ => unreachable!(),
        };
        let mut buf = Vec::new();
        for pass in 0..2 {
            let u0 = usage();
            let t0 = Instant::now();
            let (_, len, wu) =
                probe_kernel_attempt(&data, workers, MAX_OUTPUT, arm, Some(&mut buf))
                    .expect("direct refused");
            let call_ms = t0.elapsed().as_secs_f64() * 1e3;
            let u1 = usage();
            let h = fmt_hash(hash256(&buf[..len]));
            let huge = anon_huge_kib();
            println!(
                "{{\"arm\":\"{mode}\",\"pass\":{pass},\"workers\":{workers},\"file\":\"{file}\",\"len\":{len},\"workers_used\":{wu},\"hash\":\"{h}\",\"call_ms\":{call_ms:.3},\"drop_ms\":0.000,\"user_ms\":{:.2},\"sys_ms\":{:.2},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"anon_huge_kib\":{huge},\"mpw_calls\":{},\"mpw_bytes\":{},\"mpw_fails\":{},\"mpw_errno\":{},\"nt_bytes\":{},\"nt_blocks\":{}}}",
                u1.0 - u0.0,
                u1.1 - u0.1,
                u1.3 - u0.3,
                u1.4 - u0.4,
                u1.2,
                mibz2::kmem::MPW_CALLS.load(Relaxed),
                mibz2::kmem::MPW_BYTES.load(Relaxed),
                mibz2::kmem::MPW_FAILS.load(Relaxed),
                mibz2::kmem::MPW_ERRNO.load(Relaxed),
                mibz2::kmem::NT_BYTES.load(Relaxed),
                mibz2::kmem::NT_BLOCKS.load(Relaxed),
            );
        }
        return;
    }

    let arm = match mode {
        "K0_stock" => 0u8,
        "K1_chunked_mpw_128k" => 1u8,
        "K2_tile_nt_stream" => 2u8,
        _ => panic!("unknown mode: {mode}"),
    };
    let u0 = usage();
    let t0 = Instant::now();
    let (out, len, wu) =
        probe_kernel_attempt(&data, workers, MAX_OUTPUT, arm, None).expect("direct refused");
    let call_ms = t0.elapsed().as_secs_f64() * 1e3;
    let u1 = usage();
    let out = out.expect("vec");
    let h = fmt_hash(hash256(&out));
    let huge = anon_huge_kib();
    let td0 = Instant::now();
    drop(out);
    let drop_ms = td0.elapsed().as_secs_f64() * 1e3;
    println!(
        "{{\"arm\":\"{mode}\",\"workers\":{workers},\"file\":\"{file}\",\"len\":{len},\"workers_used\":{wu},\"hash\":\"{h}\",\"call_ms\":{call_ms:.3},\"drop_ms\":{drop_ms:.3},\"user_ms\":{:.2},\"sys_ms\":{:.2},\"minflt\":{},\"majflt\":{},\"rss_kb\":{},\"anon_huge_kib\":{huge},\"mpw_calls\":{},\"mpw_bytes\":{},\"mpw_fails\":{},\"mpw_errno\":{},\"nt_bytes\":{},\"nt_blocks\":{}}}",
        u1.0 - u0.0,
        u1.1 - u0.1,
        u1.3 - u0.3,
        u1.4 - u0.4,
        u1.2,
        mibz2::kmem::MPW_CALLS.load(Relaxed),
        mibz2::kmem::MPW_BYTES.load(Relaxed),
        mibz2::kmem::MPW_FAILS.load(Relaxed),
        mibz2::kmem::MPW_ERRNO.load(Relaxed),
        mibz2::kmem::NT_BYTES.load(Relaxed),
        mibz2::kmem::NT_BLOCKS.load(Relaxed),
    );
}
