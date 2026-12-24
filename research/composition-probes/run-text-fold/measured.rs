#![forbid(unsafe_code)]
mod builder;
use builder::Builder;
include!("input.rs");

fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut kernel = Builder::default();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut max_tape = 0;
    for b in &blocks {
        let a = &b.expected;
        let r = b.r.records();
        assert!(kernel.build::<true>(r, b.n as u32, b.p), "failed {}", b.id);
        let (d, e, f, g, h, t) = kernel.fingerprint();
        assert_eq!(
            (d, e, f, g, h),
            (a[6], a[7], a[11], a[12], a[13]),
            "block {}",
            b.id
        );
        max_tape = max_tape.max(t);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        let test = kernel.check(b.n);
        if buf != test {
            panic!(
                "block {} mismatch at {:?}",
                b.id,
                buf.iter().zip(&test).position(|(a, b)| a != b)
            )
        }
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        assert!(kernel.build::<false>(r, b.n as u32, b.p));
        assert_eq!(kernel.fingerprint(), (d, e, f, g, h, 256));
    }
    eprintln!(
        "{}: {} Open blocks, exact geometry, all bytes and CRC; capacity {} bytes, peak tape {}",
        args[2],
        blocks.len(),
        kernel.memory(),
        max_tape
    );
    println!("group,rep,id,arm,ns");
    let mut rows = Vec::new();
    for rep in 0..5 {
        for m in 0..4 {
            let arm = if rep % 2 == 0 { m } else { 3 - m };
            for b in &blocks {
                let r = b.r.records();
                let start = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(kernel.prepare(r, b.n as u32, b.p));
                        black_box(&kernel);
                        "prepare"
                    }
                    2 => {
                        assert!(kernel.build::<false>(r, b.n as u32, b.p));
                        black_box(&kernel);
                        "geometry"
                    }
                    _ => {
                        assert!(kernel.build::<true>(r, b.n as u32, b.p));
                        black_box(&kernel);
                        "forest"
                    }
                };
                rows.push((rep, b.id, name, start.elapsed().as_nanos()))
            }
        }
    }
    for (rep, id, arm, ns) in rows {
        println!("{},{rep},{id},{arm},{ns}", args[2])
    }
}
