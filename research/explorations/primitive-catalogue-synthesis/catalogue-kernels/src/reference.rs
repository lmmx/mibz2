//! Clean-room safe Rust reference implementations for all catalogue primitives.
//!
//! Zero unsafe code (`#![forbid(unsafe_code)]`). Every algorithm is implemented
//! strictly from the cited source specification or published paper (zero vendored
//! third-party code; zero code derived from GPL-3.0 sdsl-lite).

#![forbid(unsafe_code)]

/// Bitmask-to-index extraction (cf. simdjson, Apache-2.0, 3964a5a2).
pub fn bitmask_to_indices(masks: &[u64], out: &mut Vec<u32>) -> usize {
    let start = out.len();
    for (wi, &m0) in masks.iter().enumerate() {
        let base = (wi as u32) * 64;
        let mut m = m0;
        while m != 0 {
            let tz = m.trailing_zeros();
            out.push(base + tz);
            m &= m - 1;
        }
    }
    out.len() - start
}

/// Carryless 64-bit prefix-XOR (cf. simdjson haswell/bitmask.h, Apache-2.0, 3964a5a2).
pub fn prefix_xor_64(mask: u64) -> u64 {
    let mut x = mask;
    x ^= x << 1;
    x ^= x << 2;
    x ^= x << 4;
    x ^= x << 8;
    x ^= x << 16;
    x ^= x << 32;
    x
}

pub fn prefix_xor_batch(masks: &[u64], out: &mut [u64]) {
    for (dst, &m) in out.iter_mut().zip(masks.iter()) {
        *dst = prefix_xor_64(m);
    }
}

/// Two-nibble byte-class classifier (Langdale & Lemire VLDB 2019; simdjson, Apache-2.0).
pub fn nibble_classify(bytes: &[u8], lo_lut: &[u8; 16], hi_lut: &[u8; 16], out: &mut [u8]) {
    for (dst, &b) in out.iter_mut().zip(bytes.iter()) {
        *dst = lo_lut[(b & 0x0f) as usize] & hi_lut[(b >> 4) as usize];
    }
}

/// Count occurrences of `target` byte in `bytes`.
pub fn count_eq_u8(bytes: &[u8], target: u8) -> u32 {
    let mut c = 0u32;
    for &b in bytes {
        c += (b == target) as u32;
    }
    c
}

/// Zero-run (RLE2) scanner returning maximal run lengths of 0-bytes and non-zeros.
pub fn zero_run_scan(data: &[u8], out_lens: &mut Vec<u32>) -> usize {
    let start = out_lens.len();
    let mut i = 0;
    while i < data.len() {
        if data[i] == 0 {
            let s = i;
            while i < data.len() && data[i] == 0 {
                i += 1;
            }
            out_lens.push((i - s) as u32);
        } else {
            i += 1;
        }
    }
    out_lens.len() - start
}

/// Stream compaction (stable filter_pack) for u8 using per-byte mask bit.
pub fn compact_u8(vals: &[u8], mask_bits: &[u64], out: &mut Vec<u8>) -> usize {
    let start = out.len();
    for (wi, chunk) in vals.chunks(64).enumerate() {
        let m = mask_bits.get(wi).copied().unwrap_or(0);
        for (bi, &v) in chunk.iter().enumerate() {
            if (m >> bi) & 1 != 0 {
                out.push(v);
            }
        }
    }
    out.len() - start
}

/// Stream compaction (stable filter_pack) for u32 using per-element mask bit.
pub fn compact_u32(vals: &[u32], mask_bits: &[u64], out: &mut Vec<u32>) -> usize {
    let start = out.len();
    for (wi, chunk) in vals.chunks(64).enumerate() {
        let m = mask_bits.get(wi).copied().unwrap_or(0);
        for (bi, &v) in chunk.iter().enumerate() {
            if (m >> bi) & 1 != 0 {
                out.push(v);
            }
        }
    }
    out.len() - start
}

/// Exclusive prefix sum over u32 slice (wrapping). Returns total sum.
pub fn exclusive_prefix_sum_u32(vals: &[u32], out: &mut [u32]) -> u32 {
    let mut acc = 0u32;
    for (dst, &v) in out.iter_mut().zip(vals.iter()) {
        *dst = acc;
        acc = acc.wrapping_add(v);
    }
    acc
}

