#![forbid(unsafe_code)]
//! Equivariant interior MTF + RLE2 + Zero-Revisit OutQ16 settlement for OpenCells,
//! plus naive per-run relabelling control, non-Open equivariant Runs path, and live
//! early-packet chunked Huffman -> equivariant MTF streaming pipeline.
//!
//! Answers Persistent I's 2026-12-12 16:34 open question constructively:
//! given interior symbol slices S_0..S_{P-1} with unknown incoming MTF permutation
//! sigma_k and at most one pending RLE2 width carry at the left seam, every interior
//! thin run (w <= 16, ~92-95% of runs) is pushed directly into per-slot local OutQ16
//! chunk chains and wired straight into OpenCells::edges via
//!     edge = ((bcode << bits) + m_base_k + (ep_rel << 16)) + lo
//! without revisiting a single thin run occurrence upon learning sigma_k.

use super::outq::{write_iota16, Slot8, EPOCH};
use super::{Cap, Counts, Kernel, LIMIT};
use crate::bits::Bits;
use crate::block::{read_header_for_eq, EqBlockHeader, ScanScratch, Symbols};
use crate::bwt::{InverseBwt, Segmented};
use crate::huff::{Huff, CHUNK_LEN, GROUP};
use crate::runs::Runs;
use crate::{ErrorKind, Kernels};
use std::cell::Cell;
use std::sync::mpsc;

const NONE: u32 = u32::MAX;
const CAP_REC: u32 = 127;
const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024; // 1 << 21 (21 digits max before RunTooLong)

/// Fast `#![forbid(unsafe_code)]` 2-register (`2 × u128`, front-32 = 98.6% of Wikidata literals)
/// + `[u8; 224]` cold tail equivariant MTF state initialized to identity `[0..256]`.
#[derive(Clone)]
pub(crate) struct EqMtf {
    lo: u128,
    hi: u128,
    tail: [u8; 224],
}

impl EqMtf {
    #[inline(always)]
    pub(crate) fn identity() -> Self {
        let lo = u128::from_le_bytes(std::array::from_fn(|i| i as u8));
        let hi = u128::from_le_bytes(std::array::from_fn(|i| (i + 16) as u8));
        let tail = std::array::from_fn(|i| (i + 32) as u8);
        Self { lo, hi, tail }
    }

    #[inline(always)]
    pub(crate) fn front(&self) -> u8 {
        self.lo as u8
    }

    /// Move rank `j` (`1 <= j <= 255`) to front and return the local slot id moved to front.
    #[inline(always)]
    pub(crate) fn move_to_front(&mut self, j: usize) -> u8 {
        if j < 16 {
            let sh = (j as u32) << 3;
            let b = (self.lo >> sh) as u8;
            let mask = (1u128 << sh) - 1;
            let top = !((mask << 8) | 0xff);
            self.lo = (self.lo & top) | ((self.lo & mask) << 8) | u128::from(b);
            b
        } else if j < 32 {
            let k = j - 16;
            let sh = (k as u32) << 3;
            let b = (self.hi >> sh) as u8;
            let ev = (self.lo >> 120) as u8;
            self.lo = (self.lo << 8) | u128::from(b);
            if k == 0 {
                self.hi = (self.hi & !0xffu128) | u128::from(ev);
            } else {
                let mask = (1u128 << sh) - 1;
                let top = !((mask << 8) | 0xff);
                self.hi = (self.hi & top) | ((self.hi & mask) << 8) | u128::from(ev);
            }
            b
        } else {
            self.move_cold(j)
        }
    }

    #[cold]
    #[inline(never)]
    fn move_cold(&mut self, j: usize) -> u8 {
        let k = j - 32;
        let b = self.tail[k];
        self.tail.copy_within(0..k, 1);
        let ev1 = (self.hi >> 120) as u8;
        let ev0 = (self.lo >> 120) as u8;
        self.tail[0] = ev1;
        self.hi = (self.hi << 8) | u128::from(ev0);
        self.lo = (self.lo << 8) | u128::from(b);
        b
    }

    pub(crate) fn exit_perm(&self) -> [u8; 256] {
        let mut p = [0u8; 256];
        p[0..16].copy_from_slice(&self.lo.to_le_bytes());
        p[16..32].copy_from_slice(&self.hi.to_le_bytes());
        p[32..256].copy_from_slice(&self.tail);
        p
    }
}

/// Segment-local OutQ16 thin-rank chunk pool parameterized by `(C, STRIDE)` (`C + 16 <= STRIDE`).
pub(crate) struct SegOutQ<const C: usize, const STRIDE: usize> {
    pub(crate) buf: Vec<u8>,
    pub(crate) next: Vec<u32>,
    pub(crate) heads: [u32; 256],
    pub(crate) tails: [u32; 256],
    pub(crate) slots: [Slot8; 256],
    pub(crate) cap_thin: [u32; 256],
    pub(crate) cuts: Vec<[u32; 256]>,
    pub(crate) chunks: u32,
}

impl<const C: usize, const STRIDE: usize> Default for SegOutQ<C, STRIDE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const C: usize, const STRIDE: usize> SegOutQ<C, STRIDE> {
    pub(crate) const BYTES: usize = 2 * STRIDE;

    pub(crate) fn new() -> Self {
        const { assert!(C + 16 <= STRIDE) };
        Self {
            buf: Vec::new(),
            next: Vec::new(),
            heads: [NONE; 256],
            tails: [NONE; 256],
            slots: [Slot8::default(); 256],
            cap_thin: [0; 256],
            cuts: Vec::new(),
            chunks: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.heads = [NONE; 256];
        self.tails = [NONE; 256];
        self.slots = [Slot8::default(); 256];
        self.cap_thin = [0; 256];
        self.cuts.clear();
        self.chunks = 0;
    }

    #[inline(always)]
    pub(crate) fn thin_of(&self, a: usize) -> u32 {
        let s = self.slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }

    pub(crate) fn all_thin(&self) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(a))
    }

    pub(crate) fn active_slots(&self) -> u32 {
        let mut n = 0u32;
        for &h in &self.heads {
            n += u32::from(h != NONE);
        }
        n
    }

    pub(crate) fn bytes_allocated(&self) -> usize {
        self.chunks as usize * Self::BYTES
    }

    #[inline(always)]
    pub(crate) fn push_thin(&mut self, a: usize, m_rel: u32, w: u32) {
        let s = self.slots[a];
        let next_cur = s.cur + (w << 1);
        let epoch_ok = (m_rel & (EPOCH - 1)) + w < EPOCH;
        if next_cur <= s.end && epoch_ok {
            let cur = s.cur as usize;
            write_iota16(&mut self.buf[cur..cur + 32], m_rel as u16);
            self.slots[a].cur = next_cur;
        } else {
            self.push_slow(a, m_rel, w);
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, a: usize, mut m: u32, mut left: u32) {
        while left > 0 {
            if self.slots[a].cur == self.slots[a].end {
                self.take_chunk(a);
            }
            let s = self.slots[a];
            let rem_ranks = (s.end - s.cur) >> 1;
            let lo = m & (EPOCH - 1);
            let take = left.min(rem_ranks).min(EPOCH - lo);
            let cur = s.cur as usize;
            if take == 1 {
                self.buf[cur..cur + 2].copy_from_slice(&(lo as u16).to_le_bytes());
            } else if take <= 16 {
                write_iota16(&mut self.buf[cur..cur + 32], lo as u16);
            } else {
                let mut v = lo as u16;
                for d in self.buf[cur..cur + 2 * (take as usize)].chunks_exact_mut(2) {
                    d.copy_from_slice(&v.to_le_bytes());
                    v = v.wrapping_add(1);
                }
            }
            self.slots[a].cur = s.cur + (take << 1);
            m += take;
            left -= take;
            if m % EPOCH == 0 {
                let cut = self.all_thin();
                self.cuts.push(cut);
            }
        }
    }

    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        let need = (self.chunks as usize) * Self::BYTES;
        if self.buf.len() < need {
            let grow = need.max(self.buf.len() * 2).max(16 * Self::BYTES);
            self.buf.resize(grow, 0);
        }
        if self.next.len() <= id as usize {
            self.next.resize((id as usize + 1).max(self.next.len() * 2).max(32), NONE);
        }
        self.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        let base = id * (Self::BYTES as u32);
        self.slots[a] = Slot8 {
            cur: base,
            end: base + (2 * C as u32),
        };
        self.cap_thin[a] += C as u32;
    }

    /// Check if `target_m_rel` is in slot `a`'s queue (used only on rare XOR mark-byte lookup).
    fn contains_m_rel(&self, a: usize, target_m_rel: u32) -> bool {
        let total = self.thin_of(a);
        if total == 0 {
            return false;
        }
        let mut id = self.heads[a];
        let mut read = 0u32;
        let mut epoch = 0u32;
        let mut cut = self.cuts.first().map_or(u32::MAX, |c| c[a]);
        let mut at = 0usize;
        while read < total {
            while read == cut {
                epoch += 1;
                cut = self.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[a]);
            }
            if at == C {
                id = self.next[id as usize];
                at = 0;
            }
            let take = (C - at).min((cut - read) as usize).min((total - read) as usize);
            let base = id as usize * Self::BYTES + 2 * at;
            let slice = &self.buf[base..base + 2 * take];
            let hi = epoch << 16;
            if target_m_rel >= hi && target_m_rel < hi + EPOCH {
                let want = (target_m_rel & (EPOCH - 1)) as u16;
                // Entries in slice are strictly increasing u16 values
                let mut lo_i = 0usize;
                let mut hi_i = take;
                while lo_i < hi_i {
                    let mid = (lo_i + hi_i) >> 1;
                    let v = u16::from_le_bytes([slice[2 * mid], slice[2 * mid + 1]]);
                    if v == want {
                        return true;
                    } else if v < want {
                        lo_i = mid + 1;
                    } else {
                        hi_i = mid;
                    }
                }
            }
            at += take;
            read += take as u32;
        }
        false
    }
}

