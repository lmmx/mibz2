//! Exhaustive correctness, malformed-input, forced-spill, and LONG-boundary test suite
//! across all CheckTour and Action-Split Flat arms against independent `bzip2`.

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

/// High-retained-row synthetic text designed to force `m > 131,072` so CheckTour(64K/128K/256K)
/// exercises BOTH lazy-pressure frontier draining AND checkpoint-spill collective replay!
fn make_high_m_spill_text(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut s = 0xCAFE_BABE_DEAD_BEEFu64;
    let words: [&[u8]; 16] = [
        b"alpha_long_token_001_",
        b"beta_long_token_002__",
        b"gamma_shared_excursion_payload_xyz_",
        b"delta_shared_excursion_payload_xyz_",
        b"<entity id=\"Q",
        b"\" type=\"item\"><label>",
        b"</label><desc>",
        b"</desc></entity>\n",
        b"0123456789abcdef",
        b"wikibase-item",
        b"statement_rank",
        b"normal_value_",
        b"snaktype_val_",
        b"property_P31_",
        b"language_en__",
        b"qualifier_ref",
    ];
    while out.len() < n {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let w = words[((s >> 56) as usize) & 15];
        out.extend_from_slice(w);
        // Inject unique low-entropy variation to create high retained row count m (~180k-300k)
        out.push(b'a' + (((s >> 48) as u8) % 26));
        out.push(b'0' + (((s >> 40) as u8) % 10));
        out.push(b'A' + (((s >> 32) as u8) % 26));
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
    use mibz2::*;
    let modes: [(&str, u8, u8); 14] = [
        ("C", INDUCE_STOCK, WALK_LANES),
        ("F", INDUCE_NAIVE_FLAT, WALK_LANES),
        ("T", INDUCE_STOCK, WALK_TOUR96),
        ("FT", INDUCE_NAIVE_FLAT, WALK_TOUR96),
        ("SD_L", INDUCE_SPLIT_DAG, WALK_LANES),
        ("SF_L", INDUCE_SPLIT_FLAT, WALK_LANES),
        ("SF0_L", INDUCE_SPLIT_FLAT_NOPAIRS, WALK_LANES),
        ("CT0", INDUCE_STOCK, WALK_CHECK_0K),
        ("SF_CT0", INDUCE_SPLIT_FLAT, WALK_CHECK_0K),
        ("SF_CT64", INDUCE_SPLIT_FLAT, WALK_CHECK_64K),
        ("SF_CT128", INDUCE_SPLIT_FLAT, WALK_CHECK_128K),
        ("SF_CT256", INDUCE_SPLIT_FLAT, WALK_CHECK_256K),
        ("SD_CT128", INDUCE_SPLIT_DAG, WALK_CHECK_128K),
        ("SD_CT256", INDUCE_SPLIT_DAG, WALK_CHECK_256K),
    ];

    let all_256: Vec<u8> = (0..10_000).map(|i| (i & 255) as u8).collect();
    let multi = [
        compress(&make_long_periodic_mixed(120_000), 9),
        compress(&make_high_m_spill_text(300_000), 9),
    ]
    .concat();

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
        ("long_periodic_mixed_900k", compress(&make_long_periodic_mixed(900_000), 9)),
        ("long_periodic_mixed_lvl1", compress(&make_long_periodic_mixed(250_000), 1)),
        ("high_m_spill_900k", compress(&make_high_m_spill_text(900_000), 9)),
        ("doubling_candidate_880k", compress(&make_doubling_overflow_candidate(880_000), 9)),
        ("random_300k", compress(&make_random(300_000, 0xfeed_face), 9)),
        ("all_256_bytes", compress(&all_256, 9)),
        ("multi_stream_mixed", multi),
    ];

    let mut total_spilled_segs_64k = 0u64;
    let mut total_drains_64k = 0u64;
    let mut total_tours = 0u64;

    for (name, bz) in &valid_cases {
        let want = decompress_ref(bz);
        for &(mname, ind, wlk) in &modes {
            checktour_configure(ind, wlk);
            let got_seq = decode_seq(bz)
                .unwrap_or_else(|e| panic!("valid case {name} mode {mname} seq failed: {e}"));
            assert_eq!(got_seq, want, "mismatch on {name} mode {mname} seq");
            let st = checktour_stats();
            total_tours += st[2];
            if mname == "SF_CT64" {
                total_spilled_segs_64k += st[11];
                total_drains_64k += st[13];
                assert!(
                    st[6] <= 68 * 1024 + 64 * 1024, // 64 KiB pool + small metadata/word_len
                    "SF_CT64 tour cap exceeded bound: {}",
                    st[6]
                );
            }

            let got_bz = decode_bz_parallel(bz, 2)
                .unwrap_or_else(|e| panic!("valid case {name} mode {mname} bz_w2 failed: {e}"));
            assert_eq!(got_bz, want, "mismatch on {name} mode {mname} bz_w2");

            let got_pool = decode_pool(bz, 2)
                .unwrap_or_else(|e| panic!("valid case {name} mode {mname} pool_w2 failed: {e}"));
            assert_eq!(got_pool, want, "mismatch on {name} mode {mname} pool_w2");
        }
    }

    // 2. Damaged / truncated / corrupted streams: exact Ok/Err parity against stock C
    let base_bz = compress(&make_high_m_spill_text(400_000), 9);
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    for cut in [0, 1, 3, 4, 10, 32, 128, 512, 2048, base_bz.len() / 2, base_bz.len() - 1] {
        damaged.push((format!("trunc_{cut}"), base_bz[..cut].to_vec()));
    }
    for i in 0..20 {
        let mut flipped = base_bz.clone();
        let pos = 10 + (i * (base_bz.len() - 20)) / 20;
        flipped[pos] ^= 1 << (i % 8);
        damaged.push((format!("flip_{i}"), flipped));
    }
    for b in 0..4 {
        let mut bad_crc = base_bz.clone();
        let idx = bad_crc.len() - 1 - b;
        bad_crc[idx] ^= 0xFF;
        damaged.push((format!("crc_{b}"), bad_crc));
    }
    for bad in [
        b"BZh0".to_vec(),
        b"BZh9\x31\x41\x59\x26\x53\x59".to_vec(),
        b"NOT_BZ2_DATA_AT_ALL".to_vec(),
        [&base_bz[..], b"GARBAGE"].concat(),
        [&base_bz[..], b"BZh9\x00\x00"].concat(),
        b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x01".to_vec(),
        b"BZh9\x31\x41\x59\x26\x53\x59\x00\x00\x00\x00\x00\x00".to_vec(),
        [&base_bz[..base_bz.len() - 5], &[0xFF; 5]].concat(),
        [&base_bz[..16], &[0xAA; 64]].concat(),
        [&base_bz[..], &base_bz[..base_bz.len() / 2]].concat(),
    ] {
        damaged.push((format!("malformed_{}", damaged.len()), bad));
    }

    let mut errs_checked = 0usize;
    for (dname, bad) in &damaged {
        checktour_configure(INDUCE_STOCK, WALK_LANES);
        let ref_seq = decode_seq(bad);
        let ref_bz = decode_bz_parallel(bad, 2);
        let ref_pool = decode_pool(bad, 2);
        if ref_seq.is_err() {
            errs_checked += 1;
        }
        for &(mname, ind, wlk) in &modes[1..] {
            checktour_configure(ind, wlk);
            let s = decode_seq(bad);
            assert_eq!(s.is_ok(), ref_seq.is_ok(), "seq Ok/Err parity failed on {dname} mode {mname}");
            if let (Ok(a), Ok(b)) = (&s, &ref_seq) {
                assert_eq!(a, b, "seq bytes diverged on {dname} mode {mname}");
            }
            let z = decode_bz_parallel(bad, 2);
            assert_eq!(z.is_ok(), ref_bz.is_ok(), "bz_w2 Ok/Err parity failed on {dname} mode {mname}");
            let p = decode_pool(bad, 2);
            assert_eq!(p.is_ok(), ref_pool.is_ok(), "pool_w2 Ok/Err parity failed on {dname} mode {mname}");
        }
    }

    assert!(
        total_spilled_segs_64k > 0,
        "forced-spill test did not trigger any CheckTour(64K) spill!"
    );
    println!(
        "PASS test_edge: modes={} valid={} damaged={} (errs={}) tours={} spilled_segs_64k={} drains_64k={}",
        modes.len(),
        valid_cases.len(),
        damaged.len(),
        errs_checked,
        total_tours,
        total_spilled_segs_64k,
        total_drains_64k
    );
}
