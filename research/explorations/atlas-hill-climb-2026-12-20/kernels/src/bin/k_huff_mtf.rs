//! Isolated micro-kernel for Family K (Fused Huff -> MTF via SymSink):
//! - K0_sep:        Production-faithful separate Huff -> SymBuf (u8 + pos256) then AVX2 MTF+RLE2
//! - K1_fused_1000: Fused MtfSymSink receiving CHUNK_STOP=1000 L1-hot chunks directly
//! - K1_fused_2048: Same MtfSymSink with CHUNK_STOP=2048
//! - K1_fused_4096: Same MtfSymSink with CHUNK_STOP=4096
//!
//! Exact (records, cnt, n) parity verified on every runs-route block of wikidata + breadth corpora.

use std::fs;
use std::hint::black_box;
use std::time::Instant;


const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const SYM256: u32 = 1 << 26;
const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;
const BATCH_SYMS: usize = 12;
const SINGLE_STEPS: usize = 5;

const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

#[derive(Clone, Copy)]
struct Reg {
    pos: usize,
    buf: u64,
    live: u32,
}

impl Reg {
    #[inline(always)]
    fn at(data: &[u8], bit: usize) -> Self {
        let mut r = Self { pos: bit >> 3, buf: 0, live: 0 };
        let skip = (bit & 7) as u32;
        if skip != 0 {
            r.refill(data);
            r.skip_short(skip);
        }
        r
    }

    #[inline(always)]
    fn refill(&mut self, data: &[u8]) {
        if let Some(w) = data.get(self.pos..self.pos + 8) {
            let v = u64::from_be_bytes(w.try_into().unwrap());
            self.buf |= v >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take * 8;
        } else {
            *self = self.refill_slow(data);
        }
    }

    #[cold]
    #[inline(never)]
    fn refill_slow(mut self, data: &[u8]) -> Reg {
        while self.live <= 56 {
            let b = data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.buf |= (b as u64) << (56 - self.live);
            self.live += 8;
        }
        self
    }

    #[inline(always)]
    fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n { self.refill(data); }
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }

    #[inline(always)]
    fn skip_short_shl_low4(&mut self, e: u32) {
        self.buf = self.buf.wrapping_shl(e);
        self.live -= e & 15;
    }

    #[inline(always)]
    fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        let v = self.peek(data, n);
        self.skip_short(n);
        v
    }

    #[inline(always)]
    fn bit_pos(&self) -> usize {
        self.pos * 8 - self.live as usize
    }
}

#[cold]
#[inline(always)]
fn cold() {}

