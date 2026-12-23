//! Fused pull-form literal-pair patch inside a replica of production wiring
//! (`wire_fwd_flatq_u16_avx2`): construction, exactness and paired timing.
//!
//! Replica: per byte bucket `a`, bands of consecutive source rows with one code take a slice of the
//! bucket's increasing u16 queue (with epoch high bits), written with an overlapping 8-wide
//! `u16 -> u32 | pack` fill. The fused arm wires the B-byte buckets first, sets the band-level
//! bitset `isB`, then for literal bands of A bytes classifies the 8 successors with one L1 bit
//! gather and rewrites only eligible lanes (masked gather of edges[v], arithmetic pair code).
//!
//! Usage: wirepatch CORPUS.bz2 (wikidata|distinct) [ROUNDS] [STRIDE]
//! Run from the repository root (reads research/cost-map/results/block-costs.tsv and the frozen
//! partition research/explorations/psi-closure-decay/partition-frozen.tsv).
#![allow(clippy::too_many_arguments, dead_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::arch::x86_64::*;
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

const PROD_LIMIT: u32 = 16;

struct BlockData {
    _idx: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    p: u32,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    let mut count = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
            count += 1;
        }
    }
    assert_eq!(count, 233, "expected 233 Open blocks");
    is_open
}

struct SetAssocLru<const SETS: usize, const WAYS: usize> {
    tags: Vec<[u32; WAYS]>,
}

impl<const SETS: usize, const WAYS: usize> SetAssocLru<SETS, WAYS> {
    fn new() -> Self {
        Self {
            tags: vec![[u32::MAX; WAYS]; SETS],
        }
    }
    fn reset(&mut self) {
        for s in &mut self.tags {
            *s = [u32::MAX; WAYS];
        }
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (SETS - 1);
        let tag = line / (SETS as u32);
        let ways = &mut self.tags[set];
        for i in 0..WAYS {
            if ways[i] == tag {
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true;
            }
        }
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

/// Build ground Psi (forward BWT map), Open kept rows (thin runs <= 16 + origPtr),
/// Open first-return map Psi_m, F_kept byte per kept row, and return word length per kept row.
fn build_open_state(
    b: &BlockData,
) -> (
    Vec<u32>, // psi_m[j] = next kept row index in 0..m
    Vec<u8>,  // f_kept[j] = F-column byte at kept row j
    Vec<u32>, // wlen[j] = return word length emitted when stepping j -> psi_m[j] (i.e. wordAt(psi_m[j]))
    Vec<u32>, // full_row[j] = original row index in 0..n
    Vec<u8>,  // word_bytes: concatenated bytes of wordAt(x) via word_off[x]..word_off[x+1]
    Vec<u32>, // word_off: len m+1
) {
    let n = b.n;
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += b.counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in b.l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }

    // Mark thin runs (maximal runs of L with width <= PROD_LIMIT) + origPtr
    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = b.l[i];
        let mut j = i + 1;
        while j < n && b.l[j] == c {
            j += 1;
        }
        if (j - i) as u32 <= PROD_LIMIT {
            for r in i..j {
                is_kept[r] = true;
            }
        }
        i = j;
    }
    is_kept[b.p as usize] = true;

    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::new();
    let mut f_kept = Vec::new();
    // F[row] = byte whose F-bucket contains row
    let mut f_end = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        sum += b.counts[c];
        f_end[c] = sum;
    }
    let mut cur_c = 0usize;
    for r in 0..n {
        while (r as u32) >= f_end[cur_c] {
            cur_c += 1;
        }
        if is_kept[r] {
            row_to_k[r] = full_row.len() as u32;
            full_row.push(r as u32);
            f_kept.push(cur_c as u8);
        }
    }
    let m = full_row.len();

    // Walk forward using psi from each kept row k to the next kept row
    let mut psi_m = vec![0u32; m];
    let mut wlen = vec![0u32; m];
    let mut word_off = vec![0u32; m + 1];
    let mut word_bytes = Vec::with_capacity(n);

    // Note: in Open, edge[j] steps j -> x = psi_m[j], and emits L[psi[j]] ... L[x].
    // Check: when wlen == 1, x = psi[full_row[j]], so L[x] = F[full_row[j]] = f_kept[j]!
    for k in 0..m {
        let mut r = psi[full_row[k] as usize];
        let mut steps = 1u32;
        word_off[k] = word_bytes.len() as u32;
        word_bytes.push(b.l[r as usize]);
        while row_to_k[r as usize] == u32::MAX {
            r = psi[r as usize];
            steps += 1;
            word_bytes.push(b.l[r as usize]);
        }
        psi_m[k] = row_to_k[r as usize];
        wlen[k] = steps;
    }
    word_off[m] = word_bytes.len() as u32;

    // Verify F_kept[k] == first byte emitted on every single step!
    // Because r_1 = psi[full_row[k]], LF[r_1] = full_row[k], so L[r_1] = F[full_row[k]] = f_kept[k]!
    for k in 0..m {
        let first_b = word_bytes[word_off[k] as usize];
        assert_eq!(first_b, f_kept[k], "F_kept[k] == L[psi(r)] failed!");
    }

    (psi_m, f_kept, wlen, full_row, word_bytes, word_off)
}



// ------------------------------------------------------------------------------------------
// Replica of production wiring inputs
// ------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Band {
    dst: u32,
    span: u32,
    code: u32,
}

struct Tabs {
    side: [u8; 256],
    ia: [u8; 256],
    ib: [u8; 260], // padded: byte gathers read 4 bytes
    a_list: Vec<u8>,
    b_list: Vec<u8>,
}

impl Tabs {
    fn load(path: &Path) -> Tabs {
        let text = std::fs::read_to_string(path).expect("partition-frozen.tsv");
        let mut side = [0u8; 256];
        for l in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let mut it = l.split('\t');
            let b: usize = it.next().unwrap().parse().unwrap();
            side[b] = it.next().unwrap().parse().unwrap();
        }
        let mut t = Tabs { side, ia: [0; 256], ib: [0; 260], a_list: vec![], b_list: vec![] };
        for b in 0..256 {
            if side[b] == 1 {
                t.ia[b] = t.a_list.len() as u8;
                t.a_list.push(b as u8);
            } else if side[b] == 2 {
                t.ib[b] = t.b_list.len() as u8;
                t.b_list.push(b as u8);
            }
        }
        assert!(t.a_list.len() <= 64 && t.b_list.len() <= 64);
        t
    }
}

struct Prep {
    m: usize,
    bits: u32,
    bands: Vec<Band>,
    cur: Vec<usize>,   // 257 cursors into bands
    qbase: Vec<usize>, // 256 absolute offsets into out
    out: Vec<u16>,
    ep: Vec<Vec<usize>>, // absolute queue indices where the epoch high part advances
    nonlit: Vec<Vec<u8>>,
    p0: u32,
    fits: bool, // pair codes fit beside `bits`
    expect: Vec<u32>, // ground-truth packed edges (psi | code << bits)
    // reference material for verification
    psi: Vec<u32>,
    wb: Vec<u8>,
    wo: Vec<u32>,
}

impl Prep {
    /// target (row index) written at edges[dst + i], from the ground-truth packed edges
    fn expect_target(&self, _q: usize, dst: usize, i: usize) -> u32 {
        self.expect[dst + i] & ((1u32 << self.bits) - 1)
    }
}

