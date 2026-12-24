//! Census, including the image restriction cost. The dense state is an oracle.
use super::*;
const DEPTH: usize = 64;
const LEVELS: usize = 6;
type Hist = [usize; DEPTH + 1];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    key: u32,
    to: u32,
}
fn dense(a: &Adaptive, n: usize) -> Vec<Span> {
    (0..n as u32)
        .map(|x| {
            let i = a.cuts.id(x);
            Span {
                key: i as u32,
                to: go(x, a.records[i].step),
            }
        })
        .collect()
}
fn reverse(r: &Runs, n: usize) -> Runs {
    Runs {
        f: r.l.clone(),
        l: r.f.clone(),
        psi: r.lf.clone(),
        lf: r.psi.clone(),
        xs: (0..n as u32).filter(|&x| r.l.has(x)).collect(),
    }
}
fn lengths(a: &Adaptive, n: usize) -> Vec<u32> {
    (0..n as u32)
        .map(|x| a.records[a.cuts.id(x)].step >> 24)
        .collect()
}
// Age = number of image restrictions survived. Only used to count the oracle
// products in linear time. A charged interval algorithm must compute R itself.
fn ages(t: &[Span], rev: &[u32], r: &Runs) -> Vec<usize> {
    let n = t.len();
    let mut count = vec![0u32; n];
    for s in t {
        count[s.to as usize] += 1;
    }
    let mut q = Vec::new();
    for x in 0..n {
        assert_eq!(count[x] + rev[x], 1 + rev[r.back(x as u32).0 as usize]);
        if count[x] == 0 {
            q.push(x);
        }
    }
    let mut a = vec![DEPTH; n];
    let mut start = 0;
    for depth in 0..DEPTH {
        let end = q.len();
        for i in start..end {
            let x = q[i];
            a[x] = depth;
            let v = t[x].to as usize;
            count[v] -= 1;
            if count[v] == 0 {
                q.push(v);
            }
        }
        start = end;
        if start == q.len() {
            break;
        }
    }
    a
}
fn square(t: &[Span]) -> Vec<Span> {
    let mut u = Vec::with_capacity(t.len());
    let mut last = None;
    let mut key = 0;
    for &s in t {
        let b = t[s.to as usize];
        if let Some(k) = last {
            key += u32::from(k != (s.key, b.key));
        }
        last = Some((s.key, b.key));
        u.push(Span { key, to: b.to });
    }
    u
}
struct Counts {
    rows: Hist,
    entries: Hist,
    frags: Hist,
}
fn hist(t: &[Span], age: &[usize]) -> Counts {
    let (mut rows, mut entries, mut pairs) = ([0; DEPTH + 1], [0; DEPTH + 1], [0; DEPTH + 1]);
    let mut max = 0;
    for i in 0..t.len() {
        rows[age[i]] += 1;
        if i > 0 && t[i].key == t[i - 1].key {
            assert_eq!(t[i - 1].to + 1, t[i].to);
            pairs[age[i].min(age[i - 1])] += 1;
            max = max.max(age[i]);
        } else {
            if i > 0 {
                entries[max] += 1;
            }
            max = age[i];
        }
    }
    entries[max] += 1;
    for h in [&mut rows, &mut entries, &mut pairs] {
        for j in (0..DEPTH).rev() {
            h[j] += h[j + 1];
        }
    }
    let frags = std::array::from_fn(|i| rows[i] - pairs[i]);
    Counts {
        rows,
        entries,
        frags,
    }
}
fn visit<const H: usize, const W: u32>(b: &corpus::Block, r: &Runs, inv: &Runs) {
    let n = b.n;
    let a = Adaptive::new::<H, W>(r, n as u32);
    let mut t = dense(&a, n);
    let reverse_map = Adaptive::new::<H, W>(inv, n as u32);
    let age = ages(&t, &lengths(&reverse_map, n), r);
    let mut x = b.p as usize;
    let (mut q, mut d) = (0, 0);
    while d < n {
        assert!(age[x] >= q.min(DEPTH));
        q += 1;
        d += (a.records[t[x].key as usize].step >> 24) as usize;
        x = t[x].to as usize;
    }
    let mut stats = Vec::new();
    for j in 0..LEVELS {
        if j > 0 {
            t = square(&t);
        }
        let h = hist(&t, &age);
        assert_eq!(t.last().unwrap().key as usize + 1, h.entries[0]);
        stats.push(h);
    }
    for i in 0..=DEPTH {
        print!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id,
            n,
            H,
            W,
            a.records.len() + a.forward,
            a.records.len(),
            q,
            i,
            stats[0].rows[i]
        );
        for (j, h) in stats.iter().enumerate() {
            let first = i.min(q);
            let probes = first + (q - first).div_ceil(1 << j);
            print!("\t{}\t{}\t{}", h.entries[i], h.frags[i], probes);
        }
        println!();
    }
}
pub fn bench() {
    print!("id\tn\tcap\tw\tbase\tposted\tq\tb\trows");
    for j in 0..LEVELS {
        let p = 1 << j;
        print!("\tk{p}\tf{p}\tq{p}");
    }
    println!();
    corpus::blocks(|b| {
        let r = Runs::new(&b.rec, b.n);
        let inv = reverse(&r, b.n);
        visit::<8, 4>(b, &r, &inv);
        visit::<32, 8>(b, &r, &inv);
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn verify<const H: usize, const W: u32>(l: &[u8]) {
        let n = l.len();
        let a: Vec<u16> = l.iter().map(|&c| (c as u16) << 8 | 1).collect();
        let r = Runs::new(&a, n);
        let b = Adaptive::new::<H, W>(&r, n as u32);
        let t = dense(&b, n);
        let rev = Adaptive::new::<H, W>(&reverse(&r, n), n as u32);
        let a = ages(&t, &lengths(&rev, n), &r);
        let mut active = vec![true; n];
        let mut u = t.clone();
        let mut hs = Vec::new();
        for j in 0..LEVELS {
            if j > 0 {
                u = square(&u);
            }
            let mut prev = None;
            let mut key = 0;
            for x in 0..n {
                let mut y = x;
                let mut ks = Vec::new();
                for _ in 0..1 << j {
                    ks.push(t[y].key);
                    y = t[y].to as usize;
                }
                if let Some(p) = prev {
                    key += u32::from(p != ks);
                }
                prev = Some(ks);
                assert_eq!(u[x], Span { to: y as u32, key });
            }
            hs.push((u.clone(), hist(&u, &a)));
        }
        for d in 0..=DEPTH.min(n + 2) {
            let mut next = vec![false; n];
            for x in 0..n {
                assert_eq!(a[x] >= d, active[x]);
                if active[x] {
                    next[t[x].to as usize] = true;
                }
            }
            for (v, h) in &hs {
                let mut keys = Vec::new();
                let mut f = 0;
                for x in 0..n {
                    if active[x] {
                        keys.push(v[x].key);
                        if x == 0 || !active[x - 1] || v[x - 1].key != v[x].key {
                            f += 1;
                        }
                    }
                }
                assert_eq!(keys.len(), h.rows[d]);
                keys.dedup();
                assert_eq!((keys.len(), f), (h.entries[d], h.frags[d]));
            }
            active = next;
        }
    }
    #[test]
    fn arbitrary_cycles() {
        for (alphabet, nmax) in [(2usize, 10), (3, 7)] {
            for n in 1..=nmax {
                for mut code in 0..alphabet.pow(n) {
                    let l: Vec<_> = (0..n)
                        .map(|_| {
                            let x = code % alphabet;
                            code /= alphabet;
                            x as u8
                        })
                        .collect();
                    verify::<8, 4>(&l);
                    verify::<32, 8>(&l);
                    verify::<3, 2>(&l);
                }
            }
        }
    }
}
