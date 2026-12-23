// Offline observers only. One scope per block. Keep complete keys for equality.
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Counts {
    n: [usize; 4],
    units: [usize; 4],
    bytes: [usize; 4],
    gaps: Vec<usize>,
}

#[derive(Default)]
pub struct Trace {
    last: HashMap<(u128, usize), usize>,
    contents: HashSet<Vec<u8>>,
    shared: HashSet<u64>,
    all: Counts,
    deferred: Counts,
}

impl Trace {
    pub fn see(
        &mut self,
        pos: usize,
        key: u128,
        handle: u64,
        value: &[u8],
        deferred: bool,
        units: usize,
    ) {
        let prev = self.last.insert((key, value.len()), pos);
        let fresh = self.contents.insert(value.to_vec());
        let alias = !self.shared.insert(handle);
        assert!(!fresh || (prev.is_none() && !alias));
        let bucket = if prev.is_some() {
            0
        } else if fresh {
            2
        } else {
            1
        };
        for c in std::iter::once(&mut self.all).chain(deferred.then_some(&mut self.deferred)) {
            c.n[bucket] += 1;
            c.units[bucket] += units;
            c.bytes[bucket] += value.len();
            if let Some(p) = prev {
                c.gaps.push(pos - p);
            } else if alias {
                c.n[3] += 1;
                c.units[3] += units;
                c.bytes[3] += value.len();
            }
        }
    }
    pub fn emit(&self, block: usize, arm: &str, joins: usize) {
        for (label, c) in [("all", &self.all), ("deferred", &self.deferred)] {
            println!(
                "TRACE {block} {arm} {label} {joins} {:?} {:?} {:?} {:?}",
                c.n, c.bytes, c.units, c.gaps
            );
        }
    }
}

// A shared handle identifies the ordered tree, independent of tape placement.
// Literals 0..255 are canonical. Empty joins forward, even on the DAG path.
#[derive(Default)]
pub struct Trees {
    pub shape: HashMap<u32, u32>,
    pub intern: HashMap<(u32, u32), u32>,
    pub roots: HashMap<u32, u32>,
    pub joins: usize,
    pub raw: HashMap<u32, u128>,
}
impl Trees {
    pub fn get(&self, x: u32) -> u32 {
        if x >> 19 == 1 {
            x & 255
        } else {
            self.shape[&x]
        }
    }
    pub fn join(&mut self, x: u32, y: u32, z: u32) {
        if x == 0 || y == 0 {
            return;
        }
        self.joins += 1;
        self.raw.insert(z, (x as u128) << 32 | y as u128);
        let pair = (self.get(x), self.get(y));
        let next = self.intern.len() as u32 + 256;
        let id = *self.intern.entry(pair).or_insert(next);
        assert!(self.shape.insert(z, id).is_none());
    }
}
