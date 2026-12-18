// Additional correctness build only. Re-derive every possible action
// by bitwise canonical decoding, independent of the root implementation.
use std::sync::atomic::{AtomicU64, Ordering};

static TABLES: AtomicU64 = AtomicU64::new(0);

impl Huff {
    fn prove_suffix(&self, before: [u32; LUT_LEN]) {
        for (old, &new) in before.into_iter().zip(&self.lut) {
            if self.extend && old >> CNT_SH != 0 {
                assert_eq!((new & !63) | u32::from(ADVANCE[(new & 63) as usize]), old);
            } else {
                assert_eq!(new, old);
            }
        }
        if !self.extend {
            return;
        }
        TABLES.fetch_add(1, Ordering::Relaxed);
        let mut first = [(0u16, 0u64); LUT_LEN];
        for (i, dst) in first.iter_mut().enumerate() {
            let word = ((i as u32) << 22).to_be_bytes();
            let mut br = Bits::at(&word, 0);
            let s = self.decode_slow(&mut br).unwrap_or(258);
            *dst = (s, br.bit_pos());
        }
        for (x, &row) in self.suffix.iter().enumerate() {
            for d in 1..=10 {
                let action = row >> SELECT[d];
                if d < 7 {
                    assert_eq!(action & 127, d as u64);
                    continue;
                }
                let missing = d - 5;
                let base = (x << missing) & 1023;
                for &(s, n) in &first[base..base + (1 << missing)] {
                    let mut want = d as u64;
                    if s < 16 && s != self.eob && d as u64 + n <= 15 {
                        want = (want + n) | 64 | (u64::from(s) << 7);
                    }
                    assert_eq!(action & 2047, want, "word={x} depth={d} symbol={s} len={n}");
                }
            }
        }
    }
}

pub(crate) fn audit() {
    let mut scratch = crate::block::ScanScratch::default();
    for file in std::env::args().skip(1) {
        use crate::block::{read_item_compact_with_scratch, CompactItem, SymBuf};
        let data = std::fs::read(&file).unwrap();
        let mut buf = SymBuf::default();
        let mut at = 0;
        let mut n = 0;
        let count = TABLES.load(Ordering::Relaxed);
        while at < data.len() {
            assert_eq!(&data[at..at + 3], b"BZh");
            let level = (data[at + 3] - b'0') as u32;
            let mut br = Bits::at(&data, ((at + 4) * 8) as u64);
            loop {
                match read_item_compact_with_scratch(&mut br, level, buf, &mut scratch).unwrap() {
                    (CompactItem::End(_), Some(next)) => {
                        at = br.bit_pos().div_ceil(8) as usize;
                        buf = next;
                        break;
                    }
                    (CompactItem::Block(b), None) => {
                        buf = b.syms;
                        n += 1;
                    }
                    _ => unreachable!(),
                }
            }
        }
        println!("{file},{n},{}", TABLES.load(Ordering::Relaxed) - count);
    }

    let mut r = 0xd803a9057f21u64;
    let mut rand = || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        r
    };
    let mut h = Huff::default();
    let count = TABLES.load(Ordering::Relaxed);
    for _ in 0..1024 {
        // Include incomplete and oversubscribed lengths. Reuse one table
        // and alternate the gate so stale contents cannot hide.
        let alpha = (rand() % 256) as usize + 3;
        let mut lens: Vec<u8> = (0..alpha).map(|_| (rand() % 20) as u8 + 1).collect();
        lens[0] = (rand() % 5) as u8 + 1;
        h.build_into(&lens, true, true);
        h.build_into(&lens, true, false);
        h.build_into(&lens, false, false);
    }
    println!("synthetic,1024,{}", TABLES.load(Ordering::Relaxed) - count);
}
