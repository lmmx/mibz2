#![forbid(unsafe_code)]
const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
fn long_word<'a>(slot: &[u8; INLINE], s: &'a [u8]) -> &'a [u8] {
    let a = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let b = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &s[a..b]
}
#[cfg_attr(lean, path = "lean.rs")]
mod sentinel;
use sentinel::Arena;
fn rng(s: &mut u64) -> usize {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s as usize
}
#[test]
fn segments() {
    sentinel::configure(true);
    let mut work = Arena::default();
    let mut out = vec![];
    let mut seed = 9123987623567;
    let mut cases = 0;
    for m in [
        95usize, 96, 97, 127, 128, 191, 257, 511, 1023, 1024, 4001, 8000, 14007, 35001, 65005,
        74037, 98001, 114693, 209923, 256000,
    ] {
        let bits = (usize::BITS - (m - 1).leading_zeros()).max(1);
        for trial in 0..16 {
            let mut order: Vec<_> = (0..m).collect();
            if trial > 0 {
                for j in (1..m).rev() {
                    let i = rng(&mut seed) % (j + 1);
                    order.swap(i, j);
                }
            }
            let mut links = vec![0; m];
            let mut expected = vec![];
            let long: Vec<u8> = (0..53).map(|i| (i + 5) as u8).collect();
            let lens = [1, 2, 3, 11, 16, 1, 1, LONG];
            let mut slots = [[0u8; 16]; 8];
            for (i, w) in slots.iter_mut().enumerate() {
                w.fill(i as u8 + 100);
            }
            slots[7] = [0; 16];
            slots[7][4] = 53;
            for j in 0..m {
                let id = if rng(&mut seed) % 16 < 14 {
                    0
                } else {
                    rng(&mut seed) % 8
                };
                links[order[j]] = (id as u32) << bits | order[(j + 1) % m] as u32;
                if id == 7 {
                    expected.extend_from_slice(&long);
                } else {
                    expected.extend_from_slice(&slots[id][..lens[id] as usize]);
                }
            }
            let original = links.clone();
            let mut run = |links: &mut Vec<u32>, n: usize| {
                work.try_walk(
                    links,
                    true,
                    order[0] as u32,
                    bits,
                    &slots,
                    &lens,
                    &long,
                    n,
                    &mut out,
                )
            };
            if m < 96 {
                assert!(!run(&mut links, expected.len()));
                continue;
            }
            assert!(!run(&mut links, expected.len() + 1));
            assert_eq!(links, original);
            assert!(!run(&mut links, expected.len() - 1));
            assert_eq!(links, original);
            let mut second = original.clone();
            second.swap(order[0], order[m / 2]);
            let before = second.clone();
            assert!(!run(&mut second, expected.len()));
            assert_eq!(second, before);
            assert!(run(&mut links, expected.len()));
            assert_eq!(links, original);
            assert!(out == expected);
            cases += 1;
        }
    }
    eprintln!(
        "verified {cases} marked tours plus refusals, stats {:?}",
        sentinel::stats()
    );
}

// Deliberately drain the last stage to a single lane. Other fixtures stop
// subsets of lanes at each of the eight transitions, including exact quanta.
#[test]
fn drain() {
    sentinel::configure(true);
    let mut work = Arena::default();
    for shape in 0..4 {
        let mut lens = [1; 96];
        for (i, v) in lens.iter_mut().enumerate() {
            *v = match shape {
                0 if i == 95 => 241729,
                1 if i >= 88 => 32 * (96 - i),
                2 => 32,
                3 => [31, 32, 33, 63, 64, 65][i % 6],
                _ => 1,
            };
        }
        let m: usize = lens.iter().sum();
        let bits = usize::BITS - (m - 1).leading_zeros();
        let root = m - 17;
        let anchors: [usize; 96] = std::array::from_fn(|i| (root + i * m / 96) % m);
        let mut blocked = vec![false; m];
        for a in anchors {
            blocked[a] = true;
        }
        let mut free = (0..m).filter(|&x| !blocked[x]);
        let mut order = Vec::with_capacity(m);
        for (a, n) in anchors.into_iter().zip(lens) {
            order.push(a);
            order.extend((&mut free).take(n - 1));
        }
        assert_eq!(order.len(), m);
        let mut edges = vec![0; m];
        let slots: [[u8; 16]; 23] = std::array::from_fn(|i| [i as u8; 16]);
        let mut raw = vec![];
        for (i, &j) in order.iter().enumerate() {
            let id = (j * 3 + i) % 23;
            edges[j] = ((id as u32) << bits) | order[(i + 1) % m] as u32;
            raw.push(id as u8);
        }
        let initial = edges.clone();
        let mut out = vec![];
        assert!(work.try_walk(
            &mut edges,
            true,
            root as u32,
            bits,
            &slots,
            &[1u8; 23],
            &[],
            m,
            &mut out
        ));
        assert_eq!(edges, initial);
        assert!(out == raw);
    }
}
