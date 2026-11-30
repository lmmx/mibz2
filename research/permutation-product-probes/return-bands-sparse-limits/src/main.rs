//! Sparse-regime limits of d-balanced labelled return bands and exact band
//! decomposition of RePair F1a/F1b anchor sets on real bzip2 blocks.
//!
//! Frozen registration: registration.md beside this crate.
//! Standalone diagnostic: no timings, no `src/` edits, `#![forbid(unsafe_code)]`.
//!
//! Usage: return-bands-sparse-limits <file.bz2> > census.tsv  (summary on stderr)

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::ops::Bound::Excluded;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Family {
    LLe16,
    FBucketTop1,
    Prefix12Pct,
    Prefix6Pct,
    Prefix4Pct,
    Prefix2p5Pct,
    Prefix1p5Pct,
    Top2Gram,
    Top3Gram,
    Top2Of2Gram,
    Top2GramCap16,
    FBucketTop1Cap16,
    F1aRepairInl16,
    F1bRepairUnb,
}

const FAMILIES: [Family; 14] = [
    Family::LLe16,
    Family::FBucketTop1,
    Family::Prefix12Pct,
    Family::Prefix6Pct,
    Family::Prefix4Pct,
    Family::Prefix2p5Pct,
    Family::Prefix1p5Pct,
    Family::Top2Gram,
    Family::Top3Gram,
    Family::Top2Of2Gram,
    Family::Top2GramCap16,
    Family::FBucketTop1Cap16,
    Family::F1aRepairInl16,
    Family::F1bRepairUnb,
];

impl Family {
    fn name(self) -> &'static str {
        match self {
            Family::LLe16 => "l_le_16",
            Family::FBucketTop1 => "fbucket_top1",
            Family::Prefix12Pct => "prefix_12pct",
            Family::Prefix6Pct => "prefix_6pct",
            Family::Prefix4Pct => "prefix_4pct",
            Family::Prefix2p5Pct => "prefix_2p5pct",
            Family::Prefix1p5Pct => "prefix_1p5pct",
            Family::Top2Gram => "top_2gram",
            Family::Top3Gram => "top_3gram",
            Family::Top2Of2Gram => "top2_2gram",
            Family::Top2GramCap16 => "top_2gram_cap16",
            Family::FBucketTop1Cap16 => "fbucket_top1_cap16",
            Family::F1aRepairInl16 => "f1a_repair_inl16",
            Family::F1bRepairUnb => "f1b_repair_unb",
        }
    }

    fn idx(self) -> usize {
        self as usize
    }

    fn is_q1_decision(self) -> bool {
        matches!(
            self,
            Family::Prefix6Pct
                | Family::Prefix4Pct
                | Family::Prefix2p5Pct
                | Family::Prefix1p5Pct
                | Family::Top2Gram
                | Family::Top3Gram
                | Family::Top2Of2Gram
                | Family::Top2GramCap16
        )
    }

    fn is_q2_decision(self) -> bool {
        matches!(self, Family::F1aRepairInl16 | Family::F1bRepairUnb)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct CellSpec {
    fam: Family,
    d: Option<usize>, // None => unbalanced (d = inf), Some(2) => d = 2
}

impl CellSpec {
    fn d_label(self) -> &'static str {
        match self.d {
            None => "inf",
            Some(2) => "2",
            _ => unreachable!(),
        }
    }
}

const CELLS: [CellSpec; 27] = [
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
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix12Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix6Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix6Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix4Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix4Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix2p5Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix2p5Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Prefix1p5Pct,
        d: None,
    },
    CellSpec {
        fam: Family::Prefix1p5Pct,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Top2Gram,
        d: None,
    },
    CellSpec {
        fam: Family::Top2Gram,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Top3Gram,
        d: None,
    },
    CellSpec {
        fam: Family::Top3Gram,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Top2Of2Gram,
        d: None,
    },
    CellSpec {
        fam: Family::Top2Of2Gram,
        d: Some(2),
    },
    CellSpec {
        fam: Family::Top2GramCap16,
        d: None,
    },
    CellSpec {
        fam: Family::Top2GramCap16,
        d: Some(2),
    },
    CellSpec {
        fam: Family::FBucketTop1Cap16,
        d: None,
    },
    CellSpec {
        fam: Family::FBucketTop1Cap16,
        d: Some(2),
    },
    CellSpec {
        fam: Family::F1aRepairInl16,
        d: None,
    },
    CellSpec {
        fam: Family::F1aRepairInl16,
        d: Some(2),
    },
    CellSpec {
        fam: Family::F1bRepairUnb,
        d: None,
    },
    CellSpec {
        fam: Family::F1bRepairUnb,
        d: Some(2),
    },
];

struct BlockGeom {
    l: Vec<u8>,
    fl: Vec<u32>,
    lf: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_bucket: (usize, usize),
    top1_2gram: (usize, usize),
    top2_2gram: Option<(usize, usize)>,
    top1_3gram: (usize, usize),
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

