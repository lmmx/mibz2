//! End-to-end 233/233 Open Wikidata producer benchmark:
//!   MTF/RLE2 + Pass 1 + Wiring (the entire producer half of the permutation span + MTF boundary)
//!
//! Compares head-to-head on all 233 Open Wikidata blocks (exact bit-for-bit verification of
//! `counts[256]`, thick `strips`, and final `edges[0..m]`):
//!   - Arm 0 (Shipped):  front_avx2_u8 (CAP=127) -> OutQ16 Slot8 Pass 1 -> OutQ16 Wire
//!   - Arm 1 (SplitU16): SplitMtf (CAP=16, emits thin_runs + strips + thin_cnt) -> Branchless FlatQ-u16 Pass 1 -> FlatWire-u16 (AVX2)
//!   - Arm 2 (SplitU32): SplitMtf (CAP=16, emits thin_runs + strips + thin_cnt) -> Branchless FlatQ-u32 Pass 1 -> FlatWire-u32 (AVX2)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

struct CompactSymbols {
    syms: Vec<u8>,
    seq_to_unseq: [u8; 256],
    max_len: usize,
}

const LIMIT: u32 = 16;
const CAP127: u32 = 127;
const CHUNK: usize = 1008;
const STRIDE: usize = 2048; // 1024 u16 entries = 2048 bytes (exact src/open/outq.rs!)
const EPOCH: u32 = 1 << 16;

// Exact 32-entry 64B-aligned MTF near-move shuffle table (identical to src/runs.rs)
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

const fn make_steps() -> [Step; 32] {
    const Z: u8 = 0x80;
    let mut t = [Step {
        a: [0; 16],
        b: [Z; 16],
        c: [0; 16],
        d: [Z; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut i = 0;
        while i < 16 {
            if nn < 16 {
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].c[i] = i as u8;
            } else {
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                t[nn].c[i] = if i == 0 {
                    Z
                } else if i <= nn - 16 {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                    t[nn].d[i] = 15;
                }
            }
            i += 1;
        }
        nn += 1;
    }
    t
}

static STEPS: [Step; 32] = make_steps();

#[target_feature(enable = "avx2")]
unsafe fn second_far(
    tail: *mut u8,
    pos: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    use std::arch::x86_64::*;
    let v = *tail.add(pos);
    let mut carry = (_mm_extract_epi8::<15>(f1) as u8) as i32;
    let row = pos >> 5;
    let lane = (pos & 31) as i8;
    let ones = _mm256_set1_epi8(1);
    let mut r = 0usize;
    while r < row {
        let p = tail.add(r * 32) as *mut __m256i;
        let x = _mm256_load_si256(p);
        let next_carry = (_mm256_extract_epi8::<31>(x) as u8) as i32;
        let lo = _mm256_castsi256_si128(x);
        let hi = _mm256_extracti128_si256::<1>(x);
        let sh_lo = _mm_or_si128(_mm_slli_si128::<1>(lo), _mm_cvtsi32_si128(carry));
        let sh_hi = _mm_alignr_epi8::<15>(hi, lo);
        _mm256_store_si256(p, _mm256_set_m128i(sh_hi, sh_lo));
        carry = next_carry;
        r += 1;
    }
    let p = tail.add(row * 32) as *mut __m256i;
    let x = _mm256_load_si256(p);
    let lo = _mm256_castsi256_si128(x);
    let hi = _mm256_extracti128_si256::<1>(x);
    let sh_lo = _mm_or_si128(_mm_slli_si128::<1>(lo), _mm_cvtsi32_si128(carry));
    let sh_hi = _mm_alignr_epi8::<15>(hi, lo);
    let shifted = _mm256_set_m128i(sh_hi, sh_lo);
    let mask = _mm256_cmpgt_epi8(_mm256_set1_epi8(lane), _mm256_sub_epi8(idx, ones));
    let blended = _mm256_blendv_epi8(x, shifted, mask);
    _mm256_store_si256(p, blended);
    v
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct RawStrip {
    byte: u8,
    pos: u32,
    width: u32,
}

struct BlockBench {
    csyms: CompactSymbols,
    p: u32,
    m: u32,
    bands_by_byte: Vec<Vec<(u32, u32, u32)>>,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<usize> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut ids = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" {
            ids.push(cols[0].parse::<usize>().unwrap());
        }
    }
    ids
}

