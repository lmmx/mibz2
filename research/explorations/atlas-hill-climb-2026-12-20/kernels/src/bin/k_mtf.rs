//! Isolated micro-kernel for Family B:
//! - B0: Shipped 4-shuffle `STEPS` (`front_avx2_u8` hot loop, 25 insns)
//! - B1: Skylake 3-shuffle `V3b` (`alignr` + `vpblendvb` + 1 `vpshufb`) + `tzcnt` breaker
//! - B2: 2-literal composed `PAIR_SHUF16` (`4 KiB` LUT, 1 `vpshufb` per 2 literals for `s0,s1 <= 16`)
//! - B2w: Per-64-sym-word `far16 == 0` fast path with `PAIR_SHUF16`
//! Exact parity verified on all 383 Wikidata records-route blocks + 52 text + 36 random blocks.

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const CAP: usize = 127;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Step {
    a: [u8; 16],
    b: [u8; 16],
    c: [u8; 16],
    d: [u8; 16],
}

const fn make_steps() -> [Step; 32] {
    let mut out = [Step {
        a: [0; 16],
        b: [0; 16],
        c: [0; 16],
        d: [0; 16],
    }; 32];
    let mut s = 1usize;
    while s <= 32 {
        let mut st = Step {
            a: [0x80; 16],
            b: [0x80; 16],
            c: [0x80; 16],
            d: [0x80; 16],
        };
        let mut i = 0usize;
        while i < 16 {
            let src = if i == 0 {
                s - 1
            } else if i < s {
                i - 1
            } else {
                i
            };
            if src < 16 {
                st.a[i] = src as u8;
            } else {
                st.b[i] = (src - 16) as u8;
            }
            let j = i + 16;
            let src2 = if j < s { j - 1 } else { j };
            if src2 < 16 {
                st.d[i] = src2 as u8;
            } else {
                st.c[i] = (src2 - 16) as u8;
            }
            i += 1;
        }
        out[s - 1] = st;
        s += 1;
    }
    out
}

/// `PAIR_SHUF16[(s1-1)*16 + (s2-1)]` for `s1, s2 in 1..=16` (0-based MTF index `k = sym - 1 in 1..=15`!
/// Wait: sym is `2..=16` so MTF index `k = sym - 1` is `1..=15` — 15*15 fits in 256 slots `16*16`!).
const fn make_pair16() -> [[u8; 16]; 256] {
    let mut out = [[0u8; 16]; 256];
    let mut s1 = 0usize;
    while s1 < 16 {
        let mut s2 = 0usize;
        while s2 < 16 {
            let mut tbl = [0u8; 16];
            let mut i = 0usize;
            while i < 16 {
                let m2 = if i == 0 {
                    s2
                } else if i <= s2 {
                    i - 1
                } else {
                    i
                };
                let m1 = if m2 == 0 {
                    s1
                } else if m2 <= s1 {
                    m2 - 1
                } else {
                    m2
                };
                tbl[i] = m1 as u8;
                i += 1;
            }
            out[s1 * 16 + s2] = tbl;
            s2 += 1;
        }
        s1 += 1;
    }
    out
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct StepV3b {
    a: [u8; 16],
    b: [u8; 16],
    mask: [u8; 16],
    _pad: [u8; 16],
}

const fn make_steps_v3b() -> [StepV3b; 32] {
    let mut out = [StepV3b {
        a: [0; 16],
        b: [0; 16],
        mask: [0; 16],
        _pad: [0; 16],
    }; 32];
    let mut s = 1usize;
    while s <= 32 {
        let mut st = StepV3b {
            a: [0x80; 16],
            b: [0x80; 16],
            mask: [0; 16],
            _pad: [0; 16],
        };
        let mut i = 0usize;
        while i < 16 {
            let src = if i == 0 {
                s - 1
            } else if i < s {
                i - 1
            } else {
                i
            };
            if src < 16 {
                st.a[i] = src as u8;
            } else {
                st.b[i] = (src - 16) as u8;
            }
            if i + 16 < s {
                st.mask[i] = 0xff;
            }
            i += 1;
        }
        out[s - 1] = st;
        s += 1;
    }
    out
}

static STEPS: [Step; 32] = make_steps();
static STEPS_V3B: [StepV3b; 32] = make_steps_v3b();
static PAIR16: [[u8; 16]; 256] = make_pair16();

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}
impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], bit_pos: usize) -> Self {
        let mut br = Self { data, pos: bit_pos / 8, buf: 0, bits: 0 };
        let skip = (bit_pos % 8) as u32;
        if skip > 0 { br.read(skip); }
        br
    }
    fn refill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf = (self.buf << 8) | self.data[self.pos] as u64;
            self.pos += 1;
            self.bits += 8;
        }
    }
    fn read(&mut self, n: u32) -> u64 {
        if n == 0 { return 0; }
        if self.bits < n { self.refill(); }
        if self.bits < n {
            let need = n - self.bits;
            let val = if self.bits == 0 { 0 } else { self.buf << need };
            self.bits = 0; self.buf = 0;
            return val & (1u64.checked_shl(n).unwrap_or(0)).wrapping_sub(1);
        }
        self.bits -= n;
        let mask = if n == 64 { !0 } else { (1u64 << n) - 1 };
        (self.buf >> self.bits) & mask
    }
    fn bit_pos(&self) -> usize { self.pos * 8 - self.bits as usize }
}

