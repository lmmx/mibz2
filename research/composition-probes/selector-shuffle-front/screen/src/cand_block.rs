#![deny(unsafe_op_in_unsafe_fn)]
// A block's header and its Huffman-coded symbols, read in order from the stream: the one
//! part of the decode that must be sequential, since a block's end is known only once its
//! symbols are decoded. Every check libbzip2 1.0.8 makes here (`decompress.c`) is made
//! the same way, in the same terms, so a stream libbzip2 refuses is refused here too.

use super::bits::{Bits, Reg};
use super::huff::{Huff, Patches, SymSink, CHUNK_LEN, GROUP, MAX_ALPHA};
use super::ErrorKind;
use std::cell::RefCell;

/// A block header's magic (pi) and the stream end's (sqrt(pi))
pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;

/// libbzip2's bounds
const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
/// The most symbols a block can hold (every selector used, the last ending in EOB)
pub const MAX_SYMS: usize = MAX_SELECTORS * GROUP;
/// Skip 2-symbol pair table pass on runt blocks with fewer than this many selectors.
const PAIR_GATE_SEL: usize = 64;
/// Skip the 3-symbol table pass on blocks with fewer than this many selectors: on Wikidata
/// these are 46% of blocks but under 0.05% of symbols, too few to repay the pass.
const TRIPLE_GATE_SEL: usize = 1024;

/// Compact 1-byte-per-symbol buffer (`0..=255`) plus a sparse `u32` side-list for literal
/// symbol `256` (`n_in_use == 256` only; empty and zero-allocated for every `n_in_use <= 255`
/// block). `EOB` is implicit at `bytes.len()`; each index in `pos256` holds a `255u8`
/// placeholder in `bytes` so run-symbol tests (`s <= 1`) stay exact without consulting `pos256`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SymBuf {
    pub(crate) bytes: Vec<u8>,
    pub(crate) pos256: Vec<u32>,
}

impl SymBuf {
    #[inline]
    #[cfg(test)]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[inline]
    #[allow(dead_code)]
    pub(crate) fn byte_len(&self) -> usize {
        self.bytes.len() + self.pos256.len() * std::mem::size_of::<u32>()
    }

    #[inline]
    #[allow(dead_code)]
    pub(crate) fn byte_capacity(&self) -> usize {
        self.bytes.capacity() + self.pos256.capacity() * std::mem::size_of::<u32>()
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
    }

    /// A `u16` block's symbols up to its end-of-block symbol. A synthetic block without one
    /// (the scanner never hands one over) is read as the `u16` loops read it: a trailing run
    /// that no symbol closes adds no rows, so it is dropped here rather than closed by the
    /// implicit end.
    #[cfg(test)]
    pub(crate) fn from_u16_slice(syms: &[u16], eob: u16) -> Self {
        let mut out = Self::new();
        let mut ended = false;
        for &s in syms {
            if s > 1 && s == eob {
                ended = true;
                break;
            }
            if s >= 256 {
                out.pos256.push(out.bytes.len() as u32);
                out.bytes.push(255);
            } else {
                out.bytes.push(s as u8);
            }
        }
        if !ended {
            while out.bytes.last().is_some_and(|&s| s <= 1) {
                out.bytes.pop();
            }
        }
        out
    }
}

impl SymSink for SymBuf {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        let base = self.bytes.len();
        self.bytes.extend_from_slice(chunk);
        for &p in pos {
            let at = base + p as usize;
            self.bytes[at] = 255;
            self.pos256.push(at as u32);
        }
    }

    /// `EOB` is implicit at `bytes.len()`
    #[inline(always)]
    fn push_end(&mut self, _eob: u16) {}
}

