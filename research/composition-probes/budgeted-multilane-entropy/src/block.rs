#![deny(unsafe_op_in_unsafe_fn)]
//! Block header parsing, selector-count-driven L1d LUT budget allocation, single-lane controls
//! (`S0_shipped_u16`, `S1_shipped_u8`), decoupled 2-lane and 3-lane interleaved Huffman decoders,
//! and exact bit-chain reconciliation with serial malformed-input fallback.

use crate::bits::Reg;
use crate::finder::{self, read48, BLOCK_MAGIC, END_MAGIC};
use crate::huff::{
    PackedTables, Patches, SymBuf, CHUNK_LEN, CHUNK_MASK, CHUNK_STOP, CNT_SH, GROUP, MAX_ALPHA,
    MAX_GROUPS, SUB_PTR, SYM1, SYM256,
};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{Error, ErrorKind};

pub const MAX_SELECTORS: usize = 18002;
const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;
const PRE_STEPS: usize = 3;
const BATCH_SYMS: usize = 3 * (PRE_STEPS + 1); // 12
const SINGLE_STEPS: usize = 5;

/// Policy for assigning per-table root widths `B_g in {7, 8, 9, 10}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetPolicy {
    /// Every active table gets fixed `B = 10` (4 KiB/table; shipped default).
    Uniform10,
    /// Every active table gets fixed `B = 9` (2 KiB/table).
    Uniform9,
    /// Strict per-block entry budget in `u32` entries (e.g., 3584 = 14 KiB, 3072 = 12 KiB),
    /// allocated greedily by `group_sel_counts[g] / added_entries`.
    SymBudget(usize),
    /// Same as `SymBudget`, but down-weights `9 -> 10` on `!multi` (`2 * min_len > 10`) tables
    /// where `B = 10` cannot pack 2 symbols.
    MultiAware(usize),
    /// Prospective rescue M8: keep `B = 10` on all `multi` (`2 * min_len <= 10`) tables,
    /// use `B = 9` on `!multi` tables in >=4-table blocks (`24 KiB <= 32 KiB L1d` for 2 lanes),
    /// and gate paired 2-lane execution to `arena_a + arena_b <= 8192 u32` (`32 KiB`).
    RegimeAware,
}

#[derive(Clone, Copy, Debug)]
pub enum FinderKind {
    None,
    F4Scalar,
    Avx2_5n,
    Avx2_5n64b,
    Avx2_6n,
    Avx2_6n64b,
}

#[derive(Clone)]
pub struct BlockHeader {
    pub start_bit: u64,
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub eob: u16,
    pub max_len: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub n_runs: usize,
    pub active_tables: u8,
    pub arena_used: usize,
    pub group_sel_counts: [u32; MAX_GROUPS],
    pub table_bits: [u8; MAX_GROUPS],
}

pub struct ScannedBlockU8 {
    pub start_bit: u64,
    pub end_bit: u64,
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub eob: u16,
    pub max_len: usize,
    pub syms: SymBuf,
    pub active_tables: u8,
    pub arena_used: usize,
}

pub struct ScannedBlockU16 {
    pub start_bit: u64,
    pub end_bit: u64,
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub eob: u16,
    pub max_len: usize,
    pub syms: Vec<u16>,
}

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
}

/// Read MTF-coded selectors into coalesced `(group, count)` runs AND accumulate exact
/// per-group selector counts `group_counts[0..6]` with zero extra pass.
#[inline(always)]
fn read_selectors(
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
    let mut counts = [0u32; MAX_GROUPS];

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
            counts[g as usize] += run as u32;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        counts[g as usize] += run as u32;
        return Ok((n_runs, used, counts));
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
            counts[v as usize] += 1;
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
    Ok((n_runs, used, counts))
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

/// Assign per-table root widths `B_g in {0, 7, 8, 9, 10}` (0 = inactive) under `policy`.
pub fn allocate_table_bits(
    policy: BudgetPolicy,
    used_mask: u8,
    n_groups: usize,
    counts: &[u32; MAX_GROUPS],
    min_lens: &[u8; MAX_GROUPS],
) -> [u8; MAX_GROUPS] {
    let mut bits = [0u8; MAX_GROUPS];
    match policy {
        BudgetPolicy::Uniform10 => {
            for g in 0..n_groups {
                if (used_mask & (1 << g)) != 0 {
                    bits[g] = 10;
                }
            }
            bits
        }
        BudgetPolicy::Uniform9 => {
            for g in 0..n_groups {
                if (used_mask & (1 << g)) != 0 {
                    bits[g] = 9;
                }
            }
            bits
        }
        BudgetPolicy::SymBudget(budget) | BudgetPolicy::MultiAware(budget) => {
            let multi_aware = matches!(policy, BudgetPolicy::MultiAware(_));
            let n_active = (used_mask & ((1u8 << n_groups) - 1)).count_ones() as usize;
            let base_b: u8 = if n_active * 256 <= budget { 8 } else { 7 };
            let mut used = 0usize;
            for g in 0..n_groups {
                if (used_mask & (1 << g)) != 0 {
                    bits[g] = base_b;
                    used += 1usize << base_b;
                }
            }
            loop {
                let mut best_g: Option<usize> = None;
                let mut best_score: u64 = 0;
                for g in 0..n_groups {
                    let b = bits[g];
                    if b == 0 || b >= 10 {
                        continue;
                    }
                    let cost = 1usize << b; // upgrading b -> b+1 adds 2^b entries
                    if used + cost > budget {
                        continue;
                    }
                    // Score proportional to counts[g] / cost (scaled by 1024 to stay integer).
                    let mut weight = (counts[g] as u64).max(1) * (1024 / cost as u64);
                    if multi_aware && b == 9 && (min_lens[g] as usize) * 2 > 10 {
                        weight = (weight / 4).max(1);
                    }
                    if weight > best_score {
                        best_score = weight;
                        best_g = Some(g);
                    }
                }
                match best_g {
                    Some(g) => {
                        let cost = 1usize << bits[g];
                        bits[g] += 1;
                        used += cost;
                    }
                    None => break,
                }
            }
            bits
        }
        BudgetPolicy::RegimeAware => {
            let n_active = (used_mask & ((1u8 << n_groups) - 1)).count_ones() as usize;
            for g in 0..n_groups {
                if (used_mask & (1 << g)) != 0 {
                    let is_multi = (min_lens[g] as usize) * 2 <= 10;
                    bits[g] = if !is_multi && n_active >= 4 { 9 } else { 10 };
                }
            }
            bits
        }
    }
}

/// Parse a block header starting at `start_bit`, fill `runs` and `tables` under `policy`,
/// and return `(header, r_after_header)`.
pub fn parse_block_header(
    data: &[u8],
    start_bit: u64,
    level: u32,
    policy: BudgetPolicy,
    runs: &mut [(u8, u16); MAX_SELECTORS],
    tables: &mut PackedTables,
) -> Result<(BlockHeader, Reg), ErrorKind> {
    let mut r = Reg::at(data, start_bit);
    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = r.bits(data, 32);
    if r.bit(data) {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                seq_to_unseq[n_in_use] = base_b + w.trailing_zeros() as u8;
                n_in_use += 1;
                w &= w - 1;
            }
        }
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let eob = (alpha - 1) as u16;

    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel == 0 {
        return Err(ErrorKind::BadSelectors);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    let (n_runs, used_mask, group_sel_counts) = read_selectors(&mut r, data, n_groups, n_sel, runs)?;

    let mut all_lens = [[0u8; MAX_ALPHA]; MAX_GROUPS];
    let mut min_lens = [20u8; MAX_GROUPS];
    for g in 0..n_groups {
        read_lengths(&mut r, data, &mut all_lens[g][..alpha])?;
        if (used_mask & (1 << g)) != 0 {
            let mut ml = 20u8;
            for &l in &all_lens[g][..alpha] {
                if l < ml {
                    ml = l;
                }
            }
            min_lens[g] = ml;
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }

    let table_bits = allocate_table_bits(policy, used_mask, n_groups, &group_sel_counts, &min_lens);
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    tables.reset_arena();
    for g in 0..n_groups {
        let b = table_bits[g];
        if b != 0 {
            tables.build_table(g, &all_lens[g][..alpha], b, build_pairs, build_triples);
        }
    }

    let header = BlockHeader {
        start_bit,
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_groups,
        n_sel,
        n_runs,
        active_tables: (used_mask & ((1u8 << n_groups) - 1)).count_ones() as u8,
        arena_used: tables.arena_used,
        group_sel_counts,
        table_bits,
    };
    Ok((header, r))
}

// ============================================================================
// Single-lane controls (`S0_shipped_u16` and `S1_shipped_u8`)
// ============================================================================

#[inline(always)]
fn decode_run_single_inner<const TO_U16: bool>(
    tables: &PackedTables,
    g: usize,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    out_u16: &mut Vec<u16>,
    out_u8: &mut SymBuf,
    target: usize,
) -> Result<bool, ErrorKind> {
    let meta = tables.meta[g];
    let shift = meta.shift as u32;
    let off = meta.off as usize;
    let lut: &[u32; 1024] = (&tables.arena[off..off + 1024]).try_into().unwrap();
    let eob = meta.eob;
    let mut r = *r_out;
    let mut ck = *ck_out;
    let mut rem_syms = target;

    macro_rules! flush_now {
        ($len:expr) => {{
            if TO_U16 {
                patches.flush_u16(&chunk[..$len], out_u16);
            } else {
                patches.flush_u8(&chunk[..$len], out_u8);
            }
        }};
    }

    macro_rules! slow_sym {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push($at);
                $place = 0;
            } else {
                let (s, after) = tables.decode_entry_slow(g, $e, r, data);
                r = after;
                let s = match s {
                    Ok(s) => s,
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                };
                if s == eob {
                    flush_now!($at);
                    if TO_U16 {
                        out_u16.push(s);
                    }
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 {
                    patches.push($at);
                }
                $place = s as u8;
            }
        }};
    }

    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = lut[((r.buf >> shift) as usize) & 1023];
            if $refill {
                r.refill(data);
            }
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
                slow_sym!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }

    r.refill(data);
    if meta.multi {
        while rem_syms >= BATCH_SYMS {
            let stop_ck = (ck + (rem_syms - BATCH_SYMS)).min(CHUNK_STOP);
            let before_ck = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, true, true);
                ck += bk;
            }
            rem_syms -= ck - before_ck;
            if ck > CHUNK_STOP {
                flush_now!(ck);
                ck = 0;
            }
        }
    } else {
        while rem_syms >= SINGLE_STEPS {
            let stop_ck = (ck + (rem_syms - SINGLE_STEPS)).min(CHUNK_STOP);
            let before_ck = ck;
            while ck <= stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                r.refill(data);
                ck += bk;
            }
            rem_syms -= ck - before_ck;
            if ck > CHUNK_STOP {
                flush_now!(ck);
                ck = 0;
            }
        }
    }

    while rem_syms >= 3 {
        if r.live < 10 {
            r.refill(data);
        }
        let e = lut[((r.buf >> shift) as usize) & 1023];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            let idx = ck & CHUNK_MASK;
            slow_sym!(e, ck, chunk[idx]);
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            flush_now!(ck);
            ck = 0;
        }
    }

    let sym_len = &tables.cold[g].sym_len;
    while rem_syms > 0 {
        if r.live < 10 {
            r.refill(data);
        }
        let e = lut[((r.buf >> shift) as usize) & 1023];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            let s1 = ((e >> SYM1) & 0xff) as usize;
            r.skip_short(sym_len[s1] as u32);
            chunk[ck & CHUNK_MASK] = s1 as u8;
            ck += 1;
            rem_syms -= 1;
        } else {
            let idx = ck & CHUNK_MASK;
            slow_sym!(e, ck, chunk[idx]);
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            flush_now!(ck);
            ck = 0;
        }
    }

    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