fn build_exact_bands_from_l(l: &[u8], p: u32) -> (u32, Vec<Vec<(u32, u32, u32)>>) {
    let mut runs: Vec<(u8, u32, u32)> = Vec::new();
    let mut i = 0usize;
    while i < l.len() {
        let c = l[i];
        let start = i as u32;
        i += 1;
        while i < l.len() && l[i] == c {
            i += 1;
        }
        runs.push((c, start, i as u32 - start));
    }
    let mut segs: Vec<(u8, u32, bool)> = Vec::with_capacity(runs.len() + 2);
    for &(c, rpos, w) in &runs {
        if w <= LIMIT {
            segs.push((c, w, true));
        } else if rpos <= p && p < rpos + w {
            if rpos < p {
                segs.push((c, p - rpos, false));
            }
            segs.push((c, 1, true));
            if p + 1 < rpos + w {
                segs.push((c, rpos + w - (p + 1), false));
            }
        } else {
            segs.push((c, w, false));
        }
    }

    let mut width: Vec<u32> = Vec::new();
    let mut is_thick: Vec<bool> = Vec::new();
    let mut f_pieces_by_byte: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut l_pieces: Vec<usize> = Vec::new();
    let mut gap_ids: Vec<usize> = Vec::new();
    let mut cur_thin_gap = 0u32;
    let mut byte_thin_acc = [0u32; 256];
    let mut thin_counts = [0u32; 256];
    let mut total_m = 0u32;

    let flush_sink = |c: usize,
                      byte_thin_acc: &mut [u32; 256],
                      width: &mut Vec<u32>,
                      is_thick: &mut Vec<bool>,
                      f_pieces_by_byte: &mut Vec<Vec<usize>>| {
        if byte_thin_acc[c] > 0 {
            let id = width.len();
            width.push(byte_thin_acc[c]);
            is_thick.push(false);
            f_pieces_by_byte[c].push(id);
            byte_thin_acc[c] = 0;
        }
    };

    for &(c, w, thin) in &segs {
        if thin {
            cur_thin_gap += w;
            byte_thin_acc[c as usize] += w;
            thin_counts[c as usize] += w;
            total_m += w;
        } else {
            if cur_thin_gap > 0 {
                let gid = width.len();
                width.push(cur_thin_gap);
                is_thick.push(false);
                l_pieces.push(gid);
                gap_ids.push(gid);
                cur_thin_gap = 0;
            }
            flush_sink(c as usize, &mut byte_thin_acc, &mut width, &mut is_thick, &mut f_pieces_by_byte);
            let sid = width.len();
            width.push(w);
            is_thick.push(true);
            l_pieces.push(sid);
            f_pieces_by_byte[c as usize].push(sid);
        }
    }
    if cur_thin_gap > 0 {
        let gid = width.len();
        width.push(cur_thin_gap);
        is_thick.push(false);
        l_pieces.push(gid);
        gap_ids.push(gid);
    }
    for c in 0..256 {
        flush_sink(c, &mut byte_thin_acc, &mut width, &mut is_thick, &mut f_pieces_by_byte);
    }

    let mut top_order: Vec<usize> = Vec::with_capacity(width.len());
    for c in 0..256 {
        for &id in &f_pieces_by_byte[c] {
            if !is_thick[id] {
                top_order.push(id);
            }
        }
    }
    top_order.extend_from_slice(&l_pieces);
    let mut bot_order: Vec<usize> = Vec::with_capacity(width.len());
    bot_order.extend_from_slice(&gap_ids);
    for c in 0..256 {
        bot_order.extend_from_slice(&f_pieces_by_byte[c]);
    }

    let n_ids = width.len();
    let none = usize::MAX;
    let mut top_prev = vec![none; n_ids];
    let mut top_next = vec![none; n_ids];
    let mut bot_prev = vec![none; n_ids];
    let mut bot_next = vec![none; n_ids];
    for j in 0..top_order.len() {
        let id = top_order[j];
        if j > 0 {
            top_prev[id] = top_order[j - 1];
        }
        if j + 1 < top_order.len() {
            top_next[id] = top_order[j + 1];
        }
    }
    for j in 0..bot_order.len() {
        let id = bot_order[j];
        if j > 0 {
            bot_prev[id] = bot_order[j - 1];
        }
        if j + 1 < bot_order.len() {
            bot_next[id] = bot_order[j + 1];
        }
    }
    let mut top_head = top_order[0];
    let mut top_tail = *top_order.last().unwrap();
    let mut bot_head = bot_order[0];
    let mut bot_tail = *bot_order.last().unwrap();
    let mut rem = l.len() as u32;
    let mut code_id: Vec<u32> = (0..n_ids).map(|k| (k % 1024) as u32).collect();
    while rem > 0 {
        let x = top_tail;
        let y = bot_tail;
        let wx = width[x];
        let wy = width[y];
        if x == y {
            rem -= wx;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none { top_next[tp] = none; } else { top_head = none; }
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none { bot_next[bp] = none; } else { bot_head = none; }
        } else if wx < wy {
            rem -= wx;
            width[y] = wy - wx;
            code_id[x] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none { top_next[tp] = none; } else { top_head = none; }
            let yn = top_next[y];
            top_prev[x] = y;
            top_next[x] = yn;
            top_next[y] = x;
            if yn != none { top_prev[yn] = x; } else { top_tail = x; }
        } else if wy < wx {
            rem -= wy;
            width[x] = wx - wy;
            code_id[y] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none { bot_next[bp] = none; } else { bot_head = none; }
            let xn = bot_next[x];
            bot_prev[y] = x;
            bot_next[y] = xn;
            bot_next[x] = y;
            if xn != none { bot_prev[xn] = y; } else { bot_tail = y; }
        } else {
            rem -= wx;
            code_id[x] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none { top_next[tp] = none; } else { top_head = none; }
            let yp = top_prev[y];
            let yn = top_next[y];
            top_prev[x] = yp;
            top_next[x] = yn;
            if yp != none { top_next[yp] = x; } else { top_head = x; }
            if yn != none { top_prev[yn] = x; } else { top_tail = x; }
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none { bot_next[bp] = none; } else { bot_head = none; }
        }
    }
    let mut dst_of = vec![0u32; n_ids];
    let mut dpos = 0u32;
    let mut cur = bot_head;
    while cur != none {
        dst_of[cur] = dpos;
        dpos += width[cur];
        cur = bot_next[cur];
    }
    let mut byte_ends = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        acc += thin_counts[c];
        byte_ends[c] = acc;
    }
    let mut bands_by_byte: Vec<Vec<(u32, u32, u32)>> = vec![Vec::new(); 256];
    let mut fpos = 0u32;
    let mut cur_a = 0usize;
    let mut tcur = top_head;
    while tcur != none {
        let mut span = width[tcur];
        let mut d = dst_of[tcur];
        let pack = (code_id[tcur] & 0x3FFF) << 18;
        while span > 0 {
            while cur_a < 256 && fpos >= byte_ends[cur_a] {
                cur_a += 1;
            }
            let avail = byte_ends[cur_a] - fpos;
            let take = span.min(avail);
            bands_by_byte[cur_a].push((d, take, pack));
            fpos += take;
            d += take;
            span -= take;
        }
        tcur = top_next[tcur];
    }
    (total_m, bands_by_byte)
}

// ============================================================================
// Shipped MTF front_avx2_u8 (verbatim mirror of src/runs.rs:1116, CAP = 127)
// ============================================================================
struct MtfShippedScratch {
    lit: Vec<u64>,
    one: Vec<u64>,
    runs: Vec<u16>,
    counts: [u32; 256],
}

