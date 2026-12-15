#![deny(unsafe_op_in_unsafe_fn)]

use crate::bits::{Bits, Reg};
use crate::huff::{
    CensusStats, DecodeVariant, Huff, Patches, SymBuf, CHUNK_LEN, GROUP, MAX_ALPHA,
};
use mibz2::ErrorKind;

pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;

pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_SYMS: usize = MAX_SELECTORS * GROUP;

pub const STOCK_PAIR_GATE_SEL: usize = 64;
pub const STOCK_TRIPLE_GATE_SEL: usize = 1024;

#[derive(Clone, Copy, Debug)]
pub struct GatePolicy {
    /// If true, gate `build_pairs`/`build_triples`/`build_sublut` per group `group_sel[g]`.
    /// If false, use production block-wide `n_sel` gating.
    pub per_group: bool,
    pub pair_sel: u32,
    pub triple_sel: u32,
    pub sublut_sel: u32,
}

impl GatePolicy {
    pub const STOCK: Self = Self {
        per_group: false,
        pair_sel: STOCK_PAIR_GATE_SEL as u32,
        triple_sel: STOCK_TRIPLE_GATE_SEL as u32,
        sublut_sel: 0,
    };

    pub const PER_GROUP_DEFAULT: Self = Self {
        per_group: true,
        pair_sel: 16,
        triple_sel: 128,
        sublut_sel: 8,
    };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageTimers {
    pub header_sel_ns: u64,
    pub code_lens_ns: u64,
    pub build_lut_ns: u64,
    pub decode_run_ns: u64,
    pub tables_built: u64,
    pub tables_pairs: u64,
    pub tables_triples: u64,
    pub tables_sublut: u64,
}

pub struct ScanScratch {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[Huff; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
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

pub struct ScannedBlock {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub syms: SymBuf,
    pub eob: u16,
    pub max_len: usize,
    pub end_bit: u64,
}

pub enum ScanItem {
    Block(ScannedBlock),
    End(u32, SymBuf),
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
pub(crate) fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8, [u32; MAX_GROUPS]), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    let mut group_sel = [0u32; MAX_GROUPS];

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
            group_sel[g as usize] += run as u32;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        group_sel[g as usize] += run as u32;
        return Ok((n_runs, used, group_sel));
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
            group_sel[v as usize] += 1;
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
    Ok((n_runs, used, group_sel))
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
pub(crate) fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let alpha = lens.len();
    let mut curr = r.bits(data, 5) as i32;
    let mut i = 0usize;
    while i < alpha {
        if !(1..=20).contains(&curr) {
            return Err(ErrorKind::BadCodeLength);
        }
        if i + 8 <= alpha {
            if r.live < 8 {
                r.refill(data);
            }
            let e = &DELTA_LUT[r.peek_live(8) as usize];
            if e.count != 0
                && curr + e.min_off as i32 >= 1
                && curr + e.max_off as i32 <= 20
            {
                r.skip_short(e.bits as u32);
                let c = e.count as usize;
                for k in 0..c {
                    lens[i + k] = (curr + e.offs[k] as i32) as u8;
                }
                curr += e.net as i32;
                i += c;
                continue;
            }
        }
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if !r.bit(data) {
                break;
            }
            curr += if r.bit(data) { -1 } else { 1 };
        }
        lens[i] = curr as u8;
        i += 1;
    }
    Ok(())
}

#[inline(always)]
fn decode_runs_inner(
    variant: DecodeVariant,
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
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
            let res = match variant {
                DecodeVariant::Stock => {
                    t.decode_run_stock(&mut r, data, chunk, patches, &mut ck, syms, take * GROUP)
                }
                _ => t.decode_run_spec(
                    variant,
                    &mut r,
                    data,
                    chunk,
                    patches,
                    &mut ck,
                    syms,
                    take * GROUP,
                ),
            };
            match res {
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
unsafe fn decode_runs_bmi2_stock(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(DecodeVariant::Stock, tables, runs, r, data, chunk, patches, syms)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2_spec4(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(
        DecodeVariant::Spec4_7_10,
        tables,
        runs,
        r,
        data,
        chunk,
        patches,
        syms,
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2_spec3(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(
        DecodeVariant::Spec3_8_10,
        tables,
        runs,
        r,
        data,
        chunk,
        patches,
        syms,
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2_adaptive(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(
        DecodeVariant::SpecAdaptive,
        tables,
        runs,
        r,
        data,
        chunk,
        patches,
        syms,
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_bmi2_3step(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_inner(
        DecodeVariant::Spec3Step,
        tables,
        runs,
        r,
        data,
        chunk,
        patches,
        syms,
    )
}

pub fn decode_runs(
    variant: DecodeVariant,
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 feature verified; all inner bodies are `#![forbid(unsafe_code)]`.
        return unsafe {
            match variant {
                DecodeVariant::Stock => {
                    decode_runs_bmi2_stock(tables, runs, r, data, chunk, patches, syms)
                }
                DecodeVariant::Spec4_7_10 => {
                    decode_runs_bmi2_spec4(tables, runs, r, data, chunk, patches, syms)
                }
                DecodeVariant::Spec3_8_10 => {
                    decode_runs_bmi2_spec3(tables, runs, r, data, chunk, patches, syms)
                }
                DecodeVariant::SpecAdaptive => {
                    decode_runs_bmi2_adaptive(tables, runs, r, data, chunk, patches, syms)
                }
                DecodeVariant::Spec3Step => {
                    decode_runs_bmi2_3step(tables, runs, r, data, chunk, patches, syms)
                }
            }
        };
    }
    decode_runs_inner(variant, tables, runs, r, data, chunk, patches, syms)
}

pub fn read_item(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut ScanScratch,
    variant: DecodeVariant,
    gate: GatePolicy,
    mut timers: Option<&mut StageTimers>,
    mut census: Option<&mut CensusStats>,
    mut group_sel_hist: Option<&mut Vec<u32>>,
) -> Result<ScanItem, (ErrorKind, SymBuf)> {
    let t0 = timers.as_ref().map(|_| std::time::Instant::now());
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(ScanItem::End(br.bits(32), syms));
    }
    if magic != BLOCK_MAGIC {
        return Err((ErrorKind::BadBlockMagic, syms));
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err((ErrorKind::Randomised, syms));
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err((ErrorKind::BadOrigPtr, syms));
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
        return Err((ErrorKind::NoSymbols, syms));
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err((ErrorKind::BadGroups, syms));
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err((ErrorKind::BadSelectors, syms));
    }

    let (n_runs, used_groups, group_sel) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err((k, syms));
            }
        };
    if let Some(ref mut tm) = timers {
        tm.header_sel_ns += t0.unwrap().elapsed().as_nanos() as u64;
    }

    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        let t_len = timers.as_ref().map(|_| std::time::Instant::now());
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err((k, syms));
        }
        if let Some(ref mut tm) = timers {
            tm.code_lens_ns += t_len.unwrap().elapsed().as_nanos() as u64;
        }
        if (used_groups >> g) & 1 != 0 {
            if let Some(ref mut hist) = group_sel_hist {
                hist.push(group_sel[g]);
            }
            let (bp, bt, bs) = if gate.per_group {
                let gs = group_sel[g];
                (gs >= gate.pair_sel, gs >= gate.triple_sel, gs >= gate.sublut_sel)
            } else {
                (
                    n_sel >= gate.pair_sel as usize,
                    n_sel >= gate.triple_sel as usize,
                    true,
                )
            };
            let t_b = timers.as_ref().map(|_| std::time::Instant::now());
            scratch.tables[g].build_into(&lens[..alpha], bp, bt, bs);
            if let Some(ref mut tm) = timers {
                tm.build_lut_ns += t_b.unwrap().elapsed().as_nanos() as u64;
                tm.tables_built += 1;
                if bp {
                    tm.tables_pairs += 1;
                }
                if bt {
                    tm.tables_triples += 1;
                }
                if bs {
                    tm.tables_sublut += 1;
                }
            }
        }
    }

    syms.clear();
    syms.reserve_block(MAX_SYMS);

    let t_dec = timers.as_ref().map(|_| std::time::Instant::now());
    let (res, r_after) = if let Some(ref mut cs) = census {
        let data_len = data.len();
        let mut ck = 0usize;
        scratch.patches.clear();
        let mut cur_r = r;
        let mut out_res = Err(ErrorKind::SelectorOverrun);
        'runs: for &(g, n) in &scratch.runs[..n_runs] {
            let mut rem = n as usize;
            let t = &scratch.tables[g as usize];
            while rem > 0 {
                let need = rem * 125 + 16;
                let (take, check_overran) = if cur_r.pos.saturating_add(need) <= data_len {
                    (rem, false)
                } else {
                    let safe_m = data_len.saturating_sub(cur_r.pos.saturating_add(16)) / 125;
                    if safe_m >= 1 {
                        (safe_m, false)
                    } else {
                        (1, true)
                    }
                };
                match t.decode_run_census(
                    &mut cur_r,
                    data,
                    &mut scratch.chunk,
                    &mut scratch.patches,
                    &mut ck,
                    &mut syms,
                    take * GROUP,
                    cs,
                ) {
                    Ok(true) => {
                        out_res = Ok(());
                        break 'runs;
                    }
                    Ok(false) => {}
                    Err(e) => {
                        out_res = Err(e);
                        break 'runs;
                    }
                }
                if check_overran && cur_r.pos > data_len && cur_r.overran(data) {
                    out_res = Err(ErrorKind::Truncated);
                    break 'runs;
                }
                rem -= take;
            }
        }
        (out_res, cur_r)
    } else {
        decode_runs(
            variant,
            &scratch.tables,
            &scratch.runs[..n_runs],
            r,
            data,
            &mut scratch.chunk,
            &mut scratch.patches,
            &mut syms,
        )
    };
    if let Some(ref mut tm) = timers {
        tm.decode_run_ns += t_dec.unwrap().elapsed().as_nanos() as u64;
    }

    br.set(r_after);
    if let Err(err) = res {
        return Err((err, syms));
    }
    let eob = (alpha - 1) as u16;
    Ok(ScanItem::Block(ScannedBlock {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
        end_bit: r_after.bit_pos(),
    }))
}

/// Scan every stream and block in `data` (multi-stream bzip2), optionally filtering block indices
/// to `[blk_lo, blk_hi)` for dev/heldout split timing while still advancing the exact bit stream.
pub fn scan_all_blocks<F>(
    data: &[u8],
    variant: DecodeVariant,
    gate: GatePolicy,
    scratch: &mut ScanScratch,
    syms_buf: &mut SymBuf,
    mut timers: Option<&mut StageTimers>,
    mut census: Option<&mut CensusStats>,
    mut group_sel_hist: Option<&mut Vec<u32>>,
    mut on_block: F,
) -> Result<usize, ErrorKind>
where
    F: FnMut(usize, &ScannedBlock),
{
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut pos = 0usize;
    let mut blk_idx = 0usize;
    while pos < data.len() {
        let bad_hdr = if pos > 0 {
            ErrorKind::TrailingData
        } else {
            ErrorKind::NotBz2
        };
        if pos + 4 > data.len() {
            return Err(bad_hdr);
        }
        if &data[pos..pos + 3] != b"BZh" {
            return Err(bad_hdr);
        }
        let lb = data[pos + 3];
        if !(b'1'..=b'9').contains(&lb) {
            return Err(bad_hdr);
        }
        let level = (lb - b'0') as u32;
        let mut br = Bits::at(&data[pos + 4..], 0);
        let mut syms = std::mem::take(syms_buf);
        loop {
            match read_item(
                &mut br,
                level,
                syms,
                scratch,
                variant,
                gate,
                timers.as_deref_mut(),
                census.as_deref_mut(),
                group_sel_hist.as_deref_mut(),
            ) {
                Ok(ScanItem::Block(blk)) => {
                    if br.overran() {
                        *syms_buf = blk.syms;
                        return Err(ErrorKind::Truncated);
                    }
                    on_block(blk_idx, &blk);
                    blk_idx += 1;
                    syms = blk.syms;
                }
                Ok(ScanItem::End(_stored_crc, s)) => {
                    if br.overran() {
                        *syms_buf = s;
                        return Err(ErrorKind::Truncated);
                    }
                    let used_bytes = (br.bit_pos() as usize).div_ceil(8);
                    pos += 4 + used_bytes;
                    *syms_buf = s;
                    break;
                }
                Err((k, s)) => {
                    *syms_buf = s;
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(k);
                }
            }
        }
    }
    Ok(blk_idx)
}

// ==================== Attempt 2 Rescue: PDEP-K6 + Quad Chains ====================

use crate::pdep_huff::{PdepCensus, PdepHuff, PDEP_CHUNK_LEN};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdepVariant {
    /// B=10 (4 KiB/table), K<=6 PDEP, stock !multi
    B10K6,
    /// B=10 (4 KiB/table), K<=6 PDEP + Fixed7x4/Fixed8x4 quad chains on !multi
    B10K6Quad,
    /// Adaptive B=11 (8 KiB/table when n_active<=4 && group_sel>=128, else B=10) + quad chains
    B11AdaptQuad,
}

pub struct PdepScratch {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: Box<[PdepHuff; MAX_GROUPS]>,
    pub chunk: Box<[u8; PDEP_CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for PdepScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| PdepHuff::default())),
            chunk: Box::new([0u8; PDEP_CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

pub fn read_item_pdep(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut PdepScratch,
    variant: PdepVariant,
    mut timers: Option<&mut StageTimers>,
    mut census: Option<&mut PdepCensus>,
) -> Result<ScanItem, (ErrorKind, SymBuf)> {
    let t0 = timers.as_ref().map(|_| std::time::Instant::now());
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(ScanItem::End(br.bits(32), syms));
    }
    if magic != BLOCK_MAGIC {
        return Err((ErrorKind::BadBlockMagic, syms));
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err((ErrorKind::Randomised, syms));
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err((ErrorKind::BadOrigPtr, syms));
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
        return Err((ErrorKind::NoSymbols, syms));
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err((ErrorKind::BadGroups, syms));
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err((ErrorKind::BadSelectors, syms));
    }

    let (n_runs, used_groups, group_sel) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err((k, syms));
            }
        };
    if let Some(ref mut tm) = timers {
        tm.header_sel_ns += t0.unwrap().elapsed().as_nanos() as u64;
    }

    let n_active = used_groups.count_ones() as usize;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        let t_len = timers.as_ref().map(|_| std::time::Instant::now());
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err((k, syms));
        }
        if let Some(ref mut tm) = timers {
            tm.code_lens_ns += t_len.unwrap().elapsed().as_nanos() as u64;
        }
        if (used_groups >> g) & 1 != 0 {
            let gs = group_sel[g];
            let pack_multi = n_sel >= STOCK_PAIR_GATE_SEL && gs >= 8;
            let lut_bits = if variant == PdepVariant::B11AdaptQuad
                && n_active <= 4
                && gs >= 128
                && pack_multi
            {
                11
            } else {
                10
            };
            let t_b = timers.as_ref().map(|_| std::time::Instant::now());
            scratch.tables[g].build_into(&lens[..alpha], lut_bits, pack_multi);
            if let Some(ref mut tm) = timers {
                tm.build_lut_ns += t_b.unwrap().elapsed().as_nanos() as u64;
                tm.tables_built += 1;
            }
        }
    }

