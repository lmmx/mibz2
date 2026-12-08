//! Nishimoto-Tabei d-balancing and full word-directory census on real bzip2 blocks.
//!
//! Frozen registration: registration.md beside this crate.
//! Standalone diagnostic: no timings, no `src/` changes, `#![forbid(unsafe_code)]`.
//!
//! Usage: return-bands-balanced <file.bz2> > census.tsv  (summary on stderr)

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Bound::Excluded;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Family {
    LLe16,
    FBucketTop1,
    Prefix12Pct,
    AllRows,
}

impl Family {
    fn name(self) -> &'static str {
        match self {
            Family::LLe16 => "l_le_16",
            Family::FBucketTop1 => "fbucket_top1",
            Family::Prefix12Pct => "prefix_12pct",
            Family::AllRows => "all_rows",
        }
    }

    fn is_decision_sparse(self) -> bool {
        matches!(self, Family::FBucketTop1 | Family::Prefix12Pct)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct CellSpec {
    fam: Family,
    d: Option<usize>, // None => unbalanced (d = inf)
}

impl CellSpec {
    fn d_label(self) -> &'static str {
        match self.d {
            None => "inf",
            Some(1) => "1",
            Some(2) => "2",
            Some(4) => "4",
            Some(8) => "8",
            _ => unreachable!(),
        }
    }

    fn is_decision_bearing(self) -> bool {
        self.fam.is_decision_sparse() && matches!(self.d, Some(2 | 4 | 8))
    }
}

const CELLS: [CellSpec; 16] = [
    CellSpec {
        fam: Family::LLe16,
        d: None,
    },
    CellSpec {
        fam: Family::FBucketTop1,
        d: None,
    },
    CellSpec {
        fam: Family::FBucketTop1,
        d: Some(1),
    },
    CellSpec {
        fam: Family::FBucketTop1,
        d: Some(2),
    },
    CellSpec {
        fam: Family::FBucketTop1,
        d: Some(4),
    },
    CellSpec {
        fam: Family::FBucketTop1,
        d: Some(8),
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: Some(1),
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: Some(4),
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: Some(8),
    },
    CellSpec {
        fam: Family::AllRows,
        d: None,
    },
    CellSpec {
        fam: Family::AllRows,
        d: Some(1),
    },
    CellSpec {
        fam: Family::AllRows,
        d: Some(2),
    },
    CellSpec {
        fam: Family::AllRows,
        d: Some(4),
    },
    CellSpec {
        fam: Family::AllRows,
        d: Some(8),
    },
];

const FAMILIES: [Family; 4] = [
    Family::LLe16,
    Family::FBucketTop1,
    Family::Prefix12Pct,
    Family::AllRows,
];

