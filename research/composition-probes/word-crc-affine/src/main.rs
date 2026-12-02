#![forbid(unsafe_code)]

use mibz2::{crc, Kernels};
use std::hint::black_box;
use std::time::Instant;

type Table = [[u32; 256]; 4];

fn reference(mut s: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        s ^= u32::from(b) << 24;
        for _ in 0..8 {
            s = (s << 1) ^ if s >> 31 != 0 { crc::POLY } else { 0 };
        }
    }
    s
}

fn shift_table(len: usize) -> Box<Table> {
    let zero = vec![0; len];
    let basis: Vec<u32> = (0..32).map(|b| crc::update(1 << b, &zero)).collect();
    let mut table = Box::new([[0; 256]; 4]);
    for (byte, row) in table.iter_mut().enumerate() {
        for (x, entry) in row.iter_mut().enumerate() {
            for bit in 0..8 {
                if x & (1 << bit) != 0 {
                    *entry ^= basis[byte * 8 + bit];
                }
            }
        }
    }
    table
}

#[inline]
fn shift(table: &Table, s: u32) -> u32 {
    table[0][(s & 255) as usize]
        ^ table[1][((s >> 8) & 255) as usize]
        ^ table[2][((s >> 16) & 255) as usize]
        ^ table[3][(s >> 24) as usize]
}

fn lengths(words: &[Vec<u8>]) -> Vec<usize> {
    let mut lengths: Vec<_> = words.iter().map(Vec::len).collect();
    lengths.sort_unstable();
    lengths.dedup();
    lengths
}

fn tables(lens: &[usize]) -> Vec<Box<Table>> {
    lens.iter().map(|&len| shift_table(len)).collect()
}

fn emit(words: &[Vec<u8>], ids: &[usize], size: usize, k: Kernels) -> (Vec<u8>, u32) {
    let mut out = Vec::with_capacity(size);
    for &id in ids {
        out.extend_from_slice(&words[id]);
    }
    let checksum = crc::crc32(&out, k);
    (out, checksum)
}