/// 16-lane prefix sum returning non-empty bitmask (cf. libsais v2.12.3 prefix_bigrams, Apache-2.0).
pub fn prefix_bigrams_16(vals: &[u32; 16], sum: &mut u32, out: &mut [u32; 16]) -> u16 {
    let mut s = *sum;
    let mut nz = 0u16;
    for i in 0..16 {
        let v = vals[i];
        out[i] = s;
        if v != 0 {
            nz |= 1 << i;
        }
        s = s.wrapping_add(v);
    }
    *sum = s;
    nz
}

/// Inclusive head-flagged segmented prefix sum (Blelloch 1990).
pub fn segmented_scan_add(vals: &[u32], heads: &[u8], out: &mut [u32]) {
    let mut acc = 0u32;
    for ((dst, &v), &h) in out.iter_mut().zip(vals.iter()).zip(heads.iter()) {
        acc = if h != 0 { v } else { acc.wrapping_add(v) };
        *dst = acc;
    }
}

/// 4-way tiled histogram (CPU adaptation of libcubwt chunked histogram, Apache-2.0 algo).
pub fn tiled_histogram_u8(bytes: &[u8], counts: &mut [u32; 256]) {
    counts.fill(0);
    let mut c0 = [0u32; 256];
    let mut c1 = [0u32; 256];
    let mut c2 = [0u32; 256];
    let mut c3 = [0u32; 256];
    let chunks = bytes.chunks_exact(4);
    let rem = chunks.remainder();
    for ch in chunks {
        c0[ch[0] as usize] += 1;
        c1[ch[1] as usize] += 1;
        c2[ch[2] as usize] += 1;
        c3[ch[3] as usize] += 1;
    }
    for &b in rem {
        c0[b as usize] += 1;
    }
    for i in 0..256 {
        counts[i] = c0[i] + c1[i] + c2[i] + c3[i];
    }
}

/// Bigram histogram across F-buckets (cf. libsais v2.12.3, Apache-2.0).
pub fn bigram_histogram(ll: &[u8], bucket1: &[u32; 256], bucket2: &mut [u32; 65_536]) {
    bucket2.fill(0);
    let n = ll.len();
    for c in 0..256 {
        let lo = bucket1[c] as usize;
        let hi = if c + 1 < 256 { bucket1[c + 1] as usize } else { n };
        let hi = hi.min(n);
        if lo >= hi {
            continue;
        }
        let base = c << 8;
        for &b in &ll[lo..hi] {
            bucket2[base | b as usize] += 1;
        }
    }
}

/// Cache-blocked 256x256 u32 transpose (cf. libsais v2.12.3, Apache-2.0).
pub fn transpose_256_u32(src: &[u32; 65_536], dst: &mut [u32; 65_536]) {
    const T: usize = 16;
    for ii in (0..256).step_by(T) {
        for jj in (0..256).step_by(T) {
            for i in ii..ii + T {
                let row = i << 8;
                for j in jj..jj + T {
                    dst[(j << 8) | i] = src[row | j];
                }
            }
        }
    }
}

/// Coarse first_symbols table (row >> 5) + symbol_ends (cf. libsais v2.12.3, Apache-2.0).
pub fn build_first_symbols_coarse(
    bucket1: &[u32; 256],
    n: usize,
    first: &mut Vec<u8>,
    ends: &mut [u32; 256],
) {
    let size = (n >> 5) + 1;
    first.clear();
    first.resize(size, 0);
    let mut cell = 0usize;
    for sym in 0..256 {
        let lo = bucket1[sym] as usize;
        let hi = if sym + 1 < 256 { bucket1[sym + 1] as usize } else { n };
        let hi = hi.min(n);
        ends[sym] = hi as u32;
        if hi > lo {
            while cell < size && (cell << 5) < hi {
                first[cell] = sym as u8;
                cell += 1;
            }
        }
    }
}

#[inline(always)]
pub fn lookup_first_symbol_coarse(first: &[u8], ends: &[u32; 256], row: u32) -> u8 {
    let mut c = first[(row >> 5) as usize] as usize;
    while c < 255 && ends[c] <= row {
        c += 1;
    }
    c as u8
}

