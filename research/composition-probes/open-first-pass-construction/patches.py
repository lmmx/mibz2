#!/usr/bin/env python3
"""Arm-specific source overlays for decoder-composition--open-first-pass-construction.

No new `unsafe` blocks are introduced; `a5_flat_fused` and `a7_swar_fused` add two lines inside existing `unsafe fn front_avx2*` (B5 scrutiny required before any production port).
"""

from pathlib import Path


def replace_once(text: str, old: str, new: str, label: str = "") -> str:
    """Replace exactly one occurrence of `old` with `new`, raising on mismatch."""
    n = text.count(old)
    if n != 1:
        raise RuntimeError(f"Expected 1 occurrence of {label or old[:60]!r}, found {n}")
    return text.replace(old, new, 1)


def patch_a1_stride(src: Path) -> None:
    """Coprime non-aliasing chunk stride: STRIDE = 1056 -> 2112 B = 33 * 64 B, gcd(33, 64) == 1."""
    outq = src / "open" / "outq.rs"
    t = outq.read_text()
    t = replace_once(
        t,
        "pub(super) const STRIDE: usize = 1024;",
        "pub(super) const STRIDE: usize = 1056;",
        "outq STRIDE",
    )
    outq.write_text(t)


def patch_a1_w1(src: Path) -> None:
    """Fast-path 2-byte store for w == 1 singletons (75.3% of all thin runs) in process_chunk_slot8."""
    open_rs = src / "open.rs"
    t = open_rs.read_text()
    t = replace_once(
        t,
        """                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;""",
        """                let cur = s.cur as usize;
                if w == 1 {
                    let b = (m as u16).to_le_bytes();
                    out[cur] = b[0];
                    out[cur + 1] = b[1];
                } else {
                    outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                }
                slots[a].cur = next_cur;""",
        "process_chunk_slot8 w==1",
    )
    open_rs.write_text(t)


def patch_a1_w124(src: Path) -> None:
    """Exact-width fast paths: w==1 (2B, 75.3%), w==2 (4B, 11.1%), w<=4 (8B, 6.1%), else 32B."""
    open_rs = src / "open.rs"
    t = open_rs.read_text()
    t = replace_once(
        t,
        """                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;""",
        """                let cur = s.cur as usize;
                if w == 1 {
                    out[cur..cur + 2].copy_from_slice(&(m as u16).to_le_bytes());
                } else if w == 2 {
                    let v = (m as u16 as u32) | ((m.wrapping_add(1) as u16 as u32) << 16);
                    out[cur..cur + 4].copy_from_slice(&v.to_le_bytes());
                } else if w <= 4 {
                    let v = u64::from(m as u16)
                        | (u64::from(m.wrapping_add(1) as u16) << 16)
                        | (u64::from(m.wrapping_add(2) as u16) << 32)
                        | (u64::from(m.wrapping_add(3) as u16) << 48);
                    out[cur..cur + 8].copy_from_slice(&v.to_le_bytes());
                } else {
                    outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                }
                slots[a].cur = next_cur;""",
        "process_chunk_slot8 w124",
    )
    open_rs.write_text(t)