impl MtfShippedScratch {
    fn new() -> Self {
        Self {
            lit: Vec::with_capacity(8192),
            one: Vec::with_capacity(8192),
            runs: Vec::with_capacity(300_000),
            counts: [0; 256],
        }
    }
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn mtf_shipped_avx2(b: &CompactSymbols, f: &mut MtfShippedScratch) -> usize {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let syms = &b.syms;
    let m = syms.len();
    let sp = syms.as_ptr();
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);

    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows { _data: [u8; 224] }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    f.runs.clear();
    f.runs.reserve(m + b.max_len / CAP127 as usize + 4);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! long_rec {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP127 as u64);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    macro_rules! emit {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP127 as u64 {
                long_rec!(c, total);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            }
        }};
    }

    let last = m / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last { break None; }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(m, |t| wi * 64 + t);
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        long_rec!(*s2u.as_ptr() as u64, open_len);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_ = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_ = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d_ = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_), _mm_shuffle_epi8(f0, d_));
                f0 = nf0;
            } else {
                let v = second_far(tail, s - 33, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(m, |t| wi * 64 + t);
                emit!(c, count!(q, q2));
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    cnt.iter().map(|&x| x as usize).sum()
}

// ============================================================================
// Co-Designed SplitMtf (CAP = 16 directly in MTF: emits thin_runs + strips + thin_cnt!)
// ============================================================================
struct SplitMtfScratch {
    lit: Vec<u64>,
    one: Vec<u64>,
    thin_runs: Vec<u16>,
    packed_strips: Vec<u64>,
    strips: Vec<RawStrip>,
    thin_cnt: [u32; 256],
    thick_cnt: [u32; 256],
    m: u32,
    mark: u32,
}

impl SplitMtfScratch {
    fn new() -> Self {
        Self {
            lit: Vec::with_capacity(8192),
            one: Vec::with_capacity(8192),
            thin_runs: Vec::with_capacity(260_000),
            packed_strips: Vec::with_capacity(8192),
            strips: Vec::with_capacity(8192),
            thin_cnt: [0; 256],
            thick_cnt: [0; 256],
            m: 0,
            mark: 0,
        }
    }
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn mtf_split16_avx2(b: &CompactSymbols, p: u32, f: &mut SplitMtfScratch) -> usize {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let syms = &b.syms;
    let m_syms = syms.len();
    let sp = syms.as_ptr();
    let words = m_syms / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m_syms >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m_syms & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);

    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows { _data: [u8; 224] }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    f.thin_runs.clear();
    f.thin_runs.reserve(m_syms + 4);
    f.packed_strips.clear();
    f.packed_strips.reserve(m_syms / 4 + 64);
    let out0 = f.thin_runs.as_mut_ptr();
    let mut out = out0;
    let strip0 = f.packed_strips.as_mut_ptr();
    let mut sout = strip0;
    let mut thin_cnt = [0u32; 256];
    let mut pos = 0u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! emit {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > LIMIT as u64 {
                *sout = (c << 48) | (pos << 24) | total;
                sout = sout.add(1);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                thin_cnt[c as usize] += total as u32;
            }
            pos += total;
        }};
    }

    let last = m_syms / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last { break None; }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(m_syms, |t| wi * 64 + t);
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        emit!(*s2u.as_ptr() as u64, open_len);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_ = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_ = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d_ = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_), _mm_shuffle_epi8(f0, d_));
                f0 = nf0;
            } else {
                let v = second_far(tail, s - 33, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(m_syms, |t| wi * 64 + t);
                emit!(c, count!(q, q2));
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    f.thin_runs.set_len(out.offset_from(out0) as usize);
    let n_ps = sout.offset_from(strip0) as usize;
    f.packed_strips.set_len(n_ps);

    // Post-loop O(strips) pass (~3,240 strips/block): unpack strips, compute thick_cnt[256],
    // derive exact `mark` (in O(strips)!), and split the single strip containing `p` if any.
    f.strips.clear();
    f.strips.reserve(n_ps + 1);
    let mut thick_cnt = [0u32; 256];
    let mut thick_rows = 0u32;
    let mut thick_before_p = 0u32;
    let mut p_in_strip: Option<(usize, RawStrip, u32)> = None;
    for &pk in &f.packed_strips {
        let byte = (pk >> 48) as u8;
        let spos = ((pk >> 24) & 0xFF_FFFF) as u32;
        let width = (pk & 0xFF_FFFF) as u32;
        if spos + width <= p {
            thick_before_p += width;
            thick_cnt[byte as usize] += width;
            thick_rows += width;
            f.strips.push(RawStrip { byte, pos: spos, width });
        } else if p >= spos && p < spos + width {
            p_in_strip = Some((f.strips.len(), RawStrip { byte, pos: spos, width }, thick_before_p));
            let left = p - spos;
            let right = spos + width - (p + 1);
            if left > 0 {
                f.strips.push(RawStrip { byte, pos: spos, width: left });
            }
            if right > 0 {
                f.strips.push(RawStrip { byte, pos: p + 1, width: right });
            }
            thick_cnt[byte as usize] += width - 1;
            thick_rows += width - 1;
            thin_cnt[byte as usize] += 1;
        } else {
            thick_cnt[byte as usize] += width;
            thick_rows += width;
            f.strips.push(RawStrip { byte, pos: spos, width });
        }
    }
    if let Some((_, st, tb_before)) = p_in_strip {
        let target_m = st.pos - tb_before;
        let mut acc_m = 0u32;
        let mut ins_i = 0usize;
        while acc_m < target_m {
            acc_m += u32::from(f.thin_runs[ins_i] & 0xFF);
            ins_i += 1;
        }
        f.thin_runs.insert(ins_i, (u16::from(st.byte) << 8) | 1);
        f.mark = target_m;
    } else {
        f.mark = p - thick_before_p;
    }
    f.thin_cnt = thin_cnt;
    f.thick_cnt = thick_cnt;
    f.m = (pos as u32) - thick_rows;
    pos as usize
}

// ============================================================================
// Arm 0 Pass 1 + Wire (OutQ16)
// ============================================================================
#[derive(Clone, Copy, Default)]
struct Slot8 { cur: u32, end: u32 }

struct OutQScratch {
    out_u16: Vec<u16>,
    next_chunk: Vec<u16>,
    heads: [u16; 256],
    tails: [u16; 256],
    ep_cuts: [Vec<(u32, u32)>; 256],
    strips: Vec<RawStrip>,
    mark: u32,
}

impl OutQScratch {
    fn new() -> Self {
        Self {
            out_u16: vec![0u16; 600_000],
            next_chunk: Vec::with_capacity(2048),
            heads: [u16::MAX; 256],
            tails: [u16::MAX; 256],
            ep_cuts: std::array::from_fn(|_| Vec::with_capacity(4)),
            strips: Vec::with_capacity(8192),
            mark: 0,
        }
    }
}

#[cold]
#[inline(never)]
fn arm0_push_slow(
    sc: &mut OutQScratch,
    slots: &mut [Slot8; 256],
    byte_written: &mut [u32; 256],
    alloc_chunks: &mut u16,
    a: usize,
    m: u32,
    w: u32,
) {
    let mut rem = w;
    let mut cur_m = m;
    while rem > 0 {
        if slots[a].cur >= slots[a].end {
            if slots[a].end > 0 {
                byte_written[a] += CHUNK as u32;
            }
            let cid = *alloc_chunks;
            *alloc_chunks += 1;
            sc.next_chunk.push(u16::MAX);
            if sc.heads[a] == u16::MAX {
                sc.heads[a] = cid;
            } else {
                sc.next_chunk[sc.tails[a] as usize] = cid;
            }
            sc.tails[a] = cid;
            let start = (cid as u32) * (STRIDE as u32 / 2);
            slots[a] = Slot8 { cur: start, end: start + CHUNK as u32 };
        }
        let avail = (slots[a].end - slots[a].cur).min(rem);
        let base = slots[a].cur as usize;
        for d in 0..avail as usize {
            sc.out_u16[base + d] = (cur_m + d as u32) as u16;
        }
        slots[a].cur += avail;
        cur_m += avail;
        rem -= avail;
    }
}

#[cold]
#[inline(never)]
fn arm0_record_epoch(
    sc: &mut OutQScratch,
    slots: &[Slot8; 256],
    byte_written: &[u32; 256],
    next_ep_m: &mut u32,
) {
    let new_ep = *next_ep_m >> 16;
    for b in 0..256 {
        let wn = if slots[b].end > 0 {
            byte_written[b] + (CHUNK as u32 - (slots[b].end - slots[b].cur))
        } else {
            byte_written[b]
        };
        sc.ep_cuts[b].push((wn, new_ep));
    }
    *next_ep_m += EPOCH;
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn arm0_take_thick(
    recs: &[u16],
    mut i: usize,
    w: u32,
    a: usize,
    p: u32,
    sc: &mut OutQScratch,
    slots: &mut [Slot8; 256],
    byte_written: &mut [u32; 256],
    alloc_chunks: &mut u16,
    mut m: u32,
    pos: u32,
    next_ep_m: &mut u32,
) -> (usize, u32, u32) {
    let total = recs.len();
    let mut tw = w;
    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
        i += 1;
    }
    if p.wrapping_sub(pos) < tw {
        let left = p - pos;
        if left > 0 {
            sc.strips.push(RawStrip { byte: a as u8, pos, width: left });
        }
        sc.mark = m;
        arm0_push_slow(sc, slots, byte_written, alloc_chunks, a, m, 1);
        m += 1;
        if m == *next_ep_m {
            arm0_record_epoch(sc, slots, byte_written, next_ep_m);
        }
        let right = pos + tw - (p + 1);
        if right > 0 {
            sc.strips.push(RawStrip { byte: a as u8, pos: p + 1, width: right });
        }
    } else {
        sc.strips.push(RawStrip { byte: a as u8, pos, width: tw });
    }
    (i, m, pos + tw)
}

#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn arm0_process_chunk_avx2<const NO_MARK: bool, const NO_EPOCH: bool>(
    recs: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    sc: &mut OutQScratch,
    slots: &mut [Slot8; 256],
    byte_written: &mut [u32; 256],
    alloc_chunks: &mut u16,
    mut m: u32,
    mut pos: u32,
    next_ep_m: &mut u32,
) -> (usize, u32, u32) {
    use std::arch::x86_64 as arch;
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let base_ptr = sc.out_u16.as_mut_ptr();
    while i < end_i {
        let rec = *recs.get_unchecked(i);
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                sc.mark = m + (p - pos);
            }
            let s = slots[a];
            let next_cur = s.cur + w;
            let epoch_ok = NO_EPOCH || m + w <= *next_ep_m;
            if next_cur <= s.end && epoch_ok {
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(s.cur as usize) as *mut arch::__m256i, v);
                slots[a].cur = next_cur;
            } else if !NO_EPOCH && m + w > *next_ep_m {
                let pre = *next_ep_m - m;
                if pre > 0 {
                    arm0_push_slow(sc, slots, byte_written, alloc_chunks, a, m, pre);
                }
                arm0_record_epoch(sc, slots, byte_written, next_ep_m);
                let post = w - pre;
                if post > 0 {
                    arm0_push_slow(sc, slots, byte_written, alloc_chunks, a, m + pre, post);
                }
            } else {
                arm0_push_slow(sc, slots, byte_written, alloc_chunks, a, m, w);
            }
            m += w;
            if !NO_EPOCH && m == *next_ep_m {
                arm0_record_epoch(sc, slots, byte_written, next_ep_m);
            }
            pos += w;
        } else {
            (i, m, pos) = arm0_take_thick(
                recs, i, w, a, p, sc, slots, byte_written, alloc_chunks, m, pos, next_ep_m,
            );
        }
    }
    (i, m, pos)
}

