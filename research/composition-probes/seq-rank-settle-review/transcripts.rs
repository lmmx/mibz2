// Review harness: one line per case (length, FNV hash of delivered bytes, terminal error), so two
// crates' transcripts can be compared. Cases: the file, then `n` seeded damaged copies.
use mibz2::BzReader;
use std::io::{BufRead, Read};
fn step<R: Read>(r: &mut BzReader<R>, buf: &mut [u8]) -> std::io::Result<usize> {
    if std::env::var_os("REV_BUF").is_none() {
        return r.read(buf);
    }
    let p = r.fill_buf()?;
    let k = p.len().min(buf.len());
    buf[..k].copy_from_slice(&p[..k]);
    r.consume(k);
    Ok(k)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: usize = a[1].parse().unwrap();
    for f in &a[2..] {
        let data = std::fs::read(f).unwrap();
        let name = f.rsplit('/').next().unwrap();
        let mut seed = 0x9E3779B97F4A7C15u64 ^ data.len() as u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let mut buf = vec![0u8; 65536];
        for i in 0..=n {
            let mut d = data.clone();
            if i > 0 {
                match i % 6 {
                    0 => {
                        let l = next() % d.len();
                        d.truncate(l)
                    }
                    1 => {
                        let j = 4 + next() % 20;
                        d[j] ^= 1 << (next() % 8)
                    }
                    2 => {
                        for _ in 0..3 {
                            let j = next() % d.len();
                            d[j] ^= 1 << (next() % 8)
                        }
                    }
                    3 => {
                        let j = next() % d.len();
                        let k = next() % d.len();
                        d.swap(j, k)
                    }
                    _ => {
                        let j = next() % d.len();
                        d[j] ^= 1 << (next() % 8)
                    }
                }
            }
            let mut r = BzReader::new(&d[..]);
            let (mut h, mut len) = (0xcbf29ce484222325u64, 0usize);
            let mut ends = Vec::new();
            while ends.len() < 3 {
                match step(&mut r, &mut buf) {
                    Ok(0) => ends.push("eof".to_string()),
                    Ok(k) => {
                        len += k;
                        for c in buf[..k].chunks(8) {
                            let mut w = [0u8; 8];
                            w[..c.len()].copy_from_slice(c);
                            h = (h ^ u64::from_le_bytes(w))
                                .wrapping_mul(0x100000001b3)
                                .rotate_left(23);
                        }
                    }
                    Err(e) => ends.push(format!("{e:?}")),
                }
            }
            println!("{name} {i} {len} {h:016x} {}", ends.join(" | "));
        }
    }
    #[cfg(review_hits)]
    eprintln!(
        "HITS attempts={} front={} settled={} constructed={}",
        mibz2::REV[0].load(std::sync::atomic::Ordering::Relaxed),
        mibz2::REV[1].load(std::sync::atomic::Ordering::Relaxed),
        mibz2::REV[2].load(std::sync::atomic::Ordering::Relaxed),
        mibz2::REV[3].load(std::sync::atomic::Ordering::Relaxed)
    );
}
