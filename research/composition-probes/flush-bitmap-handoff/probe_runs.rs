//! flush-bitmap-handoff probe (overlay only; see CONTRACT.md). Not a decoder.
use super::*;
use crate::bits::Bits;
use crate::block::{self, CompactItem, CompactSymbols, FlushBits, Null, ScanScratch, SymBuf};
use std::hint::black_box;
use std::time::Instant;

mod supplied;

/// A block's runs: the opening one, then `rank << 8 | width` a literal (width 0: next of `wide`)
#[derive(Default, Clone)]
pub(crate) struct Shape {
    pub open: u32,
    pub pairs: Vec<u16>,
    pub wide: Vec<u32>,
}

fn shape(bytes: &[u8]) -> Shape {
    let mut sh = Shape::default();
    let (mut run, mut wt) = (0u32, 1u32);
    let mut cur: Option<u8> = None;
    let mut close = |cur: Option<u8>, run: u32| match cur {
        None => sh.open = run,
        Some(s) if run + 1 < 256 => sh.pairs.push(u16::from(s) << 8 | (run + 1) as u16),
        Some(s) => {
            sh.pairs.push(u16::from(s) << 8);
            sh.wide.push(run + 1);
        }
    };
    for &s in bytes {
        if s <= 1 {
            run += (u32::from(s) + 1) * wt;
            wt <<= 1;
        } else {
            close(cur, run);
            (cur, run, wt) = (Some(s), 0, 1);
        }
    }
    close(cur, run);
    sh
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Ranks,
    Records,
    Column,
}

struct Blk {
    bit: u64,
    b: CompactSymbols,
    lit: Vec<u64>,
    one: Vec<u64>,
    sh: Shape,
    class: Class,
}

fn read(br: &mut Bits, level: u32, syms: SymBuf, sc: &mut ScanScratch) -> Result<CompactSymbols, (ErrorKind, SymBuf)> {
    match block::read_item_compact_with_scratch(br, level, syms, sc)? {
        (CompactItem::Block(b), _) => Ok(b),
        (CompactItem::End(_), s) => Err((ErrorKind::BadBlockMagic, s.unwrap_or_default())),
    }
}

/// Pass 1 by its definition
fn bitmaps(bytes: &[u8]) -> (Vec<u64>, Vec<u64>) {
    let n = bytes.len() / 64 + 3;
    let (mut l, mut o) = (vec![0u64; n], vec![0u64; n]);
    for (i, &s) in bytes.iter().enumerate() {
        l[i / 64] |= u64::from(s > 1) << (i % 64);
        o[i / 64] |= u64::from(s != 0) << (i % 64);
    }
    o[bytes.len() / 64] |= 1 << (bytes.len() % 64);
    (l, o)
}

/// Production's read against the flush's: symbols, side list, end bit, error, bitmaps
fn agree(data: &[u8], bit: u64, level: u32, sc: &mut ScanScratch, f: &mut FlushBits) -> bool {
    let (mut p, mut q) = (Bits::at(data, bit), Bits::at(data, bit));
    let a = read(&mut p, level, SymBuf::default(), sc);
    let b = block::read_flush(&mut q, level, f, sc);
    assert_eq!(p.bit_pos(), q.bit_pos());
    match (a, b) {
        (Ok(a), Ok(b)) => {
            assert!(a.syms == b.syms && a.crc == b.crc && a.orig_ptr == b.orig_ptr);
            let (l, o) = bitmaps(&a.syms.bytes);
            assert!(f.lit == l && f.one == o);
            f.syms = b.syms;
            true
        }
        (Err((a, _)), Err(b)) => {
            assert_eq!(a, b);
            false
        }
        (a, b) => panic!("{} {}", a.is_ok(), b.is_ok()),
    }
}

