// Research instrumentation only: all baseline links and joins still execute.
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
struct SuffixTrace {
    stride: usize,
    side: usize,
    winner: u32,
    first: u32,
    last: u32,
    r: u32,
    p: u32,
    k: usize,
    scalar: usize,
    seam: bool,
    original: BTreeMap<u32, u32>,
    seen: BTreeSet<u32>,
    rows: BTreeMap<(usize, &'static str, usize, usize, usize), usize>,
    events: [usize; 3], // ties, common tails, spiral operations
}
impl SuffixTrace {
    fn new(stride: usize) -> Self {
        Self {
            stride,
            ..Self::default()
        }
    }
    fn finish(&mut self, a: &[u32], reason: &'static str) {
        if self.k == 0 {
            return;
        }
        let deferred = if self.seam {
            0
        } else {
            6 - usize::from(self.k == 1) - usize::from(self.p == self.r)
        };
        let mut expected = self.original.clone();
        if !self.seam {
            for (id, prev, next) in [
                (0, Some(self.p), None),
                (self.p, None, Some(0)),
                (self.last, Some(self.winner), None),
                (self.first, None, Some(self.r)),
                (self.winner, None, Some(self.last)),
                (self.r, Some(self.first), None),
            ] {
                let v = expected.get_mut(&id).expect("captured destination");
                if let Some(p) = prev {
                    *v = (*v & 0xffff0000) | p;
                }
                if let Some(n) = next {
                    *v = (*v & 0xffff) | (n << 16);
                }
            }
        }
        let mut changed = 0;
        for (&id, &old) in &self.original {
            let actual = a[id as usize * 4 + self.side];
            assert_eq!(
                actual, expected[&id],
                "deferred schedule at {reason}, k={}, node={id}",
                self.k
            );
            changed += usize::from(actual != old);
        }
        assert_eq!(changed, deferred, "exact final packed writes");
        assert!(deferred <= self.scalar);
        *self
            .rows
            .entry((self.side, reason, self.k, self.scalar, deferred))
            .or_default() += 1;
        self.k = 0;
        self.scalar = 0;
        self.seam = false;
        self.original.clear();
        self.seen.clear();
    }
    fn step(&mut self, a: &[u32], x: u32, y: u32, aw: u32, bw: u32) {
        if self.stride != 4 {
            return;
        }
        if x == y {
            self.finish(a, "common");
            self.events[1] += 1;
            return;
        }
        if aw == bw {
            self.finish(a, "tie");
            self.events[0] += 1;
            return;
        }
        let side = usize::from(aw > bw);
        let (winner, loser) = if side == 1 { (x, y) } else { (y, x) };
        if self.k != 0 && (side != self.side || winner != self.winner) {
            self.finish(a, "reversal");
        }
        let link = |id: u32| a[id as usize * 4 + side];
        let q = link(loser) & 0xffff;
        let r = link(winner) >> 16;
        if self.k == 0 {
            self.side = side;
            self.winner = winner;
            self.first = loser;
            self.r = r;
        }
        assert!(
            self.seen.insert(loser),
            "distinct losers before full-turn seam"
        );
        for id in [0, winner, loser, q, r] {
            self.original.entry(id).or_insert_with(|| link(id));
        }
        self.k += 1;
        self.last = loser;
        self.p = q;
        self.scalar += if q == winner {
            0
        } else if q == r {
            4
        } else {
            5
        };
        self.seam = loser == self.r;
    }
    fn after(&mut self, a: &[u32]) {
        if self.seam {
            self.finish(a, "seam");
        }
    }
    fn spiral(&mut self, a: &[u32]) {
        self.finish(a, "spiral");
        self.events[2] += 1;
    }
    fn emit(&self, done: bool) {
        println!(
            "EVENTS\t{}\t{}\t{}\t{}\t{}",
            self.stride,
            self.events[0],
            self.events[1],
            self.events[2],
            if done { "remaining" } else { "arena" }
        );
        for ((side, reason, k, scalar, deferred), count) in &self.rows {
            println!("PHASE\t{side}\t{reason}\t{k}\t{scalar}\t{deferred}\t{count}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn materialize(a: &mut [u32], order: &[u32], side: usize) {
        a[side] = order[order.len() - 1] | (order[0] << 16);
        for (i, &id) in order.iter().enumerate() {
            let p = if i == 0 { 0 } else { order[i - 1] };
            let n = order.get(i + 1).copied().unwrap_or(0);
            a[id as usize * 4 + side] = p | (n << 16);
        }
    }
    #[test]
    fn phase_tracer_against_independent_list_edits() {
        for n in 2..=9 {
            for pos in 0..n - 1 {
                for side in 0..2 {
                    for cuts in 1..=2 * (n - pos - 1) + 1 {
                        let mut order: Vec<u32> = (1..=n as u32).collect();
                        let winner = order[pos];
                        let mut a = vec![0; (n + 1) * 4];
                        materialize(&mut a, &order, side);
                        let mut t = SuffixTrace::new(4);
                        for i in 0..cuts {
                            let loser = *order.last().unwrap();
                            let (x, y, aw, bw) = if side == 0 {
                                (loser, winner, 1, 2)
                            } else {
                                (winner, loser, 2, 1)
                            };
                            t.step(&a, x, y, aw, bw);
                            assert_eq!(t.seam, (i + 1) % (n - pos - 1) == 0);
                            order.pop();
                            let at = order.iter().position(|&v| v == winner).unwrap();
                            order.insert(at + 1, loser);
                            materialize(&mut a, &order, side);
                            t.after(&a);
                        }
                        t.finish(&a, "arena");
                        assert_eq!(
                            t.rows
                                .iter()
                                .map(|((_, _, k, _, _), count)| k * count)
                                .sum::<usize>(),
                            cuts
                        );
                    }
                }
            }
        }
    }
}