/// Internal compact counterpart of [`Symbols`] used across the scanner, parallel job queue,
/// and workers to halve symbol handover memory and traffic while preserving the public
/// [`Symbols`] (`Vec<u16>`) API unchanged.
pub(crate) struct CompactSymbols {
    pub(crate) crc: u32,
    pub(crate) orig_ptr: u32,
    pub(crate) seq_to_unseq: [u8; 256],
    pub(crate) syms: SymBuf,
    #[allow(dead_code)]
    pub(crate) eob: u16,
    pub(crate) max_len: usize,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum CompactItem {
    Block(CompactSymbols),
    End(u32),
}

/// A block's header and symbols (phase 1's output), for a worker to finish
pub struct Symbols {
    /// the CRC the block stores, of its decoded bytes
    pub crc: u32,
    pub orig_ptr: u32,
    /// the bytes in use, in order: an MTF value's byte
    pub seq_to_unseq: [u8; 256],
    /// the MTF/RLE2 symbols, the last of them `eob`
    pub syms: Vec<u16>,
    pub eob: u16,
    /// the stream's block size bound: 100,000 x its level
    pub max_len: usize,
}

// (a block's symbols move through by value, once a block: boxing them would allocate
// a block's worth for nothing)
#[allow(clippy::large_enum_variant)]
pub enum Item {
    Block(Symbols),
    /// the stream's end, and the combined CRC it stores
    End(u32),
}

/// Reusable front-end scratch (`72 KiB` of coalesced selector runs + `6 x 7 KiB` L1d-resident
/// `Huff` tables + `1 KiB` L1d-hot symbol staging chunk of bytes + its `2 KiB` cold list of
/// symbol-`256` positions).
pub struct ScanScratch {
    /// the block's selectors as runs (see [`run`]), adjacent runs of different groups, then
    /// an end mark
    runs: Box<[u32; RUNS_LEN]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
}

impl Default for ScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([0; RUNS_LEN]),
            tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

thread_local! {
    static TLS_SCAN_SCRATCH: RefCell<ScanScratch> = RefCell::new(ScanScratch::default());
}

/// Drop-in `read_item` reusing thread-local `ScanScratch` for callers without explicit scratch.
pub fn read_item(br: &mut Bits, level: u32, syms: Vec<u16>) -> Result<Item, (ErrorKind, Vec<u16>)> {
    TLS_SCAN_SCRATCH.with(|cell| {
        if let Ok(mut sc) = cell.try_borrow_mut() {
            read_item_with_scratch(br, level, syms, &mut sc)
        } else {
            let mut sc = ScanScratch::default();
            read_item_with_scratch(br, level, syms, &mut sc)
        }
    })
}

/// Internal compact `read_item` reusing thread-local `ScanScratch`.
pub(crate) fn read_item_compact(
    br: &mut Bits,
    level: u32,
    syms: SymBuf,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
    TLS_SCAN_SCRATCH.with(|cell| {
        if let Ok(mut sc) = cell.try_borrow_mut() {
            read_item_compact_with_scratch(br, level, syms, &mut sc)
        } else {
            let mut sc = ScanScratch::default();
            read_item_compact_with_scratch(br, level, syms, &mut sc)
        }
    })
}

/// Decode all coalesced same-selector runs of a block into `syms`, preserving exact per-group
/// `Truncated` / `bit_pos` parity whenever input overrun is reachable.
#[inline(always)]
fn decode_runs_inner<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[u32],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for w in runs.windows(2) {
        let mut rem = ((w[1] >> 16) - (w[0] >> 16)) as usize;
        // (a one-hot group is never 0; `min` only bounds the index)
        let t = &tables[((w[0] & 0xff).trailing_zeros() as usize).min(MAX_GROUPS - 1)];
        while rem > 0 {
            // Each symbol consumes at most 20 bits (125 B per 50-symbol group); leaving 16 B of
            // refill/lookahead margin makes input overrun mathematically impossible across
            // `take` coalesced groups. Fast path avoids `/ 125` division completely.
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run(&mut r, data, chunk, patches, &mut ck, syms, take * GROUP) {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(err) => return (Err(err), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

/// Block-level BMI2 specialisation of [`decode_runs_inner`]: hoists dispatch to 1 call/block
/// so LLVM emits `shlx`/`shrx` throughout the inlined `decode_run` hot loop with zero
/// `vzeroupper` and zero unsafe operations in the body (`#![deny(unsafe_op_in_unsafe_fn)]`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[u32],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, runs, r, data, chunk, patches, syms)
}

fn decode_runs_scalar<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[u32],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, runs, r, data, chunk, patches, syms)
}

fn decode_runs<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[u32],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: `std::is_x86_feature_detected!("bmi2")` guarantees the CPU executes BMI2
        // instructions (`shlx`/`shrx`). `decode_runs_bmi2` executes only safe Rust under
        // `#![deny(unsafe_op_in_unsafe_fn)]`.
        return unsafe { decode_runs_bmi2(tables, runs, r, data, chunk, patches, syms) };
    }
    decode_runs_scalar(tables, runs, r, data, chunk, patches, syms)
}

