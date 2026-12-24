#![forbid(unsafe_code)]
mod branch;
mod predictcounts;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let mut tree = branch::Tree::default();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    if args.len() == 1 {
        let mut checks = 0;
        for (q, lim) in [(2usize, 10), (3, 7)] {
            for n in 1..=lim {
                for mut x in 0..q.pow(n) {
                    let mut l = Vec::new();
                    let mut r = Vec::new();
                    for _ in 0..n {
                        let c = (x % q) as u8;
                        x /= q;
                        l.push(c);
                        r.push((c as u16) << 8 | 1);
                    }
                    let mut psi: Vec<_> = (0..n as usize).collect();
                    psi.sort_by_key(|&i| l[i]);
                    let mut d = vec![0u64; n as usize];
                    for level in 1..=5 {
                        d = psi
                            .iter()
                            .map(|&i| ((l[i] as u64) << 56) | (d[i] >> 8))
                            .collect();
                        assert!(d.is_sorted());
                        for b in [0, 1, 2, 5] {
                            assert!(tree.discover::<true>(&r, n, b, level));
                            let mut expected = vec![0];
                            for i in 1..n as usize {
                                let diff = d[i - 1] ^ d[i];
                                if diff == 0 {
                                    continue;
                                }
                                let shift = 64 - (diff.leading_zeros() / 8 * 8);
                                let m = d
                                    .iter()
                                    .filter(|&&a| shift == 64 || a >> shift == d[i] >> shift)
                                    .count();
                                if m > b as usize {
                                    expected.push(i as u32)
                                }
                            }
                            expected.push(n);
                            assert_eq!(tree.cells(), expected);
                            checks += 1
                        }
                    }
                }
            }
        }
        println!("{checks} exact branch partitions");
        return;
    }
    let blocks = load("external", &args[1], &args[2], k);
    let text = fs::read_to_string(format!("predict-{}.csv", args[2])).unwrap();
    let mut oracle = text
        .lines()
        .skip(1)
        .map(|l| {
            l.split(',')
                .map(|x| x.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|a| a[3] == 32 && a[4] == 32);
    println!("id,n,{},readbytes,allbytes", branch::KEYS);
    for a in blocks {
        let r = a.r.records();
        buf.clear();
        assert!(open.invert_runs(&a.r, a.n, a.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), a.crc);
        assert!(tree.discover::<true>(r, a.n as u32, 32, 32));
        let stats = tree.stats();
        let cuts = tree.cells().to_vec();
        let actual = predictcounts::verify_cuts(r, a.n as u32, a.p, &buf, 32, 32, &cuts);
        let record = oracle.next().unwrap();
        assert_eq!(record[..3], [a.id, a.n, stats[0]]);
        assert_eq!(record[5..], actual);
        assert!(tree.discover::<false>(r, a.n as u32, 32, 32));
        assert_eq!(tree.cells(), cuts);
        println!(
            "{},{},{},{}",
            a.id,
            a.n,
            stats.map(|q| q.to_string()).join(","),
            tree.limits().map(|q| q.to_string()).join(",")
        )
    }
    assert!(oracle.next().is_none())
}
