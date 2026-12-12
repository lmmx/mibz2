#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
mod loan;
mod packet;
use mibz2::{crc, Kernels, Snapshots};
use packet::*;
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> usize {
        let mut z = self.0;
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        self.0 = z;
        z as usize
    }
    fn fill(&mut self, b: &mut [u8]) {
        for a in b {
            *a = self.next() as u8;
        }
    }
}
fn synthetic(g: &Powers) {
    for i in 0..9 {
        assert_eq!(modulo(&NULL[i].to_be_bytes()), 0);
    }
    let mut rng = Rng(89594557013);
    let mut n = 0;
    let mut p = vec![];
    for i in 0..16000 {
        let mut text = vec![];
        p.clear();
        let seed = rng.next() as u32;
        let mut c = Carry::new(seed);
        let mut expected = seed;
        for j in 0..i % 21 {
            let l = match i % 17 {
                0 => 0,
                1 => 1,
                2 => 2,
                3 => 3,
                4 => 4,
                5 if j == 0 => 16383,
                _ => rng.next() % 150,
            };
            let mut w = vec![0; l];
            let mut v = [0u8; 8];
            let r = (i + 7 * j) % 9;
            let id = rng.next() % 4096;
            if i % 7 == 0 {
                w.fill(255);
                v.fill(255);
            } else if i % 11 != 0 {
                rng.fill(&mut w);
                rng.fill(&mut v);
            }
            let u = &v[..r];
            let h = header(&w, id);
            assert_eq!(modulo(&h.to_be_bytes()), modulo(&w));
            let y = Packet::encode(h, u);
            assert_eq!((y.w(), y.id(), y.r()), (w.len(), id, u.len()));
            assert_eq!(u, &y.literals.to_be_bytes()[..r]);
            c.put(g, y);
            expected = crc::update(crc::update(expected, &w), u);
            assert_eq!(c.finish(), expected);
            text.extend_from_slice(&w);
            text.extend_from_slice(u);
            p.push(y);
            n += 1;
        }
        let crc = !crc::update(!0, &text);
        assert_eq!(check(&p, g), crc);
        assert_eq!(lanes::<4>(&p, g), crc);
        assert_eq!(lanes::<8>(&p, g), crc);
    }
    println!("16000 packet lists, {n} prefix checks with arbitrary seeds, lengths 0..16383, all 9 literal widths");
}
fn main() {
    let g = Powers::new(8 * (16384 + 8));
    synthetic(&g);
    let mut snap = Snapshots::default();
    let k = Kernels::detect();
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let gold = std::fs::read(std::env::args().nth(2).unwrap()).unwrap();
    let mut at = 0;
    let mut out = vec![];
    let mut p = vec![];
    let mut n = 0;
    let mut counts = [0usize; 6];
    let state = std::cell::Cell::new(0u32);
    lap::scan(
        &data,
        |b| {
            if let Some((_, s)) = snap.read(b, k) {
                let h = table(&s);
                compile(&s, &h, &mut p);
                assert_eq!(p.iter().map(|q| q.len()).sum::<usize>(), s.n);
                assert_eq!(check(&p, &g), b.crc);
                assert_eq!(lanes::<4>(&p, &g), b.crc);
                assert_eq!(lanes::<8>(&p, &g), b.crc);
                let mut x = vec![];
                assert_eq!(loan::generate::<true>(&g, &s, &h, &mut x), b.crc);
                assert_eq!(p, x);
                let mut l = loan::Loan::default();
                l.encode(&x, s.ids.len());
                let mut r = loan::Loan::default();
                assert_eq!(r.checked(&g, &s, &h), b.crc);
                assert_eq!(r.ops, l.ops);
                assert_eq!(r.literals, l.literals);
                let mut actual = vec![];
                r.write(&s, &mut actual);
                write(&s, &p, &mut out);
                assert!(actual == out);
                counts[0] += s.ids.len();
                counts[1] += p.len();
                counts[2] += s.resident() - s.ids.len() * 2;
                counts[3] += p.iter().map(|p| p.r()).sum::<usize>();
                counts[4] += 16 * p.len();
                counts[5] += 8 * h.len();
                n += 1;
            } else {
                let dense = lap::Lap::new(b);
                out.clear();
                mibz2::rle::unrle(&dense.bytes, &mut out, k).unwrap();
            }
            assert_eq!(crc::crc32(&out, k), b.crc);
            assert!(out == gold[at..at + out.len()]);
            at += out.len();
            state.set(state.get().rotate_left(1) ^ b.crc);
        },
        |expected| assert_eq!(state.replace(0), expected),
    );
    assert_eq!(at, gold.len());
    assert_eq!(n, 233);
    println!("{n} blocks, {at} bytes with residuals verified. visits, packets, dictionary, literal bytes, packet bytes, header bytes {counts:?}");
}