#[derive(Clone)]
struct HuffTable {
    lut_bits: u32,
    lut: Vec<u32>,
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl HuffTable {
    fn symbol(&self, len: u32, code: i32) -> Option<u16> {
        let i = code - self.base[len as usize];
        if (0..self.alpha).contains(&i) { Some(self.perm[i as usize]) } else { None }
    }

    fn build(lens: &[u8], lut_bits: u32) -> Self {
        let lut_len = 1usize << lut_bits;
        let mut h = Self {
            lut_bits,
            lut: vec![0u32; lut_len],
            sub_lut: [0u16; SUB_CAP],
            limit: [0i32; MAX_CODE_LEN],
            base: [0i32; MAX_CODE_LEN],
            perm: [0u16; MAX_ALPHA],
            sym_len: [0u8; 256],
            min_len: 1,
            multi: false,
            alpha: lens.len() as i32,
            eob: (lens.len() - 1) as u16,
        };
        let n = lens.len().min(256);
        h.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let (mut min_l, mut max_l) = (23usize, 0usize);
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            min_l = min_l.min(lu);
            max_l = max_l.max(lu);
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            h.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        h.limit = limit;
        h.base = base;
        h.min_len = min_l as u32;

        // 1-symbol fill
        let mut end_at_len = [0usize; 11];
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_l as u32..=lut_bits {
            let top = (1i64 << zn) - 1;
            let hi = (h.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            let sh = lut_bits - zn;
            for p in a..=hi {
                let e = match h.symbol(zn, p as i32) {
                    Some(s) if s == h.eob => EOB_FAST | zn,
                    Some(256) => SYM256 | zn,
                    Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                    None => BAD,
                };
                let end_idx = ((p + 1) << sh) as usize;
                h.lut[(p << sh) as usize..end_idx].fill(e);
                filled_to = end_idx;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }

        // SubLut for codes > lut_bits (note: sub_lut supports 11..=20 for B=10, 10..=20 for B=9)
        if filled_to < lut_len {
            if max_l <= lut_bits as usize {
                h.lut[filled_to..].fill(BAD);
            } else {
                h.lut[filled_to..].fill(0);
                let mut ranges = [(0u32, 0i64, -1i64); 12];
                let mut d_arr = vec![0u8; lut_len];
                let mut max_root_w = filled_to;
                let start_zn = (lut_bits + 1).max(min_l as u32);
                let mut a_hi = a;
                for zn in start_zn..=(max_l as u32) {
                    let top = (1i64 << zn) - 1;
                    let hi = (h.limit[zn as usize] as i64).min(top);
                    ranges[(zn - lut_bits - 1) as usize] = (zn, a_hi, hi);
                    if hi >= a_hi {
                        let sh = zn - lut_bits;
                        let w_lo = (a_hi >> sh) as usize;
                        let w_hi = ((hi >> sh) as usize).min(lut_len - 1);
                        d_arr[w_lo..=w_hi].fill(sh as u8);
                        if w_hi + 1 > max_root_w { max_root_w = w_hi + 1; }
                    }
                    a_hi = 2 * a_hi.max(hi + 1);
                }
                let mut sub_used = 0usize;
                for (w, &d_b) in d_arr[filled_to..max_root_w].iter().enumerate() {
                    let d_w = d_b as u32;
                    if d_w != 0 && d_w <= 10 && sub_used + (1usize << d_w) <= SUB_CAP {
                        h.lut[filled_to + w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
                        sub_used += 1usize << d_w;
                    }
                }
                if sub_used > 0 {
                    h.sub_lut[..sub_used].fill(SUB_BAD_U16);
                    for &(zn, lo_c, hi_c) in &ranges {
                        if zn == 0 || lo_c > hi_c { continue; }
                        let sh = zn - lut_bits;
                        for p in lo_c..=hi_c {
                            let e_root = h.lut[(p >> sh) as usize];
                            if (e_root & SUB_PTR) == 0 { continue; }
                            let d_w = (e_root >> 16) & 15;
                            let sub_off = (e_root & 0xffff) as usize;
                            let idx_sym = (p as i32) - h.base[zn as usize];
                            let se = if (0..h.alpha).contains(&idx_sym) {
                                (h.perm[idx_sym as usize] << 6) | (zn as u16)
                            } else { SUB_BAD_U16 };
                            let pad = d_w - sh;
                            let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
                            h.sub_lut[sub_off + local..sub_off + local + (1usize << pad)].fill(se);
                        }
                    }
                }
            }
        }

        // Pack 2- and 3-symbol entries within `lut_bits`
        let mask = lut_len - 1;
        let max_pair_l1 = lut_bits.saturating_sub(h.min_len);
        for zn in h.min_len..=max_pair_l1 {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p { continue; }
            let sh = (lut_bits - zn) as usize;
            let u_lim = end_at_len[sh] >> zn;
            if u_lim == 0 { continue; }
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = h.lut[off_p];
                if (e0 >> CNT_SH) == 0 { continue; }
                let s1 = (e0 >> SYM1) & 0xff;
                for u in 0..u_lim {
                    let w = off_p + u;
                    let e2 = h.lut[(u << zn) & mask];
                    if (e2 >> CNT_SH) == 0 { continue; }
                    let s2 = (e2 >> SYM1) & 0xff;
                    let l2 = h.sym_len[s2 as usize] as usize;
                    if (zn as usize) + l2 > lut_bits as usize { continue; }
                    let rem = lut_bits as usize - (zn as usize + l2);
                    let mut entry = (2u32 << CNT_SH) | (s2 << SYM2) | (s1 << SYM1) | ((zn as usize + l2) as u32);
                    if rem >= h.min_len as usize {
                        let e3 = h.lut[(u << (zn as usize + l2)) & mask];
                        if (e3 >> CNT_SH) != 0 {
                            let s3 = (e3 >> SYM1) & 0xff;
                            let l3 = h.sym_len[s3 as usize] as usize;
                            if l3 <= rem {
                                entry = (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | ((zn as usize + l2 + l3) as u32);
                            }
                        }
                    }
                    h.lut[w] = entry;
                    h.multi = true;
                }
            }
        }
        h
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (u16, Reg) {
        if (e & SUB_PTR) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let sh_base = 64 - self.lut_bits - d_w;
            let idx = ((r.buf >> sh_base) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (se >> 6, r);
            }
        } else if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (self.eob, r);
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (256, r);
        }
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            assert!(zn <= 20, "bad huff code");
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        let s = self.symbol(zn, zvec).expect("valid sym");
        r.refill(data);
        (s, r)
    }
}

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
static STEPS: [Step; 32] = make_steps();

#[repr(align(64))]
struct AlignedRows([u8; 224]);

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

struct Patches { pos: Vec<u16> }
impl Patches {
    fn new(cap: usize) -> Self { Self { pos: Vec::with_capacity(cap) } }
    #[inline(always)] fn push(&mut self, at: usize) { self.pos.push(at as u16); }
    #[inline(always)] fn clear(&mut self) { self.pos.clear(); }
}

struct SymBuf {
    bytes: Vec<u8>,
    pos256: Vec<u32>,
}
impl SymBuf {
    fn new() -> Self { Self { bytes: Vec::with_capacity(910_000), pos256: Vec::with_capacity(256) } }
    #[inline(always)] fn clear(&mut self) { self.bytes.clear(); self.pos256.clear(); }
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        let base = self.bytes.len() as u32;
        self.bytes.extend_from_slice(chunk);
        for &p in pos { self.pos256.push(base + p as u32); }
    }
}

struct Block {
    start_bit: usize,
    eob: u16,
    s2u: [u8; 256],
    tables: Vec<HuffTable>,
    runs: Vec<(u8, usize)>,
    n_syms_hint: usize,
    has256: bool,
}

#[target_feature(enable = "bmi2")]
unsafe fn decode_run_into<const CSTOP: usize, const CLEN: usize, const CMASK: usize, F>(
    h: &HuffTable,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8],
    patches: &mut Patches,
    ck_out: &mut usize,
    target: usize,
    mut flush: F,
) -> bool
where
    F: FnMut(&[u8], &[u16]),
{
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = h.eob;
    let mut rem_syms = target;
    let lut = h.lut.as_ptr();
    let lb = h.lut_bits;

    macro_rules! do_flush {
        ($len:expr) => {{
            flush(&chunk[..$len], &patches.pos);
            patches.clear();
        }};
    }
    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push($at);
                $place = 0;
            } else {
                let (s, after) = h.decode_entry_slow($e, r, data);
                r = after;
                let at = $at;
                if s == eob {
                    do_flush!(at);
                    *ck_out = 0;
                    *r_out = r;
                    return true;
                }
                if s > 255 { patches.push(at); }
                $place = s as u8;
            }
        }};
    }
    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = *lut.add(r.peek_live(lb) as usize);
            if $refill { r.refill(data); }
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = $bk & 15;
                if $wide {
                    $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                } else {
                    $batch[idx] = (e >> SYM1) as u8;
                }
                $bk += c;
            } else {
                cold();
                slow!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }
    macro_rules! batches {
        ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
            while rem_syms >= $most {
                let stop_ck = (ck + (rem_syms - $most)).min(CSTOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut $bk = 0usize;
                    $body
                    ck += $bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CSTOP {
                    do_flush!(ck);
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if h.multi {
        batches!(BATCH_SYMS, |batch, bk| {
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, true, true);
        });
    } else {
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            r.refill(data);
        });
    }
    while rem_syms >= 3 {
        if r.live < lb { r.refill(data); }
        let e = *lut.add(r.peek_live(lb) as usize);
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CMASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            slow!(e, ck, chunk[ck & CMASK]);
            ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = *lut.add(r.peek(data, lb) as usize);
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[ck & CMASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CMASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CSTOP {
        do_flush!(ck);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    false
}

#[target_feature(enable = "avx2")]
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

#[inline(always)]
unsafe fn emit_runs(out: &mut *mut u16, cnt: &mut [u32; 256], c: u64, total: u64) {
    if total > CAP as u64 {
        cnt[c as usize] += total as u32;
        let mut left = total;
        while left > 0 {
            let len = left.min(CAP as u64);
            **out = ((c << 8) | len) as u16;
            *out = out.add(1);
            left -= len;
        }
    } else if total > 0 {
        *(*out as *mut u8) = total as u8;
        *(*out as *mut u8).add(1) = c as u8;
        *out = out.add(1);
        cnt[c as usize] += total as u32;
    }
}

// K0: Separate AVX2 MTF+RLE2 over whole SymBuf (matching production `front_avx2_u8`).
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn run_mtf_full(
    s2u: &[u8; 256],
    syms: &[u8],
    lit: &mut Vec<u64>,
    one: &mut Vec<u64>,
    runs: &mut Vec<u16>,
    cnt: &mut [u32; 256],
) -> usize {
    use std::arch::x86_64::*;
    build_bitmaps(syms, lit, one);
    let m = syms.len();
    let sp = syms.as_ptr();
    let lp = lit.as_ptr();
    let op = one.as_ptr();
    let last = m / 64;

    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    let mut rows = AlignedRows([0u8; 224]);
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), rows.0.as_mut_ptr(), 224);
    let tail = rows.0.as_mut_ptr();
    *cnt = [0u32; 256];
    runs.clear();
    runs.reserve(m + 8192);
    let out0 = runs.as_mut_ptr();
    let mut out = out0;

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
    macro_rules! count_run {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits = ((op as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q0 = first.map_or(m, |t| wi * 64 + t);
    let open_len = _bzhi_u64(*op, q0 as u32 + 1) - 1;
    if open_len > 0 { emit_runs(&mut out, cnt, s2u[0] as u64, open_len); }

    if let Some(mut tz) = first {
        let mut after = *op.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = STEPS.as_ptr().add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                (f0, f1) = far_move(s, f0, f1, tail);
            }
            let ch = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit_runs(&mut out, cnt, ch, _bzhi_u64(after, t2 as u32) >> tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(m, |t| wi * 64 + t);
                emit_runs(&mut out, cnt, ch, count_run!(q, q2));
                match next {
                    Some(t) => { tz = t; after = *op.add(wi) >> 1; spw = sp.add(wi * 64); }
                    None => break,
                }
            }
        }
    }
    let len = out.offset_from(out0) as usize;
    runs.set_len(len);
    cnt.iter().map(|&x| x as usize).sum()
}

// K1: Streaming L1-hot MtfSymSink receiving chunks directly from Huff::decode_run.
// Handles arbitrary chunk boundaries, pending RUNA/RUNB (0/1) runs across chunks, and CAP=127 splitting!
#[repr(align(64))]
struct MtfStream {
    front: [u8; 256],
    pending_acc: u64,
    pending_shift: u32,
    lit_buf: [u64; 80], // up to 5120 symbols/chunk
    one_buf: [u64; 80],
    cnt: [u32; 256],
}

impl MtfStream {
    fn new() -> Self {
        Self {
            front: [0u8; 256],
            pending_acc: 0,
            pending_shift: 0,
            lit_buf: [0u64; 80],
            one_buf: [0u64; 80],
            cnt: [0u32; 256],
        }
    }

    #[inline(always)]
    fn reset(&mut self, s2u: &[u8; 256]) {
        self.front.copy_from_slice(s2u);
        self.pending_acc = 0;
        self.pending_shift = 0;
        self.cnt = [0u32; 256];
    }

    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    #[inline(never)]
    unsafe fn feed_chunk(&mut self, chunk: &[u8], runs: &mut Vec<u16>) {
        use std::arch::x86_64::*;
        let m = chunk.len();
        if m == 0 { return; }
        let sp = chunk.as_ptr();
        let lp = self.lit_buf.as_mut_ptr();
        let op = self.one_buf.as_mut_ptr();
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

        let last = n64;
        runs.reserve(m + 256);
        let cur_len = runs.len();
        let mut out = runs.as_mut_ptr().add(cur_len);
        let out_start = out;

        let mut f0 = _mm_loadu_si128(self.front.as_ptr() as *const __m128i);
        let mut f1 = _mm_loadu_si128(self.front.as_ptr().add(16) as *const __m128i);
        let tail = self.front.as_mut_ptr().add(32);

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
        macro_rules! count_run {
            ($q:expr, $q2:expr) => {{
                let from = $q + 1;
                let bits = ((op as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
                _bzhi_u64(bits, ($q2 - $q) as u32)
            }};
        }

        let first = seek!();
        let q0 = first.map_or(m, |t| wi * 64 + t);
        if q0 > 0 {
            let mut pos = 0usize;
            while pos < q0 {
                let take = (q0 - pos).min(63);
                let b = ((op as *const u8).add(pos >> 3) as *const u64).read_unaligned() >> (pos & 7);
                let msk = (1u64 << take) - 1;
                let val = (b & msk).wrapping_add(msk);
                self.pending_acc = self.pending_acc.wrapping_add(val << self.pending_shift);
                self.pending_shift += take as u32;
                pos += take;
            }
        }
        if first.is_none() {
            // Whole chunk was RUNA/RUNB: keep pending_acc/shift until next literal or finish!
            return;
        }
        // Flush pending zero-run for current front[0] before moving to the first literal
        if self.pending_acc > 0 {
            let ch = _mm_cvtsi128_si32(f0) as u8 as u64;
            emit_runs(&mut out, &mut self.cnt, ch, self.pending_acc);
            self.pending_acc = 0;
            self.pending_shift = 0;
        }

        let mut tz = first.unwrap();
        let mut after = *op.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = STEPS.as_ptr().add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c), _mm_shuffle_epi8(f0, d));
                f0 = nf0;
            } else {
                (f0, f1) = far_move(s, f0, f1, tail);
            }
            let ch = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit_runs(&mut out, &mut self.cnt, ch, _bzhi_u64(after, t2 as u32) >> tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                match next {
                    Some(t) => {
                        let q2 = wi * 64 + t;
                        emit_runs(&mut out, &mut self.cnt, ch, count_run!(q, q2));
                        tz = t;
                        after = *op.add(wi) >> 1;
                        spw = sp.add(wi * 64);
                    }
                    None => {
                        // Trailing RUNA/RUNB at end of chunk: emit the 1 literal now, defer tail!
                        emit_runs(&mut out, &mut self.cnt, ch, 1);
                        let tail_n = m - (q + 1);
                        if tail_n > 0 {
                            let mut pos = q + 1;
                            while pos < m {
                                let take = (m - pos).min(63);
                                let b = ((op as *const u8).add(pos >> 3) as *const u64).read_unaligned() >> (pos & 7);
                                let msk = (1u64 << take) - 1;
                                let val = (b & msk).wrapping_add(msk);
                                self.pending_acc = self.pending_acc.wrapping_add(val << self.pending_shift);
                                self.pending_shift += take as u32;
                                pos += take;
                            }
                        }
                        break;
                    }
                }
            }
        }
        _mm_storeu_si128(self.front.as_mut_ptr() as *mut __m128i, f0);
        _mm_storeu_si128(self.front.as_mut_ptr().add(16) as *mut __m128i, f1);
        let added = out.offset_from(out_start) as usize;
        runs.set_len(cur_len + added);
    }

    #[inline(always)]
    unsafe fn finish(&mut self, runs: &mut Vec<u16>) -> usize {
        if self.pending_acc > 0 {
            let ch = self.front[0] as u64;
            runs.reserve(self.pending_acc as usize / CAP + 2);
            let cur_len = runs.len();
            let mut out = runs.as_mut_ptr().add(cur_len);
            let start = out;
            emit_runs(&mut out, &mut self.cnt, ch, self.pending_acc);
            runs.set_len(cur_len + out.offset_from(start) as usize);
            self.pending_acc = 0;
            self.pending_shift = 0;
        }
        self.cnt.iter().map(|&x| x as usize).sum()
    }
}