    syms.clear();
    syms.reserve_block(MAX_SYMS);

    let t_dec = timers.as_ref().map(|_| std::time::Instant::now());
    let data_len = data.len();
    let mut ck = 0usize;
    scratch.patches.clear();
    let mut cur_r = r;
    let mut out_res = Err(ErrorKind::SelectorOverrun);
    let use_quad = variant != PdepVariant::B10K6;

    'runs: for &(g, n) in &scratch.runs[..n_runs] {
        let mut rem = n as usize;
        let t = &scratch.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if cur_r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(cur_r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let step_res = if let Some(ref mut cs) = census {
                // SAFETY: x86_64 host verified to support BMI2.
                unsafe {
                    if t.lut_bits == 11 {
                        t.decode_run_pdep_census::<11>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                            cs,
                        )
                    } else {
                        t.decode_run_pdep_census::<10>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                            cs,
                        )
                    }
                }
            } else {
                // SAFETY: x86_64 host verified to support BMI2.
                unsafe {
                    match (t.lut_bits, use_quad) {
                        (11, true) => t.decode_run_pdep_bmi2::<11, true>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                        ),
                        (11, false) => t.decode_run_pdep_bmi2::<11, false>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                        ),
                        (_, true) => t.decode_run_pdep_bmi2::<10, true>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                        ),
                        (_, false) => t.decode_run_pdep_bmi2::<10, false>(
                            &mut cur_r,
                            data,
                            &mut scratch.chunk,
                            &mut scratch.patches,
                            &mut ck,
                            &mut syms,
                            take * GROUP,
                        ),
                    }
                }
            };
            match step_res {
                Ok(true) => {
                    out_res = Ok(());
                    break 'runs;
                }
                Ok(false) => {}
                Err(e) => {
                    out_res = Err(e);
                    break 'runs;
                }
            }
            if check_overran && cur_r.pos > data_len && cur_r.overran(data) {
                out_res = Err(ErrorKind::Truncated);
                break 'runs;
            }
            rem -= take;
        }
    }
    if let Some(ref mut tm) = timers {
        tm.decode_run_ns += t_dec.unwrap().elapsed().as_nanos() as u64;
    }

    br.set(cur_r);
    if let Err(err) = out_res {
        return Err((err, syms));
    }
    let eob = (alpha - 1) as u16;
    Ok(ScanItem::Block(ScannedBlock {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
        end_bit: cur_r.bit_pos(),
    }))
}