def patch_a3_flat(src: Path) -> None:
    """Apply exact contiguous-bucket flat OutQ.

    1. Pass 1a: linear sequential scan over `records` counting `thin[256]`, `thick[256]`,
       `thick_rows[256]`, `m`, `mark`, `mark_byte`, `ns` and extracting `strips_raw`.
       Early cap check before touching `out`.
    2. Compute exact contiguous bucket offsets `start[a] = 2 * prefix_sum(thin[0..a])` in `out`.
       If `2 * m + 32 <= out.len()` (100% of Wikidata Open blocks; m <= 0.27*n => 2*m <= 0.54*n),
       scatter thin ranks directly into flat `out[start[a]..]` (zero chunks, zero Spill::next,
       zero 2 KiB waste, +126 KiB/block more dead tail for OSF FlatSlice).
    3. Direct flat wiring: each byte's queue is a single contiguous `&[u8]` slice split only at
       at most 3 epoch boundaries, feeding the exact same SIMD `fill_fwd_overlap`.
    4. Exact fallback to shipped OutQ16 whenever `2 * m + 32 > out.len()` or `!injective` or
       `limit != LIMIT` or `!QUEUE`.
    """
    # 1. Add flat mode support to outq.rs
    outq = src / "open" / "outq.rs"
    qt = outq.read_text()
    qt = replace_once(
        qt,
        """pub(super) struct Heads {
    heads: [u32; 256],
    in_out: u32,
    /// the chunks the queues used, so the tail past them is dead (`out-scratch-flat`)
    #[cfg(feature = "out-scratch-flat")]
    used_chunks: u32,
}""",
        """pub(super) struct Heads {
    heads: [u32; 256],
    in_out: u32,
    pub(super) flat: bool,
    pub(super) flat_starts: [u32; 256],
    pub(super) flat_thin: [u32; 256],
    pub(super) flat_used_bytes: usize,
    /// the chunks the queues used, so the tail past them is dead (`out-scratch-flat`)
    #[cfg(feature = "out-scratch-flat")]
    used_chunks: u32,
}""",
        "Heads struct",
    )
    qt = replace_once(
        qt,
        """    pub(super) fn free_offset(&self, stride: usize) -> usize {
        (self.used_chunks.min(self.in_out) as usize) * 2 * stride
    }""",
        """    pub(super) fn free_offset(&self, stride: usize) -> usize {
        if self.flat {
            self.flat_used_bytes
        } else {
            (self.used_chunks.min(self.in_out) as usize) * 2 * stride
        }
    }""",
        "free_offset",
    )
    assert (
        qt.count("""    pub(super) fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
            #[cfg(feature = "out-scratch-flat")]
            used_chunks: self.chunks,
        }
    }""")
        == 2
    ), "expected 2 heads() defs in outq.rs"
    qt = qt.replace(
        """    pub(super) fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
            #[cfg(feature = "out-scratch-flat")]
            used_chunks: self.chunks,
        }
    }""",
        """    pub(super) fn heads(&self) -> Heads {
        Heads {
            heads: self.heads,
            in_out: self.in_out,
            flat: false,
            flat_starts: [0; 256],
            flat_thin: [0; 256],
            flat_used_bytes: 0,
            #[cfg(feature = "out-scratch-flat")]
            used_chunks: self.chunks,
        }
    }""",
    )
    # Add flat helper methods to outq.rs
    flat_helpers = """
pub(super) fn flat_heads(starts: [u32; 256], thin: [u32; 256], used_bytes: usize) -> Heads {
    Heads {
        heads: [NONE; 256],
        in_out: 0,
        flat: true,
        flat_starts: starts,
        flat_thin: thin,
        flat_used_bytes: used_bytes,
        #[cfg(feature = "out-scratch-flat")]
        used_chunks: 0,
    }
}

pub(super) fn spill_reset_cuts(spill: &mut Spill) {
    spill.ovf.clear();
    spill.cuts.clear();
}

pub(super) fn spill_push_cut(spill: &mut Spill, cut: [u32; 256]) {
    spill.cuts.push(cut);
}

pub(super) struct FlatReader<'a> {
    out: &'a [u8],
    spill: &'a Spill,
    a: usize,
    base: usize,
    read: u32,
    epoch: u32,
    cut: u32,
    cur: &'a [u8],
}

impl<'a> FlatReader<'a> {
    #[inline(always)]
    pub(super) fn new(out: &'a [u8], spill: &'a Spill, heads: &Heads, a: usize) -> Self {
        let base = heads.flat_starts[a] as usize;
        let total = heads.flat_thin[a];
        let mut epoch = 0u32;
        let mut cut = spill.cuts.first().map_or(total, |c| c[a]);
        while cut == 0 && epoch < spill.cuts.len() as u32 {
            epoch += 1;
            cut = spill.cuts.get(epoch as usize).map_or(total, |c| c[a]);
        }
        let end = cut.min(total);
        let cur = &out[base..base + (end as usize) * 2];
        FlatReader {
            out,
            spill,
            a,
            base,
            read: end,
            epoch,
            cut: end,
            cur,
        }
    }

    #[cold]
    #[inline(never)]
    fn refill(&mut self, total: u32) {
        let prev = self.read;
        while self.read == self.cut {
            self.epoch += 1;
            self.cut = self
                .spill
                .cuts
                .get(self.epoch as usize)
                .map_or(total, |c| c[self.a])
                .min(total);
        }
        let start = self.base + (prev as usize) * 2;
        let end = self.base + (self.cut as usize) * 2;
        self.cur = &self.out[start..end];
        self.read = self.cut;
    }

    #[inline(always)]
    pub(super) fn wire(&mut self, dst: &mut [u32], pack: u32, total: u32) {
        let bytes_need = dst.len() * 2;
        if bytes_need <= self.cur.len() {
            let (src, rest) = self.cur.split_at(bytes_need);
            self.cur = rest;
            fill_fwd_overlap(dst, src, pack | (self.epoch << 16));
        } else {
            self.wire_slow(dst, pack, total);
        }
    }

    #[cold]
    #[inline(never)]
    fn wire_slow(&mut self, mut dst: &mut [u32], pack: u32, total: u32) {
        while !dst.is_empty() {
            if self.cur.is_empty() {
                self.refill(total);
            }
            let take = dst.len().min(self.cur.len() / 2);
            let (src, rest) = self.cur.split_at(take * 2);
            self.cur = rest;
            let (now, drest) = dst.split_at_mut(take);
            fill_fwd_overlap(now, src, pack | (self.epoch << 16));
            dst = drest;
        }
    }
}
"""
    qt = qt + flat_helpers
    outq.write_text(qt)

    # 2. Wire flat first pass + flat forward wiring into open.rs
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    ot = replace_once(
        ot,
        """        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {""",
        """        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_flat(records, p, cap, &mut out[..])
        } else {""",
        "construct_first dispatch",
    )
    ot = replace_once(
        ot,
        """    /// Fast 100% safe first pass for injective `Runs` (`limit == LIMIT`, `QUEUE == true`):""",
        """    /// Exact contiguous-bucket flat first pass: Pass 1a counts `thin[256]` and extracts
    /// thick strips sequentially (refusing over-cap blocks before touching `out`); Pass 1b
    /// scatters thin ranks directly into exact contiguous buckets `out[start[a]..]` (zero
    /// chunks, zero `Spill::next`, zero 2 KiB waste). Falls back to `construct_first_slot8`
    /// only if `2 * m + 32 > out.len()` (never on Wikidata Open blocks).
    #[inline(never)]
    fn construct_first_flat(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> (First, usize, outq::Heads, bool) {
        let mut thin = [0u32; 256];
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        // Pass 1a: linear count + strip extraction (zero random writes to `out`)
        while i < total_recs {
            let rec = records[i];
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            i += 1;
            if w <= LIMIT {
                if p.wrapping_sub(pos) < w {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
                thin[a] += w;
                m += w;
                pos += w;
            } else {
                let mut width = w;
                if width == 127 {
                    let c_hi = rec & 0xFF00;
                    while i < total_recs && (records[i] & 0xFF00) == c_hi {
                        width += u32::from(records[i] & 0xFF);
                        i += 1;
                        st.merged += 1;
                    }
                }
                if p.wrapping_sub(pos) >= width {
                    st.push_strip(a as u8, pos, width, thin[a]);
                } else {
                    let end = pos + width;
                    if pos < p {
                        st.push_strip(a as u8, pos, p - pos, thin[a]);
                    }
                    st.mark = m;
                    st.mark_byte = a as u8;
                    thin[a] += 1;
                    m += 1;
                    if p + 1 < end {
                        st.push_strip(a as u8, p + 1, end - p - 1, thin[a]);
                    }
                }
                pos += width;
            }
        }
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        if m > cap.m || st.ns > cap.strips {
            return (f, st.ns, outq::flat_heads([0; 256], thin, 0), true);
        }
        let used_bytes = (m as usize) * 2;
        if used_bytes + 32 > out.len() {
            return self.construct_first_slot8(records, p, cap, out);
        }
        // Compute exact contiguous byte offsets
        let mut starts_b = [0u32; 256];
        let mut cur_b = 0u32;
        for a in 0..256 {
            starts_b[a] = cur_b;
            cur_b += thin[a] * 2;
        }
        let mut curs = starts_b;
        outq::spill_reset_cuts(&mut self.spill);
        // Pass 1b: scatter into flat contiguous buckets in `out`
        let (mut i, mut m2, mut pos2) = (0usize, 0u32, 0u32);
        const BATCH: usize = 256;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos2 > p || (p - pos2) >= chunk_recs * 127;
            let no_epoch = (m2 & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            let slice = &records[..end_i];
            if no_mark && no_epoch {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let cur = curs[a] as usize;
                        if w == 1 {
                            let b = (m2 as u16).to_le_bytes();
                            out[cur] = b[0];
                            out[cur + 1] = b[1];
                        } else if w == 2 {
                            let v = (m2 as u16 as u32) | ((m2.wrapping_add(1) as u16 as u32) << 16);
                            out[cur..cur + 4].copy_from_slice(&v.to_le_bytes());
                        } else {
                            let mut dst = &mut out[cur..cur + (w as usize) * 2];
                            let mut v = m2 as u16;
                            while dst.len() >= 2 {
                                let b = v.to_le_bytes();
                                dst[0] = b[0];
                                dst[1] = b[1];
                                dst = &mut dst[2..];
                                v = v.wrapping_add(1);
                            }
                        }
                        curs[a] = (cur + (w as usize) * 2) as u32;
                        m2 += w;
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        pos2 += width;
                    }
                }
            } else {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let mut left = w;
                        let mut cur = curs[a] as usize;
                        while left > 0 {
                            let b = (m2 as u16).to_le_bytes();
                            out[cur] = b[0];
                            out[cur + 1] = b[1];
                            cur += 2;
                            m2 += 1;
                            left -= 1;
                            if m2 % outq::EPOCH == 0 {
                                curs[a] = cur as u32;
                                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        curs[a] = cur as u32;
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        if p.wrapping_sub(pos2) < width {
                            let cur = curs[a] as usize;
                            let b = (m2 as u16).to_le_bytes();
                            out[cur] = b[0];
                            out[cur + 1] = b[1];
                            curs[a] = (cur + 2) as u32;
                            m2 += 1;
                            if m2 % outq::EPOCH == 0 {
                                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        pos2 += width;
                    }
                }
            }
        }
        (f, st.ns, outq::flat_heads(starts_b, thin, used_bytes), false)
    }

    /// Fast 100% safe first pass for injective `Runs` (`limit == LIMIT`, `QUEUE == true`):""",
        "insert construct_first_flat",
    )
    # Handle heads.flat in wire_fwd_edges and wire_xor_edges
    ot = replace_once(
        ot,
        """fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0;""",
        """fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    if heads.flat {
        let mut k = 0;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
            let bslice = &bands[cursors[a]..end];
            if bslice.is_empty() {
                continue;
            }
            let total = heads.flat_thin[a];
            let mut queue = outq::FlatReader::new(out, spill, heads, a);
            for &b in bslice {
                let bend = b.end();
                let span = (bend - k) as usize;
                let dst = b.dst() as usize;
                let bcode = b.code();
                let pack = if wide { 0 } else { bcode << bits };
                if wide {
                    extra[dst..dst + span].fill(bcode);
                }
                queue.wire(&mut edges[dst..dst + span], pack, total);
                k = bend;
            }
        }
        return;
    }
    let mut k = 0;""",
        "wire_fwd_edges flat branch",
    )
    # Make sure XOR fallback doesn't trigger on heads.flat (always false on Wikidata since lanes::fits is true)
    ot = replace_once(
        ot,
        "if QUEUE && !wide && m >= 65_536 && xor {",
        "if QUEUE && !heads.flat && !wide && m >= 65_536 && xor {",
        "wire_xor guard",
    )
    open_rs.write_text(ot)


