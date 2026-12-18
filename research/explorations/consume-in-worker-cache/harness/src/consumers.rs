//! The three consumers, each as a per-piece kernel (a piece is a block on the worker, or a
//! fixed-size chunk of a whole output) plus an in-order resolution that carries state across
//! piece seams. Every arm uses exactly these functions, so the consumer is charged on both
//! sides. `reference_*` are separate, sequential, scalar definitions used only to check them.

// ---------------------------------------------------------------- CRC-32C (the hash)

const POLY_C: u32 = 0x82F6_3B78; // Castagnoli, reflected

/// Raw (un-inverted) CRC-32C register update over `buf` from `crc`, SSE4.2 where present
pub fn crc32c_update(mut crc: u32, buf: &[u8]) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("sse4.2") {
        // SAFETY: SSE4.2 was detected at run time; the function reads only within `buf`.
        return unsafe { crc32c_sse42(crc, buf) };
    }
    for &b in buf {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (POLY_C & (crc & 1).wrapping_neg());
        }
    }
    crc
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse4.2")]
unsafe fn crc32c_sse42(crc: u32, buf: &[u8]) -> u32 {
    use std::arch::x86_64::{_mm_crc32_u64, _mm_crc32_u8};
    // three independent lanes over thirds of each 3 KiB stripe, joined by `shift`, so the
    // 3-cycle crc32 latency is hidden (the usual construction); a short tail runs on one lane
    const STRIPE: usize = 3 * 1024;
    let mut c = crc as u64;
    let mut chunks = buf.chunks_exact(STRIPE);
    for s in &mut chunks {
        let (a, rest) = s.split_at(1024);
        let (b, d) = rest.split_at(1024);
        let (mut ca, mut cb, mut cd) = (c, 0u64, 0u64);
        for i in (0..1024).step_by(8) {
            // SAFETY: i + 8 <= 1024 for each third
            let wa = u64::from_le_bytes(a[i..i + 8].try_into().unwrap());
            let wb = u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
            let wd = u64::from_le_bytes(d[i..i + 8].try_into().unwrap());
            ca = _mm_crc32_u64(ca, wa);
            cb = _mm_crc32_u64(cb, wb);
            cd = _mm_crc32_u64(cd, wd);
        }
        // ca·x^(2048·8) ⊕ cb·x^(1024·8) ⊕ cd  (raw register combine; zero-seeded b, d)
        let t = shift_tables();
        c = (t.apply(t.apply(ca as u32) ^ cb as u32) ^ cd as u32) as u64;
    }
    let rest = chunks.remainder();
    let mut w = rest.chunks_exact(8);
    for x in &mut w {
        c = _mm_crc32_u64(c, u64::from_le_bytes(x.try_into().unwrap()));
    }
    let mut c = c as u32;
    for &b in w.remainder() {
        c = _mm_crc32_u8(c, b);
    }
    c
}

/// The shift-by-1024-zero-bytes operator, byte-sliced: four 256-entry tables, built once
struct ShiftTables([[u32; 256]; 4]);

impl ShiftTables {
    #[inline(always)]
    fn apply(&self, c: u32) -> u32 {
        self.0[0][(c & 0xff) as usize]
            ^ self.0[1][((c >> 8) & 0xff) as usize]
            ^ self.0[2][((c >> 16) & 0xff) as usize]
            ^ self.0[3][(c >> 24) as usize]
    }
}

fn shift_tables() -> &'static ShiftTables {
    static T: std::sync::OnceLock<ShiftTables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [[0u32; 256]; 4];
        for (k, tk) in t.iter_mut().enumerate() {
            for (v, e) in tk.iter_mut().enumerate() {
                *e = shift((v as u32) << (8 * k), 1024);
            }
        }
        ShiftTables(t)
    })
}

