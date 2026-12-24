//! Independent reviewer's test mode for the CSP body (review copy of the tree only; not part of
//! the body under review, never in a timing build).
//!
//! - `CSP_REVIEW_SYNTH=SEED[:SCALE]`: synthetic programs through the body's own `classify` and
//!   `emit_csp` (both bodies), checked byte for byte against the concatenated words, with
//!   canaries on both sides of the output, at the natural guard, at every guard position near
//!   the tight end, around tile folds, at random positions, from the exact path; malformed
//!   lengths (both CSP and the shipped speller must refuse); `classify`'s refusals at its bounds;
//!   the `Pi` state across blocks.
//! - `CSP_REVIEW_REAL=N`: in the body's `finish`, for the first N CSP finishes: an independent
//!   re-derivation of the class numbering and tables from the shipped dictionary and the
//!   reference spelling along the real tour (must equal the output and its CRC); a guard sweep
//!   on the real block; and mutated dictionaries on the real tour (zero-length heavy, LONG
//!   heavy, LONG-dense, near-65,535-byte words on rarely visited codes).
use super::{
    classify, emit_csp_avx2, emit_csp_portable, emit_shipped, identity, mix, page_start, CSlot,
    Pi, Trace, MAX_INLINE, MAX_LONG, NONE_PAGE, PAGE_CODES, PI_LEN, PI_STOP, TILE,
    U16_PAGE_BYTES,
};
use super::{Kernel, INLINE, LONG};
use crate::{crc, Kernels};
use std::sync::Mutex;

const PAD: usize = 4096;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x632b_e59b_d9b4_e019);
        mix(self.0)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }
    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next() % den < num
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(n);
        while v.len() < n {
            let x = self.next().to_le_bytes();
            let k = (n - v.len()).min(8);
            v.extend_from_slice(&x[..k]);
        }
        v
    }
}

#[derive(Default)]
struct Tally {
    cases: u64,
    fails: u64,
    guard_fails: u64,
    exact_start: u64,
    shown: u32,
}

impl Tally {
    fn bad(&mut self, what: &str) {
        self.fails += 1;
        if self.shown < 40 {
            self.shown += 1;
            eprintln!("# review FAIL {what}");
        }
    }
}

fn new_pi() -> Pi {
    Pi {
        v: vec![0; PI_LEN],
        hi: 0,
        stop: 0,
    }
}

/// The shipped encoding of a dictionary: `lens`, `inline16` (inline words padded, LONG slots
/// holding their offsets in `spelling`), `spelling` with junk between the LONG words
fn kernel_of(words: &[Vec<u8>], rng: &mut Rng) -> Kernel {
    let zero_pad = rng.chance(1, 2);
    let mut o = Kernel::default();
    { let n_ = rng.below(5); o.spelling.extend(rng.bytes(n_)); }
    for w in words {
        let mut sl = [0u8; INLINE];
        if !zero_pad {
            sl.copy_from_slice(&rng.bytes(INLINE));
        }
        if w.len() <= INLINE {
            sl[..w.len()].copy_from_slice(w);
            o.lens.push(w.len() as u8);
        } else {
            let start = o.spelling.len() as u32;
            o.spelling.extend_from_slice(w);
            let end = o.spelling.len() as u32;
            { let n_ = rng.below(4); o.spelling.extend(rng.bytes(n_)); }
            sl[..4].copy_from_slice(&start.to_le_bytes());
            sl[4..8].copy_from_slice(&end.to_le_bytes());
            o.lens.push(LONG);
        }
        o.inline16.push(sl);
    }
    o
}

/// The class entry of every code, re-derived independently from the widths (the specification's
/// numbering: inline codes i = 1, 2, ... in code order after the dummy at 0, LONG codes
/// i = -1, -2, ...; entry = nl + i)
fn entries(widths: &[u8]) -> (usize, Vec<usize>) {
    let nl = widths.iter().filter(|&&w| w == LONG).count();
    let (mut a, mut b) = (0usize, 0usize);
    let ent = widths
        .iter()
        .map(|&w| {
            if w == LONG {
                a += 1;
                nl - a
            } else {
                b += 1;
                nl + b
            }
        })
        .collect();
    (nl, ent)
}

/// A program's layout: segments of codes, chunked into pages, placed at shuffled page ids,
/// with stale values in every page tail and spare page
struct Layout {
    pre: Vec<u8>,
    next_page: Vec<u16>,
    segments: Vec<(u16, u16, u16)>,
}

