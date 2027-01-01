//! A counting oracle over the frozen column exports. Dense LF, full raw text and
//! per-position checks are deliberate reference costs. This is never timed.
#![forbid(unsafe_code)]
use std::{collections::HashMap, env, fs, io::Write, path::Path};

#[derive(Debug)]
struct Column {
    id: usize,
    p: usize,
    l: Vec<u8>,
    thick: Vec<u32>,
    lf: Vec<usize>,
    b: Vec<bool>,
    m: usize,
    strips: usize,
    doors: usize,
    lines: [usize; 8],
    max_occ: usize,
}

fn occupied(active: &[bool], slots: usize) -> usize {
    active
        .chunks(slots)
        .filter(|part| part.iter().any(|x| *x))
        .count()
}

// Each rank slot is observed through the stock queue reader. No wired arrow is used.
fn load(path: &Path) -> Column {
    let data = fs::read(path).unwrap();
    let mut input = &data[..];
    let mut next = || {
        let (head, rest) = input.split_at(4);
        input = rest;
        u32::from_le_bytes(head.try_into().unwrap()) as usize
    };
    let [id, n, m, mark, strips, _bands, literals, _longs, _long_bytes] =
        std::array::from_fn(|_| next());
    assert!(n <= 900_000 && m <= n && mark < m);
    let hist: [usize; 256] = std::array::from_fn(|_| next());
    assert_eq!(hist.iter().sum::<usize>(), n);
    let mut thick = vec![0u32; n];
    let mut l = vec![0; n];
    let mut ends = vec![0; n];
    let mut last = 0;
    for u in 1..=strips {
        let [x, y, w] = std::array::from_fn(|_| next());
        let (c, d) = (w as u8, w >> 8);
        assert!(d > 0 && x >= last && x + d <= n);
        last = x + d;
        thick[x..last].fill(u as u32);
        l[x..last].fill(c);
        ends[x] = y;
    }
    assert_eq!(input.len(), m);
    let mut j = 0;
    let mut p = n;
    let mut observed = [0; 256];
    for (x, &u) in thick.iter().enumerate() {
        if u == 0 {
            if j == mark {
                p = x;
            }
            l[x] = input[j];
            j += 1;
            observed[l[x] as usize] += 1;
        } else if x == 0 || thick[x - 1] != u {
            assert_eq!(ends[x], observed[l[x] as usize]);
        }
    }
    assert_eq!(j, m);
    assert!(p < n);
    let mut start = 0;
    let mut cursor = hist.map(|n| {
        let x = start;
        start += n;
        x
    });
    let mut b = vec![false; n];
    let mut lf = Vec::with_capacity(n);
    let mut cum = [0; 256];
    for (x, &letter) in l.iter().enumerate() {
        let c = usize::from(letter);
        cum[c] += 1;
        let y = cursor[c];
        cursor[c] += 1;
        b[y] = thick[x] == 0;
        lf.push(y);
    }
    assert_eq!(cum, hist);
    assert_eq!(b.iter().filter(|x| **x).count(), m);
    let doors = b.iter().zip(&thick).filter(|&(&x, &t)| x && t != 0).count();
    assert_eq!(doors, m - literals);
    let full: Vec<bool> = b.iter().zip(&thick).map(|(&x, &t)| x || t == 0).collect();
    let lines = [
        occupied(&b, 16),
        occupied(&b, 8),
        occupied(&full, 16),
        occupied(&full, 8),
        occupied(&b, 1024),
        occupied(&b, 512),
        occupied(&full, 1024),
        occupied(&full, 512),
    ];
    Column {
        id,
        p,
        l,
        thick,
        lf,
        b,
        m,
        strips,
        doors,
        lines,
        max_occ: *hist.iter().max().unwrap(),
    }
}