pub fn scan_all_blocks_pdep<F>(
    data: &[u8],
    variant: PdepVariant,
    scratch: &mut PdepScratch,
    syms_buf: &mut SymBuf,
    mut timers: Option<&mut StageTimers>,
    mut census: Option<&mut PdepCensus>,
    mut on_block: F,
) -> Result<usize, ErrorKind>
where
    F: FnMut(usize, &ScannedBlock),
{
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut pos = 0usize;
    let mut blk_idx = 0usize;
    while pos < data.len() {
        let bad_hdr = if pos > 0 {
            ErrorKind::TrailingData
        } else {
            ErrorKind::NotBz2
        };
        if pos + 4 > data.len() || &data[pos..pos + 3] != b"BZh" {
            return Err(bad_hdr);
        }
        let lb = data[pos + 3];
        if !(b'1'..=b'9').contains(&lb) {
            return Err(bad_hdr);
        }
        let level = (lb - b'0') as u32;
        let mut br = Bits::at(&data[pos + 4..], 0);
        let mut syms = std::mem::take(syms_buf);
        loop {
            match read_item_pdep(
                &mut br,
                level,
                syms,
                scratch,
                variant,
                timers.as_deref_mut(),
                census.as_deref_mut(),
            ) {
                Ok(ScanItem::Block(blk)) => {
                    if br.overran() {
                        *syms_buf = blk.syms;
                        return Err(ErrorKind::Truncated);
                    }
                    on_block(blk_idx, &blk);
                    blk_idx += 1;
                    syms = blk.syms;
                }
                Ok(ScanItem::End(_stored_crc, s)) => {
                    if br.overran() {
                        *syms_buf = s;
                        return Err(ErrorKind::Truncated);
                    }
                    let used_bytes = (br.bit_pos() as usize).div_ceil(8);
                    pos += 4 + used_bytes;
                    *syms_buf = s;
                    break;
                }
                Err((k, s)) => {
                    *syms_buf = s;
                    if br.overran() {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(k);
                }
            }
        }
    }
    Ok(blk_idx)
}

// ==================== Attempt 3: Direct-Write bit_pos Pipelined Huffman ====================

use crate::bitpos_huff::{decode_runs_direct_mode, BitposQuadMode, DirectEngineMode};

pub fn scan_all_blocks_bitpos<F>(
    data: &[u8],
    mode: DirectEngineMode,
    gate: GatePolicy,
    use_quad: bool,
    scratch: &mut ScanScratch,
    syms_buf: &mut SymBuf,
    mut on_block: F,
) -> Result<usize, ErrorKind>
where
    F: FnMut(usize, &ScannedBlock, usize),
{
    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }
    let mut pos = 0usize;
    let mut blk_idx = 0usize;
    while pos < data.len() {
        let bad_hdr = if pos > 0 {
            ErrorKind::TrailingData
        } else {
            ErrorKind::NotBz2
        };
        if pos + 4 > data.len() || &data[pos..pos + 3] != b"BZh" {
            return Err(bad_hdr);
        }
        let lb = data[pos + 3];
        if !(b'1'..=b'9').contains(&lb) {
            return Err(bad_hdr);
        }
        let level = (lb - b'0') as u32;
        let slice = &data[pos + 4..];
        let mut br = Bits::at(slice, 0);
        let mut syms = std::mem::take(syms_buf);
        loop {
            let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
            if magic == END_MAGIC {
                let _stored_crc = br.bits(32);
                if br.overran() {
                    *syms_buf = syms;
                    return Err(ErrorKind::Truncated);
                }
                let used_bytes = (br.bit_pos() as usize).div_ceil(8);
                pos += 4 + used_bytes;
                *syms_buf = syms;
                break;
            }
            if magic != BLOCK_MAGIC {
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::BadBlockMagic
                });
            }
            let crc = br.bits(32);
            if br.bit() {
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::Randomised
                });
            }
            let orig_ptr = br.bits(24);
            let max_len = 100_000 * level as usize;
            if orig_ptr as usize > 10 + max_len {
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::BadOrigPtr
                });
            }
            let (sdata, mut r) = br.parts();
            let in_use16 = r.bits(sdata, 16) as u16;
            let mut seq_to_unseq = [0u8; 256];
            let mut n_in_use = 0usize;
            for i in 0..16 {
                if in_use16 & (0x8000 >> i) != 0 {
                    let mut w = (r.bits(sdata, 16) as u16).reverse_bits();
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
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::NoSymbols
                });
            }
            let alpha = n_in_use + 2;
            let n_groups = r.bits(sdata, 3) as usize;
            if !(2..=MAX_GROUPS).contains(&n_groups) {
                br.set(r);
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::BadGroups
                });
            }
            let n_sel = r.bits(sdata, 15) as usize;
            if n_sel < 1 {
                br.set(r);
                *syms_buf = syms;
                return Err(if br.overran() {
                    ErrorKind::Truncated
                } else {
                    ErrorKind::BadSelectors
                });
            }
            let (n_runs, used_groups, group_sel) =
                match read_selectors(&mut r, sdata, n_groups, n_sel, &mut scratch.runs) {
                    Ok(v) => v,
                    Err(k) => {
                        br.set(r);
                        *syms_buf = syms;
                        return Err(if br.overran() {
                            ErrorKind::Truncated
                        } else {
                            k
                        });
                    }
                };
            let mut lens = [0u8; MAX_ALPHA];
            let mut qmodes = [BitposQuadMode::None; MAX_GROUPS];
            for g in 0..n_groups {
                if let Err(k) = read_lengths(&mut r, sdata, &mut lens[..alpha]) {
                    br.set(r);
                    *syms_buf = syms;
                    return Err(if br.overran() {
                        ErrorKind::Truncated
                    } else {
                        k
                    });
                }
                if (used_groups >> g) & 1 != 0 {
                    let (bp, bt, bs) = if gate.per_group {
                        let gs = group_sel[g];
                        (gs >= gate.pair_sel, gs >= gate.triple_sel, gs >= gate.sublut_sel)
                    } else {
                        (
                            n_sel >= gate.pair_sel as usize,
                            n_sel >= gate.triple_sel as usize,
                            true,
                        )
                    };
                    scratch.tables[g].build_into(&lens[..alpha], bp, bt, bs);
                    qmodes[g] = match scratch.tables[g].quad_mode_code {
                        1 => BitposQuadMode::Fixed7x4,
                        2 => BitposQuadMode::Fixed8x4,
                        _ => BitposQuadMode::None,
                    };
                }
            }
            let (res, r_after) = if mode == DirectEngineMode::Adaptive1Lane {
                let mut single_sel = 0u32;
                for g in 0..n_groups {
                    if ((used_groups >> g) & 1 != 0) && !scratch.tables[g].multi {
                        single_sel += group_sel[g];
                    }
                }
                if single_sel * 2 >= (n_sel.min(MAX_SELECTORS) as u32) {
                    decode_runs_direct_mode(
                        DirectEngineMode::BlockScoped1Lane,
                        &scratch.tables,
                        &qmodes,
                        &scratch.runs[..n_runs],
                        r,
                        sdata,
                        &mut syms,
                        use_quad,
                        n_sel,
                    )
                } else {
                    syms.clear();
                    let (r0, r_next) = decode_runs(
                        DecodeVariant::Stock,
                        &scratch.tables,
                        &scratch.runs[..n_runs],
                        r,
                        sdata,
                        &mut scratch.chunk,
                        &mut scratch.patches,
                        &mut syms,
                    );
                    (r0.map(|()| syms.bytes.len()), r_next)
                }
            } else {
                decode_runs_direct_mode(
                    mode,
                    &scratch.tables,
                    &qmodes,
                    &scratch.runs[..n_runs],
                    r,
                    sdata,
                    &mut syms,
                    use_quad,
                    n_sel,
                )
            };
            br.set(r_after);
            match res {
                Ok(sym_len) => {
                    if br.overran() {
                        *syms_buf = syms;
                        return Err(ErrorKind::Truncated);
                    }
                    let blk = ScannedBlock {
                        crc,
                        orig_ptr,
                        seq_to_unseq,
                        syms,
                        eob: (alpha - 1) as u16,
                        max_len,
                        end_bit: r_after.bit_pos(),
                    };
                    on_block(blk_idx, &blk, sym_len);
                    blk_idx += 1;
                    syms = blk.syms;
                }
                Err(k) => {
                    *syms_buf = syms;
                    return Err(if br.overran() {
                        ErrorKind::Truncated
                    } else {
                        k
                    });
                }
            }
        }
    }
    Ok(blk_idx)
}
