// A trusted oracle over run-width spells. No information about counts enters this builder.
use crate::lap::Lap;
use std::collections::HashMap;

fn legal(s: &[u8], i: usize) -> bool {
    s[i - 2] != s[i - 1] && s[i - 1] != s[i]
}
pub fn interior(s: &[u8], minimum: usize) -> Option<(usize, usize)> {
    // Only the two latest ends with different following letters can be optimal.
    let mut ends = (2..s.len()).rev().filter(|&j| legal(s, j));
    let last = ends.next()?;
    let second = ends.find(|&j| s[j] != s[last]);
    let mut best = None;
    let mut length = minimum - 1;
    for i in 2..last {
        if !legal(s, i) {
            continue;
        }
        let j = if s[i - 1] != s[last] {
            last
        } else if let Some(j) = second {
            j
        } else {
            continue;
        };
        if i + length < j {
            length = j - i;
            best = Some((i, j));
        }
    }
    best
}

#[derive(Default, Clone)]
pub struct Book {
    pub raw: Vec<u8>,
    pub commands: Vec<u32>,
    // Sorted by increasing retained-source start. List index into uses.
    pub index: Vec<(u32, u32)>,
    pub uses: Vec<u32>,
    pub n: usize,
}
impl Book {
    pub fn make(l: &Lap, h: u32, min: usize) -> Self {
        let mut pieces: Vec<(usize, usize, Vec<u32>)> = vec![];
        let mut pool = Vec::new();
        let mut commands = vec![];
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut from = 0;
        fn visit(p: &mut (usize, usize, Vec<u32>), commands: &mut Vec<u32>) {
            p.2.push(commands.len() as u32);
            for a in (p.0..p.1).step_by(32) {
                commands.push(((a as u32) << 6) | ((p.1 - a).min(32) as u32));
            }
        }
        l.pairs(h, min + 3, |x, y| {
            pool.extend_from_slice(x);
            if let Some((i, j)) = interior(y, min) {
                pool.extend_from_slice(&y[..i]);
                let mut gap = (from, pool.len(), vec![]);
                visit(&mut gap, &mut commands);
                pieces.push(gap);
                let core = &y[i..j];
                let id = if let Some(&old) = dict.get(core) {
                    old
                } else {
                    let id = pieces.len();
                    let start = pool.len();
                    pool.extend_from_slice(core);
                    pieces.push((start, pool.len(), vec![]));
                    dict.insert(core.to_vec(), id);
                    id
                };
                visit(&mut pieces[id], &mut commands);
                from = pool.len();
                pool.extend_from_slice(&y[j..]);
            } else {
                pool.extend_from_slice(y);
            }
        });
        if pool.len() > from {
            let mut tail = (from, pool.len(), vec![]);
            visit(&mut tail, &mut commands);
            pieces.push(tail);
        }
        let mut index = Vec::new();
        let mut uses = Vec::new();
        for (a, _, v) in pieces {
            index.push((a as u32, uses.len() as u32));
            uses.extend_from_slice(&v);
        }
        index.push((pool.len() as u32, uses.len() as u32));
        pool.resize(pool.len() + 32, 0);
        Self {
            raw: pool,
            commands,
            index,
            uses,
            n: l.bytes.len(),
        }
    }
    pub fn payload(&self) -> usize {
        self.raw.len() + 4 * self.commands.len() + 8 * self.index.len() + 4 * self.uses.len()
    }
    pub fn master(&self) -> &[u8] {
        &self.raw[..self.raw.len() - 32]
    }
    pub fn positions(&self, count: usize, positions: &mut Vec<u32>) {
        let j = self.index.partition_point(|&(a, _)| a as usize <= count) - 1;
        let (from, first) = self.index[j];
        let (_, past) = self.index[j + 1];
        for &u in &self.uses[first as usize..past as usize] {
            positions.push(u * 32 + count as u32 - from);
        }
    }
    pub fn spell(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.n);
        for &op in &self.commands {
            let p = (op >> 6) as usize;
            out.extend_from_slice(&self.raw[p..p + (op & 63) as usize]);
        }
        out
    }
}

