//! usage: digest FILE.bz2 LEVEL DAMAGED BIT... : what the Huffman stage makes of each block and of DAMAGED copies of it with
//! one to three bits changed, in three of four copies in the code lengths and else anywhere up to their end. A line a block:
//! the same from two decoders, the same stage
use mibz2::cfe::Stage;

fn fold(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
}

fn of(s: &mut Stage, d: &[u8], bit: u64, level: u32, kinds: &mut [u64; 3]) -> u64 {
    let (r, at) = s.read(d, bit, level);
    let h = fold(1, at);
    match r {
        Some(Ok(b)) => {
            kinds[0] += 1;
            let mut h = b.bytes().chunks(8).fold(h, |h, c| fold(h, c.iter().fold(0, |x, &b| x << 8 | u64::from(b))));
            h = b.pos256().iter().fold(h, |h, &p| fold(h, u64::from(p)));
            h = fold(h, b.bytes().len() as u64);
            h = fold(h, u64::from(b.eob()) << 32 | u64::from(b.orig_ptr()));
            s.give(b);
            h
        }
        Some(Err(e)) => {
            kinds[1] += 1;
            e.bytes().fold(h, |h, b| fold(h, u64::from(b)))
        }
        None => {
            kinds[2] += 1;
            fold(h, 7)
        }
    }
}

struct Bits<'a>(&'a [u8], u64);
impl Bits<'_> {
    fn take(&mut self, n: u32) -> u32 {
        let one = |at: u64| u32::from(self.0[(at / 8) as usize] >> (7 - at % 8) & 1);
        let x = (0..n).fold(0, |x, i| x << 1 | one(self.1 + u64::from(i)));
        self.1 += u64::from(n);
        x
    }
}

/// Where a sound block's code lengths begin and end
fn lengths(d: &[u8], bit: u64) -> (u64, u64) {
    let mut b = Bits(d, bit + 48 + 32 + 1 + 24);
    let used: u32 = (0..b.take(16).count_ones()).map(|_| b.take(16).count_ones()).sum();
    let tables = b.take(3);
    for _ in 0..b.take(15) {
        while b.take(1) == 1 {}
    }
    let from = b.1;
    for _ in 0..tables {
        b.take(5);
        for _ in 0..used + 2 {
            while b.take(1) == 1 {
                b.take(1);
            }
        }
    }
    (from, b.1)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let (level, damaged): (u32, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let mut s = Stage::default();
    let (mut sound, mut hurt) = ([0; 3], [0; 3]);
    let mut all = 0;
    let mut g = 0x2545_f491_4f6c_dd1du64;
    let mut below = |n: u64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        (g >> 11) % n
    };
    for x in &a[3..] {
        let bit: u64 = x.parse().unwrap();
        let mut h = of(&mut s, &d, bit, level, &mut sound);
        // the block's own bytes, with room for what a damaged header may read
        let byte = (bit / 8) as usize;
        let mut c = d[byte..d.len().min(byte + 1_000_000)].to_vec();
        let (from, to) = lengths(&d, bit);
        let (from, to) = (from - 8 * byte as u64, to - 8 * byte as u64);
        for i in 0..damaged {
            let first = if i % 4 < 3 { from } else { bit % 8 + 48 };
            let at: Vec<u64> = (0..1 + below(3)).map(|_| first + below(to - first)).collect();
            at.iter().for_each(|&b| c[(b / 8) as usize] ^= 1 << (b % 8));
            h = fold(h, of(&mut s, &c, bit % 8, level, &mut hurt));
            at.iter().for_each(|&b| c[(b / 8) as usize] ^= 1 << (b % 8));
        }
        println!("{x} {h:016x}");
        all = fold(all, h);
    }
    println!("all {all:016x}; sound blocks {} ({} refused, {} ends); damaged {}: read {}, refused {}, ends {}", sound[0], sound[1], sound[2], hurt.iter().sum::<u64>(), hurt[0], hurt[1], hurt[2]);
}
