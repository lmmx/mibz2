#![forbid(unsafe_code)]
mod forestqueue;
mod peel;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let mut b = peel::Peel::default();
    let (mut buf, mut out, mut encoded) = (Vec::new(), Vec::new(), Vec::new());
    let mut open = OpenCells::default();
    if args.len() == 1 {
        let mut count = 0;
        let mut plain = mibz2::bwt::Plain::default();
        for (q, lim) in [(2usize, 9), (3, 7)] {
            for n in 1..=lim {
                for mut x in 0..q.pow(n) {
                    let mut l = Vec::new();
                    let mut r = Vec::new();
                    let mut freq = [0; 256];
                    for _ in 0..n {
                        let c = (x % q) as u8;
                        x /= q;
                        l.push(c);
                        r.push((c as u16) << 8 | 1);
                        freq[c as usize] += 1
                    }
                    for p in 0..n {
                        buf.clear();
                        plain.invert(&l, &freq, p, &mut buf);
                        for i in 0..peel::NAMES.len() {
                            b.build(i, &r, n, p);
                            b.check(&mut encoded);
                            assert_eq!(encoded, buf, "L {l:?} p {p} policy {i}");
                            count += 1;
                        }
                    }
                }
            }
        }
        println!("{count} exact range forests");
        return;
    }
    let blocks = load("external", &args[1], &args[2], k);
    println!("id,n,mode,{}", peel::KEYS);
    for a in blocks {
        buf.clear();
        assert!(open.invert_runs(&a.r, a.n, a.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), a.crc);
        for (i, name) in peel::NAMES.iter().enumerate() {
            let counts = b.build(i, a.r.records(), a.n as u32, a.p);
            assert!(b.check(&mut encoded));
            assert!(encoded == buf);
            println!(
                "{},{},{name},{}",
                a.id,
                a.n,
                counts.map(|x| x.to_string()).join(",")
            );
        }
    }
}
