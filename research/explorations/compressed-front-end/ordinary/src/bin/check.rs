//! usage: check fill FILE BLOCKS EVERY | check fill made CASES SEED: this fill against the shipped one, bit for bit
use cfe_ordinary::rows;
use mibz2::cfe::{Records, Syms};

struct Rnd(u64);
impl Rnd {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 9) % n.max(1)
    }
}

fn one(r: &mut Records, out: &mut Vec<u32>) -> bool {
    let (n, next) = (r.n, r.next());
    // SAFETY: records of the shipped front, or made as it leaves them; the CPU has AVX2
    unsafe { rows::fill(r.records(), n as u32, next, out) };
    r.fill() == &out[..]
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    assert_eq!(a[0], "fill");
    let mut r = Records::default();
    let mut out = Vec::new();
    let (mut same, mut rows, mut other) = (0, 0, 0);
    if a[1] == "made" {
        let mut g = Rnd(0x9E37_79B9_7F4A_7C15 ^ a[3].parse::<u64>().unwrap());
        for _ in 0..a[2].parse::<usize>().unwrap() {
            let bytes = [1, 2, 3, 17, 128, 256][g.below(6) as usize];
            let style = g.below(6);
            let want = [40, 700, 2048, 5000, 30_000][g.below(5) as usize] + g.below(70) as usize;
            let (mut v, mut n) = (Vec::new(), 0);
            while n < want {
                let w = match style {
                    0 => 1,
                    1 => 127,
                    2 => 1 + g.below(127),
                    3 => 1 + g.below(4),
                    4 => 1 + g.below(12),
                    _ => if g.below(20) == 0 { 1 + g.below(127) } else { 1 + g.below(3) },
                };
                v.push((255 - g.below(bytes) as u16) << 8 | w as u16);
                n += w as usize;
            }
            r.made(&v);
            if one(&mut r, &mut out) { same += 1 } else { other += 1 }
            rows += r.n;
        }
    } else {
        let d = std::fs::read(&a[1]).unwrap();
        let list = std::fs::read_to_string(&a[2]).unwrap();
        for l in list.lines().step_by(a[3].parse().unwrap()) {
            let f: Vec<u64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let s = Syms::read(&d, f[2], f[1] as u32).unwrap();
            r.front(&s).unwrap();
            if one(&mut r, &mut out) { same += 1 } else { other += 1; println!("block {} differs", f[0]) }
            rows += r.n;
        }
    }
    println!("{:?} same {same} rows {rows} other {other}", &a[1..]);
    assert_eq!(other, 0);
}
