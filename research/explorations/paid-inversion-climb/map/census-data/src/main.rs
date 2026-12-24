#![forbid(unsafe_code)]
//! Measured structure of Open's inversion on real blocks (paid-inversion-climb, map/theory-data.md).
//!
//! Per Open block: L runs, `m` and its composition, return words per visit (the Lean/production
//! convention: a visit's word is the text from the byte after the previous retained position up to
//! and including its own byte), literal streaks, distinct words and their visit skew, the
//! production bands (maximal intervals of entry rows `y = LF(x)` in one strip, with one F byte and
//! one itinerary) and literal pieces, rank-space itinerary classes of the forward links, word-window
//! repetition (word-only and with the tour state carried), and the chase's link-address locality
//! (single strand and the shipped 96-segment, 12-lane interleave).
//!
//! Exactness: the text rebuilt by LF is RLE1-decoded and checked against the block's stored CRC; the
//! tour is checked to be one cycle; the word lengths sum to `n`; every band's exits are asserted
//! adjacent; on wikidata x1, `m`, strips and bands (non-literal bands plus literal pieces: the shipped
//! seal's pushes) are asserted equal to the shipped construction's counts in
//! research/cost-map/results/block-costs.tsv.
//!
//! Usage (from the repository root):
//!   census x1 corpora/wikidata.bz2 OUT.tsv
//!   census distinct corpora/wikidata-distinct.bz2 OUT.tsv STRIDE
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::Write as _;

const LIMIT: usize = 16;
const NB: usize = 24; // length bins
const PB: usize = 22; // power-of-two bins
const CAP: u32 = 64; // itinerary-class steps followed
const KS: [usize; 3] = [2, 4, 8];
const SEGS: usize = 96; // shipped anchors (out_tail_tour.rs N)
const LANES: usize = 12; // shipped const-bits lanes

