//! SPI-consumer E1 kernel (research/uc-intermediate/waves/W2/spi-consumer). Isolated crate, not the decoder.
//!
//! Two consumers over exported captures (see ../export.py), measured stage by stage under Cachegrind:
//!   open : Open's consumer over Open's retained set R: wire_fwd_edges_aa (u16 OutQ16-style chunked queues,
//!          branch-minimised 8/4/clamped filler, AaBand read-backs) -> RLE1 code patches -> 12-lane chase from
//!          96 anchors with sentinel stops and u16 page tape -> Program::emit with the shipped spell-inline-long
//!          speller (16 B inline slots, LONG via bl64).
//!   spi  : the separator-parse consumer over Psi_X, X = {L = ','} + p: word-level RLE1 scan of the dictionary ->
//!          iota wiring per piece -> the same 12-lane chase over V links -> emit with speller A (the shipped
//!          speller over the SPI dictionary) or speller B (64 B unconditional copy, branch only above 64 B).
//! Every block's output is checked byte for byte against unrle(T) and against the manifest's block CRC.
//!
//! usage: spi-consumer-kernel MODE [--cold] FILE...      MODE in {open, spi-a, spi-b}
//!   --cold : evict the caches (16 MiB sweep, its own function) between the chase and emit (a Buffer finished
//!            later, by another core, with its dictionary and tape no longer cache-resident)

use std::fs;
use std::time::Instant;

const N: usize = 96;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const PAGE_BYTES: usize = 512;
const NONE_PAGE: u16 = u16::MAX;
const LANES: usize = 12;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;
const CHUNK: usize = 1008; // ranks per OutQ16 chunk
const CHUNK_BYTES: usize = 2048;
const BSLACK: usize = 64; // speller B's unconditional copy width

// ------------------------------------------------------------------------------------------------ input

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        s
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn u32s(&mut self, n: usize) -> Vec<u32> {
        self.take(4 * n).chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
    }
    fn quads(&mut self, n: usize) -> Vec<[u32; 4]> {
        self.u32s(4 * n).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    }
}

struct SpiIn {
    n: usize,
    v: usize,
    root: u32,
    d: usize,
    final_n: usize,
    crc: u32,
    g1: bool,
    pieces: Vec<[u32; 4]>,
    off: Vec<u32>,
    words: Vec<u8>,
}

fn read_spi(path: &str) -> SpiIn {
    let b = fs::read(path).unwrap();
    let mut r = Rd { b: &b, p: 0 };
    assert_eq!(r.take(4), b"SPI1");
    let n = r.u64() as usize;
    let v = r.u64() as usize;
    let root = r.u64() as u32;
    let np = r.u64() as usize;
    let d = r.u64() as usize;
    let lam = r.u64() as usize;
    let final_n = r.u64() as usize;
    let crc = r.u64() as u32;
    let g1 = r.u64() != 0;
    let _law = r.u64();
    let pieces = r.quads(np);
    let off = r.u32s(d + 1);
    let words = r.take(lam).to_vec();
    assert_eq!(r.p, b.len());
    SpiIn { n, v, root, d, final_n, crc, g1, pieces, off, words }
}

struct OpnIn {
    n: usize,
    m: usize,
    root: u32,
    final_n: usize,
    crc: u32,
    queue: Vec<u32>,
    qstart: Vec<u32>,
    cursors: Vec<u32>,
    bands: Vec<[u32; 4]>,
    ret_start: Vec<u32>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    patches: Vec<[u32; 2]>,
}

fn read_opn(path: &str) -> OpnIn {
    let b = fs::read(path).unwrap();
    let mut r = Rd { b: &b, p: 0 };
    assert_eq!(r.take(4), b"OPN1");
    let n = r.u64() as usize;
    let m = r.u64() as usize;
    let root = r.u64() as u32;
    let nb = r.u64() as usize;
    let d = r.u64() as usize;
    let ll = r.u64() as usize;
    let np = r.u64() as usize;
    let final_n = r.u64() as usize;
    let crc = r.u64() as u32;
    let _ = r.u64();
    let queue = r.u32s(m);
    let qstart = r.u32s(257);
    let cursors = r.u32s(257);
    let bands = r.quads(nb);
    let ret_start = r.u32s(257);
    let slots = r.take(16 * d).chunks_exact(16).map(|c| c.try_into().unwrap()).collect();
    let widths = r.take(d).to_vec();
    let long = r.take(ll).to_vec();
    let p = r.u32s(2 * np);
    let patches = p.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
    assert_eq!(r.p, b.len());
    OpnIn { n, m, root, final_n, crc, queue, qstart, cursors, bands, ret_start, slots, widths, long, patches }
}

// ------------------------------------------------------------------------------------------------ RLE1 + CRC

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut c = (i as u32) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        *e = c;
    }
    t
}

#[inline(never)]
fn check_crc(t: &[u32; 256], data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c = (c << 8) ^ t[((c >> 24) ^ u32::from(b)) as usize];
    }
    !c
}

/// exact sequential RLE1 decode (bzip2 semantics)
#[inline(never)]
fn check_unrle(t: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(t.len() + t.len() / 4);
    let (mut prev, mut run) = (-1i32, 0u32);
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        out.push(c);
        if i32::from(c) == prev {
            run += 1;
        } else {
            prev = i32::from(c);
            run = 1;
        }
        if run == 4 && i + 1 < t.len() {
            let k = t[i + 1];
            out.extend(std::iter::repeat(c).take(usize::from(k)));
            i += 2;
            prev = -1;
            run = 0;
            continue;
        }
        i += 1;
    }
    out
}

/// One RLE1 hit inside a dictionary word: (word, offset of the count byte, letter, count)
type Hit = (u32, u32, u8, u8);

/// Word-local sequential parse of one word from the reset state (exact under guard G1, spi-consumer.md s3).
#[inline(always)]
fn parse_word(k: u32, w: &[u8], hits: &mut Vec<Hit>) {
    let (mut prev, mut run) = (-1i32, 0u32);
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        if i32::from(c) == prev {
            run += 1;
        } else {
            prev = i32::from(c);
            run = 1;
        }
        if run == 4 && i + 1 < w.len() {
            hits.push((k, (i + 1) as u32, c, w[i + 1]));
            i += 2;
            prev = -1;
            run = 0;
            continue;
        }
        i += 1;
    }
}