#[inline(never)]
unsafe fn arm0_pass1(recs: &[u16], p: u32, sc: &mut OutQScratch) -> u32 {
    let mut slots = [Slot8::default(); 256];
    let mut byte_written = [0u32; 256];
    sc.heads.fill(u16::MAX);
    sc.tails.fill(u16::MAX);
    sc.next_chunk.clear();
    for v in &mut sc.ep_cuts { v.clear(); }
    sc.strips.clear();
    sc.mark = 0;
    let mut alloc_chunks = 0u16;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut pos = 0u32;
    let mut next_ep_m = EPOCH;

    while i < total {
        let end_i = (i + 256).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = m + chunk_recs * LIMIT < next_ep_m;
        (i, m, pos) = match (no_mark, no_epoch) {
            (true, true) => arm0_process_chunk_avx2::<true, true>(
                recs, i, end_i, p, sc, &mut slots, &mut byte_written, &mut alloc_chunks, m, pos, &mut next_ep_m,
            ),
            (true, false) => arm0_process_chunk_avx2::<true, false>(
                recs, i, end_i, p, sc, &mut slots, &mut byte_written, &mut alloc_chunks, m, pos, &mut next_ep_m,
            ),
            (false, true) => arm0_process_chunk_avx2::<false, true>(
                recs, i, end_i, p, sc, &mut slots, &mut byte_written, &mut alloc_chunks, m, pos, &mut next_ep_m,
            ),
            (false, false) => arm0_process_chunk_avx2::<false, false>(
                recs, i, end_i, p, sc, &mut slots, &mut byte_written, &mut alloc_chunks, m, pos, &mut next_ep_m,
            ),
        };
    }
    m
}

