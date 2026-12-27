//! count FILE LIST NAME: for every full block (3,200 symbols and more) of FILE by batches of 2,048 symbols: what the one-lane loop does and what the
//! dense front does. A line a batch: NAME block batch symbols lookups idle(found again) runends odd16 odd17 late(odd not in place 4) literals deep32 deep64 deep96 inner chunk strips
//! rows kept. And a line `B` a block.
use cfe_lanes::head::{read, TABLES};
use cfe_lanes::tree::Tree;
use mibz2::cfe::Syms;
const B: usize = 2048;
#[derive(Default, Clone, Copy)]
struct Row { looks: u32, idle: u32, ends: u32, odd: u32, odd17: u32, quads: u32, lit: u32, d32: u32, d64: u32, d96: u32, inner: u32, chunk: u32, strips: u32, rows: u32, kept: u32, given: u32 }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let mut b = cfe_tables_with_lanes::Quick::default();
    let mut trees: Vec<Tree> = (0..=TABLES).map(|_| Tree::default()).collect();
    let mut list = vec![];
    for (n, l) in std::fs::read_to_string(&a[1]).unwrap().lines().enumerate() {
        let c: Vec<u64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        let (level, bit) = (c[1] as u32, c[2]);
        if c[3] < 3200 { continue; }
        let h = unsafe { read(&d, bit, level, &mut list, (&mut trees[..]).try_into().unwrap(), &mut b) }.unwrap();
        let s = Syms::read(&d, bit, level).unwrap();
        let y = s.bytes();
        let m = y.len();
        let mut rows = vec![Row::default(); m / B + 1];
        // ---- the lookup loop
        let peek = |at: u64| -> u32 { let p = (at / 8) as usize; let w = (0..4).fold(0u32, |v, k| v << 8 | u32::from(d.get(p + k).copied().unwrap_or(0))); w << (at & 7) >> 12 };
        let (mut at, mut pos, mut run) = (h.bit, 0usize, 0usize);
        let mut t = (list[0] as u32 as usize) / cfe_lanes::tree::TREE;
        let mut stop = (list[0] >> 32) as usize;
        'block: loop {
            rows[(pos / B).min(m / B)].quads += 1;
            let mut still = false;
            for _ in 0..4 {
                let r = &mut rows[(pos / B).min(m / B)];
                r.looks += 1;
                let e = trees[t].root[(peek(at) >> 10) as usize];
                let (l, k) = (e & 63, (e >> 6 & 3) as usize);
                still = e & 255 == 0;
                if still { r.idle += 1; continue; }
                at += u64::from(l);
                pos += k;
                if pos >= stop {
                    r.ends += 1;
                    for j in 0..pos - stop { at -= u64::from(trees[t].len[(e >> (8 * (k - j)) & 255) as usize]); r.given += 1; }
                    pos = stop;
                    run += 1;
                    let x = list[run];
                    t = x as u32 as usize / cfe_lanes::tree::TREE;
                    stop += (x >> 32) as usize;
                }
            }
            if still {
                let Some((sy, l)) = trees[t].walk(peek(at)) else { panic!("bad") };
                if sy as usize == h.alpha - 1 { break 'block; }
                let r = &mut rows[(pos / B).min(m / B)];
                r.odd += 1; r.odd17 += u32::from(l >= 17);
                at += u64::from(l);
                pos += 1;
                if pos == stop {
                    r.ends += 1;
                    run += 1;
                    let x = list[run];
                    t = x as u32 as usize / cfe_lanes::tree::TREE;
                    stop += (x >> 32) as usize;
                }
            }
        }
        assert_eq!(pos, m);
        // ---- the front
        let mut mtf: Vec<u8> = s.seq().to_vec();
        let mut place = [0u32; 256]; // retained ranks in the byte's chunk
        let mut i = 0;
        let mut kept = 0u32;
        let w = |i: usize| { let mut j = i; let mut w = 0u32; while j < m && y[j] < 2 { w += (1 + u32::from(y[j])) << (j - i); j += 1; } (w, j) };
        let (w0, j) = w(0);
        i += j;
        rows[0].rows += w0;
        if w0 <= 16 { place[mtf[0] as usize] = w0; kept += w0; }
        while i < m {
            let r = &mut rows[i / B];
            let k = y[i] as usize - 1;
            r.lit += 1; r.d32 += u32::from(k >= 32); r.d64 += u32::from(k >= 64); r.d96 += u32::from(k >= 96);
            let c = mtf.remove(k); mtf.insert(0, c);
            let (x, j) = w(i + 1);
            let x = x + 1;
            r.rows += x;
            if x > 16 { r.strips += 1; } else {
                r.kept += x; kept += x;
                let p = &mut place[c as usize];
                let (u, v) = (*p + 15, *p + 15 + x);
                if u >> 8 != v >> 8 { if v >= 1024 { if k < 32 { r.chunk += 1; } *p = *p + x - 1008; } else { if k < 32 { r.inner += 1; } *p += x; } } else { *p += x; }
            }
            i = j;
        }
        let _ = kept;
        let taken = s.admits();
        let mut z = Row::default();
        for (k, r) in rows.iter().enumerate() {
            let v = [r.looks, r.idle, r.ends, r.odd, r.odd17, r.quads, r.lit, r.d32, r.d64, r.d96, r.inner, r.chunk, r.strips, r.rows, r.kept, r.given];
            println!("{} {n} {k} {} {}", a[2], (m - k * B).min(B), v.map(|x| x.to_string()).join(" "));
            z.looks += r.looks; z.idle += r.idle; z.ends += r.ends; z.odd += r.odd; z.odd17 += r.odd17; z.quads += r.quads; z.lit += r.lit; z.d32 += r.d32; z.d64 += r.d64; z.d96 += r.d96;
            z.inner += r.inner; z.chunk += r.chunk; z.strips += r.strips; z.rows += r.rows; z.kept += r.kept; z.given += r.given;
        }
        println!("B {} {n} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}", a[2], taken, bit, s.max_len(), m, z.looks, z.idle, z.ends, z.odd, z.odd17, z.quads, z.lit, z.d32, z.d64, z.d96, z.inner, z.chunk, z.strips, z.rows, z.kept);
    }
}
