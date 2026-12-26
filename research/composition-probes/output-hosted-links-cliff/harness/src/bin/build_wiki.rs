//! Build wikidata.bz2 and wikidata-x4.bz2 from bench-data windows without lbzip2,
//! matching examples/windows.rs block extraction byte-for-byte.
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{combine, decode_block, Kernels, Scratch};
use std::path::Path;

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.acc << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: build_wiki WIN_DIR OUT_BZ2 [OUT_X4_BZ2]");
        std::process::exit(2);
    }
    let win_dir = Path::new(&args[1]);
    let out_bz2 = Path::new(&args[2]);
    let mut joined = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    let k = Kernels::detect();
    for i in 0..12 {
        let name = format!("w{i:02}");
        let data = std::fs::read(win_dir.join(format!("{name}.bin"))).unwrap();
        let first = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("block magic");
        let mut bit = first;
        let mut level = 9u32;
        let mut blocks = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, k, &mut scratch, &mut want)
                        .unwrap_or_else(|e| panic!("{name}: block at {bit}: {e}"));
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        None => break,
                        Some(_) => break,
                    }
                }
                Err((e, _)) => panic!("{name}: at {bit}: {e}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        total_bytes += want.len();
        eprintln!("{name}: {} blocks, {} bytes stream, {} bytes out", blocks.len(), stream.len(), want.len());
        joined.extend_from_slice(&stream);
    }
    std::fs::write(out_bz2, &joined).unwrap();
    eprintln!("total: {total_blocks} blocks, {} bz2 bytes, {total_bytes} out bytes", joined.len());
    if let Some(x4) = args.get(3) {
        let mut d = Vec::with_capacity(joined.len() * 4);
        for _ in 0..4 {
            d.extend_from_slice(&joined);
        }
        std::fs::write(x4, &d).unwrap();
        eprintln!("wrote x4: {} bz2 bytes", d.len());
    }
}
