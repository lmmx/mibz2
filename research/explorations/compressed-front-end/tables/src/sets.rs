//! Random length sets for the checks.

pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

/// Patterns of 20 bits that the codes want: 2^20 of a complete set, more of an over-subscribed one
pub fn kraft(l: &[u8]) -> u64 {
    l.iter().map(|&x| 1u64 << (20 - x)).sum()
}

/// The second-level cells that a set wants, from their definition: under each root entry `2^d`, for its longest code of `10 + d` bits
pub fn cells(l: &[u8]) -> usize {
    let mut l = l.to_vec();
    l.sort();
    let (mut d, mut at) = ([0u8; 1024], 0usize);
    for x in l {
        if x > 10 && at < 1 << 20 {
            d[at >> 10] = x - 10;
        }
        at += 1 << (20 - x);
    }
    d.iter().filter(|&&d| d > 0).map(|&d| 1usize << d).sum()
}

/// Random lengths of a kind: 0 any, 1 a narrow band, 2 complete by splitting leaves, 3 complete with a deep side,
/// 4 incomplete (2 with symbols lost), 5 slightly over-subscribed (2 with one length cut), 6 all long, 7 optimal for random weights
pub fn random(r: &mut Rng, kind: u64) -> Vec<u8> {
    let n = match r.below(4) {
        0 => 3 + r.below(256) as usize,
        1 => 3 + r.below(12) as usize,
        2 => 60 + r.below(60) as usize,
        _ => 256 + r.below(3) as usize,
    };
    let mut l: Vec<u8> = match kind {
        0 => (0..n).map(|_| 1 + r.below(20) as u8).collect(),
        1 => {
            let (lo, w) = (1 + r.below(20), 1 + r.below(5));
            (0..n).map(|_| (lo + r.below(w)).min(20) as u8).collect()
        }
        6 => {
            let lo = 9 + r.below(4);
            (0..n).map(|_| (lo + r.below(21 - lo)) as u8).collect()
        }
        7 => {
            // weights with a tail, lengths near their logarithms, then lengthened to fit
            let mut w = Vec::new();
            for _ in 0..n {
                let k = 1 + r.below(16);
                w.push(1.0 / (1.0 + r.below(1 << k) as f64));
            }
            let s: f64 = w.iter().sum();
            let mut l: Vec<u8> = w.iter().map(|x| (s / x).log2().ceil().clamp(1.0, 20.0) as u8).collect();
            while l.iter().map(|&x| 1u64 << (20 - x)).sum::<u64>() > 1 << 20 {
                let k = r.below(n as u64) as usize;
                l[k] = (l[k] + 1).min(20);
            }
            l
        }
        _ => {
            // start from one leaf and split: always complete
            let mut l = vec![0u8];
            let most = 9 + r.below(12) as u8;
            while l.len() < n {
                let k = if kind == 3 && r.below(4) != 0 { l.len() - 1 } else { r.below(l.len() as u64) as usize };
                let k = if l[k] >= most.max(9) { l.iter().position(|&x| x < most).unwrap_or(0) } else { k };
                let x = l[k] + 1;
                if x > 20 {
                    break;
                }
                l[k] = x;
                l.push(x);
            }
            l
        }
    };
    match kind {
        4 => {
            for _ in 0..1 + r.below(4) {
                if l.len() > 3 {
                    let k = r.below(l.len() as u64) as usize;
                    l.remove(k);
                }
            }
        }
        5 => {
            let k = r.below(l.len() as u64) as usize;
            l[k] = (l[k] - 1).max(1);
        }
        _ => {}
    }
    // any order of the symbols: a length anywhere, the end's among them
    for i in (1..l.len()).rev() {
        l.swap(i, r.below(i as u64 + 1) as usize);
    }
    if l.len() < 3 {
        l.resize(3, 1 + r.below(20) as u8);
    }
    l
}
