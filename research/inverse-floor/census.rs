#![forbid(unsafe_code)]
mod lap;
use std::collections::HashSet;
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut counts = [[[0usize; 8]; 5]; 5];
    let hs = [4, 8, 16, 32, 64];
    let ms = [1, 4, 8, 16, 32];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let k = mibz2::Kernels::detect();
            let mut out = vec![];
            mibz2::rle::unrle(&l.bytes, &mut out, k).unwrap();
            assert_eq!(mibz2::crc::crc32(&out, k), b.crc);
            for (a, h) in hs.into_iter().enumerate() {
                for (j, m) in ms.into_iter().enumerate() {
                    let c = &mut counts[a][j];
                    c[0] += 1;
                    c[1] += l.bytes.len();
                    let mut dict = HashSet::<Vec<u8>>::new();
                    l.pairs(h, m, |x, y| {
                        c[2] += x.len();
                        if !y.is_empty() && !dict.contains(y) {
                            dict.insert(y.to_vec());
                            c[3] += y.len();
                            c[4] += 1;
                        }
                        let (u, v) = (x.len().div_ceil(32), y.len().div_ceil(32));
                        c[5] += u + v;
                        c[6] += u.max(v);
                        c[7] += 1;
                    });
                }
            }
        },
        |_| {},
    );
    println!("h\tmin\tblocks\tn\tliterals\tdict\twords\tchunks\tpaired\tislands\tbytes\tratio\tadvance\tpass");
    for (a, h) in hs.into_iter().enumerate() {
        for (j, m) in ms.into_iter().enumerate() {
            let [b, n, l, d, w, c, p, i] = counts[a][j];
            let size = l + d + 4 * c + 32 * b;
            println!(
                "{h}\t{m}\t{b}\t{n}\t{l}\t{d}\t{w}\t{c}\t{p}\t{i}\t{size}\t{:.5}\t{:.3}\t{}",
                size as f64 / n as f64,
                n as f64 / c as f64,
                100 * size <= 45 * n && c * 13 <= n && l * 4 <= n
            );
        }
    }
}
