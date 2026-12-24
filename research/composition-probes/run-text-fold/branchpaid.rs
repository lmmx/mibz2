#![forbid(unsafe_code)]
mod branch;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let mut t = branch::Tree::default();
    let mut open = OpenCells::default();
    let mut buf = Vec::new();
    let blocks = load("external", &args[1], &args[2], k);
    let raw = fs::read_to_string(format!("branch-{}.csv", args[2])).unwrap();
    let mut expected = raw.lines().skip(1).map(|line| {
        line.split(',')
            .map(|s| s.parse::<usize>().unwrap())
            .collect::<Vec<_>>()
    });
    for a in &blocks {
        let r = a.r.records();
        let n = a.n as u32;
        let refrow = expected.next().unwrap();
        buf.clear();
        assert!(open.invert_runs(&a.r, a.n, a.p, &mut buf, k));
        assert_eq!(refrow[..2], [a.id, a.n]);
        assert!(t.discover::<true>(r, n, 32, 32));
        assert_eq!(t.stats(), refrow[2..19]);
        let old = t.cells().to_vec();
        assert!(t.discover::<false>(r, n, 32, 32));
        assert_eq!(t.cells(), old);
    }
    assert!(expected.next().is_none());
    eprintln!(
        "{} all {} packed gates and intervals match O2 census, capacities {:?}",
        args[2],
        blocks.len(),
        t.limits()
    );
    let mut times = Vec::new();
    for rep in 0..5 {
        for i in 0..3 {
            let arm = if rep % 2 == 0 { i } else { 2 - i };
            for a in &blocks {
                let r = a.r.records();
                let n = a.n as u32;
                let p = a.p;
                let now = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&a.r, a.n, p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(t.read(r, n));
                        black_box(&t);
                        "read"
                    }
                    _ => {
                        assert!(t.discover::<false>(r, n, 32, 32));
                        black_box(&t);
                        "cuts"
                    }
                };
                times.push((rep, a.id, name, now.elapsed().as_nanos()))
            }
        }
    }
    println!("group,rep,id,arm,ns");
    for (rep, id, name, t) in times {
        println!("{},{rep},{id},{name},{t}", args[2])
    }
}
