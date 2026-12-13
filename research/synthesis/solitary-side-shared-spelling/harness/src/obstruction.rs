#![forbid(unsafe_code)]

struct Dsu(Vec<usize>);
impl Dsu {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn root(&mut self, mut i: usize) -> usize {
        while i != self.0[i] {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    fn union(&mut self, i: usize, j: usize) -> bool {
        let ri = self.root(i);
        let rj = self.root(j);
        if ri == rj {
            return false;
        }
        self.0[ri] = rj;
        true
    }
}

/// Compute psi (forward LF^-1) and cycle period from BWT column `l`.
pub fn dense_psi(l: &[u8]) -> (Vec<usize>, usize) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &c in l {
        counts[c as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0usize; n];
    for (i, &c) in l.iter().enumerate() {
        let p = starts[c as usize];
        starts[c as usize] += 1;
        psi[p] = i;
    }
    let mut cur = 0usize;
    let mut period = 0usize;
    loop {
        cur = psi[cur];
        period += 1;
        if cur == 0 || period > n {
            break;
        }
    }
    (psi, period)
}

/// Exact port of `13e405de` (`research/synthesis/obstruction/chain.hpp`):
/// constructs a primitive single-cycle BWT column of length `n = (m+1)*k + m - 1`
/// with `R = m + 2k - 1` maximal runs on `a + 6` symbols where EVERY solitary-side
/// order is forced to perform `km + m + k - 2 = n - 1` explicit binary products.
pub fn build_obstruction_chain(a: usize, k: usize, m: usize) -> Vec<u8> {
    assert!(a >= 3 && a + 6 <= 256 && k % a == 0 && m >= k);
    let n = (m + 1) * k + m - 1;
    let route = |j: usize| -> usize { (j % (k / a)) * a + j / (k / a) };
    let source = |j: usize| -> usize {
        if j > 0 {
            j * (m + 1)
        } else {
            0
        }
    };
    let target = |i: usize| -> usize { m + i * (m + 1) };

    let mut seen = vec![false; k];
    let mut x = 0usize;
    for _ in 0..k {
        assert!(x < k && !seen[x]);
        seen[x] = true;
        x = route(x) + 1;
    }
    assert_eq!(x, k);

    let mut l = Vec::with_capacity(n);
    for i in 0..m {
        l.push((a + (i % 6)) as u8);
    }
    for i in 0..k {
        if i > 0 {
            l.push(((i + 1) % a) as u8);
        }
        l.resize(l.len() + m, (i % a) as u8);
    }
    assert_eq!(l.len(), n);

    let (psi, _) = dense_psi(&l);
    for j in 0..k {
        for t in 0..m {
            assert_eq!(psi[source(j) + t], target(route(j)) + t);
        }
    }

    let mut parts = Dsu::new(m);
    let mut hit = vec![false; n];
    for i in 0..m {
        let mut y = i;
        while y < n - m {
            assert!(!hit[y]);
            hit[y] = true;
            y = psi[y];
        }
        assert!(!hit[y]);
        hit[y] = true;
        assert!(psi[y] < m);
        parts.union(i, psi[y]);
    }
    assert!(hit.iter().all(|&z| z));

    for parity in 0..2 {
        let mut i = parity;
        while i + 1 < m {
            if parts.union(i, i + 1) {
                l.swap(i, i + 1);
            }
            i += 2;
        }
    }
    for i in 0..m - 1 {
        assert_ne!(l[i], l[i + 1]);
    }
    let (_, period) = dense_psi(&l);
    assert_eq!(period, n);
    l
}