#[inline(always)]
fn decode_runs_single_inner<const TO_U16: bool>(
    tables: &PackedTables,
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out_u16: &mut Vec<u16>,
    out_u8: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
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
            match decode_run_single_inner::<TO_U16>(
                tables,
                g as usize,
                &mut r,
                data,
                chunk,
                patches,
                &mut ck,
                out_u16,
                out_u8,
                take * GROUP,
            ) {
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
unsafe fn decode_runs_single_bmi2<const TO_U16: bool>(
    tables: &PackedTables,
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out_u16: &mut Vec<u16>,
    out_u8: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_single_inner::<TO_U16>(tables, runs, r, data, chunk, patches, out_u16, out_u8)
}

pub struct SingleScratch {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub tables: PackedTables,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for SingleScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: PackedTables::default(),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

pub fn decode_block_u16(
    data: &[u8],
    start_bit: u64,
    level: u32,
    policy: BudgetPolicy,
    sc: &mut SingleScratch,
    mut syms: Vec<u16>,
) -> Result<ScannedBlockU16, (ErrorKind, Vec<u16>)> {
    syms.clear();
    let (hdr, r) = match parse_block_header(
        data,
        start_bit,
        level,
        policy,
        &mut sc.runs,
        &mut sc.tables,
    ) {
        Ok(x) => x,
        Err(e) => return Err((e, syms)),
    };
    let mut dummy_u8 = SymBuf::default();
    let (res, r_end) = {
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("bmi2") {
            // SAFETY: runtime feature check guarantees BMI2; body contains no unsafe ops.
            unsafe {
                decode_runs_single_bmi2::<true>(
                    &sc.tables,
                    &sc.runs[..hdr.n_runs],
                    r,
                    data,
                    &mut sc.chunk,
                    &mut sc.patches,
                    &mut syms,
                    &mut dummy_u8,
                )
            }
        } else {
            decode_runs_single_inner::<true>(
                &sc.tables,
                &sc.runs[..hdr.n_runs],
                r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                &mut syms,
                &mut dummy_u8,
            )
        }
        #[cfg(not(target_arch = "x86_64"))]
        decode_runs_single_inner::<true>(
            &sc.tables,
            &sc.runs[..hdr.n_runs],
            r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &mut syms,
            &mut dummy_u8,
        )
    };
    if let Err(e) = res {
        return Err((e, syms));
    }
    if r_end.overran(data) {
        return Err((ErrorKind::Truncated, syms));
    }
    Ok(ScannedBlockU16 {
        start_bit,
        end_bit: r_end.bit_pos(),
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        seq_to_unseq: hdr.seq_to_unseq,
        eob: hdr.eob,
        max_len: hdr.max_len,
        syms,
    })
}

pub fn decode_block_u8(
    data: &[u8],
    start_bit: u64,
    level: u32,
    policy: BudgetPolicy,
    sc: &mut SingleScratch,
    mut syms: SymBuf,
) -> Result<ScannedBlockU8, (ErrorKind, SymBuf)> {
    syms.clear();
    let (hdr, r) = match parse_block_header(
        data,
        start_bit,
        level,
        policy,
        &mut sc.runs,
        &mut sc.tables,
    ) {
        Ok(x) => x,
        Err(e) => return Err((e, syms)),
    };
    syms.eob = hdr.eob;
    let mut dummy_u16 = Vec::new();
    let (res, r_end) = {
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("bmi2") {
            // SAFETY: runtime feature check guarantees BMI2; body contains no unsafe ops.
            unsafe {
                decode_runs_single_bmi2::<false>(
                    &sc.tables,
                    &sc.runs[..hdr.n_runs],
                    r,
                    data,
                    &mut sc.chunk,
                    &mut sc.patches,
                    &mut dummy_u16,
                    &mut syms,
                )
            }
        } else {
            decode_runs_single_inner::<false>(
                &sc.tables,
                &sc.runs[..hdr.n_runs],
                r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                &mut dummy_u16,
                &mut syms,
            )
        }
        #[cfg(not(target_arch = "x86_64"))]
        decode_runs_single_inner::<false>(
            &sc.tables,
            &sc.runs[..hdr.n_runs],
            r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            &mut dummy_u16,
            &mut syms,
        )
    };
    if let Err(e) = res {
        return Err((e, syms));
    }
    if r_end.overran(data) {
        return Err((ErrorKind::Truncated, syms));
    }
    Ok(ScannedBlockU8 {
        start_bit,
        end_bit: r_end.bit_pos(),
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        seq_to_unseq: hdr.seq_to_unseq,
        eob: hdr.eob,
        max_len: hdr.max_len,
        syms,
        active_tables: hdr.active_tables,
        arena_used: hdr.arena_used,
    })
}

// ============================================================================
// Decoupled Multi-Lane Interleaved Engine (2-Lane & 3-Lane, u8 SymBuf)
// ============================================================================

/// Rolling lane state for decoupled 2-lane and 3-lane interleaved decoding.
pub struct LaneState {
    pub tables: PackedTables,
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
    pub symbuf: SymBuf,
    pub hdr: Option<BlockHeader>,
    pub r: Reg,
    pub run_idx: usize,
    pub rem_syms: usize,
    pub cur_g: usize,
    pub ck: usize,
    pub cand_idx: usize,
    pub active: bool,
    pub done: bool,
    pub failed: Option<ErrorKind>,
}

impl Default for LaneState {
    fn default() -> Self {
        Self {
            tables: PackedTables::default(),
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
            symbuf: SymBuf::default(),
            hdr: None,
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            run_idx: 0,
            rem_syms: 0,
            cur_g: 0,
            ck: 0,
            cand_idx: 0,
            active: false,
            done: false,
            failed: None,
        }
    }
}

impl LaneState {
    /// Load candidate block `cand_idx` at `start_bit` into this lane, building budgeted LUTs
    /// directly into `self.tables.arena` (and copying active slice to padded `self.arena`? No:
    /// we simply use `self.tables.arena` directly since `MAX_ARENA_U32 = 6144` and `PackedTables`
    /// only uses up to `6144` — let's alias directly via `PackedTables::arena` padded or read
    /// from `self.arena`!).
    /// Actually, `PackedTables` already has `arena: Box<[u32; 6144]>`: let's copy only `arena_used`
    /// OR even better, build directly into `tables` and read `tables.arena` using `&[u32; 1024]`
    /// by ensuring `off <= 5120` — wait: if `6` tables are all `B=10`, table 5 has `off = 5120`,
    /// `off + 1024 = 6144 <= 6144`! For any `B < 10`, `off <= 5120` is ALWAYS true (`sum <= 6144`
    /// and the last table has `off <= 6144 - (1 << B)`). If `off + 1024 > 6144` (only possible
    /// if total used > 5120 AND last table has B < 10, impossible under budget <= 5120!), we
    /// just copy into `self.arena`? NO — simply avoid copying altogether by giving `tables` a
    /// slice or checking `off + 1024 <= 6144` (guaranteed whenever `budget <= 5120`, and for
    /// Uniform10 every table is 1024 so `off <= 5120`!).
    fn load(
        &mut self,
        data: &[u8],
        cand_idx: usize,
        start_bit: u64,
        level: u32,
        policy: BudgetPolicy,
    ) -> bool {
        self.symbuf.clear();
        self.patches.clear();
        self.ck = 0;
        self.done = false;
        self.failed = None;
        self.cand_idx = cand_idx;
        match parse_block_header(
            data,
            start_bit,
            level,
            policy,
            &mut self.runs,
            &mut self.tables,
        ) {
            Ok((hdr, mut r)) => {
                self.symbuf.eob = hdr.eob;
                r.refill(data);
                self.r = r;
                self.run_idx = 0;
                if hdr.n_runs == 0 {
                    self.active = false;
                    self.failed = Some(ErrorKind::SelectorOverrun);
                    return false;
                }
                let (g, n) = self.runs[0];
                self.cur_g = g as usize;
                self.rem_syms = (n as usize) * GROUP;
                self.hdr = Some(hdr);
                self.active = true;
                true
            }
            Err(e) => {
                self.hdr = None;
                self.active = false;
                self.failed = Some(e);
                false
            }
        }
    }

    /// Finish the `< 12` tail of the current coalesced selector run and advance to the next run.
    #[inline(always)]
    fn finish_run_tail_and_advance(&mut self, data: &[u8]) {
        let g = self.cur_g;
        let meta = self.tables.meta[g];
        let shift = meta.shift as u32;
        let off = meta.off as usize;
        let lut: &[u32; 1024] = (&self.tables.arena[off..off + 1024]).try_into().unwrap();
        let eob = meta.eob;
        let sym_len = &self.tables.cold[g].sym_len;

        // First flush chunk if needed
        if self.ck > CHUNK_STOP {
            self.patches.flush_u8(&self.chunk[..self.ck], &mut self.symbuf);
            self.ck = 0;
        }

        while self.rem_syms > 0 {
            if self.r.live < 10 {
                self.r.refill(data);
            }
            let e = lut[((self.r.buf >> shift) as usize) & 1023];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                if self.rem_syms >= 3 {
                    self.r.skip_short_shl_low4(e);
                    let idx = self.ck & CHUNK_MASK;
                    self.chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    self.ck += c;
                    self.rem_syms -= c;
                } else {
                    let s1 = ((e >> SYM1) & 0xff) as usize;
                    self.r.skip_short(sym_len[s1] as u32);
                    self.chunk[self.ck & CHUNK_MASK] = s1 as u8;
                    self.ck += 1;
                    self.rem_syms -= 1;
                }
            } else {
                let s = if (e & SYM256) != 0 {
                    self.r.skip_short(e & 63);
                    Ok(256u16)
                } else if (e & SUB_PTR) != 0 {
                    self.tables.resolve_sub_inline(g, e, &mut self.r, data)
                } else {
                    let (res, after) = self.tables.decode_entry_slow(g, e, self.r, data);
                    self.r = after;
                    res
                };
                match s {
                    Ok(sym) if sym == eob => {
                        self.patches.flush_u8(&self.chunk[..self.ck], &mut self.symbuf);
                        self.ck = 0;
                        if self.r.overran(data) {
                            self.failed = Some(ErrorKind::Truncated);
                        } else {
                            self.done = true;
                        }
                        self.active = false;
                        return;
                    }
                    Ok(sym) => {
                        if sym > 255 {
                            self.patches.push(self.ck);
                        }
                        self.chunk[self.ck & CHUNK_MASK] = sym as u8;
                        self.ck += 1;
                        self.rem_syms -= 1;
                    }
                    Err(err) => {
                        self.failed = Some(err);
                        self.active = false;
                        return;
                    }
                }
            }
            if self.ck > CHUNK_STOP {
                self.patches.flush_u8(&self.chunk[..self.ck], &mut self.symbuf);
                self.ck = 0;
            }
        }
        // Check overrun at end of run near slice end
        if self.r.pos > data.len() && self.r.overran(data) {
            self.failed = Some(ErrorKind::Truncated);
            self.active = false;
            return;
        }
        // Advance to next coalesced selector run
        self.run_idx += 1;
        let n_runs = self.hdr.as_ref().unwrap().n_runs;
        if self.run_idx >= n_runs {
            self.failed = Some(ErrorKind::SelectorOverrun);
            self.active = false;
            return;
        }
        let (ng, nn) = self.runs[self.run_idx];
        self.cur_g = ng as usize;
        self.rem_syms = (nn as usize) * GROUP;
        self.r.refill(data);
    }

    /// Finish the remainder of this lane alone (used for tail block or near-EOF overrun safety).
    fn finish_solo_inner(&mut self, data: &[u8]) {
        let mut dummy_u16 = Vec::new();
        while self.active {
            // Decode current run remainder using single-lane fast path if >= GROUP, else tail
            if self.rem_syms >= GROUP {
                let data_len = data.len();
                let rem_groups = self.rem_syms / GROUP;
                let rem_extra = self.rem_syms % GROUP;
                let safe_groups = if self.r.pos.saturating_add(rem_groups * 125 + 16) <= data_len {
                    rem_groups
                } else {
                    (data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125).max(1)
                };
                let take_syms = safe_groups * GROUP;
                match decode_run_single_inner::<false>(
                    &self.tables,
                    self.cur_g,
                    &mut self.r,
                    data,
                    &mut self.chunk,
                    &mut self.patches,
                    &mut self.ck,
                    &mut dummy_u16,
                    &mut self.symbuf,
                    take_syms,
                ) {
                    Ok(true) => {
                        if self.r.overran(data) {
                            self.failed = Some(ErrorKind::Truncated);
                        } else {
                            self.done = true;
                        }
                        self.active = false;
                        return;
                    }
                    Ok(false) => {
                        self.rem_syms = (rem_groups - safe_groups) * GROUP + rem_extra;
                        if self.r.pos > data_len && self.r.overran(data) {
                            self.failed = Some(ErrorKind::Truncated);
                            self.active = false;
                            return;
                        }
                        if self.rem_syms == 0 {
                            self.finish_run_tail_and_advance(data);
                        }
                    }
                    Err(e) => {
                        self.failed = Some(e);
                        self.active = false;
                        return;
                    }
                }
            } else {
                self.finish_run_tail_and_advance(data);
            }
        }
    }

    fn take_result(&mut self) -> Option<ScannedBlockU8> {
        if !self.done {
            return None;
        }
        let hdr = self.hdr.take()?;
        let syms = std::mem::take(&mut self.symbuf);
        self.done = false;
        Some(ScannedBlockU8 {
            start_bit: hdr.start_bit,
            end_bit: self.r.bit_pos(),
            crc: hdr.crc,
            orig_ptr: hdr.orig_ptr,
            seq_to_unseq: hdr.seq_to_unseq,
            eob: hdr.eob,
            max_len: hdr.max_len,
            syms,
            active_tables: hdr.active_tables,
            arena_used: hdr.arena_used,
        })
    }
}

const NEAR_EOF_BYTES: usize = 96;

#[cold]
#[inline(never)]
fn try_sub_cold(
    tables: &PackedTables,
    g: usize,
    e: u32,
    mut r: Reg,
    data: &[u8],
) -> Option<(u8, Reg, bool)> {
    if (e & SYM256) != 0 {
        r.skip_short(e & 63);
        return Some((0, r, true));
    }
    if (e & SUB_PTR) != 0 {
        if let Ok(sym) = tables.resolve_sub_inline(g, e, &mut r, data) {
            if sym != tables.meta[g].eob {
                return Some((sym as u8, r, sym > 255));
            }
        }
    }
    None
}

#[cold]
#[inline(never)]
fn resolve_slow_entry_cold(lane: &mut LaneState, e: u32, data: &[u8]) {
    let g = lane.cur_g;
    let eob = lane.tables.meta[g].eob;
    let (res, after) = lane.tables.decode_entry_slow(g, e, lane.r, data);
    lane.r = after;
    match res {
        Ok(s) if s == eob => {
            lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
            lane.ck = 0;
            lane.rem_syms = 0;
            if lane.r.overran(data) {
                lane.failed = Some(ErrorKind::Truncated);
            } else {
                lane.done = true;
            }
            lane.active = false;
        }
        Ok(s) => {
            if s > 255 {
                lane.patches.push(lane.ck);
            }
            lane.chunk[lane.ck & CHUNK_MASK] = s as u8;
            lane.ck += 1;
            lane.rem_syms -= 1;
            if lane.ck > CHUNK_STOP {
                lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
                lane.ck = 0;
            }
        }
        Err(err) => {
            lane.failed = Some(err);
            lane.active = false;
        }
    }
}

#[cold]
#[inline(never)]
fn finish_tail_cold(lane: &mut LaneState, data: &[u8]) {
    lane.finish_run_tail_and_advance(data);
}

#[cold]
#[inline(never)]
fn flush_lane_cold(lane: &mut LaneState) {
    lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
    lane.ck = 0;
}

#[inline(always)]
fn span_2lane_multi_const_inner<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    let mut ra = *ra_io;
    let mut rb = *rb_io;
    let mut cka = *cka_io;
    let mut ckb = *ckb_io;
    let mut slow: Option<(u32, u32)> = None;

    'lp: while cka <= stop_a && ckb <= stop_b {
        macro_rules! step {
            ($do_refill:expr) => {{
                let ea = lut_a[(ra.buf >> SHA) as usize];
                let eb = lut_b[(rb.buf >> SHB) as usize];
                if $do_refill {
                    if !ra.refill_inbounds(data) || !rb.refill_inbounds(data) {
                        break 'lp;
                    }
                }
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    let ia = cka & CHUNK_MASK;
                    let ib = ckb & CHUNK_MASK;
                    chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                    chunk_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                    cka += ca;
                    ckb += cb;
                } else {
                    slow = Some((ea, eb));
                    break 'lp;
                }
            }};
        }
        step!(false);
        step!(false);
        step!(false);
        step!(true);
    }

    *ra_io = ra;
    *rb_io = rb;
    *cka_io = cka;
    *ckb_io = ckb;
    slow
}

