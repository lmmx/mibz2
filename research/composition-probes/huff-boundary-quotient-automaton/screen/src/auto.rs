//! The boundary quotient automaton of a canonical prefix code.
//!
//! A decoder that only wants to know where codewords start needs, at a bit boundary, the
//! residual of the codeword in progress as a function "future bits -> bits still to go". For
//! a node of the code tree whose leaves all have one length that is a constant; canonical
//! order leaves a node of mixed length only where a length boundary falls strictly inside it.
//! So the automaton has O(Lmax) states where the tree has one a symbol.
use crate::a::huff::Huff;

const TOP: u32 = 20;

/// A state: `Rest(r)`: the next codeword starts `r` bits after the boundary. `Mid(d, v)`: the
/// codeword in progress started `d` bits before it with bits `v`, its length still open.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum St {
    Rest(u8),
    Mid(u8, u32),
    Trap,
}

/// The code's lengths as intervals of the 20-bit code space: `(end, len)`, ascending
pub struct Code {
    pub iv: Vec<(u32, u8)>,
}

impl Code {
    pub fn of(h: &Huff) -> Code {
        let mut iv = Vec::new();
        let mut a = 0i64;
        for l in h.min_len..=TOP {
            let hi = (h.limit[l as usize] as i64).min((1 << l) - 1);
            if hi >= a {
                iv.push((((hi + 1) as u32) << (TOP - l), l as u8));
            }
            // `limit` is zero past the longest code
            if hi < a && h.limit[l as usize] == 0 && !iv.is_empty() {
                break;
            }
            a = 2 * a.max(hi + 1);
        }
        Code { iv }
    }
    /// the length shared by every codeword under `(d, v)`, if one
    pub fn len_under(&self, d: u32, v: u32) -> Option<u32> {
        let lo = v << (TOP - d);
        let hi = (v + 1) << (TOP - d);
        let mut start = 0;
        for &(end, l) in &self.iv {
            if lo >= start && lo < end {
                return (hi <= end).then_some(l as u32);
            }
            start = end;
        }
        None
    }
    pub fn covers(&self, d: u32, v: u32) -> bool {
        (v << (TOP - d)) < self.iv.last().map_or(0, |x| x.0)
    }
    /// one bit
    pub fn step(&self, s: St, bit: u32) -> St {
        let (d, v) = match s {
            St::Rest(0) => (1, bit),
            St::Rest(r) => return St::Rest(r - 1),
            St::Mid(d, v) => (d as u32 + 1, v << 1 | bit),
            St::Trap => return St::Trap,
        };
        self.node(d, v)
    }
    pub fn node(&self, d: u32, v: u32) -> St {
        if d >= TOP || !self.covers(d, v) {
            return St::Trap;
        }
        match self.len_under(d, v) {
            Some(l) => St::Rest((l - d) as u8),
            None => St::Mid(d as u8, v),
        }
    }
    /// every state with its stationary weight (Kraft: a node at depth `d` has mass `2^-d`)
    pub fn states(&self) -> Vec<(St, f64)> {
        let mut out: std::collections::BTreeMap<St, f64> = Default::default();
        out.insert(St::Rest(0), 1.0);
        let mut todo = vec![(0u32, 0u32)];
        while let Some((d, v)) = todo.pop() {
            for bit in 0..2 {
                let (d, v) = (d + 1, v << 1 | bit);
                let s = self.node(d, v);
                let w = 0.5f64.powi(d as i32);
                match s {
                    St::Rest(r) => {
                        // the node, then the chain below it: r, r-1, .., 1 each of the same mass
                        for k in 1..=r {
                            *out.entry(St::Rest(k)).or_default() += w;
                        }
                    }
                    St::Mid(..) => {
                        *out.entry(s).or_default() += w;
                        todo.push((d, v));
                    }
                    St::Trap => {}
                }
            }
        }
        let mut v: Vec<_> = out.into_iter().collect();
        let t: f64 = v.iter().map(|x| x.1).sum();
        for x in v.iter_mut() {
            x.1 /= t;
        }
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        v
    }
}