/// SPI dictionary RLE1 scan (ROI): find every window of four equal bytes in the raw word arena (AVX2 compare of
/// the arena with itself shifted by 1, 2, 3), and parse each word that holds one. Returns false (refuse the block,
/// fall back to Open) when guard G1* fails: three consecutive visits of the one-byte word ',' exist (only a run of
/// commas can carry a quartet across a word boundary; spi-consumer.md s3).
#[inline(never)]
fn spi_rle1_scan(off: &[u32], words: &[u8], comma: Option<u32>, pieces: &[[u32; 4]], hits: &mut Vec<Hit>) -> bool {
    hits.clear();
    if let Some(c) = comma {
        if !g1_star(pieces, c) {
            return false;
        }
    }
    let n = words.len();
    let mut last_word = u32::MAX;
    let mut i = 0usize;
    // 32 B blocks; the last 35 bytes by scalar windows
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: avx2 detected; every block reads words[i .. i + 35) with i + 35 <= n.
        unsafe {
            while i + 35 <= n {
                let mask = rle_mask_avx2(words.as_ptr().add(i));
                if mask != 0 {
                    let mut mm = mask;
                    while mm != 0 {
                        let j = i + mm.trailing_zeros() as usize;
                        mm &= mm - 1;
                        visit_candidate(off, words, j, &mut last_word, hits);
                    }
                }
                i += 32;
            }
        }
    }
    while i + 4 <= n {
        if words[i] == words[i + 1] && words[i] == words[i + 2] && words[i] == words[i + 3] {
            visit_candidate(off, words, i, &mut last_word, hits);
        }
        i += 1;
    }
    true
}

/// G1*: true iff no X-rank y with word ',' has both its predecessor and its successor visit also ','. Pieces of the
/// comma word are few (0-2 a block); intervals are intersected directly.
fn g1_star(pieces: &[[u32; 4]], comma: u32) -> bool {
    let cp: Vec<[u32; 4]> = pieces.iter().filter(|p| p[3] == comma).copied().collect();
    // Q1 = img(comma pieces) intersect dom(comma pieces): comma visits whose predecessor was a comma visit
    for a in &cp {
        for b in &cp {
            let (lo, hi) = (a[1].max(b[0]), (a[1] + a[2]).min(b[0] + b[2]));
            if lo >= hi {
                continue;
            }
            // y in [lo, hi) lies in piece b's domain; its successor is b.img + (y - b.dom)
            let (s0, s1) = (b[1] + (lo - b[0]), b[1] + (hi - b[0]));
            if cp.iter().any(|c| s0.max(c[0]) < s1.min(c[0] + c[2])) {
                return false;
            }
        }
    }
    true
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn rle_mask_avx2(p: *const u8) -> u32 {
    use std::arch::x86_64::*;
    let v0 = _mm256_loadu_si256(p as *const __m256i);
    let v1 = _mm256_loadu_si256(p.add(1) as *const __m256i);
    let v2 = _mm256_loadu_si256(p.add(2) as *const __m256i);
    let v3 = _mm256_loadu_si256(p.add(3) as *const __m256i);
    let e = _mm256_and_si256(_mm256_and_si256(_mm256_cmpeq_epi8(v0, v1), _mm256_cmpeq_epi8(v0, v2)), _mm256_cmpeq_epi8(v0, v3));
    _mm256_movemask_epi8(e) as u32
}

#[cold]
#[inline(never)]
fn visit_candidate(off: &[u32], words: &[u8], j: usize, last_word: &mut u32, hits: &mut Vec<Hit>) {
    // word holding byte j: off[k] <= j < off[k+1]
    let k = off.partition_point(|&o| o as usize <= j) - 1;
    let (s, e) = (off[k] as usize, off[k + 1] as usize);
    if j + 3 >= e || k as u32 == *last_word {
        return;
    }
    *last_word = k as u32;
    parse_word(k as u32, &words[s..e], hits);
}

// ------------------------------------------------------------------------------------------------ wiring

#[inline(always)]
fn iota8(d: &mut [u32], base: u32) {
    let d: &mut [u32; 8] = d.try_into().unwrap();
    for (i, e) in d.iter_mut().enumerate() {
        *e = base + i as u32;
    }
}
#[inline(always)]
fn iota4(d: &mut [u32], base: u32) {
    let d: &mut [u32; 4] = d.try_into().unwrap();
    for (i, e) in d.iter_mut().enumerate() {
        *e = base + i as u32;
    }
}

/// branch-minimised `>= 8 / 4..=7 / 1..=3` iota filler: the shape of Open's fill_fwd_overlap_branchless, with an
/// iota in place of the queue read
#[inline(always)]
fn fill_iota(dst: &mut [u32], base: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            iota8(&mut dst[i..i + 8], base + i as u32);
            i += 8;
        }
        iota8(&mut dst[limit..n], base + limit as u32);
    } else if n >= 4 {
        iota4(&mut dst[0..4], base);
        iota4(&mut dst[n - 4..n], base + (n - 4) as u32);
    } else if n != 0 {
        let i1 = usize::from(n >= 2);
        let i2 = n - 1;
        dst[0] = base;
        dst[i1] = base + i1 as u32;
        dst[i2] = base + i2 as u32;
    }
}

/// SPI wiring (ROI): links[dom + i] = code << bits | (img + i) for every maximal piece, with the per-piece guards a
/// sealed piece list must pass (domains tile [0, V), image inside [0, V), code inside the dictionary) and the
/// post-RLE1 block length sum(width x edited length).
#[inline(never)]
fn spi_wire(pieces: &[[u32; 4]], bits: u32, links: &mut [u32], elen: &[u32]) -> Option<u64> {
    let v = links.len() as u32;
    let mut expect = 0u32;
    let mut final_n = 0u64;
    for p in pieces {
        let (dom, img, w, code) = (p[0], p[1], p[2], p[3]);
        if dom != expect || w == 0 || img > v - w {
            return None;
        }
        let len = *elen.get(code as usize)?;
        expect = dom + w;
        final_n += u64::from(w) * u64::from(len);
        fill_iota(&mut links[dom as usize..(dom + w) as usize], (code << bits) | img);
    }
    (expect == v).then_some(final_n)
}

