#![forbid(unsafe_code)]
//! M1: Exact associative Equivariant MTF+RLE2 Monoid (`EquivPacket`) and zero-relabel
//! prefix reconciliation (`reconcile_packets`), 100% safe Rust (`#![forbid(unsafe_code)]`).
//!
//! Each interior packet of symbols (excluding EOB) is processed independently starting
//! from the identity MTF permutation `id = [0, 1, ..., 255]`, without knowing the
//! incoming permutation `pi_in` or incoming pending `RUNA`/`RUNB` state.
//!
//! Exactness invariants:
//! - Leading and trailing `RUNA`/`RUNB` digits form an exact associative monoid
//!   `(digits, val)` with `combine((d1, v1), (d2, v2)) = (d1 + d2, v1 + (v2 << d1))`
//!   and `ErrorKind::RunTooLong` iff `d1 + d2 >= 22` (`MAX_RUN_WEIGHT = 2^21`).
//! - `max_touched` bounds the active support of `exit_perm` and `slot_counts`:
//!   for all `r >= max_touched`, `exit_perm[r] == r` and `slot_counts[r] == 0`.
//! - Folding `seq_to_unseq` into `pi_0` makes `packet_pi[k][slot]` map local slot
//!   indices directly to final unsequenced BWT bytes in `0..=255`.

use mibz2::ErrorKind;

/// Compact 1 B/sym packet emitted by the Huffman scanner (zero `Vec<u16>` widening).
/// Literal symbol `256` (`alpha == 258` only) is stored as `0` in `bytes` with its
/// local offset recorded in sorted `pos256`.
#[derive(Clone, Debug, Default)]
pub struct SymPacket {
    pub bytes: Vec<u8>,
    pub pos256: Vec<u32>,
}

impl SymPacket {
    pub fn from_u16_slice(syms: &[u16]) -> Self {
        let mut bytes = Vec::with_capacity(syms.len());
        let mut pos256 = Vec::new();
        for (i, &s) in syms.iter().enumerate() {
            if s > 255 {
                bytes.push(0);
                pos256.push(i as u32);
            } else {
                bytes.push(s as u8);
            }
        }
        Self { bytes, pos256 }
    }

    pub fn byte_footprint(&self) -> usize {
        self.bytes.len() + self.pos256.len() * 4
    }
}

/// Output of equivariant MTF+RLE2 over one interior packet, starting from identity `id`.
#[derive(Clone, Debug)]
pub struct EquivPacket {
    /// Leading `RUNA`/`RUNB` digits before the first literal (or all symbols if `all_runs`).
    pub lead_digits: u8,
    pub lead_val: u32,
    /// True iff this packet contained zero literals (`exit_perm = id`, `runs` empty).
    pub all_runs: bool,
    /// Trailing `RUNA`/`RUNB` digits after the last literal (0 if `all_runs`).
    pub trail_digits: u8,
    pub trail_val: u32,
    /// Interior runs in local slot coordinates: packed `(slot as u32) << 24 | width`.
    /// Covers all literals in the packet (including the last literal with base width 1;
    /// `trail_val` is kept separately so it can combine associatively with the next packet's `lead_val`).
    pub runs: Vec<u32>,
    /// Exact local BWT row count per local slot `s < max_touched` across `runs`.
    pub slot_counts: [u32; 256],
    /// Sum of widths in `runs` (excludes `lead_val` and `trail_val`).
    pub local_rows: usize,
    /// Exit MTF permutation: `exit_perm[r] = initial_slot` now at rank `r`.
    /// Identity for all `r >= max_touched`.
    pub exit_perm: [u8; 256],
    /// Strict upper bound (`1..=256`) on touched slots/ranks in this packet.
    pub max_touched: usize,
    /// Total input symbols consumed.
    pub sym_count: usize,
}