def patch_a2_l1stage(src: Path) -> None:
    """Apply L1-resident 256x16-rank write-combining staging over flat buckets.

    - Pass 1a: sequential count + thick strips -> exact `starts_b[a]` in `out[0..2*m]`.
    - Pass 1b: write thin runs into L1-resident `stage: [[u16; 32]; 256]` (16 KiB in L1d, 4 pages!),
      flushing aligned 32-byte lines (`16 u16`s) to `out[curs[a]..]` ONLY when `fill[a] >= 16`!
    - Final flush of remaining `<16` entries per active byte at end of Pass 1b.
    Zero 256-way scattered writes per run (~10x fewer writes to `out`), zero 2 KiB chunks,
    zero `Spill::next`, zero 4K-aliasing, +126 KiB dead tail for OSF FlatSlice!
    """
    # Start from a3_flat's outq + wire infrastructure, then replace Pass 1b with L1 staging!
    patch_a3_flat(src)
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    old_pass1b = """        let mut curs = starts_b;
        outq::spill_reset_cuts(&mut self.spill);
        // Pass 1b: scatter into flat contiguous buckets in `out`"""
    # Replace the whole Pass 1b body cleanly
    idx_start = ot.index(old_pass1b)
    idx_end = ot.index(
        "        (f, st.ns, outq::flat_heads(starts_b, thin, used_bytes), false)\n    }",
        idx_start,
    )
    new_pass1b = """        let mut curs = starts_b;
        outq::spill_reset_cuts(&mut self.spill);
        // Pass 1b: L1d-resident write-combining staging (`256 * 32 * 2 B = 16 KiB`, 4 pages)
        // Flushes exact 32-byte lines (16 ranks) to flat `out[curs[a]..]` only when `fill[a] >= 16`.
        let mut stage = [[0u16; 32]; 256];
        let mut fill = [0u8; 256];
        #[inline(always)]
        fn flush16(out: &mut [u8], curs: &mut [u32; 256], stage: &mut [[u16; 32]; 256], fill: &mut [u8; 256], a: usize) {
            let cur = curs[a] as usize;
            let s = &mut stage[a];
            let dst: &mut [u8; 32] = (&mut out[cur..cur + 32]).try_into().unwrap();
            for j in 0..4 {
                let v = u64::from(s[j * 4])
                    | (u64::from(s[j * 4 + 1]) << 16)
                    | (u64::from(s[j * 4 + 2]) << 32)
                    | (u64::from(s[j * 4 + 3]) << 48);
                dst[j * 8..j * 8 + 8].copy_from_slice(&v.to_le_bytes());
            }
            let rem = fill[a] as usize - 16;
            for j in 0..rem {
                s[j] = s[16 + j];
            }
            fill[a] = rem as u8;
            curs[a] = (cur + 32) as u32;
        }
        let (mut i, mut m2, mut pos2) = (0usize, 0u32, 0u32);
        const BATCH: usize = 256;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos2 > p || (p - pos2) >= chunk_recs * 127;
            let no_epoch = (m2 & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            let slice = &records[..end_i];
            if no_mark && no_epoch {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let f0 = fill[a] as usize;
                        let s = &mut stage[a];
                        if w == 1 {
                            s[f0] = m2 as u16;
                        } else {
                            let base = m2 as u16;
                            for k in 0..w as usize {
                                s[f0 + k] = base.wrapping_add(k as u16);
                            }
                        }
                        let nf = f0 + w as usize;
                        fill[a] = nf as u8;
                        if nf >= 16 {
                            flush16(out, &mut curs, &mut stage, &mut fill, a);
                        }
                        m2 += w;
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        pos2 += width;
                    }
                }
            } else {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let mut left = w;
                        while left > 0 {
                            let f0 = fill[a] as usize;
                            stage[a][f0] = m2 as u16;
                            let nf = f0 + 1;
                            fill[a] = nf as u8;
                            if nf >= 16 {
                                flush16(out, &mut curs, &mut stage, &mut fill, a);
                            }
                            m2 += 1;
                            left -= 1;
                            if m2 % outq::EPOCH == 0 {
                                let cut = std::array::from_fn(|k| ((curs[k] - starts_b[k]) >> 1) + u32::from(fill[k]));
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        if p.wrapping_sub(pos2) < width {
                            let f0 = fill[a] as usize;
                            stage[a][f0] = m2 as u16;
                            let nf = f0 + 1;
                            fill[a] = nf as u8;
                            if nf >= 16 {
                                flush16(out, &mut curs, &mut stage, &mut fill, a);
                            }
                            m2 += 1;
                            if m2 % outq::EPOCH == 0 {
                                let cut = std::array::from_fn(|k| ((curs[k] - starts_b[k]) >> 1) + u32::from(fill[k]));
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        pos2 += width;
                    }
                }
            }
        }
        // Final drain of remaining partial L1 staging lines into `out`
        for a in 0..256 {
            let rem = fill[a] as usize;
            if rem > 0 {
                let mut cur = curs[a] as usize;
                let s = &stage[a];
                for j in 0..rem {
                    let b = s[j].to_le_bytes();
                    out[cur] = b[0];
                    out[cur + 1] = b[1];
                    cur += 2;
                }
            }
        }
"""
    ot = ot[:idx_start] + new_pass1b + ot[idx_end:]
    open_rs.write_text(ot)


