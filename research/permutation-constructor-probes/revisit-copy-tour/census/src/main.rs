#![forbid(unsafe_code)]
//! Itinerary classes and the online revisit-copy tour, exact, on the Open Wikidata blocks.
//!
//! A row's itinerary is its walk forward (psi) until the next retained row: the bytes it spells
//! and the run pieces it passes. Two rows of one class spell the same bytes and their exits differ
//! by their own offset, so a copy of one from the other's earlier output resumes exactly. Classes
//! are intervals of rows inside one strip (or of retained ranks), so adjacent-pair twin tests find
//! them all. Every class has to be walked once by the first walk that enters it.
//!
//! Prints one TSV row per block and a total. Usage: census CORPUS BLOCK_COSTS_TSV
mod strips;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let tsv = std::fs::read_to_string(&a[2]).unwrap();
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = std::fs::read(&a[1]).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let cols = [
        "block", "n", "m", "thin_runs", "strips", "strip_rows", "b_ret", "s_strip", "first_visits",
        "h_sim", "d_flat", "d_flat_long", "long_visits", "twin_pairs_checked",
    ];
    println!("{}", cols.join("\t"));
    let mut tot = vec![0u64; cols.len() - 1];
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) {
            let r = block(&l, b.orig_ptr as usize);
            println!("{idx}\t{}", r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t"));
            for (t, x) in tot.iter_mut().zip(&r) {
                *t += x;
            }
        }
        idx += 1;
        syms = b.syms;
    }
    println!("total\t{}", tot.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t"));
}

fn block(l: &[u8], p: usize) -> Vec<u64> {
    let n = l.len();
    // stable LF; T[n-1-s] = L[LF^s(p)], so row_at[t] is the row whose suffix starts at t
    let mut c = [0usize; 257];
    for &x in l {
        c[x as usize + 1] += 1;
    }
    for a in 0..256 {
        c[a + 1] += c[a];
    }
    let mut lf = vec![0u32; n];
    for (i, &x) in l.iter().enumerate() {
        lf[i] = c[x as usize] as u32;
        c[x as usize] += 1;
    }
    let (mut row_at, mut pos) = (vec![0u32; n], vec![0u32; n]);
    let mut i = p;
    for s in 0..n {
        let t = n - 1 - s;
        row_at[t] = i as u32;
        pos[i] = t as u32;
        i = lf[i] as usize;
    }
    assert_eq!(i, p, "one cycle");
    // text: the byte at position t is L of the row at t + 1
    let text: Vec<u8> = (0..n).map(|t| l[row_at[(t + 1) % n] as usize]).collect();
    // retained rows and strip ids
    let mut strip = vec![u32::MAX; n];
    let ss = strips::strips(l, p as u32);
    for (q, s) in ss.iter().enumerate() {
        strip[s.from as usize..(s.from + s.w) as usize].fill(q as u32);
    }
    let kept = |y: usize| strip[y] == u32::MAX;
    let mut rank = vec![u32::MAX; n];
    let mut m = 0u32;
    for y in 0..n {
        if kept(y) {
            rank[y] = m;
            m += 1;
        }
    }
    let m = m as usize;
    // next retained text position strictly after t (cyclic, unwrapped), from the right
    let mut nr = vec![0u64; n];
    let first_kept = (0..n).find(|&t| kept(row_at[t] as usize)).unwrap();
    let mut next = (first_kept + n) as u64;
    for t in (0..n).rev() {
        nr[t] = next;
        if kept(row_at[t] as usize) {
            next = t as u64;
        }
    }
    // per row: remaining length to the exit and the exit's rank
    let (mut rl, mut ex) = (vec![0u32; n], vec![0u32; n]);
    for t in 0..n {
        let y = row_at[t] as usize;
        rl[y] = (nr[t] - t as u64) as u32;
        ex[y] = rank[row_at[(nr[t] % n as u64) as usize] as usize];
    }
    let same_bytes = |a: usize, b: usize, len: usize| (0..len).all(|q| text[(a + q) % n] == text[(b + q) % n]);
    // twin[y]: y continues the class of its predecessor (previous row in the strip, or previous rank)
    let mut cls = vec![0u32; n];
    let mut prev_kept = usize::MAX;
    let (mut b_ret, mut s_strip, mut checked) = (0u64, 0u64, 0u64);
    let (mut d_flat, mut d_flat_long, mut long_visits) = (0u64, 0u64, 0u64);
    let mut next_id = 0u32;
    for y in 0..n {
        let pred = if kept(y) { prev_kept } else if y > 0 && strip[y - 1] == strip[y] { y - 1 } else { usize::MAX };
        let twin = pred != usize::MAX && rl[pred] == rl[y] && ex[y] == ex[pred].wrapping_add(1) && {
            checked += 1;
            same_bytes(pos[pred] as usize, pos[y] as usize, rl[y] as usize)
        };
        if twin {
            cls[y] = cls[pred];
        } else {
            cls[y] = next_id;
            next_id += 1;
            if kept(y) {
                b_ret += 1;
                d_flat += rl[y] as u64;
                if rl[y] > 16 {
                    d_flat_long += rl[y] as u64;
                }
            } else {
                s_strip += 1;
            }
        }
        if kept(y) {
            prev_kept = y;
            if rl[y] > 16 {
                long_visits += 1;
            }
        }
    }
    // single-lane exact online tour in text order from the first retained position
    let mut known = vec![false; next_id as usize];
    let (mut first, mut hops) = (0u64, 0u64);
    let mut t = first_kept;
    for _ in 0..m {
        let x = row_at[t % n] as usize;
        let t1 = nr[t % n] as usize + (t - t % n);
        if !known[cls[x] as usize] {
            known[cls[x] as usize] = true;
            first += 1;
            let mut u = t + 1;
            while u < t1 {
                let yc = cls[row_at[u % n] as usize] as usize;
                hops += 1;
                if known[yc] {
                    break;
                }
                known[yc] = true;
                u += 1;
            }
        }
        t = t1;
    }
    assert_eq!(t, first_kept + n, "tour covers the block");
    let thin_runs = {
        let mut r = 0u64;
        let mut y = 0;
        while y < n {
            let mut z = y + 1;
            while z < n && l[z] == l[y] {
                z += 1;
            }
            if z - y <= 16 {
                r += 1;
            }
            y = z;
        }
        r
    };
    let strip_rows = (n - m) as u64;
    vec![
        n as u64, m as u64, thin_runs, ss.len() as u64, strip_rows, b_ret, s_strip, first, hops, d_flat,
        d_flat_long, long_visits, checked,
    ]
}
