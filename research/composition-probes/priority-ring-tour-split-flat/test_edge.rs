//! Exhaustive correctness, edge-case, forced-eviction, and malformed-input parity tests
//! across all PriorityRingTour + SplitFlat arms against independent bzip2 and stock mibz2.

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

fn make_high_m_eviction_stress(n: usize) -> Vec<u8> {
    // High retained-row density (large m ~ 150k-250k) designed to force evictions & regenerations
    // under tight 64 KiB and 128 KiB ring caps!
    let mut out = Vec::with_capacity(n);
    let mut s = 0xCAFE_BABE_1234_5678u64;
    let tokens: [&[u8]; 16] = [
        b"{\"id\":\"Q",
        b"\",\"type\":\"item\",\"labels\":",
        b"{\"en\":{\"language\":\"en\",\"value\":\"",
        b"\"}},\"descriptions\":{",
        b"\"claims\":{\"P31\":[{\"mainsnak\":",
        b"\"snaktype\":\"value\",\"property\":\"P",
        b"\",\"datavalue\":{\"value\":{\"entity-type\":\"item\",\"numeric-id\":",
        b"},\"type\":\"wikibase-entityid\"}}]}",
        b"0123456789",
        b"abcdefghij",
        b"ABCDEFGHIJ",
        b"_separator_",
        b"   \n  ",
        b"true,false,null,",
        b"[[[value]]]",
        b"end_record\n",
    ];
    while out.len() < n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let idx = ((s >> 56) as usize) & 15;
        out.extend_from_slice(tokens[idx]);
        if (s & 3) == 0 {
            let ch = b'0' + (((s >> 40) as u8) % 10);
            let ch2 = b'a' + (((s >> 32) as u8) % 26);
            out.push(ch);
            out.push(ch2);
        }
    }
    out.truncate(n);
    out
}

