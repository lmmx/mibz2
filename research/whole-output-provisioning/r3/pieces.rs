//! Staged only: `pieces IN OUTDIR NAME:FROM:COUNT...`. Each piece is COUNT consecutive blocks of the
//! .bz2 prefix IN from block FROM, bit for bit, as one complete stream (`examples/cut.rs`'s method
//! with a start). No block is decoded or compressed, so the bytes depend on IN alone.
use std::io::Write;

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
                (self.acc, self.n) = (0, 0);
            }
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    assert_eq!(&data[..4], b"BZh9");
    // the prefix ends inside a block: keep the complete ones
    let spans: Vec<_> = mibz2::scan(&data).map_while(Result::ok).collect();
    std::thread::scope(|s| {
        for p in &a[3..] {
            let (data, spans, dir) = (&data, &spans, &a[2]);
            s.spawn(move || {
                let f: Vec<&str> = p.split(':').collect();
                let (from, count): (usize, usize) = (f[1].parse().unwrap(), f[2].parse().unwrap());
                let spans = &spans[from..from + count];
                let mut w = BitW::default();
                w.put(u32::from_be_bytes(*b"BZh9") as u64, 32);
                let (mut i, end) = (spans[0].start_bit, spans[count - 1].end_bit);
                while i < end {
                    let n = (end - i).min(8 - i % 8);
                    let byte = data[(i / 8) as usize] as u64;
                    w.put((byte >> (8 - i % 8 - n)) & ((1 << n) - 1), n as u32);
                    i += n;
                }
                w.put(0x1772_4538_5090, 48);
                w.put(mibz2::combine(spans.iter().map(|s| s.crc)) as u64, 32);
                if w.n > 0 {
                    w.put(0, 8 - w.n);
                }
                std::fs::File::create(format!("{dir}/{}.bz2", f[0])).unwrap().write_all(&w.out).unwrap();
            });
        }
    });
}
