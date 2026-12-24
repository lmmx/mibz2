#![forbid(unsafe_code)]
mod forestqueue;
mod trie;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut b = trie::Forest::default();
    let mut free = trie::Forest::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let mut open = OpenCells::default();
    let src = fs::read_to_string(format!("peel-{}.csv", args[2])).unwrap();
    let mut oracle = src
        .lines()
        .skip(1)
        .filter(|l| l.split(',').nth(2) == Some("frac"))
        .map(|l| {
            l.split(',')
                .filter(|k| *k != "frac")
                .map(|s| s.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        });
    let mut rows = String::from("id,n,gather,geometry,ranges,publish\n");
    for a in &blocks {
        let n = a.n as u32;
        let r = a.r.records();
        let p = a.p;
        let c = oracle.next().unwrap();
        assert_eq!([a.id, a.n], c[..2]);
        assert!(b.trace::<true, true>(r, n, p));
        assert_eq!(b.costs(), c[2..]);
        assert!(free.trace::<false, false>(r, n, p));
        b.same(&free);
        assert!(b.trace::<true, false>(r, n, p));
        b.same(&free);
        b.publish();
        let encoded = b.spell_test().unwrap();
        buf.clear();
        assert!(open.invert_runs(&a.r, a.n, p, &mut buf, k));
        assert!(encoded == buf);
        out.clear();
        rle::unrle(&encoded, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), a.crc);
        rows += &format!(
            "{},{},{}\n",
            a.id,
            a.n,
            b.size().map(|x| x.to_string()).join(",")
        )
    }
    assert!(oracle.next().is_none());
    fs::write(&args[3], rows).unwrap();
    eprintln!(
        "{} {} exact, all N1 counts and CRC, capacity {:?}",
        args[2],
        blocks.len(),
        b.size()
    );
    let mut times = Vec::new();
    for rep in 0..5 {
        for i in 0..5 {
            let arm = if rep % 2 == 0 { i } else { 4 - i };
            for a in &blocks {
                let n = a.n as u32;
                let r = a.r.records();
                let p = a.p;
                let now = Instant::now();
                let tag = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&a.r, a.n, p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(b.gather(r, n, p));
                        black_box(&b);
                        "gather"
                    }
                    2 => {
                        assert!(free.trace::<false, false>(r, n, p));
                        black_box(&free);
                        "geometry"
                    }
                    3 => {
                        assert!(b.trace::<true, false>(r, n, p));
                        black_box(&b);
                        "ranges"
                    }
                    _ => {
                        assert!(b.trace::<true, false>(r, n, p));
                        b.publish();
                        black_box(&b);
                        "publish"
                    }
                };
                times.push((rep, a.id, tag, now.elapsed().as_nanos()))
            }
        }
    }
    println!("group,rep,id,arm,ns");
    for (rep, id, tag, t) in times {
        println!("{},{rep},{id},{tag},{t}", args[2])
    }
}
