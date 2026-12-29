//! Arithmetic independent of the constructor. 256 is an opaque command
//! in the training stream and 257 is a break just before a protected row.
#![forbid(unsafe_code)]
#![allow(dead_code)]
pub const N: usize = 256;
pub const CAP: usize = 12_000;
pub const DEPTH: usize = 8;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Class {
    pub level: u8,
    pub publish: bool,
}
impl Class {
    pub fn tag(self) -> char {
        match (self.level, self.publish) {
            (0, false) => '0',
            (k, false) if (1..=DEPTH as u8).contains(&k) => (b'0' + k) as char,
            (k, true) if (1..=DEPTH as u8).contains(&k) => (b'a' + k - 1) as char,
            _ => panic!(),
        }
    }
    pub fn parse(b: u8) -> Self {
        match b {
            b'0'..=b'8' => Self {
                level: b - b'0',
                publish: false,
            },
            b'a'..=b'h' => Self {
                level: b - b'a' + 1,
                publish: true,
            },
            _ => panic!(),
        }
    }
    #[inline]
    pub fn above(self, child: Self) -> bool {
        child.level > 0 && self.level > child.level
    }
}
pub type Types = [Class; N];
pub fn decode(text: &str) -> Types {
    let a = text.split_whitespace().last().unwrap().as_bytes();
    assert_eq!(a.len(), N);
    std::array::from_fn(|i| Class::parse(a[i]))
}
pub fn encode(t: &Types) -> String {
    t.iter().map(|c| c.tag()).collect()
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub n: [usize; DEPTH],
    pub p: [usize; DEPTH],
}
impl Profile {
    pub fn of(t: &Types) -> Self {
        let mut s = Self::default();
        for c in t.iter().filter(|c| c.level > 0) {
            s.n[c.level as usize - 1] += 1;
            s.p[c.level as usize - 1] += usize::from(c.publish);
        }
        s
    }
    /// Number of already published suffixes before each level,
    /// then total visible slots and total dictionary cost.
    pub fn costs(&self) -> ([usize; DEPTH], usize, usize) {
        let mut earlier = [0; DEPTH];
        let (mut live, mut total) = (0, 0);
        for (i, q) in earlier.iter_mut().enumerate() {
            assert!(self.p[i] <= self.n[i]);
            *q = live;
            total += self.n[i] * (live + 1);
            live += self.n[i] + self.p[i] * live;
        }
        (earlier, live, total)
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Bill {
    pub m: usize,
    pub opaque: usize,
    pub q: usize,
    pub cut: usize,
    pub p: [usize; DEPTH],
}
/// Exact evaluation of the alternating path polynomial. p[j-1] counts
/// qualifying subpaths of j arrows. No rank array, construction order
/// or dictionary numbering enters this calculation.
pub fn charge(t: &Types, stream: &[u16]) -> Bill {
    let mut r = Bill::default();
    let mut before = Class::default();
    let mut span = 0;
    for &cmd in stream {
        if cmd >= 256 {
            r.m += usize::from(cmd == 256);
            r.opaque += usize::from(cmd == 256);
            before = Class::default();
            span = 0;
            continue;
        }
        let now = t[cmd as usize];
        r.m += 1;
        r.q += usize::from(now.level > 1);
        span = if before.above(now) {
            if before.publish {
                1
            } else {
                span + 1
            }
        } else {
            0
        };
        // This window has one qualifying suffix of every positive
        // size through span. Accumulate lengths as a survival table.
        r.p[span] += 1;
        before = now;
    }
    for j in (1..DEPTH).rev() {
        r.p[j - 1] += r.p[j];
    }
    r.p.rotate_left(1);
    r.p[DEPTH - 1] = 0;
    for pair in r.p.as_chunks::<2>().0 {
        r.cut += pair[0] - pair[1];
    }
    r
}
/// Evaluate the same functional from *right to left*. A pin resets
/// the state but is not a command.
pub fn direct(t: &Types, s: &[u16]) -> (usize, usize) {
    let (mut d, mut q) = (0, 0);
    let mut next = Class::default();
    let mut blocked = false;
    for &c in s.iter().rev() {
        let a = if c >= 256 {
            Class::default()
        } else {
            t[c as usize]
        };
        let yes = a.above(next) && !blocked;
        d += usize::from(yes);
        q += usize::from(a.level > 1);
        blocked = yes && !a.publish;
        next = a;
    }
    (d, q)
}
