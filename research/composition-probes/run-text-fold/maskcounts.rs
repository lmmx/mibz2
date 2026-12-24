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
