//! usage: trace OUT PROGRAM ARGS...: step through the program's marked regions
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = cfe_sim::trace::record(&a[1..], 60_000_000);
    println!("{} instructions, {} distinct, {} addresses", t.ids.len(), t.insts.len(), t.addrs.len());
    t.save(&a[0]).unwrap();
}