fn layout(segs: &[Vec<u16>], value: &dyn Fn(u16) -> u16, stale: &mut dyn FnMut() -> u16, rng: &mut Rng) -> Layout {
    let npages: usize = segs.iter().map(|s| s.len().div_ceil(PAGE_CODES)).sum();
    let nid = npages + rng.below(3);
    let mut ids: Vec<u16> = (0..nid as u16).collect();
    for i in (1..ids.len()).rev() {
        let j = rng.below(i + 1);
        ids.swap(i, j);
    }
    let bytes = nid * U16_PAGE_BYTES + rng.below(3) * U16_PAGE_BYTES;
    let mut pre = vec![0u8; bytes];
    for c in pre.chunks_exact_mut(2) {
        c.copy_from_slice(&stale().to_le_bytes());
    }
    let mut next_page = vec![NONE_PAGE; nid];
    let mut segments = Vec::new();
    let mut k = 0usize;
    for s in segs {
        let mut first = NONE_PAGE;
        let mut prev = NONE_PAGE;
        let mut count = 0u16;
        for chunk in s.chunks(PAGE_CODES) {
            let id = ids[k];
            k += 1;
            let st = page_start(pre.len(), id, U16_PAGE_BYTES);
            for (j, &c) in chunk.iter().enumerate() {
                pre[st + 2 * j..st + 2 * j + 2].copy_from_slice(&value(c).to_le_bytes());
            }
            if first == NONE_PAGE {
                first = id;
            } else {
                next_page[usize::from(prev)] = id;
            }
            prev = id;
            count = chunk.len() as u16;
        }
        segments.push((first, prev, count));
    }
    Layout {
        pre,
        next_page,
        segments,
    }
}

/// Runs the body's `emit_csp` (AVX2 or portable) into a canaried buffer: (result, bytes, canaries
/// intact, trace)
fn run_emit(
    s: &CSlot,
    len: usize,
    k: Kernels,
    avx2: bool,
    glim: usize,
    exact: bool,
    rng: &mut Rng,
) -> (Option<u32>, Vec<u8>, bool, Trace) {
    let mut buf = rng.bytes(len + 2 * PAD);
    let canary = buf.clone();
    let mut tr = Trace::default();
    let got = {
        let dst = &mut buf[PAD..PAD + len];
        if avx2 && k.avx2 {
            // SAFETY: `k.avx2` (detected)
            unsafe { emit_csp_avx2(s, dst, k, glim, exact, &mut tr) }
        } else {
            emit_csp_portable(s, dst, k, glim, exact, &mut tr)
        }
    };
    let ok = buf[..PAD] == canary[..PAD] && buf[PAD + len..] == canary[PAD + len..];
    (got, buf[PAD..PAD + len].to_vec(), ok, tr)
}

fn run_shipped(s: &CSlot, len: usize, k: Kernels, rng: &mut Rng) -> (Option<u32>, Vec<u8>, bool) {
    let mut buf = rng.bytes(len + 2 * PAD);
    let canary = buf.clone();
    let got = emit_shipped(s, &mut buf[PAD..PAD + len], k);
    let ok = buf[..PAD] == canary[..PAD] && buf[PAD + len..] == canary[PAD + len..];
    (got, buf[PAD..PAD + len].to_vec(), ok)
}

/// The guard limits a program is checked at: natural, every position near the tight end,
/// around every (or a sample of) tile fold, 0, random
fn glims(len: usize, rng: &mut Rng, dense: bool) -> Vec<usize> {
    let mut g = Vec::new();
    if len >= INLINE {
        let top = len - INLINE;
        let span = if dense { 160 } else { 40 };
        for d in 0..=span.min(top) {
            g.push(top - d);
        }
        g.push(0);
        let tiles = len / TILE;
        for t in 1..=tiles {
            if !dense && tiles > 6 && t > 2 && t + 2 < tiles {
                continue;
            }
            for d in (0..=48).step_by(if dense { 1 } else { 6 }) {
                let x = (t * TILE + d).saturating_sub(24);
                if x <= top {
                    g.push(x);
                }
            }
        }
        for _ in 0..8 {
            g.push(rng.below(top + 1));
        }
    }
    g
}

