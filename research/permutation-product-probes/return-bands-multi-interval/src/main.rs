//! Complementary K-interval k-gram unions for d-balanced labelled return bands.
//!
//! Frozen registration: registration.md (commit 58582fa2a398ed63deb3e058002fd9b53975de75).
//! Standalone diagnostic: no timings, no `src/` edits, `#![forbid(unsafe_code)]`.
//!
//! Usage:
//!   return-bands-multi-interval --learn-vocab <file.bz2> <vocab.txt>
//!   return-bands-multi-interval --run <file.bz2> <vocab.txt> [--blocks START..END] > census.tsv
//!   return-bands-multi-interval --summarize <census.tsv>

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Bound::Excluded;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum KGram {
    K1(u8),
    K2(u8, u8),
    K3(u8, u8, u8),
}

impl KGram {
    fn len(self) -> usize {
        match self {
            KGram::K1(_) => 1,
            KGram::K2(_, _) => 2,
            KGram::K3(_, _, _) => 3,
        }
    }

    fn bytes(self) -> Vec<u8> {
        match self {
            KGram::K1(a) => vec![a],
            KGram::K2(a, b) => vec![a, b],
            KGram::K3(a, b, c) => vec![a, b, c],
        }
    }

    fn fmt_escaped(self) -> String {
        let mut s = String::new();
        for b in self.bytes() {
            if (0x20..=0x7e).contains(&b) && b != b'\\' && b != b'"' {
                s.push(b as char);
            } else {
                s.push_str(&format!("\\x{:02x}", b));
            }
        }
        format!("k{}:\"{}\"", self.len(), s)
    }

    fn to_hex_line(self) -> String {
        match self {
            KGram::K1(a) => format!("1 {:02x}", a),
            KGram::K2(a, b) => format!("2 {:02x} {:02x}", a, b),
            KGram::K3(a, b, c) => format!("3 {:02x} {:02x} {:02x}", a, b, c),
        }
    }