/// SPI wiring, overshoot form (ROI, the `spi-b` default): pieces are wired in domain order, so an unconditional
/// 8-entry iota store per piece may run past the piece end; the following pieces overwrite those entries and the
/// last piece's overshoot lands in 8 slack entries past V (never read: the chase sees links[..V] only). Pieces wider
/// than 8 take one loop. Same guards and length sum as spi_wire.
#[inline(never)]
fn spi_wire_fast(pieces: &[[u32; 4]], bits: u32, links: &mut [u32], v: usize, meta: &[u64], rawlen: &[u32], n: u64) -> Option<u64> {
    assert!(links.len() >= v + 8);
    let vv = v as u32;
    let mut expect = 0u32;
    let mut final_n = 0u64;
    let mut raw_n = 0u64;
    for p in pieces {
        let (dom, img, w, code) = (p[0], p[1], p[2], p[3]);
        if dom != expect || w == 0 || img > vv - w {
            return None;
        }
        let len = *meta.get(code as usize)? >> 32;
        let raw = *rawlen.get(code as usize)?;
        expect = dom + w;
        final_n += u64::from(w) * len;
        raw_n += u64::from(w) * u64::from(raw);
        let base = (code << bits) | img;
        let d = dom as usize;
        iota8(&mut links[d..d + 8], base);
        if w > 8 {
            let mut i = 8;
            while i < w as usize {
                iota8(&mut links[d + i..d + i + 8], base + i as u32);
                i += 8;
            }
        }
    }
    (expect == vv && raw_n == n).then_some(final_n)
}

#[inline(always)]
fn fill_fwd_8(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 16] = src[..16].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}
#[inline(always)]
fn fill_fwd_4(dst: &mut [u32], src: &[u8], hi: u32) {
    let s: &[u8; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}
/// Open's fill_fwd_overlap_branchless (src/open/outq.rs:753), verbatim in shape
#[inline(always)]
fn fill_fwd_overlap_branchless(dst: &mut [u32], src: &[u8], hi: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_8(&mut dst[i..i + 8], &src[2 * i..2 * i + 16], hi);
            i += 8;
        }
        fill_fwd_8(&mut dst[limit..n], &src[2 * limit..2 * n], hi);
    } else if n >= 4 {
        fill_fwd_4(&mut dst[0..4], &src[0..8], hi);
        let tail = n - 4;
        fill_fwd_4(&mut dst[tail..n], &src[2 * tail..2 * n], hi);
    } else if n != 0 {
        let i1 = usize::from(n >= 2);
        let i2 = n - 1;
        let v0 = hi | u32::from(u16::from_le_bytes([src[0], src[1]]));
        let v1 = hi | u32::from(u16::from_le_bytes([src[2 * i1], src[2 * i1 + 1]]));
        let v2 = hi | u32::from(u16::from_le_bytes([src[2 * i2], src[2 * i2 + 1]]));
        dst[0] = v0;
        dst[i1] = v1;
        dst[i2] = v2;
    }
}

/// OutQ16-style queues: per byte, chunks of 1,008 u16 low halves in 2 KiB slots, epoch cuts (queue index, epoch)
struct Queues {
    q16: Vec<u8>,
    chunk0: Vec<usize>,
    cuts: Vec<Vec<(u32, u32)>>,
    epoch0: Vec<u32>,
}

fn build_queues(o: &OpnIn) -> Queues {
    let mut chunk0 = vec![0usize; 257];
    let mut total = 0usize;
    for a in 0..256 {
        chunk0[a] = total;
        let len = (o.qstart[a + 1] - o.qstart[a]) as usize;
        total += len.div_ceil(CHUNK);
    }
    chunk0[256] = total;
    let mut q16 = vec![0u8; total * CHUNK_BYTES];
    let mut cuts = vec![Vec::new(); 256];
    let mut epoch0 = vec![0u32; 256];
    for a in 0..256 {
        let q = &o.queue[o.qstart[a] as usize..o.qstart[a + 1] as usize];
        if let Some(&f) = q.first() {
            epoch0[a] = f >> 16;
        }
        for (k, &r) in q.iter().enumerate() {
            let at = (chunk0[a] + k / CHUNK) * CHUNK_BYTES + (k % CHUNK) * 2;
            q16[at..at + 2].copy_from_slice(&(r as u16).to_le_bytes());
            if k > 0 && (r >> 16) != (q[k - 1] >> 16) {
                cuts[a].push((k as u32, r >> 16));
            }
        }
    }
    Queues { q16, chunk0, cuts, epoch0 }
}

struct Reader<'a> {
    q: &'a [u8],
    chunk0: usize,
    local: usize,
    end: usize,
    epoch: u32,
    cuts: &'a [(u32, u32)],
    ci: usize,
}
impl<'a> Reader<'a> {
    #[inline(always)]
    fn new(qs: &'a Queues, a: usize) -> Self {
        let mut r = Reader { q: &qs.q16, chunk0: qs.chunk0[a], local: 0, end: 0, epoch: qs.epoch0[a], cuts: &qs.cuts[a], ci: 0 };
        r.end = r.limit();
        r
    }
    #[inline(always)]
    fn limit(&self) -> usize {
        let c = (self.local / CHUNK + 1) * CHUNK;
        match self.cuts.get(self.ci) {
            Some(&(k, _)) if (k as usize) < c => k as usize,
            _ => c,
        }
    }
    #[inline(always)]
    fn at(&self) -> usize {
        (self.chunk0 + self.local / CHUNK) * CHUNK_BYTES + (self.local % CHUNK) * 2
    }
    #[inline(always)]
    fn wire(&mut self, dst: &mut [u32], pack: u32) {
        let span = dst.len();
        if self.local + span <= self.end {
            let s = self.at();
            fill_fwd_overlap_branchless(dst, &self.q[s..s + 2 * span], pack | (self.epoch << 16));
            self.local += span;
        } else {
            self.wire_slow(dst, pack);
        }
    }
    #[cold]
    #[inline(never)]
    fn wire_slow(&mut self, mut dst: &mut [u32], pack: u32) {
        while !dst.is_empty() {
            if self.local == self.end {
                if let Some(&(k, e)) = self.cuts.get(self.ci) {
                    if k as usize == self.local {
                        self.epoch = e;
                        self.ci += 1;
                    }
                }
                self.end = self.limit();
            }
            let take = dst.len().min(self.end - self.local);
            let s = self.at();
            let (now, rest) = dst.split_at_mut(take);
            fill_fwd_overlap_branchless(now, &self.q[s..s + 2 * take], pack | (self.epoch << 16));
            self.local += take;
            dst = rest;
        }
    }
}