/// `LOW_MASK[j]`: the MTF list's bytes below position `j`
const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

/// Room for every selector its own run, the end mark, and a whole four-run store
const RUNS_LEN: usize = MAX_SELECTORS + 4;

/// A run of selectors naming one group: the group as a one-hot byte in bits `0..8`, the index
/// of its first selector in bits `16..32`. A run ends where the next one (or the end mark, of
/// group 0) starts, so a reader can append runs without knowing their lengths.
#[inline(always)]
fn run(one_hot: u8, first: usize) -> u32 {
    one_hot as u32 | (first as u32) << 16
}

/// The groups `0..6` in order, one-hot, one a byte: the MTF list's start
const MTF_START: u64 = 0x2010_0804_0201;

/// Move MTF position `j`'s group to the front, returning it
#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

/// The bytes of a [`SEL_LUT`] entry
const SEL_LIST: usize = 4;
const SEL_OFFS: usize = 10;
const SEL_BITS: usize = 14;
const SEL_COUNT: usize = 15;
/// Whole [`SEL_LUT`] steps a refill's 56 bits allow
#[cfg(target_arch = "x86_64")]
const SEL_STEPS: usize = 7;

/// An 8-bit prefix's whole selectors, six groups in use, as one shuffle of the MTF list (held in
/// a register's bytes `4..10`):
/// - bytes `0..4`: where the list holds the group of each run that opens (at most 4: a selector
///   that opens one takes 2 bits or more), `0x80` (a zero byte) past the last;
/// - bytes `4..10`: where the list after them comes from;
/// - bytes `10..14`: each opening run's first selector, counted from the step's first;
/// - byte `14`: the bits they take; byte `15`: how many selectors (`0..4`), runs (`4..8`).
///
/// A prefix that starts with a bad selector (6 `1`s) takes nothing, leaving it to be reported.
const fn build_sel_lut() -> [[u8; 16]; 256] {
    let mut lut = [[0u8; 16]; 256];
    let mut p = 0usize;
    while p < 256 {
        let mut e = [0x80u8; 16];
        let mut list = [0u8; MAX_GROUPS];
        let mut i = 0;
        while i < MAX_GROUPS {
            list[i] = (SEL_LIST + i) as u8;
            i += 1;
        }
        let (mut bits, mut count, mut opened) = (0usize, 0u8, 0usize);
        loop {
            let mut j = 0usize;
            while bits + j < 8 && (p >> (7 - bits - j)) & 1 == 1 {
                j += 1;
            }
            if bits + j >= 8 || j >= MAX_GROUPS {
                break;
            }
            if j > 0 {
                let v = list[j];
                let mut i = j;
                while i > 0 {
                    list[i] = list[i - 1];
                    i -= 1;
                }
                list[0] = v;
                e[opened] = v;
                e[SEL_OFFS + opened] = count;
                opened += 1;
            }
            count += 1;
            bits += j + 1;
        }
        let mut i = 0;
        while i < MAX_GROUPS {
            e[SEL_LIST + i] = list[i];
            i += 1;
        }
        e[SEL_BITS] = bits as u8;
        e[SEL_COUNT] = count | (opened as u8) << 4;
        lut[p] = e;
        p += 1;
    }
    lut
}

/// `4 KiB`
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
#[repr(align(64))]
struct SelLut([[u8; 16]; 256]);
static SEL_LUT: SelLut = SelLut(build_sel_lut());

/// Where a selector reader is: `at` selectors read of the block's, `n` runs opened, the MTF
/// list, the groups used (one-hot, so a mask).
struct Sel {
    at: usize,
    n: usize,
    mtf: u64,
    used: u8,
}