    fn from_hex_line(line: &str) -> Self {
        let p: Vec<&str> = line.split_whitespace().collect();
        match p[0] {
            "1" => KGram::K1(u8::from_str_radix(p[1], 16).unwrap()),
            "2" => KGram::K2(
                u8::from_str_radix(p[1], 16).unwrap(),
                u8::from_str_radix(p[2], 16).unwrap(),
            ),
            "3" => KGram::K3(
                u8::from_str_radix(p[1], 16).unwrap(),
                u8::from_str_radix(p[2], 16).unwrap(),
                u8::from_str_radix(p[3], 16).unwrap(),
            ),
            _ => panic!("bad vocab line: {line}"),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Family {
    Top2Gram,
    Top3Gram,
    T3MixL64K8,
    T3MixL32K8,
    T3MixL32K16,
    T3MixL16K16,
    T3MixL16K32,
    T3OneGL32K8,
    T3OneGL16K16,
    T2MixL32K16,
    FrozenMixL32K8,
    FrozenMixL32K16,
}

const FAMILIES: [Family; 12] = [
    Family::Top2Gram,
    Family::Top3Gram,
    Family::T3MixL64K8,
    Family::T3MixL32K8,
    Family::T3MixL32K16,
    Family::T3MixL16K16,
    Family::T3MixL16K32,
    Family::T3OneGL32K8,
    Family::T3OneGL16K16,
    Family::T2MixL32K16,
    Family::FrozenMixL32K8,
    Family::FrozenMixL32K16,
];

impl Family {
    fn name(self) -> &'static str {
        match self {
            Family::Top2Gram => "top_2gram",
            Family::Top3Gram => "top_3gram",
            Family::T3MixL64K8 => "t3_mix_l64_k8",
            Family::T3MixL32K8 => "t3_mix_l32_k8",
            Family::T3MixL32K16 => "t3_mix_l32_k16",
            Family::T3MixL16K16 => "t3_mix_l16_k16",
            Family::T3MixL16K32 => "t3_mix_l16_k32",
            Family::T3OneGL32K8 => "t3_1g_l32_k8",
            Family::T3OneGL16K16 => "t3_1g_l16_k16",
            Family::T2MixL32K16 => "t2_mix_l32_k16",
            Family::FrozenMixL32K8 => "frozen_mix_l32_k8",
            Family::FrozenMixL32K16 => "frozen_mix_l32_k16",
        }
    }

    fn idx(self) -> usize {
        self as usize
    }

    fn k_max(self) -> usize {
        match self {
            Family::Top2Gram | Family::Top3Gram => 0,
            Family::T3MixL64K8
            | Family::T3MixL32K8
            | Family::T3OneGL32K8
            | Family::FrozenMixL32K8 => 8,
            Family::T3MixL32K16
            | Family::T3MixL16K16
            | Family::T3OneGL16K16
            | Family::T2MixL32K16
            | Family::FrozenMixL32K16 => 16,
            Family::T3MixL16K32 => 32,
        }
    }

    fn is_q1(self) -> bool {
        matches!(
            self,
            Family::T3MixL64K8
                | Family::T3MixL32K8
                | Family::T3MixL32K16
                | Family::T3MixL16K16
                | Family::T3MixL16K32
                | Family::T3OneGL32K8
                | Family::T3OneGL16K16
                | Family::T2MixL32K16
        )
    }
}

const OFF_K2: usize = 256;
const OFF_K3: usize = 256 + 65536;

struct BlockGeom {
    l: Vec<u8>,
    fl: Vec<u32>,
    lf: Vec<u32>,
    f_byte: Vec<u8>,
    iv1: [(u32, u32); 256],
    iv2: Vec<(u32, u32)>,
    iv3_list: Vec<(u32, u32, u32)>, // sorted by key3: (key3, lo, hi)
    row_3id: Vec<u32>,
    top1_2gram: (usize, usize),
    top1_3gram: (usize, usize),
}

impl BlockGeom {
    fn interval_of_kgram(&self, kg: KGram) -> (usize, usize) {
        match kg {
            KGram::K1(a) => {
                let (lo, hi) = self.iv1[a as usize];
                (lo as usize, hi as usize)
            }
            KGram::K2(a, b) => {
                let idx = ((a as usize) << 8) | (b as usize);
                let (lo, hi) = self.iv2[idx];
                (lo as usize, hi as usize)
            }
            KGram::K3(a, b, c) => {
                let key = ((a as u32) << 16) | ((b as u32) << 8) | (c as u32);
                match self.iv3_list.binary_search_by_key(&key, |&(k, _, _)| k) {
                    Ok(i) => {
                        let (_, lo, hi) = self.iv3_list[i];
                        (lo as usize, hi as usize)
                    }
                    Err(_) => (0, 0),
                }
            }
        }
    }

    fn cid_to_interval(&self, cid: usize) -> (usize, usize) {
        if cid < OFF_K2 {
            let (lo, hi) = self.iv1[cid];
            (lo as usize, hi as usize)
        } else if cid < OFF_K3 {
            let (lo, hi) = self.iv2[cid - OFF_K2];
            (lo as usize, hi as usize)
        } else {
            let (_, lo, hi) = self.iv3_list[cid - OFF_K3];
            (lo as usize, hi as usize)
        }
    }

    fn cid_to_kgram(&self, cid: usize) -> KGram {
        if cid < OFF_K2 {
            KGram::K1(cid as u8)
        } else if cid < OFF_K3 {
            let k2 = cid - OFF_K2;
            KGram::K2((k2 >> 8) as u8, (k2 & 0xff) as u8)
        } else {
            let (k3, _, _) = self.iv3_list[cid - OFF_K3];
            KGram::K3(
                ((k3 >> 16) & 0xff) as u8,
                ((k3 >> 8) & 0xff) as u8,
                (k3 & 0xff) as u8,
            )
        }
    }

    fn total_cids(&self) -> usize {
        OFF_K3 + self.iv3_list.len()
    }
}

fn build_geom(l: &[u8], need_lf: bool) -> BlockGeom {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut iv1 = [(0u32, 0u32); 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        iv1[c] = (acc as u32, (acc + counts[c]) as u32);
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        let s = starts[c];
        let e = s + counts[c];
        f_byte[s..e].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut lf = if need_lf { vec![0u32; n] } else { Vec::new() };
    let mut pos = starts;
    if need_lf {
        for (y, &b) in l.iter().enumerate() {
            let x = pos[b as usize];
            fl[x] = y as u32;
            lf[y] = x as u32;
            pos[b as usize] = x + 1;
        }
    } else {
        for (y, &b) in l.iter().enumerate() {
            let x = pos[b as usize];
            fl[x] = y as u32;
            pos[b as usize] = x + 1;
        }
    }

    let mut iv2 = vec![(0u32, 0u32); 65536];
    let mut top1_2gram = (0usize, 0usize);
    let mut top1_2_len = 0usize;
    {
        let mut prev_key: Option<u32> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                Some(((f_byte[x] as u32) << 8) | (f_byte[fl[x] as usize] as u32))
            } else {
                None
            };
            if let (Some(pk), Some(ck)) = (prev_key, key) {
                assert!(ck >= pk, "2-gram BWT order violation");
            }
            if key != prev_key {
                if let Some(pk) = prev_key {
                    let len = x - run_lo;
                    iv2[pk as usize] = (run_lo as u32, x as u32);
                    if len > top1_2_len {
                        top1_2_len = len;
                        top1_2gram = (run_lo, x);
                    }
                }
                run_lo = x;
                prev_key = key;
            }
        }
    }

    let mut iv3_list: Vec<(u32, u32, u32)> = Vec::new();
    let mut row_3id = vec![0u32; n];
    let mut top1_3gram = (0usize, 0usize);
    let mut top1_3_len = 0usize;
    {
        let mut prev_key: Option<u32> = None;
        let mut run_lo = 0usize;
        let mut cur_id = 0u32;
        for x in 0..=n {
            let key = if x < n {
                let y1 = fl[x] as usize;
                let y2 = fl[y1] as usize;
                Some(((f_byte[x] as u32) << 16) | ((f_byte[y1] as u32) << 8) | (f_byte[y2] as u32))
            } else {
                None
            };
            if let (Some(pk), Some(ck)) = (prev_key, key) {
                assert!(ck >= pk, "3-gram BWT order violation");
            }
            if key != prev_key {
                if let Some(pk) = prev_key {
                    let len = x - run_lo;
                    iv3_list.push((pk, run_lo as u32, x as u32));
                    if len > top1_3_len {
                        top1_3_len = len;
                        top1_3gram = (run_lo, x);
                    }
                    cur_id += 1;
                }
                run_lo = x;
                prev_key = key;
            }
            if x < n {
                row_3id[x] = cur_id;
            }
        }
    }

    BlockGeom {
        l: if need_lf { l.to_vec() } else { Vec::new() },
        fl,
        lf,
        f_byte,
        iv1,
        iv2,
        iv3_list,
        row_3id,
        top1_2gram,
        top1_3gram,
    }
}

struct GreedyScratch {
    seen_stamp: Vec<u32>,
    last_pos: Vec<u32>,
    max_gap: Vec<u32>,
    step_stamp: Vec<u32>,
    frag_total: Vec<u64>,
    touched_in_word: Vec<u32>,
    touched_in_step: Vec<u32>,
    word_id: u32,
    step_id: u32,
    wbuf: Vec<u8>,
    anchors_w: Vec<(u32, u32, u32)>,
    pref_mask: Vec<u32>,
}

impl GreedyScratch {
    fn new() -> Self {
        Self {
            seen_stamp: Vec::new(),
            last_pos: Vec::new(),
            max_gap: Vec::new(),
            step_stamp: Vec::new(),
            frag_total: Vec::new(),
            touched_in_word: Vec::new(),
            touched_in_step: Vec::new(),
            word_id: 0,
            step_id: 0,
            wbuf: Vec::new(),
            anchors_w: Vec::new(),
            pref_mask: Vec::new(),
        }
    }

    fn ensure_cids(&mut self, num_cids: usize) {
        if self.seen_stamp.len() < num_cids {
            self.seen_stamp.resize(num_cids, 0);
            self.last_pos.resize(num_cids, 0);
            self.max_gap.resize(num_cids, 0);
            self.step_stamp.resize(num_cids, 0);
            self.frag_total.resize(num_cids, 0);
        }
    }

    fn next_word_id(&mut self) -> u32 {
        self.word_id = self.word_id.wrapping_add(1);
        if self.word_id == 0 {
            self.seen_stamp.fill(0);
            self.word_id = 1;
        }
        self.word_id
    }

