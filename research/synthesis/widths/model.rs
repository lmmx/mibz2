// Independent of the packed list and the tour. Exercise transfers,
// explicit copies, empty values, large lengths and capacity.
const LONG: u8 = 255;
fn long_slot(l: u32, r: u32) -> [u8; 16] {
    let mut w = [0; 16];
    w[..4].copy_from_slice(&l.to_le_bytes());
    w[4..8].copy_from_slice(&r.to_le_bytes());
    w
}
mod simulate {
    use super::LONG;
    include!("arena.rs");
    impl Flat<'_> {
        fn audit_all(&self, g: &[(u32, Vec<u8>)]) {
            let mut occupied = vec![];
            for (x, s) in g {
                let (p, n) = self.get(*x);
                assert_eq!(s.as_slice(), &self.v[p..p + n]);
                if cfg!(unique) && n >= 2 {
                    occupied.push((p / ALIGN, (p + n - 1) / ALIGN));
                }
            }
            occupied.sort_unstable();
            for x in occupied.windows(2) {
                assert!(x[0].1 < x[1].0);
            }
        }
    }
    pub fn trials() {
        let mut state = 19800822u32;
        let mut draw = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize
        };
        let mut v = vec![];
        let mut hits = [0; 4];
        let mut refused = 0usize;
        for t in 0..8000 {
            let mut f = Flat::create(&mut v);
            let count = 2 + draw() % 32;
            let mut g: Vec<_> = (0..count)
                .map(|_| {
                    let c = draw() as u8;
                    if draw() % 5 == 0 {
                        (0, vec![])
                    } else {
                        (atom(c), vec![c])
                    }
                })
                .collect();
            for _ in 0..80 {
                if g.len() < 2 {
                    break;
                }
                let i = draw() % g.len();
                let (x, a) = g.swap_remove(i);
                let j = draw() % g.len();
                let (y, b) = g.swap_remove(j);
                let kind = if t % 10 == 0 {
                    draw() % 2 + 1
                } else {
                    draw() % 4
                };
                hits[kind] += 1;
                let u = kind & 1 != 0;
                let z = kind & 2 != 0;
                let w = f.put(x, y, u, z);
                if f.failed {
                    refused += 1;
                    break;
                }
                let mut out = a.clone();
                out.extend_from_slice(&b);
                if !u {
                    g.push((x, a));
                }
                if !z {
                    g.push((y, b));
                }
                g.push((w, out));
                f.audit_all(&g);
            }
            let mut lens = vec![1; 256];
            let mut slots = vec![[0; 16]; 256];
            for (x, s) in g {
                let d = draw() as u8;
                let index = f.seal(x, d, &mut slots, &mut lens) as usize;
                if s.is_empty() {
                    assert_eq!(index, d as usize);
                    continue;
                }
                let slot = slots[index];
                if lens[index] == 255 {
                    let p = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
                    let q = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
                    assert_eq!(&f.v[p..q], s.as_slice());
                    assert_eq!(slot[8], d);
                } else {
                    assert_eq!(&slot[..s.len()], s.as_slice());
                    assert_eq!(slot[s.len()], d);
                }
            }
        }
        let mut f = Flat::create(&mut v);
        let mut z = atom(123);
        for j in 1..=18 {
            z = f.put(z, z, false, false);
            if j < 18 {
                let (p, n) = f.get(z);
                assert_eq!(n, 1 << j);
                assert!(f.v[p..p + n].iter().all(|&x| x == 123));
            }
        }
        assert!(f.failed);
        println!(
            "unique={} trials=8000 combinations={hits:?} refusals={refused} large and cap passed",
            cfg!(unique)
        );
    }
}
fn main() {
    simulate::trials()
}