/// Whole steps of [`SEL_LUT`] while `SEL_STEPS` of them cannot pass `n_sel`, stopping early at a
/// bad selector. The caller has checked that six groups are in use, the first selector is read
/// and the input cannot run out.
///
/// # Safety
/// The CPU must have AVX and BMI2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,bmi2")]
unsafe fn read_selectors_avx(
    mut r: Reg,
    data: &[u8],
    n_sel: usize,
    runs: &mut [u32; RUNS_LEN],
    s: &mut Sel,
) -> Reg {
    use std::arch::x86_64::*;
    let (mut at, mut n) = (s.at, s.n);
    // SAFETY: (all below) the caller vouches for AVX (and so SSSE3 and SSE4.1); each load reads
    // a 16-byte array and each store writes a bounds-checked 16-byte slice
    unsafe {
        let mut list = _mm_slli_si128::<{ SEL_LIST as i32 }>(_mm_cvtsi64_si128(s.mtf as i64));
        let mut used = _mm_setzero_si128();
        let mut first = _mm_set1_epi32((at << 16) as i32);
        let z = -1i8;
        // bytes `0..4` to the low byte of each lane; the offsets, and the count, to its byte 2
        let to_group = _mm_setr_epi8(0, z, z, z, 1, z, z, z, 2, z, z, z, 3, z, z, z);
        let to_first = _mm_setr_epi8(z, z, 10, z, z, z, 11, z, z, z, 12, z, z, z, 13, z);
        let to_count = _mm_setr_epi8(z, z, 15, z, z, z, 15, z, z, z, 15, z, z, z, 15, z);
        let low4 = _mm_set1_epi32(0x000f_0000);
        while at + 8 * SEL_STEPS <= n_sel {
            r.refill(data);
            let mut count = 0;
            for _ in 0..SEL_STEPS {
                let e = &SEL_LUT.0[(r.buf >> 56) as usize];
                let m = _mm_loadu_si128(e.as_ptr().cast());
                list = _mm_shuffle_epi8(list, m);
                let groups = _mm_shuffle_epi8(list, to_group);
                used = _mm_or_si128(used, groups);
                let firsts = _mm_add_epi32(first, _mm_shuffle_epi8(m, to_first));
                let out = &mut runs[n..n + 4];
                _mm_storeu_si128(out.as_mut_ptr().cast(), _mm_or_si128(groups, firsts));
                first = _mm_add_epi32(first, _mm_and_si128(_mm_shuffle_epi8(m, to_count), low4));
                count = e[SEL_COUNT] as usize;
                n += count >> 4;
                at += count & 15;
                r.skip_short(e[SEL_BITS] as u32);
            }
            if count == 0 {
                break;
            }
        }
        let used = _mm_or_si128(used, _mm_srli_si128::<8>(used));
        let used = _mm_or_si128(used, _mm_srli_si128::<4>(used));
        s.used |= _mm_cvtsi128_si32(used) as u8;
        s.mtf = _mm_cvtsi128_si64(_mm_srli_si128::<{ SEL_LIST as i32 }>(list)) as u64
            & 0xffff_ffff_ffff;
    }
    s.at = at;
    s.n = n;
    r
}

