#![forbid(unsafe_code)]
mod sparse;
include!("input.rs");

fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut kernel = sparse::Sparse::default();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let mut counts=String::from("id,n,wide,intervals,units,bands,H,factors,copies,long,inspected,descend,advanced,max_probes,space\n");
    for b in &blocks {
        let r = b.r.records();
        assert!(kernel.build::<true>(r, b.n as u32, b.p), "failed {}", b.id);
        let (w, i, u, a, t) = kernel.fingerprint();
        let c = kernel.counts;
        assert_eq!(c.letters as usize, t);
        assert_eq!(c.advanced + c.copies + c.descend, c.inspected);
        counts += &format!(
            "{},{},{w},{i},{u},{a},{t},{},{},{},{},{},{},{},{}\n",
            b.id,
            b.n,
            c.factors,
            c.copies,
            c.long,
            c.inspected,
            c.descend,
            c.advanced,
            c.max_probes,
            kernel.memory()
        );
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
        assert_eq!(kernel.fingerprint(), (w, i, u, a, 0));
        assert_eq!(kernel.counts.inspected, c.inspected);
        assert_eq!(kernel.counts.letters, c.letters);
        assert!(w + u >= b.expected[3] && w + u <= b.expected[3] + 2);
    }
    fs::write(&args[3], counts).unwrap();
    eprintln!(
        "{}: {} Open blocks, exact bytes and CRC; capacity {} bytes",
        args[2],
        blocks.len(),
        kernel.memory()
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
                        "sparse"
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
