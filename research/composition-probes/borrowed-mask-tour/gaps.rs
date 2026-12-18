#![forbid(unsafe_code)]
use mibz2::pooled::block_magics;

fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let bits = block_magics(&data, 3);
    let mut pairs = 0;
    let mut prev = false;
    println!("i\tbit\tgap_bits\theader\tsecondary");
    for (i, &b) in bits.iter().enumerate() {
        let p = (b / 8) as usize;
        let header = b % 8 == 0 && p >= 4 && matches!(&data[p-4..p], [b'B', b'Z', b'h', b'1'..=b'9']);
        let gap = bits.get(i+1).copied().unwrap_or(data.len() as u64*8) - b;
        prev = i != 0 && !prev && !header && gap <= 1024*8;
        pairs += usize::from(prev);
        println!("{i}\t{b}\t{gap}\t{header}\t{prev}");
    }
    eprintln!("{pairs} pairs from {} candidates",bits.len());
}
