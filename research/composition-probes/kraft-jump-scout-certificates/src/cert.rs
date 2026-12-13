#![forbid(unsafe_code)]
//! Header-Only Kraft-Expected-Length Jump-Scout (`JumpScout`) and Pre-Parsed Work Certificates (`BlockCert`).
//!
//! For each bzip2 block starting at `start_bit`, `parse_block_header` parses the block header
//! ONCE (CRC, orig_ptr, in_use, n_groups, n_sel, coalesced selector runs, and delta-coded
//! Huffman code lengths), simultaneously computing the exact Q20 fixed-point Kraft expected
//! payload length:
//!   `E_kraft = (sum_g (50 * c_g * H_20(g)) - 25 * H_20(last_g)) >> 20`
//!   where `H_20(g) = sum_{s=0..alpha} (len[g][s] << (20 - len[g][s]))`.
//!
//! `JumpScout` then locates the next block/stream boundary using a bidirectional expanding
//! outward `F4` probe around `payload_bit + round(E_kraft * cal_ratio)` with cheap header
//! pre-validation and a scan-budget guard, publishing a compact `BlockCert` (~3 KiB vs
//! ~116 KiB `Vec<u16>`) so workers skip header re-parsing and eliminate `Vec<u16>` handover.

use crate::bits_local::Reg;
use crate::finder::{find_magics_in_bit_range, read48, MagicHit, MagicKind};
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

pub const MAX_GROUPS: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_ALPHA: usize = 258;
pub const GROUP: usize = 50;
pub const RUNT_SEL_THRESHOLD: usize = 64;

/// Fixed-point Q20 Kraft entropy contribution `l * 2^(20 - l)` for code lengths `0..=20`.
const fn build_kraft_q20() -> [u64; 21] {
    let mut t = [0u64; 21];
    let mut l = 1usize;
    while l <= 20 {
        t[l] = (l as u64) << (20 - l);
        l += 1;
    }
    t
}

static KRAFT_Q20: [u64; 21] = build_kraft_q20();

const LOW_MASK: [u64; MAX_GROUPS] = [0, 0xff, 0xffff, 0xff_ffff, 0xffff_ffff, 0xff_ffff_ffff];

#[inline(always)]
fn mtf_take(mtf: &mut u64, j: usize) -> u8 {
    let v = (*mtf >> (j * 8)) & 0xff;
    let lm = LOW_MASK[j];
    *mtf = (*mtf & !((lm << 8) | 0xff)) | ((*mtf & lm) << 8) | v;
    v as u8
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
fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut Vec<(u8, u16)>,
    group_counts: &mut [u32; MAX_GROUPS],
) -> Result<(u8, usize), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut used = 0u8;
    let mut last_g = 0usize;
    runs.clear();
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
            runs.push((g, run as u16));
            group_counts[g as usize] += run as u32;
            used |= 1u8 << g;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs.push((g, run as u16));
        group_counts[g as usize] += run as u32;
        used |= 1u8 << g;
        last_g = g as usize;
        return Ok((used, last_g));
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
            last_g = v as usize;
            cur = match cur {
                Some((g, n)) if g == v => Some((g, n + 1)),
                Some((g, n)) => {
                    runs.push((g, n as u16));
                    group_counts[g as usize] += n as u32;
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
        runs.push((g, n as u16));
        group_counts[g as usize] += n as u32;
        last_g = g as usize;
    }
    Ok((used, last_g))
}

