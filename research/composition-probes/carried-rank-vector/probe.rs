//! carried-rank-vector probe (overlay only; see CONTRACT.md). Not a decoder.
use super::{ranks, Runs};
use crate::bits::Bits;
use crate::block::{self, CompactItem, CompactSymbols, ScanScratch, SymBuf};
use std::hint::black_box;
use std::time::Instant;

const ARMS: [&str; 9] = ["A", "C", "M", "CM", "A2", "T", "CT", "MT", "CMT"];

fn blocks(data: &[u8]) -> Vec<CompactSymbols> {
    let (mut v, mut sc, mut w) = (Vec::new(), ScanScratch::default(), 0u64);
    for (i, &x) in data.iter().enumerate() {
        w = w << 8 | u64::from(x);
        for s in (0..8).rev() {
            if w >> s & 0xffff_ffff_ffff == block::BLOCK_MAGIC && i >= 6 {
                let at = 8 * (i as u64 + 1) - s - 48;
                let r = block::read_item_compact_with_scratch(&mut Bits::at(data, at), 9, SymBuf::default(), &mut sc);
                if let Ok((CompactItem::Block(b), _)) = r {
                    v.push(b);
                }
            }
        }
    }
    v
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }
}

/// Every arm against `A`: the same decision, and where taken the same tables and buffer
fn check(b: &CompactSymbols, fill: u8) -> bool {
    let mut want = (Runs::default(), vec![fill; b.max_len + 16]);
    let w = ranks::raw_arm(0, b, &mut want.0, &mut want.1);
    for arm in 1..ARMS.len() {
        let mut got = (Runs::default(), vec![fill; b.max_len + 16]);
        let g = ranks::raw_arm(arm, b, &mut got.0, &mut got.1);
        assert_eq!(g, w, "{}", ARMS[arm]);
        // (a declined block may leave the buffer part-written, but the same way)
        assert!(got.1 == want.1, "{}: buffer", ARMS[arm]);
        assert!(w.is_none() || ranks::same(&got.0, &want.0), "{}: tables", ARMS[arm]);
    }
    w.is_some()
}

pub fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (rounds, damaged): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let limit: usize = a.get(4).map_or(usize::MAX, |x| x.parse().unwrap());
    assert!(crate::Kernels::detect().avx2 && std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("lzcnt"));
    let data = std::fs::read(&a[1]).unwrap();
    let all = blocks(&data[..data.len().min(limit)]);
    let narrow: Vec<&CompactSymbols> = all.iter().filter(|b| b.syms.pos256.is_empty() && !b.syms.bytes.is_empty()).collect();
    let finished = narrow.iter().filter(|b| check(b, 0xA5)).count();
    let (mut rng, mut ok) = (Rng(0x9E37_79B9_7F4A_7C15), 0);
    for i in 0..damaged {
        if narrow.is_empty() {
            break;
        }
        let src = narrow[rng.below(narrow.len())];
        let len = 1 + rng.below(src.syms.bytes.len().min(30_000));
        let from = rng.below(src.syms.bytes.len() - len + 1);
        let mut bytes = src.syms.bytes[from..from + len].to_vec();
        for _ in 0..rng.below(6) {
            let at = rng.below(len);
            bytes[at] = rng.below(256) as u8;
        }
        if i % 5 == 0 {
            // a streak of run digits, on both sides of the 22 the front takes
            let (at, k) = (rng.below(len), 1 + rng.below(30));
            for x in &mut bytes[at..(at + k).min(len)] {
                *x = rng.below(2) as u8;
            }
        }
        let b = CompactSymbols {
            crc: 0,
            orig_ptr: rng.below(if i % 3 == 0 { 900_000 } else { 30_000 }) as u32,
            seq_to_unseq: src.seq_to_unseq,
            syms: SymBuf { bytes, pos256: Vec::new() },
            eob: src.eob,
            max_len: if i % 4 == 0 { 1 + rng.below(100_000) } else { 900_000 },
        };
        ok += usize::from(check(&b, i as u8));
    }
    let (mut r, mut out) = (Runs::default(), Vec::new());
    let taken: Vec<&CompactSymbols> = narrow.iter().copied().filter(|b| ranks::try_arm(0, b, &mut r, &mut out).is_some()).collect();
    println!("blocks {} compared {} finished {finished} taken {} damaged {damaged} finished {ok}: exact", all.len(), narrow.len(), taken.len());
    if taken.is_empty() || rounds == 0 {
        return;
    }
    let lits: usize = taken.iter().map(|b| b.syms.bytes.iter().filter(|&&s| s > 1).count()).sum();
    // whole passes over the corpus, at least about 20 ms each
    let mut t = vec![Vec::new(); ARMS.len()];
    for round in 0..=rounds {
        for j in 0..ARMS.len() {
            let arm = (j + round) % ARMS.len();
            let at = Instant::now();
            for b in &taken {
                black_box(ranks::try_arm(arm, b, &mut r, &mut out));
            }
            if round > 0 {
                t[arm].push(at.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
    let med = |v: &[f64]| {
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    println!("literals {lits}");
    for (arm, name) in ARMS.iter().enumerate() {
        let ratio: Vec<f64> = t[arm].iter().zip(&t[0]).map(|(x, y)| x / y).collect();
        let (lo, hi) = ratio.iter().fold((9f64, 0f64), |(l, h), &x| (l.min(x), h.max(x)));
        let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        println!(
            "{name:3} {:8.3} ms {:.3} ns/lit  /A median {:.4} [{lo:.4}, {hi:.4}]  minima {:.4}",
            med(&t[arm]), med(&t[arm]) * 1e6 / lits as f64, med(&ratio), min(&t[arm]) / min(&t[0]),
        );
    }
}
