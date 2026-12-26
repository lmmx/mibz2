//! usage: blocks FILE: each block's index, level, first bit, symbols, literals, rows, strips
fn main() {
    let d = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    for (i, b) in cfe::bz::blocks(&d).iter().enumerate() {
        let r = cfe::bz::runs(b);
        let rows: u64 = r.iter().map(|x| x.1 as u64).sum();
        let strips = r.iter().filter(|x| x.1 > 16).count();
        let lits = b.syms.iter().filter(|&&s| s > 1).count();
        println!("{i} {} {} {} {lits} {rows} {strips}", b.level, b.start_bit, b.syms.len());
    }
}
