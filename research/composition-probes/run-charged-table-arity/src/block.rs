#![deny(unsafe_op_in_unsafe_fn)]
//! A block's header and its Huffman-coded symbols, read in order from the stream: the one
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
    /// the block's selectors as `(group, count)` runs, adjacent runs of different groups
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u8; CHUNK_LEN]>,
    patches: Box<Patches>,
}

impl Default for ScanScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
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
fn decode_runs_inner<const K1: bool, const N3: bool, S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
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
            match t.decode_run::<K1, N3, S>(&mut r, data, chunk, patches, &mut ck, syms, take * GROUP) {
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
unsafe fn decode_runs_bmi2<const K1: bool, const N3: bool, S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner::<K1, N3, S>(tables, runs, r, data, chunk, patches, syms)
}

fn decode_runs_scalar<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner::<false, false, S>(tables, runs, r, data, chunk, patches, syms)
}

fn decode_runs<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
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
        return unsafe { if super::K1.load(std::sync::atomic::Ordering::Relaxed) { if super::N3.load(std::sync::atomic::Ordering::Relaxed) { decode_runs_bmi2::<true, true, S>(tables, runs, r, data, chunk, patches, syms) } else { decode_runs_bmi2::<true, false, S>(tables, runs, r, data, chunk, patches, syms) } } else { decode_runs_bmi2::<false, false, S>(tables, runs, r, data, chunk, patches, syms) } };
    }
    decode_runs_scalar(tables, runs, r, data, chunk, patches, syms)
}

/// `LOW_MASK[j]`: the MTF list's bytes below position `j`
const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

/// Move MTF position `j`'s group to the front, returning it
#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

/// A block's `n_sel` MTF-coded selectors into `runs` as `(group, count)` runs, adjacent runs
/// of different groups (so the decode never rescans selectors to coalesce them). Returns the
/// run count and the mask of groups used. Every `0` bit is a selector repeating the front
/// group, so where the input cannot be overrun a run of them is counted with one
/// `leading_zeros`, one iteration per run; otherwise one selector at a time, with
/// libbzip2's overrun check after each. Both read exactly the same bits, and fail at the
/// same bit with the same error.
#[inline(always)]
fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    // a selector takes at most `n_groups <= 6` bits, so `n_sel` bytes past the reader's
    // position (plus a refill's 8) cannot run out: no overrun check is needed
    if n_sel <= MAX_SELECTORS && r.pos.saturating_add(n_sel + 8) <= data_len {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        let mut g = mtf_take(&mut mtf, j);
        let mut run = 1usize;
        let mut rem = n_sel - 1;
        while rem > 0 {
            if r.live < 8 {
                r.refill(data);
            }
            // the `0` bits: selectors repeating `g` (`live` caps the bits counted to real ones)
            let k = r.buf.leading_zeros().min(r.live).min(rem as u32);
            r.skip_short(k);
            run += k as usize;
            rem -= k as usize;
            if rem == 0 || r.live < 8 {
                // (with fewer than 8 bits left the count may have stopped at `live`, not at
                // a `1`: refill and count on)
                continue;
            }
            // a `1` bit, with 8 or more live as libbzip2's reader has: a selector naming
            // another group (MTF position `j >= 1`)
            let j = (!r.buf).leading_zeros() as usize;
            if j >= n_groups {
                r.skip_short(n_groups as u32);
                return Err(ErrorKind::BadSelector);
            }
            r.skip_short((j + 1) as u32);
            rem -= 1;
            runs[n_runs] = (g, run as u16);
            n_runs += 1;
            used |= 1u8 << g;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        return Ok((n_runs, used));
    }
    let mut cur: Option<(u8, usize)> = None;
    for i in 0..n_sel {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;
            cur = match cur {
                Some((g, n)) if g == v => Some((g, n + 1)),
                Some((g, n)) => {
                    runs[n_runs] = (g, n as u16);
                    n_runs += 1;
                    Some((v, 1))
                }
                None => Some((v, 1)),
            };
        }
        if r.pos > data_len && r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
    }
    if let Some((g, n)) = cur {
        runs[n_runs] = (g, n as u16);
        n_runs += 1;
    }
    Ok((n_runs, used))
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

    super::RUNS.with(|c| c.set((n_sel as u32, n_runs as u32)));
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples, n_sel.min(MAX_SELECTORS), n_runs);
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
        &scratch.runs[..n_runs],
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
        &scratch.runs[..n_runs],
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

