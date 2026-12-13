#![forbid(unsafe_code)]

//! Track 2 (`B1_Island_Ref`, `T2A_Select_Grid`, `T2B_Compact_Reps`):
//! - Exact port of `island-loans-i9` (`Lap`, `RefTape`, `RefCursor`) for exact reference parity.
//! - Compact alternative representations (`CompactStreamTape`, `CompactInOutTape`) with zero literal
//!   offsets, whole-span commands (no 32-byte command splitting), and optional zero-separate-pool
//!   self-referential in-output donor back-copies (`R_InOut_Donor`).
//! - Selective `(h, min)` Pareto grid builder from `Lap` to map the exact 20 MiB L3 residency
//!   frontier (`loan-residency` #3101).

use crate::util::MaxRun;
use std::collections::HashMap;

/// Exact port of `island-loans-i9`'s dense `Lap`.
pub struct Lap {
    pub bytes: Vec<u8>,
    pub widths: Vec<u32>,
}

impl Lap {
    pub fn from_max_runs(max_runs: &[MaxRun], counts: &[u32; 256], orig_ptr: usize) -> Self {
        let mut col = [0u32; 256];
        let mut sum = 0u32;
        for c in 0..256 {
            col[c] = sum;
            sum += counts[c];
        }
        let n = sum as usize;
        let mut f = vec![(0u32, 0u32, 0u8); n];
        for r in max_runs {
            let c = r.byte as usize;
            let dst = &mut col[c];
            for row in &mut f[r.pos as usize..(r.pos + r.len) as usize] {
                *row = (*dst, r.len, r.byte);
                *dst += 1;
            }
        }
        let mut bytes = vec![0u8; n];
        let mut widths = vec![0u32; n];
        let mut p = orig_ptr;
        for i in (0..n).rev() {
            let (q, w, a) = f[p];
            p = q as usize;
            bytes[i] = a;
            widths[i] = w;
        }
        Self { bytes, widths }
    }

    pub fn pairs(&self, h: u32, min: usize, mut emit: impl FnMut(&[u8], &[u8])) {
        let mut i = 0usize;
        let mut from = 0usize;
        let n = self.bytes.len();
        while i < n {
            if self.widths[i] <= h {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < n && self.widths[i] > h {
                i += 1;
            }
            if i - start >= min {
                emit(&self.bytes[from..start], &self.bytes[start..i]);
                from = i;
            }
        }
        if from < n {
            emit(&self.bytes[from..], &[]);
        }
    }
}

/// Exact port of `island-loans-i9/cursor.rs::classify`.
pub fn classify_rle1(x: &[u8]) -> Vec<usize> {
    let mut i = 0usize;
    let mut result = Vec::new();
    while i + 3 < x.len() {
        let a = x[i];
        if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
            i += 4;
            assert!(i < x.len(), "unfinished RLE1 run at end of block");
            result.push(i);
        }
        i += 1;
    }
    result
}

/// Exact port of `island-loans-i9`'s `Tape` + `Cursor` (`B1_Island_Ref`).
#[derive(Clone, Default)]
pub struct RefIslandItem {
    pub pool: Vec<u8>,
    pub ops: Vec<u32>,
    pub stops: Vec<(u32, u32)>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
    pub literal_bytes: usize,
    pub distinct_wide_bytes: usize,
}

impl RefIslandItem {
    pub fn build(l: &Lap, h: u32, min: usize, crc: u32, cuts: &[usize]) -> Self {
        let mut pool = Vec::new();
        let mut ops = Vec::new();
        let mut dict = HashMap::<Vec<u8>, usize>::new();
        let mut literal_bytes = 0usize;
        let mut distinct_wide_bytes = 0usize;

        let mut put = |w: &[u8], literal: bool| {
            if w.is_empty() {
                return;
            }
            let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
                p
            } else {
                let p = pool.len();
                pool.extend_from_slice(w);
                if literal {
                    literal_bytes += w.len();
                } else {
                    distinct_wide_bytes += w.len();
                    dict.insert(w.to_vec(), p);
                }
                p
            };
            for chunk in w.chunks(32) {
                ops.push(((pos << 6) | chunk.len()) as u32);
                pos += chunk.len();
            }
        };

