//! Independent, untimed count over the input. No offsets as input.
#![forbid(unsafe_code)]

use std::{env, fs};

const BLOCK: u64 = 0x3141_5926_5359;
const END: u64 = 0x1772_4538_5090;
const PIECE: usize = 65536;

struct Filters {
    // A 16-bit prefix at one of 32 displacements. Include end markers in the filter.
    enabled: Vec<bool>,
    possible: Vec<u32>,
    // Two candidate displacements per bit in each of five nibbles.
    nibble: [[u8; 16]; 5],
    signature: [[u8; 3]; 16],
}

impl Filters {
    fn new() -> Self {
        let mut f = Self {
            enabled: vec![false; 65536],
            possible: vec![0; 65536],
            nibble: [[0; 16]; 5],
            signature: [[0; 3]; 16],
        };
        for d in 1..=32 {
            let code = |mark: u64| (mark << d >> 32) as u16 as usize;
            f.enabled[code(BLOCK)] = true;
            f.enabled[code(END)] = true;
            f.possible[code(BLOCK)] |= 1 << (d - 1);
        }
        for i in 0..16 {
            let word = (BLOCK >> (16 - i)) as u32;
            let [_, a, b, c] = word.to_be_bytes();
            f.signature[i] = [a, b, c];
            for (j, x) in [a & 15, a >> 4, b & 15, b >> 4, c & 15]
                .into_iter()
                .enumerate()
            {
                f.nibble[j][x as usize] |= 1 << (i % 8);
            }
        }
        f
    }

    fn slow(&self, bytes: &[u8], q: usize, new: bool) -> bool {
        if !new {
            return self.enabled[usize::from(u16::from_be_bytes([bytes[q], bytes[q + 1]]))];
        }
        let [a, b, c] = [
            bytes[q] as usize,
            bytes[q + 1] as usize,
            bytes[q + 2] as usize,
        ];
        self.nibble[0][a & 15]
            & self.nibble[1][a >> 4]
            & self.nibble[2][b & 15]
            & self.nibble[3][b >> 4]
            & self.nibble[4][c & 15]
            != 0
    }

    fn confirm(&self, bytes: &[u8], q: usize, new: bool, piece: (usize, usize), r: &mut Counts) {
        let mut ds = if new {
            let mut ds = 0;
            for (i, pat) in self.signature.iter().enumerate() {
                if bytes[q..q + 3] == *pat {
                    ds |= 1 << (i + 7);
                }
            }
            ds
        } else {
            self.possible[usize::from(u16::from_be_bytes([bytes[q], bytes[q + 1]]))]
        };
        while ds != 0 {
            let d = (u32::BITS - ds.leading_zeros()) as usize;
            ds ^= 1 << (d - 1);
            r.matches += 1;
            let Some(bit) = (8 * q).checked_sub(d) else {
                continue;
            };
            let owner = (1 + bit / 32) * 4;
            if owner <= piece.0 || owner > piece.1 {
                r.foreign += 1;
                continue;
            }
            if bit + 48 > 8 * bytes.len() {
                continue;
            }
            let mut value = 0u64;
            for j in bit..bit + 48 {
                value = (value << 1) | u64::from((bytes[j / 8] >> (7 - (j % 8))) & 1);
            }
            if value == BLOCK {
                assert!(r.bits.last().is_none_or(|&prev| prev < bit));
                r.bits.push(bit);
            }
        }
    }

    fn stripe(&self, bytes: &[u8], begin: usize, end: usize, new: bool) -> Counts {
        let mut r = Counts::default();
        let len = bytes.len();
        for lo in (begin..end).step_by(PIECE) {
            let hi = (lo + PIECE).min(end);
            let (first, last, stride, limit) = if new {
                let last = (hi + 2).min((len - 3) / 2 * 2);
                (lo.max(2), last, 2, (last + 2).min(len - 2))
            } else {
                (lo + 4, hi, 4, (hi + 4).min(len))
            };
            let nwin = limit.saturating_sub(first) / 32;
            let tail = first + nwin * 32;
            let mut prev = None;
            r.windows += nwin;
            r.pieces += 1;
            for q in (first..=last).step_by(stride) {
                r.probes += 1;
                r.tail += usize::from(q >= tail);
                if !self.slow(bytes, q, new) {
                    continue;
                }
                r.slow += 1;
                if q < tail && prev != Some((q - first) / 32) {
                    prev = Some((q - first) / 32);
                    r.positive += 1;
                }
                self.confirm(bytes, q, new, (lo, hi), &mut r);
            }
        }
        r
    }
}

#[derive(Default)]
struct Counts {
    pieces: usize,
    probes: usize,
    windows: usize,
    positive: usize,
    tail: usize,
    slow: usize,
    matches: usize,
    foreign: usize,
    bits: Vec<usize>,
}

fn main() {
    let data = fs::read(env::args_os().nth(1).unwrap()).unwrap();
    let last = data.len().saturating_sub(2) / 4 * 4;
    let f = Filters::new();
    for workers in [1usize, 8, 10] {
        let width = last.div_ceil(4 * workers).max(1) * 4;
        for i in 0..workers {
            let lo = width * i;
            let hi = last.min(lo + width);
            for new in [false, true] {
                let r = f.stripe(&data, lo, hi, new);
                let filter = if new { "vector" } else { "scalar" };
                print!(
                    "{workers} {i} {filter} {lo} {hi} {} {} {} {} {} {} {} {} {}",
                    r.pieces,
                    r.probes,
                    r.windows,
                    r.positive,
                    r.tail,
                    r.slow,
                    r.matches,
                    r.foreign,
                    r.bits.len()
                );
                for bit in r.bits {
                    print!(" {bit}");
                }
                println!();
            }
        }
    }
}