impl Default for EquivPacket {
    fn default() -> Self {
        Self {
            lead_digits: 0,
            lead_val: 0,
            all_runs: true,
            trail_digits: 0,
            trail_val: 0,
            runs: Vec::new(),
            slot_counts: [0; 256],
            local_rows: 0,
            exit_perm: std::array::from_fn(|i| i as u8),
            max_touched: 1,
            sym_count: 0,
        }
    }
}

impl EquivPacket {
    pub fn reset(&mut self) {
        self.lead_digits = 0;
        self.lead_val = 0;
        self.all_runs = true;
        self.trail_digits = 0;
        self.trail_val = 0;
        self.runs.clear();
        for c in &mut self.slot_counts[..self.max_touched] {
            *c = 0;
        }
        self.local_rows = 0;
        for (i, p) in self.exit_perm[..self.max_touched].iter_mut().enumerate() {
            *p = i as u8;
        }
        self.max_touched = 1;
        self.sym_count = 0;
    }

    /// Logical memory footprint of this packet's retained representation in bytes.
    pub fn footprint_bytes(&self) -> usize {
        self.runs.len() * 4 + self.max_touched * 5 + 32
    }
}

/// Low-byte masks for register-resident MTF on 8-byte lanes (`f0`, `f1`).
const LOW_MASK8: [u64; 8] = [
    0x0000_0000_0000_0000,
    0x0000_0000_0000_00ff,
    0x0000_0000_0000_ffff,
    0x0000_0000_00ff_ffff,
    0x0000_0000_ffff_ffff,
    0x0000_00ff_ffff_ffff,
    0x0000_ffff_ffff_ffff,
    0x00ff_ffff_ffff_ffff,
];

/// Fast `#![forbid(unsafe_code)]` register-resident MTF list (`f0: 0..8`, `f1: 8..16`, `tail: 16..256`).
struct RegMtf {
    f0: u64,
    f1: u64,
    tail: [u8; 240],
    max_touched: usize,
}

impl RegMtf {
    #[inline(always)]
    fn new() -> Self {
        Self {
            f0: 0x0706_0504_0302_0100,
            f1: 0x0f0e_0d0c_0b0a_0908,
            tail: std::array::from_fn(|i| (i + 16) as u8),
            max_touched: 1,
        }
    }

    /// Move index `nn` (`1..=255`) to front and return its initial-slot label.
    #[inline(always)]
    fn move_to_front(&mut self, nn: usize) -> u8 {
        if nn >= self.max_touched {
            self.max_touched = nn + 1;
        }
        if nn < 8 {
            let sh = (nn * 8) as u32;
            let v = (self.f0 >> sh) & 0xff;
            let lm = LOW_MASK8[nn];
            self.f0 = (self.f0 & !((lm << 8) | 0xff)) | ((self.f0 & lm) << 8) | v;
            v as u8
        } else if nn < 16 {
            let j = nn - 8;
            let sh = (j * 8) as u32;
            let v = (self.f1 >> sh) & 0xff;
            let lm = LOW_MASK8[j];
            let spill0 = self.f0 >> 56;
            self.f1 = (self.f1 & !((lm << 8) | 0xff)) | ((self.f1 & lm) << 8) | spill0;
            self.f0 = (self.f0 << 8) | v;
            v as u8
        } else {
            self.move_tail(nn)
        }
    }

    #[cold]
    #[inline(never)]
    fn move_tail(&mut self, nn: usize) -> u8 {
        let t = nn - 16;
        let v = self.tail[t];
        self.tail.copy_within(0..t, 1);
        self.tail[0] = (self.f1 >> 56) as u8;
        self.f1 = (self.f1 << 8) | (self.f0 >> 56);
        self.f0 = (self.f0 << 8) | (v as u64);
        v
    }

