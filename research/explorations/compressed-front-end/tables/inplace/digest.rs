//! usage: digest FILE.bz2 LEVEL DAMAGED BIT... : what the Huffman stage makes of each block and of DAMAGED copies of it
//! with a few bits of its header changed (code lengths mostly), a line a block: the same from two decoders, the same stage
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
        let from = (bit / 8) as usize;
        let mut c = d[from..d.len().min(from + 1_000_000)].to_vec();
        let room = (8 * c.len() as u64 - 80).min(8 * 900);
        for _ in 0..damaged {
            let n = 1 + below(3);
            // the header ends within 1,000 bytes: 50 selectors to the byte's 400 symbols, then the lengths
            let at: Vec<u64> = (0..n).map(|_| 80 + below(room)).collect();
            at.iter().for_each(|&b| c[(b / 8) as usize] ^= 1 << (b % 8));
            h = fold(h, of(&mut s, &c, bit % 8, level, &mut hurt));
            at.iter().for_each(|&b| c[(b / 8) as usize] ^= 1 << (b % 8));
        }
        println!("{x} {h:016x}");
        all = fold(all, h);
    }
    println!("all {all:016x}; sound blocks {} ({} refused, {} ends); damaged {}: read {}, refused {}, ends {}", sound[0], sound[1], sound[2], hurt.iter().sum::<u64>(), hurt[0], hurt[1], hurt[2]);
}