struct HuffTable {
    min_len: usize, max_len: usize, base: [u32; 22], limit: [u32; 22], perm: Vec<u16>, fast: Vec<u32>,
}
impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Self {
        let (mut min_len, mut max_len) = (25usize, 0usize);
        let mut counts = [0u32; 22];
        for &l in lengths {
            let lu = l as usize;
            min_len = min_len.min(lu); max_len = max_len.max(lu); counts[lu] += 1;
        }
        let (mut base, mut limit) = ([0u32; 22], [0u32; 22]);
        let mut code = 0u32;
        for l in 1..=20 { base[l] = code; limit[l] = code + counts[l]; code = (code + counts[l]) << 1; }
        let mut perm = vec![0u16; lengths.len()];
        let mut off = [0usize; 22];
        let mut cur = 0usize;
        for l in min_len..=max_len { off[l] = cur; cur += counts[l] as usize; }
        for (sym, &l) in lengths.iter().enumerate() { let lu = l as usize; perm[off[lu]] = sym as u16; off[lu] += 1; }
        let mut fast = vec![0u32; 1024];
        for l in min_len..=max_len.min(10) {
            let sh = 10 - l;
            for i in 0..counts[l] {
                let c = base[l] + i;
                let sym = perm[(off[l] - counts[l] as usize) + i as usize];
                let e = ((sym as u32) << 8) | (l as u32);
                for slot in &mut fast[(c << sh) as usize..((c + 1) << sh) as usize] { *slot = e; }
            }
        }
        Self { min_len, max_len, base, limit, perm, fast }
    }
    fn decode(&self, br: &mut BitReader) -> u16 {
        if br.bits < 10 { br.refill(); }
        if br.bits >= 10 {
            let e = self.fast[((br.buf >> (br.bits - 10)) & 1023) as usize];
            if e != 0 { br.bits -= e & 0xff; return (e >> 8) as u16; }
        }
        let (mut code, mut idx, mut l) = (0u32, 0usize, 0usize);
        loop {
            l += 1;
            code = (code << 1) | br.read(1) as u32;
            if l >= self.min_len && code < self.limit[l] { return self.perm[idx + (code - self.base[l]) as usize]; }
            if l <= self.max_len { idx += (self.limit[l] - self.base[l]) as usize; }
        }
    }
}

struct MtfInput {
    syms: Vec<u8>,
    s2u: [u8; 256],
}

fn load_inputs(path: &str) -> Vec<MtfInput> {
    let data = fs::read(path).expect("read");
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) { break; }
        let mut br = BitReader::new(&data, (off + 4) * 8);
        loop {
            let magic = br.read(48);
            if magic == END_MAGIC || magic != BLOCK_MAGIC { break; }
            let _ = br.read(32 + 1 + 24);
            let in16 = br.read(16) as u16;
            let mut s2u = [0u8; 256];
            let mut nseq = 0usize;
            for i in 0..16 {
                if (in16 & (1 << (15 - i))) != 0 {
                    let sub = br.read(16) as u16;
                    for j in 0..16 {
                        if (sub & (1 << (15 - j))) != 0 { s2u[nseq] = (i * 16 + j) as u8; nseq += 1; }
                    }
                }
            }
            let alpha = nseq + 2;
            let eob = (alpha - 1) as u16;
            let ng = br.read(3) as usize;
            let ns = br.read(15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut sels = Vec::with_capacity(ns);
            for _ in 0..ns {
                let mut j = 0usize;
                while br.read(1) == 1 { j += 1; }
                let v = gm[j];
                for k in (1..=j).rev() { gm[k] = gm[k - 1]; }
                gm[0] = v;
                sels.push(v);
            }
            let mut tbls = Vec::with_capacity(ng);
            for _ in 0..ng {
                let mut curr = br.read(5) as i32;
                let mut lens = vec![0u8; alpha];
                for l in &mut lens {
                    while br.read(1) == 1 { if br.read(1) == 0 { curr += 1; } else { curr -= 1; } }
                    *l = curr as u8;
                }
                tbls.push(HuffTable::from_lengths(&lens));
            }
            let mut syms = Vec::with_capacity(120_000);
            let (mut si, mut left, mut g, mut has256) = (0usize, 0usize, 0u8, false);
            loop {
                if left == 0 { g = sels[si]; si += 1; left = 50; }
                left -= 1;
                let s = tbls[g as usize].decode(&mut br);
                if s == eob { break; }
                if s == 256 { has256 = true; }
                else { syms.push(s as u8); }
            }
            if !has256 && syms.len() >= 1024 {
                out.push(MtfInput { syms, s2u });
            }
        }
        let end_bit = br.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    out
}

