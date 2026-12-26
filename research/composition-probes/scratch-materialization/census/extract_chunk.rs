//! Standalone distinct-block extractor: finds complete bzip2 blocks inside a raw byte slice
//! (e.g. `c03.bin`, `c06.bin`, `c07.bin` from `origin/bench-data`, which begin mid-stream)
//! and wraps them into a valid `BZh9` single-stream `.bz2` file, verifying every block CRC.
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{decode_block, Kernels, Scratch};

fn find_next_magic(data: &[u8], from_bit: u64) -> Option<u64> {
    let mut byte_idx = (from_bit / 8) as usize;
    let total_bits = (data.len() as u64) * 8;
    if from_bit + 48 > total_bits {
        return None;
    }
    while byte_idx + 7 <= data.len() {
        let word = u64::from_be_bytes(data[byte_idx..byte_idx + 8].try_into().unwrap());
        // check offsets 0..8
        let mut bit = (byte_idx as u64) * 8;
        if byte_idx + 8 <= data.len() {
            for off in 0..8u64 {
                let bpos = bit + off;
                if bpos >= from_bit && bpos + 48 <= total_bits {
                    let v = (word >> (16 - off)) & 0xFFFF_FFFF_FFFF;
                    if v == BLOCK_MAGIC {
                        return Some(bpos);
                    }
                }
            }
        }
        byte_idx += 1;
        let _ = &mut bit;
    }
    let mut bpos = from_bit.max((byte_idx as u64) * 8);
    while bpos + 48 <= total_bits {
        let bi = (bpos / 8) as usize;
        let bo = (bpos % 8) as u32;
        let mut v = 0u64;
        for j in 0..7 {
            let b = if bi + j < data.len() { data[bi + j] } else { 0 };
            v = (v << 8) | u64::from(b);
        }
        v = (v >> (8 - bo)) & 0xFFFF_FFFF_FFFF;
        if v == BLOCK_MAGIC {
            return Some(bpos);
        }
        bpos += 1;
    }
    None
}

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u32,
}
impl BitWriter {
    fn new() -> Self {
        Self { out: Vec::new(), acc: 0, bits: 0 }
    }
    fn write_bits(&mut self, val: u64, n: u32) {
        if n == 0 { return; }
        let mask = if n == 64 { !0 } else { (1u64 << n) - 1 };
        self.acc = (self.acc << n) | (val & mask);
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.acc >> self.bits) as u8);
        }
    }
    fn copy_bits(&mut self, src: &[u8], start: u64, end: u64) {
        let mut pos = start;
        while pos + 32 <= end {
            let bi = (pos / 8) as usize;
            let bo = (pos % 8) as u32;
            let mut w = 0u64;
            for j in 0..5 {
                let b = if bi + j < src.len() { src[bi + j] } else { 0 };
                w = (w << 8) | u64::from(b);
            }
            let v = (w >> (8 - bo)) & 0xFFFF_FFFF;
            self.write_bits(v, 32);
            pos += 32;
        }
        while pos < end {
            let bi = (pos / 8) as usize;
            let bo = (pos % 8) as u32;
            let bit = (src[bi] >> (7 - bo)) & 1;
            self.write_bits(u64::from(bit), 1);
            pos += 1;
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
        eprintln!("usage: extract_chunk IN.bin OUT.bz2");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scratch::default();
    let mut syms = Vec::new();
    let mut bw = BitWriter::new();
    // BZh9
    for &b in b"BZh9" {
        bw.write_bits(u64::from(b), 8);
    }
    let mut pos = 0u64;
    let mut combined = 0u32;
    let mut nblocks = 0usize;
    let mut nbytes = 0usize;
    let mut out = Vec::new();
    while let Some(m) = find_next_magic(&data, pos) {
        let mut br = Bits::at(&data, m);
        match read_item(&mut br, 9, syms) {
            Ok(Item::Block(b)) if !br.overran() => {
                let end = br.bit_pos();
                out.clear();
                match decode_block(&b, k, &mut sc, &mut out) {
                    Ok(crc) if crc == b.crc => {
                        bw.copy_bits(&data, m, end);
                        combined = combined.rotate_left(1) ^ crc;
                        nblocks += 1;
                        nbytes += out.len();
                        syms = b.syms;
                        pos = end;
                        continue;
                    }
                    _ => {
                        syms = b.syms;
                    }
                }
            }
            Ok(Item::Block(b)) => {
                syms = b.syms;
                break;
            }
            Ok(Item::End(_)) => {
                pos = m + 48;
                continue;
            }
            Err((_, s)) => {
                syms = s;
            }
        }
        pos = m + 1;
    }
    // End magic: 0x177245385090
    bw.write_bits(0x177245385090u64, 48);
    bw.write_bits(u64::from(combined), 32);
    let stream = bw.finish();
    std::fs::write(&args[2], &stream).unwrap();
    eprintln!("{}: {} blocks, {} decoded bytes, {} bz2 bytes", args[1], nblocks, nbytes, stream.len());
}