    // Exact linear scan for contiguous 2-gram and 3-gram BWT intervals (Claim 2a).
    let mut top1_2gram = (0usize, 0usize);
    let mut top2_2gram: Option<(usize, usize)> = None;
    let mut top1_2_len = 0usize;
    let mut top2_2_len = 0usize;
    {
        let mut prev_key: Option<(u8, u8)> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                Some((f_byte[x], f_byte[fl[x] as usize]))
            } else {
                None
            };
            if let (Some(pk), Some(ck)) = (prev_key, key) {
                assert!(ck >= pk, "2-gram BWT order violation");
            }
            if key != prev_key {
                if prev_key.is_some() {
                    let len = x - run_lo;
                    if len > top1_2_len {
                        top2_2_len = top1_2_len;
                        top2_2gram = if top1_2_len > 0 {
                            Some(top1_2gram)
                        } else {
                            None
                        };
                        top1_2_len = len;
                        top1_2gram = (run_lo, x);
                    } else if len > top2_2_len {
                        top2_2_len = len;
                        top2_2gram = Some((run_lo, x));
                    }
                }
                run_lo = x;
                prev_key = key;
            }
        }
    }

    let mut top1_3gram = (0usize, 0usize);
    let mut top1_3_len = 0usize;
    {
        let mut prev_key: Option<(u8, u8, u8)> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                let y1 = fl[x] as usize;
                let y2 = fl[y1] as usize;
                Some((f_byte[x], f_byte[y1], f_byte[y2]))
            } else {
                None
            };
            if let (Some(pk), Some(ck)) = (prev_key, key) {
                assert!(ck >= pk, "3-gram BWT order violation");
            }
            if key != prev_key {
                if prev_key.is_some() {
                    let len = x - run_lo;
                    if len > top1_3_len {
                        top1_3_len = len;
                        top1_3gram = (run_lo, x);
                    }
                }
                run_lo = x;
                prev_key = key;
            }
        }
    }

    BlockGeom {
        l: l.to_vec(),
        fl,
        lf,
        f_byte,
        l_runs,
        top1_bucket,
        top1_2gram,
        top2_2gram,
        top1_3gram,
    }
}

fn apply_cap16(geom: &BlockGeom, base_mask: &[bool], out_mask: &mut [bool]) {
    let n = base_mask.len();
    out_mask.copy_from_slice(base_mask);
    for x in 0..n {
        if !base_mask[x] {
            continue;
        }
        let mut y = geom.fl[x] as usize;
        let mut step = 1usize;
        while !base_mask[y] {
            if step % 16 == 0 {
                out_mask[y] = true;
            }
            y = geom.fl[y] as usize;
            step += 1;
        }
    }
}

