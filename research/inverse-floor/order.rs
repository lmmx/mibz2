use crate::{erase, splices::Sheet};
use mibz2::{Supply, View};
const A: usize = 96;
const K: usize = 8;
const B: usize = 32;
const DONE: usize = A;
pub struct Segments {
    ids: [Vec<u16>; A],
    order: [usize; A],
    pub count: usize,
    pub advances: usize,
}
impl Default for Segments {
    fn default() -> Self {
        Self {
            ids: std::array::from_fn(|_| vec![]),
            order: [0; A],
            count: 0,
            advances: 0,
        }
    }
}
impl Segments {
    pub fn get(&self) -> impl Iterator<Item = &[u16]> {
        self.order[..self.count]
            .iter()
            .map(|&i| self.ids[i].as_slice())
    }
    pub fn build(&mut self, s: &mut Supply) -> bool {
        self.count = 0;
        self.advances = 0;
        let t = s.view();
        let m = t.edges.len();
        let bits = t.bits;
        let sentinel = (u32::MAX >> bits).min(65535);
        if !t.extra.is_empty() || t.before.is_some() || t.lens.len() > sentinel as usize || m < A {
            return false;
        }
        let mask = (1 << bits) - 1;
        let mark = t.mark as usize;
        let p: [usize; A] = std::array::from_fn(|i| (mark + i * m / A) % m);
        let links = s.links();
        let seed: [u32; A] = std::array::from_fn(|i| {
            self.ids[i].clear();
            std::mem::replace(&mut links[p[i]], (sentinel << bits) | p[i] as u32)
        });
        let mut finish = [DONE; A];
        let mut cursor: [u32; K] = std::array::from_fn(|i| seed[i]);
        let mut lane: [usize; K] = std::array::from_fn(|i| i);
        let mut next = K;
        let mut total = 0;
        let mut left = A;
        let mut tile = [[0u16; B]; K];
        // The inputs here are real return permutations. Every segment
        // reaches the next sentinel in a total of <=m genuine steps.
        while left > 0 && total <= m {
            self.advances += K * B;
            for t in 0..B {
                for i in 0..K {
                    let e = cursor[i];
                    tile[i][t] = (e >> bits) as u16;
                    cursor[i] = links[(e & mask) as usize];
                }
            }
            for k in 0..K {
                let i = lane[k];
                if i == DONE {
                    continue;
                }
                if (cursor[k] >> bits) == sentinel {
                    let used = tile[k]
                        .iter()
                        .position(|&x| x == sentinel as u16)
                        .unwrap_or(B);
                    self.ids[i].extend_from_slice(&tile[k][..used]);
                    total += used;
                    let x = (cursor[k] & mask) as usize;
                    let j = (((x + m - mark) % m) * A).div_ceil(m);
                    assert!(j < A && p[j] == x);
                    finish[i] = j;
                    left -= 1;
                    if next < A {
                        lane[k] = next;
                        cursor[k] = seed[next];
                        next += 1;
                    } else {
                        lane[k] = DONE;
                    }
                } else {
                    self.ids[i].extend_from_slice(&tile[k]);
                    total += B;
                }
            }
        }
        for i in 0..A {
            links[p[i]] = seed[i];
        }
        if total != m || left != 0 {
            return false;
        }
        let mut i = 0;
        for n in 0..A {
            self.order[n] = i;
            i = finish[i];
            if i == 0 && n + 1 < A {
                return false;
            }
        }
        if i != 0 {
            return false;
        }
        self.count = A;
        true
    }
    pub fn direct(&self, t: &View, out: &mut Vec<u8>) -> bool {
        out.resize(t.n + 16, 0);
        let mut pos = 0;
        for ids in self.get() {
            for &id in ids {
                let i = id as usize;
                let len = t.lens[i] as usize;
                if (1..=16).contains(&len) {
                    out[pos..pos + 16].copy_from_slice(&t.slots[i]);
                    pos += len;
                } else {
                    let x = t.word(i);
                    out[pos..pos + x.len()].copy_from_slice(x);
                    pos += x.len();
                }
            }
        }
        out.truncate(pos);
        pos == t.n
    }
}
#[derive(Default)]
pub struct Table {
    slots: Vec<[u8; 16]>,
    meta: Vec<u32>,
    sizes: Vec<u32>,
}
impl Table {
    pub fn build(&mut self, t: &View, x: &mut Sheet) -> bool {
        x.begin(t.n);
        self.slots.clear();
        self.meta.clear();
        self.sizes.clear();
        for i in 0..t.lens.len() {
            let w = t.word(i);
            let mut buf = [0u8; 16];
            let mut meta = 0u32;
            if let Some((a, b)) = fast_trim(w, 8) {
                let r = a + w.len() - b;
                let id = x.ends.len() - 1;
                if r > 16 || id >= 4096 {
                    return false;
                }
                buf[..a].copy_from_slice(&w[..a]);
                buf[a..r].copy_from_slice(&w[b..]);
                meta = ((id as u32) << 20) | (1 << 10) | ((r as u32) << 5) | a as u32;
                x.pool.extend_from_slice(&w[a..b]);
                x.ends.push(x.pool.len() as u32);
            } else {
                if w.len() > 16 {
                    return false;
                }
                buf[..w.len()].copy_from_slice(w);
                meta |= (w.len() as u32) << 5;
            }
            self.slots.push(buf);
            self.meta.push(meta);
            self.sizes.push(w.len() as u32);
        }
        true
    }
    pub fn fill(&self, s: &Segments, x: &mut Sheet, m: usize) -> bool {
        if x.n >= (1 << 20) {
            return false;
        }
        x.border.resize((m * 2 + 16).min(x.n + 16), 0);
        x.sites.resize(m, 0);
        let (mut at, mut site, mut size) = (0, 0, 0usize);
        for ids in s.get() {
            let top = at + 16 * ids.len() + 16;
            if top > x.border.len() {
                x.border.resize(top.min(x.n + 16), 0);
            }
            for &id in ids {
                let i = id as usize;
                let q = self.meta[i];
                x.border[at..at + 16].copy_from_slice(&self.slots[i]);
                x.sites[site] = (q & 0xfff0001f) + at as u32;
                at += ((q >> 5) & 31) as usize;
                site += ((q >> 10) & 1) as usize;
                size += self.sizes[i] as usize;
            }
        }
        x.border.truncate(at);
        x.sites.truncate(site);
        size == x.n
    }
}
fn fast_trim(w: &[u8], min: usize) -> Option<(usize, usize)> {
    if w.len() < min + 3 {
        return None;
    }
    let yes = |&i: &usize| w[i - 2] != w[i - 1] && w[i - 1] != w[i];
    let first = (2..w.len()).find(yes)?;
    let last = (2..w.len()).rev().find(yes)?;
    if first + min > last {
        return None;
    }
    if w[first - 1] != w[last] {
        return Some((first, last));
    }
    let a = (first + 1..=last - min)
        .filter(yes)
        .find(|&i| w[i - 1] != w[last])
        .map(|i| (i, last));
    let b = (first + min..last)
        .rev()
        .filter(yes)
        .find(|&j| w[first - 1] != w[j])
        .map(|j| (first, j));
    match (a, b) {
        (Some((i, j)), Some((p, q))) if j - i > q - p => a,
        (_, Some(_)) => b,
        _ => a,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        for n in 0..=15 {
            for a in 0..1usize << n {
                let w: Vec<u8> = (0..n).map(|i| ((a >> i) & 1) as u8).collect();
                for min in [1, 2, 8] {
                    assert_eq!(fast_trim(&w, min), erase::interior(&w, min));
                }
            }
        }
    }
}
