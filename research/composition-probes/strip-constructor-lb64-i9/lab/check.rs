//! Every public route against a reference, and one digest over mutated inputs. No clock.
use mibz2::{decode, decode_parallel, BzReader};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    match a[1].as_str() {
        #[cfg(strip_visit)]
        "visit" => {
            mibz2::placed::contiguous::strip_visit(&data, &std::fs::read(&a[3]).unwrap())
        }
        "whole" => {
            let plain = std::fs::read(&a[3]).unwrap();
            let copies: usize = a[4].parse().unwrap();
            let input = data.repeat(copies);
            let same = |out: &[u8]| {
                out.len() == plain.len() * copies && out.chunks(plain.len()).all(|c| c == plain)
            };
            for threads in [1, 2, 4, 10] {
                assert!(same(&decode_parallel(&input, threads).unwrap()), "{threads}");
            }
            if copies == 1 {
                assert!(same(&decode(&input).unwrap()), "decode");
                let mut out = Vec::new();
                BzReader::new(&input[..]).read_to_end(&mut out).unwrap();
                assert!(same(&out), "reader");
                out.clear();
                BzReader::parallel(std::io::Cursor::new(input), 4).read_to_end(&mut out).unwrap();
                assert!(same(&out), "parallel reader");
            }
            println!("whole {copies} ok");
        }
        "faults" => {
            // Cuts, bit flips over headers and payload, and joins, of the first blocks of a file
            let (cut, cases) = (a[3].parse::<usize>().unwrap(), a[4].parse::<usize>().unwrap());
            let data = &data[..cut.min(data.len())];
            let mut x = 0x2545_F491_4F6C_DD1Du64;
            let mut next = |n: usize| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x % n as u64) as usize
            };
            let (mut ok, mut bad, mut digest) = (0, 0, DefaultHasher::new());
            for i in 0..cases {
                let mut v = data.to_vec();
                match i % 6 {
                    0 => v.truncate(next(v.len())),
                    1 => v[next(64)] ^= 1 << next(8),
                    2 | 3 => {
                        let at = next(v.len());
                        v[at] ^= 1 << next(8);
                    }
                    4 => {
                        let (at, n) = (next(v.len() - 64), 1 + next(64));
                        v[at..at + n].fill(next(256) as u8);
                    }
                    _ => v.extend_from_slice(&data[..next(256)]),
                }
                for r in [decode_parallel(&v, 4), decode(&v)] {
                    match r {
                        Ok(out) => {
                            ok += 1;
                            out.hash(&mut digest);
                        }
                        Err(e) => {
                            bad += 1;
                            format!("{e:?}").hash(&mut digest);
                        }
                    }
                }
            }
            println!("faults {ok} ok {bad} errors {:016x}", digest.finish());
        }
        _ => panic!("visit, whole or faults"),
    }
}
