//! The algebra of the group-synchronous lanes, run as plain arithmetic and compared with the slow reader:
//! every block of a file, or random codebooks. Nothing here is a kernel.
use cfe::bz::{blocks, Canon};
const R: u32 = 10; const N: usize = 5; const G: usize = 5; const L: usize = 4;
const S: usize = 50 * G; const NB: usize = S / N;
const NONE: u16 = 63;
struct Tree { root: Vec<u16>, long: Vec<u8>, lens: Vec<u8>, codes: Vec<(u32, u8)>, whole: bool }
/// one symbol an entry, least significant bit first, by doubling: 2^l entries hold every code of up to l bits
fn tree(lens: &[u8]) -> Option<Tree> {
    let kraft: u64 = lens.iter().map(|&l| 1u64 << (20 - l)).sum();
    if kraft > 1 << 20 { return None; }
    let a = lens.len();
    let mut perm: Vec<Vec<u16>> = vec![vec![]; 21];
    for (s, &l) in lens.iter().enumerate() { perm[l as usize].push(s as u16); }
    let mut root = vec![NONE; 1 << R];
    let mut code = 0u32; // the next code, in l bits
    for l in 1..=R {
        code <<= 1;
        if l > 1 { let (x, y) = root.split_at_mut(1 << (l - 1)); y[..1 << (l - 1)].copy_from_slice(x); }
        for &s in &perm[l as usize] {
            let at = (code.reverse_bits() >> (32 - l)) as usize;
            root[at] = if s as usize == a - 1 { NONE } else if s == 256 { l as u16 | 0xC0 } else { l as u16 | s << 8 };
            code += 1;
        }
    }
    // long codes: a root all of whose codes have one length gets that length and its symbols' place
    let codes = Canon::new(lens).codes(a);
    let mut under: std::collections::BTreeMap<u32, Vec<usize>> = Default::default();
    for (s, &(c, l)) in codes.iter().enumerate() { if l as u32 > R { under.entry(c >> (l as u32 - R)).or_default().push(s); } }
    let mut long = vec![];
    for (w, v) in under {
        let l = codes[v[0]].1 as u32;
        if v.iter().any(|&s| codes[s].1 as u32 != l || s == a - 1 || s == 256) || v.len() != 1 << (l - R) { continue; }
        assert!(long.len() % 2 == 0 && long.len() < 512);
        let u = long.len();
        long.resize(u + v.len(), 0);
        for &s in &v { let y = (codes[s].0 & ((1 << (l - R)) - 1)).reverse_bits() >> (32 - (l - R)); long[u + y as usize] = s as u8; }
        root[(w.reverse_bits() >> (32 - R)) as usize] = l as u16 | 0x80 | ((u / 2) as u16) << 8;
    }
    Some(Tree { root, long, lens: lens.to_vec(), codes, whole: true })
}
struct Lane<'a> { d: &'a [u8], trees: &'a [Tree], sel: &'a [u8], buf: u64, inp: usize, stage: [u16; S + N], log: [u64; NB + 1], out: Vec<u8>, p256: Vec<u32>, live: bool, end: usize, bad: bool, events: usize, fixed: usize }
impl Lane<'_> {
    fn load(&self, at: usize) -> u64 { let mut b = [0u8; 8]; for k in 0..8 { b[k] = *self.d.get(at + k).unwrap_or(&0); } u64::from_le_bytes(b) | 1 << 63 }
    /// the table of symbol i of the block: none past the last selector
    fn tab(&self, i: usize) -> Option<&Tree> { self.sel.get(i / 50).map(|&t| &self.trees[t as usize]) }
    fn look(&self, t: Option<&Tree>, buf: u64) -> u16 { t.map_or(NONE, |t| t.root[(buf & ((1 << R) - 1)) as usize]) }
    /// the symbol at a bit, by the code's definition
    fn slow(&self, t: &Tree, bit: usize) -> Option<(usize, usize)> {
        let get = |k: usize| (*self.d.get((bit + k) / 8).unwrap_or(&0) >> ((bit + k) % 8) & 1) as u32;
        let mut c = 0; for l in 1..=20 { c = c << 1 | get(l - 1); if let Some(s) = t.codes.iter().position(|&x| x == (c, l as u8)) { return Some((s, l)); } } let _ = &t.lens; None
    }
}
fn decode(ls: &mut [Lane]) {
    let mut g = 0; // the group all lanes are at
    for x in ls.iter_mut() { x.stage[N - 1] = 0; }
    while ls.iter().any(|x| x.live) {
        let first = 50 * g;
        for b in 0..NB { for x in ls.iter_mut() { if !x.live { continue; }
            let i = first + b * N; let q = N + b * N;
            for j in 0..N - 1 { let e = x.look(x.tab(i + j), x.buf); x.buf >>= e & 63; x.stage[q + j] = e; }
            let e = x.look(x.tab(i + N - 1), x.buf);
            let c = x.buf.leading_zeros() as usize;
            if c <= 63 - R as usize {
                x.inp += c / 8; x.buf = x.load(x.inp) >> (c % 8);
                x.log[b + 1] = x.buf; x.buf >>= e & 63; x.stage[q + N - 1] = e;
            } else {
                // by hand from the last refill: the last symbol of the batch before, and this batch
                x.events += 1;
                let mut bit = x.inp * 8 + x.log[b].leading_zeros() as usize;
                let from = if i == 0 { 0 } else { i - 1 };
                let mut k = from;
                while k < i + N {
                    if k + 1 == i + N { x.inp = bit / 8; x.buf = x.load(x.inp) >> (bit % 8); x.log[b + 1] = x.buf; }
                    let Some(t) = x.tab(k) else { x.live = false; x.bad = true; x.end = k; break };
                    let Some((s, l)) = x.slow(t, bit) else { x.live = false; x.bad = true; x.end = k; break };
                    if s + 1 == t.lens.len() { x.live = false; x.end = k; break; }
                    let keep = x.stage[N + k - first] ;
                    // (the entry before the batch stands already, and is marked if it was to be fixed: it had its bits)
                    let e = if s == 256 { l as u16 | 0xC0 } else { l as u16 | (s as u16) << 8 };
                    x.stage[N + k - first] = if k < i && keep & 63 != 63 { keep } else { e };
                    bit += l; k += 1;
                }
                if x.live { let e = x.stage[q + N - 1]; x.buf >>= e & 63; }
            }
        } }
        // the strip's end
        for x in ls.iter_mut() {
            if x.end < first { x.out.truncate(x.end); continue; }
            let n = if x.end == usize::MAX { S } else { x.end - first };
            // (the last symbol of the strip before may have been settled only now)
            if first > 0 { let e = x.stage[N - 1]; if e & 0x80 == 0 && x.out[first - 1] as u16 != e >> 8 { x.out[first - 1] = (e >> 8) as u8; } if e & 0xC0 == 0xC0 && x.p256.last() != Some(&(first as u32 - 1)) { x.out[first - 1] = 0; x.p256.push(first as u32 - 1); } }
            for j in 0..n {
                let e = x.stage[N + j]; let mut s = (e >> 8) as u8;
                if e & 0x80 != 0 && e & 63 != 63 {
                    if e & 0x40 != 0 { s = 0; x.p256.push((first + j) as u32); } else {
                        x.fixed += 1;
                        let (b1, r1) = ((j + 1) / N, (j + 1) % N);
                        let sum: u32 = (0..r1).map(|k| (x.stage[N + b1 * N - 1 + k] & 63) as u32).sum();
                        let y = x.log[b1] >> sum >> R;
                        let l = (e & 63) as u32;
                        let t = x.tab(first + j).unwrap();
                        s = t.long[2 * (e >> 8) as usize + (y & ((1 << (l - R)) - 1)) as usize];
                    }
                }
                x.out.push(s);
            }
            x.stage[N - 1] = x.stage[S + N - 1]; x.log[0] = x.log[NB];
            // entries the next strip has not written yet
            for k in N..S + N { x.stage[k] = 0; }
        }
        g += G;
    }
}
struct Job { d: Vec<u8>, bit: usize, end_bit: usize, lens: Vec<Vec<u8>>, sel: Vec<u8>, syms: Vec<u16> }
fn check(js: &[Job]) -> (usize, usize, usize, usize) {
    let mut tot = (0, 0, 0, 0);
    let tr: Vec<Option<Vec<Tree>>> = js.iter().map(|j| j.lens.iter().map(|l| tree(l)).collect()).collect();
    let mut ls: Vec<Lane> = vec![];
    let mut of = vec![];
    for (j, t) in js.iter().zip(&tr) { let Some(t) = t else { continue };
        let inp = j.bit / 8;
        let mut x = Lane { d: &j.d, trees: t, sel: &j.sel, buf: 0, inp, stage: [0; S + N], log: [0; NB + 1], out: vec![], p256: vec![], live: true, end: usize::MAX, bad: false, events: 0, fixed: 0 };
        x.buf = x.load(inp) >> (j.bit % 8); x.log[0] = x.buf; let _ = t.iter().all(|t| t.whole);
        ls.push(x); of.push(j);
    }
    decode(&mut ls);
    for (x, j) in ls.iter().zip(&of) {
        assert!(!x.bad, "bad at {}", x.end);
        assert_eq!(x.out.len(), j.syms.len());
        let p: Vec<u32> = j.syms.iter().enumerate().filter(|(_, &s)| s == 256).map(|(i, _)| i as u32).collect();
        assert_eq!(x.p256, p);
        for (i, (&a, &b)) in x.out.iter().zip(&j.syms).enumerate() { assert!(a as u16 == b || b == 256 && a == 0, "symbol {i}: {a} for {b}"); }
        let _ = j.end_bit;
        tot.0 += 1; tot.1 += x.out.len(); tot.2 += x.events; tot.3 += x.fixed;
    }
    tot
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[2] == "random" {
        let mut z = 0x1234567890ABCDEFu64; let mut rnd = move |n: u64| { z ^= z << 13; z ^= z >> 7; z ^= z << 17; (z >> 11) % n };
        let rounds: usize = a[3].parse().unwrap(); let mut t = (0, 0, 0, 0); let mut kinds = [0usize; 4];
        for _ in 0..rounds {
            let mut js = vec![];
            for _ in 0..L {
                let al = [3, 4, 20, 100, 257, 258][rnd(6) as usize];
                let nt = 2 + rnd(5) as usize;
                let mut lens = vec![];
                for _ in 0..nt {
                    // split the unit interval at random until there are enough leaves; some leaves are then dropped or lengthened
                    let skew = rnd(4); let mut v = vec![1u8, 1];
                    while v.len() < al { let i = match skew { 0 => rnd(v.len() as u64) as usize, 1 => v.len() - 1, 2 => { let m = *v.iter().min().unwrap(); v.iter().position(|&x| x == m).unwrap() } _ => (rnd(v.len() as u64) as usize).max(rnd(v.len() as u64) as usize) }; if v[i] >= 20 { let m = *v.iter().min().unwrap(); let i = v.iter().position(|&x| x == m).unwrap(); v[i] += 1; let q = v[i]; v.push(q); } else { v[i] += 1; let q = v[i]; v.push(q); } }
                    let k = rnd(3); kinds[k as usize] += 1;
                    if k == 1 { for x in v.iter_mut() { if rnd(8) == 0 && *x < 20 { *x += 1; } } } // incomplete
                    if k == 2 { let add = rnd(9) as u8; for x in v.iter_mut() { *x = (*x + add).min(20); } }
                    for i in (1..v.len()).rev() { v.swap(i, rnd(i as u64 + 1) as usize); }
                    lens.push(v);
                }
                let ok = lens.iter().all(|l| l.iter().map(|&l| 1u64 << (20 - l)).sum::<u64>() <= 1 << 20);
                if !ok { kinds[3] += 1; continue; }
                let n = rnd(3000) as usize; let flat = rnd(2) == 0;
                let sel: Vec<u8> = (0..n / 50 + 1).map(|_| rnd(nt as u64) as u8).collect();
                let codes: Vec<_> = lens.iter().map(|l| Canon::new(l).codes(al)).collect();
                let mut syms = vec![]; let mut bits: Vec<u8> = vec![0; rnd(8) as usize]; let start = bits.len();
                for i in 0..=n {
                    let c = &codes[sel[i / 50] as usize];
                    let s = if i == n { al - 1 } else if flat { rnd(al as u64 - 1) as usize } else { let u = rnd(1 << 20) as u32; c.iter().position(|&(c, l)| c == u >> (20 - l)).filter(|&s| s != al - 1).unwrap_or(rnd(al as u64 - 1) as usize) };
                    let (w, l) = c[s]; for k in (0..l).rev() { bits.push((w >> k & 1) as u8); }
                    if i < n { syms.push(s as u16); }
                }
                let end_bit = bits.len();
                let d = bits.chunks(8).map(|b| b.iter().enumerate().map(|(i, &x)| x << i).sum()).collect(); // least significant first
                js.push(Job { d, bit: start, end_bit, lens, sel, syms });
            }
            let q = check(&js); t = (t.0 + q.0, t.1 + q.1, t.2 + q.2, t.3 + q.3);
        }
        println!("random: {} blocks, {} symbols the same; {} events, {} fixed; codebooks whole {}, incomplete {}, lengthened {}; refused {}", t.0, t.1, t.2, t.3, kinds[0], kinds[1], kinds[2], kinds[3]);
        return;
    }
    let d = std::fs::read(&a[1]).unwrap();
    let (lo, hi, by): (usize, usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let bs = blocks(&d);
    let pick: Vec<_> = bs.iter().enumerate().filter(|(i, _)| *i >= lo && *i < hi && i % by == 0).map(|x| x.1).collect();
    let mut t = (0, 0, 0, 0);
    for c in pick.chunks(L) {
        let js: Vec<Job> = c.iter().map(|b| { let from = b.data_bit / 8; let to = (b.end_bit / 8 + 1).min(d.len());
            Job { d: d[from..to].iter().map(|x| x.reverse_bits()).collect(), bit: b.data_bit % 8, end_bit: b.end_bit - 8 * from, lens: b.lens.clone(), sel: b.sel.clone(), syms: b.syms.clone() } }).collect();
        let q = check(&js); t = (t.0 + q.0, t.1 + q.1, t.2 + q.2, t.3 + q.3);
    }
    println!("{}: {} blocks, {} symbols the same; {} events ({:.3}%), {} fixed ({:.2}%)", a[1], t.0, t.1, t.2, 100. * t.2 as f64 / t.1 as f64, t.3, 100. * t.3 as f64 / t.1 as f64);
}