    #[inline(always)]
    fn write_exit_perm(&self, out: &mut [u8; 256]) -> usize {
        let m = self.max_touched;
        let b0 = self.f0.to_le_bytes();
        let n0 = m.min(8);
        out[..n0].copy_from_slice(&b0[..n0]);
        if m > 8 {
            let b1 = self.f1.to_le_bytes();
            let n1 = (m - 8).min(8);
            out[8..8 + n1].copy_from_slice(&b1[..n1]);
        }
        if m > 16 {
            out[16..m].copy_from_slice(&self.tail[..m - 16]);
        }
        m
    }
}

/// Process a `&[u16]` interior symbol slice (excluding EOB) into `EquivPacket`.
/// Uses register-resident MTF + fast inline RLE2 collapsing.
pub fn equiv_mtf_u16(
    syms: &[u16],
    max_len: usize,
    out: &mut EquivPacket,
) -> Result<(), ErrorKind> {
    out.reset();
    out.sym_count = syms.len();
    if syms.is_empty() {
        return Ok(());
    }
    let mut mtf = RegMtf::new();
    let mut run_val: u32 = 0;
    let mut run_digits: u8 = 0;
    let mut seen_lit = false;
    let mut open_slot: u8 = 0;
    let mut open_width: u32 = 0;
    let mut local_rows: usize = 0;
    out.runs.reserve(syms.len() / 2 + 1);

    for &s in syms {
        if s <= 1 {
            if run_digits >= 21 {
                return Err(ErrorKind::RunTooLong);
            }
            run_val += ((s as u32) + 1) << run_digits;
            run_digits += 1;
            continue;
        }
        let nn = ((s - 1) as usize).min(255);
        let slot = mtf.move_to_front(nn);
        if !seen_lit {
            out.lead_digits = run_digits;
            out.lead_val = run_val;
            out.all_runs = false;
            seen_lit = true;
            open_slot = slot;
            open_width = 1;
            run_val = 0;
            run_digits = 0;
        } else {
            let w = open_width + run_val;
            local_rows += w as usize;
            if local_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            out.runs.push(((open_slot as u32) << 24) | w);
            out.slot_counts[open_slot as usize] += w;
            open_slot = slot;
            open_width = 1;
            run_val = 0;
            run_digits = 0;
        }
    }

    if !seen_lit {
        out.lead_digits = run_digits;
        out.lead_val = run_val;
        out.all_runs = true;
        out.max_touched = 1;
        return Ok(());
    }

    // Close last literal with base width 1; keep trailing RUNA/RUNB in `trail_*`.
    local_rows += open_width as usize;
    if local_rows > max_len {
        return Err(ErrorKind::BlockTooLong);
    }
    out.runs.push(((open_slot as u32) << 24) | open_width);
    out.slot_counts[open_slot as usize] += open_width;
    out.trail_digits = run_digits;
    out.trail_val = run_val;
    out.local_rows = local_rows;
    out.max_touched = mtf.write_exit_perm(&mut out.exit_perm);
    Ok(())
}

/// Process a compact `SymPacket` (`u8 + pos256`) into `EquivPacket` using 64-symbol
/// SWAR-free branch-minimized bitmaps (100% `#![forbid(unsafe_code)]`), so each literal +
/// its following run count is retired in one MTF step.
pub fn equiv_mtf_packet_u8(
    pkt: &SymPacket,
    max_len: usize,
    out: &mut EquivPacket,
) -> Result<(), ErrorKind> {
    out.reset();
    let bytes = &pkt.bytes;
    let len = bytes.len();
    out.sym_count = len;
    if len == 0 {
        return Ok(());
    }
    if pkt.pos256.is_empty() {
        equiv_mtf_u8_bitmap_inner(bytes, max_len, out)
    } else {
        equiv_mtf_u8_patched(bytes, &pkt.pos256, max_len, out)
    }
}