/// Exact greedy RePair contraction (`tau = 2`, optional `max_word_len`) on the
/// block's `l_le_16` return graph, preserving `orig_ptr`. Returns surviving
/// original BWT anchor mask.
fn build_repair_mask(
    geom: &BlockGeom,
    n: usize,
    orig_ptr: usize,
    tau: u32,
    max_word_len: usize,
    mask: &mut [bool],
) {
    const NONE: u32 = u32::MAX;
    // Build l_le_16 base anchor set
    let mut base_mask = vec![false; n];
    for &(s, e) in &geom.l_runs {
        if e - s <= 16 {
            base_mask[s..e].fill(true);
        }
    }
    base_mask[orig_ptr] = true;

    let mut anchors: Vec<usize> = Vec::new();
    let mut row_to_u = vec![NONE; n];
    for x in 0..n {
        if base_mask[x] {
            row_to_u[x] = anchors.len() as u32;
            anchors.push(x);
        }
    }
    let m = anchors.len();
    let mark = row_to_u[orig_ptr];
    assert_ne!(mark, NONE);

    let mut next = vec![0u32; m];
    let mut prev = vec![0u32; m];
    let mut code = vec![0u32; m];
    let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut word_len: Vec<u32> = Vec::new();
    let mut tmp_w = Vec::new();

    for (u, &x) in anchors.iter().enumerate() {
        tmp_w.clear();
        let mut y = x;
        loop {
            tmp_w.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            if base_mask[y] {
                break;
            }
        }
        let v = row_to_u[y];
        next[u] = v;
        prev[v as usize] = u as u32;
        let cid = if let Some(&c) = word_map.get(&tmp_w) {
            c
        } else {
            let c = word_len.len() as u32;
            word_len.push(tmp_w.len() as u32);
            word_map.insert(tmp_w.clone(), c);
            c
        };
        code[u] = cid;
    }

    struct PairRec {
        a: u32,
        b: u32,
        count: u32,
        head: u32,
    }

    let mut alive = vec![true; m];
    let mut pairs: Vec<PairRec> = Vec::new();
    let mut pair_map: HashMap<u64, u32> = HashMap::with_capacity(m / 2 + 64);
    let mut occ_pair = vec![NONE; m];
    let mut occ_prev = vec![NONE; m];
    let mut occ_next = vec![NONE; m];
    let mut heap: BinaryHeap<(u32, u32)> = BinaryHeap::new();

    let remove_occ = |u: u32,
                      pairs: &mut [PairRec],
                      occ_pair: &mut [u32],
                      occ_prev: &mut [u32],
                      occ_next: &mut [u32]| {
        let ui = u as usize;
        let pid = occ_pair[ui];
        if pid == NONE {
            return;
        }
        let p = occ_prev[ui];
        let nx = occ_next[ui];
        if p == NONE {
            pairs[pid as usize].head = nx;
        } else {
            occ_next[p as usize] = nx;
        }
        if nx != NONE {
            occ_prev[nx as usize] = p;
        }
        occ_pair[ui] = NONE;
        occ_prev[ui] = NONE;
        occ_next[ui] = NONE;
        pairs[pid as usize].count -= 1;
    };

    let add_occ = |u: u32,
                   alive: &[bool],
                   next: &[u32],
                   code: &[u32],
                   word_len: &[u32],
                   pairs: &mut Vec<PairRec>,
                   pair_map: &mut HashMap<u64, u32>,
                   occ_pair: &mut [u32],
                   occ_prev: &mut [u32],
                   occ_next: &mut [u32],
                   heap: &mut BinaryHeap<(u32, u32)>| {
        let ui = u as usize;
        if !alive[ui] {
            return;
        }
        let v = next[ui];
        if v == mark || v == u || !alive[v as usize] {
            return;
        }
        let ca = code[ui];
        let cb = code[v as usize];
        let combined = word_len[ca as usize] as usize + word_len[cb as usize] as usize;
        if max_word_len > 0 && combined > max_word_len {
            return;
        }
        let key = (u64::from(ca) << 32) | u64::from(cb);
        let pid = match pair_map.get(&key) {
            Some(&id) => id,
            None => {
                let id = pairs.len() as u32;
                pairs.push(PairRec {
                    a: ca,
                    b: cb,
                    count: 0,
                    head: NONE,
                });
                pair_map.insert(key, id);
                id
            }
        };
        let pr = &mut pairs[pid as usize];
        let old_head = pr.head;
        occ_pair[ui] = pid;
        occ_prev[ui] = NONE;
        occ_next[ui] = old_head;
        if old_head != NONE {
            occ_prev[old_head as usize] = u;
        }
        pr.head = u;
        pr.count += 1;
        if pr.count >= tau {
            heap.push((pr.count, u32::MAX - pid));
        }
    };

    for u in 0..m {
        add_occ(
            u as u32,
            &alive,
            &next,
            &code,
            &word_len,
            &mut pairs,
            &mut pair_map,
            &mut occ_pair,
            &mut occ_prev,
            &mut occ_next,
            &mut heap,
        );
    }

    let mut targets: Vec<u32> = Vec::new();
    while let Some((cnt, rev_pid)) = heap.pop() {
        let pid = u32::MAX - rev_pid;
        if cnt < tau {
            break;
        }
        let pr_cnt = pairs[pid as usize].count;
        if pr_cnt != cnt {
            if pr_cnt >= tau {
                heap.push((pr_cnt, rev_pid));
            }
            continue;
        }
        let ca = pairs[pid as usize].a;
        let cb = pairs[pid as usize].b;
        let new_len = word_len[ca as usize] + word_len[cb as usize];
        if max_word_len > 0 && new_len as usize > max_word_len {
            continue;
        }

        // Collect all non-overlapping occurrences currently on this pair's list
        targets.clear();
        let mut cur = pairs[pid as usize].head;
        while cur != NONE {
            targets.push(cur);
            cur = occ_next[cur as usize];
        }
        if targets.len() < tau as usize {
            continue;
        }

        // Verify at least `tau` non-overlapping merges are possible when ca == cb
        let mut valid_count = 0usize;
        if ca == cb {
            let mut blocked: HashSet<u32> = HashSet::new();
            for &u in &targets {
                let v = next[u as usize];
                if alive[u as usize]
                    && alive[v as usize]
                    && v != mark
                    && v != u
                    && code[u as usize] == ca
                    && code[v as usize] == cb
                    && !blocked.contains(&u)
                    && !blocked.contains(&v)
                {
                    blocked.insert(u);
                    blocked.insert(v);
                    valid_count += 1;
                }
            }
            if valid_count < tau as usize {
                // Remove stale self-overlapping occurrences from this pair
                continue;
            }
        }

        let new_code = word_len.len() as u32;
        word_len.push(new_len);

        for &u in &targets {
            let ui = u as usize;
            if !alive[ui] {
                continue;
            }
            let v = next[ui];
            let vi = v as usize;
            if !alive[vi] || v == mark || v == u || code[ui] != ca || code[vi] != cb {
                continue;
            }
            let pu = prev[ui];
            let w = next[vi];

            if pu != u && pu != v {
                remove_occ(pu, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);
            }
            remove_occ(u, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);
            remove_occ(v, &mut pairs, &mut occ_pair, &mut occ_prev, &mut occ_next);

            alive[vi] = false;
            code[ui] = new_code;
            next[ui] = w;
            prev[w as usize] = u;

            if pu != u && alive[pu as usize] {
                add_occ(
                    pu,
                    &alive,
                    &next,
                    &code,
                    &word_len,
                    &mut pairs,
                    &mut pair_map,
                    &mut occ_pair,
                    &mut occ_prev,
                    &mut occ_next,
                    &mut heap,
                );
            }
            add_occ(
                u,
                &alive,
                &next,
                &code,
                &word_len,
                &mut pairs,
                &mut pair_map,
                &mut occ_pair,
                &mut occ_prev,
                &mut occ_next,
                &mut heap,
            );
        }
    }

    mask.fill(false);
    for (u, &x) in anchors.iter().enumerate() {
        if alive[u] {
            mask[x] = true;
        }
    }
    assert!(mask[orig_ptr]);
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
            mask[0..(n / 8)].fill(true);
        }
        Family::Prefix6Pct => {
            mask[0..(n / 16)].fill(true);
        }
        Family::Prefix4Pct => {
            mask[0..(n / 25)].fill(true);
        }
        Family::Prefix2p5Pct => {
            mask[0..(n / 40)].fill(true);
        }
        Family::Prefix1p5Pct => {
            mask[0..(n / 64)].fill(true);
        }
        Family::Top2Gram => {
            let (s, e) = geom.top1_2gram;
            mask[s..e].fill(true);
        }
        Family::Top3Gram => {
            let (s, e) = geom.top1_3gram;
            mask[s..e].fill(true);
        }
        Family::Top2Of2Gram => {
            let (s1, e1) = geom.top1_2gram;
            mask[s1..e1].fill(true);
            if let Some((s2, e2)) = geom.top2_2gram {
                mask[s2..e2].fill(true);
            }
        }
        Family::Top2GramCap16 => {
            let mut base = vec![false; n];
            let (s, e) = geom.top1_2gram;
            base[s..e].fill(true);
            base[orig_ptr] = true;
            apply_cap16(geom, &base, mask);
        }
        Family::FBucketTop1Cap16 => {
            let mut base = vec![false; n];
            let (s, e) = geom.top1_bucket;
            base[s..e].fill(true);
            base[orig_ptr] = true;
            apply_cap16(geom, &base, mask);
        }
        Family::F1aRepairInl16 => {
            build_repair_mask(geom, n, orig_ptr, 2, 16, mask);
        }
        Family::F1bRepairUnb => {
            build_repair_mask(geom, n, orig_ptr, 2, 0, mask);
        }
    }
    mask[orig_ptr] = true;
}