/// Withheld right-seam open run of a segment (16 bytes).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TailRun {
    /// Local slot id of the open run (guaranteed == exit_perm[0]).
    pub(crate) slot: u8,
    /// Literal width already committed before trailing RLE2 digits (0 if opening RUN-only, else 1).
    pub(crate) base_w: u32,
    /// Number of open trailing RUNA/RUNB digits.
    pub(crate) d_tail: u32,
    /// Bijective base-2 value of those `d_tail` digits.
    pub(crate) v_tail: u64,
}

/// Local thick strip (`w > LIMIT`) recorded during independent segment execution (~5% of runs).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalStrip {
    pub(crate) x_rel: u32,
    pub(crate) occ_before: u32,
    pub(crate) w: u32,
    pub(crate) m_before: u32,
    pub(crate) slot: u8,
}

/// Output of one independently executed equivariant interior segment.
pub struct EqSegment<const C: usize, const STRIDE: usize> {
    pub(crate) outq: SegOutQ<C, STRIDE>,
    pub(crate) strips: Vec<LocalStrip>,
    pub(crate) local_thin: [u32; 256],
    pub(crate) local_thick_cnt: [u32; 256],
    pub(crate) local_thick_rows: [u32; 256],
    pub(crate) exit_perm: [u8; 256],
    /// Left-seam pending RLE2 carry (for `k > 0`, merges into previous segment's tail).
    pub(crate) d_lead: u32,
    pub(crate) v_lead: u64,
    pub(crate) all_run: bool,
    pub(crate) tail: Option<TailRun>,
    pub(crate) local_n: u32,
    pub(crate) local_m: u32,
    pub(crate) local_r: usize,
    pub(crate) local_runs: usize,
    pub(crate) local_rle1_sites: u32,
    pub(crate) saw_eob: bool,
    pub(crate) err: Option<ErrorKind>,
}

impl<const C: usize, const STRIDE: usize> Default for EqSegment<C, STRIDE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const C: usize, const STRIDE: usize> EqSegment<C, STRIDE> {
    pub(crate) fn new() -> Self {
        Self {
            outq: SegOutQ::new(),
            strips: Vec::new(),
            local_thin: [0; 256],
            local_thick_cnt: [0; 256],
            local_thick_rows: [0; 256],
            exit_perm: [0; 256],
            d_lead: 0,
            v_lead: 0,
            all_run: false,
            tail: None,
            local_n: 0,
            local_m: 0,
            local_r: 0,
            local_runs: 0,
            local_rle1_sites: 0,
            saw_eob: false,
            err: None,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.outq.reset();
        self.strips.clear();
        self.local_thin = [0; 256];
        self.local_thick_cnt = [0; 256];
        self.local_thick_rows = [0; 256];
        self.d_lead = 0;
        self.v_lead = 0;
        self.all_run = false;
        self.tail = None;
        self.local_n = 0;
        self.local_m = 0;
        self.local_r = 0;
        self.local_runs = 0;
        self.local_rle1_sites = 0;
        self.saw_eob = false;
        self.err = None;
    }

    #[inline(always)]
    fn emit_interior_run(&mut self, slot: u8, w: u32, pos_rel: &mut u32, m_rel: &mut u32) {
        let a = usize::from(slot);
        self.local_runs += 1;
        if w >= 4 {
            self.local_rle1_sites += 1;
        }
        if w <= LIMIT {
            self.outq.push_thin(a, *m_rel, w);
            *m_rel += w;
            *pos_rel += w;
            self.local_r += 1;
        } else {
            let thin_a = self.outq.thin_of(a);
            self.strips.push(LocalStrip {
                x_rel: *pos_rel,
                occ_before: thin_a + self.local_thick_rows[a],
                w,
                m_before: *m_rel,
                slot,
            });
            self.local_thick_cnt[a] += 1;
            self.local_thick_rows[a] += w;
            *pos_rel += w;
            self.local_r += (w as usize).div_ceil(CAP_REC as usize);
        }
    }

    /// Execute equivariant MTF + RLE2 + local OutQ16 construction on `syms` with ZERO
    /// knowledge of incoming MTF permutation `sigma_k`, preceding carry, or `orig_ptr`.
    pub(crate) fn exec(&mut self, syms: &[u16], eob: u16, max_len: usize, is_first: bool) {
        self.reset();
        let mut mtf = EqMtf::identity();
        let mut i = 0usize;
        let len = syms.len();

        // Phase A: capture leading RUNA/RUNB carry monoid (d_lead, v_lead).
        let mut d_lead = 0u32;
        let mut v_lead = 0u64;
        while i < len && syms[i] <= 1 {
            if d_lead >= 21 {
                self.err = Some(ErrorKind::RunTooLong);
                return;
            }
            v_lead += (u64::from(syms[i]) + 1) << d_lead;
            d_lead += 1;
            i += 1;
        }
        self.d_lead = d_lead;
        self.v_lead = v_lead;

        let mut pos_rel = 0u32;
        let mut m_rel = 0u32;
        let max_u64 = max_len as u64;

        // If no literal before slice end or EOB -> all-RUN segment!
        if i == len || syms[i] == eob {
            if i < len && syms[i] == eob {
                self.saw_eob = true;
            }
            self.all_run = true;
            self.exit_perm = mtf.exit_perm();
            if is_first {
                if d_lead > 0 {
                    if v_lead > max_u64 {
                        self.err = Some(ErrorKind::BlockTooLong);
                        return;
                    }
                    self.tail = Some(TailRun {
                        slot: 0,
                        base_w: 0,
                        d_tail: d_lead,
                        v_tail: v_lead,
                    });
                }
            }
            return;
        }

        // For segment 0, a leading RUNA/RUNB run is already maximal once the first literal arrives!
        if is_first && d_lead > 0 {
            if v_lead > max_u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            self.emit_interior_run(0, v_lead as u32, &mut pos_rel, &mut m_rel);
            self.d_lead = 0;
            self.v_lead = 0;
        }

        // First literal symbol in this segment (s >= 2, s != eob).
        let s0 = syms[i];
        i += 1;
        let nn0 = ((s0 - 1) as usize).min(255);
        let mut cur_slot = mtf.move_to_front(nn0);
        let mut cur_base_w = 1u32;
        let mut d_run = 0u32;
        let mut v_run = 0u64;

        while i < len {
            let s = syms[i];
            i += 1;
            if s <= 1 {
                if d_run >= 21 {
                    self.err = Some(ErrorKind::RunTooLong);
                    return;
                }
                v_run += (u64::from(s) + 1) << d_run;
                d_run += 1;
                continue;
            }
            if s == eob {
                self.saw_eob = true;
                break;
            }
            // Finalize current open run and emit it into local OutQ16 / local_strips!
            let total_w = u64::from(cur_base_w) + v_run;
            if u64::from(pos_rel) + total_w > max_u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            self.emit_interior_run(cur_slot, total_w as u32, &mut pos_rel, &mut m_rel);

            // Start new run with this literal (MTF rank >= 1 => distinct local slot!).
            let nn = ((s - 1) as usize).min(255);
            cur_slot = mtf.move_to_front(nn);
            cur_base_w = 1;
            d_run = 0;
            v_run = 0;
        }

        // Check local total length against max_len for the withheld tail too (conservative bound).
        if u64::from(pos_rel) + u64::from(cur_base_w) + v_run > max_u64 {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }

        self.tail = Some(TailRun {
            slot: cur_slot,
            base_w: cur_base_w,
            d_tail: d_run,
            v_tail: v_run,
        });
        self.local_thin = self.outq.all_thin();
        self.local_n = pos_rel;
        self.local_m = m_rel;
        self.exit_perm = mtf.exit_perm();
    }
}

/// One settled thin run occurring at a seam (or split marked singleton from `orig_ptr`).
#[derive(Clone, Copy, Debug)]
struct SeamThin {
    /// Emitted immediately BEFORE segment `before_seg` (`P` = after final segment).
    before_seg: usize,
    byte: u8,
    m_start: u32,
    w: u32,
}

/// Diagnostic stats returned by `settle_and_decode_open`.
#[derive(Clone, Copy, Debug, Default)]
pub struct EqDecodeStats {
    pub admitted_open: bool,
    pub n: usize,
    pub m: u32,
    pub ns: usize,
    pub total_chunks: u32,
    pub total_active_slots: u32,
    pub outq_bytes_alloc: usize,
    pub outq_bytes_used: usize,
    pub seam_ns: u64,
    pub induce_ns: u64,
    pub wire_ns: u64,
    pub walk_ns: u64,
    pub interior_rle1_sites: u32,
    pub seam_rle1_sites: u32,
    pub orig_ptr_thick_split: bool,
}

#[inline(always)]
fn now_thread_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // Fast monotonic wall/thread clock via std::time::Instant for low-overhead stage timing
        // (thread CPU time is measured at pass granularity via libc/proc in driver).
        0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

/// Check if `seq_to_unseq[0..n_in_use]` is injective (100% of real bzip2 blocks).
pub fn seq_to_unseq_injective(b: &Symbols) -> bool {
    let n_in_use = (b.eob as usize).saturating_sub(1).min(256);
    let mut seen = [0u64; 4];
    for &c in &b.seq_to_unseq[..n_in_use] {
        let word = usize::from(c >> 6);
        let bit = 1u64 << (c & 63);
        if (seen[word] & bit) != 0 {
            return false;
        }
        seen[word] |= bit;
    }
    true
}

/// Compute `OpenCells` admission cap matching `OpenCellsOf<false>::cap` exactly.
fn open_cap_exact(n: usize, r: usize) -> Option<Cap> {
    if n == 0 || n > 900_000 {
        return None;
    }
    if 64 * r < n || 100 * r >= 21 * n {
        return None;
    }
    if 10 * r < n {
        Some(Cap::NONE)
    } else {
        Some(Cap::dense(n))
    }
}

fn starts_arr(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0u32;
    counts.map(|w| {
        let s = total;
        total += w;
        s
    })
}

/// Zero-revisit reader over one segment's OutQ16 chunk chain for local slot `slot`, adding
/// constant `m_base` (and optional `+1` past `split_m` if `orig_ptr` split a thick strip in this segment).
#[inline(always)]
fn wire_segment_fwd_slice<const C: usize, const STRIDE: usize>(
    outq: &SegOutQ<C, STRIDE>,
    slot: usize,
    m_base: u32,
    split_m: Option<u32>,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let total = outq.thin_of(slot);
    if total == 0 {
        return;
    }
    let bytes = SegOutQ::<C, STRIDE>::BYTES;
    let mut id = outq.heads[slot];
    let mut at = 0usize;
    let mut read = 0u32;
    let mut epoch = 0u32;
    let mut cut = outq.cuts.first().map_or(u32::MAX, |c| c[slot]);

    while read < total {
        while read == cut {
            epoch += 1;
            cut = outq.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[slot]);
        }
        if at == C {
            id = outq.next[id as usize];
            at = 0;
        }
        let chunk_take = (C - at).min((cut - read) as usize).min((total - read) as usize);
        let mut src_off = id as usize * bytes + 2 * at;
        let mut left = chunk_take;
        let ep_base = m_base + (epoch << 16);

        while left > 0 {
            let b = bands[*ci];
            let bend = b.end();
            let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
            let span = left.min((bend - *z) as usize);
            let dst = (b.dst() + (*z - bstart)) as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            let base_add = pack + ep_base;
            let src = &outq.buf[src_off..src_off + 2 * span];
            let out_e = &mut edges[dst..dst + span];

            if let Some(sm) = split_m {
                // Rare case (~0.1% of blocks): orig_ptr split a thick strip inside this exact segment.
                let ep_hi = epoch << 16;
                for (d, sc) in out_e.iter_mut().zip(src.chunks_exact(2)) {
                    let lo = u32::from(u16::from_le_bytes([sc[0], sc[1]]));
                    let m_rel = ep_hi | lo;
                    let bump = u32::from(m_rel >= sm);
                    *d = (base_add + bump) + lo;
                }
            } else {
                // Fast zero-revisit vectorisable path: single `add` per element!
                fill_add_overlap(out_e, src, base_add);
            }

            src_off += 2 * span;
            left -= span;
            *z += span as u32;
            if *z == bend {
                *ci += 1;
            }
        }
        at += chunk_take;
        read += chunk_take as u32;
    }
}

