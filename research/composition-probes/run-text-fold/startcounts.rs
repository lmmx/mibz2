#![forbid(unsafe_code)]
mod fringebuild;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut f = fringebuild::Book::<16>::default();
    println!("id,n,raw,segments,both,stamps,positive,full,nonempty,slots,cold,codes,legal");
    for b in blocks {
        assert!(f.build(b.r.records(), b.n as u32, b.p));
        println!(
            "{},{},{}",
            b.id,
            b.n,
            f.census().map(|x| x.to_string()).join(",")
        );
    }
}