#[inline(always)]
fn read_lengths_and_kraft(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<u64, ErrorKind> {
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
    let mut h20 = 0u64;
    for &l in lens.iter() {
        h20 += KRAFT_Q20[l as usize];
    }
    Ok(h20)
}

/// Compact pre-parsed block work certificate published by `JumpScout`.
#[derive(Clone, Debug)]
pub struct BlockCert {
    pub start_bit: u64,
    pub payload_bit: u64,
    pub pred_end_bit: u64,
    pub level: u32,
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub alpha: u16,
    pub eob: u16,
    pub n_groups: u8,
    pub used_groups: u8,
    pub n_sel: u16,
    pub runs: Vec<(u8, u16)>,
    /// Packed code lengths for groups `0..n_groups`, each of length `alpha` (`len == n_groups * alpha`).
    pub lens: Vec<u8>,
    pub e_kraft_bits: u64,
    pub header_bytes: usize,
}

impl BlockCert {
    /// Exact logical handover footprint of this certificate in bytes (header metadata + runs + lens).
    #[inline]
    pub fn handover_bytes(&self) -> usize {
        320 + self.runs.len() * std::mem::size_of::<(u8, u16)>() + self.lens.len()
    }

    #[inline]
    pub fn is_runt(&self) -> bool {
        (self.n_sel as usize) < RUNT_SEL_THRESHOLD
    }
}

#[derive(Clone, Debug)]
pub enum ParsedHeader {
    Block(BlockCert),
    End {
        start_bit: u64,
        end_bit: u64,
        combined_crc: u32,
    },
}

/// Parse ONLY the header (and compute Q20 Kraft expected payload length) at `start_bit`.
pub fn parse_block_header(
    data: &[u8],
    start_bit: u64,
    level: u32,
) -> Result<ParsedHeader, ErrorKind> {
    let mut r = Reg::at(data, start_bit);
    let magic = ((r.bits(data, 24) as u64) << 24) | (r.bits(data, 24) as u64);
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    if magic == END_MAGIC {
        let combined_crc = r.bits(data, 32);
        if r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        return Ok(ParsedHeader::End {
            start_bit,
            end_bit: r.bit_pos(),
            combined_crc,
        });
    }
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
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        return Err(ErrorKind::BadSelectors);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }

    let mut runs = Vec::with_capacity((n_sel / 2).clamp(8, 1024));
    let mut group_counts = [0u32; MAX_GROUPS];
    let (used_groups, last_g) = read_selectors(
        &mut r,
        data,
        n_groups,
        n_sel,
        &mut runs,
        &mut group_counts,
    )?;

    let mut lens = vec![0u8; n_groups * alpha];
    let mut kraft_q20 = [0u64; MAX_GROUPS];
    for g in 0..n_groups {
        let slice = &mut lens[g * alpha..(g + 1) * alpha];
        kraft_q20[g] = read_lengths_and_kraft(&mut r, data, slice)?;
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }

    let payload_bit = r.bit_pos();
    let mut sum_q20: u128 = 0;
    for g in 0..n_groups {
        sum_q20 += (group_counts[g] as u128) * (GROUP as u128) * (kraft_q20[g] as u128);
    }
    let last_half = ((GROUP / 2) as u128) * (kraft_q20[last_g] as u128);
    let e_kraft_bits = ((sum_q20.saturating_sub(last_half) + (1u128 << 19)) >> 20) as u64;
    let header_bytes = ((payload_bit - start_bit + 7) / 8) as usize;

    Ok(ParsedHeader::Block(BlockCert {
        start_bit,
        payload_bit,
        pred_end_bit: payload_bit + e_kraft_bits,
        level,
        crc,
        orig_ptr,
        seq_to_unseq,
        alpha: alpha as u16,
        eob: (alpha - 1) as u16,
        n_groups: n_groups as u8,
        used_groups,
        n_sel: n_sel.min(u16::MAX as usize) as u16,
        runs,
        lens,
        e_kraft_bits,
        header_bytes,
    }))
}

