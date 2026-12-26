//! usage: dump FILE.bz2 OUT BIT... : the code lengths of the blocks at these bits, a line a table, `BLOCK MOST LENGTH...`,
//! so that `price` need not read a whole file under the tracer. MOST is how many symbols an entry may hold, 1 to 3: the shipped caller's
//! gates by the number of selectors (`PAIR_GATE_SEL` and `TRIPLE_GATE_SEL` of `src/block.rs`).
//!        dump hostile OUT : two blocks of six tables, a sound one's and then sets that a hostile file may hold
use cfe::bz;
use std::fmt::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "hostile" {
        let line = |i: u32, l: Vec<u8>| l.iter().fold(format!("{i} 3"), |s, v| format!("{s} {v}")) + "\n";
        let sound = line(0, [vec![8u8; 254], vec![9; 4]].concat()).repeat(6);
        let over = [
            [vec![1u8, 1], vec![20; 256]].concat(),
            [vec![7u8], vec![8; 257]].concat(),
            [vec![2u8], (2..=20).collect(), vec![20; 200]].concat(),
        ];
        let bad: String = (0..6).map(|i| line(1, over[i % 3].clone())).collect();
        return std::fs::write(&a[1], sound + &bad).unwrap();
    }
    let bs = bz::blocks(&std::fs::read(&a[0]).unwrap());
    let mut s = String::new();
    for (i, x) in a[2..].iter().enumerate() {
        let x: usize = x.parse().unwrap();
        let b = bs.iter().find(|b| b.start_bit == x).expect("a block's first bit");
        let most = 1 + u32::from(b.sel.len() >= 64) + u32::from(b.sel.len() >= 1024);
        for l in &b.lens {
            write!(s, "{i} {most}").unwrap();
            l.iter().for_each(|v| write!(s, " {v}").unwrap());
            s.push('\n');
        }
    }
    std::fs::write(&a[1], s).unwrap();
}