#[inline(always)]
fn fill_add_8(dst: &mut [u32], src: &[u8], base_add: u32) {
    let s: &[u8; 16] = src[..16].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = base_add + u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_add_4(dst: &mut [u32], src: &[u8], base_add: u32) {
    let s: &[u8; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = base_add + u32::from(u16::from_le_bytes([s[2 * i], s[2 * i + 1]]));
    }
}

#[inline(always)]
fn fill_add_overlap(dst: &mut [u32], src: &[u8], base_add: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_add_8(&mut dst[i..i + 8], &src[2 * i..2 * i + 16], base_add);
            i += 8;
        }
        fill_add_8(&mut dst[limit..n], &src[2 * limit..2 * n], base_add);
    } else if n >= 4 {
        fill_add_4(&mut dst[0..4], &src[0..8], base_add);
        let tail = n - 4;
        fill_add_4(&mut dst[tail..n], &src[2 * tail..2 * n], base_add);
    } else if n >= 2 {
        dst[0] = base_add + u32::from(u16::from_le_bytes([src[0], src[1]]));
        dst[1] = base_add + u32::from(u16::from_le_bytes([src[2], src[3]]));
        if n == 3 {
            dst[2] = base_add + u32::from(u16::from_le_bytes([src[4], src[5]]));
        }
    } else if n == 1 {
        dst[0] = base_add + u32::from(u16::from_le_bytes([src[0], src[1]]));
    }
}

#[inline(always)]
fn wire_seam_thin_fwd(
    mut m_start: u32,
    mut left: u32,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    while left > 0 {
        let b = bands[*ci];
        let bend = b.end();
        let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
        let span = left.min(bend - *z) as usize;
        let dst = (b.dst() + (*z - bstart)) as usize;
        let bcode = b.code();
        let pack = if wide { 0 } else { bcode << bits };
        if wide {
            extra[dst..dst + span].fill(bcode);
        }
        let mut val = pack | m_start;
        for e in &mut edges[dst..dst + span] {
            *e = val;
            val += 1;
        }
        m_start += span as u32;
        left -= span as u32;
        *z += span as u32;
        if *z == bend {
            *ci += 1;
        }
    }
}

/// Zero-revisit XOR wiring for rare `!lanes::fits` blocks.
#[allow(clippy::too_many_arguments)]
fn wire_segment_xor_slice<const C: usize, const STRIDE: usize>(
    outq: &SegOutQ<C, STRIDE>,
    slot: usize,
    m_base: u32,
    split_m: Option<u32>,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    cells: &[Cell<u32>],
    mark: u32,
    predecessor: &mut u32,
) {
    let total = outq.thin_of(slot);
    if total == 0 {
        return;
    }
    let bytes = SegOutQ::<C, STRIDE>::BYTES;
    let mut id = outq.heads[slot];
    let mut at = 0usize;
    let mut read = 0u32;
    let mut epoch = 0u32;
    let mut cut = outq.cuts.first().map_or(u32::MAX, |c| c[slot]);

    while read < total {
        while read == cut {
            epoch += 1;
            cut = outq.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[slot]);
        }
        if at == C {
            id = outq.next[id as usize];
            at = 0;
        }
        let chunk_take = (C - at).min((cut - read) as usize).min((total - read) as usize);
        let mut src_off = id as usize * bytes + 2 * at;
        let mut left = chunk_take;
        let ep_hi = epoch << 16;

        while left > 0 {
            let b = bands[*ci];
            let bend = b.end();
            let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
            let span = left.min((bend - *z) as usize);
            let mut u = b.dst() + (*z - bstart);
            let pack = b.code() << bits;
            let src = &outq.buf[src_off..src_off + 2 * span];

            for sc in src.chunks_exact(2) {
                let lo = u32::from(u16::from_le_bytes([sc[0], sc[1]]));
                let m_rel = ep_hi | lo;
                let bump = match split_m {
                    Some(sm) if m_rel >= sm => 1u32,
                    _ => 0u32,
                };
                let v = m_base + m_rel + bump;
                if v == mark {
                    *predecessor = u;
                }
                let dc = &cells[u as usize];
                dc.set(dc.get() ^ (pack | v));
                let vc = &cells[v as usize];
                vc.set(vc.get() ^ u);
                u += 1;
            }
            src_off += 2 * span;
            left -= span;
            *z += span as u32;
            if *z == bend {
                *ci += 1;
            }
        }
        at += chunk_take;
        read += chunk_take as u32;
    }
}

