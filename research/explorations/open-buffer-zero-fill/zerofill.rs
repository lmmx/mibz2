//! VM price of the zero-fill alone: `clear` + `resize(900_016, 0)` on a retained 1.8 MB
//! buffer, 189 times (one Wikidata x1 pass of arm A's extra fills), best of 20 rounds.
use std::time::Instant;
fn main() {
    let mut v: Vec<u8> = Vec::with_capacity(1_799_894);
    let mut best = u128::MAX;
    for _ in 0..20 {
        let t = Instant::now();
        for _ in 0..189 {
            v.clear();
            v.resize(900_016, 0);
            std::hint::black_box(&mut v);
        }
        best = best.min(t.elapsed().as_nanos());
    }
    println!("189 fills: best {} ns ({:.2} GB/s)", best, 189.0 * 900_016.0 / best as f64);
}
