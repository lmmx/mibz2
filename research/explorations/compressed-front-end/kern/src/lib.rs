//! Candidate kernels, each checked against the shipped stage it would replace.
use mibz2::cfe::{Canon, Shipped, Syms};

pub mod dense;
pub mod made;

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
pub struct Control(Shipped);

impl Front for Control {
    fn front(&mut self, s: &Syms) -> bool {
        self.0.front(s)
    }
    fn canon(&self) -> Canon {
        self.0.canon()
    }
}

/// The shipped front as the caller of `try_front` with `short` has it, which `Shipped` does not offer: a block that may
/// be short of its bound and has too many literals for its rows is declined, by the estimate of the shipped `short_of_rows` from
/// its two bitmaps; and the buffer is one for any block from the start
pub struct Short(Shipped);

impl Default for Short {
    fn default() -> Self {
        // (the shipped front makes its buffer for the largest bound it has read a block of)
        let mut s = Shipped::default();
        s.front(&Syms::new(vec![2; 40_000], std::array::from_fn(|x| x as u8), 40, 0, 900_000));
        Short(s)
    }
}

impl Front for Short {
    fn front(&mut self, s: &Syms) -> bool {
        // (that front's other refusals come before or after, and leave nothing behind)
        s.admits() && !short_of_rows(s) && self.0.front(s)
    }
    fn canon(&self) -> Canon {
        self.0.canon()
    }
}

/// The shipped test, from bitmaps as it has them
fn short_of_rows(b: &Syms) -> bool {
    let s = b.bytes();
    let words = s.len() / 64 + 3;
    let (mut lit, mut one) = (vec![0u64; words], vec![0u64; words]);
    for (i, &x) in s.iter().enumerate() {
        lit[i / 64] |= u64::from(x > 1) << (i % 64);
        one[i / 64] |= u64::from(x > 0) << (i % 64);
    }
    one[s.len() / 64] |= 1 << (s.len() % 64);
    let literals: usize = lit.iter().map(|w| w.count_ones() as usize).sum();
    let of = |step: usize| {
        let (mut l, mut rows) = (0, 0);
        for i in (0..(s.len() / 64).saturating_sub(1)).step_by(step) {
            let mut run = lit[i];
            l += run.count_ones() as usize;
            for j in 1..=21 {
                run &= !(lit[i] >> j | lit[i + 1] << (64 - j));
                let b = run & (one[i] >> j | one[i + 1] << (64 - j));
                rows += ((run.count_ones() + b.count_ones()) as usize) << (j - 1);
            }
        }
        literals * (l + rows) / l.max(1)
    };
    4 * of(8) < 3 * b.max_len() && literals * 100 > of(1) * 16
}

/// What kernel `n` is to agree with
pub fn reference(n: &str) -> Box<dyn Front> {
    if n.ends_with("-short") {
        Box::new(Short::default())
    } else {
        Box::new(Control::default())
    }
}

pub fn by_name(n: &str) -> Box<dyn Front> {
    match n {
        "control" => Box::new(Control::default()),
        "control-short" => Box::new(Short::default()),
        "dense" => Box::new(dense::Dense::default()),
        // its caller's other way of asking
        "dense-short" => Box::new(dense::Dense::short()),
        // paths that few blocks take, for every block
        "dense-plain" => Box::new(dense::Dense::plainly()),
        "dense-64" => Box::new(dense::Dense::wide(false)),
        "dense-64-later" => Box::new(dense::Dense::wide(true)),
        _ => panic!("no kernel {n}"),
    }
}
