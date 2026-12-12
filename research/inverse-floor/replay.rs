#![forbid(unsafe_code)]
#![allow(dead_code)]
mod enclosure;
mod erase;
mod lap;
mod last;
mod suspect;
mod tape;
use enclosure::Cover;
use mibz2::Kernels;
use suspect::*;
use tape::Tape;
const G: [u32; 7] = [32, 64, 128, 256, 512, 1024, 2048];
const J: [u32; 6] = [128, 512, 2048, 8192, 32768, u32::MAX];

fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut l = vec![];
    let mut block = 0;
    let mut samples: Vec<_> = G
        .iter()
        .flat_map(|&g| J.iter().map(move |&j| (g, j, Cover::default())))
        .collect();
    println!("block\tn\tg\tj\tactual\tcovered\tops\tflagged\ttouches\tclusters\theader\twork\theap\tflag_heap\twires");
    lap::scan(
        &data,
        |b| {
            mibz2::mtf::mtf(b, &mut l, &mut [0; 256], Kernels::detect()).unwrap();
            block += 1;
            let v = runs(&l);
            let (x, rows, inv) = reference(&l, b.orig_ptr as usize);
            let n = rows.len();
            let base = Sample::from_runs(1, v.iter().copied());
            let sigma = base.c.windows(2).filter(|r| r[1] != r[0]).count();
            let exact = base.equal(4);
            let actual = balance(&exact);
            audit(&exact, &base.c, &inv, 4);
            let t = Tape::from(&x, 2, 0);
            let mut back = vec![u32::MAX; n];
            let mut p = 0;
            for (i, &op) in t.ops.iter().enumerate() {
                for &q in &rows[p..p + (op & 63) as usize] {
                    let r = &mut back[q as usize];
                    assert_eq!(*r, u32::MAX);
                    *r = i as u32;
                }
                p += (op & 63) as usize;
            }
            let ops = t.ops.len();
            for (g, j, c) in &mut samples {
                c.fill(*g, *j, v.iter().copied());
                let clusters = c.count();
                let bound = sigma + 2 * n / (*g as usize + 1) + sigma * n / (*j as usize);
                assert!(clusters <= bound);
                let mut wires = 0;
                let mut covered = 0;
                let mut flags = vec![false; ops];
                let mut seen = vec![false; n];
                last::replay(c, v.iter().copied(), |lo, hi| {
                    wires += 1;
                    covered += (hi - lo) as usize;
                    for q in lo as usize..hi as usize {
                        assert!(!seen[q]);
                        seen[q] = true;
                        flags[back[q] as usize] = true;
                    }
                });
                for &(l, h) in &exact {
                    assert!(seen[l as usize..h as usize].iter().all(|&x| x));
                }
                assert!(covered <= actual + 4 * sigma * (*g as usize));
                let id: Vec<u32> = flags
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &b)| b.then_some(i as u32))
                    .collect();
                confirm(&t, &id, &x.bytes);
                let touches: usize = id.iter().map(|&i| (t.ops[i as usize] & 63) as usize).sum();
                let flagged = id.len();
                let header = std::mem::size_of::<Cover>() + std::mem::size_of::<Ranges>();
                let work = header + 8 * clusters + 4 * flagged;
                let heap = 8 * c.capacity();
                let flag_heap = 4 * id.capacity();
                println!("{block}\t{n}\t{g}\t{j}\t{actual}\t{covered}\t{ops}\t{flagged}\t{touches}\t{clusters}\t{header}\t{work}\t{heap}\t{flag_heap}\t{wires}");
            }
        },
        |_| {},
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary() {
        let mut c = Cover::default();
        let mut words = 0;
        for n in 1..=10 {
            for code in 0..1usize << n {
                let l: Vec<_> = (0..n).map(|i| ((code >> i) & 1) as u8).collect();
                let v = runs(&l);
                let truth = Sample::from_runs(1, v.iter().copied());
                let sigma = truth.c.windows(2).filter(|w| w[1] != w[0]).count();
                let exact = truth.equal(4);
                for g in [0, 1, 2, 3, 4, 7, 64] {
                    for j in [1, 2, 4, 10] {
                        c.fill(g, j, v.iter().copied());
                        assert!(
                            c.count() <= sigma + 2 * n / (g as usize + 1) + sigma * n / j as usize
                        );
                        assert_eq!(c.c, truth.c);
                        for a in 0..2 {
                            for y in 0..=n {
                                let rank =
                                    l[..y].iter().filter(|&&v| v as usize == a).count() as u32;
                                let (lo, hi) = c.bracket(a, y as u32);
                                assert!(lo <= rank && rank <= hi && hi - lo <= g);
                            }
                        }
                        let mut certificate = vec![false; n];
                        last::replay(&c, v.iter().copied(), |lo, hi| {
                            certificate[lo as usize..hi as usize].fill(true)
                        });
                        for &(l, h) in &exact {
                            assert!(certificate[l as usize..h as usize].iter().all(|&x| x));
                        }
                        assert!(
                            certificate.iter().filter(|&&f| f).count()
                                <= balance(&exact) + 4 * sigma * g as usize
                        );
                        for m in 0..n {
                            let (b, rows, _) = reference(&l, m);
                            let t = Tape::from(&b, 2, 0);
                            let mut flagged = vec![];
                            let mut p = 0;
                            for (i, &op) in t.ops.iter().enumerate() {
                                let end = p + (op & 63) as usize;
                                if rows[p..end].iter().any(|&a| certificate[a as usize]) {
                                    flagged.push(i as u32);
                                }
                                p = end;
                            }
                            confirm(&t, &flagged, &b.bytes);
                            words += 1;
                        }
                    }
                }
            }
        }
        eprintln!("{words} column, mark, cover combinations");
    }
}
