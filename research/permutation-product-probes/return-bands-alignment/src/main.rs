//! Exact BWT band decomposition and anchor-alignment census on real bzip2 blocks.
//!
//! Frozen registration: registration.md beside this crate.
//! Standalone diagnostic: no timings, no `src/` changes, `#![forbid(unsafe_code)]`.
//!
//! Usage: return-bands-alignment <file.bz2> > census.tsv  (summary on stderr)

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{HashMap, HashSet};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Family {
    LLe16,
    FlLe16,
    FlGe64,
    FlGe256,
    FlGe1024,
    LGe64,
    LGe256,
    LGe1024,
    FBucketTop1,
    Prefix12Pct,
    AllRows,
}

const FAMILIES: [Family; 11] = [
    Family::LLe16,
    Family::FlLe16,
    Family::FlGe64,
    Family::FlGe256,
    Family::FlGe1024,
    Family::LGe64,
    Family::LGe256,
    Family::LGe1024,
    Family::FBucketTop1,
    Family::Prefix12Pct,
    Family::AllRows,
];

impl Family {
    fn name(self) -> &'static str {
        match self {
            Family::LLe16 => "l_le_16",
            Family::FlLe16 => "fl_le_16",
            Family::FlGe64 => "fl_ge_64",
            Family::FlGe256 => "fl_ge_256",
            Family::FlGe1024 => "fl_ge_1024",
            Family::LGe64 => "l_ge_64",
            Family::LGe256 => "l_ge_256",
            Family::LGe1024 => "l_ge_1024",
            Family::FBucketTop1 => "fbucket_top1",
            Family::Prefix12Pct => "prefix_12pct",
            Family::AllRows => "all_rows",
        }
    }

    fn is_l_run_aligned(self) -> bool {
        matches!(
            self,
            Family::LLe16 | Family::LGe64 | Family::LGe256 | Family::LGe1024
        )
    }

    fn is_sparse_candidate(self) -> bool {
        !matches!(self, Family::LLe16 | Family::AllRows)
    }
}

#[derive(Default, Clone)]
struct Agg {
    blocks: u64,
    n: u64,
    r: u64,
    m: u64,
    a: u64,
    d_reach: u64,
    e_reach: u64,
    a_f: u64,
    r_hit: u64,
    bands: u64,
    bands_w2: u64,
    anchors_w2: u64,
    dict_bytes: u64,
    distinct_words: u64,
    one_use_dict_bytes: u64,
    word_bytes: u64,
    visits: u64,
    ff_steps: u64,
    ff_max: u64,
}

struct BlockGeom {
    fl: Vec<u32>,
    lf: Vec<u32>,
    f_byte: Vec<u8>,
    fl_run_id: Vec<u32>,
    fl_runs: Vec<(usize, usize)>,
    l_runs: Vec<(usize, usize)>,
    top1_bucket: (usize, usize),
}

fn build_geom(l: &[u8]) -> BlockGeom {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    let mut top1_c = 0usize;
    let mut top1_cnt = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        if counts[c] > top1_cnt {
            top1_cnt = counts[c];
            top1_c = c;
        }
        acc += counts[c];
    }
    let top1_bucket = (starts[top1_c], starts[top1_c] + counts[top1_c]);
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        let s = starts[c];
        let e = s + counts[c];
        f_byte[s..e].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut lf = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        lf[y] = x as u32;
        pos[b as usize] = x + 1;
    }
    // Maximal L-runs
    let mut l_runs = Vec::new();
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        l_runs.push((i, j));
        i = j;
    }
    // Maximal FL-runs and fl_run_id
    let mut fl_run_id = vec![0u32; n];
    let mut fl_runs = Vec::new();
    let mut rid = 0u32;
    let mut start = 0usize;
    for x in 1..n {
        if f_byte[x] != f_byte[x - 1] || fl[x] != fl[x - 1].wrapping_add(1) {
            fl_runs.push((start, x));
            start = x;
            rid += 1;
        }
        fl_run_id[x] = rid;
    }
    if n > 0 {
        fl_runs.push((start, n));
    }
    assert_eq!(fl_runs.len(), l_runs.len(), "FL-runs != L-runs");
    BlockGeom {
        fl,
        lf,
        f_byte,
        fl_run_id,
        fl_runs,
        l_runs,
        top1_bucket,
    }
}