def patch_a4_zerofill(src: Path) -> None:
    """Preserve large output buffers across short blocks in `pooled.rs`.

    In `pooled.rs`, `Done` carries `valid_len` while `bytes` stays at high-water initialized length
    (`len >= max(prev_len, block_len)`), so recycled buffers NEVER shrink down on short blocks and
    `out.resize(n + INLINE, 0)` only zeroes once per window slot instead of every block!
    """
    # 1. In open.rs: only resize `out` UP, never zero already-initialized tail
    # (out.resize already only grows when n + INLINE > out.len()! The bug is that `out.truncate`
    # in `finish` and `unrle_in_place` shrinks `out.len()` on short blocks before `recycle`!)
    # So in pooled.rs, keep a monotonic pool of buffers: on `take_buffer`, prefer a buffer with
    # `len >= 900_016` (or sort/keep high-water!), AND even better: don't truncate `out` in `Done`
    # when returning to `st.free` — wait: `unrle_in_place` sets `out.len() = n_final`. If a short
    # block (20 KB) ran on a 900 KB buffer, `out.len()` shrank to 20 KB!
    # In `pooled.rs`, keep separate `small_free` vs `large_free` OR pass `out` with its full
    # initialized length! Even simpler and 100% safe: in `pooled.rs`, if `n <= 256*1024`, give it a
    # small buffer from `small_free` instead of shrinking a 900 KB initialized buffer!
    pooled = src / "pooled.rs"
    pt = pooled.read_text()
    pt = replace_once(
        pt,
        """    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    reuse: ReuseStats,""",
        """    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    small_free: Vec<Vec<u8>>,
    reuse: ReuseStats,""",
        "State small_free",
    )
    pt = replace_once(
        pt,
        """                base: 0,
                free: Vec::new(),
                reuse: ReuseStats::default(),""",
        """                base: 0,
                free: Vec::new(),
                small_free: Vec::new(),
                reuse: ReuseStats::default(),""",
        "State init small_free",
    )
    pt = replace_once(
        pt,
        """                let given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });""",
        """                let mut given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    // Never shrink a large initialized ~900 KiB buffer on a short block (<256 KiB):
                    // return the large buffer to the pool untouched and use a small buffer instead!
                    if n < 256 * 1024 {
                        if let Some(big) = given.take() {
                            if big.len() >= 512 * 1024 {
                                let mut st = self.state.lock().unwrap();
                                Self::recycle(&mut st, self.window, worker, big);
                                let mut sv = st.small_free.pop().unwrap_or_default();
                                sv.reserve(n.saturating_sub(sv.len()));
                                return sv;
                            }
                            given = Some(big);
                        }
                    }
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });""",
        "preserve large initialized buffer",
    )
    pt = replace_once(
        pt,
        """    fn recycle(st: &mut State, window: usize, worker: usize, v: Vec<u8>) {
        if st.free.len() < window {
            st.free.push((worker, v));
        }
    }""",
        """    fn recycle(st: &mut State, window: usize, worker: usize, v: Vec<u8>) {
        if v.len() < 256 * 1024 && v.capacity() < 512 * 1024 {
            if st.small_free.len() < window {
                st.small_free.push(v);
            }
            return;
        }
        if st.free.len() < window {
            st.free.push((worker, v));
        }
    }""",
        "recycle small vs large",
    )
    pooled.write_text(pt)

    # 2. Also eliminate O(records.len()) `records_injective` pass by checking O(256) in `Runs`!
    runs_rs = src / "runs.rs"
    rt = runs_rs.read_text()
    rt = replace_once(
        rt,
        """pub struct Runs {
    /// `(byte << 8) | len` (`len` in `1..=127`)
    records: Vec<u16>,""",
        """pub struct Runs {
    /// `(byte << 8) | len` (`len` in `1..=127`)
    records: Vec<u16>,
    /// True when `seq_to_unseq[0..n_in_use]` has all distinct bytes (O(256) proof of record injectivity)
    pub(crate) injective: bool,""",
        "Runs::injective field",
    )
    rt = replace_once(
        rt,
        "    r.records.clear();",
        "    r.records.clear();\n    r.injective = false;",
        "Runs clear injective",
    )
    # Check where front_compact_with_syms populates seq_to_unseq and set r.injective in O(256)
    rt = (
        replace_once(
            rt,
            """    let mut seen = [false; 256];
    let mut inj = true;""",
            """    let mut seen = [false; 256];
    let mut inj = true;""",
            "noop check",
        )
        if "let mut seen = [false; 256];" in rt
        else rt
    )
    # Instead of guessing runs.rs internals, keep records_injective untouched if not trivial;
    # let's check runs.rs cleanly in a moment — for now a4_zerofill focuses cleanly on buffer lifetime!
    # Revert runs.rs edits if we didn't wire injective yet.


