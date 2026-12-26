use cen::bz;
// the shipped elimination's step, join and mispredict-class counts at other run limits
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
fn main() {
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let step: usize = std::env::args().nth(1).map_or(10, |s| s.parse().unwrap());
    let blocks = bz::blocks(&d);
    for limit in [4u32, 8, 12, 16, 20, 24, 32, 48, 64, 96, 128] {
        let mut s = [0usize; 11]; let mut nb = 0;
        for b in blocks.iter().filter(|b| b.syms.len() > 60_000).step_by(step) {
            let runs = bz::runs(b); let n: u32 = runs.iter().map(|r| r.1).sum(); if n < 880_000 || runs.len() > 100_000 { continue; } nb += 1;
            let r = elim(&runs, b.orig_ptr, limit);
            for (i,v) in [r.0,r.1,r.2,r.3,r.4,r.5,r.6,r.7[0],r.7[1],r.7[2],r.8].into_iter().enumerate() { s[i] += v; }
        }
        let f = |i: usize| s[i] / nb;
        println!("limit {limit:>3} ({nb}): strips {:>5} nodes {:>5} steps {:>5} joins {:>5} cold {:>4} bands {:>5} longbands {:>4} | aw<bw {:>5} aw>bw {:>5} eq {:>4} direction wrong {:>5}", f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7), f(8), f(9), f(10));
    }
}
