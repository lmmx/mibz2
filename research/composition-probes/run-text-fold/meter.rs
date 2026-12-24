#![forbid(unsafe_code)]
mod acquire;
mod implicit;
use acquire::A;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("quotient", &args[1], &args[2], k);
    let mut a = A::default();
    let mut lazy = implicit::B::default();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    let mut out = Vec::new();
    for b in &blocks {
        let r = b.r.records();
        a.scatter(r, b.p);
        a.align();
        assert!(a.pull());
        a.check(r, b.p);
        assert!(r
            .windows(2)
            .all(|w| w[0] >> 8 != w[1] >> 8 || w[0] & 255 == 127));
        lazy.scatter(r, b.p);
        lazy.zip();
        lazy.check(&a);
        assert_eq!(a.runs.len(), b.expected[3]);
        assert_eq!(a.chains.len(), b.expected[4]);
        assert_eq!(a.groups.len(), b.expected[5]);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
    }
    eprintln!("{}: {} Open blocks, chain coverage, labels, marks and Open CRC OK; max A capacity {} bytes",args[2],blocks.len(),a.memory());
    eprintln!("lazy expressions exact, capacity {} bytes", lazy.memory());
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
                        lazy.scatter(r, b.p);
                        black_box(&lazy);
                        "bins"
                    }
                    2 => {
                        lazy.scatter(r, b.p);
                        lazy.zip();
                        black_box(&lazy);
                        "ports"
                    }
                    _ => {
                        lazy.scatter(r, b.p);
                        lazy.zip();
                        black_box(lazy.touch());
                        "touch"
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