/// A block's `n_sel` MTF-coded selectors into `runs` (see [`run`]), adjacent runs of different
/// groups, then an end mark. Returns the run count and the mask of groups used. Every `0` bit is
/// a selector repeating the front group. Where the input cannot be overrun, whole 8-bit prefixes
/// are taken by table where the CPU can, and the rest a run of repeats at a time, counted with
/// one `leading_zeros`; otherwise one selector at a time, with libbzip2's overrun check after
/// each. All read exactly the same bits, and fail at the same bit with the same error.
#[inline(always)]
pub(crate) fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [u32; RUNS_LEN],
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut s = Sel {
        at: 0,
        n: 0,
        mtf: MTF_START,
        used: 0,
    };
    // a selector takes at most `n_groups <= 6` bits, so `n_sel` bytes past the reader's
    // position (plus a refill's 8) cannot run out: no overrun check is needed
    let ample = n_sel <= MAX_SELECTORS && r.pos.saturating_add(n_sel + 8) <= data_len;
    let end = n_sel.min(MAX_SELECTORS);
    let mut i = 0usize;
    while i < n_sel {
        if r.live < 8 {
            r.refill(data);
        }
        if ample && i > 0 {
            #[cfg(target_arch = "x86_64")]
            if i == 1
                && n_groups == MAX_GROUPS
                && n_sel > 8 * SEL_STEPS
                && std::is_x86_feature_detected!("avx")
                && std::is_x86_feature_detected!("bmi2")
            {
                s.at = i;
                // SAFETY: AVX and BMI2 are checked above
                *r = unsafe { read_selectors_avx(*r, data, n_sel, runs, &mut s) };
                i = s.at;
                if r.live < 8 {
                    r.refill(data);
                }
            }
            // the `0` bits: selectors repeating the front group (`live` caps the bits counted
            // to real ones)
            let k = r.buf.leading_zeros().min(r.live).min((n_sel - i) as u32);
            r.skip_short(k);
            i += k as usize;
            if i == n_sel {
                break;
            }
            if r.live < 8 {
                // (with fewer than 8 bits left the count may have stopped at `live`, not at
                // a `1`: refill and count on)
                continue;
            }
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        if i < MAX_SELECTORS && (j > 0 || i == 0) {
            let v = mtf_take(&mut s.mtf, j);
            s.used |= v;
            runs[s.n] = run(v, i);
            s.n += 1;
        }
        i += 1;
        if !ample && r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
    }
    runs[s.n] = run(0, end);
    Ok((s.n, s.used))
}

/// An 8-bit prefix's run of complete delta-coded code lengths (`0`: same, `10`: +1,
/// `11`: -1, each length ended by a `0`): how many (up to 8) and bits they take, each one's
/// offset from the starting length, the net change, and the lowest and highest the length
/// passes through on the way (libbzip2 checks every one is within `1..=20`).
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct MultiDelta {
    bits: u8,
    count: u8,
    min_off: i8,
    max_off: i8,
    net: i8,
    offs: [i8; 8],
}

const fn build_delta_lut() -> [MultiDelta; 256] {
    let mut lut = [MultiDelta {
        bits: 0,
        count: 0,
        min_off: 0,
        max_off: 0,
        net: 0,
        offs: [0; 8],
    }; 256];
    let mut p = 0usize;
    while p < 256 {
        let mut e = lut[p];
        // `bit`: the next unread bit's index below the prefix's top (`8` once all read)
        let mut bit = 0usize;
        let mut off = 0i8;
        while e.count < 8 {
            let (mut b, mut o, mut lo, mut hi) = (bit, off, e.min_off, e.max_off);
            let mut ended = false;
            while b < 8 {
                let first = (p >> (7 - b)) & 1;
                b += 1;
                if first == 0 {
                    ended = true;
                    break;
                }
                if b == 8 {
                    break;
                }
                let second = (p >> (7 - b)) & 1;
                b += 1;
                o += if second == 1 { -1 } else { 1 };
                if o < lo {
                    lo = o;
                }
                if o > hi {
                    hi = o;
                }
            }
            if !ended {
                break;
            }
            e.offs[e.count as usize] = o;
            e.count += 1;
            e.bits = b as u8;
            e.min_off = lo;
            e.max_off = hi;
            e.net = o;
            bit = b;
            off = o;
        }
        lut[p] = e;
        p += 1;
    }
    lut
}

/// `4 KiB`, L1d-resident
static DELTA_LUT: [MultiDelta; 256] = build_delta_lut();

