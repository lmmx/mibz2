#![forbid(unsafe_code)]
#![allow(dead_code)]
mod erase;
mod lap;
use mibz2::{Kernels, Supply, View};
fn measure(t: &View, h: u32, index: usize, k: Kernels, raw: &[u8], crc: u32) -> usize {
    let mut uses = vec![0; t.lens.len()];
    let mut plain = Vec::with_capacity(t.n);
    let mut short = 0;
    t.visit(|i, s| {
        plain.extend_from_slice(s);
        if s.len() == t.word(i).len() {
            uses[i] += 1usize;
        } else {
            short += s.len();
        }
    });
    assert_eq!(plain.len(), t.n);
    let mut present = [false; 256];
    for &x in &plain {
        present[x as usize] = true;
    }
    let mut decoded = vec![];
    mibz2::rle::unrle(&plain, &mut decoded, k).unwrap();
    assert_eq!(crc, mibz2::crc::crc32(&decoded, k));
    assert!(decoded == raw[..decoded.len()]);
    for min in [8usize, 16, 24, 32, 64] {
        let mut pool = 0;
        let mut del = 0;
        let mut cores = 0;
        let mut sites = 0;
        let mut large = usize::from(short > 16);
        let mut mid = usize::from(short > 8);
        let mut hard = 0;
        let mut used = 0;
        let mut lit = 0;
        let mut interior_max = 0;
        let mut short_gap = 0;
        for (i, &w) in uses.iter().enumerate() {
            let x = t.word(i);
            if w > 0 {
                used += 1;
            }
            if x.len() == 1 {
                lit += w;
            }
            let l = if let Some((a, b)) = erase::interior(x, min) {
                pool += b - a;
                del += (b - a) * w;
                sites += w;
                cores += 1;
                interior_max = interior_max.max(b - a);
                if a + x.len() - b <= 5 {
                    short_gap += w;
                }
                x.len() - (b - a)
            } else {
                if x.len() >= min + 3 {
                    hard += w;
                }
                x.len()
            };
            if l > 16 {
                large += w;
            }
            if l > 8 {
                mid += w;
            }
        }
        let n = t.n;
        let m = t.edges.len();
        let d = t.lens.len();
        let marks = present.iter().filter(|&&b| !b).count();
        let steps = uses.iter().sum::<usize>();
        let outside = n - del;
        let index_bytes = if cores <= 4096 { 4 * sites } else { 8 * sites };
        let payload = outside + pool + 4 * cores + index_bytes;
        let inband = outside + pool + 4 * cores + sites * 3;
        let form = if t.before.is_some() {
            1
        } else if !t.extra.is_empty() {
            2
        } else {
            0
        };
        println!("{index}\t{h}\t{min}\t{n}\t{m}\t{d}\t{used}\t{steps}\t{lit}\t{marks}\t{short}\t{form}\t{cores}\t{pool}\t{sites}\t{outside}\t{index_bytes}\t{mid}\t{large}\t{hard}\t{interior_max}\t{payload}\t{inband}\t{short_gap}");
    }
    decoded.len()
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut supply = Supply::default();
    let mut cnt = 0;
    let mut total = 0;
    let k = Kernels::detect();
    let combined = std::cell::Cell::new(0u32);
    println!("id\th\tmin\tn\tm\td\tused\tsteps\tlit\tfree\tshort\tform\tcores\tpool\tsites\toutside\tindex_bytes\tover8\tover16\thard\tlongest\tpayload\tinband\tupto5");
    lap::scan(
        &data,
        |b| {
            supply.front(b, k);
            let mut len = None;
            for h in [8, 16] {
                supply.construct(b.orig_ptr, h);
                let v = supply.view();
                let z = measure(&v, h, cnt, k, &raw[total..], b.crc);
                assert_eq!(*len.get_or_insert(z), z);
            }
            total += len.unwrap();
            cnt += 1;
            combined.set(combined.get().rotate_left(1) ^ b.crc);
        },
        |c| {
            assert_eq!(combined.replace(0), c);
        },
    );
    assert_eq!(total, raw.len());
}
