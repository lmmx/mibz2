#![deny(unsafe_op_in_unsafe_fn)]
//! A block's header and its Huffman-coded symbols, read in order from the stream: the one
//! part of the decode that must be sequential, since a block's end is known only once its
//! symbols are decoded. Every check libbzip2 1.0.8 makes here (`decompress.c`) is made
//! the same way, in the same terms, so a stream libbzip2 refuses is refused here too.

use super::bits::{Bits, Reg};
use super::huff::{
    Huff, CHUNK_LEN, CHUNK_STOP, CNT_SH, GROUP, LUT_BITS, MAX_ALPHA, STEPS, SYM1, SYM2,
};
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

/// Reusable 55 KiB front-end scratch (`18 KiB` selectors + `6 x 6 KiB` L1d-resident `Huff`
/// tables + `1 KiB` L1d-hot symbol staging chunk).
pub struct ScanScratch {
    selectors: Box<[u8; MAX_SELECTORS]>,
    tables: Box<[Huff; MAX_GROUPS]>,
    chunk: Box<[u16; CHUNK_LEN]>,
}

impl Default for ScanScratch {
    fn default() -> Self {
        Self {
            selectors: Box::new([0u8; MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u16; CHUNK_LEN]),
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

/// Decode all coalesced same-selector runs of a block into `syms`, preserving exact per-group
/// `Truncated` / `bit_pos` parity whenever input overrun is reachable.
#[inline(always)]
fn decode_runs_inner(
    tables: &[Huff; MAX_GROUPS],
    sel_buf: &[u8],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u16; CHUNK_LEN],
    syms: &mut Vec<u16>,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let sel_cap = sel_buf.len();
    let mut sel = 0usize;
    let mut ck = 0usize;
    while sel < sel_cap {
        let g = sel_buf[sel];
        let mut rem = 1usize;
        while sel + rem < sel_cap && sel_buf[sel + rem] == g {
            rem += 1;
        }
        sel += rem;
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
            match t.decode_run(&mut r, data, chunk, &mut ck, syms, take * GROUP) {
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
unsafe fn decode_runs_bmi2(
    tables: &[Huff; MAX_GROUPS],
    sel_buf: &[u8],
    r: Reg,
    data: &[u8],
    chunk: &mut [u16; CHUNK_LEN],
    syms: &mut Vec<u16>,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, sel_buf, r, data, chunk, syms)
}

fn decode_runs_scalar(
    tables: &[Huff; MAX_GROUPS],
    sel_buf: &[u8],
    r: Reg,
    data: &[u8],
    chunk: &mut [u16; CHUNK_LEN],
    syms: &mut Vec<u16>,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(tables, sel_buf, r, data, chunk, syms)
}

fn decode_runs(
    tables: &[Huff; MAX_GROUPS],
    sel_buf: &[u8],
    r: Reg,
    data: &[u8],
    chunk: &mut [u16; CHUNK_LEN],
    syms: &mut Vec<u16>,
) -> (Result<(), ErrorKind>, Reg) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: `std::is_x86_feature_detected!("bmi2")` guarantees the CPU executes BMI2
        // instructions (`shlx`/`shrx`). `decode_runs_bmi2` executes only safe Rust under
        // `#![deny(unsafe_op_in_unsafe_fn)]`.
        return unsafe { decode_runs_bmi2(tables, sel_buf, r, data, chunk, syms) };
    }
    decode_runs_scalar(tables, sel_buf, r, data, chunk, syms)
}

/// Parsed block header metadata (A2 output) ready for A3 symbol decoding.
pub(crate) struct ParsedHeader {
    pub(crate) crc: u32,
    pub(crate) orig_ptr: u32,
    pub(crate) seq_to_unseq: [u8; 256],
    pub(crate) eob: u16,
    pub(crate) max_len: usize,
    pub(crate) sel_cap: usize,
    pub(crate) r: Reg,
}

#[allow(clippy::large_enum_variant)]
pub(crate) enum HeaderItem {
    Block(ParsedHeader),
    End(u32),
}

/// Parse a block header, selectors, and Huffman tables (A2) into `scratch`, leaving `br`
/// positioned at the first A3 symbol bit (or immediately past an `END_MAGIC` stream CRC).
#[inline(always)]
pub(crate) fn parse_block_header(
    br: &mut Bits,
    level: u32,
    scratch: &mut ScanScratch,
) -> Result<HeaderItem, ErrorKind> {
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(HeaderItem::End(br.bits(32)));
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
    let data_len = data.len();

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

    // the selectors, move-to-front coded; those past MAX_SELECTORS are read and dropped
    // (as libbzip2 1.0.8 does: some encoders round their number up)
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let sel_cap = n_sel.min(MAX_SELECTORS);
    let sel_buf = &mut scratch.selectors[..sel_cap];
    let mut used_groups = 0u8;
    // (`i` runs past `sel_buf`'s end: the selectors past MAX_SELECTORS are read, not kept)
    #[allow(clippy::needless_range_loop)]
    for i in 0..n_sel {
        if r.live < 8 {
            r.refill(data);
        }
        let j = (!r.buf).leading_zeros() as usize;
        if j >= n_groups {
            r.skip_short(n_groups as u32);
            br.set(r);
            return Err(ErrorKind::BadSelector);
        }
        r.skip_short((j + 1) as u32);
        if i < MAX_SELECTORS {
            let sh = (j * 8) as u32;
            let v = ((mtf >> sh) & 0xff) as u8;
            let low_mask = (1u64 << sh) - 1;
            mtf = (mtf & !((low_mask << 8) | 0xff)) | ((mtf & low_mask) << 8) | (v as u64);
            sel_buf[i] = v;
            used_groups |= 1u8 << v;
        }
        if r.pos > data_len && r.overran(data) {
            br.set(r);
            return Err(ErrorKind::Truncated);
        }
    }

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        let mut curr = r.bits(data, 5) as i32;
        for l in lens[..alpha].iter_mut() {
            if r.live < 8 {
                r.refill(data);
            }
            if (r.buf >> 63) == 0 && (1..=20).contains(&curr) {
                r.skip_short(1);
                *l = curr as u8;
                continue;
            }
            loop {
                if !(1..=20).contains(&curr) {
                    br.set(r);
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
                    br.set(r);
                    return Err(ErrorKind::Truncated);
                }
            }
            *l = curr as u8;
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs);
        }
    }

