//! B and C as lanes with 64-bit registers: bits reversed in every byte, u32 roots of up to 3 symbols put in reversed order,
//! acc = pointer << 6 | bits used, give-back at a run's end by the symbols' lengths, C's marker, ring and scan.
use cfe::bz::{blocks, Block, Canon};
struct T { root: Vec<u32>, lens: Vec<u8>, long: Vec<u8>, codes: Vec<(u32, u8)> }
/// low byte = bits | count << 6; then the symbols. C: a root whose long codes have one length: count 1, byte 255, high half = further bits << 12 | place
fn table(l: &[u8], c: bool, alone: bool) -> T {
    let a = l.len(); let codes = Canon::new(l).codes(a); let mut one = vec![(0u16, 0u8); 1024]; let mut under = vec![vec![]; 1024];
    for (s, &(w, n)) in codes.iter().enumerate() { if n > 10 { under[(w >> (n - 10)) as usize].push(s); } else if s != a - 1 && s != 256 { for x in 0..1 << (10 - n) { one[(w << (10 - n) | x) as usize] = (s as u16, n); } } }
    let mut msb = vec![0u32; 1024]; let mut long: Vec<u8> = vec![];
    for i in 0..1024usize { let (mut used, mut k, mut e) = (0u32, 0u32, 0u32);
        while k < 3 { let (s, n) = one[(i << used) & 1023]; if n == 0 || used + n as u32 > 10 { break; } if c && alone && s == 255 && k > 0 { break; } used += n as u32; e |= (s as u32) << (8 * k); k += 1; if c && alone && s == 255 { break; } }
        if k > 0 { msb[i] = e << 8 | k << 6 | used; }
        if c && k == 1 && e == 255 { let u = long.len() as u32; long.push(255); msb[i] |= u << 16; }
        let v = &under[i]; if c && k == 0 && !v.is_empty() { let n = codes[v[0]].1; if v.len() == 1 << (n - 10) && v.iter().all(|&s| codes[s].1 == n && s != a - 1 && s != 256) { let u = long.len(); long.resize(u + v.len(), 0); for &s in v { let y = codes[s].0 & ((1 << (n - 10)) - 1); long[u + (y.reverse_bits() >> (42 - n as u32)) as usize] = s as u8; } assert!(long.len() < 4096); msb[i] = (u as u32) << 16 | ((n - 10) as u32) << 28 | 255 << 8 | 1 << 6 | n as u32; } } }
    let root = (0..1024u32).map(|i| msb[(i.reverse_bits() >> 22) as usize]).collect();
    T { root, lens: l.to_vec(), long, codes }
}
#[derive(Default, Debug)]
struct N { blocks: usize, syms: usize, looks: usize, slow: usize, marked: usize, wrong: usize, runs: usize }
fn lane(b: &Block, d: &[u8], c: bool, alone: bool, n: &mut N) {
    let ts: Vec<T> = b.lens.iter().map(|l| table(l, c, alone)).collect();
    let r: Vec<u8> = d[b.data_bit / 8..(b.end_bit / 8 + 1).min(d.len())].iter().map(|x| x.reverse_bits()).chain([0; 16]).collect();
    let load = |p: usize| u64::from_le_bytes(std::array::from_fn(|k| r.get(p + k).copied().unwrap_or(0)));
    let total = b.syms.len(); let mut out = vec![0u8; total + 8]; let mut p256 = vec![]; let mut ring = [0u32; 256];
    let mut bit = b.data_bit % 8; let (mut g, mut i) = (0usize, 0usize); let mut ended = false;
    while !ended { let t = &ts[b.sel[g] as usize]; let mut h = g; while h < b.sel.len() && b.sel[h] == b.sel[g] && !(c && h - g == 5) { h += 1; }
        let stop = 50 * h; let start = i; n.runs += 1;
        // reload at the exact bit
        let mut inp = bit / 8; let mut buf = load(inp) >> (bit % 8); let mut used = 7 + bit % 8; inp += 7; let mut out_ = |out: &mut Vec<u8>, k: usize, e: u32| for j in 0..3 { if k + j < out.len() { out[k + j] = (e >> (8 + 8 * j)) as u8; } };
        let mut k = 0;
        loop { let e = t.root[(buf & 1023) as usize]; n.looks += 1; if c { ring[i & 255] = buf as u32; }
            if e & 255 == 0 { // the slow path, from the exact bit
                n.slow += 1; let mut w = 0u32; let mut l = 0; let s = loop { w = w << 1 | (buf >> l & 1) as u32; l += 1; if let Some(s) = t.codes.iter().position(|&x| x == (w, l as u8)) { break s; } assert!(l < 20); };
                if s == t.lens.len() - 1 { ended = true; break; } if s == 256 { p256.push(i as u32); } out[i] = s.min(255) as u8; if s == 255 && c { ring[i & 255] = 0xFFFF_FFFF; } i += 1; buf >>= l; used += l; if s == 256 || c && out[i - 1] == 255 { ring[(i - 1) & 255] = u32::MAX; }
            } else { out_(&mut out, i, e); i += (e >> 6 & 3) as usize; buf >>= e & 63; used += (e & 63) as usize; }
            if i >= stop { break; }
            k += 1; if k % 4 == 0 || e & 255 == 0 { assert!(used < 64); buf |= load(inp) << (63 - used); inp += used / 8; used &= 7; }
        }
        let mut over = 0; while i > stop { i -= 1; over += t.lens[out[i] as usize] as usize; }
        bit = 8 * inp + used - 63 - over;
        if c { for q in start..i.min(total) { if out[q] == 255 && p256.last() != Some(&(q as u32)) && ring[q & 255] != u32::MAX { let y = ring[q & 255]; let e = t.root[(y & 1023) as usize]; let f = e >> 28; let at = (e >> 16 & 4095) as usize + (y >> 10 & ((1 << f) - 1)) as usize; n.marked += 1; if e >> 8 & 255 == 255 && at < t.long.len() { out[q] = t.long[at]; } } } }
        g = h; if ended { assert_eq!(i, total); } }
    n.blocks += 1; n.syms += total; let want: Vec<u32> = b.syms.iter().enumerate().filter(|x| *x.1 == 256).map(|x| x.0 as u32).collect(); assert_eq!(p256, want);
    n.wrong += (0..total).filter(|&q| out[q] as u16 != b.syms[q].min(255)).count();
}
fn made(rnd: &mut dyn FnMut(u64) -> u64) -> (Block, Vec<u8>) {
    let al = 258; let nt = 2 + rnd(5) as usize; let mut lens = vec![];
    for _ in 0..nt { let mut v = vec![1u8, 1]; let skew = rnd(3); while v.len() < al { let i = if skew == 0 { rnd(v.len() as u64) as usize } else { (rnd(v.len() as u64) as usize).max(rnd(v.len() as u64) as usize) }; if v[i] >= 20 { continue; } v[i] += 1; let q = v[i]; v.push(q); }
        for i in (1..al).rev() { v.swap(i, rnd(i as u64 + 1) as usize); } let short = (0..al).min_by_key(|&i| v[i]).unwrap(); if rnd(2) == 0 { v.swap(255, short); } lens.push(v); }
    let n = 500 + rnd(4000) as usize; let sel: Vec<u8> = (0..n / 50 + 1).map(|_| rnd(nt as u64) as u8).collect(); let codes: Vec<_> = lens.iter().map(|l| Canon::new(l).codes(al)).collect();
    let (mut syms, mut bits) = (vec![], vec![0u8; rnd(8) as usize]); let st = bits.len();
    for i in 0..=n { let c = &codes[sel[i / 50] as usize]; let s = if i == n { al - 1 } else { let u = rnd(1 << 20) as u32; c.iter().position(|&(w, l)| w == u >> (20 - l)).filter(|&s| s != al - 1).unwrap_or(0) }; let (w, l) = c[s]; for k in (0..l).rev() { bits.push((w >> k & 1) as u8); } if i < n { syms.push(s as u16); } }
    let end = bits.len(); let d = bits.chunks(8).map(|b| b.iter().enumerate().map(|(i, &x)| x << (7 - i)).sum()).collect(); (Block { seq: (0..=255).collect(), lens, sel, syms, data_bit: st, end_bit: end, ..Default::default() }, d)
}
fn main() { let a: Vec<String> = std::env::args().collect(); if a[1] == "made" { let mut x = 0x1357_9BDF_0246_8ACEu64; let mut rnd = move |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 9) % n }; let mut n = [N::default(), N::default(), N::default()]; for _ in 0..a[2].parse().unwrap() { let (b, d) = made(&mut rnd); lane(&b, &d, false, false, &mut n[0]); lane(&b, &d, true, false, &mut n[1]); lane(&b, &d, true, true, &mut n[2]); } println!("made: B, C as told, C with 255 alone {n:?}"); return; } let d = std::fs::read(&a[1]).unwrap(); let (lo, hi, by): (usize, usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let bs = blocks(&d); for (nm, c, alone) in [("B", false, false), ("C as told", true, false), ("C, 255 alone in its entry", true, true)] { let mut n = N::default(); for b in bs.iter().skip(lo).take(hi - lo).step_by(by) { lane(b, &d, c, alone, &mut n); } println!("{nm}: {n:?}"); } }
