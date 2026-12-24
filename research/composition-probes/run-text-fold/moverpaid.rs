#![forbid(unsafe_code)]
mod tier;
include!("input.rs");
type Fold = tier::mover::Machine<128, 8>;
fn check(
    k: Kernels,
    blocks: &[Block],
    file: &str,
    counts: &mut String,
    f: &mut Fold,
    d: &mut tier::Fold<128, 8>,
    g: &str,
) {
    let moves = fs::read_to_string(format!("movcounts-{g}.csv")).unwrap();
    let mut ex = moves
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|s| s.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|x| x[1] == 128);
    let mut expect = file
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|v| v.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|x| x[1..3] == [128, 8]);
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    for b in blocks {
        let a = expect.next().unwrap();
        assert_eq!(a[0], b.id);
        assert_eq!(a[4], b.expected[3]);
        assert!(
            f.build(b.r.records(), b.n as u32, b.p),
            "not constructed {}",
            b.id
        );
        let [kt, m, kb, hb, j, pos, h, seed, steps, jumps] = f.data.counts();
        assert_eq!(
            [kt, m, j, pos, h, seed],
            [a[6], a[7], a[14], a[15], a[16], a[17]],
            "block {}",
            b.id
        );
        let [rec, advance, pre] = f.counts();
        let e = ex.next().unwrap();
        assert_eq!(
            [b.id, rec, advance, pre, kb, hb, steps, jumps],
            [e[0], e[4], e[12], e[22], a[5], a[9], e[10], e[11]]
        );
        assert!(d.build::<true>(b.r.records(), b.n as u32, b.p));
        assert!(f.matched(d));
        let (test, v) = f.data.test();
        assert_eq!(v, m);
        buf.clear();
        assert!(open.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        if test != buf {
            panic!(
                "block {} mismatch {:?}",
                b.id,
                test.iter().zip(&buf).position(|(x, y)| x != y)
            )
        }
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        *counts += &format!(
            "{},{},{},{kt},{m},{kb},{hb},{j},{pos},{h},{seed},{steps},{jumps},{v},{advance},{pre},{}\n",
            b.id,
            b.n,
            rec,
            f.memory()
        );
    }
    assert!(expect.next().is_none());
    eprintln!(
        "movement {} Open blocks, exact census, bytes, CRC. capacity {} bytes",
        blocks.len(),
        f.memory()
    );
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut a = Fold::default();
    let mut d = tier::Fold::<128, 8>::default();
    let mut counts =
        String::from("id,n,records,kt,m,kb,hb,j,pos,h,seed,steps,jumps,v,advance,pre,capacity\n");
    let file = fs::read_to_string(format!("multi-{}.csv", args[2])).unwrap();

    check(k, &blocks, &file, &mut counts, &mut a, &mut d, &args[2]);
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
        for m in 0..6 {
            let arm = if rep % 2 == 0 { m } else { 5 - m };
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
                        assert!(a.assemble(r, n, z.p));
                        black_box(&a);
                        "assemble"
                    }
                    2 => {
                        assert!(a.wire(r, n, z.p));
                        black_box(&a);
                        "wire"
                    }
                    3 => {
                        assert!(a.recover(r, n, z.p));
                        black_box(&a);
                        "recover"
                    }
                    4 => {
                        assert!(a.build(r, n, z.p));
                        black_box(&a);
                        "publish"
                    }
                    _ => {
                        assert!(d.build::<true>(r, n, z.p));
                        black_box(&d);
                        "tier"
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