#[target_feature(enable = "avx2")]
unsafe fn fill_fwd_u16_avx2(dst: &mut [u32], src: &[u16], hi: u32) {
    use std::arch::x86_64::*;
    let n = dst.len();
    let dp = dst.as_mut_ptr();
    let sp = src.as_ptr();
    if n >= 8 {
        let vhi = _mm256_set1_epi32(hi as i32);
        let mut i = 0usize;
        let limit = n - 8;
        while i < limit {
            let v16 = _mm_loadu_si128(sp.add(i) as *const __m128i);
            let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
            _mm256_storeu_si256(dp.add(i) as *mut __m256i, v32);
            i += 8;
        }
        let v16 = _mm_loadu_si128(sp.add(limit) as *const __m128i);
        let v32 = _mm256_or_si256(_mm256_cvtepu16_epi32(v16), vhi);
        _mm256_storeu_si256(dp.add(limit) as *mut __m256i, v32);
    } else if n >= 4 {
        let vhi = _mm_set1_epi32(hi as i32);
        let v0 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(sp as *const __m128i)), vhi);
        _mm_storeu_si128(dp as *mut __m128i, v0);
        let tail = n - 4;
        let v1 = _mm_or_si128(_mm_cvtepu16_epi32(_mm_loadl_epi64(sp.add(tail) as *const __m128i)), vhi);
        _mm_storeu_si128(dp.add(tail) as *mut __m128i, v1);
    } else {
        for i in 0..n {
            *dp.add(i) = hi | u32::from(*sp.add(i));
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn fill_fwd_u32_avx2(dst: &mut [u32], src: &[u32], pack: u32) {
    use std::arch::x86_64::*;
    let n = dst.len();
    let dp = dst.as_mut_ptr();
    let sp = src.as_ptr();
    if n >= 8 {
        let vp = _mm256_set1_epi32(pack as i32);
        let mut i = 0usize;
        let limit = n - 8;
        while i < limit {
            let v = _mm256_or_si256(_mm256_loadu_si256(sp.add(i) as *const __m256i), vp);
            _mm256_storeu_si256(dp.add(i) as *mut __m256i, v);
            i += 8;
        }
        let v = _mm256_or_si256(_mm256_loadu_si256(sp.add(limit) as *const __m256i), vp);
        _mm256_storeu_si256(dp.add(limit) as *mut __m256i, v);
    } else if n >= 4 {
        let vp = _mm_set1_epi32(pack as i32);
        let v0 = _mm_or_si128(_mm_loadu_si128(sp as *const __m128i), vp);
        _mm_storeu_si128(dp as *mut __m128i, v0);
        let tail = n - 4;
        let v1 = _mm_or_si128(_mm_loadu_si128(sp.add(tail) as *const __m128i), vp);
        _mm_storeu_si128(dp.add(tail) as *mut __m128i, v1);
    } else {
        for i in 0..n {
            *dp.add(i) = pack | *sp.add(i);
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm0_wire(blk: &BlockBench, sc: &OutQScratch, edges: &mut [u32]) {
    let stride_u16 = STRIDE / 2;
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() { continue; }
        let mut cid = sc.heads[a];
        let mut cpos = 0usize;
        let mut read_total = 0u32;
        let cuts = &sc.ep_cuts[a];
        let mut cut_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_cut = cuts.first().map_or(u32::MAX, |x| x.0);
        for &(dst, span, pack) in bands {
            let mut rem = span as usize;
            let mut d = dst as usize;
            while rem > 0 {
                while read_total >= next_cut {
                    ep_hi = cuts[cut_i].1 << 16;
                    cut_i += 1;
                    next_cut = cuts.get(cut_i).map_or(u32::MAX, |x| x.0);
                }
                if cpos == CHUNK {
                    cid = sc.next_chunk[cid as usize];
                    cpos = 0;
                }
                let avail_chunk = CHUNK - cpos;
                let avail_ep = (next_cut - read_total) as usize;
                let take = rem.min(avail_chunk).min(avail_ep);
                let base = (cid as usize) * stride_u16 + cpos;
                fill_fwd_u16_avx2(&mut edges[d..d + take], &sc.out_u16[base..base + take], pack | ep_hi);
                cpos += take;
                read_total += take as u32;
                d += take;
                rem -= take;
            }
        }
    }
}

// ============================================================================
// Arm 1: ZERO-BRANCH FlatQ-u16 Pass 1 + AVX2 FlatWire-u16
// ============================================================================
struct FlatQ16Scratch {
    buf: Vec<u16>,
    bases: [u32; 256],
    ep_pos: [[u32; 4]; 256],
    ep_count: usize,
}

impl FlatQ16Scratch {
    fn new() -> Self {
        Self {
            buf: vec![0u16; 270_000],
            bases: [0; 256],
            ep_pos: [[u32::MAX; 4]; 256],
            ep_count: 0,
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm1_pass1_branchless_u16(mtf_sc: &SplitMtfScratch, sc: &mut FlatQ16Scratch) -> u32 {
    use std::arch::x86_64 as arch;
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        sc.bases[a] = acc;
        cur[a] = acc;
        acc += mtf_sc.thin_cnt[a] + 16;
    }
    if sc.buf.len() < acc as usize + 16 {
        sc.buf.resize(acc as usize + 16, 0);
    }
    sc.ep_count = 0;

    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &mtf_sc.thin_runs;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut next_ep_m = EPOCH;
    let base_ptr = sc.buf.as_mut_ptr();

    // ZERO thick runs! ZERO chunk checks! ZERO push_slow! ZERO mark checks!
    while i < total {
        // Compute safe zero-branch run count until next 64k epoch:
        let safe_recs = ((next_ep_m - m) / LIMIT) as usize;
        if safe_recs >= 16 {
            let end_i = (i + safe_recs).min(total);
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                let c = *cur.get_unchecked(a);
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                i += 1;
            }
        } else {
            let rec = *recs.get_unchecked(i);
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            let c = *cur.get_unchecked(a);
            if m + w <= next_ep_m {
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                if m == next_ep_m {
                    let ec = sc.ep_count;
                    for b in 0..256 { sc.ep_pos[b][ec] = cur[b]; }
                    sc.ep_count += 1;
                    next_ep_m += EPOCH;
                }
            } else {
                let pre = next_ep_m - m;
                for d in 0..pre { *base_ptr.add((c + d) as usize) = (m + d) as u16; }
                *cur.get_unchecked_mut(a) = c + pre;
                let ec = sc.ep_count;
                for b in 0..256 { sc.ep_pos[b][ec] = cur[b]; }
                sc.ep_count += 1;
                next_ep_m += EPOCH;
                let post = w - pre;
                for d in 0..post { *base_ptr.add((c + pre + d) as usize) = (m + pre + d) as u16; }
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
            }
            i += 1;
        }
    }
    m
}

#[target_feature(enable = "avx2")]
unsafe fn arm1_wire_u16(blk: &BlockBench, sc: &FlatQ16Scratch, edges: &mut [u32]) {
    let ep_n = sc.ep_count;
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() { continue; }
        let mut q = sc.bases[a] as usize;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_ep = if ep_i < ep_n { sc.ep_pos[a][ep_i] as usize } else { usize::MAX };
        for &(dst, span, pack) in bands {
            let mut rem = span as usize;
            let mut d = dst as usize;
            if q + rem <= next_ep {
                fill_fwd_u16_avx2(&mut edges[d..d + rem], &sc.buf[q..q + rem], pack | ep_hi);
                q += rem;
            } else {
                while rem > 0 {
                    while q >= next_ep {
                        ep_i += 1;
                        ep_hi = (ep_i as u32) << 16;
                        next_ep = if ep_i < ep_n { sc.ep_pos[a][ep_i] as usize } else { usize::MAX };
                    }
                    let take = rem.min(next_ep - q);
                    fill_fwd_u16_avx2(&mut edges[d..d + take], &sc.buf[q..q + take], pack | ep_hi);
                    q += take;
                    d += take;
                    rem -= take;
                }
            }
        }
    }
}

// ============================================================================
// Arm 2: ZERO-BRANCH FlatQ-u32 Pass 1 + ZERO-EPOCH AVX2 FlatWire-u32
// ============================================================================
struct FlatQ32Scratch {
    buf: Vec<u32>,
    bases: [u32; 256],
}

impl FlatQ32Scratch {
    fn new() -> Self {
        Self {
            buf: vec![0u32; 270_000],
            bases: [0; 256],
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm2_pass1_branchless_u32(mtf_sc: &SplitMtfScratch, sc: &mut FlatQ32Scratch) -> u32 {
    use std::arch::x86_64 as arch;
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        sc.bases[a] = acc;
        cur[a] = acc;
        acc += mtf_sc.thin_cnt[a] + 16;
    }
    if sc.buf.len() < acc as usize + 16 {
        sc.buf.resize(acc as usize + 16, 0);
    }
    let iota0 = arch::_mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let iota1 = arch::_mm256_setr_epi32(8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &mtf_sc.thin_runs;
    let mut m = 0u32;
    let base_ptr = sc.buf.as_mut_ptr();
    for &rec in recs {
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        let c = *cur.get_unchecked(a);
        let vm = arch::_mm256_set1_epi32(m as i32);
        arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, arch::_mm256_add_epi32(vm, iota0));
        if w > 8 {
            arch::_mm256_storeu_si256(base_ptr.add(c as usize + 8) as *mut arch::__m256i, arch::_mm256_add_epi32(vm, iota1));
        }
        *cur.get_unchecked_mut(a) = c + w;
        m += w;
    }
    m
}

#[target_feature(enable = "avx2")]
unsafe fn arm2_wire_u32(blk: &BlockBench, sc: &FlatQ32Scratch, edges: &mut [u32]) {
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() { continue; }
        let mut q = sc.bases[a] as usize;
        for &(dst, span, pack) in bands {
            let s = span as usize;
            let d = dst as usize;
            fill_fwd_u32_avx2(&mut edges[d..d + s], &sc.buf[q..q + s], pack);
            q += s;
        }
    }
}

// ============================================================================
// Arm 3: ThinCntMtf (shipped CAP=127 + branchless thin_cnt[256]) + FlatQ-u16 + FlatWire
// ============================================================================
struct ThinCntMtfScratch {
    lit: Vec<u64>,
    one: Vec<u64>,
    runs: Vec<u16>,
    counts: [u32; 256],
    thin_cnt: [u32; 256],
}

impl ThinCntMtfScratch {
    fn new() -> Self {
        Self {
            lit: Vec::with_capacity(8192),
            one: Vec::with_capacity(8192),
            runs: Vec::with_capacity(300_000),
            counts: [0; 256],
            thin_cnt: [0; 256],
        }
    }
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn mtf_thincnt_avx2(b: &CompactSymbols, f: &mut ThinCntMtfScratch) -> usize {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    let syms = &b.syms;
    let m = syms.len();
    let sp = syms.as_ptr();
    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);

    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows { _data: [u8; 224] }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();
    f.runs.clear();
    f.runs.reserve(m + b.max_len / CAP127 as usize + 4);
    let out0 = f.runs.as_mut_ptr();
    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut thin_cnt = [0u32; 256];
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    macro_rules! long_rec {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP127 as u64);
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }
        }};
    }
    macro_rules! emit {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP127 as u64 {
                long_rec!(c, total);
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
                let tadd = if total <= LIMIT as u64 { total as u32 } else { 0 };
                thin_cnt[c as usize] += tadd;
            }
        }};
    }

    let last = m / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last { break None; }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(m, |t| wi * 64 + t);
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        if open_len <= LIMIT as u64 {
            thin_cnt[*s2u.as_ptr() as usize] += open_len as u32;
        }
        long_rec!(*s2u.as_ptr() as u64, open_len);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_ = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_ = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d_ = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_), _mm_shuffle_epi8(f0, d_));
                f0 = nf0;
            } else {
                let v = second_far(tail, s - 33, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(m, |t| wi * 64 + t);
                emit!(c, count!(q, q2));
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;
    f.thin_cnt = thin_cnt;
    cnt.iter().map(|&x| x as usize).sum()
}

#[cold]
#[inline(never)]
unsafe fn arm3_take_thick(
    recs: &[u16],
    mut i: usize,
    w: u32,
    a: usize,
    p: u32,
    cur: &mut [u32; 256],
    sc: &mut FlatQ16Scratch,
    strips: &mut Vec<RawStrip>,
    mark: &mut u32,
    mut m: u32,
    pos: u32,
    next_ep_m: &mut u32,
) -> (usize, u32, u32) {
    let total = recs.len();
    let mut tw = w;
    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
        i += 1;
    }
    if p.wrapping_sub(pos) < tw {
        let left = p - pos;
        if left > 0 { strips.push(RawStrip { byte: a as u8, pos, width: left }); }
        *mark = m;
        let c = cur[a];
        *sc.buf.as_mut_ptr().add(c as usize) = m as u16;
        cur[a] = c + 1;
        m += 1;
        if m == *next_ep_m {
            let ec = sc.ep_count;
            for b in 0..256 { sc.ep_pos[b][ec] = cur[b]; }
            sc.ep_count += 1;
            *next_ep_m += EPOCH;
        }
        let right = pos + tw - (p + 1);
        if right > 0 { strips.push(RawStrip { byte: a as u8, pos: p + 1, width: right }); }
    } else {
        strips.push(RawStrip { byte: a as u8, pos, width: tw });
    }
    (i, m, pos + tw)
}

