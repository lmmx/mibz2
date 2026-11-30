//! Census of labelled first-return bands on real bzip2 blocks (registration.md beside this
//! crate, frozen before data). Standalone diagnostic: no timings, no `src/` changes.
//!
//! Usage: return-bands-census <file.bz2> > census.tsv  (summary on stderr)

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashSet;

const WIDTHS: [usize; 6] = [16, 2, 4, 8, 32, 64];
const PRIMARY: usize = 16;

#[derive(Default, Clone)]
struct Agg {
    blocks: u64,
    n: u64,
    r: u64,
    m: u64,
    bound: u64,
    d: u64,
    bands: u64,
    bands_w2: u64,
    anchors_w2: u64,
    dict_bytes: u64,
    word_bytes: u64,
    visits: u64,
    ff_steps: u64,
    ff_max: u64,
    hist: [u64; 7],
}

fn hist_bucket(w: usize) -> usize {
    match w {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=64 => 5,
        _ => 6,
    }
}

fn fl_of(l: &[u8]) -> Vec<u32> {
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut fl = vec![0u32; l.len()];
    for (i, &b) in l.iter().enumerate() {
        fl[starts[b as usize]] = i as u32;
        starts[b as usize] += 1;
    }
    fl
}

/// Rows in maximal runs of L of width at most `limit`, plus `orig_ptr`
fn anchors_of(l: &[u8], orig_ptr: usize, limit: usize) -> Vec<bool> {
    let mut mask = vec![false; l.len()];
    let mut i = 0;
    while i < l.len() {
        let mut j = i + 1;
        while j < l.len() && l[j] == l[i] {
            j += 1;
        }
        if j - i <= limit {
            mask[i..j].iter_mut().for_each(|v| *v = true);
        }
        i = j;
    }
    mask[orig_ptr] = true;
    mask
}

struct Row {
    m: u64,
    a: u64,
    d: u64,
    e: u64,
    bands: u64,
    bands_w2: u64,
    anchors_w2: u64,
    dict_bytes: u64,
    distinct: u64,
    word_bytes: u64,
    visits: u64,
    ff_steps: u64,
    ff_max: u64,
    hist: [u64; 7],
}

