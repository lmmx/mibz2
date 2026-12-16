//! Correctness, stage-anatomy, and paired benchmark driver for `inline-monoid-flat-elim`.
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::io::{BufRead, Read};
use std::sync::Arc;
use std::time::Instant;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn decode_seq(data: &[u8]) -> Result<Vec<u8>, mibz2::Error> {
    mibz2::decode(data)
}

fn decode_borrowed_pool(data: Arc<[u8]>, threads: usize, workers: usize) -> (usize, u64) {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let mut total = 0usize;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    loop {
        let buf = r.fill_buf().expect("pool read");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        total += n;
        h ^= n as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        h ^= u64::from(buf[0]);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        h ^= u64::from(buf[n - 1]);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        black_box(buf);
        r.consume(n);
    }
    (total, h)
}

fn decode_borrowed_pool_exact(data: Arc<[u8]>, threads: usize, workers: usize) -> Vec<u8> {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let mut out = Vec::new();
    r.read_to_end(&mut out).expect("read_to_end");
    out
}

fn decode_whole(data: &[u8], threads: usize) -> Vec<u8> {
    mibz2::decode_parallel(data, threads).expect("decode_parallel")
}

fn check_arm_exact(arm: usize, data: &Arc<[u8]>, ref_bytes: &[u8], ref_hash: u64) {
    mibz2::open::set_monoid_arm(arm);
    mibz2::open::set_monoid_meter(0);

    let seq = decode_seq(data).expect("seq decode");
    assert_eq!(seq.len(), ref_bytes.len(), "arm {arm} seq len mismatch");
    assert_eq!(fnv1a64(&seq), ref_hash, "arm {arm} seq hash mismatch");
    assert_eq!(seq, ref_bytes, "arm {arm} seq bytes mismatch");

    let pool = decode_borrowed_pool_exact(Arc::clone(data), 3, 2);
    assert_eq!(pool.len(), ref_bytes.len(), "arm {arm} pool len mismatch");
    assert_eq!(pool, ref_bytes, "arm {arm} pool bytes mismatch");

    let whole = decode_whole(data, 2);
    assert_eq!(whole.len(), ref_bytes.len(), "arm {arm} whole len mismatch");
    assert_eq!(whole, ref_bytes, "arm {arm} whole bytes mismatch");

    let mut trunc = data[..data.len() / 2].to_vec();
    assert!(decode_seq(&trunc).is_err(), "arm {arm} accepted truncated");
    let mut bad_crc = data.to_vec();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xFF;
    assert!(decode_seq(&bad_crc).is_err(), "arm {arm} accepted bad trailer CRC");
    trunc.clear();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("help");
    let corpus_path = args.get(2).expect("corpus path");
    let data: Arc<[u8]> = Arc::from(std::fs::read(corpus_path).expect("read corpus"));

    match mode {
        "verify" => {
            let arms: Vec<usize> = args[3..]
                .iter()
                .map(|s| s.parse().expect("arm id"))
                .collect();
            mibz2::open::set_monoid_arm(0);
            mibz2::open::set_monoid_meter(0);
            let ref_bytes = decode_seq(&data).expect("stock decode");
            let ref_hash = fnv1a64(&ref_bytes);
            println!("VERIFY ref len={} fnv1a={:#018x}", ref_bytes.len(), ref_hash);
            for arm in arms {
                check_arm_exact(arm, &data, &ref_bytes, ref_hash);
                println!("VERIFY arm={arm} PASS (seq + borrowed_pool + whole + malformed)");
            }
        }
        "stage" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
            let arms: Vec<usize> = args[4..]
                .iter()
                .map(|s| s.parse().expect("arm id"))
                .collect();
            for &arm in &arms {
                mibz2::open::set_monoid_arm(arm);
                mibz2::open::set_monoid_meter(1);
                mibz2::open::reset_monoid_timers();
                let out = decode_seq(&data).expect("warmup");
                black_box(out);
            }
            println!("round\tarm\twall_ns\tform_ns\telim_ns\tbottom_ns\tseal_ns\tinduced_ns\ttape_bytes\ttape_pages\tfallbacks\tblocks");
            for r in 0..rounds {
                let mut order = arms.clone();
                if r % 2 == 1 {
                    order.reverse();
                }
                for arm in order {
                    mibz2::open::set_monoid_arm(arm);
                    mibz2::open::set_monoid_meter(1);
                    mibz2::open::reset_monoid_timers();
                    let t0 = Instant::now();
                    let out = decode_seq(&data).expect("stage decode");
                    let wall_ns = t0.elapsed().as_nanos() as u64;
                    assert_eq!(out.len(), 209_700_196);
                    black_box(out);
                    let s = mibz2::open::snapshot_monoid_timers();
                    println!(
                        "{r}\t{arm}\t{wall_ns}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]
                    );
                }
            }
        }
        "bench" => {
            let route = args.get(3).expect("route: seq|pool2|whole2").as_str();
            let copies: usize = args.get(4).expect("copies").parse().unwrap();
            let rounds: usize = args.get(5).expect("rounds").parse().unwrap();
            let arms: Vec<usize> = args[6..]
                .iter()
                .map(|s| s.parse().expect("arm id"))
                .collect();
            let mut buf = Vec::with_capacity(data.len() * copies);
            for _ in 0..copies {
                buf.extend_from_slice(&data);
            }
            let input: Arc<[u8]> = Arc::from(buf);
            let expected_len = 209_700_196 * copies;
            mibz2::open::set_monoid_meter(0);

            for &arm in &arms {
                mibz2::open::set_monoid_arm(arm);
                match route {
                    "seq" => {
                        let out = decode_seq(&input).expect("seq");
                        assert_eq!(out.len(), expected_len);
                        black_box(out);
                    }
                    "pool2" => {
                        let (n, h) = decode_borrowed_pool(Arc::clone(&input), 3, 2);
                        assert_eq!(n, expected_len);
                        black_box(h);
                    }
                    "whole2" => {
                        let out = decode_whole(&input, 2);
                        assert_eq!(out.len(), expected_len);
                        black_box(out);
                    }
                    _ => panic!("unknown route {route}"),
                }
            }

            println!("round\tarm\troute\tcopies\twall_ns");
            for r in 0..rounds {
                let mut order = arms.clone();
                if r % 2 == 1 {
                    order.reverse();
                }
                for arm in order {
                    mibz2::open::set_monoid_arm(arm);
                    let t0 = Instant::now();
                    match route {
                        "seq" => {
                            let out = decode_seq(&input).expect("seq");
                            let wall_ns = t0.elapsed().as_nanos() as u64;
                            assert_eq!(out.len(), expected_len);
                            black_box(out);
                            println!("{r}\t{arm}\t{route}\t{copies}\t{wall_ns}");
                        }
                        "pool2" => {
                            let (n, h) = decode_borrowed_pool(Arc::clone(&input), 3, 2);
                            let wall_ns = t0.elapsed().as_nanos() as u64;
                            assert_eq!(n, expected_len);
                            black_box(h);
                            println!("{r}\t{arm}\t{route}\t{copies}\t{wall_ns}");
                        }
                        "whole2" => {
                            let out = decode_whole(&input, 2);
                            let wall_ns = t0.elapsed().as_nanos() as u64;
                            assert_eq!(out.len(), expected_len);
                            black_box(out);
                            println!("{r}\t{arm}\t{route}\t{copies}\t{wall_ns}");
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
        "one" => {
            // Single-shot clean process run for os.wait4 exact CPU time, peak RSS, and minflt:
            // one <corpus> <arm> <route:seq|pool2|whole2> <copies> <meter:0|1>
            let arm: usize = args.get(3).expect("arm").parse().unwrap();
            let route = args.get(4).expect("route").as_str();
            let copies: usize = args.get(5).expect("copies").parse().unwrap();
            let meter: usize = args.get(6).expect("meter").parse().unwrap();
            let mut buf = Vec::with_capacity(data.len() * copies);
            for _ in 0..copies {
                buf.extend_from_slice(&data);
            }
            let input: Arc<[u8]> = Arc::from(buf);
            let expected_len = 209_700_196 * copies;
            mibz2::open::set_monoid_arm(arm);
            mibz2::open::set_monoid_meter(meter);
            mibz2::open::reset_monoid_timers();
            let t0 = Instant::now();
            match route {
                "seq" => {
                    let out = decode_seq(&input).expect("seq");
                    assert_eq!(out.len(), expected_len);
                    black_box(out);
                }
                "pool2" => {
                    let (n, h) = decode_borrowed_pool(Arc::clone(&input), 3, 2);
                    assert_eq!(n, expected_len);
                    black_box(h);
                }
                "whole2" => {
                    let out = decode_whole(&input, 2);
                    assert_eq!(out.len(), expected_len);
                    black_box(out);
                }
                _ => panic!("unknown route {route}"),
            }
            let wall_ns = t0.elapsed().as_nanos() as u64;
            let s = mibz2::open::snapshot_monoid_timers();
            println!(
                "ONE\t{arm}\t{route}\t{copies}\t{wall_ns}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]
            );
        }
        _ => {
            eprintln!("Usage: monoid_driver [verify|stage|bench|one] <wikidata.bz2> ...");
            std::process::exit(1);
        }
    }
}