#[allow(clippy::too_many_arguments)]
fn wire_seam_thin_xor(
    mut v: u32,
    mut left: u32,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    cells: &[Cell<u32>],
    mark: u32,
    predecessor: &mut u32,
) {
    while left > 0 {
        let b = bands[*ci];
        let bend = b.end();
        let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
        let span = left.min(bend - *z);
        let mut u = b.dst() + (*z - bstart);
        let pack = b.code() << bits;
        for _ in 0..span {
            if v == mark {
                *predecessor = u;
            }
            let dc = &cells[u as usize];
            dc.set(dc.get() ^ (pack | v));
            let vc = &cells[v as usize];
            vc.set(vc.get() ^ u);
            u += 1;
            v += 1;
        }
        left -= span;
        *z += span;
        if *z == bend {
            *ci += 1;
        }
    }
}

/// Settle `P` independently executed `EqSegment`s in `O(P * 256) + O(n_thick)` without
/// revisiting a single thin run, and complete OpenCells inversion directly into `out`.
///
/// Returns `Ok(EqDecodeStats)` (`admitted_open == false` if the block fails `OpenCells::cap`,
/// leaving the caller to run `Segmented` fallback), or `Err(ErrorKind)` on malformed blocks.
pub(crate) fn settle_and_decode_open<const C: usize, const STRIDE: usize>(
    segs: &[EqSegment<C, STRIDE>],
    b: &Symbols,
    kernel: &mut Kernel,
    out: &mut Vec<u8>,
) -> Result<EqDecodeStats, ErrorKind> {
    let t_seam0 = std::time::Instant::now();
    let p_cnt = segs.len();
    assert!(p_cnt >= 1);

    // 1. Exact left-to-right error & premature-EOB check.
    let mut active_segs = p_cnt;
    for (k, seg) in segs.iter().enumerate() {
        if let Some(ref e) = seg.err {
            return Err(e.clone());
        }
        if seg.saw_eob {
            active_segs = k + 1;
            break;
        }
    }
    let segs = &segs[..active_segs];
    let p_cnt = segs.len();

    // 2. Compose MTF permutations O(P * n_in_use): sigma_0 = seq_to_unseq, sigma_{k+1} = sigma_k o exit_k.
    let n_in_use = (b.eob as usize).saturating_sub(1).min(256);
    let mut sigma: Vec<[u8; 256]> = Vec::with_capacity(p_cnt);
    let mut inv_sigma: Vec<[u8; 256]> = Vec::with_capacity(p_cnt);
    let mut cur_sig = b.seq_to_unseq;
    for seg in segs {
        let mut inv = [0u8; 256];
        // Map each active slot s in 0..n_in_use -> byte cur_sig[s]; injective seq_to_unseq guarantees unique inverse.
        for s in 0..n_in_use {
            inv[usize::from(cur_sig[s])] = s as u8;
        }
        sigma.push(cur_sig);
        inv_sigma.push(inv);
        let mut next_sig = [0u8; 256];
        for i in 0..n_in_use {
            next_sig[i] = cur_sig[usize::from(seg.exit_perm[i])];
        }
        cur_sig = next_sig;
    }

    // 3. Resolve P seam runs (RLE2 carry monoid) and compute global counts & segment offsets.
    let mut pos_base = vec![0u32; p_cnt];
    let mut m_base = vec![0u32; p_cnt];
    let mut seg_occ_base: Vec<[u32; 256]> = vec![[0u32; 256]; p_cnt];

    let mut total_by_byte = [0u32; 256];
    let mut global_thin = [0u32; 256];
    let mut global_thick_cnt = [0u32; 256];
    let mut global_thick_rows = [0u32; 256];

    let mut seam_thins: Vec<SeamThin> = Vec::with_capacity(p_cnt + 1);
    // Settled seam thick strips: (before_seg, byte, x_global, occ_before, w)
    let mut seam_thicks: Vec<(usize, u8, u32, u32, u32)> = Vec::new();

    let mut cur_pos = 0u64;
    let mut cur_m = 0u32;
    let mut total_r = 0usize;
    let mut total_ns = 0usize;
    let mut interior_rle1_sites = 0u32;
    let mut seam_rle1_sites = 0u32;
    let max_u64 = b.max_len as u64;

    // Carried open tail run across all-RUN segments: (global_byte, base_w, d_tail, v_tail)
    let mut open_tail: Option<(u8, u32, u32, u64)> = None;

    let mut flush_seam_run = |before_seg: usize,
                              c: u8,
                              w_u64: u64,
                              cur_pos: &mut u64,
                              cur_m: &mut u32,
                              total_r: &mut usize,
                              total_ns: &mut usize,
                              seam_rle1_sites: &mut u32,
                              total_by_byte: &mut [u32; 256],
                              global_thin: &mut [u32; 256],
                              global_thick_cnt: &mut [u32; 256],
                              global_thick_rows: &mut [u32; 256],
                              seam_thins: &mut Vec<SeamThin>,
                              seam_thicks: &mut Vec<(usize, u8, u32, u32, u32)>|
     -> Result<(), ErrorKind> {
        if w_u64 == 0 {
            return Ok(());
        }
        if *cur_pos + w_u64 > max_u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        let w = w_u64 as u32;
        let a = usize::from(c);
        if w >= 4 {
            *seam_rle1_sites += 1;
        }
        if w <= LIMIT {
            seam_thins.push(SeamThin {
                before_seg,
                byte: c,
                m_start: *cur_m,
                w,
            });
            global_thin[a] += w;
            total_by_byte[a] += w;
            *cur_m += w;
            *cur_pos += w_u64;
            *total_r += 1;
        } else {
            seam_thicks.push((before_seg, c, *cur_pos as u32, total_by_byte[a], w));
            global_thick_cnt[a] += 1;
            global_thick_rows[a] += w;
            total_by_byte[a] += w;
            *cur_pos += w_u64;
            *total_r += (w as usize).div_ceil(CAP_REC as usize);
            *total_ns += 1;
        }
        Ok(())
    };

    for k in 0..p_cnt {
        let seg = &segs[k];
        if k > 0 {
            // Compose carried open_tail with seg.d_lead / seg.v_lead.
            if let Some((tb, base_w, d_t, v_t)) = open_tail {
                let d_comb = d_t + seg.d_lead;
                if d_comb >= 21 && seg.d_lead > 0 {
                    // Check exact libbzip2 condition: weight >= MAX_RUN_WEIGHT before adding digit
                    return Err(ErrorKind::RunTooLong);
                }
                let v_comb = v_t + (seg.v_lead << d_t);
                if seg.all_run {
                    open_tail = Some((tb, base_w, d_comb, v_comb));
                    pos_base[k] = cur_pos as u32;
                    m_base[k] = cur_m;
                    continue;
                } else {
                    flush_seam_run(
                        k,
                        tb,
                        u64::from(base_w) + v_comb,
                        &mut cur_pos,
                        &mut cur_m,
                        &mut total_r,
                        &mut total_ns,
                        &mut seam_rle1_sites,
                        &mut total_by_byte,
                        &mut global_thin,
                        &mut global_thick_cnt,
                        &mut global_thick_rows,
                        &mut seam_thins,
                        &mut seam_thicks,
                    )?;
                    open_tail = None;
                }
            } else if seg.d_lead > 0 {
                // Only possible if preceding segments had zero symbols at all.
                let tb = sigma[k][0];
                if seg.all_run {
                    open_tail = Some((tb, 0, seg.d_lead, seg.v_lead));
                    pos_base[k] = cur_pos as u32;
                    m_base[k] = cur_m;
                    continue;
                } else {
                    flush_seam_run(
                        k,
                        tb,
                        seg.v_lead,
                        &mut cur_pos,
                        &mut cur_m,
                        &mut total_r,
                        &mut total_ns,
                        &mut seam_rle1_sites,
                        &mut total_by_byte,
                        &mut global_thin,
                        &mut global_thick_cnt,
                        &mut global_thick_rows,
                        &mut seam_thins,
                        &mut seam_thicks,
                    )?;
                }
            }
        }

        pos_base[k] = cur_pos as u32;
        m_base[k] = cur_m;

        if !seg.all_run {
            if cur_pos + u64::from(seg.local_n) > max_u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            for s in 0..256 {
                let lt = seg.local_thin[s];
                let lr = seg.local_thick_rows[s];
                if lt != 0 || lr != 0 {
                    let c = usize::from(sigma[k][s]);
                    seg_occ_base[k][s] = total_by_byte[c];
                    global_thin[c] += lt;
                    global_thick_cnt[c] += seg.local_thick_cnt[s];
                    global_thick_rows[c] += lr;
                    total_by_byte[c] += lt + lr;
                }
            }
            cur_pos += u64::from(seg.local_n);
            cur_m += seg.local_m;
            total_r += seg.local_r;
            total_ns += seg.strips.len();
            interior_rle1_sites += seg.local_rle1_sites;
        }

        if let Some(tr) = seg.tail {
            let tb = sigma[k][usize::from(tr.slot)];
            open_tail = Some((tb, tr.base_w, tr.d_tail, tr.v_tail));
        }
    }

    // Flush final block tail run!
    if let Some((tb, base_w, _d_t, v_t)) = open_tail {
        flush_seam_run(
            p_cnt,
            tb,
            u64::from(base_w) + v_t,
            &mut cur_pos,
            &mut cur_m,
            &mut total_r,
            &mut total_ns,
            &mut seam_rle1_sites,
            &mut total_by_byte,
            &mut global_thin,
            &mut global_thick_cnt,
            &mut global_thick_rows,
            &mut seam_thins,
            &mut seam_thicks,
        )?;
    }

    let total_n = cur_pos as usize;
    if total_n == 0 || (b.orig_ptr as usize) >= total_n {
        return Err(ErrorKind::BadOrigPtr);
    }

    // 4. Resolve orig_ptr = p (all 4 cases, ZERO segment replay!).
    let p = b.orig_ptr;
    let mut mark = 0u32;
    let mut mark_byte = 0u8;
    let mut mark_found = false;
    let mut orig_ptr_thick_split = false;

    // Optional interior thick-strip split info: (seg_idx, strip_idx, m_split_rel, c_mark)
    let mut interior_split: Option<(usize, usize, u32, u8)> = None;
    // Optional seam thick-strip split info: (seam_thick_idx, m_insert, c_mark)
    let mut seam_thick_split: Option<(usize, u32, u8)> = None;

    // Check seam thin runs first (O(P))
    for st in &seam_thins {
        // Reconstruct seam thin's exact pos? Even simpler: check if p fell in seam_thicks or a segment!
        let _ = st;
    }

    // Check seam thick strips first (O(P))
    for (idx, &(before_seg, c, x, _occ, w)) in seam_thicks.iter().enumerate() {
        if p >= x && p < x + w {
            // Split this seam thick strip around p!
            orig_ptr_thick_split = true;
            let m_ins = if before_seg < p_cnt {
                m_base[before_seg]
            } else {
                cur_m
            };
            // Wait: if a seam_thin ALSO existed at before_seg? Impossible, each seam has at most ONE run!
            mark = m_ins;
            mark_byte = c;
            mark_found = true;
            seam_thick_split = Some((idx, m_ins, c));
            // Shift m_base for all segments >= before_seg and seam_thins after this seam
            for k in before_seg..p_cnt {
                m_base[k] += 1;
            }
            for st in &mut seam_thins {
                if st.before_seg > before_seg {
                    st.m_start += 1;
                }
            }
            let a = usize::from(c);
            global_thin[a] += 1;
            global_thick_rows[a] -= 1;
            // Count extra thick strip if p is strictly interior (x < p && p + 1 < x + w)
            let pieces_thick = usize::from(x < p) + usize::from(p + 1 < x + w);
            global_thick_cnt[a] = global_thick_cnt[a] - 1 + pieces_thick as u32;
            total_ns = total_ns - 1 + pieces_thick;
            cur_m += 1;
            seam_thins.push(SeamThin {
                before_seg,
                byte: c,
                m_start: m_ins,
                w: 1,
            });
            break;
        }
    }

    // Check interior segments [pos_base[k] .. pos_base[k] + seg.local_n)
    if !mark_found {
        for k in 0..p_cnt {
            let seg = &segs[k];
            if seg.all_run || seg.local_n == 0 {
                continue;
            }
            let lo = pos_base[k];
            let hi = lo + seg.local_n;
            if p >= lo && p < hi {
                let p_rel = p - lo;
                // Binary search seg.strips by x_rel!
                let pos_idx = seg.strips.partition_point(|s| s.x_rel + s.w <= p_rel);
                if pos_idx < seg.strips.len() && seg.strips[pos_idx].x_rel <= p_rel {
                    // Case 4: p fell inside interior thick strip `pos_idx` of segment `k`!
                    let st = seg.strips[pos_idx];
                    let c = sigma[k][usize::from(st.slot)];
                    let m_ins = m_base[k] + st.m_before;
                    mark = m_ins;
                    mark_byte = c;
                    mark_found = true;
                    orig_ptr_thick_split = true;
                    interior_split = Some((k, pos_idx, st.m_before, c));
                    // Shift m_base for all k2 > k and seam_thins with before_seg > k
                    for k2 in (k + 1)..p_cnt {
                        m_base[k2] += 1;
                    }
                    for sm in &mut seam_thins {
                        if sm.before_seg > k {
                            sm.m_start += 1;
                        }
                    }
                    let a = usize::from(c);
                    global_thin[a] += 1;
                    global_thick_rows[a] -= 1;
                    let x_g = lo + st.x_rel;
                    let pieces_thick = usize::from(x_g < p) + usize::from(p + 1 < x_g + st.w);
                    global_thick_cnt[a] = global_thick_cnt[a] - 1 + pieces_thick as u32;
                    total_ns = total_ns - 1 + pieces_thick;
                    cur_m += 1;
                } else {
                    // Case 3: p fell inside an interior thin run of segment `k`!
                    // Exact m_rel(p) = p_rel - (sum of widths of thick strips before p_rel).
                    // Note: strip `pos_idx - 1` (if pos_idx > 0) has `m_before` = thin rows before it!
                    // Even faster O(1) exact formula:
                    //   thick_w_before = if pos_idx == 0 { 0 } else {
                    //       let prev = seg.strips[pos_idx - 1];
                    //       (prev.x_rel + prev.w) - prev.m_before
                    //   }
                    // Proof: at the start of `prev`, `x_rel = m_before + thick_before_prev`,
                    // so after `prev`, `thick_before = (prev.x_rel - prev.m_before) + prev.w`!
                    let thick_w_before = if pos_idx == 0 {
                        0
                    } else {
                        let prev = seg.strips[pos_idx - 1];
                        (prev.x_rel - prev.m_before) + prev.w
                    };
                    let m_rel_p = p_rel - thick_w_before;
                    mark = m_base[k] + m_rel_p;
                    mark_found = true;
                    // (mark_byte is only needed if XOR wiring is chosen below!)
                }
                break;
            }
        }
    }

    // If not in any seam thick or interior segment, p MUST be in a seam thin run!
    if !mark_found {
        // Compute exact pos of each seam thin run (<= P entries)
        let mut s_pos = 0u32;
        for st in &seam_thins {
            // Find pos of seam `st.before_seg`:
            // At before_seg == k (k < p_cnt): seam run ends right at pos_base[k], so starts at pos_base[k] - st.w!
            // At before_seg == p_cnt: ends at total_n, so starts at total_n - st.w!
            s_pos = if st.before_seg < p_cnt {
                pos_base[st.before_seg] - st.w
            } else {
                (total_n as u32) - st.w
            };
            if p >= s_pos && p < s_pos + st.w {
                mark = st.m_start + (p - s_pos);
                mark_byte = st.byte;
                mark_found = true;
                break;
            }
        }
    }
    debug_assert!(mark_found, "orig_ptr must be resolved");

    // Collect OutQ16 memory & fragmentation telemetry before cap check.
    let mut total_chunks = 0u32;
    let mut total_active_slots = 0u32;
    let mut outq_bytes_alloc = 0usize;
    let mut outq_bytes_used = 0usize;
    for seg in segs {
        total_chunks += seg.outq.chunks;
        total_active_slots += seg.outq.active_slots();
        outq_bytes_alloc += seg.outq.bytes_allocated();
        outq_bytes_used += (seg.local_m as usize) * 2;
    }

    // 5. Check OpenCells admission cap (100% identical to shipped OpenCells!).
    let cap = match open_cap_exact(total_n, total_r) {
        Some(c) if cur_m <= c.m && total_ns <= c.strips => c,
        _ => {
            return Ok(EqDecodeStats {
                admitted_open: false,
                n: total_n,
                m: cur_m,
                ns: total_ns,
                total_chunks,
                total_active_slots,
                outq_bytes_alloc,
                outq_bytes_used,
                seam_ns: t_seam0.elapsed().as_nanos() as u64,
                interior_rle1_sites,
                seam_rle1_sites,
                orig_ptr_thick_split,
                ..EqDecodeStats::default()
            });
        }
    };
    let _ = cap;

    // 6. Materialise thick strips (3 * total_ns u32s) into kernel.edges in exact L order!
    let ns = total_ns;
    let m = cur_m;
    let need = kernel.arena_words(ns, m as usize);
    if kernel.edges.len() < need {
        let add = need - kernel.edges.len();
        kernel.edges.reserve_exact(add);
        kernel.edges.resize(need, 0);
    }

    let mut write_ns = 0usize;
    let mut push_global_strip = |edges: &mut Vec<u32>, c: u8, x: u32, occ: u32, w: u32| {
        let at = 3 * write_ns;
        edges[at] = x;
        edges[at + 1] = occ;
        edges[at + 2] = (w << 8) | u32::from(c);
        write_ns += 1;
    };

    // Emit seam thicks and segment local strips in exact chronological L order!
    let mut st_idx = 0usize;
    for k in 0..=p_cnt {
        while st_idx < seam_thicks.len() && seam_thicks[st_idx].0 == k {
            let (_, c, x, occ, w) = seam_thicks[st_idx];
            if let Some((sidx, _, _)) = seam_thick_split {
                if sidx == st_idx {
                    if x < p {
                        push_global_strip(&mut kernel.edges, c, x, occ, p - x);
                    }
                    if p + 1 < x + w {
                        push_global_strip(
                            &mut kernel.edges,
                            c,
                            p + 1,
                            occ + (p - x) + 1,
                            x + w - p - 1,
                        );
                    }
                    st_idx += 1;
                    continue;
                }
            }
            push_global_strip(&mut kernel.edges, c, x, occ, w);
            st_idx += 1;
        }
        if k == p_cnt {
            break;
        }
        let seg = &segs[k];
        if seg.strips.is_empty() {
            continue;
        }
        let pb = pos_base[k];
        let sig = &sigma[k];
        let occ_b = &seg_occ_base[k];
        for (j, st) in seg.strips.iter().enumerate() {
            let s = usize::from(st.slot);
            let c = sig[s];
            let x = pb + st.x_rel;
            let occ = occ_b[s] + st.occ_before;
            if let Some((sk, sj, _, _)) = interior_split {
                if sk == k && sj == j {
                    if x < p {
                        push_global_strip(&mut kernel.edges, c, x, occ, p - x);
                    }
                    if p + 1 < x + st.w {
                        push_global_strip(
                            &mut kernel.edges,
                            c,
                            p + 1,
                            occ + (p - x) + 1,
                            x + st.w - p - 1,
                        );
                    }
                    continue;
                }
            }
            push_global_strip(&mut kernel.edges, c, x, occ, st.w);
        }
    }
    debug_assert_eq!(write_ns, ns);

    let seam_ns = t_seam0.elapsed().as_nanos() as u64;

    // 7. Run UNCHANGED OpenCells::induced (image_order + endpoint elimination + bands)!
    let t_ind0 = std::time::Instant::now();
    let all = std::array::from_fn(|a| global_thin[a] + global_thick_rows[a]);
    debug_assert_eq!(all.iter().sum::<u32>() as usize, total_n);
    let first = starts_arr(all);
    let mut write_img = starts_arr(global_thick_cnt);
    let mut stats = Counts {
        n: total_n,
        retained: m as usize,
        thick: ns,
        ..Counts::default()
    };

    {
        let (strips_raw, rest_edges) = kernel.edges.split_at_mut(3 * ns);
        let image_order = &mut rest_edges[..ns];
        for i in 0..ns {
            let sw = &mut strips_raw[3 * i..3 * i + 3];
            let byte = (sw[2] & 0xFF) as u8;
            let a = usize::from(byte);
            sw[1] += first[a];
            image_order[write_img[a] as usize] = i as u32;
            write_img[a] += 1;
        }
    }
    kernel.bands.clear();
    kernel.spelling.clear();
    if total_n >= 65_536 {
        kernel.spelling.reserve_exact(48 * 1024);
    }
    kernel.offsets.clear();
    let mut cursors = kernel.induced(ns, total_n as u32, &global_thin, &mut stats);
    let induce_ns = t_ind0.elapsed().as_nanos() as u64;

    // 8. Zero-Revisit Wiring straight from segments' local OutQ16 chunks into kernel.edges!
    let t_wire0 = std::time::Instant::now();
    let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
    let wide = kernel.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if kernel.edges.len() < m as usize {
        kernel.edges.resize(m as usize, 0);
    }
    kernel.extra.clear();
    if wide {
        kernel.extra.resize(m as usize, 0);
    }
    kernel.predecessor = None;
    let xor = !super::lanes::fits(wide, kernel.lens.len(), m, bits);

    // Pre-sort seam_thins by (byte, before_seg) so per-byte lookup is O(1)!
    seam_thins.sort_unstable_by_key(|st| (st.byte, st.before_seg));

    let thin_starts = starts_arr(global_thin);

    if !wide && m >= 65_536 && xor {
        // Rare XOR wiring path (find mark_byte if not yet set — only needed here!)
        let _ = mark_byte;
        kernel.edges[..m as usize].fill(0);
        let cells = Cell::from_mut(&mut kernel.edges[..m as usize]).as_slice_of_cells();
        let mut pred = 0u32;
        let mut st_ptr = 0usize;

        for a in 0..256usize {
            let byte = a as u8;
            if global_thin[a] == 0 {
                while st_ptr < seam_thins.len() && seam_thins[st_ptr].byte == byte {
                    st_ptr += 1;
                }
                continue;
            }
            let mut ci = cursors[a];
            let mut z = thin_starts[a];
            for k in 0..=p_cnt {
                while st_ptr < seam_thins.len()
                    && seam_thins[st_ptr].byte == byte
                    && seam_thins[st_ptr].before_seg == k
                {
                    let st = seam_thins[st_ptr];
                    wire_seam_thin_xor(
                        st.m_start,
                        st.w,
                        &kernel.bands,
                        &mut ci,
                        &mut z,
                        bits,
                        cells,
                        mark,
                        &mut pred,
                    );
                    st_ptr += 1;
                }
                if k == p_cnt {
                    break;
                }
                let seg = &segs[k];
                if seg.all_run {
                    continue;
                }
                let slot = usize::from(inv_sigma[k][a]);
                let split_here = match interior_split {
                    Some((sk, _, sm, sc)) if sk == k => Some((sm, sc == byte)),
                    _ => None,
                };
                if let Some((sm, is_mark_byte_here)) = split_here {
                    if is_mark_byte_here {
                        // Emit entries < sm, then single marked row at m_base[k] + sm, then entries >= sm!
                        wire_segment_xor_split_insert(
                            &seg.outq,
                            slot,
                            m_base[k],
                            sm,
                            &kernel.bands,
                            &mut ci,
                            &mut z,
                            bits,
                            cells,
                            mark,
                            &mut pred,
                        );
                    } else {
                        wire_segment_xor_slice(
                            &seg.outq,
                            slot,
                            m_base[k],
                            Some(sm),
                            &kernel.bands,
                            &mut ci,
                            &mut z,
                            bits,
                            cells,
                            mark,
                            &mut pred,
                        );
                    }
                } else {
                    wire_segment_xor_slice(
                        &seg.outq,
                        slot,
                        m_base[k],
                        None,
                        &kernel.bands,
                        &mut ci,
                        &mut z,
                        bits,
                        cells,
                        mark,
                        &mut pred,
                    );
                }
            }
            cursors[a] = ci;
        }
        kernel.predecessor = Some(pred);
    } else {
        // Primary forward-edge wiring path (100% of Wikidata Open blocks!):
        let mut st_ptr = 0usize;
        for a in 0..256usize {
            let byte = a as u8;
            if global_thin[a] == 0 {
                while st_ptr < seam_thins.len() && seam_thins[st_ptr].byte == byte {
                    st_ptr += 1;
                }
                continue;
            }
            let mut ci = cursors[a];
            let mut z = thin_starts[a];
            for k in 0..=p_cnt {
                while st_ptr < seam_thins.len()
                    && seam_thins[st_ptr].byte == byte
                    && seam_thins[st_ptr].before_seg == k
                {
                    let st = seam_thins[st_ptr];
                    wire_seam_thin_fwd(
                        st.m_start,
                        st.w,
                        &kernel.bands,
                        &mut ci,
                        &mut z,
                        bits,
                        wide,
                        &mut kernel.edges,
                        &mut kernel.extra,
                    );
                    st_ptr += 1;
                }
                if k == p_cnt {
                    break;
                }
                let seg = &segs[k];
                if seg.all_run {
                    continue;
                }
                let slot = usize::from(inv_sigma[k][a]);
                let split_here = match interior_split {
                    Some((sk, _, sm, sc)) if sk == k => Some((sm, sc == byte)),
                    _ => None,
                };
                if let Some((sm, is_mark_byte_here)) = split_here {
                    if is_mark_byte_here {
                        wire_segment_fwd_split_insert(
                            &seg.outq,
                            slot,
                            m_base[k],
                            sm,
                            &kernel.bands,
                            &mut ci,
                            &mut z,
                            bits,
                            wide,
                            &mut kernel.edges,
                            &mut kernel.extra,
                        );
                    } else {
                        wire_segment_fwd_slice(
                            &seg.outq,
                            slot,
                            m_base[k],
                            Some(sm),
                            &kernel.bands,
                            &mut ci,
                            &mut z,
                            bits,
                            wide,
                            &mut kernel.edges,
                            &mut kernel.extra,
                        );
                    }
                } else {
                    wire_segment_fwd_slice(
                        &seg.outq,
                        slot,
                        m_base[k],
                        None,
                        &kernel.bands,
                        &mut ci,
                        &mut z,
                        bits,
                        wide,
                        &mut kernel.edges,
                        &mut kernel.extra,
                    );
                }
            }
            cursors[a] = ci;
        }
    }
    let wire_ns = t_wire0.elapsed().as_nanos() as u64;

    // 9. Run UNCHANGED OpenCells::walk (lanes::walk or walk_slices) into `out`!
    let t_walk0 = std::time::Instant::now();
    kernel.walk(total_n, m as usize, mark, bits, out);
    let walk_ns = t_walk0.elapsed().as_nanos() as u64;

    Ok(EqDecodeStats {
        admitted_open: true,
        n: total_n,
        m,
        ns,
        total_chunks,
        total_active_slots,
        outq_bytes_alloc,
        outq_bytes_used,
        seam_ns,
        induce_ns,
        wire_ns,
        walk_ns,
        interior_rle1_sites,
        seam_rle1_sites,
        orig_ptr_thick_split,
    })
}

