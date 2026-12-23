//! Staged only: `into_fuzz SECONDS SEED`. One `OutputBuffer` for the whole run: each case, good or
//! damaged, small or large, on either route, must give `decode_parallel`'s bytes or its very error,
//! and libbzip2 must agree with every accepted one. An error must leave no more memory held than before.
//! Some cases put a fault in front of streams that decode to far more than they take.
use mibz2::parallel::{with_machine, Machine};
use std::io::{Read, Write};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 8) % n.max(1) as u64) as usize
    }
}
fn bz2(v: &[u8], level: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    e.write_all(v).unwrap();
    e.finish().unwrap()
}
fn plain(r: &mut Rng) -> Vec<u8> {
    let most = [10, 5_000, 200_000, 1_200_000][r.below(4)];
    let n = 1 + r.below(most);
    match r.below(5) {
        0 => vec![r.below(256) as u8; n * (1 + r.below(12))],
        1 => (0..n).map(|_| r.below(256) as u8).collect(),
        2 => { let k = 2 + r.below(5); (0..n).map(|i| (i % k) as u8).collect() }
        3 => (0..n / 3 + 1).flat_map(|_| { let b = r.below(4) as u8; std::iter::repeat(b).take(1 + r.below(9)) }).collect(),
        _ => (0..n / 5 + 1).flat_map(|_| *[b"alpha", b"beta ", b"gamma", b"\nfoo ", b"12345"][r.below(5)]).collect(),
    }
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let mut r = Rng(a[1].wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let t = std::time::Instant::now();
    let pool: Vec<Vec<u8>> = (0..24).map(|_| { let v = plain(&mut r); bz2(&v, 1 + r.below(9) as u32) }).collect();
    let bomb = bz2(&vec![0; 20_000_000], 9);
    let mut out = mibz2::OutputBuffer::new();
    let (mut n, mut bad, mut direct, mut grew, mut released) = (0u64, 0u64, 0u64, 0u64, 0u64);
    while t.elapsed().as_secs() < a[0] {
        let mut z = pool[r.below(pool.len())].clone();
        for _ in 0..r.below(3) {
            z.extend_from_slice(&pool[r.below(pool.len())]);
        }
        let head = z.len(); // (damage falls here)
        if r.below(12) == 0 {
            for _ in 0..1 + r.below(4) {
                z.extend_from_slice(&bomb);
            }
        }
        for _ in 0..r.below(3) {
            let at = r.below(z.len().min(head));
            match r.below(6) {
                0 | 1 => z[at] ^= 1 << r.below(8),
                2 => z.truncate(at + 1),
                3 => { let e = (at + r.below(80)).min(z.len()); z.drain(at..e); }
                4 => { let e = (at + r.below(80)).min(z.len()); let c = z[at..e].to_vec(); z.splice(at..at, c); }
                _ => z.extend_from_slice(b"\x31\x41\x59\x26\x53\x59\x00\x00"),
            }
            if z.is_empty() { z.push(b'B'); }
        }
        let m = if r.below(3) > 0 { Machine::of(8 + r.below(5), 2, 20 << 20) } else { Machine::of(4, 1, 8 << 20) };
        let threads = [1, 4, 8, 10, 16][r.below(5)];
        let (held, was) = (out.trace().room, bad);
        with_machine(m, || {
            let want = mibz2::decode_parallel(&z, threads);
            let got = mibz2::decode_parallel_into(&z, threads, &mut out);
            let same = match (&got, &want) {
                (Ok(a), Ok(b)) => *a == &b[..],
                (Err(a), Err(b)) => a == b,
                _ => false,
            };
            if !same {
                std::fs::write("into-fuzz-failure.bz2", &z).unwrap();
                panic!("case {n} at {threads} threads differs");
            }
            if let Ok(v) = got {
                let mut lib = Vec::new();
                bzip2::read::MultiBzDecoder::new(&z[..]).read_to_end(&mut lib).expect("libbzip2 rejects an accepted input");
                assert!(lib == v, "case {n}: libbzip2 differs");
            } else {
                bad += 1;
            }
        });
        if bad > was {
            assert!(out.trace().room <= held, "case {n}: an error kept {} bytes more", out.trace().room - held);
        }
        direct += out.trace().direct as u64;
        grew += (out.trace().grows > 0) as u64;
        if r.below(9) == 0 { out.release(); released += 1; }
        n += 1;
    }
    println!("seed {}: {n} cases, {bad} rejected by both, {direct} on the direct route, {grew} grew during the decode, {released} releases: ok", a[1]);
}
