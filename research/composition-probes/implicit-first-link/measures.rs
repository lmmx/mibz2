//! Additive measures on labelled arrows, independent of any chosen table.
#![forbid(unsafe_code)]
#![cfg_attr(not(any(frozen, paid)), allow(dead_code))]
pub const N: usize = 256;
pub const H: u8 = 5;
pub type Stages = [u8; N];
pub struct Counts {
    pub all: [i64; N],
    pub lit: [i64; N],
    pub any: Vec<i64>,
    pub pair: Vec<i64>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Totals {
    pub early: i64,
    pub last: i64,
    pub side: i64,
    pub pulls: i64,
}
impl Counts {
    pub fn empty() -> Self {
        Self {
            all: [0; N],
            lit: [0; N],
            any: vec![0; N * N],
            pair: vec![0; N * N],
        }
    }
    pub fn predict(&self, t: &Stages) -> Totals {
        let mut n = Totals::default();
        for a in 0..N {
            if t[a] == H {
                n.pulls += self.all[a];
                n.side += self.all[a];
                for b in 0..N {
                    if t[b] != H {
                        n.last += self.any[N * a + b];
                    }
                }
            } else if t[a] >= 2 {
                n.pulls += self.lit[a];
                for b in 0..N {
                    if 0 < t[b] && t[b] < t[a] {
                        n.early += self.pair[N * a + b];
                    }
                }
            }
        }
        n
    }
}
