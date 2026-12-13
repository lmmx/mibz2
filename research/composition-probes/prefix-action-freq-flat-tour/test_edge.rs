//! Edge-case, NUL-byte prefix-subsumption, slab-boundary, and malformed-stream parity tests
//! across all arms (`C`, `FT`, `PA_MS1`, `PA_MS2`, `PA_PT`, `PA_FB`) and routes (`seq`, `bz_w2`, `pool_w2`).
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::io::{Cursor, Read};
use std::process::{Command, Stdio};

fn compress_py(raw: &[u8], level: u8) -> Vec<u8> {
    let mut child = Command::new("python3")
        .args([
            "-c",
            &format!(
                "import sys, bz2; sys.stdout.buffer.write(bz2.compress(sys.stdin.buffer.read(), compresslevel={level}))"
            ),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn python3");
    {
        use std::io::Write;
        child.stdin.as_mut().unwrap().write_all(raw).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

fn decode_route(data: &[u8], route: &str) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    match route {
        "seq" => {
            let mut scan = Scanner::new(SliceSource(data));
            let mut worker = Scratch::<OpenCells>::default();
            let mut syms = Vec::new();
            let mut out = Vec::new();
            let mut total = Vec::new();
            loop {
                match scan.next(syms) {
                    Ok(Event::Block { symbols, .. }) => {
                        out.clear();
                        decode_block(&symbols, k, &mut worker, &mut out)
                            .map_err(|e| format!("{e}"))?;
                        total.extend_from_slice(&out);
                        syms = symbols.syms;
                    }
                    Ok(Event::End) => break,
                    Err(e) => return Err(format!("{e}")),
                }
            }
            Ok(total)
        }
        "bz_w2" => {
            let mut rdr = BzReader::parallel_workers(Cursor::new(data), 2, 8, k, true);
            let mut out = Vec::new();
            rdr.read_to_end(&mut out).map_err(|e| format!("{e}"))?;
            Ok(out)
        }
        "pool_w2" => {
            let mut out = Vec::new();
            decode_pooled_with_reuse(data, 2, k, &mut out).map_err(|e| format!("{e}"))?;
            Ok(out)
        }
        _ => unreachable!(),
    }
}

fn main() {
    let mut valid_cases: Vec<(&str, Vec<u8>, Vec<u8>)> = Vec::new();

    // 1. Empty
    valid_cases.push(("empty", vec![], compress_py(&[], 9)));
    // 2. Single byte
    valid_cases.push(("1byte", vec![b'X'], compress_py(&[b'X'], 9)));
    // 3. Single long run
    let single_run = vec![b'A'; 120_000];
    valid_cases.push(("single_run", single_run.clone(), compress_py(&single_run, 9)));
    // 4. Alternating
    let alt: Vec<u8> = (0..100_000).map(|i| if i % 2 == 0 { b'a' } else { b'b' }).collect();
    valid_cases.push(("alternating", alt.clone(), compress_py(&alt, 9)));
    // 5. NUL-heavy prefix-subsumption adversarial stream (tests `u128` prefix-order with embedded 0x00!)
    let mut nul_adv = Vec::with_capacity(400_000);
    let patterns: [&[u8]; 8] = [
        b"a\0",
        b"a\0b",
        b"a\0\0c",
        b"a\0b\0d\0e",
        b"\0\0\0x",
        b"\0\0y",
        b"prefix\0suffix\0end",
        b"prefix\0",
    ];
    let mut rng = 0x1234_5678_9abc_def0u64;
    while nul_adv.len() < 400_000 {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let p = patterns[((rng >> 32) as usize) % patterns.len()];
        nul_adv.extend_from_slice(p);
        if (rng >> 16) & 7 == 0 {
            nul_adv.push(((rng >> 24) & 31) as u8);
        }
    }
    valid_cases.push(("nul_prefix_adv", nul_adv.clone(), compress_py(&nul_adv, 9)));
    // 6. Periodic mixed (level 9 and level 1, crosses 1K/2K/4K slabs)
    let mut periodic = Vec::with_capacity(500_000);
    for i in 0..500_000usize {
        let phrase = match (i / 19) % 7 {
            0 => b"{\"id\":\"Q123456\",\"type\":\"item\",\"labels\":{",
            1 => b"\"en\":{\"language\":\"en\",\"value\":\"Wikidata\"},",
            2 => b"\"fr\":{\"language\":\"fr\",\"value\":\"Donnees\"},",
            3 => b"\"de\":{\"language\":\"de\",\"value\":\"Objekt\"},",
            4 => b"\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":",
            5 => b"\"value\",\"property\":\"P31\",\"datavalue\":{",
            _ => b"\"type\":\"wikibase-entityid\"}}}]}}, \n\t  ",
        };
        periodic.push(phrase[i % phrase.len()]);
    }
    valid_cases.push(("periodic_lvl9", periodic.clone(), compress_py(&periodic, 9)));
    valid_cases.push(("periodic_lvl1", periodic.clone(), compress_py(&periodic, 1)));
    // 7. Doubling / structured JSON-like 880 KiB (guarantees Open admission + LONG words!)
    let mut dbl = Vec::with_capacity(880_000);
    let mut idx = 0usize;
    while dbl.len() < 880_000 {
        let s = format!(
            "{{\"id\":\"Q{}\",\"claims\":{{\"P31\":\"value_{}\",\"P279\":\"class_{}\"}}}}\n",
            idx % 1024,
            (idx * 7) % 512,
            (idx * 13) % 256
        );
        dbl.extend_from_slice(s.as_bytes());
        idx += 1;
    }
    dbl.truncate(880_000);
    valid_cases.push(("json_880k", dbl.clone(), compress_py(&dbl, 9)));
    // 8. All 256 bytes + repeated patterns
    let mut all256 = Vec::with_capacity(260_000);
    for rep in 0..1000usize {
        for b in 0..=255u8 {
            all256.push(b);
            if b % 17 == 0 {
                all256.push((rep & 0xFF) as u8);
            }
        }
    }
    valid_cases.push(("all256", all256.clone(), compress_py(&all256, 9)));
    // 9. Multi-stream concatenation
    let mut multi_raw = Vec::new();
    let mut multi_bz2 = Vec::new();
    multi_raw.extend_from_slice(&nul_adv[..60_000]);
    multi_bz2.extend_from_slice(&compress_py(&nul_adv[..60_000], 9));
    multi_raw.extend_from_slice(&dbl[..120_000]);
    multi_bz2.extend_from_slice(&compress_py(&dbl[..120_000], 9));
    valid_cases.push(("multi_stream", multi_raw, multi_bz2));
    // 10. Random 200 KiB
    let mut rand_raw = Vec::with_capacity(200_000);
    for _ in 0..200_000 {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        rand_raw.push((rng >> 56) as u8);
    }
    valid_cases.push(("random_200k", rand_raw.clone(), compress_py(&rand_raw, 9)));

    // Build 45 damaged/malformed streams (truncations + bit flips in header, tables, payload, CRC)
    let sample_bz2 = &valid_cases[7].2; // json_880k compressed
    let mut damaged: Vec<Vec<u8>> = Vec::new();
    for cut in [0, 1, 3, 4, 10, 20, 64, 512, 4096, sample_bz2.len() / 2, sample_bz2.len() - 10, sample_bz2.len() - 1] {
        if cut < sample_bz2.len() {
            damaged.push(sample_bz2[..cut].to_vec());
        }
    }
    for i in 0..33usize {
        let mut bad = sample_bz2.clone();
        let pos = (i * 997 + 13) % bad.len();
        bad[pos] ^= 1 << (i % 8);
        damaged.push(bad);
    }

    let arms: [(&str, u8); 6] = [
        ("C", 0),
        ("FT", 1),
        ("PA_MS1", 2),
        ("PA_MS2", 3),
        ("PA_PT", 4),
        ("PA_FB", 5),
    ];
    let routes = ["seq", "bz_w2", "pool_w2"];

    let mut total_tours = [0usize; 6];
    let mut total_overflows = [0usize; 6];

    for (ai, &(aname, aid)) in arms.iter().enumerate() {
        mibz2::pa_configure(aid);
        for &(cname, ref raw, ref bz2) in &valid_cases {
            for &route in &routes {
                let got = decode_route(bz2, route)
                    .unwrap_or_else(|e| panic!("arm={aname} case={cname} route={route} err={e}"));
                assert_eq!(
                    got.len(),
                    raw.len(),
                    "len mismatch arm={aname} case={cname} route={route}"
                );
                assert!(
                    got == *raw,
                    "byte mismatch arm={aname} case={cname} route={route}"
                );
            }
        }
        let st = mibz2::pa_stats();
        total_tours[ai] = st[3];
        total_overflows[ai] = st[2];
    }

    // Malformed-stream parity: every arm must match C's Ok/Err outcome on every damaged stream!
    let mut errs = 0usize;
    for (di, bad) in damaged.iter().enumerate() {
        for &route in &routes {
            mibz2::pa_configure(0);
            let c_res = decode_route(bad, route);
            if c_res.is_err() {
                errs += 1;
            }
            for &(aname, aid) in &arms[1..] {
                mibz2::pa_configure(aid);
                let a_res = decode_route(bad, route);
                assert_eq!(
                    c_res.is_ok(),
                    a_res.is_ok(),
                    "malformed parity mismatch di={di} route={route} arm={aname}: C={:?} vs A={:?}",
                    c_res.is_ok(),
                    a_res.is_ok()
                );
                if let (Ok(ref cb), Ok(ref ab)) = (&c_res, &a_res) {
                    assert_eq!(cb, ab, "unexpected Ok byte diff di={di} route={route} arm={aname}");
                }
            }
        }
    }

    println!(
        "PASS test_edge: valid={} damaged={} (route_errs={}/{}) tours={:?} overflows={:?}",
        valid_cases.len(),
        damaged.len(),
        errs,
        damaged.len() * routes.len(),
        total_tours,
        total_overflows
    );
}
