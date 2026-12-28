//! usage: probe SEED FROM TO [kind] [levels]     the lane and the shipped reader on every candidate of the generator's cases
#![allow(dead_code)]
mod cases;
mod gen;
use cases::*;
use gen::*;
use std::sync::atomic::Ordering::Relaxed;

/// A header of any form that the format allows, or nearly, and bits at random behind it
fn raw(rng: &mut Rng) -> Vec<u8> {
    let mut b = Bits::default();
    b.put(0x425a_6839, 32);
    for _ in 0..rng.below(8) {
        b.put(1, 1);
    }
    b.put48(MAGIC);
    b.put(rng.next(), 32);
    b.put(rng.below(100_000) as u64, 25);
    let n = rng.pick(&[1, 2, 3, 16, 60, 128, 200, 254, 255, rng.clone().range(1, 256)]);
    let mut has = [false; 256];
    let mut k = 0;
    while k < n {
        let i = rng.below(256);
        k += usize::from(!has[i]);
        has[i] = true;
    }
    let rows: Vec<u64> = (0..16).map(|r| (0..16).fold(0, |v, i| v << 1 | u64::from(has[16 * r + i]))).collect();
    let mut all = rows.iter().fold(0u64, |v, &r| v << 1 | u64::from(r != 0));
    if rng.one_in(10) {
        all = 0xffff; // rows without a byte
        b.put(all, 16);
        rows.iter().for_each(|&r| b.put(r, 16));
    } else {
        b.put(all, 16);
        rows.iter().filter(|&&r| r != 0).for_each(|&r| b.put(r, 16));
    }
    let tables = rng.range(2, 6);
    let sels = match rng.below(4) {
        0 => rng.range(1, 5),
        1 => rng.range(1, 32_767),
        2 => rng.range(17_990, 18_010),
        _ => rng.range(1, 400),
    };
    b.put(tables as u64, 3);
    b.put(sels as u64, 15);
    let stay = rng.pick(&[1, 2, 10, 1000]);
    let far = rng.pick(&[0, 0, 100_000, 5000]);
    for _ in 0..sels {
        let j = if rng.one_in(stay) { rng.below(tables) } else { 0 };
        let j = if far > 0 && rng.one_in(far) { tables } else { j };
        b.put((1 << j) - 1, j as u32);
        b.put(0, 1);
    }
    let alpha = n + 2;
    for _ in 0..tables {
        let lo = rng.range(1, 20);
        let hi = rng.range(lo, 20);
        let few = rng.range(1, 20);
        let kind = rng.below(6);
        let freq: Vec<u32> = (0..alpha).map(|_| 1 << rng.below(14)).collect();
        let good = huffman(&freq, 20);
        let mut l: Vec<u8> = (0..alpha)
            .map(|s| match kind {
                0 => rng.range(lo, hi) as u8,
                1 => lo as u8,
                2 => if rng.one_in(few) { rng.range(1, 20) as u8 } else { good[s] },
                3 => (good[s] + rng.below(2) as u8).min(20),
                4 => (good[s] + u8::from(rng.one_in(few))).min(20),
                _ => good[s],
            })
            .collect();
        if rng.one_in(3) {
            // a late end
            l[alpha - 1] = rng.range(8, 20) as u8;
        }
        let mut now = i32::from(l[0]);
        b.put(now as u64, 5);
        for &x in &l {
            let x = i32::from(x);
            if rng.one_in(300) {
                let up = now < 20;
                b.put(if up { 0b1011 } else { 0b1110 }, 4);
            }
            while now != x {
                b.put(if now < x { 0b10 } else { 0b11 }, 2);
                now += (x - now).signum();
            }
            b.put(0, 1);
        }
    }
    let bits = rng.pick(&[0, 10, 100, 1000, 20_000, 200_000, 1_000_000]);
    for _ in 0..rng.below(bits / 32 + 2) {
        b.put(rng.next(), 32);
    }
    b.close(0);
    b.d
}

fn raws(seed: u64, from: u64, to: u64) {
    let mut p = ::probe::placed::contiguous::Probe::default();
    let mut bad = 0;
    for i in from..to {
        let mut rng = Rng::new(seed << 40 ^ i.wrapping_mul(0x9e37_79b9_97f4_a7c1));
        let d = raw(&mut rng);
        let Some(&bit) = find(&d).first() else { continue };
        let dirt = rng.below(16) as u8;
        let level = rng.pick(&[1, 1, 2, 9]);
        let end = d.len() as u64 * 8;
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.check(&d, bit, end, level, dirt)));
        if let Ok(None) = got {
            continue;
        }
        bad += 1;
        println!("RAW {i} dirt {dirt} level {level}: {got:?}");
        if got.is_err() {
            p = Default::default();
        }
    }
    println!("{} raw blocks, read by both {}, by neither {}, fronts by both {}, by neither {}; {bad} not alike", to - from, p.counts[0], p.counts[1], p.counts[2], p.counts[3]);
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<u64>().unwrap();
    if a.get(3).is_some_and(|x| x == "raw") {
        return raws(n(0), n(1), n(2));
    }
    QUICK.store(true, Relaxed);
    SMALL.store(std::env::var_os("SMALL").is_some(), Relaxed);
    let mut p = ::probe::placed::contiguous::Probe::default();
    let kind = a.get(3).map_or("any", |x| x);
    let levels = a.get(4).map_or("1", |x| x).as_bytes();
    let (mut blocks, mut bad, mut unsound) = (0u64, 0, 0u64);
    for i in n(1)..n(2) {
        let c = case(n(0), i, kind, levels, &[]);
        let at = find(&c.d);
        let mut rng = Rng::new(n(0) ^ i << 24 ^ 0x77);
        let mut level = 9;
        for (j, &bit) in at.iter().enumerate() {
            let until = at.get(j + 1).copied().unwrap_or(c.d.len() as u64 * 8);
            let b = (bit / 8) as usize;
            if bit % 8 == 0 && b >= 4 && c.d[b - 4..b].starts_with(b"BZh") && (b'1'..=b'9').contains(&c.d[b - 1]) {
                level = u32::from(c.d[b - 1] - b'0');
            }
            let dirt = match rng.below(4) {
                0 => rng.below(16) as u8,
                1 => 8,
                _ => 0,
            };
            blocks += 1;
            let before = p.counts[1];
            let l = if rng.one_in(30) { rng.range(1, 9) as u32 } else { level };
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.check(&c.d, bit, until, l, dirt)));
            unsound += p.counts[1] - before;
            match got {
                Ok(None) => {}
                Ok(Some(what)) => {
                    bad += 1;
                    println!("CASE {i} block {j} dirt {dirt} level {l}: {what}\n  {}", c.what);
                }
                Err(_) => {
                    bad += 1;
                    println!("CASE {i} block {j} dirt {dirt} level {l}: a panic\n  {}", c.what);
                    p = Default::default();
                }
            }
        }
    }
    println!("{} cases, {blocks} blocks, read by both {}, by neither {}, fronts by both {}, by neither {}; {bad} not alike", n(2) - n(1), p.counts[0], p.counts[1], p.counts[2], p.counts[3]);
    #[cfg(join_census)]
    for (what, n) in ::probe::join_census::take() {
        println!("census {n:>8} {what}");
    }
}