/// Fast path for `pos256.is_empty()` (>99% of blocks): scan 64-byte chunks into
/// `(lit_mask, one_mask)` bitmaps in L1 registers, then jump directly from literal to
/// literal via `trailing_zeros()`, computing RLE2 run lengths in O(1) bit shifts without
/// per-run-symbol branches.
#[inline(always)]
fn equiv_mtf_u8_bitmap_inner(
    bytes: &[u8],
    max_len: usize,
    out: &mut EquivPacket,
) -> Result<(), ErrorKind> {
    let mut mtf = RegMtf::new();
    let mut seen_lit = false;
    let mut open_slot: u8 = 0;
    let mut local_rows: usize = 0;
    // Pending RUNA/RUNB accumulator carried across 64-byte chunks (or until next literal).
    let mut carry_digits: u32 = 0;
    let mut carry_val: u32 = 0;
    out.runs.reserve(bytes.len() / 2 + 1);

    let mut base = 0usize;
    let n = bytes.len();

    while base < n {
        let end = (base + 64).min(n);
        let chunk = &bytes[base..end];
        let clen = chunk.len();

        // Build 64-bit `lit` (s >= 2) and `one` (s == 1) masks in 8-byte SWAR lanes.
        let mut lit_mask: u64 = 0;
        let mut one_mask: u64 = 0;
        let mut i = 0usize;
        while i + 8 <= clen {
            let mut l8 = 0u64;
            let mut o8 = 0u64;
            let b0 = chunk[i];
            let b1 = chunk[i + 1];
            let b2 = chunk[i + 2];
            let b3 = chunk[i + 3];
            let b4 = chunk[i + 4];
            let b5 = chunk[i + 5];
            let b6 = chunk[i + 6];
            let b7 = chunk[i + 7];
            l8 |= u64::from(b0 >= 2);
            l8 |= u64::from(b1 >= 2) << 1;
            l8 |= u64::from(b2 >= 2) << 2;
            l8 |= u64::from(b3 >= 2) << 3;
            l8 |= u64::from(b4 >= 2) << 4;
            l8 |= u64::from(b5 >= 2) << 5;
            l8 |= u64::from(b6 >= 2) << 6;
            l8 |= u64::from(b7 >= 2) << 7;
            o8 |= u64::from(b0 == 1);
            o8 |= u64::from(b1 == 1) << 1;
            o8 |= u64::from(b2 == 1) << 2;
            o8 |= u64::from(b3 == 1) << 3;
            o8 |= u64::from(b4 == 1) << 4;
            o8 |= u64::from(b5 == 1) << 5;
            o8 |= u64::from(b6 == 1) << 6;
            o8 |= u64::from(b7 == 1) << 7;
            lit_mask |= l8 << i;
            one_mask |= o8 << i;
            i += 8;
        }
        while i < clen {
            let b = chunk[i];
            lit_mask |= u64::from(b >= 2) << i;
            one_mask |= u64::from(b == 1) << i;
            i += 1;
        }

        if lit_mask == 0 {
            // Entire chunk is RUNA/RUNB!
            if carry_digits + (clen as u32) >= 22 {
                return Err(ErrorKind::RunTooLong);
            }
            // Value of `clen` run digits with 1-bits in `one_mask`:
            // sum_{j=0}^{clen-1} (1 + bit_j) * 2^j = (2^clen - 1) + one_mask
            let chunk_val = ((1u32 << clen) - 1) + (one_mask as u32);
            carry_val += chunk_val << carry_digits;
            carry_digits += clen as u32;
            base = end;
            continue;
        }

        // First literal in this chunk closes any carried run + leading run digits in chunk.
        let mut cur_pos = 0usize;
        let mut lm = lit_mask;
        while lm != 0 {
            let pos = lm.trailing_zeros() as usize;
            lm &= lm - 1;
            let gap = (pos - cur_pos) as u32;
            let total_digits = carry_digits + gap;
            if total_digits >= 22 {
                return Err(ErrorKind::RunTooLong);
            }
            let gap_val = if gap == 0 {
                0
            } else {
                let mask = (1u64 << gap) - 1;
                let ones = ((one_mask >> cur_pos) & mask) as u32;
                ((1u32 << gap) - 1) + ones
            };
            let rval = carry_val + (gap_val << carry_digits);
            carry_digits = 0;
            carry_val = 0;

            let nn = (chunk[pos] - 1) as usize;
            let slot = mtf.move_to_front(nn);
            if !seen_lit {
                out.lead_digits = total_digits as u8;
                out.lead_val = rval;
                out.all_runs = false;
                seen_lit = true;
                open_slot = slot;
            } else {
                let w = 1 + rval;
                local_rows += w as usize;
                if local_rows > max_len {
                    return Err(ErrorKind::BlockTooLong);
                }
                out.runs.push(((open_slot as u32) << 24) | w);
                out.slot_counts[open_slot as usize] += w;
                open_slot = slot;
            }
            cur_pos = pos + 1;
        }

        // Trailing run digits in this chunk after the last literal.
        let tail_gap = (clen - cur_pos) as u32;
        if tail_gap > 0 {
            if tail_gap >= 22 {
                return Err(ErrorKind::RunTooLong);
            }
            let mask = (1u64 << tail_gap) - 1;
            let ones = ((one_mask >> cur_pos) & mask) as u32;
            carry_val = ((1u32 << tail_gap) - 1) + ones;
            carry_digits = tail_gap;
        }
        base = end;
    }

    if !seen_lit {
        out.lead_digits = carry_digits as u8;
        out.lead_val = carry_val;
        out.all_runs = true;
        out.max_touched = 1;
        return Ok(());
    }

    local_rows += 1;
    if local_rows > max_len {
        return Err(ErrorKind::BlockTooLong);
    }
    out.runs.push(((open_slot as u32) << 24) | 1);
    out.slot_counts[open_slot as usize] += 1;
    out.trail_digits = carry_digits as u8;
    out.trail_val = carry_val;
    out.local_rows = local_rows;
    out.max_touched = mtf.write_exit_perm(&mut out.exit_perm);
    Ok(())
}