#[inline(always)]
fn span_2lane_multi_var_inner(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    sh_a: u32,
    sh_b: u32,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    let sh_a = sh_a.clamp(54, 57);
    let sh_b = sh_b.clamp(54, 57);
    let mut ra = *ra_io;
    let mut rb = *rb_io;
    let mut cka = *cka_io;
    let mut ckb = *ckb_io;
    let mut slow: Option<(u32, u32)> = None;

    'lp: while cka <= stop_a && ckb <= stop_b {
        macro_rules! step {
            ($do_refill:expr) => {{
                let ea = lut_a[(ra.buf >> sh_a) as usize];
                let eb = lut_b[(rb.buf >> sh_b) as usize];
                if $do_refill {
                    if !ra.refill_inbounds(data) || !rb.refill_inbounds(data) {
                        break 'lp;
                    }
                }
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    let ia = cka & CHUNK_MASK;
                    let ib = ckb & CHUNK_MASK;
                    chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                    chunk_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                    cka += ca;
                    ckb += cb;
                } else {
                    slow = Some((ea, eb));
                    break 'lp;
                }
            }};
        }
        step!(false);
        step!(false);
        step!(false);
        step!(true);
    }

    *ra_io = ra;
    *rb_io = rb;
    *cka_io = cka;
    *ckb_io = ckb;
    slow
}

