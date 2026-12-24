#![forbid(unsafe_code)]
mod lift;
mod predictcounts;
include!("input.rs");
fn small(t: &mut lift::Lift) {
    let mut count = 0;
    for (q, lim) in [(2usize, 10), (3, 6)] {
        for n in 1..=lim {
            for mut a in 0..q.pow(n) {
                let l: Vec<_> = (0..n)
                    .map(|_| {
                        let c = (a % q) as u8;
                        a /= q;
                        c
                    })
                    .collect();
                let r: Vec<_> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
                let mut order: Vec<_> = (0..l.len()).collect();
                order.sort_by_key(|&x| l[x]);
                let mut lf = vec![0; l.len()];
                for (i, x) in order.into_iter().enumerate() {
                    lf[x] = i
                }
                for p in [1, 2, 4] {
                    t.build(&r, n, p);
                    let (cuts, labels) = t.boundaries();
                    let mut successes = Vec::new();
                    let mut group = 0;
                    for (i, &c) in labels.iter().enumerate() {
                        if i != 0 && labels[i - 1] != c {
                            group += 1
                        }
                        for x in cuts[i] as usize..cuts[i + 1] as usize {
                            if l[x] == c {
                                successes.push((x, group, lf[x]))
                            }
                        }
                    }
                    assert_eq!(successes.len(), t.matched as usize);
                    assert_eq!(group + 1, t.count[4]);
                    let valid = |mask: usize| {
                        let rank = |x| ((mask & ((1usize << x) - 1)) as usize).count_ones();
                        successes.windows(2).all(|v| {
                            rank(v[0].0) != rank(v[1].0)
                                || (v[0].1 == v[1].1 && rank(v[0].2) == rank(v[1].2))
                        })
                    };
                    let chosen = cuts[1..cuts.len() - 1]
                        .iter()
                        .map(|&x| 1usize << (x - 1))
                        .sum::<usize>();
                    assert!(valid(chosen));
                    for z in 0..1usize << (n - 1) {
                        if z.count_ones() < chosen.count_ones() {
                            assert!(!valid(z))
                        }
                    }
                    count += 1
                }
            }
        }
    }
    println!("{count} optimal rank partitions");
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let mut t = lift::Lift::default();
    if args.len() == 1 {
        return small(&mut t);
    }
    let k = Kernels::detect();
    let mut open = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let blocks = load("external", &args[1], &args[2], k);
    println!("id,n,penalty,{},states,contacts,groups,precontacts,pregroups,prestates,active,cycles,cut0,cut,lost,m,goodruns,gaps,errruns,book,positive,origins,long,deep,maxlen",lift::KEYS);
    for a in blocks {
        let r = a.r.records();
        buf.clear();
        assert!(open.invert_runs(&a.r, a.n, a.p, &mut buf, k));
        out.clear();
        rle::unrle(&buf, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), a.crc);
        let mut v = predictcounts::interrupted::Audit::new(r, a.n as u32, a.p, &buf);
        for &penalty in if args.get(3).is_some_and(|s| s == "fixed") {
            &[8u32][..]
        } else {
            &[1, 2, 4, 8, 16, 32, 64][..]
        } {
            t.build(r, a.n as u32, penalty);
            let (cuts, labels) = t.boundaries();
            let measured = v.evaluate(cuts, labels, t.matched);
            println!(
                "{},{},{penalty},{},{}",
                a.id,
                a.n,
                t.count.map(|x| x.to_string()).join(","),
                measured.map(|x| x.to_string()).join(",")
            )
        }
    }
}
