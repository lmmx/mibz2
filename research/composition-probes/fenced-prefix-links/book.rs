//! Independent path oracle and interval arithmetic, never called by the
//! timed constructor. Its unit is an original command, not a byte.
#![forbid(unsafe_code)]
#![cfg_attr(not(frozen), allow(dead_code))]
use super::anchors;

#[derive(Default, Copy, Clone)]
pub(super) struct Rule {
    pub stage: usize,
    pub base: u32,
    pub width: u32,
}
pub(super) struct Book {
    pub rule: [Rule; 256],
    pub total: u32,
    pub depth: usize,
    pub words: Vec<Vec<u32>>,
}
impl Book {
    pub fn load(line: &str) -> Self {
        let (_, colours) = line.rsplit_once(' ').unwrap();
        assert_eq!(colours.len(), 256);
        let mut rule = [Rule::default(); 256];
        let mut depth = 0;
        for (a, t) in colours.bytes().enumerate() {
            let s = usize::from(t - b'0');
            assert!(s <= 4);
            rule[a].stage = s;
            depth = depth.max(s);
        }
        let mut words: Vec<Vec<u32>> = Vec::new();
        for layer in 1..=depth {
            let cut = words.len();
            if cut > 0 {
                words.push(vec![]);
            } // globally unoccupied tie code
            for (a, r) in rule
                .iter_mut()
                .enumerate()
                .filter(|(_, r)| r.stage == layer)
            {
                r.base = words.len() as u32;
                r.width = cut as u32;
                for c in 0..cut {
                    let mut w = vec![];
                    if !words[c].is_empty() {
                        w.push(a as u32);
                        w.extend_from_slice(&words[c]);
                    }
                    words.push(w);
                }
                words.push(vec![a as u32]);
            }
        }
        assert!(words.len() <= 12_000);
        Self {
            rule,
            total: words.len() as u32,
            depth,
            words,
        }
    }
    pub fn applies(&self, b: u32, dict: usize) -> bool {
        let stop = (u32::MAX >> b).min(u16::MAX as u32);
        self.total + dict as u32 <= stop
    }
    fn rule_for(&self, a: u32) -> Rule {
        self.rule.get(a as usize).copied().unwrap_or_default()
    }
    fn predict(&self, count: &[usize; 256], w: &[usize]) -> (usize, usize) {
        let mut d = 0;
        let mut q = 0;
        for (i, f) in self.rule.iter().enumerate() {
            if f.stage > 1 {
                q += count[i];
                for (j, g) in self.rule.iter().enumerate() {
                    if g.stage > 0 && g.stage < f.stage {
                        d += w[i * 256 + j];
                    }
                }
            }
        }
        (d, q)
    }
    // Walk the ORIGINAL arrows independently from every u. Pay no
    // attention to the packed min or to the order of writes.
    pub fn reference(
        &self,
        old: &[u32],
        bits: u32,
        mark: u32,
    ) -> (Vec<u32>, [usize; 5], usize, usize) {
        let mut pinned = vec![false; old.len()];
        for a in anchors(old.len(), mark) {
            pinned[a] = true;
        }
        let mask = (1 << bits) - 1;
        let mut ans = Vec::with_capacity(old.len());
        let mut dead = vec![false; old.len()];
        let mut counts = [0; 5];
        let (mut d, mut q) = (0, 0);
        let mut sizes = vec![0; old.len()];
        for (u, &e) in old.iter().enumerate() {
            let c = e >> bits;
            let r = self.rule_for(c);
            let v = (e & mask) as usize;
            if r.stage == 0 {
                ans.push(((self.total + c) << bits) | v as u32);
                continue;
            }
            q += usize::from(r.stage > 1);
            let mut label = [0u32; 4];
            label[0] = c;
            let mut n = 1;
            let mut t = r.stage;
            let mut x = v;
            while !pinned[x] {
                let b = old[x] >> bits;
                let s = self.rule_for(b).stage;
                if s == 0 || s >= t {
                    break;
                }
                label[n] = b;
                n += 1;
                t = s;
                x = (old[x] & mask) as usize;
            }
            if n > 1 {
                assert!(!std::mem::replace(&mut dead[v], true));
                d += 1;
            }
            let mut code = None;
            for &b in label[..n].iter().rev() {
                let step = self.rule_for(b);
                code = Some(step.base + code.unwrap_or(step.width));
            }
            let code = code.unwrap();
            assert_eq!(self.words[code as usize], label[..n]);
            sizes[u] = n;
            ans.push((code << bits) | x as u32);
        }

        // Check both packed equality and row order. The formula is
        // evaluated in batches, even within layers with repeated labels.
        let mut online = vec![u32::MAX; old.len()];
        for layer in 0..=self.depth {
            for (u, &e) in old.iter().enumerate() {
                let c = e >> bits;
                let f = self.rule_for(c);
                if f.stage != layer {
                    continue;
                }
                let v = e & mask;
                let z = match layer {
                    0 => e + (self.total << bits),
                    1 => v | (f.base << bits),
                    _ => (f.base << bits) + online[v as usize].min((f.width << bits) | v),
                };
                assert_eq!(z, ans[u]);
                if !pinned[u] {
                    online[u] = z;
                }
            }
        }
        let mut at = mark as usize;
        let mut visits = 0;
        for u in 0..old.len() {
            if pinned[u] {
                assert!(!dead[u]);
            }
            if !dead[u] {
                assert!(!dead[(ans[u] & mask) as usize]);
                counts[sizes[u]] += 1;
            }
        }
        let mut mass = 0;
        let mut checked = vec![false; old.len()];
        while !checked[at] {
            assert!(!dead[at]);
            visits += 1;
            let mut x = at;
            for _ in 0..sizes[at].max(1) {
                assert!(!std::mem::replace(&mut checked[x], true));
                mass += 1;
                x = (old[x] & mask) as usize;
            }
            at = (ans[at] & mask) as usize;
            assert_eq!(at, x);
        }
        assert_eq!(at, mark as usize);
        assert_eq!((mass, visits), (old.len(), old.len() - d));
        assert_eq!(counts.iter().sum::<usize>(), visits);
        assert_eq!(counts[2] + 2 * counts[3] + 3 * counts[4], d);
        (ans, counts, d, q)
    }
}
pub(super) const SPECS: &str = include_str!("tables.txt");

#[cfg(frozen)]
pub(super) fn oracle(
    index: usize,
    old: &[u32],
    bits: u32,
    mark: u32,
    dict: usize,
    count: &[usize; 256],
    w: &[usize],
) {
    for line in SPECS.lines() {
        let tag = line.split_whitespace().next().unwrap();
        let book = Book::load(line);
        let ok = book.applies(bits, dict);
        let (d, q) = book.predict(count, w);
        let (cuts, reads, h) = if ok {
            let (_, h, cut, n) = book.reference(old, bits, mark);
            assert_eq!((d, q), (cut, n));
            (d, q, h)
        } else {
            (0, 0, [old.len(), 0, 0, 0, 0])
        };
        let [h0, h1, h2, h3, h4] = h;
        let slots = book.total;
        let used = book.words.iter().filter(|w| !w.is_empty()).count();
        let ok = usize::from(ok);
        println!("{tag} {index} {ok} {slots} {used} {cuts} {reads} {h0} {h1} {h2} {h3} {h4}");
    }
}
