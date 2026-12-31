// Untimed, linked separately to each release rlib.
#![forbid(unsafe_code)]
use mibz2::BzReader;
use std::io::{self, Cursor, Read, Write};

struct Parts(Cursor<Vec<u8>>, usize);

impl Read for Parts {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let n = self.1.min(dst.len());
        self.0.read(&mut dst[..n])
    }
}

fn check(mut r: impl Read) {
    let mut bytes = Vec::new();
    let result = r.read_to_end(&mut bytes);
    let hash = bytes
        .iter()
        .fold(0_u64, |a, &b| a.rotate_left(5).wrapping_mul(31) ^ b as u64);
    println!("{} {hash:016x} {result:?}", bytes.len());
}

fn seam(data: &[u8], size: usize) {
    let d = mibz2::StreamDecoder::workers(6, 6, mibz2::Kernels::detect(), true);
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(size) {
                if d.write(c.to_vec()).is_err() {
                    return;
                }
            }
            d.close();
        });
        let mut buf = vec![0; 32767];
        let mut n = 0;
        let mut h = 0_u64;
        loop {
            match d.read(&mut buf) {
                Ok(0) => {
                    println!("seam {size} {n} {h} eof");
                    break;
                }
                Ok(k) => {
                    n += k;
                    for &b in &buf[..k] {
                        h = h.rotate_left(7).wrapping_mul(31) ^ b as u64;
                    }
                }
                Err(e) => {
                    println!("seam {size} {n} {h} {e:?}");
                    d.cancel();
                    break;
                }
            }
        }
    });
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args[1] == "edge" {
        let bytes = std::fs::read(&args[2]).unwrap();
        let head = &bytes[..200_000];
        for n in [0, 3, 4, 10, 15, 16383, 16384, 65537, 131071, 160000, 199999] {
            check(BzReader::parallel(Cursor::new(head[..n].to_vec()), 10));
        }
        for offset in [0, 4, 10, 16, 42, 53, 8100, 49634, 71425, 107904, 170001] {
            let mut data = head.to_vec();
            data[offset..offset + 6].copy_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
            check(BzReader::parallel(Cursor::new(data), 10));
        }
        let short = std::fs::read(&args[3]).unwrap();
        let mut empty = b"BZh1\x17\x72\x45\x38\x50\x90\0\0\0\0".repeat(1200);
        empty.extend(&short);
        for mut data in [short.clone(), empty, short.repeat(2)] {
            check(BzReader::parallel(Cursor::new(data.clone()), 10));
            let n = data.len();
            data[n - 2] ^= 2;
            check(BzReader::parallel(Cursor::new(data.clone()), 10));
            data[n - 2] ^= 2;
            data.push(0x55);
            check(BzReader::parallel(Cursor::new(data), 10));
        }
        for chunk in [511, 16384, 65535, 131073, 524288] {
            check(BzReader::parallel(
                Parts(Cursor::new(head.to_vec()), chunk),
                10,
            ));
        }
        for size in [511, 16384, 65535, 131073, 524288] {
            seam(head, size);
            seam(&short, size);
        }
        for n in [0, 1, 17, 65539] {
            let mut r = BzReader::parallel(Cursor::new(bytes.clone()), 10);
            let mut buf = vec![0; n];
            r.read_exact(&mut buf).unwrap();
            drop(r);
            println!("early drop {n}");
        }
        return;
    }
    let threads = args[1].parse().unwrap();
    let mut r = BzReader::parallel(std::fs::File::open(&args[2]).unwrap(), threads);
    eprintln!(
        "requested {threads} actual {:?}",
        r.parallel_decoder().map(|d| (d.threads(), d.window()))
    );
    let mut out = io::stdout().lock();
    let mut buf = vec![0u8; 4 << 20];
    loop {
        let n = r.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).unwrap();
    }
}
