//! Offline diagnostic only. One entry per rank and a separate full scan of
//! every emitted record. No array here is an input to the proposed builder.
use super::{Product, Word};
#[derive(Clone, Copy, Debug)]
struct Action {
    to: u32,
    key: u32,
    step: u32,
}
fn set<const W: usize>(z: &[Word<W>], a: &mut [Action]) {
    for w in z {
        for j in 0..w.w {
            a[(w.s + j) as usize] = Action {
                to: w.t + j,
                key: w.s,
                step: W as u32,
            }
        }
    }
}
impl Product {
    pub fn masks(&self, id: usize, reference: usize) {
        let n = self.rows as usize;
        let mut a = Vec::with_capacity(n);
        let (mut i, mut j) = (0, 0);
        while a.len() < n {
            let x = a.len() as u32;
            let (to, w) = if i < self.first.len() && self.first[i].s == x {
                let z = self.first[i];
                i += 1;
                (z.t, z.w)
            } else {
                let z = self.thin[j];
                j += 1;
                (z >> 5, z & 31)
            };
            for h in 0..w {
                a.push(Action {
                    to: to + h,
                    key: x,
                    step: 1,
                })
            }
        }
        set(&self.second, &mut a);
        set(&self.fourth, &mut a);
        set(&self.eighth, &mut a);
        set(&self.last, &mut a);
        let mut pos = vec![0usize; n];
        for m in [8usize, 16, 32, 64] {
            if cfg!(pruning) && m != 16 {
                continue;
            }
            let mut recs = Vec::new();
            let (mut raw, mut seeds, mut single) = (0, 0, 0);
            let mut start = 0;
            let mut masks = vec![0u64; n.div_ceil(m)];
            for (i, &w) in a.iter().enumerate() {
                let cut = i == 0 || w.key != a[i - 1].key || w.step != a[i - 1].step;
                if cut {
                    raw += 1
                }
                if cut || w.to as usize % m == 0 {
                    if i != 0 {
                        recs.push((start, i))
                    }
                    start = i;
                    masks[i / m] |= 1u64 << (i % m);
                    if w.step == 1 {
                        seeds += 1
                    }
                }
                pos[i] = recs.len();
            }
            recs.push((start, n));
            #[cfg(pruning)]
            {
                prune(&a, &recs, id, self.origin as usize, reference);
                continue;
            }
            let r = recs.len();
            let mut class = vec![0u8; r];
            let mut called = vec![false; r];
            let mut kinds = [0usize; 4];
            let mut visited = [0usize; 4];
            for (idx, &(lo, hi)) in recs.iter().enumerate() {
                let q = a[lo].to as usize;
                let z = q + hi - lo - 1;
                assert_eq!(q / m, z / m);
                if lo + 1 == hi {
                    single += 1
                }
                let how = if pos[z] == pos[q] {
                    0
                } else if pos[z] - pos[q] == z - q {
                    1
                } else if pos[z] - pos[q] == 1 {
                    2
                } else {
                    3
                };
                class[idx] = how as u8;
                kinds[how] += 1;
            }
            let mut q = self.origin as usize;
            let (mut left, mut total, mut lit) = (n, 0, 0);
            while left > 0 {
                let x = a[q];
                let t = pos[q];
                visited[class[t] as usize] += 1;
                called[t] = true;
                let amount = left.min(x.step as usize);
                left -= amount;
                total += 1;
                lit += usize::from(amount == 1);
                q = x.to as usize;
            }
            assert_eq!(total, reference);
            let few = called.iter().filter(|&&x| x).count();
            let occ = masks.iter().filter(|&&x| x != 0).count();
            let interior = masks.iter().filter(|&&x| x & !1 != 0).count();
            let r0 = [
                id,
                n,
                m,
                raw,
                r,
                seeds,
                single,
                masks.len(),
                occ,
                interior,
                few,
                total,
                lit,
                kinds[0],
                kinds[1],
                kinds[2],
                kinds[3],
                visited[0],
                visited[1],
                visited[2],
                visited[3],
            ];
            println!(
                "{}",
                r0.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    }
}

#[cfg(pruning)]
fn prune(a: &[Action], records: &[(usize, usize)], id: usize, p: usize, ref_count: usize) {
    let mut degree = vec![0u32; a.len()];
    let mut life = vec![u32::MAX; a.len()];
    degree[p] += 1;
    for z in a {
        degree[z.to as usize] += 1
    }
    let mut queue = Vec::new();
    for (i, &d) in degree.iter().enumerate() {
        if d == 0 {
            queue.push(i);
            life[i] = 1
        }
    }
    let mut last = 0;
    let mut i = 0;
    while i < queue.len() {
        let u = queue[i];
        i += 1;
        let v = a[u].to as usize;
        degree[v] -= 1;
        last = life[u];
        if degree[v] == 0 {
            queue.push(v);
            life[v] = last + 1
        }
    }
    let (mut x, mut taken, mut steps) = (p, 0, 0);
    let mut seen = vec![false; a.len()];
    while taken < a.len() {
        assert_eq!(life[x], u32::MAX);
        seen[x] = true;
        steps += 1;
        taken += a[x].step as usize;
        x = a[x].to as usize
    }
    assert_eq!(steps, ref_count);
    let mut used = 0;
    let mut keep = Vec::new();
    for &(l, h) in records {
        used += usize::from(seen[l..h].contains(&true));
        keep.push(*life[l..h].iter().max().unwrap())
    }
    for r in [1, 2, 4, 8, 16, 32, u32::MAX - 1] {
        let mut prev = false;
        let (mut alive, mut ranges) = (0, 0);
        for &w in &life {
            let now = w > r;
            alive += usize::from(now);
            ranges += usize::from(now && !prev);
            prev = now;
        }
        let pieces = keep.iter().filter(|&&t| t > r).count();
        assert!(pieces >= used);
        println!(
            "{id},{},{r},{alive},{ranges},{},{pieces},{used},{last}",
            a.len(),
            records.len()
        )
    }
}
