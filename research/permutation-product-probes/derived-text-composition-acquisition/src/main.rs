//! Acquisition by composition along the context tree (derived-BWT campaign lead 4).
//!
//! Usage:
//!   derived-text-composition-acquisition run WIKIDATA.bz2 OUT.tsv [--limit N] [--threads T]
//!
//! For each held-out Open-admitted block and each target context `u_d` (`d` in 3, 4, 6, 8),
//! price band elimination of the derived column `I(u_d)` directly from `L` and through chains
//! of prefix sections, with word-labelled, raw or routing-only merging between levels. Pure
//! operation counts with row-for-row exactness checks (destination and emitted-word hash).
//! Band-elimination code is the depth-one-routing-acquisition probe's, with a word label added.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const EXPECTED_HELDOUT_BLOCKS: usize = 116;
const DEPTHS: [usize; 4] = [3, 4, 6, 8];

// ---------------------------------------------------------------------------------------------
// Word labels: polynomial hash over GF(2^61 - 1), a monoid under concatenation.

const P61: u64 = (1u64 << 61) - 1;
const BASE: u64 = 0x1f3a_5b7c_9d2e_4f61 % P61;

#[inline]
fn mulmod(a: u64, b: u64) -> u64 {
    let x = (a as u128) * (b as u128);
    let lo = (x as u64) & P61;
    let hi = (x >> 61) as u64;
    let s = lo + hi;
    if s >= P61 {
        s - P61
    } else {
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Lab {
    h: u64,
    pw: u64,
    len: u32,
}

impl Lab {
    const EMPTY: Lab = Lab {
        h: 0,
        pw: 1,
        len: 0,
    };
    fn byte(b: u8) -> Lab {
        Lab {
            h: u64::from(b) + 1,
            pw: BASE,
            len: 1,
        }
    }
    /// The word `self` followed by the word `o`.
    #[inline]
    fn then(self, o: Lab) -> Lab {
        let h = mulmod(self.h, o.pw) + o.h;
        Lab {
            h: if h >= P61 { h - P61 } else { h },
            pw: mulmod(self.pw, o.pw),
            len: self.len + o.len,
        }
    }
    fn pow(self, mut q: u32) -> Lab {
        let mut acc = Lab::EMPTY;
        let mut b = self;
        while q > 0 {
            if q & 1 == 1 {
                acc = acc.then(b);
            }
            b = b.then(b);
            q >>= 1;
        }
        acc
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Band {
    src_lo: u32,
    src_hi: u32,
    dst_lo: u32,
    lab: Lab,
}

impl Band {
    #[inline]
    fn len(self) -> u32 {
        self.src_hi - self.src_lo
    }
    #[inline]
    fn dst_hi(self) -> u32 {
        self.dst_lo + (self.src_hi - self.src_lo)
    }
}

// ---------------------------------------------------------------------------------------------
// Corpus admission (verbatim from depth-one-routing-acquisition).

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

// ---------------------------------------------------------------------------------------------
// Merging between levels.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Policy {
    Raw,
    Word,
    Route,
}

fn merge(bands: &[Band], policy: Policy) -> Vec<Band> {
    if policy == Policy::Raw {
        return bands.to_vec();
    }
    let mut out: Vec<Band> = Vec::with_capacity(bands.len());
    for &b in bands {
        if let Some(last) = out.last_mut() {
            if last.src_hi == b.src_lo
                && last.dst_hi() == b.dst_lo
                && (policy == Policy::Route || last.lab == b.lab)
            {
                last.src_hi = b.src_hi;
                continue;
            }
        }
        out.push(b);
    }
    out
}

/// Re-index bands lying in `[lo, hi)` to local coordinates `0..hi-lo`, sorted by source.
fn compact(bands: &[Band], lo: u32) -> Vec<Band> {
    let mut out: Vec<Band> = bands
        .iter()
        .map(|b| Band {
            src_lo: b.src_lo - lo,
            src_hi: b.src_hi - lo,
            dst_lo: b.dst_lo - lo,
            lab: b.lab,
        })
        .collect();
    out.sort_unstable_by_key(|b| b.src_lo);
    out
}

// ---------------------------------------------------------------------------------------------
// Band elimination (depth-one-routing-acquisition's frozen model, labels added).

fn split_at_target_src(bands: &[Band], t_lo: u32, t_hi: u32) -> (Vec<Band>, Vec<Band>) {
    let mut in_t = Vec::new();
    let mut out_t = Vec::new();
    for &b in bands {
        let mut cur = b.src_lo;
        while cur < b.src_hi {
            let (inside, seg_hi) = if cur < t_lo {
                (false, b.src_hi.min(t_lo))
            } else if cur < t_hi {
                (true, b.src_hi.min(t_hi))
            } else {
                (false, b.src_hi)
            };
            let piece = Band {
                src_lo: cur,
                src_hi: seg_hi,
                dst_lo: b.dst_lo + (cur - b.src_lo),
                lab: b.lab,
            };
            if inside {
                in_t.push(piece);
            } else {
                out_t.push(piece);
            }
            cur = seg_hi;
        }
    }
    (in_t, out_t)
}

/// `E_hop`. Returns `(settled bands, hops)`.
fn eliminate_hop(bands: &[Band], t_lo: u32, t_hi: u32) -> (Vec<Band>, u64) {
    let total_rows = bands.last().map_or(0, |b| b.src_hi) as usize;
    const SHIFT: usize = 5;
    let n_buckets = (total_rows >> SHIFT) + 2;
    let mut bucket = vec![0u32; n_buckets];
    {
        let mut bi = 0usize;
        for b_idx in 0..n_buckets {
            let row = (b_idx << SHIFT) as u32;
            while bi + 1 < bands.len() && bands[bi].src_hi <= row {
                bi += 1;
            }
            bucket[b_idx] = bi as u32;
        }
    }
    let mut stack: Vec<Band> = Vec::with_capacity(bands.len() / 4 + 64);
    let mut bi = bucket[(t_lo as usize) >> SHIFT] as usize;
    while bi < bands.len() && bands[bi].src_hi <= t_lo {
        bi += 1;
    }
    while bi < bands.len() && bands[bi].src_lo < t_hi {
        let b = bands[bi];
        let lo = b.src_lo.max(t_lo);
        let hi = b.src_hi.min(t_hi);
        stack.push(Band {
            src_lo: lo,
            src_hi: hi,
            dst_lo: b.dst_lo + (lo - b.src_lo),
            lab: b.lab,
        });
        bi += 1;
    }
    let mut settled = Vec::with_capacity(stack.len() * 2);
    let mut hops = 0u64;
    while let Some(piece) = stack.pop() {
        let mut d_cur = piece.dst_lo;
        let d_end = piece.dst_hi();
        let advance = |d_cur: &mut u32, seg_end: u32, stack: &mut Vec<Band>, hops: &mut u64| {
            let mut idx = bucket[(*d_cur as usize) >> SHIFT] as usize;
            while bands[idx].src_hi <= *d_cur {
                idx += 1;
            }
            while *d_cur < seg_end {
                let b = bands[idx];
                let step_hi = seg_end.min(b.src_hi);
                let seg_len = step_hi - *d_cur;
                let off = *d_cur - piece.dst_lo;
                stack.push(Band {
                    src_lo: piece.src_lo + off,
                    src_hi: piece.src_lo + off + seg_len,
                    dst_lo: b.dst_lo + (*d_cur - b.src_lo),
                    lab: piece.lab.then(b.lab),
                });
                *hops += 1;
                *d_cur = step_hi;
                idx += 1;
            }
        };
        if d_cur < t_lo {
            let seg_end = d_end.min(t_lo);
            advance(&mut d_cur, seg_end, &mut stack, &mut hops);
        }
        if d_cur < d_end && d_cur < t_hi {
            let seg_hi = d_end.min(t_hi);
            let off = d_cur - piece.dst_lo;
            settled.push(Band {
                src_lo: piece.src_lo + off,
                src_hi: piece.src_lo + off + (seg_hi - d_cur),
                dst_lo: d_cur,
                lab: piece.lab,
            });
            d_cur = seg_hi;
        }
        if d_cur < d_end {
            advance(&mut d_cur, d_end, &mut stack, &mut hops);
        }
    }
    settled.sort_unstable_by_key(|b| b.src_lo);
    (settled, hops)
}

/// Resolve a self-overlapping non-target band into 0..=2 Entry -> Exit pieces; a piece that
/// traverses `x` `q` times emits `x.lab^q`.
fn contract_self_loop(x: Band) -> ([Band; 2], usize) {
    let dummy = Band {
        src_lo: 0,
        src_hi: 0,
        dst_lo: 0,
        lab: Lab::EMPTY,
    };
    let len = x.len();
    if x.dst_lo == x.src_lo {
        return ([dummy, dummy], 0);
    }
    if x.dst_hi() <= x.src_lo || x.dst_lo >= x.src_hi {
        return ([x, dummy], 1);
    }
    let mk = |src_lo: u32, src_hi: u32, dst_lo: u32, q: u32| Band {
        src_lo,
        src_hi,
        dst_lo,
        lab: x.lab.pow(q),
    };
    if x.dst_lo > x.src_lo {
        let d = x.dst_lo - x.src_lo;
        let (fl, rem) = (len / d, len % d);
        if rem == 0 {
            ([mk(x.src_lo, x.src_lo + d, x.src_hi, fl), dummy], 1)
        } else {
            (
                [
                    mk(x.src_lo, x.src_lo + rem, x.src_hi + (d - rem), fl + 1),
                    mk(x.src_lo + rem, x.src_lo + d, x.src_hi, fl),
                ],
                2,
            )
        }
    } else {
        let d = x.src_lo - x.dst_lo;
        let (fl, rem) = (len / d, len % d);
        if rem == 0 {
            ([mk(x.src_hi - d, x.src_hi, x.src_lo - d, fl), dummy], 1)
        } else {
            (
                [
                    mk(x.src_hi - d, x.src_hi - rem, x.src_lo - d + rem, fl),
                    mk(x.src_hi - rem, x.src_hi, x.src_lo - d, fl + 1),
                ],
                2,
            )
        }
    }
}

/// `E_sub`. Returns `(surviving target bands, substitution steps, eliminated bands)`.
fn eliminate_sub(bands: &[Band], t_lo: u32, t_hi: u32) -> (Vec<Band>, u64, u64) {
    let (in_t, out_t) = split_at_target_src(bands, t_lo, t_hi);
    let mut by_src: BTreeMap<u32, Band> = BTreeMap::new();
    let mut by_dst: BTreeMap<u32, Band> = BTreeMap::new();
    for &b in in_t.iter().chain(out_t.iter()) {
        by_src.insert(b.src_lo, b);
        by_dst.insert(b.dst_lo, b);
    }
    let mut elim_cursor = 0u32;
    let mut steps = 0u64;
    let mut elims = 0u64;
    let mut incoming: Vec<Band> = Vec::new();
    loop {
        if elim_cursor >= t_lo && elim_cursor < t_hi {
            elim_cursor = t_hi;
            continue;
        }
        let (k, x) = match by_src.range(elim_cursor..).next() {
            Some((&k, &b)) => (k, b),
            None => break,
        };
        if k >= t_lo && k < t_hi {
            elim_cursor = t_hi;
            continue;
        }
        by_src.remove(&x.src_lo);
        by_dst.remove(&x.dst_lo);
        elim_cursor = x.src_hi;
        elims += 1;
        let (pieces, n_pieces) = contract_self_loop(x);
        for p in pieces.iter().take(n_pieces) {
            let p = *p;
            let (p_lo, p_hi) = (p.src_lo, p.src_hi);
            incoming.clear();
            if let Some((_, &prev_b)) = by_dst.range(..p_lo).next_back() {
                if prev_b.dst_hi() > p_lo {
                    incoming.push(prev_b);
                }
            }
            for (_, &b) in by_dst.range(p_lo..p_hi) {
                incoming.push(b);
            }
            for &b in &incoming {
                by_src.remove(&b.src_lo);
                by_dst.remove(&b.dst_lo);
                let ov_lo = b.dst_lo.max(p_lo);
                let ov_hi = b.dst_hi().min(p_hi);
                if b.dst_lo < ov_lo {
                    let lb = Band {
                        src_lo: b.src_lo,
                        src_hi: b.src_lo + (ov_lo - b.dst_lo),
                        dst_lo: b.dst_lo,
                        lab: b.lab,
                    };
                    by_src.insert(lb.src_lo, lb);
                    by_dst.insert(lb.dst_lo, lb);
                }
                let mid_off = ov_lo - b.dst_lo;
                let mb = Band {
                    src_lo: b.src_lo + mid_off,
                    src_hi: b.src_lo + mid_off + (ov_hi - ov_lo),
                    dst_lo: p.dst_lo + (ov_lo - p_lo),
                    lab: b.lab.then(p.lab),
                };
                by_src.insert(mb.src_lo, mb);
                by_dst.insert(mb.dst_lo, mb);
                steps += 1;
                if ov_hi < b.dst_hi() {
                    let rb = Band {
                        src_lo: b.src_lo + (ov_hi - b.dst_lo),
                        src_hi: b.src_hi,
                        dst_lo: ov_hi,
                        lab: b.lab,
                    };
                    by_src.insert(rb.src_lo, rb);
                    by_dst.insert(rb.dst_lo, rb);
                }
            }
        }
    }
    (by_src.into_values().collect(), steps, elims)
}

// ---------------------------------------------------------------------------------------------
// One block.

struct Ctx {
    l: Vec<u8>,
    lf: Vec<u32>,
    text: Vec<u8>,
    sa: Vec<u32>,
    init: Vec<Band>,
}

/// Expected `(destination, word)` of every row of `[lo, hi)` by direct LF walk.
fn expected(ctx: &Ctx, lo: u32, hi: u32) -> Vec<(u32, Lab)> {
    (lo..hi)
        .map(|r| {
            let mut cur = r;
            let mut lab = Lab::EMPTY;
            loop {
                lab = lab.then(Lab::byte(ctx.l[cur as usize]));
                cur = ctx.lf[cur as usize];
                if cur >= lo && cur < hi {
                    return (cur - lo, lab);
                }
            }
        })
        .collect()
}

fn verify(bands_local: &[Band], exp: &[(u32, Lab)], check_words: bool, what: &str) {
    let mut prev = 0u32;
    for b in bands_local {
        assert_eq!(b.src_lo, prev, "gap/overlap in {what}");
        for off in 0..b.len() {
            let (d, w) = exp[(b.src_lo + off) as usize];
            assert_eq!(b.dst_lo + off, d, "destination mismatch in {what}");
            if check_words {
                assert_eq!(b.lab, w, "word mismatch in {what}");
            }
        }
        prev = b.src_hi;
    }
    assert_eq!(prev as usize, exp.len(), "coverage mismatch in {what}");
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Method {
    Sub,
    Hop,
    Best,
}

#[derive(Default, Clone)]
struct LevelRec {
    steps: Vec<u64>,
    elims: Vec<u64>,
    bands_in: Vec<u64>,
}

/// Run a chain of nested intervals (global row coordinates) under one method and merge policy.
/// `first_cache` holds the `L ->` first-level results keyed by interval.
fn run_chain(
    ctx: &Ctx,
    levels: &[(u32, u32)],
    method: Method,
    policy: Policy,
    first_cache: &mut HashMap<(u32, u32), FirstLevel>,
) -> (Vec<Band>, LevelRec) {
    let mut rec = LevelRec::default();
    let mut cur: Vec<Band> = Vec::new();
    let mut base = 0u32;
    for (li, &(lo, hi)) in levels.iter().enumerate() {
        let (out, steps, elims, bands_in) = if li == 0 {
            let fl = first_cache
                .entry((lo, hi))
                .or_insert_with(|| first_level(ctx, lo, hi));
            let (b, s, e) = match method {
                Method::Sub => (fl.sub.clone(), fl.sub_steps, fl.sub_elims),
                Method::Hop => (fl.hop.clone(), fl.hop_steps, 0),
                Method::Best => {
                    if fl.sub_steps <= fl.hop_steps {
                        (fl.sub.clone(), fl.sub_steps, fl.sub_elims)
                    } else {
                        (fl.hop.clone(), fl.hop_steps, 0)
                    }
                }
            };
            (b, s, e, ctx.init.len() as u64)
        } else {
            let (t_lo, t_hi) = (lo - base, hi - base);
            let bands_in = cur.len() as u64;
            let (b, s, e) = match method {
                Method::Sub => eliminate_sub(&cur, t_lo, t_hi),
                Method::Hop => {
                    let (b, s) = eliminate_hop(&cur, t_lo, t_hi);
                    (b, s, 0)
                }
                Method::Best => {
                    let (bs, ss, es) = eliminate_sub(&cur, t_lo, t_hi);
                    let (bh, sh) = eliminate_hop(&cur, t_lo, t_hi);
                    if ss <= sh {
                        (bs, ss, es)
                    } else {
                        (bh, sh, 0)
                    }
                }
            };
            // Back to global coordinates.
            let b: Vec<Band> = b
                .into_iter()
                .map(|x| Band {
                    src_lo: x.src_lo + base,
                    src_hi: x.src_hi + base,
                    dst_lo: x.dst_lo + base,
                    lab: x.lab,
                })
                .collect();
            (b, s, e, bands_in)
        };
        if policy != Policy::Route {
            for b in &out {
                let a = ctx.l[b.src_lo as usize];
                assert!(
                    ctx.l[b.src_lo as usize..b.src_hi as usize]
                        .iter()
                        .all(|&x| x == a),
                    "band spans two L-runs"
                );
            }
        }
        rec.steps.push(steps);
        rec.elims.push(elims);
        rec.bands_in.push(bands_in);
        let mut local = compact(&out, lo);
        if li + 1 < levels.len() {
            local = merge(&local, policy);
        }
        cur = local;
        base = lo;
    }
    (cur, rec)
}

struct FirstLevel {
    sub: Vec<Band>,
    sub_steps: u64,
    sub_elims: u64,
    hop: Vec<Band>,
    hop_steps: u64,
}

fn first_level(ctx: &Ctx, lo: u32, hi: u32) -> FirstLevel {
    let (sub, sub_steps, sub_elims) = eliminate_sub(&ctx.init, lo, hi);
    let (hop, hop_steps) = eliminate_hop(&ctx.init, lo, hi);
    FirstLevel {
        sub,
        sub_steps,
        sub_elims,
        hop,
        hop_steps,
    }
}

/// Row interval of the `d`-gram with the widest F-interval (tie: smallest `lo`) and the
/// intervals of its prefixes of length `1..=d`.
fn top_context(ctx: &Ctx, d: usize) -> Vec<(u32, u32)> {
    let n = ctx.text.len();
    let gram = |row: usize, t: usize| ctx.text[(ctx.sa[row] as usize + t) % n];
    let same = |a: usize, b: usize, len: usize| (0..len).all(|t| gram(a, t) == gram(b, t));
    let (mut best_lo, mut best_w) = (0usize, 0usize);
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && same(i, j, d) {
            j += 1;
        }
        if j - i > best_w {
            best_w = j - i;
            best_lo = i;
        }
        i = j;
    }
    (1..=d)
        .map(|len| {
            let mut lo = best_lo;
            while lo > 0 && same(lo - 1, best_lo, len) {
                lo -= 1;
            }
            let mut hi = best_lo + 1;
            while hi < n && same(hi, best_lo, len) {
                hi += 1;
            }
            (lo as u32, hi as u32)
        })
        .collect()
}

fn dedup_chain(levels: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for iv in levels {
        if out.last() != Some(&iv) {
            out.push(iv);
        }
    }
    out
}

fn process_block(block: usize, l: Vec<u8>) -> String {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in &l {
        counts[b as usize] += 1;
    }
    let mut c_off = [0u32; 256];
    let mut acc = 0u32;
    for b in 0..256 {
        c_off[b] = acc;
        acc += counts[b];
    }
    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    for b in 0..256 {
        let lo = c_off[b] as usize;
        f[lo..lo + counts[b] as usize].fill(b as u8);
    }
    let mut cur = c_off;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] = j + 1;
        lf[i] = j;
        fl[j as usize] = i as u32;
    }
    let mut init: Vec<Band> = Vec::with_capacity(n / 8 + 16);
    let mut run_lo = 0usize;
    for i in 1..=n {
        if i == n || l[i] != l[i - 1] {
            init.push(Band {
                src_lo: run_lo as u32,
                src_hi: i as u32,
                dst_lo: lf[run_lo],
                lab: Lab::byte(l[run_lo]),
            });
            run_lo = i;
        }
    }
    let mut text = vec![0u8; n];
    let mut sa = vec![0u32; n];
    let mut row = 0u32;
    for pos in 0..n {
        text[pos] = f[row as usize];
        sa[row as usize] = pos as u32;
        row = fl[row as usize];
    }
    assert_eq!(row, 0, "block {block} is not single-cycle");
    let ctx = Ctx {
        l,
        lf,
        text,
        sa,
        init,
    };
    let r_l = ctx.init.len();
    let mut first_cache: HashMap<(u32, u32), FirstLevel> = HashMap::new();
    let mut out = String::new();

    for &d in &DEPTHS {
        let pre = top_context(&ctx, d);
        let (t_lo, t_hi) = pre[d - 1];
        let k = t_hi - t_lo;
        let exp = expected(&ctx, t_lo, t_hi);
        // F(T): maximal pieces of L-runs lying outside the target rows.
        let mut floor = 0u64;
        for b in &ctx.init {
            if b.src_lo < t_lo {
                floor += 1;
            }
            if b.src_hi > t_hi {
                floor += 1;
            }
        }
        let strategies: Vec<(&str, Vec<(u32, u32)>)> = vec![
            ("direct", vec![(t_lo, t_hi)]),
            ("letter", dedup_chain(vec![pre[0], (t_lo, t_hi)])),
            ("bigram", dedup_chain(vec![pre[1], (t_lo, t_hi)])),
            ("chain", dedup_chain(pre.clone())),
        ];
        for (name, levels) in &strategies {
            for policy in [Policy::Raw, Policy::Word, Policy::Route] {
                if levels.len() == 1 && policy != Policy::Raw {
                    continue;
                }
                for method in [Method::Sub, Method::Hop, Method::Best] {
                    if policy == Policy::Raw && method == Method::Best && levels.len() > 1 {
                        continue; // raw partitions differ by method; no canonical mix
                    }
                    let (bands, rec) = run_chain(&ctx, levels, method, policy, &mut first_cache);
                    let what = format!("block {block} d={d} {name} {policy:?} {method:?}");
                    verify(&bands, &exp, policy != Policy::Route, &what);
                    let r_d = merge(&bands, Policy::Word).len();
                    if method == Method::Sub && policy != Policy::Route {
                        let el: u64 = rec.elims.iter().sum();
                        let st: u64 = rec.steps.iter().sum();
                        assert!(st >= el && el >= floor, "floor violated in {what}");
                    }
                    let join = |v: &[u64]| {
                        v.iter()
                            .map(|x| x.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    let ivs = levels
                        .iter()
                        .map(|(a, b)| (b - a).to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    let _ = writeln!(
                        out,
                        "{block}\t{n}\t{r_l}\t{d}\t{k}\t{r_d}\t{floor}\t{name}\t{policy:?}\t{method:?}\t{}\t{}\t{}\t{}\t{ivs}",
                        rec.steps.iter().sum::<u64>(),
                        join(&rec.steps),
                        join(&rec.elims),
                        join(&rec.bands_in),
                    );
                }
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() >= 4 && args[1] == "run",
        "usage: run WIKIDATA.bz2 OUT.tsv [--limit N] [--threads T]"
    );
    let mut limit = usize::MAX;
    let mut threads = 4usize;
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "--limit" => limit = args[i + 1].parse().unwrap(),
            "--threads" => threads = args[i + 1].parse().unwrap(),
            other => panic!("unknown flag {other}"),
        }
        i += 2;
    }
    let (total, admitted) = load_admitted(&args[2]);
    let heldout: Vec<(usize, Vec<u8>)> = admitted
        .into_iter()
        .enumerate()
        .skip(TRAIN_SPLIT_BLOCKS)
        .map(|(i, (l, _))| (i, l))
        .collect();
    eprintln!("blocks {total}, held-out {}", heldout.len());
    assert_eq!(heldout.len(), EXPECTED_HELDOUT_BLOCKS);
    let work: Vec<(usize, Vec<u8>)> = heldout.into_iter().take(limit).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::<(usize, String)>::new());
    let work_ref = &work;
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if j >= work_ref.len() {
                    break;
                }
                let (bi, l) = &work_ref[j];
                let rows = process_block(*bi, l.clone());
                eprintln!("block {bi} done");
                results.lock().unwrap().push((*bi, rows));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_unstable_by_key(|r| r.0);
    let mut f = std::io::BufWriter::new(std::fs::File::create(&args[3]).unwrap());
    writeln!(
        f,
        "block\tn\tr_L\tdepth\tk\tr_D\tfloor_F\tstrategy\tpolicy\tmethod\tsteps\tlevel_steps\tlevel_elims\tlevel_bands_in\tlevel_rows"
    )
    .unwrap();
    for (_, rows) in results {
        f.write_all(rows.as_bytes()).unwrap();
    }
}
