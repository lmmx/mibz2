#![forbid(unsafe_code)]
mod subsetbuild;
use subsetbuild::Product;
include!("input.rs");
fn check<const T: u32, const JOIN: bool>(
    g: &str,
    k: Kernels,
    kernel: &mut Product<T, JOIN>,
    blocks: &[Block],
    counts: &mut String,
) {
    let file = fs::read_to_string(format!("subset-{g}.csv")).unwrap();
    let mut rows = file
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|v| v.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[1..4] == [T as usize, JOIN as usize, 1]);
    let mut open = OpenCells::default();
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    for b in blocks {
        let z = rows.next().unwrap();
        assert_eq!([z[0], z[4], z[5]], [b.id, b.n, b.expected[3]]);
        assert!(
            kernel.build(b.r.records(), b.n as u32, b.p),
            "{g} id {} T{T}",
            b.id
        );
        let stats = kernel.counts();
        assert_eq!(
            stats,
            [z[6], z[7], z[11], z[12], z[17], z[24], z[31]],
            "block {} {g} T{T}",
            b.id
        );
        let (test, steps) = kernel.test();
        assert_eq!(steps, z[6]);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        if buf != test {
            panic!(
                "block {} {g} T{T} diff {:?}",
                b.id,
                buf.iter().zip(&test).position(|(a, b)| a != b)
            )
        }
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        *counts += &format!(
            "{},{T},{},{},{},{}\n",
            b.id,
            JOIN as usize,
            b.n,
            stats.map(|v| v.to_string()).join(","),
            kernel.memory()
        );
    }
    assert!(rows.next().is_none());
    eprintln!(
        "{g} T{T} merged={JOIN}, {} Open blocks, shape and bytes and CRC exact, capacity {}",
        blocks.len(),
        kernel.memory()
    )
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut a = Product::<8, false>::default();
    let mut b = Product::<16, true>::default();
    let mut counts = String::from("id,t,merged,n,m,arcs,roots,steps,exits,letters,seed,space\n");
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
        for i in 0..7 {
            let arm = if rep % 2 == 0 { i } else { 6 - i };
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
                        assert!(a.base(r, n, p));
                        black_box(&a);
                        "base8"
                    }
                    2 => {
                        assert!(a.trace(r, n, p));
                        black_box(&a);
                        "trace8"
                    }
                    3 => {
                        assert!(a.build(r, n, p));
                        black_box(&a);
                        "direct8"
                    }
                    4 => {
                        assert!(b.base(r, n, p));
                        black_box(&b);
                        "base16"
                    }
                    5 => {
                        assert!(b.trace(r, n, p));
                        black_box(&b);
                        "trace16"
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
