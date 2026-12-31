//! What a .bz2 file asks of a decoder, counted from the file alone: the resource ledger's input
//! counts (README.md). No decoder release has a part in it, so a new release cannot change them.
//!
//! `rustc -O counts.rs && ./counts FILE` prints a row a block. The decode is the format's own, one
//! step at a time, and every block's CRC is checked.
//!
//! - `bits`: the block's compressed bits, header included
//! - `syms`: the symbols read, the end mark left out (`huff_syms` in `block-costs.tsv`)
//! - `records`: the runs of the last column, one of more than 127 rows as pieces of 127 (`mtf_runs`)
//! - `n`: the last column's rows
//! - `m`: the rows in runs of at most 16, which Open's construction keeps
//! - `strips`: the wider runs, which it eliminates
//! - `quads`: the first run-length code's counts
//! - `out`: the bytes the block decodes to
use std::io::Write;

const THIN: u32 = 16;
const PIECE: u32 = 127;

struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, n: u32) -> u64 {
        (0..n).fold(0, |v, _| {
            let b = self.d[self.at / 8] >> (7 - self.at % 8) & 1;
            self.at += 1;
            v << 1 | u64::from(b)
        })
    }
    /// The next 32 bits, zeros past the end
    fn peek(&self) -> u32 {
        let i = self.at / 8;
        let v = (0..5).fold(0u64, |v, k| v << 8 | u64::from(self.d.get(i + k).copied().unwrap_or(0)));
        (v >> (8 - self.at % 8)) as u32
    }
}