/// Cold path for `alpha == 258` packets containing literal symbol `256` (`pos256` non-empty).
#[cold]
#[inline(never)]
fn equiv_mtf_u8_patched(
    bytes: &[u8],
    pos256: &[u32],
    max_len: usize,
    out: &mut EquivPacket,
) -> Result<(), ErrorKind> {
    let mut mtf = RegMtf::new();
    let mut run_val: u32 = 0;
    let mut run_digits: u8 = 0;
    let mut seen_lit = false;
    let mut open_slot: u8 = 0;
    let mut local_rows: usize = 0;
    let mut pi = 0usize;
    let mut next_p = pos256.first().copied().unwrap_or(u32::MAX) as usize;
    out.runs.reserve(bytes.len() / 2 + 1);

    for (idx, &b) in bytes.iter().enumerate() {
        let s: u16 = if idx == next_p {
            pi += 1;
            next_p = pos256.get(pi).copied().unwrap_or(u32::MAX) as usize;
            256
        } else {
            u16::from(b)
        };
        if s <= 1 {
            if run_digits >= 21 {
                return Err(ErrorKind::RunTooLong);
            }
            run_val += ((s as u32) + 1) << run_digits;
            run_digits += 1;
            continue;
        }
        let nn = ((s - 1) as usize).min(255);
        let slot = mtf.move_to_front(nn);
        if !seen_lit {
            out.lead_digits = run_digits;
            out.lead_val = run_val;
            out.all_runs = false;
            seen_lit = true;
            open_slot = slot;
            run_val = 0;
            run_digits = 0;
        } else {
            let w = 1 + run_val;
            local_rows += w as usize;
            if local_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            out.runs.push(((open_slot as u32) << 24) | w);
            out.slot_counts[open_slot as usize] += w;
            open_slot = slot;
            run_val = 0;
            run_digits = 0;
        }
    }

    if !seen_lit {
        out.lead_digits = run_digits;
        out.lead_val = run_val;
        out.all_runs = true;
        out.max_touched = 1;
        return Ok(());
    }

    local_rows += 1;
    if local_rows > max_len {
        return Err(ErrorKind::BlockTooLong);
    }
    out.runs.push(((open_slot as u32) << 24) | 1);
    out.slot_counts[open_slot as usize] += 1;
    out.trail_digits = run_digits;
    out.trail_val = run_val;
    out.local_rows = local_rows;
    out.max_touched = mtf.write_exit_perm(&mut out.exit_perm);
    Ok(())
}