// Independent single-cycle dense LF and a separate byte-wise RLE1 check.
fn check(c: &Column, output: &[u8]) -> (usize, usize) {
    let n = c.l.len();
    let mut text = vec![0; n];
    let mut x = c.p;
    for i in (0..n).rev() {
        text[i] = c.l[x];
        x = c.lf[x];
        assert_eq!(x == c.p, i == 0, "single-cycle check on {}", c.id);
    }
    let (mut run, mut prev, mut written, mut edits, mut short) = (0, 0, 0, 0, 0);
    for a in text {
        if run == 4 {
            let end = written + usize::from(a);
            assert!(output[written..end].iter().all(|&b| b == prev));
            written = end;
            run = 0;
            edits += 1;
            if a == 0 {
                short += 1;
            }
        } else {
            assert_eq!(output[written], a);
            written += 1;
            run = if a == prev { run + 1 } else { 1 };
            prev = a;
        }
    }
    assert!(run != 4);
    assert_eq!(written, output.len());
    (edits, short)
}

fn inspect(c: Column, output: &[u8], dst: &Path) {
    let n = c.l.len();
    let (edits, zero) = check(&c, output);
    let mut ends = vec![n; n];
    for x in (0..n - 1).rev() {
        ends[x] = if c.thick[x] == c.thick[x + 1] {
            ends[x + 1]
        } else {
            x + 1
        };
    }
    let mut seen = vec![false; n];
    let mut terminals = vec![false; n];
    let mut words: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut names = Vec::<[u64; 4]>::new();
    let mut trace = Vec::new();
    let mut counters = [0usize; 16];
    let mut family = Vec::new();
    let mut count = [0usize; 4];
    let mut e = 0;
    // Reconstruct left-to-right maximal intervals by the minimum right margin.
    while e < n {
        if !c.b[e] || c.thick[e] == 0 {
            e += 1;
            continue;
        }
        let mut d = 1;
        while e + d < n && c.b[e + d] && c.thick[e + d] != 0 {
            d += 1;
        }
        let mut z = e;
        family.clear();
        while c.thick[z] != 0 {
            assert!(family.len() < n);
            d = d.min(ends[z] - z);
            family.push(c.l[z]);
            z = c.lf[z];
        }
        d = d.min(ends[z] - z);
        assert!(d >= 1);
        let h = family.len();
        let id = match words.get(&family) {
            Some(&i) => i,
            None => {
                let i = names.len();
                names.push([0; 4]);
                words.insert(family.clone(), i);
                i
            }
        };
        let before: usize = names[id].iter().map(|v| v.count_ones() as usize).sum();
        let mut distinct = [0u64; 4];
        let mut segments = 0;
        for i in 0..d {
            let mut v = e + i;
            assert!(c.b[v]);
            let mut base = e;
            for &letter in &family {
                assert!(!std::mem::replace(&mut seen[v], true));
                assert_eq!(c.thick[v], c.thick[base]);
                assert_ne!(c.thick[v], 0);
                assert_eq!(v, base + i);
                assert_eq!(c.l[v], letter);
                v = c.lf[v];
                base = c.lf[base];
            }
            assert_eq!(v, z + i);
            assert!(c.thick[v] == 0 && !c.b[v] && c.b[c.lf[v]]);
            assert!(!std::mem::replace(&mut terminals[v], true));
            let letter = usize::from(c.l[v]);
            distinct[letter / 64] |= 1u64 << (letter % 64);
            names[id][letter / 64] |= 1u64 << (letter % 64);
            segments += usize::from(i == 0 || c.l[v] != c.l[v - 1]);
        }
        // The endpoint is a real break at entry, at an interior strip or at exit.
        let mut x = e;
        let mut max = true;
        let mut reason = 0;
        if e + d < n && c.b[e + d] && c.thick[e + d] != 0 {
            for _ in 0..h {
                if x + d >= n || c.thick[x + d] != c.thick[x] {
                    max = false;
                    reason = 1;
                    break;
                }
                x = c.lf[x];
            }
            if max {
                assert!(x + d >= n || c.thick[x + d] != 0);
                reason = 2;
            }
        }
        let a: usize = distinct.iter().map(|x| x.count_ones() as usize).sum();
        let newpairs = names[id]
            .iter()
            .map(|v| v.count_ones() as usize)
            .sum::<usize>()
            - before;
        let vals = [counters[0], e, z, d, h, id, a, segments, reason, newpairs];
        for x in vals {
            trace.extend_from_slice(&u32::try_from(x).unwrap().to_le_bytes());
        }
        counters[0] += 1;
        counters[1] += h;
        counters[2] += d;
        counters[3] += d * h;
        counters[4] += a;
        counters[5] += segments;
        counters[6] += usize::from(a == 1);
        counters[7] += if a == 1 { d } else { 0 };
        counters[8] += usize::from(d == 1);
        counters[9] += if d == 1 { h } else { 0 };
        counters[10] = counters[10].max(h);
        counters[11] = counters[11].max(d);
        counters[12] += usize::from(h >= 16) * d;
        counters[13] += usize::from(h >= 16) * h * d;
        counters[14] += d.div_ceil(8);
        counters[15] += usize::from(c.p >= z && c.p < z + d);
        count[reason] += 1;
        e += d;
    }
    let marked = c.lf[c.p];
    assert_eq!(counters[15], usize::from(!c.b[c.p]));
    assert!(c.b[marked]);
    assert_eq!(counters[2], c.doors);
    assert_eq!(counters[3], n - c.m);
    for x in 0..n {
        assert_eq!(seen[x], c.thick[x] != 0);
        assert_eq!(terminals[x], !c.b[x] && c.thick[x] == 0);
    }
    let mut widths = vec![0; words.len()];
    for (w, i) in words {
        widths[i] = w.len();
    }
    let dist: Vec<usize> = names
        .iter()
        .map(|v| v.iter().map(|a| a.count_ones() as usize).sum())
        .collect();
    let pair = dist.iter().sum::<usize>();
    let dictionary = widths.iter().sum::<usize>();
    let pair_bytes = widths
        .iter()
        .zip(&dist)
        .map(|(w, n)| (w + 1) * n)
        .sum::<usize>();
    let alphabet = c.l.iter().copied().max().unwrap();
    let mut used = [false; 256];
    for &a in &c.l {
        used[usize::from(a)] = true;
    }
    let sigma = used.iter().filter(|x| **x).count();
    let mut result = vec![
        c.id,
        n,
        c.m,
        c.p,
        c.strips,
        c.doors,
        edits,
        zero,
        output.len(),
        sigma,
        usize::from(alphabet),
    ];
    result.extend(counters);
    result.extend(&count[..3]);
    result.extend([names.len(), dictionary, pair, pair_bytes]);
    result.extend(c.lines);
    result.push(c.max_occ);
    println!(
        "{}",
        result
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("\t")
    );
    fs::write(dst, trace).unwrap();
}

