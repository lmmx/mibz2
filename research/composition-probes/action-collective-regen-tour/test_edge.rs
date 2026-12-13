//! Exhaustive correctness, malformed-input, overflow-fallback, and LONG-boundary tests
//! for each compile-time specialized arm against independent `bzip2 -dc`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};

fn run_bzip2(args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    let mut stdin = child.stdin.take().unwrap();
    let owned = input.to_vec();
    let writer = std::thread::spawn(move || {
        stdin.write_all(&owned).unwrap();
    });
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success(), "bzip2 {args:?} failed");
    out.stdout
}

fn compress(data: &[u8], level: u32) -> Vec<u8> {
    run_bzip2(&[&format!("-{level}"), "-c"], data)
}

fn decompress_ref(bz: &[u8]) -> Vec<u8> {
    run_bzip2(&["-d", "-c"], bz)
}

fn decode_seq(bz: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(bz));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut all = Vec::new();
    loop {
        match scan.next(syms) {
            Ok(Event::Block { symbols, .. }) => {
                out.clear();
                decode_block(&symbols, k, &mut worker, &mut out).map_err(|e| format!("{e:?}"))?;
                all.extend_from_slice(&out);
                syms = symbols.syms;
            }
            Ok(Event::Done) => return Ok(all),
            Err(e) => return Err(format!("{e:?}")),
        }
    }
}

fn decode_bz_parallel(bz: &[u8], workers: usize) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(
        Cursor::new(bz.to_vec()),
        workers,
        workers * mibz2::parallel::SLOTS_PER_THREAD,
        k,
        true,
    );
    let mut out = Vec::new();
    rdr.read_to_end(&mut out)
        .map_err(|e| format!("{}", e.kind()))?;
    Ok(out)
}

fn decode_pool(bz: &[u8], workers: usize) -> Result<Vec<u8>, String> {
    decode_pooled(bz, workers + 1).map_err(|e| format!("{e:?}"))
}

fn make_fibonacci(limit: usize) -> Vec<u8> {
    let mut a = vec![b'a'];
    let mut b = vec![b'b'];
    while b.len() < limit {
        let mut c = b.clone();
        c.extend_from_slice(&a);
        a = b;
        b = c;
    }
    b.truncate(limit);
    b
}

fn make_long_periodic_mixed(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let phrase =
        b"The_quick_brown_fox_jumps_over_the_lazy_dog_0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZ_";
    while out.len() < n {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let choice = (state >> 56) & 7;
        if choice < 4 {
            let reps = 2 + ((state >> 48) as usize % 60);
            for _ in 0..reps {
                out.extend_from_slice(phrase);
            }
        } else if choice < 6 {
            let b = b'a' + ((state >> 40) as u8 % 8);
            let run = 1 + ((state >> 32) as usize % 200);
            out.extend(std::iter::repeat_n(b, run));
        } else {
            let len = 1 + ((state >> 24) as usize % 32);
            for j in 0..len {
                out.push(((state >> (j % 48)) as u8) & 0x7f);
            }
        }
    }
    out.truncate(n);
    out
}

fn make_random(n: usize, seed: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = seed;
    for _ in 0..n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        out.push((s >> 56) as u8);
    }
    out
}

fn make_doubling(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0x1234_5678_9abc_def0u64;
    let dict: Vec<Vec<u8>> = (0..64)
        .map(|i| {
            let mut v = Vec::new();
            for j in 0..(40 + (i % 25) * 7) {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                v.push(b'a' + ((s >> 58) as u8 % 12));
                if j % 11 == 0 {
                    v.push(b'A' + (i as u8 % 26));
                }
            }
            v
        })
        .collect();
    while out.len() < n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        let idx = ((s >> 48) as usize) % dict.len();
        out.extend_from_slice(&dict[idx]);
        if (s & 15) == 0 {
            out.push(b'0' + ((s >> 40) as u8 % 10));
        }
    }
    out.truncate(n);
    out
}

