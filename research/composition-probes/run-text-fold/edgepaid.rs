#![forbid(unsafe_code)]
mod window;
include!("input.rs");
fn check<const B: u32, const FAST: bool>(
    k: Kernels,
    blocks: &[Block],
    file: &str,
    counts: &mut String,
    product: &mut window::Program<B>,
) {
    let mut expected = file
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|x| x.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[2] == B as usize);
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    for b in blocks {
        let a = expected.next().unwrap();
        assert_eq!(a[0], b.id);
        assert!(product.build::<FAST>(b.r.records(), b.n as u32, b.p));
        let [paths, positive, h, covered, choices, extra] = product.windows.counts();
        let [pieces, desc, slots] = product.counts();
        assert_eq!(slots, covered);
        assert_eq!(
            [paths, positive, h, covered],
            [a[6], a[7], a[8], a[12]],
            "block {}, B={}, fast={}",
            b.id,
            B,
            FAST
        );
        let (test, jumps) = product.test(b.r.records());
        assert_eq!(jumps, a[24]);
        *counts += &format!(
            "{},{},{B},{},{paths},{positive},{h},{covered},{choices},{extra},{jumps},{pieces},{desc},{slots},{}\n",
            b.id,
            b.n,
            FAST as u8,
            product.memory()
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
        assert_eq!(crc::crc32(&out, k), b.crc);
    }
    assert!(expected.next().is_none());
    eprintln!(
        "B {B} doubling {FAST} {} Open blocks, exact census, every byte and CRC, capacity {} bytes",
        blocks.len(),
        product.memory()
    );
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let file = fs::read_to_string(format!("overlap-{}.csv", args[2])).unwrap();

    let mut e = window::Program::<32>::default();
    let mut counts = String::from(
        "id,n,b,fast,paths,positive,H,covered,choices,extra,jumps,pieces,desc,slots,capacity\n",
    );
    check::<32, false>(k, &blocks, &file, &mut counts, &mut e);
    fs::write(&args[3], counts).unwrap();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    for z in &blocks {
        buf.clear();
        assert!(open.invert_runs(&z.r, z.n, z.p, &mut buf, k));
    }
    let mut rows = Vec::new();
    println!("group,rep,id,arm,ns");
    for rep in 0..5 {
        for m in 0..4 {
            let arm = if rep % 2 == 0 { m } else { 3 - m };
            for z in &blocks {
                let r = z.r.records();
                let n = z.n as u32;
                let start = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&z.r, z.n, z.p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(e.windows.build::<false>(r, n, z.p));
                        black_box(&e.windows);
                        "windows"
                    }
                    2 => {
                        let mut temp = [0; 256];
                        assert!(e.prepare::<false>(r, n, z.p, &mut temp));
                        black_box((&e, &temp));
                        "prepare"
                    }
                    _ => {
                        assert!(e.build::<false>(r, n, z.p));
                        black_box(&e);
                        "publish"
                    }
                };
                rows.push((rep, z.id, name, start.elapsed().as_nanos()))
            }
        }
    }
    for (rep, id, arm, ns) in rows {
        println!("{},{rep},{id},{arm},{ns}", args[2]);
    }
}
