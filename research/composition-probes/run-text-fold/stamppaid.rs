#![forbid(unsafe_code)]
mod fringebuild;
use fringebuild::Book;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut b = Book::<16>::default();
    let mut ordinary = Book::<16>::default();
    let mut open = OpenCells::default();
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    let raw = fs::read_to_string(format!("starts-{}.csv", args[2])).unwrap();
    let mut reference = raw.lines().skip(1).map(|r| {
        r.split(',')
            .map(|s| s.parse::<usize>().unwrap())
            .collect::<Vec<_>>()
    });
    let mut counts = String::from("id,n,m,raw,stamps,visits,book,space\n");
    for z in &blocks {
        let r = z.r.records();
        let n = z.n as u32;
        let p = z.p;
        let a = reference.next().unwrap();
        assert!(b.starts(r, n, p));
        assert!(ordinary.build(r, n, p));
        b.verify(&ordinary);
        assert_eq!(ordinary.census(), a[2..]);
        assert_eq!([z.id, z.n], [a[0], a[1]]);
        let (test, v) = b.test_starts();
        let (old, m, _, _) = ordinary.test();
        assert_eq!(m, v);
        buf.clear();
        assert!(open.invert_runs(&z.r, z.n, p, &mut buf, k));
        assert!(test == old && test == buf);
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), z.crc);
        counts += &format!(
            "{},{},{},{},{},{v},{},{}\n",
            z.id,
            z.n,
            b.counts()[0],
            a[2],
            a[5],
            b.space()[0],
            b.space()[1]
        );
    }
    assert!(reference.next().is_none());
    fs::write(&args[3], counts).unwrap();
    eprintln!("{} all {} Open, every slot and code matches M1, census matches, all bytes and CRC, book/total {:?}",args[2],blocks.len(),b.space());
    let mut times = Vec::new();
    for rep in 0..5 {
        for i in 0..4 {
            let arm = if rep % 2 == 0 { i } else { 3 - i };
            for z in &blocks {
                let r = z.r.records();
                let n = z.n as u32;
                let p = z.p;
                let now = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&z.r, z.n, p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(b.trace(r, n, p));
                        black_box(&b);
                        "book"
                    }
                    2 => {
                        assert!(ordinary.build(r, n, p));
                        black_box(&ordinary);
                        "direct"
                    }
                    _ => {
                        assert!(b.starts(r, n, p));
                        black_box(&b);
                        "starts"
                    }
                };
                times.push((rep, z.id, name, now.elapsed().as_nanos()))
            }
        }
    }
    println!("group,rep,id,arm,ns");
    for (rep, id, name, ns) in times {
        println!("{},{rep},{id},{name},{ns}", args[2])
    }
}