/// Bigram LF^2 packed table: P[r] = (psi^2(r) << 8) | F(psi(r)) (cf. libsais v2.12.3, Apache-2.0).
pub fn build_bipsi_symbol_rows(ll: &[u8], counts: &[u32; 256], out: &mut [u32]) {
    let n = ll.len();
    assert_eq!(out.len(), n);
    let mut b1 = [0u32; 256];
    let mut s = 0u32;
    for c in 0..256 {
        b1[c] = s;
        s += counts[c];
    }
    let mut cur = b1;
    let mut lf = vec![0u32; n];
    for (i, &ch) in ll.iter().enumerate() {
        let r = cur[ch as usize];
        lf[i] = r;
        cur[ch as usize] = r + 1;
    }
    let mut psi = vec![0u32; n];
    for (i, &r) in lf.iter().enumerate() {
        psi[r as usize] = i as u32;
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        let lo = b1[c] as usize;
        let hi = lo + counts[c] as usize;
        f_byte[lo..hi].fill(c as u8);
    }
    for r in 0..n {
        let p1 = psi[r] as usize;
        let p2 = psi[p1];
        out[r] = (p2 << 8) | (f_byte[p1] as u32);
    }
}

/// Run-lanes LF table build (scalar reference matching (ll[s] | (cursor << 8))).
pub fn run_lanes_scatter(ll: &[u8], counts: &[u32; 256], tt: &mut [u32]) {
    assert!(ll.len() <= (1usize << 24), "run_lanes_scatter supports at most 2^24 rows");
    let mut cur = [0usize; 256];
    let mut end = [0usize; 256];
    let mut sum = 0usize;
    for i in 0..256 {
        cur[i] = sum;
        sum = sum.checked_add(counts[i] as usize).expect("counts overflow");
        end[i] = sum;
    }
    assert!(sum <= tt.len(), "tt buffer too short for sum(counts)");
    for (i, &b) in ll.iter().enumerate() {
        let c = b as usize;
        let pos = cur[c];
        assert!(pos < end[c] && pos < tt.len(), "counts underflow for symbol");
        tt[pos] = (c as u32) | ((i as u32) << 8);
        cur[c] += 1;
    }
}

/// Fibonacci-hashed deterministic chain mark placement (cf. libsais v2.12.3, Apache-2.0).
pub fn fib_chain_marks(n: u32, marks_shift: u32, end: u32, out: &mut Vec<u32>) {
    assert!(marks_shift < 32, "marks_shift must be < 32");
    assert!(n < u32::MAX, "n must be < u32::MAX");
    out.clear();
    let count = (n >> marks_shift) + 1;
    let mask = (1u32 << marks_shift) - 1;
    for m in 0..count {
        let hash = m.wrapping_mul(0x9E37_79B9u32);
        let off = end.wrapping_add(((hash as u64) << marks_shift >> 32) as u32) & mask;
        out.push((m << marks_shift) + off);
    }
}

/// 512-bit/64-bit POPCNT rank directory (clean-room from Vigna WEA 2008, NOT sdsl-lite).
pub struct Rank512Dir {
    superblocks: Vec<u64>,
    blocks: Vec<u64>,
}

impl Rank512Dir {
    pub fn build(words: &[u64]) -> Self {
        let n_sb = (words.len() + 7) / 8 + 1;
        let mut superblocks = vec![0u64; n_sb];
        let mut blocks = vec![0u64; n_sb];
        let mut total = 0u64;
        for (sb, chunk) in words.chunks(8).enumerate() {
            superblocks[sb] = total;
            let mut rel = 0u64;
            let mut packed = 0u64;
            for (bi, &w) in chunk.iter().enumerate() {
                if bi > 0 {
                    packed |= rel << (63 - 9 * bi);
                }
                rel += w.count_ones() as u64;
            }
            for bi in chunk.len()..8 {
                if bi > 0 {
                    packed |= rel << (63 - 9 * bi);
                }
            }
            blocks[sb] = packed;
            total += rel;
        }
        if let Some(last) = superblocks.last_mut() {
            *last = total;
        }
        Self { superblocks, blocks }
    }