struct BlockGeom {
    fl: Vec<u32>,
    f_byte: Vec<u8>,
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
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        pos[b as usize] = x + 1;
    }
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
    BlockGeom {
        fl,
        f_byte,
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

#[derive(Copy, Clone)]
struct Band {
    lo: u32,
    width: u32,
    shift: i32,
    w_start: u32,
    w_len: u32,
}

struct BaseBands {
    m: u64,
    a: u64,
    wbuf: Vec<u8>,
    bands: Vec<Band>,
    dict_bytes: u64,
    distinct_words: u64,
}

fn build_base_bands(fam: Family, geom: &BlockGeom, n: usize, mask: &[bool]) -> BaseBands {
    let fl = &geom.fl;
    let f_byte = &geom.f_byte;
    let anchors: Vec<usize> = (0..n).filter(|&x| mask[x]).collect();
    let m = anchors.len() as u64;

    let mut a = 0u64;
    let mut prev_x: Option<usize> = None;
    for &x in &anchors {
        if prev_x.is_none_or(|p| p + 1 != x) {
            a += 1;
        }
        prev_x = Some(x);
    }

    let mut wbuf: Vec<u8> = Vec::with_capacity(n);
    let mut bands: Vec<Band> = Vec::new();
    let mut prev: Option<usize> = None;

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
        let len = wbuf.len() - start;
        let sx = (y as i64 - x as i64) as i32;

        let joins = if let (Some(p), Some(last)) = (prev, bands.last()) {
            if p + 1 == x && last.shift == sx && last.w_len as usize == len {
                let ls = last.w_start as usize;
                wbuf[ls..ls + len] == wbuf[start..start + len]
            } else {
                false
            }
        } else {
            false
        };

        if joins {
            wbuf.truncate(start);
            bands.last_mut().unwrap().width += 1;
        } else {
            bands.push(Band {
                lo: x as u32,
                width: 1,
                shift: sx,
                w_start: start as u32,
                w_len: len as u32,
            });
        }
        prev = Some(x);
    }

    let covered: u64 = bands.iter().map(|b| b.width as u64).sum();
    assert_eq!(covered, m, "base coverage mismatch on {}", fam.name());
    if fam == Family::AllRows {
        assert_eq!(bands.len(), geom.l_runs.len(), "all_rows B != r");
    }

    let mut distinct_all: HashSet<&[u8]> = HashSet::new();
    if fam != Family::AllRows {
        for b in &bands {
            if b.w_len >= 2 {
                let s = b.w_start as usize;
                let e = s + b.w_len as usize;
                distinct_all.insert(&wbuf[s..e]);
            }
        }
    }
    let dict_bytes: u64 = distinct_all.iter().map(|w| w.len() as u64).sum();
    let distinct_words = distinct_all.len() as u64;

    BaseBands {
        m,
        a,
        wbuf,
        bands,
        dict_bytes,
        distinct_words,
    }
}

/// Independent O(B) two-pointer computation of S = sum_j c(J_j) and max_j c(J_j)
/// directly from sorted input starts and output intervals.
fn check_c_stats(bands: &[Band]) -> (u64, u64) {
    // bands must be sorted by lo ascending and disjoint.
    let mut in_starts: Vec<u32> = Vec::with_capacity(bands.len());
    for (i, b) in bands.iter().enumerate() {
        if i > 0 {
            assert!(
                bands[i - 1].lo + bands[i - 1].width <= b.lo,
                "input bands not sorted/disjoint"
            );
        }
        in_starts.push(b.lo);
    }
    let mut out_intervals: Vec<(u32, u32)> = bands
        .iter()
        .map(|b| {
            let l = (b.lo as i64 + b.shift as i64) as u32;
            (l, l + b.width)
        })
        .collect();
    out_intervals.sort_unstable_by_key(|&(l, _)| l);

    let mut s_sum = 0u64;
    let mut c_max = 0u64;
    let mut idx = 0usize;
    let n_in = in_starts.len();
    for (i, &(l, r)) in out_intervals.iter().enumerate() {
        if i > 0 {
            assert!(out_intervals[i - 1].1 <= l, "output intervals not disjoint");
        }
        while idx < n_in && in_starts[idx] <= l {
            idx += 1;
        }
        let mut c = 0u64;
        while idx < n_in && in_starts[idx] < r {
            c += 1;
            idx += 1;
        }
        s_sum += c;
        if c > c_max {
            c_max = c;
        }
    }
    (s_sum, c_max)
}

#[derive(Copy, Clone)]
struct OutBand {
    in_lo: u32,
    width: u32,
    shift: i32,
    w_start: u32,
    w_len: u32,
}

