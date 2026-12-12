#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lengths;
use lengths::*;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let hand = std::fs::read(&args[1]).unwrap();
    let mut s = &hand[..];
    let truth = std::fs::read(&args[2]).unwrap();
    let mut p = 0;
    println!("i\tn\tseed\tcode\twidth\tmode\tgroups\tgaps\tpieces\trefs\tparent\tarcs\tsame\tequal\tdepth\tpeak\trequest\tvariable\tbytes");
    for i in 0..431 {
        let b = Book::load(&mut s, i);
        let f = b.forms();
        let a = f.check(b.size);
        let expected = &truth[p..p + b.size];
        p += b.size;
        for width in [8, 16, 32] {
            let gaps = f.fresh(width);
            for (j, w) in Width::ALL.iter().enumerate() {
                f.verify(&b, *w, width, expected);
                let count = f.copies.iter().map(|r| w.price(r.n)).sum::<usize>();
                let long = f
                    .copies
                    .iter()
                    .filter(|r| w.load(w.bucket(r.n)).is_none())
                    .count();
                let bytes = 4 + b.literal.len() + gaps.len() * 4 + f.copies.len() * 8 + w.bits();
                println!("{i}\t{}\t{}\t{}\t{width}\t{j}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{long}\t{bytes}",
                    b.size,b.literal.len(),b.bytes(),w.groups(),a.deposit,gaps.len(),f.copies.len(),a.parent,a.arcs,a.bucket[j],a.equal,a.depth,a.peak,
                    count+gaps.len()*width);
            }
        }
    }
    assert!(s.is_empty());
    assert_eq!(p, truth.len());
    eprintln!("verified {p} bytes for each of 15 stable schedules");
}