fn census(l: &[u8], fl: &[u32], orig_ptr: usize, mask: &[bool], expected: &[u8]) -> Row {
    let n = l.len();
    let label = |x: usize| l[fl[x] as usize];
    // Words and destinations, one walk per anchor in row order
    let mut wbuf: Vec<u8> = Vec::with_capacity(n);
    let mut wpos: Vec<(u32, u32)> = vec![(0, 0); n]; // (start, len) by anchor row
    let mut dest: Vec<u32> = vec![u32::MAX; n];
    let anchors: Vec<usize> = (0..n).filter(|&x| mask[x]).collect();
    for &x in &anchors {
        let start = wbuf.len();
        let mut y = x;
        loop {
            wbuf.push(label(y));
            y = fl[y] as usize;
            if mask[y] {
                break;
            }
        }
        wpos[x] = (start as u32, (wbuf.len() - start) as u32);
        dest[x] = y as u32;
    }
    let word = |x: usize| {
        let (s, len) = wpos[x];
        &wbuf[s as usize..(s + len) as usize]
    };
    // Bands: maximal runs of contiguous anchor rows with equal displacement and word
    let mut lo: Vec<u32> = Vec::new();
    let mut width: Vec<u32> = Vec::new();
    let mut shift: Vec<i64> = Vec::new();
    let mut prev: Option<usize> = None;
    for &x in &anchors {
        let sx = dest[x] as i64 - x as i64;
        let joins = match prev {
            Some(p) => p + 1 == x && *shift.last().unwrap() == sx && word(p) == word(x),
            None => false,
        };
        if joins {
            *width.last_mut().unwrap() += 1;
        } else {
            lo.push(x as u32);
            width.push(1);
            shift.push(sx);
        }
        prev = Some(x);
    }
    let b = lo.len();
    // Every anchor in exactly one band
    let covered: u64 = width.iter().map(|&w| w as u64).sum();
    assert_eq!(covered, anchors.len() as u64, "coverage");
    // The bound's quantities
    let a = anchors.iter().filter(|&&x| x == 0 || !mask[x - 1]).count() as u64;
    let mut d = 0u64;
    let mut e = 0u64;
    for x in 1..n {
        if fl[x] != fl[x - 1].wrapping_add(1) || label(x) != label(x - 1) {
            d += 1;
        }
        if mask[x] != mask[x - 1] {
            e += 1;
        }
    }
    let m = anchors.len() as u64;
    assert!(
        b as u64 <= m.min(a + d + e),
        "bound violated: B={b} m={m} a={a} d={d} e={e}"
    );
    // Dictionary: distinct words of length >= 2 (the same set for both tables)
    let mut distinct: HashSet<&[u8]> = HashSet::new();
    for &x in &anchors {
        let w = word(x);
        if w.len() >= 2 {
            distinct.insert(w);
        }
    }
    let dict_bytes: u64 = distinct.iter().map(|w| w.len() as u64).sum();
    // Navigation: destination band of each band's first row, then forward steps per visit
    let band_of = |row: u32| lo.partition_point(|&s| s <= row) - 1;
    let dest_band: Vec<usize> = (0..b)
        .map(|i| band_of((lo[i] as i64 + shift[i]) as u32))
        .collect();
    let mut out: Vec<u8> = Vec::with_capacity(n + 64);
    let mut bi = band_of(orig_ptr as u32);
    let mut row = orig_ptr as u32;
    let (mut visits, mut ff_steps, mut ff_max) = (0u64, 0u64, 0u64);
    while out.len() < n {
        assert!(
            row >= lo[bi] && row < lo[bi] + width[bi],
            "row outside its band"
        );
        out.extend_from_slice(word(lo[bi] as usize));
        visits += 1;
        let next = (row as i64 + shift[bi]) as u32;
        let mut c = dest_band[bi];
        let mut steps = 0u64;
        while c + 1 < b && lo[c + 1] <= next {
            c += 1;
            steps += 1;
        }
        ff_steps += steps;
        ff_max = ff_max.max(steps);
        bi = c;
        row = next;
    }
    out.truncate(n);
    assert!(out == expected, "band walk output differs from bwt::walk");
    let mut hist = [0u64; 7];
    let (mut bands_w2, mut anchors_w2) = (0u64, 0u64);
    for &w in &width {
        hist[hist_bucket(w as usize)] += 1;
        if w >= 2 {
            bands_w2 += 1;
            anchors_w2 += w as u64;
        }
    }
    Row {
        m,
        a,
        d,
        e,
        bands: b as u64,
        bands_w2,
        anchors_w2,
        dict_bytes,
        distinct: distinct.len() as u64,
        word_bytes: wbuf.len() as u64,
        visits,
        ff_steps,
        ff_max,
        hist,
    }
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: return-bands-census <file.bz2>");
    let data = std::fs::read(&path).expect("read");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();
    let mut aggs: Vec<(Agg, Agg)> = vec![(Agg::default(), Agg::default()); WIDTHS.len()];
    println!(
        "block\tn\tr\tr_over_n\tprimary\twidth\tm\ta\td\te\tbound\tbands\tbands_w2\tanchors_w2\tdict_bytes\tdistinct_words\tword_bytes\tvisits\tff_steps\tff_max"
    );
    let mut idx = 0usize;
    while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&blk, &mut ll, &mut counts, k).unwrap();
        let orig_ptr = blk.orig_ptr as usize;
        let n = ll.len();
        let r = 1 + ll.windows(2).filter(|w| w[0] != w[1]).count() as u64;
        let rn = r as f64 / n as f64;
        let primary = (1.0 / 64.0..0.21).contains(&rn);
        let mut expected = Vec::new();
        build(&ll, &counts, &mut tt);
        walk(&tt, blk.orig_ptr, &mut expected);
        let fl = fl_of(&ll);
        for (wi, &limit) in WIDTHS.iter().enumerate() {
            let mask = anchors_of(&ll, orig_ptr, limit);
            let row = census(&ll, &fl, orig_ptr, &mask, &expected);
            let bound = row.a + row.d + row.e;
            println!(
                "{idx}\t{n}\t{r}\t{rn:.5}\t{}\t{limit}\t{}\t{}\t{}\t{}\t{bound}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                primary as u8,
                row.m,
                row.a,
                row.d,
                row.e,
                row.bands,
                row.bands_w2,
                row.anchors_w2,
                row.dict_bytes,
                row.distinct,
                row.word_bytes,
                row.visits,
                row.ff_steps,
                row.ff_max
            );
            let (all, prim) = &mut aggs[wi];
            for g in [Some(all), if primary { Some(prim) } else { None }]
                .into_iter()
                .flatten()
            {
                g.blocks += 1;
                g.n += n as u64;
                g.r += r;
                g.m += row.m;
                g.bound += bound;
                g.d += row.d;
                g.bands += row.bands;
                g.bands_w2 += row.bands_w2;
                g.anchors_w2 += row.anchors_w2;
                g.dict_bytes += row.dict_bytes;
                g.word_bytes += row.word_bytes;
                g.visits += row.visits;
                g.ff_steps += row.ff_steps;
                g.ff_max = g.ff_max.max(row.ff_max);
                for h in 0..7 {
                    g.hist[h] += row.hist[h];
                }
            }
        }
        idx += 1;
        syms = blk.syms;
    }
    for (wi, &limit) in WIDTHS.iter().enumerate() {
        for (name, g) in [("all", &aggs[wi].0), ("primary", &aggs[wi].1)] {
            if g.blocks == 0 {
                continue;
            }
            let ratio = g.bands as f64 / g.m as f64;
            let verdict = if limit != PRIMARY || name != "primary" {
                "reported only"
            } else if 16 * g.bands <= 4 * g.m {
                "PASS (B <= m/4)"
            } else if 12 * g.bands > 4 * g.m {
                "OBSTRUCTION (B > m/3)"
            } else {
                "INCONCLUSIVE (m/4 < B <= m/3)"
            };
            eprintln!(
                "width<={limit} {name}: blocks={} n={} r={} d={} (d/(r-blocks)={:.4}) m={} (m/n={:.4}) \
                 bound={} bands={} B/m={:.4} B/bound={:.4} bands_w2={} anchors_in_w2={:.4} \
                 edge_table={}B band12={}B band16={}B dict={}B word_bytes={} visits={} \
                 ff_steps/visit={:.4} ff_max={} hist[1,2,3-4,5-8,9-16,17-64,65+]={:?} => {}",
                g.blocks,
                g.n,
                g.r,
                g.d,
                g.d as f64 / (g.r - g.blocks) as f64,
                g.m,
                g.m as f64 / g.n as f64,
                g.bound,
                g.bands,
                ratio,
                g.bands as f64 / g.bound as f64,
                g.bands_w2,
                g.anchors_w2 as f64 / g.m as f64,
                4 * g.m,
                12 * g.bands,
                16 * g.bands,
                g.dict_bytes,
                g.word_bytes,
                g.visits,
                g.ff_steps as f64 / g.visits as f64,
                g.ff_max,
                g.hist,
                verdict
            );
        }
    }
}