/// Open's wire_fwd_edges_aa (src/open.rs:2254) over maximal bands: per byte a queue reader, per band one fill of
/// `span` links from the queue, then the two AaBand read-backs and the conditional push.
#[inline(never)]
fn open_wire(qs: &Queues, bands: &[[u32; 4]], cursors: &[u32], ret_start: &[u32], bits: u32, edges: &mut [u32], aa: &mut Vec<[u32; 4]>, aa_starts: &mut [u32; 257]) {
    let mask = (1u32 << bits) - 1;
    let mut k = 0u32;
    aa.clear();
    for a in 0..256 {
        aa_starts[a] = aa.len() as u32;
        let bslice = &bands[cursors[a] as usize..cursors[a + 1] as usize];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = Reader::new(qs, a);
        let lo1 = ret_start[a];
        let hi1 = ret_start[a + 1];
        for b in bslice {
            let bend = b[0];
            let span = (bend - k) as usize;
            let dst = b[1] as usize;
            let pack = b[2] << bits;
            queue.wire(&mut edges[dst..dst + span], pack);
            if lo1 < hi1 {
                let y_first = edges[dst] & mask;
                let y_last = edges[dst + span - 1] & mask;
                if y_last >= lo1 && y_first < hi1 {
                    aa.push([dst as u32, span as u32, y_first, y_last]);
                }
            }
            k = bend;
        }
    }
    aa_starts[256] = aa.len() as u32;
}

/// the code edits of interval_rle::edited_length: keep the target, replace the code
#[inline(never)]
fn open_patch(edges: &mut [u32], patches: &[[u32; 2]], bits: u32) {
    let mask = (1u32 << bits) - 1;
    for p in patches {
        let e = &mut edges[p[0] as usize];
        *e = (p[1] << bits) | (*e & mask);
    }
}

// ------------------------------------------------------------------------------------------------ chase

#[inline(always)]
fn page_start(n: usize, page_id: u16) -> usize {
    n - (usize::from(page_id) + 1) * PAGE_BYTES
}

struct Tour {
    path: [usize; N],
    next_page: Vec<u16>,
    seg_head: [u16; N],
    seg_tail: [u16; N],
    seg_len: [u16; N],
    pages: usize,
}

fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

/// Arena::chase_pages + run_out_u16_const_bits::<BITS, 12> (src/open/out_tail_tour.rs:967, :1606), same anchors,
/// sentinels, quantum, page logic and refusals. Precondition (validated by the caller for the unchecked hop): every
/// target `e & mask` of `links` is < links.len().
#[inline(never)]
fn chase<const BITS: u32>(links: &mut [u32], root: u32, stop: u32, max_pages: usize, out: &mut [u8], next_page: &mut Vec<u16>) -> Option<Tour> {
    let m = links.len();
    next_page.clear();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << BITS) | a as u32)
    });
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];
    let r = run_const_bits::<BITS>(links, &initial, root, stop, max_pages, out, &mut seg_head, &mut seg_tail, &mut seg_tail_len, next_page);
    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let (path, pages) = r?;
    Some(Tour { path, next_page: std::mem::take(next_page), seg_head, seg_tail, seg_len: seg_tail_len, pages })
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn run_const_bits<const BITS: u32>(
    links: &[u32],
    initial: &[u32; N],
    root: u32,
    stop: u32,
    max_pages: usize,
    out: &mut [u8],
    seg_head: &mut [u16; N],
    seg_tail: &mut [u16; N],
    seg_tail_len: &mut [u16; N],
    next_page: &mut Vec<u16>,
) -> Option<([usize; N], usize)> {
    let mask: u32 = (1u32 << BITS) - 1;
    let m = links.len();
    let n = out.len();
    let mut follower = [N; N];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;
    while complete < N {
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                batch[lane][step] = (x >> BITS) as u16;
                let idx = (x & mask) as usize;
                #[cfg(feature = "checked")]
                {
                    state[lane] = links[idx];
                }
                #[cfg(not(feature = "checked"))]
                {
                    // SAFETY: the caller validated every target `e & mask` of `links` (and the sentinels
                    // `(stop << BITS) | a`, a < m) to be < m = links.len().
                    state[lane] = unsafe { *links.get_unchecked(idx) };
                }
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> BITS) == stop;
            let len = if done { batch[lane].iter().position(|&x| x == stop as u16).unwrap_or(QUANTUM) } else { QUANTUM };
            taken += len;
            if taken > m || len == 0 {
                return None;
            }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = page_start(n, tpage) + tlen * 2;
            if len == QUANTUM {
                let dst: &mut [u8; 64] = (&mut out[base..base + 64]).try_into().unwrap();
                for (c, &v) in dst.chunks_exact_mut(2).zip(batch[lane].iter()) {
                    c.copy_from_slice(&v.to_le_bytes());
                }
            } else {
                for (c, &v) in out[base..base + len * 2].chunks_exact_mut(2).zip(batch[lane][..len].iter()) {
                    c.copy_from_slice(&v.to_le_bytes());
                }
            }
            seg_tail_len[part] = (tlen + len) as u16;
            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    return None;
                }
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }
    if taken != m {
        return None;
    }
    let path = trace_cycle(&follower)?;
    Some((path, num_pages))
}