#[inline(always)]
fn span_2lane_single_inner(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    sh_a: u32,
    sh_b: u32,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    let sh_a = sh_a.clamp(54, 57);
    let sh_b = sh_b.clamp(54, 57);
    let mut ra = *ra_io;
    let mut rb = *rb_io;
    let mut cka = *cka_io;
    let mut ckb = *ckb_io;
    let mut slow: Option<(u32, u32)> = None;

    'lp: while cka <= stop_a && ckb <= stop_b {
        macro_rules! step {
            () => {{
                let ea = lut_a[(ra.buf >> sh_a) as usize];
                let eb = lut_b[(rb.buf >> sh_b) as usize];
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    chunk_a[cka & CHUNK_MASK] = (ea >> SYM1) as u8;
                    chunk_b[ckb & CHUNK_MASK] = (eb >> SYM1) as u8;
                    cka += 1;
                    ckb += 1;
                } else {
                    slow = Some((ea, eb));
                    break 'lp;
                }
            }};
        }
        step!();
        step!();
        step!();
        step!();
        step!();
        if !ra.refill_inbounds(data) || !rb.refill_inbounds(data) {
            break 'lp;
        }
    }

    *ra_io = ra;
    *rb_io = rb;
    *cka_io = cka;
    *ckb_io = ckb;
    slow
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_multi_const_bmi2<const SHA: u32, const SHB: u32>(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    span_2lane_multi_const_inner::<SHA, SHB>(
        lut_a, lut_b, chunk_a, chunk_b, data, ra_io, rb_io, cka_io, ckb_io, stop_a, stop_b,
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_multi_var_bmi2(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    sh_a: u32,
    sh_b: u32,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    span_2lane_multi_var_inner(
        lut_a, lut_b, sh_a, sh_b, chunk_a, chunk_b, data, ra_io, rb_io, cka_io, ckb_io, stop_a,
        stop_b,
    )
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn span_2lane_single_bmi2(
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    sh_a: u32,
    sh_b: u32,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    data: &[u8],
    ra_io: &mut Reg,
    rb_io: &mut Reg,
    cka_io: &mut usize,
    ckb_io: &mut usize,
    stop_a: usize,
    stop_b: usize,
) -> Option<(u32, u32)> {
    span_2lane_single_inner(
        lut_a, lut_b, sh_a, sh_b, chunk_a, chunk_b, data, ra_io, rb_io, cka_io, ckb_io, stop_a,
        stop_b,
    )
}

/// Zero-selector-boundary, zero-division, zero-call-leaf 2-lane interleaved driver.
fn run_2lane_paired_driver<const BMI2: bool>(a: &mut LaneState, b: &mut LaneState, data: &[u8]) {
    let data_len = data.len();
    let safe_limit = data_len.saturating_sub(NEAR_EOF_BYTES);
    let inner_limit = data_len.saturating_sub(48);

    loop {
        if !a.active || !b.active {
            break;
        }
        let ga = a.cur_g;
        let gb = b.cur_g;
        let ma = a.tables.meta[ga];
        let mb = b.tables.meta[gb];
        let both_single = !ma.multi && !mb.multi;
        let thresh = if both_single { SINGLE_STEPS } else { BATCH_SYMS };

        if a.rem_syms < thresh {
            finish_tail_cold(a, data);
            continue;
        }
        if b.rem_syms < thresh {
            finish_tail_cold(b, data);
            continue;
        }
        if a.ck > CHUNK_STOP {
            flush_lane_cold(a);
        }
        if b.ck > CHUNK_STOP {
            flush_lane_cold(b);
        }
        if a.r.pos > safe_limit || b.r.pos > safe_limit {
            break;
        }

        let safe_a = (inner_limit - a.r.pos) / 3;
        let safe_b = (inner_limit - b.r.pos) / 3;
        let stop_a = (a.ck + (a.rem_syms - thresh).min(safe_a - thresh)).min(CHUNK_STOP);
        let stop_b = (b.ck + (b.rem_syms - thresh).min(safe_b - thresh)).min(CHUNK_STOP);

        let sh_a = ma.shift as u32;
        let sh_b = mb.shift as u32;
        let lut_a: &[u32; 1024] = (&a.tables.arena[ma.off as usize..ma.off as usize + 1024])
            .try_into()
            .unwrap();
        let lut_b: &[u32; 1024] = (&b.tables.arena[mb.off as usize..mb.off as usize + 1024])
            .try_into()
            .unwrap();

        if both_single {
            a.r.refill(data);
            b.r.refill(data);
        } else {
            if a.r.live < 46 {
                a.r.refill(data);
            }
            if b.r.live < 46 {
                b.r.refill(data);
            }
        }

        let before_cka = a.ck;
        let before_ckb = b.ck;

        let slow = if both_single {
            #[cfg(target_arch = "x86_64")]
            if BMI2 {
                // SAFETY: caller verified BMI2 feature support.
                unsafe {
                    span_2lane_single_bmi2(
                        lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r,
                        &mut b.r, &mut a.ck, &mut b.ck, stop_a, stop_b,
                    )
                }
            } else {
                span_2lane_single_inner(
                    lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r,
                    &mut b.r, &mut a.ck, &mut b.ck, stop_a, stop_b,
                )
            }
            #[cfg(not(target_arch = "x86_64"))]
            span_2lane_single_inner(
                lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                &mut a.ck, &mut b.ck, stop_a, stop_b,
            )
        } else {
            #[cfg(target_arch = "x86_64")]
            if BMI2 {
                // SAFETY: caller verified BMI2 feature support.
                unsafe {
                    match (sh_a, sh_b) {
                        (54, 54) => span_2lane_multi_const_bmi2::<54, 54>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                            &mut a.ck, &mut b.ck, stop_a, stop_b,
                        ),
                        (55, 55) => span_2lane_multi_const_bmi2::<55, 55>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                            &mut a.ck, &mut b.ck, stop_a, stop_b,
                        ),
                        (54, 55) => span_2lane_multi_const_bmi2::<54, 55>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                            &mut a.ck, &mut b.ck, stop_a, stop_b,
                        ),
                        (55, 54) => span_2lane_multi_const_bmi2::<55, 54>(
                            lut_a, lut_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                            &mut a.ck, &mut b.ck, stop_a, stop_b,
                        ),
                        _ => span_2lane_multi_var_bmi2(
                            lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r,
                            &mut b.r, &mut a.ck, &mut b.ck, stop_a, stop_b,
                        ),
                    }
                }
            } else {
                span_2lane_multi_var_inner(
                    lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r,
                    &mut b.r, &mut a.ck, &mut b.ck, stop_a, stop_b,
                )
            }
            #[cfg(not(target_arch = "x86_64"))]
            span_2lane_multi_var_inner(
                lut_a, lut_b, sh_a, sh_b, &mut a.chunk, &mut b.chunk, data, &mut a.r, &mut b.r,
                &mut a.ck, &mut b.ck, stop_a, stop_b,
            )
        };

        a.rem_syms -= a.ck - before_cka;
        b.rem_syms -= b.ck - before_ckb;

        if let Some((ea, eb)) = slow {
            let ca = (ea >> CNT_SH) as usize;
            if ca != 0 {
                a.r.skip_short_shl_low4(ea);
                let ia = a.ck & CHUNK_MASK;
                if both_single {
                    a.chunk[ia] = (ea >> SYM1) as u8;
                } else {
                    a.chunk[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                }
                a.ck += ca;
                a.rem_syms -= ca;
            } else if let Some((byte, nr, is256)) = try_sub_cold(&a.tables, ga, ea, a.r, data) {
                if is256 {
                    a.patches.push(a.ck);
                }
                a.chunk[a.ck & CHUNK_MASK] = byte;
                a.ck += 1;
                a.rem_syms -= 1;
                a.r = nr;
            } else {
                resolve_slow_entry_cold(a, ea, data);
            }

            let cb = (eb >> CNT_SH) as usize;
            if cb != 0 {
                b.r.skip_short_shl_low4(eb);
                let ib = b.ck & CHUNK_MASK;
                if both_single {
                    b.chunk[ib] = (eb >> SYM1) as u8;
                } else {
                    b.chunk[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                }
                b.ck += cb;
                b.rem_syms -= cb;
            } else if let Some((byte, nr, is256)) = try_sub_cold(&b.tables, gb, eb, b.r, data) {
                if is256 {
                    b.patches.push(b.ck);
                }
                b.chunk[b.ck & CHUNK_MASK] = byte;
                b.ck += 1;
                b.rem_syms -= 1;
                b.r = nr;
            } else {
                resolve_slow_entry_cold(b, eb, data);
            }
        }
    }
}

fn run_2lane_paired_inner(a: &mut LaneState, b: &mut LaneState, data: &[u8]) {
    run_2lane_paired_driver::<false>(a, b, data);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn run_2lane_paired_bmi2(a: &mut LaneState, b: &mut LaneState, data: &[u8]) {
    run_2lane_paired_driver::<true>(a, b, data);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn finish_solo_bmi2(lane: &mut LaneState, data: &[u8]) {
    lane.finish_solo_inner(data);
}

/// Core 3-lane interleaved hot loop (`M5_budget8k_3L_paid`): 3 concurrent blocks in flight.
#[inline(always)]
fn run_3lane_paired_inner(
    a: &mut LaneState,
    b: &mut LaneState,
    c: &mut LaneState,
    data: &[u8],
) {
    let data_len = data.len();
    let safe_limit = data_len.saturating_sub(48);

    let (ga, gb, gc) = (a.cur_g, b.cur_g, c.cur_g);
    let (ma, mb, mc) = (a.tables.meta[ga], b.tables.meta[gb], c.tables.meta[gc]);
    let (sh_a, sh_b, sh_c) = (ma.shift as u32, mb.shift as u32, mc.shift as u32);
    let lut_a: &[u32; 1024] = (&a.tables.arena[ma.off as usize..ma.off as usize + 1024])
        .try_into()
        .unwrap();
    let lut_b: &[u32; 1024] = (&b.tables.arena[mb.off as usize..mb.off as usize + 1024])
        .try_into()
        .unwrap();
    let lut_c: &[u32; 1024] = (&c.tables.arena[mc.off as usize..mc.off as usize + 1024])
        .try_into()
        .unwrap();

    let (mut ra, mut rb, mut rc) = (a.r, b.r, c.r);
    let (mut cka, mut ckb, mut ckc) = (a.ck, b.ck, c.ck);
    let (mut rema, mut remb, mut remc) = (a.rem_syms, b.rem_syms, c.rem_syms);

    if ra.live < 46 {
        ra.refill(data);
    }
    if rb.live < 46 {
        rb.refill(data);
    }
    if rc.live < 46 {
        rc.refill(data);
    }

    'outer: while rema >= BATCH_SYMS
        && remb >= BATCH_SYMS
        && remc >= BATCH_SYMS
        && ra.pos <= safe_limit
        && rb.pos <= safe_limit
        && rc.pos <= safe_limit
    {
        if cka > CHUNK_STOP {
            a.patches.flush_u8(&a.chunk[..cka], &mut a.symbuf);
            cka = 0;
        }
        if ckb > CHUNK_STOP {
            b.patches.flush_u8(&b.chunk[..ckb], &mut b.symbuf);
            ckb = 0;
        }
        if ckc > CHUNK_STOP {
            c.patches.flush_u8(&c.chunk[..ckc], &mut c.symbuf);
            ckc = 0;
        }
        for step_i in 0..4usize {
            let ea = lut_a[((ra.buf >> sh_a) as usize) & 1023];
            let eb = lut_b[((rb.buf >> sh_b) as usize) & 1023];
            let ec = lut_c[((rc.buf >> sh_c) as usize) & 1023];
            if step_i == 3 {
                ra.refill(data);
                rb.refill(data);
                rc.refill(data);
            }
            let ca = (ea >> CNT_SH) as usize;
            let cb = (eb >> CNT_SH) as usize;
            let cc = (ec >> CNT_SH) as usize;
            if (ca != 0) & (cb != 0) & (cc != 0) {
                ra.skip_short_shl_low4(ea);
                rb.skip_short_shl_low4(eb);
                rc.skip_short_shl_low4(ec);
                let ia = cka & CHUNK_MASK;
                let ib = ckb & CHUNK_MASK;
                let ic = ckc & CHUNK_MASK;
                a.chunk[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                b.chunk[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                c.chunk[ic..ic + 4].copy_from_slice(&(ec >> SYM1).to_le_bytes());
                cka += ca;
                ckb += cb;
                ckc += cc;
                rema -= ca;
                remb -= cb;
                remc -= cc;
            } else {
                // Save registers and let single-step handler resolve the slow entry cleanly
                break 'outer;
            }
        }
    }

    a.r = ra;
    a.ck = cka;
    a.rem_syms = rema;
    b.r = rb;
    b.ck = ckb;
    b.rem_syms = remb;
    c.r = rc;
    c.ck = ckc;
    c.rem_syms = remc;
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn run_3lane_paired_bmi2(
    a: &mut LaneState,
    b: &mut LaneState,
    c: &mut LaneState,
    data: &[u8],
) {
    run_3lane_paired_inner(a, b, c, data);
}

/// Decode a list of candidate `(start_bit, level)` blocks using a rolling 2-lane interleaved engine
/// on 1 thread, keeping `results[i]` in candidate order.
pub fn decode_candidates_2lane(
    data: &[u8],
    cands: &[(u64, u32)],
    policy: BudgetPolicy,
    lane_a: &mut LaneState,
    lane_b: &mut LaneState,
) -> Vec<Option<ScannedBlockU8>> {
    let mut results: Vec<Option<ScannedBlockU8>> = (0..cands.len()).map(|_| None).collect();
    let mut next_cand = 0usize;
    let use_bmi2 = {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    };

    let load_next = |lane: &mut LaneState, next: &mut usize| -> bool {
        while *next < cands.len() {
            let idx = *next;
            *next += 1;
            let (bit, lvl) = cands[idx];
            if lane.load(data, idx, bit, lvl, policy) {
                return true;
            }
        }
        false
    };

    load_next(lane_a, &mut next_cand);
    load_next(lane_b, &mut next_cand);

    let safe_limit = data.len().saturating_sub(NEAR_EOF_BYTES);

    while lane_a.active && lane_b.active {
        if lane_a.r.pos > safe_limit {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane_a, data);
                }
            } else {
                lane_a.finish_solo_inner(data);
            }
            if let Some(res) = lane_a.take_result() {
                results[lane_a.cand_idx] = Some(res);
            }
            load_next(lane_a, &mut next_cand);
            continue;
        }
        if lane_b.r.pos > safe_limit {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane_b, data);
                }
            } else {
                lane_b.finish_solo_inner(data);
            }
            if let Some(res) = lane_b.take_result() {
                results[lane_b.cand_idx] = Some(res);
            }
            load_next(lane_b, &mut next_cand);
            continue;
        }

        if use_bmi2 {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                run_2lane_paired_bmi2(lane_a, lane_b, data);
            }
        } else {
            run_2lane_paired_inner(lane_a, lane_b, data);
        }

        if !lane_a.active {
            if let Some(res) = lane_a.take_result() {
                results[lane_a.cand_idx] = Some(res);
            }
            load_next(lane_a, &mut next_cand);
        }
        if !lane_b.active {
            if let Some(res) = lane_b.take_result() {
                results[lane_b.cand_idx] = Some(res);
            }
            load_next(lane_b, &mut next_cand);
        }
    }

    // Drain any remaining single active lane
    for lane in [lane_a, lane_b] {
        while lane.active {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane, data);
                }
            } else {
                lane.finish_solo_inner(data);
            }
            if let Some(res) = lane.take_result() {
                results[lane.cand_idx] = Some(res);
            }
            load_next(lane, &mut next_cand);
        }
    }

    results
}

