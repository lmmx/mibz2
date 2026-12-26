//! The traced-windows front beside the shipped records front it would replace.
use mibz2::cfe::Syms;

pub mod front;

/// A block's symbols as the kernel takes them
pub fn block(s: &Syms) -> front::Block<'_> {
    front::Block { syms: s.bytes(), pos256: s.pos256(), seq: s.seq(), eob: s.eob(), max_len: s.max_len() }
}

/// The blocks of a file: level, first bit, symbols, one a line from `blocks`
pub fn blocks(list: &str) -> Vec<(u32, u64, usize)> {
    std::fs::read_to_string(list)
        .unwrap()
        .lines()
        .map(|l| {
            let c: Vec<u64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
            (c[1] as u32, c[2], c[3] as usize)
        })
        .collect()
}

/// xorshift, for the made and the damaged blocks
pub struct Rnd(pub u64);
impl Rnd {
    pub fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as usize
    }
}

/// The kernel and the shipped front, and what came of comparing them
#[derive(Default)]
pub struct Pair {
    pub shipped: mibz2::cfe::Records,
    pub kernel: front::Front,
    pub same: u64,
    pub refused: u64,
    pub left: u64,
    pub left_inside: u64,
}

impl Pair {
    /// Both on one block. A difference in anything the shipped front leaves is a panic, and so is a block that the
    /// kernel takes and the shipped front refuses. True if the kernel took it.
    pub fn compare(&mut self, s: &Syms, what: &dyn Fn() -> String) -> bool {
        let want = self.shipped.front(s);
        let got = self.kernel.front(&block(s));
        match (&want, got) {
            (Ok(n), Some(k)) => {
                let (runs, counts, trusted, len, injective) = self.shipped.left();
                assert!(trusted == (k < 1 << 24) && len == k && *n == k, "{}: length {n} {k}", what());
                if runs != &self.kernel.runs[..] {
                    let j = runs.iter().zip(&self.kernel.runs).position(|(a, b)| a != b);
                    let near = |r: &[u16]| j.map(|j| r[j.saturating_sub(2)..(j + 6).min(r.len())].iter().map(|x| format!("{}:{}", x >> 8, x & 255)).collect::<Vec<_>>());
                    panic!("{}: records {} {} at {j:?}: {:?} {:?}", what(), runs.len(), self.kernel.runs.len(), near(runs), near(&self.kernel.runs));
                }
                assert!(counts == &self.kernel.counts, "{}: rows of a byte", what());
                assert!(injective == front::injective(&block(s)), "{}: injective", what());
                self.same += 1;
                true
            }
            (Err(e), Some(_)) => panic!("{}: taken where the shipped front says {e}", what()),
            (Ok(_), None) => {
                self.left += 1;
                self.left_inside += u64::from(s.bytes().iter().all(|&x| usize::from(x) < s.alphabet()));
                false
            }
            (Err(_), None) => {
                self.refused += 1;
                false
            }
        }
    }
}