fn main() {
    let valid_cases: Vec<(&str, Vec<u8>, u32)> = vec![
        ("empty", vec![], 9),
        ("one_byte", vec![b'X'], 9),
        ("single_run_100k", vec![b'A'; 100_000], 9),
        ("alternating_100k", (0..100_000).map(|i| if i & 1 == 0 { b'a' } else { b'b' }).collect(), 9),
        ("all_256_bytes_x200", (0..51_200).map(|i| (i & 255) as u8).collect(), 9),
        ("fibonacci_500k", make_fibonacci(500_000), 9),
        ("periodic_mixed_l1", make_long_periodic_mixed(220_000), 1),
        ("periodic_mixed_l9", make_long_periodic_mixed(880_000), 9),
        ("random_300k", make_random(300_000, 42), 9),
        ("high_m_evict_stress_850k", make_high_m_eviction_stress(850_000), 9),
    ];

    let mut compressed: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();
    for (name, raw, lvl) in valid_cases {
        let bz = compress(&raw, lvl);
        compressed.push((name, raw, bz));
    }
    // Multi-stream concatenation
    let mut multi_raw = Vec::new();
    let mut multi_bz = Vec::new();
    for idx in [1, 5, 7, 9] {
        multi_raw.extend_from_slice(&compressed[idx].1);
        multi_bz.extend_from_slice(&compressed[idx].2);
    }
    compressed.push(("multi_stream", multi_raw, multi_bz));

    // Damaged / truncated / corrupt streams
    let base_bz = compressed[9].2.clone();
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    for frac in [1usize, 5, 10, 20, 35, 50, 65, 80, 90, 95, 99] {
        let cut = (base_bz.len() * frac / 100).max(1).min(base_bz.len() - 1);
        damaged.push((format!("trunc_{frac}pct"), base_bz[..cut].to_vec()));
    }
    for pos_frac in [1usize, 3, 7, 15, 25, 40, 55, 70, 85, 95, 99] {
        let mut bad = base_bz.clone();
        let idx = (bad.len() * pos_frac / 100).min(bad.len() - 1);
        bad[idx] ^= 0xFF;
        damaged.push((format!("flip_ff_{pos_frac}pct"), bad));
    }
    for bit in 0..16usize {
        let mut bad = base_bz.clone();
        let idx = 20 + bit * (bad.len() / 20);
        if idx < bad.len() {
            bad[idx] ^= 1u8 << (bit & 7);
            damaged.push((format!("bitflip_{bit}"), bad));
        }
    }
    damaged.push(("garbage_header".into(), b"BZh9notvaliddata".to_vec()));
    damaged.push(("bad_magic".into(), b"XXXX1234567890".to_vec()));
    damaged.push(("trunc_4b".into(), base_bz[..4].to_vec()));
    damaged.push(("trunc_10b".into(), base_bz[..10].to_vec()));
    damaged.push(("trailing_junk".into(), {
        let mut v = base_bz.clone();
        v.extend_from_slice(b"JUNK");
        v
    }));
    damaged.push(("corrupt_crc_end".into(), {
        let mut v = base_bz.clone();
        let l = v.len();
        v[l - 2] ^= 0x01;
        v
    }));
    damaged.push(("corrupt_origptr".into(), {
        let mut v = base_bz.clone();
        if v.len() > 20 {
            v[15] ^= 0x55;
        }
        v
    }));

    // Baseline outcomes on stock (C = (0, 0))
    mibz2::pr_configure(0, 0);
    let mut expected_damaged_ok: Vec<(bool, bool, bool)> = Vec::new();
    for (name, bz) in &damaged {
        let r_seq = decode_seq(bz);
        let r_bz = decode_bz_parallel(bz, 2);
        let r_pool = decode_pool(bz, 2);
        assert_eq!(r_seq.is_ok(), r_bz.is_ok(), "baseline seq vs bz mismatch on {name}");
        assert_eq!(r_seq.is_ok(), r_pool.is_ok(), "baseline seq vs pool mismatch on {name}");
        expected_damaged_ok.push((r_seq.is_ok(), r_bz.is_ok(), r_pool.is_ok()));
    }

    let arms: [(&str, u8, u8); 12] = [
        ("C", 0, 0),
        ("FT", 1, 1),
        ("PR64", 2, 6),
        ("PR128", 2, 2),
        ("PR192", 2, 3),
        ("PR256", 2, 9),
        ("PR128_P12", 2, 4),
        ("PR128_TH", 2, 5),
        ("PR128_L6", 2, 7),
        ("PR128_L4", 2, 8),
        ("PR192_SF4", 3, 3),
        ("SF4_LANES", 3, 0),
    ];

    let mut total_evicted = 0u64;
    let mut total_regen = 0u64;
    let mut total_tours = 0u64;

    for &(arm, ind, walk) in &arms {
        mibz2::pr_configure(ind, walk);
        for (name, raw, bz) in &compressed {
            let o_seq = decode_seq(bz).unwrap_or_else(|e| panic!("{arm} seq failed on {name}: {e}"));
            assert_eq!(&o_seq, raw, "{arm} seq byte mismatch on {name}");
            let o_bz = decode_bz_parallel(bz, 2)
                .unwrap_or_else(|e| panic!("{arm} bz_w2 failed on {name}: {e}"));
            assert_eq!(&o_bz, raw, "{arm} bz_w2 byte mismatch on {name}");
            let o_pool = decode_pool(bz, 2)
                .unwrap_or_else(|e| panic!("{arm} pool_w2 failed on {name}: {e}"));
            assert_eq!(&o_pool, raw, "{arm} pool_w2 byte mismatch on {name}");
        }
        let st = mibz2::pr_stats();
        if arm == "PR64" {
            total_evicted += st[13];
            total_regen += st[14];
        }
        total_tours += st[1];

        for ((name, bz), &(e_seq, e_bz, e_pool)) in damaged.iter().zip(&expected_damaged_ok) {
            let r_seq = decode_seq(bz);
            let r_bz = decode_bz_parallel(bz, 2);
            let r_pool = decode_pool(bz, 2);
            assert_eq!(r_seq.is_ok(), e_seq, "{arm} seq damaged parity mismatch on {name}");
            assert_eq!(r_bz.is_ok(), e_bz, "{arm} bz_w2 damaged parity mismatch on {name}");
            assert_eq!(r_pool.is_ok(), e_pool, "{arm} pool_w2 damaged parity mismatch on {name}");
        }
    }

    let errs = expected_damaged_ok.iter().filter(|x| !x.0).count();
    println!(
        "PASS test_edge: arms={} valid={} damaged={} (errs={}) total_tours={} pr64_evicted={} pr64_regen_visits={}",
        arms.len(),
        compressed.len(),
        damaged.len(),
        errs,
        total_tours,
        total_evicted,
        total_regen
    );
}
