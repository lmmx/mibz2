#![forbid(unsafe_code)]
mod dag;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let expected = fs::read_to_string(format!("feedback-{}.csv", args[2])).unwrap();
    let mut expected = expected.lines().skip(1).step_by(8);
    let mut kernel = dag::Dag::default();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let mut checks =
        String::from("id,n,wide,units,edges,order,parts,bands,H,cuts,feedback,arrivals,space\n");
    for b in &blocks {
        let a: Vec<_> = expected
            .next()
            .unwrap()
            .split(',')
            .map(|x| x.parse::<usize>().unwrap())
            .collect();
        assert_eq!([a[0], a[1], a[2]], [b.id, 0, 0]);
        let r = b.r.records();
        assert!(kernel.build(r, b.n as u32, b.p), "failed {}", b.id);
        let [w, u, edges, order, parts, bands, t] = kernel.fingerprint();
        let c = kernel.count;
        assert_eq!(
            [w, u, edges, order, bands, t],
            [a[3], a[4], a[5], a[3], a[22], a[24]]
        );
        assert_eq!(w + u, b.expected[3]);
        assert_eq!(
            [c.cuts as usize, c.feedback as usize, c.arrival as usize],
            [a[11], a[12], a[14]]
        );
        checks += &format!(
            "{},{},{w},{u},{edges},{order},{parts},{bands},{t},{},{},{},{}\n",
            b.id,
            b.n,
            c.cuts,
            c.feedback,
            c.arrival,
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
        assert_eq!(crc::crc32(&out, k), b.crc)
    }
    assert!(expected.next().is_none());
    fs::write(&args[3], checks).unwrap();
    eprintln!(
        "{}: {} Open blocks, exact counts, bytes and CRC; capacity {} bytes",
        args[2],
        blocks.len(),
        kernel.memory()
    );
    println!("group,rep,id,arm,ns");
    let mut rows = Vec::new();
    for rep in 0..5 {
        for m in 0..5 {
            let arm = if rep % 2 == 0 { m } else { 4 - m };
            for b in &blocks {
                let r = b.r.records();
                let n = b.n as u32;
                let start = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(kernel.prepare(r, n, b.p));
                        black_box(&kernel);
                        "prepare"
                    }
                    2 => {
                        assert!(kernel.zip(r, n, b.p));
                        black_box(&kernel);
                        "graph"
                    }
                    3 => {
                        assert!(kernel.schedule(r, n, b.p));
                        black_box(&kernel);
                        "schedule"
                    }
                    _ => {
                        assert!(kernel.build(r, n, b.p));
                        black_box(&kernel);
                        "dag"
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
