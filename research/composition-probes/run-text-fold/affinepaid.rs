#![forbid(unsafe_code)]
mod affine;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let file = fs::read_to_string(format!("halo-{}.csv", args[2])).unwrap();
    let mut expected = file
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|x| x.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[1..4] == [1, 32, 16]);
    let mut kernel = affine::Product::default();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let mut counts = String::from("id,n,thinruns,k1,k2,k4,k8,k16,w16,fixes,jumps,literals,space\n");
    for b in &blocks {
        let a = expected.next().unwrap();
        assert_eq!(a[0], b.id);
        assert!(kernel.build(b.r.records(), b.n as u32, b.p));
        let [thin, k1, k2, k4, k8, k16] = kernel.fingerprint();
        let width = kernel.final_width() as usize;
        assert_eq!(b.expected[3], thin + k1);
        let words = k1 + 2 * k2 + 4 * k4 + 8 * k8 + 16 * k16;
        assert_eq!(
            [k1, k16, width, k1 + k2 + k4 + k8 + k16, words],
            [a[6], a[8], a[9], a[10], a[14]]
        );
        let (test, jumps, literals) = kernel.test();
        assert_eq!([jumps, literals], [a[22], a[23]]);
        counts += &format!(
            "{},{},{thin},{k1},{k2},{k4},{k8},{k16},{width},{},{jumps},{literals},{}\n",
            b.id,
            b.n,
            kernel.corrections,
            kernel.memory()
        );
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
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
    fs::write(&args[3], counts).unwrap();
    eprintln!("{}: {} Open blocks, every lane of all five levels, control counts, all bytes, CRC; capacity {} bytes",args[2],blocks.len(),kernel.memory());
    println!("group,rep,id,arm,ns");
    let mut rows = Vec::new();
    for rep in 0..5 {
        for m in 0..4 {
            let arm = if rep % 2 == 0 { m } else { 3 - m };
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
                        assert!(kernel.parse(r, n, b.p));
                        black_box(&kernel);
                        "parse"
                    }
                    2 => {
                        assert!(kernel.base(r, n, b.p));
                        black_box(&kernel);
                        "base"
                    }
                    _ => {
                        assert!(kernel.build(r, n, b.p));
                        black_box(&kernel);
                        "affine"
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
