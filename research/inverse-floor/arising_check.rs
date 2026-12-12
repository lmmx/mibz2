#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lengths;
use lengths::*;
fn word(s: &mut &[u8]) -> usize {
    let (v, b) = s.split_at(4);
    *s = b;
    u32::from_le_bytes(v.try_into().unwrap()) as usize
}
fn main() {
    let paths: Vec<_> = std::env::args().collect();
    let a = std::fs::read(&paths[1]).unwrap();
    let b = std::fs::read(&paths[2]).unwrap();
    let mut s = &a[..];
    let mut d = &b[..];
    let mut totals = [0; 4];
    for i in 0..431 {
        let book = Book::load(&mut s, i);
        let forms = book.forms();
        let sched = Schedule::from(&forms, Width::Hybrid);
        assert_eq!(word(&mut d), i);
        let n = word(&mut d);
        assert_eq!(n + GUARD, book.literal.len());
        let (v, r) = d.split_at(n);
        assert_eq!(v, &book.literal[GUARD..]);
        d = r;
        let g = forms.fresh(32);
        assert_eq!(word(&mut d), g.len());
        for &x in &g {
            assert_eq!(word(&mut d), x as usize)
        }
        let mut j = 0;
        for &k in &sched.stop {
            let k = k as usize;
            assert_eq!(word(&mut d), k - j);
            for &y in &sched.ops[j..k] {
                let (v, r) = d.split_at(8);
                assert_eq!(v, &y.to_le_bytes());
                d = r;
            }
            j = k;
        }
        assert_eq!(j, forms.copies.len());
        totals[0] += n;
        totals[1] += g.len();
        totals[2] += j;
        totals[3] += n + GUARD + g.len() * 4 + sched.bytes() + 4;
    }
    assert!(s.is_empty() && d.is_empty());
    assert_eq!(totals[3], 46_264_235);
    println!(
        "S on walk == CJ through chronology. Seed, gaps, references, logical bytes {totals:?}"
    );
}
