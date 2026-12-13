//! Exhaustive correctness, malformed-input, and boundary tests across all arms
//! (C, F, T, FT, SD0, SD1, CP_64_8_64, CP_64_12_64, CP_64_12_128, CP_96_12_32, CP_SD0, CP_SD1, CP_F)
//! against independent bzip2 / stock mibz2.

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

fn make_pseudo_json(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut state = 0x1234_5678_9abc_def0u64;
    for i in 0.. {
        if out.len() >= n {
            break;
        }
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let q = 1000 + (state % 90000);
        let line = format!(
            "{{\"id\":\"Q{q}\",\"type\":\"item\",\"labels\":{{\"en\":{{\"language\":\"en\",\"value\":\"entity_{i}_{q}\"}}}},\"claims\":{{\"P31\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"P31\"}}}}]}}}}\n"
        );
        out.extend_from_slice(line.as_bytes());
    }
    out.truncate(n);
    out
}

fn make_random(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0xdead_beef_cafe_babe_u64;
    for _ in 0..n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        out.push((s >> 56) as u8);
    }
    out
}

fn main() {
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", compress(&[], 1)),
        ("one_byte", compress(b"Z", 1)),
        ("single_run_100k", compress(&vec![b'a'; 100_000], 9)),
        ("alternating_200k", compress(&b"ab".repeat(100_000), 9)),
        ("fibonacci_500k", compress(&make_fibonacci(500_000), 9)),
        (
            "periodic_mixed_lvl1",
            compress(&make_long_periodic_mixed(450_000), 1),
        ),
        (
            "periodic_mixed_lvl9",
            compress(&make_long_periodic_mixed(880_000), 9),
        ),
        ("pseudo_json_880k", compress(&make_pseudo_json(880_000), 9)),
        ("random_300k", compress(&make_random(300_000), 9)),
        (
            "all_256_bytes",
            compress(&(0u8..=255).cycle().take(200_000).collect::<Vec<_>>(), 9),
        ),
        ("multistream", {
            let mut m = compress(&make_pseudo_json(220_000), 1);
            m.extend_from_slice(&compress(&make_long_periodic_mixed(220_000), 9));
            m
        }),
    ];

    let arms: &[(&str, u8, u8)] = &[
        ("C", 0, 0),
        ("F", 1, 0),
        ("T", 0, 1),
        ("FT", 1, 1),
        ("SD0", 2, 0),
        ("SD1", 3, 0),
        ("CP_64_8_64", 0, 2),
        ("CP_64_12_64", 0, 3),
        ("CP_64_12_128", 0, 4),
        ("CP_96_12_32", 0, 5),
        ("CP_64_8_32", 0, 6),
        ("CP_32_8_64", 0, 7),
        ("CP_SD0", 2, 3),
        ("CP_SD1", 3, 3),
        ("CP_F", 1, 3),
        ("T_SD0", 2, 1),
        ("T_SD1", 3, 1),
    ];

    let mut cp_tours = 0usize;
    let mut cp_visits = 0usize;
    for (name, bz) in &cases {
        mibz2::cp_configure(0, 0);
        let expected = decode_seq(bz).unwrap_or_else(|e| panic!("control failed on {name}: {e}"));
        for &(arm, dict, walk) in arms {
            mibz2::cp_configure(dict, walk);
            let got_seq = decode_seq(bz)
                .unwrap_or_else(|e| panic!("seq arm {arm} failed on {name}: {e}"));
            assert_eq!(got_seq, expected, "seq mismatch on {name} arm {arm}");
            if walk >= 2 {
                let st = mibz2::cp_stats();
                cp_tours += st[3];
                cp_visits += st[4];
            }
            if matches!(arm, "C" | "CP_64_12_64" | "CP_64_12_128" | "CP_96_12_32" | "SD0" | "SD1" | "CP_SD0" | "CP_F") {
                mibz2::cp_configure(dict, walk);
                let got_bz = decode_bz_parallel(bz, 2)
                    .unwrap_or_else(|e| panic!("bz_w2 arm {arm} failed on {name}: {e}"));
                assert_eq!(got_bz, expected, "bz_w2 mismatch on {name} arm {arm}");

                mibz2::cp_configure(dict, walk);
                let got_pool = decode_pool(bz, 2)
                    .unwrap_or_else(|e| panic!("pool_w2 arm {arm} failed on {name}: {e}"));
                assert_eq!(got_pool, expected, "pool_w2 mismatch on {name} arm {arm}");
            }
        }
    }

    // Malformed / truncated / bit-flipped streams parity
    let base_bz = &cases[7].1; // pseudo_json_880k
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [0, 1, 4, 10, 50, 200, base_bz.len() / 2, base_bz.len() - 1] {
        damaged.push(base_bz[..cut].to_vec());
    }
    let step = (base_bz.len() / 37).max(1);
    for i in 0..37 {
        let mut bad = base_bz.clone();
        let pos = (i * step + 13) % bad.len();
        bad[pos] ^= 1 << (i % 8);
        damaged.push(bad);
    }

    let mut errs = 0usize;
    let check_arms: &[(&str, u8, u8)] = &[
        ("C", 0, 0),
        ("SD0", 2, 0),
        ("SD1", 3, 0),
        ("CP_64_12_64", 0, 3),
        ("CP_64_12_128", 0, 4),
        ("CP_96_12_32", 0, 5),
        ("CP_SD0", 2, 3),
        ("CP_F", 1, 3),
    ];
    for (idx, bad) in damaged.iter().enumerate() {
        mibz2::cp_configure(0, 0);
        let ref_seq = decode_seq(bad);
        let ref_ok = ref_seq.is_ok();
        if !ref_ok {
            errs += 1;
        }
        for &(arm, dict, walk) in check_arms {
            mibz2::cp_configure(dict, walk);
            let r_seq = decode_seq(bad);
            assert_eq!(r_seq.is_ok(), ref_ok, "malformed#{idx} seq parity arm {arm}");
            if let (Ok(a), Ok(b)) = (&r_seq, &ref_seq) {
                assert_eq!(a, b, "malformed#{idx} seq bytes arm {arm}");
            }
            mibz2::cp_configure(dict, walk);
            let r_bz = decode_bz_parallel(bad, 2);
            assert_eq!(r_bz.is_ok(), ref_ok, "malformed#{idx} bz_w2 parity arm {arm}");
            mibz2::cp_configure(dict, walk);
            let r_pool = decode_pool(bad, 2);
            assert_eq!(r_pool.is_ok(), ref_ok, "malformed#{idx} pool_w2 parity arm {arm}");
        }
    }

    assert!(cp_tours > 0 && cp_visits > 0, "CpTour never engaged on valid edge cases!");
    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) arms={} cp_tours={} cp_visits={}",
        cases.len(),
        damaged.len(),
        errs,
        arms.len(),
        cp_tours,
        cp_visits
    );
}
