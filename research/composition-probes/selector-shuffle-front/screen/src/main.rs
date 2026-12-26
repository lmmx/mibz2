//! See ../CONTRACT.md. `verify DIR`, `bench DIR ROUNDS`, `once ARM FILE` (for Callgrind).
#![allow(dead_code)]
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    BadBlockMagic,
    Randomised,
    BadOrigPtr,
    NoSymbols,
    BadGroups,
    BadSelectors,
    BadSelector,
    BadCodeLength,
    BadHuffmanCode,
    SelectorOverrun,
    Truncated,
}

#[path = "../../../../../src/bits.rs"]
pub mod bits;
#[path = "../../../../../src/huff.rs"]
mod huff;
mod reference {
    use super::{bits, huff, ErrorKind};
    mod block {
        include!(concat!(env!("OUT_DIR"), "/ref_block.rs"));
    }
    pub(crate) use block::*;
}
mod cand {
    use super::{bits, huff, ErrorKind};
    mod block {
        include!(concat!(env!("OUT_DIR"), "/cand_block.rs"));
    }
    pub(crate) use block::*;
}
mod toggle {
    use super::{bits, huff, ErrorKind};
    mod block {
        include!(concat!(env!("OUT_DIR"), "/toggle_block.rs"));
    }
    pub(crate) use block::*;
}
static GROUPS_FOR_AVX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(6);
use bits::{Bits, Reg};

struct Block {
    at: u64,
    sel: u64,
    n_groups: usize,
    n_sel: usize,
    level: u32,
}

