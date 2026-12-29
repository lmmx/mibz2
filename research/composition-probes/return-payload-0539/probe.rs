use std::cell::Cell;
thread_local! {
    static STATS: Cell<[usize;32]> = const {Cell::new([0;32])};
    static START: Cell<std::time::Instant> = Cell::new(std::time::Instant::now());
    static CENSUS: Cell<bool> = const {Cell::new(false)};
}
fn stamp(i: usize) {
    let elapsed = START.with(|s| s.get().elapsed().as_nanos() as usize);
    put(i, &[elapsed]);
}
fn put(i: usize, v: &[usize]) {
    STATS.with(|s| {
        let mut a = s.get();
        a[i..i + v.len()].copy_from_slice(v);
        s.set(a);
    });
}
fn census() -> bool {
    CENSUS.with(Cell::get)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let want = std::fs::read(&args[2]).unwrap();
    println!("round,id,plan_start,rank,arena,spare,assigned,sealed,wired,edited,chased,n,m,strips,nodes,steps,bands,codes,long,bits,tape,common,finalcodes,finallong,pages,zero,one,two4,five8,nine16,to32,to64,to128,big,plan,finish,len");
    for r in 0..args[3].parse().unwrap() {
        CENSUS.with(|s| s.set(r == 0));
        serial(&data, &want, r);
    }
}