fn damaged(data: &[u8], blks: &[Blk], level: u32) {
    let (mut sc, mut f) = (ScanScratch::default(), FlushBits::default());
    let (mut ok, mut bad) = (0, 0);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = |k: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) % k
    };
    for i in 0..6000u64 {
        let k = next(blks.len() as u64) as usize;
        let from = (blks[k].bit / 8) as usize;
        let to = blks.get(k + 1).map_or(data.len(), |n| (n.bit / 8) as usize + 1).max(from + 1);
        let mut d = data[from..to].to_vec();
        if i % 3 == 0 {
            d.truncate(1 + next(d.len() as u64) as usize);
        } else {
            for _ in 0..1 + next(3) {
                let at = next(d.len() as u64) as usize;
                d[at] ^= 1 << next(8);
            }
        }
        if agree(&d, blks[k].bit % 8, level, &mut sc, &mut f) { ok += 1 } else { bad += 1 }
    }
    println!("# damaged: 6000 cases agree ({ok} still read, {bad} refused)");
}

const ARMS: [&str; 10] = ["R", "RF", "RC", "RP", "S", "SF", "H", "HF", "HN", "W"];

pub fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let rounds: usize = a[2].parse().unwrap();
    let level = u32::from(data[3] - b'0');
    let k = Kernels::detect();
    assert!(front_fast(k));
    let (mut sc, mut f) = (ScanScratch::default(), FlushBits::default());
    let (mut r, mut r2) = (Runs::default(), Runs::default());
    let (mut out, mut out2) = (Vec::new(), Vec::new());
    let mut blks = Vec::new();
    for bit in crate::pooled::par_fused::candidates(&data, 1).unwrap() {
        if !agree(&data, bit, level, &mut sc, &mut f) {
            continue;
        }
        let b = read(&mut Bits::at(&data, bit), level, SymBuf::default(), &mut sc).unwrap_or_else(|_| panic!());
        let sh = shape(&b.syms.bytes);
        let class = if b.max_len >= 65_536 && ranks::try_front(&b, &mut r, &mut out, k).is_some() {
            r2.lit.clone_from(&f.lit);
            r2.one.clone_from(&f.one);
            assert!(ranks::try_supplied(&b, &mut r2, &mut out2, k).is_some() && ranks::same(&r, &r2, &out, &out2));
            let mut r3 = Runs::default();
            assert!(ranks::try_pairs(&b, &mut r3, &mut out2, k, &sh).is_some() && ranks::same(&r, &r3, &out, &out2));
            Class::Ranks
        } else if takes_runs_compact(&b) && b.syms.pos256.is_empty() {
            Class::Records
        } else {
            Class::Column
        };
        if class != Class::Column {
            let n = front_compact(&b, &mut r, k).unwrap();
            r2.lit.clone_from(&f.lit);
            r2.one.clone_from(&f.one);
            // SAFETY: `front_fast`
            assert_eq!(unsafe { supplied::front_u8_supplied(&b, &b.syms.bytes, &mut r2) }, Some(n));
            assert!(r.runs == r2.runs && r.counts == r2.counts && r.trusted == r2.trusted);
        }
        blks.push(Blk { bit, lit: f.lit.clone(), one: f.one.clone(), sh, class, b });
    }
    let of = |c| blks.iter().filter(|b| b.class == c).count();
    println!("# {}: exact on {} blocks: {} front-ranks, {} other records, {} column",
        a[1].rsplit('/').next().unwrap(), blks.len(), of(Class::Ranks), of(Class::Records), of(Class::Column));
    damaged(&data, &blks, level);

    let mut syms = SymBuf::default();
    let (mut hot, mut hot_sh) = (CompactSymbols { syms: SymBuf::default(), ..blks[0].b }, Shape::default());
    let mut worker: crate::Scratch<crate::open::OpenCells> = Default::default();
    let mut outbuf: Vec<u8> = Vec::new();
    let mut t = vec![vec![vec![0f64; rounds + 1]; ARMS.len()]; 3];
    for round in 0..=rounds {
        for j in 0..ARMS.len() {
            let ai = (j + round) % ARMS.len();
            let arm = ARMS[ai];
            for x in &blks {
                let on = match arm {
                    "R" | "RF" | "RC" | "RP" => x.class == Class::Ranks,
                    "S" | "SF" => x.class != Class::Column,
                    _ => true,
                };
                if !on {
                    continue;
                }
                if arm == "RC" || arm == "RP" {
                    let mut s = std::mem::take(&mut hot.syms);
                    s.bytes.clear();
                    s.bytes.extend_from_slice(&x.b.syms.bytes);
                    hot = CompactSymbols { syms: s, ..x.b };
                    if arm == "RC" {
                        r.lit.clone_from(&x.lit);
                        r.one.clone_from(&x.one);
                    } else {
                        hot_sh.clone_from(&x.sh);
                    }
                }
                let mut br = Bits::at(&data, x.bit);
                let t0 = Instant::now();
                match arm {
                    "R" | "S" | "H" => {
                        let b = read(&mut br, level, std::mem::take(&mut syms), &mut sc).unwrap_or_else(|_| panic!());
                        match arm {
                            "R" => { black_box(ranks::try_front(&b, &mut r, &mut out, k).unwrap()); }
                            "S" => { black_box(front_compact(&b, &mut r, k).unwrap()); }
                            _ => {}
                        }
                        syms = b.syms;
                    }
                    "RF" | "SF" | "HF" => {
                        std::mem::swap(&mut f.lit, &mut r.lit);
                        std::mem::swap(&mut f.one, &mut r.one);
                        let b = block::read_flush(&mut br, level, &mut f, &mut sc).unwrap();
                        std::mem::swap(&mut f.lit, &mut r.lit);
                        std::mem::swap(&mut f.one, &mut r.one);
                        match arm {
                            "RF" => { black_box(ranks::try_supplied(&b, &mut r, &mut out, k).unwrap()); }
                            // SAFETY: `front_fast`
                            "SF" => { black_box(unsafe { supplied::front_u8_supplied(&b, &b.syms.bytes, &mut r) }.unwrap()); }
                            _ => {}
                        }
                        f.syms = b.syms;
                    }
                    "RC" | "RP" | "HN" => {
                        black_box(block::probe_read(&mut br, level, &mut Null(0), &mut sc).unwrap().crc);
                        match arm {
                            "RC" => { black_box(ranks::try_supplied(black_box(&hot), &mut r, &mut out, k).unwrap()); }
                            "RP" => { black_box(ranks::try_pairs(&hot, &mut r, &mut out, k, black_box(&hot_sh)).unwrap()); }
                            _ => {}
                        }
                    }
                    _ => {
                        let mut b = read(&mut br, level, std::mem::take(&mut syms), &mut sc).unwrap_or_else(|_| panic!());
                        let give = std::mem::take(&mut outbuf);
                        outbuf = crate::decode_owned(&mut b, k, &mut worker, |_, s| { syms = s; give }).unwrap();
                        if syms.bytes.capacity() == 0 {
                            syms = std::mem::take(&mut b.syms);
                        }
                    }
                }
                t[x.class as usize][ai][round] += t0.elapsed().as_nanos() as f64 / 1e6;
                black_box(br.bit_pos());
            }
        }
    }
    let med = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); v[v.len() / 2] };
    println!("class\tarm\tmedian_ms\tagainst\tpaired\tmin\tmax\twins\tsaving_%_of_W");
    for (c, name) in ["ranks", "records", "column"].iter().enumerate() {
        for (ai, arm) in ARMS.iter().enumerate() {
            let base = match *arm { "R" | "RF" | "RC" | "RP" => 0, "S" | "SF" => 4, _ => 6 };
            let (v, b, w) = (&t[c][ai][1..], &t[c][base][1..], &t[c][ARMS.len() - 1][1..]);
            if v.iter().all(|&x| x == 0.) {
                continue;
            }
            let q: Vec<f64> = v.iter().zip(b).map(|(x, y)| x / y).collect();
            let s: Vec<f64> = (0..rounds).map(|i| 100. * (b[i] - v[i]) / w[i]).collect();
            println!("{name}\t{arm}\t{:.3}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}/{rounds}\t{:.2}", med(v.to_vec()), ARMS[base],
                med(q.clone()), q.iter().cloned().fold(f64::MAX, f64::min), q.iter().cloned().fold(0., f64::max),
                q.iter().filter(|&&x| x < 1.).count(), med(s));
        }
    }
}