    fn next_step_id(&mut self) -> u32 {
        self.step_id = self.step_id.wrapping_add(1);
        if self.step_id == 0 {
            self.step_stamp.fill(0);
            self.step_id = 1;
        }
        self.step_id
    }
}

fn collect_return_words(
    geom: &BlockGeom,
    mask: &[bool],
    orig_ptr: usize,
    scratch: &mut GreedyScratch,
) -> (u64, u64, Vec<usize>) {
    let n = geom.f_byte.len();
    scratch.wbuf.clear();
    scratch.anchors_w.clear();
    let mut cur = orig_ptr;
    let mut steps = 0usize;
    loop {
        let start = scratch.wbuf.len() as u32;
        let mut y = cur;
        loop {
            scratch.wbuf.push(geom.f_byte[y]);
            y = geom.fl[y] as usize;
            steps += 1;
            if mask[y] {
                break;
            }
        }
        let len = scratch.wbuf.len() as u32 - start;
        scratch.anchors_w.push((cur as u32, start, len));
        cur = y;
        if cur == orig_ptr {
            break;
        }
    }
    assert_eq!(steps, n, "cycle walk did not cover all n rows");

    let mut freq: HashMap<&[u8], u32> = HashMap::with_capacity(scratch.anchors_w.len() / 2 + 16);
    for &(_, s, l) in &scratch.anchors_w {
        if l >= 2 {
            let sl = &scratch.wbuf[s as usize..(s + l) as usize];
            *freq.entry(sl).or_insert(0) += 1;
        }
    }

    let mut u1 = 0u64;
    let mut dict_bytes = 0u64;
    for (&sl, &c) in &freq {
        let lw = sl.len() as u64;
        dict_bytes += lw;
        if c == 1 {
            u1 += lw;
        }
    }

    let mut one_use_indices = Vec::new();
    for (idx, &(_, s, l)) in scratch.anchors_w.iter().enumerate() {
        if l >= 2 {
            let sl = &scratch.wbuf[s as usize..(s + l) as usize];
            if freq[sl] == 1 {
                one_use_indices.push(idx);
            }
        }
    }
    (u1, dict_bytes, one_use_indices)
}

fn score_tail_candidates(
    geom: &BlockGeom,
    mask: &[bool],
    one_use_indices: &[usize],
    allow_k23: bool,
    need_pref: bool,
    scratch: &mut GreedyScratch,
) {
    let n = geom.f_byte.len();
    scratch.ensure_cids(geom.total_cids());
    let sid = scratch.next_step_id();
    scratch.touched_in_step.clear();

    if need_pref {
        scratch.pref_mask.resize(n + 1, 0);
        let mut acc = 0u32;
        scratch.pref_mask[0] = 0;
        for x in 0..n {
            acc += mask[x] as u32;
            scratch.pref_mask[x + 1] = acc;
        }
    }

    let fl = &geom.fl;
    let f_byte = &geom.f_byte;
    let row_3id = &geom.row_3id;

    for &idx in one_use_indices {
        let (anchor_row, _, len_u32) = scratch.anchors_w[idx];
        let len = len_u32 as usize;
        if len < 2 {
            continue;
        }
        let wid = scratch.next_word_id();
        scratch.touched_in_word.clear();

        let mut y = fl[anchor_row as usize] as usize;
        for j in 1..len {
            let c1 = f_byte[y] as usize;
            if scratch.seen_stamp[c1] != wid {
                scratch.seen_stamp[c1] = wid;
                scratch.last_pos[c1] = j as u32;
                scratch.max_gap[c1] = j as u32;
                scratch.touched_in_word.push(c1 as u32);
            } else {
                let gap = (j as u32) - scratch.last_pos[c1];
                if gap > scratch.max_gap[c1] {
                    scratch.max_gap[c1] = gap;
                }
                scratch.last_pos[c1] = j as u32;
            }

            if allow_k23 {
                let y_next = fl[y] as usize;
                let c2 = OFF_K2 + ((f_byte[y] as usize) << 8) + (f_byte[y_next] as usize);
                if scratch.seen_stamp[c2] != wid {
                    scratch.seen_stamp[c2] = wid;
                    scratch.last_pos[c2] = j as u32;
                    scratch.max_gap[c2] = j as u32;
                    scratch.touched_in_word.push(c2 as u32);
                } else {
                    let gap = (j as u32) - scratch.last_pos[c2];
                    if gap > scratch.max_gap[c2] {
                        scratch.max_gap[c2] = gap;
                    }
                    scratch.last_pos[c2] = j as u32;
                }

                let c3 = OFF_K3 + row_3id[y] as usize;
                if scratch.seen_stamp[c3] != wid {
                    scratch.seen_stamp[c3] = wid;
                    scratch.last_pos[c3] = j as u32;
                    scratch.max_gap[c3] = j as u32;
                    scratch.touched_in_word.push(c3 as u32);
                } else {
                    let gap = (j as u32) - scratch.last_pos[c3];
                    if gap > scratch.max_gap[c3] {
                        scratch.max_gap[c3] = gap;
                    }
                    scratch.last_pos[c3] = j as u32;
                }
            }

            y = fl[y] as usize;
        }

        for &cid_u32 in &scratch.touched_in_word {
            let cid = cid_u32 as usize;
            let tail = (len as u32) - scratch.last_pos[cid];
            let mp = scratch.max_gap[cid].max(tail);
            let gain = ((len as u32) - mp) as u64;
            if scratch.step_stamp[cid] != sid {
                scratch.step_stamp[cid] = sid;
                scratch.frag_total[cid] = 0;
                scratch.touched_in_step.push(cid_u32);
            }
            scratch.frag_total[cid] += gain;
        }
    }
}

struct TrajectoryStats {
    k_used: usize,
    k1_steps: u64,
    k23_steps: u64,
    u1_inc_steps: u64,
    dict_inc_steps: u64,
}

fn run_greedy_trajectory(
    geom: &BlockGeom,
    orig_ptr: usize,
    seed_interval: (usize, usize),
    lambda: u64,
    allow_k23: bool,
    snap_steps: &[usize],
    scratch: &mut GreedyScratch,
) -> Vec<(Vec<bool>, TrajectoryStats)> {
    let n = geom.f_byte.len();
    let max_steps = *snap_steps.last().unwrap();
    let mut mask = vec![false; n];
    mask[seed_interval.0..seed_interval.1].fill(true);
    mask[orig_ptr] = true;

    let mut out: Vec<(Vec<bool>, TrajectoryStats)> = Vec::with_capacity(snap_steps.len());
    let mut snap_idx = 0usize;

    let mut k_used = 0usize;
    let mut k1_steps = 0u64;
    let mut k23_steps = 0u64;
    let mut u1_inc_steps = 0u64;
    let mut dict_inc_steps = 0u64;

    let (mut prev_u1, mut prev_dict, mut one_use_indices) =
        collect_return_words(geom, &mask, orig_ptr, scratch);

    for step in 1..=max_steps {
        if !one_use_indices.is_empty() {
            score_tail_candidates(geom, &mask, &one_use_indices, allow_k23, true, scratch);

            let mut best: Option<(i64, u64, u64, KGram, usize)> = None;
            for &cid_u32 in &scratch.touched_in_step {
                let cid = cid_u32 as usize;
                let (lo, hi) = geom.cid_to_interval(cid);
                let dm = ((hi - lo) as u32) - (scratch.pref_mask[hi] - scratch.pref_mask[lo]);
                if dm == 0 {
                    continue;
                }
                let dm64 = dm as u64;
                let fg = scratch.frag_total[cid];
                let score = fg as i64 - (lambda as i64) * (dm64 as i64);
                if score <= 0 {
                    continue;
                }
                let kg = geom.cid_to_kgram(cid);
                let better = match best {
                    None => true,
                    Some((bs, bfg, bdm, bkg, _)) => {
                        if score != bs {
                            score > bs
                        } else if fg != bfg {
                            fg > bfg
                        } else if dm64 != bdm {
                            dm64 < bdm
                        } else if kg.len() != bkg.len() {
                            kg.len() < bkg.len()
                        } else {
                            kg < bkg
                        }
                    }
                };
                if better {
                    best = Some((score, fg, dm64, kg, cid));
                }
            }

            if let Some((_, _, _, kg, cid)) = best {
                let (lo, hi) = geom.cid_to_interval(cid);
                mask[lo..hi].fill(true);
                k_used += 1;
                let (new_u1, new_dict, new_one_use) =
                    collect_return_words(geom, &mask, orig_ptr, scratch);
                if kg.len() == 1 {
                    k1_steps += 1;
                    assert!(
                        new_u1 <= prev_u1,
                        "Claim 2 U_1 violation on 1-gram {:?}: {} -> {}",
                        kg,
                        prev_u1,
                        new_u1
                    );
                    assert!(
                        new_dict <= prev_dict,
                        "Claim 2 dict violation on 1-gram {:?}: {} -> {}",
                        kg,
                        prev_dict,
                        new_dict
                    );
                } else {
                    k23_steps += 1;
                    if new_u1 > prev_u1 {
                        u1_inc_steps += 1;
                    }
                    if new_dict > prev_dict {
                        dict_inc_steps += 1;
                    }
                }
                prev_u1 = new_u1;
                prev_dict = new_dict;
                one_use_indices = new_one_use;
            } else {
                while snap_idx < snap_steps.len() {
                    out.push((
                        mask.clone(),
                        TrajectoryStats {
                            k_used,
                            k1_steps,
                            k23_steps,
                            u1_inc_steps,
                            dict_inc_steps,
                        },
                    ));
                    snap_idx += 1;
                }
                break;
            }
        }

        if snap_idx < snap_steps.len() && step == snap_steps[snap_idx] {
            out.push((
                mask.clone(),
                TrajectoryStats {
                    k_used,
                    k1_steps,
                    k23_steps,
                    u1_inc_steps,
                    dict_inc_steps,
                },
            ));
            snap_idx += 1;
        }
    }

    assert_eq!(out.len(), snap_steps.len());
    out
}

/// Fast exact train-frozen vocabulary learner: caches the 117 train BlockGeoms once
/// and uses sorted linear merges to compute exact global_dm only for candidates with global_fg > 0.
fn learn_vocab_cmd(bz2_path: &str, out_vocab_path: &str) {
    let data = std::fs::read(bz2_path).expect("read bz2");
    let k = Kernels::detect();
    let mut geoms: Vec<(BlockGeom, usize)> = Vec::with_capacity(117);
    {
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut prim_idx = 0usize;
        while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            mtf::mtf(&blk, &mut ll, &mut counts, k).unwrap();
            let n = ll.len();
            let mut r_fast = if n > 0 { 1u64 } else { 0u64 };
            for i in 1..n {
                if ll[i] != ll[i - 1] {
                    r_fast += 1;
                }
            }
            let rn = r_fast as f64 / n as f64;
            let primary = (1.0 / 64.0..0.21).contains(&rn);
            if primary {
                if prim_idx < 117 {
                    geoms.push((build_geom(&ll, false), blk.orig_ptr as usize));
                }
                prim_idx += 1;
                if prim_idx >= 117 {
                    break;
                }
            }
            syms = blk.syms;
        }
    }
    assert_eq!(geoms.len(), 117);
    eprintln!("Cached 117 train BlockGeoms; learning frozen vocab (lambda=32, max_k=16)...");