struct Table {
    first: [u32; 22],
    index: [u32; 22],
    symbols: Vec<u16>,
}
impl Table {
    fn new(lens: &[u32]) -> Self {
        let mut t = Table { first: [0; 22], index: [0; 22], symbols: Vec::new() };
        let mut code = 0u32;
        for l in 1..=20u32 {
            t.index[l as usize] = t.symbols.len() as u32;
            t.symbols.extend((0..lens.len()).filter(|&s| lens[s] == l).map(|s| s as u16));
            code += t.symbols.len() as u32 - t.index[l as usize];
            // the first code past this length, set to the left of 32 bits
            t.first[l as usize] = ((u64::from(code) << (32 - l)).min(u64::from(u32::MAX))) as u32;
            code <<= 1;
        }
        t
    }
    fn read(&self, b: &mut Bits) -> u16 {
        let v = b.peek();
        let mut start = 0u64;
        for l in 1..=20usize {
            let end = u64::from(self.first[l]);
            let count = self.index.get(l + 1).copied().filter(|_| l < 20).unwrap_or(self.symbols.len() as u32) - self.index[l];
            if count != 0 && (u64::from(v) < end || end == u64::from(u32::MAX)) {
                b.at += l;
                return self.symbols[(u64::from(self.index[l]) + ((u64::from(v) - start) >> (32 - l))) as usize];
            }
            start = end;
        }
        panic!("no such code at bit {}", b.at);
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("counts FILE");
    let d = std::fs::read(path).expect("the file");
    let crc_table: Vec<u32> = (0..256u32)
        .map(|i| (0..8).fold(i << 24, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04c1_1db7 } else { c << 1 }))
        .collect();
    let mut b = Bits { d: &d, at: 0 };
    let mut o = std::io::BufWriter::new(std::io::stdout());
    writeln!(o, "block\tbits\tsyms\trecords\tn\tm\tstrips\tquads\tout").unwrap();
    let mut block = 0;
    while b.at / 8 + 4 <= d.len() {
        assert_eq!(b.take(24), 0x42_5a68, "a stream's magic");
        b.take(8);
        loop {
            let from = b.at;
            let magic = b.take(48);
            let crc = b.take(32) as u32;
            if magic == 0x1772_4538_5090 {
                b.at = b.at.div_ceil(8) * 8;
                break;
            }
            assert_eq!(magic, 0x3141_5926_5359, "a block's magic");
            assert_eq!(b.take(1), 0, "a randomised block");
            let origin = b.take(24) as usize;
            let used = b.take(16);
            let mut list: Vec<u8> = Vec::new();
            for i in 0..16u32 {
                if used >> (15 - i) & 1 == 1 {
                    let row = b.take(16);
                    list.extend((0..16u32).filter(|j| row >> (15 - j) & 1 == 1).map(|j| (16 * i + j) as u8));
                }
            }
            let alpha = list.len() + 2;
            let groups = b.take(3) as usize;
            let selectors = b.take(15) as usize;
            let mut order: Vec<u8> = (0..groups as u8).collect();
            let chosen: Vec<u8> = (0..selectors)
                .map(|_| {
                    let mut j = 0;
                    while b.take(1) == 1 {
                        j += 1;
                    }
                    let s = order.remove(j);
                    order.insert(0, s);
                    s
                })
                .collect();
            let tables: Vec<Table> = (0..groups)
                .map(|_| {
                    let mut len = b.take(5) as u32;
                    let lens: Vec<u32> = (0..alpha)
                        .map(|_| {
                            while b.take(1) == 1 {
                                if b.take(1) == 0 { len += 1 } else { len -= 1 }
                            }
                            len
                        })
                        .collect();
                    Table::new(&lens)
                })
                .collect();
            // the last column as runs
            let mut runs: Vec<(u8, u32)> = Vec::new();
            let (mut syms, mut unit) = (0u64, 0u32);
            let zeros = |list: &[u8], runs: &mut Vec<(u8, u32)>, s: u16, unit: &mut u32| {
                *unit = if *unit == 0 { 1 } else { *unit * 2 };
                let more = *unit << s;
                match runs.last_mut() {
                    Some(r) if r.0 == list[0] => r.1 += more,
                    _ => runs.push((list[0], more)),
                }
            };
            'symbols: for s in &chosen {
                for _ in 0..50 {
                    let v = tables[usize::from(*s)].read(&mut b);
                    if usize::from(v) == alpha - 1 {
                        break 'symbols;
                    }
                    syms += 1;
                    if v < 2 {
                        zeros(&list, &mut runs, v, &mut unit);
                    } else {
                        unit = 0;
                        let c = list.remove(usize::from(v) - 1);
                        list.insert(0, c);
                        runs.push((c, 1));
                    }
                }
            }
            let bits = b.at - from;
            let n: u32 = runs.iter().map(|r| r.1).sum();
            let m: u32 = runs.iter().filter(|r| r.1 <= THIN).map(|r| r.1).sum();
            let strips = runs.iter().filter(|r| r.1 > THIN).count();
            let records: u32 = runs.iter().map(|r| r.1.div_ceil(PIECE)).sum();
            // the inverse, its run-length code and its CRC
            let mut start = [0u32; 256];
            for r in &runs {
                start[usize::from(r.0)] += r.1;
            }
            let mut sum = 0;
            for s in &mut start {
                sum += std::mem::replace(s, sum);
            }
            let mut next = vec![0u32; n as usize];
            let mut row = 0u32;
            for &(c, w) in &runs {
                let at = &mut start[usize::from(c)];
                for _ in 0..w {
                    next[*at as usize] = row << 8 | u32::from(c);
                    *at += 1;
                    row += 1;
                }
            }
            let (mut got, mut out, mut quads) = (!0u32, 0u64, 0u64);
            let (mut same, mut last) = (0, 256u32);
            let mut p = if n == 0 { 0 } else { origin };
            for _ in 0..n {
                let e = next[p];
                p = (e >> 8) as usize;
                let c = e & 255;
                let (times, byte) = if same == 4 {
                    quads += 1;
                    same = 0;
                    let r = (c, last);
                    last = 256;
                    r
                } else {
                    same = if c == last { same + 1 } else { 1 };
                    last = c;
                    (1, c)
                };
                for _ in 0..times {
                    got = got << 8 ^ crc_table[((got >> 24) ^ byte) as usize];
                }
                out += u64::from(times);
            }
            assert_eq!(!got, crc, "block {block}'s CRC");
            writeln!(o, "{block}\t{bits}\t{syms}\t{records}\t{n}\t{m}\t{strips}\t{quads}\t{out}").unwrap();
            block += 1;
        }
    }
}