/// Decode candidate blocks using a rolling 3-lane interleaved engine (`M5_budget8k_3L_paid`).
pub fn decode_candidates_3lane(
    data: &[u8],
    cands: &[(u64, u32)],
    policy: BudgetPolicy,
    lane_a: &mut LaneState,
    lane_b: &mut LaneState,
    lane_c: &mut LaneState,
) -> Vec<Option<ScannedBlockU8>> {
    let mut results: Vec<Option<ScannedBlockU8>> = (0..cands.len()).map(|_| None).collect();
    let mut next_cand = 0usize;
    let use_bmi2 = {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    };

    let load_next = |lane: &mut LaneState, next: &mut usize| -> bool {
        while *next < cands.len() {
            let idx = *next;
            *next += 1;
            let (bit, lvl) = cands[idx];
            if lane.load(data, idx, bit, lvl, policy) {
                return true;
            }
        }
        false
    };

    load_next(lane_a, &mut next_cand);
    load_next(lane_b, &mut next_cand);
    load_next(lane_c, &mut next_cand);
    let safe_limit = data.len().saturating_sub(48);

    // Step 1 slow symbol on a lane whose top lookup had c == 0
    let step_one_if_slow = |lane: &mut LaneState| {
        if !lane.active || lane.rem_syms == 0 {
            return;
        }
        let g = lane.cur_g;
        let meta = lane.tables.meta[g];
        let lut: &[u32; 1024] = (&lane.tables.arena[meta.off as usize..meta.off as usize + 1024])
            .try_into()
            .unwrap();
        if lane.r.live < 10 {
            lane.r.refill(data);
        }
        let e = lut[((lane.r.buf >> meta.shift as u32) as usize) & 1023];
        if (e >> CNT_SH) != 0 {
            return;
        }
        if lane.ck > CHUNK_STOP {
            lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
            lane.ck = 0;
        }
        let s = if (e & SYM256) != 0 {
            lane.r.skip_short(e & 63);
            Ok(256u16)
        } else if (e & SUB_PTR) != 0 {
            lane.tables.resolve_sub_inline(g, e, &mut lane.r, data)
        } else {
            let (res, after) = lane.tables.decode_entry_slow(g, e, lane.r, data);
            lane.r = after;
            res
        };
        match s {
            Ok(sym) if sym == meta.eob => {
                lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
                lane.ck = 0;
                if lane.r.overran(data) {
                    lane.failed = Some(ErrorKind::Truncated);
                } else {
                    lane.done = true;
                }
                lane.active = false;
            }
            Ok(sym) => {
                if sym > 255 {
                    lane.patches.push(lane.ck);
                }
                lane.chunk[lane.ck & CHUNK_MASK] = sym as u8;
                lane.ck += 1;
                lane.rem_syms -= 1;
            }
            Err(err) => {
                lane.failed = Some(err);
                lane.active = false;
            }
        }
    };

    while lane_a.active && lane_b.active && lane_c.active {
        let mut reloaded = false;
        for lane in [&mut *lane_a, &mut *lane_b, &mut *lane_c] {
            while lane.active && lane.rem_syms < BATCH_SYMS {
                lane.finish_run_tail_and_advance(data);
            }
            if lane.active && lane.r.pos > safe_limit {
                if use_bmi2 {
                    #[cfg(target_arch = "x86_64")]
                    unsafe {
                        finish_solo_bmi2(lane, data);
                    }
                } else {
                    lane.finish_solo_inner(data);
                }
            }
            if !lane.active {
                if let Some(res) = lane.take_result() {
                    results[lane.cand_idx] = Some(res);
                }
                load_next(lane, &mut next_cand);
                reloaded = true;
            }
        }
        if reloaded {
            continue;
        }
        if use_bmi2 {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                run_3lane_paired_bmi2(lane_a, lane_b, lane_c, data);
            }
        } else {
            run_3lane_paired_inner(lane_a, lane_b, lane_c, data);
        }
        // Resolve any slow symbol that paused the 3-lane fast loop
        step_one_if_slow(lane_a);
        step_one_if_slow(lane_b);
        step_one_if_slow(lane_c);
        for lane in [&mut *lane_a, &mut *lane_b, &mut *lane_c] {
            if !lane.active {
                if let Some(res) = lane.take_result() {
                    results[lane.cand_idx] = Some(res);
                }
                load_next(lane, &mut next_cand);
            }
        }
    }

    // Drain remaining 2 or 1 active lanes cleanly
    for lane in [lane_a, lane_b, lane_c] {
        while lane.active {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane, data);
                }
            } else {
                lane.finish_solo_inner(data);
            }
            if let Some(res) = lane.take_result() {
                results[lane.cand_idx] = Some(res);
            }
            load_next(lane, &mut next_cand);
        }
    }

    results
}

