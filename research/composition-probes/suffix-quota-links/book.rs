//! Independent semantic interpreter for *all* graph positions. It reads
//! only original arrows. The paid implementation cannot read any of them.
#![forbid(unsafe_code)]
use super::grammar::{charge, direct, Bill, Profile, Types, CAP, DEPTH, N};
pub const SPECS: &str = include_str!("tables.txt");
#[derive(Debug, Default, Clone, Copy)]
pub struct Rule {
    pub single: u32,
    pub first: u32,
    pub quota: u32,
}
pub struct Book {
    pub rule: [Rule; N],
    pub t: Types,
    pub slots: u32,
    pub words: Vec<Vec<u32>>,
}
#[allow(dead_code)]
pub struct Expected {
    pub edge: Vec<u32>,
    pub bill: Bill,
    pub hist: [usize; DEPTH + 1],
    pub closed: usize,
    pub aliased: usize,
    pub stored: usize,
}
impl Book {
    pub fn load(t: Types) -> Self {
        let mut rule = [Rule::default(); N];
        let (q, end, count) = Profile::of(&t).costs();
        assert!(count <= CAP);
        let mut words = vec![vec![]; count];
        let mut next = 0usize;
        let mut last = end;
        for (layer, &quota) in q.iter().enumerate() {
            assert_eq!(quota, next);
            for (a, c) in t
                .iter()
                .enumerate()
                .filter(|(_, c)| usize::from(c.level) == layer + 1)
            {
                assert!(words[next].is_empty());
                words[next] = vec![a as u32];
                let single = (256 + next) as u32;
                next += 1;
                let pos = if c.publish { &mut next } else { &mut last };
                let first = (256 + *pos) as u32;
                for j in 0..quota {
                    assert!(words[*pos].is_empty() && !words[j].is_empty());
                    let mut w = vec![a as u32];
                    w.extend_from_slice(&words[j]);
                    words[*pos] = w;
                    *pos += 1;
                }
                rule[a] = Rule {
                    single,
                    first,
                    quota: quota as u32,
                };
            }
        }
        assert_eq!((next, last), (end, count));
        let mut order = words.clone();
        order.sort_unstable();
        order.dedup();
        assert_eq!(order.len(), count);
        assert!(words.iter().all(|w| !w.is_empty() && w.len() <= DEPTH));
        Self {
            rule,
            t,
            slots: count as u32,
            words,
        }
    }
    pub fn fits(&self, bits: u32, dict: usize) -> bool {
        (16..=18).contains(&bits)
            && (256..=65535).contains(&dict)
            && (dict + self.slots as usize) <= (u32::MAX >> bits) as usize
    }
    /// Interpret each maximal downward route with no incoming pin, then
    /// compute the actual consumed prefix *backwards*. The physical row's
    /// target may be a hidden source on another row's execution only.
    pub fn reference(
        &self,
        old: &[u32],
        bits: u32,
        dict: usize,
        pins: &[bool],
        mark: u32,
        stream: &[u16],
    ) -> Expected {
        assert!(self.fits(bits, dict));
        let m = old.len();
        let mask = (1 << bits) - 1;
        let code = |x: usize| old[x] >> bits;
        let step = |x: usize| (old[x] & mask) as usize;
        let class = |x: usize| self.t.get(code(x) as usize).copied().unwrap_or_default();
        let mut edge = vec![u32::MAX; m];
        let mut hidden = vec![false; m];
        let mut stored = 0;
        let mut len = vec![1usize; m];
        let mut closed = 0;
        let mut aliased = 0;
        for x in 0..m {
            let mut at = [0; DEPTH];
            at[0] = x;
            let mut y = x;
            let mut k = 1;
            loop {
                let z = step(y);
                if pins[z] || !class(y).above(class(z)) {
                    break;
                }
                at[k] = z;
                k += 1;
                y = z;
            }
            let mut take = 1;
            for j in (1..k).rev() {
                take = if take == 1 || class(at[j]).publish {
                    take + 1
                } else {
                    1
                };
            }
            len[x] = take;
            stored += take - 1;
            let a = code(x);
            let word = if class(x).level == 0 {
                a + if a >= 256 { self.slots } else { 0 }
            } else {
                let mut val = self.rule[code(at[take - 1]) as usize].single;
                for &i in at[..take - 1].iter().rev() {
                    let r = self.rule[code(i) as usize];
                    assert!((256..256 + r.quota).contains(&val));
                    val = r.first + val - 256;
                }
                let w = &self.words[(val - 256) as usize];
                assert_eq!(w.len(), take);
                assert!(w.iter().copied().eq(at[..take].iter().copied().map(code)));
                val
            };
            assert!(word < (u32::MAX >> bits));
            if take > 1 {
                let y = step(x);
                assert!(!pins[y] && !std::mem::replace(&mut hidden[y], true));
                closed += usize::from(!class(x).publish);
                aliased += usize::from(step(at[take - 1]) != y && pins[step(at[take - 1])]);
            }
            edge[x] = (word << bits) | step(at[take - 1]) as u32;
        }
        let mut hist = [0usize; DEPTH + 1];
        let mut seen = vec![false; m];
        let mut x = mark as usize;
        let mut y = x;
        let bill = charge(&self.t, stream);
        assert_eq!(direct(&self.t, stream), (bill.cut, bill.q));
        assert_eq!(bill.m, m);
        assert_eq!(hidden.iter().filter(|&&v| v).count(), bill.cut);
        for _ in 0..(m - bill.cut) {
            assert_eq!(x, y);
            assert!(!hidden[x]);
            hist[if code(x) >= 256 { 0 } else { len[x] }] += 1;
            for j in 0..len[x] {
                assert!(!std::mem::replace(&mut seen[y], true));
                assert_eq!(hidden[y], j > 0);
                y = step(y);
            }
            x = (edge[x] & mask) as usize;
        }
        assert!(seen.iter().all(|&v| v));
        assert_eq!((x, y), (mark as usize, mark as usize));
        assert_eq!(hist[0], bill.opaque);
        assert_eq!(hist.iter().sum::<usize>(), m - bill.cut);
        assert_eq!(
            hist.iter()
                .enumerate()
                .map(|(i, n)| i.max(1) * n)
                .sum::<usize>(),
            m
        );
        Expected {
            edge,
            bill,
            hist,
            closed,
            aliased,
            stored,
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
    pins: &[bool],
    mark: u32,
    stream: &[u16],
    bands: usize,
) {
    let b = Book::load(super::grammar::decode(SPECS.lines().next().unwrap()));
    let answer = b.reference(old, bits, dict, pins, mark, stream);
    let mut row = vec![
        index,
        old.len(),
        bands,
        dict,
        bits as usize,
        mark as usize,
        b.slots as usize,
        answer.bill.cut,
        answer.bill.q,
        answer.closed,
        answer.aliased,
        answer.stored,
    ];
    row.extend(answer.bill.p);
    row.extend(answer.hist);
    println!(
        "{}",
        row.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    );
}