/// Exact Nishimoto-Tabei d-balancing (trigger c(J) >= 2d + 1, split at q_{d+1}).
/// Returns (balanced_bands_sorted, S0, S_final, splits, c_max_final).
fn d_balance(base: &BaseBands, d: usize) -> (Vec<Band>, u64, u64, u64, u64) {
    let thresh = 2 * d + 1;
    let (s0, _c_max0) = check_c_stats(&base.bands);

    let mut in_starts: BTreeSet<u32> = BTreeSet::new();
    let mut out_map: BTreeMap<u32, OutBand> = BTreeMap::new();
    for b in &base.bands {
        assert!(in_starts.insert(b.lo));
        let out_lo = (b.lo as i64 + b.shift as i64) as u32;
        let prev = out_map.insert(
            out_lo,
            OutBand {
                in_lo: b.lo,
                width: b.width,
                shift: b.shift,
                w_start: b.w_start,
                w_len: b.w_len,
            },
        );
        assert!(prev.is_none(), "duplicate output interval start");
    }

    let mut worklist: VecDeque<u32> = VecDeque::new();
    let mut in_queue: HashSet<u32> = HashSet::new();

    for (&out_lo, ob) in &out_map {
        let out_hi = out_lo + ob.width;
        if in_starts
            .range((Excluded(out_lo), Excluded(out_hi)))
            .take(thresh)
            .count()
            >= thresh
        {
            worklist.push_back(out_lo);
            in_queue.insert(out_lo);
        }
    }

    let mut splits = 0u64;
    let mut buf: Vec<u32> = Vec::with_capacity(thresh);

    while let Some(out_lo) = worklist.pop_front() {
        in_queue.remove(&out_lo);
        let Some(&ob) = out_map.get(&out_lo) else {
            continue;
        };
        let out_hi = out_lo + ob.width;
        buf.clear();
        buf.extend(
            in_starts
                .range((Excluded(out_lo), Excluded(out_hi)))
                .take(thresh)
                .copied(),
        );
        if buf.len() < thresh {
            continue;
        }
        let q_split = buf[d]; // (d+1)-st strict interior input start (0-indexed d)
        let len_left = q_split - out_lo;
        let len_right = ob.width - len_left;
        let p_split = ob.in_lo + len_left;

        // Split output interval at q_split
        out_map.insert(
            out_lo,
            OutBand {
                in_lo: ob.in_lo,
                width: len_left,
                shift: ob.shift,
                w_start: ob.w_start,
                w_len: ob.w_len,
            },
        );
        let prev = out_map.insert(
            q_split,
            OutBand {
                in_lo: p_split,
                width: len_right,
                shift: ob.shift,
                w_start: ob.w_start,
                w_len: ob.w_len,
            },
        );
        assert!(prev.is_none(), "split output start already exists");
        assert!(
            in_starts.insert(p_split),
            "split input start already exists"
        );
        splits += 1;

        // Right child may still be heavy
        if in_starts
            .range((Excluded(q_split), Excluded(q_split + len_right)))
            .take(thresh)
            .count()
            >= thresh
            && in_queue.insert(q_split)
        {
            worklist.push_back(q_split);
        }

        // Output interval strictly containing p_split may have become heavy
        if let Some((&m_lo, &m_ob)) = out_map.range(..=p_split).next_back() {
            if m_lo < p_split
                && p_split < m_lo + m_ob.width
                && in_starts
                    .range((Excluded(m_lo), Excluded(m_lo + m_ob.width)))
                    .take(thresh)
                    .count()
                    >= thresh
                && in_queue.insert(m_lo)
            {
                worklist.push_back(m_lo);
            }
        }
    }

    let mut final_bands: Vec<Band> = out_map
        .values()
        .map(|ob| Band {
            lo: ob.in_lo,
            width: ob.width,
            shift: ob.shift,
            w_start: ob.w_start,
            w_len: ob.w_len,
        })
        .collect();
    final_bands.sort_unstable_by_key(|b| b.lo);

    // Independent O(B) invariant checks
    let covered: u64 = final_bands.iter().map(|b| b.width as u64).sum();
    assert_eq!(covered, base.m, "balanced coverage mismatch");
    let b0 = base.bands.len() as u64;
    let b_bal = final_bands.len() as u64;
    assert_eq!(b_bal, b0 + splits, "B_bal != B0 + splits");

    let (s_fin, c_max_fin) = check_c_stats(&final_bands);
    assert!(s0 <= b0 - base.a, "S0 > B0 - a");
    assert!(s_fin <= s0, "S_final={s_fin} > S0={s0}");
    assert!(
        c_max_fin <= (2 * d) as u64,
        "c_max_fin={c_max_fin} > 2d={}",
        2 * d
    );
    if s0 < thresh as u64 {
        assert_eq!(splits, 0, "splits > 0 when S0 < 2d+1");
    } else {
        let bound = (s0 / d as u64).saturating_sub(1);
        assert!(splits <= bound, "splits={splits} > floor(S0/d)-1={bound}");
    }
    assert!(
        b_bal <= b0 + (b0 - base.a) / d as u64,
        "B_bal exceeded B0 + (B0 - a)/d"
    );

    // Verify dictionary invariance
    if base.distinct_words > 0 {
        let mut dist_bal: HashSet<&[u8]> = HashSet::with_capacity(base.distinct_words as usize);
        for b in &final_bands {
            if b.w_len >= 2 {
                let s = b.w_start as usize;
                let e = s + b.w_len as usize;
                dist_bal.insert(&base.wbuf[s..e]);
            }
        }
        assert_eq!(dist_bal.len() as u64, base.distinct_words, "W_dist changed");
        let db: u64 = dist_bal.iter().map(|w| w.len() as u64).sum();
        assert_eq!(db, base.dict_bytes, "dict_bytes changed");
    }

    (final_bands, s0, s_fin, splits, c_max_fin)
}