fn prep_block(bd: &BlockData) -> Prep {
    let (psi, f, wlen, _fr, wb, wo) = build_open_state(bd);
    let m = psi.len();
    let bits: u32 = if m <= (1 << 17) { 17 } else { 18 };
    // codes: literal = byte, other words by dedup
    let mut ids: HashMap<&[u8], u32> = HashMap::new();
    let mut nonlit: Vec<Vec<u8>> = Vec::new();
    let mut code = vec![0u32; m];
    for k in 0..m {
        let w = &wb[wo[k] as usize..wo[k + 1] as usize];
        if wlen[k] == 1 {
            code[k] = w[0] as u32;
        } else {
            let next = ids.len() as u32;
            let id = *ids.entry(w).or_insert(next);
            if id as usize == nonlit.len() {
                nonlit.push(w.to_vec());
            }
            code[k] = 256 + id;
        }
    }
    let p0 = 256 + nonlit.len() as u32;
    // production `lanes::fits`: every code below bit 31 beside `bits` link bits (bit 31 is the anchor flag)
    let fits = ((p0 + 64 * 64) as usize) - 1 <= ((u32::MAX >> 1) >> bits) as usize;
    // per byte: sources are the contiguous range of rows with f == a
    let mut bands: Vec<Band> = Vec::new();
    let mut cur = vec![0usize; 257];
    let mut qbase = vec![0usize; 256];
    let mut out: Vec<u16> = Vec::with_capacity(m);
    let mut ep: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut k0 = 0usize;
    for a in 0..256usize {
        let mut k1 = k0;
        while k1 < m && f[k1] as usize == a {
            k1 += 1;
        }
        cur[a] = bands.len();
        qbase[a] = out.len();
        if k1 > k0 {
            let mut t: Vec<(u32, u32)> = (k0..k1).map(|k| (psi[k], k as u32)).collect();
            t.sort_unstable();
            let mut rank = vec![0u32; k1 - k0];
            for (r, &(_, k)) in t.iter().enumerate() {
                rank[k as usize - k0] = r as u32;
            }
            let mut bs: Vec<(u32, Band)> = Vec::new();
            let mut s = k0;
            for k in k0 + 1..=k1 {
                let cont = k < k1
                    && code[k] == code[k - 1]
                    && rank[k - k0] == rank[k - 1 - k0] + 1;
                if !cont {
                    bs.push((
                        rank[s - k0],
                        Band { dst: s as u32, span: (k - s) as u32, code: code[s] },
                    ));
                    s = k;
                }
            }
            bs.sort_unstable_by_key(|x| x.0);
            let mut expect_r = 0u32;
            for (r, b) in &bs {
                assert_eq!(*r, expect_r);
                expect_r += b.span;
                bands.push(*b);
            }
            let base = out.len();
            let mut prev_hi = 0u32;
            for (i, &(v, _)) in t.iter().enumerate() {
                out.push(v as u16);
                let hi = v >> 16;
                while hi > prev_hi {
                    prev_hi += 1;
                    ep[a].push(base + i);
                }
            }
        }
        k0 = k1;
    }
    cur[256] = bands.len();
    let mask = (1u32 << bits) - 1;
    let _ = mask;
    let expect: Vec<u32> = (0..m).map(|k| psi[k] | (code[k] << bits)).collect();
    out.extend_from_slice(&[0u16; 16]); // production FlatQ16 keeps 16 slack slots per byte
    Prep { m, bits, bands, cur, qbase, out, ep, nonlit, p0, fits, expect, psi, wb, wo }
}

// ------------------------------------------------------------------------------------------
// Kernels
// ------------------------------------------------------------------------------------------

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill_u16(dst: *mut u32, src: *const u16, n: usize, hi: u32) {
    if n >= 8 {
        let vhi = _mm256_set1_epi32(hi as i32);
        let mut i = 0usize;
        let limit = n - 8;
        while i < limit {
            let v16 = _mm_loadu_si128(src.add(i) as *const __m128i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi));
            i += 8;
        }
        let v16 = _mm_loadu_si128(src.add(limit) as *const __m128i);
        _mm256_storeu_si256(dst.add(limit) as *mut __m256i, _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi));
    } else if n >= 4 {
        let vhi = _mm_set1_epi32(hi as i32);
        let v0 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(src as *const __m128i)), vhi);
        _mm_storeu_si128(dst as *mut __m128i, v0);
        let tail = n - 4;
        let v1 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(src.add(tail) as *const __m128i)), vhi);
        _mm_storeu_si128(dst.add(tail) as *mut __m128i, v1);
    } else {
        for i in 0..n {
            *dst.add(i) = hi | (*src.add(i)) as u32;
        }
    }
}

/// Branch-free tail for short bands: one masked 8-lane widen+OR+store for any 1 <= n <= 8 (the
/// replacement for the 4-wide pair and the scalar per-row loop); longer bands use the production loop.
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fill_u16_masked(dst: *mut u32, src: *const u16, n: usize, hi: u32, lane: __m256i) {
    if n > 8 {
        return fill_u16(dst, src, n, hi);
    }
    let v16 = _mm_loadu_si128(src as *const __m128i);
    let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), _mm256_set1_epi32(hi as i32));
    let mask = _mm256_cmpgt_epi32(_mm256_set1_epi32(n as i32), lane);
    _mm256_maskstore_epi32(dst as *mut i32, mask, v32);
}

struct Ctx {
    isb: *mut u32,
    edges: *mut u32,
    ib: *const u8,
    bits: u32,
    lowmask: u32,
    p0: u32,
    level: u8, // 2 = full; 1 = classify but never patch; 0 = bitset build only (A pass plain)
    sink: *mut u32,
}

/// Fused fill of one constant-epoch segment of a literal A band.
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn fused_fill(c: &Ctx, dst: usize, src: *const u16, n: usize, hi: u32, pack: u32, pair_base: u32) {
    let d = c.edges.add(dst);
    if n >= 8 {
        let vhi = _mm256_set1_epi32(hi as i32);
        let vpack = _mm256_set1_epi32(pack as i32);
        let vmask31 = _mm256_set1_epi32(31);
        let vlow = _mm256_set1_epi32(c.lowmask as i32);
        let vff = _mm256_set1_epi32(0xFF);
        let vpb = _mm256_set1_epi32(pair_base as i32);
        let cnt = _mm_cvtsi32_si128(c.bits as i32);
        let zero = _mm256_setzero_si256();
        let limit = n - 8;
        let mut i = 0usize;
        loop {
            let v16 = _mm_loadu_si128(src.add(i) as *const __m128i);
            let v = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
            let plain = _mm256_or_si256(v, vpack);
            let idx = _mm256_srli_epi32::<5>(v);
            let w = _mm256_i32gather_epi32::<4>(c.isb as *const i32, idx);
            let sh = _mm256_sub_epi32(vmask31, _mm256_and_si256(v, vmask31));
            let t = _mm256_sllv_epi32(w, sh);
            let mut mk = _mm256_movemask_ps(_mm256_castsi256_ps(t));
            if c.level < 2 {
                *c.sink |= mk as u32;
                mk = 0;
            }
            if mk == 0 {
                _mm256_storeu_si256(d.add(i) as *mut __m256i, plain);
            } else {
                let mv = _mm256_srai_epi32::<31>(t);
                let g = _mm256_mask_i32gather_epi32::<4>(zero, c.edges as *const i32, v, mv);
                let target = _mm256_and_si256(g, vlow);
                let bv = _mm256_srl_epi32(g, cnt);
                let ibv = _mm256_and_si256(_mm256_i32gather_epi32::<1>(c.ib as *const i32, bv), vff);
                let pc = _mm256_add_epi32(vpb, ibv);
                let newv = _mm256_or_si256(target, _mm256_sll_epi32(pc, cnt));
                _mm256_storeu_si256(d.add(i) as *mut __m256i, _mm256_blendv_epi8(plain, newv, mv));
            }
            if i >= limit {
                break;
            }
            i += 8;
            if i > limit {
                i = limit;
            }
        }
    } else {
        for i in 0..n {
            let v = hi | (*src.add(i)) as u32;
            let bit = (*c.isb.add((v >> 5) as usize) >> (v & 31)) & 1;
            if bit != 0 {
                let g = *c.edges.add(v as usize);
                let bv = g >> c.bits;
                *d.add(i) = (g & c.lowmask) | ((pair_base + *c.ib.add(bv as usize) as u32) << c.bits);
            } else {
                *d.add(i) = v | pack;
            }
        }
    }
}