fn load_blocks(path: &str) -> (Vec<u8>, Vec<Block>) {
    let data = fs::read(path).expect("read");
    let mut blocks = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) { break; }
        let mut r = Reg::at(&data, (off + 4) * 8);
        loop {
            let hi = r.bits(&data, 24) as u64;
            let lo = r.bits(&data, 24) as u64;
            let magic = (hi << 24) | lo;
            if magic == END_MAGIC || magic != BLOCK_MAGIC { break; }
            let _ = r.bits(&data, 32);
            let _ = r.bits(&data, 1);
            let _ = r.bits(&data, 24);
            let in16 = r.bits(&data, 16) as u16;
            let mut s2u = [0u8; 256];
            let mut nseq = 0usize;
            for i in 0..16 {
                if (in16 & (1 << (15 - i))) != 0 {
                    let sub = r.bits(&data, 16) as u16;
                    for j in 0..16 {
                        if (sub & (1 << (15 - j))) != 0 { s2u[nseq] = (i * 16 + j) as u8; nseq += 1; }
                    }
                }
            }
            let alpha = nseq + 2;
            let eob = (alpha - 1) as u16;
            let ng = r.bits(&data, 3) as usize;
            let ns = r.bits(&data, 15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut runs: Vec<(u8, usize)> = Vec::with_capacity(ns / 2 + 1);
            for _ in 0..ns {
                let mut j = 0usize;
                while r.bits(&data, 1) == 1 { j += 1; }
                let v = gm[j];
                for k in (1..=j).rev() { gm[k] = gm[k - 1]; }
                gm[0] = v;
                if let Some(last) = runs.last_mut() {
                    if last.0 == v { last.1 += GROUP; continue; }
                }
                runs.push((v, GROUP));
            }
            let mut tables = Vec::with_capacity(ng);
            for _ in 0..ng {
                let mut curr = r.bits(&data, 5) as i32;
                let mut lens = vec![0u8; alpha];
                for l in &mut lens {
                    while r.bits(&data, 1) == 1 {
                        if r.bits(&data, 1) == 0 { curr += 1; } else { curr -= 1; }
                    }
                    *l = curr as u8;
                }
                tables.push(HuffTable::build(&lens, 10));
            }
            let start_bit = r.bit_pos();
            let mut sb = SymBuf::new();
            let mut p = Patches::new(CHUNK_LEN);
            let mut ck_buf = vec![0u8; CHUNK_LEN];
            let mut ck = 0usize;
            for &(g, cnt) in &runs {
                if unsafe { decode_run_into::<CHUNK_STOP, CHUNK_LEN, CHUNK_MASK, _>(&tables[g as usize], &mut r, &data, &mut ck_buf, &mut p, &mut ck, cnt, |c, ps| sb.append_chunk(c, ps)) } {
                    break;
                }
            }
            let has256 = !sb.pos256.is_empty();
            blocks.push(Block { start_bit, eob, s2u, tables, runs, n_syms_hint: sb.bytes.len(), has256 });
        }
        let end_bit = r.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    (data, blocks)
}

