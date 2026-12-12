#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
mod loan;
mod packet;
mod slab;
use loan::Loan;
use mibz2::{crc, Kernels, Snapshots};
use packet::{table, Packet, Powers};
fn trial(c: u64, n: usize) {
    let mut expected = 0;
    let mut pos = 0;
    let mut k = 0;
    let mut w = [0u64; 4];
    while pos < n {
        expected |= 1u64 << pos;
        pos += ((c >> pos) & 1) as usize;
        let a = pos;
        while pos < n && pos - a < 8 && (c >> pos) & 1 == 0 {
            pos += 1;
        }
        for i in 0..4 {
            w[i] |= (((pos - a) >> i & 1) as u64) << k;
        }
        k += 1;
    }
    let value = slab::starts(c) & (u64::MAX >> (64 - n));
    assert_eq!(value, expected);
    assert_eq!(w, slab::planes(c, expected, n));
}
fn main() {
    let mut t = 0;
    for n in 1..=20 {
        for c in 0..1u64 << n {
            trial(c, n);
            t += 1;
        }
    }
    let mut z = 96345232u64;
    for n in 1..=64 {
        for j in 0..5000 {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            let c = match j % 7 {
                0 => 0,
                1 => !0,
                2 => 1u64 << (z % 64),
                3 => !(1u64 << (z % 64)),
                4 => z & (z >> 9) & (z >> 31),
                _ => z,
            };
            trial(c & (u64::MAX >> (64 - n)), n);
            t += 1;
        }
    }
    println!("ordered call masks, independent schedule and plane checks {t}");
    let mut snap = Snapshots::default();
    let k = Kernels::detect();
    let g = Powers::new(16384 + 8);
    let gold = std::fs::read(std::env::args().nth(2).unwrap()).unwrap();
    let mut a = 0;
    let mut tiles = 0;
    let mut n = 0;
    let mut cost = 0;
    let mut total = 0;
    let mut out = vec![];
    let mut y = Vec::<Packet>::new();
    let mut l = Loan::default();
    lap::scan(
        &std::fs::read(std::env::args().nth(1).unwrap()).unwrap(),
        |b| {
            if let Some((_, s)) = snap.read(b, k) {
                let h = table(&s);
                assert_eq!(
                    slab::produce::<1, false>(&g, &s.ids, &h, &mut y, &mut l),
                    b.crc
                );
                assert_eq!(
                    slab::produce::<2, true>(&g, &s.ids, &h, &mut y, &mut l),
                    b.crc
                );
                let mut r = Loan::default();
                r.encode(&y, s.ids.len());
                assert_eq!(l.literals, r.literals);
                assert_eq!(l.ops, r.ops);
                let mut old = Vec::new();
                for v in s.ids.chunks(64) {
                    let mut pos = 0;
                    while pos < v.len() {
                        let (d, p) = loan::pop(&v[pos..], &h);
                        old.push(p);
                        pos += d;
                    }
                    tiles += 1;
                }
                assert_eq!(y, old);
                packet::write(&s, &y, &mut out);
                assert!(out == gold[a..a + s.n]);
                l.write(&s, &mut out);
                cost += l.resident() + s.resident() - 2 * s.ids.len();
                n += 1;
                total += y.len();
            } else {
                let d = lap::Lap::new(b);
                out.clear();
                mibz2::rle::unrle(&d.bytes, &mut out, k).unwrap();
            }
            assert_eq!(crc::crc32(&out, k), b.crc);
            assert!(out == gold[a..a + out.len()]);
            a += out.len();
        },
        |_| {},
    );
    assert_eq!(a, gold.len());
    assert_eq!(n, 233);
    println!("{n} blocks in {tiles} slabs. {total} instructions. {cost} projected bytes with dictionary. {a} decoded including small");
}