/// Checks one well-formed program in every mode; and its malformed lengths against the shipped
/// speller
fn check_program(tag: &str, s: &mut CSlot, ship: &mut CSlot, truth: &[u8], k: Kernels, rng: &mut Rng, t: &mut Tally, dense: bool) {
    let len = truth.len();
    let want = crc::crc32(truth, k);
    // the shipped speller on the identity tape (the reference's own sanity)
    let (sg, sb, sok) = run_shipped(ship, len, k, rng);
    t.cases += 1;
    if sg != Some(want) || sb != truth || !sok {
        t.bad(&format!("{tag}: shipped speller disagrees with the truth (len {len})"));
    }
    // the natural path through `Hole::finish`
    {
        use super::super::Hole;
        let mut cand = super::Candidate::default();
        let mut buf = rng.bytes(len + 2 * PAD);
        let canary = buf.clone();
        let got = cand.finish(s, &mut buf[PAD..PAD + len]);
        let ok = buf[..PAD] == canary[..PAD] && buf[PAD + len..] == canary[PAD + len..];
        t.cases += 1;
        if got != Some(want) || buf[PAD..PAD + len] != *truth || !ok {
            t.bad(&format!("{tag}: Hole::finish (len {len}) got {got:?} want {want:#x} canary {ok}"));
        }
    }
    let mut gl = glims(len, rng, dense);
    gl.push(usize::MAX); // the exact path from the start
    for (i, &g) in gl.iter().enumerate() {
        for avx2 in [true, false] {
            if !dense && !avx2 && i % 3 != 0 {
                continue;
            }
            let (glim, exact) = if g == usize::MAX {
                (len.saturating_sub(INLINE), true)
            } else {
                (g, len < INLINE)
            };
            let (got, out, ok, tr) = run_emit(s, len, k, avx2, glim, exact, rng);
            t.cases += 1;
            t.guard_fails += u64::from(tr.fail.is_some());
            t.exact_start += u64::from(exact);
            if got != Some(want) || out != truth || !ok {
                let first = out.iter().zip(truth).position(|(a, b)| a != b);
                t.bad(&format!(
                    "{tag}: len {len} glim {glim} exact {exact} avx2 {avx2}: got {got:?} want {want:#x} canary {ok} first diff {first:?} fail {:?}",
                    tr.fail
                ));
            }
        }
    }
    // malformed: the output length disagrees with the tour (both must refuse, inside the slice)
    for delta in [-17isize, -16, -15, -1, 1, 15, 16, 17] {
        let l2 = len as isize + delta;
        if l2 < 0 {
            continue;
        }
        let l2 = l2 as usize;
        s.len = l2;
        ship.len = l2;
        let (sg, _, sok) = run_shipped(ship, l2, k, rng);
        for avx2 in [true, false] {
            let (got, _, ok, _) = run_emit(s, l2, k, avx2, l2.saturating_sub(INLINE), l2 < INLINE, rng);
            t.cases += 1;
            if got.is_some() || !ok || sg.is_some() || !sok {
                t.bad(&format!("{tag}: malformed len {l2} (true {len}) avx2 {avx2}: csp {got:?} canary {ok}, shipped {sg:?} canary {sok}"));
            }
        }
    }
    s.len = len;
    ship.len = len;
}

/// Builds the CSP slot and the shipped (identity-tape) slot of a synthetic program; None if
/// `classify` refuses it
fn build(words: &[Vec<u8>], segs: &[Vec<u16>], pi: &mut Pi, rng: &mut Rng) -> Option<(CSlot, CSlot, Vec<u8>)> {
    let o = kernel_of(words, rng);
    let stop = 65535usize;
    let mut s = CSlot::default();
    if !classify(pi, &o, &mut s, stop) {
        return None;
    }
    // independent numbering and pi
    let (nl, ent) = entries(&o.lens);
    assert_eq!(nl, s.nl);
    for (c, &e) in ent.iter().enumerate() {
        let v = (2 * (e as isize - nl as isize)) as u16;
        assert_eq!(pi.v[c], v, "pi of code {c}");
    }
    assert_eq!(pi.v[stop], PI_STOP);
    assert!(pi.v[words.len()..stop].iter().all(|&x| x == 0));
    let codes = words.len();
    let pv = pi.v.clone();
    let mode = rng.below(4);
    let mut r2 = Rng(rng.next());
    let mut stale = move || -> u16 {
        match mode {
            0 => r2.next() as u16,
            1 => pv[r2.below(codes)],
            2 => [0x8000u16, 0x7FFF, PI_STOP, 0xFFFE, 2][r2.below(5)],
            _ => (r2.next() as u16) | 0x8000,
        }
    };
    let pvv = pi.v.clone();
    // the same page ids for both tapes (`layout` draws only the ids and spare pages from its rng)
    let lay_seed = rng.next();
    let lay = layout(segs, &|c| pvv[usize::from(c)], &mut stale, &mut Rng(lay_seed));
    let mut r3 = Rng(rng.next());
    let mut stale_ship = move || -> u16 { r3.below(codes) as u16 };
    let lay_ship = layout(segs, &|c| c, &mut stale_ship, &mut Rng(lay_seed));
    assert_eq!(lay.segments, lay_ship.segments);
    let mut truth = Vec::new();
    for sg in segs {
        for &c in sg {
            truth.extend_from_slice(&words[usize::from(c)]);
        }
    }
    s.pre = lay.pre;
    s.next_page = lay.next_page;
    s.segments = lay.segments;
    s.slots = o.inline16.clone();
    s.widths = o.lens.clone();
    s.long = o.spelling.clone();
    s.len = truth.len();
    s.csp = true;
    let ship = CSlot {
        pre: lay_ship.pre,
        next_page: lay_ship.next_page,
        segments: lay_ship.segments,
        slots: o.inline16,
        widths: o.lens,
        long: o.spelling,
        len: truth.len(),
        csp: false,
        ..CSlot::default()
    };
    Some((s, ship, truth))
}

const LSET: [usize; 26] = [
    17, 18, 20, 31, 32, 33, 47, 48, 49, 50, 63, 64, 65, 66, 80, 96, 127, 128, 129, 130, 192, 255, 256, 257, 1000, 4097,
];