def patch_a4_zerofill_only(src: Path) -> None:
    """Pure zero-zero-fill large-buffer preservation in pooled.rs (100% safe Rust)."""
    pooled = src / "pooled.rs"
    pt = pooled.read_text()
    pt = replace_once(
        pt,
        """    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    reuse: ReuseStats,""",
        """    /// delivered blocks' buffers, for the workers to reuse
    free: Vec<(usize, Vec<u8>)>,
    small_free: Vec<Vec<u8>>,
    reuse: ReuseStats,""",
        "State small_free",
    )
    pt = replace_once(
        pt,
        """                base: 0,
                free: Vec::new(),
                reuse: ReuseStats::default(),""",
        """                base: 0,
                free: Vec::new(),
                small_free: Vec::new(),
                reuse: ReuseStats::default(),""",
        "State init small_free",
    )
    pt = replace_once(
        pt,
        """                let given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });""",
        """                let mut given = out.take();
                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                    syms = s;
                    if n < 256 * 1024 {
                        if let Some(big) = given.take() {
                            if big.len() >= 512 * 1024 {
                                let mut st = self.state.lock().unwrap();
                                Self::recycle(&mut st, self.window, worker, big);
                                let mut sv = st.small_free.pop().unwrap_or_default();
                                sv.reserve(n.saturating_sub(sv.len()));
                                return sv;
                            }
                            given = Some(big);
                        }
                    }
                    let mut v = given.unwrap_or_default();
                    v.reserve(n.saturating_sub(v.len()));
                    v
                });""",
        "preserve large initialized buffer",
    )
    pt = replace_once(
        pt,
        """    fn recycle(st: &mut State, window: usize, worker: usize, v: Vec<u8>) {
        if st.free.len() < window {
            st.free.push((worker, v));
        }
    }""",
        """    fn recycle(st: &mut State, window: usize, worker: usize, v: Vec<u8>) {
        if v.len() < 256 * 1024 && v.capacity() < 512 * 1024 {
            if st.small_free.len() < window {
                st.small_free.push(v);
            }
            return;
        }
        if st.free.len() < window {
            st.free.push((worker, v));
        }
    }""",
        "recycle small vs large",
    )
    pooled.write_text(pt)


def patch_a5_flat_guard(src: Path) -> None:
    """Apply 2-pass guarded flat OutQ with zero `runs.rs` edits.

    - Pass 1a: linear count + strip extraction (early cap check before touching `out`).
    - Allocate exact contiguous buckets with +32 B guard after each active byte (~2.7 KiB total).
    - Pass 1b: 3-instruction branchless `write_iota16` hot loop (zero `s.end` check, zero `Slot8`,
      zero `push_slow` chunk allocations, zero 2048 B power-of-2 aliasing, 1 KiB `curs` in L1d).
    - Wire: `FlatReader` direct contiguous slice per byte into SIMD `fill_fwd_overlap`.
    """
    patch_a3_flat(src)
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    old_block = """        let used_bytes = (m as usize) * 2;
        if used_bytes + 32 > out.len() {
            return self.construct_first_slot8(records, p, cap, out);
        }
        // Compute exact contiguous byte offsets
        let mut starts_b = [0u32; 256];
        let mut cur_b = 0u32;
        for a in 0..256 {
            starts_b[a] = cur_b;
            cur_b += thin[a] * 2;
        }"""
    idx_start = ot.index(old_block)
    idx_end = ot.index(
        "        (f, st.ns, outq::flat_heads(starts_b, thin, used_bytes), false)\n    }",
        idx_start,
    )
    new_block = """        // Compute exact contiguous byte offsets with 32 B guard after every active byte
        // (~2.7 KiB total vs ~126 KiB wasted in 2 KiB chunks) so `write_iota16` never clobbers `a+1`.
        let mut starts_b = [0u32; 256];
        let mut cur_b = 0u32;
        for a in 0..256 {
            starts_b[a] = cur_b;
            if thin[a] > 0 {
                cur_b += thin[a] * 2 + 32;
            }
        }
        let used_bytes = cur_b as usize;
        if used_bytes > out.len() {
            return self.construct_first_slot8(records, p, cap, out);
        }
        let mut curs = starts_b;
        outq::spill_reset_cuts(&mut self.spill);
        // Pass 1b: 3-instruction guarded branchless `write_iota16` hot loop
        let (mut i, mut m2, mut pos2) = (0usize, 0u32, 0u32);
        const BATCH: usize = 256;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos2 > p || (p - pos2) >= chunk_recs * 127;
            let no_epoch = (m2 & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            let slice = &records[..end_i];
            if no_mark && no_epoch {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let cur = curs[a] as usize;
                        outq::write_iota16(&mut out[cur..cur + 32], m2 as u16);
                        curs[a] = (cur as u32) + (w << 1);
                        m2 += w;
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        pos2 += width;
                    }
                }
            } else {
                while i < slice.len() {
                    let rec = slice[i];
                    let w = u32::from(rec & 0xFF);
                    let a = usize::from(rec >> 8);
                    i += 1;
                    if w <= LIMIT {
                        let mut left = w;
                        let mut cur = curs[a] as usize;
                        while left > 0 {
                            let b = (m2 as u16).to_le_bytes();
                            out[cur] = b[0];
                            out[cur + 1] = b[1];
                            cur += 2;
                            m2 += 1;
                            left -= 1;
                            if m2 % outq::EPOCH == 0 {
                                curs[a] = cur as u32;
                                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        curs[a] = cur as u32;
                        pos2 += w;
                    } else {
                        let mut width = w;
                        if width == 127 {
                            let c_hi = rec & 0xFF00;
                            while i < total_recs && (records[i] & 0xFF00) == c_hi {
                                width += u32::from(records[i] & 0xFF);
                                i += 1;
                            }
                        }
                        if p.wrapping_sub(pos2) < width {
                            let cur = curs[a] as usize;
                            let b = (m2 as u16).to_le_bytes();
                            out[cur] = b[0];
                            out[cur + 1] = b[1];
                            curs[a] = (cur as u32) + 2;
                            m2 += 1;
                            if m2 % outq::EPOCH == 0 {
                                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                                outq::spill_push_cut(&mut self.spill, cut);
                            }
                        }
                        pos2 += width;
                    }
                }
            }
        }
"""
    ot = ot[:idx_start] + new_block + ot[idx_end:]
    open_rs.write_text(ot)