// Return true count positions, including unfinished status for the tail.
pub fn classify(s: &[u8]) -> (Vec<usize>, bool) {
    let mut counts = vec![];
    let mut len = 0;
    let mut last = 0;
    for (i, &a) in s.iter().enumerate() {
        if len == 4 {
            len = 0;
            counts.push(i);
            continue;
        }
        len = if a == last { len + 1 } else { 1 };
        last = a;
    }
    (counts, len == 4)
}

pub fn check(l: &Lap, h: u32, min: usize) -> (Book, usize, usize) {
    let b = Book::make(l, h, min);
    assert!(b.spell() == l.bytes);
    let (original, err) = classify(&l.bytes);
    let (cuts, ref_err) = classify(b.master());
    assert_eq!(err, ref_err);
    let mut positions = vec![];
    for &i in &cuts {
        b.positions(i, &mut positions);
    }
    positions.sort_unstable();
    let mut cum = vec![0];
    for &op in &b.commands {
        cum.push(cum.last().unwrap() + (op & 63) as usize);
    }
    let projected = positions
        .iter()
        .map(|&p| {
            let j = (p >> 5) as usize;
            let k = (p & 31) as usize;
            assert!(k < (b.commands[j] & 63) as usize);
            cum[j] + k
        })
        .collect::<Vec<_>>();
    assert_eq!(original, projected);
    (b, cuts.len(), original.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_cuts() {
        let mut cuts = 0;
        for n in 0..=14 {
            for bits in 0..1usize << n {
                let s = (0..n).map(|i| ((bits >> i) & 1) as u8).collect::<Vec<_>>();
                let (p, e) = classify(&s);
                let mut best = None;
                let mut max = 0;
                for i in 2..n {
                    for j in i + 1..n {
                        if !legal(&s, i) || !legal(&s, j) || s[i - 1] == s[j] {
                            continue;
                        }
                        cuts += 1;
                        let mut r = s[..i].to_vec();
                        r.extend_from_slice(&s[j..]);
                        let (q, f) = classify(&r);
                        assert_eq!(e, f);
                        let (mut middle, bad) = classify(&s[i..j]);
                        assert!(!bad);
                        let mut got = q
                            .into_iter()
                            .map(|k| if k < i { k } else { k + j - i })
                            .collect::<Vec<_>>();
                        for k in &mut middle {
                            *k += i;
                        }
                        got.append(&mut middle);
                        got.sort_unstable();
                        assert_eq!(p, got);
                        if j - i > max {
                            best = Some((i, j));
                            max = j - i;
                        }
                    }
                }
                assert_eq!(interior(&s, 1), best);
                check(
                    &Lap {
                        bytes: s,
                        widths: vec![9; n],
                    },
                    8,
                    1,
                );
            }
        }
        eprintln!("legal single cuts {cuts}");
    }
    #[test]
    fn repeated() {
        let mut seed = 1278463u64;
        for a in [0, 1, 2, 4, 255] {
            for length in 0..=66 {
                for x in [0, 1, 2, 255] {
                    let mut w = vec![2, 1, 0, 1, 2];
                    w.extend(std::iter::repeat_n(a, length));
                    w.extend_from_slice(&[x, 1, 2, 0, 1, 2, 1]);
                    let mut l = Lap {
                        bytes: vec![],
                        widths: vec![],
                    };
                    for _ in 0..19 {
                        l.bytes.extend_from_slice(&w);
                        l.widths.resize(l.bytes.len(), 40);
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        l.bytes.extend_from_slice(&[a, a, a, a, x, seed as u8]);
                        l.widths.resize(l.bytes.len(), 1);
                    }
                    l.bytes.extend_from_slice(&[x; 4]);
                    l.widths.resize(l.bytes.len(), 1);
                    check(&l, 8, 1);
                }
            }
        }
    }
}
