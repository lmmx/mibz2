//! Candidate kernels, each checked against the shipped stage it would replace.
use mibz2::cfe::{Canon, Syms};

pub mod dense;

/// A front that writes what the constructor reads, in a layout of its own
pub trait Front {
    /// False: declined, or the block is malformed
    fn front(&mut self, s: &Syms) -> bool;
    fn canon(&self) -> Canon;
}

/// First difference between two results, in words
pub fn differ(a: &Canon, b: &Canon) -> Option<String> {
    if a == b {
        return None;
    }
    if (a.m, a.n, a.mark, a.runs) != (b.m, b.n, b.mark, b.runs) {
        return Some(format!("m n mark runs {:?} {:?}", (a.m, a.n, a.mark, a.runs), (b.m, b.n, b.mark, b.runs)));
    }
    if a.strips != b.strips {
        let k = a.strips.iter().zip(&b.strips).position(|(x, y)| x != y).unwrap_or(a.strips.len().min(b.strips.len()));
        return Some(format!("strips {} {} at {k}: {:?} {:?}", a.strips.len(), b.strips.len(), a.strips.get(k / 3 * 3..k / 3 * 3 + 3), b.strips.get(k / 3 * 3..k / 3 * 3 + 3)));
    }
    if a.thin != b.thin || a.rows != b.rows || a.thick != b.thick {
        return Some("totals".into());
    }
    for c in 0..256 {
        if a.ranks[c] != b.ranks[c] {
            let k = a.ranks[c].iter().zip(&b.ranks[c]).position(|(x, y)| x != y);
            return Some(format!("byte {c}, rank {k:?} of {} {}", a.ranks[c].len(), b.ranks[c].len()));
        }
    }
    Some("unnamed".into())
}

/// The first bits of a file's blocks, one a line from `blocks`
pub fn bits(list: &str) -> Vec<(u32, u64, usize)> {
    std::fs::read_to_string(list)
        .unwrap()
        .lines()
        .map(|l| {
            let c: Vec<u64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
            (c[1] as u32, c[2], c[3] as usize)
        })
        .collect()
}

/// The shipped front behind the same trait: the checker's own check
#[derive(Default)]
pub struct Control(mibz2::cfe::Shipped);

impl Front for Control {
    fn front(&mut self, s: &Syms) -> bool {
        self.0.front(s)
    }
    fn canon(&self) -> Canon {
        self.0.canon()
    }
}

pub fn by_name(n: &str) -> Box<dyn Front> {
    match n {
        "control" => Box::new(Control::default()),
        "dense" => Box::new(dense::Dense::default()),
        "dense-plain" => Box::new(dense::Dense::plainly()),
        _ => panic!("no kernel {n}"),
    }
}