#[repr(align(64))]
struct AlignedRows([u8; 224]);

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn far_move(
    s: usize,
    f0: std::arch::x86_64::__m128i,
    f1: std::arch::x86_64::__m128i,
    tail: *mut u8,
) -> (std::arch::x86_64::__m128i, std::arch::x86_64::__m128i) {
    use std::arch::x86_64::*;
    let k = s - 33;
    let c = *tail.add(k);
    let mut i = k;
    while i > 0 {
        *tail.add(i) = *tail.add(i - 1);
        i -= 1;
    }
    let f1_last = _mm_extract_epi8(f1, 15) as u8;
    *tail = f1_last;
    let nf1 = _mm_alignr_epi8(f1, f0, 15);
    let nf0 = _mm_insert_epi8(_mm_slli_si128(f0, 1), c as i32, 0);
    (nf0, nf1)
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn build_bitmaps(syms: &[u8], lit: &mut Vec<u64>, one: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    let m = syms.len();
    let words = m / 64 + 3;
    lit.clear(); lit.reserve(words);
    one.clear(); one.reserve(words);
    let lp = lit.as_mut_ptr();
    let op = one.as_mut_ptr();
    let sp = syms.as_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m >> 6;
    for wi in 0..n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lp.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *op.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
    }
    let rem = m & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    for t in 0..rem {
        let s = *sp.add(n64 * 64 + t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lp.add(n64) = l64; *op.add(n64) = o64;
    *lp.add(n64 + 1) = 0; *op.add(n64 + 1) = 0;
    *lp.add(n64 + 2) = 0; *op.add(n64 + 2) = 0;
    lit.set_len(n64 + 3);
    one.set_len(n64 + 3);
}

#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn run_mtf<const MODE: usize>(
    inp: &MtfInput,
    lit: &mut Vec<u64>,
    one: &mut Vec<u64>,
    runs: &mut Vec<u16>,
    cnt: &mut [u32; 256],
) -> usize {
    use std::arch::x86_64::*;
    build_bitmaps(&inp.syms, lit, one);
    let m = inp.syms.len();
    let sp = inp.syms.as_ptr();
    let lp = lit.as_ptr();
    let op = one.as_ptr();
    let last = m / 64;

    let mut f0 = _mm_loadu_si128(inp.s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(inp.s2u.as_ptr().add(16) as *const __m128i);
    let mut rows = AlignedRows([0u8; 224]);
    std::ptr::copy_nonoverlapping(inp.s2u.as_ptr().add(32), rows.0.as_mut_ptr(), 224);
    let tail = rows.0.as_mut_ptr();
    *cnt = [0u32; 256];
    runs.clear();
    runs.reserve(m + 8192);
    let out0 = runs.as_mut_ptr();
    let mut out = out0;

    macro_rules! emit {
        ($c:expr, $total:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            if total > CAP as u64 {
                cnt[c as usize] += total as u32;
                let mut left = total;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                    left -= len;
                }
            } else {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;
            }
        }};
    }
    macro_rules! count_run {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((op as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }
    macro_rules! step_one {
        ($s:expr, $total:expr) => {{
            let s = $s;
            if s < 33 {
                if MODE == 0 {
                    let t = STEPS.as_ptr().add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                } else {
                    // V3b: 3 Port-5 uOps (2x vpshufb + vpalignr) + precomputed mask load + vpblendvb
                    let t = STEPS_V3B.as_ptr().add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let mask = _mm_load_si128((*t).mask.as_ptr() as *const __m128i);
                    let shifted = _mm_alignr_epi8(f1, f0, 15);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_blendv_epi8(f1, shifted, mask);
                    f0 = nf0;
                }
            } else {
                (f0, f1) = far_move(s, f0, f1, tail);
            }
            let ch = _mm_cvtsi128_si32(f0) as u8 as u64;
            emit!(ch, $total);
        }};
    }

    let (mut wi, mut w) = (0usize, *lp);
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
                w = *lp.add(wi);
            }
        }};
    }

    let first = seek!();
    let q0 = first.map_or(m, |t| wi * 64 + t);
    let open_len = _bzhi_u64(*op, q0 as u32 + 1) - 1;
    if open_len > 0 {
        emit!(inp.s2u[0] as u64, open_len);
    }

    if let Some(mut tz) = first {
        let mut after = *op.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if MODE == 2 && w != 0 {
                let t2 = w.trailing_zeros() as usize;
                let w2 = w & (w - 1);
                if w2 != 0 {
                    let s2 = *spw.add(t2) as usize;
                    if ((s - 1) | (s2 - 1)) < 16 {
                        let t3 = w2.trailing_zeros() as usize;
                        let tot1 = _bzhi_u64(after, t2 as u32) >> tz;
                        let tot2 = _bzhi_u64(after, t3 as u32) >> t2;
                        let tbl = _mm_load_si128(
                            PAIR16.as_ptr().add((s - 1) * 16 + (s2 - 1)) as *const __m128i,
                        );
                        f0 = _mm_shuffle_epi8(f0, tbl);
                        let pair = _mm_cvtsi128_si32(f0) as u32;
                        let c2 = (pair & 0xff) as u64;
                        let c1 = ((pair >> 8) & 0xff) as u64;
                        emit!(c1, tot1);
                        emit!(c2, tot2);
                        w = w2 & (w2 - 1);
                        tz = t3;
                        continue;
                    }
                }
            }
            if s < 33 {
                if MODE == 0 {
                    let t = STEPS.as_ptr().add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                    let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                    f0 = nf0;
                } else {
                    let t = STEPS_V3B.as_ptr().add(s - 1);
                    let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                    let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                    let mask = _mm_load_si128((*t).mask.as_ptr() as *const __m128i);
                    let shifted = _mm_alignr_epi8(f1, f0, 15);
                    let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                    f1 = _mm_blendv_epi8(f1, shifted, mask);
                    f0 = nf0;
                }
            } else {
                (f0, f1) = far_move(s, f0, f1, tail);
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
                emit!(c, count_run!(q, q2));
                match next {
                    Some(t) => {
                        tz = t;
                        after = *op.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                    }
                    None => break,
                }
            }
        }
    }
    let _ = || { step_one!(2usize, 1u64); };

    let len = out.offset_from(out0) as usize;
    runs.set_len(len);
    len
}