fn word(rng: &mut Rng, len: usize) -> Vec<u8> {
    rng.bytes(len)
}

/// A synthetic dictionary and tour of a kind
fn gen(kind: usize, rng: &mut Rng) -> (Vec<Vec<u8>>, Vec<Vec<u16>>) {
    let mut words: Vec<Vec<u8>> = (0..256).map(|c| vec![c as u8]).collect();
    let mut short = Vec::new();
    let mut long = Vec::new();
    let mut zero = Vec::new();
    let add = |words: &mut Vec<Vec<u8>>, w: Vec<u8>| -> u16 {
        words.push(w);
        (words.len() - 1) as u16
    };
    let nseg;
    let seglen: (usize, usize);
    // code mix in percent: literal, short, zero, long
    let mix_p: (usize, usize, usize, usize);
    match kind {
        // mixed, like the corpora but harder
        0 => {
            for _ in 0..rng.range(1, 300) {
                let l = rng.range(0, 16);
                let c = add(&mut words, word(rng, l));
                if l == 0 { zero.push(c) } else { short.push(c) }
            }
            for _ in 0..rng.range(1, 300) {
                let l = if rng.chance(1, 2) { LSET[rng.below(LSET.len())] } else { rng.range(17, 400) };
                long.push(add(&mut words, word(rng, l)));
            }
            nseg = rng.range(1, 8);
            seglen = (1, 3000);
            mix_p = (70, 15, 3, 12);
        }
        // dense LONG: nearly every code LONG, lengths at the piece boundaries
        1 => {
            for _ in 0..rng.range(1, 64) {
                let l = LSET[rng.below(16)];
                long.push(add(&mut words, word(rng, l)));
            }
            for _ in 0..4 {
                { let l_ = rng.range(1, 16); short.push(add(&mut words, word(rng, l_))); }
            }
            nseg = rng.range(1, 5);
            seglen = (1, 1600);
            mix_p = (2, 2, 1, 95);
        }
        // zero-length heavy (count-only codes), runs of them at page and block ends
        2 => {
            for _ in 0..rng.range(1, 8) {
                zero.push(add(&mut words, Vec::new()));
            }
            for _ in 0..rng.range(1, 50) {
                { let l_ = rng.range(1, 16); short.push(add(&mut words, word(rng, l_))); }
            }
            for _ in 0..rng.range(1, 50) {
                { let l_ = LSET[rng.below(LSET.len())]; long.push(add(&mut words, word(rng, l_))); }
            }
            nseg = rng.range(1, 6);
            seglen = (1, 1200);
            mix_p = (20, 10, 60, 10);
        }
        // tiny blocks: many 1-6 code segments (partial groups of every size), outputs around 16 B
        3 => {
            for _ in 0..rng.range(1, 20) {
                let l = rng.range(0, 16);
                let c = add(&mut words, word(rng, l));
                if l == 0 { zero.push(c) } else { short.push(c) }
            }
            for _ in 0..rng.range(1, 6) {
                { let l_ = LSET[rng.below(8)]; long.push(add(&mut words, word(rng, l_))); }
            }
            nseg = rng.range(1, 12);
            seglen = (1, 6);
            mix_p = (50, 20, 15, 15);
        }
        // words at the size limit (up to 65,535 B) among literals; tiles crossed inside a word
        4 => {
            for _ in 0..rng.range(1, 4) {
                let l = [65535, 65534, 65533, 65520, 65471, 65536 - 64, 60000][rng.below(7)];
                long.push(add(&mut words, word(rng, l)));
            }
            for _ in 0..rng.range(1, 30) {
                { let l_ = LSET[rng.below(LSET.len())]; long.push(add(&mut words, word(rng, l_))); }
            }
            short.push(add(&mut words, word(rng, 16)));
            nseg = rng.range(1, 3);
            seglen = (1, 400);
            mix_p = (85, 3, 2, 10);
        }
        // every 4-group pattern of boundary lengths
        _ => {
            for l in [0usize, 1, 15, 16] {
                let c = add(&mut words, word(rng, l));
                if l == 0 { zero.push(c) } else { short.push(c) }
            }
            for l in [17usize, 31, 32, 33, 47, 48, 49, 63, 64, 65, 127, 128, 129] {
                long.push(add(&mut words, word(rng, l)));
            }
            nseg = rng.range(1, 4);
            seglen = (1, 1100);
            mix_p = (25, 25, 15, 35);
        }
    }
    let mut segs = Vec::new();
    for _ in 0..nseg {
        let n = rng.range(seglen.0, seglen.1);
        let mut s = Vec::with_capacity(n);
        for _ in 0..n {
            let x = rng.below(100);
            let pick = |v: &Vec<u16>, rng: &mut Rng| v[rng.below(v.len())];
            let c = if x < mix_p.0 || (short.is_empty() && zero.is_empty() && long.is_empty()) {
                rng.below(256) as u16
            } else if x < mix_p.0 + mix_p.1 && !short.is_empty() {
                pick(&short, rng)
            } else if x < mix_p.0 + mix_p.1 + mix_p.2 && !zero.is_empty() {
                pick(&zero, rng)
            } else if !long.is_empty() {
                pick(&long, rng)
            } else {
                rng.below(256) as u16
            };
            s.push(c);
        }
        // zero-length runs at the segment's end, sometimes
        if !zero.is_empty() && rng.chance(1, 4) {
            for _ in 0..rng.range(1, 9) {
                s.push(zero[rng.below(zero.len())]);
            }
        }
        segs.push(s);
    }
    (words, segs)
}

