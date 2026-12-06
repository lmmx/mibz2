//! Move-structure layouts of the derived run-coded column against packed edges on the
//! trigram return map `A = I(top_3gram) U {orig_ptr}`.
//!
//! Frozen pre-data registration: `registration.md` beside this crate. The shared fixture,
//! derived model, primary-row rule, `packed_edges` and `derived_select_rle_u8` are copied
//! verbatim from `../derived-column-routing/src/main.rs`; unused arms were removed.
//! Standalone probe: `#![forbid(unsafe_code)]`, public `mibz2` API only.

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

const INLINE32: usize = 32;
const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

// ---------------------------------------------------------------------------
// Block geometry and anchor-set builders (matching kgram-flat-frontier)
// ---------------------------------------------------------------------------

#[allow(dead_code)] // copied verbatim from the routing harness
struct BlockGeom {
    fl: Vec<u32>,
    lf: Vec<u32>,
    f_byte: Vec<u8>,
    l_runs: Vec<(usize, usize)>,
    top1_3gram: (usize, usize),
    num_cycles: usize,
    is_primitive: bool,
}

fn find_top_kgram_interval(fl: &[u32], f_byte: &[u8], k: usize) -> (usize, usize) {
    let n = f_byte.len();
    if n == 0 {
        return (0, 0);
    }
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 4]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let mut buf = [0u8; 4];
            let mut y = x;
            for slot in buf.iter_mut().take(k) {
                *slot = f_byte[y];
                y = fl[y] as usize;
            }
            Some(buf)
        } else {
            None
        };
        if key != prev {
            if prev.is_some() {
                let len = x - run_lo;
                if len > best_len {
                    best_len = len;
                    best = (run_lo, x);
                }
            }
            run_lo = x;
            prev = key;
        }
    }
    best
}

fn build_geom(l: &[u8]) -> BlockGeom {
    let n = l.len();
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
    let top1_3gram = find_top_kgram_interval(&fl, &f_byte, 3);

    let mut vis = vec![false; n];
    let mut num_cycles = 0usize;
    let mut max_cycle_len = 0usize;
    for s in 0..n {
        if vis[s] {
            continue;
        }
        num_cycles += 1;
        let mut x = s;
        let mut len = 0usize;
        while !vis[x] {
            vis[x] = true;
            x = fl[x] as usize;
            len += 1;
        }
        max_cycle_len = max_cycle_len.max(len);
    }
    let is_primitive = num_cycles == 1 && max_cycle_len == n;

    BlockGeom {
        fl,
        lf,
        f_byte,
        l_runs,
        top1_3gram,
        num_cycles,
        is_primitive,
    }
}

fn build_interval_mask(interval: (usize, usize), n: usize, orig_ptr: usize) -> Vec<bool> {
    let mut mask = vec![false; n];
    mask[interval.0..interval.1].fill(true);
    mask[orig_ptr] = true;
    mask
}

// ---------------------------------------------------------------------------
// Low-level safe chunk copies, bit select, and periodic repeat
// ---------------------------------------------------------------------------

#[inline(always)]
fn repeat(n: usize, out: &mut Vec<u8>) {
    let d = out.len();
    if d == 0 || d >= n {
        return;
    }
    out.resize(n, 0);
    let mut filled = d;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

#[inline(always)]
fn copy_chunks_32(src: &[u8], mut s: usize, len: usize, dst: &mut [u8], at: &mut usize) {
    let mut p = *at;
    let end = p + len;
    dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
    p += 32;
    s += 32;
    while p < end {
        dst[p..p + 32].copy_from_slice(&src[s..s + 32]);
        p += 32;
        s += 32;
    }
    *at = end;
}
// ---------------------------------------------------------------------------
// Control Arm 1: FlatSpanMap (packed_edges = top_3gram_flat_c32_1lane)
// ---------------------------------------------------------------------------

#[allow(dead_code)] // copied verbatim from the routing harness
struct FlatSpanMap {
    n: usize,
    mark: u32,
    bits: u32,
    edges: Vec<u32>,
    extra: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    visits: u64,
    cycle_len: usize,
}

impl FlatSpanMap {
    fn from_mask(geom: &BlockGeom, n: usize, orig_ptr: usize, mask: &[bool], pad: usize) -> Self {
        let mut anchors = Vec::new();
        let mut row_to_u = vec![u32::MAX; n];
        for (x, &keep) in mask.iter().enumerate() {
            if keep {
                row_to_u[x] = anchors.len() as u32;
                anchors.push(x);
            }
        }
        let m = anchors.len();
        let mark = row_to_u[orig_ptr];
        let bits = if m <= 1 {
            1
        } else {
            ((m - 1).ilog2() + 1).max(1)
        };
        let mut spans: Vec<u64> = Vec::new();
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut raw_next = Vec::with_capacity(m);
        let mut raw_code = Vec::with_capacity(m);
        let mut tmp = Vec::new();

        for &x in &anchors {
            tmp.clear();
            let mut y = x;
            loop {
                tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if mask[y] {
                    break;
                }
            }
            let v = row_to_u[y];
            let c = if let Some(&id) = word_map.get(&tmp) {
                id
            } else {
                let id = spans.len() as u32;
                let start = spelling.len() as u32;
                let len = tmp.len() as u32;
                spelling.extend_from_slice(&tmp);
                spans.push((u64::from(len) << 32) | u64::from(start));
                word_map.insert(tmp.clone(), id);
                id
            };
            raw_next.push(v);
            raw_code.push(c);
        }
        spelling.resize(spelling.len() + pad, 0);

        let code_cap = 1usize << (32 - bits);
        let (edges, extra) = if spans.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next, raw_code)
        };

        let mask_bits = (1u32 << bits) - 1;
        let mut j = mark;
        let mut at = 0usize;
        let mut visits = 0u64;
        for _ in 0..m {
            let edge = edges[j as usize];
            let code = if extra.is_empty() {
                edge >> bits
            } else {
                extra[j as usize]
            } as usize;
            at += (spans[code] >> 32) as usize;
            visits += 1;
            j = edge & mask_bits;
            if j == mark || at >= n {
                break;
            }
        }
        Self {
            n,
            mark,
            bits,
            edges,
            extra,
            spans,
            spelling,
            visits,
            cycle_len: at.min(n),
        }
    }

    fn struct_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    fn dict_bytes(&self) -> usize {
        self.spans.len() * 8 + self.spelling.len()
    }

    fn edge_next_code(&self, u: usize) -> (u32, u32) {
        let mask_bits = (1u32 << self.bits) - 1;
        let e = self.edges[u];
        let next = e & mask_bits;
        let code = if self.extra.is_empty() {
            e >> self.bits
        } else {
            self.extra[u]
        };
        (next, code)
    }

    fn word_bytes(&self, code: u32) -> &[u8] {
        let sp = self.spans[code as usize];
        let start = sp as u32 as usize;
        let len = (sp >> 32) as usize;
        &self.spelling[start..start + len]
    }
}