fn chase_dispatch(bits: u32, links: &mut [u32], root: u32, stop: u32, max_pages: usize, out: &mut [u8], np: &mut Vec<u16>) -> Option<Tour> {
    match bits {
        // spi--check: bits 9..=13 and 19..=20 added (the E1 port instantiated 14..=18 only; Open accepts 1..=20)
        9 => chase::<9>(links, root, stop, max_pages, out, np),
        10 => chase::<10>(links, root, stop, max_pages, out, np),
        11 => chase::<11>(links, root, stop, max_pages, out, np),
        12 => chase::<12>(links, root, stop, max_pages, out, np),
        13 => chase::<13>(links, root, stop, max_pages, out, np),
        19 => chase::<19>(links, root, stop, max_pages, out, np),
        20 => chase::<20>(links, root, stop, max_pages, out, np),
        14 => chase::<14>(links, root, stop, max_pages, out, np),
        15 => chase::<15>(links, root, stop, max_pages, out, np),
        16 => chase::<16>(links, root, stop, max_pages, out, np),
        17 => chase::<17>(links, root, stop, max_pages, out, np),
        18 => chase::<18>(links, root, stop, max_pages, out, np),
        _ => panic!("bits {bits}"),
    }
}

/// validate every link target (the chase's safety precondition) - outside the ROI; Open establishes it by
/// construction (wiring writes all m entries from OutQ16 ranks), SPI by the per-piece guard in spi_wire
#[inline(never)]
fn validate_links(links: &[u32], bits: u32) -> bool {
    let mask = (1u32 << bits) - 1;
    links.iter().all(|&e| ((e & mask) as usize) < links.len())
}

// ------------------------------------------------------------------------------------------------ spelling

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], long: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let e = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &long[s..e]
}

enum Hit2 {
    Done(usize),
    Long { wi: usize, w: usize, d: usize },
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_long_avx2_bl64(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 64 {
        if len >= 16 {
            let a = (len - 16).min(16);
            let b = len - 16 - a;
            let c = len - 16;
            let v0 = _mm_loadu_si128(src as *const __m128i);
            let v1 = _mm_loadu_si128(src.add(a) as *const __m128i);
            let v2 = _mm_loadu_si128(src.add(b) as *const __m128i);
            let v3 = _mm_loadu_si128(src.add(c) as *const __m128i);
            _mm_storeu_si128(dst as *mut __m128i, v0);
            _mm_storeu_si128(dst.add(a) as *mut __m128i, v1);
            _mm_storeu_si128(dst.add(b) as *mut __m128i, v2);
            _mm_storeu_si128(dst.add(c) as *mut __m128i, v3);
        } else {
            copy_small_cold(dst, src, len);
        }
        return;
    }
    let mut i = 0usize;
    while i + 64 <= len {
        let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
        _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
        i += 64;
    }
    let t0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
    let t1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
    _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, t0);
    _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, t1);
}

#[cold]
#[inline(never)]
unsafe fn copy_small_cold(dst: *mut u8, src: *const u8, len: usize) {
    std::ptr::copy_nonoverlapping(src, dst, len);
}

/// spell_inline_long_body::<true> (src/open/out_tail_tour.rs:465)
/// # Safety: d + (cnt - start) * INLINE <= limit <= out capacity; every code < widths.len(); non-LONG widths <= 16;
/// every LONG slot's range lies inside `long` (validated by the caller).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[allow(clippy::too_many_arguments)]
unsafe fn spell_shipped_avx2(page: &[u8], start_wi: usize, cnt: usize, out_ptr: *mut u8, d: usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8], end_max: usize, limit: usize) -> Hit2 {
    let p_base = page.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let w_ptr = widths.as_ptr();
    let s_ptr = slots.as_ptr();
    let mut dst = out_ptr.add(d);
    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        let len = *w_ptr.add(w);
        if len != LONG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(usize::from(len));
            p_cur = p_cur.add(2);
            continue;
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        let value = long_word(&*s_ptr.add(w), long);
        let end = ld + value.len();
        if end > end_max || end + (cnt - wi - 1) * INLINE > limit {
            return Hit2::Long { wi, w, d: ld };
        }
        copy_long_avx2_bl64(dst, value.as_ptr(), value.len());
        dst = out_ptr.add(end);
        p_cur = p_cur.add(2);
    }
    Hit2::Done(dst.offset_from(out_ptr) as usize)
}

/// spell_program_page (src/open/out_tail_tour.rs:818)
#[inline(always)]
fn spell_page_shipped(page: &[u8], dst: &mut [u8], slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> Option<usize> {
    let cnt = page.len() / 2;
    let mut d = 0usize;
    let mut wi = 0usize;
    let dst_len = dst.len();
    #[cfg(not(feature = "checked"))]
    if cnt * INLINE <= dst_len {
        while wi < cnt {
            // SAFETY: d + (cnt - wi) * INLINE <= dst_len; codes, widths and LONG ranges validated by the caller.
            let hit = unsafe { spell_shipped_avx2(page, wi, cnt, dst.as_mut_ptr(), d, slots, widths, long, dst_len, dst_len) };
            match hit {
                Hit2::Done(nd) => return Some(nd),
                Hit2::Long { wi: lwi, w, d: ld } => {
                    let bytes = long_word(&slots[w], long);
                    dst.get_mut(ld..ld + bytes.len())?.copy_from_slice(bytes);
                    d = ld + bytes.len();
                    wi = lwi + 1;
                    if d + (cnt - wi) * INLINE > dst_len {
                        break;
                    }
                }
            }
        }
    }
    for pair in page[wi * 2..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let len = widths[w];
        let bytes = if len == LONG { long_word(&slots[w], long) } else { &slots[w][..usize::from(len)] };
        dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
        d += bytes.len();
    }
    Some(d)
}

/// Program::emit (src/open/out_tail_tour/program.rs:140) without the CRC tiles (identical for every consumer; the
/// CRC is checked outside the ROI)
#[inline(never)]
fn emit_shipped(t: &Tour, pre: &[u8], dst: &mut [u8], slots: &[[u8; INLINE]], widths: &[u8], long: &[u8]) -> Option<usize> {
    let mut d = 0;
    for &s in &t.path {
        let (first, last, count) = (t.seg_head[s], t.seg_tail[s], t.seg_len[s]);
        let mut p = first;
        loop {
            let words = if p == last { usize::from(count) } else { PAGE_CODES };
            let start = page_start(pre.len(), p);
            let raw = pre.get(start..start + words * 2)?;
            d += spell_page_shipped(raw, dst.get_mut(d..)?, slots, widths, long)?;
            if p == last {
                break;
            }
            p = t.next_page[usize::from(p)];
        }
    }
    Some(d)
}

/// speller B: one u64 descriptor (offset | len << 32) per code, an unconditional 64 B copy (two 32 B loads, two
/// 32 B stores) for words <= 64 B, a 64 B loop plus an overlapped tail above. The arena is padded by 64 B.
/// # Safety: d + (cnt - start) * 64 <= limit <= out capacity; every code < meta.len(); off + max(len, 64) <=
/// arena.len() (validated by the caller).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn spell_b_avx2(page: &[u8], start_wi: usize, cnt: usize, out_ptr: *mut u8, d: usize, meta: &[u64], arena: &[u8], limit: usize) -> Hit2 {
    use std::arch::x86_64::*;
    let p_base = page.as_ptr();
    let mut p_cur = p_base.add(start_wi * 2);
    let p_end = p_base.add(cnt * 2);
    let m_ptr = meta.as_ptr();
    let a_ptr = arena.as_ptr();
    let mut dst = out_ptr.add(d);
    while p_cur < p_end {
        let w = usize::from(u16::from_le((p_cur as *const u16).read_unaligned()));
        let md = *m_ptr.add(w);
        let src = a_ptr.add((md & 0xFFFF_FFFF) as usize);
        let len = (md >> 32) as usize;
        if len <= BSLACK {
            let v0 = _mm256_loadu_si256(src as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(32) as *const __m256i);
            _mm256_storeu_si256(dst as *mut __m256i, v0);
            _mm256_storeu_si256(dst.add(32) as *mut __m256i, v1);
            dst = dst.add(len);
            p_cur = p_cur.add(2);
            continue;
        }
        let wi = (p_cur.offset_from(p_base) as usize) >> 1;
        let ld = dst.offset_from(out_ptr) as usize;
        if ld + len + (cnt - wi - 1) * BSLACK > limit {
            return Hit2::Long { wi, w, d: ld };
        }
        let mut i = 0usize;
        while i + 64 <= len {
            let v0 = _mm256_loadu_si256(src.add(i) as *const __m256i);
            let v1 = _mm256_loadu_si256(src.add(i + 32) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, v0);
            _mm256_storeu_si256(dst.add(i + 32) as *mut __m256i, v1);
            i += 64;
        }
        let t0 = _mm256_loadu_si256(src.add(len - 64) as *const __m256i);
        let t1 = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 64) as *mut __m256i, t0);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, t1);
        dst = dst.add(len);
        p_cur = p_cur.add(2);
    }
    Hit2::Done(dst.offset_from(out_ptr) as usize)
}