#[target_feature(enable = "avx2")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn arm3_process_chunk_avx2<const NO_MARK: bool, const NO_EPOCH: bool>(
    recs: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    cur: &mut [u32; 256],
    sc: &mut FlatQ16Scratch,
    strips: &mut Vec<RawStrip>,
    mark: &mut u32,
    mut m: u32,
    mut pos: u32,
    next_ep_m: &mut u32,
) -> (usize, u32, u32) {
    use std::arch::x86_64 as arch;
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let base_ptr = sc.buf.as_mut_ptr();
    while i < end_i {
        let rec = *recs.get_unchecked(i);
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                *mark = m + (p - pos);
            }
            let c = *cur.get_unchecked(a);
            if NO_EPOCH || m + w <= *next_ep_m {
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
                if !NO_EPOCH && m == *next_ep_m {
                    let ec = sc.ep_count;
                    for b in 0..256 { sc.ep_pos[b][ec] = cur[b]; }
                    sc.ep_count += 1;
                    *next_ep_m += EPOCH;
                }
            } else {
                let pre = *next_ep_m - m;
                for d in 0..pre { *base_ptr.add((c + d) as usize) = (m + d) as u16; }
                *cur.get_unchecked_mut(a) = c + pre;
                let ec = sc.ep_count;
                for b in 0..256 { sc.ep_pos[b][ec] = cur[b]; }
                sc.ep_count += 1;
                *next_ep_m += EPOCH;
                let post = w - pre;
                for d in 0..post { *base_ptr.add((c + pre + d) as usize) = (m + pre + d) as u16; }
                *cur.get_unchecked_mut(a) = c + w;
                m += w;
            }
            pos += w;
        } else {
            (i, m, pos) = arm3_take_thick(recs, i, w, a, p, cur, sc, strips, mark, m, pos, next_ep_m);
        }
    }
    (i, m, pos)
}

