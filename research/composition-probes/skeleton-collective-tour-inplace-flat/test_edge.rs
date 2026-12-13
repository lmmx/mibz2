//! Exhaustive edge-case, spiral, LONG-boundary, and 45-stream malformed-input parity test suite
//! across all arms of the probe overlay (`#![forbid(unsafe_code)]`).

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

fn make_doubling_text(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0x1234_5678_9abc_def0u64;
    let dict: [&[u8]; 8] = [
        b"{\"id\":\"Q",
        b"\",\"type\":\"item\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"",
        b"\"}},\"descriptions\":{\"en\":{\"language\":\"en\",\"value\":\"",
        b"\"}},\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"property\":\"P31\"}}]}}\n",
        b"Wikipedia_Article_Entity_",
        b"0123456789abcdef",
        b"common_suffix_pattern_xyz_",
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ];
    while out.len() < n {
        s = s.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
        let idx = ((s >> 40) as usize) & 7;
        out.extend_from_slice(dict[idx]);
        let num = (s >> 16) & 0xFFFF;
        out.extend_from_slice(format!("{num}").as_bytes());
    }
    out.truncate(n);
    out
}

fn make_random(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0xdead_beef_cafe_babeu64;
    for _ in 0..n {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        out.push(s as u8);
    }
    out
}

fn main() {
    let valid_cases: Vec<(&str, Vec<u8>, u32)> = vec![
        ("empty", vec![], 9),
        ("one_byte", vec![b'X'], 9),
        ("single_run_50k", vec![b'A'; 50_000], 9),
        (
            "alternating_100k",
            (0..100_000)
                .map(|i| if i % 2 == 0 { b'a' } else { b'b' })
                .collect(),
            9,
        ),
        ("fibonacci_500k", make_fibonacci(500_000), 9),
        ("periodic_l1", make_long_periodic_mixed(400_000), 1),
        ("periodic_l9", make_long_periodic_mixed(850_000), 9),
        ("doubling_880k", make_doubling_text(880_000), 9),
        ("random_300k", make_random(300_000), 9),
        (
            "all_256_bytes",
            (0..256 * 200).map(|i| (i % 256) as u8).collect(),
            9,
        ),
    ];

    let mut bz_cases: Vec<(String, Vec<u8>, Vec<u8>)> = Vec::new();
    for (name, raw, lvl) in &valid_cases {
        let bz = compress(raw, *lvl);
        bz_cases.push(((*name).to_string(), raw.clone(), bz));
    }
    let mut multi_raw = Vec::new();
    let mut multi_bz = Vec::new();
    for idx in [2, 6, 7] {
        multi_raw.extend_from_slice(&bz_cases[idx].1);
        multi_bz.extend_from_slice(&bz_cases[idx].2);
    }
    bz_cases.push(("multi_stream".to_string(), multi_raw, multi_bz));

    let base_bz = &bz_cases[7].2;
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for frac in [0, 1, 2, 5, 10, 25, 50, 75, 95, 99] {
        let cut = (base_bz.len() * frac) / 100;
        damaged.push(base_bz[..cut.min(base_bz.len().saturating_sub(1))].to_vec());
    }
    let stride = (base_bz.len() / 35).max(1);
    for i in 0..35 {
        let pos = (i * stride + 3).min(base_bz.len() - 1);
        let mut bad = base_bz.clone();
        bad[pos] ^= 1 << (i % 8);
        damaged.push(bad);
    }

    let modes: &[(&str, u8, u8, usize)] = &[
        ("C", 0, 0, 0),
        ("FT", 1, 1, 0),
        ("IPF_Bare_Tour", 2, 1, 0),
        ("F_IPF_Lanes", 3, 0, 0),
        ("T_IPF", 3, 1, 0),
        ("T_IPF_Act", 4, 1, 0),
        ("SKD_Stock", 0, 2, 0),
        ("SKW_Stock", 0, 3, 0),
        ("SKD_IPF", 3, 2, 0),
        ("SKW_IPF", 3, 3, 0),
        ("SKW_Act", 4, 3, 0),
        ("HYB_L2_Lanes", 3, 4, 65536),
    ];

    for &(mname, fm, wm, cut) in modes {
        mibz2::skel_configure(fm, wm, cut);
        for (name, raw, bz) in &bz_cases {
            let r_seq = decode_seq(bz)
                .unwrap_or_else(|e| panic!("{mname} seq failed on {name}: {e}"));
            assert_eq!(&r_seq, raw, "{mname} seq mismatch on {name}");
            let r_bz = decode_bz_parallel(bz, 2)
                .unwrap_or_else(|e| panic!("{mname} bz_w2 failed on {name}: {e}"));
            assert_eq!(&r_bz, raw, "{mname} bz_w2 mismatch on {name}");
            let r_pool = decode_pool(bz, 2)
                .unwrap_or_else(|e| panic!("{mname} pool_w2 failed on {name}: {e}"));
            assert_eq!(&r_pool, raw, "{mname} pool_w2 mismatch on {name}");
        }
        let mut errs = 0usize;
        for (idx, bad) in damaged.iter().enumerate() {
            let e_seq = decode_seq(bad);
            let e_bz = decode_bz_parallel(bad, 2);
            let e_pool = decode_pool(bad, 2);
            assert_eq!(e_seq.is_ok(), e_bz.is_ok(), "{mname} damaged[{idx}] seq vs bz");
            assert_eq!(e_seq.is_ok(), e_pool.is_ok(), "{mname} damaged[{idx}] seq vs pool");
            if let (Ok(a), Ok(b), Ok(c)) = (&e_seq, &e_bz, &e_pool) {
                assert_eq!(a, b);
                assert_eq!(a, c);
            } else {
                errs += 1;
            }
        }
        let st = mibz2::skel_stats();
        println!(
            "PASS {mname:14s}: valid={} damaged={} (errs={}) calls={} flat={} ovf={} tours={} skel={} lanes={} fb={}",
            bz_cases.len(),
            damaged.len(),
            errs,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6],
        );
    }
    println!("ALL_EDGE_TESTS_PASSED ({} modes)", modes.len());
}