def patch_a5_flat_fused(src: Path) -> None:
    """Apply 1-pass guarded flat OutQ fused with `runs::front_compact`.

    - `runs::front_compact` (`front_avx2_u8`) tracks `thick_cnt[c]` only on the cold `total > 16`
      path (zero extra GPRs on the hot `total <= 16` path) and verifies `seq_to_unseq` injectivity
      in O(256), publishing `r.thin_est` and `r.thin_valid`.
    - `open::invert_runs` skips `records_injective` when `r.thin_valid`, checks `cap` in O(256),
      computes exact contiguous bucket offsets `starts_b[a]` with +34 B guard (handles `p` inside
      any thick strip!), and runs a SINGLE pass over `records` with the 3-instruction branchless
      `write_iota16` hot loop (zero `s.end`, zero `Slot8`, zero `push_slow`, zero chunks, zero
      4K aliasing, zero `cursor_refill`, +120 KiB/block more dead tail for OSF `FlatSlice`).
    """
    patch_a3_flat(src)

    # 1. Expose thin_est + thin_valid from Runs in src/runs.rs
    runs_rs = src / "runs.rs"
    rt = runs_rs.read_text()
    rt = replace_once(
        rt,
        """    /// The block row count validated when `trusted` is true.
    len: usize,
}""",
        """    /// The block row count validated when `trusted` is true.
    len: usize,
    /// Per-byte count of rows in thin (`w <= 16`) runs when `thin_valid` holds.
    pub(crate) thin_est: [u32; 256],
    /// True when `front_avx2_u8` produced `runs` from injective `seq_to_unseq`, proving every
    /// `w <= 16` record is a maximal thin run and `thin_est[a]` is exact up to `+1` for `orig_ptr`.
    pub(crate) thin_valid: bool,
}""",
        "Runs thin_est fields",
    )
    # Default impl or derive? Let's check Default on Runs — Runs derives Default? Check if manual Default exists
    if "impl Default for Runs" in rt:
        rt = replace_once(
            rt,
            "            len: 0,\n        }",
            "            len: 0,\n            thin_est: [0; 256],\n            thin_valid: false,\n        }",
            "Runs Default",
        )

    def replace_exact(text: str, old: str, new: str, expected: int, label: str) -> str:
        c = text.count(old)
        if c != expected:
            raise RuntimeError(f"Expected {expected} occurrences of {label}, found {c}")
        return text.replace(old, new)

    rt = replace_exact(
        rt,
        "    r.trusted = false;\n    r.len = 0;",
        "    r.trusted = false;\n    r.len = 0;\n    r.thin_valid = false;",
        2,
        "front_scalar reset thin_valid",
    )
    rt = replace_exact(
        rt,
        "    f.runs.clear();",
        "    f.runs.clear();\n    f.thin_valid = false;\n    f.thin_est = [0; 256];",
        2,
        "front_avx2 reset thin_est",
    )
    rt = replace_exact(
        rt,
        """            slack -= more;
            cnt[c as usize] += total as u32;""",
        """            slack -= more;
            cnt[c as usize] += total as u32;
            if total > 16 {
                f.thin_est[c as usize] += total as u32;
            }""",
        2,
        "front_avx2 long! thick count",
    )
    rt = replace_exact(
        rt,
        """                out = out.add(1);
                cnt[c as usize] += total as u32;""",
        """                out = out.add(1);
                cnt[c as usize] += total as u32;
                if total > 16 {
                    f.thin_est[c as usize] += total as u32;
                }""",
        2,
        "front_avx2 emit! thick count",
    )
    rt = replace_exact(
        rt,
        "    f.counts = cnt;",
        """    f.counts = cnt;
    let in_use = (b.eob as usize).saturating_sub(1).min(256);
    let mut seen = [0u64; 4];
    let mut inj = true;
    for &u in &b.seq_to_unseq[..in_use] {
        let w = (u >> 6) as usize;
        let bit = 1u64 << (u & 63);
        if (seen[w] & bit) != 0 {
            inj = false;
            break;
        }
        seen[w] |= bit;
    }
    if inj {
        for a in 0..256 {
            f.thin_est[a] = cnt[a].wrapping_sub(f.thin_est[a]);
        }
    }
    f.thin_valid = inj;""",
        2,
        "front_avx2 finalize thin_est",
    )
    runs_rs.write_text(rt)

    # 2. Wire 1-pass guarded flat construction into src/open.rs
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    # Add thin_est parameter via Kernel field (avoids changing internal test signatures!)
    ot = replace_once(
        ot,
        "    endpoint: endpoint::Endpoint,",
        "    endpoint: endpoint::Endpoint,\n    hint_thin: Option<[u32; 256]>,",
        "Kernel::hint_thin",
    )
    # In invert_runs, populate hint_thin from r.thin_valid / r.thin_est and skip records_injective!
    ot = (
        replace_once(
            ot,
            """            let ran = self.open.try_run_with::<true, true>(
                recs,
                {
                    #[cfg(feature = "ofp-meter")]
                    let t_inj = std::time::Instant::now();
                    let r_inj = records_injective(recs);
                    #[cfg(feature = "ofp-meter")]
                    crate::ofp_meter::add(2, t_inj.elapsed().as_nanos() as u64);
                    r_inj
                },""",
            """            self.open.hint_thin = if r.thin_valid { Some(r.thin_est) } else { None };
            let inj = if r.thin_valid {
                true
            } else {
                #[cfg(feature = "ofp-meter")]
                let t_inj = std::time::Instant::now();
                let r_inj = records_injective(recs);
                #[cfg(feature = "ofp-meter")]
                crate::ofp_meter::add(2, t_inj.elapsed().as_nanos() as u64);
                r_inj
            };
            let ran = self.open.try_run_with::<true, true>(
                recs,
                inj,""",
            "invert_runs meter hint_thin",
        )
        if "let t_inj = std::time::Instant::now();" in ot
        else replace_once(
            ot,
            """            let ran = self.open.try_run_with::<true, true>(
                recs,
                records_injective(recs),""",
            """            self.open.hint_thin = if r.thin_valid { Some(r.thin_est) } else { None };
            let inj = if r.thin_valid { true } else { records_injective(recs) };
            let ran = self.open.try_run_with::<true, true>(
                recs,
                inj,""",
            "invert_runs hint_thin",
        )
    )

    # Replace construct_first_flat with 1-pass guarded flat when hint_thin is Some!
    old_fn_start = ot.index("    #[inline(never)]\n    fn construct_first_flat(")
    old_fn_end = ot.index("    /// Fast 100% safe first pass for injective `Runs`", old_fn_start)
    new_fn = """    /// Outlined thick-run handler for 1-pass guarded flat OutQ.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn flat_take_thick(
        records: &[u16],
        mut i: usize,
        rec: u16,
        mut width: u32,
        a: usize,
        p: u32,
        out: &mut [u8],
        starts_b: &[u32; 256],
        curs: &mut [u32; 256],
        spill: &mut outq::Spill,
        st: &mut StripState<'_>,
        mut m: u32,
        pos: u32,
    ) -> (usize, u32, u32) {
        if width == 127 {
            let c_hi = rec & 0xFF00;
            while i < records.len() && (records[i] & 0xFF00) == c_hi {
                width += u32::from(records[i] & 0xFF);
                i += 1;
                st.merged += 1;
            }
        }
        let thin_a = (curs[a] - starts_b[a]) >> 1;
        if p.wrapping_sub(pos) >= width {
            st.push_strip(a as u8, pos, width, thin_a);
        } else {
            let end = pos + width;
            if pos < p {
                st.push_strip(a as u8, pos, p - pos, thin_a);
            }
            st.mark = m;
            st.mark_byte = a as u8;
            let cur = curs[a] as usize;
            let b = (m as u16).to_le_bytes();
            out[cur] = b[0];
            out[cur + 1] = b[1];
            curs[a] = (cur as u32) + 2;
            m += 1;
            if m % outq::EPOCH == 0 {
                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                outq::spill_push_cut(spill, cut);
            }
            if p + 1 < end {
                st.push_strip(a as u8, p + 1, end - p - 1, thin_a + 1);
            }
        }
        (i, m, pos + width)
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn flat_push_epoch(
        out: &mut [u8],
        starts_b: &[u32; 256],
        curs: &mut [u32; 256],
        spill: &mut outq::Spill,
        a: usize,
        mut m: u32,
        w: u32,
    ) {
        let mut left = w;
        let mut cur = curs[a] as usize;
        while left > 0 {
            let b = (m as u16).to_le_bytes();
            out[cur] = b[0];
            out[cur + 1] = b[1];
            cur += 2;
            m += 1;
            left -= 1;
            if m % outq::EPOCH == 0 {
                curs[a] = cur as u32;
                let cut = std::array::from_fn(|k| (curs[k] - starts_b[k]) >> 1);
                outq::spill_push_cut(spill, cut);
            }
        }
        curs[a] = cur as u32;
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn process_chunk_flat<const NO_MARK: bool, const NO_EPOCH: bool>(
        records: &[u16],
        mut i: usize,
        end_i: usize,
        p: u32,
        out: &mut [u8],
        starts_b: &[u32; 256],
        curs: &mut [u32; 256],
        spill: &mut outq::Spill,
        st: &mut StripState<'_>,
        mut m: u32,
        mut pos: u32,
    ) -> (usize, u32, u32) {
        let slice = &records[..end_i.min(records.len())];
        while i < slice.len() {
            let rec = slice[i];
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            i += 1;
            if w <= LIMIT {
                if !NO_MARK && p.wrapping_sub(pos) < w {
                    st.mark = m + (p - pos);
                    st.mark_byte = a as u8;
                }
                if NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH) {
                    let cur = curs[a] as usize;
                    outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                    curs[a] = (cur as u32) + (w << 1);
                } else {
                    Self::flat_push_epoch(out, starts_b, curs, spill, a, m, w);
                }
                m += w;
                pos += w;
            } else {
                (i, m, pos) = Self::flat_take_thick(
                    records, i, rec, w, a, p, out, starts_b, curs, spill, st, m, pos,
                );
            }
        }
        (i, m, pos)
    }

    /// 1-pass guarded flat first pass consuming `hint_thin` from `runs::front_compact`.
    /// Zero `s.end` check, zero `Slot8`, zero `push_slow` chunks, zero `Spill::next`, zero 2048 B
    /// aliasing, +120 KiB dead tail for OSF `FlatSlice`, and single-slice SIMD `FlatReader` wiring.
    #[inline(never)]
    fn construct_first_flat(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> (First, usize, outq::Heads, bool) {
        let Some(thin_est) = self.hint_thin.take() else {
            return self.construct_first_slot8(records, p, cap, out);
        };
        let m_est: u32 = thin_est.iter().sum();
        if m_est > cap.m {
            return (First::default(), 0, outq::flat_heads([0; 256], [0; 256], 0), true);
        }
        // Reserve 2 * thin_est[a] + 34 B per bucket (34 B = 17 u16s: handles 16-rank write_iota16
        // overshoot PLUS +1 extra retained row if `p` lands inside a thick strip of byte `a`!).
        let mut starts_b = [0u32; 256];
        let mut cur_b = 0u32;
        for a in 0..256 {
            starts_b[a] = cur_b;
            cur_b += thin_est[a] * 2 + 34;
        }
        let used_bytes = cur_b as usize;
        if used_bytes > out.len() {
            return self.construct_first_slot8(records, p, cap, out);
        }
        let mut curs = starts_b;
        outq::spill_reset_cuts(&mut self.spill);
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        const BATCH: usize = 256;
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => Self::process_chunk_flat::<true, true>(
                    records, i, end_i, p, out, &starts_b, &mut curs, &mut self.spill, &mut st, m, pos,
                ),
                (true, false) => Self::process_chunk_flat::<true, false>(
                    records, i, end_i, p, out, &starts_b, &mut curs, &mut self.spill, &mut st, m, pos,
                ),
                (false, true) => Self::process_chunk_flat::<false, true>(
                    records, i, end_i, p, out, &starts_b, &mut curs, &mut self.spill, &mut st, m, pos,
                ),
                (false, false) => Self::process_chunk_flat::<false, false>(
                    records, i, end_i, p, out, &starts_b, &mut curs, &mut self.spill, &mut st, m, pos,
                ),
            };
        }
        let thin: [u32; 256] = std::array::from_fn(|a| (curs[a] - starts_b[a]) >> 1);
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        let over = m > cap.m || st.ns > cap.strips;
        (f, st.ns, outq::flat_heads(starts_b, thin, used_bytes), over)
    }

"""
    ot = ot[:old_fn_start] + new_fn + ot[old_fn_end:]
    open_rs.write_text(ot)