/// Class bounds: the largest tables `classify` accepts, and its refusals just beyond
fn class_limits(pi: &mut Pi, k: Kernels, rng: &mut Rng, t: &mut Tally) {
    let lit: Vec<Vec<u8>> = (0..256).map(|c| vec![c as u8]).collect();
    // accepted: 16,383 LONG codes and 16,383 inline codes (the dummy makes 16,384 entries)
    let mut words = lit.clone();
    for _ in 0..MAX_INLINE - 1 - 256 {
        let l = rng.range(0, 16);
        words.push(word(rng, l));
    }
    let first_long = words.len();
    for _ in 0..MAX_LONG {
        let l = rng.range(17, 20);
        words.push(word(rng, l));
    }
    let last = words.len() - 1;
    let n_inline = first_long;
    // tours on the extremes of both classes (class codes +-32,766)
    for trial in 0..6 {
        let mut segs = Vec::new();
        for _ in 0..rng.range(1, 4) {
            let mut s = Vec::new();
            for _ in 0..rng.range(1, 2000) {
                let c = match rng.below(6) {
                    0 => first_long,
                    1 => last,
                    2 => n_inline - 1,
                    3 => 0,
                    4 => rng.range(first_long, last),
                    _ => rng.below(n_inline),
                };
                s.push(c as u16);
            }
            segs.push(s);
        }
        match build(&words, &segs, pi, rng) {
            Some((mut s, mut ship, truth)) => {
                t.cases += 1;
                if s.nl != MAX_LONG || s.cslot.len() != MAX_LONG + MAX_INLINE {
                    t.bad(&format!("class-limit: nl {} entries {}", s.nl, s.cslot.len()));
                }
                check_program(&format!("class-limit {trial}"), &mut s, &mut ship, &truth, k, rng, t, false)
            }
            None => t.bad("class-limit: classify refused the largest admissible classes"),
        }
    }
    let refuse = |what: &str, o: &Kernel, pi: &mut Pi, t: &mut Tally| {
        let mut s = CSlot::default();
        t.cases += 1;
        if classify(pi, o, &mut s, 65535) {
            t.bad(&format!("classify accepted {what}"));
        }
    };
    let accept = |what: &str, o: &Kernel, pi: &mut Pi, t: &mut Tally| {
        let mut s = CSlot::default();
        t.cases += 1;
        if !classify(pi, o, &mut s, 65535) {
            t.bad(&format!("classify refused {what}"));
        }
    };
    // 16,384 LONG codes
    let mut w2 = lit.clone();
    for _ in 0..MAX_LONG + 1 {
        w2.push(word(rng, 17));
    }
    refuse("16,384 LONG codes", &kernel_of(&w2, rng), pi, t);
    w2.pop();
    accept("16,383 LONG codes", &kernel_of(&w2, rng), pi, t);
    // 16,384 inline codes
    let mut w3 = lit.clone();
    for _ in 0..MAX_INLINE - 256 {
        w3.push(word(rng, 3));
    }
    refuse("16,384 inline codes", &kernel_of(&w3, rng), pi, t);
    w3.pop();
    accept("16,383 inline codes", &kernel_of(&w3, rng), pi, t);
    // word sizes
    let mut w4 = lit.clone();
    w4.push(word(rng, 65536));
    refuse("a 65,536 B word", &kernel_of(&w4, rng), pi, t);
    w4.pop();
    w4.push(word(rng, 65535));
    accept("a 65,535 B word", &kernel_of(&w4, rng), pi, t);
    // a LONG-tagged word of 16 B, a non-LONG width 17, no inline code, bad offsets, short inline16
    let mut o = kernel_of(&lit, rng);
    let start = o.spelling.len() as u32;
    o.spelling.extend(rng.bytes(16));
    let mut sl = [0u8; INLINE];
    sl[..4].copy_from_slice(&start.to_le_bytes());
    sl[4..8].copy_from_slice(&(start + 16).to_le_bytes());
    o.lens.push(LONG);
    o.inline16.push(sl);
    refuse("a LONG word of 16 B", &o, pi, t);
    let mut o = kernel_of(&lit, rng);
    o.lens[7] = 17;
    refuse("an inline width of 17", &o, pi, t);
    let longs: Vec<Vec<u8>> = (0..10).map(|_| word(rng, 40)).collect();
    refuse("a dictionary with no inline code", &kernel_of(&longs, rng), pi, t);
    let mut o = kernel_of(&w4, rng);
    let e = o.inline16.len() - 1;
    let sp = o.spelling.len() as u32;
    o.inline16[e][4..8].copy_from_slice(&(sp + 1).to_le_bytes());
    refuse("a LONG word past spelling", &o, pi, t);
    let mut o = kernel_of(&w4, rng);
    let e = o.inline16.len() - 1;
    let st = u32::from_le_bytes(o.inline16[e][..4].try_into().unwrap());
    o.inline16[e][4..8].copy_from_slice(&(st.wrapping_sub(1)).to_le_bytes());
    refuse("a LONG word with end < start", &o, pi, t);
    let mut o = kernel_of(&lit, rng);
    o.inline16.pop();
    refuse("inline16 shorter than lens", &o, pi, t);
}

