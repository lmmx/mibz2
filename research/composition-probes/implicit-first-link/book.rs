//! Decode every possible source by following just the original arrows.
//! The constructor under test has no access to this reference or the graph.
#![forbid(unsafe_code)]
#[cfg(frozen)]
use super::measures::Counts;
use super::measures::{Stages, Totals, H, N};
pub const SPECS: &str = include_str!("tables.txt");
#[derive(Default, Copy, Clone)]
pub struct Rule {
    pub start: u32,
    pub width: u32,
}
pub struct Book {
    pub t: Stages,
    pub rule: [Rule; N],
    pub slots: u32,
    words: Vec<Vec<u32>>,
}
#[cfg_attr(paid, allow(dead_code))]
pub struct Expected {
    pub edge: Vec<u32>,
    pub side: Vec<Option<u16>>,
    pub n: Totals,
    pub both: usize,
    pub head_nl: usize,
    pub tail_nl: usize,
    pub tail_compound: usize,
}
impl Book {
    pub fn load(line: &str) -> Self {
        let text = line.split_whitespace().last().unwrap();
        let mut t = [0; N];
        assert_eq!(text.len(), N);
        for (r, a) in t.iter_mut().zip(text.bytes()) {
            *r = a - b'0';
            assert!(*r <= H);
        }
        let mut rule = [Rule::default(); N];
        let mut words: Vec<Vec<u32>> = Vec::new();
        for k in 1..H {
            if !t.contains(&k) {
                continue;
            }
            let old = words.len();
            if old > 0 {
                words.push(vec![]);
            }
            for a in 0..N {
                if t[a] != k {
                    continue;
                }
                rule[a] = Rule {
                    start: words.len() as u32,
                    width: old as u32,
                };
                for j in 0..=old {
                    let mut x = vec![];
                    if j == old || !words[j].is_empty() {
                        x.push(a as u32);
                        if j != old {
                            x.extend_from_slice(&words[j]);
                        }
                    }
                    words.push(x);
                }
            }
        }
        let slots = words.len() as u32;
        assert!(slots <= 4096);
        Self {
            t,
            rule,
            slots,
            words,
        }
    }
    pub fn fits(&self, bits: u32, dict: usize) -> bool {
        (16..=18).contains(&bits)
            && (256..=65535).contains(&dict)
            && 2 * (dict + self.slots as usize) + 1 < (u32::MAX >> bits) as usize
    }

    pub fn reference(
        &self,
        old: &[u32],
        bits: u32,
        dict: usize,
        last: &[usize],
        pins: &[bool],
        mark: u32,
    ) -> Expected {
        assert!(self.fits(bits, dict));
        let m = old.len();
        let mask = (1 << bits) - 1;
        let f = self.slots + dict as u32;
        let code = |x: usize| old[x] >> bits;
        let next = |x: usize| (old[x] & mask) as usize;
        let stage = |x: usize| {
            let s = self.t[last[x]];
            if s == H || code(x) < 256 {
                s
            } else {
                0
            }
        };
        let take = |x: usize| {
            let y = next(x);
            let a = stage(x);
            let b = stage(y);
            !pins[y] && b < a && (a == H || b > 0)
        };
        let mut n = Totals::default();
        let mut hidden = vec![false; m];
        let mut side = vec![None; m];
        let mut edge = vec![u32::MAX; m];
        let (mut both, mut head_nl, mut tail_nl, mut tail_compound) = (0, 0, 0, 0);
        for x in 0..m {
            if take(x) {
                assert!(!std::mem::replace(&mut hidden[next(x)], true));
                if stage(x) == H {
                    n.last += 1;
                    head_nl += usize::from(code(x) >= 256);
                    tail_nl += usize::from(code(next(x)) >= 256);
                    both += usize::from(code(x) >= 256 && code(next(x)) >= 256);
                    tail_compound += usize::from(take(next(x)));
                } else {
                    n.early += 1;
                }
            }
            n.pulls += i64::from(stage(x) > 1);
            // Derive the label from the original command path, without using
            // any packed suffix or a read from the new graph.
            let mut w = [0u32; H as usize];
            let mut len = 0;
            let mut at = x;
            loop {
                w[len] = code(at);
                len += 1;
                if !take(at) {
                    break;
                }
                at = next(at);
            }
            let label = if stage(x) == H {
                n.side += 1;
                side[x] = Some(u16::try_from(w[0]).unwrap());
                &w[1..len]
            } else {
                &w[..len]
            };
            let mut id = if label.is_empty() {
                f
            } else if label[0] >= 256 || self.t[label[0] as usize] == 0 {
                assert_eq!(label.len(), 1);
                self.slots + label[0]
            } else {
                let mut id = None;
                for &a in label.iter().rev() {
                    let r = self.rule[a as usize];
                    id = Some(r.start + id.unwrap_or(r.width));
                }
                let id = id.unwrap();
                assert_eq!(&self.words[id as usize], label);
                id
            };
            if stage(x) == H {
                id += f + 1;
            }
            edge[x] = (id << bits) | next(at) as u32;
        }
        // Read the actual *adjacent* tape. The lead is addressed by the
        // preceding word, with mark as the seed. No label oracle here.
        let mut cursor = mark as usize;
        let mut before = mark;
        let mut visited = vec![false; m];
        let mut issued = 0;
        for _ in 0..(m - (n.early + n.last) as usize) {
            let x = (before & mask) as usize;
            assert_eq!(x, cursor);
            assert!(!hidden[x]);
            let link = edge[x];
            let mut id = link >> bits;
            let mut emit = |a| {
                assert!(!std::mem::replace(&mut visited[cursor], true));
                assert_eq!(code(cursor), a);
                cursor = next(cursor);
            };
            if id > f {
                issued += 1;
                emit(u32::from(side[x].unwrap()));
                id -= f + 1;
            }
            if id < f {
                issued += 1;
                if id < self.slots {
                    let word = &self.words[id as usize];
                    assert!(!word.is_empty());
                    for &a in word {
                        emit(a);
                    }
                } else {
                    emit(id - self.slots);
                }
            }
            before = link;
            assert_eq!(cursor, (before & mask) as usize);
        }
        assert_eq!(issued + n.early as usize, m);
        assert!(visited.into_iter().all(|b| b));
        assert_eq!(cursor, mark as usize);
        assert!(pins.iter().zip(hidden).all(|(&p, h)| !p || !h));
        Expected {
            edge,
            side,
            n,
            both,
            head_nl,
            tail_nl,
            tail_compound,
        }
    }
}

#[cfg(frozen)]
#[allow(clippy::too_many_arguments)]
pub fn report(
    index: usize,
    old: &[u32],
    bits: u32,
    dict: usize,
    last: &[usize],
    pins: &[bool],
    mark: u32,
    s: &Counts,
) {
    for line in SPECS.lines() {
        let tag = &line[..1];
        let b = Book::load(line);
        let slots = b.slots;
        if !b.fits(bits, dict) {
            println!("{tag} {index} {slots} 0 0 0 0 0 0 0 0 0");
            continue;
        }
        let a = b.reference(old, bits, dict, last, pins, mark);
        assert_eq!(a.n, s.predict(&b.t));
        assert_eq!(a.edge.len(), old.len());
        assert_eq!(a.side.iter().flatten().count() as i64, a.n.side);
        println!(
            "{tag} {index} {slots} 1 {} {} {} {} {} {} {} {}",
            a.n.early, a.n.last, a.n.pulls, a.n.side, a.head_nl, a.tail_nl, a.both, a.tail_compound
        );
    }
}
