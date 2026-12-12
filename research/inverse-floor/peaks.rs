use std::collections::VecDeque;
pub struct Path {
    pub order: Vec<usize>,
    pub lcp: Vec<usize>,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Arm {
    pub host: usize,
    pub reach: usize,
}
impl Path {
    pub fn new(words: &[&[u8]], order: Vec<usize>, rev: bool) -> Self {
        let lcp = order
            .windows(2)
            .map(|p| {
                let (a, b) = (words[p[0]], words[p[1]]);
                if rev {
                    a.iter()
                        .rev()
                        .zip(b.iter().rev())
                        .take_while(|(x, y)| x == y)
                        .count()
                } else {
                    a.iter().zip(b).take_while(|(x, y)| x == y).count()
                }
            })
            .collect();
        Self { order, lcp }
    }
    pub fn cover(&self, k: usize) -> Vec<Arm> {
        assert!(k >= 2);
        let m = self.order.len();
        let mut answer = vec![Arm::default(); m];
        if m < k {
            return answer;
        }
        let mut queue = VecDeque::<usize>::new();
        let mut h = vec![];
        for (i, &x) in self.lcp.iter().enumerate() {
            while queue.back().is_some_and(|&j| self.lcp[j] >= x) {
                queue.pop_back();
            }
            queue.push_back(i);
            if queue[0] + k <= i + 1 {
                queue.pop_front();
            }
            if i + 2 >= k {
                h.push(self.lcp[queue[0]]);
            }
        }
        assert_eq!(h.len(), m + 1 - k);
        let mut peaks = vec![usize::MAX; h.len()];
        let mut i = 0;
        // Descending steps point to their left neighbour's peak.
        // Other equal runs wait for the reverse scan.
        while i < h.len() {
            let mut j = i + 1;
            while j < h.len() && h[j] == h[i] {
                j += 1;
            }
            if i > 0 && h[i - 1] > h[i] {
                let p = peaks[i - 1];
                assert_ne!(p, usize::MAX);
                peaks[i..j].fill(p);
            } else if j == h.len() || h[j] < h[i] {
                peaks[i..j].fill(i);
            }
            i = j;
        }
        for i in (0..h.len()).rev() {
            if peaks[i] == usize::MAX {
                peaks[i] = peaks[i + 1];
            }
        }
        queue.clear();
        for i in 0..m {
            if i < h.len() {
                while queue.back().is_some_and(|&j| h[j] <= h[i]) {
                    queue.pop_back();
                }
                queue.push_back(i);
            }
            if queue[0] + k <= i {
                queue.pop_front();
            }
            let j = queue[0];
            answer[self.order[i]] = Arm {
                host: self.order[peaks[j]],
                reach: h[j],
            };
        }
        answer
    }
}
#[inline]
pub fn split(w: &[u8], p: usize, s: usize, min: usize) -> (usize, usize) {
    assert!(min >= 2);
    let n = w.len();
    if p == n && n >= min {
        return (n, 0);
    }
    let legal = |&i: &usize| w[i - 2] != w[i - 1] && w[i - 1] != w[i];
    let mut a = if p >= min {
        (min..=p).rev().find(legal).unwrap_or(0)
    } else {
        0
    };
    let mut b = if s >= min + 2 {
        (n - s + 2..=n - min).find(legal).unwrap_or(n)
    } else {
        n
    };
    if b < a {
        if n - a >= min {
            b = a;
        } else if b >= min {
            a = b;
        } else if a >= n - b {
            b = n;
        } else {
            a = 0;
        }
    }
    (a, n - b)
}
pub fn compare_ends(w: &[&[u8]], order: &[usize], q: usize) -> Path {
    let mut list = order.to_vec();
    if q > 0 {
        list.sort_by(|&i, &j| w[i].iter().rev().take(q).cmp(w[j].iter().rev().take(q)));
    }
    Path::new(w, list, true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_profiles() {
        for m in 2..=9 {
            for mut code in 0..4usize.pow((m - 1) as u32) {
                let h: Vec<_> = (1..m)
                    .map(|_| {
                        let x = code % 4;
                        code /= 4;
                        x
                    })
                    .collect();
                let path = Path {
                    order: (0..m).collect(),
                    lcp: h,
                };
                for k in 2..=m {
                    let ans = path.cover(k);
                    let mut hosts = vec![0; m];
                    for (i, a) in ans.iter().enumerate() {
                        let expected = (0..=m - k)
                            .filter(|&s| s <= i && i < s + k)
                            .map(|s| *path.lcp[s..s + k - 1].iter().min().unwrap())
                            .max()
                            .unwrap();
                        assert_eq!(a.reach, expected);
                        assert!(path.lcp[i.min(a.host)..i.max(a.host)]
                            .iter()
                            .all(|&x| x >= a.reach));
                        hosts[a.host] = hosts[a.host].max(a.reach);
                    }
                    let mut occ = vec![false; m];
                    for (i, &v) in hosts.iter().enumerate() {
                        if v > 0 {
                            for q in i..i + k {
                                assert!(!occ[q]);
                                occ[q] = true;
                            }
                        }
                    }
                }
            }
        }
    }
}