// ============================================================================
// Fully Paid Stream Scanner (Discovery + Speculative Multi-Lane Scan + Exact
// Bit-Chain Reconciliation + Exact Serial Malformed-Input Fallback)
// ============================================================================

pub struct PaidScanOutcome {
    pub blocks: Vec<ScannedBlockU8>,
    pub streams: usize,
    pub candidates_found: usize,
    pub false_positives_discarded: usize,
    pub fallback_used: bool,
}

fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    match data.get((bit / 8 - 4) as usize..(bit / 8) as usize)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

/// Fully paid stream scan with exact bit-chain reconciliation and exact serial `mibz2::Scanner`
/// fallback on any malformed input or stream-end discrepancy.
pub fn scan_stream_paid(
    data: &[u8],
    finder: FinderKind,
    lanes: usize,
    policy: BudgetPolicy,
) -> Result<PaidScanOutcome, Error> {
    let mut cand_bits = Vec::new();
    match finder {
        FinderKind::None | FinderKind::F4Scalar => finder::find_f4_scalar(data, &mut cand_bits),
        FinderKind::Avx2_5n => finder::find_avx2_5n(data, &mut cand_bits),
        FinderKind::Avx2_5n64b => finder::find_avx2_5n_64b(data, &mut cand_bits),
        FinderKind::Avx2_6n => finder::find_avx2_6n(data, &mut cand_bits),
        FinderKind::Avx2_6n64b => finder::find_avx2_6n_64b(data, &mut cand_bits),
    }
    let candidates_found = cand_bits.len();

    // Speculatively infer stream level from preceding `BZh[1-9]` headers (verified in reconciliation).
    let mut last_lvl = 9u32;
    let cands: Vec<(u64, u32)> = cand_bits
        .iter()
        .map(|&b| {
            if let Some(l) = header_level(data, b) {
                last_lvl = l;
            }
            (b, last_lvl)
        })
        .collect();

    let mut spec: Vec<Option<ScannedBlockU8>> = match lanes {
        1 => {
            let mut sc = SingleScratch::default();
            cands
                .iter()
                .map(|&(bit, lvl)| {
                    decode_block_u8(data, bit, lvl, policy, &mut sc, SymBuf::default()).ok()
                })
                .collect()
        }
        2 => {
            let mut la = LaneState::default();
            let mut lb = LaneState::default();
            decode_candidates_2lane(data, &cands, policy, &mut la, &mut lb)
        }
        3 => {
            let mut la = LaneState::default();
            let mut lb = LaneState::default();
            let mut lc = LaneState::default();
            decode_candidates_3lane(data, &cands, policy, &mut la, &mut lb, &mut lc)
        }
        _ => unreachable!(),
    };

    // Exact bit-chain reconciliation from bit 0
    match reconcile_chain(data, &cand_bits, &mut spec) {
        Ok((blocks, streams, fp_disc)) => Ok(PaidScanOutcome {
            blocks,
            streams,
            candidates_found,
            false_positives_discarded: fp_disc,
            fallback_used: false,
        }),
        Err(()) => {
            // Exact serial fallback via shipped `mibz2::stream::Scanner` -> 100% Error { kind, block, bit } parity!
            let mut scanner = Scanner::new(SliceSource(data));
            let mut blocks = Vec::new();
            let mut streams = 0usize;
            let mut last_stream = u64::MAX;
            let mut scratch_syms = Vec::new();
            loop {
                match scanner.next(scratch_syms)? {
                    Event::Done => break,
                    Event::Block {
                        bit,
                        end,
                        stream,
                        symbols,
                        ..
                    } => {
                        if stream != last_stream {
                            streams += 1;
                            last_stream = stream;
                        }
                        let mut sb = SymBuf {
                            bytes: Vec::with_capacity(symbols.syms.len()),
                            pos256: Vec::new(),
                            eob: symbols.eob,
                        };
                        for (i, &s) in symbols.syms.iter().enumerate() {
                            if s == symbols.eob {
                                break;
                            }
                            if s == 256 {
                                sb.pos256.push(i as u32);
                                sb.bytes.push(0);
                            } else {
                                sb.bytes.push(s as u8);
                            }
                        }
                        blocks.push(ScannedBlockU8 {
                            start_bit: bit,
                            end_bit: end,
                            crc: symbols.crc,
                            orig_ptr: symbols.orig_ptr,
                            seq_to_unseq: symbols.seq_to_unseq,
                            eob: symbols.eob,
                            max_len: symbols.max_len,
                            syms: sb,
                            active_tables: 0,
                            arena_used: 0,
                        });
                        scratch_syms = symbols.syms;
                    }
                }
            }
            Ok(PaidScanOutcome {
                blocks,
                streams,
                candidates_found,
                false_positives_discarded: 0,
                fallback_used: true,
            })
        }
    }
}

