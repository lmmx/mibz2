//! One fresh public `decode_parallel` call, timed.
//!
//! Usage: direct_lifecycle INPUT.bz2 THREADS [--verify]
//!        direct_lifecycle --prespin MS
#[path = "bracket/mod.rs"]
mod bracket;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "--prespin" {
        return bracket::prespin(a[1].parse().unwrap());
    }
    let data = std::fs::read(&a[0]).expect("read input");
    let threads: usize = a[1].parse().expect("threads");
    let verify = a.iter().any(|x| x == "--verify");
    let (s, ()) = bracket::measure(verify, || {
        (mibz2::decode_parallel(&data, threads).expect("decode"), ())
    });
    println!("{{\"threads\":{threads},{s}}}");
}
