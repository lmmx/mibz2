//! Exhaustive correctness, malformed-input, LONG-boundary, slab-crossing, and overflow-fallback
//! tests for each compile-time specialized arm (`#![forbid(unsafe_code)]`).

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
    let flag = format!("-{level}");
    run_bzip2(&[&flag, "-c"], data)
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

fn make_doubling_overflow_candidate(n: usize) -> Vec<u8> {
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
    let mut valid_cases: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();
    for (name, raw, level) in [
        ("empty", Vec::new(), 9),
        ("one_byte", vec![b'X'], 9),
        ("single_run_100k", vec![b'A'; 100_000], 9),
        ("alternating_100k", b"AB".repeat(50_000), 9),
        ("fibonacci_500k", make_fibonacci(500_000), 9),
        ("periodic_mixed_l1", make_long_periodic_mixed(250_000), 1),
        ("periodic_mixed_l9", make_long_periodic_mixed(880_000), 9),
        (
            "doubling_880k",
            make_doubling_overflow_candidate(880_000),
            9,
        ),
        ("random_300k", make_random(300_000, 0xCAFE_BABE), 9),
        (
            "all_256_bytes",
            (0..=255u8).cycle().take(262_144).collect(),
            9,
        ),
    ] {
        let bz = compress(&raw, level);
        valid_cases.push((name, raw, bz));
    }
    // Multi-stream concatenation
    {
        let mut raw = Vec::new();
        let mut bz = Vec::new();
        for idx in [1usize, 5, 8] {
            raw.extend_from_slice(&valid_cases[idx].1);
            bz.extend_from_slice(&valid_cases[idx].2);
        }
        valid_cases.push(("multistream", raw, bz));
    }

    #[cfg(overlay)]
    mibz2::bounded_reset_stats();

    for (name, raw, bz) in &valid_cases {
        let r_seq = decode_seq(bz).unwrap_or_else(|e| panic!("seq failed on {name}: {e}"));
        assert_eq!(&r_seq, raw, "seq mismatch on {name}");
        let r_bz =
            decode_bz_parallel(bz, 2).unwrap_or_else(|e| panic!("bz_w2 failed on {name}: {e}"));
        assert_eq!(&r_bz, raw, "bz_w2 mismatch on {name}");
        let r_pool = decode_pool(bz, 2).unwrap_or_else(|e| panic!("pool_w2 failed on {name}: {e}"));
        assert_eq!(&r_pool, raw, "pool_w2 mismatch on {name}");
    }

    // Damaged / truncated / bit-flipped streams (45 cases)
    let base_bz = &valid_cases[6].2; // periodic_mixed_l9
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    for cut in [
        0,
        1,
        3,
        4,
        10,
        15,
        32,
        64,
        128,
        512,
        2048,
        base_bz.len() / 2,
        base_bz.len() - 5,
        base_bz.len() - 1,
    ] {
        if cut < base_bz.len() {
            damaged.push((format!("trunc_{cut}"), base_bz[..cut].to_vec()));
        }
    }
    for i in 0..31usize {
        let mut flipped = base_bz.clone();
        let pos = 4 + (i * (base_bz.len() - 8) / 31);
        flipped[pos] ^= 1 << (i % 8);
        damaged.push((format!("flip_{pos}"), flipped));
    }

    let mut errs = 0usize;
    for (name, bad_bz) in &damaged {
        let r1 = decode_seq(bad_bz);
        let r2 = decode_bz_parallel(bad_bz, 2);
        let r3 = decode_pool(bad_bz, 2);
        assert!(r1.is_err(), "seq accepted damaged stream {name}");
        assert!(r2.is_err(), "bz_w2 accepted damaged stream {name}");
        assert!(r3.is_err(), "pool_w2 accepted damaged stream {name}");
        errs += 1;
    }

    #[cfg(overlay)]
    let st = mibz2::bounded_stats();
    #[cfg(not(overlay))]
    let st = [0u64; 12];

    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) open={} overflows={} tours={} lanes={} fallback={}",
        valid_cases.len(),
        damaged.len(),
        errs,
        st[0],
        st[1],
        st[2],
        st[3],
        st[4]
    );
}