    let mut global_3counts: HashMap<u32, u64> = HashMap::new();
    for (g, _) in &geoms {
        for &(k3, lo, hi) in &g.iv3_list {
            *global_3counts.entry(k3).or_insert(0) += (hi - lo) as u64;
        }
    }
    let (&best_k3, &best_cnt) = global_3counts
        .iter()
        .max_by(|&(k1, c1), &(k2, c2)| c1.cmp(c2).then_with(|| k2.cmp(k1)))
        .expect("non-empty train 3-grams");
    let w0 = KGram::K3(
        ((best_k3 >> 16) & 0xff) as u8,
        ((best_k3 >> 8) & 0xff) as u8,
        (best_k3 & 0xff) as u8,
    );
    eprintln!("  w_0 = {} (train occ = {})", w0.fmt_escaped(), best_cnt);

    let mut vocab = vec![w0];
    let mut scratch = GreedyScratch::new();
    let mut masks: Vec<Vec<bool>> = Vec::with_capacity(117);
    for (g, orig_ptr) in &geoms {
        let mut mask = vec![false; g.f_byte.len()];
        let (lo, hi) = g.interval_of_kgram(w0);
        mask[lo..hi].fill(true);
        mask[*orig_ptr] = true;
        masks.push(mask);
    }

    let lambda = 32u64;
    for step in 1..=16usize {
        let mut fg1 = [0u64; 256];
        let mut fg2 = vec![0u64; 65536];
        let mut fg3: HashMap<u32, u64> = HashMap::new();

        for (bi, (g, orig_ptr)) in geoms.iter().enumerate() {
            let mask = &masks[bi];
            let (_, _, one_use) = collect_return_words(g, mask, *orig_ptr, &mut scratch);
            if one_use.is_empty() {
                continue;
            }
            score_tail_candidates(g, mask, &one_use, true, false, &mut scratch);
            for &cid_u32 in &scratch.touched_in_step {
                let cid = cid_u32 as usize;
                let fg = scratch.frag_total[cid];
                if cid < OFF_K2 {
                    fg1[cid] += fg;
                } else if cid < OFF_K3 {
                    fg2[cid - OFF_K2] += fg;
                } else {
                    let k3 = g.iv3_list[cid - OFF_K3].0;
                    *fg3.entry(k3).or_insert(0) += fg;
                }
            }
        }

        // Build sorted candidate arrays ONLY for candidates with fg > 0
        let mut c3_keys: Vec<(u32, u64, u64)> = fg3
            .into_iter()
            .filter(|&(_, fg)| fg > 0)
            .map(|(k3, fg)| (k3, fg, 0u64))
            .collect();
        c3_keys.sort_unstable_by_key(|&(k3, _, _)| k3);

        let mut dm1 = [0u64; 256];
        let mut dm2 = vec![0u64; 65536];
        let active_k2: Vec<usize> = (0..65536).filter(|&i| fg2[i] > 0).collect();

        for (bi, (g, _)) in geoms.iter().enumerate() {
            let mask = &masks[bi];
            let n = mask.len();
            scratch.pref_mask.resize(n + 1, 0);
            let mut acc = 0u32;
            scratch.pref_mask[0] = 0;
            for x in 0..n {
                acc += mask[x] as u32;
                scratch.pref_mask[x + 1] = acc;
            }
            let pref = &scratch.pref_mask;

            for c1 in 0..256 {
                if fg1[c1] > 0 {
                    let (lo, hi) = g.iv1[c1];
                    dm1[c1] += ((hi - lo) - (pref[hi as usize] - pref[lo as usize])) as u64;
                }
            }
            for &idx2 in &active_k2 {
                let (lo, hi) = g.iv2[idx2];
                if hi > lo {
                    dm2[idx2] += ((hi - lo) - (pref[hi as usize] - pref[lo as usize])) as u64;
                }
            }
            // Linear merge of sorted c3_keys and sorted g.iv3_list
            let mut i = 0usize;
            let mut j = 0usize;
            let iv3 = &g.iv3_list;
            while i < c3_keys.len() && j < iv3.len() {
                let ck = c3_keys[i].0;
                let ik = iv3[j].0;
                if ck == ik {
                    let (_, lo, hi) = iv3[j];
                    c3_keys[i].2 += ((hi - lo) - (pref[hi as usize] - pref[lo as usize])) as u64;
                    i += 1;
                    j += 1;
                } else if ck < ik {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }

        let mut best: Option<(i64, u64, u64, KGram)> = None;
        let mut consider = |kg: KGram, fg: u64, dm: u64| {
            if dm == 0 {
                return;
            }
            let score = fg as i64 - (lambda as i64) * (dm as i64);
            if score <= 0 {
                return;
            }
            let better = match best {
                None => true,
                Some((bs, bfg, bdm, bkg)) => {
                    if score != bs {
                        score > bs
                    } else if fg != bfg {
                        fg > bfg
                    } else if dm != bdm {
                        dm < bdm
                    } else if kg.len() != bkg.len() {
                        kg.len() < bkg.len()
                    } else {
                        kg < bkg
                    }
                }
            };
            if better {
                best = Some((score, fg, dm, kg));
            }
        };

        for c1 in 0..256 {
            if fg1[c1] > 0 {
                consider(KGram::K1(c1 as u8), fg1[c1], dm1[c1]);
            }
        }
        for &idx2 in &active_k2 {
            consider(
                KGram::K2((idx2 >> 8) as u8, (idx2 & 0xff) as u8),
                fg2[idx2],
                dm2[idx2],
            );
        }
        for &(k3, fg, dm) in &c3_keys {
            consider(
                KGram::K3(
                    ((k3 >> 16) & 0xff) as u8,
                    ((k3 >> 8) & 0xff) as u8,
                    (k3 & 0xff) as u8,
                ),
                fg,
                dm,
            );
        }

        if let Some((score, fg, dm, kg)) = best {
            eprintln!(
                "  step {:2}: {} (frag_gain={}, dm={}, score={})",
                step,
                kg.fmt_escaped(),
                fg,
                dm,
                score
            );
            vocab.push(kg);
            for (bi, (g, _)) in geoms.iter().enumerate() {
                let (lo, hi) = g.interval_of_kgram(kg);
                masks[bi][lo..hi].fill(true);
            }
        } else {
            eprintln!("  step {:2}: early stop (no positive score)", step);
            break;
        }
    }

    let mut out_text = String::new();
    for kg in &vocab {
        out_text.push_str(&kg.to_hex_line());
        out_text.push('\n');
    }
    std::fs::write(out_vocab_path, out_text).expect("write vocab");
    eprintln!(
        "Wrote {} frozen vocab items to {}",
        vocab.len(),
        out_vocab_path
    );
}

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

fn build_base_bands(fam: Family, geom: &BlockGeom, mask: &[bool], k_used: usize) -> BaseBands {
    let n = mask.len();
    let fl = &geom.fl;
    let f_byte = &geom.f_byte;
    let anchors: Vec<usize> = (0..n).filter(|&x| mask[x]).collect();
    let m = anchors.len() as u64;

    let (a, d_reach, e_reach) = exact_bwt_decomp(geom, mask);
    assert!(e_reach <= 2 * a, "Claim 1c violation on {}", fam.name());
    assert!(
        a <= (k_used as u64) + 2,
        "Claim 1 violation on {}: a={} > k_used+2={}",
        fam.name(),
        a,
        k_used + 2
    );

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
    assert_eq!(covered, m, "coverage mismatch on {}", fam.name());
    assert_eq!(
        bands.len() as u64,
        a + d_reach + e_reach,
        "exact BWT band identity mismatch on {}",
        fam.name()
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
    assert!(splits <= max_splits);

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
    ff_steps: u64,
    ff_max: u64,
    ff_zero: u64,
    ff_le2: u64,
}

fn walk_and_verify(
    bands: &[Band],
    wbuf: &[u8],
    orig_ptr: u32,
    expected: &[u8],
    d: usize,
) -> WalkStats {
    let nb = bands.len();
    let mut out_band_idx: Vec<u32> = vec![0; nb];
    for (j, b) in bands.iter().enumerate() {
        let dest_lo = (b.lo as i64 + b.shift as i64) as u32;
        let idx = bands.partition_point(|x| x.lo <= dest_lo) - 1;
        assert!(dest_lo >= bands[idx].lo && dest_lo < bands[idx].lo + bands[idx].width);
        out_band_idx[j] = idx as u32;
    }

    let mut cur_row = orig_ptr;
    let mut cur_j = bands.partition_point(|x| x.lo <= cur_row) - 1;
    assert!(cur_row >= bands[cur_j].lo && cur_row < bands[cur_j].lo + bands[cur_j].width);

    let mut decoded = Vec::with_capacity(expected.len());
    let mut visits = 0u64;
    let mut lit_visits = 0u64;
    let mut ff_steps = 0u64;
    let mut ff_max = 0u64;
    let mut ff_zero = 0u64;
    let mut ff_le2 = 0u64;
    let mut word_counts: HashMap<&[u8], u64> = HashMap::new();

    loop {
        let b = &bands[cur_j];
        let s = b.w_start as usize;
        let l = b.w_len as usize;
        let w = &wbuf[s..s + l];
        decoded.extend_from_slice(w);
        visits += 1;
        if l == 1 {
            lit_visits += 1;
        } else {
            *word_counts.entry(w).or_insert(0) += 1;
        }
        let next_row = (cur_row as i64 + b.shift as i64) as u32;
        let mut next_j = out_band_idx[cur_j] as usize;
        let mut ff = 0u64;
        while next_row >= bands[next_j].lo + bands[next_j].width {
            next_j += 1;
            ff += 1;
        }
        assert!(next_row >= bands[next_j].lo && next_row < bands[next_j].lo + bands[next_j].width);
        assert!(ff <= 2 * d as u64, "ff {} > 2d {}", ff, 2 * d);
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
        cur_row = next_row;
        cur_j = next_j;
        if cur_row == orig_ptr {
            break;
        }
    }

    assert_eq!(decoded, expected, "decoded bytes mismatch vs bwt::walk");

    let mut one_use_words = 0u64;
    let mut one_use_dict_bytes = 0u64;
    let mut one_use_visits = 0u64;
    let mut reused_dict_bytes = 0u64;
    let mut reused_emit_bytes = 0u64;
    for (&w, &c) in &word_counts {
        let lw = w.len() as u64;
        if c == 1 {
            one_use_words += 1;
            one_use_dict_bytes += lw;
            one_use_visits += 1;
        } else {
            reused_dict_bytes += lw;
            reused_emit_bytes += lw * c;
        }
    }
    assert_eq!(
        lit_visits + one_use_dict_bytes + reused_emit_bytes,
        expected.len() as u64,
        "exact conservation L_1 + U_1 + R_emit == n failed"
    );

    WalkStats {
        visits,
        lit_visits,
        one_use_words,
        one_use_dict_bytes,
        one_use_visits,
        reused_dict_bytes,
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
    k_used_sum: u64,
    a: u64,
    a_max: u64,
    d_reach: u64,
    e_reach: u64,
    b0: u64,
    b_bal: u64,
    dict_bytes: u64,
    distinct_words: u64,
    one_use_dict_bytes: u64,
    reused_dict_bytes: u64,
    visits: u64,
    lit_visits: u64,
    one_use_visits: u64,
    ff_steps: u64,
    ff_max: u64,
    ff_le2: u64,
    k1_steps: u64,
    k23_steps: u64,
    u1_inc_steps: u64,
    dict_inc_steps: u64,
    tot4_per_blk: Vec<u64>,
    tot8_per_blk: Vec<u64>,
}

fn median_kib(v: &[u64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_unstable();
    let mid = s.len() / 2;
    let val = if s.len() % 2 == 1 {
        s[mid] as f64
    } else {
        (s[mid - 1] as f64 + s[mid] as f64) / 2.0
    };
    val / 1024.0
}

fn print_summary(title: &str, aggs: &[Agg], top3_idx: usize) {
    let t3 = &aggs[top3_idx];
    let t3_tot4 = 16 * t3.b_bal + t3.dict_bytes + 4 * (t3.distinct_words + t3.blocks);
    let t3_tot8 = 16 * t3.b_bal + t3.dict_bytes + 8 * t3.distinct_words;
    let t3_u1 = t3.one_use_dict_bytes;

    eprintln!(
        "\n=== {} ({} blocks, n={}, r={}) ===",
        title, t3.blocks, t3.n, t3.r
    );
    eprintln!(
        "{:<18} {:>5} {:>7} {:>9} {:>6} {:>6} {:>7} {:>6} {:>7} {:>7} {:>7} {:>6} {:>6} {:>5} {:<18}",
        "family",
        "K_avg",
        "vis/n",
        "B_bal",
        "B/r",
        "a_max",
        "U1(MB)",
        "U1/n",
        "1use_v",
        "tot4",
        "tot8",
        "med4",
        "ff/v",
        "u1inc",
        "rule"
    );
    for &fam in &FAMILIES {
        let g = &aggs[fam.idx()];
        let dir4 = 4 * (g.distinct_words + g.blocks);
        let dir8 = 8 * g.distinct_words;
        let tot4 = 16 * g.b_bal + g.dict_bytes + dir4;
        let tot8 = 16 * g.b_bal + g.dict_bytes + dir8;
        let vis_n = g.visits as f64 / g.n as f64;
        let b_r = g.b_bal as f64 / g.r as f64;
        let u1_n = g.one_use_dict_bytes as f64 / g.n as f64;
        let u1_v = g.one_use_visits as f64 / g.visits as f64;
        let ff_v = g.ff_steps as f64 / g.visits as f64;
        let k_avg = g.k_used_sum as f64 / g.blocks as f64;
        let med4 = median_kib(&g.tot4_per_blk);

        let verdict = if matches!(fam, Family::Top2Gram | Family::Top3Gram) {
            "control".to_string()
        } else {
            let c1 = vis_n <= 0.055;
            let c2 = u1_n <= 0.10 && u1_v <= 0.06;
            let c3 = b_r <= 0.20 && ff_v <= 1.2 && g.ff_max <= 4;
            let c4 = tot4 < t3_tot4 && tot8 < t3_tot8;
            let c5 = g.a_max <= (fam.k_max() as u64) + 2;
            if c1 && c2 && c3 && c4 && c5 {
                if fam.is_q1() {
                    "Q1:PASS".to_string()
                } else {
                    "Q2:PASS(full)".to_string()
                }
            } else {
                let mut fails = Vec::new();
                if !c1 {
                    fails.push("vis");
                }
                if !c2 {
                    fails.push("U1/1uv");
                }
                if !c3 {
                    fails.push("B/ff");
                }
                if !c4 {
                    fails.push("tot");
                }
                if !c5 {
                    fails.push("a");
                }
                format!(
                    "{}:FAIL({})",
                    if fam.is_q1() { "Q1" } else { "Q2" },
                    fails.join(",")
                )
            }
        };

        eprintln!(
            "{:<18} {:>5.1} {:>7.4} {:>9} {:>6.3} {:>6} {:>7.2} {:>5.2}% {:>6.2}% {:>7.2} {:>7.2} {:>6.1} {:>6.3} {:>5} {:<18}",
            fam.name(),
            k_avg,
            vis_n,
            g.b_bal,
            b_r,
            g.a_max,
            g.one_use_dict_bytes as f64 / 1e6,
            u1_n * 100.0,
            u1_v * 100.0,
            tot4 as f64 / 1e6,
            tot8 as f64 / 1e6,
            med4,
            ff_v,
            g.u1_inc_steps,
            verdict
        );
    }

    for &(f_froz, f_pb) in &[
        (Family::FrozenMixL32K8, Family::T3MixL32K8),
        (Family::FrozenMixL32K16, Family::T3MixL32K16),
    ] {
        let gf = &aggs[f_froz.idx()];
        let gp = &aggs[f_pb.idx()];
        let f_tot4 = 16 * gf.b_bal + gf.dict_bytes + 4 * (gf.distinct_words + gf.blocks);
        let f_vis_n = gf.visits as f64 / gf.n as f64;
        let pb_red = t3_u1 as i64 - gp.one_use_dict_bytes as i64;
        let fr_red = t3_u1 as i64 - gf.one_use_dict_bytes as i64;
        let ratio = if pb_red > 0 {
            fr_red as f64 / pb_red as f64
        } else {
            0.0
        };
        let q2_rel = ratio >= 0.80 && f_tot4 < t3_tot4 && f_vis_n <= 0.055;
        eprintln!(
            "  Q2 transfer {} vs {}: U1_red={:.2} MB / {:.2} MB ({:.1}%), tot4={:.2} vs t3 {:.2} MB, vis/n={:.4} => {}",
            f_froz.name(),
            f_pb.name(),
            fr_red as f64 / 1e6,
            pb_red as f64 / 1e6,
            ratio * 100.0,
            f_tot4 as f64 / 1e6,
            t3_tot4 as f64 / 1e6,
            f_vis_n,
            if q2_rel { "Q2:PASS(80%)" } else { "Q2:FAIL" }
        );
    }

    eprintln!(
        "\nExtra stats (core KiB/blk, edge8 MB, Claim 2/3 step counts) for {}:",
        title
    );
    for &fam in &FAMILIES {
        let g = &aggs[fam.idx()];
        let core_kib = (g.reused_dict_bytes as f64 / g.blocks as f64) / 1024.0;
        let edge8 = (4 * g.m + g.dict_bytes + 8 * g.distinct_words) as f64 / 1e6;
        let med8 = median_kib(&g.tot8_per_blk);
        let lit_pct = g.lit_visits as f64 / g.visits as f64 * 100.0;
        let ff_le2_pct = g.ff_le2 as f64 / g.visits as f64 * 100.0;
        eprintln!(
            "  {:<18} m={:>10} a_tot={:>7} core={:>5.1} KiB/b med8={:>5.1} KiB/b edge8={:>6.2} MB lit={:>5.2}% ff<=2={:>5.1}% k1={} k23={} u1_inc={} dict_inc={}",
            fam.name(),
            g.m,
            g.a,
            core_kib,
            med8,
            edge8,
            lit_pct,
            ff_le2_pct,
            g.k1_steps,
            g.k23_steps,
            g.u1_inc_steps,
            g.dict_inc_steps
        );
    }
}

fn run_blocks_cmd(bz2_path: &str, vocab_path: &str, range: Option<(usize, usize)>) {
    let vocab_text = std::fs::read_to_string(vocab_path).expect("read vocab");
    let frozen_vocab: Vec<KGram> = vocab_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(KGram::from_hex_line)
        .collect();
    assert!(!frozen_vocab.is_empty());

    let data = std::fs::read(bz2_path).expect("read bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::default();
    let mut scratch = GreedyScratch::new();

    if range.is_none() || range.unwrap().0 == 0 {
        println!(
            "block\tn\tr\tprimary\theld_out\tfamily\tk_used\tm\ta\td_reach\te_reach\tb0\tb_bal\ts0\ts_fin\tsplits\tc_max_fin\tdict_bytes\tdistinct_words\tone_use_words\tone_use_dict_bytes\treused_dict_bytes\tvisits\tlit_visits\tone_use_visits\tff_steps\tff_max\tff_zero\tff_le2\tk1_steps\tk23_steps\tu1_inc\tdict_inc"
        );
    }

    let mut idx = 0usize;
    let mut prim_idx = 0usize;
    let mut expected_buf: Vec<u8> = Vec::new();

    while let Event::Block { symbols: blk, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&blk, &mut ll, &mut counts, k).unwrap();
        let orig_ptr = blk.orig_ptr as usize;
        let n = ll.len();
        let mut r_fast = if n > 0 { 1u64 } else { 0u64 };
        for i in 1..n {
            if ll[i] != ll[i - 1] {
                r_fast += 1;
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

        build(&ll, &counts, &mut tt);
        expected_buf.resize(n, 0);
        walk(&tt, blk.orig_ptr, &mut expected_buf);

        let geom = build_geom(&ll, true);

        let mut fam_masks: Vec<(Family, Vec<bool>, TrajectoryStats)> = Vec::with_capacity(12);
        {
            let mut m2 = vec![false; n];
            m2[geom.top1_2gram.0..geom.top1_2gram.1].fill(true);
            m2[orig_ptr] = true;
            fam_masks.push((
                Family::Top2Gram,
                m2,
                TrajectoryStats {
                    k_used: 0,
                    k1_steps: 0,
                    k23_steps: 0,
                    u1_inc_steps: 0,
                    dict_inc_steps: 0,
                },
            ));
            let mut m3 = vec![false; n];
            m3[geom.top1_3gram.0..geom.top1_3gram.1].fill(true);
            m3[orig_ptr] = true;
            fam_masks.push((
                Family::Top3Gram,
                m3,
                TrajectoryStats {
                    k_used: 0,
                    k1_steps: 0,
                    k23_steps: 0,
                    u1_inc_steps: 0,
                    dict_inc_steps: 0,
                },
            ));
        }

        let mut t_l64 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_3gram,
            64,
            true,
            &[8],
            &mut scratch,
        );
        let (m, st) = t_l64.pop().unwrap();
        fam_masks.push((Family::T3MixL64K8, m, st));

        let mut t_l32 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_3gram,
            32,
            true,
            &[8, 16],
            &mut scratch,
        );
        let (m16, st16) = t_l32.pop().unwrap();
        let (m8, st8) = t_l32.pop().unwrap();
        fam_masks.push((Family::T3MixL32K8, m8, st8));
        fam_masks.push((Family::T3MixL32K16, m16, st16));

        let mut t_l16 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_3gram,
            16,
            true,
            &[16, 32],
            &mut scratch,
        );
        let (m32, st32) = t_l16.pop().unwrap();
        let (m16b, st16b) = t_l16.pop().unwrap();
        fam_masks.push((Family::T3MixL16K16, m16b, st16b));
        fam_masks.push((Family::T3MixL16K32, m32, st32));

        let mut t_1g32 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_3gram,
            32,
            false,
            &[8],
            &mut scratch,
        );
        let (m1g8, st1g8) = t_1g32.pop().unwrap();
        fam_masks.push((Family::T3OneGL32K8, m1g8, st1g8));

        let mut t_1g16 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_3gram,
            16,
            false,
            &[16],
            &mut scratch,
        );
        let (m1g16, st1g16) = t_1g16.pop().unwrap();
        fam_masks.push((Family::T3OneGL16K16, m1g16, st1g16));

        let mut t2_l32 = run_greedy_trajectory(
            &geom,
            orig_ptr,
            geom.top1_2gram,
            32,
            true,
            &[16],
            &mut scratch,
        );
        let (mt2, stt2) = t2_l32.pop().unwrap();
        fam_masks.push((Family::T2MixL32K16, mt2, stt2));

        for &(fam, k_take) in &[
            (Family::FrozenMixL32K8, 8usize),
            (Family::FrozenMixL32K16, 16usize),
        ] {
            let mut mf = vec![false; n];
            let limit = (1 + k_take).min(frozen_vocab.len());
            for &kg in &frozen_vocab[..limit] {
                let (lo, hi) = geom.interval_of_kgram(kg);
                mf[lo..hi].fill(true);
            }
            mf[orig_ptr] = true;
            fam_masks.push((
                fam,
                mf,
                TrajectoryStats {
                    k_used: limit.saturating_sub(1),
                    k1_steps: 0,
                    k23_steps: 0,
                    u1_inc_steps: 0,
                    dict_inc_steps: 0,
                },
            ));
        }

        for (fam, mask, tstats) in fam_masks {
            let base = build_base_bands(fam, &geom, &mask, tstats.k_used);
            let (bal_bands, s0, s_fin, splits, c_max_fin) = d_balance(&base, 2);
            let ws = walk_and_verify(&bal_bands, &base.wbuf, blk.orig_ptr, &expected_buf, 2);
            let b0 = base.bands.len() as u64;
            let b_bal = bal_bands.len() as u64;

            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                idx,
                n,
                r_fast,
                primary as u8,
                held_out as u8,
                fam.name(),
                tstats.k_used,
                base.m,
                base.a,
                base.d_reach,
                base.e_reach,
                b0,
                b_bal,
                s0,
                s_fin,
                splits,
                c_max_fin,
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
                ws.ff_le2,
                tstats.k1_steps,
                tstats.k23_steps,
                tstats.u1_inc_steps,
                tstats.dict_inc_steps
            );
        }

        idx += 1;
        if idx % 25 == 0 {
            eprintln!("  processed block {}", idx);
        }
        syms = blk.syms;
    }
}

fn summarize_cmd(tsv_path: &str) {
    let text = std::fs::read_to_string(tsv_path).expect("read tsv");
    let mut aggs_all: Vec<Agg> = vec![Agg::default(); FAMILIES.len()];
    let mut aggs_prim: Vec<Agg> = vec![Agg::default(); FAMILIES.len()];
    let mut aggs_held: Vec<Agg> = vec![Agg::default(); FAMILIES.len()];

    let mut fam_lookup: HashMap<&str, usize> = HashMap::new();
    for &f in &FAMILIES {
        fam_lookup.insert(f.name(), f.idx());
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
        assert_eq!(p.len(), 33, "expected 33 TSV cols at line {}", li + 1);
        let n: u64 = p[1].parse().unwrap();
        let r: u64 = p[2].parse().unwrap();
        let primary = p[3] == "1";
        let held_out = p[4] == "1";
        let ci = *fam_lookup
            .get(p[5])
            .unwrap_or_else(|| panic!("unknown fam {}", p[5]));
        let k_used: u64 = p[6].parse().unwrap();
        let m: u64 = p[7].parse().unwrap();
        let a: u64 = p[8].parse().unwrap();
        let d_reach: u64 = p[9].parse().unwrap();
        let e_reach: u64 = p[10].parse().unwrap();
        let b0: u64 = p[11].parse().unwrap();
        let b_bal: u64 = p[12].parse().unwrap();
        let dict_bytes: u64 = p[17].parse().unwrap();
        let distinct_words: u64 = p[18].parse().unwrap();
        let one_use_dict_bytes: u64 = p[20].parse().unwrap();
        let reused_dict_bytes: u64 = p[21].parse().unwrap();
        let visits: u64 = p[22].parse().unwrap();
        let lit_visits: u64 = p[23].parse().unwrap();
        let one_use_visits: u64 = p[24].parse().unwrap();
        let ff_steps: u64 = p[25].parse().unwrap();
        let ff_max: u64 = p[26].parse().unwrap();
        let ff_le2: u64 = p[28].parse().unwrap();
        let k1_steps: u64 = p[29].parse().unwrap();
        let k23_steps: u64 = p[30].parse().unwrap();
        let u1_inc: u64 = p[31].parse().unwrap();
        let dict_inc: u64 = p[32].parse().unwrap();

        let dir4_blk = 4 * (distinct_words + 1);
        let dir8_blk = 8 * distinct_words;
        let tot4_blk = 16 * b_bal + dict_bytes + dir4_blk;
        let tot8_blk = 16 * b_bal + dict_bytes + dir8_blk;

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
            g.k_used_sum += k_used;
            g.a += a;
            if a > g.a_max {
                g.a_max = a;
            }
            g.d_reach += d_reach;
            g.e_reach += e_reach;
            g.b0 += b0;
            g.b_bal += b_bal;
            g.dict_bytes += dict_bytes;
            g.distinct_words += distinct_words;
            g.one_use_dict_bytes += one_use_dict_bytes;
            g.reused_dict_bytes += reused_dict_bytes;
            g.visits += visits;
            g.lit_visits += lit_visits;
            g.one_use_visits += one_use_visits;
            g.ff_steps += ff_steps;
            if ff_max > g.ff_max {
                g.ff_max = ff_max;
            }
            g.ff_le2 += ff_le2;
            g.k1_steps += k1_steps;
            g.k23_steps += k23_steps;
            g.u1_inc_steps += u1_inc;
            g.dict_inc_steps += dict_inc;
            g.tot4_per_blk.push(tot4_blk);
            g.tot8_per_blk.push(tot8_blk);
        }
        rows += 1;
    }