fn affine(
    words: &[Vec<u8>],
    ids: &[usize],
    size: usize,
    lens: &[usize],
    shifts: &[Box<Table>],
    k: Kernels,
) -> (Vec<u8>, u32) {
    // These dictionary-specific residues and mappings are paid on every call.
    let summaries: Vec<_> = words
        .iter()
        .map(|w| {
            (
                lens.binary_search(&w.len()).unwrap(),
                crc::update_with(0, w, k),
            )
        })
        .collect();
    let mut out = Vec::with_capacity(size);
    let mut state = !0;
    for &id in ids {
        out.extend_from_slice(&words[id]);
        let (table, residue) = summaries[id];
        state = shift(&shifts[table], state) ^ residue;
    }
    (out, !state)
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn verify() {
    let k = Kernels::detect();
    assert_eq!(crc::crc32(b"123456789", k), 0xfc891918);
    let mut checks = 0usize;
    for n in 0..=8 {
        let t = shift_table(n);
        for word in 0..(1 << n) {
            let w: Vec<_> = (0..n).map(|b| ((word >> b) & 1) as u8).collect();
            for s in [0, !0, 0x87654321, 1, 0x80000000] {
                let want = reference(s, &w);
                assert_eq!(crc::update_with(s, &w, k), want);
                assert_eq!(shift(&t, s) ^ crc::update_with(0, &w, k), want);
                checks += 1;
            }
        }
    }
    let mut seed = 0x96b42ca91876de31;
    for n in [
        0, 1, 3, 4, 7, 8, 15, 16, 17, 31, 32, 63, 64, 127, 128, 129, 511, 512, 2048,
    ] {
        let t = shift_table(n);
        for _ in 0..16 {
            let w: Vec<_> = (0..n).map(|_| next(&mut seed) as u8).collect();
            let s = next(&mut seed) as u32;
            assert_eq!(shift(&t, s) ^ crc::update_with(0, &w, k), reference(s, &w));
            checks += 1;
        }
    }
    for _ in 0..100 {
        let words: Vec<Vec<u8>> = (0..16)
            .map(|_| {
                let n = next(&mut seed) as usize % 150;
                (0..n).map(|_| next(&mut seed) as u8).collect()
            })
            .collect();
        let ids: Vec<_> = (0..257)
            .map(|_| next(&mut seed) as usize % words.len())
            .collect();
        let size = ids.iter().map(|&i| words[i].len()).sum();
        let lens = lengths(&words);
        let expected = emit(&words, &ids, size, k);
        assert_eq!(
            affine(&words, &ids, size, &lens, &tables(&lens), k),
            expected
        );
        assert_eq!(!reference(!0, &expected.0), expected.1);
        checks += 1;
    }
    // Four repeated bytes plus a count byte encode count+4 repeats. If labels
    // split as [AAA] [A,2], neither isolated label is the decoded word it emits.
    let encoded = [b'A', b'A', b'A', b'A', 2];
    let decoded = [b'A'; 6];
    assert_ne!(crc::crc32(&encoded, k), crc::crc32(&decoded, k));
    println!("# exactness_checks={checks}; known_crc=fc891918; rle1_split_counterexample=AAA|A,2=>AAAAAA");
}

fn cpu_ns() -> u64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("Linux thread CPU accounting")
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn main() {
    verify();
    if std::env::args().any(|a| a == "--verify-only") {
        return;
    }
    let k = Kernels::detect();
    println!("# runtime_clmul={}", k.clmul());
    println!("case\tround\tarm\toutput_bytes\twords\tdictionary_bytes\ttable_bytes\tmetadata_bytes\tcpu_ns\twall_ns\tcrc");
    for len in [1, 4, 8, 16, 32, 64, 128, 512, 2048, 0] {
        let mut seed = 0xd83e74c628a4195b;
        let words: Vec<Vec<u8>> = (0..256)
            .map(|i| {
                let n = if len == 0 { 1 + i % 16 } else { len };
                (0..n).map(|_| next(&mut seed) as u8).collect()
            })
            .collect();
        let mut ids = Vec::new();
        let mut size = 0;
        while size < 4 * 1024 * 1024 {
            let id = next(&mut seed) as usize % 256;
            ids.push(id);
            size += words[id].len();
        }
        let lens = lengths(&words);
        let cached = tables(&lens);
        let expected = emit(&words, &ids, size, k);
        assert_eq!(affine(&words, &ids, size, &lens, &cached, k), expected);
        let dict_bytes: usize = words.iter().map(Vec::len).sum();
        let case = if len == 0 {
            "mixed1to16".to_string()
        } else {
            format!("fixed{len}")
        };
        for round in 0..9 {
            let order = if round % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] };
            for arm in order {
                let before_cpu = cpu_ns();
                let start = Instant::now();
                let mut checksum = 0;
                for _ in 0..8 {
                    let result = match arm {
                        0 => emit(black_box(&words), black_box(&ids), size, k),
                        1 => {
                            let ls = lengths(black_box(&words));
                            let ts = tables(&ls);
                            affine(&words, &ids, size, &ls, &ts, k)
                        }
                        _ => affine(&words, &ids, size, &lens, &cached, k),
                    };
                    checksum = result.1;
                    black_box(result);
                }
                let wall = start.elapsed().as_nanos();
                let cpu = cpu_ns() - before_cpu;
                assert_eq!(checksum, expected.1);
                let name = ["control", "paid_tables", "cached_tables"][arm];
                println!("{case}\t{round}\t{name}\t{size}\t{}\t{dict_bytes}\t{}\t{}\t{cpu}\t{wall}\t{checksum:08x}", ids.len(), cached.len() * std::mem::size_of::<Table>(), words.len() * std::mem::size_of::<(usize, u32)>());
            }
        }
    }
}