#[inline]
fn set_range(bits: &mut [u32], lo: usize, hi: usize) {
    // set bits [lo, hi)
    let (mut lw, hw) = (lo >> 5, (hi - 1) >> 5);
    let lm = !0u32 << (lo & 31);
    let hm = !0u32 >> (31 - ((hi - 1) & 31));
    if lw == hw {
        bits[lw] |= lm & hm;
    } else {
        bits[lw] |= lm;
        lw += 1;
        while lw < hw {
            bits[lw] = !0;
            lw += 1;
        }
        bits[hw] |= hm;
    }
}

/// Walk the bands of one byte bucket and fill, optionally via the fused path.
/// `mode`: 0 = plain fill; 1 = plain fill + set isB bits for literal bands; 2 = fused A path for literal bands.
#[target_feature(enable = "avx2")]
unsafe fn wire_bucket(p: &Prep, a: usize, edges: &mut [u32], isb: &mut [u32], mode: u8, c: &Ctx, tabs: &Tabs) {
    let bslice = &p.bands[p.cur[a]..p.cur[a + 1]];
    if bslice.is_empty() {
        return;
    }
    let ep = &p.ep[a];
    let mut q = p.qbase[a];
    let mut ep_i = 0usize;
    let mut ep_hi = 0u32;
    let mut next_ep = if ep_i < ep.len() { ep[ep_i] } else { usize::MAX };
    let pair_base_a = p.p0 + (tabs.ia[a] as u32) * 64;
    let optr = p.out.as_ptr();
    let eptr = edges.as_mut_ptr();
    let lane = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    for b in bslice {
        let span = b.span as usize;
        let dst = b.dst as usize;
        let pack = b.code << p.bits;
        let lit = b.code < 256;
        let fused = mode == 2 && lit && c.level >= 1;
        if q + span <= next_ep {
            if mode == 3 {
                fill_u16_masked(eptr.add(dst), optr.add(q), span, pack | ep_hi, lane);
            } else if fused {
                fused_fill(c, dst, optr.add(q), span, ep_hi, pack | 0, pair_base_a);
                // `pack | ep_hi` is applied to `plain` as v|pack where v already has hi
            } else {
                fill_u16(eptr.add(dst), optr.add(q), span, pack | ep_hi);
            }
            q += span;
        } else {
            let mut rem = span;
            let mut d = dst;
            while rem > 0 {
                while q >= next_ep {
                    ep_i += 1;
                    ep_hi = (ep_i as u32) << 16;
                    next_ep = if ep_i < ep.len() { ep[ep_i] } else { usize::MAX };
                }
                let take = rem.min(next_ep - q);
                if mode == 3 {
                    fill_u16_masked(eptr.add(d), optr.add(q), take, pack | ep_hi, lane);
                } else if fused {
                    fused_fill(c, d, optr.add(q), take, ep_hi, pack, pair_base_a);
                } else {
                    fill_u16(eptr.add(d), optr.add(q), take, pack | ep_hi);
                }
                q += take;
                d += take;
                rem -= take;
            }
        }
        if mode == 1 && lit {
            set_range(isb, dst, dst + span);
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn wire_base(p: &Prep, edges: &mut [u32], tabs: &Tabs, order_b_first: bool) {
    let c = Ctx { isb: std::ptr::null_mut(), edges: edges.as_mut_ptr(), ib: tabs.ib.as_ptr(), bits: p.bits, lowmask: (1u32 << p.bits) - 1, p0: p.p0, level: 2, sink: std::ptr::null_mut() };
    let mut dummy: [u32; 0] = [];
    if !order_b_first {
        for a in 0..256 {
            wire_bucket(p, a, edges, &mut dummy, 0, &c, tabs);
        }
    } else {
        for pass in [2u8, 0, 1] {
            for a in 0..256 {
                if tabs.side[a] == pass {
                    wire_bucket(p, a, edges, &mut dummy, 0, &c, tabs);
                }
            }
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn wire_masked(p: &Prep, edges: &mut [u32], tabs: &Tabs) {
    let c = Ctx { isb: std::ptr::null_mut(), edges: edges.as_mut_ptr(), ib: tabs.ib.as_ptr(), bits: p.bits, lowmask: (1u32 << p.bits) - 1, p0: p.p0, level: 2, sink: std::ptr::null_mut() };
    let mut dummy: [u32; 0] = [];
    for a in 0..256 {
        wire_bucket(p, a, edges, &mut dummy, 3, &c, tabs);
    }
}

#[target_feature(enable = "avx2")]
unsafe fn wire_fused(p: &Prep, edges: &mut [u32], isb: &mut Vec<u32>, tabs: &Tabs, start: usize, level: u8) {
    let mut sink = 0u32;
    let nwords = (p.m >> 5) + 2;
    isb.clear();
    isb.resize(nwords, 0);
    let c = Ctx { isb: isb.as_mut_ptr(), edges: edges.as_mut_ptr(), ib: tabs.ib.as_ptr(), bits: p.bits, lowmask: (1u32 << p.bits) - 1, p0: p.p0, level, sink: &mut sink };
    for a in 0..256 {
        if tabs.side[a] == 2 {
            wire_bucket(p, a, edges, isb, 1, &c, tabs);
        }
    }
    for a in 0..256 {
        if tabs.side[a] == 0 {
            wire_bucket(p, a, edges, isb, 0, &c, tabs);
        }
    }
    // the start row is never eliminated
    isb[start >> 5] &= !(1u32 << (start & 31));
    for a in 0..256 {
        if tabs.side[a] == 1 {
            wire_bucket(p, a, edges, isb, 2, &c, tabs);
        }
    }
}

// ------------------------------------------------------------------------------------------
// Verification
// ------------------------------------------------------------------------------------------

/// Returns (hops, eliminated rows) after checking the tour bytes against the unpatched tour.
fn verify(p: &Prep, edges: &[u32], tabs: &Tabs, pt: &(Vec<u8>, Vec<u8>), s: usize) -> (usize, usize) {
    let mask = (1u32 << p.bits) - 1;
    let m = p.m;
    let mut reference: Vec<u8> = Vec::new();
    let mut x = s;
    loop {
        reference.extend_from_slice(&p.wb[p.wo[x] as usize..p.wo[x + 1] as usize]);
        x = p.psi[x] as usize;
        if x == s {
            break;
        }
    }
    let mut got: Vec<u8> = Vec::with_capacity(reference.len());
    let mut y = s;
    let mut hops = 0usize;
    loop {
        let e = edges[y];
        let code = e >> p.bits;
        if code < 256 {
            got.push(code as u8);
        } else if code < p.p0 {
            got.extend_from_slice(&p.nonlit[(code - 256) as usize]);
        } else {
            let l = pt.1[code as usize] as usize;
            assert_eq!(l, 2);
            got.extend_from_slice(&pt.0[code as usize * 16..code as usize * 16 + l]);
            let id = code - p.p0;
            assert_eq!(pt.0[code as usize * 16], tabs.a_list[(id / 64) as usize]);
        }
        y = (e & mask) as usize;
        hops += 1;
        if y == s {
            break;
        }
        assert!(hops <= m, "tour longer than m");
    }
    assert!(got == reference, "TOUR BYTES DIFFER");
    let mut elim = 0usize;
    for k in 0..m {
        if (edges[k] >> p.bits) >= p.p0 {
            elim += 1;
        }
    }
    assert_eq!(hops + elim, m, "hops + eliminated != m");
    (hops, elim)
}

/// Word composition: the pair words for code p0 + ia*64 + ib, a static 4096-entry template copied
/// beside the block's inline table (16 B word + 1 B length per entry), so spelling sees ordinary
/// inline codes. Cost is one 69 KB copy per block.
struct PairTable {
    words: Vec<u8>, // 4096 * 16
    lens: Vec<u8>,  // 4096
}

impl PairTable {
    fn template(tabs: &Tabs) -> PairTable {
        let mut words = vec![0u8; 4096 * 16];
        let lens = vec![2u8; 4096];
        for ia in 0..tabs.a_list.len() {
            for ib in 0..tabs.b_list.len() {
                let e = (ia * 64 + ib) * 16;
                words[e] = tabs.a_list[ia];
                words[e + 1] = tabs.b_list[ib];
            }
        }
        PairTable { words, lens }
    }
}

#[inline(never)]
fn build_pair_table(p: &Prep, t: &PairTable, words: &mut [u8], lens: &mut [u8]) {
    let o = p.p0 as usize;
    words[o * 16..(o + 4096) * 16].copy_from_slice(&t.words);
    lens[o..o + 4096].copy_from_slice(&t.lens);
}

/// Replay the fused kernel's memory accesses through an i9-10900K-sized L2 (256 KiB, 4-way, 64 B lines)
/// and L1d (32 KiB, 8-way) and count the misses of the edges[v] gather. Streams: queue slice reads,
/// edge writes, isB reads and range fills, and the gathers themselves.
fn l2_replay(p: &Prep, tabs: &Tabs, s: usize, l1: &mut SetAssocLru<64, 8>, l2: &mut SetAssocLru<1024, 4>) -> (u64, u64, u64) {
    l1.reset();
    l2.reset();
    let bits = p.bits;
    let (mut gathers, mut g_l1_miss, mut g_l2_miss) = (0u64, 0u64, 0u64);
    let mut touch = |line: u32, l1: &mut SetAssocLru<64, 8>, l2: &mut SetAssocLru<1024, 4>| -> (bool, bool) {
        let h1 = l1.access(line);
        let h2 = if h1 { true } else { l2.access(line) };
        if h1 { l2.access(line); }
        (h1, h2)
    };
    const QB: u32 = 1 << 26;
    const BB: u32 = 1 << 27;
    for pass in [2u8, 0, 1] {
        for a in 0..256 {
            if tabs.side[a] != pass { continue; }
            let bs = &p.bands[p.cur[a]..p.cur[a + 1]];
            let mut q = p.qbase[a];
            for b in bs {
                let (dst, span) = (b.dst as usize, b.span as usize);
                // queue stream
                let (q0, q1) = (q >> 5, (q + span - 1) >> 5);
                for l in q0..=q1 { touch(QB + l as u32, l1, l2); }
                if pass == 1 && b.code < 256 {
                    for i in 0..span {
                        let v = (p.expect_target(q + i, dst, i)) as usize;
                        // bitset read
                        touch(BB + (v >> 9) as u32, l1, l2);
                        let (cv, _) = (p.expect[v] >> bits, 0);
                        if cv < 256 && tabs.side[cv as usize] == 2 && v != s && tabs.side[a] == 1 {
                            gathers += 1;
                            let (h1, h2) = touch((v >> 4) as u32, l1, l2);
                            if !h1 { g_l1_miss += 1; }
                            if !h2 { g_l2_miss += 1; }
                        }
                    }
                }
                let (d0, d1) = (dst >> 4, (dst + span - 1) >> 4);
                for l in d0..=d1 { touch(l as u32, l1, l2); }
                q += span;
            }
        }
    }
    (gathers, g_l1_miss, g_l2_miss)
}

/// The codes in tour order (what the chase hands to spelling) from packed edges.
fn tour_codes(p: &Prep, edges: &[u32], s: usize) -> Vec<u16> {
    let mask = (1u32 << p.bits) - 1;
    let mut v = Vec::with_capacity(p.m);
    let mut y = s;
    loop {
        let e = edges[y];
        v.push((e >> p.bits) as u16);
        y = (e & mask) as usize;
        if y == s {
            break;
        }
    }
    v
}

const LONGW: u8 = 0xFF;

/// Slots and widths indexed by code, as production spelling reads them (16-byte inline slot, one
/// width byte, 0xFF for words past 16 bytes). Pair codes are ordinary 2-byte inline entries.
fn spell_tables(p: &Prep, tabs: &Tabs, with_pairs: bool) -> (Vec<[u8; 16]>, Vec<u8>) {
    let n = if with_pairs { p.p0 as usize + 4096 } else { p.p0 as usize };
    let mut slots = vec![[0u8; 16]; n];
    let mut widths = vec![0u8; n];
    for c in 0..256 {
        slots[c][0] = c as u8;
        widths[c] = 1;
    }
    for (i, w) in p.nonlit.iter().enumerate() {
        let c = 256 + i;
        if w.len() <= 16 {
            slots[c][..w.len()].copy_from_slice(w);
            widths[c] = w.len() as u8;
        } else {
            widths[c] = LONGW;
        }
    }
    if with_pairs {
        for ia in 0..tabs.a_list.len() {
            for ib in 0..tabs.b_list.len() {
                let c = p.p0 as usize + ia * 64 + ib;
                slots[c][0] = tabs.a_list[ia];
                slots[c][1] = tabs.b_list[ib];
                widths[c] = 2;
            }
        }
    }
    (slots, widths)
}

/// Replica of the production spelling loop (`spell_literal_prefix_avx2` + the 2x-unrolled generic
/// step): four literal codes copy as a packed u32; otherwise a pair of codes spells through the
/// 16-byte inline slots, long words by memcpy. Not production code: same instruction shape.
#[inline(never)]
fn spell_replica(fast: bool, page: &[u16], slots: &[[u8; 16]], widths: &[u8], nonlit: &[Vec<u8>], out: &mut [u8]) -> usize {
    let mut d = 0usize;
    let mut i = 0usize;
    let n = page.len();
    unsafe {
        let pp = page.as_ptr();
        let op = out.as_mut_ptr();
        while i + 4 <= n {
            let q = (pp.add(i) as *const u64).read_unaligned();
            if fast && (q & 0xFF00_FF00_FF00_FF00) == 0 {
                let a = q | (q >> 8);
                let packed = (a as u16 as u32) | (((a >> 32) as u16 as u32) << 16);
                (op.add(d) as *mut u32).write_unaligned(packed);
                d += 4;
                i += 4;
                continue;
            }
            let w0 = *pp.add(i) as usize;
            let w1 = *pp.add(i + 1) as usize;
            let (l0, l1) = (*widths.get_unchecked(w0), *widths.get_unchecked(w1));
            if ((l0 | l1) & 0x80) == 0 {
                std::ptr::copy_nonoverlapping(slots.as_ptr().add(w0) as *const u8, op.add(d), 16);
                d += l0 as usize;
                std::ptr::copy_nonoverlapping(slots.as_ptr().add(w1) as *const u8, op.add(d), 16);
                d += l1 as usize;
            } else {
                for k in 0..2 {
                    let w = *pp.add(i + k) as usize;
                    let l = *widths.get_unchecked(w);
                    if l == LONGW {
                        let b = &nonlit[w - 256];
                        std::ptr::copy_nonoverlapping(b.as_ptr(), op.add(d), b.len());
                        d += b.len();
                    } else {
                        std::ptr::copy_nonoverlapping(slots.as_ptr().add(w) as *const u8, op.add(d), 16);
                        d += l as usize;
                    }
                }
            }
            i += 2;
        }
        while i < n {
            let w = *pp.add(i) as usize;
            let l = *widths.get_unchecked(w);
            if l == LONGW {
                let b = &nonlit[w - 256];
                std::ptr::copy_nonoverlapping(b.as_ptr(), op.add(d), b.len());
                d += b.len();
            } else {
                std::ptr::copy_nonoverlapping(slots.as_ptr().add(w) as *const u8, op.add(d), 16);
                d += l as usize;
            }
            i += 1;
        }
    }
    d
}

/// Floor kernel: per bucket, one contiguous widen+OR of the whole queue slice into the bucket's
/// source range (epoch segments only). Wrong placement, same bytes moved sequentially: a lower
/// bound on the row traffic of any layout that needs no per-band dispatch.
#[target_feature(enable = "avx2")]
unsafe fn wire_floor(p: &Prep, edges: &mut [u32]) {
    let mut k0 = 0usize;
    for a in 0..256 {
        let bs = &p.bands[p.cur[a]..p.cur[a + 1]];
        if bs.is_empty() { continue; }
        let n: usize = bs.iter().map(|b| b.span as usize).sum();
        let q = p.qbase[a];
        let mut done = 0usize;
        let mut ei = 0usize;
        let mut hi = 0u32;
        while done < n {
            let next = if ei < p.ep[a].len() { p.ep[a][ei] - q } else { usize::MAX };
            let take = (n - done).min(next.saturating_sub(done).max(if next <= done { 0 } else { 1 })).min(n - done);
            if next <= done { ei += 1; hi = (ei as u32) << 16; continue; }
            let take = take.min(next - done);
            fill_u16(edges.as_mut_ptr().add(k0 + done), p.out.as_ptr().add(q + done), take, hi | ((a as u32) << p.bits));
            done += take;
        }
        k0 += n;
    }
}

/// Band-walk skeleton: reads every band and does the cursor/epoch dispatch of production wiring,
/// stores nothing (a black_box on the running sum keeps the loads).
fn wire_loop_only(p: &Prep) -> u64 {
    let mut acc = 0u64;
    for a in 0..256 {
        let bs = &p.bands[p.cur[a]..p.cur[a + 1]];
        let mut q = p.qbase[a];
        let mut ei = 0usize;
        let mut next_ep = if !p.ep[a].is_empty() { p.ep[a][0] } else { usize::MAX };
        for b in bs {
            let span = b.span as usize;
            if q + span <= next_ep {
                acc += (b.dst as u64) ^ (q as u64) ^ (b.code as u64);
                q += span;
            } else {
                let mut rem = span;
                while rem > 0 {
                    while q >= next_ep {
                        ei += 1;
                        next_ep = if ei < p.ep[a].len() { p.ep[a][ei] } else { usize::MAX };
                    }
                    let take = rem.min(next_ep - q);
                    acc += (take as u64) ^ (q as u64);
                    q += take;
                    rem -= take;
                }
            }
        }
    }
    acc
}

/// Per-block timing (min of reps) of production-shape wiring, the floor and the loop skeleton,
/// then a two-parameter fit t = a*m + b*bands over blocks.
fn ceiling_report(ps: &[Prep], tabs: &Tabs, reps: usize) {
    let mut edges: Vec<u32> = Vec::new();
    let (mut sm, mut sb, mut smm, mut sbb, mut smb) = (0f64, 0f64, 0f64, 0f64, 0f64);
    let (mut sy, mut smy, mut sby) = (0f64, 0f64, 0f64);
    let (mut tb_tot, mut tf_tot, mut tl_tot, mut m_tot, mut b_tot, mut tk_tot) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    for p in ps {
        edges.clear();
        edges.resize(p.m, 0);
        let (mut b0, mut f0, mut l0, mut k0m) = (f64::MAX, f64::MAX, f64::MAX, f64::MAX);
        unsafe { wire_masked(p, &mut edges, tabs) };
        assert!(edges == p.expect, "masked-tail wiring differs from ground truth");
        for r in 0..reps {
            for arm in 0..4 {
                let arm = (arm + r) % 4;
                let t0 = std::time::Instant::now();
                match arm {
                    0 => unsafe { wire_base(p, &mut edges, tabs, false) },
                    1 => unsafe { wire_floor(p, &mut edges) },
                    3 => unsafe { wire_masked(p, &mut edges, tabs) },
                    _ => { std::hint::black_box(wire_loop_only(p)); }
                }
                let ns = t0.elapsed().as_secs_f64() * 1e9;
                match arm { 0 => b0 = b0.min(ns), 1 => f0 = f0.min(ns), 3 => k0m = k0m.min(ns), _ => l0 = l0.min(ns) }
            }
        }
        let (m, nb) = (p.m as f64, p.bands.len() as f64);
        sm += m; sb += nb; smm += m * m; sbb += nb * nb; smb += m * nb; sy += b0; smy += m * b0; sby += nb * b0;
        tb_tot += b0; tf_tot += f0; tl_tot += l0; tk_tot += k0m; m_tot += m; b_tot += nb;
    }
    // normal equations for t = a m + b nb (no intercept)
    let det = smm * sbb - smb * smb;
    let a = (smy * sbb - sby * smb) / det;
    let b = (smm * sby - smb * smy) / det;
    println!("ceiling: replica wiring {:.4} ns/row ({:.0} bands/block); floor (one contiguous widen per bucket) {:.4} ns/row; band-walk skeleton alone {:.4} ns/row; fit t = {:.4} ns/row*m + {:.2} ns/band*bands", tb_tot / m_tot, b_tot / ps.len() as f64, tf_tot / m_tot, tl_tot / m_tot, a, b);
    println!("  masked branch-free short-band tail (span <= 8 in one masked store; exact on this corpus): {:.4} ns/row = {:.3}x replica wiring ({:.2} ms wall at 0.453 ns/row, i9-anchored)", tk_tot / m_tot, tk_tot / tb_tot, (1.0 - tk_tot / tb_tot) * 0.453 * 11.05);
    let share_band = b * b_tot / tb_tot;
    println!("  band-term share of replica wiring {:.1}%, floor/replica {:.3}, removable if all dispatch were free {:.1}% of wiring = {:.2} ms wall at wiring 0.453 ns/row (5.0 ms)", 100.0 * share_band, tf_tot / tb_tot, 100.0 * (1.0 - tf_tot / tb_tot), (1.0 - tf_tot / tb_tot) * 0.453 * 11.05);
    let prod_bands = 3553.0 * ps.len() as f64;
    let est = (a * m_tot + b * prod_bands) / m_tot;
    println!("  with production's 3,553 bands/block the fitted replica cost is {:.4} ns/row; band share {:.1}%", est, 100.0 * b * prod_bands / (a * m_tot + b * prod_bands));
}

/// Monotone is not contiguous: for source-adjacent literal rows of one bucket, how often does the
/// target rank advance by exactly one (the band continues), and what fills the skips?
fn skip_census(ps: &[Prep]) {
    let (mut pairs, mut cont, mut skip) = (0u64, 0u64, 0u64);
    let mut skip_hist = [0u64; 8]; // log2 of skip length (rank distance - 1)
    let mut skip_total = 0u64;
    let (mut lit_lit_desc, mut mixed_adj, mut nonlit_nonlit) = (0u64, 0u64, 0u64);
    for p in ps {
        let mut k0 = 0usize;
        while k0 < p.m {
            // bucket = maximal run of rows sharing the same first byte: reuse band cursors via code/dst order
            let a_of = |k: usize| -> usize { (0..256).find(|&a| false && a == k).unwrap_or(0) };
            let _ = a_of;
            break;
        }
        // rank within bucket from sorted psi, buckets recovered from the per-bucket band lists
        for a in 0..256 {
            let bs = &p.bands[p.cur[a]..p.cur[a + 1]];
            if bs.is_empty() { continue; }
            let (lo, hi) = (bs.iter().map(|b| b.dst).min().unwrap() as usize, bs.iter().map(|b| b.dst + b.span).max().unwrap() as usize);
            let mut rk: Vec<(u32, u32)> = (lo..hi).map(|k| (p.psi[k], k as u32)).collect();
            rk.sort_unstable();
            let mut rank = vec![0u32; hi - lo];
            for (r, &(_, k)) in rk.iter().enumerate() { rank[k as usize - lo] = r as u32; }
            for k in lo + 1..hi {
                let (c0, c1) = (p.expect[k - 1] >> p.bits, p.expect[k] >> p.bits);
                let (l0, l1) = (c0 < 256, c1 < 256);
                if l0 && l1 {
                    pairs += 1;
                    let d = rank[k - lo] as i64 - rank[k - 1 - lo] as i64;
                    if d == 1 { cont += 1 } else if d > 1 {
                        skip += 1;
                        let g = (d - 1) as u64;
                        skip_total += g;
                        skip_hist[(63 - g.leading_zeros()).min(7) as usize] += 1;
                    } else { lit_lit_desc += 1; }
                } else if l0 != l1 { mixed_adj += 1; } else { nonlit_nonlit += 1; }
            }
        }
    }
    println!("skip census: source-adjacent literal pairs {}: continue (rank +1) {:.1}%, skip forward {:.1}% (mean skip {:.1} ranks), descents {} (theorem: 0); adjacent mixed pairs {}, non-literal pairs {}", pairs, 100.0 * cont as f64 / pairs as f64, 100.0 * skip as f64 / pairs as f64, skip_total as f64 / skip.max(1) as f64, lit_lit_desc, mixed_adj, nonlit_nonlit);
    print!("  skip length histogram (ranks skipped, log2 buckets):");
    for i in 0..8 { print!(" [{}+:{:.1}%]", 1u32 << i, 100.0 * skip_hist[i] as f64 / skip.max(1) as f64); }
    println!();
}

/// Reconcile band definitions against the shipped build's per-block log (`BANDLOG` = TSV written
/// by an instrumented build of the 0.5.35 sources: m, nodes, bands, lit bands, lit rows, nonlit
/// bands, nonlit rows, route, log2 span histograms). Candidate definitions, per block:
///   R  : replica (bucket = F byte of the source, break at code change or non-consecutive F-bucket rank)
///   D1 : bucket = last byte of the word (= L byte of the target); break at code change, bucket change,
///        or non-consecutive integer target
///   D2 : as D1 but the target must be the next retained row of that L byte (queue-rank consecutive)
///   D3 : D1 but equal-content words merge only inside one node: approximated by also breaking when
///        the target run is not contiguous in the source order (same as D1; kept for the table)
fn band_defs(ps: &[Prep], log_path: &str) {
    let text = std::fs::read_to_string(log_path).expect("BANDLOG");
    let log: Vec<Vec<u64>> = text.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    assert_eq!(log.len(), ps.len(), "block count differs from shipped log");
    let names = ["R (F-bucket, rank-consecutive)", "D1 (L-bucket, integer-consecutive target)", "D2 (L-bucket, queue-rank-consecutive)"];
    let mut tot = [[0u64; 4]; 3]; // bands, lit bands, lit rows, nonlit bands
    let (mut ptot, mut plit, mut plr, mut pnl) = (0u64, 0u64, 0u64, 0u64);
    let mut exact = [0usize; 3];
    let mut rel = [0f64; 3];
    for (p, row) in ps.iter().zip(log.iter()) {
        assert_eq!(p.m as u64, row[0], "block m differs");
        let m = p.m;
        let code = |k: usize| p.expect[k] >> p.bits;
        let lb: Vec<u8> = (0..m).map(|k| p.wb[p.wo[k + 1] as usize - 1]).collect();
        // rank of each retained row among retained rows with the same L byte
        let mut tgt_lb = vec![0u8; m];
        for k in 0..m { tgt_lb[p.psi[k] as usize] = lb[k]; }
        let mut cnt = [0u32; 256];
        let mut rank_l = vec![0u32; m];
        for v in 0..m { let a = tgt_lb[v] as usize; rank_l[v] = cnt[a]; cnt[a] += 1; }
        let mut r_start = vec![false; m];
        for b in &p.bands { r_start[b.dst as usize] = true; }
        let mut c = [[0u64; 4]; 3];
        for k in 0..m {
            let r_split = r_start[k];
            let d1_split = k == 0 || code(k) != code(k - 1) || lb[k] != lb[k - 1] || p.psi[k] != p.psi[k - 1] + 1;
            let d2_split = k == 0 || code(k) != code(k - 1) || lb[k] != lb[k - 1] || rank_l[p.psi[k] as usize] != rank_l[p.psi[k - 1] as usize] + 1;
            for (i, s) in [r_split, d1_split, d2_split].into_iter().enumerate() {
                if s { c[i][0] += 1; if code(k) < 256 { c[i][1] += 1; } else { c[i][3] += 1; } }
                if code(k) < 256 { c[i][2] += 1; }
            }
        }
        for i in 0..3 {
            for j in 0..4 { tot[i][j] += c[i][j]; }
            if c[i][0] == row[2] { exact[i] += 1; }
            rel[i] += (c[i][0] as f64 - row[2] as f64).abs() / row[2] as f64;
        }
        ptot += row[2]; plit += row[3]; plr += row[4]; pnl += row[5];
    }
    let n = ps.len() as f64;
    println!("band definitions against the shipped 0.5.35 log ({} blocks): production {:.1} bands/block ({:.1} literal, {:.1} non-literal, literal rows {:.1}%)", ps.len(), ptot as f64 / n, plit as f64 / n, pnl as f64 / n, 100.0 * plr as f64 / ps.iter().map(|p| p.m as f64).sum::<f64>());
    for i in 0..3 {
        println!("  {:44}: {:.1} bands/block ({:.1} literal, {:.1} non-literal); exact per-block match {}/{}; mean |rel err| {:.3}", names[i], tot[i][0] as f64 / n, tot[i][1] as f64 / n, tot[i][3] as f64 / n, exact[i], ps.len(), rel[i] / n);
    }
}

impl Prep {
}

/// Band census: what the production band loop actually iterates.
fn band_census(ps: &[Prep]) {
    let (mut nb, mut nlit, mut rows_lit, mut rows, mut nbk) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut hist = [0u64; 12]; // log2 span buckets
    let mut hist_rows = [0u64; 12];
    // adjacency in dst order: bands sorted by dst; counts of runs of literal bands that are dst-adjacent
    let (mut lit_dst_adj, mut lit_runs, mut nonlit_bands, mut nonlit_runs) = (0u64, 0u64, 0u64, 0u64);
    let (mut seg_epochs, mut same_code_adj) = (0u64, 0u64);
    for p in ps {
        for a in 0..256 {
            let bs = &p.bands[p.cur[a]..p.cur[a + 1]];
            if bs.is_empty() { continue; }
            nbk += 1;
            seg_epochs += 1 + p.ep[a].len() as u64;
            // dst order
            let mut v: Vec<&Band> = bs.iter().collect();
            v.sort_by_key(|b| b.dst);
            let mut prev_lit = false;
            for (i, b) in v.iter().enumerate() {
                let lit = b.code < 256;
                if lit { nlit += 1; rows_lit += b.span as u64; } else { nonlit_bands += 1; }
                if i > 0 {
                    if v[i - 1].code == b.code && v[i - 1].dst + v[i - 1].span == b.dst { same_code_adj += 1; }
                    if lit && !prev_lit { lit_runs += 1; }
                    if !lit && prev_lit { nonlit_runs += 1; }
                    if lit && prev_lit { lit_dst_adj += 1; }
                } else if lit { lit_runs += 1; } else { nonlit_runs += 1; }
                prev_lit = lit;
            }
            for b in bs {
                let l = (31 - b.span.leading_zeros()).min(11) as usize;
                hist[l] += 1;
                hist_rows[l] += b.span as u64;
                rows += b.span as u64;
            }
        }
        nb += p.bands.len() as u64;
    }
    for p in ps.iter().take(3) {
        let nl = p.bands.iter().filter(|b| b.code < 256).count();
        println!("  block m={} replica bands={} literal={} nonliteral={} distinct nonlit words={}", p.m, p.bands.len(), nl, p.bands.len() - nl, p.nonlit.len());
    }
    let np = ps.len() as f64;
    println!("band census over {} blocks: bands/block {:.0} (production reports ~3,553), literal bands {:.1}% carrying {:.1}% of rows, active buckets/block {:.1}, epoch segments/block {:.1}", ps.len(), nb as f64 / np, 100.0 * nlit as f64 / nb as f64, 100.0 * rows_lit as f64 / rows as f64, nbk as f64 / np, seg_epochs as f64 / np);
    println!("  in dst order inside a bucket: literal runs {:.0}/block, non-literal runs {:.0}/block, literal-literal adjacent {:.0}/block, equal-code dst-adjacent {:.0}/block", lit_runs as f64 / np, nonlit_runs as f64 / np, lit_dst_adj as f64 / np, same_code_adj as f64 / np);
    print!("  span histogram (bands share / rows share by log2 span):");
    for i in 0..12 { print!(" [{}+:{:.1}%/{:.1}%]", 1u32 << i, 100.0 * hist[i] as f64 / nb as f64, 100.0 * hist_rows[i] as f64 / rows as f64); }
    println!();
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let corpus_path = a.get(1).cloned().unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let mode = a.get(2).cloned().unwrap_or_else(|| "wikidata".into());
    let rounds: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
    let stride: usize = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    assert!(is_x86_feature_detected!("avx2"));
    let tabs = Tabs::load(Path::new("research/explorations/psi-closure-decay/partition-frozen.tsv"));
    let is_open = if mode == "wikidata" { load_open_block_ids(Path::new("research/cost-map/results/block-costs.tsv")) } else { vec![] };
    let data = std::fs::read(&corpus_path).expect("read corpus");
    let kern = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut ll, mut counts) = (Vec::new(), Vec::new(), [0u32; 256]);
    let (mut idx, mut seen_blocks, mut skipped) = (0usize, 0usize, 0usize);
    let mut timed: Vec<Prep> = Vec::new();
    let (mut tot_m, mut tot_elim, mut nblk, mut overflow_blocks, mut starts) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut isb: Vec<u32> = Vec::new();
    let mut edges: Vec<u32> = Vec::new();
    let ptab = PairTable::template(&tabs);
    let mut pt_words = vec![0u8; (1 << 15) * 16 + 4096 * 16];
    let mut pt_lens = vec![0u8; (1 << 15) + 4096];
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, kern).unwrap();
        let take = if mode == "wikidata" { idx < is_open.len() && is_open[idx] } else { true };
        if take {
            let bd = BlockData { _idx: idx, l: ll.clone(), counts, n: ll.len(), p: b.orig_ptr };
            let p = prep_block(&bd);
            if mode != "wikidata" && (p.m * 4 > bd.n) {
                skipped += 1; // not Open-shaped (n/m < 4)
            } else {
                seen_blocks += 1;
                edges.clear();
                edges.resize(p.m, 0);
                unsafe { wire_base(&p, &mut edges, &tabs, false) };
                assert!(edges == p.expect, "baseline replica differs from ground truth");
                nblk += 1;
                tot_m += p.m as u64;
                if !p.fits {
                    overflow_blocks += 1;
                } else {
                    for &s in &[0usize, p.m / 2, p.m - 1] {
                        edges.iter_mut().for_each(|e| *e = 0);
                        build_pair_table(&p, &ptab, &mut pt_words, &mut pt_lens);
                        unsafe { wire_fused(&p, &mut edges, &mut isb, &tabs, s, 2) };
                        let (_h, e) = verify(&p, &edges, &tabs, &(pt_words.clone(), pt_lens.clone()), s);
                        if s == 0 {
                            tot_elim += e as u64;
                        }
                        starts += 1;
                    }
                }
                if seen_blocks % stride == 0 {
                    timed.push(p);
                }
            }
        }
        idx += 1;
        syms = b.syms;
    }
    println!(
        "corpus={} mode={} blocks_checked={} (skipped non-Open-shaped={}) m={} eliminated={} reduction={:.2}% pair-code-overflow blocks (fall back to unpatched wiring)={} exact tours verified={} (3 start rows each)",
        corpus_path, mode, nblk, skipped, tot_m, tot_elim, 100.0 * tot_elim as f64 / tot_m as f64, overflow_blocks, starts
    );
    // timing
    let tm: u64 = timed.iter().map(|p| p.m as u64).sum();
    let maxm = timed.iter().map(|p| p.m).max().unwrap();
    edges.clear();
    edges.resize(maxm, 0);
    let mut tb = vec![]; let mut tbb = vec![]; let mut tf = vec![]; let mut tl1 = vec![]; let mut tl0 = vec![];
    for r in 0..rounds {
        let order: [u8; 5] = match r % 5 { 0 => [0, 1, 2, 3, 4], 1 => [1, 2, 3, 4, 0], 2 => [2, 3, 4, 0, 1], 3 => [3, 4, 0, 1, 2], _ => [4, 0, 1, 2, 3] };
        for &arm in &order {
            let t0 = Instant::now();
            for p in &timed {
                let e = &mut edges[..p.m];
                unsafe {
                    match arm {
                        0 => wire_base(p, e, &tabs, false),
                        1 => wire_base(p, e, &tabs, true),
                        _ => { let level = match arm { 2 => 2u8, 3 => 1, _ => 0 }; if p.fits { build_pair_table(p, &ptab, &mut pt_words, &mut pt_lens); wire_fused(p, e, &mut isb, &tabs, 0, level) } else { wire_base(p, e, &tabs, false) } }
                    }
                }
                std::hint::black_box(e[0]);
            }
            let ns = t0.elapsed().as_nanos() as f64 / tm as f64;
            match arm { 0 => tb.push(ns), 1 => tbb.push(ns), 2 => tf.push(ns), 3 => tl1.push(ns), _ => tl0.push(ns) }
        }
    }
    let (b0, b1, f) = (median(tb.clone()), median(tbb.clone()), median(tf.clone()));
    let paired: Vec<f64> = tb.iter().zip(tf.iter()).map(|(x, y)| (y - x) / x).collect();
    let paired_b: Vec<f64> = tb.iter().zip(tbb.iter()).map(|(x, y)| (y - x) / x).collect();
    println!("paired per-round incremental ratio fused vs replica wiring: median={:.3} min={:.3} max={:.3} (order effect alone median {:.3})", median(paired.clone()), paired.iter().cloned().fold(f64::MAX, f64::min), paired.iter().cloned().fold(f64::MIN, f64::max), median(paired_b));
    {
        let mut l1 = SetAssocLru::<64, 8>::new();
        let mut l2 = SetAssocLru::<1024, 4>::new();
        let (mut g, mut m1, mut m2, mut rows) = (0u64, 0u64, 0u64, 0u64);
        for p in &timed {
            if !p.fits { continue; }
            let (a, b, c) = l2_replay(p, &tabs, 0, &mut l1, &mut l2);
            g += a; m1 += b; m2 += c; rows += p.m as u64;
        }
        println!("i9-sized cache replay of the fused edges[v] gathers: {} gathers ({:.4}/row), L1 misses {} ({:.1}%), L2 (256 KiB) misses {} = {:.4} per retained row ({:.1}% of gathers)",
            g, g as f64 / rows as f64, m1, 100.0 * m1 as f64 / g as f64, m2, m2 as f64 / rows as f64, 100.0 * m2 as f64 / g as f64);
    }
    {
        // consumer side: spell the unpatched tour and the patched tour (start row 0), same bytes.
        struct Sp { a_page: Vec<u16>, b_page: Vec<u16>, a_slots: Vec<[u8; 16]>, a_w: Vec<u8>, b_slots: Vec<[u8; 16]>, b_w: Vec<u8>, bytes: usize }
        let mut sps: Vec<(usize, Sp)> = Vec::new();
        let mut e2 = Vec::new();
        for (bi, p) in timed.iter().enumerate() {
            if !p.fits { continue; }
            let a_page = tour_codes(p, &p.expect, 0);
            e2.clear();
            e2.resize(p.m, 0);
            unsafe { wire_fused(p, &mut e2, &mut isb, &tabs, 0, 2) };
            let b_page = tour_codes(p, &e2, 0);
            let (a_slots, a_w) = spell_tables(p, &tabs, false);
            let (b_slots, b_w) = spell_tables(p, &tabs, true);
            let bytes: usize = a_page.iter().map(|&c| if (c as usize) < 256 { 1 } else { p.nonlit[c as usize - 256].len() }).sum();
            let mut o1 = vec![0u8; bytes + 64];
            let mut o2 = vec![0u8; bytes + 64];
            let d1 = spell_replica(true, &a_page, &a_slots, &a_w, &p.nonlit, &mut o1);
            let d2 = spell_replica(true, &b_page, &b_slots, &b_w, &p.nonlit, &mut o2);
            assert_eq!(d1, bytes);
            assert!(d1 == d2 && o1[..d1] == o2[..d2], "spelled bytes differ between patched and unpatched tours");
            sps.push((bi, Sp { a_page, b_page, a_slots, a_w, b_slots, b_w, bytes }));
        }
        let rows: usize = sps.iter().map(|(bi, _)| timed[*bi].m).sum();
        let (ra, rb): (usize, usize) = (sps.iter().map(|(_, s)| s.a_page.len()).sum(), sps.iter().map(|(_, s)| s.b_page.len()).sum());
        let (lit4_a, lit4_b) = {
            let f = |pg: &Vec<u16>| pg.chunks_exact(4).filter(|c| c.iter().all(|&x| x < 256)).count() as f64 * 4.0 / pg.len().max(1) as f64;
            (sps.iter().map(|(_, s)| f(&s.a_page) * s.a_page.len() as f64).sum::<f64>() / ra as f64, sps.iter().map(|(_, s)| f(&s.b_page) * s.b_page.len() as f64).sum::<f64>() / rb as f64)
        };
        let mut obuf = vec![0u8; sps.iter().map(|(_, s)| s.bytes).max().unwrap_or(0) + 64];
        let (mut sa, mut sb, mut sa_nf, mut sb_nf) = (vec![], vec![], vec![], vec![]);
        for r in 0..rounds.max(5) {
            for arm in 0..4 {
                let arm = (arm + r) % 4;
                let fast = arm < 2;
                let arm = arm % 2;
                let t0 = std::time::Instant::now();
                let mut chk = 0usize;
                for (bi, s) in &sps {
                    let nl = &timed[*bi].nonlit;
                    chk += if arm == 0 { spell_replica(fast, &s.a_page, &s.a_slots, &s.a_w, nl, &mut obuf) } else { spell_replica(fast, &s.b_page, &s.b_slots, &s.b_w, nl, &mut obuf) };
                }
                std::hint::black_box(chk);
                let ns = t0.elapsed().as_secs_f64() * 1e9 / rows as f64;
                match (fast, arm) { (true, 0) => sa.push(ns), (true, _) => sb.push(ns), (false, 0) => sa_nf.push(ns), _ => sb_nf.push(ns) }
            }
        }
        let (na, nb) = (median(sa_nf), median(sb_nf));
        println!("spelling replica, PRODUCTION-DEFAULT generic pair loop (spell-literal-prefix is never default): ns per ORIGINAL retained row unpatched {:.4}, patched {:.4}, delta {:+.4} ({:+.1}%)", na, nb, nb - na, 100.0 * (nb / na - 1.0));
        println!("spelling replica with the non-default 4-literal fast path (spell-literal-prefix): codes spelled unpatched {} patched {} ({:.2}% fewer); 4-literal fast-path coverage {:.1}% -> {:.1}% of codes; ns per ORIGINAL retained row: unpatched {:.4}, patched {:.4}, delta {:+.4} ({:+.1}%)", ra, rb, 100.0 * (1.0 - rb as f64 / ra as f64), 100.0 * lit4_a, 100.0 * lit4_b, median(sa.clone()), median(sb.clone()), median(sb.clone()) - median(sa.clone()), 100.0 * (median(sb.clone()) / median(sa.clone()) - 1.0));
    }
    band_census(&timed);
    if let Ok(pth) = std::env::var("BANDLOG") { band_defs(&timed, &pth); }
    if std::env::var("SKIP").is_ok() { skip_census(&timed); }
    if std::env::var("CEILING").is_ok() { ceiling_report(&timed, &tabs, 7); }
    println!("timed blocks={} rows={} rounds={}", timed.len(), tm, rounds);
    println!("ns per retained row (median of rounds): replica wiring A-order={:.4}  B-first order={:.4}  fused={:.4}", b0, b1, f);
    println!("rounds base  : {:?}", tb.iter().map(|x| (x * 1000.0).round() / 1000.0).collect::<Vec<_>>());
    println!("rounds baseB : {:?}", tbb.iter().map(|x| (x * 1000.0).round() / 1000.0).collect::<Vec<_>>());
    println!("rounds fused : {:?}", tf.iter().map(|x| (x * 1000.0).round() / 1000.0).collect::<Vec<_>>());
    let incr_vm = f - b0;
    println!("incremental over replica wiring: {:.4} ns/row on this VM = {:.3} x baseline (order effect {:+.4}, patch work {:+.4})", incr_vm, incr_vm / b0, b1 - b0, f - b1);
    let pair = |x: &Vec<f64>| median(tb.iter().zip(x.iter()).map(|(a, b)| (b - a) / a).collect());
    println!("ablation (paired median increment over replica wiring, fraction of baseline): B-first order + bitset build only (incl. pair-table-free) = {:.3}; + 8-wide L1 bit-gather classification, no patch = {:.3}; + eligible patch (full) = {:.3}", pair(&tl0), pair(&tl1), median(paired.clone()));
    let pr = median(paired);
    println!("i9-anchored incremental (paired median {:.3} x 0.453 ns/row) = {:.3} ns per retained row (gate 0.325, break-even 0.65)", pr, pr * 0.453);
}
