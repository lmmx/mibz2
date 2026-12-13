//! Census actual Open endpoint phases, checking all decoded bytes against Plain.
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::{bwt::OpenCells, decode_block, Kernels, Scratch};

fn blocks(data: &[u8]) -> Vec<Symbols> {
    let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
        let mut br = Bits::at(data, b);
        (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
    });
    let mut out = Vec::new();
    let Some(mut bit) = first else { return out };
    let mut level = 9;
    loop {
        let mut br = Bits::at(data, bit);
        let item = read_item(&mut br, level, Vec::new());
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                out.push(b);
                bit = end;
            }
            Ok(Item::End(_)) => {
                let at = end.div_ceil(8) as usize;
                match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                        level = (l - b'0') as u32;
                        bit = (at as u64 + 4) * 8;
                    }
                    _ => break,
                }
            }
            Err(_) => break,
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let k = Kernels::detect();
    let mut plain: Scratch<mibz2::bwt::Plain> = Scratch::default();
    let mut open: Scratch<OpenCells> = Scratch::default();
    let (mut expected, mut actual) = (Vec::new(), Vec::new());
    let mut total = 0;
    let mut index = 0;
    for path in &args[1..] {
        for b in blocks(&std::fs::read(path).unwrap()) {
            println!(
                "BLOCK\t{index}\t{}",
                std::path::Path::new(path)
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
            );
            expected.clear();
            actual.clear();
            let ref_crc = decode_block(&b, k, &mut plain, &mut expected).unwrap();
            let crc = decode_block(&b, k, &mut open, &mut actual).unwrap();
            assert_eq!(crc, ref_crc);
            assert_eq!(actual, expected);
            total += actual.len();
            println!("EXACT\t{index}\t{}\t{crc}", actual.len());
            index += 1;
        }
    }
    eprintln!("exact blocks={index} bytes={total}");
}