/// One table's `lens.len()` delta-coded code lengths. Where 8 or more remain and the next
/// 8 bits are real input (so no overrun check could fire), one `DELTA_LUT` lookup takes up
/// to 8 lengths at once, if every length it passes through is within `1..=20`; otherwise
/// one length at a time, exactly as libbzip2 (`decompress.c`) checks it.
#[inline(always)]
fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let data_len = data.len();
    let alpha = lens.len();
    let mut curr = r.bits(data, 5) as i32;
    let mut i = 0usize;
    while i < alpha {
        if r.live < 8 {
            r.refill(data);
        }
        if i + 8 <= alpha && r.pos <= data_len {
            let e = &DELTA_LUT[(r.buf >> 56) as usize];
            if e.count != 0 && curr + e.min_off as i32 >= 1 && curr + e.max_off as i32 <= 20 {
                let base = curr as u8;
                for (d, &o) in lens[i..i + 8].iter_mut().zip(&e.offs) {
                    *d = base.wrapping_add(o as u8);
                }
                curr += e.net as i32;
                r.skip_short(e.bits as u32);
                i += e.count as usize;
                continue;
            }
        }
        if (r.buf >> 63) == 0 && (1..=20).contains(&curr) {
            r.skip_short(1);
            lens[i] = curr as u8;
            i += 1;
            continue;
        }
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if !r.bit(data) {
                break;
            }
            if r.bit(data) {
                curr -= 1;
            } else {
                curr += 1;
            }
            if r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        lens[i] = curr as u8;
        i += 1;
    }
    Ok(())
}

#[allow(clippy::large_enum_variant)]
enum ParsedHeader {
    End(u32),
    Block {
        crc: u32,
        orig_ptr: u32,
        seq_to_unseq: [u8; 256],
        eob: u16,
        max_len: usize,
        n_runs: usize,
        r: Reg,
    },
}

#[inline(always)]
fn read_block_header(
    br: &mut Bits,
    level: u32,
    scratch: &mut ScanScratch,
) -> Result<ParsedHeader, ErrorKind> {
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(ParsedHeader::End(br.bits(32)));
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        // bzip2 0.9.0 and earlier randomised a block it could not sort fast; nothing has
        // written one since 0.9.5 (1999), and neither does Wikimedia
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }

    let (data, mut r) = br.parts();

    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err(ErrorKind::BadSelectors);
    }

    // the selectors, move-to-front coded, as coalesced runs; those past MAX_SELECTORS are
    // read and dropped (as libbzip2 1.0.8 does: some encoders round their number up)
    let (n_runs, used_groups) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err(k);
            }
        };

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }

    let eob = (alpha - 1) as u16;
    Ok(ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        r,
    })
}

/// The next item of a stream of level `level` (1-9) from `br`, at a block header or the
/// stream's end: a block's header and its symbols (into `syms`, reused), or the end and
/// its CRC. A block found to run past the input (`br.overran()`) is the caller's to judge.
///
/// Zero-allocation `read_item` using explicit `ScanScratch` (`Scanner<S>` and parallel workers).
pub fn read_item_with_scratch(
    br: &mut Bits,
    level: u32,
    mut syms: Vec<u16>,
    scratch: &mut ScanScratch,
) -> Result<Item, (ErrorKind, Vec<u16>)> {
    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) =
        match read_block_header(br, level, scratch) {
            Ok(ParsedHeader::End(stored)) => return Ok(Item::End(stored)),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            Err(k) => return Err((k, syms)),
        };

    if syms.capacity() < MAX_SYMS {
        syms.clear();
        syms.reserve(MAX_SYMS);
    } else {
        syms.clear();
    }
    let data = br.parts().0;
    let (res, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..=n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );

    br.set(r);
    if let Err(err) = res {
        return Err((err, syms));
    }
    Ok(Item::Block(Symbols {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
    }))
}

/// Compact `u8` twin of [`read_item_with_scratch`] writing symbols into a recycled [`SymBuf`].
pub(crate) fn read_item_compact_with_scratch(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut ScanScratch,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) =
        match read_block_header(br, level, scratch) {
            Ok(ParsedHeader::End(stored)) => return Ok((CompactItem::End(stored), Some(syms))),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            Err(k) => return Err((k, syms)),
        };

    syms.clear();
    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
    let data = br.parts().0;
    let (res, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..=n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );

    br.set(r);
    if let Err(err) = res {
        return Err((err, syms));
    }
    Ok((
        CompactItem::Block(CompactSymbols {
            crc,
            orig_ptr,
            seq_to_unseq,
            syms,
            eob,
            max_len,
        }),
        None,
    ))
}