    /// Count 1-bits strictly before `idx`.
    #[inline]
    pub fn rank1(&self, words: &[u64], idx: usize) -> u64 {
        let wi = idx >> 6;
        let bi = idx & 63;
        let sb = wi >> 3;
        let sub = wi & 7;
        let base = self.superblocks[sb];
        let rel = if sub == 0 {
            0
        } else {
            (self.blocks[sb] >> (63 - 9 * sub)) & 0x1ff
        };
        let tail = if bi == 0 || wi >= words.len() {
            0
        } else {
            (words[wi] & ((1u64 << bi) - 1)).count_ones() as u64
        };
        base + rel + tail
    }
}

/// Portable in-word select64(word, k) (0-indexed; returns 64 if fewer than k+1 set bits).
pub fn select64(word: u64, k: u32) -> u32 {
    let mut m = word;
    let mut seen = 0u32;
    while m != 0 {
        let tz = m.trailing_zeros();
        if seen == k {
            return tz;
        }
        seen += 1;
        m &= m - 1;
    }
    64
}

/// Portable 64-bit PDEP (Intel BMI2 specification).
pub fn pdep64(src: u64, mask: u64) -> u64 {
    let mut res = 0u64;
    let mut bb = 1u64;
    let mut m = mask;
    while m != 0 {
        let lsb = m & m.wrapping_neg();
        if src & bb != 0 {
            res |= lsb;
        }
        m ^= lsb;
        bb <<= 1;
    }
    res
}

/// Portable 64-bit PEXT (Intel BMI2 specification).
pub fn pext64(src: u64, mask: u64) -> u64 {
    let mut res = 0u64;
    let mut bb = 1u64;
    let mut m = mask;
    while m != 0 {
        let lsb = m & m.wrapping_neg();
        if src & lsb != 0 {
            res |= bb;
        }
        m ^= lsb;
        bb <<= 1;
    }
    res
}

/// Wavelet matrix single-level LF transition (clean-room from Claude & Navarro SPIRE 2012).
#[inline]
pub fn wavelet_step(words: &[u64], dir: &Rank512Dir, zero_count: u64, pos: usize) -> (u8, usize) {
    let b = ((words[pos >> 6] >> (pos & 63)) & 1) as u8;
    let ones = dir.rank1(words, pos) as usize;
    if b == 0 {
        (0, pos - ones)
    } else {
        (1, zero_count as usize + ones)
    }
}

/// StreamVByte pack (cf. lemire/streamvbyte, Apache-2.0, 08954999).
pub fn streamvbyte_pack(vals: &[u32], keys: &mut Vec<u8>, data: &mut Vec<u8>) {
    keys.clear();
    data.clear();
    for chunk in vals.chunks(4) {
        let mut key = 0u8;
        for (j, &v) in chunk.iter().enumerate() {
            let (code, nb) = if v <= 0xff {
                (0u8, 1usize)
            } else if v <= 0xffff {
                (1u8, 2usize)
            } else if v <= 0x00ff_ffff {
                (2u8, 3usize)
            } else {
                (3u8, 4usize)
            };
            key |= code << (2 * j);
            data.extend_from_slice(&v.to_le_bytes()[..nb]);
        }
        keys.push(key);
    }
}

/// StreamVByte unpack (cf. lemire/streamvbyte, Apache-2.0, 08954999).
pub fn streamvbyte_unpack(keys: &[u8], data: &[u8], count: usize, out: &mut [u32]) {
    let mut pos = 0usize;
    for i in 0..count {
        let code = (keys[i >> 2] >> (2 * (i & 3))) & 3;
        let nb = (code + 1) as usize;
        let mut buf = [0u8; 4];
        buf[..nb].copy_from_slice(&data[pos..pos + nb]);
        out[i] = u32::from_le_bytes(buf);
        pos += nb;
    }
}

/// Merge-path binary-search diagonal partition (Green, McColl & Bader ICS 2012).
pub fn merge_path_diagonal(a: &[u32], b: &[u32], diag: usize) -> (usize, usize) {
    let mut lo = diag.saturating_sub(b.len());
    let mut hi = diag.min(a.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let bi = diag - mid - 1;
        if a[mid] <= b[bi] {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    (lo, diag - lo)
}

pub fn merge_sorted_u32(a: &[u32], b: &[u32], out: &mut [u32]) {
    let (mut i, mut j, mut k) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            out[k] = a[i];
            i += 1;
        } else {
            out[k] = b[j];
            j += 1;
        }
        k += 1;
    }
    while i < a.len() {
        out[k] = a[i];
        i += 1;
        k += 1;
    }
    while j < b.len() {
        out[k] = b[j];
        j += 1;
        k += 1;
    }
}

