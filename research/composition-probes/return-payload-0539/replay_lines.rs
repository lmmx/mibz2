//! Independent virtual-line replay. Rust only, no linking to decoder or Callgrind.
#![forbid(unsafe_code)]
use std::{
    collections::HashSet,
    io::{self, Read},
};
const WAYS: usize = 20;
const SETS: usize = 16384;
const EMPTY: u64 = u64::MAX;
#[derive(Copy, Clone)]
struct Layout {
    input: (u64, u64),
    output: (u64, u64),
}
impl Layout {
    fn owner(self, line: u64) -> usize {
        if line >= self.input.0 && line <= self.input.1 {
            1
        } else if line >= self.output.0 && line <= self.output.1 {
            2
        } else {
            0
        }
    }
    fn range(s: &str, n: &str) -> (u64, u64) {
        let ptr = u64::from_str_radix(s.strip_prefix("0x").unwrap(), 16).unwrap();
        let size: u64 = n.parse().unwrap();
        assert!(size > 0);
        (ptr / 64, (ptr.checked_add(size - 1).unwrap()) / 64)
    }
}
struct Cache {
    // Tagged line << 1 | dirty. First unfilled ways are EMPTY.
    v: Vec<[u64; WAYS]>,
    rng: u64,
    random: bool,
    clear: bool,
    counts: [[u64; 9]; 3],
    layout: Layout,
}
impl Cache {
    fn new(layout: Layout, clear: bool, random: bool) -> Self {
        Self {
            v: vec![[EMPTY; WAYS]; SETS],
            rng: 0xb8371ba053c035d1,
            random,
            clear,
            counts: [[0; 9]; 3],
            layout,
        }
    }
    fn victim(&mut self) -> usize {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x as u128 * WAYS as u128) >> 64) as usize
    }
    #[inline]
    fn access(&mut self, l: u64, w: u64, zeroing: bool) {
        let set = l as usize % SETS;
        let a = &mut self.v[set];
        // Hot hits do not change any recorded event.
        if a[0] >> 1 == l {
            a[0] |= w;
            return;
        }
        let mut i = 0;
        while i < WAYS && a[i] != EMPTY && a[i] >> 1 != l {
            i += 1
        }
        if i < WAYS && a[i] != EMPTY {
            let tag = a[i] | w;
            if self.random {
                a[i] = tag
            } else {
                a.copy_within(0..i, 1);
                a[0] = tag;
            }
            return;
        }
        self.counts[self.layout.owner(l)][if zeroing { 2 } else { w as usize }] += 1;
        let mut where_go = i;
        if i == WAYS {
            where_go = if self.random { self.victim() } else { WAYS - 1 };
            let old = self.v[set][where_go];
            if old & 1 != 0 {
                self.counts[self.layout.owner(old >> 1)][3] += 1;
            }
        }
        let a = &mut self.v[set];
        let tag = l * 2 + w;
        if self.random {
            a[where_go] = tag;
        } else {
            a.copy_within(0..where_go, 1);
            a[0] = tag;
        }
    }
    #[inline]
    fn feed(&mut self, l: u64, w: u64, fresh: bool) {
        if fresh {
            let k = self.layout.owner(l);
            self.counts[k][4 + w as usize] += 1;
            let p = l / 64;
            if w == 1
                && self.clear
                && !(self.layout.input.0 / 64..=self.layout.input.1 / 64).contains(&p)
            {
                for z in p * 64..(p + 1) * 64 {
                    self.access(z, 1, true);
                }
            }
        }
        self.access(l, w, false);
    }
    fn report(&mut self, tag: &str) {
        for &x in self.v.iter().flatten() {
            if x != EMPTY {
                let k = self.layout.owner(x >> 1);
                self.counts[k][6] += 1;
                self.counts[k][7] += x & 1;
            }
        }
        for (i, name) in ["other", "input", "output"].into_iter().enumerate() {
            let c = &mut self.counts[i];
            c[8] = c[3] + c[7];
            print!("{tag},{name}");
            for n in c {
                print!(",{n}");
            }
            println!();
        }
    }
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let cfg = std::fs::read_to_string(&args[1])?;
    let row = |key: &str| {
        let mut p = cfg.lines().filter(|s| s.starts_with(key));
        let r = p.next().unwrap();
        assert_eq!(p.next(), None);
        r.split_whitespace().collect::<Vec<_>>()
    };
    let a = row("begin ");
    let b = row("range ");
    let layout = Layout {
        input: Layout::range(a[3], a[4]),
        output: Layout::range(b[1], b[2]),
    };
    assert!(layout.input.1 < layout.output.0 || layout.output.1 < layout.input.0);
    let expected: u64 = row("final ")[7].trim_end_matches(']').parse().unwrap();
    let mut maps = [
        Cache::new(layout, false, false),
        Cache::new(layout, true, false),
        Cache::new(layout, true, true),
    ];
    let mut pages = HashSet::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = expected;
    let mut f = io::stdin().lock();
    let mut prev = EMPTY;
    while left != 0 {
        let n = left.min(buf.len() as u64 / 8);
        let b = &mut buf[..n as usize * 8];
        f.read_exact(b)?;
        for bytes in b.chunks_exact(8) {
            let c = u64::from_le_bytes(bytes.try_into().unwrap());
            assert!(c < 1 << 58 && (c / 2 != prev / 2 || c > prev));
            prev = c;
            let l = c / 2;
            let fresh = pages.insert(l / 64);
            for m in &mut maps {
                m.feed(l, c & 1, fresh);
            }
        }
        left -= n;
    }
    assert_eq!(f.read(&mut buf[..1])?, 0);
    println!("policy,owner,read_miss,write_miss,clear_alloc,dirty_evict,page_first_read,page_first_write,live,dirty_live,dirty_total");
    for (m, tag) in maps.iter_mut().zip(["lru", "lru4", "rnd4"]) {
        m.report(tag);
    }
    Ok(())
}
