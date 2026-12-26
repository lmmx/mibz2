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
fn splice(t: &mut Tab, w0: usize, s: &mut S, passes: usize, rec: bool, order: usize) {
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
        let mut ord: Vec<usize> = (0..seg.len()).collect();
        match order { 1 => ord.reverse(), 2 => ord.sort_by_key(|&i| t.next[seg[i].0]), 3 => { ord.sort_by_key(|&i| t.next[seg[i].0]); ord.reverse() }, 4 => ord.sort_by_key(|&i| std::cmp::Reverse(seg[i].1)), 5 => ord.sort_by_key(|&i| seg[i].1), _ => {} }
        for i in ord {
            if done[i] { continue; }
            stack.clear(); stack.push(i);
            if rec {
                let mut j = i;
                loop { let r = t.next[seg[j].0] as usize; let k = at[r]; if k == u32::MAX || done[k as usize] || stack.contains(&(k as usize)) || stack.len() > 40 { break; } j = k as usize; stack.push(j); }
            }
            while let Some(j) = stack.pop() {
                if done[j] { continue; } done[j] = true;
                let (x, w) = seg[j];
                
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
struct N { a: Vec<[usize; 4]>, w: Vec<u32>, l: Vec<u32> } // links: prev0 next0 prev1 next1 ; width ; word length
fn elim(runs: &[(u8,u32)], p: u32, limit: u32) -> (usize, usize, usize, usize, usize, usize, usize, [usize;3], usize) {
    let mut strips: Vec<(u32,u32,u32,u8)> = Vec::new(); // from, thin before, width, byte
    let (mut thin, mut thick) = ([0u32;256], [0u32;256]); let mut x = 0u32; 
    for &(c,w) in runs {
        let a = c as usize;
        if w <= limit { thin[a] += w; } else {
            let mut put = |f: u32, w: u32, thin: &[u32;256]| if w > 0 { strips.push((f, thin[a], w, c)); thick[a] += 1; };
            if p.wrapping_sub(x) >= w { put(x, w, &thin); } else { put(x, p - x, &thin); thin[a] += 1; put(p + 1, x + w - p - 1, &thin); }
        }
        x += w;
    }
    let n = x; let m: u32 = thin.iter().sum(); let ns = strips.len();
    let mut e = N { a: vec![[0;4]], w: vec![0], l: vec![0] };
    let node = |e: &mut N, w: u32, l: u32| { e.a.push([0;4]); e.w.push(w); e.l.push(l); e.a.len() - 1 };
    // order lists: side 0 (top) = image gaps then domain order ; side 1 (bottom) = domain gaps then image order
    let mut dom = Vec::new(); let mut dgap = Vec::new(); let mut img = Vec::new(); let mut igap = Vec::new();
    let mut ids = Vec::new(); let mut at = 0;
    for s in &strips { if at < s.0 { let id = node(&mut e, s.0 - at, 0); dom.push(id); dgap.push(id); } let id = node(&mut e, s.2, 1); dom.push(id); ids.push(id); at = s.0 + s.2; }
    if at < n { let id = node(&mut e, n - at, 0); dom.push(id); dgap.push(id); }
    let mut base = 0; let mut r0 = 0;
    for b in 0..256 { for (i,s) in strips.iter().enumerate() { if s.3 as usize != b { continue; } let r = base + s.1; if r0 < r { let id = node(&mut e, r - r0, 0); img.push(id); igap.push(id); } img.push(ids[i]); r0 = r; } base += thin[b]; }
    if r0 < m { let id = node(&mut e, m - r0, 0); img.push(id); igap.push(id); }
    let top: Vec<usize> = igap.iter().chain(dom.iter()).copied().collect();
    let bot: Vec<usize> = dgap.iter().chain(img.iter()).copied().collect();
    for (side, l) in [(0, &top), (1, &bot)] { let mut prev = 0; for &i in l.iter() { e.a[i][2*side] = prev; e.a[prev][2*side+1] = i; prev = i; } e.a[prev][2*side+1] = 0; e.a[0][2*side] = prev; }
    let nodes = e.a.len();
    let mut left = n; let (mut steps, mut joins, mut cold, mut same, mut bytes) = (0,0,0,0,0usize); let mut cls = [0usize;3];
    let mut hist = 0usize; let mut pht = vec![1i8; 1<<14]; let mut wrong = 0;
    while left > 0 {
        let (x, y) = (e.a[0][0], e.a[0][2]); let (aw, bw) = (e.w[x], e.w[y]); let w = aw.min(bw); assert!(w > 0 && w <= left); left -= w; steps += 1;
        let pop = |e: &mut N, i: usize, s: usize| { let p = e.a[i][2*s]; e.a[p][2*s+1] = 0; e.a[0][2*s] = p; };
        let ins = |e: &mut N, at: usize, i: usize, s: usize| { let nx = e.a[at][2*s+1]; e.a[i][2*s] = at; e.a[i][2*s+1] = nx; e.a[at][2*s+1] = i; e.a[nx][2*s] = i; };
        if x == y { pop(&mut e, x, 0); pop(&mut e, x, 1); same += 1; continue; }
        let (m1, n1) = (e.l[x], e.l[y]); let word = m1 + n1; if m1 > 0 && n1 > 0 { joins += 1; bytes += word as usize; if m1 > 32 || n1 > 32 { cold += 1; } }
        let up = aw < bw; { let q = &mut pht[hist & 0x3fff]; if (*q >= 2) != up { wrong += 1; } *q = if up { (*q+1).min(3) } else { (*q-1).max(0) }; hist = hist << 1 | up as usize; }
        cls[if aw < bw { 0 } else if aw > bw { 1 } else { 2 }] += 1;
        if aw <= bw { pop(&mut e, x, 0); ins(&mut e, y, x, 0); e.l[x] = word; if aw == bw { let (p, nx) = (e.a[y][0], e.a[y][1]); e.a[p][1] = nx; e.a[nx][0] = p; pop(&mut e, y, 1); } else { e.w[y] = bw - w; } }
        else { pop(&mut e, y, 1); ins(&mut e, x, y, 1); e.l[y] = word; e.w[x] = aw - w; }
    }
    // seal: bands
    let mut b = 0; let mut long = 0; let mut id = e.a[0][1]; let mut inn = 0; let mut k = 0;
    for a in 0..256 { let end = k + thin[a]; while k < end { let w = (end - k).min(e.w[id] - inn); b += 1; if e.l[id] >= 16 { long += 1; } inn += w; k += w; if inn == e.w[id] { id = e.a[id][1]; inn = 0; } } }
    let _ = id;
    (ns, nodes, steps, joins, cold, b, long, [cls[0]+same*0, cls[1], cls[2]], wrong)
}

// each segment follows its own group of rows ahead until 16 bytes are full or the group parts
fn ahead(t: &mut Tab, w0: usize, s: &mut S, live_root: usize) -> usize {
    let m = t.next.len(); let mut hopsum = 0;
    let mut pair: HashMap<(u32,u32),u32> = HashMap::new();
    let mut x = 0;
    while x < m {
        let mut e = x + 1;
        while e < m && t.next[e] == t.next[e-1] + 1 && t.code[e] == t.code[x] { e += 1; }
        let w = e - x;
        if w >= w0 { s.segs += 1;
            let mut c = t.code[x]; let mut r = t.next[x] as usize; let mut k = 0;
            let mut take = w; // rows still together
            loop {
                if r <= live_root && live_root < r + take { break; }
                let d = t.code[r];
                let mut b = 1; while b < take && t.code[r+b] == d { b += 1; }
                if b < take { if k == 0 && b >= w0 { take = b; s.nonuni += 1; } else { break; } }
                if t.len[c as usize] + t.len[d as usize] > 16 { break; }
                let z = match pair.get(&(c,d)) { Some(&z) => { s.dedup += 1; z } None => { let z = t.len.len() as u32; t.len.push(t.len[c as usize] + t.len[d as usize]); pair.insert((c,d), z); z } };
                let tmp: Vec<u32> = (0..take).map(|i| t.next[r + i]).collect();
                for i in 0..take { t.next[x+i] = tmp[i]; t.code[x+i] = z; }
                c = z; k += 1; s.srows += take; s.splices += 1; s.vec8 += take.div_ceil(8);
                if (1..take).any(|i| tmp[i] != tmp[0] + i as u32) { break; }
                r = tmp[0] as usize;
            }
            hopsum += k;
        }
        x = e;
    }
    hopsum
}
fn main() {
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let step: usize = std::env::args().nth(1).map_or(20, |s| s.parse().unwrap());
    let off: usize = std::env::args().nth(2).map_or(0, |s| s.parse().unwrap());
    let blocks = bz::blocks(&d);
    let bs: Vec<_> = blocks.iter().filter(|b| b.syms.len() > 60_000).skip(off).step_by(step).filter_map(|b| { let r = bz::runs(b); let n: usize = r.iter().map(|r| r.1 as usize).sum(); (n >= 880_000 && r.len() < 100_000).then_some((b.orig_ptr, r)) }).collect();
    let nb = bs.len();
    println!("{nb} blocks; literals {}", bs.iter().map(|b| b.1.len()).sum::<usize>() / nb);


    println!("limit W | hops | lines touched | chase: L1 misses, L2 misses (12 lanes, 96 segments, links alone) | dictionary L1 misses in text order (16 B an entry)");
    for (limit, w0) in [(16u32, 0usize), (32, 8), (32, 12), (48, 8), (48, 12), (48, 0)] {
        let mut z = [0usize; 6];
        for (p, r) in &bs { let mut t = build(r, *p as usize, limit); let mut s = S::default(); if w0 > 0 { splice(&mut t, w0, &mut s, 1, true, 0); }
            let mut path = Vec::new(); let mut x = t.root; loop { path.push(x); x = t.next[x] as usize; if x == t.root { break; } }
            let h = path.len(); let seg = h.div_ceil(96); let (mut l1, mut l2, mut d1) = (Lru::new(64, 8), Lru::new(1024, 4), Lru::new(64, 8));
            let mut touched = std::collections::HashSet::new(); let mut lanes: Vec<(usize, usize)> = (0..12).map(|i| (i * seg, ((i + 1) * seg).min(h))).collect(); let mut nx = 12;
            for i in 0..t.next.len() / 16 { l2.hit(i); } // the pass that wrote the table went over it in order
            z[2] = z[2]; let (mut a, mut b) = (0, 0);
            loop { let mut live = false; for l in lanes.iter_mut() { if l.0 >= l.1 { if nx < 96 && nx * seg < h { *l = (nx * seg, ((nx + 1) * seg).min(h)); nx += 1; } else { continue; } }
                live = true; let line = path[l.0] / 16; l.0 += 1; touched.insert(line); if !l1.hit(line) { a += 1; if !l2.hit(line) { b += 1; } } } if !live { break; } }
            let mut dm = 0; for &x in &path { if !d1.hit(t.code[x] as usize / 4) { dm += 1; } }
            z[0] += h; z[1] += touched.len(); z[3] += a; z[4] += b; z[5] += dm; }
        let n = bs.len(); println!("L{limit} W{w0}: {} | {} | {} {} | {}", z[0]/n, z[1]/n, z[3]/n, z[4]/n, z[5]/n);
    }
}
struct Lru { s: Vec<Vec<usize>>, w: usize }
impl Lru { fn new(sets: usize, w: usize) -> Self { Lru { s: vec![Vec::new(); sets], w } }
    fn hit(&mut self, l: usize) -> bool { let k = l % self.s.len(); let v = &mut self.s[k]; if let Some(i) = v.iter().position(|&x| x == l) { let x = v.remove(i); v.push(x); true } else { if v.len() == self.w { v.remove(0); } v.push(l); false } } }
