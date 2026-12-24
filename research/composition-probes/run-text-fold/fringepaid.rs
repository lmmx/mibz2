#![forbid(unsafe_code)]
mod fringebuild;
use fringebuild::Book;
include!("input.rs");
fn check<const T: u32>(
    g: &str,
    k: Kernels,
    f: &mut Book<T>,
    blocks: &[Block],
    counts: &mut String,
) {
    let raw = fs::read_to_string(format!("fringe-{g}.csv")).unwrap();
    let mut rows = raw
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|s| s.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[1..3] == [1, T as usize]);
    let mut open = OpenCells::default();
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    for b in blocks {
        let z = rows.next().unwrap();
        assert_eq!([z[0], z[3], z[4]], [b.id, b.n, b.expected[3]]);
        let r = b.r.records();
        assert!(f.index(r, b.n as u32, b.p));
        let sparse = f.sparse_test();
        let single = f.indexed_space();
        assert!(f.build(r, b.n as u32, b.p));
        let a = f.counts();
        assert_eq!(
            a[..9],
            [
                z[5],
                z[6],
                z[4] - z[6],
                z[9],
                z[14],
                z[10],
                z[12],
                z[18],
                z[24]
            ],
            "block {} {g} T{T}",
            b.id
        );
        assert!(a[9] <= 511 + z[13]);
        let (test, v, l, h) = f.test();
        assert!(v == z[5] || v + 1 == z[5]);
        assert!(l.abs_diff(z[22]) <= 1);
        assert!(h.abs_diff(z[23]) <= 18);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        for t in [&sparse, &test] {
            if &buf != t {
                panic!(
                    "block {} {g} T{T} diff {:?}",
                    b.id,
                    buf.iter().zip(t).position(|(x, y)| x != y)
                )
            }
        }
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        let [book, direct] = f.space();
        *counts += &format!(
            "{},{T},{},{},{v},{l},{h},{book},{single},{direct},{}\n",
            b.id,
            b.n,
            a.map(|x| x.to_string()).join(","),
            direct + single - book
        );
    }
    assert!(rows.next().is_none());
    eprintln!(
        "{g} T{T}, {} Open, both exact, all M visits, bytes and CRC, book/direct {:?}, indexed {}",
        blocks.len(),
        f.space(),
        f.indexed_space()
    );
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut a = Book::<8>::default();
    let mut b = Book::<16>::default();
    let mut counts=String::from("id,t,n,m,k,raw,steps,push,leaves,eq,tape,seed,codes,visits,long,area,book,index,direct,both\n");
    check(&args[2], k, &mut a, &blocks, &mut counts);
    check(&args[2], k, &mut b, &blocks, &mut counts);
    fs::write(&args[3], counts).unwrap();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    for z in &blocks {
        buf.clear();
        assert!(open.invert_runs(&z.r, z.n, z.p, &mut buf, k))
    }
    let mut times = Vec::new();
    for rep in 0..5 {
        for i in 0..9 {
            let arm = if rep % 2 == 0 { i } else { 8 - i };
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
                        assert!(a.gather(r, n, p));
                        black_box(&a);
                        "gather8"
                    }
                    2 => {
                        assert!(a.trace(r, n, p));
                        black_box(&a);
                        "book8"
                    }
                    3 => {
                        assert!(a.index(r, n, p));
                        black_box(&a);
                        "index8"
                    }
                    4 => {
                        assert!(a.build(r, n, p));
                        black_box(&a);
                        "direct8"
                    }
                    5 => {
                        assert!(b.gather(r, n, p));
                        black_box(&b);
                        "gather16"
                    }
                    6 => {
                        assert!(b.trace(r, n, p));
                        black_box(&b);
                        "book16"
                    }
                    7 => {
                        assert!(b.index(r, n, p));
                        black_box(&b);
                        "index16"
                    }
                    _ => {
                        assert!(b.build(r, n, p));
                        black_box(&b);
                        "direct16"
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
