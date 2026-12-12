#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod erase;
mod lap;
mod suspect;
mod tape;
use mibz2::Kernels;
use suspect::*;
use tape::Tape;
const GS: [u32; 11] = [1, 4, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096];

fn examine(l: &[u8], mark: usize, block: usize, tests: bool) {
    let v = runs(l);
    let (b, rows, inv) = reference(l, mark);
    let t = Tape::from(&b, 2, 0);
    let baseline = Sample::from_runs(1, v.iter().copied());
    let truth = baseline.equal(4);
    audit(&truth, &baseline.c, &inv, 4);
    let (ef, et, _) = project(&t, &b.bytes, &rows, &truth);
    let sigma = baseline.c.windows(2).filter(|s| s[0] != s[1]).count();
    let n = l.len();
    let actual = balance(&truth);
    let mut seen = vec![false; n];
    for &x in &rows {
        seen[x as usize] = true;
    }
    let period = seen.iter().filter(|&&b| b).count();
    for g in GS {
        let a = Sample::from_runs(g, v.iter().copied());
        let range = a.equal(4);
        assert!(a.count() <= n / g as usize + sigma);
        subset(&truth, &range);
        let covered = balance(&range);
        assert!(covered <= actual + 6 * sigma * (g as usize - 1));
        let (f, hits, touched) = project(&t, &b.bytes, &rows, &range);
        if period == n {
            assert_eq!((et, hits), (actual, covered));
        }
        confirm(&t, &f, &b.bytes);
        if tests {
            for sym in 0..2 {
                for y in 0..=n {
                    let j = l[..y].iter().filter(|&&x| x as usize == sym).count() as u32;
                    let (lo, hi) = a.bracket(sym, y as u32);
                    assert!(lo <= j && j <= hi && hi - lo < g);
                }
            }
            for k in 1..=6 {
                let q = baseline.equal(k);
                audit(&q, &a.c, &inv, k);
                let r = a.equal(k);
                subset(&q, &r);
                assert!(balance(&r) <= balance(&q) + 2 * sigma * (k - 1) * (g as usize - 1));
            }
        } else {
            let ops = t.ops.len();
            let bytes = t.pool.len() + 4 * ops;
            let samples = a.count();
            let header = std::mem::size_of::<Sample>() + std::mem::size_of::<Ranges>();
            let work = 12 * samples + 4 * f.len() + header;
            let single = ef.len();
            let flagged = f.len();
            println!("{block}\t{n}\t{period}\t{sigma}\t{g}\t{actual}\t{covered}\t{et}\t{hits}\t{ops}\t{single}\t{flagged}\t{touched}\t{samples}\t{header}\t{work}\t{bytes}");
        }
    }
}
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut l = vec![];
    let mut block = 0;
    println!("block\tn\tperiod\tsigma\tg\tactual\tcovered\ttrue_visits\thits\tops\ttrue_flags\tflagged\ttouched\tsamples\theader\twork\ttape");
    lap::scan(
        &data,
        |b| {
            mibz2::mtf::mtf(b, &mut l, &mut [0; 256], Kernels::detect()).unwrap();
            block += 1;
            examine(&l, b.orig_ptr as usize, block, false);
        },
        |_| {},
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary() {
        let mut cnt = 0;
        for n in 1..=10 {
            for code in 0..1usize << n {
                let l: Vec<_> = (0..n).map(|i| ((code >> i) & 1) as u8).collect();
                for mark in 0..n {
                    examine(&l, mark, 0, true);
                    cnt += 1;
                }
            }
        }
        eprintln!("binary markers {cnt}");
    }
    #[test]
    fn seams() {
        for n in 1..=10 {
            for code in 0..1usize << n {
                let x: Vec<_> = (0..n).map(|i| ((code >> i) & 1) as u8).collect();
                for cut in 0..1usize << (n - 1) {
                    let mut t = Tape {
                        n,
                        pool: x.clone(),
                        ..Tape::default()
                    };
                    let mut i = 0;
                    let mut id = vec![];
                    for end in 1..=n {
                        if end == n || cut & (1 << (end - 1)) != 0 {
                            id.push(t.ops.len() as u32);
                            t.ops.push(((i << 6) | (end - i)) as u32);
                            i = end;
                        }
                    }
                    confirm(&t, &id, &x);
                }
            }
        }
    }
}