/// Simple textbook reference `equiv_mtf_ref` for exhaustive differential verification.
pub fn equiv_mtf_ref(
    syms: &[u16],
    max_len: usize,
) -> Result<EquivPacket, ErrorKind> {
    let mut out = EquivPacket::default();
    out.sym_count = syms.len();
    if syms.is_empty() {
        return Ok(out);
    }
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut run_val: u32 = 0;
    let mut run_digits: u8 = 0;
    let mut seen_lit = false;
    let mut open_slot: u8 = 0;
    let mut local_rows = 0usize;
    let mut max_touched = 1usize;

    for &s in syms {
        if s <= 1 {
            if run_digits >= 21 {
                return Err(ErrorKind::RunTooLong);
            }
            run_val += ((s as u32) + 1) << run_digits;
            run_digits += 1;
            continue;
        }
        let nn = ((s - 1) as usize).min(255);
        max_touched = max_touched.max(nn + 1);
        let slot = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = slot;
        if !seen_lit {
            out.lead_digits = run_digits;
            out.lead_val = run_val;
            out.all_runs = false;
            seen_lit = true;
            open_slot = slot;
            run_val = 0;
            run_digits = 0;
        } else {
            let w = 1 + run_val;
            local_rows += w as usize;
            if local_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            out.runs.push(((open_slot as u32) << 24) | w);
            out.slot_counts[open_slot as usize] += w;
            open_slot = slot;
            run_val = 0;
            run_digits = 0;
        }
    }

    if !seen_lit {
        out.lead_digits = run_digits;
        out.lead_val = run_val;
        out.all_runs = true;
        out.max_touched = 1;
        return Ok(out);
    }

    local_rows += 1;
    if local_rows > max_len {
        return Err(ErrorKind::BlockTooLong);
    }
    out.runs.push(((open_slot as u32) << 24) | 1);
    out.slot_counts[open_slot as usize] += 1;
    out.trail_digits = run_digits;
    out.trail_val = run_val;
    out.local_rows = local_rows;
    out.exit_perm = list;
    out.max_touched = max_touched;
    Ok(out)
}

/// One resolved seam run (immediately preceding packet `k`, or at block end for `k == K`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SeamRun {
    pub byte: u8,
    pub width: u32,
    pub row_start: u32,
    pub bucket_base: u32,
}

/// Reconciled per-packet addressing plan for zero-relabel direct consumption.
#[derive(Clone, Debug)]
pub struct PacketPlan {
    /// Incoming permutation mapping local slot `s` -> final unsequenced byte `c`.
    pub pi: [u8; 256],
    /// Exact starting row in `L` for this packet's `runs`.
    pub row_start: u32,
    /// Exact starting position in `F` (bucket cursor) for each local slot `s < max_touched`.
    pub bucket_base: [u32; 256],
    /// Seam run immediately preceding this packet (`width == 0` if none).
    pub seam: SeamRun,
}

/// Complete reconciled metadata for a block decomposed into `K` equivariant packets.
#[derive(Clone, Debug)]
pub struct ReconciledPlan {
    pub counts: [u32; 256],
    pub total_rows: usize,
    pub packets: Vec<PacketPlan>,
    /// Final trailing `RUNA`/`RUNB` run after the last packet (`width == 0` if none).
    pub final_seam: SeamRun,
}