struct WalkStats {
    visits: u64,
    lit_visits: u64,
    one_use_visits: u64,
    one_use_words: u64,
    one_use_dict_bytes: u64,
    ff_steps: u64,
    ff_max: u64,
    ff_zero: u64,
    ff_le2: u64,
}

fn verify_walk(
    spec: CellSpec,
    bands: &[Band],
    wbuf: &[u8],
    orig_ptr: usize,
    n: usize,
    expected: &[u8],
) -> WalkStats {
    let b_len = bands.len();
    let lo: Vec<u32> = bands.iter().map(|b| b.lo).collect();
    let band_of = |row: u32| lo.partition_point(|&s| s <= row) - 1;
    let dest_band: Vec<usize> = bands
        .iter()
        .map(|b| band_of((b.lo as i64 + b.shift as i64) as u32))
        .collect();

    let mut out: Vec<u8> = Vec::with_capacity(n + 64);
    let mut bi = band_of(orig_ptr as u32);
    let mut row = orig_ptr as u32;
    let (mut visits, mut lit_visits) = (0u64, 0u64);
    let (mut ff_steps, mut ff_max, mut ff_zero, mut ff_le2) = (0u64, 0u64, 0u64, 0u64);
    let mut orbit_word_counts: HashMap<&[u8], u32> = HashMap::new();

    while out.len() < n {
        let b = &bands[bi];
        assert!(
            row >= b.lo && row < b.lo + b.width,
            "row outside band on {} d={}",
            spec.fam.name(),
            spec.d_label()
        );
        let ws = b.w_start as usize;
        let we = ws + b.w_len as usize;
        let w = &wbuf[ws..we];
        out.extend_from_slice(w);
        if w.len() == 1 {
            lit_visits += 1;
        } else if spec.fam != Family::AllRows {
            *orbit_word_counts.entry(w).or_insert(0) += 1;
        }
        visits += 1;
        let next = (row as i64 + b.shift as i64) as u32;
        let mut c = dest_band[bi];
        let mut steps = 0u64;
        while c + 1 < b_len && lo[c + 1] <= next {
            c += 1;
            steps += 1;
        }
        ff_steps += steps;
        if steps > ff_max {
            ff_max = steps;
        }
        if steps == 0 {
            ff_zero += 1;
        }
        if steps <= 2 {
            ff_le2 += 1;
        }
        bi = c;
        row = next;
    }
    out.truncate(n);
    assert!(
        out == expected,
        "band walk mismatch on {} d={}",
        spec.fam.name(),
        spec.d_label()
    );
    if let Some(d) = spec.d {
        assert!(
            ff_max <= (2 * d) as u64,
            "observed ff_max={ff_max} > 2d={} on {}",
            2 * d,
            spec.fam.name()
        );
    }

    let mut one_use_words = 0u64;
    let mut one_use_dict_bytes = 0u64;
    for (w, &cnt) in &orbit_word_counts {
        if cnt == 1 {
            one_use_words += 1;
            one_use_dict_bytes += w.len() as u64;
        }
    }
    let one_use_visits = one_use_words; // each 1-use word is visited once

    WalkStats {
        visits,
        lit_visits,
        one_use_visits,
        one_use_words,
        one_use_dict_bytes,
        ff_steps,
        ff_max,
        ff_zero,
        ff_le2,
    }
}