/// `Pi` across blocks: a large dictionary, a smaller one, the identity, a classify that fails
/// halfway, and a different stop; entries above the dictionary must read the dummy (0)
fn pi_states(rng: &mut Rng, t: &mut Tally) {
    let mut pi = new_pi();
    let lit: Vec<Vec<u8>> = (0..256).map(|c| vec![c as u8]).collect();
    let mk = |n: usize, rng: &mut Rng| -> Vec<Vec<u8>> {
        let mut w = lit.clone();
        for _ in 0..n {
            let l = if rng.chance(1, 3) { rng.range(17, 90) } else { rng.range(0, 16) };
            w.push(word(rng, l));
        }
        w
    };
    let mut stops = Vec::new();
    for step in 0..400 {
        let n = rng.below(30000);
        let w = mk(n, rng);
        let codes = w.len();
        let stop = [65535usize, 32767, 16383, 8191][rng.below(4)].max(codes);
        let o = kernel_of(&w, rng);
        let mut s = CSlot::default();
        let fail_half = rng.chance(1, 6);
        let mut o2;
        let oref = if fail_half {
            // a LONG word past spelling: refused in the LONG loop, after pi was written
            o2 = kernel_of(&w, rng);
            if let Some(e) = o2.lens.iter().position(|&x| x == LONG) {
                let sp = o2.spelling.len() as u32 + 5;
                o2.inline16[e][4..8].copy_from_slice(&sp.to_le_bytes());
            }
            &o2
        } else {
            &o
        };
        let ok = classify(&mut pi, oref, &mut s, stop);
        let use_identity = !ok || rng.chance(1, 4);
        if use_identity {
            identity(&mut pi, codes, stop);
        }
        stops.push(stop);
        t.cases += 1;
        let (nl, ent) = entries(&oref.lens);
        let mut good = pi.v[stop] == if use_identity { stop as u16 } else { PI_STOP };
        for c in 0..codes {
            let want = if use_identity { c as u16 } else { (2 * (ent[c] as isize - nl as isize)) as u16 };
            good &= pi.v[c] == want;
        }
        for (x, &v) in pi.v.iter().enumerate().skip(codes) {
            if x != stop {
                good &= v == 0;
            }
        }
        if !good {
            t.bad(&format!("pi state at step {step} (codes {codes}, stop {stop}, identity {use_identity}, refused {})", !ok));
        }
    }
}

pub(super) static MUT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(super) static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `CSP_REVIEW_REAL=N`, read once
pub(super) fn real_limit() -> Option<u64> {
    static L: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var("CSP_REVIEW_REAL").ok().and_then(|v| v.parse().ok()))
}

