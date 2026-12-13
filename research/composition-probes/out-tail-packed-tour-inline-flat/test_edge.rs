//! Exhaustive correctness, malformed-input, overflow-fallback, and LONG-boundary tests
//! across all 11 overlay arms against independent bzip2 / stock mibz2.
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch, INDUCE_INLINE_SHORT, INDUCE_OUT_SCRATCH_FLAT,
    INDUCE_RANK_INLINE_SHORT, INDUCE_RANK_OUT_SCRATCH_FLAT, INDUCE_REF_FLAT, INDUCE_STOCK,
    WALK_OUT_FRONTIER, WALK_OUT_P12, WALK_OUT_U16, WALK_OUT_U16_V2, WALK_POOL_U16, WALK_REF_VEC,
    WALK_STOCK,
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
    let modes = [
        ("C", INDUCE_STOCK, WALK_STOCK),
        ("FT_REF", INDUCE_REF_FLAT, WALK_REF_VEC),
        ("OT_U16", INDUCE_STOCK, WALK_OUT_U16),
        ("OT_P12", INDUCE_STOCK, WALK_OUT_P12),
        ("OT_FR", INDUCE_STOCK, WALK_OUT_FRONTIER),
        ("IF_SH", INDUCE_INLINE_SHORT, WALK_STOCK),
        ("RK_IF_SH", INDUCE_RANK_INLINE_SHORT, WALK_STOCK),
        ("OT_U16_IF", INDUCE_INLINE_SHORT, WALK_OUT_U16),
        ("OT_P12_IF", INDUCE_INLINE_SHORT, WALK_OUT_P12),
        ("OT_U16_RKIF", INDUCE_RANK_INLINE_SHORT, WALK_OUT_U16),
        ("OT_P12_RKIF", INDUCE_RANK_INLINE_SHORT, WALK_OUT_P12),
        ("T_REF", INDUCE_STOCK, WALK_REF_VEC),
        ("OSF", INDUCE_OUT_SCRATCH_FLAT, WALK_STOCK),
        ("RK_OSF", INDUCE_RANK_OUT_SCRATCH_FLAT, WALK_STOCK),
        ("OT2_U16", INDUCE_STOCK, WALK_OUT_U16_V2),
        ("PL_U16", INDUCE_STOCK, WALK_POOL_U16),
        ("OT2_U16_OSF", INDUCE_OUT_SCRATCH_FLAT, WALK_OUT_U16_V2),
        (
            "OT2_U16_RKOSF",
            INDUCE_RANK_OUT_SCRATCH_FLAT,
            WALK_OUT_U16_V2,
        ),
        ("PL_U16_OSF", INDUCE_OUT_SCRATCH_FLAT, WALK_POOL_U16),
        ("PL_U16_RKOSF", INDUCE_RANK_OUT_SCRATCH_FLAT, WALK_POOL_U16),
    ];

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
        (
            "doubling_candidate_880k",
            compress(&make_doubling_candidate(880_000), 9),
        ),
        ("random_300k", compress(&make_random(300_000, 42), 9)),
        (
            "all_256_bytes_400k",
            compress(
                &(0..400_000)
                    .map(|i| ((i * 131 + (i / 257)) & 255) as u8)
                    .collect::<Vec<_>>(),
                5,
            ),
        ),
        ("multistream_mixed", {
            let mut m = compress(&make_long_periodic_mixed(200_000), 9);
            m.extend_from_slice(&compress(&make_fibonacci(150_000), 3));
            m.extend_from_slice(&compress(b"", 1));
            m.extend_from_slice(&compress(&make_random(120_000, 7), 9));
            m
        }),
    ];

    let mut ot_u16_tours = 0u64;
    let mut ot_p12_tours = 0u64;
    let mut ot_fr_tours = 0u64;
    let mut rk_visits = 0u64;

    for (name, bz) in &valid_cases {
        let gold = decompress_ref(bz);
        for &(mname, induce, walk) in &modes {
            mibz2::probe_configure(induce, walk);
            let got_seq =
                decode_seq(bz).unwrap_or_else(|e| panic!("{name}/{mname}/seq failed: {e}"));
            assert_eq!(got_seq, gold, "seq mismatch on {name}/{mname}");
            let st = mibz2::probe_stats();
            if mname == "OT_U16" {
                ot_u16_tours += st[2];
            } else if mname == "OT_P12" {
                ot_p12_tours += st[2];
            } else if mname == "OT_FR" {
                ot_fr_tours += st[2];
            } else if mname == "OT_P12_RKIF" {
                rk_visits += st[15];
            }

            mibz2::probe_configure(induce, walk);
            let got_bz = decode_bz_parallel(bz, 2)
                .unwrap_or_else(|e| panic!("{name}/{mname}/bz_w2 failed: {e}"));
            assert_eq!(got_bz, gold, "bz_w2 mismatch on {name}/{mname}");

            mibz2::probe_configure(induce, walk);
            let got_pool =
                decode_pool(bz, 2).unwrap_or_else(|e| panic!("{name}/{mname}/pool_w2 failed: {e}"));
            assert_eq!(got_pool, gold, "pool_w2 mismatch on {name}/{mname}");
        }
    }

    // Malformed / damaged streams: every arm must match C's exact Ok/Err outcome
    let base_bz = compress(&make_long_periodic_mixed(220_000), 9);
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    damaged.push(("empty_input".into(), vec![]));
    damaged.push(("bad_magic".into(), b"BZh0invalid".to_vec()));
    damaged.push(("trunc_4".into(), base_bz[..4].to_vec()));
    damaged.push(("trunc_half".into(), base_bz[..base_bz.len() / 2].to_vec()));
    damaged.push(("trunc_minus1".into(), base_bz[..base_bz.len() - 1].to_vec()));
    for i in 0..40 {
        let mut mut_bz = base_bz.clone();
        let pos = 4 + (i * (base_bz.len() - 5)) / 40;
        mut_bz[pos] ^= 1 << (i % 8);
        damaged.push((format!("bitflip_{i}_at_{pos}"), mut_bz));
    }

    let mut damaged_err_count = 0usize;
    for (name, bz) in &damaged {
        mibz2::probe_configure(INDUCE_STOCK, WALK_STOCK);
        let ref_seq = decode_seq(bz);
        let ref_bz = decode_bz_parallel(bz, 2);
        let ref_pool = decode_pool(bz, 2);
        if ref_seq.is_err() {
            damaged_err_count += 1;
        }
        for &(mname, induce, walk) in &modes[1..] {
            mibz2::probe_configure(induce, walk);
            let got_seq = decode_seq(bz);
            assert_eq!(
                got_seq.is_ok(),
                ref_seq.is_ok(),
                "damaged {name}/{mname}/seq ok/err diverged: got={got_seq:?} ref={ref_seq:?}"
            );
            if let (Ok(a), Ok(b)) = (&got_seq, &ref_seq) {
                assert_eq!(a, b, "damaged {name}/{mname}/seq bytes diverged");
            }
            mibz2::probe_configure(induce, walk);
            let got_bz = decode_bz_parallel(bz, 2);
            assert_eq!(
                got_bz.is_ok(),
                ref_bz.is_ok(),
                "damaged {name}/{mname}/bz_w2 ok/err diverged"
            );
            mibz2::probe_configure(induce, walk);
            let got_pool = decode_pool(bz, 2);
            assert_eq!(
                got_pool.is_ok(),
                ref_pool.is_ok(),
                "damaged {name}/{mname}/pool_w2 ok/err diverged"
            );
        }
    }

    println!(
        "PASS test_edge: valid={} damaged={} (errs={}) arms={} ot_u16_tours={} ot_p12_tours={} ot_fr_tours={} rk_visits={}",
        valid_cases.len(),
        damaged.len(),
        damaged_err_count,
        modes.len(),
        ot_u16_tours,
        ot_p12_tours,
        ot_fr_tours,
        rk_visits,
    );
    assert!(ot_u16_tours > 0, "OT_U16 never engaged");
    assert!(ot_p12_tours > 0, "OT_P12 never engaged");
    assert!(ot_fr_tours > 0, "OT_FR never engaged");
    assert!(rk_visits > 0, "RankCode never engaged");
}