fn reconcile_chain(
    data: &[u8],
    cand_bits: &[u64],
    spec: &mut [Option<ScannedBlockU8>],
) -> Result<(Vec<ScannedBlockU8>, usize, usize), ()> {
    let len_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    let mut streams = 0usize;
    let mut out = Vec::with_capacity(cand_bits.len());
    let mut fp_disc = 0usize;
    let mut ci = 0usize;

    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && streams > 0 {
            // Count any trailing discarded false-positive candidates
            while ci < cand_bits.len() {
                if spec[ci].is_some() {
                    fp_disc += 1;
                }
                ci += 1;
            }
            return Ok((out, streams, fp_disc));
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(()),
        };
        streams += 1;
        bit += 32;
        let max_len = 100_000 * level as usize;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    // Verify 32-bit combined CRC fits in data (actual CRC match checked on decode)
                    if bit + 48 + 32 > len_bits {
                        return Err(());
                    }
                    bit = (bit + 48 + 32).div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    while ci < cand_bits.len() && cand_bits[ci] < bit {
                        fp_disc += 1;
                        ci += 1;
                    }
                    if ci >= cand_bits.len() || cand_bits[ci] != bit {
                        return Err(());
                    }
                    let mut blk = spec[ci].take().ok_or(())?;
                    ci += 1;
                    if blk.orig_ptr as usize > 10 + max_len {
                        return Err(());
                    }
                    blk.max_len = max_len;
                    bit = blk.end_bit;
                    out.push(blk);
                }
                _ => return Err(()),
            }
        }
    }
}

/// Lightweight per-candidate receipt for zero-allocation recycled-buffer streaming benchmarks
/// (still charges full symbol staging into recycled `SymBuf` + checksum fold + bit-chain check).
#[derive(Clone, Copy, Default)]
pub struct BlockReceipt {
    pub valid: bool,
    pub start_bit: u64,
    pub end_bit: u64,
    pub orig_ptr: u32,
    pub crc: u32,
    pub n_syms: usize,
    pub fold: u64,
}

#[inline(always)]
fn fold_symbuf(sb: &SymBuf) -> u64 {
    let mut h = (sb.bytes.len() as u64) ^ ((sb.eob as u64) << 32) ^ ((sb.pos256.len() as u64) << 48);
    if !sb.bytes.is_empty() {
        h ^= (sb.bytes[0] as u64) | ((sb.bytes[sb.bytes.len() - 1] as u64) << 8);
    }
    h
}