#[derive(Default)]
struct Fx(u64);
impl Fx {
    #[inline]
    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
impl Hasher for Fx {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut c = bytes.chunks_exact(8);
        for w in &mut c {
            self.add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let r = c.remainder();
        if !r.is_empty() {
            let mut b = [0u8; 8];
            b[..r.len()].copy_from_slice(r);
            self.add(u64::from_le_bytes(b) ^ ((r.len() as u64) << 59));
        }
    }
    #[inline]
    fn write_u64(&mut self, x: u64) {
        self.add(x)
    }
    #[inline]
    fn write_usize(&mut self, x: usize) {
        self.add(x as u64)
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}
type FxB = BuildHasherDefault<Fx>;

/// A u64 that is already mixed
#[derive(Default)]
struct Id(u64);
impl Hasher for Id {
    fn write(&mut self, _: &[u8]) {
        unreachable!()
    }
    #[inline]
    fn write_u64(&mut self, x: u64) {
        self.0 = x
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}
type IdB = BuildHasherDefault<Id>;

#[inline]
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
#[inline]
fn fold(h: u64, x: u64) -> u64 {
    mix(h ^ x.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}
fn hash_bytes(b: &[u8]) -> u64 {
    let mut f = Fx::default();
    f.write(b);
    mix(f.finish() ^ (b.len() as u64).wrapping_mul(0x2545_f491_4f6c_dd1d))
}

/// 1..=16 exact, then 17-32, 33-64, 65-128, 129-256, 257-512, 513-1024, 1025-4096, >4096
fn len_bin(w: usize) -> usize {
    match w {
        0 => unreachable!(),
        1..=16 => w - 1,
        17..=32 => 16,
        33..=64 => 17,
        65..=128 => 18,
        129..=256 => 19,
        257..=512 => 20,
        513..=1024 => 21,
        1025..=4096 => 22,
        _ => 23,
    }
}
const LEN_LABEL: [&str; NB] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17-32",
    "33-64", "65-128", "129-256", "257-512", "513-1024", "1025-4096", ">4096",
];
/// 1, 2, 3-4, 5-8, ... (ceil log2)
fn p2(x: u64) -> usize {
    if x <= 1 {
        0
    } else {
        (((x - 1).ilog2() + 1) as usize).min(PB - 1)
    }
}
fn p2_label(b: usize) -> String {
    match b {
        0 => "1".into(),
        1 => "2".into(),
        _ if b == PB - 1 => format!(">{}", 1u64 << (b - 1)),
        _ => format!("{}-{}", (1u64 << (b - 1)) + 1, 1u64 << b),
    }
}

#[derive(Default, Clone)]
struct Agg {
    blocks: u64,
    n: u64,
    m: u64,
    strips: u64,
    primary_thick: u64,
    run_runs: [u64; NB],
    run_rows: [u64; NB],
    // visits by thin-run length of their row (0: primary inside a thick run), and literal ones
    vis_by_rl: [u64; LIMIT + 1],
    lit_by_rl: [u64; LIMIT + 1],
    word_vis: [u64; NB],
    word_bytes: [u64; NB],
    lit_streaks: [u64; PB],
    lit_streak_vis: [u64; PB],
    lit_pairable: u64,
    lit_byte: Vec<u64>,
    // words
    distinct_all: u64,
    distinct_nonlit: u64,
    distinct_long: u64,
    vis_nonlit: u64,
    vis_long: u64,
    bytes_nonlit: u64,
    bytes_long: u64,
    freq_words: [u64; PB], // non-literal distinct words by visit count
    freq_vis: [u64; PB],
    topk_vis: [u64; PB],   // non-literal visits covered by each block's top 2^b words (by visits)
    topk_bytes: [u64; PB], // non-literal bytes covered by each block's top 2^b words (by bytes)
    // bands (production) and literal pieces
    bands: u64,
    band_w: [u64; PB],
    band_vis: [u64; PB],
    band_long: u64,
    band_long_vis: u64,
    lpieces: u64,
    lpiece_w: [u64; PB],
    lpiece_vis: [u64; PB],
    // rank space: forward itinerary classes after k steps (k = 1, 2, 4, ..., 64), backward pieces
    classes: [u64; 7],
    back_pieces: u64,
    // word windows: [k][0 word-only, 1 state end-to-end, 2 state every step]
    win_starts: [u64; 3],
    win_rep: [[u64; 3]; 3],
    cover_vis: [[u64; 3]; 3],
    cover_bytes: [[u64; 3]; 3],
    rep4_dist_bytes: [u64; PB],
    // k = 4, words + resume displacement: |rank offset| to the latest earlier source; greedy cover
    // by visit class (0 literal in a run of 1, 1 literal in a longer run, 2 short word, 3 long word)
    rep4s_off: [u64; PB],
    cover4s_class: [u64; 4],
    cover4w_class: [u64; 4],
    vis_class: [u64; 4],
    // chase locality
    step_lit: [u64; PB],
    step_non: [u64; PB],
    same_line: u64,
    same_page: u64,
    lru_text: [u64; PB + 1], // last bin: first touch of a line
    lru_lane: [u64; PB + 1],
}

macro_rules! addarr {
    ($a:expr, $b:expr) => {
        for (x, y) in $a.iter_mut().zip($b.iter()) {
            *x += *y;
        }
    };
}

impl Agg {
    fn new() -> Agg {
        Agg { lit_byte: vec![0; 256], ..Default::default() }
    }
    fn add(&mut self, o: &Agg) {
        self.blocks += o.blocks;
        self.n += o.n;
        self.m += o.m;
        self.strips += o.strips;
        self.primary_thick += o.primary_thick;
        addarr!(self.run_runs, o.run_runs);
        addarr!(self.run_rows, o.run_rows);
        addarr!(self.vis_by_rl, o.vis_by_rl);
        addarr!(self.lit_by_rl, o.lit_by_rl);
        addarr!(self.word_vis, o.word_vis);
        addarr!(self.word_bytes, o.word_bytes);
        addarr!(self.lit_streaks, o.lit_streaks);
        addarr!(self.lit_streak_vis, o.lit_streak_vis);
        self.lit_pairable += o.lit_pairable;
        addarr!(self.lit_byte, o.lit_byte);
        self.distinct_all += o.distinct_all;
        self.distinct_nonlit += o.distinct_nonlit;
        self.distinct_long += o.distinct_long;
        self.vis_nonlit += o.vis_nonlit;
        self.vis_long += o.vis_long;
        self.bytes_nonlit += o.bytes_nonlit;
        self.bytes_long += o.bytes_long;
        addarr!(self.freq_words, o.freq_words);
        addarr!(self.freq_vis, o.freq_vis);
        addarr!(self.topk_vis, o.topk_vis);
        addarr!(self.topk_bytes, o.topk_bytes);
        self.bands += o.bands;
        addarr!(self.band_w, o.band_w);
        addarr!(self.band_vis, o.band_vis);
        self.band_long += o.band_long;
        self.band_long_vis += o.band_long_vis;
        self.lpieces += o.lpieces;
        addarr!(self.lpiece_w, o.lpiece_w);
        addarr!(self.lpiece_vis, o.lpiece_vis);
        addarr!(self.classes, o.classes);
        self.back_pieces += o.back_pieces;
        addarr!(self.win_starts, o.win_starts);
        for i in 0..3 {
            addarr!(self.win_rep[i], o.win_rep[i]);
            addarr!(self.cover_vis[i], o.cover_vis[i]);
            addarr!(self.cover_bytes[i], o.cover_bytes[i]);
        }
        addarr!(self.rep4_dist_bytes, o.rep4_dist_bytes);
        addarr!(self.rep4s_off, o.rep4s_off);
        addarr!(self.cover4s_class, o.cover4s_class);
        addarr!(self.cover4w_class, o.cover4w_class);
        addarr!(self.vis_class, o.vis_class);
        addarr!(self.step_lit, o.step_lit);
        addarr!(self.step_non, o.step_non);
        self.same_line += o.same_line;
        self.same_page += o.same_page;
        addarr!(self.lru_text, o.lru_text);
        addarr!(self.lru_lane, o.lru_lane);
    }
}

/// Global, across blocks: non-literal words by hash (visits, blocks seen), and display bytes for
/// each block's 48 most visited non-literal words
#[derive(Default)]
struct Global {
    words: HashMap<u64, (u64, u32, u32), IdB>,
    show: HashMap<Vec<u8>, u64, FxB>,
    /// literal streaks of >= 17 visits: [length class 17-32, 33-64, >= 65][content class] = (streaks, visits)
    sclass: [[(u64, u64); 5]; 3],
    /// streaks of 33-64 visits by exact length
    slen: Vec<u64>,
    /// visits of streaks >= 33 whose row is in a run of length 1, and all of them
    s33_rl1: (u64, u64),
    /// all-literal windows inside literal streaks, aligned at the streak start: [8, 16, 32] -> (windows, streaks with >= 1)
    lwin: [(u64, u64); 3],
    /// the 10 bytes before each streak of >= 33 visits
    sctx: HashMap<Vec<u8>, u64, FxB>,
    need50: Vec<u32>,
    need90: Vec<u32>,
    need99: Vec<u32>,
}

/// LRU stack distances of a sequence of line ids (distinct lines between two touches of one line)
fn lru(seq: &[u32], nlines: usize, out: &mut [u64; PB + 1]) {
    let len = seq.len();
    let mut fen = vec![0i32; len + 1];
    let mut last = vec![u32::MAX; nlines];
    let add = |fen: &mut Vec<i32>, mut i: usize, v: i32| {
        i += 1;
        while i <= len {
            fen[i] += v;
            i += i & i.wrapping_neg();
        }
    };
    let sum = |fen: &Vec<i32>, mut i: usize| -> i64 {
        // prefix sum of [0, i)
        let mut s = 0i64;
        while i > 0 {
            s += fen[i] as i64;
            i -= i & i.wrapping_neg();
        }
        s
    };
    for (t, &l) in seq.iter().enumerate() {
        let p = last[l as usize];
        if p == u32::MAX {
            out[PB] += 1;
        } else {
            let p = p as usize;
            let d = (sum(&fen, t) - sum(&fen, p + 1)) as u64; // distinct lines in (p, t)
            out[if d == 0 { 0 } else { p2(d + 1) }] += 1;
            add(&mut fen, p, -1);
        }
        add(&mut fen, t, 1);
        last[l as usize] = t as u32;
    }
}

struct Row {
    line: String,
}

#[allow(clippy::too_many_lines)]
fn block(l: &[u8], p: u32, stored: u32, k: Kernels, a: &mut Agg, g: &mut Global) -> Option<Row> {
    let n = l.len();
    let p = p as usize;
    // C and LF
    let mut c0 = [0u32; 256];
    {
        let mut cnt = [0u32; 256];
        for &b in l {
            cnt[b as usize] += 1;
        }
        let mut acc = 0;
        for c in 0..256 {
            c0[c] = acc;
            acc += cnt[c];
        }
    }
    let mut lf = vec![0u32; n];
    {
        let mut at = c0;
        for (i, &b) in l.iter().enumerate() {
            lf[i] = at[b as usize];
            at[b as usize] += 1;
        }
    }
    // maximal runs, thin rows (retained), strips (a thick run split at the primary)
    let mut kept = vec![false; n];
    let mut runlen = vec![0u8; n];
    let mut strip = vec![u32::MAX; n];
    let mut ns = 0u32;
    let mut primary_thick = 0u64;
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && l[j] == l[i] {
            j += 1;
        }
        let w = j - i;
        a.run_runs[len_bin(w)] += 1;
        a.run_rows[len_bin(w)] += w as u64;
        if w <= LIMIT {
            kept[i..j].fill(true);
            runlen[i..j].fill(w as u8);
        } else if (i..j).contains(&p) {
            if p > i {
                strip[i..p].fill(ns);
                ns += 1;
            }
            kept[p] = true;
            runlen[p] = 0;
            primary_thick = 1;
            if p + 1 < j {
                strip[p + 1..j].fill(ns);
                ns += 1;
            }
        } else {
            strip[i..j].fill(ns);
            ns += 1;
        }
        i = j;
    }
    // text order: T[n-1-s] = L[LF^s(p)]; one cycle
    let mut row_at = vec![0u32; n];
    let mut pos = vec![u32::MAX; n];
    let mut x = p;
    for s in 0..n {
        let t = n - 1 - s;
        if pos[x] != u32::MAX {
            eprintln!("block skipped: LF is not one cycle");
            return None;
        }
        row_at[t] = x as u32;
        pos[x] = t as u32;
        x = lf[x] as usize;
    }
    assert_eq!(x, p);
    let text: Vec<u8> = row_at.iter().map(|&r| l[r as usize]).collect();
    {
        let mut out = Vec::new();
        rle::unrle(&text, &mut out, k).expect("rle1");
        assert_eq!(crc::crc32(&out, k), stored, "text rebuilt by LF fails the block CRC");
    }
    drop(pos);
    // visits: retained rows in text order
    let mut rank = vec![u32::MAX; n];
    let mut m = 0usize;
    for (xr, r) in rank.iter_mut().enumerate() {
        if kept[xr] {
            *r = m as u32;
            m += 1;
        }
    }
    let vt: Vec<u32> = (0..n as u32)
        .filter(|&t| kept[row_at[t as usize] as usize])
        .collect();
    assert_eq!(vt.len(), m);
    let vr: Vec<u32> = vt.iter().map(|&t| rank[row_at[t as usize] as usize]).collect();
    let mut vis = vec![0u32; m];
    for (j, &r) in vr.iter().enumerate() {
        vis[r as usize] = j as u32;
    }
    // words: visit j spells T[vt[j-1] + 1 ..= vt[j]] (cyclic for j = 0), as slices of T T
    let mut t2 = text.clone();
    t2.extend_from_slice(&text);
    let span = |j: usize| -> (usize, usize) {
        if j == 0 {
            (vt[m - 1] as usize + 1, n + vt[0] as usize + 1)
        } else {
            (vt[j - 1] as usize + 1, vt[j] as usize + 1)
        }
    };
    let mut ids: HashMap<&[u8], u32, FxB> = HashMap::default();
    let mut wid = vec![0u32; m];
    let mut h = vec![0u32; m];
    let mut wlen: Vec<u32> = Vec::new();
    let mut wcnt: Vec<u32> = Vec::new();
    let mut total = 0usize;
    for j in 0..m {
        let (s, e) = span(j);
        let w = &t2[s..e];
        h[j] = w.len() as u32;
        total += w.len();
        let next = wlen.len() as u32;
        let id = *ids.entry(w).or_insert(next);
        if id == next {
            wlen.push(w.len() as u32);
            wcnt.push(0);
        }
        wcnt[id as usize] += 1;
        wid[j] = id;
    }
    assert_eq!(total, n, "words tile the text");
    let lit = |j: usize| h[j] == 1;
    let vclass = |j: usize| -> usize {
        if h[j] == 1 {
            usize::from(runlen[row_at[vt[j] as usize] as usize] != 1)
        } else if h[j] as usize <= LIMIT {
            2
        } else {
            3
        }
    };
    for j in 0..m {
        a.vis_class[vclass(j)] += 1;
    }
    let nlit = (0..m).filter(|&j| lit(j)).count() as u64;
    a.blocks += 1;
    a.n += n as u64;
    a.m += m as u64;
    a.strips += u64::from(ns);
    a.primary_thick += primary_thick;
    let mut long_vis = 0u64;
    for j in 0..m {
        let hj = h[j] as usize;
        a.word_vis[len_bin(hj)] += 1;
        a.word_bytes[len_bin(hj)] += hj as u64;
        let xr = row_at[vt[j] as usize] as usize;
        let rl = runlen[xr] as usize;
        a.vis_by_rl[rl] += 1;
        if hj == 1 {
            a.lit_by_rl[rl] += 1;
            a.lit_byte[text[vt[j] as usize] as usize] += 1;
        } else {
            a.vis_nonlit += 1;
            a.bytes_nonlit += hj as u64;
            if hj > LIMIT {
                long_vis += 1;
                a.vis_long += 1;
                a.bytes_long += hj as u64;
            }
        }
    }
    // literal streaks in text order
    {
        let mut j = 0;
        while j < m {
            if lit(j) {
                let s = j;
                while j < m && lit(j) {
                    j += 1;
                }
                let len = (j - s) as u64;
                a.lit_streaks[p2(len)] += 1;
                a.lit_streak_vis[p2(len)] += len;
                a.lit_pairable += len / 2;
                for (wi, wl) in [8u64, 16, 32].iter().enumerate() {
                    g.lwin[wi].0 += len / wl;
                    g.lwin[wi].1 += u64::from(len >= *wl);
                }
                if len >= 17 && s > 0 {
                    let t0 = vt[s] as usize;
                    debug_assert_eq!(vt[j - 1] as usize, t0 + len as usize - 1);
                    let bytes = &text[t0..t0 + len as usize];
                    let lc = if len <= 32 { 0 } else if len <= 64 { 1 } else { 2 };
                    let cc = if bytes.iter().all(|&b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && !bytes.iter().all(|b| b.is_ascii_digit()) {
                        0
                    } else if bytes.iter().all(|b| b.is_ascii_digit()) {
                        1
                    } else if bytes.contains(&b'-') && bytes.iter().all(|&b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b) || b == b'-' || b == b'$') {
                        2
                    } else if bytes.iter().all(|b| b.is_ascii_alphanumeric()) {
                        3
                    } else {
                        4
                    };
                    g.sclass[lc][cc].0 += 1;
                    g.sclass[lc][cc].1 += len;
                    if lc >= 1 {
                        if len <= 64 {
                            g.slen[len as usize] += 1;
                        }
                        g.s33_rl1.1 += len;
                        g.s33_rl1.0 += (s..j).filter(|&q| runlen[row_at[vt[q] as usize] as usize] == 1).count() as u64;
                        if t0 >= 10 {
                            *g.sctx.entry(text[t0 - 10..t0].to_vec()).or_insert(0) += len;
                        }
                    }
                }
            } else {
                j += 1;
            }
        }
    }
    // distinct words, visit skew (non-literal words)
    let nw = wlen.len();
    let mut nonlit_ids: Vec<u32> = (0..nw as u32).filter(|&i| wlen[i as usize] >= 2).collect();
    a.distinct_all += nw as u64;
    a.distinct_nonlit += nonlit_ids.len() as u64;
    a.distinct_long += nonlit_ids
        .iter()
        .filter(|&&i| wlen[i as usize] as usize > LIMIT)
        .count() as u64;
    for &i in &nonlit_ids {
        let c = u64::from(wcnt[i as usize]);
        a.freq_words[p2(c)] += 1;
        a.freq_vis[p2(c)] += c;
    }
    nonlit_ids.sort_unstable_by_key(|&i| std::cmp::Reverse(wcnt[i as usize]));
    let vis_nl: u64 = nonlit_ids.iter().map(|&i| u64::from(wcnt[i as usize])).sum();
    {
        let mut acc = 0u64;
        let mut need = [0u32; 3];
        let goals = [0.5, 0.9, 0.99];
        for (r, &i) in nonlit_ids.iter().enumerate() {
            acc += u64::from(wcnt[i as usize]);
            for (q, &gq) in goals.iter().enumerate() {
                if need[q] == 0 && acc as f64 >= gq * vis_nl as f64 {
                    need[q] = r as u32 + 1;
                }
            }
            let kk = r + 1;
            if kk.is_power_of_two() {
                a.topk_vis[kk.ilog2() as usize] += acc;
            }
        }
        let last = nonlit_ids.len();
        for b in 0..PB {
            if (1usize << b) > last {
                a.topk_vis[b] += acc;
            }
        }
        g.need50.push(need[0]);
        g.need90.push(need[1]);
        g.need99.push(need[2]);
        let mut by_bytes: Vec<u64> = nonlit_ids
            .iter()
            .map(|&i| u64::from(wcnt[i as usize]) * u64::from(wlen[i as usize]))
            .collect();
        by_bytes.sort_unstable_by(|x, y| y.cmp(x));
        let mut acc = 0u64;
        for (r, &v) in by_bytes.iter().enumerate() {
            acc += v;
            if (r + 1).is_power_of_two() {
                a.topk_bytes[(r + 1).ilog2() as usize] += acc;
            }
        }
        for b in 0..PB {
            if (1usize << b) > by_bytes.len() {
                a.topk_bytes[b] += acc;
            }
        }
    }
    {
        // representative bytes of each word id
        let mut rep_span = vec![(0usize, 0usize); nw];
        for j in 0..m {
            rep_span[wid[j] as usize] = span(j);
        }
        for &i in &nonlit_ids {
            let (s, e) = rep_span[i as usize];
            let e2 = g.words.entry(hash_bytes(&t2[s..e])).or_insert((0, 0, e as u32 - s as u32));
            e2.0 += u64::from(wcnt[i as usize]);
            e2.1 += 1;
        }
        for &i in nonlit_ids.iter().take(48) {
            let (s, e) = rep_span[i as usize];
            *g.show.entry(t2[s..e].to_vec()).or_insert(0) += u64::from(wcnt[i as usize]);
        }
    }
    // bands and literal pieces over entry rows y_j = LF(x_j) = row at text position vt[j] - 1
    let at_pos = |t: usize, s: usize| row_at[(t + n - s) % n] as usize;
    let mut entry_vis = vec![u32::MAX; n];
    for j in 0..m {
        entry_vis[at_pos(vt[j] as usize, 1)] = j as u32;
    }
    let mut bands = 0u64;
    let mut lpieces = 0u64;
    {
        let mut cur: Option<(bool, u64, usize)> = None; // (literal, width, last visit)
        let close = |cur: &mut Option<(bool, u64, usize)>, a: &mut Agg, bands: &mut u64, lp: &mut u64| {
            if let Some((litc, w, jl)) = cur.take() {
                if litc {
                    *lp += 1;
                    a.lpiece_w[p2(w)] += 1;
                    a.lpiece_vis[p2(w)] += w;
                } else {
                    *bands += 1;
                    a.band_w[p2(w)] += 1;
                    a.band_vis[p2(w)] += w;
                    if h[jl] as usize > LIMIT {
                        a.band_long += 1;
                        a.band_long_vis += w;
                    }
                }
            }
        };
        for y in 0..n {
            let j = entry_vis[y];
            if j == u32::MAX {
                close(&mut cur, &mut *a, &mut bands, &mut lpieces);
                continue;
            }
            let j = j as usize;
            let litj = kept[y];
            let join = match cur {
                Some((litc, _, jp)) if litc == litj => {
                    let fy = text[vt[j] as usize];
                    let fp = text[vt[jp] as usize];
                    if fy != fp {
                        false
                    } else if litj {
                        true
                    } else if h[j] != h[jp] {
                        false
                    } else {
                        let hh = h[j] as usize;
                        let (tj, tp) = (vt[j] as usize, vt[jp] as usize);
                        let ok = (1..hh).all(|s| strip[at_pos(tj, s)] == strip[at_pos(tp, s)]);
                        if ok {
                            assert_eq!(at_pos(tj, hh), at_pos(tp, hh) + 1, "band exits adjacent");
                            assert!(kept[at_pos(tj, hh)]);
                        }
                        ok
                    }
                }
                _ => false,
            };
            if join {
                if let Some(c) = cur.as_mut() {
                    c.1 += 1;
                    c.2 = j;
                }
            } else {
                close(&mut cur, &mut *a, &mut bands, &mut lpieces);
                cur = Some((litj, 1, j));
            }
        }
        close(&mut cur, &mut *a, &mut bands, &mut lpieces);
    }
    a.bands += bands;
    a.lpieces += lpieces;
    // rank space: forward links r -> next rank, carrying the next visit's word
    let nx: Vec<u32> = (0..m).map(|r| vr[(vis[r] as usize + 1) % m]).collect();
    let wn: Vec<u32> = (0..m).map(|r| wid[(vis[r] as usize + 1) % m]).collect();
    let mut breaks = [0u64; 7];
    for r in 0..m - 1 {
        let (mut x0, mut x1) = (r, r + 1);
        let mut t = 0u32;
        let b = loop {
            t += 1;
            if t > CAP {
                break CAP + 1;
            }
            let (n0, n1) = (nx[x0] as usize, nx[x1] as usize);
            if n1 != n0 + 1 || wn[x0] != wn[x1] {
                break t;
            }
            x0 = n0;
            x1 = n1;
        };
        for (q, kk) in [1u32, 2, 4, 8, 16, 32, 64].iter().enumerate() {
            if b <= *kk {
                breaks[q] += 1;
            }
        }
    }
    for q in 0..7 {
        a.classes[q] += 1 + breaks[q];
    }
    let mut back = 1u64;
    for r in 0..m - 1 {
        let (j0, j1) = (vis[r] as usize, vis[r + 1] as usize);
        let (p0, p1) = (vr[(j0 + m - 1) % m], vr[(j1 + m - 1) % m]);
        if !(p1 == p0 + 1 && wid[j0] == wid[j1]) {
            back += 1;
        }
    }
    a.back_pieces += back;
    // word windows in text order: word-only, state end-to-end (rank displacement to the resume
    // rank), state at every step (every rank delta)
    let mut rep4 = [0f64; 3];
    for (ki, &kk) in KS.iter().enumerate() {
        if m <= kk + 1 {
            continue;
        }
        let nwin = m - kk; // windows whose resume visit j + k exists
        a.win_starts[ki] += nwin as u64;
        for mode in 0..3 {
            let mut first: HashMap<u64, (u32, u32), IdB> = HashMap::default();
            first.reserve(nwin);
            let mut rep = vec![false; nwin];
            for j in 0..nwin {
                let mut key = 0x1234_5678u64 + mode as u64;
                for t in 0..kk {
                    key = fold(key, u64::from(wid[j + t]));
                }
                if mode == 1 {
                    key = fold(key, (i64::from(vr[j + kk]) - i64::from(vr[j])) as u64);
                } else if mode == 2 {
                    for t in 0..kk {
                        key = fold(key, (i64::from(vr[j + t + 1]) - i64::from(vr[j + t])) as u64);
                    }
                }
                match first.get_mut(&key) {
                    Some(e) => {
                        rep[j] = true;
                        if kk == 4 && mode == 0 {
                            let d = u64::from(vt[j] - vt[e.1 as usize]);
                            a.rep4_dist_bytes[p2(d)] += 1;
                        }
                        if kk == 4 && mode == 1 {
                            a.rep4s_off[p2(u64::from(vr[j].abs_diff(vr[e.1 as usize])))] += 1;
                        }
                        e.1 = j as u32;
                    }
                    None => {
                        first.insert(key, (j as u32, j as u32));
                    }
                }
            }
            let nrep = rep.iter().filter(|&&r| r).count() as u64;
            a.win_rep[ki][mode] += nrep;
            if kk == 4 {
                rep4[mode] = nrep as f64 / nwin as f64;
            }
            let mut j = 0;
            while j < nwin {
                if rep[j] {
                    if kk == 4 && mode == 1 {
                        for t in 0..kk {
                            a.cover4s_class[vclass(j + t)] += 1;
                        }
                    }
                    if kk == 4 && mode == 0 {
                        for t in 0..kk {
                            a.cover4w_class[vclass(j + t)] += 1;
                        }
                    }
                    a.cover_vis[ki][mode] += kk as u64;
                    a.cover_bytes[ki][mode] += (0..kk).map(|t| u64::from(h[j + t])).sum::<u64>();
                    j += kk;
                } else {
                    j += 1;
                }
            }
        }
    }
    // chase locality: the read at visit j is links[vr[j]] (4 bytes a link, 64-byte lines)
    for j in 1..m {
        let d = u64::from(vr[j].abs_diff(vr[j - 1]));
        if lit(j) {
            a.step_lit[p2(d)] += 1;
        } else {
            a.step_non[p2(d)] += 1;
        }
        a.same_line += u64::from(vr[j] / 16 == vr[j - 1] / 16);
        a.same_page += u64::from(vr[j] / 1024 == vr[j - 1] / 1024);
    }
    let nlines = m / 16 + 1;
    let seq: Vec<u32> = vr.iter().map(|&r| r / 16).collect();
    lru(&seq, nlines, &mut a.lru_text);
    let mut lane_hits = [0u64; PB + 1];
    {
        // 96 anchors at ranks root + i m / 96, 12 lanes taking segments in anchor order
        let root = vr[0] as usize;
        let at: Vec<usize> = (0..SEGS).map(|i| vis[(root + i * m / SEGS) % m] as usize).collect();
        let mut sorted = at.clone();
        sorted.sort_unstable();
        sorted.dedup();
        let seg_len = |s: usize| -> usize {
            let q = sorted.partition_point(|&v| v <= s);
            let nxt = if q < sorted.len() { sorted[q] } else { sorted[0] + m };
            nxt - s
        };
        let mut seq = Vec::with_capacity(m);
        let mut lane: Vec<Option<(usize, usize, usize)>> = vec![None; LANES]; // (start, done, len)
        let mut next = 0usize;
        let mut taken = vec![false; m];
        let mut take = |next: &mut usize| -> Option<(usize, usize, usize)> {
            while *next < SEGS {
                let s = at[*next];
                *next += 1;
                if !taken[s] {
                    taken[s] = true;
                    return Some((s, 0, seg_len(s)));
                }
            }
            None
        };
        for ln in lane.iter_mut() {
            *ln = take(&mut next);
        }
        while lane.iter().any(|x| x.is_some()) {
            for ln in lane.iter_mut() {
                if let Some((s, d, len)) = ln {
                    seq.push(vr[(*s + *d) % m] / 16);
                    *d += 1;
                    if *d == *len {
                        *ln = take(&mut next);
                    }
                }
            }
        }
        assert_eq!(seq.len(), m, "the segments tile the tour");
        lru(&seq, nlines, &mut lane_hits);
        addarr!(a.lru_lane, lane_hits);
    }
    let l1 = |hh: &[u64; PB + 1], lim: u64| -> f64 {
        // distances below lim lines (bins are ceil log2 of d + 1)
        let mut s = 0u64;
        for b in 0..PB {
            if (1u64 << b) <= lim {
                s += hh[b];
            }
        }
        s as f64 / m as f64
    };
    let mut line = String::new();
    write!(
        line,
        "{n}\t{m}\t{ns}\t{bands}\t{lpieces}\t{:.4}\t{:.3}\t{nw}\t{}\t{long_vis}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
        nlit as f64 / m as f64,
        n as f64 / m as f64,
        nonlit_ids.len(),
        (1 + breaks[0]) as f64 / m as f64,
        (1 + breaks[2]) as f64 / m as f64,
        rep4[0],
        rep4[1],
        rep4[2],
        l1(&lane_hits, 512),
        l1(&lane_hits, 4096),
        lane_hits[PB] as f64 / m as f64,
        back as f64 / m as f64,
    )
    .unwrap();
    Some(Row { line })
}

fn pct(x: u64, d: u64) -> String {
    format!("{:.2}%", 100.0 * x as f64 / d.max(1) as f64)
}

fn report(a: &Agg, g: &Global, label: &str) -> String {
    let mut s = String::new();
    let w = &mut s;
    writeln!(w, "## {label}").unwrap();
    writeln!(w, "blocks {} n {} m {} ({:.3} bytes a visit, m/n {:.4}) strips {} primary-in-thick {}", a.blocks, a.n, a.m, a.n as f64 / a.m as f64, a.m as f64 / a.n as f64, a.strips, a.primary_thick).unwrap();
    let runs: u64 = a.run_runs.iter().sum();
    writeln!(w, "\n### L runs (maximal) by length: runs, rows (share of runs, share of n)").unwrap();
    for b in 0..NB {
        writeln!(w, "len {:>9}\truns {:>10}\t{:>7}\trows {:>11}\t{:>7}", LEN_LABEL[b], a.run_runs[b], pct(a.run_runs[b], runs), a.run_rows[b], pct(a.run_rows[b], a.n)).unwrap();
    }
    writeln!(w, "total runs {runs}; thin runs (<= 16) {}; thick runs {}", a.run_runs[..16].iter().sum::<u64>(), a.run_runs[16..].iter().sum::<u64>()).unwrap();
    writeln!(w, "\n### m(LIMIT) and strips(LIMIT) from the run histogram (rows in runs <= LIMIT; runs > LIMIT; primary split ignored)").unwrap();
    for lim in [1usize, 2, 4, 8, 12, 16] {
        let mm: u64 = a.run_rows[..lim].iter().sum();
        let st: u64 = a.run_runs[lim..].iter().sum();
        writeln!(w, "LIMIT {lim:>2}: m {mm} ({:.4} of n), strips {st}", mm as f64 / a.n as f64).unwrap();
    }
    for (lim, lo) in [(32usize, 16usize), (64, 17)] {
        let mm: u64 = a.run_rows[..=lo].iter().sum();
        let st: u64 = a.run_runs[lo + 1..].iter().sum();
        writeln!(w, "LIMIT {lim:>2}: m {mm} ({:.4} of n), strips {st}", mm as f64 / a.n as f64).unwrap();
    }
    writeln!(w, "\n### visits by the thin-run length of their row (0 = primary inside a thick run): visits, literal share").unwrap();
    for rl in 0..=LIMIT {
        writeln!(w, "runlen {rl:>2}\tvisits {:>10}\t{:>7}\tliteral {:>10}\t{:>7} of them", a.vis_by_rl[rl], pct(a.vis_by_rl[rl], a.m), a.lit_by_rl[rl], pct(a.lit_by_rl[rl], a.vis_by_rl[rl])).unwrap();
    }
    writeln!(w, "\n### return word length per visit: visits, bytes").unwrap();
    for b in 0..NB {
        writeln!(w, "len {:>9}\tvisits {:>10}\t{:>7}\tbytes {:>11}\t{:>7}", LEN_LABEL[b], a.word_vis[b], pct(a.word_vis[b], a.m), a.word_bytes[b], pct(a.word_bytes[b], a.n)).unwrap();
    }
    let nl = a.m - a.word_vis[0];
    writeln!(w, "literal visits {} ({}), non-literal {} ({}), long (> 16 B) {} ({}) carrying {} of bytes; non-literal bytes {} ({:.2} B a non-literal visit)", a.word_vis[0], pct(a.word_vis[0], a.m), nl, pct(nl, a.m), a.vis_long, pct(a.vis_long, a.m), pct(a.bytes_long, a.n), pct(a.bytes_nonlit, a.n), a.bytes_nonlit as f64 / nl.max(1) as f64).unwrap();
    writeln!(w, "\n### literal streaks (consecutive literal visits in text order)").unwrap();
    let ls: u64 = a.lit_streaks.iter().sum();
    for b in 0..PB {
        if a.lit_streaks[b] > 0 {
            writeln!(w, "streak {:>9}\tstreaks {:>9}\t{:>7}\tvisits {:>10}\t{:>7} of literal", p2_label(b), a.lit_streaks[b], pct(a.lit_streaks[b], ls), a.lit_streak_vis[b], pct(a.lit_streak_vis[b], a.word_vis[0])).unwrap();
        }
    }
    writeln!(w, "streaks {ls}, mean {:.3} literal visits a streak; pairable (sum floor(s/2)) {} = {} of m", a.word_vis[0] as f64 / ls.max(1) as f64, a.lit_pairable, pct(a.lit_pairable, a.m)).unwrap();
    {
        let classes: [(&str, fn(u8) -> bool); 7] = [
            ("digit 0-9", |b| b.is_ascii_digit()),
            ("hex a-f", |b| (b'a'..=b'f').contains(&b)),
            ("other lowercase", |b| b.is_ascii_lowercase() && !(b'a'..=b'f').contains(&b)),
            ("uppercase", |b| b.is_ascii_uppercase()),
            ("punct/space", |b| b.is_ascii_punctuation() || b == b' '),
            (">= 0x80 (UTF-8)", |b| b >= 0x80),
            ("other control", |b| b < 0x20 || b == 0x7f),
        ];
        let tot: u64 = a.lit_byte.iter().sum();
        let mut line = String::from("literal visits by byte class:");
        for (name, f) in classes {
            let c: u64 = (0..256).filter(|&b| f(b as u8)).map(|b| a.lit_byte[b]).sum();
            write!(line, " {name} {}", pct(c, tot)).unwrap();
        }
        writeln!(w, "{line}").unwrap();
        let mut top: Vec<(usize, u64)> = (0..256).map(|b| (b, a.lit_byte[b])).collect();
        top.sort_by(|x, y| y.1.cmp(&x.1));
        let mut line = String::from("top literal bytes:");
        for &(b, c) in top.iter().take(16) {
            write!(line, " {:?} {}", b as u8 as char, pct(c, tot)).unwrap();
        }
        writeln!(w, "{line}").unwrap();
    }
    {
        let names = ["lowercase hex [0-9a-f] (not all digits)", "digits only", "GUID-like [0-9A-F$-] with '-'", "other alphanumeric", "other (punctuation)"];
        for (lc, lname) in ["17-32", "33-64", ">= 65"].iter().enumerate() {
            let mut line = format!("literal streaks of {lname} visits by content:");
            for (cc, nm) in names.iter().enumerate() {
                write!(line, " {nm} {} streaks / {} visits;", g.sclass[lc][cc].0, g.sclass[lc][cc].1).unwrap();
            }
            writeln!(w, "{line}").unwrap();
        }
        let mut line = String::from("streaks of 33-64 visits by exact length (top):");
        let mut v: Vec<(usize, u64)> = (33..=64).map(|q| (q, g.slen[q])).collect();
        v.sort_by(|x, y| y.1.cmp(&x.1));
        for (q, c) in v.iter().take(8) {
            write!(line, " {q}:{c}").unwrap();
        }
        writeln!(w, "{line}").unwrap();
        writeln!(w, "visits in streaks >= 33 whose row is in a run of length 1: {} of {} ({})", g.s33_rl1.0, g.s33_rl1.1, pct(g.s33_rl1.0, g.s33_rl1.1)).unwrap();
        for (wi, wl) in [8u64, 16, 32].iter().enumerate() {
            writeln!(w, "all-literal {wl}-code windows aligned at streak starts: {} windows = {} visits ({} of m, {} of literal), entered by {} streaks", g.lwin[wi].0, g.lwin[wi].0 * wl, pct(g.lwin[wi].0 * wl, a.m), pct(g.lwin[wi].0 * wl, a.word_vis[0]), g.lwin[wi].1).unwrap();
        }
        let mut v: Vec<(&Vec<u8>, &u64)> = g.sctx.iter().collect();
        v.sort_by(|x, y| y.1.cmp(x.1));
        let tot: u64 = g.sctx.values().sum();
        let mut line = String::from("10 bytes before streaks >= 33, by visits:");
        for (c, n) in v.iter().take(10) {
            write!(line, " {:?}:{}", String::from_utf8_lossy(c), pct(**n, tot)).unwrap();
        }
        writeln!(w, "{line}").unwrap();
    }
    writeln!(w, "\n### words").unwrap();
    writeln!(w, "distinct words a block, summed: all {} non-literal {} long {}; non-literal visits {} ({:.2} visits a distinct non-literal word); long visits {} ({:.2} a distinct long word)", a.distinct_all, a.distinct_nonlit, a.distinct_long, a.vis_nonlit, a.vis_nonlit as f64 / a.distinct_nonlit.max(1) as f64, a.vis_long, a.vis_long as f64 / a.distinct_long.max(1) as f64).unwrap();
    writeln!(w, "production dictionary entries (non-literal bands) {} = {:.3}x the distinct non-literal words", a.bands, a.bands as f64 / a.distinct_nonlit.max(1) as f64).unwrap();
    writeln!(w, "non-literal distinct words by visits per word (words, visits)").unwrap();
    for b in 0..PB {
        if a.freq_words[b] > 0 {
            writeln!(w, "visited {:>11}\twords {:>9}\t{:>7}\tvisits {:>10}\t{:>7}", p2_label(b), a.freq_words[b], pct(a.freq_words[b], a.distinct_nonlit), a.freq_vis[b], pct(a.freq_vis[b], a.vis_nonlit)).unwrap();
        }
    }
    writeln!(w, "coverage by each block's top K non-literal words: K, share of non-literal visits (by visit rank), share of non-literal bytes (by byte rank)").unwrap();
    for b in 0..PB {
        writeln!(w, "K {:>8}\tvisits {:>7}\tbytes {:>7}", 1u64 << b, pct(a.topk_vis[b], a.vis_nonlit), pct(a.topk_bytes[b], a.bytes_nonlit)).unwrap();
    }
    let med = |v: &Vec<u32>| -> u32 {
        let mut v = v.clone();
        v.sort_unstable();
        if v.is_empty() { 0 } else { v[v.len() / 2] }
    };
    writeln!(w, "words a block needs for 50/90/99% of its non-literal visits, median over blocks: {} / {} / {}", med(&g.need50), med(&g.need90), med(&g.need99)).unwrap();
    let gw = g.words.len() as u64;
    let multi = g.words.values().filter(|e| e.1 >= 2).count() as u64;
    let multi_vis: u64 = g.words.values().filter(|e| e.1 >= 2).map(|e| e.0).sum();
    writeln!(w, "across blocks: {gw} distinct non-literal words; {multi} ({}) occur in >= 2 blocks, carrying {} of non-literal visits", pct(multi, gw), pct(multi_vis, a.vis_nonlit)).unwrap();
    let mut show: Vec<(&Vec<u8>, &u64)> = g.show.iter().collect();
    show.sort_by(|x, y| y.1.cmp(x.1));
    let mut line = String::from("most visited non-literal words (summed over the blocks where each is a top-48 word):");
    for (wd, c) in show.iter().take(24) {
        write!(line, " {:?}={}", String::from_utf8_lossy(wd), c).unwrap();
    }
    writeln!(w, "{line}").unwrap();
    writeln!(w, "\n### production bands (non-literal) and literal pieces").unwrap();
    writeln!(w, "bands {} ({:.2} a block), mean width {:.3} visits; long-word bands {} covering {} visits", a.bands, a.bands as f64 / a.blocks as f64, a.vis_nonlit as f64 / a.bands.max(1) as f64, a.band_long, a.band_long_vis).unwrap();
    for b in 0..PB {
        if a.band_w[b] > 0 {
            writeln!(w, "band width {:>9}\tbands {:>9}\t{:>7}\tvisits {:>10}\t{:>7} of non-literal", p2_label(b), a.band_w[b], pct(a.band_w[b], a.bands), a.band_vis[b], pct(a.band_vis[b], a.vis_nonlit)).unwrap();
        }
    }
    let ge2: u64 = a.band_vis[1..].iter().sum();
    writeln!(w, "non-literal visits in bands of width >= 2: {ge2} ({} of non-literal, {} of m)", pct(ge2, a.vis_nonlit), pct(ge2, a.m)).unwrap();
    writeln!(w, "literal pieces {} , mean width {:.3}", a.lpieces, a.word_vis[0] as f64 / a.lpieces.max(1) as f64).unwrap();
    for b in 0..PB {
        if a.lpiece_w[b] > 0 {
            writeln!(w, "literal piece width {:>9}\tpieces {:>9}\t{:>7}\tvisits {:>10}\t{:>7} of literal", p2_label(b), a.lpiece_w[b], pct(a.lpiece_w[b], a.lpieces), a.lpiece_vis[b], pct(a.lpiece_vis[b], a.word_vis[0])).unwrap();
        }
    }
    let lge2: u64 = a.lpiece_vis[1..].iter().sum();
    writeln!(w, "literal visits in pieces of width >= 2: {lge2} ({} of literal)", pct(lge2, a.word_vis[0])).unwrap();
    writeln!(w, "\n### rank space: itinerary classes of the forward links (ranks that share link translation and word for k steps)").unwrap();
    for (q, kk) in [1, 2, 4, 8, 16, 32, 64].iter().enumerate() {
        writeln!(w, "k {kk:>2}: classes {:>10} = {:.4} m, mean width {:.3}", a.classes[q], a.classes[q] as f64 / a.m as f64, a.m as f64 / a.classes[q] as f64).unwrap();
    }
    writeln!(w, "backward (psi) pieces in rank space {} = {:.4} m", a.back_pieces, a.back_pieces as f64 / a.m as f64).unwrap();
    writeln!(w, "\n### word windows in text order (window j..j+k, resume visit j+k exists): repeats an earlier window; greedy non-overlapping cover").unwrap();
    for (ki, kk) in KS.iter().enumerate() {
        for (mode, name) in ["words only", "words + resume displacement", "words + every rank delta"].iter().enumerate() {
            writeln!(w, "k {kk}: {name:>28}: repeated starts {} ; greedy cover {} of visits, {} of bytes", pct(a.win_rep[ki][mode], a.win_starts[ki]), pct(a.cover_vis[ki][mode], a.m), pct(a.cover_bytes[ki][mode], a.n)).unwrap();
        }
    }
    let r4: u64 = a.rep4_dist_bytes.iter().sum();
    let mut line = String::from("k 4 words-only repeats, text distance to the latest earlier occurrence (bytes):");
    for b in 0..PB {
        if a.rep4_dist_bytes[b] > 0 {
            write!(line, " {}:{}", p2_label(b), pct(a.rep4_dist_bytes[b], r4)).unwrap();
        }
    }
    writeln!(w, "{line}").unwrap();
    {
        let tot: u64 = a.rep4s_off.iter().sum();
        let mut line = String::from("k 4 words + resume displacement repeats, |rank offset| to the latest earlier source:");
        for b in 0..PB {
            if a.rep4s_off[b] > 0 {
                write!(line, " {}:{}", p2_label(b), pct(a.rep4s_off[b], tot)).unwrap();
            }
        }
        writeln!(w, "{line}").unwrap();
        let names = ["literal, run of 1", "literal, run of 2-16", "short word 2-16 B", "long word > 16 B"];
        let mut line = String::from("visit classes (visits, share of m; k 4 state-carrying greedy cover inside the class):");
        for c in 0..4 {
            write!(line, " {} {} ({}; covered {}, words-only {});", names[c], a.vis_class[c], pct(a.vis_class[c], a.m), pct(a.cover4s_class[c], a.vis_class[c]), pct(a.cover4w_class[c], a.vis_class[c])).unwrap();
        }
        writeln!(w, "{line}").unwrap();
    }
    writeln!(w, "\n### chase locality: |rank delta| between consecutive visits (4-byte links)").unwrap();
    let sl: u64 = a.step_lit.iter().sum();
    let sn: u64 = a.step_non.iter().sum();
    for b in 0..PB {
        if a.step_lit[b] + a.step_non[b] > 0 {
            writeln!(w, "delta {:>11}\tliteral {:>10} {:>7}\tnon-literal {:>10} {:>7}", p2_label(b), a.step_lit[b], pct(a.step_lit[b], sl), a.step_non[b], pct(a.step_non[b], sn)).unwrap();
        }
    }
    writeln!(w, "same 64-byte line {} of steps; same 4 KiB page {}", pct(a.same_line, sl + sn), pct(a.same_page, sl + sn)).unwrap();
    for (name, hh) in [("single strand, text order", &a.lru_text), ("96 segments, 12 lanes", &a.lru_lane)] {
        let tot: u64 = hh.iter().sum();
        let mut line = format!("LRU stack distance of link lines ({name}):");
        for b in 0..PB {
            if hh[b] > 0 {
                let lab = if b == 0 { "0".to_string() } else if b == 1 { "1".to_string() } else { format!("{}-{}", 1u64 << (b - 1), (1u64 << b) - 1) };
                write!(line, " {}:{}", lab, pct(hh[b], tot)).unwrap();
            }
        }
        write!(line, " first-touch:{}", pct(hh[PB], tot)).unwrap();
        let below = |lim: u64| -> u64 { (0..PB).filter(|&b| (1u64 << b) <= lim).map(|b| hh[b]).sum() };
        write!(line, " | reuse within 512 lines (32 KiB) {}, within 4096 lines (256 KiB) {}", pct(below(512), tot), pct(below(4096), tot)).unwrap();
        writeln!(w, "{line}").unwrap();
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("x1");
    let path = args.get(2).cloned().unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let out_tsv = args.get(3).cloned();
    let stride: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(20);
    let k = Kernels::detect();
    // x1: the cost map's Open blocks and the shipped construction's counts
    let mut expect: HashMap<usize, (u64, u64, u64), FxB> = HashMap::default();
    if mode == "x1" {
        let tsv = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
        let mut lines = tsv.lines();
        let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
        let col = |name: &str| head.iter().position(|&h| h == name).unwrap();
        let (ci, cm, cs, cb) = (col("is_open"), col("m"), col("strips"), col("bands"));
        for (idx, r) in lines.enumerate() {
            let f: Vec<&str> = r.split('\t').collect();
            if f[ci] == "1" {
                expect.insert(idx, (f[cm].parse().unwrap(), f[cs].parse().unwrap(), f[cb].parse().unwrap()));
            }
        }
    }
    let data = std::fs::read(&path).unwrap();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let mut a = Agg::new();
    let mut g = Global { slen: vec![0; 65], ..Default::default() };
    let mut rows = String::from("block\tn\tm\tstrips\tbands\tlit_pieces\tlit_frac\tbytes_per_visit\tdistinct_words\tdistinct_nonlit\tlong_visits\tclasses1_over_m\tclasses4_over_m\trep4_words\trep4_state_end\trep4_state_all\tlane_reuse_32k\tlane_reuse_256k\tlane_first_touch\tback_pieces_over_m\n");
    let (mut skipped, mut checked) = (0u64, 0u64);
    let t0 = std::time::Instant::now();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let take = match mode {
            "x1" => expect.contains_key(&idx),
            _ => idx % stride == 0,
        };
        if take {
            mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
            let n = l.len();
            let mut ok = true;
            if mode != "x1" {
                // approximate admission (open.rs OpenCells::cap and sym_open): maximal runs r,
                // 1/64 <= r/n < 0.21, the dense cap when r/n >= 0.10, symbols under 32% of the bound
                let r = 1 + l.windows(2).filter(|w| w[0] != w[1]).count();
                let sym_open = (b.syms.len() as u64) * 100 < (b.max_len as u64) * 32;
                ok = n > 0 && n <= 900_000 && (b.orig_ptr as usize) < n && sym_open && r * 64 >= n && r * 100 < n * 21;
                if ok && r * 10 >= n {
                    let mut thin = 0usize;
                    let mut strips = 0usize;
                    let mut i = 0;
                    while i < n {
                        let mut j = i + 1;
                        while j < n && l[j] == l[i] {
                            j += 1;
                        }
                        if j - i <= LIMIT { thin += j - i } else { strips += 1 }
                        i = j;
                    }
                    ok = thin as u64 <= (256_000u64).min(n as u64 * 27 / 100) && strips <= 16_384;
                }
            }
            if ok {
                let mut one = Agg::new();
                match block(&l, b.orig_ptr, b.crc, k, &mut one, &mut g) {
                    Some(row) => {
                        if let Some(&(em, es, eb)) = expect.get(&idx) {
                            if std::env::var("DIAG").is_ok() {
                                eprintln!("DIAG block {idx} m {} strips {} bands {} lpieces {} sum {} expected m {em} strips {es} bands {eb}", one.m, one.strips, one.bands, one.lpieces, one.bands + one.lpieces);
                                if idx > 6 { std::process::exit(0); }
                            } else {
                                // the shipped seal pushes a band for every piece: non-literal bands and literal pieces
                                assert_eq!((one.m, one.strips, one.bands + one.lpieces), (em, es, eb), "block {idx}: m, strips, bands against the shipped construction");
                            }
                            checked += 1;
                        }
                        a.add(&one);
                        rows.push_str(&format!("{idx}\t{}\n", row.line));
                    }
                    None => skipped += 1,
                }
            }
        }
        idx += 1;
        syms = b.syms;
    }
    let label = format!("{mode}: {path} (stride {}; production counts asserted on {checked} blocks; {skipped} skipped as not one cycle; {:.1} s)", if mode == "x1" { 1 } else { stride }, t0.elapsed().as_secs_f64());
    let rep = report(&a, &g, &label);
    print!("{rep}");
    if let Some(p) = out_tsv {
        std::fs::File::create(&p).unwrap().write_all(rows.as_bytes()).unwrap();
    }
}