        l.pairs(h, min, |x, y| {
            put(x, true);
            put(y, false);
        });
        pool.extend_from_slice(&[0u8; 32]);

        let mut stops = Vec::new();
        if !cuts.is_empty() {
            let mut new_ops = Vec::with_capacity(ops.len() + cuts.len());
            let mut i = 0usize;
            for &op in &ops {
                let mut p = op >> 6;
                let end = i + (op & 63) as usize;
                while stops.len() < cuts.len() && cuts[stops.len()] < end {
                    let len = (cuts[stops.len()] - i) as u32;
                    if len > 0 {
                        new_ops.push((p << 6) | len);
                    }
                    p += len;
                    stops.push((new_ops.len() as u32, p));
                    i += len as usize + 1;
                    p += 1;
                }
                if i < end {
                    new_ops.push((p << 6) | ((end - i) as u32));
                }
                i = end;
            }
            assert_eq!(i, l.bytes.len());
            assert_eq!(stops.len(), cuts.len());
            ops = new_ops;
        }

        Self {
            pool,
            ops,
            stops,
            n: l.bytes.len(),
            crc,
            end: None,
            literal_bytes,
            distinct_wide_bytes,
        }
    }

    pub fn programme_bytes(&self) -> usize {
        self.pool.len() + self.ops.len() * 4 + self.stops.len() * 8
    }

    /// Exact logical charge used by `loan-residency` (#3101):
    /// final expanded output + pool + 4*ops + 8*stops (full-pool logical charge).
    pub fn residency_charge(&self, expanded_len: usize) -> usize {
        expanded_len + self.programme_bytes()
    }

    pub fn direct(&self, out: &mut Vec<u8>) {
        out.resize(self.n + 32, 0);
        let mut i = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, offset) in &self.stops {
            let stop = stop as usize;
            i = burst32(&self.ops[start..stop], &self.pool, out, i);
            let byte = out[i - 1];
            let cnt = self.pool[offset as usize] as usize;
            growth += cnt as isize - 1;
            let need = (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[i..i + cnt].fill(byte);
            i += cnt;
            start = stop;
        }
        i = burst32(&self.ops[start..], &self.pool, out, i);
        out.truncate(i);
    }
}

