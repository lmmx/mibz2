//! Kernel K (docs/journal/2026-12-22-distinct-block-retention.md, frozen prediction): can bands
//! of retained rows be identified collectively from the run records, and how band-like are they?
//! Per Open block: (i) row-by-row reference first returns, words and `J` pieces; (ii) collective
//! constructor on ψ's run intervals, counting interval operations; (iii) exactness of (ii)
//! against (i). Usage: dbr-kernel ROUTES.tsv NAME=PATH... (ROUTES = results/blocks.tsv)
#![forbid(unsafe_code)]
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{HashMap, VecDeque};

const LIMIT: usize = 16;

struct Blk {
    l: Vec<u8>,
    p: usize,
}

#[derive(Default, Clone, Copy)]
struct Out {
    n: u64,
    m: u64,
    runs: u64,
    j_pieces: u64,
    frags: u64,
    merged: u64,
    ops: u64,
    seeds: u64,
    // rows by J piece width: 1, 2, 3-4, 5-8, 9+
    jw: [u64; 5],
}

fn analyse(b: &Blk) -> Out {
    let n = b.l.len();
    let l = &b.l;
    // runs of L
    let mut run_start = Vec::new();
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        run_start.push(i);
        i = j;
    }
    run_start.push(n);
    let nr = run_start.len() - 1;
    let mut kept = vec![false; n];
    for r in 0..nr {
        let (a, e) = (run_start[r], run_start[r + 1]);
        if e - a <= LIMIT {
            kept[a..e].iter_mut().for_each(|x| *x = true);
        }
    }
    kept[b.p] = true;
    let mut rank = vec![u32::MAX; n];
    let mut m = 0usize;
    for r in 0..n {
        if kept[r] {
            rank[r] = m as u32;
            m += 1;
        }
    }
    // psi: F row -> L position (= row)
    let mut cnt = [0usize; 256];
    for &c in l {
        cnt[c as usize] += 1;
    }
    let mut base = [0usize; 257];
    for c in 0..256 {
        base[c + 1] = base[c] + cnt[c];
    }
    let mut psi = vec![0u32; n];
    let mut cur = base;
    for (pos, &c) in l.iter().enumerate() {
        psi[cur[c as usize]] = pos as u32;
        cur[c as usize] += 1;
    }
    // (i) reference: first return and word for every retained row (in rank order)
    let mut succ = vec![0u32; m];
    let mut woff = vec![0u32; m + 1];
    let mut wbytes = Vec::new();
    for x in 0..n {
        if !kept[x] {
            continue;
        }
        let k = rank[x] as usize;
        woff[k] = wbytes.len() as u32;
        let mut q = psi[x] as usize;
        wbytes.push(l[q]);
        while !kept[q] {
            q = psi[q] as usize;
            wbytes.push(l[q]);
        }
        succ[k] = rank[q];
    }
    woff[m] = wbytes.len() as u32;
    let word = |k: usize| &wbytes[woff[k] as usize..woff[k + 1] as usize];
    let mut out = Out { n: n as u64, m: m as u64, runs: nr as u64, ..Out::default() };
    let mut start = 0usize;
    for k in 1..=m {
        if k == m || succ[k] != succ[k - 1].wrapping_add(1) || word(k) != word(k - 1) {
            let w = k - start;
            out.j_pieces += 1;
            out.jw[match w { 1 => 0, 2 => 1, 3..=4 => 2, 5..=8 => 3, _ => 4 }] += w as u64;
            start = k;
        }
    }
    // (ii) collective constructor on intervals. ψ on F rows [base_c + o1, base_c + o2) is affine
    // onto L positions [s, s + o2 - o1) exactly when occurrences o1..o2 of c lie in one L-run of c.
    // Per byte c: the L-runs of c in order, with their first occurrence index.
    let mut runs_of: Vec<Vec<(usize, usize)>> = vec![Vec::new(); 256]; // (first occurrence, L start)
    let mut occ = [0usize; 256];
    for r in 0..nr {
        let c = l[run_start[r]] as usize;
        runs_of[c].push((occ[c], run_start[r]));
        occ[c] += run_start[r + 1] - run_start[r];
    }
    // the row boundaries where `kept` changes or a byte's F bucket starts
    let fbucket = |row: usize| -> usize { (0..256).rfind(|&c| base[c] <= row && cnt[c] > 0).unwrap() };
    // next kept/eliminated boundary at or after row r: run boundaries and p
    let run_of_row = {
        let mut v = vec![0u32; n];
        for r in 0..nr {
            v[run_start[r]..run_start[r + 1]].iter_mut().for_each(|x| *x = r as u32);
        }
        v
    };
    let seg_end = |a: usize| -> usize {
        // end of the maximal [a, e) with constant `kept` that stays inside one L-run, split at p
        let r = run_of_row[a] as usize;
        let mut e = run_start[r + 1];
        if a <= b.p && b.p < e {
            e = if a < b.p { b.p } else { b.p + 1 };
        }
        e
    };
    // fragments: (source rank start, len, target row start, word)
    let mut frags: Vec<(u32, u32, u32, Vec<u8>)> = Vec::new();
    // work queue of (F row interval start, len, source rank start, word so far)
    let mut q: VecDeque<(usize, usize, u32, Vec<u8>)> = VecDeque::new();
    // seeds: maximal intervals of retained F rows (consecutive rows, so consecutive ranks)
    let mut x = 0;
    while x < n {
        if !kept[x] {
            x += 1;
            continue;
        }
        let mut e = x + 1;
        while e < n && kept[e] {
            e += 1;
        }
        q.push_back((x, e - x, rank[x], Vec::new()));
        out.seeds += 1;
        x = e;
    }
    while let Some((a, len, src, w)) = q.pop_front() {
        out.ops += 1;
        // split [a, a + len) at F-bucket boundaries
        let c = fbucket(a);
        let fend = base[c + 1];
        if a + len > fend {
            let cut = fend - a;
            q.push_back((fend, len - cut, src + cut as u32, w.clone()));
            q.push_back((a, cut, src, w));
            continue;
        }
        // occurrences o1.. of byte c; find the L-run of c holding o1
        let o1 = a - base[c];
        let rs = &runs_of[c];
        let ri = rs.partition_point(|&(f, _)| f <= o1) - 1;
        let (f0, s0) = rs[ri];
        let run_len = run_start[run_of_row[s0] as usize + 1] - s0;
        let avail = f0 + run_len - o1;
        if len > avail {
            q.push_back((a + avail, len - avail, src + avail as u32, w.clone()));
            q.push_back((a, avail, src, w));
            continue;
        }
        let img = s0 + (o1 - f0); // L positions [img, img + len): all byte c
        let mut w2 = w;
        w2.push(c as u8);
        // split the image at kept/eliminated boundaries (L-runs and p)
        let mut t = img;
        while t < img + len {
            let e = seg_end(t).min(img + len);
            let off = (t - img) as u32;
            if kept[t] {
                frags.push((src + off, (e - t) as u32, rank[t], w2.clone()));
            } else {
                q.push_back((t, e - t, src + off, w2.clone()));
            }
            t = e;
        }
    }
    out.frags = frags.len() as u64;
    // (iii) exactness against the reference, then merge under the J rule
    frags.sort_by_key(|f| f.0);
    let mut covered = 0u32;
    for (s, len, tgt, w) in &frags {
        assert_eq!(*s, covered, "fragments tile the retained ranks");
        for i in 0..*len {
            let k = (s + i) as usize;
            assert_eq!(succ[k], tgt + i, "successor");
            assert_eq!(word(k), &w[..], "word");
        }
        covered += len;
    }
    assert_eq!(covered as usize, m);
    let mut merged = 0u64;
    for i in 0..frags.len() {
        if i == 0 {
            merged += 1;
            continue;
        }
        let (ps, pl, pt, pw) = &frags[i - 1];
        let (s, _, t, w) = &frags[i];
        let joins = ps + pl == *s && pt + pl == *t && pw == w;
        merged += u64::from(!joins);
    }
    out.merged = merged;
    let _ = &HashMap::<u8, u8>::new;
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let routes = std::fs::read_to_string(&a[1]).unwrap();
    let mut open: HashMap<(String, String, usize), bool> = HashMap::new();
    for line in routes.lines().skip(1) {
        let c: Vec<&str> = line.split('\t').collect();
        let ok = c[4].starts_with("open") && c[6].parse::<usize>().unwrap() >= 800_000;
        open.insert((c[0].into(), c[1].into(), c[2].parse().unwrap()), ok);
    }
    let k = Kernels::detect();
    println!("sample\tfile\tblock\tn\tm\truns\tj_pieces\tfrags\tmerged\tops\tseeds\tjw1\tjw2\tjw3_4\tjw5_8\tjw9");
    for spec in &a[2..] {
        let (sample, path) = spec.split_once('=').unwrap();
        let file = std::path::Path::new(path).file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(path).unwrap();
        let mut sc = Scanner::new(SliceSource(&data));
        let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
        let max: usize = std::env::var("DBR_MAX").ok().and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
        let (mut id, mut done) = (0usize, 0usize);
        while let Ok(Event::Block { symbols: b, .. }) = sc.next(std::mem::take(&mut syms)) {
            if open.get(&(sample.to_string(), file.clone(), id)).copied().unwrap_or(false) && done < max {
                mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
                let o = analyse(&Blk { l: ll.clone(), p: b.orig_ptr as usize });
                println!("{sample}\t{file}\t{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    o.n, o.m, o.runs, o.j_pieces, o.frags, o.merged, o.ops, o.seeds, o.jw[0], o.jw[1], o.jw[2], o.jw[3], o.jw[4]);
                done += 1;
            }
            id += 1;
            syms = b.syms;
        }
        eprintln!("{sample} {file}: {done} Open blocks");
    }
}