#[derive(Default, Clone)]
struct Agg {
    blocks: u64,
    n: u64,
    r: u64,
    m: u64,
    a: u64,
    b0: u64,
    b_bal: u64,
    s0: u64,
    s_fin: u64,
    splits: u64,
    c_max_fin: u64,
    dict_bytes: u64,
    distinct_words: u64,
    one_use_words: u64,
    one_use_dict_bytes: u64,
    visits: u64,
    lit_visits: u64,
    one_use_visits: u64,
    ff_steps: u64,
    ff_max: u64,
    ff_zero: u64,
    ff_le2: u64,
    blk_tot_dir4: Vec<u64>,
    blk_tot_dir8: Vec<u64>,
}

fn pct(sorted: &[u64], num: usize, den: usize) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) * num) / den;
    sorted[idx] as f64 / 1024.0
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: return-bands-balanced <file.bz2>");
    let data = std::fs::read(&path).expect("read");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();
    let mut aggs: Vec<(Agg, Agg)> = vec![(Agg::default(), Agg::default()); CELLS.len()];

    println!(
        "block\tn\tr\tr_over_n\tprimary\tfamily\td\tm\ta\tb0\tb_bal\ts0\ts_fin\tsplits\tc_max_fin\tdict_bytes\tdistinct_words\tone_use_words\tone_use_dict_bytes\tvisits\tlit_visits\tone_use_visits\tff_steps\tff_max\tff_zero\tff_le2"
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

        // Precompute BaseBands once per family per block
        let mut bases: Vec<BaseBands> = Vec::with_capacity(FAMILIES.len());
        for &fam in &FAMILIES {
            build_mask(fam, &geom, n, orig_ptr, &mut mask);
            bases.push(build_base_bands(fam, &geom, n, &mask));
        }

        for (ci, &spec) in CELLS.iter().enumerate() {
            let fi = match spec.fam {
                Family::LLe16 => 0,
                Family::FBucketTop1 => 1,
                Family::Prefix12Pct => 2,
                Family::AllRows => 3,
            };
            let base = &bases[fi];
            let b0 = base.bands.len() as u64;

            let (owned_bal, s0, s_fin, splits, c_max_fin) = match spec.d {
                None => {
                    let (s0, cmax) = check_c_stats(&base.bands);
                    (None, s0, s0, 0u64, cmax)
                }
                Some(d) => {
                    let (bal, s0, sf, sp, cmax) = d_balance(base, d);
                    (Some(bal), s0, sf, sp, cmax)
                }
            };
            let bands_ref: &[Band] = owned_bal.as_deref().unwrap_or(&base.bands);
            let b_bal = bands_ref.len() as u64;
            let ws = verify_walk(spec, bands_ref, &base.wbuf, orig_ptr, n, &expected);

            println!(
                "{idx}\t{n}\t{r}\t{rn:.5}\t{}\t{}\t{}\t{}\t{}\t{b0}\t{b_bal}\t{s0}\t{s_fin}\t{splits}\t{c_max_fin}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                primary as u8,
                spec.fam.name(),
                spec.d_label(),
                base.m,
                base.a,
                base.dict_bytes,
                base.distinct_words,
                ws.one_use_words,
                ws.one_use_dict_bytes,
                ws.visits,
                ws.lit_visits,
                ws.one_use_visits,
                ws.ff_steps,
                ws.ff_max,
                ws.ff_zero,
                ws.ff_le2
            );

            let dir4_blk = if spec.fam == Family::AllRows {
                0
            } else {
                4 * (base.distinct_words + 1)
            };
            let dir8_blk = if spec.fam == Family::AllRows {
                0
            } else {
                8 * base.distinct_words
            };
            let tot_dir4_blk = 16 * b_bal + base.dict_bytes + dir4_blk;
            let tot_dir8_blk = 16 * b_bal + base.dict_bytes + dir8_blk;

            let (all, prim) = &mut aggs[ci];
            for g in [Some(all), if primary { Some(prim) } else { None }]
                .into_iter()
                .flatten()
            {
                g.blocks += 1;
                g.n += n as u64;
                g.r += r;
                g.m += base.m;
                g.a += base.a;
                g.b0 += b0;
                g.b_bal += b_bal;
                g.s0 += s0;
                g.s_fin += s_fin;
                g.splits += splits;
                g.c_max_fin = g.c_max_fin.max(c_max_fin);
                g.dict_bytes += base.dict_bytes;
                g.distinct_words += base.distinct_words;
                g.one_use_words += ws.one_use_words;
                g.one_use_dict_bytes += ws.one_use_dict_bytes;
                g.visits += ws.visits;
                g.lit_visits += ws.lit_visits;
                g.one_use_visits += ws.one_use_visits;
                g.ff_steps += ws.ff_steps;
                g.ff_max = g.ff_max.max(ws.ff_max);
                g.ff_zero += ws.ff_zero;
                g.ff_le2 += ws.ff_le2;
                g.blk_tot_dir4.push(tot_dir4_blk);
                g.blk_tot_dir8.push(tot_dir8_blk);
            }
        }

        idx += 1;
        syms = blk.syms;
    }

    // Exact reproduction checks against return-band-alignment on primary 233 blocks
    let ctrl = &aggs[0].1;
    assert_eq!(ctrl.blocks, 233, "primary block count != 233");
    assert_eq!(ctrl.m, 26_567_581, "l_le_16 primary m mismatch");
    assert_eq!(ctrl.b0, 14_438_638, "l_le_16 primary B mismatch");
    assert_eq!(aggs[1].1.b0, 1_862_661, "fbucket_top1 primary B0 mismatch");
    assert_eq!(aggs[6].1.b0, 2_080_164, "prefix_12pct primary B0 mismatch");
    assert_eq!(aggs[11].1.b0, 15_141_602, "all_rows primary B0 mismatch");

    let ctrl_legacy = 4 * ctrl.m + ctrl.dict_bytes;
    let ctrl_dir4 = ctrl_legacy + 4 * (ctrl.distinct_words + ctrl.blocks);
    let ctrl_dir8 = ctrl_legacy + 8 * ctrl.distinct_words;

    eprintln!(
        "CONTROL l_le_16 primary (233 blks): m={} B={} dict={:.2}MB W_dist={} 4m+dict={:.2}MB +dir4={:.2}MB +dir8={:.2}MB vis={} ff/vis={:.4} ff_max={}",
        ctrl.m,
        ctrl.b0,
        ctrl.dict_bytes as f64 / 1e6,
        ctrl.distinct_words,
        ctrl_legacy as f64 / 1e6,
        ctrl_dir4 as f64 / 1e6,
        ctrl_dir8 as f64 / 1e6,
        ctrl.visits,
        ctrl.ff_steps as f64 / ctrl.visits as f64,
        ctrl.ff_max
    );

    let mut any_pass = false;
    for (ci, &spec) in CELLS.iter().enumerate() {
        let (all_g, prim_g) = &mut aggs[ci];
        for (pop, g) in [("primary", prim_g), ("all", all_g)] {
            if g.blocks == 0 {
                continue;
            }
            g.blk_tot_dir4.sort_unstable();
            g.blk_tot_dir8.sort_unstable();

            let dir4 = if spec.fam == Family::AllRows {
                0
            } else {
                4 * (g.distinct_words + g.blocks)
            };
            let dir8 = if spec.fam == Family::AllRows {
                0
            } else {
                8 * g.distinct_words
            };
            let b16 = 16 * g.b_bal;
            let b16_dict = b16 + g.dict_bytes;
            let tot_dir4 = b16_dict + dir4;
            let tot_dir8 = b16_dict + dir8;
            let ff_per_vis = g.ff_steps as f64 / g.visits as f64;
            let infl = g.b_bal as f64 / g.b0 as f64;

            let pass_nav = spec
                .d
                .is_some_and(|d| ff_per_vis <= 2.0 && g.ff_max <= (2 * d) as u64);
            let pass_subrun = 4 * g.b_bal <= g.r && 16 * g.b_bal <= 4 * g.m;
            let pass_bytes = tot_dir8 <= ctrl_legacy;
            let pass_sparse = 2 * g.visits <= g.n;

            let verdict = if pop != "primary" {
                "all-blocks"
            } else if spec.is_decision_bearing() {
                if pass_nav && pass_subrun && pass_bytes && pass_sparse {
                    any_pass = true;
                    "PASS"
                } else {
                    "FAIL"
                }
            } else if spec.fam == Family::LLe16 {
                "control"
            } else if spec.fam == Family::AllRows {
                "dense-endpoint"
            } else {
                "diagnostic"
            };

            if pop == "primary" {
                eprintln!(
                    "{:<13} d={:<3} B0={:<8} Bbal={:<8} infl={:.4}x Bbal/r={:.4} Bbal/m={:.4} \
                     16B={:.2}MB dict={:.2}MB dir4={:.2}MB dir8={:.2}MB tot4={:.2}MB tot8={:.2}MB \
                     med4={:.1}KiB p95_4={:.1}KiB med8={:.1}KiB p95_8={:.1}KiB \
                     ff/vis={:.4} ff_max={:<4} ff0={:.1}% ff<=2={:.1}% lit_v={:.1}% 1use_v={:.1}% 1use_d={:.1}% \
                     [nav={} sub={} bytes={} sp={}] => {}",
                    spec.fam.name(),
                    spec.d_label(),
                    g.b0,
                    g.b_bal,
                    infl,
                    g.b_bal as f64 / g.r as f64,
                    g.b_bal as f64 / g.m as f64,
                    b16 as f64 / 1e6,
                    g.dict_bytes as f64 / 1e6,
                    dir4 as f64 / 1e6,
                    dir8 as f64 / 1e6,
                    tot_dir4 as f64 / 1e6,
                    tot_dir8 as f64 / 1e6,
                    pct(&g.blk_tot_dir4, 50, 100),
                    pct(&g.blk_tot_dir4, 95, 100),
                    pct(&g.blk_tot_dir8, 50, 100),
                    pct(&g.blk_tot_dir8, 95, 100),
                    ff_per_vis,
                    g.ff_max,
                    100.0 * g.ff_zero as f64 / g.visits as f64,
                    100.0 * g.ff_le2 as f64 / g.visits as f64,
                    100.0 * g.lit_visits as f64 / g.visits as f64,
                    100.0 * g.one_use_visits as f64 / g.visits as f64,
                    if g.dict_bytes > 0 {
                        100.0 * g.one_use_dict_bytes as f64 / g.dict_bytes as f64
                    } else {
                        0.0
                    },
                    pass_nav,
                    pass_subrun,
                    pass_bytes,
                    pass_sparse,
                    verdict
                );
            }
        }
    }
    eprintln!(
        "OVERALL DECISION-BEARING SPARSE VERDICT (d in {{2,4,8}}): {}",
        if any_pass {
            "PASS (balanced navigation + full word-directory bytes below 113.77 MB)"
        } else {
            "OBSTRUCTION (no decision-bearing cell passed all 4 criteria)"
        }
    );
}
