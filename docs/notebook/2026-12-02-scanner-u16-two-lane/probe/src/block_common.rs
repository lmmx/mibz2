#![deny(unsafe_op_in_unsafe_fn)]
//! Common bzip2 block header / A2 parsing (verbatim from `origin/master` `edadb7ed` `src/block.rs`)
//! plus the pinned `C0_single_u32` production control and `C0_single_u32_u8` control.

use crate::bits::{Bits, Reg};
use crate::huff_u32::{Huff, Patches, CHUNK_LEN, GROUP, MAX_ALPHA};

pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;
pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_SYMS: usize = MAX_SELECTORS * GROUP;
pub const PAIR_GATE_SEL: usize = 64;
pub const TRIPLE_GATE_SEL: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    BadHeader,
    BadLevel,
    BadBlockMagic,
    Randomised,
    BadOrigPtr,
    NoSymbols,
    BadGroups,
    BadSelectors,
    BadSelector,
    BadCodeLength,
    BadHuffmanCode,
    SelectorOverrun,
    Truncated,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BlockOut {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub eob: u16,
    pub max_len: usize,
    pub end_bit: u64,
    pub syms_u16: Vec<u16>,
}

/// Compact `u8` + sparse `pos256` output buffer (`SymBuf`), for matched `u8` comparisons.
#[derive(Default)]
pub struct SymBuf {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
    pub eob: u16,
}

impl SymBuf {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.pos256.clear();
        self.eob = 0;
    }
    pub fn reserve_block(&mut self) {
        if self.bytes.capacity() < MAX_SYMS {
            self.bytes.reserve(MAX_SYMS - self.bytes.capacity());
        }
    }
    pub fn to_u16_vec(&self) -> Vec<u16> {
        let mut out: Vec<u16> = self.bytes.iter().map(|&b| b as u16).collect();
        for &p in &self.pos256 {
            out[p as usize] = 256;
        }
        out.push(self.eob);
        out
    }
}

pub trait SymSink: Default {
    fn clear_buf(&mut self);
    fn reserve_block(&mut self);
    fn append_chunk(&mut self, chunk: &[u8], patches: &[u16]);
    fn push_eob(&mut self, eob: u16);
    fn sym_len(&self) -> usize;
    fn to_u16_vec(&self) -> Vec<u16>;
}

impl SymSink for Vec<u16> {
    #[inline(always)]
    fn clear_buf(&mut self) {
        self.clear();
    }
    #[inline(always)]
    fn reserve_block(&mut self) {
        if self.capacity() < MAX_SYMS {
            self.reserve(MAX_SYMS - self.capacity());
        }
    }
    #[inline(never)]
    fn append_chunk(&mut self, chunk: &[u8], patches: &[u16]) {
        let base = self.len();
        self.extend(chunk.iter().map(|&b| u16::from(b)));
        for &p in patches {
            self[base + p as usize] = 256;
        }
    }
    #[inline(always)]
    fn push_eob(&mut self, eob: u16) {
        self.push(eob);
    }
    #[inline(always)]
    fn sym_len(&self) -> usize {
        self.len()
    }
    fn to_u16_vec(&self) -> Vec<u16> {
        self.clone()
    }
}

impl SymSink for SymBuf {
    #[inline(always)]
    fn clear_buf(&mut self) {
        self.clear();
    }
    #[inline(always)]
    fn reserve_block(&mut self) {
        SymBuf::reserve_block(self);
    }
    #[inline(never)]
    fn append_chunk(&mut self, chunk: &[u8], patches: &[u16]) {
        let base = self.bytes.len() as u32;
        self.bytes.extend_from_slice(chunk);
        for &p in patches {
            self.pos256.push(base + p as u32);
        }
    }
    #[inline(always)]
    fn push_eob(&mut self, eob: u16) {
        self.eob = eob;
    }
    #[inline(always)]
    fn sym_len(&self) -> usize {
        self.bytes.len() + 1
    }
    fn to_u16_vec(&self) -> Vec<u16> {
        SymBuf::to_u16_vec(self)
    }
}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