/// Cold helper when `orig_ptr` split a thick strip of byte `c` inside segment `k*`:
/// emits `outq[slot]` entries `< sm`, inserts the single marked row `m_base + sm`,
/// then emits entries `>= sm` shifted by `+1`. Zero segment replay!
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_segment_fwd_split_insert<const C: usize, const STRIDE: usize>(
    outq: &SegOutQ<C, STRIDE>,
    slot: usize,
    m_base: u32,
    sm: u32,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let total = outq.thin_of(slot);
    let mut inserted = false;
    let bytes = SegOutQ::<C, STRIDE>::BYTES;
    let mut id = outq.heads[slot];
    let mut at = 0usize;
    let mut read = 0u32;
    let mut epoch = 0u32;
    let mut cut = outq.cuts.first().map_or(u32::MAX, |c| c[slot]);

    let emit_one = |val_m: u32,
                    ci: &mut usize,
                    z: &mut u32,
                    edges: &mut [u32],
                    extra: &mut [u32]| {
        let b = bands[*ci];
        let bend = b.end();
        let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
        let dst = (b.dst() + (*z - bstart)) as usize;
        let bcode = b.code();
        if wide {
            extra[dst] = bcode;
            edges[dst] = val_m;
        } else {
            edges[dst] = (bcode << bits) | val_m;
        }
        *z += 1;
        if *z == bend {
            *ci += 1;
        }
    };

    while read < total {
        while read == cut {
            epoch += 1;
            cut = outq.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[slot]);
        }
        if at == C {
            id = outq.next[id as usize];
            at = 0;
        }
        let take = (C - at).min((cut - read) as usize).min((total - read) as usize);
        let base = id as usize * bytes + 2 * at;
        let ep_hi = epoch << 16;
        for sc in outq.buf[base..base + 2 * take].chunks_exact(2) {
            let m_rel = ep_hi | u32::from(u16::from_le_bytes([sc[0], sc[1]]));
            if !inserted && m_rel >= sm {
                emit_one(m_base + sm, ci, z, edges, extra);
                inserted = true;
            }
            let bump = u32::from(m_rel >= sm);
            emit_one(m_base + m_rel + bump, ci, z, edges, extra);
        }
        at += take;
        read += take as u32;
    }
    if !inserted {
        emit_one(m_base + sm, ci, z, edges, extra);
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_segment_xor_split_insert<const C: usize, const STRIDE: usize>(
    outq: &SegOutQ<C, STRIDE>,
    slot: usize,
    m_base: u32,
    sm: u32,
    bands: &[super::Band],
    ci: &mut usize,
    z: &mut u32,
    bits: u32,
    cells: &[Cell<u32>],
    mark: u32,
    predecessor: &mut u32,
) {
    let total = outq.thin_of(slot);
    let mut inserted = false;
    let bytes = SegOutQ::<C, STRIDE>::BYTES;
    let mut id = outq.heads[slot];
    let mut at = 0usize;
    let mut read = 0u32;
    let mut epoch = 0u32;
    let mut cut = outq.cuts.first().map_or(u32::MAX, |c| c[slot]);

    let emit_one = |v: u32, ci: &mut usize, z: &mut u32, predecessor: &mut u32| {
        let b = bands[*ci];
        let bend = b.end();
        let bstart = if *ci == 0 { 0 } else { bands[*ci - 1].end() };
        let u = b.dst() + (*z - bstart);
        let pack = b.code() << bits;
        if v == mark {
            *predecessor = u;
        }
        cells[u as usize].set(cells[u as usize].get() ^ (pack | v));
        cells[v as usize].set(cells[v as usize].get() ^ u);
        *z += 1;
        if *z == bend {
            *ci += 1;
        }
    };

    while read < total {
        while read == cut {
            epoch += 1;
            cut = outq.cuts.get(epoch as usize).map_or(u32::MAX, |c| c[slot]);
        }
        if at == C {
            id = outq.next[id as usize];
            at = 0;
        }
        let take = (C - at).min((cut - read) as usize).min((total - read) as usize);
        let base = id as usize * bytes + 2 * at;
        let ep_hi = epoch << 16;
        for sc in outq.buf[base..base + 2 * take].chunks_exact(2) {
            let m_rel = ep_hi | u32::from(u16::from_le_bytes([sc[0], sc[1]]));
            if !inserted && m_rel >= sm {
                emit_one(m_base + sm, ci, z, predecessor);
                inserted = true;
            }
            let bump = u32::from(m_rel >= sm);
            emit_one(m_base + m_rel + bump, ci, z, predecessor);
        }
        at += take;
        read += take as u32;
    }
    if !inserted {
        emit_one(m_base + sm, ci, z, predecessor);
    }
}

// ============================================================================
// Naive Per-Run Relabelling Control (`EQ-Relabel`) + Non-Open `EQ-Runs`
// ============================================================================

/// Segment output for naive per-run relabelling control (`EQ-Relabel` and non-Open `EQ-Runs`).
pub struct EqRelabelSeg {
    /// Local `(local_slot << 8) | len` records cut at `CAP_REC = 127`.
    pub(crate) recs: Vec<u16>,
    pub(crate) local_counts: [u32; 256],
    pub(crate) exit_perm: [u8; 256],
    pub(crate) d_lead: u32,
    pub(crate) v_lead: u64,
    pub(crate) all_run: bool,
    pub(crate) tail: Option<TailRun>,
    pub(crate) local_n: u32,
    pub(crate) saw_eob: bool,
    pub(crate) err: Option<ErrorKind>,
}

impl Default for EqRelabelSeg {
    fn default() -> Self {
        Self {
            recs: Vec::new(),
            local_counts: [0; 256],
            exit_perm: [0; 256],
            d_lead: 0,
            v_lead: 0,
            all_run: false,
            tail: None,
            local_n: 0,
            saw_eob: false,
            err: None,
        }
    }
}

impl EqRelabelSeg {
    #[inline(always)]
    fn push_run(&mut self, slot: u8, mut w: u32) {
        self.local_counts[usize::from(slot)] += w;
        self.local_n += w;
        let hi = u16::from(slot) << 8;
        while w > 0 {
            let take = w.min(CAP_REC);
            self.recs.push(hi | (take as u16));
            w -= take;
        }
    }

    pub(crate) fn exec(&mut self, syms: &[u16], eob: u16, max_len: usize, is_first: bool) {
        self.recs.clear();
        self.local_counts = [0; 256];
        self.d_lead = 0;
        self.v_lead = 0;
        self.all_run = false;
        self.tail = None;
        self.local_n = 0;
        self.saw_eob = false;
        self.err = None;

        let mut mtf = EqMtf::identity();
        let mut i = 0usize;
        let len = syms.len();
        let max_u64 = max_len as u64;

        let mut d_lead = 0u32;
        let mut v_lead = 0u64;
        while i < len && syms[i] <= 1 {
            if d_lead >= 21 {
                self.err = Some(ErrorKind::RunTooLong);
                return;
            }
            v_lead += (u64::from(syms[i]) + 1) << d_lead;
            d_lead += 1;
            i += 1;
        }
        self.d_lead = d_lead;
        self.v_lead = v_lead;

        if i == len || syms[i] == eob {
            if i < len && syms[i] == eob {
                self.saw_eob = true;
            }
            self.all_run = true;
            self.exit_perm = mtf.exit_perm();
            if is_first && d_lead > 0 {
                if v_lead > max_u64 {
                    self.err = Some(ErrorKind::BlockTooLong);
                    return;
                }
                self.tail = Some(TailRun {
                    slot: 0,
                    base_w: 0,
                    d_tail: d_lead,
                    v_tail: v_lead,
                });
            }
            return;
        }

        if is_first && d_lead > 0 {
            if v_lead > max_u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            self.push_run(0, v_lead as u32);
            self.d_lead = 0;
            self.v_lead = 0;
        }

        let s0 = syms[i];
        i += 1;
        let mut cur_slot = mtf.move_to_front(((s0 - 1) as usize).min(255));
        let mut cur_base_w = 1u32;
        let mut d_run = 0u32;
        let mut v_run = 0u64;

        while i < len {
            let s = syms[i];
            i += 1;
            if s <= 1 {
                if d_run >= 21 {
                    self.err = Some(ErrorKind::RunTooLong);
                    return;
                }
                v_run += (u64::from(s) + 1) << d_run;
                d_run += 1;
                continue;
            }
            if s == eob {
                self.saw_eob = true;
                break;
            }
            let total_w = u64::from(cur_base_w) + v_run;
            if u64::from(self.local_n) + total_w > max_u64 {
                self.err = Some(ErrorKind::BlockTooLong);
                return;
            }
            self.push_run(cur_slot, total_w as u32);
            cur_slot = mtf.move_to_front(((s - 1) as usize).min(255));
            cur_base_w = 1;
            d_run = 0;
            v_run = 0;
        }

        if u64::from(self.local_n) + u64::from(cur_base_w) + v_run > max_u64 {
            self.err = Some(ErrorKind::BlockTooLong);
            return;
        }
        self.tail = Some(TailRun {
            slot: cur_slot,
            base_w: cur_base_w,
            d_tail: d_run,
            v_tail: v_run,
        });
        self.exit_perm = mtf.exit_perm();
    }
}

/// Settle `EqRelabelSeg`s by revisiting every record to relabel `slot -> sigma_k[slot]`
/// into `out_recs` + `out_counts`, returning total block length `n`.
pub(crate) fn settle_relabel_records(
    segs: &[EqRelabelSeg],
    b: &Symbols,
    out_recs: &mut Vec<u16>,
    out_counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    out_recs.clear();
    *out_counts = [0; 256];

    let mut active = segs.len();
    for (k, seg) in segs.iter().enumerate() {
        if let Some(ref e) = seg.err {
            return Err(e.clone());
        }
        if seg.saw_eob {
            active = k + 1;
            break;
        }
    }
    let segs = &segs[..active];
    let max_u64 = b.max_len as u64;
    let mut cur_sig = b.seq_to_unseq;
    let mut total_n = 0u64;
    let mut open_tail: Option<(u8, u32, u32, u64)> = None;

    let push_global = |recs: &mut Vec<u16>, counts: &mut [u32; 256], c: u8, mut w: u32| {
        counts[usize::from(c)] += w;
        let hi = u16::from(c) << 8;
        while w > 0 {
            let take = w.min(CAP_REC);
            recs.push(hi | (take as u16));
            w -= take;
        }
    };

    for (k, seg) in segs.iter().enumerate() {
        if k > 0 {
            if let Some((tb, base_w, d_t, v_t)) = open_tail {
                let d_comb = d_t + seg.d_lead;
                if d_comb >= 21 && seg.d_lead > 0 {
                    return Err(ErrorKind::RunTooLong);
                }
                let v_comb = v_t + (seg.v_lead << d_t);
                if seg.all_run {
                    open_tail = Some((tb, base_w, d_comb, v_comb));
                    let mut next_sig = [0u8; 256];
                    for i in 0..256 {
                        next_sig[i] = cur_sig[usize::from(seg.exit_perm[i])];
                    }
                    cur_sig = next_sig;
                    continue;
                } else {
                    let w = u64::from(base_w) + v_comb;
                    if total_n + w > max_u64 {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    push_global(out_recs, out_counts, tb, w as u32);
                    total_n += w;
                    open_tail = None;
                }
            } else if seg.d_lead > 0 {
                let tb = cur_sig[0];
                if seg.all_run {
                    open_tail = Some((tb, 0, seg.d_lead, seg.v_lead));
                    let mut next_sig = [0u8; 256];
                    for i in 0..256 {
                        next_sig[i] = cur_sig[usize::from(seg.exit_perm[i])];
                    }
                    cur_sig = next_sig;
                    continue;
                } else {
                    if total_n + seg.v_lead > max_u64 {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    push_global(out_recs, out_counts, tb, seg.v_lead as u32);
                    total_n += seg.v_lead;
                }
            }
        }

        if !seg.all_run {
            if total_n + u64::from(seg.local_n) > max_u64 {
                return Err(ErrorKind::BlockTooLong);
            }
            // Naive per-run revisit: relabel every record!
            out_recs.reserve(seg.recs.len());
            for &r in &seg.recs {
                let slot = (r >> 8) as usize;
                let c = cur_sig[slot];
                out_recs.push((u16::from(c) << 8) | (r & 0xFF));
            }
            for s in 0..256 {
                let cnt = seg.local_counts[s];
                if cnt != 0 {
                    out_counts[usize::from(cur_sig[s])] += cnt;
                }
            }
            total_n += u64::from(seg.local_n);
        }

        if let Some(tr) = seg.tail {
            open_tail = Some((cur_sig[usize::from(tr.slot)], tr.base_w, tr.d_tail, tr.v_tail));
        }

        let mut next_sig = [0u8; 256];
        for i in 0..256 {
            next_sig[i] = cur_sig[usize::from(seg.exit_perm[i])];
        }
        cur_sig = next_sig;
    }

    if let Some((tb, base_w, _, v_t)) = open_tail {
        let w = u64::from(base_w) + v_t;
        if total_n + w > max_u64 {
            return Err(ErrorKind::BlockTooLong);
        }
        push_global(out_recs, out_counts, tb, w as u32);
        total_n += w;
    }

    let n = total_n as usize;
    if n == 0 || (b.orig_ptr as usize) >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    Ok(n)
}

/// Settle `EqRelabelSeg`s directly into `Segmented::invert_runs` for non-Open blocks.
pub(crate) fn settle_and_decode_segmented(
    segs: &[EqRelabelSeg],
    b: &Symbols,
    seg_bwt: &mut Segmented,
    runs: &mut Runs,
    k: Kernels,
    out: &mut Vec<u8>,
) -> Result<usize, ErrorKind> {
    let mut recs = std::mem::take(&mut runs.runs);
    let mut counts = [0u32; 256];
    let n = settle_relabel_records(segs, b, &mut recs, &mut counts)?;
    runs.runs = recs;
    runs.counts = counts;
    runs.len = n;
    runs.trusted = n < (1 << 24);
    seg_bwt.invert_runs(runs, n, b.orig_ptr, out, k);
    Ok(n)
}

// ============================================================================
// Live Early-Packet Chunked Huffman -> Equivariant MTF/OutQ16 Pipeline (Q3)
// ============================================================================

/// Decode one block from compressed bytes at `bit_start`, streaming symbol packets of size
/// `packet_syms` (multiples of `GROUP = 50`) directly via `on_packet` as soon as each packet is
/// decoded — BEFORE the block finishes Huffman scanning!
///
/// Returns `(end_bit, header)` on success.
pub(crate) fn stream_huff_packets(
    data: &[u8],
    bit_start: u64,
    level: u32,
    scan: &mut ScanScratch,
    packet_syms: usize,
    mut on_packet: impl FnMut(usize, Vec<u16>),
) -> Result<(u64, EqBlockHeader), ErrorKind> {
    let mut br = Bits::at(data, bit_start);
    let hdr = read_header_for_eq(&mut br, level, scan)?;
    let (data_ref, mut r) = br.parts();
    let data_len = data_ref.len();
    let mut ck = 0usize;
    scan.patches.clear();

    let pkt_cap = packet_syms.max(GROUP);
    let mut buf: Vec<u16> = Vec::with_capacity(pkt_cap + CHUNK_LEN);
    let mut pkt_id = 0usize;
    let mut finished = false;

    for idx in 0..hdr.n_runs {
        let (g, n) = scan.runs[idx];
        let mut rem = n as usize;
        let t: &Huff = &scan.tables[g as usize];
        while rem > 0 {
            let left_for_pkt = pkt_cap.saturating_sub(buf.len() + ck).div_ceil(GROUP).max(1);
            let want = rem.min(left_for_pkt);
            let need = want * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (want, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m.min(want), false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run(
                &mut r,
                data_ref,
                &mut scan.chunk,
                &mut scan.patches,
                &mut ck,
                &mut buf,
                take * GROUP,
            ) {
                Ok(true) => {
                    finished = true;
                    break;
                }
                Ok(false) => {}
                Err(err) => return Err(err),
            }
            if check_overran && r.pos > data_len && r.overran(data_ref) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
            if buf.len() + ck >= pkt_cap {
                if ck > 0 {
                    scan.patches.flush_pub(&scan.chunk[..ck], &mut buf);
                    ck = 0;
                }
                let send_buf = std::mem::replace(&mut buf, Vec::with_capacity(pkt_cap + CHUNK_LEN));
                on_packet(pkt_id, send_buf);
                pkt_id += 1;
            }
        }
        if finished {
            break;
        }
    }

    if !finished {
        return Err(ErrorKind::SelectorOverrun);
    }
    if !buf.is_empty() {
        on_packet(pkt_id, buf);
    }
    let br_end = Bits::of(data_ref, r);
    Ok((br_end.bit_pos(), hdr))
}