pub(super) fn synth() {
    let arg = std::env::var("CSP_REVIEW_SYNTH").unwrap_or_default();
    let mut it = arg.split(':');
    let seed: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    let scale: usize = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    let k = Kernels::detect();
    let mt: u32 = std::env::var("CSP_REVIEW_MUTANT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    MUT.store(mt, std::sync::atomic::Ordering::Relaxed);
    eprintln!("# review mutant {mt}");
    let mut rng = Rng(seed);
    let mut pi = new_pi();
    let mut all = Tally::default();
    let names = ["mixed", "dense-long", "zero-heavy", "tiny", "size-limit", "boundary-groups"];
    let counts = [300usize, 200, 200, 3000, 12, 300];
    for (kind, name) in names.iter().enumerate() {
        let mut t = Tally::default();
        let (mut progs, mut refused, mut bytes) = (0u64, 0u64, 0u64);
        for i in 0..counts[kind] * scale {
            let (words, segs) = gen(kind, &mut rng);
            match build(&words, &segs, &mut pi, &mut rng) {
                Some((mut s, mut ship, truth)) => {
                    progs += 1;
                    bytes += truth.len() as u64;
                    let dense = kind == 3 || kind == 5 || i % 16 == 0;
                    check_program(&format!("{name} #{i} seed {seed}"), &mut s, &mut ship, &truth, k, &mut rng, &mut t, dense);
                }
                None => refused += 1,
            }
        }
        eprintln!(
            "# review synth {name}: programs {progs} (refused {refused}), output {bytes} B, cases {}, guard failures {}, exact-path runs {}, FAILURES {}",
            t.cases, t.guard_fails, t.exact_start, t.fails
        );
        all.cases += t.cases;
        all.fails += t.fails;
    }
    let mut t = Tally::default();
    class_limits(&mut pi, k, &mut rng, &mut t);
    eprintln!("# review class limits: cases {}, FAILURES {}", t.cases, t.fails);
    all.cases += t.cases;
    all.fails += t.fails;
    let mut t = Tally::default();
    pi_states(&mut rng, &mut t);
    eprintln!("# review pi states: cases {}, FAILURES {}", t.cases, t.fails);
    all.cases += t.cases;
    all.fails += t.fails;
    eprintln!("# review synth total (seed {seed}, avx2 {}): cases {}, FAILURES {}", k.avx2, all.cases, all.fails);
}

// ---- real blocks

#[derive(Default)]
struct RealState {
    calls: u64,
    checked: u64,
    shipped: u64,
    t: Tally,
    tables: u64,
    refs: u64,
    sweeps: u64,
    mutations: u64,
    mut_bytes: u64,
}

static REAL: Mutex<Option<RealState>> = Mutex::new(None);

fn shipped_word<'a>(s: &'a CSlot, c: usize) -> &'a [u8] {
    let w = s.widths[c];
    if w == LONG {
        let sl = &s.slots[c];
        let st = u32::from_le_bytes(sl[..4].try_into().unwrap()) as usize;
        let en = u32::from_le_bytes(sl[4..8].try_into().unwrap()) as usize;
        &s.long[st..en]
    } else {
        &s.slots[c][..usize::from(w)]
    }
}

/// The tape values along the tour (first `count` of every chained page)
fn tour_values(s: &CSlot) -> Vec<(usize, i16)> {
    let mut v = Vec::new();
    for &(first, last, count) in &s.segments {
        let mut p = first;
        loop {
            let words = if p == last { usize::from(count) } else { PAGE_CODES };
            let st = page_start(s.pre.len(), p, U16_PAGE_BYTES);
            for j in 0..words {
                let x = i16::from_le_bytes([s.pre[st + 2 * j], s.pre[st + 2 * j + 1]]);
                v.push((st + 2 * j, x));
            }
            if p == last {
                break;
            }
            p = s.next_page[usize::from(p)];
        }
    }
    v
}