/// Independent exact BWT band decomposition: (a, d_reach, e_reach).
fn exact_bwt_decomp(geom: &BlockGeom, mask: &[bool]) -> (u64, u64, u64) {
    let n = mask.len();
    let l = &geom.l;
    let f = &geom.f_byte;
    let fl = &geom.fl;
    let lf = &geom.lf;

    let mut a = 0u64;
    for x in 0..n {
        if mask[x] && (x == 0 || !mask[x - 1]) {
            a += 1;
        }
    }

    let trace_back = |start_z: usize| -> bool {
        if l[start_z - 1] != l[start_z] {
            return false;
        }
        let mut u = lf[start_z] as usize;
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
        } else if f[z] != f[z - 1] || fl[z] != fl[z - 1] + 1 {
            if mask[z - 1] && mask[z] {
                d_reach += 1;
            } else if trace_back(z) {
                d_reach += 1;
            }
        }
    }
    (a, d_reach, e_reach)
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
    d_reach: u64,
    e_reach: u64,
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

    let (a, d_reach, e_reach) = exact_bwt_decomp(geom, mask);
    assert!(
        e_reach <= 2 * a,
        "Claim 1c violation on {}: e_reach={} > 2*a={}",
        fam.name(),
        e_reach,
        2 * a
    );
    if matches!(fam, Family::Top2Gram | Family::Top3Gram) {
        assert!(
            a <= 2 && e_reach <= 4,
            "Claim 2a violation on {}: a={} e_reach={}",
            fam.name(),
            a,
            e_reach
        );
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
        if matches!(fam, Family::Top2GramCap16 | Family::FBucketTop1Cap16) {
            assert!(len <= 16, "cap16 violation on {}: len={}", fam.name(), len);
        }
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
    assert_eq!(covered, m, "coverage mismatch on {}", fam.name());
    assert_eq!(
        bands.len() as u64,
        a + d_reach + e_reach,
        "exact BWT band identity mismatch on {}: B={} != {}+{}+{}",
        fam.name(),
        bands.len(),
        a,
        d_reach,
        e_reach
    );

    let mut distinct_all: HashSet<&[u8]> = HashSet::new();
    for b in &bands {
        if b.w_len >= 2 {
            let s = b.w_start as usize;
            let e = s + b.w_len as usize;
            distinct_all.insert(&wbuf[s..e]);
        }
    }
    let dict_bytes: u64 = distinct_all.iter().map(|w| w.len() as u64).sum();
    let distinct_words = distinct_all.len() as u64;

    BaseBands {
        m,
        a,
        d_reach,
        e_reach,
        wbuf,
        bands,
        dict_bytes,
        distinct_words,
    }
}