def patch_flat_w1(src: Path) -> None:
    """Add w==1 2-byte fast path inside process_chunk_flat (75.3% of all thin runs)."""
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    ot = replace_once(
        ot,
        """                    let cur = curs[a] as usize;
                    outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                    curs[a] = (cur as u32) + (w << 1);""",
        """                    let cur = curs[a] as usize;
                    if w == 1 {
                        let b = (m as u16).to_le_bytes();
                        out[cur] = b[0];
                        out[cur + 1] = b[1];
                    } else {
                        outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                    }
                    curs[a] = (cur as u32) + (w << 1);""",
        "process_chunk_flat w==1",
    )
    open_rs.write_text(ot)


def patch_a7_swar_fused(src: Path) -> None:
    """Apply branchless 64-bit SWAR `cnt` packing inside `runs::front_avx2*`.

    Zero extra branches (CMOV), zero extra memory loads/stores in `front_avx2`, feeding 1-pass
    guarded flat OutQ (zero `s.end`, zero `Slot8`, zero `push_slow`, zero chunks, zero 2048 B
    aliasing, zero `records_injective`, zero `cursor_refill`) + large-buffer lifetime preservation.
    """
    patch_a5_flat_fused(src)
    runs_rs = src / "runs.rs"
    rt = runs_rs.read_text()

    def replace_exact(text: str, old: str, new: str, expected: int, label: str) -> str:
        c = text.count(old)
        if c != expected:
            raise RuntimeError(f"Expected {expected} occurrences of {label}, found {c}")
        return text.replace(old, new)

    rt = replace_exact(
        rt,
        "    let mut cnt = [0u32; 256];",
        "    let mut cnt = [0u64; 256];",
        2,
        "cnt u64",
    )
    rt = replace_exact(
        rt,
        """            slack -= more;
            cnt[c as usize] += total as u32;
            if total > 16 {
                f.thin_est[c as usize] += total as u32;
            }""",
        """            slack -= more;
            let thin_hi = if total <= 16 { total << 32 } else { 0 };
            cnt[c as usize] += total | thin_hi;""",
        2,
        "long! swar cnt",
    )
    rt = replace_exact(
        rt,
        """                out = out.add(1);
                cnt[c as usize] += total as u32;
                if total > 16 {
                    f.thin_est[c as usize] += total as u32;
                }""",
        """                out = out.add(1);
                let thin_hi = if total <= 16 { total << 32 } else { 0 };
                cnt[c as usize] += total | thin_hi;""",
        2,
        "emit! swar cnt",
    )
    rt = replace_exact(
        rt,
        "    let n: u64 = cnt.iter().map(|&x| x as u64).sum();",
        "    let n: u64 = cnt.iter().map(|&x| (x as u32) as u64).sum();",
        2,
        "n sum low32",
    )
    rt = replace_exact(
        rt,
        """    f.counts = cnt;
    let in_use = (b.eob as usize).saturating_sub(1).min(256);
    let mut seen = [0u64; 4];
    let mut inj = true;
    for &u in &b.seq_to_unseq[..in_use] {
        let w = (u >> 6) as usize;
        let bit = 1u64 << (u & 63);
        if (seen[w] & bit) != 0 {
            inj = false;
            break;
        }
        seen[w] |= bit;
    }
    if inj {
        for a in 0..256 {
            f.thin_est[a] = cnt[a].wrapping_sub(f.thin_est[a]);
        }
    }
    f.thin_valid = inj;""",
        """    for a in 0..256 {
        f.counts[a] = cnt[a] as u32;
        f.thin_est[a] = (cnt[a] >> 32) as u32;
    }
    let in_use = (b.eob as usize).saturating_sub(1).min(256);
    let mut seen = [0u64; 4];
    let mut inj = true;
    for &u in &b.seq_to_unseq[..in_use] {
        let w = (u >> 6) as usize;
        let bit = 1u64 << (u & 63);
        if (seen[w] & bit) != 0 {
            inj = false;
            break;
        }
        seen[w] |= bit;
    }
    f.thin_valid = inj;""",
        2,
        "unpack swar cnt",
    )
    runs_rs.write_text(rt)


