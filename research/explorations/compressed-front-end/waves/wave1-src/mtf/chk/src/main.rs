//! Correctness and counts only (nothing here is timed).
use cfe_sim::predict::Predictor;
use std::arch::x86_64::*;

#[derive(Default)]
struct Slots { cur: [u32; 32] }

/// The slot register: value = position + 1 of each of 32 slots. Real AVX2, checked against the list.
struct Lru { p: __m256i, name: [u8; 32], tail: Vec<u8> }
impl Lru {
    #[target_feature(enable = "avx2,bmi1")]
    unsafe fn new(l: &[u8]) -> Lru {
        let mut v = [0u8; 32];
        for i in 0..32 { v[i] = i as u8 + 1; }
        let mut name = [0; 32];
        name.copy_from_slice(&l[..32]);
        Lru { p: _mm256_loadu_si256(v.as_ptr().cast()), name, tail: l[32..].to_vec() }
    }
    /// s = rank + 1; returns (slot, far)
    #[target_feature(enable = "avx2,bmi1")]
    unsafe fn step(&mut self, s: u8) -> (usize, bool) {
        let b = _mm256_set1_epi8(s as i8);
        let e = _mm256_cmpeq_epi8(self.p, b);
        let m = _mm256_movemask_epi8(e) as u32;
        if m != 0 {
            let z = _mm256_andnot_si256(e, self.p);
            self.p = _mm256_sub_epi8(z, _mm256_cmpgt_epi8(b, z));
            (m.trailing_zeros() as usize, false)
        } else {
            // far: the slot at position 31 is given to the incoming byte
            assert!(s >= 33);
            let b = _mm256_set1_epi8(32);
            let e = _mm256_cmpeq_epi8(self.p, b);
            let a = (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
            let z = _mm256_andnot_si256(e, self.p);
            self.p = _mm256_sub_epi8(z, _mm256_cmpgt_epi8(b, z));
            let x = self.tail.remove(s as usize - 33);
            self.tail.insert(0, self.name[a]);
            self.name[a] = x;
            (a, true)
        }
    }
}

fn full(b: &cfe::bz::Block) -> Vec<u8> {
    let mut l = b.seq.clone();
    let mut have = [false; 256];
    for &x in &l { have[x as usize] = true; }
    for x in 0..=255u8 { if !have[x as usize] { l.push(x); } }
    l
}

fn main() {
    let f = std::env::args().nth(1).unwrap();
    let d = std::fs::read(f).unwrap();
    let bl = cfe::bz::blocks(&d);
    let mut blocks = 0u64;
    let (mut lits, mut far, mut farmiss, mut g8, mut g8miss) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut pf = Predictor::default();
    let mut pg = Predictor::default();
    let mut reuse = [0u64; 9]; // <=8,16,32,64,128,256,512,more,first
    let (mut strips, mut big5, mut words, mut stripw) = (0u64, 0u64, 0u64, [0u64; 9]);
    let mut maxsym = 0u16;
    let (mut nroom, mut nbatch, mut rows64, mut grows) = (0u64, 0u64, 0u64, 0u64);
    let mut rowhist = [0u64; 12];
    let (mut win16, mut win16far, mut win16f2) = (0u64, 0u64, 0u64);
    let mut farper = [0u64; 65];
    for b in bl.iter().filter(|b| b.syms.len() > 65_000) {
        blocks += 1;
        maxsym = maxsym.max(*b.syms.iter().max().unwrap());
        let l0 = full(b);
        // reference: (byte, width, s) of each literal, the opening run apart
        let mut list = l0.clone();
        let mut r: Vec<(u8, u64, u8, usize)> = Vec::new();
        let (mut k, mut open) = (0, 0u64);
        for (j, &s) in b.syms.iter().enumerate() {
            if s > 1 {
                let c = list.remove(s as usize - 1);
                list.insert(0, c);
                r.push((c, 1, s as u8, j));
                k = 0;
            } else {
                match r.last_mut() { Some(l) => l.1 += (1 + s as u64) << k, None => open += (1 + s as u64) << k }
                k += 1;
            }
        }
        lits += r.len() as u64;
        // A: slots
        let mut q = unsafe { Lru::new(&l0) };
        let mut nf = Vec::new();
        for x in &r {
            let (a, fr) = unsafe { q.step(x.2) };
            assert_eq!(q.name[a], x.0);
            far += fr as u64;
            nf.push(fr);
            farmiss += !pf.branch(0x40_1000, 0x40_2000, fr) as u64;
            pf.direct(0x40_1040, 0x40_0f00);
        }
        for w in nf.chunks(8) {
            let t = w.iter().any(|x| *x);
            g8 += t as u64;
            g8miss += !pg.branch(0x40_1000, 0x40_2000, t) as u64;
            pg.direct(0x40_1040, 0x40_0f00);
        }
        for w in nf.chunks(64) { farper[w.iter().filter(|x| **x).count()] += 1; }
        // reuse distance in literals
        let mut last = [usize::MAX; 256];
        for (i, x) in r.iter().enumerate() {
            let c = x.0 as usize;
            let h = if last[c] == usize::MAX { 8 } else { match i - last[c] { 0..=8 => 0, 9..=16 => 1, 17..=32 => 2, 33..=64 => 3, 65..=128 => 4, 129..=256 => 5, 257..=512 => 6, _ => 7 } };
            reuse[h] += 1;
            last[c] = i;
        }
        // B: widths by the vector recurrences, in u8 arithmetic, at every symbol place
        let n = b.syms.len();
        let mut s: Vec<u8> = b.syms.iter().map(|&x| x as u8).collect();
        s.extend([255u8; 64]); // past the end: a literal
        let v: Vec<u8> = s.iter().map(|&x| if x < 2 { x + 1 } else { 0 }).collect();
        let g = |a: &Vec<u8>, i: usize| a.get(i).copied().unwrap_or(0);
        let u: Vec<u8> = (0..s.len()).map(|i| if v[i] > 0 { v[i] + 2 * g(&v, i + 1) } else { 0 }).collect();
        let mut dense: Vec<(u8, u8)> = Vec::new();
        let mut places = Vec::new();
        for j in 0..n {
            let u1 = u[j + 1];
            let mut w = u1.wrapping_add(if u1 > 2 { u[j + 3] << 2 } else { 0 });
            w = w.wrapping_add(if w > 14 { v[j + 5] } else { 0 });
            let w = if w < 16 { w + 1 } else { 0 };
            if s[j] > 1 { dense.push((s[j], w)); places.push(j); }
        }
        assert_eq!(dense.len(), r.len());
        for (x, y) in dense.iter().zip(&r) {
            assert_eq!(x.0, y.2);
            assert_eq!(x.1 as u64, if y.1 <= 16 { y.1 } else { 0 });
        }
        for w in dense.chunks(64) { rows64 += w.iter().map(|x| x.1 as u64).sum::<u64>(); nbatch += 1;
            let t = w.iter().map(|x| x.1 as u64).sum::<u64>(); rowhist[(t / 50).min(11) as usize] += 1; }
        for w in s[..n].chunks(64) { let _ = w; words += 1; }
        let mut per = vec![0usize; n / 64 + 1];
        for (x, y) in dense.iter().zip(&places) { if x.1 == 0 { strips += 1; per[y / 64] += 1; } }
        for x in &per { stripw[(*x).min(8)] += 1; big5 += (*x > 4) as u64; }
        // appends with zero-width strips on slots and a log; every queue and every strip's count checked
        let mut q = unsafe { Lru::new(&l0) };
        let mut by = [0u32; 256]; // saved cursors (here a cursor is the queue's length)
        by[l0[0] as usize] += if open > 0 && open <= 16 { open as u32 } else { 0 };
        let mut sl = Slots::default();
        for a in 0..32 { sl.cur[a] = by[q.name[a] as usize]; }
        let mut want = [0u32; 256];
        want[l0[0] as usize] = sl.cur[0];
        let mut room = [0i64; 256];
        for (i, (x, y)) in dense.iter().zip(&r).enumerate() {
            if i % 64 == 0 {
                let t: i64 = dense[i..(i + 64).min(dense.len())].iter().map(|x| x.1 as i64).sum();
                for a in 0..32 { let c = q.name[a] as usize; if room[c] < t && want[c] > 0 { nroom += 1; room[c] = 1008; grows += 1; } }
            }
            let before = q.name;
            let (a, fr) = unsafe { q.step(x.0) };
            if fr { by[before[a] as usize] = sl.cur[a]; sl.cur[a] = by[q.name[a] as usize]; }
            sl.cur[a] += x.1 as u32;
            let log = sl.cur[a];
            if x.1 == 0 { assert_eq!(log, want[y.0 as usize]); } else { want[y.0 as usize] += y.1 as u32; }
            room[y.0 as usize] -= x.1 as i64;
            assert_eq!(log, want[y.0 as usize]);
        }
        // trace law on windows of 16: the address -1-p, no case for a repeat
        let mut list = l0.clone();
        for w in r.chunks(16) {
            let mut a: Vec<u8> = list.iter().rev().copied().collect();
            let base = a.len() as i64;
            let mut deep = 0;
            for i in 0..w.len() {
                let mut p = w[i].2 as i64 - 1;
                for u in (0..i).rev() { if p <= w[u].2 as i64 - 1 { p -= 1; } }
                let c = a[(base - 1 - p) as usize];
                assert_eq!(c, w[i].0);
                deep += (p >= 32) as u64;
                a.push(c);
            }
            win16 += 1; win16far += (deep > 0) as u64; win16f2 += (deep > 1) as u64;
            for x in w { let at = list.iter().position(|c| *c == x.0).unwrap(); let c = list.remove(at); list.insert(0, c); }
        }
    }
    let l = lits as f64; let bb = blocks as f64;
    println!("blocks {blocks} literals {:.0} max symbol {maxsym}", l / bb);
    println!("far (rank>=32) {:.1} a block, mispredicted {:.1} a block; groups of 8 with one {:.2}% mispredicted {:.1} a block", far as f64 / bb, farmiss as f64 / bb, 800.0 * g8 as f64 / l, g8miss as f64 / bb);
    println!("far in 64 literals: {}", farper.iter().take(12).enumerate().map(|(i, x)| format!("{i}:{:.1}%", 6400.0 * *x as f64 / l)).collect::<Vec<_>>().join(" "));
    println!("reuse distance <=8 16 32 64 128 256 512 more first: {}", reuse.iter().map(|x| format!("{:.1}%", 100.0 * *x as f64 / l)).collect::<Vec<_>>().join(" "));
    println!("strips {:.0} a block; strips in a 64-symbol word {:?}; words with >4: {:.1} a block of {:.0}", strips as f64 / bb, stripw.map(|x| (1000.0 * x as f64 / words as f64).round() / 10.0), big5 as f64 / bb, words as f64 / bb);
    println!("rows in 64 literals mean {:.1}, by 50s {:?}; early chunk closes {:.0} a block (room {nroom})", rows64 as f64 / nbatch as f64, rowhist.map(|x| (1000.0 * x as f64 / nbatch as f64).round() / 10.0), grows as f64 / bb);
    println!("windows of 16: {:.0} a block, with a start position >= 32 {:.1}%, two or more {:.1}%", win16 as f64 / bb, 100.0 * win16far as f64 / win16 as f64, 100.0 * win16f2 as f64 / win16 as f64);
}
