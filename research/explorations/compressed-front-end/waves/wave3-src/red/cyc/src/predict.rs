//! A history-based branch predictor of about Skylake's reach: tagged tables indexed by the path of
//! taken branches at growing lengths over a table of two-bit counters.
const LENS: [usize; 8] = [6, 12, 20, 34, 58, 100, 170, 280];
const BITS: usize = 14;

fn env(k: &str, d: usize) -> usize {
    std::env::var(k).map_or(d, |v| v.parse().unwrap())
}

#[derive(Clone, Copy, Default)]
struct Entry {
    tag: u16,
    ctr: i8,
    useful: u8,
}

pub struct Predictor {
    base: Vec<i8>,
    tagged: Vec<Vec<Entry>>,
    /// indirect targets by path, and by address
    target: Vec<Vec<(u16, u64)>>,
    last: std::collections::HashMap<u64, u64>,
    /// two bits a taken branch, newest lowest
    path: [u64; 6],
    tick: u32,
    bits: usize,
    lens: usize,
    put: usize,
    trust: bool,
}

impl Default for Predictor {
    fn default() -> Self {
        Predictor {
            base: vec![0; 1 << 14],
            tagged: vec![vec![Entry::default(); 1 << BITS]; LENS.len()],
            target: vec![vec![(0, 0); 1 << 10]; 3],
            last: Default::default(),
            path: [0; 6],
            tick: 0,
            bits: env("PBITS", 11),
            lens: env("PLENS", 8),
            put: env("PPUT", 1),
            trust: env("PTRUST", 0) == 1,
        }
    }
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 31;
    x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ x >> 29
}

impl Predictor {
    fn fold(&self, n: usize) -> u64 {
        let (w, b) = (n / 64, n % 64);
        let mut h = 0;
        for k in 0..w {
            h = mix(h ^ self.path[k]).wrapping_add(k as u64);
        }
        if b > 0 {
            h = mix(h ^ self.path[w] & ((1 << b) - 1));
        }
        h
    }

    fn slots(&self, pc: u64) -> [(usize, u16); 8] {
        std::array::from_fn(|k| {
            let h = mix(self.fold(LENS[k]) ^ pc.wrapping_mul(0x1_0001) ^ (k as u64) << 57);
            ((h & ((1 << self.bits) - 1)) as usize, (h >> 40 & 0xfff) as u16 | 1 << 12)
        })
    }

    fn taken_path(&mut self, pc: u64, to: u64) {
        for k in (1..6).rev() {
            self.path[k] = self.path[k] << 2 | self.path[k - 1] >> 62;
        }
        self.path[0] = self.path[0] << 2 ^ (mix(pc ^ to << 1) & 0xffff);
    }

    /// Whether a conditional branch was predicted right; learns
    pub fn branch(&mut self, pc: u64, to: u64, taken: bool) -> bool {
        let at = self.slots(pc);
        let b = (pc ^ pc >> 14) as usize & ((1 << 14) - 1);
        let (mut guess, mut alt, mut from) = (self.base[b] >= 0, self.base[b] >= 0, None);
        for k in 0..self.lens {
            let e = self.tagged[k][at[k].0];
            if e.tag == at[k].1 {
                alt = guess;
                guess = e.ctr >= 0;
                from = Some(k);
            }
        }
        // a new weak entry is trusted less than what stands behind it
        let mut used = guess;
        if let Some(k) = from {
            let e = self.tagged[k][at[k].0];
            if !self.trust && e.useful == 0 && (e.ctr == 0 || e.ctr == -1) {
                used = alt;
            }
        }
        let ok = used == taken;
        let bump = |c: &mut i8, lo: i8, hi: i8| *c = if taken { (*c + 1).min(hi) } else { (*c - 1).max(lo) };
        match from {
            Some(k) => {
                let e = &mut self.tagged[k][at[k].0];
                bump(&mut e.ctr, -4, 3);
                if guess != alt {
                    e.useful = if guess == taken { (e.useful + 1).min(3) } else { e.useful.saturating_sub(1) };
                }
                if e.useful == 0 {
                    bump(&mut self.base[b], -2, 1);
                }
            }
            None => bump(&mut self.base[b], -2, 1),
        }
        if guess != taken {
            let start = from.map_or(0, |k| k + 1);
            let mut placed = 0;
            for k in start..self.lens {
                let e = &mut self.tagged[k][at[k].0];
                if e.useful == 0 {
                    *e = Entry { tag: at[k].1, ctr: if taken { 0 } else { -1 }, useful: 0 };
                    placed += 1;
                    if placed == self.put {
                        break;
                    }
                } else {
                    self.tick += 1;
                    if self.tick & 15 == 0 {
                        e.useful -= 1;
                    }
                }
            }
        }
        if taken {
            self.taken_path(pc, to);
        }
        ok
    }

    pub fn direct(&mut self, pc: u64, to: u64) {
        self.taken_path(pc, to);
    }

    /// Whether an indirect jump's target was predicted
    pub fn indirect(&mut self, pc: u64, to: u64) -> bool {
        let mut guess = self.last.get(&pc).copied().unwrap_or(0);
        for (k, n) in [16, 48, 128].into_iter().enumerate() {
            let h = mix(self.fold(n) ^ pc);
            let e = &mut self.target[k][(h & 1023) as usize];
            let tag = (h >> 40) as u16 | 1;
            if e.0 == tag {
                guess = e.1;
            }
            *e = (tag, to);
        }
        self.last.insert(pc, to);
        self.taken_path(pc, to);
        guess == to
    }
}