    br.set(r);
    Ok(HeaderItem::Block(ParsedHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob: (alpha - 1) as u16,
        max_len,
        sel_cap,
        r,
    }))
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
    let hdr = match parse_block_header(br, level, scratch) {
        Ok(HeaderItem::End(stored)) => return Ok(Item::End(stored)),
        Ok(HeaderItem::Block(hdr)) => hdr,
        Err(kind) => return Err((kind, syms)),
    };

    if syms.capacity() < MAX_SYMS {
        syms.clear();
        syms.reserve(MAX_SYMS);
    } else {
        syms.clear();
    }
    let (data, _) = br.parts();
    let sel_buf = &scratch.selectors[..hdr.sel_cap];
    let (res, r) = decode_runs(
        &scratch.tables,
        sel_buf,
        hdr.r,
        data,
        &mut scratch.chunk,
        &mut syms,
    );

    br.set(r);
    if let Err(err) = res {
        return Err((err, syms));
    }
    Ok(Item::Block(Symbols {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        seq_to_unseq: hdr.seq_to_unseq,
        syms,
        eob: hdr.eob,
        max_len: hdr.max_len,
    }))
}

// ---- 4-byte-stride safe BLOCK_MAGIC finder (zero unsafe, 2 KiB L1d bitmask tables) ----

const MASK48: u64 = (1u64 << 48) - 1;

/// Compile-time 2 x 1 KiB L1d-resident bitmask tables over the 32 exact interior byte pairs
/// `(w[j], w[j+1])` (`j in 1..=4`, `s in 0..8`) of `BLOCK_MAGIC`. Bit `8 * (j - 1) + s` is
/// set in `M0[w[j]]` and `M1[w[j+1]]`, so `M0[b0] & M1[b1] != 0` iff `(b0, b1)` is one of
/// the 32 valid 2-byte pairs (0.049% hit rate, zero variable shifts, 100% safe Rust).
const BLOCK_MAGIC_M0_M1: ([u32; 256], [u32; 256]) = {
    let mut m0 = [0u32; 256];
    let mut m1 = [0u32; 256];
    let mut s = 0u32;
    while s < 8 {
        let w = (BLOCK_MAGIC << (16 - s)).to_be_bytes();
        let mut j = 1usize;
        while j <= 4 {
            let bit = 1u32 << (((j - 1) as u32) * 8 + s);
            m0[w[j] as usize] |= bit;
            m1[w[j + 1] as usize] |= bit;
            j += 1;
        }
        s += 1;
    }
    (m0, m1)
};

#[inline(always)]
fn verify_block_magic_at(data: &[u8], base_byte: u64, k: usize, out: &mut Vec<u64>) {
    let w = match data.get(k..k + 8) {
        Some(b) => u64::from_be_bytes(b.try_into().unwrap()),
        None => {
            let mut b = [0u8; 8];
            let rem = data.len() - k;
            b[..rem].copy_from_slice(&data[k..]);
            u64::from_be_bytes(b)
        }
    };
    let total_bits = (data.len() as u64) * 8;
    let base_bits = base_byte * 8;
    for s in 0..8u32 {
        let x = (w >> (16 - s)) & MASK48;
        let bit = (k as u64) * 8 + s as u64;
        if x == BLOCK_MAGIC && bit + 48 <= total_bits {
            out.push(base_bits + bit);
        }
    }
}

#[cold]
#[inline(never)]
fn verify_block_magic_window(
    data: &[u8],
    base_byte: u64,
    k: usize,
    limit: usize,
    out: &mut Vec<u64>,
) {
    let end = (k + 4).min(limit);
    for j in k..end {
        verify_block_magic_at(data, base_byte, j, out);
    }
}

/// Find every bit-aligned `BLOCK_MAGIC` starting in byte range `from..to` of `data` (whose byte 0
/// is `base_byte` of the full input), appending absolute bit positions in ascending order.
pub(crate) fn find_block_magics(
    data: &[u8],
    base_byte: u64,
    from: usize,
    to: usize,
    out: &mut Vec<u64>,
) {
    let limit = to.min(data.len().saturating_sub(5));
    if from >= limit {
        return;
    }
    let m0 = &BLOCK_MAGIC_M0_M1.0;
    let m1 = &BLOCK_MAGIC_M0_M1.1;
    let mut k = from;
    // Unrolled 4x (16 bytes per iteration = 4 branchless pair probes, one slice bounds check).
    let fast16_end = limit.saturating_sub(15).min(data.len().saturating_sub(17));
    while k < fast16_end {
        let w: &[u8; 14] = (&data[k + 4..k + 18]).try_into().unwrap();
        let h0 = m0[w[0] as usize] & m1[w[1] as usize];
        let h1 = m0[w[4] as usize] & m1[w[5] as usize];
        let h2 = m0[w[8] as usize] & m1[w[9] as usize];
        let h3 = m0[w[12] as usize] & m1[w[13] as usize];
        if (h0 | h1 | h2 | h3) != 0 {
            if h0 != 0 {
                verify_block_magic_window(data, base_byte, k, limit, out);
            }
            if h1 != 0 {
                verify_block_magic_window(data, base_byte, k + 4, limit, out);
            }
            if h2 != 0 {
                verify_block_magic_window(data, base_byte, k + 8, limit, out);
            }
            if h3 != 0 {
                verify_block_magic_window(data, base_byte, k + 12, limit, out);
            }
        }
        k += 16;
    }
    let fast4_end = limit.saturating_sub(3).min(data.len().saturating_sub(5));
    while k < fast4_end {
        if (m0[data[k + 4] as usize] & m1[data[k + 5] as usize]) != 0 {
            verify_block_magic_window(data, base_byte, k, limit, out);
        }
        k += 4;
    }
    while k < limit {
        verify_block_magic_at(data, base_byte, k, out);
        k += 1;
    }
}

// ---- Two-lane register-resident interleaved A3 decoder ----

/// Active in-flight block state for one lane of the two-lane scanner.
pub(crate) struct ActiveLane {
    pub(crate) start_bit: u64,
    pub(crate) level: u32,
    pub(crate) crc: u32,
    pub(crate) orig_ptr: u32,
    pub(crate) seq_to_unseq: [u8; 256],
    pub(crate) eob: u16,
    pub(crate) max_len: usize,
    pub(crate) sel_cap: usize,
    pub(crate) sel_idx: usize,
    pub(crate) g: u8,
    pub(crate) rem_groups: usize,
    pub(crate) rem_syms: usize,
    pub(crate) check_overran: bool,
    pub(crate) r: Reg,
    pub(crate) ck: usize,
    pub(crate) syms: Vec<u16>,
    pub(crate) done: bool,
    pub(crate) result: Result<(), ErrorKind>,
}

