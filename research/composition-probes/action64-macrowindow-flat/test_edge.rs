//! Exhaustive correctness, malformed-input, boundary-length (7/8/15/16/17B), and multi-stream
//! parity tests across all Action64 + RegFlat7 + MacroWindow arms against independent bzip2.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    mw_consts::*,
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

fn make_boundary_words(n: usize) -> Vec<u8> {
    // Deliberately generates repeated words around exact Action64/inline boundaries: 6, 7, 8, 9, 15, 16, 17, 32 B
    let phrases: [&[u8]; 8] = [
        b"abcdef",
        b"1234567",
        b"ABCDEFGH",
        b"ninebytes",
        b"fifteen_bytes_x",
        b"sixteen_bytes_xy",
        b"seventeen_bytes_z",
        b"thirty_two_bytes_long_repeated!!",
    ];
    let mut out = Vec::with_capacity(n);
    let mut s = 0x517c_c1b7_2722_0a95u64;
    while out.len() < n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let p = phrases[(s >> 61) as usize];
        let reps = 1 + ((s >> 56) as usize % 25);
        for _ in 0..reps {
            out.extend_from_slice(p);
        }
        out.push(b'\n');
    }
    out.truncate(n);
    out
}

fn make_long_periodic_mixed(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let phrase = b"The_quick_brown_fox_jumps_over_the_lazy_dog_0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZ_";
    while out.len() < n {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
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

fn make_random(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0x1234_5678_9abc_def0u64;
    for _ in 0..n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
        out.push((s >> 56) as u8);
    }
    out
}

fn main() {
    let arms: &[(&str, u8, u8)] = &[
        ("C", DICT_STOCK, WALK_LANES),
        ("FT", DICT_FLAT, WALK_TOUR),
        ("SA_L", DICT_STOCK_A64, WALK_LANES),
        ("R0_L", DICT_REGFLAT0, WALK_LANES),
        ("R1_L", DICT_REGFLAT1, WALK_LANES),
        ("S_MW1024", DICT_STOCK, WALK_MW1024),
        ("R0_MW512", DICT_REGFLAT0, WALK_MW512),
        ("R0_MW1024", DICT_REGFLAT0, WALK_MW1024),
        ("R0_MW2048", DICT_REGFLAT0, WALK_MW2048),
        ("R0_MW4096", DICT_REGFLAT0, WALK_MW4096),
        ("R0_MW1024A32", DICT_REGFLAT0, WALK_MW1024_A32),
        ("R0_MW2048A32", DICT_REGFLAT0, WALK_MW2048_A32),
        ("R0_MW1024S2K", DICT_REGFLAT0, WALK_MW1024_A32_S2K),
        ("R1_MW2048", DICT_REGFLAT1, WALK_MW2048),
        ("R0_T", DICT_REGFLAT0, WALK_TOUR),
        ("R1_T", DICT_REGFLAT1, WALK_TOUR),
    ];

    let mut cases: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();
    let add = |cases: &mut Vec<(&str, Vec<u8>, Vec<u8>)>, name: &'static str, raw: Vec<u8>, lvl: u32| {
        let bz = compress(&raw, lvl);
        cases.push((name, raw, bz));
    };
    add(&mut cases, "empty", vec![], 9);
    add(&mut cases, "one_byte", vec![b'X'], 9);
    add(&mut cases, "single_run_100k", vec![b'A'; 100_000], 9);
    add(&mut cases, "alternating_100k", (0..100_000).map(|i| if i % 2 == 0 { b'a' } else { b'b' }).collect(), 9);
    add(&mut cases, "fibonacci_500k", make_fibonacci(500_000), 9);
    add(&mut cases, "boundary_words_400k_l9", make_boundary_words(400_000), 9);
    add(&mut cases, "long_mixed_400k_l9", make_long_periodic_mixed(400_000), 9);
    add(&mut cases, "long_mixed_350k_l1", make_long_periodic_mixed(350_000), 1);
    add(&mut cases, "random_250k", make_random(250_000), 9);
    let all256: Vec<u8> = (0..65_536).map(|i| (i & 0xff) as u8).collect();
    add(&mut cases, "all_256_bytes", all256, 9);
    let mut multi_raw = make_boundary_words(120_000);
    let mut multi_bz = compress(&multi_raw, 1);
    let part2 = make_long_periodic_mixed(120_000);
    multi_bz.extend_from_slice(&compress(&part2, 9));
    multi_raw.extend_from_slice(&part2);
    cases.push(("multistream", multi_raw, multi_bz));

    let mut regflat_hits = 0usize;
    let mut mw_hits = 0usize;
    let mut lanes_a64_hits = 0usize;
    let mut tour_hits = 0usize;

    for (name, raw, bz) in &cases {
        for &(arm, dict, walk) in arms {
            mibz2::mw_configure(dict, walk);
            let s = decode_seq(bz).unwrap_or_else(|e| panic!("{name}/{arm}/seq failed: {e}"));
            assert_eq!(&s, raw, "{name}/{arm}/seq byte mismatch");
            let st = mibz2::mw_stats();
            if dict == DICT_REGFLAT0 || dict == DICT_REGFLAT1 {
                regflat_hits += st[1];
                if walk == WALK_LANES {
                    lanes_a64_hits += st[5];
                } else if walk == WALK_TOUR {
                    tour_hits += st[3];
                } else {
                    mw_hits += st[4];
                }
            }
            let p = decode_bz_parallel(bz, 2).unwrap_or_else(|e| panic!("{name}/{arm}/bz_w2 failed: {e}"));
            assert_eq!(&p, raw, "{name}/{arm}/bz_w2 byte mismatch");
            let pl = decode_pool(bz, 2).unwrap_or_else(|e| panic!("{name}/{arm}/pool_w2 failed: {e}"));
            assert_eq!(&pl, raw, "{name}/{arm}/pool_w2 byte mismatch");
        }
    }

    assert!(regflat_hits > 0 && mw_hits > 0 && lanes_a64_hits > 0 && tour_hits > 0,
        "expected all new paths to engage: regflat={regflat_hits} mw={mw_hits} lanes_a64={lanes_a64_hits} tour={tour_hits}");

    // Damaged/malformed stream parity across all arms
    let base = &cases[5].2; // boundary_words_400k_l9
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [0, 1, 3, 4, 10, 14, base.len() / 4, base.len() / 2, base.len() - 1] {
        damaged.push(base[..cut.min(base.len())].to_vec());
    }
    for i in 0..36 {
        let mut v = base.clone();
        let idx = (i * 997 + 15) % v.len();
        v[idx] ^= 1 << (i % 8);
        damaged.push(v);
    }

    let mut errs = 0usize;
    for (di, bad) in damaged.iter().enumerate() {
        mibz2::mw_configure(DICT_STOCK, WALK_LANES);
        let ref_seq = decode_seq(bad).is_ok();
        let ref_bz = decode_bz_parallel(bad, 2).is_ok();
        let ref_pool = decode_pool(bad, 2).is_ok();
        assert_eq!(ref_seq, ref_bz, "ref damaged#{di} seq vs bz_w2");
        assert_eq!(ref_seq, ref_pool, "ref damaged#{di} seq vs pool_w2");
        if !ref_seq {
            errs += 1;
        }
        for &(arm, dict, walk) in &arms[1..] {
            mibz2::mw_configure(dict, walk);
            assert_eq!(decode_seq(bad).is_ok(), ref_seq, "damaged#{di}/{arm}/seq parity");
            assert_eq!(decode_bz_parallel(bad, 2).is_ok(), ref_bz, "damaged#{di}/{arm}/bz_w2 parity");
            assert_eq!(decode_pool(bad, 2).is_ok(), ref_pool, "damaged#{di}/{arm}/pool_w2 parity");
        }
    }

    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) arms={} regflat_hits={} lanes_a64_hits={} mw_hits={} tour_hits={}",
        cases.len(),
        damaged.len(),
        errs,
        arms.len(),
        regflat_hits,
        lanes_a64_hits,
        mw_hits,
        tour_hits,
    );
}