#[inline]
fn burst32(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

/// Whole-span compact command (4 bytes):
/// - For `CompactStreamTape`:
///   - bit 31 == 0: literal copy of `len = raw & 0x7FFF_FFFF` bytes from monotonic `lit_ptr`
///   - bit 31 == 1: wide copy of `len = (raw >> 20) & 0x7FF` bytes (`<= 2047`) from `wide_pool[raw & 0xF_FFFF..]`
/// - For `CompactInOutTape`:
///   - bits 31..30 == 00: literal copy of `len = raw & 0x3FFF_FFFF` bytes from monotonic `lit_ptr`
///   - bits 31..30 == 01: define donor `id = raw & 0x7_FFFF` (19 bits), `len = (raw >> 19) & 0x7FF` (11 bits) from `lit_ptr`
///   - bits 31..30 == 10: back-copy from donor `id = raw & 0x7_FFFF` (19 bits), `len = (raw >> 19) & 0x7FF` (11 bits) in `out`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactCmd(pub u32);

pub const MAX_SPAN_LEN: u32 = 2047;

impl CompactCmd {
    #[inline(always)]
    pub fn literal(len: u32) -> Self {
        debug_assert!(len < (1 << 30));
        Self(len)
    }

    #[inline(always)]
    pub fn wide(off: u32, len: u32) -> Self {
        debug_assert!(off < (1 << 20) && len <= MAX_SPAN_LEN);
        Self((1u32 << 31) | (len << 20) | off)
    }

    #[inline(always)]
    pub fn define_donor(id: u32, len: u32) -> Self {
        debug_assert!(id < (1 << 19) && len <= MAX_SPAN_LEN);
        Self((1u32 << 30) | (len << 19) | id)
    }

    #[inline(always)]
    pub fn ref_donor(id: u32, len: u32) -> Self {
        debug_assert!(id < (1 << 19) && len <= MAX_SPAN_LEN);
        Self((2u32 << 30) | (len << 19) | id)
    }
}

/// Helper to push a wide-pool command, splitting only if `len > 2047` (virtually never).
pub(crate) fn push_wide_cmd(cmds: &mut Vec<CompactCmd>, mut off: u32, mut len: u32) {
    while len > MAX_SPAN_LEN {
        cmds.push(CompactCmd::wide(off, MAX_SPAN_LEN));
        off += MAX_SPAN_LEN;
        len -= MAX_SPAN_LEN;
    }
    if len > 0 {
        cmds.push(CompactCmd::wide(off, len));
    }
}

/// `R_StreamLit`: Monotonic literal stream (zero literal offsets!) + whole-span wide-ref commands +
/// L2-hot per-block wide dictionary + inline count-byte stops `(stop_cmd_idx, count_val)`.
#[derive(Clone, Default)]
pub struct CompactStreamTape {
    pub lit_pool: Vec<u8>,
    pub wide_pool: Vec<u8>,
    pub cmds: Vec<CompactCmd>,
    pub stops: Vec<(u32, u8)>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl CompactStreamTape {
    pub fn empty(crc: u32) -> Self {
        Self {
            lit_pool: vec![0u8; 32],
            wide_pool: vec![0u8; 32],
            cmds: Vec::new(),
            stops: Vec::new(),
            n: 0,
            crc,
            end: None,
        }
    }

    pub fn from_literal_only(raw: &[u8], cuts: &[usize], crc: u32) -> Self {
        let mut lit_pool = Vec::with_capacity(raw.len() + 32);
        let mut cmds = Vec::with_capacity(cuts.len() + 1);
        let mut stops = Vec::with_capacity(cuts.len());
        let mut prev = 0usize;
        for &c in cuts {
            if c > prev {
                lit_pool.extend_from_slice(&raw[prev..c]);
                cmds.push(CompactCmd::literal((c - prev) as u32));
            }
            stops.push((cmds.len() as u32, raw[c]));
            prev = c + 1;
        }
        if prev < raw.len() {
            lit_pool.extend_from_slice(&raw[prev..]);
            cmds.push(CompactCmd::literal((raw.len() - prev) as u32));
        }
        lit_pool.extend_from_slice(&[0u8; 32]);
        Self {
            lit_pool,
            wide_pool: vec![0u8; 32],
            cmds,
            stops,
            n: raw.len(),
            crc,
            end: None,
        }
    }

    /// Build from dense `Lap` (for `(h, min)` Pareto grid and controlled comparison against `RefIslandItem`).
    pub fn from_lap(l: &Lap, h: u32, min: usize, crc: u32, cuts: &[usize]) -> Self {
        let mut lit_pool = Vec::new();
        let mut wide_pool = Vec::new();
        let mut cmds = Vec::new();
        let mut stops = Vec::new();
        let mut dict = HashMap::<Vec<u8>, u32>::new();

        // Collect raw `(is_wide, slice_start_in_lap, len)` spans, then split cleanly at `cuts`!
        let mut cut_idx = 0usize;
        let mut pos_in_lap = 0usize;

        let mut emit_span = |slice: &[u8], is_wide: bool| {
            let mut off = 0usize;
            let len = slice.len();
            while off < len {
                let abs_end = pos_in_lap + len;
                let next_cut = if cut_idx < cuts.len() && cuts[cut_idx] < abs_end {
                    Some(cuts[cut_idx])
                } else {
                    None
                };
                let seg_end = next_cut.map_or(len, |c| c - pos_in_lap);
                let seg = &slice[off..seg_end];
                if !seg.is_empty() {
                    if is_wide && seg.len() >= min {
                        let woff = if let Some(&p) = dict.get(seg) {
                            p
                        } else {
                            let p = wide_pool.len() as u32;
                            wide_pool.extend_from_slice(seg);
                            dict.insert(seg.to_vec(), p);
                            p
                        };
                        push_wide_cmd(&mut cmds, woff, seg.len() as u32);
                    } else {
                        lit_pool.extend_from_slice(seg);
                        let stop_here = stops.last().is_some_and(|&(s, _)| s as usize == cmds.len());
                        if !stop_here {
                            if let Some(last) = cmds.last_mut() {
                                if (last.0 >> 31) == 0 {
                                    last.0 += seg.len() as u32;
                                } else {
                                    cmds.push(CompactCmd::literal(seg.len() as u32));
                                }
                            } else {
                                cmds.push(CompactCmd::literal(seg.len() as u32));
                            }
                        } else {
                            cmds.push(CompactCmd::literal(seg.len() as u32));
                        }
                    }
                }
                if let Some(c) = next_cut {
                    stops.push((cmds.len() as u32, l.bytes[c]));
                    cut_idx += 1;
                    off = (c - pos_in_lap) + 1;
                } else {
                    off = len;
                }
            }
            pos_in_lap += len;
        };

        l.pairs(h, min, |x, y| {
            if !x.is_empty() {
                emit_span(x, false);
            }
            if !y.is_empty() {
                emit_span(y, true);
            }
        });
        assert_eq!(pos_in_lap, l.bytes.len());
        assert_eq!(cut_idx, cuts.len());
        lit_pool.extend_from_slice(&[0u8; 32]);
        wide_pool.extend_from_slice(&[0u8; 32]);

        Self {
            lit_pool,
            wide_pool,
            cmds,
            stops,
            n: l.bytes.len(),
            crc,
            end: None,
        }
    }

    pub fn programme_bytes(&self) -> usize {
        self.lit_pool.len() + self.wide_pool.len() + self.cmds.len() * 4 + self.stops.len() * 5
    }

    pub fn residency_charge(&self, expanded_len: usize) -> usize {
        expanded_len + self.programme_bytes()
    }

    pub fn direct(&self, out: &mut Vec<u8>) {
        out.resize(self.n + 32, 0);
        let mut x = 0usize;
        let mut lit_p = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, cnt_byte) in &self.stops {
            let stop = stop as usize;
            (x, lit_p) = exec_stream_cmds(
                &self.cmds[start..stop],
                &self.lit_pool,
                &self.wide_pool,
                out,
                x,
                lit_p,
            );
            let byte = out[x - 1];
            let cnt = cnt_byte as usize;
            growth += cnt as isize - 1;
            let need = (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[x..x + cnt].fill(byte);
            x += cnt;
            start = stop;
        }
        (x, _) = exec_stream_cmds(
            &self.cmds[start..],
            &self.lit_pool,
            &self.wide_pool,
            out,
            x,
            lit_p,
        );
        out.truncate(x);
    }
}

#[inline]
fn exec_stream_cmds(
    cmds: &[CompactCmd],
    lit_pool: &[u8],
    wide_pool: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lit_p: usize,
) -> (usize, usize) {
    for &c in cmds {
        let raw = c.0;
        if (raw >> 31) == 0 {
            let len = raw as usize;
            let end_x = x + len;
            // Fast 32-byte overlapping burst loop (zero memcpy PLT calls for short islands!).
            let mut s = lit_p;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&lit_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
            lit_p += len;
        } else {
            let mut s = (raw & 0xF_FFFF) as usize;
            let len = ((raw >> 20) & 0x7FF) as usize;
            let end_x = x + len;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&wide_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
        }
    }
    (x, lit_p)
}

/// `R_InOut_Donor`: Zero separate wide-spell pool! First occurrence of each RLE1-clean wide
/// excursion is written inline from `lit_pool` into `out` while recording its live physical
/// address `donor_pos[id] = x`; every subsequent occurrence back-copies straight out of `out`!
#[derive(Clone, Default)]
pub struct CompactInOutTape {
    pub lit_pool: Vec<u8>,
    pub cmds: Vec<CompactCmd>,
    pub stops: Vec<(u32, u8)>,
    pub num_donors: usize,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

impl CompactInOutTape {
    pub fn empty(crc: u32) -> Self {
        Self {
            lit_pool: vec![0u8; 32],
            cmds: Vec::new(),
            stops: Vec::new(),
            num_donors: 0,
            n: 0,
            crc,
            end: None,
        }
    }

    pub fn from_literal_only(raw: &[u8], cuts: &[usize], crc: u32) -> Self {
        let st = CompactStreamTape::from_literal_only(raw, cuts, crc);
        Self {
            lit_pool: st.lit_pool,
            cmds: st.cmds,
            stops: st.stops,
            num_donors: 0,
            n: st.n,
            crc: st.crc,
            end: st.end,
        }
    }

    /// Build from dense `Lap` (controlled comparison against `RefIslandItem` and `CompactStreamTape`).
    pub fn from_lap(l: &Lap, h: u32, min: usize, crc: u32, cuts: &[usize]) -> Self {
        let mut lit_pool = Vec::new();
        let mut cmds = Vec::new();
        let mut stops = Vec::new();
        // Count occurrences of each clean wide segment first so singletons stay plain literals!
        let mut freq = HashMap::<Vec<u8>, u32>::new();
        let mut cut_idx = 0usize;
        let mut pos_in_lap = 0usize;
        let mut raw_segs: Vec<(usize, usize, bool)> = Vec::new();

        l.pairs(h, min, |x, y| {
            for &(slice, is_wide) in &[(x, false), (y, true)] {
                let mut off = 0usize;
                let len = slice.len();
                while off < len {
                    let abs_end = pos_in_lap + len;
                    let next_cut = if cut_idx < cuts.len() && cuts[cut_idx] < abs_end {
                        Some(cuts[cut_idx])
                    } else {
                        None
                    };
                    let seg_end = next_cut.map_or(len, |c| c - pos_in_lap);
                    if seg_end > off {
                        let seg_abs = pos_in_lap + off;
                        let seg_len = seg_end - off;
                        let clean_wide = is_wide && seg_len >= min && seg_len <= MAX_SPAN_LEN as usize;
                        raw_segs.push((seg_abs, seg_len, clean_wide));
                        if clean_wide {
                            *freq.entry(l.bytes[seg_abs..seg_abs + seg_len].to_vec()).or_insert(0) += 1;
                        }
                    }
                    if let Some(c) = next_cut {
                        raw_segs.push((c, 0, false)); // sentinel for stop at `c`
                        cut_idx += 1;
                        off = (c - pos_in_lap) + 1;
                    } else {
                        off = len;
                    }
                }
                pos_in_lap += len;
            }
        });
        assert_eq!(pos_in_lap, l.bytes.len());
        assert_eq!(cut_idx, cuts.len());

        let mut donor_ids = HashMap::<Vec<u8>, u32>::new();
        let mut next_id = 0u32;

        for (seg_abs, seg_len, clean_wide) in raw_segs {
            if seg_len == 0 {
                stops.push((cmds.len() as u32, l.bytes[seg_abs]));
                continue;
            }
            let seg = &l.bytes[seg_abs..seg_abs + seg_len];
            if clean_wide && freq.get(seg).copied().unwrap_or(0) >= 2 && next_id < (1 << 19) {
                if let Some(&id) = donor_ids.get(seg) {
                    cmds.push(CompactCmd::ref_donor(id, seg_len as u32));
                } else {
                    let id = next_id;
                    next_id += 1;
                    donor_ids.insert(seg.to_vec(), id);
                    lit_pool.extend_from_slice(seg);
                    cmds.push(CompactCmd::define_donor(id, seg_len as u32));
                }
            } else {
                lit_pool.extend_from_slice(seg);
                let stop_here = stops.last().is_some_and(|&(s, _)| s as usize == cmds.len());
                if !stop_here {
                    if let Some(last) = cmds.last_mut() {
                        if (last.0 >> 30) == 0 {
                            last.0 += seg_len as u32;
                        } else {
                            cmds.push(CompactCmd::literal(seg_len as u32));
                        }
                    } else {
                        cmds.push(CompactCmd::literal(seg_len as u32));
                    }
                } else {
                    cmds.push(CompactCmd::literal(seg_len as u32));
                }
            }
        }
        lit_pool.extend_from_slice(&[0u8; 32]);

        Self {
            lit_pool,
            cmds,
            stops,
            num_donors: next_id as usize,
            n: l.bytes.len(),
            crc,
            end: None,
        }
    }

    pub fn programme_bytes(&self) -> usize {
        self.lit_pool.len() + self.cmds.len() * 4 + self.stops.len() * 5
    }

    pub fn residency_charge(&self, expanded_len: usize) -> usize {
        expanded_len + self.programme_bytes() + self.num_donors * 4
    }

    pub fn direct(&self, out: &mut Vec<u8>, donor_pos: &mut Vec<u32>) {
        out.resize(self.n + 32, 0);
        if donor_pos.len() < self.num_donors {
            donor_pos.resize(self.num_donors, 0);
        }
        let mut x = 0usize;
        let mut lit_p = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, cnt_byte) in &self.stops {
            let stop = stop as usize;
            (x, lit_p) = exec_inout_cmds(
                &self.cmds[start..stop],
                &self.lit_pool,
                out,
                donor_pos,
                x,
                lit_p,
            );
            let byte = out[x - 1];
            let cnt = cnt_byte as usize;
            growth += cnt as isize - 1;
            let need = (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[x..x + cnt].fill(byte);
            x += cnt;
            start = stop;
        }
        (x, _) = exec_inout_cmds(
            &self.cmds[start..],
            &self.lit_pool,
            out,
            donor_pos,
            x,
            lit_p,
        );
        out.truncate(x);
    }
}

#[inline]
fn exec_inout_cmds(
    cmds: &[CompactCmd],
    lit_pool: &[u8],
    dst: &mut [u8],
    donor_pos: &mut [u32],
    mut x: usize,
    mut lit_p: usize,
) -> (usize, usize) {
    for &c in cmds {
        let raw = c.0;
        let tag = raw >> 30;
        if tag == 0 {
            let len = raw as usize;
            let end_x = x + len;
            let mut s = lit_p;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&lit_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
            lit_p += len;
        } else if tag == 1 {
            let id = (raw & 0x7_FFFF) as usize;
            let len = ((raw >> 19) & 0x7FF) as usize;
            donor_pos[id] = x as u32;
            let end_x = x + len;
            let mut s = lit_p;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&lit_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
            lit_p += len;
        } else {
            let id = (raw & 0x7_FFFF) as usize;
            let len = ((raw >> 19) & 0x7FF) as usize;
            let mut s = donor_pos[id] as usize;
            let end_x = x + len;
            // Donor was written strictly before `x`, so `s + len <= x`.
            // When `x - s >= 32`, 32-byte non-overlapping bursts are safe even past `end_x`
            // because `s + 32 <= x` guarantees `[s..s+32]` never overlaps `[d..d+32]`!
            if x - s >= 32 {
                let mut d = x;
                while d < end_x {
                    dst.copy_within(s..s + 32, d);
                    d += 32;
                    s += 32;
                }
            } else {
                dst.copy_within(s..s + len, x);
            }
            x = end_x;
        }
    }
    (x, lit_p)
}

/// `R_PackedPair`: Compact alternating-pair representation derived directly from `CompactStreamTape`.
/// Encodes each `(lit_len, optional_wide_cmd)` step using 1-byte varint literal lengths (`0..=253`
/// in 1 byte, `254` + `u16`, `255` + `u32`) paired with a single `u32` whole-span wide reference
/// (`0` = no wide ref, e.g., before an RLE1 stop or at end of block).
/// Eliminates the 4-byte command overhead on literal islands (~22+ MB x4 saved vs `StreamLit`).
#[derive(Clone, Default)]
pub struct CompactPackedTape {
    pub lit_pool: Vec<u8>,
    pub wide_pool: Vec<u8>,
    pub lit_lens: Vec<u8>,
    pub wide_cmds: Vec<u32>,
    pub stops: Vec<(u32, u8)>,
    pub n: usize,
    pub crc: u32,
    pub end: Option<u32>,
}

fn push_varlen(buf: &mut Vec<u8>, len: u32) {
    if len <= 253 {
        buf.push(len as u8);
    } else if len <= u16::MAX as u32 {
        buf.push(254);
        buf.extend_from_slice(&(len as u16).to_le_bytes());
    } else {
        buf.push(255);
        buf.extend_from_slice(&len.to_le_bytes());
    }
}

#[inline(always)]
fn read_varlen(buf: &[u8], idx: &mut usize) -> usize {
    let b = buf[*idx];
    *idx += 1;
    if b <= 253 {
        b as usize
    } else if b == 254 {
        let v = u16::from_le_bytes([buf[*idx], buf[*idx + 1]]) as usize;
        *idx += 2;
        v
    } else {
        let v = u32::from_le_bytes([buf[*idx], buf[*idx + 1], buf[*idx + 2], buf[*idx + 3]]) as usize;
        *idx += 4;
        v
    }
}

impl CompactPackedTape {
    /// Convert any `CompactStreamTape` losslessly into `CompactPackedTape` in a single linear pass.
    pub fn from_stream_tape(st: &CompactStreamTape) -> Self {
        let mut lit_lens = Vec::with_capacity(st.cmds.len() / 2 + 16);
        let mut wide_cmds = Vec::with_capacity(st.cmds.len() / 2 + 16);
        let mut stops = Vec::with_capacity(st.stops.len());

        let mut stop_i = 0usize;
        let mut ci = 0usize;
        let ncmds = st.cmds.len();

        while ci < ncmds || stop_i < st.stops.len() {
            while stop_i < st.stops.len() && st.stops[stop_i].0 as usize == ci {
                stops.push((wide_cmds.len() as u32, st.stops[stop_i].1));
                stop_i += 1;
            }
            if ci >= ncmds {
                break;
            }
            let next_stop_ci = if stop_i < st.stops.len() {
                st.stops[stop_i].0 as usize
            } else {
                ncmds
            };
            let mut lit_len = 0u32;
            while ci < next_stop_ci && (st.cmds[ci].0 >> 31) == 0 {
                lit_len += st.cmds[ci].0;
                ci += 1;
            }
            let wcmd = if ci < next_stop_ci && (st.cmds[ci].0 >> 31) != 0 {
                let raw = st.cmds[ci].0 & 0x7FFF_FFFF;
                debug_assert!(raw != 0, "wide cmd must have non-zero len");
                ci += 1;
                raw
            } else {
                0u32
            };
            push_varlen(&mut lit_lens, lit_len);
            wide_cmds.push(wcmd);
        }

        Self {
            lit_pool: st.lit_pool.clone(),
            wide_pool: st.wide_pool.clone(),
            lit_lens,
            wide_cmds,
            stops,
            n: st.n,
            crc: st.crc,
            end: st.end,
        }
    }

    pub fn programme_bytes(&self) -> usize {
        self.lit_pool.len()
            + self.wide_pool.len()
            + self.lit_lens.len()
            + self.wide_cmds.len() * 4
            + self.stops.len() * 5
    }

    pub fn residency_charge(&self, expanded_len: usize) -> usize {
        expanded_len + self.programme_bytes()
    }

    pub fn direct(&self, out: &mut Vec<u8>) {
        out.resize(self.n + 32, 0);
        let mut x = 0usize;
        let mut lit_p = 0usize;
        let mut len_i = 0usize;
        let mut start = 0usize;
        let mut growth = 0isize;
        for &(stop, cnt_byte) in &self.stops {
            let stop = stop as usize;
            (x, lit_p, len_i) = exec_packed_cmds(
                &self.wide_cmds[start..stop],
                &self.lit_lens,
                &self.lit_pool,
                &self.wide_pool,
                out,
                x,
                lit_p,
                len_i,
            );
            let byte = out[x - 1];
            let cnt = cnt_byte as usize;
            growth += cnt as isize - 1;
            let need = (self.n as isize + growth) as usize + 32;
            if out.len() < need {
                out.resize(need, 0);
            }
            out[x..x + cnt].fill(byte);
            x += cnt;
            start = stop;
        }
        (x, _, _) = exec_packed_cmds(
            &self.wide_cmds[start..],
            &self.lit_lens,
            &self.lit_pool,
            &self.wide_pool,
            out,
            x,
            lit_p,
            len_i,
        );
        out.truncate(x);
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn exec_packed_cmds(
    wcmds: &[u32],
    lit_lens: &[u8],
    lit_pool: &[u8],
    wide_pool: &[u8],
    dst: &mut [u8],
    mut x: usize,
    mut lit_p: usize,
    mut len_i: usize,
) -> (usize, usize, usize) {
    for &wraw in wcmds {
        let llen = read_varlen(lit_lens, &mut len_i);
        if llen > 0 {
            let end_x = x + llen;
            let mut s = lit_p;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&lit_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
            lit_p += llen;
        }
        if wraw != 0 {
            let mut s = (wraw & 0xF_FFFF) as usize;
            let wlen = ((wraw >> 20) & 0x7FF) as usize;
            let end_x = x + wlen;
            let mut d = x;
            while d < end_x {
                dst[d..d + 32].copy_from_slice(&wide_pool[s..s + 32]);
                d += 32;
                s += 32;
            }
            x = end_x;
        }
    }
    (x, lit_p, len_i)
}