/// Every block of a (possibly multi-stream) file, by the reference reader
fn blocks(data: &[u8]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut byte = 0usize;
    let mut sc = reference::ScanScratch::default();
    while data.len() > byte + 4 && &data[byte..byte + 3] == b"BZh" {
        let level = (data[byte + 3] - b'0') as u32;
        let mut br = Bits::at(data, byte as u64 * 8 + 32);
        loop {
            let at = br.parts().1.bit_pos();
            let mut h = Bits::at(data, at + 48 + 32 + 1 + 24);
            let used = h.bits(16);
            for _ in 0..used.count_ones() {
                h.bits(16);
            }
            let n_groups = h.bits(3) as usize;
            let n_sel = h.bits(15) as usize;
            let sel = h.parts().1.bit_pos();
            match reference::read_item_compact_with_scratch(
                &mut br,
                level,
                Default::default(),
                &mut sc,
            ) {
                Ok((reference::CompactItem::Block(_), _)) => out.push(Block {
                    at,
                    sel,
                    n_groups,
                    n_sel,
                    level,
                }),
                Ok(_) => break,
                Err((e, _)) => panic!("{e:?}"),
            }
        }
        byte = br.parts().1.bit_pos().div_ceil(8) as usize;
    }
    out
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const MAX: usize = 18002;
struct SelBufs {
    a: Box<[(u8, u16); MAX]>,
    b: Box<[u32; MAX + 4]>,
}
impl SelBufs {
    fn new() -> Self {
        Self {
            a: vec![(0, 0); MAX].try_into().ok().unwrap(),
            b: vec![0; MAX + 4].try_into().ok().unwrap(),
        }
    }
}

fn reg_at(data: &[u8], bit: u64) -> Reg {
    Bits::at(data, bit).parts().1
}

/// Both selector readers from the same bit: same outcome, end bit, groups used and runs
fn same_selectors(data: &[u8], bit: u64, n_groups: usize, n_sel: usize, t: &mut SelBufs) -> bool {
    let (mut ra, mut rb) = (reg_at(data, bit), reg_at(data, bit));
    let x = reference::read_selectors(&mut ra, data, n_groups, n_sel, &mut t.a);
    let y = cand::read_selectors(&mut rb, data, n_groups, n_sel, &mut t.b);
    assert_eq!(
        ra.bit_pos(),
        rb.bit_pos(),
        "end bit, {n_groups} groups, {n_sel} selectors"
    );
    match (&x, &y) {
        (Ok((n, used)), Ok((m, vsed))) => {
            assert_eq!((n, used), (m, vsed));
            for (i, &(g, c)) in t.a[..*n].iter().enumerate() {
                assert_eq!(
                    (1u32 << g, c as u32),
                    (t.b[i] & 0xffff, (t.b[i + 1] >> 16) - (t.b[i] >> 16))
                );
            }
            true
        }
        (Err(e), Err(f)) => {
            assert_eq!(e, f);
            false
        }
        _ => panic!("{x:?} against {y:?}"),
    }
}

/// Both whole readers from the same bit: same item or error, symbols and end bit
fn same_item(
    data: &[u8],
    at: u64,
    level: u32,
    sa: &mut reference::ScanScratch,
    sb: &mut cand::ScanScratch,
) -> bool {
    let (mut a, mut b) = (Bits::at(data, at), Bits::at(data, at));
    let x = reference::read_item_compact_with_scratch(&mut a, level, Default::default(), sa);
    let y = cand::read_item_compact_with_scratch(&mut b, level, Default::default(), sb);
    assert_eq!(a.parts().1.bit_pos(), b.parts().1.bit_pos());
    match (x, y) {
        (Ok((reference::CompactItem::Block(x), _)), Ok((cand::CompactItem::Block(y), _))) => {
            assert!(x.syms.bytes == y.syms.bytes && x.syms.pos256 == y.syms.pos256);
            assert_eq!(
                (x.crc, x.orig_ptr, x.eob, x.max_len, x.seq_to_unseq),
                (y.crc, y.orig_ptr, y.eob, y.max_len, y.seq_to_unseq)
            );
            true
        }
        (Ok((reference::CompactItem::End(x), _)), Ok((cand::CompactItem::End(y), _))) => {
            assert_eq!(x, y);
            true
        }
        (Err((x, p)), Err((y, q))) => {
            assert_eq!(x, y);
            assert!(p.bytes == q.bytes && p.pos256 == q.pos256);
            false
        }
        _ => panic!("one reader failed"),
    }
}

fn verify(files: &[(String, Vec<u8>)]) {
    let (mut sa, mut sb) = (
        reference::ScanScratch::default(),
        cand::ScanScratch::default(),
    );
    let mut t = SelBufs::new();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for (name, data) in files {
        let bs = blocks(data);
        let (mut cuts, mut bad, mut hits) = (0, 0, 0);
        for (i, b) in bs.iter().enumerate() {
            assert!(same_item(data, b.at, b.level, &mut sa, &mut sb));
            assert!(same_selectors(data, b.sel, b.n_groups, b.n_sel, &mut t));
            // every cut inside the selectors on some blocks, and a little past them
            if i % 29 < 2 {
                let from = (b.sel / 8) as usize;
                for end in from..(from + b.n_sel / 2 + 40).min(data.len()) {
                    same_selectors(&data[..end], b.sel, b.n_groups, b.n_sel, &mut t);
                    cuts += 1;
                }
                for end in (from..data.len()).step_by(977).take(60) {
                    same_item(&data[..end], b.at, b.level, &mut sa, &mut sb);
                    cuts += 1;
                }
            }
            // corrupted: a few bytes of the header and first symbols
            if i % 7 == 0 {
                let from = (b.at / 8) as usize;
                let to = (from + 400_000).min(data.len());
                let mut copy = data[from..to].to_vec();
                for _ in 0..12 {
                    let at = 14 + rng.below(3000.min(copy.len() as u64 - 14)) as usize;
                    let old = copy[at];
                    copy[at] ^= 1 << rng.below(8);
                    hits += same_item(&copy, b.at % 8, b.level, &mut sa, &mut sb) as usize;
                    copy[at] = old;
                    bad += 1;
                }
            }
        }
        println!("{name}: {} blocks same, {cuts} cuts same, {bad} corruptions same ({hits} still decode)", bs.len());
    }
    // random selector streams of every bias, group count and length, and every list state:
    // near the input's end and far from it
    let (mut ok, mut err) = (0, 0);
    for case in 0..60_000 {
        let p_one = 1 + rng.below(13);
        let n_sel = 1 + match case % 4 {
            0 => rng.below(80),
            1 => rng.below(3000),
            2 => rng.below(400),
            _ => {
                if case % 64 == 3 {
                    rng.below(32767)
                } else {
                    rng.below(700)
                }
            }
        } as usize;
        let len = 1 + if case % 3 == 0 {
            rng.below(n_sel as u64 + 30) as usize
        } else {
            n_sel + 64
        };
        let data: Vec<u8> = (0..len)
            .map(|_| {
                // no 6 ones together, mostly, or a long list never gets read
                let mut b = (0..8).fold(0u8, |b, _| (b << 1) | (rng.below(16) < p_one) as u8);
                if rng.below(500) != 0 {
                    b &= !0x24
                }
                b
            })
            .collect();
        let g = if case % 2 == 0 {
            6
        } else {
            2 + rng.below(5) as usize
        };
        if same_selectors(&data, rng.below(8), g, n_sel, &mut t) {
            ok += 1
        } else {
            err += 1
        }
    }
    println!("random selector streams: {ok} read, {err} refused, all the same");
}

fn med(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn bench(files: &[(String, Vec<u8>)], rounds: usize) {
    for (name, data) in files {
        let bs = blocks(data);
        let (mut sa, mut sb) = (
            reference::ScanScratch::default(),
            cand::ScanScratch::default(),
        );
        let mut t = SelBufs::new();
        let (mut buf_a, mut buf_b) = (reference::SymBuf::default(), cand::SymBuf::default());
        // [paid even, paid odd, selectors alone] by arm (ref, cand, ref again) and round
        let mut ms = vec![[[0f64; 3]; 3]; rounds + 1];
        let reps = (3_000_000 / data.len()).clamp(1, 40);
        for (round, m) in ms.iter_mut().enumerate() {
            for k in 0..3 {
                let arm = (round + k) % 3;
                for _ in 0..reps {
                    for (i, b) in bs.iter().enumerate() {
                        let mut br = Bits::at(data, b.at);
                        let t0 = Instant::now();
                        if arm == 1 {
                            let Ok((cand::CompactItem::Block(c), _)) =
                                cand::read_item_compact_with_scratch(
                                    &mut br, b.level, buf_b, &mut sb,
                                )
                            else {
                                panic!()
                            };
                            m[arm][i & 1] += t0.elapsed().as_secs_f64();
                            buf_b = c.syms;
                        } else {
                            let Ok((reference::CompactItem::Block(c), _)) =
                                reference::read_item_compact_with_scratch(
                                    &mut br, b.level, buf_a, &mut sa,
                                )
                            else {
                                panic!()
                            };
                            m[arm][i & 1] += t0.elapsed().as_secs_f64();
                            buf_a = c.syms;
                        }
                    }
                }
                for _ in 0..reps {
                    let t0 = Instant::now();
                    for b in &bs {
                        let mut r = reg_at(data, b.sel);
                        if arm == 1 {
                            black_box(cand::read_selectors(
                                &mut r, data, b.n_groups, b.n_sel, &mut t.b,
                            ))
                            .unwrap();
                        } else {
                            black_box(reference::read_selectors(
                                &mut r, data, b.n_groups, b.n_sel, &mut t.a,
                            ))
                            .unwrap();
                        }
                    }
                    m[arm][2] += t0.elapsed().as_secs_f64();
                }
            }
        }
        let ms = &ms[1..];
        for (j, what) in ["paid even", "paid odd", "selectors"].iter().enumerate() {
            if bs.len() == 1 && j == 1 {
                continue;
            }
            let mut base: Vec<f64> = ms
                .iter()
                .map(|m| (m[0][j] + m[2][j]) / 2.0 * 1e3 / reps as f64)
                .collect();
            let mut c: Vec<f64> = ms
                .iter()
                .map(|m| 2.0 * m[1][j] / (m[0][j] + m[2][j]))
                .collect();
            let mut aa: Vec<f64> = ms.iter().map(|m| m[2][j] / m[0][j]).collect();
            let wins = c.iter().filter(|x| **x < 1.0).count();
            let (b, r) = (med(&mut base), med(&mut c));
            println!("{name:14} {what:10} ref {b:9.4} ms  cand/ref {r:.4} [{:.4}, {:.4}] {wins}/{rounds}  A/A {:.4}", c[rounds / 5], c[rounds - 1 - rounds / 5], med(&mut aa));
        }
    }
}

/// Where a paid gain comes from: ref, the candidate's run list with the scalar reader, and with
/// the vector reader (the last two one binary code path apart)
fn split(files: &[(String, Vec<u8>)], rounds: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    for (name, data) in files {
        let bs = blocks(data);
        let (mut sa, mut sb) = (
            reference::ScanScratch::default(),
            toggle::ScanScratch::default(),
        );
        let (mut buf_a, mut buf_b) = (reference::SymBuf::default(), toggle::SymBuf::default());
        let reps = (3_000_000 / data.len()).clamp(1, 40);
        let mut ms = vec![[0f64; 3]; rounds + 1];
        for (round, m) in ms.iter_mut().enumerate() {
            for k in 0..3 {
                let arm = (round + k) % 3;
                GROUPS_FOR_AVX.store(if arm == 2 { 6 } else { 9 }, Relaxed);
                for _ in 0..reps {
                    for b in &bs {
                        let mut br = Bits::at(data, b.at);
                        let t0 = Instant::now();
                        if arm > 0 {
                            let Ok((toggle::CompactItem::Block(c), _)) =
                                toggle::read_item_compact_with_scratch(
                                    &mut br, b.level, buf_b, &mut sb,
                                )
                            else {
                                panic!()
                            };
                            m[arm] += t0.elapsed().as_secs_f64();
                            buf_b = c.syms;
                        } else {
                            let Ok((reference::CompactItem::Block(c), _)) =
                                reference::read_item_compact_with_scratch(
                                    &mut br, b.level, buf_a, &mut sa,
                                )
                            else {
                                panic!()
                            };
                            m[arm] += t0.elapsed().as_secs_f64();
                            buf_a = c.syms;
                        }
                    }
                }
            }
        }
        let r =
            |i: usize, j: usize| med(&mut ms[1..].iter().map(|m| m[i] / m[j]).collect::<Vec<_>>());
        println!(
            "{name:14} list-only/ref {:.4}  full/list-only {:.4}  full/ref {:.4}",
            r(1, 0),
            r(2, 1),
            r(2, 0)
        );
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let load = |d: &str| {
        let mut v: Vec<_> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "bz2"))
            .collect();
        v.sort();
        v.iter()
            .map(|p| {
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(p).unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    match a[1].as_str() {
        "verify" => verify(&load(&a[2])),
        "bench" => bench(&load(&a[2]), a[3].parse().unwrap()),
        "split" => split(&load(&a[2]), a[3].parse().unwrap()),
        "once" => {
            let data = std::fs::read(&a[3]).unwrap();
            let mut t = SelBufs::new();
            for b in &blocks(&data) {
                let mut r = reg_at(&data, b.sel);
                if a[2] == "cand" {
                    black_box(cand::read_selectors(
                        &mut r, &data, b.n_groups, b.n_sel, &mut t.b,
                    ))
                    .unwrap();
                } else {
                    black_box(reference::read_selectors(
                        &mut r, &data, b.n_groups, b.n_sel, &mut t.a,
                    ))
                    .unwrap();
                }
            }
        }
        _ => panic!(),
    }
}
