#![forbid(unsafe_code)]
mod fringebuild;
use fringebuild::{playback::Playback, Book};
use mibz2::bwt::{InverseBwt, Plain};
#[derive(Default)]
struct Test {
    b: Book<16>,
    reader: Playback,
    control: Plain,
    out: Vec<u8>,
    seen: [usize; 4],
}
impl Test {
    fn one<const S: usize>(&mut self, l: &[u8], p: u32) {
        let mut r = vec![];
        let mut counts = [0; 256];
        for (i, &c) in l.iter().enumerate() {
            counts[c as usize] += 1;
            if i > 0 && l[i - 1] == c && *r.last().unwrap() & 255 < 127 {
                *r.last_mut().unwrap() += 1;
            } else {
                r.push((c as u16) << 8 | 1)
            }
        }
        let n = l.len() as u32;
        let mut raw = vec![];
        self.control.invert(l, &counts, p, &mut raw);
        let mut order: Vec<_> = (0..l.len()).collect();
        order.sort_by_key(|&i| l[i]);
        let mut first = p as usize;
        let mut period = n;
        for (i, &c) in raw.iter().enumerate() {
            first = order[first];
            assert_eq!(l[first], c);
            if first == p as usize {
                period = period.min(i as u32 + 1)
            }
        }
        let b = &mut self.b;
        assert!(!b.starts(&r, n, n));
        if !b.starts(&r, n, p) {
            self.seen[0] += 1;
            return;
        }
        let old = b.program().to_vec();
        let ok = self.reader.walk::<S>(b);
        assert_eq!(old, b.program());
        let legal = b.counts()[0] >= S && b.counts()[9] <= 8192;
        assert_eq!(
            ok,
            period == n && legal,
            "n {n} p {p} period {period} m {}",
            b.counts()[0]
        );
        if !ok {
            self.seen[if legal { 1 } else { 2 }] += 1;
            return;
        }
        assert!(self.reader.emit::<S>(b, &mut self.out));
        assert_eq!(self.out, raw, "n {n} p {p}");
        assert_eq!(b.test_starts().0, raw);
        self.seen[3] += 1
    }
}
fn main() {
    let mut t = Test::default();
    for (q, lim) in [(2usize, 9), (3, 7)] {
        for n in 1..=lim {
            for mut z in 0..q.pow(n) {
                let l: Vec<_> = (0..n)
                    .map(|_| {
                        let c = (z % q) as u8;
                        z /= q;
                        c
                    })
                    .collect();
                for p in 0..n {
                    t.one::<4>(&l, p)
                }
            }
        }
    }
    println!(
        "exhaustive 4 cuts, builder decline / short cycle / limit / exact {:?}",
        t.seen
    );
    t.seen = [0; 4];
    let mut seed = 789507651u64;
    let mut rand = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize
    };
    for i in 0..2000 {
        let mut l = vec![];
        for _ in 0..1 + rand() % 150 {
            let c = match i % 3 {
                0 => rand() % 2,
                1 => rand() % 256,
                _ => rand() % 8,
            };
            let w = [1, 2, 4, 7, 10, 12, 14, 15, 16, 17, 32, 63, 127, 128, 255][rand() % 15];
            l.extend(std::iter::repeat_n(c as u8, w));
        }
        for p in [0, l.len() as u32 - 1, (rand() % l.len()) as u32] {
            t.one::<32>(&l, p)
        }
    }
    // Rotation by a coprime displacement gives a single cycle. Raw BWT
    // 1^a 0^b has no short arcs for a,b>=16. Use singleton high bytes to
    // expose 32 or more cuts and more than 2^16 leading zeros.
    for dy in [0, 1, 15, 16, 31, 127, 128, 255, 511, 131073, 899968] {
        let mut l = vec![255];
        l.extend(std::iter::repeat_n(0, dy));
        l.extend(1..32);
        for p in [0, 1, dy / 2, dy + 1, dy + 31] {
            t.one::<32>(&l, p as u32)
        }
    }
    for n in [258304, 258305, 900000] {
        let l: Vec<_> = (0..n).map(|i| (i % 251) as u8).collect();
        t.one::<32>(&l, 0)
    }
    println!(
        "full 32 cuts, builder decline / short cycle / limit / exact {:?}",
        t.seen
    );
    assert!(t.seen.iter().all(|&n| n > 0));
}