/// `crc` advanced over `n` zero bytes (raw register), by repeated squaring of the
/// one-zero-byte operator; O(32·32·log n). Exact for any n.
pub fn shift(crc: u32, n: u64) -> u32 {
    // the operator for one zero bit, then one zero byte
    fn mul(m: &[u32; 32], v: u32) -> u32 {
        let mut r = 0;
        let mut v = v;
        let mut i = 0;
        while v != 0 {
            if v & 1 != 0 {
                r ^= m[i];
            }
            v >>= 1;
            i += 1;
        }
        r
    }
    fn square(m: &[u32; 32]) -> [u32; 32] {
        let mut r = [0u32; 32];
        for i in 0..32 {
            r[i] = mul(m, m[i]);
        }
        r
    }
    let mut op = [0u32; 32];
    op[0] = POLY_C;
    for i in 1..32 {
        op[i] = 1 << (i - 1);
    }
    // op = one zero bit; square three times = one zero byte
    let mut op = square(&square(&square(&op)));
    let (mut crc, mut n) = (crc, n);
    while n != 0 {
        if n & 1 != 0 {
            crc = mul(&op, crc);
        }
        n >>= 1;
        if n != 0 {
            op = square(&op);
        }
    }
    crc
}

/// raw CRC of A‖B from raw CRC of A (seeded `!0` as the stream start, or the running value)
/// and raw zero-seeded CRC of B of length `len_b`
pub fn crc_append(crc_a: u32, crc_b_zero_seeded: u32, len_b: u64) -> u32 {
    shift(crc_a, len_b) ^ crc_b_zero_seeded
}

pub fn reference_crc32c(data: &[u8]) -> u32 {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ POLY_C } else { c >> 1 };
        }
        *e = c;
    }
    let mut c = !0u32;
    for &b in data {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

// ---------------------------------------------------------------- newline index

/// local offsets of b'\n' in `buf`, appended to `out`
pub fn newlines(buf: &[u8], out: &mut Vec<u32>) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: AVX2 and BMI1 were detected at run time; reads stay within `buf` (below).
        return unsafe { newlines_avx2(buf, out) };
    }
    out.extend(
        buf.iter()
            .enumerate()
            .filter(|(_, &b)| b == b'\n')
            .map(|(i, _)| i as u32),
    );
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1")]
unsafe fn newlines_avx2(buf: &[u8], out: &mut Vec<u32>) {
    use std::arch::x86_64::*;
    let nl = _mm256_set1_epi8(b'\n' as i8);
    let mut i = 0;
    while i + 64 <= buf.len() {
        // in bounds: the two 32-byte unaligned loads cover buf[i..i + 64], i + 64 <= len
        let p = buf.as_ptr().add(i);
        let a = _mm256_loadu_si256(p as *const __m256i);
        let b = _mm256_loadu_si256(p.add(32) as *const __m256i);
        let ma = _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, nl)) as u32 as u64;
        let mb = _mm256_movemask_epi8(_mm256_cmpeq_epi8(b, nl)) as u32 as u64;
        let mut m = ma | (mb << 32);
        while m != 0 {
            out.push(i as u32 + m.trailing_zeros());
            m &= m - 1;
        }
        i += 64;
    }
    for (j, &c) in buf[i..].iter().enumerate() {
        if c == b'\n' {
            out.push((i + j) as u32);
        }
    }
}

/// append a piece's local newline offsets at `base` to the whole index
pub fn resolve_newlines(local: &[u32], base: u64, index: &mut Vec<u64>) {
    index.extend(local.iter().map(|&o| base + o as u64));
}

pub fn reference_newlines(data: &[u8]) -> Vec<u64> {
    data.iter()
        .enumerate()
        .filter(|(_, &b)| b == b'\n')
        .map(|(i, _)| i as u64)
        .collect()
}

// ---------------------------------------------------------------- JSON structural tokeniser
//
// Definition (sequential): a byte is escaped if it follows an odd run of backslashes; a quote
// that is not escaped toggles "in string"; the tokens are every unescaped opening quote and
// every one of `{ } [ ] : ,` outside a string. The deliverable is the token statistics below:
// counts by kind, the sum and sum of squares of token positions (wrapping), and the nesting
// depth's final value, maximum and minimum (brackets and braces together).
//
// Seams: a piece is tokenised once without knowing its entry state. Every token candidate's
// classification under "entered inside a string" is the complement of its classification
// under "entered outside", so both are accumulated at once (`Acc[0]`, `Acc[1]`). The entry
// escape flips the escape status of exactly one byte, the first byte after the piece's leading
// backslash run; if that byte is a quote, its realness and the string parity after it flip,
// which the resolution applies from the recorded `lead`.

