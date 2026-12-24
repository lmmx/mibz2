#![forbid(unsafe_code)]
mod tier;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut f = tier::Fold::<128, 8>::default();
    println!("id,cut,n,m,records,positive,area,possible,maxspan,huge,raw,wide,advance,max,clipped,fast,big,start,fromwide,used,rays,h,seedpref");
    for z in &blocks {
        assert!(f.trace::<true>(z.r.records(), z.n as u32, z.p));
        for cut in [0, 1, 128, 32] {
            f.move_counts(z.id, z.p, cut)
        }
    }
}
