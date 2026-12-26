//! usage: check KERNEL FILE.bz2 FILE.blocks [EVERY] [FUZZ]
//! A candidate front against the shipped one: every block's result, then FUZZ damaged copies of each
//! block's symbols, where both must refuse or both must agree. A front that declines what the shipped one
//! takes is counted, since the fall-back would be paid; it is reported apart if every symbol is of the alphabet, which the
//! Huffman stage sees to.
use cfe_kern::{bits, differ, Front};
use mibz2::cfe::Syms;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[1]).unwrap();
    let every: usize = a.get(3).map_or(1, |x| x.parse().unwrap());
    let fuzz: usize = a.get(4).map_or(0, |x| x.parse().unwrap());
    let mut k: Box<dyn Front> = cfe_kern::by_name(&a[0]);
    let mut s: Box<dyn Front> = cfe_kern::reference(&a[0]);
    let (mut same, mut declined, mut inside, mut refused, mut inadmissible, mut wild) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    for (i, (level, bit, _)) in bits(&a[2]).into_iter().enumerate().step_by(every) {
        let Some(b) = Syms::read(&d, bit, level) else { continue };
        for f in 0..=fuzz {
            let c = if f == 0 {
                None
            } else {
                let mut v = b.bytes().to_vec();
                let n = v.len();
                let (mut op, mut ml) = (b.orig_ptr(), b.max_len());
                match f % 6 {
                    0 => (0..1 + rnd(8)).for_each(|_| { let p = rnd(n); v[p] = rnd(256) as u8 }),
                    1 => { let (p, l) = (rnd(n), 1 + rnd(40)); (p..(p + l).min(n)).for_each(|q| v[q] = rnd(2) as u8) }
                    2 => v.truncate(rnd(n)),
                    3 => op = rnd(1_000_000) as u32,
                    4 => ml = 1 + rnd(900_000),
                    _ => { let (p, l) = (rnd(n), 1 + rnd(200)); let m = 1 + rnd(b.alphabet()); (p..(p + l).min(n)).for_each(|q| v[q] = rnd(m) as u8) }
                }
                Some(Syms::new(v, *b.seq(), b.eob(), op, ml))
            };
            let b = c.as_ref().unwrap_or(&b);
            if !b.admits() {
                inadmissible += 1;
                continue;
            }
            let (want, got) = (s.front(b), k.front(b));
            match (want, got) {
                (true, true) => {
                    if let Some(e) = differ(&s.canon(), &k.canon()) {
                        panic!("block {i} damage {f}: {e}");
                    }
                    same += 1;
                }
                (true, false) if f == 0 => panic!("block {i}: declined a sound block"),
                (true, false) => {
                    declined += 1;
                    inside += u64::from(b.bytes().iter().all(|&s| usize::from(s) < b.alphabet()));
                }
                (false, false) => refused += 1,
                (false, true) => wild += 1,
            }
        }
    }
    println!("{}: {same} the same, {refused} refused by both, {declined} declined alone ({inside} with every symbol of the alphabet), {wild} TAKEN ALONE, {inadmissible} not admitted", a[0]);
    if wild > 0 {
        std::process::exit(1);
    }
}