#[inline(never)]
fn consume_flat_c32_1lane(rep: &FlatSpanMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let bits = rep.bits;
    let mask = (1u32 << bits) - 1;
    let mark = rep.mark;
    let mut j = mark;
    let edges = &rep.edges;
    let extra = &rep.extra;
    let spans = &rep.spans;
    let spelling = &rep.spelling;
    if extra.is_empty() {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[(edge >> bits) as usize];
            j = edge & mask;
            copy_chunks_32(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    } else {
        for _ in 0..edges.len() {
            let edge = edges[j as usize];
            let sp = spans[extra[j as usize] as usize];
            j = edge & mask;
            copy_chunks_32(
                spelling,
                sp as u32 as usize,
                (sp >> 32) as usize,
                out,
                &mut at,
            );
            if j == mark || at >= n {
                break;
            }
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// Derived column on I(top_3gram) + primary-row rule exactness oracle
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PrimaryCase {
    Inside,
    OutsideMeeting,
    OutsideDisjoint,
}

#[derive(Clone, Copy)]
enum PrimaryRule {
    Inside {
        mark_r: u32,
    },
    OutsideMeeting {
        r_split: u32,
        r_dest: u32,
        s1_span: u64,
        s2_span: u64,
    },
    OutsideDisjoint {
        self_span: u64,
    },
}

#[allow(dead_code)] // copied verbatim from the routing harness
struct DerivedModel {
    k: usize,
    sigma: usize,
    l_d: Vec<u32>,
    c_d: Vec<u32>,
    lf_d: Vec<u32>,
    fl_d: Vec<u32>,
    pcase: PrimaryCase,
    shift: usize,
    mark_u: u32,
    split_exc: Option<(usize, usize, u32, u32)>,
    disjoint_exc: Option<u32>,
    d_to_fixture_code: Vec<Option<u32>>,
    runs_l_d: usize,
}

impl DerivedModel {
    fn build(geom: &BlockGeom, n: usize, orig_ptr: usize, fixture: &FlatSpanMap) -> Self {
        let (lo, hi) = geom.top1_3gram;
        let k = hi - lo;
        assert!(k >= 1, "empty top_3gram interval");

        let mut w = [0u8; 3];
        {
            let mut y = lo;
            for slot in &mut w {
                *slot = geom.f_byte[y];
                y = geom.fl[y] as usize;
            }
        }

        let mut raw_l_words: Vec<Vec<u8>> = Vec::with_capacity(k);
        let mut true_lf_d: Vec<usize> = Vec::with_capacity(k);
        let mut rev_tmp: Vec<u8> = Vec::new();
        for r in 0..k {
            let x = lo + r;
            rev_tmp.clear();
            let mut y = x;
            loop {
                y = geom.lf[y] as usize;
                rev_tmp.push(geom.f_byte[y]);
                if y >= lo && y < hi {
                    break;
                }
            }
            rev_tmp.reverse();
            raw_l_words.push(rev_tmp.clone());
            true_lf_d.push(y - lo);
        }

        let mut uniq_words: Vec<Vec<u8>> = raw_l_words.clone();
        uniq_words.sort_by(|a, b| {
            let la = a.len();
            let lb = b.len();
            let total_a = la + 3;
            let total_b = lb + 3;
            let m = total_a.min(total_b);
            for i in 0..m {
                let ca = if i < la { a[i] } else { w[i - la] };
                let cb = if i < lb { b[i] } else { w[i - lb] };
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            total_a.cmp(&total_b)
        });
        uniq_words.dedup();
        let sigma = uniq_words.len();

        let mut word_to_d: HashMap<&[u8], u32> = HashMap::with_capacity(sigma);
        for (d, wd) in uniq_words.iter().enumerate() {
            word_to_d.insert(wd.as_slice(), d as u32);
        }

        let mut l_d: Vec<u32> = Vec::with_capacity(k);
        let mut sym_counts: Vec<u32> = vec![0; sigma];
        for wd in &raw_l_words {
            let d = word_to_d[wd.as_slice()];
            l_d.push(d);
            sym_counts[d as usize] += 1;
        }

        let mut c_d: Vec<u32> = Vec::with_capacity(sigma + 1);
        let mut acc = 0u32;
        for &cnt in &sym_counts {
            c_d.push(acc);
            acc += cnt;
        }
        c_d.push(acc);
        assert_eq!(acc as usize, k);

        let mut seen = vec![0u32; sigma];
        let mut lf_d = vec![0u32; k];
        let mut fl_d = vec![0u32; k];
        for r in 0..k {
            let d = l_d[r] as usize;
            let lf_pred = c_d[d] + seen[d];
            seen[d] += 1;
            assert_eq!(
                lf_pred as usize, true_lf_d[r],
                "Derived-BWT LF mismatch at r={r} (n={n}, cycles={}, prim={})",
                geom.num_cycles, geom.is_primitive
            );
            lf_d[r] = lf_pred;
            fl_d[lf_pred as usize] = r as u32;
        }

        let mut cur_d = 0usize;
        let mut fwd_tmp = Vec::new();
        for (r, &fl_expected) in fl_d.iter().enumerate() {
            while r >= c_d[cur_d + 1] as usize {
                cur_d += 1;
            }
            let x = lo + r;
            fwd_tmp.clear();
            let mut y = x;
            loop {
                fwd_tmp.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if y >= lo && y < hi {
                    break;
                }
            }
            assert_eq!(
                y - lo,
                fl_expected as usize,
                "Derived-BWT FL mismatch at r={r}"
            );
            assert_eq!(
                fwd_tmp.as_slice(),
                uniq_words[cur_d].as_slice(),
                "Derived-BWT F_D word mismatch at r={r}"
            );
        }

        let mut fixture_word_to_code: HashMap<&[u8], u32> =
            HashMap::with_capacity(fixture.spans.len());
        for c in 0..fixture.spans.len() as u32 {
            fixture_word_to_code.insert(fixture.word_bytes(c), c);
        }

        let d_to_fixture_code: Vec<Option<u32>> = uniq_words
            .iter()
            .map(|wd| fixture_word_to_code.get(wd.as_slice()).copied())
            .collect();

        let (pcase, shift, mark_u, split_exc, disjoint_exc) = if orig_ptr >= lo && orig_ptr < hi {
            (
                PrimaryCase::Inside,
                0usize,
                (orig_ptr - lo) as u32,
                None,
                None,
            )
        } else {
            let shift = if orig_ptr < lo { 1usize } else { 0usize };
            let mark_u = if orig_ptr < lo { 0u32 } else { k as u32 };
            let mut s2 = Vec::new();
            let mut y = orig_ptr;
            let mut hit_interval = false;
            loop {
                s2.push(geom.f_byte[y]);
                y = geom.fl[y] as usize;
                if y >= lo && y < hi {
                    hit_interval = true;
                    break;
                }
                if y == orig_ptr {
                    break;
                }
            }
            if hit_interval {
                let r_dest = y - lo;
                let mut s1 = Vec::new();
                let mut z = orig_ptr;
                loop {
                    z = geom.lf[z] as usize;
                    s1.push(geom.f_byte[z]);
                    if z >= lo && z < hi {
                        break;
                    }
                }
                s1.reverse();
                let r_split = z - lo;
                assert_eq!(fl_d[r_split] as usize, r_dest);
                let s1_code = fixture_word_to_code[s1.as_slice()];
                let s2_code = fixture_word_to_code[s2.as_slice()];
                (
                    PrimaryCase::OutsideMeeting,
                    shift,
                    mark_u,
                    Some((r_split, r_dest, s1_code, s2_code)),
                    None,
                )
            } else {
                let self_code = fixture_word_to_code[s2.as_slice()];
                (
                    PrimaryCase::OutsideDisjoint,
                    shift,
                    mark_u,
                    None,
                    Some(self_code),
                )
            }
        };

        let mut runs_l_d = 1usize;
        for i in 1..k {
            if l_d[i] != l_d[i - 1] {
                runs_l_d += 1;
            }
        }

        Self {
            k,
            sigma,
            l_d,
            c_d,
            lf_d,
            fl_d,
            pcase,
            shift,
            mark_u,
            split_exc,
            disjoint_exc,
            d_to_fixture_code,
            runs_l_d,
        }
    }

    fn verify_against_fixture(&self, fixture: &FlatSpanMap) {
        let m = fixture.edges.len();
        let expected_m = match self.pcase {
            PrimaryCase::Inside => self.k,
            PrimaryCase::OutsideMeeting | PrimaryCase::OutsideDisjoint => self.k + 1,
        };
        assert_eq!(m, expected_m);
        assert_eq!(fixture.mark, self.mark_u);

        let mut cur_d = 0usize;
        for u in 0..m {
            let (fix_next, fix_code) = fixture.edge_next_code(u);
            let (pred_next, pred_code) = match self.pcase {
                PrimaryCase::Inside => {
                    let r = u;
                    while r >= self.c_d[cur_d + 1] as usize {
                        cur_d += 1;
                    }
                    (self.fl_d[r], self.d_to_fixture_code[cur_d].unwrap())
                }
                PrimaryCase::OutsideMeeting => {
                    let (r_split, r_dest, s1_code, s2_code) = self.split_exc.unwrap();
                    if u as u32 == self.mark_u {
                        ((r_dest + self.shift) as u32, s2_code)
                    } else {
                        let r = u - self.shift;
                        while r >= self.c_d[cur_d + 1] as usize {
                            cur_d += 1;
                        }
                        if r == r_split {
                            (self.mark_u, s1_code)
                        } else {
                            (
                                self.fl_d[r] + self.shift as u32,
                                self.d_to_fixture_code[cur_d].unwrap(),
                            )
                        }
                    }
                }
                PrimaryCase::OutsideDisjoint => {
                    let self_code = self.disjoint_exc.unwrap();
                    if u as u32 == self.mark_u {
                        (self.mark_u, self_code)
                    } else {
                        let r = u - self.shift;
                        while r >= self.c_d[cur_d + 1] as usize {
                            cur_d += 1;
                        }
                        (
                            self.fl_d[r] + self.shift as u32,
                            self.d_to_fixture_code[cur_d].unwrap(),
                        )
                    }
                }
            };
            assert_eq!(pred_next, fix_next, "successor mismatch at u={u}");
            assert_eq!(pred_code, fix_code, "word code mismatch at u={u}");
        }
    }

    /// Build forward PrimaryRule using `fixture.spans` (with trailing 32B pad spelling).
    fn forward_rule(&self, fixture: &FlatSpanMap) -> PrimaryRule {
        match self.pcase {
            PrimaryCase::Inside => PrimaryRule::Inside {
                mark_r: self.mark_u,
            },
            PrimaryCase::OutsideMeeting => {
                let (r_split, r_dest, s1_code, s2_code) = self.split_exc.unwrap();
                PrimaryRule::OutsideMeeting {
                    r_split: r_split as u32,
                    r_dest: r_dest as u32,
                    s1_span: fixture.spans[s1_code as usize],
                    s2_span: fixture.spans[s2_code as usize],
                }
            }
            PrimaryCase::OutsideDisjoint => {
                let self_code = self.disjoint_exc.unwrap();
                PrimaryRule::OutsideDisjoint {
                    self_span: fixture.spans[self_code as usize],
                }
            }
        }
    }
}
// ---------------------------------------------------------------------------
// Byte-accounting breakdown for coded arms
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct RoutingBreakdown {
    code_bytes: usize,
    support_bytes: usize,
    exception_meta_bytes: usize,
}

impl RoutingBreakdown {
    fn total(&self) -> usize {
        self.code_bytes + self.support_bytes + self.exception_meta_bytes
    }

    fn add(&mut self, other: RoutingBreakdown) {
        self.code_bytes += other.code_bytes;
        self.support_bytes += other.support_bytes;
        self.exception_meta_bytes += other.exception_meta_bytes;
    }
}

// ---------------------------------------------------------------------------
// Arm 2d: derived_select_rle_u8 (Byte-aligned rank_1 on F-band starts)
// ---------------------------------------------------------------------------

struct DerivedSelectRleU8 {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    /// `off_run[r]` = exact within-256-block `rank_1(B_f_run, r)` (`0..=255`).
    off_run: Vec<u8>,
    /// Unified table: `[0..nblocks]` holds `base_run256[blk] + nblocks`;
    /// `[nblocks..]` holds `(fixture_code << 16) | ((l_start - f_start) as u16)`.
    table: Vec<u32>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    breakdown: RoutingBreakdown,
}

impl DerivedSelectRleU8 {
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k <= u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let nblocks = dm.k.div_ceil(256).max(1);
        let mut base_run256 = vec![0u32; nblocks];
        let mut off_run = vec![0u8; dm.k];
        let mut f_runs = Vec::new();
        let mut cur_d = 0usize;
        let mut prev_d = usize::MAX;
        let mut prev_fl = usize::MAX;
        for (r, off_slot) in off_run.iter_mut().enumerate() {
            while r >= dm.c_d[cur_d + 1] as usize {
                cur_d += 1;
            }
            let fl = dm.fl_d[r] as usize;
            let same_band = cur_d == prev_d && fl == prev_fl + 1;
            if !same_band {
                let code = dm.d_to_fixture_code[cur_d].unwrap_or(0);
                let delta = (fl as u16).wrapping_sub(r as u16);
                f_runs.push((code << 16) | u32::from(delta));
            }
            let g = f_runs.len() - 1;
            let blk = r >> 8;
            if (r & 255) == 0 {
                base_run256[blk] = (g + nblocks) as u32;
            }
            *off_slot = (g + nblocks - base_run256[blk] as usize) as u8;
            prev_d = cur_d;
            prev_fl = fl;
        }
        assert_eq!(f_runs.len(), dm.runs_l_d);
        let mut table = Vec::with_capacity(nblocks + f_runs.len());
        table.extend_from_slice(&base_run256);
        table.extend_from_slice(&f_runs);
        let rule = dm.forward_rule(fixture);
        let breakdown = RoutingBreakdown {
            // Byte-aligned band rank column + 16-bit word code per band
            code_bytes: off_run.len() + f_runs.len() * 2,
            // u32 256-anchor block base + 16-bit band-head select checkpoint per band
            support_bytes: nblocks * 4 + f_runs.len() * 2,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 16,
        };
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            off_run,
            table,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
        }
    }
}

#[inline(never)]
fn consume_derived_select_rle_u8(rep: &DerivedSelectRleU8, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let off_run = &rep.off_run;
    let table = &rep.table;
    let spans = &rep.spans;
    let spelling = &rep.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..rep.k {
                if r == stop || at >= n {
                    break;
                }
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

fn bwt_forward_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn ebwt_multi_cycle(texts: &[&[u8]]) -> (Vec<u8>, Vec<usize>) {
    let mut rots: Vec<(usize, usize)> = Vec::new();
    for (ti, t) in texts.iter().enumerate() {
        for off in 0..t.len() {
            rots.push((ti, off));
        }
    }
    let max_cmp = texts.iter().map(|t| t.len()).max().unwrap_or(1) * 2 + 4;
    rots.sort_by(|&(ta, oa), &(tb, ob)| {
        let a = texts[ta];
        let b = texts[tb];
        for step in 0..max_cmp {
            let ca = a[(oa + step) % a.len()];
            let cb = b[(ob + step) % b.len()];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        (ta, oa).cmp(&(tb, ob))
    });
    let mut l = Vec::with_capacity(rots.len());
    let mut starts = vec![0usize; texts.len()];
    for (idx, &(ti, off)) in rots.iter().enumerate() {
        let t = texts[ti];
        if off == 0 {
            starts[ti] = idx;
        }
        l.push(t[(off + t.len() - 1) % t.len()]);
    }
    (l, starts)
}

// ---------------------------------------------------------------------------
// Corpus loading and timing helpers
// ---------------------------------------------------------------------------

struct BlockData {
    n: usize,
    orig_ptr: usize,
    geom: BlockGeom,
    expected: Vec<u8>,
}

fn load_wikidata_heldout(path: &str) -> Vec<BlockData> {
    let raw = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut all = Vec::new();
    let mut total_blocks = 0usize;

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
    {
        total_blocks += 1;
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = 0usize;
        if n > 0 {
            r = 1;
            for i in 1..n {
                if l_buf[i] != l_buf[i - 1] {
                    r += 1;
                }
            }
        }
        let open_admitted = r * 64 >= n && r * 100 < n * 21;
        if open_admitted {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            let geom = build_geom(&l_buf);
            all.push(BlockData {
                n,
                orig_ptr: blk.orig_ptr as usize,
                geom,
                expected,
            });
        }
        syms = blk.syms;
    }

    assert_eq!(total_blocks, 431, "expected 431 total wikidata blocks");
    assert_eq!(all.len(), 233, "expected 233 primary wikidata blocks");
    let heldout = all.split_off(TRAIN_SPLIT_BLOCKS);
    assert_eq!(heldout.len(), 116, "expected 116 held-out wikidata blocks");
    let total_bytes: usize = heldout.iter().map(|b| b.n).sum();
    assert_eq!(total_bytes, 104_398_845, "held-out byte count mismatch");
    heldout
}

fn read_loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string())
}

fn flush_caches(buf: &mut [u8]) {
    let mut sum = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        sum = sum.wrapping_add(u64::from(chunk[0]));
    }
    black_box(sum);
}

fn measure_warm_pass(arm: &ArmBundle, out: &mut Vec<u8>) -> f64 {
    let mut total_ns = 0u64;
    for i in 0..arm.len() {
        arm.consume_one(i, out);
        black_box(out.as_slice());
        let t0 = Instant::now();
        arm.consume_one(i, out);
        total_ns += t0.elapsed().as_nanos() as u64;
        black_box(out.as_slice());
    }
    total_ns as f64 / 1_000_000.0
}

fn measure_cold_pass(arm: &ArmBundle, out: &mut Vec<u8>, flush_buf: &mut [u8]) -> f64 {
    flush_caches(flush_buf);
    let t0 = Instant::now();
    for i in 0..arm.len() {
        arm.consume_one(i, out);
        black_box(out.as_slice());
    }
    t0.elapsed().as_nanos() as f64 / 1_000_000.0
}

fn median_min_max(samples: &[f64]) -> (f64, f64, f64) {
    let mut s = samples.to_vec();
    s.sort_by(f64::total_cmp);
    let med = if s.len() % 2 == 1 {
        s[s.len() / 2]
    } else {
        0.5 * (s[s.len() / 2 - 1] + s[s.len() / 2])
    };
    (med, s[0], *s.last().unwrap())
}

// ---------------------------------------------------------------------------
// Move-structure arms: 8-byte records `[end, delta, dst_band, code]` (u16 each)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Band {
    start: u32,
    width: u32,
    /// `FL_D(start) - start` (signed).
    delta: i32,
    code: u32,
}

/// Maximal `F`-bands of `FL_D` (constant `F_D` symbol, slope `+1`), in row order.
fn derived_bands(dm: &DerivedModel) -> Vec<Band> {
    let mut bands: Vec<Band> = Vec::new();
    let mut cur_d = 0usize;
    let mut prev_d = usize::MAX;
    let mut prev_fl = usize::MAX;
    for r in 0..dm.k {
        while r >= dm.c_d[cur_d + 1] as usize {
            cur_d += 1;
        }
        let fl = dm.fl_d[r] as usize;
        let same = cur_d == prev_d && fl == prev_fl.wrapping_add(1);
        if same {
            bands.last_mut().unwrap().width += 1;
        } else {
            bands.push(Band {
                start: r as u32,
                width: 1,
                delta: fl as i32 - r as i32,
                code: dm.d_to_fixture_code[cur_d].unwrap_or(0),
            });
        }
        prev_d = cur_d;
        prev_fl = fl;
    }
    assert_eq!(bands.len(), dm.runs_l_d);
    bands
}

/// Nishimoto–Tabei `d`-balancing to a fixpoint: split any band whose image contains
/// `>= 2d + 1` input-band starts strictly inside, at the `(d+1)`-th such start.
/// Returns `(bands sorted by start, splits, passes)`.
fn d_balance(k: usize, base: &[Band], d: usize) -> (Vec<Band>, usize, usize) {
    let thresh = 2 * d + 1;
    let mut is_start = vec![false; k + 1];
    for b in base {
        is_start[b.start as usize] = true;
    }
    let mut bands = base.to_vec();
    let mut splits = 0usize;
    let mut passes = 0usize;
    loop {
        passes += 1;
        let mut changed = false;
        let mut i = 0usize;
        while i < bands.len() {
            let b = bands[i];
            let lo = (b.start as i64 + b.delta as i64) as usize;
            let hi = lo + b.width as usize;
            let mut cnt = 0usize;
            let mut q_split = usize::MAX;
            for (x, &s) in is_start.iter().enumerate().take(hi).skip(lo + 1) {
                if s {
                    cnt += 1;
                    if cnt == d + 1 {
                        q_split = x;
                    }
                    if cnt >= thresh {
                        break;
                    }
                }
            }
            if cnt >= thresh {
                let left = (q_split - lo) as u32;
                let p = b.start + left;
                bands[i].width = left;
                bands.push(Band {
                    start: p,
                    width: b.width - left,
                    delta: b.delta,
                    code: b.code,
                });
                assert!(!is_start[p as usize]);
                is_start[p as usize] = true;
                splits += 1;
                changed = true;
                // Re-examine the shortened band (its image may still be heavy).
                continue;
            }
            i += 1;
        }
        if !changed {
            break;
        }
    }
    bands.sort_by_key(|b| b.start);
    (bands, splits, passes)
}

#[derive(Default, Clone, Copy)]
struct MoveStats {
    b0: usize,
    b_bal: usize,
    splits: usize,
    passes: usize,
    /// Maximum fast-forward over every row of the block (static).
    ff_max_static: usize,
}

struct MoveTable {
    n: usize,
    k: usize,
    rule: PrimaryRule,
    /// Start band of the walk (band containing the first row the walk visits).
    start_band: u32,
    /// `end | delta << 16 | dst_band << 32 | code << 48`, followed by sentinels.
    recs: Vec<u64>,
    spans: Vec<u64>,
    spelling: Vec<u8>,
    stats: MoveStats,
    breakdown: RoutingBreakdown,
}

#[inline(always)]
fn rec_end(e: u64) -> usize {
    (e & 0xFFFF) as usize
}

#[inline(always)]
fn rec_delta(e: u64) -> u16 {
    (e >> 16) as u16
}

#[inline(always)]
fn rec_dst(e: u64) -> usize {
    ((e >> 32) & 0xFFFF) as usize
}

#[inline(always)]
fn rec_code(e: u64) -> usize {
    (e >> 48) as usize
}

impl MoveTable {
    /// `d = None`: raw maximal bands. `pad`: sentinel records appended (`end = 0xFFFF`).
    fn build(dm: &DerivedModel, fixture: &FlatSpanMap, d: Option<usize>, pad: usize) -> Self {
        let k = dm.k;
        assert!(k < u16::MAX as usize, "k does not fit u16");
        let base = derived_bands(dm);
        let b0 = base.len();
        let (bands, splits, passes) = match d {
            None => (base, 0, 0),
            Some(d) => d_balance(k, &base, d),
        };
        assert!(
            bands.len() <= u16::MAX as usize,
            "band count does not fit u16"
        );
        assert!(fixture.spans.len() <= u16::MAX as usize + 1);
        let mut band_of_row = vec![0u16; k];
        for (bi, b) in bands.iter().enumerate() {
            for slot in &mut band_of_row[b.start as usize..(b.start + b.width) as usize] {
                *slot = bi as u16;
            }
        }
        let mut recs = Vec::with_capacity(bands.len() + pad);
        let mut ff_max_static = 0usize;
        for b in &bands {
            let dst_row = (b.start as i64 + b.delta as i64) as usize;
            let dst_band = band_of_row[dst_row] as usize;
            let last_band = band_of_row[dst_row + b.width as usize - 1] as usize;
            ff_max_static = ff_max_static.max(last_band - dst_band);
            let end = u64::from(b.start + b.width);
            let delta = u64::from((b.delta as i64).rem_euclid(1 << 16) as u16);
            recs.push(end | (delta << 16) | ((dst_band as u64) << 32) | (u64::from(b.code) << 48));
        }
        if let Some(d) = d {
            assert!(ff_max_static <= 2 * d, "ff_max {ff_max_static} > 2d");
        }
        recs.extend(std::iter::repeat_n(0xFFFFu64, pad));
        let rule = dm.forward_rule(fixture);
        let first_row = match rule {
            PrimaryRule::Inside { mark_r } => mark_r as usize,
            PrimaryRule::OutsideMeeting { r_dest, .. } => r_dest as usize,
            PrimaryRule::OutsideDisjoint { .. } => 0,
        };
        let start_band = if k == 0 { 0 } else { band_of_row[first_row] } as u32;
        let breakdown = RoutingBreakdown {
            code_bytes: 0,
            support_bytes: recs.len() * 8,
            exception_meta_bytes: std::mem::size_of::<PrimaryRule>() + 8,
        };
        Self {
            n: fixture.n,
            k,
            rule,
            start_band,
            recs,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            stats: MoveStats {
                b0,
                b_bal: bands.len(),
                splits,
                passes,
                ff_max_static,
            },
            breakdown,
        }
    }
}

/// Branchy step: one record load when no fast-forward; `while r >= end { b += 1 }`.
#[inline(always)]
fn step_branchy(recs: &[u64], e: u64, r: &mut usize) -> u64 {
    *r = (*r as u16).wrapping_add(rec_delta(e)) as usize;
    let mut b = rec_dst(e);
    let mut nx = recs[b];
    while *r >= rec_end(nx) {
        b += 1;
        nx = recs[b];
    }
    nx
}

/// Branchless step over a window of `W = 2d + 1` records starting at `dst_band`.
#[inline(always)]
fn step_window<const W: usize>(recs: &[u64], e: u64, r: &mut usize) -> u64 {
    *r = (*r as u16).wrapping_add(rec_delta(e)) as usize;
    let b = rec_dst(e);
    let w: &[u64; W] = recs[b..b + W].try_into().unwrap();
    let mut nx = w[0];
    for i in 1..W {
        let take = *r >= rec_end(w[i - 1]);
        nx = if take { w[i] } else { nx };
    }
    nx
}

macro_rules! define_move_consumer {
    ($name:ident, $step:expr) => {
        #[inline(never)]
        fn $name(rep: &MoveTable, out: &mut Vec<u8>) {
            let n = rep.n;
            out.resize(n + INLINE32, 0);
            let mut at = 0usize;
            let recs = &rep.recs;
            let spans = &rep.spans;
            let spelling = &rep.spelling;
            match rep.rule {
                PrimaryRule::Inside { mark_r } => {
                    let mut r = mark_r as usize;
                    let stop = r;
                    let mut e = recs[rep.start_band as usize];
                    for _ in 0..rep.k {
                        let sp = spans[rec_code(e)];
                        e = $step(recs, e, &mut r);
                        copy_chunks_32(
                            spelling,
                            sp as u32 as usize,
                            (sp >> 32) as usize,
                            out,
                            &mut at,
                        );
                        if r == stop || at >= n {
                            break;
                        }
                    }
                }
                PrimaryRule::OutsideMeeting {
                    r_split,
                    r_dest,
                    s1_span,
                    s2_span,
                } => {
                    copy_chunks_32(
                        spelling,
                        s2_span as u32 as usize,
                        (s2_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                    let mut r = r_dest as usize;
                    let stop = r_split as usize;
                    let mut e = recs[rep.start_band as usize];
                    for _ in 0..rep.k {
                        if r == stop || at >= n {
                            break;
                        }
                        let sp = spans[rec_code(e)];
                        e = $step(recs, e, &mut r);
                        copy_chunks_32(
                            spelling,
                            sp as u32 as usize,
                            (sp >> 32) as usize,
                            out,
                            &mut at,
                        );
                    }
                    if r == stop && at < n {
                        copy_chunks_32(
                            spelling,
                            s1_span as u32 as usize,
                            (s1_span >> 32) as usize,
                            out,
                            &mut at,
                        );
                    }
                }
                PrimaryRule::OutsideDisjoint { self_span } => {
                    copy_chunks_32(
                        spelling,
                        self_span as u32 as usize,
                        (self_span >> 32) as usize,
                        out,
                        &mut at,
                    );
                }
            }
            out.truncate(at.min(n));
            repeat(n, out);
        }
    };
}

define_move_consumer!(consume_move_br, step_branchy);
define_move_consumer!(consume_move_cmov3, step_window::<3>);
define_move_consumer!(consume_move_cmov5, step_window::<5>);

/// Untimed instrumented walk: `(visits, fast-forward steps, max ff in one visit)` over the
/// rows the decode actually visits, plus an invariant check that every record selected
/// contains the current row.
fn move_walk_counts(rep: &MoveTable) -> (u64, u64, usize) {
    let recs = &rep.recs;
    let (mut r, stop, check_first) = match rep.rule {
        PrimaryRule::Inside { mark_r } => (mark_r as usize, mark_r as usize, false),
        PrimaryRule::OutsideMeeting {
            r_split, r_dest, ..
        } => (r_dest as usize, r_split as usize, true),
        PrimaryRule::OutsideDisjoint { .. } => return (0, 0, 0),
    };
    let mut b = rep.start_band as usize;
    let (mut visits, mut ff_tot, mut ff_max) = (0u64, 0u64, 0usize);
    for i in 0..=rep.k {
        if (check_first || i > 0) && r == stop {
            break;
        }
        let e = recs[b];
        assert!(r < rec_end(e) && (b == 0 || r >= rec_end(recs[b - 1])));
        visits += 1;
        r = (r as u16).wrapping_add(rec_delta(e)) as usize;
        b = rec_dst(e);
        let mut ff = 0usize;
        while r >= rec_end(recs[b]) {
            b += 1;
            ff += 1;
        }
        ff_tot += ff as u64;
        ff_max = ff_max.max(ff);
    }
    (visits, ff_tot, ff_max)
}

// ---------------------------------------------------------------------------
// Unified ArmBundle for interleaved same-run timing
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum MoveKind {
    Branchy,
    Cmov3,
    Cmov5,
}

enum ArmData {
    PackedEdges(Vec<FlatSpanMap>),
    DerivedSelectRleU8(Vec<DerivedSelectRleU8>),
    Move(MoveKind, Vec<MoveTable>),
}

struct ArmBundle {
    name: &'static str,
    data: ArmData,
    routing_bytes: usize,
    dict_bytes: usize,
    visits: u64,
    ff_steps: u64,
    ff_max_visit: usize,
    b_bal: usize,
    splits: usize,
    build_ms: f64,
}

impl ArmBundle {
    fn len(&self) -> usize {
        match &self.data {
            ArmData::PackedEdges(v) => v.len(),
            ArmData::DerivedSelectRleU8(v) => v.len(),
            ArmData::Move(_, v) => v.len(),
        }
    }

    fn consume_one(&self, idx: usize, out: &mut Vec<u8>) {
        match &self.data {
            ArmData::PackedEdges(v) => consume_flat_c32_1lane(&v[idx], out),
            ArmData::DerivedSelectRleU8(v) => consume_derived_select_rle_u8(&v[idx], out),
            ArmData::Move(MoveKind::Branchy, v) => consume_move_br(&v[idx], out),
            ArmData::Move(MoveKind::Cmov3, v) => consume_move_cmov3(&v[idx], out),
            ArmData::Move(MoveKind::Cmov5, v) => consume_move_cmov5(&v[idx], out),
        }
    }
}

/// `(name, kind, d, pad)` for the four frozen move arms.
const MOVE_ARMS: [(&str, MoveKind, Option<usize>, usize); 4] = [
    ("move_br_raw", MoveKind::Branchy, None, 1),
    ("move_br_d2", MoveKind::Branchy, Some(2), 1),
    ("move_cmov_d1", MoveKind::Cmov3, Some(1), 3),
    ("move_cmov_d2", MoveKind::Cmov5, Some(2), 5),
];

fn consume_move(kind: MoveKind, t: &MoveTable, out: &mut Vec<u8>) {
    match kind {
        MoveKind::Branchy => consume_move_br(t, out),
        MoveKind::Cmov3 => consume_move_cmov3(t, out),
        MoveKind::Cmov5 => consume_move_cmov5(t, out),
    }
}

// ---------------------------------------------------------------------------
// Synthetic exactness suite (fixtures copied from the routing harness)
// ---------------------------------------------------------------------------

fn run_synthetic_exactness() {
    let mut fixtures: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let base_texts: Vec<(&str, Vec<u8>)> = vec![
        ("n1", b"a".to_vec()),
        ("n2", b"ab".to_vec()),
        ("periodic_16", b"abacabacabacabac".to_vec()),
        ("periodic_256", b"abac".repeat(64)),
        (
            "run_heavy",
            [
                vec![b'a'; 128],
                vec![b'b'; 96],
                vec![b'c'; 64],
                b"xyz".to_vec(),
            ]
            .concat(),
        ),
        (
            "json_rep",
            br#"{"id":"Q42","claims":{"P31":"Q5","P106":"Q36180"}}"#.repeat(16),
        ),
        {
            let mut dense = Vec::with_capacity(2048);
            let mut st = 0x1234_5678u32;
            for _ in 0..2048 {
                st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                dense.push((st >> 24) as u8);
            }
            ("dense_lcg", dense)
        },
        {
            let mut lb = Vec::new();
            for len in 1..=96usize {
                lb.extend_from_slice(b"###");
                for k in 0..len {
                    lb.push(b'a' + ((len + k) % 26) as u8);
                }
            }
            ("long_boundary", lb)
        },
    ];
    for (name, text) in base_texts {
        let (l, orig_ptr) = bwt_forward_text(&text);
        fixtures.push((name.to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"abc1abc2abc3abc4abc5abc6abc7abc8abc9");
        fixtures.push(("case1_inside".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"!zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_before".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"~zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_after".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"xyzabc");
        fixtures.push(("case2_single_hit".to_string(), l, orig_ptr));
    }
    {
        let (l, starts) =
            ebwt_multi_cycle(&[b"abc1abc2abc3abc4abc5abc6abc7abc8", b"defghijklmnop"]);
        fixtures.push((
            "case3_multicycle_disjoint".to_string(),
            l.clone(),
            starts[1],
        ));
        fixtures.push(("multicycle_meeting".to_string(), l, starts[0]));
    }
    {
        let (l, starts) = ebwt_multi_cycle(&[b"abc1abc2abc3abc4", b"abc5abc6abc7xyz"]);
        fixtures.push(("multicycle_both_hit".to_string(), l, starts[1]));
    }

    let mut case_counts = [0usize; 3];
    let mut checks = 0usize;
    let mut out = Vec::new();
    for (name, l, orig_ptr) in &fixtures {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(l, &counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, *orig_ptr as u32, &mut expected);

        let geom = build_geom(l);
        let mask = build_interval_mask(geom.top1_3gram, n, *orig_ptr);
        let fixture = FlatSpanMap::from_mask(&geom, n, *orig_ptr, &mask, INLINE32);
        let dm = DerivedModel::build(&geom, n, *orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);
        let sel_rle_u8 = DerivedSelectRleU8::build(&dm, &fixture);

        let mut check = |arm: &str, got: &[u8]| {
            assert_eq!(
                got,
                expected.as_slice(),
                "synthetic mismatch on {name}/{arm}"
            );
            checks += 1;
        };
        out.clear();
        out.resize(n + INLINE32, 0xA5);
        consume_flat_c32_1lane(&fixture, &mut out);
        check("packed_edges", &out);
        out.clear();
        out.resize(n + INLINE32, 0xA5);
        consume_derived_select_rle_u8(&sel_rle_u8, &mut out);
        check("derived_select_rle_u8", &out);
        for (arm, kind, d, pad) in MOVE_ARMS {
            let t = MoveTable::build(&dm, &fixture, d, pad);
            move_walk_counts(&t);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_move(kind, &t, &mut out);
            check(arm, &out);
        }
        // Extra balancing stress: d = 1 with the branchy step must also be exact.
        let t = MoveTable::build(&dm, &fixture, Some(1), 3);
        out.clear();
        out.resize(n + INLINE32, 0xA5);
        consume_move_br(&t, &mut out);
        check("move_br_d1_stress", &out);

        match dm.pcase {
            PrimaryCase::Inside => case_counts[0] += 1,
            PrimaryCase::OutsideMeeting => case_counts[1] += 1,
            PrimaryCase::OutsideDisjoint => case_counts[2] += 1,
        }
    }
    assert!(case_counts[0] >= 1 && case_counts[1] >= 1 && case_counts[2] >= 1);
    eprintln!(
        "synthetic exactness: {checks}/{checks} PASS ({} fixtures x 7 checks; Inside={}, OutsideMeeting={}, OutsideDisjoint={})",
        fixtures.len(),
        case_counts[0],
        case_counts[1],
        case_counts[2]
    );
}

/// Seeded random balancing stress (general bands are not needed: real derived columns of
/// random primitive texts). Every `d` in {1, 2, 4} must satisfy `ff_max <= 2d` and decode
/// exactly.
fn run_random_balancing_stress() {
    let mut st = 0x2026_1206u32;
    let mut checks = 0usize;
    let mut out = Vec::new();
    for t in 0..300usize {
        let len = 64 + (t * 37) % 1500;
        let alpha = 2 + (t % 5) as u32;
        let mut text = Vec::with_capacity(len);
        for _ in 0..len {
            st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            text.push(b'a' + ((st >> 24) % alpha) as u8);
        }
        let (l, orig_ptr) = bwt_forward_text(&text);
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut tv = TVector::default();
        build(&l, &counts, &mut tv);
        let mut expected = Vec::new();
        walk(&tv, orig_ptr as u32, &mut expected);
        let geom = build_geom(&l);
        let mask = build_interval_mask(geom.top1_3gram, n, orig_ptr);
        let fixture = FlatSpanMap::from_mask(&geom, n, orig_ptr, &mask, INLINE32);
        let dm = DerivedModel::build(&geom, n, orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);
        for d in [1usize, 2, 4] {
            let tb = MoveTable::build(&dm, &fixture, Some(d), 2 * d + 1);
            assert!(tb.stats.ff_max_static <= 2 * d);
            move_walk_counts(&tb);
            out.clear();
            out.resize(n + INLINE32, 0xA5);
            consume_move_br(&tb, &mut out);
            assert_eq!(out, expected, "random stress mismatch t={t} d={d}");
            checks += 1;
        }
    }
    eprintln!("random balancing stress: {checks}/{checks} PASS (300 texts x d in {{1,2,4}})");
}

/// Addendum A: image-aligned refinement (`d = 0` limit; zero fast-forward), census only.
fn run_align_census(blocks: &[BlockData], census_out_path: &str) {
    let mut lines = vec!["block\tk\tB0\tB_align\tsplits\tpasses\trouting_B\tpacked_B".to_string()];
    let (mut tb0, mut tba, mut trb, mut tpk) = (0usize, 0usize, 0usize, 0usize);
    let mut out = Vec::new();
    let t0 = Instant::now();
    for (bi, b) in blocks.iter().enumerate() {
        let mask = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
        let fixture = FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask, INLINE32);
        let dm = DerivedModel::build(&b.geom, b.n, b.orig_ptr, &fixture);
        let t = MoveTable::build(&dm, &fixture, Some(0), 1);
        assert_eq!(t.stats.ff_max_static, 0);
        let (_, ff, _) = move_walk_counts(&t);
        assert_eq!(ff, 0);
        out.clear();
        out.resize(b.n + INLINE32, 0xA5);
        consume_move_br(&t, &mut out);
        assert_eq!(out, b.expected, "align decode mismatch block={bi}");
        let rb = t.breakdown.total();
        lines.push(format!(
            "{bi}\t{}\t{}\t{}\t{}\t{}\t{rb}\t{}",
            dm.k,
            t.stats.b0,
            t.stats.b_bal,
            t.stats.splits,
            t.stats.passes,
            fixture.struct_bytes()
        ));
        tb0 += t.stats.b0;
        tba += t.stats.b_bal;
        trb += rb;
        tpk += fixture.struct_bytes();
    }
    if !census_out_path.is_empty() {
        std::fs::write(census_out_path, lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {census_out_path}: {e}"));
    }
    eprintln!(
        "[align] 116/116 decode-exact, ff = 0; B0={tb0}, B_align={tba} ({:.3}x B0), routing_B={trb} ({:.4}x packed {tpk}), gate {} (cap B_align <= 1,061,284); {:.1} s",
        tba as f64 / tb0 as f64,
        trb as f64 / tpk as f64,
        if trb * 4 <= tpk * 3 { "FITS" } else { "EXCEEDS" },
        t0.elapsed().as_secs_f64()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut wikidata_path = String::new();
    let mut repeats = 9usize;
    let mut build_tag = "baseline".to_string();
    let mut raw_out_path = String::new();
    let mut census_out_path = String::new();
    let mut exactness_only = false;
    let mut align_census = false;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--wikidata" => {
                i += 1;
                wikidata_path = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            "--build-tag" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--raw-out" => {
                i += 1;
                raw_out_path = args[i].clone();
            }
            "--census-out" => {
                i += 1;
                census_out_path = args[i].clone();
            }
            "--exactness-only" => exactness_only = true,
            "--align-census" => align_census = true,
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    run_synthetic_exactness();
    run_random_balancing_stress();

    if wikidata_path.is_empty() {
        return;
    }

    let blocks = load_wikidata_heldout(&wikidata_path);
    if align_census {
        run_align_census(&blocks, &census_out_path);
        return;
    }
    let n_tot: usize = blocks.iter().map(|b| b.n).sum();

    let mut packed_items = Vec::with_capacity(blocks.len());
    let mut u8_items = Vec::with_capacity(blocks.len());
    let mut move_items: Vec<Vec<MoveTable>> = (0..MOVE_ARMS.len()).map(|_| Vec::new()).collect();
    let mut u8_build_ns = 0u128;
    let mut move_build_ns = [0u128; 4];
    let mut tot_k = 0u64;
    let mut case_counts = [0usize; 3];

    let mut census = vec![
        "block\tn\tpcase\tk\truns_L_D\tpacked_B\tu8_B\tbr_raw_B\tbr_d2_B\tcmov_d1_B\tcmov_d2_B\tB0\tB_d1\tB_d2\tsplits_d1\tsplits_d2\tpasses_d1\tpasses_d2\tffmax_raw\tffmax_d1\tffmax_d2\tvisits\tff_raw\tff_d1\tff_d2\tdict_B".to_string(),
    ];

    for (bi, b) in blocks.iter().enumerate() {
        let mask_top3 = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
        let fixture = FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask_top3, INLINE32);
        let dm = DerivedModel::build(&b.geom, b.n, b.orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);
        match dm.pcase {
            PrimaryCase::Inside => case_counts[0] += 1,
            PrimaryCase::OutsideMeeting => case_counts[1] += 1,
            PrimaryCase::OutsideDisjoint => case_counts[2] += 1,
        }
        tot_k += dm.k as u64;

        let t0 = Instant::now();
        let u8a = black_box(DerivedSelectRleU8::build(&dm, &fixture));
        u8_build_ns += t0.elapsed().as_nanos();

        let mut tables = Vec::with_capacity(4);
        for (ai, (_, _, d, pad)) in MOVE_ARMS.iter().enumerate() {
            let t0 = Instant::now();
            let t = black_box(MoveTable::build(&dm, &fixture, *d, *pad));
            move_build_ns[ai] += t0.elapsed().as_nanos();
            tables.push(t);
        }
        let counts: Vec<(u64, u64, usize)> = tables.iter().map(move_walk_counts).collect();
        for c in &counts {
            assert_eq!(c.0, counts[0].0, "visit count differs between move arms");
        }
        census.push(format!(
            "{bi}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.n,
            dm.pcase,
            dm.k,
            dm.runs_l_d,
            fixture.struct_bytes(),
            u8a.breakdown.total(),
            tables[0].breakdown.total(),
            tables[1].breakdown.total(),
            tables[2].breakdown.total(),
            tables[3].breakdown.total(),
            tables[0].stats.b0,
            tables[2].stats.b_bal,
            tables[1].stats.b_bal,
            tables[2].stats.splits,
            tables[1].stats.splits,
            tables[2].stats.passes,
            tables[1].stats.passes,
            tables[0].stats.ff_max_static,
            tables[2].stats.ff_max_static,
            tables[1].stats.ff_max_static,
            counts[0].0,
            counts[0].1,
            counts[2].1,
            counts[1].1,
            fixture.dict_bytes(),
        ));
        packed_items.push(fixture);
        u8_items.push(u8a);
        for (ai, t) in tables.into_iter().enumerate() {
            move_items[ai].push(t);
        }
    }

    if !census_out_path.is_empty() {
        std::fs::write(&census_out_path, census.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {census_out_path}: {e}"));
    }
    eprintln!(
        "[wikidata] derived model exact vs fixture on 116/116 (Inside={}, OutsideMeeting={}, OutsideDisjoint={}; tot_k={tot_k})",
        case_counts[0], case_counts[1], case_counts[2]
    );

    let packed_struct: usize = packed_items.iter().map(FlatSpanMap::struct_bytes).sum();
    let packed_dict: usize = packed_items.iter().map(FlatSpanMap::dict_bytes).sum();
    let packed_visits: u64 = packed_items.iter().map(|x| x.visits).sum();
    let mut u8_bd = RoutingBreakdown::default();
    for x in &u8_items {
        u8_bd.add(x.breakdown);
    }

    let mut arms = vec![
        ArmBundle {
            name: "packed_edges",
            routing_bytes: packed_struct,
            dict_bytes: packed_dict,
            visits: packed_visits,
            ff_steps: 0,
            ff_max_visit: 0,
            b_bal: 0,
            splits: 0,
            build_ms: 0.0,
            data: ArmData::PackedEdges(packed_items),
        },
        ArmBundle {
            name: "derived_select_rle_u8",
            routing_bytes: u8_bd.total(),
            dict_bytes: packed_dict,
            visits: packed_visits,
            ff_steps: 0,
            ff_max_visit: 0,
            b_bal: 0,
            splits: 0,
            build_ms: u8_build_ns as f64 / 1e6,
            data: ArmData::DerivedSelectRleU8(u8_items),
        },
    ];
    for (ai, items) in move_items.into_iter().enumerate() {
        let (name, kind, _, _) = MOVE_ARMS[ai];
        let mut bd = RoutingBreakdown::default();
        let (mut visits, mut ff, mut ffm, mut bb, mut sp) = (0u64, 0u64, 0usize, 0usize, 0usize);
        for t in &items {
            bd.add(t.breakdown);
            let c = move_walk_counts(t);
            visits += c.0;
            ff += c.1;
            ffm = ffm.max(c.2);
            bb += t.stats.b_bal;
            sp += t.stats.splits;
        }
        arms.push(ArmBundle {
            name,
            routing_bytes: bd.total(),
            dict_bytes: packed_dict,
            visits,
            ff_steps: ff,
            ff_max_visit: ffm,
            b_bal: bb,
            splits: sp,
            build_ms: move_build_ns[ai] as f64 / 1e6,
            data: ArmData::Move(kind, items),
        });
    }

    // Full byte-exact decode verification for every arm on all 116 blocks BEFORE timing.
    let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
    let mut out = Vec::with_capacity(max_n + INLINE32);
    let mut checked = 0usize;
    for arm in &arms {
        for (bi, b) in blocks.iter().enumerate() {
            out.clear();
            out.resize(b.n + INLINE32, 0xA5);
            arm.consume_one(bi, &mut out);
            assert_eq!(
                out, b.expected,
                "wikidata decode mismatch arm={} block={bi}",
                arm.name
            );
            checked += 1;
        }
    }
    eprintln!(
        "[wikidata] full decode exactness: {checked}/{checked} PASS (116 blocks x {} arms)",
        arms.len()
    );
    for arm in &arms {
        eprintln!(
            "[census] {}: routing_B={} ({:.4}x packed), B_bal={}, splits={}, visits={}, ff/visit={:.4}, ff_max_visit={}, build_ms={:.1}",
            arm.name,
            arm.routing_bytes,
            arm.routing_bytes as f64 / packed_struct as f64,
            arm.b_bal,
            arm.splits,
            arm.visits,
            if arm.visits == 0 { 0.0 } else { arm.ff_steps as f64 / arm.visits as f64 },
            arm.ff_max_visit,
            arm.build_ms
        );
    }
    if exactness_only {
        return;
    }
    // Free the reference decodes before timing (keeps memory comparable across arms).
    drop(blocks);
    arms.shrink_to_fit();

    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    let mut warm_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut cold_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut raw_lines = vec!["build\tmode\trepeat\tarm\tms".to_string()];
    eprintln!(
        "[wikidata] start timing (build={build_tag}, {} arms, 116 blocks, {n_tot} B, {repeats} repeats), loadavg: {}",
        arms.len(),
        read_loadavg()
    );
    for r in 0..repeats {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for &idx in &order {
            let w = measure_warm_pass(&arms[idx], &mut out);
            warm_samples[idx][r] = w;
            raw_lines.push(format!(
                "{build_tag}\twarm\t{}\t{}\t{w:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        for &idx in &order {
            let c = measure_cold_pass(&arms[idx], &mut out, &mut flush_buf);
            cold_samples[idx][r] = c;
            raw_lines.push(format!(
                "{build_tag}\tcold\t{}\t{}\t{c:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        eprintln!(
            "[wikidata] repeat {}/{repeats} done, loadavg: {}",
            r + 1,
            read_loadavg()
        );
    }
    if !raw_out_path.is_empty() {
        std::fs::write(&raw_out_path, raw_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {raw_out_path}: {e}"));
    }

    let (pw_med, pw_min, pw_max) = median_min_max(&warm_samples[0]);
    let (pc_med, pc_min, pc_max) = median_min_max(&cold_samples[0]);
    let warm_valid = pw_max / pw_min <= 1.25;
    let cold_valid = pc_max / pc_min <= 1.25;
    eprintln!(
        "[wikidata] validity (packed_edges): warm_spread={:.4} ({pw_min:.3}..{pw_max:.3}, valid={warm_valid}), cold_spread={:.4} ({pc_min:.3}..{pc_max:.3}, valid={cold_valid})",
        pw_max / pw_min,
        pc_max / pc_min
    );
    println!(
        "build\tarm\tvisits\trouting_B\trouting_ratio\tdict_B\tfull_B\tB_bal\tsplits\tff_steps\tff_per_visit\tff_max_visit\tbuild_ms\twarm_med_ms\twarm_min_ms\twarm_max_ms\twarm_ratio\twarm_valid\tcold_med_ms\tcold_min_ms\tcold_max_ms\tcold_ratio\tcold_valid"
    );
    for (idx, arm) in arms.iter().enumerate() {
        let (wm, wmin, wmax) = median_min_max(&warm_samples[idx]);
        let (cm, cmin, cmax) = median_min_max(&cold_samples[idx]);
        println!(
            "{build_tag}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{:.2}\t{wm:.3}\t{wmin:.3}\t{wmax:.3}\t{:.4}\t{}\t{cm:.3}\t{cmin:.3}\t{cmax:.3}\t{:.4}\t{}",
            arm.name,
            arm.visits,
            arm.routing_bytes,
            arm.routing_bytes as f64 / packed_struct as f64,
            arm.dict_bytes,
            arm.routing_bytes + arm.dict_bytes,
            arm.b_bal,
            arm.splits,
            arm.ff_steps,
            if arm.visits == 0 { 0.0 } else { arm.ff_steps as f64 / arm.visits as f64 },
            arm.ff_max_visit,
            arm.build_ms,
            wm / pw_med,
            if warm_valid { "VALID" } else { "VOID" },
            cm / pc_med,
            if cold_valid { "VALID" } else { "VOID" },
        );
    }
}
