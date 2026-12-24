//! `pic-slice IN OUT FROM TO`: blocks [FROM, TO) of the single-stream level-9 .bz2 IN, bit for
//! bit, as one complete stream (header, the blocks' bits, an end marker and their combined CRC)
//! in OUT. A range version of examples/cut.rs (same bit writer); no block is decoded here.
#![forbid(unsafe_code)]
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len() == 5, "usage: pic-slice IN OUT FROM TO");
    let data = std::fs::read(&a[1]).unwrap_or_else(|e| panic!("{}: {e}", a[1]));
    let (from, to): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let spans: Vec<_> = mibz2::scan(&data).map(|s| s.expect("scan")).collect();
    assert!(spans.iter().all(|s| s.stream == 0), "multistream input");
    assert_eq!(&data[..4], b"BZh9", "not a level-9 stream");
    assert!(from < to && to <= spans.len(), "range outside {} blocks", spans.len());
    let spans = &spans[from..to];
    let mut w = BitW::default();
    for &b in &data[..4] {
        w.put(b as u64, 8);
    }
    for s in spans {
        let mut i = s.start_bit;
        while i < s.end_bit {
            let n = (s.end_bit - i).min(8 - i % 8);
            let byte = data[(i / 8) as usize] as u64;
            w.put((byte >> (8 - i % 8 - n)) & ((1 << n) - 1), n as u32);
            i += n;
        }
    }
    w.put(0x1772_4538_5090, 48);
    w.put(mibz2::combine(spans.iter().map(|s| s.crc)) as u64, 32);
    w.flush();
    std::fs::File::create(&a[2]).and_then(|mut f| f.write_all(&w.out)).unwrap();
    println!("blocks {from}..{to} of {} written to {}", spans.len(), a[2]);
}

#[derive(Default)]
struct BitW {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitW {
    fn put(&mut self, v: u64, n: u32) {
        for k in (0..n).rev() {
            self.acc = (self.acc << 1) | ((v >> k) & 1);
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.acc as u8);
                self.acc = 0;
                self.n = 0;
            }
        }
    }
    fn flush(&mut self) {
        if self.n > 0 {
            self.out.push((self.acc << (8 - self.n)) as u8);
            self.acc = 0;
            self.n = 0;
        }
    }
}
