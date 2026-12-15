#![forbid(unsafe_code)]
use mibz2::stream::{Event, Scanner, SliceSource};
fn main(){
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).unwrap();
        let mut scan = Scanner::new(SliceSource(&data));
        let mut syms=Vec::new();
        while let Event::Block{symbols:b,..}=scan.next(syms).unwrap(){
            let bytes = &b.syms[..b.syms.len()-1];
            let n = bytes.len();
            let selected = n*24>=b.max_len && n*4<=b.max_len && !bytes.contains(&256);
            let lits = bytes.iter().filter(|&&v| v>1).count();
            let selected = selected && (0..16).map(|i| bytes[i*(n/16)..][..128].iter().filter(|&&v| v>1).count()).sum::<usize>() * 10 <= 7*16*128;
            println!("{}\t{}\t{}\t{}\t{}",std::path::Path::new(&path).file_stem().unwrap().to_str().unwrap(), b.max_len,n,lits,selected);
            syms=b.syms;
        }
    }
}
