//! A distinct-block corpus from the head of a real dump: `cut IN OUT [KEEP]` keeps the first
//! KEEP complete blocks (default: every complete block but the last) of the single-stream .bz2
//! prefix IN, bit for bit, as one complete stream (a `BZh9` header, the blocks' bits, an end
//! marker and their combined CRC) in OUT. `mibz2::scan` finds the blocks; no block is decoded
//! here (build checks the corpus's SHA-256, and its decode, against bench/wikidata-distinct.json).
//!
//! A port of lmmx/wikidata-pq#241's `scripts/mibz2_in_memory/cut` (which built the 2.67 GB
//! slice that repository's in-memory reader experiment split): on the same prefix it writes the
//! same bytes. Unlike `examples/windows.rs`, whose windows repeat, every block here is
//! different, so no block's bytes are in any cache when its decode starts.

use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: cut IN OUT [KEEP]");
        std::process::exit(2);
    }
    let data = std::fs::read(&a[1]).unwrap_or_else(|e| panic!("{}: {e}", a[1]));
    let mut spans = Vec::new();
    for s in mibz2::scan(&data) {
        match s {
            Ok(s) => spans.push(s),
            Err(e) => {
                // the prefix ends inside a block
                eprintln!("scan stopped: {e}");
                break;
            }
        }
    }
    assert!(!spans.is_empty(), "{}: no complete block", a[1]);
    assert!(spans.iter().all(|s| s.stream == 0), "multistream prefix");
    assert_eq!(&data[..4], b"BZh9", "not a level-9 stream");
    let keep = match a.get(3) {
        Some(k) => k.parse::<usize>().expect("KEEP is a number"),
        None => spans.len() - 1,
    }
    .min(spans.len());
    assert!(keep > 0, "nothing to keep");
    println!(
        "complete blocks {} keep {} level {}",
        spans.len(),
        keep,
        spans[0].level
    );
    let spans = &spans[..keep];
    let (start, end) = (spans[0].start_bit, spans[keep - 1].end_bit);
    assert_eq!(start, 32, "the first block starts after the stream header");
    let mut w = BitW::default();
    for &b in &data[..4] {
        w.put(b as u64, 8);
    }
    let mut i = start;
    while i < end {
        let n = (end - i).min(8 - i % 8);
        let byte = data[(i / 8) as usize] as u64;
        w.put((byte >> (8 - i % 8 - n)) & ((1 << n) - 1), n as u32);
        i += n;
    }
    w.put(0x1772_4538_5090, 48);
    w.put(mibz2::combine(spans.iter().map(|s| s.crc)) as u64, 32);
    w.flush();
    std::fs::File::create(&a[2])
        .and_then(|mut f| f.write_all(&w.out))
        .unwrap_or_else(|e| panic!("{}: {e}", a[2]));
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