impl ActiveLane {
    pub(crate) fn new(
        start_bit: u64,
        level: u32,
        hdr: ParsedHeader,
        mut syms: Vec<u16>,
        scratch: &ScanScratch,
        data_len: usize,
    ) -> Self {
        if syms.capacity() < MAX_SYMS {
            syms.clear();
            syms.reserve(MAX_SYMS);
        } else {
            syms.clear();
        }
        let mut lane = Self {
            start_bit,
            level,
            crc: hdr.crc,
            orig_ptr: hdr.orig_ptr,
            seq_to_unseq: hdr.seq_to_unseq,
            eob: hdr.eob,
            max_len: hdr.max_len,
            sel_cap: hdr.sel_cap,
            sel_idx: 0,
            g: 0,
            rem_groups: 0,
            rem_syms: 0,
            check_overran: false,
            r: hdr.r,
            ck: 0,
            syms,
            done: false,
            result: Ok(()),
        };
        lane.advance_slice(&scratch.selectors[..lane.sel_cap], data_len);
        lane
    }

    pub(crate) fn into_symbols(self) -> Symbols {
        Symbols {
            crc: self.crc,
            orig_ptr: self.orig_ptr,
            seq_to_unseq: self.seq_to_unseq,
            syms: self.syms,
            eob: self.eob,
            max_len: self.max_len,
        }
    }

    /// Load the next safe `take * GROUP` symbol slice from the current coalesced selector run
    /// (or the next coalesced run), matching `decode_runs_inner`'s exact overrun window math.
    #[inline(always)]
    fn advance_slice(&mut self, sel_buf: &[u8], data_len: usize) {
        if self.rem_groups == 0 {
            if self.sel_idx >= sel_buf.len() {
                self.done = true;
                self.result = Err(ErrorKind::SelectorOverrun);
                return;
            }
            let g = sel_buf[self.sel_idx];
            let mut n = 1usize;
            while self.sel_idx + n < sel_buf.len() && sel_buf[self.sel_idx + n] == g {
                n += 1;
            }
            self.sel_idx += n;
            self.g = g;
            self.rem_groups = n;
        }
        let need = self.rem_groups * 125 + 16;
        let (take, check_overran) = if self.r.pos.saturating_add(need) <= data_len {
            (self.rem_groups, false)
        } else {
            let safe_m = data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125;
            if safe_m >= 1 {
                (safe_m, false)
            } else {
                (1, true)
            }
        };
        self.rem_groups -= take;
        self.rem_syms = take * GROUP;
        self.check_overran = check_overran;
    }