pub const KINDS: usize = 7; // { } [ ] : , "

fn kind(b: u8) -> usize {
    match b {
        b'{' => 0,
        b'}' => 1,
        b'[' => 2,
        b']' => 3,
        b':' => 4,
        b',' => 5,
        _ => 6,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Acc {
    pub kinds: [u64; KINDS],
    pub sum: u64,
    pub sum_sq: u64,
    pub depth: i64,
    pub max_depth: i64,
    pub min_depth: i64,
}

impl Acc {
    #[inline(always)]
    fn add(&mut self, off: u64, k: usize) {
        self.kinds[k] += 1;
        self.sum = self.sum.wrapping_add(off);
        self.sum_sq = self.sum_sq.wrapping_add(off.wrapping_mul(off));
        match k {
            0 | 2 => {
                self.depth += 1;
                self.max_depth = self.max_depth.max(self.depth);
            }
            1 | 3 => {
                self.depth -= 1;
                self.min_depth = self.min_depth.min(self.depth);
            }
            _ => {}
        }
    }
    /// self then `p` whose offsets are relative to `base`
    fn append(&mut self, p: &Acc, base: u64) {
        let n: u64 = p.kinds.iter().sum();
        for i in 0..KINDS {
            self.kinds[i] += p.kinds[i];
        }
        // Σ(base+o) = n·base + Σo ; Σ(base+o)² = n·base² + 2·base·Σo + Σo²
        self.sum = self.sum.wrapping_add(n.wrapping_mul(base)).wrapping_add(p.sum);
        self.sum_sq = self
            .sum_sq
            .wrapping_add(n.wrapping_mul(base.wrapping_mul(base)))
            .wrapping_add(base.wrapping_mul(2).wrapping_mul(p.sum))
            .wrapping_add(p.sum_sq);
        self.max_depth = self.max_depth.max(self.depth + p.max_depth);
        self.min_depth = self.min_depth.min(self.depth + p.min_depth);
        self.depth += p.depth;
    }
}

/// One piece's tokenisation, both entry-string assumptions at once
#[derive(Clone, Debug, Default)]
pub struct TokPiece {
    pub len: u64,
    /// accumulators for entry "outside" (0) and "inside" (1), excluding the lead quote
    pub acc: [Acc; 2],
    /// real-quote parity under entry escape false
    pub parity: bool,
    /// leading backslash run length, and whether the byte after it is a quote
    pub lead: u64,
    pub lead_quote: bool,
    /// trailing backslash run length
    pub trail: u64,
    /// the accumulators for candidates after the lead quote only (needed when the entry
    /// escape flips the parity after it): for entry outside (0) / inside (1)
    pub after: [Acc; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TokState {
    pub in_string: bool,
    pub escaped: bool,
    pub at: u64,
    pub acc: Acc,
}

/// simdjson's odd-backslash escape finder over one 64-byte mask
#[inline(always)]
fn find_escaped(backslash: u64, prev_escaped: &mut u64) -> u64 {
    let backslash = backslash & !*prev_escaped;
    let follows_escape = (backslash << 1) | *prev_escaped;
    const EVEN: u64 = 0x5555_5555_5555_5555;
    let odd_starts = backslash & !EVEN & !follows_escape;
    let (seq_even, overflow) = odd_starts.overflowing_add(backslash);
    *prev_escaped = overflow as u64;
    let invert = seq_even << 1;
    (EVEN ^ invert) & follows_escape
}

#[inline(always)]
fn prefix_xor(mut x: u64) -> u64 {
    x ^= x << 1;
    x ^= x << 2;
    x ^= x << 4;
    x ^= x << 8;
    x ^= x << 16;
    x ^= x << 32;
    x
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn masks64(p: *const u8) -> (u64, u64, u64) {
    use std::arch::x86_64::*;
    let a = _mm256_loadu_si256(p as *const __m256i);
    let b = _mm256_loadu_si256(p.add(32) as *const __m256i);
    let eq = |v: __m256i, c: u8| _mm256_cmpeq_epi8(v, _mm256_set1_epi8(c as i8));
    let mm = |v: __m256i| _mm256_movemask_epi8(v) as u32 as u64;
    let st = |v: __m256i| {
        // { } [ ] : ,   ({ = 0x7b, } = 0x7d, [ = 0x5b, ] = 0x5d: x | 0x20 ∈ {0x7b, 0x7d})
        let lo = _mm256_or_si256(v, _mm256_set1_epi8(0x20));
        let br = _mm256_or_si256(eq(lo, 0x7b), eq(lo, 0x7d));
        _mm256_or_si256(br, _mm256_or_si256(eq(v, b':'), eq(v, b',')))
    };
    let bs = mm(eq(a, b'\\')) | (mm(eq(b, b'\\')) << 32);
    let q = mm(eq(a, b'"')) | (mm(eq(b, b'"')) << 32);
    let s = mm(st(a)) | (mm(st(b)) << 32);
    (bs, q, s)
}

fn masks64_scalar(c: &[u8; 64]) -> (u64, u64, u64) {
    let (mut bs, mut q, mut s) = (0u64, 0u64, 0u64);
    for (i, &b) in c.iter().enumerate() {
        bs |= ((b == b'\\') as u64) << i;
        q |= ((b == b'"') as u64) << i;
        s |= (matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') as u64) << i;
    }
    (bs, q, s)
}

/// Tokenise one piece without its entry state
pub fn tokenise(buf: &[u8]) -> TokPiece {
    let n = buf.len();
    let lead = buf.iter().take_while(|&&b| b == b'\\').count();
    let lead_quote = lead < n && buf[lead] == b'"';
    let trail = buf.iter().rev().take_while(|&&b| b == b'\\').count();
    let mut p = TokPiece {
        len: n as u64,
        lead: lead as u64,
        lead_quote,
        trail: trail as u64,
        ..TokPiece::default()
    };
    let avx2 = cfg!(target_arch = "x86_64") && std::is_x86_feature_detected!("avx2");
    let mut prev_esc = 0u64;
    let mut prev_in = 0u64; // all ones when inside
    let mut i = 0usize;
    let mut tail = [b' '; 64];
    while i < n {
        let (bs, q, s, valid) = if i + 64 <= n {
            let m = if avx2 {
                // SAFETY: AVX2 detected at run time (`avx2`); masks64 reads exactly
                // buf[i..i + 64], and i + 64 <= n here.
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    masks64(buf.as_ptr().add(i))
                }
                #[cfg(not(target_arch = "x86_64"))]
                unreachable!()
            } else {
                masks64_scalar(buf[i..i + 64].try_into().unwrap())
            };
            (m.0, m.1, m.2, !0u64)
        } else {
            let r = n - i;
            tail = [b' '; 64];
            tail[..r].copy_from_slice(&buf[i..]);
            let m = masks64_scalar(&tail);
            (m.0, m.1, m.2, (1u64 << r) - 1)
        };
        let esc = find_escaped(bs, &mut prev_esc);
        let real_q = q & !esc & valid;
        let ins = prefix_xor(real_q) ^ prev_in;
        prev_in = ((ins as i64) >> 63) as u64;
        p.parity ^= real_q.count_ones() & 1 == 1;
        let mut cand = (s | real_q) & valid;
        // flag = in-string bit XOR is-quote; kept under entry e iff flag == e
        let flag = ins ^ real_q;
        while cand != 0 {
            let b = cand.trailing_zeros();
            let off = (i + b as usize) as u64;
            let k = kind(buf[off as usize]);
            let f = (flag >> b) & 1;
            let is_lead = lead_quote && off == lead as u64;
            if !is_lead {
                p.acc[f as usize].add(off, k);
                if lead_quote && off > lead as u64 {
                    p.after[f as usize].add(off, k);
                }
            }
            cand &= cand - 1;
        }
        i += 64;
    }
    p
}

/// Fold one piece, in stream order, into the running state
pub fn resolve_tok(st: &mut TokState, p: &TokPiece) {
    let base = st.at;
    let e = st.in_string as usize;
    // the lead quote's realness under escape false: real iff the backslash run before it is even
    let lead_real0 = p.lead_quote && p.lead % 2 == 0;
    let toggle = st.escaped && p.lead_quote; // entry escape flips the lead byte's escape
    let lead_real = if toggle { !lead_real0 } else { lead_real0 };
    if !toggle {
        // the lead quote (excluded from acc) is a token iff real and opening: before it, only
        // backslashes, so the state before it is the entry state
        if lead_real && !st.in_string {
            let mut one = Acc::default();
            one.add(p.lead, 6);
            st.acc.append(&one, base);
        }
        st.acc.append(&p.acc[e], base);
    } else {
        // candidates before the lead: none (only backslashes). The lead quote is real iff
        // `lead_real`, opening iff entered outside. After it, the string parity differs from
        // the base computation by one, so the other assumption's classification applies.
        if lead_real && !st.in_string {
            let mut one = Acc::default();
            one.add(p.lead, 6);
            st.acc.append(&one, base);
        }
        st.acc.append(&p.after[1 - e], base);
    }
    let parity = p.parity ^ toggle;
    st.in_string ^= parity;
    st.escaped = if p.trail == p.len {
        st.escaped ^ (p.len % 2 == 1)
    } else {
        p.trail % 2 == 1
    };
    st.at += p.len;
}

pub fn reference_tok(data: &[u8]) -> Acc {
    let mut a = Acc::default();
    let (mut esc, mut ins) = (false, false);
    for (i, &b) in data.iter().enumerate() {
        let escaped = esc;
        esc = false;
        if b == b'\\' && !escaped {
            esc = true;
            continue;
        }
        if b == b'"' && !escaped {
            if !ins {
                a.add(i as u64, 6);
            }
            ins = !ins;
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') && !ins {
            a.add(i as u64, kind(b));
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces_tok(data: &[u8], cuts: &[usize]) -> Acc {
        let mut st = TokState::default();
        let mut at = 0;
        for &c in cuts.iter().chain(std::iter::once(&data.len())) {
            let p = tokenise(&data[at..c]);
            resolve_tok(&mut st, &p);
            at = c;
        }
        st.acc
    }

    #[test]
    fn tok_seams_exhaustive_small() {
        // every cut of short adversarial strings, one and two cuts
        let cases: &[&[u8]] = &[
            br#"{"a":"b\"c,d","e":[1,2,{"f":"\\"}]}"#,
            br#"\\\"{"x\\\\":"y\\\""}"#,
            br#"[\"\\"\\\\\",:{}]"#,
            b"\\\\\\\\\"\\\\\"{}",
            br#""""""{"\"":"\\\\\\"}"#,
        ];
        for d in cases {
            let want = reference_tok(d);
            for i in 0..=d.len() {
                assert_eq!(pieces_tok(d, &[i]), want, "{:?} cut {i}", std::str::from_utf8(d));
                for j in i..=d.len() {
                    assert_eq!(pieces_tok(d, &[i, j]), want);
                }
            }
        }
    }

    #[test]
    fn tok_random_long() {
        let mut x = 0x9e3779b97f4a7c15u64;
        let alpha = b"{}[]:,\"\\ab\n";
        let d: Vec<u8> = (0..20_000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                alpha[(x % alpha.len() as u64) as usize]
            })
            .collect();
        let want = reference_tok(&d);
        for step in [1usize, 2, 3, 63, 64, 65, 127, 1000, 4097] {
            let cuts: Vec<usize> = (step..d.len()).step_by(step).collect();
            assert_eq!(pieces_tok(&d, &cuts), want, "step {step}");
        }
    }

    #[test]
    fn crc_combine() {
        let d: Vec<u8> = (0..100_000u32).map(|i| (i * 2654435761u32 >> 13) as u8).collect();
        let want = reference_crc32c(&d);
        for cut in [0, 1, 7, 8, 3071, 3072, 3073, 50_000, 100_000] {
            let a = crc32c_update(!0, &d[..cut]);
            let b = crc32c_update(0, &d[cut..]);
            assert_eq!(!crc_append(a, b, (d.len() - cut) as u64), want, "cut {cut}");
        }
        assert_eq!(reference_crc32c(b"123456789"), 0xE306_9283);
    }

    #[test]
    fn newlines_match() {
        let d: Vec<u8> = (0..10_000u32).map(|i| if i % 37 == 0 { b'\n' } else { b'x' }).collect();
        let mut v = Vec::new();
        newlines(&d, &mut v);
        let got: Vec<u64> = v.iter().map(|&o| o as u64).collect();
        assert_eq!(got, reference_newlines(&d));
    }
}