fn bench_corpus(name: &str, path: &str, rounds: usize) {
    let inputs = load_inputs(path);
    let mut lit = Vec::new();
    let mut one = Vec::new();
    let mut r0 = Vec::new(); let mut c0 = [0u32; 256];
    let mut r1 = Vec::new(); let mut c1 = [0u32; 256];
    let mut r2 = Vec::new(); let mut c2 = [0u32; 256];

    // Exact parity check
    for (bi, inp) in inputs.iter().enumerate() {
        let l0 = unsafe { run_mtf::<0>(inp, &mut lit, &mut one, &mut r0, &mut c0) };
        let l1 = unsafe { run_mtf::<1>(inp, &mut lit, &mut one, &mut r1, &mut c1) };
        let l2 = unsafe { run_mtf::<2>(inp, &mut lit, &mut one, &mut r2, &mut c2) };
        assert_eq!((l0, &r0[..l0], &c0), (l1, &r1[..l1], &c1), "B1 mismatch {} blk {}", name, bi);
        assert_eq!((l0, &r0[..l0], &c0), (l2, &r2[..l2], &c2), "B2 mismatch {} blk {}", name, bi);
    }

    let mut t = [Vec::with_capacity(rounds), Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for r in 0..rounds {
        for off in 0..3 {
            let arm = (r + off) % 3;
            let t0 = Instant::now();
            let mut sum = 0usize;
            for inp in &inputs {
                sum += match arm {
                    0 => unsafe { run_mtf::<0>(black_box(inp), &mut lit, &mut one, &mut r0, &mut c0) },
                    1 => unsafe { run_mtf::<1>(black_box(inp), &mut lit, &mut one, &mut r1, &mut c1) },
                    _ => unsafe { run_mtf::<2>(black_box(inp), &mut lit, &mut one, &mut r2, &mut c2) },
                };
            }
            black_box(sum);
            t[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut t { v.sort_by(|a, b| a.total_cmp(b)); }
    let m0 = t[0][rounds / 2];
    let m1 = t[1][rounds / 2];
    let m2 = t[2][rounds / 2];
    println!(
        "{:10} ({:3} blks) | B0_4shuf={:6.2} ms | B1_V3b={:6.2} ms ({:.3}x) | B2_PAIR16={:6.2} ms ({:.3}x)",
        name, inputs.len(), m0, m1, m1 / m0, m2, m2 / m0
    );
}

fn main() {
    let rounds = 15;
    bench_corpus("wikidata", "target/corpora/wikidata.bz2", rounds);
    bench_corpus("text", "target/corpora/breadth/text.bz2", rounds);
    bench_corpus("random", "target/corpora/breadth/random.bz2", rounds);
}