    /// Finish the remaining `< 2 * STEPS` tail (or near-EOF `check_overran` group) of the current
    /// slice using `Huff::decode_tail`, then advance to the next slice.
    #[inline(always)]
    fn finish_slice(&mut self, scratch: &mut ScanScratch, data: &[u8]) {
        if self.rem_syms > 0 {
            let t = &scratch.tables[self.g as usize];
            match t.decode_tail(
                &mut self.r,
                data,
                &mut scratch.chunk,
                &mut self.ck,
                &mut self.syms,
                self.rem_syms,
            ) {
                Ok(true) => {
                    self.rem_syms = 0;
                    self.done = true;
                    return;
                }
                Ok(false) => {
                    self.rem_syms = 0;
                }
                Err(err) => {
                    self.rem_syms = 0;
                    self.done = true;
                    self.result = Err(err);
                    return;
                }
            }
        }
        if self.check_overran && self.r.pos > data.len() && self.r.overran(data) {
            self.done = true;
            self.result = Err(ErrorKind::Truncated);
            return;
        }
        self.advance_slice(&scratch.selectors[..self.sel_cap], data.len());
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn finish_slice_bmi2(lane: &mut ActiveLane, scratch: &mut ScanScratch, data: &[u8]) {
    lane.finish_slice(scratch, data);
}

#[inline(never)]
fn finish_slice_scalar(lane: &mut ActiveLane, scratch: &mut ScanScratch, data: &[u8]) {
    lane.finish_slice(scratch, data);
}

#[cold]
#[inline(never)]
fn flush_chunk(syms: &mut Vec<u16>, chunk: &[u16; CHUNK_LEN], ck: &mut usize) {
    syms.extend_from_slice(&chunk[..*ck]);
    *ck = 0;
}

/// Register-resident lockstep two-lane pair loop: keeps the 5-step fast path completely
/// call-free so `(abuf, alive, bbuf, blive, luta, lutb)` stay in CPU registers with zero
/// critical-chain spills, while avoiding per-selector-switch `#[inline(never)]` roundtrips
/// and outlining rare `flush_chunk` and `< 10`-symbol `finish_slice` tails.
#[inline(always)]
fn decode_pair_step_inner(
    a: &mut ActiveLane,
    sa: &mut ScanScratch,
    b: &mut ActiveLane,
    sb: &mut ScanScratch,
    data: &[u8],
    mut finish: impl FnMut(&mut ActiveLane, &mut ScanScratch, &[u8]),
) {
    while !a.done && !b.done {
        if a.check_overran || a.rem_syms < 2 * STEPS {
            finish(a, sa, data);
            continue;
        }
        if b.check_overran || b.rem_syms < 2 * STEPS {
            finish(b, sb, data);
            continue;
        }

        let ta = &sa.tables[a.g as usize];
        let tb = &sb.tables[b.g as usize];
        let luta: &[u32; 1024] = &ta.lut;
        let lutb: &[u32; 1024] = &tb.lut;
        let ca = &mut sa.chunk;
        let cb = &mut sb.chunk;

        let mut ra = a.r;
        let mut rb = b.r;
        let mut cka = a.ck;
        let mut ckb = b.ck;
        let before_a = cka;
        let before_b = ckb;
        let stop_a = (cka + (a.rem_syms - 2 * STEPS)).min(CHUNK_STOP);
        let stop_b = (ckb + (b.rem_syms - 2 * STEPS)).min(CHUNK_STOP);
        let eoba = a.eob;
        let eobb = b.eob;
        ra.refill(data);
        rb.refill(data);

        // 0 = chunk/run boundary; 1 = lane A done/err; 2 = lane B done/err
        let mut done_lane = 0u8;
        let mut done_res: Result<(), ErrorKind> = Ok(());

        'chunk: while cka <= stop_a && ckb <= stop_b {
            let ba: &mut [u16; 18] = (&mut ca[cka..cka + 18]).try_into().unwrap();
            let bb: &mut [u16; 18] = (&mut cb[ckb..ckb + 18]).try_into().unwrap();
            let mut abuf = ra.buf;
            let mut alive = ra.live;
            let mut bbuf = rb.buf;
            let mut blive = rb.live;
            let mut bka = 0usize;
            let mut bkb = 0usize;
            let mut slow_lane = 0u8;
            let mut slow_e = 0u32;

            for _ in 0..STEPS {
                let ea = luta[(abuf >> (64 - LUT_BITS)) as usize];
                let ca_cnt = (ea >> CNT_SH) as usize;
                if ca_cnt == 0 {
                    slow_lane = 1;
                    slow_e = ea;
                    break;
                }
                abuf = abuf.wrapping_shl(ea);
                alive -= (ea as u8) as u32;
                let idxa = bka & 15;
                let dsta = &mut ba[idxa..idxa + 2];
                dsta[0] = ((ea >> SYM1) as u8) as u16;
                dsta[1] = ((ea >> SYM2) as u8) as u16;
                bka += ca_cnt;

                let eb = lutb[(bbuf >> (64 - LUT_BITS)) as usize];
                let cb_cnt = (eb >> CNT_SH) as usize;
                if cb_cnt == 0 {
                    slow_lane = 2;
                    slow_e = eb;
                    break;
                }
                bbuf = bbuf.wrapping_shl(eb);
                blive -= (eb as u8) as u32;
                let idxb = bkb & 15;
                let dstb = &mut bb[idxb..idxb + 2];
                dstb[0] = ((eb >> SYM1) as u8) as u16;
                dstb[1] = ((eb >> SYM2) as u8) as u16;
                bkb += cb_cnt;
            }

            if slow_lane == 0 {
                ra.buf = abuf;
                ra.live = alive;
                rb.buf = bbuf;
                rb.live = blive;
                cka += bka;
                ckb += bkb;
                ra.refill(data);
                rb.refill(data);
                continue;
            }

            if slow_lane == 1 {
                let (s, after) = ta.decode_entry_slow(
                    slow_e,
                    Reg {
                        pos: ra.pos,
                        buf: abuf,
                        live: alive,
                    },
                    data,
                );
                ra = after;
                rb.buf = bbuf;
                rb.live = blive;
                match s {
                    Ok(sym) => {
                        ba[bka & 15] = sym;
                        bka += 1;
                        cka += bka;
                        ckb += bkb;
                        if sym == eoba {
                            done_lane = 1;
                            break 'chunk;
                        }
                    }
                    Err(err) => {
                        cka += bka;
                        ckb += bkb;
                        done_lane = 1;
                        done_res = Err(err);
                        break 'chunk;
                    }
                }
            } else {
                let (s, after) = tb.decode_entry_slow(
                    slow_e,
                    Reg {
                        pos: rb.pos,
                        buf: bbuf,
                        live: blive,
                    },
                    data,
                );
                rb = after;
                ra.buf = abuf;
                ra.live = alive;
                match s {
                    Ok(sym) => {
                        bb[bkb & 15] = sym;
                        bkb += 1;
                        cka += bka;
                        ckb += bkb;
                        if sym == eobb {
                            done_lane = 2;
                            break 'chunk;
                        }
                    }
                    Err(err) => {
                        cka += bka;
                        ckb += bkb;
                        done_lane = 2;
                        done_res = Err(err);
                        break 'chunk;
                    }
                }
            }
            ra.refill(data);
            rb.refill(data);
        }

        a.r = ra;
        b.r = rb;
        a.ck = cka;
        b.ck = ckb;
        if done_lane == 0 {
            a.rem_syms -= cka - before_a;
            b.rem_syms -= ckb - before_b;
            if a.ck > CHUNK_STOP {
                flush_chunk(&mut a.syms, &sa.chunk, &mut a.ck);
            }
            if b.ck > CHUNK_STOP {
                flush_chunk(&mut b.syms, &sb.chunk, &mut b.ck);
            }
        } else if done_lane == 1 {
            a.rem_syms = 0;
            b.rem_syms -= ckb - before_b;
            if done_res.is_ok() {
                flush_chunk(&mut a.syms, &sa.chunk, &mut a.ck);
            }
            if b.ck > CHUNK_STOP {
                flush_chunk(&mut b.syms, &sb.chunk, &mut b.ck);
            }
            a.done = true;
            a.result = done_res;
        } else {
            a.rem_syms -= cka - before_a;
            b.rem_syms = 0;
            if done_res.is_ok() {
                flush_chunk(&mut b.syms, &sb.chunk, &mut b.ck);
            }
            if a.ck > CHUNK_STOP {
                flush_chunk(&mut a.syms, &sa.chunk, &mut a.ck);
            }
            b.done = true;
            b.result = done_res;
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_pair_step_bmi2(
    a: &mut ActiveLane,
    sa: &mut ScanScratch,
    b: &mut ActiveLane,
    sb: &mut ScanScratch,
    data: &[u8],
) {
    decode_pair_step_inner(a, sa, b, sb, data, |lane, scratch, d| {
        // SAFETY: `decode_pair_step_bmi2` already requires BMI2 via `#[target_feature]`.
        unsafe { finish_slice_bmi2(lane, scratch, d) }
    });
}

#[inline(never)]
fn decode_pair_step_scalar(
    a: &mut ActiveLane,
    sa: &mut ScanScratch,
    b: &mut ActiveLane,
    sb: &mut ScanScratch,
    data: &[u8],
) {
    decode_pair_step_inner(a, sa, b, sb, data, finish_slice_scalar);
}

/// Advance two active lanes in lockstep until either lane finishes its block (EOB or error).
pub(crate) fn decode_pair_step(
    a: &mut ActiveLane,
    sa: &mut ScanScratch,
    b: &mut ActiveLane,
    sb: &mut ScanScratch,
    data: &[u8],
) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: `std::is_x86_feature_detected!("bmi2")` guarantees BMI2 instructions.
        // `decode_pair_step_bmi2` executes only safe Rust (plus BMI2 `finish_slice_bmi2`)
        // under `#![deny(unsafe_op_in_unsafe_fn)]`.
        unsafe { decode_pair_step_bmi2(a, sa, b, sb, data) };
        return;
    }
    decode_pair_step_scalar(a, sa, b, sb, data);
}

#[inline(always)]
fn decode_single_lane_inner(a: &mut ActiveLane, sa: &mut ScanScratch, data: &[u8]) {
    while !a.done {
        a.finish_slice(sa, data);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_single_lane_bmi2(a: &mut ActiveLane, sa: &mut ScanScratch, data: &[u8]) {
    decode_single_lane_inner(a, sa, data);
}

fn decode_single_lane_scalar(a: &mut ActiveLane, sa: &mut ScanScratch, data: &[u8]) {
    decode_single_lane_inner(a, sa, data);
}

/// Finish a single active lane (e.g. end-of-stream tail or when no speculative partner exists).
pub(crate) fn decode_single_lane(a: &mut ActiveLane, sa: &mut ScanScratch, data: &[u8]) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: `std::is_x86_feature_detected!("bmi2")` guarantees BMI2 instructions.
        // `decode_single_lane_bmi2` executes only safe Rust under `#![deny(unsafe_op_in_unsafe_fn)]`.
        unsafe { decode_single_lane_bmi2(a, sa, data) };
        return;
    }
    decode_single_lane_scalar(a, sa, data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::huff::{BAD, CNT_SH, EOB_FAST, LEN1, LUT_BITS, SUB_PTR, SYM1, SYM2, SYM256};

    /// A small xorshift, for the test's code lengths and bits
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// Code lengths: a real code's (a Huffman code of random weights, at most 20 bits),
    /// or any lengths 1-20 at all (oversubscribed or incomplete, as a corrupt block's)
    fn lengths(rng: &mut Rng) -> Vec<u8> {
        let alpha = 3 + rng.below(256) as usize;
        lengths_of(rng, alpha)
    }

    /// `lengths` for an alphabet of `alpha` symbols
    fn lengths_of(rng: &mut Rng, alpha: usize) -> Vec<u8> {
        if rng.below(3) == 0 {
            let lo = 1 + rng.below(20) as u8;
            let hi = lo + rng.below(21 - lo as u64) as u8;
            return (0..alpha)
                .map(|_| lo + rng.below((hi - lo + 1) as u64) as u8)
                .collect();
        }
        // package the weights two at a time, as bzip2's encoder does, until no length
        // passes 20
        let mut w: Vec<u64> = (0..alpha)
            .map(|_| {
                let top = 1 << rng.below(16);
                1 + rng.below(top)
            })
            .collect();
        loop {
            let mut lens = vec![0u8; alpha];
            let mut nodes: Vec<(u64, Vec<usize>)> =
                w.iter().enumerate().map(|(i, &x)| (x, vec![i])).collect();
            while nodes.len() > 1 {
                nodes.sort_by_key(|b| std::cmp::Reverse(b.0));
                let (a, b) = (nodes.pop().unwrap(), nodes.pop().unwrap());
                for &i in a.1.iter().chain(&b.1) {
                    lens[i] += 1;
                }
                nodes.push((a.0 + b.0, [a.1, b.1].concat()));
            }
            if lens.iter().all(|&l| l <= 20) {
                return lens;
            }
            for x in w.iter_mut() {
                *x = 1 + *x / 2;
            }
        }
    }

    /// libbzip2's bit-by-bit decode (`GET_MTF_VAL`), as the table must give
    fn by_bits(h: &Huff, br: &mut Bits) -> Result<u16, ErrorKind> {
        h.decode_slow(br)
    }

    /// `Huff::decode` on a reader
    fn decode(h: &Huff, br: &mut Bits) -> Result<u16, ErrorKind> {
        let (data, mut r) = br.parts();
        let s = h.decode(&mut r, data);
        br.set(r);
        s
    }

    /// The table's way: a pair taken where two or more symbols are still wanted
    fn by_table(h: &Huff, br: &mut Bits, want: usize, out: &mut Vec<u16>) -> Option<ErrorKind> {
        while out.len() < want {
            if want - out.len() >= 2 {
                let e = h.lut[br.peek(LUT_BITS) as usize];
                if e >> CNT_SH == 2 {
                    br.skip_short((e as u8) as u32);
                    out.push(((e >> SYM1) as u8) as u16);
                    out.push(((e >> SYM2) as u8) as u16);
                    continue;
                }
            }
            match decode(h, br) {
                Ok(s) => out.push(s),
                Err(k) => return Some(k),
            }
        }
        None
    }

    #[test]
    fn table_decodes_as_libbzip2() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for case in 0..3000 {
            let lens = if case % 20 == 0 {
                lengths_of(&mut rng, MAX_ALPHA)
            } else {
                lengths(&mut rng)
            };
            let mut h = Huff::default();
            h.build_into(&lens, case % 4 != 0);
            let eob = (lens.len() - 1) as u16;
            let data: Vec<u8> = (0..400).map(|_| rng.next() as u8).collect();
            let want = 1 + rng.below(120) as usize;
            let (mut a, mut b) = (Bits::at(&data, 0), Bits::at(&data, 0));
            let mut fast = Vec::new();
            let err = by_table(&h, &mut a, want, &mut fast);
            let mut slow = Vec::new();
            let mut err2 = None;
            while slow.len() < want {
                match by_bits(&h, &mut b) {
                    Ok(s) => slow.push(s),
                    Err(k) => {
                        err2 = Some(k);
                        break;
                    }
                }
            }
            assert_eq!(fast, slow, "case {case}: lengths {lens:?}");
            assert_eq!(err, err2, "case {case}");
            if err.is_none() {
                assert_eq!(a.bit_pos(), b.bit_pos(), "case {case}");
            }
            for (w, &e) in h.lut.iter().enumerate() {
                // each entry's first symbol, as libbzip2's loop gives for its prefix (the
                // table's former, entry by entry, build)
                let mut zn = h.min_len;
                let want = loop {
                    if zn > LUT_BITS {
                        break 0;
                    }
                    let zvec = (w as u32 >> (LUT_BITS - zn)) as i32;
                    if zvec <= h.limit[zn as usize] {
                        break match h.symbol(zn, zvec) {
                            Some(s) if s == eob => EOB_FAST | zn,
                            Some(256) => SYM256 | zn,
                            Some(s) => (1 << CNT_SH) | (zn << LEN1) | ((s as u32) << SYM1) | zn,
                            None => BAD,
                        };
                    }
                    zn += 1;
                };
                let first = if (e >> CNT_SH) != 0 {
                    (1 << CNT_SH) | (e & (31 << LEN1)) | (e & (0xff << SYM1)) | ((e >> LEN1) & 31)
                } else if (e & SUB_PTR) != 0 {
                    0
                } else if e == BAD && lens.iter().copied().max().unwrap_or(0) as u32 <= LUT_BITS {
                    // when max_l <= LUT_BITS, prefixes past limit[max_l] mark BAD directly (0 bits consumed, matching decode_slow)
                    if want == 0 {
                        0
                    } else {
                        e
                    }
                } else {
                    e
                };
                assert_eq!(first, want, "case {case}: entry {w}");
                // a pair never begins or ends with the block's end
                assert!(
                    e >> CNT_SH != 2
                        || (((e >> SYM1) as u8) as u16 != eob && ((e >> SYM2) as u8) as u16 != eob)
                );
                // fast entries keep bits 4..7 zero for low-byte skip_short_shl_u8
                assert!(e >> CNT_SH == 0 || (e as u8) <= LUT_BITS as u8);
            }
        }
    }

    /// MSB-first bits, for a test's blocks
    #[derive(Default)]
    struct Writer {
        out: Vec<u8>,
        n: u64,
    }
    impl Writer {
        fn put(&mut self, v: u64, bits: u32) {
            for i in (0..bits).rev() {
                if self.n % 8 == 0 {
                    self.out.push(0);
                }
                if v >> i & 1 == 1 {
                    *self.out.last_mut().unwrap() |= 0x80 >> (self.n % 8);
                }
                self.n += 1;
            }
        }
    }

    /// A block's symbols read as they were before the symbol loop held the reader's state
    /// in registers: a table lookup at a time on the reader itself, a pair where two or
    /// more of the group are still wanted, a code longer than the table's bits decoded
    /// bit by bit (libbzip2's loop), each group's end checked for an overrun
    fn symbols_in_memory(
        br: &mut Bits,
        tables: &[Huff],
        selectors: &[u8],
        eob: u16,
    ) -> (Result<(), ErrorKind>, Vec<u16>) {
        let mut out = Vec::new();
        let mut sel = selectors.iter();
        let res = 'groups: loop {
            let Some(&g) = sel.next() else {
                break Err(ErrorKind::SelectorOverrun);
            };
            let t = &tables[g as usize];
            let mut left = GROUP;
            while left > 0 {
                let e = t.lut[br.peek(LUT_BITS) as usize];
                let c = (e >> CNT_SH) as usize;
                if c == 2 && left >= 2 {
                    br.skip_short((e as u8) as u32);
                    out.extend([((e >> SYM1) as u8) as u16, ((e >> SYM2) as u8) as u16]);
                    left -= 2;
                } else if c != 0 {
                    br.skip_short((e >> LEN1) & 31);
                    out.push(((e >> SYM1) as u8) as u16);
                    left -= 1;
                } else if (e & EOB_FAST) != 0 {
                    br.skip_short(e & 63);
                    out.push(eob);
                    break 'groups Ok(());
                } else if (e & SYM256) != 0 {
                    br.skip_short(e & 63);
                    out.push(256);
                    left -= 1;
                } else if (e & BAD) != 0 {
                    break 'groups Err(ErrorKind::BadHuffmanCode);
                } else {
                    let s = t.decode_slow(br);
                    br.refill();
                    match s {
                        Ok(s) => out.push(s),
                        Err(k) => break 'groups Err(k),
                    }
                    left -= 1;
                }
                if out.last() == Some(&eob) {
                    break 'groups Ok(());
                }
            }
            if br.overran() {
                break Err(ErrorKind::Truncated);
            }
        };
        (res, out)
    }

    fn write_block(
        rng: &mut Rng,
        alpha: usize,
        lens: &[Vec<u8>],
        tables: &[Huff],
        selectors: &[u8],
        encoded_syms: Option<&[u16]>,
        tail_words: u64,
    ) -> (Vec<u8>, u64, u64) {
        let n_groups = lens.len();
        let n_sel = selectors.len();
        let mut w = Writer::default();
        let lead = rng.below(8) as u32;
        w.put(rng.next(), lead);
        let start = w.n;
        w.put(BLOCK_MAGIC, 48);
        w.put(rng.below(1u64 << 32), 32);
        w.put(0, 1);
        w.put(rng.below(900_000), 24);
        let used = alpha - 2;
        let words = used.div_ceil(16);
        w.put(((1u64 << words) - 1) << (16 - words), 16);
        for i in 0..words {
            let k = (used - 16 * i).min(16);
            w.put(((1u64 << k) - 1) << (16 - k), 16);
        }
        w.put(n_groups as u64, 3);
        w.put(n_sel as u64, 15);
        let mut mtf: Vec<u8> = (0..n_groups as u8).collect();
        for &g in selectors {
            let j = mtf.iter().position(|&x| x == g).unwrap();
            w.put((1 << (j + 1)) - 2, j as u32 + 1);
            mtf.remove(j);
            mtf.insert(0, g);
        }
        for l in lens {
            let mut curr = l[0] as i32;
            w.put(curr as u64, 5);
            for &x in l {
                while curr != x as i32 {
                    let up = (x as i32) > curr;
                    w.put(if up { 0b10 } else { 0b11 }, 2);
                    curr += if up { 1 } else { -1 };
                }
                w.put(0, 1);
            }
        }
        let sym_start = w.n;
        if let Some(syms) = encoded_syms {
            for (i, &s) in syms.iter().enumerate() {
                let t = &tables[selectors[i / GROUP] as usize];
                let l = &lens[selectors[i / GROUP] as usize];
                let at = t.perm[..alpha].iter().position(|&p| p == s).unwrap();
                let zn = l[s as usize] as u32;
                w.put((at as i32 + t.base[zn as usize]) as u64, zn);
            }
        }
        for _ in 0..tail_words {
            w.put(rng.next(), 64);
        }
        (w.out, start, sym_start)
    }

    #[test]
    fn symbols_read_as_in_memory() {
        // blocks written whole (header, selectors, code tables), any code lengths (real
        // codes, and corrupt ones whose table holds BAD entries), then symbols coded with
        // them and ending in EOB, or random bits, a bit flipped, the input cut short: the
        // symbol loop, its reader's state in registers, gives the same symbols, the same
        // error and the same end bit (so the same `overran`) as the reader in memory
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let mut seen = [0usize; 6]; // ok, BadHuffmanCode, SelectorOverrun, overran, other, long codes
        let mut reuse_syms = Vec::new();
        for case in 0..4000 {
            let alpha = if case % 25 == 0 {
                MAX_ALPHA
            } else {
                3 + rng.below(256) as usize
            };
            let n_groups = 2 + rng.below(5) as usize;
            let lens: Vec<Vec<u8>> = (0..n_groups).map(|_| lengths_of(&mut rng, alpha)).collect();
            let tables: Vec<Huff> = lens.iter().map(|l| Huff::new(l)).collect();
            // Exercise both runt (`< PAIR_GATE_SEL`) and full (`>= PAIR_GATE_SEL`) blocks,
            // plus long coalesced same-selector runs crossing `CHUNK_STOP` (`> 10` groups).
            let n_sel = if case % 5 == 0 {
                PAIR_GATE_SEL + rng.below(30) as usize
            } else {
                1 + rng.below(40) as usize
            };
            let mut selectors = Vec::with_capacity(n_sel);
            let mut cur_g = rng.below(n_groups as u64) as u8;
            for _ in 0..n_sel {
                if rng.below(3) == 0 {
                    cur_g = rng.below(n_groups as u64) as u8;
                }
                selectors.push(cur_g);
            }
            let eob = (alpha - 1) as u16;
            let complete = lens
                .iter()
                .all(|l| l.iter().map(|&x| 1u64 << (20 - x)).sum::<u64>() <= 1 << 20);
            let encoded = if complete && rng.below(4) != 0 {
                let m = 1 + rng.below((n_sel * GROUP) as u64) as usize;
                let mut v = Vec::with_capacity(m);
                for i in 0..m {
                    let s = if i + 1 == m {
                        eob
                    } else if alpha == MAX_ALPHA && i % 37 == 0 {
                        256
                    } else {
                        let k = rng.below(9);
                        (rng.below(1 << k) % (alpha as u64 - 1)) as u16
                    };
                    v.push(s);
                }
                Some(v)
            } else {
                None
            };
            let tail_words = rng.below(200);
            let (mut data, start, sym_start) = write_block(
                &mut rng,
                alpha,
                &lens,
                &tables,
                &selectors,
                encoded.as_deref(),
                tail_words,
            );
            let end = data.len() as u64 * 8;
            if rng.below(3) == 0 && end > sym_start {
                let bit = sym_start + rng.below(end - sym_start);
                data[(bit / 8) as usize] ^= 0x80 >> (bit % 8);
            }
            // (cut past the code tables' last byte: zeros read in place of a table's bits
            // would give other tables than the reference's)
            let first = sym_start.div_ceil(8);
            if rng.below(3) == 0 {
                let cut = first + rng.below(data.len() as u64 - first + 1);
                data.truncate(cut as usize);
            }
            let mut a = Bits::at(&data, start);
            let got = read_item(&mut a, 9, std::mem::take(&mut reuse_syms));
            let mut b = Bits::at(&data, sym_start);
            let (want, syms) = symbols_in_memory(&mut b, &tables, &selectors, eob);
            let ctx = format!("case {case}: alpha {alpha} groups {n_groups} selectors {n_sel}");
            assert_eq!(a.bit_pos(), b.bit_pos(), "{ctx}");
            assert_eq!(a.overran(), b.overran(), "{ctx}");
            match (got, want) {
                (Ok(Item::Block(x)), Ok(())) => {
                    assert!(x.syms == syms, "{ctx}");
                    assert_eq!(x.eob, eob, "{ctx}");
                    seen[0] += 1;
                    seen[5] += syms
                        .iter()
                        .enumerate()
                        .filter(|&(i, &s)| {
                            lens[selectors[i / GROUP] as usize][s as usize] as u32 > LUT_BITS
                        })
                        .count();
                    reuse_syms = x.syms;
                }
                (Err((k, buf)), Err(k2)) => {
                    assert_eq!(k, k2, "{ctx}");
                    seen[match k {
                        ErrorKind::BadHuffmanCode => 1,
                        ErrorKind::SelectorOverrun => 2,
                        ErrorKind::Truncated => 3,
                        _ => 4,
                    }] += 1;
                    reuse_syms = buf;
                }
                (got, want) => panic!(
                    "{ctx}: {:?} against {want:?}",
                    got.map(|_| ()).map_err(|e| e.0)
                ),
            }
            if a.overran() {
                seen[3] += 1;
            }
        }
        // every way out of the loop taken, and codes longer than the table's bits read
        assert!(
            seen[..4].iter().all(|&k| k > 100) && seen[5] > 1000,
            "{seen:?}"
        );
    }

    #[test]
    fn alpha_258_sym256_eob_truncation_and_overrun() {
        let mut rng = Rng(0xd1b5_4a32_d192_ed03);
        // Group 0: alpha = 258 with short `sym = 256` (len 4 -> SYM256 tag), short `EOB = 257`
        // (len 5 -> EOB_FAST), and `len = 12` codes in SubLut.
        // Group 1: alpha = 258 with `sym = 256` and `EOB = 257` at `len = 12` (SubLut).
        let mut l0 = vec![12u8; MAX_ALPHA];
        l0[0] = 2;
        l0[1] = 2;
        l0[2] = 3;
        l0[3] = 4;
        l0[256] = 4;
        l0[257] = 5;
        // Kraft check: 1/4 + 1/4 + 1/8 + 1/16 + 1/16 + 1/32 = 25/32, remaining 252 * 1/4096 < 7/32.
        let mut l1 = vec![12u8; MAX_ALPHA];
        l1[0] = 2;
        l1[1] = 2;
        l1[2] = 3;
        l1[3] = 3;
        // 256 and 257 stay at len 12 -> decoded through SubLut.
        let lens = vec![l0, l1];
        let tables: Vec<Huff> = lens.iter().map(|l| Huff::new(l)).collect();

        // 1. Long coalesced run (14 identical groups = 700 syms > CHUNK_STOP = 490) + group 1
        //    with `sym = 256` at boundary `k = target - 1` and `EOB = 257` at the end.
        let mut selectors = vec![0u8; 64];
        selectors.extend(std::iter::repeat(1u8).take(14));
        let mut syms = Vec::new();
        for i in 0..749 {
            syms.push(match i % 11 {
                0 => 256,
                1 => 255,
                2 => 0,
                3 => 1,
                4 => 2,
                5 => 3,
                _ => (i % 256) as u16,
            });
        }
        syms.push(256); // index 749 = exact group boundary (15 * 50 - 1)
        for i in 0..100 {
            syms.push(if i % 5 == 0 { 256 } else { (i % 4) as u16 });
        }
        syms.push(257); // EOB in group 1 (len 12 SubLut)
        let (data, start, sym_start) = write_block(
            &mut rng,
            MAX_ALPHA,
            &lens,
            &tables,
            &selectors,
            Some(&syms),
            8,
        );
        let mut a = Bits::at(&data, start);
        let Ok(Item::Block(blk)) = read_item(&mut a, 9, Vec::new()) else {
            panic!("expected valid alpha=258 block");
        };
        let mut b = Bits::at(&data, sym_start);
        let (want, ref_syms) = symbols_in_memory(&mut b, &tables, &selectors, 257);
        assert_eq!(want, Ok(()));
        assert_eq!(blk.syms, syms);
        assert_eq!(blk.syms, ref_syms);
        assert_eq!(a.bit_pos(), b.bit_pos());
        assert!(!a.overran());

        // 2. Truncated mid-run inside the 64-group coalesced run: exact Truncated + bit_pos parity.
        for cut_bytes in [1usize, 5, 19, 63, 128] {
            let cut = (sym_start.div_ceil(8) as usize + cut_bytes).min(data.len());
            let trunc = &data[..cut];
            let mut ta = Bits::at(trunc, start);
            let got = read_item(&mut ta, 9, Vec::new());
            let mut tb = Bits::at(trunc, sym_start);
            let (want_t, ref_t) = symbols_in_memory(&mut tb, &tables, &selectors, 257);
            assert_eq!(ta.bit_pos(), tb.bit_pos(), "cut={cut_bytes}");
            assert_eq!(ta.overran(), tb.overran(), "cut={cut_bytes}");
            match (got, want_t) {
                (Ok(Item::Block(x)), Ok(())) => assert_eq!(x.syms, ref_t),
                (Err((k1, _)), Err(k2)) => assert_eq!(k1, k2, "cut={cut_bytes}"),
                (g, w) => panic!(
                    "cut={cut_bytes}: {:?} vs {w:?}",
                    g.map(|_| ()).map_err(|e| e.0)
                ),
            }
        }

        // 3. SelectorOverrun: valid symbols without EOB across 12 coalesced groups.
        let overrun_sel = vec![0u8; 12];
        let overrun_syms: Vec<u16> = (0..12 * GROUP)
            .map(|i| if i % 7 == 0 { 256 } else { 0 })
            .collect();
        let (odata, ostart, osym_start) = write_block(
            &mut rng,
            MAX_ALPHA,
            &lens,
            &tables,
            &overrun_sel,
            Some(&overrun_syms),
            8,
        );
        let mut oa = Bits::at(&odata, ostart);
        let ogot = read_item(&mut oa, 9, Vec::new());
        let mut ob = Bits::at(&odata, osym_start);
        let (owant, _) = symbols_in_memory(&mut ob, &tables, &overrun_sel, 257);
        assert_eq!(
            ogot.map(|_| ()).map_err(|e| e.0),
            Err(ErrorKind::SelectorOverrun)
        );
        assert_eq!(owant, Err(ErrorKind::SelectorOverrun));
        assert_eq!(oa.bit_pos(), ob.bit_pos());

        // 4. alpha = 257 (`eob = 256`): symbol 256 must map to EOB_FAST, not SYM256.
        let mut l257 = vec![12u8; 257];
        l257[0] = 1;
        l257[256] = 2;
        let t257 = [Huff::new(&l257), Huff::new(&l257)];
        let sel257 = vec![0u8; 2];
        let syms257 = vec![0u16, 0, 256];
        let (d257, st257, ss257) = write_block(
            &mut rng,
            257,
            &[l257.clone(), l257],
            &t257,
            &sel257,
            Some(&syms257),
            4,
        );
        let mut a257 = Bits::at(&d257, st257);
        let Ok(Item::Block(b257)) = read_item(&mut a257, 9, Vec::new()) else {
            panic!("expected valid alpha=257 block");
        };
        let mut ref257 = Bits::at(&d257, ss257);
        let (w257, r257) = symbols_in_memory(&mut ref257, &t257, &sel257, 256);
        assert_eq!(w257, Ok(()));
        assert_eq!(b257.syms, syms257);
        assert_eq!(b257.syms, r257);
        assert_eq!(a257.bit_pos(), ref257.bit_pos());
    }

    #[test]
    fn bmi2_and_scalar_decode_runs_match_exactly() {
        let mut rng = Rng(0x517c_c1b7_2722_0a95);
        let mut sc_a = ScanScratch::default();
        let mut sc_b = ScanScratch::default();
        let mut syms_a = Vec::with_capacity(MAX_SYMS);
        let mut syms_b = Vec::with_capacity(MAX_SYMS);

        for case in 0..500 {
            let alpha = if case % 10 == 0 {
                MAX_ALPHA
            } else {
                3 + rng.below(256) as usize
            };
            let n_groups = 2 + rng.below(5) as usize;
            let build_pairs = case % 3 != 0;
            let lens: Vec<Vec<u8>> = (0..n_groups).map(|_| lengths_of(&mut rng, alpha)).collect();
            for (g, l) in lens.iter().enumerate() {
                sc_a.tables[g].build_into(l, build_pairs);
                sc_b.tables[g].build_into(l, build_pairs);
            }
            let n_sel = 1 + rng.below(80) as usize;
            let mut selectors = Vec::with_capacity(n_sel);
            let mut cur_g = rng.below(n_groups as u64) as u8;
            for _ in 0..n_sel {
                if rng.below(4) == 0 {
                    cur_g = rng.below(n_groups as u64) as u8;
                }
                selectors.push(cur_g);
            }
            let data: Vec<u8> = (0..(32 + rng.below(600) as usize))
                .map(|_| rng.next() as u8)
                .collect();
            let start_bit = rng.below(16);
            let (_, ra) = Bits::at(&data, start_bit).parts();
            let (_, rb) = Bits::at(&data, start_bit).parts();
            syms_a.clear();
            syms_b.clear();

            let (res_a, ra) = decode_runs_scalar(
                &sc_a.tables,
                &selectors,
                ra,
                &data,
                &mut sc_a.chunk,
                &mut syms_a,
            );
            #[cfg(target_arch = "x86_64")]
            let (res_b, rb) = if std::is_x86_feature_detected!("bmi2") {
                // SAFETY: guarded immediately by `is_x86_feature_detected!("bmi2")`.
                unsafe {
                    decode_runs_bmi2(
                        &sc_b.tables,
                        &selectors,
                        rb,
                        &data,
                        &mut sc_b.chunk,
                        &mut syms_b,
                    )
                }
            } else {
                decode_runs_scalar(
                    &sc_b.tables,
                    &selectors,
                    rb,
                    &data,
                    &mut sc_b.chunk,
                    &mut syms_b,
                )
            };
            #[cfg(not(target_arch = "x86_64"))]
            let (res_b, rb) = decode_runs_scalar(
                &sc_b.tables,
                &selectors,
                rb,
                &data,
                &mut sc_b.chunk,
                &mut syms_b,
            );

            assert_eq!(res_a, res_b, "case {case}");
            assert_eq!(ra.bit_pos(), rb.bit_pos(), "case {case}");
            assert_eq!(ra.overran(&data), rb.overran(&data), "case {case}");
            if res_a.is_ok() {
                assert_eq!(syms_a, syms_b, "case {case}");
            }
        }
    }

    #[test]
    fn miri_decode_runs_scalar_exact() {
        let mut rng = Rng(0x1337_beef_cafe_0001);
        let mut sc = ScanScratch::default();
        let mut reuse = Vec::new();
        // Runt block (`n_sel = 2`), then coalesced full-style block (`n_sel = 66`, `alpha = 258`
        // crossing `CHUNK_STOP` flush), then truncated block.
        let mut l0 = vec![12u8; MAX_ALPHA];
        l0[0] = 2;
        l0[1] = 2;
        l0[2] = 3;
        l0[256] = 4;
        l0[257] = 4;
        let lens = vec![l0.clone(), l0];
        let tables: Vec<Huff> = lens.iter().map(|l| Huff::new(l)).collect();
        for &(n_sel, count) in &[(2usize, 12usize), (66usize, 560usize)] {
            let selectors = vec![0u8; n_sel];
            let mut syms: Vec<u16> = (0..count)
                .map(|i| if i % 23 == 0 { 256 } else { (i % 3) as u16 })
                .collect();
            syms.push(257);
            let (data, start, _) = write_block(
                &mut rng,
                MAX_ALPHA,
                &lens,
                &tables,
                &selectors,
                Some(&syms),
                4,
            );
            let mut br = Bits::at(&data, start);
            let Ok(Item::Block(blk)) = read_item_with_scratch(&mut br, 9, reuse, &mut sc) else {
                panic!("expected valid block");
            };
            assert_eq!(blk.syms, syms);
            assert!(!br.overran());
            reuse = blk.syms;
        }
    }
}