#[inline(always)]
fn spell_page_b(page: &[u8], dst: &mut [u8], meta: &[u64], arena: &[u8]) -> Option<usize> {
    let cnt = page.len() / 2;
    let mut d = 0usize;
    let mut wi = 0usize;
    let dst_len = dst.len();
    #[cfg(not(feature = "checked"))]
    if cnt * BSLACK <= dst_len {
        while wi < cnt {
            // SAFETY: d + (cnt - wi) * 64 <= dst_len; codes and arena ranges validated by the caller.
            let hit = unsafe { spell_b_avx2(page, wi, cnt, dst.as_mut_ptr(), d, meta, arena, dst_len) };
            match hit {
                Hit2::Done(nd) => return Some(nd),
                Hit2::Long { wi: lwi, w, d: ld } => {
                    let md = meta[w];
                    let (o, l) = ((md & 0xFFFF_FFFF) as usize, (md >> 32) as usize);
                    dst.get_mut(ld..ld + l)?.copy_from_slice(&arena[o..o + l]);
                    d = ld + l;
                    wi = lwi + 1;
                    if d + (cnt - wi) * BSLACK > dst_len {
                        break;
                    }
                }
            }
        }
    }
    for pair in page[wi * 2..].chunks_exact(2) {
        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
        let md = meta[w];
        let (o, l) = ((md & 0xFFFF_FFFF) as usize, (md >> 32) as usize);
        dst.get_mut(d..d + l)?.copy_from_slice(&arena[o..o + l]);
        d += l;
    }
    Some(d)
}

#[inline(never)]
fn emit_b(t: &Tour, pre: &[u8], dst: &mut [u8], meta: &[u64], arena: &[u8]) -> Option<usize> {
    let mut d = 0;
    for &s in &t.path {
        let (first, last, count) = (t.seg_head[s], t.seg_tail[s], t.seg_len[s]);
        let mut p = first;
        loop {
            let words = if p == last { usize::from(count) } else { PAGE_CODES };
            let start = page_start(pre.len(), p);
            let raw = pre.get(start..start + words * 2)?;
            d += spell_page_b(raw, dst.get_mut(d..)?, meta, arena)?;
            if p == last {
                break;
            }
            p = t.next_page[usize::from(p)];
        }
    }
    Some(d)
}

// ------------------------------------------------------------------------------------------------ driver

#[inline(never)]
fn evict(buf: &mut [u8]) -> u64 {
    let mut s = 0u64;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(1);
        s += u64::from(buf[i]);
    }
    s
}

fn bits_for(m: usize) -> u32 {
    (usize::BITS - (m - 1).leading_zeros()).max(1)
}

fn tpath(path: &str) -> String {
    let data = std::env::var("UC_DATA").unwrap_or_else(|_| "/tmp/claude-0/s/999598212557/scratchpad/uc/data".into());
    let name = path.rsplit('/').next().unwrap();
    let stem = name.split('.').next().unwrap();
    let (sset, id) = stem.split_once('-').unwrap();
    format!("{data}/{sset}/b{:04}.T", id.parse::<usize>().unwrap())
}

/// dictionary layouts from the raw words and the RLE1 hits (setup, outside the ROI: the constructor materialises
/// the dictionary; only the scan is charged to the consumer)
/// SPI dictionary edit (ROI, speller B): every word holding RLE1 count bytes is re-spelled once (word-local law,
/// spi-consumer.md s3): its edited bytes are appended after the raw arena and its meta entry repointed. The raw
/// arena already ends in 64 slack bytes; one more 64-byte slack closes the appended region.
#[inline(never)]
fn spi_edit(arena: &mut Vec<u8>, meta: &mut [u64], hits: &[Hit]) {
    let mut i = 0;
    while i < hits.len() {
        let k = hits[i].0 as usize;
        let md = meta[k];
        let (o, l) = ((md & 0xFFFF_FFFF) as usize, (md >> 32) as usize);
        let start = arena.len();
        let mut prev = o;
        while i < hits.len() && hits[i].0 as usize == k {
            let (_, j, letter, cnt) = hits[i];
            copy_within_push(arena, prev, o + j as usize);
            for _ in 0..cnt {
                arena.push(letter);
            }
            prev = o + j as usize + 1;
            i += 1;
        }
        copy_within_push(arena, prev, o + l);
        meta[k] = start as u64 | (((arena.len() - start) as u64) << 32);
    }
    arena.extend_from_slice(&[0u8; 64]);
}