    assert_eq!(rows, 431 * FAMILIES.len(), "expected 431 * 12 rows");
    assert_eq!(aggs_all[0].blocks, 431);
    assert_eq!(aggs_prim[0].blocks, 233);
    assert_eq!(aggs_held[0].blocks, 116);

    let p_t2 = &aggs_prim[Family::Top2Gram.idx()];
    let p_t3 = &aggs_prim[Family::Top3Gram.idx()];
    assert_eq!(
        p_t2.b0, 1_608_037,
        "primary top_2gram B0 continuity mismatch"
    );
    assert_eq!(
        p_t2.b_bal, 1_926_377,
        "primary top_2gram B_bal continuity mismatch"
    );
    assert_eq!(
        p_t3.b0, 1_489_881,
        "primary top_3gram B0 continuity mismatch"
    );
    assert_eq!(
        p_t3.b_bal, 1_743_680,
        "primary top_3gram B_bal continuity mismatch"
    );

    let h_t2 = &aggs_held[Family::Top2Gram.idx()];
    let h_t3 = &aggs_held[Family::Top3Gram.idx()];
    assert_eq!(
        h_t2.m, 4_749_592,
        "held-out top_2gram m continuity mismatch"
    );
    assert_eq!(
        h_t2.b_bal, 960_384,
        "held-out top_2gram B_bal continuity mismatch"
    );
    assert_eq!(
        h_t3.m, 2_832_044,
        "held-out top_3gram m continuity mismatch"
    );
    assert_eq!(
        h_t3.b_bal, 868_627,
        "held-out top_3gram B_bal continuity mismatch"
    );

    eprintln!(
        "CONTINUITY OK: {} rows (431 total, 233 primary, 116 held-out); exact match to return-band-sparse-limits!",
        rows
    );

    print_summary("PRIMARY 233 BLOCKS", &aggs_prim, Family::Top3Gram.idx());
    print_summary("HELD-OUT 116 BLOCKS", &aggs_held, Family::Top3Gram.idx());
    print_summary("ALL 431 BLOCKS", &aggs_all, Family::Top3Gram.idx());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--learn-vocab") => {
            learn_vocab_cmd(&args[2], &args[3]);
        }
        Some("--run") => {
            let range = if args.len() == 6 && args[4] == "--blocks" {
                let (s, e) = args[5].split_once("..").expect("--blocks START..END");
                Some((s.parse().unwrap(), e.parse().unwrap()))
            } else {
                None
            };
            run_blocks_cmd(&args[2], &args[3], range);
        }
        Some("--summarize") => {
            summarize_cmd(&args[2]);
        }
        _ => panic!("usage: --learn-vocab | --run | --summarize"),
    }
}
