//! Project capacities, not timing. One line per successful Program.
#![forbid(unsafe_code)]
use std::io::{self, BufRead};

#[derive(Default)]
struct Slots {
    words: Vec<[u8; 16]>,
    widths: Vec<u8>,
    packed: Vec<u8>,
    heads: Vec<([u8; 128], u16)>,
}

impl Slots {
    fn reset(&mut self, direct: bool) {
        if direct {
            self.words.resize(8704, [0; 16]);
            self.widths.clear();
            self.widths.resize(8704, 0);
            self.packed.resize(34832, 0);
        } else {
            self.words.clear();
            self.widths.clear();
            if self.words.capacity() < 2048 {
                self.words.reserve_exact(2048);
                self.widths.reserve_exact(2048);
            }
            self.words.resize(256, [0; 16]);
            self.widths.resize(256, 1);
        }
    }

    fn store(&mut self, n: usize, suffix: usize) -> (usize, usize) {
        while self.words.len() < n {
            self.words.push([0; 16]);
            self.widths.push(0);
        }
        assert_eq!((self.words.len(), self.widths.len()), (n, n));
        self.heads.clear();
        self.heads.try_reserve_exact(suffix).unwrap();
        self.heads.resize(suffix, ([0; 128], 0));
        assert_eq!(self.heads.len(), suffix);
        let slots = self.words.capacity();
        (
            slots,
            slots * 16
                + self.widths.capacity()
                + self.packed.capacity()
                + 130 * self.heads.capacity(),
        )
    }
}

fn main() {
    assert_eq!(std::mem::size_of::<([u8; 128], u16)>(), 130);
    let mut old = Slots::default();
    let mut new = Slots::default();
    for row in io::stdin().lock().lines() {
        let data: Vec<usize> = row
            .unwrap()
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let [id, n, m, suffix]: [usize; 4] = data.try_into().unwrap();
        assert!((256..=65535).contains(&n));
        assert!((8704..=65535).contains(&m));
        if suffix != 0 {
            assert_eq!(8704 + suffix, m);
        }
        print!("{id}");
        for (a, b) in [
            (&mut Slots::default(), &mut Slots::default()),
            (&mut old, &mut new),
        ] {
            a.reset(false);
            b.reset(true);
            let (x, l) = a.store(n, 0);
            let (y, h) = b.store(m, suffix);
            print!(" {x} {l} {y} {h}");
        }
        println!();
    }
}
