// census: second-tier elimination by splicing thin runs in the finished link table
use cen::bz;
use std::collections::HashMap;
struct Tab { next: Vec<u32>, code: Vec<u32>, len: Vec<u32>, root: usize, strips: usize, bands: usize }
fn build(runs: &[(u8,u32)], p: usize, limit: u32) -> Tab {
    let n: usize = runs.iter().map(|r| r.1 as usize).sum();
    let mut l = vec![0u8; n]; let mut keep = vec![false; n]; let mut runid = vec![0u32; n];
    let mut x = 0; let mut strips = 0;
    for (i,&(c,w)) in runs.iter().enumerate() {
        let w = w as usize;
        l[x..x+w].fill(c); runid[x..x+w].fill(i as u32);
        if w as u32 <= limit { keep[x..x+w].fill(true) } else { strips += 1; }
        x += w;
    }
    keep[p] = true;
    let mut cnt = [0usize; 257]; for &c in &l { cnt[c as usize + 1] += 1; } for a in 0..256 { cnt[a+1] += cnt[a]; }
    let mut tt = vec![0u32; n]; let mut w = cnt;
    for (i,&c) in l.iter().enumerate() { tt[w[c as usize]] = i as u32; w[c as usize] += 1; }
    let mut rank = vec![u32::MAX; n]; let mut m = 0; let mut rows = Vec::new();
    for i in 0..n { if keep[i] { rank[i] = m; m += 1; rows.push(i as u32); } }
    let m = m as usize;
    let (mut next, mut code, mut len) = (vec![0u32; m], vec![0u32; m], Vec::new());
    let mut prev = (u64::MAX, 0u32, 0u8, 0u32, 0u32); // hash, final y, byte
    for r in 0..m {
        let mut y = rows[r]; let mut h = 1469598103934665603u64; let mut k = 0u32;
        let lp; 
        loop {
            let q = tt[y as usize]; k += 1;
            if keep[q as usize] { lp = (q, y); break; }
            h = (h ^ runid[q as usize] as u64).wrapping_mul(1099511628211).rotate_left(23);
            y = q;
        }
        let c = l[lp.0 as usize];
        next[r] = rank[lp.0 as usize];
        // same band: same strips, last F row consecutive, same byte, row adjacent
        let same = r > 0 && prev.0 == h && prev.1 + 1 == lp.1 && prev.2 == c && prev.3 + 1 == rows[r] && prev.4 == k;
        if !same { len.push(k); }
        code[r] = len.len() as u32 - 1;
        prev = (h, lp.1, c, rows[r], k);
    }
    Tab { next, code, bands: len.len(), len, root: rank[p] as usize, strips }
}
#[derive(Default, Clone, Debug)]
struct S { m: usize, strips: usize, bands: usize, hops0: usize, long0: usize, hops: usize, long: usize, splices: usize, srows: usize, vec8: usize, codes: usize, segs: usize, nonuni: usize, toolong: usize, dedup: usize, near: usize }
fn walk(t: &Tab) -> (usize, usize, usize) {
    let mut x = t.root; let (mut h, mut lg, mut n) = (0,0,0);
    loop { let c = t.code[x] as usize; let l = t.len[c]; h += 1; n += l as usize; if l > 16 { lg += 1; } x = t.next[x] as usize; if x == t.root { break; } }
    (h, lg, n)
}
// one pass; `rec`: process the target run first
fn splice(t: &mut Tab, w0: usize, s: &mut S, passes: usize, rec: bool, wmax: usize) {
    let m = t.next.len();
    let mut pair: HashMap<(u32,u32),u32> = HashMap::new();
    for _ in 0..passes {
        // segments: maximal consecutive ranks under one code
        let mut seg = Vec::new(); let mut at = vec![u32::MAX; m];
        let mut x = 0;
        while x < m {
            let mut e = x + 1;
            while e < m && t.next[e] == t.next[e-1] + 1 && t.code[e] == t.code[x] { e += 1; }
            if e - x >= w0 && t.len[t.code[x] as usize] <= 15 { for i in x..e { at[i] = seg.len() as u32; } seg.push((x, e - x)); }
            x = e;
        }
        s.segs += seg.len();
        let mut done = vec![false; seg.len()];
        let mut stack = Vec::new();
        for i in 0..seg.len() {
            if done[i] { continue; }
            stack.clear(); stack.push(i);
            if rec {
                let mut j = i;
                loop { let r = t.next[seg[j].0] as usize; let k = at[r]; if k == u32::MAX || done[k as usize] || stack.contains(&(k as usize)) || stack.len() > 40 { break; } j = k as usize; stack.push(j); }
            }
            while let Some(j) = stack.pop() {
                if done[j] { continue; } done[j] = true;
                let (x, w) = seg[j];
                let _ = wmax;
                // in pieces of uniform target code
                let c = t.code[x];
                let mut a = 0;
                while a < w {
                    let r = t.next[x + a] as usize;
                    // the target must still be this run's own (a dead source may have been copied over)
                    let d = t.code[r];
                    let mut b = a + 1;
                    while b < w && t.next[x+b] == t.next[x+b-1] + 1 && t.code[r + b - a] == d { b += 1; }
                    let piece = b - a;
                    if piece < w { s.nonuni += 1; }
                    if piece >= w0 && r <= t.root && t.root < r + piece { a = b; continue; }
                    if piece >= w0 {
                        if t.len[c as usize] + t.len[d as usize] <= 16 {
                            let z = match pair.get(&(c,d)) { Some(&z) => { s.dedup += 1; z } None => { let z = t.len.len() as u32; t.len.push(t.len[c as usize] + t.len[d as usize]); pair.insert((c,d), z); z } };
                            let tmp: Vec<u32> = (0..piece).map(|i| t.next[r + i]).collect();
                            for i in 0..piece { t.next[x+a+i] = tmp[i]; t.code[x+a+i] = z; }
                            s.splices += 1; s.srows += piece; s.vec8 += piece.div_ceil(8);
                            if r / 1024 == x / 1024 { s.near += 1; }
                        } else { s.toolong += 1; }
                    }
                    a = b;
                }
            }
        }
    }
}
fn main() {
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let step: usize = std::env::args().nth(1).map_or(20, |s| s.parse().unwrap());
    let blocks = bz::blocks(&d);
    let bs: Vec<_> = blocks.iter().filter(|b| b.syms.len() > 60_000 && b.syms.len()*100 < 16*900_000*2).collect();
    let mut agg: HashMap<(u32, usize, usize, bool), S> = HashMap::new(); let mut nb = 0;
    for b in bs.iter().step_by(step) {
        let runs = bz::runs(b); let n: usize = runs.iter().map(|r| r.1 as usize).sum();
        if n < 880_000 || runs.len() > 100_000 { continue; } nb += 1;
        for limit in [8, 16, 24, 32, 48, 64] {
            for (w0, passes, rec) in [(8,1,false),(5,1,false),(4,1,false),(3,1,false),(2,1,false),(8,1,true),(5,1,true),(4,1,true),(2,1,true),(5,2,false),(5,2,true)] {
                let mut t = build(&runs, b.orig_ptr as usize, limit);
                let mut s = S { m: t.next.len(), strips: t.strips, bands: t.bands, ..Default::default() };
                let (h, lg, len) = walk(&t); assert_eq!(len, n); s.hops0 = h; s.long0 = lg; assert_eq!(h, s.m);
                splice(&mut t, w0, &mut s, passes, rec, 0);
                let (h, lg, len) = walk(&t); assert_eq!(len, n, "text length kept"); s.hops = h; s.long = lg; s.codes = t.len.len();
                let a = agg.entry((limit, w0, passes, rec)).or_default();
                macro_rules! add { ($($f:ident)*) => { $(a.$f += s.$f;)* } }
                add!(m strips bands hops0 long0 hops long splices srows vec8 codes segs nonuni toolong dedup near);
            }
        }
    }
    println!("{nb} blocks");
    let mut k: Vec<_> = agg.keys().copied().collect(); k.sort();
    for q in k { let s = &agg[&q]; let f = |x: usize| x / nb;
        println!("L{:<3} W{} p{} {:<5} m {:>6} strips {:>5} bands {:>5} long {:>5} | segs {:>5} splices {:>5} rows {:>6} v8 {:>5} nonuni {:>5} toolong {:>5} codes {:>5} dedup {:>4} near {:>4} | hops {:>6} long {:>5}", q.0, q.1, q.2, q.3, f(s.m), f(s.strips), f(s.bands), f(s.long0), f(s.segs), f(s.splices), f(s.srows), f(s.vec8), f(s.nonuni), f(s.toolong), f(s.codes), f(s.dedup), f(s.near), f(s.hops), f(s.long));
    }
}