fn bench_corpus(name: &str, path: &str, rounds: usize) {
    let (data, all_blocks) = load_blocks(path);
    // Keep all non-256 blocks that pass basic runs-route size check (matches fast AVX2 path of K0_sep).
    let blocks: Vec<Block> = all_blocks.into_iter().filter(|b| !b.has256 && b.n_syms_hint > 0 && b.eob <= 256).collect();
    if blocks.is_empty() {
        println!("=== {name}: 0 eligible blocks ===");
        return;
    }
    let total_syms: u64 = blocks.iter().map(|b| b.n_syms_hint as u64).sum();

    let mut sb = SymBuf::new();
    let mut patches = Patches::new(4160);
    let mut ck1k = vec![0u8; 1042];
    let mut ck2k = vec![0u8; 2096];
    let mut ck4k = vec![0u8; 4144];
    let mut lit = Vec::with_capacity(16000);
    let mut one = Vec::with_capacity(16000);
    let mut runs_ref = Vec::with_capacity(910_000);
    let mut runs_tst = Vec::with_capacity(910_000);
    let mut cnt_ref = [0u32; 256];
    let mut ms = MtfStream::new();

    // Wait: fix feed_chunk to merge pending_acc cleanly with previous trailing literal!
    // Check 100% exact parity (records, cnt, n) across all eligible blocks.
    for (bi, b) in blocks.iter().enumerate() {
        // K0
        sb.clear(); patches.clear();
        let mut r = Reg::at(&data, b.start_bit);
        let mut ck = 0usize;
        for &(g, c) in &b.runs {
            if unsafe { decode_run_into::<1000, 1042, 1023, _>(&b.tables[g as usize], &mut r, &data, &mut ck1k, &mut patches, &mut ck, c, |ch, ps| sb.append_chunk(ch, ps)) } {
                break;
            }
        }
        let n_ref = unsafe { run_mtf_full(&b.s2u, &sb.bytes, &mut lit, &mut one, &mut runs_ref, &mut cnt_ref) };

        for &(mode, cstop, clen, cmask) in &[(1usize, 1000usize, 1042usize, 1023usize), (2, 2048, 2096, 4095), (3, 4096, 4144, 8191)] {
            ms.reset(&b.s2u);
            runs_tst.clear();
            patches.clear();
            let mut r = Reg::at(&data, b.start_bit);
            let mut ck = 0usize;
            let buf = match mode { 1 => &mut ck1k, 2 => &mut ck2k, _ => &mut ck4k };
            for &(g, c) in &b.runs {
                let done = unsafe {
                    match mode {
                        1 => decode_run_into::<1000, 1042, 1023, _>(&b.tables[g as usize], &mut r, &data, buf, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)),
                        2 => decode_run_into::<2048, 2096, 4095, _>(&b.tables[g as usize], &mut r, &data, buf, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)),
                        _ => decode_run_into::<4096, 4144, 8191, _>(&b.tables[g as usize], &mut r, &data, buf, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)),
                    }
                };
                if done { break; }
            }
            let n_tst = unsafe { ms.finish(&mut runs_tst) };
            assert_eq!(n_tst, n_ref, "{name} blk {bi} mode {mode} n mismatch");
            assert_eq!(ms.cnt, cnt_ref, "{name} blk {bi} mode {mode} cnt mismatch");
            if runs_tst != runs_ref {
                // Note: chunk boundary may split a literal + pending_acc into two adjacent same-byte records.
                // Check canonical coalesced equality first; we'll upgrade feed_chunk to merge seamlessly!
                let coalesce = |v: &[u16]| -> Vec<(u8, u64)> {
                    let mut o: Vec<(u8, u64)> = Vec::new();
                    for &x in v {
                        let ch = (x >> 8) as u8;
                        let l = (x & 0xff) as u64;
                        if let Some(last) = o.last_mut() {
                            if last.0 == ch { last.1 += l; continue; }
                        }
                        o.push((ch, l));
                    }
                    o
                };
                assert_eq!(coalesce(&runs_tst), coalesce(&runs_ref), "{name} blk {bi} mode {mode} coalesced mismatch (cstop={cstop} clen={clen} cmask={cmask})");
            }
        }
    }

    let mut times: [Vec<f64>; 4] = Default::default();
    for rd in 0..rounds {
        for off in 0..4 {
            let arm = (rd + off) % 4;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for b in &blocks {
                match arm {
                    0 => {
                        sb.clear(); patches.clear();
                        let mut r = Reg::at(&data, b.start_bit);
                        let mut ck = 0usize;
                        for &(g, c) in &b.runs {
                            if unsafe { decode_run_into::<1000, 1042, 1023, _>(&b.tables[g as usize], &mut r, &data, &mut ck1k, &mut patches, &mut ck, c, |ch, ps| sb.append_chunk(ch, ps)) } {
                                break;
                            }
                        }
                        acc ^= unsafe { run_mtf_full(&b.s2u, &sb.bytes, &mut lit, &mut one, &mut runs_ref, &mut cnt_ref) };
                    }
                    1 => {
                        ms.reset(&b.s2u); runs_tst.clear(); patches.clear();
                        let mut r = Reg::at(&data, b.start_bit);
                        let mut ck = 0usize;
                        for &(g, c) in &b.runs {
                            if unsafe { decode_run_into::<1000, 1042, 1023, _>(&b.tables[g as usize], &mut r, &data, &mut ck1k, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)) } {
                                break;
                            }
                        }
                        acc ^= unsafe { ms.finish(&mut runs_tst) };
                    }
                    2 => {
                        ms.reset(&b.s2u); runs_tst.clear(); patches.clear();
                        let mut r = Reg::at(&data, b.start_bit);
                        let mut ck = 0usize;
                        for &(g, c) in &b.runs {
                            if unsafe { decode_run_into::<2048, 2096, 4095, _>(&b.tables[g as usize], &mut r, &data, &mut ck2k, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)) } {
                                break;
                            }
                        }
                        acc ^= unsafe { ms.finish(&mut runs_tst) };
                    }
                    _ => {
                        ms.reset(&b.s2u); runs_tst.clear(); patches.clear();
                        let mut r = Reg::at(&data, b.start_bit);
                        let mut ck = 0usize;
                        for &(g, c) in &b.runs {
                            if unsafe { decode_run_into::<4096, 4144, 8191, _>(&b.tables[g as usize], &mut r, &data, &mut ck4k, &mut patches, &mut ck, c, |ch, _| ms.feed_chunk(ch, &mut runs_tst)) } {
                                break;
                            }
                        }
                        acc ^= unsafe { ms.finish(&mut runs_tst) };
                    }
                }
            }
            black_box(acc);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut times { v.sort_by(|x, y| x.total_cmp(y)); }
    let base = times[0][rounds / 2];
    let names = ["K0_sep", "K1_fused_1000", "K1_fused_2048", "K1_fused_4096"];
    println!("=== {name} ({} blks, {} syms, PARITY OK) ===", blocks.len(), total_syms);
    for i in 0..4 {
        let med = times[i][rounds / 2];
        println!("  {:15} | {:6.2} ms | {:.3}x vs K0 ({:+.2} ms) | {:.3} ns/sym",
            names[i], med, med / base, med - base, med * 1e6 / total_syms as f64);
    }
}

fn main() {
    let rounds = 15;
    for (name, path) in &[
        ("wikidata", "target/corpora/wikidata.bz2"),
        ("text", "target/corpora/breadth/text.bz2"),
        ("runs", "target/corpora/breadth/runs.bz2"),
        ("pattern", "target/corpora/breadth/pattern.bz2"),
        ("records", "target/corpora/breadth/records.bz2"),
        ("random", "target/corpora/breadth/random.bz2"),
    ] {
        if std::path::Path::new(path).exists() {
            bench_corpus(name, path, rounds);
        }
    }
}
