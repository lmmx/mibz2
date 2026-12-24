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

/// `off` of the absorbing state: makes any cell ending in it fail its length check
const OFF_TRAP: u8 = 120;

pub struct Auto {
    /// for each stream byte, the next state (a nibble) of each of 16 states
    pub f: [u64; 256],
    /// the root LUT with every slow entry zero and index 1023 (the padding) a no-op
    pub lut: [u32; 1024],
    /// `lut` relaid for cells: symbols in the low 24 bits, `cnt << 6 | bits` in the top byte
    pub cell: [u32; 1024],
    /// the state after `m <= 8` bits `y` read from a codeword start, at `1 << m | y`
    pub w: [u8; 512],
    /// each state's codeword start against its boundary, plus 8
    pub off: [u8; 16],
    pub ok: bool,
}

impl Default for Auto {
    fn default() -> Self {
        Auto { f: [0; 256], lut: [0; 1024], cell: [0; 1024], w: [0; 512], off: [0; 16], ok: false }
    }
}

impl Auto {
    /// The reference builder (one bit at a time; not the one to price)
    pub fn build(&mut self, h: &Huff) {
        let c = Code::of(h);
        let (end, lmax) = *c.iv.last().unwrap();
        // the all-ones codeword is the longest: 9 or fewer ones of padding hold no codeword
        self.ok = h.multi && !(end == 1 << TOP && lmax < 10);
        if !self.ok {
            return;
        }
        let keep: Vec<St> = c.states().into_iter().map(|x| x.0)
            .filter(|s| match s { St::Rest(r) => *r <= 8, St::Mid(d, _) => *d <= 8, St::Trap => false })
            .take(15).collect();
        let id = |s: St| keep.iter().position(|&k| k == s).unwrap_or(15) as u8;
        self.off = [OFF_TRAP; 16];
        for (i, s) in keep.iter().enumerate() {
            self.off[i] = match s { St::Rest(r) => 8 + r, St::Mid(d, _) => 8 - d, St::Trap => OFF_TRAP };
        }
        for x in 0..256u32 {
            let mut e = 15u64 << 60;
            for (i, &s) in keep.iter().enumerate() {
                let mut s = s;
                for k in (0..8).rev() { s = c.step(s, x >> k & 1); }
                e |= (id(s) as u64) << (4 * i);
            }
            self.f[x as usize] = e;
        }
        for m in 0..=8u32 { for y in 0..1u32 << m {
            let mut s = St::Rest(0);
            for k in (0..m).rev() { s = c.step(s, y >> k & 1); }
            self.w[(1 << m | y) as usize] = id(s);
        }}
        for (d, &e) in self.lut.iter_mut().zip(&h.lut) {
            *d = if e >> 30 != 0 { e } else { 0 };
        }
        self.lut[1023] = 0;
        for (d, &e) in self.cell.iter_mut().zip(&self.lut) {
            *d = (e >> 6 & 0xff_ffff) | (e >> 30) << 30 | (e & 15) << 24;
        }
    }
}