fn build_mask(fam: Family, geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &mut [bool]) {
    mask.fill(false);
    match fam {
        Family::LLe16 => {
            for &(s, e) in &geom.l_runs {
                if e - s <= 16 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::FlLe16 => {
            for &(s, e) in &geom.fl_runs {
                if e - s <= 16 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::FlGe64 => {
            for &(s, e) in &geom.fl_runs {
                if e - s >= 64 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::FlGe256 => {
            for &(s, e) in &geom.fl_runs {
                if e - s >= 256 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::FlGe1024 => {
            for &(s, e) in &geom.fl_runs {
                if e - s >= 1024 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::LGe64 => {
            for &(s, e) in &geom.l_runs {
                if e - s >= 64 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::LGe256 => {
            for &(s, e) in &geom.l_runs {
                if e - s >= 256 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::LGe1024 => {
            for &(s, e) in &geom.l_runs {
                if e - s >= 1024 {
                    mask[s..e].fill(true);
                }
            }
        }
        Family::FBucketTop1 => {
            let (s, e) = geom.top1_bucket;
            mask[s..e].fill(true);
        }
        Family::Prefix12Pct => {
            let end = n / 8;
            mask[0..end].fill(true);
        }
        Family::AllRows => {
            mask.fill(true);
        }
    }
    mask[orig_ptr] = true;
}

struct Row {
    m: u64,
    a: u64,
    d_reach: u64,
    e_reach: u64,
    a_f: u64,
    r_hit: u64,
    bands: u64,
    bands_w2: u64,
    anchors_w2: u64,
    dict_bytes: u64,
    distinct_words: u64,
    one_use_dict_bytes: u64,
    word_bytes: u64,
    visits: u64,
    ff_steps: u64,
    ff_max: u64,
}

fn census(
    fam: Family,
    l: &[u8],
    geom: &BlockGeom,
    orig_ptr: usize,
    mask: &[bool],
    expected: &[u8],
) -> Row {
    let n = l.len();
    let fl = &geom.fl;
    let lf = &geom.lf;
    let f_byte = &geom.f_byte;
    let is_d_break = |z: usize| f_byte[z] != f_byte[z - 1] || fl[z] != fl[z - 1].wrapping_add(1);

    let anchors: Vec<usize> = (0..n).filter(|&x| mask[x]).collect();
    let m = anchors.len() as u64;

    // Exact BWT band decomposition quantities: a, d_reach, e_reach, a_F, r_hit
    let mut a = 0u64;
    let mut a_f = 0u64;
    let mut r_hit = 0u64;
    let mut last_rid = u32::MAX;
    for &x in &anchors {
        if x == 0 || !mask[x - 1] {
            a += 1;
            a_f += 1;
        } else if is_d_break(x) {
            a_f += 1;
        }
        let rid = geom.fl_run_id[x];
        if rid != last_rid {
            r_hit += 1;
            last_rid = rid;
        }
    }

    let trace_back = |start_z: usize| -> bool {
        if l[start_z - 1] != l[start_z] {
            return false;
        }
        let mut u = lf[start_z] as usize;
        debug_assert!(u > 0 && lf[start_z - 1] as usize == u - 1);
        let mut steps = 0usize;
        while steps <= n {
            if mask[u - 1] && mask[u] {
                return true;
            }
            if mask[u - 1] != mask[u] {
                return false;
            }
            if l[u - 1] != l[u] {
                return false;
            }
            u = lf[u] as usize;
            steps += 1;
        }
        false
    };

    let mut d_reach = 0u64;
    let mut e_reach = 0u64;
    for z in 1..n {
        if mask[z - 1] != mask[z] {
            if trace_back(z) {
                e_reach += 1;
            }
        } else if is_d_break(z) && ((mask[z - 1] && mask[z]) || trace_back(z)) {
            d_reach += 1;
        }
    }

    // Words and destinations, one walk per anchor in row order
    let mut wbuf: Vec<u8> = Vec::with_capacity(n);
    let mut wpos: Vec<(u32, u32)> = vec![(0, 0); n];
    let mut dest: Vec<u32> = vec![u32::MAX; n];
    for &x in &anchors {
        let start = wbuf.len();
        let mut y = x;
        loop {
            wbuf.push(f_byte[y]);
            y = fl[y] as usize;
            if mask[y] {
                break;
            }
        }
        wpos[x] = (start as u32, (wbuf.len() - start) as u32);
        dest[x] = y as u32;
    }
    let word = |x: usize| -> &[u8] {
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
    let b = lo.len() as u64;

    // Invariants (VOID if any fails)
    let covered: u64 = width.iter().map(|&w| w as u64).sum();
    assert_eq!(covered, m, "coverage mismatch on {}", fam.name());
    assert_eq!(
        b,
        a + d_reach + e_reach,
        "exact BWT identity failed on {}: B={b} != a({a})+d_reach({d_reach})+e_reach({e_reach})",
        fam.name()
    );
    assert!(
        b >= a_f && a_f >= r_hit,
        "step-0 lower bound failed on {}: B={b}, a_F={a_f}, r_hit={r_hit}",
        fam.name()
    );
    if fam.is_l_run_aligned() {
        assert!(
            e_reach <= 2,
            "L-run union corollary failed on {}: e_reach={e_reach}",
            fam.name()
        );
    }
    if fam == Family::AllRows {
        assert_eq!(b, geom.l_runs.len() as u64, "all_rows B != r");
    }

    // Dictionary over all anchors (length >= 2), matching return-bands-census
    let mut distinct_all: HashSet<&[u8]> = HashSet::new();
    if fam != Family::AllRows {
        for &x in &anchors {
            let w = word(x);
            if w.len() >= 2 {
                distinct_all.insert(w);
            }
        }
    }
    let dict_bytes: u64 = distinct_all.iter().map(|w| w.len() as u64).sum();
    let distinct_words = distinct_all.len() as u64;

    // Band walk reconstruction + orbit word-use counts + fast-forward stats
    let band_of = |row: u32| lo.partition_point(|&s| s <= row) - 1;
    let dest_band: Vec<usize> = (0..lo.len())
        .map(|i| band_of((lo[i] as i64 + shift[i]) as u32))
        .collect();
    let mut out: Vec<u8> = Vec::with_capacity(n + 64);
    let mut bi = band_of(orig_ptr as u32);
    let mut row = orig_ptr as u32;
    let (mut visits, mut ff_steps, mut ff_max) = (0u64, 0u64, 0u64);
    let mut orbit_word_counts: HashMap<&[u8], u32> = HashMap::new();
    let b_usize = lo.len();
    while out.len() < n {
        assert!(
            row >= lo[bi] && row < lo[bi] + width[bi],
            "row outside band on {}",
            fam.name()
        );
        let w = word(lo[bi] as usize);
        out.extend_from_slice(w);
        if w.len() >= 2 {
            *orbit_word_counts.entry(w).or_insert(0) += 1;
        }
        visits += 1;
        let next = (row as i64 + shift[bi]) as u32;
        let mut c = dest_band[bi];
        let mut steps = 0u64;
        while c + 1 < b_usize && lo[c + 1] <= next {
            c += 1;
            steps += 1;
        }
        ff_steps += steps;
        ff_max = ff_max.max(steps);
        bi = c;
        row = next;
    }
    out.truncate(n);
    assert!(
        out == expected,
        "band walk output differs from bwt::walk on {}",
        fam.name()
    );
    let one_use_dict_bytes: u64 = orbit_word_counts
        .iter()
        .filter(|(_, &cnt)| cnt == 1)
        .map(|(w, _)| w.len() as u64)
        .sum();

    let (mut bands_w2, mut anchors_w2) = (0u64, 0u64);
    for &w in &width {
        if w >= 2 {
            bands_w2 += 1;
            anchors_w2 += w as u64;
        }
    }

    Row {
        m,
        a,
        d_reach,
        e_reach,
        a_f,
        r_hit,
        bands: b,
        bands_w2,
        anchors_w2,
        dict_bytes,
        distinct_words,
        one_use_dict_bytes,
        word_bytes: wbuf.len() as u64,
        visits,
        ff_steps,
        ff_max,
    }
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: return-bands-alignment <file.bz2>");
    let data = std::fs::read(&path).expect("read");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();
    let mut aggs: Vec<(Agg, Agg)> = vec![(Agg::default(), Agg::default()); FAMILIES.len()];

    println!(
        "block\tn\tr\tr_over_n\tprimary\tfamily\tm\ta\td_reach\te_reach\ta_f\tr_hit\tbands\tbands_w2\tanchors_w2\tdict_bytes\tdistinct_words\tone_use_dict_bytes\tword_bytes\tvisits\tff_steps\tff_max"
    );

    let mut idx = 0usize;
    let mut mask = Vec::new();
    while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&blk, &mut ll, &mut counts, k).unwrap();
        let orig_ptr = blk.orig_ptr as usize;
        let n = ll.len();
        let geom = build_geom(&ll);
        let r = geom.l_runs.len() as u64;
        let rn = r as f64 / n as f64;
        let primary = (1.0 / 64.0..0.21).contains(&rn);

        let mut expected = Vec::new();
        build(&ll, &counts, &mut tt);
        walk(&tt, blk.orig_ptr, &mut expected);

        mask.resize(n, false);
        for (fi, &fam) in FAMILIES.iter().enumerate() {
            build_mask(fam, &geom, n, orig_ptr, &mut mask);
            let row = census(fam, &ll, &geom, orig_ptr, &mask, &expected);
            println!(
                "{idx}\t{n}\t{r}\t{rn:.5}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                primary as u8,
                fam.name(),
                row.m,
                row.a,
                row.d_reach,
                row.e_reach,
                row.a_f,
                row.r_hit,
                row.bands,
                row.bands_w2,
                row.anchors_w2,
                row.dict_bytes,
                row.distinct_words,
                row.one_use_dict_bytes,
                row.word_bytes,
                row.visits,
                row.ff_steps,
                row.ff_max
            );
            let (all, prim) = &mut aggs[fi];
            for g in [Some(all), if primary { Some(prim) } else { None }]
                .into_iter()
                .flatten()
            {
                g.blocks += 1;
                g.n += n as u64;
                g.r += r;
                g.m += row.m;
                g.a += row.a;
                g.d_reach += row.d_reach;
                g.e_reach += row.e_reach;
                g.a_f += row.a_f;
                g.r_hit += row.r_hit;
                g.bands += row.bands;
                g.bands_w2 += row.bands_w2;
                g.anchors_w2 += row.anchors_w2;
                g.dict_bytes += row.dict_bytes;
                g.distinct_words += row.distinct_words;
                g.one_use_dict_bytes += row.one_use_dict_bytes;
                g.word_bytes += row.word_bytes;
                g.visits += row.visits;
                g.ff_steps += row.ff_steps;
                g.ff_max = g.ff_max.max(row.ff_max);
            }
        }
        idx += 1;
        syms = blk.syms;
    }

    // Verify reproduction of return-band-census control on primary l_le_16
    let ctrl = &aggs[0].1;
    assert_eq!(ctrl.m, 26_567_581, "l_le_16 primary m mismatch");
    assert_eq!(ctrl.bands, 14_438_638, "l_le_16 primary B mismatch");
    let ctrl_total = 4 * ctrl.m + ctrl.dict_bytes;

    let mut any_pass = false;
    for (fi, &fam) in FAMILIES.iter().enumerate() {
        for (pop, g) in [("all", &aggs[fi].0), ("primary", &aggs[fi].1)] {
            if g.blocks == 0 {
                continue;
            }
            let edge_total = 4 * g.m + g.dict_bytes;
            let band16_total = 16 * g.bands + g.dict_bytes;
            let band12_total = 12 * g.bands + g.dict_bytes;
            let pass_ratio = 16 * g.bands <= 4 * g.m;
            let pass_total = band16_total <= ctrl_total;
            let pass_sparse = 2 * g.visits <= g.n;
            let status = if pop != "primary" {
                "reported only"
            } else if !fam.is_sparse_candidate() {
                if fam == Family::LLe16 {
                    "control (reproduces return-band-census)"
                } else {
                    "dense endpoint (reported only)"
                }
            } else if pass_ratio && pass_total && pass_sparse {
                any_pass = true;
                "PASS (sparse witness)"
            } else {
                "FAIL"
            };
            eprintln!(
                "{:<13} {:<7} blk={} m/n={:.4} B={} B/m={:.4} B/r={:.4} r_hit={} a={} d_reach={} e_reach={} \
                 4m={:.2}MB 16B={:.2}MB dict={:.2}MB (1use={:.1}%) edge_tot={:.2}MB band16_tot={:.2}MB band12_tot={:.2}MB \
                 vis/n={:.4} ff/vis={:.4} ff_max={} [ratio={} tot={} sparse={}] => {}",
                fam.name(),
                pop,
                g.blocks,
                g.m as f64 / g.n as f64,
                g.bands,
                g.bands as f64 / g.m as f64,
                g.bands as f64 / g.r as f64,
                g.r_hit,
                g.a,
                g.d_reach,
                g.e_reach,
                (4 * g.m) as f64 / 1e6,
                (16 * g.bands) as f64 / 1e6,
                g.dict_bytes as f64 / 1e6,
                if g.dict_bytes > 0 {
                    100.0 * g.one_use_dict_bytes as f64 / g.dict_bytes as f64
                } else {
                    0.0
                },
                edge_total as f64 / 1e6,
                band16_total as f64 / 1e6,
                band12_total as f64 / 1e6,
                g.visits as f64 / g.n as f64,
                g.ff_steps as f64 / g.visits as f64,
                g.ff_max,
                pass_ratio,
                pass_total,
                pass_sparse,
                status
            );
        }
    }
    eprintln!(
        "OVERALL PRIMARY SPARSE VERDICT: {} (control l_le_16 4m+dict = {:.2} MB)",
        if any_pass {
            "PASS (at least one sparse band witness)"
        } else {
            "OBSTRUCTION (all 9 sparse candidate families failed)"
        },
        ctrl_total as f64 / 1e6
    );
}