/// Recycled-buffer 2-lane scan: reuses `lane_a.symbuf` and `lane_b.symbuf` across all blocks
/// (identical memory lifecycle to recycled single-lane `S0`/`S1`).
pub fn scan_cands_2lane_recycled(
    data: &[u8],
    cands: &[(u64, u32)],
    policy: BudgetPolicy,
    lane_a: &mut LaneState,
    lane_b: &mut LaneState,
    receipts: &mut Vec<BlockReceipt>,
) {
    receipts.clear();
    receipts.resize(cands.len(), BlockReceipt::default());
    let mut next_cand = 0usize;
    let use_bmi2 = {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    };

    let load_next = |lane: &mut LaneState, next: &mut usize| -> bool {
        while *next < cands.len() {
            let idx = *next;
            *next += 1;
            let (bit, lvl) = cands[idx];
            if lane.load(data, idx, bit, lvl, policy) {
                return true;
            }
        }
        false
    };

    let record_done = |lane: &mut LaneState, receipts: &mut [BlockReceipt]| {
        if lane.done {
            if let Some(hdr) = lane.hdr.as_ref() {
                receipts[lane.cand_idx] = BlockReceipt {
                    valid: true,
                    start_bit: hdr.start_bit,
                    end_bit: lane.r.bit_pos(),
                    orig_ptr: hdr.orig_ptr,
                    crc: hdr.crc,
                    n_syms: lane.symbuf.bytes.len() + 1,
                    fold: fold_symbuf(&lane.symbuf),
                };
            }
            lane.done = false;
        }
    };

    load_next(lane_a, &mut next_cand);
    load_next(lane_b, &mut next_cand);
    let safe_limit = data.len().saturating_sub(NEAR_EOF_BYTES);

    while lane_a.active && lane_b.active {
        if lane_a.r.pos > safe_limit {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane_a, data);
                }
            } else {
                lane_a.finish_solo_inner(data);
            }
            record_done(lane_a, receipts);
            load_next(lane_a, &mut next_cand);
            continue;
        }
        if lane_b.r.pos > safe_limit {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane_b, data);
                }
            } else {
                lane_b.finish_solo_inner(data);
            }
            record_done(lane_b, receipts);
            load_next(lane_b, &mut next_cand);
            continue;
        }
        if use_bmi2 {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                run_2lane_paired_bmi2(lane_a, lane_b, data);
            }
        } else {
            run_2lane_paired_inner(lane_a, lane_b, data);
        }
        if !lane_a.active {
            record_done(lane_a, receipts);
            load_next(lane_a, &mut next_cand);
        }
        if !lane_b.active {
            record_done(lane_b, receipts);
            load_next(lane_b, &mut next_cand);
        }
    }

    for lane in [lane_a, lane_b] {
        while lane.active {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane, data);
                }
            } else {
                lane.finish_solo_inner(data);
            }
            record_done(lane, receipts);
            load_next(lane, &mut next_cand);
        }
    }
}

/// Recycled-buffer 3-lane scan.
pub fn scan_cands_3lane_recycled(
    data: &[u8],
    cands: &[(u64, u32)],
    policy: BudgetPolicy,
    lane_a: &mut LaneState,
    lane_b: &mut LaneState,
    lane_c: &mut LaneState,
    receipts: &mut Vec<BlockReceipt>,
) {
    receipts.clear();
    receipts.resize(cands.len(), BlockReceipt::default());
    let mut next_cand = 0usize;
    let use_bmi2 = {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            false
        }
    };

    let load_next = |lane: &mut LaneState, next: &mut usize| -> bool {
        while *next < cands.len() {
            let idx = *next;
            *next += 1;
            let (bit, lvl) = cands[idx];
            if lane.load(data, idx, bit, lvl, policy) {
                return true;
            }
        }
        false
    };

    let record_done = |lane: &mut LaneState, receipts: &mut [BlockReceipt]| {
        if lane.done {
            if let Some(hdr) = lane.hdr.as_ref() {
                receipts[lane.cand_idx] = BlockReceipt {
                    valid: true,
                    start_bit: hdr.start_bit,
                    end_bit: lane.r.bit_pos(),
                    orig_ptr: hdr.orig_ptr,
                    crc: hdr.crc,
                    n_syms: lane.symbuf.bytes.len() + 1,
                    fold: fold_symbuf(&lane.symbuf),
                };
            }
            lane.done = false;
        }
    };

    load_next(lane_a, &mut next_cand);
    load_next(lane_b, &mut next_cand);
    load_next(lane_c, &mut next_cand);
    let safe_limit = data.len().saturating_sub(48);

    let step_one_if_slow = |lane: &mut LaneState| {
        if !lane.active || lane.rem_syms == 0 {
            return;
        }
        let g = lane.cur_g;
        let meta = lane.tables.meta[g];
        let lut: &[u32; 1024] = (&lane.tables.arena[meta.off as usize..meta.off as usize + 1024])
            .try_into()
            .unwrap();
        if lane.r.live < 10 {
            lane.r.refill(data);
        }
        let e = lut[((lane.r.buf >> meta.shift as u32) as usize) & 1023];
        if (e >> CNT_SH) != 0 {
            return;
        }
        if lane.ck > CHUNK_STOP {
            lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
            lane.ck = 0;
        }
        let s = if (e & SYM256) != 0 {
            lane.r.skip_short(e & 63);
            Ok(256u16)
        } else if (e & SUB_PTR) != 0 {
            lane.tables.resolve_sub_inline(g, e, &mut lane.r, data)
        } else {
            let (res, after) = lane.tables.decode_entry_slow(g, e, lane.r, data);
            lane.r = after;
            res
        };
        match s {
            Ok(sym) if sym == meta.eob => {
                lane.patches.flush_u8(&lane.chunk[..lane.ck], &mut lane.symbuf);
                lane.ck = 0;
                if lane.r.overran(data) {
                    lane.failed = Some(ErrorKind::Truncated);
                } else {
                    lane.done = true;
                }
                lane.active = false;
            }
            Ok(sym) => {
                if sym > 255 {
                    lane.patches.push(lane.ck);
                }
                lane.chunk[lane.ck & CHUNK_MASK] = sym as u8;
                lane.ck += 1;
                lane.rem_syms -= 1;
            }
            Err(err) => {
                lane.failed = Some(err);
                lane.active = false;
            }
        }
    };

    while lane_a.active && lane_b.active && lane_c.active {
        let mut reloaded = false;
        for lane in [&mut *lane_a, &mut *lane_b, &mut *lane_c] {
            while lane.active && lane.rem_syms < BATCH_SYMS {
                lane.finish_run_tail_and_advance(data);
            }
            if lane.active && lane.r.pos > safe_limit {
                if use_bmi2 {
                    #[cfg(target_arch = "x86_64")]
                    unsafe {
                        finish_solo_bmi2(lane, data);
                    }
                } else {
                    lane.finish_solo_inner(data);
                }
            }
            if !lane.active {
                record_done(lane, receipts);
                load_next(lane, &mut next_cand);
                reloaded = true;
            }
        }
        if reloaded {
            continue;
        }
        if use_bmi2 {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                run_3lane_paired_bmi2(lane_a, lane_b, lane_c, data);
            }
        } else {
            run_3lane_paired_inner(lane_a, lane_b, lane_c, data);
        }
        step_one_if_slow(lane_a);
        step_one_if_slow(lane_b);
        step_one_if_slow(lane_c);
        for lane in [&mut *lane_a, &mut *lane_b, &mut *lane_c] {
            if !lane.active {
                record_done(lane, receipts);
                load_next(lane, &mut next_cand);
            }
        }
    }

    for lane in [lane_a, lane_b, lane_c] {
        while lane.active {
            if use_bmi2 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    finish_solo_bmi2(lane, data);
                }
            } else {
                lane.finish_solo_inner(data);
            }
            record_done(lane, receipts);
            load_next(lane, &mut next_cand);
        }
    }
}

/// Reconcile lightweight receipts across a full compressed stream (charging exact bit-chain validation).
pub fn reconcile_receipts(
    data: &[u8],
    cand_bits: &[u64],
    receipts: &[BlockReceipt],
) -> Result<(usize, usize, u64), ()> {
    let len_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    let mut streams = 0usize;
    let mut blocks = 0usize;
    let mut syms_total = 0usize;
    let mut fold_acc = 0u64;
    let mut ci = 0usize;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && streams > 0 {
            return Ok((blocks, syms_total, fold_acc));
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(()),
        };
        streams += 1;
        bit += 32;
        let max_len = 100_000 * level as usize;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    if bit + 48 + 32 > len_bits {
                        return Err(());
                    }
                    bit = (bit + 48 + 32).div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    while ci < cand_bits.len() && cand_bits[ci] < bit {
                        ci += 1;
                    }
                    if ci >= cand_bits.len() || cand_bits[ci] != bit {
                        return Err(());
                    }
                    let r = receipts[ci];
                    ci += 1;
                    if !r.valid || r.orig_ptr as usize > 10 + max_len {
                        return Err(());
                    }
                    bit = r.end_bit;
                    blocks += 1;
                    syms_total += r.n_syms;
                    fold_acc ^= r.fold.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                }
                _ => return Err(()),
            }
        }
    }
}

/// Build `(bit, level)` candidate list from discovered `cand_bits`.
pub fn assign_cand_levels(data: &[u8], cand_bits: &[u64], out: &mut Vec<(u64, u32)>) {
    out.clear();
    let mut last_lvl = 9u32;
    for &b in cand_bits {
        if let Some(l) = header_level(data, b) {
            last_lvl = l;
        }
        out.push((b, last_lvl));
    }
}