#[inline(always)]
pub fn read_selectors(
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
            let k = r.buf.leading_zeros().min(r.live).min(rem as u32);
            r.skip_short(k);
            run += k as usize;
            rem -= k as usize;
            if rem == 0 || r.live < 8 {
                continue;
            }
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

static DELTA_LUT: [MultiDelta; 256] = build_delta_lut();

#[inline(always)]
pub fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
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

pub struct HeaderMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub alpha: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub n_runs: usize,
    pub used_groups: u8,
    pub eob: u16,
    pub max_len: usize,
}

/// Read the block header + selectors + code lengths (leaving `r` positioned at A3's first bit),
/// calling `on_table(g, &lens[..alpha], build_pairs, build_triples)` for every used group.
#[inline(always)]
pub fn parse_block_header<F>(
    br: &mut Bits,
    level: u32,
    runs: &mut [(u8, u16); MAX_SELECTORS],
    mut on_table: F,
) -> Result<Option<(HeaderMeta, Reg)>, ErrorKind>
where
    F: FnMut(usize, &[u8], bool, bool),
{
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        let _crc = br.bits(32);
        return Ok(None);
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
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
    let (n_runs, used_groups) = match read_selectors(&mut r, data, n_groups, n_sel, runs) {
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
            on_table(g, &lens[..alpha], build_pairs, build_triples);
        }
    }
    let eob = (alpha - 1) as u16;
    Ok(Some((
        HeaderMeta {
            crc,
            orig_ptr,
            seq_to_unseq,
            alpha,
            n_groups,
            n_sel,
            n_runs,
            used_groups,
            eob,
            max_len,
        },
        r,
    )))
}

pub struct ScanScratchU32 {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[Huff; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for ScanScratchU32 {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

#[inline(always)]
fn decode_runs_u32_inner<S: SymSink>(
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

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_runs_u32_bmi2<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_u32_inner(tables, runs, r, data, chunk, patches, syms)
}

pub fn decode_runs_u32<S: SymSink>(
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
        return unsafe { decode_runs_u32_bmi2(tables, runs, r, data, chunk, patches, syms) };
    }
    decode_runs_u32_inner(tables, runs, r, data, chunk, patches, syms)
}

/// Scan an entire (possibly multistream) `.bz2` buffer with verbatim `C0_single_u32` into any `SymSink`.
pub fn scan_single_u32_sink<S: SymSink>(
    data: &[u8],
    scratch: &mut ScanScratchU32,
    syms: &mut S,
    mut on_block: impl FnMut(&HeaderMeta, u64, &S),
) -> Result<(usize, usize), ErrorKind> {
    let mut byte_off = 0usize;
    let mut blocks = 0usize;
    let mut total_syms = 0usize;
    syms.reserve_block();
    while byte_off < data.len() {
        if byte_off + 4 > data.len() || &data[byte_off..byte_off + 3] != b"BZh" {
            return Err(ErrorKind::BadHeader);
        }
        let d = data[byte_off + 3];
        if !(b'1'..=b'9').contains(&d) {
            return Err(ErrorKind::BadLevel);
        }
        let level = (d - b'0') as u32;
        let mut br = Bits::at(data, ((byte_off + 4) as u64) * 8);
        loop {
            let parsed = parse_block_header(&mut br, level, &mut scratch.runs, |g, lens, bp, bt| {
                scratch.tables[g].build_into(lens, bp, bt);
            })?;
            let Some((meta, r)) = parsed else {
                let bit_pos = br.bit_pos();
                byte_off = ((bit_pos + 7) / 8) as usize;
                break;
            };
            syms.clear_buf();
            let (res, r_end) = decode_runs_u32(
                &scratch.tables,
                &scratch.runs[..meta.n_runs],
                r,
                data,
                &mut scratch.chunk,
                &mut scratch.patches,
                syms,
            );
            br.set(r_end);
            res?;
            blocks += 1;
            total_syms += syms.sym_len();
            on_block(&meta, r_end.bit_pos(), syms);
        }
    }
    Ok((blocks, total_syms))
}

pub fn scan_single_u32(
    data: &[u8],
    scratch: &mut ScanScratchU32,
    syms: &mut Vec<u16>,
    mut on_block: impl FnMut(&HeaderMeta, u64, &[u16]),
) -> Result<(usize, usize), ErrorKind> {
    scan_single_u32_sink(data, scratch, syms, |m, eb, sv| on_block(m, eb, sv))
}