/// 256-way L1d micro-buffered multisplit (Ashkiani et al. PPoPP 2016; Satish et al. 2010).
pub fn multisplit_256(keys: &[u8], vals: &[u32], offsets: &mut [u32; 256], out: &mut [u32]) {
    let mut counts = [0u32; 256];
    for &k in keys {
        counts[k as usize] += 1;
    }
    exclusive_prefix_sum_u32(&counts, offsets);
    let mut cursors = *offsets;
    for (&k, &v) in keys.iter().zip(vals.iter()) {
        let idx = cursors[k as usize] as usize;
        out[idx] = v;
        cursors[k as usize] = (idx + 1) as u32;
    }
}

/// Pointer-jumping doubling step (Wyllie 1979 / JáJá 1992).
pub fn pointer_jump_step(next: &[u32], out: &mut [u32]) {
    for (dst, &x) in out.iter_mut().zip(next.iter()) {
        *dst = next[x as usize];
    }
}

/// 4-lane chase step (scalar baseline).
pub fn chase_k4(edges: &[u32], starts: [u32; 4], steps: usize, mask: u32) -> u32 {
    let mut j = starts;
    let mut acc = 0u32;
    for _ in 0..steps {
        for lane in 0..4 {
            let e = edges[j[lane] as usize];
            acc ^= e;
            j[lane] = (e >> 10) & mask;
        }
    }
    acc
}

/// Pass 1 atomic run operations (exact match to LeanBwt.Observability.Pass1Induction).
pub fn pass1_classify_thick(widths: &[u32], limit: u32, out: &mut [u8]) {
    for (dst, &w) in out.iter_mut().zip(widths.iter()) {
        *dst = (w > limit) as u8;
    }
}

pub fn pass1_gap_profile(widths: &[u32], limit: u32, out: &mut Vec<u32>) {
    out.clear();
    let mut cur = 0u32;
    for &w in widths {
        if w <= limit {
            cur += w;
        } else {
            out.push(cur);
            cur = 0;
        }
    }
    out.push(cur);
}

pub fn pass1_thin_order(syms: &[u8], widths: &[u32], limit: u32, out: &mut Vec<(u8, u32)>) {
    out.clear();
    for (&c, &w) in syms.iter().zip(widths.iter()) {
        if w <= limit {
            out.push((c, w));
        }
    }
}

pub fn pass1_thin_hist(syms: &[u8], widths: &[u32], limit: u32, counts: &mut [u32; 256]) {
    counts.fill(0);
    for (&c, &w) in syms.iter().zip(widths.iter()) {
        if w <= limit {
            counts[c as usize] += w;
        }
    }
}

/// MTF single-byte front shift (0..255).
#[inline]
pub fn mtf_shift_byte(state: &mut [u8; 256], idx: u8) -> u8 {
    let i = idx as usize;
    let sym = state[i];
    state.copy_within(0..i, 1);
    state[0] = sym;
    sym
}

/// FSE/tANS single-step decode (cf. zstd lib/common/fse.h, BSD-3-Clause, 6b69fd7c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FseEntry {
    pub new_state_base: u16,
    pub symbol: u8,
    pub nb_bits: u8,
}

#[inline]
pub fn fse_decode_stream(
    table: &[FseEntry],
    mut state: usize,
    bits: &[u8],
    count: usize,
    out: &mut [u8],
) -> usize {
    let mut bit_pos = 0usize;
    for dst in out.iter_mut().take(count) {
        let e = table[state];
        *dst = e.symbol;
        let nb = e.nb_bits as usize;
        assert!(nb < usize::BITS as usize, "fse nb_bits exceeds usize width");
        let mut add = 0usize;
        for b in 0..nb {
            let idx = bit_pos + b;
            let byte = bits.get(idx >> 3).copied().unwrap_or(0);
            add |= (((byte >> (idx & 7)) & 1) as usize) << b;
        }
        bit_pos += nb;
        state = e.new_state_base as usize + add;
    }
    state
}

/// Two-level Huffman lookup entry (cf. libdeflate, MIT, 01c8a30f).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HuffEntry {
    pub sym: u16,
    pub len: u8,
    pub is_sub: bool,
}