pub(super) fn real(s: &CSlot, out: &[u8], k: Kernels, got: Option<u32>, limit_calls: u64) {
    let mut g = REAL.lock().unwrap();
    let st = g.get_or_insert_with(RealState::default);
    st.calls += 1;
    if st.checked >= limit_calls {
        return;
    }
    if !s.csp {
        st.shipped += 1;
        return;
    }
    st.checked += 1;
    let mut rng = Rng(st.calls.wrapping_mul(0x9e37));
    let t = &mut st.t;
    let Some(want) = got else {
        t.bad("real: the natural finish returned None");
        return;
    };
    // (a) the class numbering and tables, re-derived from the shipped dictionary
    let codes = s.widths.len();
    let (nl, ent) = entries(&s.widths);
    t.cases += 1;
    if nl != s.nl || s.cslot.len() != codes + 1 || s.adv.len() != codes + 1 || s.src.len() != nl {
        t.bad(&format!("real: table sizes nl {nl}/{} cslot {} adv {} src {}", s.nl, s.cslot.len(), s.adv.len(), s.src.len()));
        return;
    }
    let mut inv = vec![usize::MAX; codes + 1];
    for c in 0..codes {
        inv[ent[c]] = c;
        let w = shipped_word(s, c);
        let e = ent[c];
        let h = w.len().min(INLINE);
        let mut ok = usize::from(s.adv[e]) == w.len() && s.cslot[e][..h] == w[..h];
        if s.widths[c] == LONG {
            let f = s.src[e] as usize;
            ok &= s.long.get(f..f + w.len()) == Some(w) && w.len() > INLINE;
        }
        if !ok {
            t.bad(&format!("real: class tables of code {c} (entry {e})"));
        }
    }
    t.cases += 1;
    if s.adv[nl] != 0 || s.cslot[nl] != [0; INLINE] {
        t.bad("real: the dummy entry");
    }
    st.tables += 1;
    // the reference along the tour, from the shipped dictionary
    let vals = tour_values(s);
    let mut codes_tour = Vec::with_capacity(vals.len());
    let mut refb = Vec::with_capacity(out.len());
    for &(_, v) in &vals {
        let e = nl as isize + isize::from(v >> 1);
        let c = if v & 1 == 0 && e >= 0 && (e as usize) < inv.len() { inv[e as usize] } else { usize::MAX };
        if c == usize::MAX {
            t.bad(&format!("real: tape value {v} is no class code"));
            return;
        }
        codes_tour.push(c);
        refb.extend_from_slice(shipped_word(s, c));
    }
    t.cases += 1;
    if refb != out || crc::crc32(&refb, k) != want {
        t.bad("real: output differs from the reference spelling along the tour");
    }
    st.refs += 1;
    // (b) guard sweep on the real block
    let len = out.len();
    let mut gl = glims(len, &mut rng, false);
    gl.push(usize::MAX);
    for (i, &g) in gl.iter().enumerate() {
        let avx2 = i % 4 != 3;
        let (glim, exact) = if g == usize::MAX { (len.saturating_sub(INLINE), true) } else { (g, false) };
        let (r, b, ok, _) = run_emit(s, len, k, avx2, glim, exact, &mut rng);
        t.cases += 1;
        if r != Some(want) || b != out || !ok {
            t.bad(&format!("real: guard {glim} exact {exact} avx2 {avx2} got {r:?} canary {ok}"));
        }
    }
    st.sweeps += 1;
    // (c) mutated dictionaries on the real tour
    let mut visits = vec![0u32; codes];
    for &c in &codes_tour {
        visits[c] += 1;
    }
    for kind in 0..4 {
        let mut words: Vec<Vec<u8>> = (0..codes).map(|c| shipped_word(s, c).to_vec()).collect();
        let mut big = 0;
        for (c, w) in words.iter_mut().enumerate() {
            match kind {
                // zero-length heavy
                0 => {
                    if c != 0 && rng.chance(3, 10) {
                        w.clear();
                    }
                }
                // LONG heavy, boundary lengths
                1 => {
                    if c != 0 && rng.chance(2, 10) {
                        { let n_ = LSET[rng.below(20)]; *w = rng.bytes(n_); }
                    } else if c != 0 && rng.chance(1, 20) {
                        w.clear();
                    }
                }
                // LONG dense: every code but the literal 0 LONG, 17..33 B
                2 => {
                    if c != 0 {
                        { let n_ = rng.range(17, 33); *w = rng.bytes(n_); }
                    }
                }
                // near-limit words on rarely visited codes
                _ => {
                    if c != 0 && big < 4 && visits[c] >= 1 && visits[c] <= 3 && rng.chance(1, 8) {
                        { let n_ = 65535 - rng.below(3) * 7; *w = rng.bytes(n_); }
                        big += 1;
                    } else if c != 0 && rng.chance(1, 10) {
                        w.clear();
                    }
                }
            }
        }
        let o = kernel_of(&words, &mut rng);
        let mut pi = new_pi();
        let mut s2 = CSlot::default();
        t.cases += 1;
        if !classify(&mut pi, &o, &mut s2, 65535) {
            t.bad(&format!("real: classify refused mutation {kind}"));
            continue;
        }
        let mut pre = s.pre.clone();
        let mut truth = Vec::new();
        for (&(at, _), &c) in vals.iter().zip(&codes_tour) {
            pre[at..at + 2].copy_from_slice(&pi.v[c].to_le_bytes());
            truth.extend_from_slice(&words[c]);
        }
        s2.pre = pre;
        s2.next_page = s.next_page.clone();
        s2.segments = s.segments.clone();
        s2.slots = o.inline16;
        s2.widths = o.lens;
        s2.long = o.spelling;
        s2.len = truth.len();
        s2.csp = true;
        let len2 = truth.len();
        let want2 = crc::crc32(&truth, k);
        let mut gl2 = Vec::new();
        if len2 >= INLINE {
            for d in 0..=24.min(len2 - INLINE) {
                gl2.push(len2 - INLINE - d);
            }
            gl2.push(rng.below(len2 - INLINE + 1));
            gl2.push(usize::MAX);
        }
        for (i, &g) in gl2.iter().enumerate() {
            let avx2 = i % 3 != 2;
            let (glim, exact) = if g == usize::MAX { (len2 - INLINE, true) } else { (g, false) };
            let (r, b, ok, _) = run_emit(&s2, len2, k, avx2, glim, exact, &mut rng);
            t.cases += 1;
            if r != Some(want2) || b != truth || !ok {
                let first = b.iter().zip(&truth).position(|(x, y)| x != y);
                t.bad(&format!("real: mutation {kind} len {len2} guard {glim} exact {exact} avx2 {avx2}: got {r:?} canary {ok} first diff {first:?}"));
            }
        }
        st.mutations += 1;
        st.mut_bytes += len2 as u64;
    }
}

pub(super) fn report() {
    if let Some(st) = REAL.lock().unwrap().as_ref() {
        eprintln!(
            "# review real: finishes {} checked {} (shipped path {}), tables {}, references {}, guard sweeps {}, mutated programs {} ({} B), cases {}, FAILURES {}",
            st.calls, st.checked, st.shipped, st.tables, st.refs, st.sweeps, st.mutations, st.mut_bytes, st.t.cases, st.t.fails
        );
    }
}
