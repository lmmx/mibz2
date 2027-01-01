//! Differential test of `BzReader::parallel`'s chunk-indexed reader against 0.5.42's reader.
//!
//! `cargo run --release -- SEED SECONDS wikidata.bz2 text.bz2`, from this directory. Exits 1 on a
//! difference where the source did not fail, leaving the input in the temporary directory.
use mibz2::parallel::{with_machine, Machine};
use mibz2::{BzReader, Kernels};
use std::io::{self, BufRead, Read, Write};
use std::time::{Duration, Instant};
struct R(u64);
impl R {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn b(&mut self, k: usize) -> usize {
        (self.n() % k as u64) as usize
    }
}
#[derive(Clone)]
struct Src {
    d: std::sync::Arc<Vec<u8>>,
    p: usize,
    step: usize,
    fail: Option<usize>,
    intr: bool,
    c: usize,
    rng: u64,
}
impl Read for Src {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.c += 1;
        if self.intr && self.c % 7 == 3 {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let lim = self.fail.unwrap_or(self.d.len()).min(self.d.len());
        if self.p >= lim {
            return if self.fail.is_some() {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "boom"))
            } else {
                Ok(0)
            };
        }
        let mut r = R(self.rng | 1);
        let s = if self.step == 0 {
            1 + r.b(300_000)
        } else {
            self.step
        };
        self.rng = r.n();
        let n = b.len().min(s).min(lim - self.p);
        b[..n].copy_from_slice(&self.d[self.p..self.p + n]);
        self.p += n;
        Ok(n)
    }
}
fn drain(mut r: impl BufRead, mode: usize, seed: u64) -> (Vec<u8>, String) {
    let mut o = Vec::new();
    let mut g = R(seed | 1);
    let e = match mode {
        0 => r.read_to_end(&mut o).err(),
        1 => {
            let mut b = vec![0; 1 + g.b(200_000)];
            loop {
                match r.read(&mut b) {
                    Ok(0) => break None,
                    Ok(n) => o.extend_from_slice(&b[..n]),
                    Err(e) => break Some(e),
                }
            }
        }
        _ => loop {
            let n = match r.fill_buf() {
                Ok(x) => {
                    if x.is_empty() {
                        break None;
                    }
                    let n = 1 + g.b(x.len());
                    o.extend_from_slice(&x[..n]);
                    n
                }
                Err(e) => break Some(e),
            };
            r.consume(n);
            if g.b(3) == 0 {
                let mut b = [0; 77];
                match r.read(&mut b) {
                    Ok(n) => o.extend_from_slice(&b[..n]),
                    Err(e) => break Some(e),
                }
            }
        },
    };
    (
        o,
        e.map(|e| format!("{:?} {}", e.kind(), e))
            .unwrap_or_default(),
    )
}
fn bz(d: &[u8], l: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(l));
    e.write_all(d).unwrap();
    e.finish().unwrap()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a[1].parse().unwrap();
    let secs: u64 = a[2].parse().unwrap();
    let wiki = std::fs::read(&a[3]).unwrap();
    let text = std::fs::read(&a[4]).unwrap();
    let mut g = R(seed.wrapping_mul(0x9e3779b97f4a7c15) | 1);
    let t0 = Instant::now();
    let (mut n, mut errs, mut took, mut iodiff, mut drops) = (0, 0, 0, 0, 0);
    // streams of the wikidata corpus start at "BZh" byte boundaries
    let st: Vec<usize> = wiki
        .windows(10)
        .enumerate()
        .filter(|(_, w)| w.starts_with(b"BZh91AY&SY"))
        .map(|x| x.0)
        .collect();
    while t0.elapsed() < Duration::from_secs(secs) {
        let mut z = Vec::new();
        for _ in 0..1 + g.b(4) {
            match g.b(7) {
                0 => {
                    let i = g.b(st.len());
                    let j = (i + 1).min(st.len() - 1);
                    if st[i] < st[j] {
                        z.extend_from_slice(&wiki[st[i]..st[j]])
                    }
                }
                1 => {
                    let m = 1 + g.b(3_000_000);
                    let d: Vec<u8> = (0..m).map(|_| g.n() as u8).collect();
                    z.extend(bz(&d, 1 + g.b(9) as u32))
                }
                2 => {
                    let m = g.b(4_000_000);
                    z.extend(bz(&vec![b'a'; m], 1 + g.b(9) as u32))
                }
                3 => {
                    let m = g.b(3_000_000);
                    let p = 1 + g.b(40);
                    let d: Vec<u8> = (0..m).map(|i| (i % p) as u8).collect();
                    z.extend(bz(&d, 1 + g.b(9) as u32))
                }
                4 => {
                    let mut d = Vec::new();
                    for _ in 0..g.b(120_000) {
                        d.extend([0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
                        if g.b(4) == 0 {
                            d.push(g.n() as u8)
                        }
                    }
                    z.extend(bz(&d, 1 + g.b(9) as u32))
                }
                5 => z.extend(bz(&[], 9)),
                _ => z.extend_from_slice(&text),
            }
        }
        match g.b(8) {
            0 => {
                for _ in 0..1 + g.b(3) {
                    if !z.is_empty() {
                        let i = g.b(z.len());
                        z[i] ^= 1 << g.b(8)
                    }
                }
            }
            1 => {
                let k = g.b(z.len() + 1);
                z.truncate(k)
            }
            2 => {
                if z.len() > 10 {
                    let i = g.b(z.len());
                    let j = (i + g.b(5000)).min(z.len());
                    z.drain(i..j);
                }
            }
            3 => z.extend((0..g.b(20)).map(|_| g.n() as u8)),
            4 => {
                if z.len() > 20 {
                    let i = g.b(z.len() - 8);
                    z[i..i + 6].copy_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59])
                }
            }
            _ => {}
        }
        let fail = if g.b(6) == 0 {
            Some(g.b(z.len() + 1))
        } else {
            None
        };
        let src = Src {
            d: std::sync::Arc::new(z),
            p: 0,
            step: [0, 0, 1 << 20, 4096, 65536, 131072][g.b(6)],
            fail,
            intr: g.b(4) == 0,
            c: 0,
            rng: g.n(),
        };
        let t = [4, 5, 8, 10, 10, 16, 20][g.b(7)];
        let m = [4, 6, 10, 10][g.b(4)];
        let mode = g.b(3);
        let s2 = g.n();
        std::fs::write(
            std::env::temp_dir().join(format!("stream-critpath-{seed}.bz2")),
            &src.d[..],
        )
        .ok();
        let want = drain(
            BzReader::parallel_with(src.clone(), 3, 12, Kernels::detect()),
            mode,
            s2,
        );
        let r = with_machine(Machine::of(m, 2, 20 << 20), || {
            BzReader::parallel(src.clone(), t)
        });
        if r.parallel_decoder().is_none() {
            took += 1
        }
        if g.b(12) == 0 {
            let mut r = r;
            let mut b = vec![0; 1 + g.b(2_000_000)];
            let _ = r.read(&mut b);
            drop(r);
            drops += 1;
            n += 1;
            continue;
        }
        let got = drain(r, mode, s2);
        if !want.1.is_empty() {
            errs += 1
        }
        if got != want {
            if fail.is_some() && (got.0.starts_with(&want.0) || want.0.starts_with(&got.0)) {
                iodiff += 1;
                if iodiff < 8 {
                    println!(
                        "  io-fail differs: want {} bytes {:?}; got {} bytes {:?}",
                        want.0.len(),
                        want.1,
                        got.0.len(),
                        got.1
                    )
                }
            } else {
                println!(
                    "MISMATCH seed {seed} case {n} t{t} m{m} mode{mode}: want {} {:?} got {} {:?}",
                    want.0.len(),
                    want.1,
                    got.0.len(),
                    got.1
                );
                std::process::exit(1)
            }
        }
        n += 1;
    }
    println!("seed {seed}: {n} cases, {took} on the new reader, {errs} with errors, {drops} early drops, {iodiff} source failures that differ");
}