/// Reference hits (setup, not ROI): the word-local parse run on every word, no candidate filter; the ROI scan must
/// reproduce it exactly.
#[inline(never)]
fn ref_hits(off: &[u32], words: &[u8]) -> Vec<Hit> {
    let mut h = Vec::new();
    for k in 0..off.len() - 1 {
        parse_word(k as u32, &words[off[k] as usize..off[k + 1] as usize], &mut h);
    }
    h
}

/// Byte loop (not a libc call, so the cost profiler attributes it to the edit stage; biased up for long copies).
#[inline(always)]
fn copy_within_push(arena: &mut Vec<u8>, a: usize, b: usize) {
    for t in a..b {
        let x = arena[t];
        arena.push(x);
    }
}

/// Raw (unedited) speller-B layout as the constructor would leave it: words back to back, 64 slack bytes, meta =
/// offset | length << 32; capacity for the appended edits reserved up front (setup, outside the ROI).
fn spi_raw_layout(s: &SpiIn) -> (Vec<u64>, Vec<u8>) {
    let mut arena = Vec::with_capacity(s.words.len() + 64 + 64 * 1024);
    arena.extend_from_slice(&s.words);
    arena.extend_from_slice(&[0u8; 64]);
    let meta = (0..s.d).map(|k| u64::from(s.off[k]) | (u64::from(s.off[k + 1] - s.off[k]) << 32)).collect();
    (meta, arena)
}