#[inline(never)]
unsafe fn arm3_pass1_flatq_u16(
    mtf_sc: &ThinCntMtfScratch,
    p: u32,
    sc: &mut FlatQ16Scratch,
    strips: &mut Vec<RawStrip>,
    mark: &mut u32,
) -> u32 {
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        sc.bases[a] = acc;
        cur[a] = acc;
        // +17 guard: 1 possible orig_ptr singleton inside a thick strip + 16-lane AVX2 overrun
        acc += mtf_sc.thin_cnt[a] + 17;
    }
    if sc.buf.len() < acc as usize + 16 {
        sc.buf.resize(acc as usize + 16, 0);
    }
    sc.ep_count = 0;
    strips.clear();
    *mark = 0;
    let recs = &mtf_sc.runs;
    let total = recs.len();
    let (mut i, mut m, mut pos, mut next_ep_m) = (0usize, 0u32, 0u32, EPOCH);
    while i < total {
        let end_i = (i + 256).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = m + chunk_recs * LIMIT < next_ep_m;
        (i, m, pos) = match (no_mark, no_epoch) {
            (true, true) => arm3_process_chunk_avx2::<true, true>(recs, i, end_i, p, &mut cur, sc, strips, mark, m, pos, &mut next_ep_m),
            (true, false) => arm3_process_chunk_avx2::<true, false>(recs, i, end_i, p, &mut cur, sc, strips, mark, m, pos, &mut next_ep_m),
            (false, true) => arm3_process_chunk_avx2::<false, true>(recs, i, end_i, p, &mut cur, sc, strips, mark, m, pos, &mut next_ep_m),
            (false, false) => arm3_process_chunk_avx2::<false, false>(recs, i, end_i, p, &mut cur, sc, strips, mark, m, pos, &mut next_ep_m),
        };
    }
    m
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("repo root");
    let corpus = root.join("corpora/wikidata.bz2");
    let cost_tsv = root.join("research/cost-map/results/block-costs.tsv");

    let open_ids = load_open_block_ids(&cost_tsv);
    let data = std::fs::read(&corpus).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blocks = Vec::with_capacity(233);
    let mut blk_idx = 0usize;
    let mut next_want = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if next_want < open_ids.len() && blk_idx == open_ids[next_want] {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let p = b.orig_ptr;
            let (m, bands_by_byte) = build_exact_bands_from_l(&ll, p);
            let sym_end = if b.syms.last() == Some(&b.eob) { b.syms.len() - 1 } else { b.syms.len() };
            let csyms = CompactSymbols {
                syms: b.syms[..sym_end].iter().map(|&x| x as u8).collect(),
                seq_to_unseq: b.seq_to_unseq,
                max_len: b.max_len,
            };
            blocks.push(BlockBench { csyms, p, m, bands_by_byte });
            next_want += 1;
        }
        blk_idx += 1;
        syms = b.syms;
    }
    assert_eq!(blocks.len(), 233);

    // Exact 233/233 verification across all 4 arms + exact footprint measurement!
    let mut ms0 = MtfShippedScratch::new();
    let mut ms1 = SplitMtfScratch::new();
    let mut ms3 = ThinCntMtfScratch::new();
    let mut oq0 = OutQScratch::new();
    let mut fq1 = FlatQ16Scratch::new();
    let mut fq2 = FlatQ32Scratch::new();
    let mut fq3 = FlatQ16Scratch::new();
    let mut strips3: Vec<RawStrip> = Vec::with_capacity(8192);
    let mut mark3 = 0u32;
    let mut e0 = vec![0u32; 260_000];
    let mut e1 = vec![0u32; 260_000];
    let mut e2 = vec![0u32; 260_000];
    let mut e3 = vec![0u32; 260_000];

    let mut sum_outq_bytes = 0usize;
    let mut max_outq_bytes = 0usize;
    let mut sum_flat16_bytes = 0usize;
    let mut max_flat16_bytes = 0usize;
    let mut outq_fit_256k = 0usize;
    let mut flat16_fit_256k = 0usize;

    for (bi, blk) in blocks.iter().enumerate() {
        let m = blk.m as usize;
        e0[..m].fill(0);
        e1[..m].fill(0);
        e2[..m].fill(0);
        e3[..m].fill(0);

        let n0 = unsafe { mtf_shipped_avx2(&blk.csyms, &mut ms0) };
        let m0 = unsafe { arm0_pass1(&ms0.runs, blk.p, &mut oq0) };
        unsafe { arm0_wire(blk, &oq0, &mut e0[..m]) };

        let outq_b = oq0.next_chunk.len() * STRIDE;
        sum_outq_bytes += outq_b;
        max_outq_bytes = max_outq_bytes.max(outq_b);
        if outq_b <= 256 * 1024 { outq_fit_256k += 1; }

        let n1 = unsafe { mtf_split16_avx2(&blk.csyms, blk.p, &mut ms1) };
        let m1 = unsafe { arm1_pass1_branchless_u16(&ms1, &mut fq1) };
        unsafe { arm1_wire_u16(blk, &fq1, &mut e1[..m]) };

        let flat16_b = (m + 256 * 16) * 2;
        sum_flat16_bytes += flat16_b;
        max_flat16_bytes = max_flat16_bytes.max(flat16_b);
        if flat16_b <= 256 * 1024 { flat16_fit_256k += 1; }

        let m2 = unsafe { arm2_pass1_branchless_u32(&ms1, &mut fq2) };
        unsafe { arm2_wire_u32(blk, &fq2, &mut e2[..m]) };

        let n3 = unsafe { mtf_thincnt_avx2(&blk.csyms, &mut ms3) };
        let m3 = unsafe { arm3_pass1_flatq_u16(&ms3, blk.p, &mut fq3, &mut strips3, &mut mark3) };
        unsafe { arm1_wire_u16(blk, &fq3, &mut e3[..m]) };

        assert_eq!(n0, n1, "blk {} n1 mismatch", bi);
        assert_eq!(n0, n3, "blk {} n3 mismatch", bi);
        assert_eq!(m0, blk.m, "blk {} m0 mismatch", bi);
        assert_eq!(m1, blk.m, "blk {} m1 mismatch", bi);
        assert_eq!(m2, blk.m, "blk {} m2 mismatch", bi);
        assert_eq!(m3, blk.m, "blk {} m3 mismatch", bi);
        assert_eq!(ms0.runs, ms3.runs, "blk {} arm3 runs mismatch", bi);
        for c in 0..256 {
            assert_eq!(ms0.counts[c], ms1.thin_cnt[c] + ms1.thick_cnt[c], "blk {} cnt[{}] mismatch", bi, c);
            assert_eq!(ms0.counts[c], ms3.counts[c], "blk {} arm3 cnt[{}] mismatch", bi, c);
        }
        assert_eq!(oq0.strips, ms1.strips, "blk {} arm1 strips mismatch!", bi);
        assert_eq!(oq0.strips, strips3, "blk {} arm3 strips mismatch!", bi);
        assert_eq!(oq0.mark, ms1.mark, "blk {} arm1 mark mismatch!", bi);
        assert_eq!(oq0.mark, mark3, "blk {} arm3 mark mismatch!", bi);
        assert_eq!(&e0[..m], &e1[..m], "blk {} FlatQ-u16 edges mismatch!", bi);
        assert_eq!(&e0[..m], &e2[..m], "blk {} FlatQ-u32 edges mismatch!", bi);
        assert_eq!(&e0[..m], &e3[..m], "blk {} ThinCnt+FlatQ-u16 edges mismatch!", bi);
    }
    println!("EXACTNESS: 233/233 Open blocks bit-for-bit identical counts, strips, mark, and edges across ALL 4 ARMS!");
    println!(
        "QUEUE FOOTPRINT (233 blks): OutQ16(CHUNK=1008) mean={:.1} KiB max={:.1} KiB (fit<=256KiB L2: {}/233) | FlatQ-u16 mean={:.1} KiB max={:.1} KiB (fit<=256KiB L2: {}/233)",
        sum_outq_bytes as f64 / 233.0 / 1024.0,
        max_outq_bytes as f64 / 1024.0,
        outq_fit_256k,
        sum_flat16_bytes as f64 / 233.0 / 1024.0,
        max_flat16_bytes as f64 / 1024.0,
        flat16_fit_256k,
    );

    // 15 rotated rounds timing MTF, Pass1, Wire separately & combined
    const ROUNDS: usize = 15;
    let mut r_mtf: [Vec<f64>; 4] = Default::default();
    let mut r_p1: [Vec<f64>; 4] = Default::default();
    let mut r_wr: [Vec<f64>; 4] = Default::default();
    let mut r_tot: [Vec<f64>; 4] = Default::default();

    for r in 0..=ROUNDS {
        let order = [r % 4, (r + 1) % 4, (r + 2) % 4, (r + 3) % 4];
        for &arm in &order {
            let (mut t_mtf, mut t_p1, mut t_wr) = (0.0f64, 0.0f64, 0.0f64);
            let mut chk = 0u64;
            for blk in &blocks {
                let m = blk.m as usize;
                match arm {
                    0 => {
                        let a = Instant::now();
                        let n0 = unsafe { mtf_shipped_avx2(&blk.csyms, &mut ms0) };
                        t_mtf += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        let m0 = unsafe { arm0_pass1(&ms0.runs, blk.p, &mut oq0) };
                        t_p1 += b.elapsed().as_nanos() as f64;
                        let c = Instant::now();
                        unsafe { arm0_wire(blk, &oq0, &mut e0[..m]) };
                        t_wr += c.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(n0 as u64 + u64::from(m0) + u64::from(e0[m - 1]));
                    }
                    1 => {
                        let a = Instant::now();
                        let n1 = unsafe { mtf_split16_avx2(&blk.csyms, blk.p, &mut ms1) };
                        t_mtf += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        let m1 = unsafe { arm1_pass1_branchless_u16(&ms1, &mut fq1) };
                        t_p1 += b.elapsed().as_nanos() as f64;
                        let c = Instant::now();
                        unsafe { arm1_wire_u16(blk, &fq1, &mut e1[..m]) };
                        t_wr += c.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(n1 as u64 + u64::from(m1) + u64::from(e1[m - 1]));
                    }
                    2 => {
                        let a = Instant::now();
                        let n2 = unsafe { mtf_split16_avx2(&blk.csyms, blk.p, &mut ms1) };
                        t_mtf += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        let m2 = unsafe { arm2_pass1_branchless_u32(&ms1, &mut fq2) };
                        t_p1 += b.elapsed().as_nanos() as f64;
                        let c = Instant::now();
                        unsafe { arm2_wire_u32(blk, &fq2, &mut e2[..m]) };
                        t_wr += c.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(n2 as u64 + u64::from(m2) + u64::from(e2[m - 1]));
                    }
                    3 => {
                        let a = Instant::now();
                        let n3 = unsafe { mtf_thincnt_avx2(&blk.csyms, &mut ms3) };
                        t_mtf += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        let m3 = unsafe { arm3_pass1_flatq_u16(&ms3, blk.p, &mut fq3, &mut strips3, &mut mark3) };
                        t_p1 += b.elapsed().as_nanos() as f64;
                        let c = Instant::now();
                        unsafe { arm1_wire_u16(blk, &fq3, &mut e3[..m]) };
                        t_wr += c.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(n3 as u64 + u64::from(m3) + u64::from(e3[m - 1]));
                    }
                    _ => unreachable!(),
                }
            }
            black_box(chk);
            if r > 0 {
                r_mtf[arm].push(t_mtf / 1e6);
                r_p1[arm].push(t_p1 / 1e6);
                r_wr[arm].push(t_wr / 1e6);
                r_tot[arm].push((t_mtf + t_p1 + t_wr) / 1e6);
            }
        }
    }

    let names = [
        "Arm 0: Shipped (MTF+OutQ16+Wire)",
        "Arm 1: SplitMtf + FlatQ-u16 + Wire",
        "Arm 2: SplitMtf + FlatQ-u32 + Wire",
        "Arm 3: ThinCntMtf + FlatQ-u16 + Wire",
    ];
    let base_tot = median(r_tot[0].clone());
    println!("\n=== END-TO-END PRODUCER BENCHMARK (233 Open blocks, 15 rotated rounds, median ms, 1x) ===");
    println!("{:<38} | {:>8} | {:>8} | {:>8} | {:>8} | {:>12}", "Arm", "MTF ms", "Pass1 ms", "Wire ms", "Total ms", "vs Shipped");
    println!("{}", "-".repeat(96));
    for arm in 0..4 {
        let mm = median(r_mtf[arm].clone());
        let mp = median(r_p1[arm].clone());
        let mw = median(r_wr[arm].clone());
        let mt = median(r_tot[arm].clone());
        println!(
            "{:<38} | {:8.2} | {:8.2} | {:8.2} | {:8.2} | {:6.3}x ({:+5.1}%)",
            names[arm], mm, mp, mw, mt, mt / base_tot, (mt / base_tot - 1.0) * 100.0
        );
    }
}