fn main() {
    let args: Vec<_> = env::args().collect();
    assert_eq!(args.len(), 5);
    let sizes = fs::read_to_string(&args[1]).unwrap();
    let root = Path::new(&args[2]);
    let expected = fs::read(&args[3]).unwrap();
    let dst = Path::new(&args[4]);
    fs::create_dir(dst).unwrap();
    let mut at = 0;
    println!("{}", "place n m primary strips crossings edits zero output sigma max_byte groups steps reached area distinct runs single_letter_groups single_letter_width singleton_width_groups singleton_steps max_depth max_width long_visits long_mass batches primary_moved boundary_end boundary_inside boundary_exit words word_bytes pairs pair_bytes lines4 lines8 union4 union8 pages4 pages8 upages4 upages8 max_occ".replace(' ',"\t"));
    for (i, size) in sizes.lines().enumerate() {
        let len = size.parse::<usize>().unwrap();
        let name = format!("{i:05}.ranks");
        let file = root.join(name);
        if file.is_file() {
            let col = load(&file);
            assert_eq!(col.id, i);
            inspect(
                col,
                &expected[at..at + len],
                &dst.join(format!("{i:05}.bin")),
            );
        }
        at += len;
    }
    assert_eq!(at, expected.len());
    std::io::stdout().flush().unwrap();
}
