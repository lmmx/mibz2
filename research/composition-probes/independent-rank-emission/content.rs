//! Count exact prior occurrences, including across stock allocations.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod tape;
use std::collections::HashSet;
use tape::{Join, Observer};
const NONE: u32 = u32::MAX;
#[derive(Default)]
struct Contents {
    head: Vec<u32>,
    prior: Vec<u32>,
    whole: HashSet<Vec<u8>>,
    joins: usize,
    cold: usize,
    atomic: usize,
    whole_hot: usize,
    whole_cold: usize,
    hit_hot: usize,
    hit_cold: usize,
    bytes: usize,
    logical: usize,
    atomic_hits: usize,
    sampled: usize,
    candidates: usize,
}
fn key(t: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([t[0], t[1]]))
}
impl Observer for Contents {
    fn begin(&mut self, _: usize, tape: &[u8]) {
        self.head = vec![NONE; 65536];
        self.prior = Vec::with_capacity(tape.len());
    }
    fn join(&mut self, j: Join, t: &[u8]) {
        let Join { m, n, at, .. } = j;
        let stop = at - if m + n >= 8191 { 4 } else { 0 };
        let word = &t[at..at + m + n];
        let prefix = &t[..stop];
        while self.prior.len() + 2 <= prefix.len() {
            let p = self.prior.len();
            let k = key(&prefix[p..]);
            self.prior.push(self.head[k]);
            self.head[k] = p as u32;
        }
        // Full equality is required. The key only rules out impossible starts.
        let mut i = self.head[key(word)];
        let mut hit = false;
        while i != NONE {
            self.candidates += 1;
            let from = i as usize;
            if prefix[from..].starts_with(word) {
                hit = true;
                break;
            }
            i = self.prior[from];
        }
        if self.joins % 2053 == 0 {
            assert_eq!(hit, prefix.windows(word.len()).any(|v| v == word));
            self.sampled += 1;
        }
        let exact = !self.whole.insert(word.to_owned());
        assert!(!exact || hit);
        let cold = m.max(n) > 32;
        self.joins += 1;
        self.cold += cold as usize;
        self.atomic += (m + n == 2) as usize;
        if exact {
            self.whole_hot += (!cold) as usize;
            self.whole_cold += cold as usize;
        }
        if hit {
            self.atomic_hits += (m + n == 2) as usize;
            self.hit_hot += (!cold) as usize;
            self.hit_cold += cold as usize;
            self.bytes += 64 * (m.div_ceil(32) + n.div_ceil(32));
            self.logical += m + n;
        }
    }
}
fn main() {
    println!("joins cold atomic whole_hot whole_cold hit_hot hit_cold bytes logical atomic_hits sampled candidates");
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap() {
        let mut s = Contents::default();
        tape::replay(&entry.unwrap().path(), &mut s);
        rows.push([
            s.joins,
            s.cold,
            s.atomic,
            s.whole_hot,
            s.whole_cold,
            s.hit_hot,
            s.hit_cold,
            s.bytes,
            s.logical,
            s.atomic_hits,
            s.sampled,
            s.candidates,
        ]);
    }
    rows.sort();
    for row in rows {
        println!("{}", row.map(|n| n.to_string()).join(" "));
    }
}