/// Prefix-reconcile `K` `EquivPacket`s into exact global `counts`, per-packet `pi[k]`,
/// seam carries, and per-slot `bucket_base[k]` in `O(sum_k max_touched_k)` time.
pub fn reconcile_packets(
    seq_to_unseq: &[u8; 256],
    max_len: usize,
    packets: &[EquivPacket],
) -> Result<ReconciledPlan, ErrorKind> {
    let mut pi = *seq_to_unseq;
    let mut next_pi = [0u8; 256];
    let mut counts = [0u32; 256];
    let mut pending_digits: u8 = 0;
    let mut pending_val: u32 = 0;
    let mut total_rows: usize = 0;

    let mut plans: Vec<PacketPlan> = Vec::with_capacity(packets.len());

    for pkt in packets {
        let seam_digits = pending_digits + pkt.lead_digits;
        if seam_digits >= 22 {
            return Err(ErrorKind::RunTooLong);
        }
        let seam_val = pending_val + (pkt.lead_val << pending_digits);

        if pkt.all_runs {
            // Associative all-run composition: `pi` unchanged, no rows committed yet.
            plans.push(PacketPlan {
                pi,
                row_start: total_rows as u32,
                bucket_base: [0; 256],
                seam: SeamRun::default(),
            });
            pending_digits = seam_digits;
            pending_val = seam_val;
            continue;
        }

        let seam = if seam_val > 0 {
            let seam_byte = pi[0];
            let seam_row_start = total_rows as u32;
            total_rows += seam_val as usize;
            if total_rows > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            counts[seam_byte as usize] += seam_val;
            SeamRun {
                byte: seam_byte,
                width: seam_val,
                row_start: seam_row_start,
                bucket_base: 0,
            }
        } else {
            SeamRun::default()
        };

        let row_start = total_rows as u32;
        total_rows += pkt.local_rows;
        if total_rows > max_len {
            return Err(ErrorKind::BlockTooLong);
        }

        let m = pkt.max_touched;
        for s in 0..m {
            let cnt = pkt.slot_counts[s];
            if cnt > 0 {
                counts[pi[s] as usize] += cnt;
            }
        }

        plans.push(PacketPlan {
            pi,
            row_start,
            bucket_base: [0; 256],
            seam,
        });

        // Compose permutation only over the active support `0..m`.
        for r in 0..m {
            next_pi[r] = pi[pkt.exit_perm[r] as usize];
        }
        pi[..m].copy_from_slice(&next_pi[..m]);
        pending_digits = pkt.trail_digits;
        pending_val = pkt.trail_val;
    }

    let final_seam = if pending_val > 0 {
        let seam_byte = pi[0];
        let seam_row_start = total_rows as u32;
        total_rows += pending_val as usize;
        if total_rows > max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        counts[seam_byte as usize] += pending_val;
        SeamRun {
            byte: seam_byte,
            width: pending_val,
            row_start: seam_row_start,
            bucket_base: 0,
        }
    } else {
        SeamRun::default()
    };

    // Pass 2 (O(256 + sum_k max_touched_k)): compute exact F-bucket starting offsets.
    let mut bucket = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        bucket[c] = acc;
        acc += counts[c];
    }

    for (plan, pkt) in plans.iter_mut().zip(packets.iter()) {
        if plan.seam.width > 0 {
            let c = plan.seam.byte as usize;
            plan.seam.bucket_base = bucket[c];
            bucket[c] += plan.seam.width;
        }
        if !pkt.all_runs {
            let m = pkt.max_touched;
            for s in 0..m {
                let cnt = pkt.slot_counts[s];
                if cnt > 0 {
                    let c = plan.pi[s] as usize;
                    plan.bucket_base[s] = bucket[c];
                    bucket[c] += cnt;
                }
            }
        }
    }
    let mut final_seam = final_seam;
    if final_seam.width > 0 {
        let c = final_seam.byte as usize;
        final_seam.bucket_base = bucket[c];
    }

    Ok(ReconciledPlan {
        counts,
        total_rows,
        packets: plans,
        final_seam,
    })
}