fn spi_layouts(s: &SpiIn, hits: &[Hit]) -> (Vec<u32>, Vec<u64>, Vec<u8>, Vec<[u8; INLINE]>, Vec<u8>, Vec<u8>) {
    let mut edited: Vec<Vec<u8>> = (0..s.d).map(|k| s.words[s.off[k] as usize..s.off[k + 1] as usize].to_vec()).collect();
    let mut i = 0;
    while i < hits.len() {
        let k = hits[i].0 as usize;
        let w = &edited[k];
        let mut out = Vec::new();
        let mut prev = 0usize;
        while i < hits.len() && hits[i].0 as usize == k {
            let (_, j, letter, cnt) = hits[i];
            out.extend_from_slice(&w[prev..j as usize]);
            out.extend(std::iter::repeat(letter).take(usize::from(cnt)));
            prev = j as usize + 1;
            i += 1;
        }
        out.extend_from_slice(&w[prev..]);
        edited[k] = out;
    }
    let elen: Vec<u32> = edited.iter().map(|w| w.len() as u32).collect();
    // speller B
    let mut arena = Vec::new();
    let mut meta = Vec::with_capacity(s.d);
    for w in &edited {
        meta.push(arena.len() as u64 | ((w.len() as u64) << 32));
        arena.extend_from_slice(w);
    }
    arena.extend_from_slice(&[0u8; 64]);
    // speller A (shipped layout): inline <= 16 B, LONG above
    let mut slots = Vec::with_capacity(s.d);
    let mut widths = Vec::with_capacity(s.d);
    let mut long = Vec::new();
    for w in &edited {
        if w.len() <= INLINE {
            let mut sl = [0u8; INLINE];
            sl[..w.len()].copy_from_slice(w);
            slots.push(sl);
            widths.push(w.len() as u8);
        } else {
            let mut sl = [0u8; INLINE];
            sl[0..4].copy_from_slice(&(long.len() as u32).to_le_bytes());
            long.extend_from_slice(w);
            sl[4..8].copy_from_slice(&(long.len() as u32).to_le_bytes());
            slots.push(sl);
            widths.push(LONG);
        }
    }
    (elen, meta, arena, slots, widths, long)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args[0].clone();
    if mode == "selftest" {
        // G1* on synthetic piece sets (comma code 5): a self-overlapping run, a 2-chain, a 3-chain
        assert!(!g1_star(&[[10, 11, 3, 5]], 5));
        assert!(g1_star(&[[10, 20, 1, 5], [20, 30, 1, 5]], 5));
        assert!(!g1_star(&[[10, 20, 1, 5], [20, 30, 1, 5], [30, 40, 1, 5]], 5));
        assert!(g1_star(&[[10, 20, 1, 5], [30, 40, 1, 5], [20, 50, 1, 7]], 5));
        assert!(g1_star(&[], 5));
        println!("selftest ok");
        return;
    }
    let cold = args.iter().any(|a| a == "--cold");
    let files: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with("--")).collect();
    let table = crc_table();
    let mut ev = vec![0u8; 16 << 20];
    let mut keep: Vec<Vec<u8>> = Vec::new(); // fresh outputs stay mapped (no reuse of output memory)
    let mut links: Vec<u32> = vec![0; 1 << 18];
    let mut pre: Vec<u8> = vec![0; 1 << 20];
    let mut np: Vec<u16> = Vec::new();
    let mut aa: Vec<[u32; 4]> = Vec::new();
    let mut aa_starts = [0u32; 257];
    let mut hits: Vec<Hit> = Vec::new();
    let mut fails = 0;
    for f in files {
        let t = fs::read(tpath(f)).unwrap();
        let want = check_unrle(&t);
        let t0 = Instant::now();
        let (len, crc, ok_out, stats, times);
        if mode == "open" {
            let o = read_opn(f);
            let m = o.m;
            let bits = bits_for(m);
            let stop = (u32::MAX >> bits).min(65_535);
            let qs = build_queues(&o);
            let mut bands = o.bands.clone();
            for b in &mut bands {
                b[0] += o.qstart[b[3] as usize];
            }
            assert!(o.widths.len() as u32 <= stop && m >= 256 && m <= (1 << bits));
            for (w, s) in o.widths.iter().zip(&o.slots) {
                if *w == LONG {
                    long_word(s, &o.long);
                } else {
                    assert!(usize::from(*w) <= INLINE);
                }
            }
            let ln = &mut links[..m];
            let a = Instant::now();
            open_wire(&qs, &bands, &o.cursors, &o.ret_start, bits, ln, &mut aa, &mut aa_starts);
            open_patch(ln, &o.patches, bits);
            let tw = a.elapsed();
            assert!(validate_links(ln, bits));
            let max_pages = m / 256 + N + 2;
            let tape = &mut pre[..max_pages * PAGE_BYTES];
            let a = Instant::now();
            let tour = chase_dispatch(bits, ln, o.root, stop, max_pages, tape, &mut np).expect("chase refused");
            let tc = a.elapsed();
            if cold {
                evict(&mut ev);
            }
            let mut dst = vec![0u8; o.final_n];
            let a = Instant::now();
            len = emit_shipped(&tour, tape, &mut dst, &o.slots, &o.widths, &o.long).expect("emit refused");
            let ts = a.elapsed();
            crc = check_crc(&table, &dst[..len]);
            ok_out = len == o.final_n && dst[..len] == want[..] && crc == o.crc;
            stats = format!("\"m\":{m},\"bits\":{bits},\"bands\":{},\"aa\":{},\"D\":{},\"pages\":{},\"n\":{}", bands.len(), aa.len(), o.widths.len(), tour.pages, o.n);
            times = (tw, tc, ts);
            np = tour.next_page;
            keep.push(dst);
        } else {
            let s = read_spi(f);
            let v = s.v;
            let bits = bits_for(v);
            let stop = (u32::MAX >> bits).min(65_535);
            assert!(s.d as u32 <= stop && v >= 256 && v <= (1 << bits));
            // the code of the one-byte word ',' (a constructor fact: the trie child of the root by ',')
            let comma = (0..s.d).find(|&k| s.off[k + 1] - s.off[k] == 1 && s.words[s.off[k] as usize] == b',').map(|k| k as u32);
            assert_eq!(comma.is_none(), s.g1);
            // reference layouts (setup, before the constructor-output layout so that they are older in every cache)
            let hits_ref = ref_hits(&s.off, &s.words);
            let (elen, meta_a, arena_a, slots, widths, long) = spi_layouts(&s, &hits_ref);
            let (meta_a, arena_a, slots, widths, long) =
                if mode == "spi-a" { (meta_a, arena_a, slots, widths, long) } else { drop((meta_a, arena_a, slots, widths, long)); Default::default() };
            let a = Instant::now();
            let accepted = spi_rle1_scan(&s.off, &s.words, comma, &s.pieces, &mut hits);
            assert!(accepted, "G1* refusal: fall back to Open");
            let t_scan = a.elapsed();
            let (mut meta, mut arena) = spi_raw_layout(&s);
            let a = Instant::now();
            // raw word lengths (constructor output: the trie depth of each word), for the cover guard sum(w*raw) == n
            let rawlen: Vec<u32> = (0..s.d).map(|k| s.off[k + 1] - s.off[k]).collect();
            if mode != "spi-a" {
                spi_edit(&mut arena, &mut meta, &hits);
            }
            let tr = a.elapsed() + t_scan;
            assert_eq!(hits, hits_ref);
            if mode == "spi-a" {
                (meta, arena) = (meta_a, arena_a);
            }
            for (k, &md) in meta.iter().enumerate() {
                assert_eq!((md >> 32) as u32, elen[k]);
                assert!((md & 0xFFFF_FFFF) as usize + ((md >> 32) as usize).max(64) <= arena.len());
            }
            let a = Instant::now();
            let fin = if mode == "spi-a" {
                spi_wire(&s.pieces, bits, &mut links[..v], &elen)
            } else {
                spi_wire_fast(&s.pieces, bits, &mut links[..v + 8], v, &meta, &rawlen, s.n as u64)
            }
            .expect("pieces refused");
            let ln = &mut links[..v];
            let tw = a.elapsed();
            eprintln!("vm_split rle1_us {} wire_us {}", tr.as_micros(), tw.as_micros());
            if fin as usize != s.final_n { eprintln!("ORACLE-NOTE consumer final length {} != oracle final_n {} (oracle check disabled in this copy; production has no oracle)", fin, s.final_n); }
            assert!(validate_links(ln, bits));
            let max_pages = v / 256 + N + 2;
            let tape = &mut pre[..max_pages * PAGE_BYTES];
            let a = Instant::now();
            let tour = chase_dispatch(bits, ln, s.root, stop, max_pages, tape, &mut np).expect("chase refused");
            let tc = a.elapsed();
            if cold {
                evict(&mut ev);
            }
            let mut dst = vec![0u8; fin as usize];
            let a = Instant::now();
            len = if mode == "spi-a" {
                emit_shipped(&tour, tape, &mut dst, &slots, &widths, &long)
            } else {
                emit_b(&tour, tape, &mut dst, &meta, &arena)
            }
            .expect("emit refused");
            let ts = a.elapsed();
            crc = check_crc(&table, &dst[..len]);
            ok_out = len == s.final_n && dst[..len] == want[..] && crc == s.crc;
            stats = format!(
                "\"V\":{v},\"bits\":{bits},\"pieces\":{},\"D\":{},\"lam\":{},\"arena\":{},\"rle_hits\":{},\"pages\":{},\"n\":{}",
                s.pieces.len(),
                s.d,
                s.words.len(),
                arena.len(),
                hits.len(),
                tour.pages,
                s.n
            );
            times = (tw, tc, ts);
            np = tour.next_page;
            keep.push(dst);
        }
        if !ok_out {
            fails += 1;
        }
        println!(
            "{{\"mode\":\"{mode}\",\"file\":\"{f}\",\"exact\":{ok_out},\"len\":{len},\"crc\":{crc},{stats},\"vm_us\":[{},{},{}],\"vm_total_us\":{}}}",
            times.0.as_micros(),
            times.1.as_micros(),
            times.2.as_micros(),
            t0.elapsed().as_micros()
        );
    }
    eprintln!("fails {fails} evict {}", evict(&mut ev[..64]));
    std::process::exit(if fails == 0 { 0 } else { 1 });
}