/// Fast ~30 ns plausibility pre-filter on a candidate magic hit before accepting it as the next boundary.
#[inline]
pub fn quick_hit_plausible(data: &[u8], hit: MagicHit, level: u32) -> bool {
    let total_bits = (data.len() as u64) * 8;
    match hit.kind {
        MagicKind::End => {
            if hit.bit + 80 > total_bits {
                return false;
            }
            let next_byte = (hit.bit + 80).div_ceil(8) as usize;
            if next_byte == data.len() {
                return true;
            }
            matches!(
                data.get(next_byte..next_byte + 4),
                Some([b'B', b'Z', b'h', b'1'..=b'9'])
            )
        }
        MagicKind::Block => {
            // Need at least magic(48) + crc(32) + rand(1) + orig_ptr(24) + in_use16(16) + 16 + 3 + 15 = 155 bits.
            if hit.bit + 155 > total_bits {
                return false;
            }
            let mut r = Reg::at(data, hit.bit + 48);
            let _crc = r.bits(data, 32);
            if r.bit(data) {
                return false; // randomised
            }
            let orig_ptr = r.bits(data, 24) as usize;
            if orig_ptr > 10 + 100_000 * level as usize {
                return false;
            }
            let in_use16 = r.bits(data, 16) as u16;
            if in_use16 == 0 {
                return false;
            }
            let n_groups_16 = in_use16.count_ones();
            // Skip the in_use bitmaps quickly (check at least one bit set in first group).
            let mut any_sym = false;
            for _ in 0..n_groups_16 {
                if r.bits(data, 16) != 0 {
                    any_sym = true;
                }
            }
            if !any_sym || r.overran(data) {
                return false;
            }
            let n_groups = r.bits(data, 3) as usize;
            if !(2..=MAX_GROUPS).contains(&n_groups) {
                return false;
            }
            let n_sel = r.bits(data, 15) as usize;
            if n_sel < 1 || r.overran(data) {
                return false;
            }
            // Check up to 4 initial selectors are valid unary codes (< n_groups).
            let check_sels = n_sel.min(4);
            for _ in 0..check_sels {
                if r.live < 8 {
                    r.refill(data);
                }
                let j = (!r.buf).leading_zeros() as usize;
                if j >= n_groups {
                    return false;
                }
                r.skip_short((j + 1) as u32);
            }
            !r.overran(data)
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScoutStats {
    pub blocks_scouted: u64,
    pub streams_scouted: u64,
    pub probe_bytes_scanned: u64,
    pub probe_cache_lines: u64,
    pub header_bytes_parsed: u64,
    pub first_shell_hits: u64,
    pub guard_fallbacks: u64,
    pub false_hits_prefiltered: u64,
}

#[derive(Clone, Debug)]
pub enum ScoutOutput {
    Block {
        cert: BlockCert,
        next_hit: Option<MagicHit>,
    },
    StreamEnd {
        start_bit: u64,
        end_bit: u64,
        combined_crc: u32,
        next_stream: Option<(u64, u32)>,
    },
    Error(ErrorKind),
}

/// Stateful Header-Only Kraft Jump-Scout cursor.
pub struct JumpScout {
    pub calibrated: bool,
    pub use_budget_guard: bool,
    /// Online EMA of `actual_payload_bits / e_kraft_bits` on large blocks (`cal_ratio_q16`, 65536 = 1.0).
    cal_ratio_q16: u64,
    pub stats: ScoutStats,
    hits_buf: Vec<MagicHit>,
}

impl JumpScout {
    pub fn new(calibrated: bool, use_budget_guard: bool) -> Self {
        Self {
            calibrated,
            use_budget_guard,
            cal_ratio_q16: 65536,
            stats: ScoutStats::default(),
            hits_buf: Vec::with_capacity(16),
        }
    }

    pub fn reset_calibration(&mut self) {
        self.cal_ratio_q16 = 65536;
    }

    /// Observe an actual confirmed payload bit length for a large block to update calibration.
    #[inline]
    pub fn observe_actual(&mut self, e_kraft_bits: u64, actual_payload_bits: u64, is_large: bool) {
        if !self.calibrated || !is_large || e_kraft_bits < 1024 || actual_payload_bits < 1024 {
            return;
        }
        let ratio = ((actual_payload_bits as u128) << 16) / (e_kraft_bits as u128);
        let clamped = ratio.clamp(32768, 98304) as u64; // [0.5, 1.5]
        // Smooth EMA: 0.75 * old + 0.25 * new
        self.cal_ratio_q16 = (self.cal_ratio_q16 * 3 + clamped) >> 2;
    }

    /// Parse the item at `cur_bit` and (if it is a block) locate the next plausible magic via
    /// Kraft-predicted bidirectional outward `F4` probing.
    pub fn scout_at(&mut self, data: &[u8], cur_bit: u64, level: u32) -> ScoutOutput {
        let parsed = match parse_block_header(data, cur_bit, level) {
            Ok(p) => p,
            Err(k) => return ScoutOutput::Error(k),
        };
        match parsed {
            ParsedHeader::End {
                start_bit,
                end_bit,
                combined_crc,
            } => {
                self.stats.streams_scouted += 1;
                let next_byte = end_bit.div_ceil(8) as usize;
                let next_stream = if next_byte >= data.len() {
                    None
                } else if let Some(&[b'B', b'Z', b'h', l @ b'1'..=b'9']) =
                    data.get(next_byte..next_byte + 4)
                {
                    Some(((next_byte as u64 + 4) * 8, (l - b'0') as u32))
                } else {
                    None
                };
                ScoutOutput::StreamEnd {
                    start_bit,
                    end_bit,
                    combined_crc,
                    next_stream,
                }
            }
            ParsedHeader::Block(mut cert) => {
                self.stats.blocks_scouted += 1;
                self.stats.header_bytes_parsed += cert.header_bytes as u64;
                let next_hit = self.locate_next_magic(data, &cert);
                if let Some(h) = next_hit {
                    cert.pred_end_bit = h.bit;
                    if h.bit > cert.payload_bit {
                        self.observe_actual(
                            cert.e_kraft_bits,
                            h.bit - cert.payload_bit,
                            !cert.is_runt(),
                        );
                    }
                }
                ScoutOutput::Block { cert, next_hit }
            }
        }
    }

    /// Bidirectional expanding outward `F4` probe around `payload_bit + E_kraft * cal_ratio`,
    /// with non-overlapping shells, cheap header pre-filtering, and a scan-budget guard.
    fn locate_next_magic(&mut self, data: &[u8], cert: &BlockCert) -> Option<MagicHit> {
        let total_bits = (data.len() as u64).saturating_mul(8);
        if cert.payload_bit + 48 > total_bits {
            return None;
        }
        let min_search = cert.payload_bit;
        let max_search = total_bits - 48;

        let pred_payload = if self.calibrated {
            (((cert.e_kraft_bits as u128) * (self.cal_ratio_q16 as u128)) >> 16) as u64
        } else {
            cert.e_kraft_bits
        };
        let center = cert
            .payload_bit
            .saturating_add(pred_payload)
            .clamp(min_search, max_search);

        // Initial half-width: ~3.1% of predicted payload, clamped to [256 B, 2 KiB] in bits.
        // On Wikidata large blocks (~50 KiB), this is ~1.5 KiB each side (~3 KiB total) -> hits shell 0 ~90% of the time.
        let init_radius = (pred_payload / 32).clamp(2048, 16384);
        let mut lo = center.saturating_sub(init_radius).max(min_search);
        let mut hi = center.saturating_add(init_radius).min(max_search);

        // Shell 0: [lo, hi]
        self.hits_buf.clear();
        let (b0, l0) = find_magics_in_bit_range(data, lo, hi, &mut self.hits_buf);
        self.stats.probe_bytes_scanned += b0 as u64;
        self.stats.probe_cache_lines += l0 as u64;
        if let Some(best) = self.pick_plausible(data, cert.level) {
            self.stats.first_shell_hits += 1;
            return Some(best);
        }

        // Budget guard: if predicted block is large (>= 4 KiB) and outward scanning crosses 25% of
        // predicted payload without a hit, switch cleanly to sequential forward F4 from `min_search`
        // (skipping the already-scanned `[lo, hi]` interval) so worst-case scan never exceeds 1x F4.
        let budget_bytes = if self.use_budget_guard && pred_payload >= 32768 {
            ((pred_payload / 8) / 4).max(4096) as usize
        } else {
            usize::MAX
        };
        let mut block_scanned = b0;
        let mut radius = init_radius;

        while lo > min_search || hi < max_search {
            if block_scanned >= budget_bytes {
                self.stats.guard_fallbacks += 1;
                // Forward scan `[min_search, lo - 1]` first, then `[hi + 1, max_search]`.
                if min_search < lo {
                    if let Some(hit) = self.forward_chunked_scan(data, min_search, lo - 1, cert.level)
                    {
                        return Some(hit);
                    }
                }
                if hi < max_search {
                    if let Some(hit) = self.forward_chunked_scan(data, hi + 1, max_search, cert.level)
                    {
                        return Some(hit);
                    }
                }
                return None;
            }

            radius = radius.saturating_mul(2);
            let new_lo = lo.saturating_sub(radius).max(min_search);
            let new_hi = hi.saturating_add(radius).min(max_search);

            // Search left shell [new_lo, lo - 1] first (so earlier true boundary wins if both shells hit).
            if new_lo < lo {
                self.hits_buf.clear();
                let (b, l) = find_magics_in_bit_range(data, new_lo, lo - 1, &mut self.hits_buf);
                self.stats.probe_bytes_scanned += b as u64;
                self.stats.probe_cache_lines += l as u64;
                block_scanned += b;
                if let Some(best) = self.pick_plausible(data, cert.level) {
                    return Some(best);
                }
            }
            // Search right shell [hi + 1, new_hi].
            if new_hi > hi {
                self.hits_buf.clear();
                let (b, l) = find_magics_in_bit_range(data, hi + 1, new_hi, &mut self.hits_buf);
                self.stats.probe_bytes_scanned += b as u64;
                self.stats.probe_cache_lines += l as u64;
                block_scanned += b;
                if let Some(best) = self.pick_plausible(data, cert.level) {
                    return Some(best);
                }
            }
            lo = new_lo;
            hi = new_hi;
        }
        None
    }

    fn forward_chunked_scan(
        &mut self,
        data: &[u8],
        start_bit: u64,
        end_bit: u64,
        level: u32,
    ) -> Option<MagicHit> {
        const STEP_BITS: u64 = 16384 * 8; // 16 KiB steps so we stop immediately on first plausible hit
        let mut cur = start_bit;
        while cur <= end_bit {
            let stop = cur.saturating_add(STEP_BITS - 1).min(end_bit);
            self.hits_buf.clear();
            let (b, l) = find_magics_in_bit_range(data, cur, stop, &mut self.hits_buf);
            self.stats.probe_bytes_scanned += b as u64;
            self.stats.probe_cache_lines += l as u64;
            if let Some(best) = self.pick_plausible(data, level) {
                return Some(best);
            }
            cur = stop.saturating_add(1);
        }
        None
    }

    fn pick_plausible(&mut self, data: &[u8], level: u32) -> Option<MagicHit> {
        for &h in &self.hits_buf {
            if quick_hit_plausible(data, h, level) {
                return Some(h);
            }
            self.stats.false_hits_prefiltered += 1;
        }
        None
    }
}

/// Read the 4-byte stream header `BZh[1-9]` at byte offset `byte_off`.
#[inline]
pub fn read_stream_header(data: &[u8], byte_off: usize) -> Option<u32> {
    match data.get(byte_off..byte_off + 4) {
        Some(&[b'B', b'Z', b'h', l @ b'1'..=b'9']) => Some((l - b'0') as u32),
        _ => None,
    }
}

/// Check if `bit` holds `BLOCK_MAGIC` or `END_MAGIC`.
#[inline]
pub fn magic_at(data: &[u8], bit: u64) -> Option<MagicKind> {
    match read48(data, bit)? {
        BLOCK_MAGIC => Some(MagicKind::Block),
        END_MAGIC => Some(MagicKind::End),
        _ => None,
    }
}