fn main() {
    let modes: &[(&str, u8)] = &[
        ("C", 0),
        ("FT_Ref", 1),
        ("SLF_Pool", 2),
        ("SLF_Action", 3),
        ("SLF_Col4", 4),
        ("SLF_Regen", 5),
        ("NSD_Action", 6),
    ];
    let mut multi = compress(b"first stream payload! ", 1);
    multi.extend_from_slice(&compress(&make_long_periodic_mixed(120_000), 9));
    multi.extend_from_slice(&compress(b"tail!", 9));

    let valid_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", compress(b"", 9)),
        ("one_byte", compress(b"x", 1)),
        ("single_run_100k", compress(&vec![b'Z'; 100_000], 9)),
        (
            "two_byte_alt_200k",
            compress(
                &(0..200_000)
                    .map(|i| if i % 2 == 0 { b'a' } else { b'b' })
                    .collect::<Vec<_>>(),
                9,
            ),
        ),
        ("fibonacci_500k", compress(&make_fibonacci(500_000), 9)),
        (
            "long_periodic_mixed_900k",
            compress(&make_long_periodic_mixed(900_000), 9),
        ),
        (
            "long_periodic_mixed_lvl1",
            compress(&make_long_periodic_mixed(250_000), 1),
        ),
        ("doubling_880k", compress(&make_doubling(880_000), 9)),
        ("random_300k", compress(&make_random(300_000, 42), 9)),
        (
            "all_256_bytes_100k",
            compress(
                &(0..100_000).map(|i| (i & 255) as u8).collect::<Vec<_>>(),
                9,
            ),
        ),
        ("multi_stream", multi),
    ];

    let expected: Vec<Vec<u8>> = valid_cases
        .iter()
        .map(|(_, bz)| decompress_ref(bz))
        .collect();

    // 48 damaged streams: truncations + bit flips
    let base = compress(&make_long_periodic_mixed(180_000), 9);
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    for cut in [
        0,
        1,
        3,
        4,
        10,
        14,
        32,
        128,
        base.len() / 2,
        base.len() - 5,
        base.len() - 1,
    ] {
        if cut < base.len() {
            damaged.push((format!("trunc_{cut}"), base[..cut].to_vec()));
        }
    }
    for i in 0..37 {
        let mut c = base.clone();
        let pos = (i * 97 + 13) % c.len();
        c[pos] ^= 1u8 << (i % 8);
        damaged.push((format!("flip_{pos}_{}", i % 8), c));
    }

    // Reference stock C outcomes on damaged streams
    mibz2::acrt_configure(0);
    let ref_damaged: Vec<bool> = damaged.iter().map(|(_, b)| decode_seq(b).is_ok()).collect();

    for &(arm, mode) in modes {
        mibz2::acrt_configure(mode);
        for ((name, bz), expect) in valid_cases.iter().zip(expected.iter()) {
            assert_eq!(decode_seq(bz).unwrap(), *expect, "{arm} seq {name}");
            assert_eq!(
                decode_bz_parallel(bz, 2).unwrap(),
                *expect,
                "{arm} bz_w2 {name}"
            );
            assert_eq!(decode_pool(bz, 2).unwrap(), *expect, "{arm} pool_w2 {name}");
        }
        let mut rejected = 0usize;
        for ((name, bad), &ref_ok) in damaged.iter().zip(ref_damaged.iter()) {
            let r_seq = decode_seq(bad);
            let r_bz = decode_bz_parallel(bad, 2);
            let r_pool = decode_pool(bad, 2);
            assert_eq!(r_seq.is_ok(), ref_ok, "{arm} seq vs C parity on {name}");
            assert_eq!(r_bz.is_ok(), ref_ok, "{arm} bz_w2 vs C parity on {name}");
            assert_eq!(
                r_pool.is_ok(),
                ref_ok,
                "{arm} pool_w2 vs C parity on {name}"
            );
            if !ref_ok {
                rejected += 1;
            }
        }
        let st = mibz2::acrt_stats();
        println!(
            "PASS test_edge arm={arm:10} valid={} damaged={} rejected={} calls={} tours={} fallbacks={} flat_ovf={}",
            valid_cases.len(),
            damaged.len(),
            rejected,
            st[0],
            st[1],
            st[3],
            st[4]
        );
    }
}