fn check_c_stats(bands: &[Band]) -> (u64, u64) {
    let mut in_starts: Vec<u32> = Vec::with_capacity(bands.len());
    for (i, b) in bands.iter().enumerate() {
        if i > 0 {
            assert!(bands[i - 1].lo + bands[i - 1].width <= b.lo);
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
            assert!(out_intervals[i - 1].1 <= l);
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

fn d_balance(base: &BaseBands, d: usize) -> (Vec<Band>, u64, u64, u64, u64) {
    let thresh = 2 * d + 1;
    let (s0, _) = check_c_stats(&base.bands);
    let b0 = base.bands.len() as u64;
    assert!(s0 <= b0 - base.a, "S0 > B0 - a");

    let mut in_starts: BTreeSet<u32> = BTreeSet::new();
    let mut out_map: BTreeMap<u32, OutBand> = BTreeMap::new();
    for b in &base.bands {
        assert!(in_starts.insert(b.lo));
        let out_lo = (b.lo as i64 + b.shift as i64) as u32;
        assert!(out_map
            .insert(
                out_lo,
                OutBand {
                    in_lo: b.lo,
                    width: b.width,
                    shift: b.shift,
                    w_start: b.w_start,
                    w_len: b.w_len,
                },
            )
            .is_none());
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
        let q_split = buf[d];
        let len_left = q_split - out_lo;
        let len_right = ob.width - len_left;
        let p_split = ob.in_lo + len_left;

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
        assert!(out_map
            .insert(
                q_split,
                OutBand {
                    in_lo: p_split,
                    width: len_right,
                    shift: ob.shift,
                    w_start: ob.w_start,
                    w_len: ob.w_len,
                },
            )
            .is_none());
        assert!(in_starts.insert(p_split));
        splits += 1;

        if in_starts
            .range((Excluded(q_split), Excluded(q_split + len_right)))
            .take(thresh)
            .count()
            >= thresh
            && in_queue.insert(q_split)
        {
            worklist.push_back(q_split);
        }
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

    let covered: u64 = final_bands.iter().map(|b| b.width as u64).sum();
    assert_eq!(covered, base.m);
    assert_eq!(final_bands.len() as u64, b0 + splits);

    let (s_fin, c_max_fin) = check_c_stats(&final_bands);
    assert!(c_max_fin <= 2 * d as u64, "c_max_fin > 2d");
    assert!(s_fin <= s0, "S_final > S0");
    let max_splits = if s0 < thresh as u64 {
        0
    } else {
        (s0 / d as u64).saturating_sub(1)
    };
    assert!(
        splits <= max_splits,
        "splits {} > max_splits {}",
        splits,
        max_splits
    );

    // Check dictionary invariance
    let mut distinct_fin: HashSet<&[u8]> = HashSet::new();
    for b in &final_bands {
        if b.w_len >= 2 {
            let s = b.w_start as usize;
            let e = s + b.w_len as usize;
            distinct_fin.insert(&base.wbuf[s..e]);
        }
    }
    let dict_fin: u64 = distinct_fin.iter().map(|w| w.len() as u64).sum();
    assert_eq!(dict_fin, base.dict_bytes);
    assert_eq!(distinct_fin.len() as u64, base.distinct_words);

    (final_bands, s0, s_fin, splits, c_max_fin)
}

struct WalkStats {
    visits: u64,
    lit_visits: u64,
    one_use_words: u64,
    one_use_dict_bytes: u64,
    one_use_visits: u64,
    reused_dict_bytes: u64,
    reused_emit_bytes: u64,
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
    let nb = bands.len();
    let starts: Vec<u32> = bands.iter().map(|b| b.lo).collect();
    let dst_band: Vec<u32> = bands
        .iter()
        .map(|b| {
            let dst_lo = (b.lo as i64 + b.shift as i64) as u32;
            let j = starts.partition_point(|&s| s <= dst_lo) - 1;
            debug_assert!(dst_lo >= bands[j].lo && dst_lo < bands[j].lo + bands[j].width);
            j as u32
        })
        .collect();

    let mut out = Vec::with_capacity(n);
    let mut word_freq: HashMap<&[u8], u64> = HashMap::new();
    let mut x = orig_ptr as u32;
    let mut b_idx = starts.partition_point(|&s| s <= x) - 1;
    let mut visits = 0u64;
    let mut lit_visits = 0u64;
    let mut ff_steps = 0u64;
    let mut ff_max = 0u64;
    let mut ff_zero = 0u64;
    let mut ff_le2 = 0u64;

    loop {
        let b = &bands[b_idx];
        debug_assert!(x >= b.lo && x < b.lo + b.width);
        let ws = b.w_start as usize;
        let wl = b.w_len as usize;
        let word = &wbuf[ws..ws + wl];
        out.extend_from_slice(word);
        visits += 1;
        if wl == 1 {
            lit_visits += 1;
        } else {
            *word_freq.entry(word).or_insert(0) += 1;
        }

        let next_x = (x as i64 + b.shift as i64) as u32;
        let mut nb_idx = dst_band[b_idx] as usize;
        let mut ff = 0u64;
        while nb_idx + 1 < nb && bands[nb_idx + 1].lo <= next_x {
            nb_idx += 1;
            ff += 1;
        }
        ff_steps += ff;
        if ff > ff_max {
            ff_max = ff;
        }
        if ff == 0 {
            ff_zero += 1;
        }
        if ff <= 2 {
            ff_le2 += 1;
        }
        x = next_x;
        b_idx = nb_idx;
        if x == orig_ptr as u32 || out.len() >= n {
            break;
        }
    }

    assert_eq!(
        out.len(),
        expected.len(),
        "walk length mismatch on {} d={}",
        spec.fam.name(),
        spec.d_label()
    );
    assert_eq!(
        out.as_slice(),
        expected,
        "walk bytes mismatch on {} d={}",
        spec.fam.name(),
        spec.d_label()
    );
    if let Some(d) = spec.d {
        assert!(
            ff_max <= 2 * d as u64,
            "ff_max {} > 2d on {} d={}",
            ff_max,
            spec.fam.name(),
            d
        );
    }

    let mut one_use_words = 0u64;
    let mut one_use_dict_bytes = 0u64;
    let mut one_use_visits = 0u64;
    let mut reused_dict_bytes = 0u64;
    let mut reused_emit_bytes = 0u64;
    for (w, &cnt) in &word_freq {
        if cnt == 1 {
            one_use_words += 1;
            one_use_dict_bytes += w.len() as u64;
            one_use_visits += 1;
        } else {
            reused_dict_bytes += w.len() as u64;
            reused_emit_bytes += (w.len() as u64) * cnt;
        }
    }

    // Claim 2b exact return-word conservation
    assert_eq!(
        lit_visits + one_use_dict_bytes + reused_emit_bytes,
        n as u64,
        "Claim 2b conservation violation on {} d={}",
        spec.fam.name(),
        spec.d_label()
    );

    WalkStats {
        visits,
        lit_visits,
        one_use_words,
        one_use_dict_bytes,
        one_use_visits,
        reused_dict_bytes,
        reused_emit_bytes,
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
    d_reach: u64,
    e_reach: u64,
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
    reused_dict_bytes: u64,
    reused_emit_bytes: u64,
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

fn median_kib(v: &mut [u64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_unstable();
    let mid = v.len() / 2;
    let val = if v.len() % 2 == 1 {
        v[mid] as f64
    } else {
        (v[mid - 1] as f64 + v[mid] as f64) * 0.5
    };
    val / 1024.0
}

fn print_summary(title: &str, aggs: &mut [Agg], ctrl_legacy: u64) {
    eprintln!("\n=== {} ===", title);
    eprintln!(
        "{:<18} {:>3} {:>7} {:>8} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>7} {:>6} {:>7} {:>6}",
        "family", "d", "vis/n", "B_bal", "B/r", "B/m", "16B", "4m", "dict", "U1(MB)", "U1/n%", "tot4", "tot8", "med4K", "ff/vis", "ffmx", "lit%", "verdict"
    );
    for (ci, spec) in CELLS.iter().enumerate() {
        let g = &mut aggs[ci];
        let dir4 = 4 * (g.distinct_words + g.blocks);
        let dir8 = 8 * g.distinct_words;
        let b16 = 16 * g.b_bal;
        let m4 = 4 * g.m;
        let tot4 = b16 + g.dict_bytes + dir4;
        let tot8 = b16 + g.dict_bytes + dir8;
        let med4 = median_kib(&mut g.blk_tot_dir4);
        let vis_n = g.visits as f64 / g.n as f64;
        let b_r = g.b_bal as f64 / g.r as f64;
        let b_m = g.b_bal as f64 / g.m as f64;
        let u1_n = 100.0 * g.one_use_dict_bytes as f64 / g.n as f64;
        let ff_vis = g.ff_steps as f64 / g.visits as f64;
        let lit_pct = 100.0 * g.lit_visits as f64 / g.visits as f64;

        let verdict = if spec.d == Some(2) && spec.fam.is_q1_decision() {
            let c1 = g.visits * 100 <= 6 * g.n;
            let c2 = ff_vis <= 2.0 && g.ff_max <= 4;
            let c3 = 4 * g.b_bal <= g.r && tot8 <= ctrl_legacy;
            let c4 = 4 * g.one_use_dict_bytes <= g.n;
            if c1 && c2 && c3 && c4 {
                "Q1:PASS"
            } else {
                "Q1:FAIL"
            }
        } else if spec.d == Some(2) && spec.fam.is_q2_decision() {
            let c1 = 16 * g.b_bal <= 4 * g.m;
            let c2 = 4 * g.b_bal <= g.r;
            let c3 = ff_vis <= 2.0;
            if c1 && c2 && c3 {
                "Q2:PASS"
            } else {
                "Q2:FAIL"
            }
        } else {
            "diag"
        };

        eprintln!(
            "{:<18} {:>3} {:>7.4} {:>8} {:>7.4} {:>7.4} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>6.2}% {:>7.2} {:>7.2} {:>6.1} {:>7.3} {:>6} {:>6.2}% {:>7}",
            spec.fam.name(),
            spec.d_label(),
            vis_n,
            g.b_bal,
            b_r,
            b_m,
            b16 as f64 / 1e6,
            m4 as f64 / 1e6,
            g.dict_bytes as f64 / 1e6,
            g.one_use_dict_bytes as f64 / 1e6,
            u1_n,
            tot4 as f64 / 1e6,
            tot8 as f64 / 1e6,
            med4,
            ff_vis,
            g.ff_max,
            lit_pct,
            verdict
        );
    }

    eprintln!("\nDecomposition (d = inf base) for {}:", title);
    eprintln!(
        "{:<18} {:>10} {:>10} {:>10} {:>10} {:>10} {:>8} {:>8} {:>8}",
        "family", "m", "a", "d_reach", "e_reach", "B0", "W_dist", "U>=2(MB)", "edge8(MB)"
    );
    for (ci, spec) in CELLS.iter().enumerate() {
        if spec.d.is_some() {
            continue;
        }
        let g = &aggs[ci];
        let edge8 = 4 * g.m + g.dict_bytes + 8 * g.distinct_words;
        eprintln!(
            "{:<18} {:>10} {:>10} {:>10} {:>10} {:>10} {:>8} {:>8.2} {:>8.2}",
            spec.fam.name(),
            g.m,
            g.a,
            g.d_reach,
            g.e_reach,
            g.b0,
            g.distinct_words,
            g.reused_dict_bytes as f64 / 1e6,
            edge8 as f64 / 1e6
        );
    }
}

fn summarize_tsv(tsv_path: &str) {
    let text = std::fs::read_to_string(tsv_path).expect("read tsv");
    let mut aggs_all: Vec<Agg> = vec![Agg::default(); CELLS.len()];
    let mut aggs_prim: Vec<Agg> = vec![Agg::default(); CELLS.len()];
    let mut aggs_held: Vec<Agg> = vec![Agg::default(); CELLS.len()];

    let mut cell_lookup: HashMap<(&str, &str), usize> = HashMap::new();
    for (ci, spec) in CELLS.iter().enumerate() {
        cell_lookup.insert((spec.fam.name(), spec.d_label()), ci);
    }

    let mut rows = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 {
            assert!(line.starts_with("block\tn\t"), "bad TSV header");
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        assert_eq!(p.len(), 30, "expected 30 TSV cols at line {}", li + 1);
        let n: u64 = p[1].parse().unwrap();
        let r: u64 = p[2].parse().unwrap();
        let primary = p[4] == "1";
        let held_out = p[5] == "1";
        let fam = p[6];
        let d_lbl = p[7];
        let ci = *cell_lookup
            .get(&(fam, d_lbl))
            .unwrap_or_else(|| panic!("unknown cell {fam} {d_lbl}"));
        let m: u64 = p[8].parse().unwrap();
        let a: u64 = p[9].parse().unwrap();
        let d_reach: u64 = p[10].parse().unwrap();
        let e_reach: u64 = p[11].parse().unwrap();
        let b0: u64 = p[12].parse().unwrap();
        let b_bal: u64 = p[13].parse().unwrap();
        let s0: u64 = p[14].parse().unwrap();
        let s_fin: u64 = p[15].parse().unwrap();
        let splits: u64 = p[16].parse().unwrap();
        let c_max_fin: u64 = p[17].parse().unwrap();
        let dict_bytes: u64 = p[18].parse().unwrap();
        let distinct_words: u64 = p[19].parse().unwrap();
        let one_use_words: u64 = p[20].parse().unwrap();
        let one_use_dict_bytes: u64 = p[21].parse().unwrap();
        let reused_dict_bytes: u64 = p[22].parse().unwrap();
        let visits: u64 = p[23].parse().unwrap();
        let lit_visits: u64 = p[24].parse().unwrap();
        let one_use_visits: u64 = p[25].parse().unwrap();
        let ff_steps: u64 = p[26].parse().unwrap();
        let ff_max: u64 = p[27].parse().unwrap();
        let ff_zero: u64 = p[28].parse().unwrap();
        let ff_le2: u64 = p[29].parse().unwrap();

        let dir4_blk = 4 * (distinct_words + 1);
        let dir8_blk = 8 * distinct_words;
        let tot_dir4_blk = 16 * b_bal + dict_bytes + dir4_blk;
        let tot_dir8_blk = 16 * b_bal + dict_bytes + dir8_blk;

        let targets = [
            Some(&mut aggs_all[ci]),
            if primary {
                Some(&mut aggs_prim[ci])
            } else {
                None
            },
            if held_out {
                Some(&mut aggs_held[ci])
            } else {
                None
            },
        ];
        for g in targets.into_iter().flatten() {
            g.blocks += 1;
            g.n += n;
            g.r += r;
            g.m += m;
            g.a += a;
            g.d_reach += d_reach;
            g.e_reach += e_reach;
            g.b0 += b0;
            g.b_bal += b_bal;
            g.s0 += s0;
            g.s_fin += s_fin;
            g.splits += splits;
            g.c_max_fin = g.c_max_fin.max(c_max_fin);
            g.dict_bytes += dict_bytes;
            g.distinct_words += distinct_words;
            g.one_use_words += one_use_words;
            g.one_use_dict_bytes += one_use_dict_bytes;
            g.reused_dict_bytes += reused_dict_bytes;
            g.visits += visits;
            g.lit_visits += lit_visits;
            g.one_use_visits += one_use_visits;
            g.ff_steps += ff_steps;
            g.ff_max = g.ff_max.max(ff_max);
            g.ff_zero += ff_zero;
            g.ff_le2 += ff_le2;
            g.blk_tot_dir4.push(tot_dir4_blk);
            g.blk_tot_dir8.push(tot_dir8_blk);
        }
        rows += 1;
    }

    assert_eq!(
        rows,
        431 * CELLS.len(),
        "expected {} rows, got {}",
        431 * CELLS.len(),
        rows
    );
    finish_and_print(&mut aggs_all, &mut aggs_prim, &mut aggs_held);
}

fn finish_and_print(aggs_all: &mut [Agg], aggs_prim: &mut [Agg], aggs_held: &mut [Agg]) {
    let ctrl = &aggs_prim[0];
    assert_eq!(ctrl.blocks, 233, "primary blocks != 233");
    assert_eq!(aggs_held[0].blocks, 116, "held-out blocks != 116");
    assert_eq!(ctrl.m, 26_567_581, "l_le_16 m mismatch");
    assert_eq!(ctrl.b0, 14_438_638, "l_le_16 B mismatch");
    assert_eq!(aggs_prim[1].b0, 1_862_661, "fbucket_top1 B0 mismatch");
    assert_eq!(
        aggs_prim[2].b_bal, 2_461_756,
        "fbucket_top1 d=2 B_bal mismatch"
    );
    assert_eq!(aggs_prim[3].b0, 2_080_164, "prefix_12pct B0 mismatch");
    assert_eq!(
        aggs_prim[4].b_bal, 2_648_185,
        "prefix_12pct d=2 B_bal mismatch"
    );

    let ctrl_legacy = 4 * ctrl.m + ctrl.dict_bytes;
    eprintln!(
        "CONTINUITY OK: {} total blks, 233 primary (n={}, r={}), 116 held-out (n={}, r={}), ctrl_legacy={:.2} MB",
        aggs_all[0].blocks,
        ctrl.n,
        ctrl.r,
        aggs_held[0].n,
        aggs_held[0].r,
        ctrl_legacy as f64 / 1e6
    );

    let held_ctrl_legacy = 4 * aggs_held[0].m + aggs_held[0].dict_bytes;
    let all_ctrl_legacy = 4 * aggs_all[0].m + aggs_all[0].dict_bytes;
    print_summary(
        "PRIMARY 233 BLOCKS (DECISION POPULATION)",
        aggs_prim,
        ctrl_legacy,
    );
    print_summary(
        "HELD-OUT 116 BLOCKS (CATALOG COMPARISON)",
        aggs_held,
        held_ctrl_legacy,
    );
    print_summary("ALL 431 BLOCKS", aggs_all, all_ctrl_legacy);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--summarize" {
        summarize_tsv(&args[2]);
        return;
    }
    let path = args
        .get(1)
        .expect("usage: return-bands-sparse-limits <file.bz2> [--blocks START..END] | --summarize <census.tsv>");
    let mut range: Option<(usize, usize)> = None;
    if args.len() == 4 && args[2] == "--blocks" {
        let (s, e) = args[3].split_once("..").expect("--blocks START..END");
        range = Some((s.parse().unwrap(), e.parse().unwrap()));
    }

    let data = std::fs::read(path).expect("read");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();

    let mut aggs_all: Vec<Agg> = vec![Agg::default(); CELLS.len()];
    let mut aggs_prim: Vec<Agg> = vec![Agg::default(); CELLS.len()];
    let mut aggs_held: Vec<Agg> = vec![Agg::default(); CELLS.len()];

    if range.is_none() || range.unwrap().0 == 0 {
        println!(
            "block\tn\tr\tr_over_n\tprimary\theld_out\tfamily\td\tm\ta\td_reach\te_reach\tb0\tb_bal\ts0\ts_fin\tsplits\tc_max_fin\tdict_bytes\tdistinct_words\tone_use_words\tone_use_dict_bytes\treused_dict_bytes\tvisits\tlit_visits\tone_use_visits\tff_steps\tff_max\tff_zero\tff_le2"
        );
    }

    let mut idx = 0usize;
    let mut prim_idx = 0usize;
    let mut mask = Vec::new();

    while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&blk, &mut ll, &mut counts, k).unwrap();
        let orig_ptr = blk.orig_ptr as usize;
        let n = ll.len();
        let mut r_fast = 0u64;
        if n > 0 {
            r_fast = 1;
            for i in 1..n {
                if ll[i] != ll[i - 1] {
                    r_fast += 1;
                }
            }
        }
        let rn = r_fast as f64 / n as f64;
        let primary = (1.0 / 64.0..0.21).contains(&rn);
        let held_out = primary && prim_idx >= 117;
        if primary {
            prim_idx += 1;
        }

        if let Some((lo, hi)) = range {
            if idx < lo {
                idx += 1;
                syms = blk.syms;
                continue;
            }
            if idx >= hi {
                break;
            }
        }

        let geom = build_geom(&ll);
        let r = geom.l_runs.len() as u64;
        assert_eq!(r, r_fast);

        let mut expected = Vec::new();
        build(&ll, &counts, &mut tt);
        walk(&tt, blk.orig_ptr, &mut expected);

        mask.resize(n, false);

        let mut bases: Vec<BaseBands> = Vec::with_capacity(FAMILIES.len());
        for &fam in &FAMILIES {
            build_mask(fam, &geom, n, orig_ptr, &mut mask);
            bases.push(build_base_bands(fam, &geom, n, &mask));
        }

        for (ci, &spec) in CELLS.iter().enumerate() {
            let base = &bases[spec.fam.idx()];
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
                "{idx}\t{n}\t{r}\t{rn:.5}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{b0}\t{b_bal}\t{s0}\t{s_fin}\t{splits}\t{c_max_fin}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                primary as u8,
                held_out as u8,
                spec.fam.name(),
                spec.d_label(),
                base.m,
                base.a,
                base.d_reach,
                base.e_reach,
                base.dict_bytes,
                base.distinct_words,
                ws.one_use_words,
                ws.one_use_dict_bytes,
                ws.reused_dict_bytes,
                ws.visits,
                ws.lit_visits,
                ws.one_use_visits,
                ws.ff_steps,
                ws.ff_max,
                ws.ff_zero,
                ws.ff_le2
            );

            let dir4_blk = 4 * (base.distinct_words + 1);
            let dir8_blk = 8 * base.distinct_words;
            let tot_dir4_blk = 16 * b_bal + base.dict_bytes + dir4_blk;
            let tot_dir8_blk = 16 * b_bal + base.dict_bytes + dir8_blk;

            let targets = [
                Some(&mut aggs_all[ci]),
                if primary {
                    Some(&mut aggs_prim[ci])
                } else {
                    None
                },
                if held_out {
                    Some(&mut aggs_held[ci])
                } else {
                    None
                },
            ];
            for g in targets.into_iter().flatten() {
                g.blocks += 1;
                g.n += n as u64;
                g.r += r;
                g.m += base.m;
                g.a += base.a;
                g.d_reach += base.d_reach;
                g.e_reach += base.e_reach;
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
                g.reused_dict_bytes += ws.reused_dict_bytes;
                g.reused_emit_bytes += ws.reused_emit_bytes;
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

    if range.is_none() {
        finish_and_print(&mut aggs_all, &mut aggs_prim, &mut aggs_held);
    }
}
