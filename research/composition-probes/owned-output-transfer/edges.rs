//! Independent stress cases near packet edges, after wrap and during recovery.
#![forbid(unsafe_code)]
use std::io::Write;

fn encode(data: &[u8], level: u32) -> Vec<u8> {
    let mut z = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    z.write_all(data).unwrap();
    z.finish().unwrap()
}

fn main() {
    let mut raw = vec![];
    let mut src = vec![];
    let mut offsets = vec![];
    for j in 0..125 {
        let n = [
            1, 3, 4, 5, 63, 64, 65, 191, 192, 193, 255, 259, 260, 1024, 4097,
        ][j % 15];
        // Some runs straddle the packet limit after expansion.
        let chunk: Vec<u8> = (0..n)
            .map(|k| {
                if j / 15 % 2 == 0 {
                    ((k + j) % 251) as u8
                } else {
                    j as u8
                }
            })
            .collect();
        offsets.push(src.len());
        src.extend(encode(&chunk, 1 + (j % 9) as u32));
        raw.extend(chunk);
    }
    offsets.push(src.len());
    for n in [1, 2, 4, 8, 10, 99] {
        for _ in 0..3 {
            let (mut owned, workers) = mibz2::forced(&src, n).expect("valid attempt");
            assert!(workers <= n.min(10) && workers > 0);
            assert!(owned == raw);
            let (other, _) = mibz2::forced(&src, n).expect("second attempt");
            owned.fill(77);
            owned.resize(2 * owned.len(), 88);
            drop(owned);
            assert!(other == raw);
        }
    }
    let mut cases = 0;
    let mut errors = 0;
    let mut accepted = 0;
    let mut check = |v: &[u8]| {
        let n = [1, 2, 4, 10][cases % 4];
        let oracle = mibz2::decode_parallel(v, 1);
        if let Some((out, _)) = mibz2::forced(v, n) {
            assert!(
                oracle.as_ref().is_ok_and(|b| b == &out),
                "false acceptance {cases}"
            );
            accepted += 1;
        } else {
            assert!(mibz2::decode_parallel(v, n) == oracle, "recovery {cases}");
        }
        if let Err(e) = oracle {
            errors += 1;
            println!("{cases} {e:?}");
        }
        cases += 1;
    };
    for j in [
        0, 7, 8, 9, 15, 16, 17, 38, 39, 40, 41, 42, 78, 79, 80, 81, 118, 119, 120, 121, 124,
    ] {
        let (start, end) = (offsets[j], offsets[j + 1]);
        for p in [
            start,
            start + 1,
            start + 4,
            start + 10,
            start + 17,
            end - 7,
            end - 1,
            end,
        ] {
            check(&src[..p]);
        }
        for off in [
            start,
            start + 3,
            start + 7,
            start + 10,
            start + 13,
            start + 14,
            start + 16,
            end - 11,
            end - 3,
            end - 2,
        ] {
            src[off] ^= 0x80;
            check(&src);
            src[off] ^= 0x80;
        }
        for splice in [&b"BZh91AY&SY"[..], b"1AY&SY", b"BZh0"] {
            let mut false_scan = src.clone();
            false_scan.splice(start + 18..start + 18, splice.iter().copied());
            check(&false_scan);
        }
    }
    check(&src);
    println!("{cases} cases, {errors} errors, {accepted} direct accepts, 18 pairs of independently mutable outputs");
}
