//! Exercise both admission thresholds and validate against a sequential oracle.
//! Reuse the input generator and drain function via boundaries.sh.
use mibz2::parallel::{with_machine, Machine};
use mibz2::BzReader;
use std::io::Cursor;

fn main() {
    let raw = b"aabXY".repeat(2048);
    let mixed = [9, 1, 4, 5, 6, 7, 9].map(|level| bz(&raw, level)).concat();
    let wide = std::fs::read("research/pooled-division/corpora/random.bz2").unwrap();
    let mut count = 0;
    let mut errors = 0;
    for level in [1, 4, 5, 6, 7, 9] {
        let short = bz(&raw, level);
        for n in [1, 3, 4, 5, 6, 7, 12, 17] {
            let good = short.repeat(n);
            let mut cases = vec![good.clone()];
            for at in [0, n / 2, n - 1] {
                let mut broken = good.clone();
                broken[at * short.len() + 10] ^= 0x80;
                cases.push(broken);
            }
            cases.push(good[..good.len() - 4].to_owned());
            if n == 7 && level == 9 {
                cases.push(mixed.clone());
                let mut broken = mixed.clone();
                broken[10] ^= 0x80;
                cases.push(broken);
                cases.push([&mixed[..], &wide, &mixed].concat());
                cases.push([&good[..], &wide, &good].concat());
                cases.push([&wide[..], &good, &wide].concat());
            }
            for data in cases {
                let input = Cursor::new(std::sync::Arc::<[u8]>::from(data));
                let want = drain(BzReader::new(input.clone()), 0, 7);
                for (t, mode) in [(4, 1), (10, 0), (10, 2)] {
                    let r = with_machine(Machine::of(10, 1, 20 << 20), || {
                        BzReader::parallel(input.clone(), t)
                    });
                    assert!(r.parallel_decoder().is_none());
                    let got = drain(r, mode, (count + 7) as u64);
                    assert!(want.0 == got.0, "prefix mismatch n={n} t={t} mode={mode}");
                    assert_eq!(want.1, got.1, "n={n} t={t} mode={mode}");
                    errors += usize::from(!got.1.is_empty());
                    count += 1;
                }
            }
        }
    }
    println!("{count} exact, including {errors} malformed, composed route verified");
}