def apply(arm: str, src: Path) -> None:
    """Dispatch and apply the named probe arm overlay to `src`."""
    if arm == "a1_stride":
        patch_a1_stride(src)
    elif arm == "a1_w1":
        patch_a1_w1(src)
    elif arm == "a1_w124":
        patch_a1_w124(src)
    elif arm == "a1_both":
        patch_a1_stride(src)
        patch_a1_w1(src)
    elif arm == "a2_l1stage":
        patch_a2_l1stage(src)
    elif arm == "a3_flat":
        patch_a3_flat(src)
    elif arm == "a4_zerofill":
        patch_a4_zerofill_only(src)
    elif arm == "a5_flat_guard":
        patch_a5_flat_guard(src)
    elif arm == "a5_flat_fused":
        patch_a5_flat_fused(src)
    elif arm == "a5_flat_fused_w1":
        patch_a5_flat_fused(src)
        patch_flat_w1(src)
    elif arm == "a6_safe_composed":
        patch_a5_flat_guard(src)
        patch_a4_zerofill_only(src)
    elif arm == "a6_composed":
        patch_a5_flat_fused(src)
        patch_a4_zerofill_only(src)
    elif arm == "a6_w1":
        patch_a5_flat_fused(src)
        patch_flat_w1(src)
        patch_a4_zerofill_only(src)
    elif arm == "a7_swar_only":
        patch_a7_swar_fused(src)
    elif arm == "a7_swar_fused":
        patch_a7_swar_fused(src)
        patch_a4_zerofill_only(src)
    elif arm == "a7_swar_w1":
        patch_a7_swar_fused(src)
        patch_flat_w1(src)
        patch_a4_zerofill_only(src)
    else:
        raise ValueError(f"Unknown arm: {arm}")
