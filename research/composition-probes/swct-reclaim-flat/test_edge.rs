//! Exhaustive correctness, malformed-input, tight-cap compaction, SWCT fallback, and
//! ActionSplit boundary tests across all arms against independent bzip2 / stock control `C`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, ProbeArm, Scratch,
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

fn make_doubling_candidate(n: usize) -> Vec<u8> {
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
    let all_arms = [
        ProbeArm::C,
        ProbeArm::FT,
        ProbeArm::T,
        ProbeArm::R,
        ProbeArm::S32,
        ProbeArm::S64,
        ProbeArm::RS32,
        ProbeArm::RS64,
        ProbeArm::RSA32,
        ProbeArm::RSA64,
    ];

    // 1. Valid synthetic corpus covering all Open/fallback/spiral/LONG/boundary regimes
    let valid_cases: Vec<(&str, Vec<u8>, Vec<u8>)> = vec![
        ("empty", vec![], compress(&[], 9)),
        ("one_byte", vec![b'X'], compress(&[b'X'], 9)),
        ("single_run_200k", vec![b'A'; 200_000], compress(&vec![b'A'; 200_000], 9)),
        (
            "alternating_100k",
            (0..100_000).map(|i| if i % 2 == 0 { b'a' } else { b'b' }).collect::<Vec<_>>(),
            compress(
                &(0..100_000).map(|i| if i % 2 == 0 { b'a' } else { b'b' }).collect::<Vec<_>>(),
                9,
            ),
        ),
        ("fib_500k", make_fibonacci(500_000), compress(&make_fibonacci(500_000), 9)),
        (
            "periodic_mixed_l1",
            make_long_periodic_mixed(350_000),
            compress(&make_long_periodic_mixed(350_000), 1),
        ),
        (
            "periodic_mixed_l9",
            make_long_periodic_mixed(880_000),
            compress(&make_long_periodic_mixed(880_000), 9),
        ),
        (
            "doubling_880k",
            make_doubling_candidate(880_000),
            compress(&make_doubling_candidate(880_000), 9),
        ),
        ("random_300k", make_random(300_000, 42), compress(&make_random(300_000, 42), 9)),
        (
            "all_256_bytes",
            (0..65_536).map(|i| (i & 255) as u8).collect::<Vec<_>>(),
            compress(&(0..65_536).map(|i| (i & 255) as u8).collect::<Vec<_>>(), 9),
        ),
        (
            "multi_stream",
            {
                let mut v = make_long_periodic_mixed(120_000);
                v.extend_from_slice(&make_doubling_candidate(120_000));
                v
            },
            {
                let mut bz = compress(&make_long_periodic_mixed(120_000), 9);
                bz.extend_from_slice(&compress(&make_doubling_candidate(120_000), 9));
                bz
            },
        ),
    ];

    for (name, raw, bz) in &valid_cases {
        for &arm in &all_arms {
            mibz2::probe_configure(arm, 1 << 17, 192);
            let s = decode_seq(bz).unwrap_or_else(|e| panic!("{name} {arm:?} seq err: {e}"));
            assert_eq!(s, *raw, "{name} {arm:?} seq mismatch");

            mibz2::probe_configure(arm, 1 << 17, 192);
            let p = decode_bz_parallel(bz, 2)
                .unwrap_or_else(|e| panic!("{name} {arm:?} bz_w2 err: {e}"));
            assert_eq!(p, *raw, "{name} {arm:?} bz_w2 mismatch");

            mibz2::probe_configure(arm, 1 << 17, 192);
            let pl = decode_pool(bz, 2)
                .unwrap_or_else(|e| panic!("{name} {arm:?} pool_w2 err: {e}"));
            assert_eq!(pl, *raw, "{name} {arm:?} pool_w2 mismatch");
        }
    }

    // 2. Forced tight-cap RC-Flat compaction & fallback stress tests + tight SWCT fallback stress
    let stress_cases = [&valid_cases[5], &valid_cases[6], &valid_cases[7]];
    let mut forced_swct_fallbacks = 0u64;
    let mut forced_rc_overflows = 0u64;
    for (name, raw, bz) in stress_cases {
        for cap in [4096usize, 8192, 16384, 32768] {
            for &arm in &[ProbeArm::R, ProbeArm::RS64, ProbeArm::RSA64] {
                mibz2::probe_configure(arm, cap, 192);
                let s = decode_seq(bz)
                    .unwrap_or_else(|e| panic!("stress rc_cap={cap} {name} {arm:?} err: {e}"));
                assert_eq!(s, *raw, "stress rc_cap={cap} {name} {arm:?} mismatch");
                forced_rc_overflows += mibz2::probe_stats()[2];
            }
        }
        for max_pages in [2usize, 4, 8] {
            for &arm in &[ProbeArm::S32, ProbeArm::S64, ProbeArm::RSA32, ProbeArm::RSA64] {
                mibz2::probe_configure(arm, 1 << 17, max_pages);
                let s = decode_seq(bz)
                    .unwrap_or_else(|e| panic!("stress swct_pg={max_pages} {name} {arm:?} err: {e}"));
                assert_eq!(s, *raw, "stress swct_pg={max_pages} {name} {arm:?} mismatch");
                forced_swct_fallbacks += mibz2::probe_stats()[4];
            }
        }
    }
    assert!(
        forced_swct_fallbacks > 0,
        "tight SWCT max_pages stress test must exercise SWCT fallback path!"
    );

    // 3. Malformed / truncated / bit-flipped / corrupted-CRC parity vs Control `C`
    let base_bz = &valid_cases[6].2; // periodic_mixed_l9
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    // 15 truncations
    for k in [0, 1, 2, 3, 4, 5, 10, 15, 20, 50, 100, 500, 2000, base_bz.len() / 2, base_bz.len() - 1] {
        if k < base_bz.len() {
            damaged.push(base_bz[..k].to_vec());
        }
    }
    // 30 bit flips across header, CRC, huffman, payload, and trailer
    let step = (base_bz.len() / 31).max(1);
    for i in 0..30 {
        let idx = (i * step + 7).min(base_bz.len() - 1);
        let mut bad = base_bz.clone();
        bad[idx] ^= 1u8 << (i % 8);
        damaged.push(bad);
    }

    let mut errs = 0usize;
    for (di, bad) in damaged.iter().enumerate() {
        mibz2::probe_configure(ProbeArm::C, 1 << 17, 192);
        let ref_seq = decode_seq(bad);
        let ref_bz = decode_bz_parallel(bad, 2);
        let ref_pl = decode_pool(bad, 2);
        if ref_seq.is_err() {
            errs += 1;
        }
        for &arm in &[ProbeArm::FT, ProbeArm::R, ProbeArm::S64, ProbeArm::RS64, ProbeArm::RSA32, ProbeArm::RSA64] {
            mibz2::probe_configure(arm, 1 << 17, 192);
            let got_seq = decode_seq(bad);
            assert_eq!(
                got_seq.is_ok(),
                ref_seq.is_ok(),
                "damaged[{di}] {arm:?} seq Ok/Err parity mismatch"
            );
            if let (Ok(a), Ok(b)) = (&got_seq, &ref_seq) {
                assert_eq!(a, b, "damaged[{di}] {arm:?} seq Ok bytes mismatch");
            }

            mibz2::probe_configure(arm, 1 << 17, 192);
            let got_bz = decode_bz_parallel(bad, 2);
            assert_eq!(
                got_bz.is_ok(),
                ref_bz.is_ok(),
                "damaged[{di}] {arm:?} bz_w2 Ok/Err parity mismatch"
            );

            mibz2::probe_configure(arm, 1 << 17, 192);
            let got_pl = decode_pool(bad, 2);
            assert_eq!(
                got_pl.is_ok(),
                ref_pl.is_ok(),
                "damaged[{di}] {arm:?} pool_w2 Ok/Err parity mismatch"
            );
        }
    }

    println!(
        "PASS test_edge: valid={} arms={} damaged={} (errs={}) forced_swct_fb={} forced_rc_ovf={}",
        valid_cases.len(),
        all_arms.len(),
        damaged.len(),
        errs,
        forced_swct_fallbacks,
        forced_rc_overflows
    );
}
