//! One fresh public `decode_parallel` call, timed.
//!
//! Usage: direct_lifecycle INPUT.bz2 THREADS [--verify] [--direct]
//!        direct_lifecycle --prespin MS
//!
//! `decode_parallel` takes the direct route, the one the arms change, only on eight cores or more. `--direct`
//! takes it anywhere, for the tests; the record says so, and the scorer refuses it.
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
    if a.iter().any(|x| x == "--direct") {
        let any = usize::MAX;
        let (s, refused) = bracket::measure(verify, || {
            mibz2::placed::contiguous::decode_direct_within(&data, threads, any, any)
                .expect("decode")
        });
        println!("{{\"threads\":{threads},\"direct\":true,\"refused\":{refused},{s}}}");
        return;
    }
    let (s, ()) = bracket::measure(verify, || {
        (mibz2::decode_parallel(&data, threads).expect("decode"), ())
    });
    println!("{{\"threads\":{threads},{s}}}");
}