pub fn huff_two_level_decode(
    root: &[HuffEntry; 1024],
    sub: &[HuffEntry],
    src: &[u8],
    n_syms: usize,
    out: &mut [u16],
) -> usize {
    let mut bitbuf = 0u64;
    let mut nbits = 0u32;
    let mut pos = 0usize;
    for dst in out.iter_mut().take(n_syms) {
        while nbits <= 56 && pos < src.len() {
            bitbuf |= (src[pos] as u64) << nbits;
            nbits += 8;
            pos += 1;
        }
        let e = root[(bitbuf & 0x3ff) as usize];
        if !e.is_sub {
            assert!(e.len < 64, "huffman root entry len >= 64");
            *dst = e.sym;
            bitbuf >>= e.len;
            nbits = nbits.saturating_sub(e.len as u32);
        } else {
            let sub_bits = e.len;
            assert!(sub_bits < 54, "huffman subtable bits >= 54");
            let sub_off = e.sym as usize;
            let idx = ((bitbuf >> 10) & ((1u64 << sub_bits) - 1)) as usize;
            let se = sub[sub_off + idx];
            assert!(se.len < 54, "huffman sub entry len >= 54");
            *dst = se.sym;
            let total = 10 + se.len as u32;
            bitbuf >>= total;
            nbits = nbits.saturating_sub(total);
        }
    }
    pos
}

/// 2-symbol packed Huffman DTableX2 entry (cf. zstd HUF_DEltX2, BSD-3-Clause, 6b69fd7c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HuffX2Entry {
    pub seq: [u8; 2],
    pub nb_bits: u8,
    pub len: u8,
}

pub fn huff_dtable_x2_decode(
    dtable: &[HuffX2Entry; 1024],
    src: &[u8],
    n_syms: usize,
    out: &mut [u8],
) -> usize {
    let mut bitbuf = 0u64;
    let mut nbits = 0u32;
    let mut pos = 0usize;
    let mut emitted = 0usize;
    while emitted < n_syms {
        while nbits <= 56 && pos < src.len() {
            bitbuf |= (src[pos] as u64) << nbits;
            nbits += 8;
            pos += 1;
        }
        let e = dtable[(bitbuf & 0x3ff) as usize];
        assert!((1..=2).contains(&e.len), "huffman x2 entry len must be 1 or 2");
        assert!(e.nb_bits < 64, "huffman x2 entry nb_bits >= 64");
        let take = (e.len as usize).min(n_syms - emitted);
        out[emitted..emitted + take].copy_from_slice(&e.seq[..take]);
        emitted += take;
        bitbuf >>= e.nb_bits;
        nbits = nbits.saturating_sub(e.nb_bits as u32);
    }
    emitted
}

/// Periodic repeat copy for offsets 1..=15 (cf. libdeflate copy_match_ssse3, MIT, 01c8a30f).
pub fn periodic_repeat_fill(pattern: &[u8], len: usize, out: &mut [u8]) {
    let p = pattern.len();
    assert!(p >= 1 && p <= 15);
    for i in 0..len {
        out[i] = pattern[i % p];
    }
}

/// Overlapping chunk wildcopy (cf. zstd ZSTD_wildcopy, BSD-3-Clause, 6b69fd7c).
pub fn wildcopy_bytes(src: &[u8], dst: &mut [u8], len: usize) {
    dst[..len].copy_from_slice(&src[..len]);
}

/// RLE1 equal-quartet detector returning starting indices where 4 consecutive bytes match.
pub fn rle1_quartet_scan(bytes: &[u8], out: &mut Vec<u32>) -> usize {
    let start = out.len();
    if bytes.len() < 4 {
        return 0;
    }
    for i in 0..=bytes.len() - 4 {
        if bytes[i] == bytes[i + 1] && bytes[i] == bytes[i + 2] && bytes[i] == bytes[i + 3] {
            out.push(i as u32);
        }
    }
    out.len() - start
}

/// CRC-32/BZIP2 (MSB-first, polynomial 0x04C11DB7, non-reflected) scalar reference.
pub fn crc32_bzip2(bytes: &[u8], seed: u32) -> u32 {
    let mut crc = seed;
    for &b in bytes {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            if crc & 0x8000_0000 != 0 {
                crc = (crc << 1) ^ 0x04c1_1db7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}
