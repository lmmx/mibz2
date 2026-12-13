//! Executable exactness, structural census, and acquisition-to-delivery cost ledger driver
//! for `decoder-composition--open-sparse-island-origin`.
//!
//! `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use mibz2::{
    bits::Bits,
    block::{read_item, Item},
    bwt::{InverseBwt, Segmented},
    crc,
    open::{
        open_origin::{
            classify_dict_rle, classify_dict_rle_v2, classify_dict_rle_v3, compute_a2_from_records,
            compute_a4_diag, compute_a4_from_records, unrle_coarse_pieces, CoarsePieces,
            CoarseRleStats, CoarseWalkArena, DiagA4Scratch, IslandCursor, IslandTape,
            TourDirectArena, VisitStats,
        },
        Kernel,
    },
    rle,
    runs::{self, Runs},
    ErrorKind, Kernels,
};
use std::{
    collections::HashMap,
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};

/// Exact calling-thread on-CPU nanoseconds from `/proc/thread-self/schedstat` field 1
/// (`#![forbid(unsafe_code)]`; compliant with PR #3151: always read only by the calling thread).
fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 1")
        .parse::<u64>()
        .expect("schedstat u64")
}

// ---------------------------------------------------------------------------
// Exact `island-loans-i9` dense reference builder (`Lap` + `Tape::from` + `Cursor::classify/attach`)
// ---------------------------------------------------------------------------

struct DenseLap {
    bytes: Vec<u8>,
    widths: Vec<u32>,
}

impl DenseLap {
    fn from_column(l: &[u8], mut c: [u32; 256], mut p: usize) -> Self {
        let mut sum = 0u32;
        for x in &mut c {
            let n = *x;
            *x = sum;
            sum += n;
        }
        let n = l.len();
        let mut f = vec![(0u32, 0u32, 0u8); n];
        let mut i = 0;
        while i < n {
            let a = l[i];
            let mut j = i + 1;
            while j < n && l[j] == a {
                j += 1;
            }
            let r = &mut c[a as usize];
            for row in &mut f[i..j] {
                *row = (*r, (j - i) as u32, a);
                *r += 1;
            }
            i = j;
        }
        let mut bytes = vec![0u8; n];
        let mut widths = vec![0u32; n];
        for i in (0..n).rev() {
            let (q, w, a) = f[p];
            p = q as usize;
            bytes[i] = a;
            widths[i] = w;
        }
        Self { bytes, widths }
    }

    fn from_records(records: &[u16], counts: [u32; 256], n: usize, p: usize) -> Self {
        let mut l = Vec::with_capacity(n);
        for &rec in records {
            let a = (rec >> 8) as u8;
            let w = usize::from(rec & 0xFF);
            l.resize(l.len() + w, a);
        }
        assert_eq!(l.len(), n);
        Self::from_column(&l, counts, p)
    }

    fn pairs(&self, h: u32, min: usize, mut emit: impl FnMut(&[u8], &[u8])) {
        let mut i = 0;
        let mut from = 0;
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

fn dense_build_island(
    records: &[u16],
    counts: [u32; 256],
    n: usize,
    p: usize,
    crc_val: u32,
) -> Result<(IslandTape, IslandCursor), ErrorKind> {
    let lap = DenseLap::from_records(records, counts, n, p);
    let mut t = IslandTape {
        n: lap.bytes.len(),
        crc: crc_val,
        ..IslandTape::default()
    };
    let mut dict = HashMap::<Vec<u8>, usize>::new();
    let mut put = |w: &[u8], literal: bool| {
        if w.is_empty() {
            return;
        }
        let mut pos = if let Some(&p) = if literal { None } else { dict.get(w) } {
            p
        } else {
            let p = t.pool.len();
            t.pool.extend_from_slice(w);
            if !literal {
                dict.insert(w.to_vec(), p);
            }
            p
        };
        for chunk in w.chunks(32) {
            t.ops.push(((pos << 6) | chunk.len()) as u32);
            pos += chunk.len();
        }
    };
    lap.pairs(8, 8, |x, y| {
        put(x, true);
        put(y, false);
    });
    t.pool.extend_from_slice(&[0u8; 32]);

    // Classify count sites (matching `island-loans-i9/cursor.rs`, plus RunUnfinished check).
    let x = &lap.bytes;
    let mut cuts = Vec::new();
    let mut i = 0;
    while i + 3 < x.len() {
        let a = x[i];
        if x[i + 1] == a && x[i + 2] == a && x[i + 3] == a {
            i += 4;
            if i >= x.len() {
                return Err(ErrorKind::RunUnfinished);
            }
            cuts.push(i);
        }
        i += 1;
    }

    // Attach cuts.
    let mut stops = Vec::new();
    if !cuts.is_empty() {
        let mut new = Vec::with_capacity(t.ops.len() + cuts.len());
        let mut pos = 0;
        for &op in &t.ops {
            let mut p0 = op >> 6;
            let end = pos + (op & 63) as usize;
            while stops.len() < cuts.len() && cuts[stops.len()] < end {
                let len = (cuts[stops.len()] - pos) as u32;
                if len > 0 {
                    new.push((p0 << 6) | len);
                }
                p0 += len;
                stops.push((new.len() as u32, p0));
                pos += len as usize + 1;
                p0 += 1;
            }
            if pos < end {
                new.push((p0 << 6) | ((end - pos) as u32));
            }
            pos = end;
        }
        assert_eq!(pos, t.n);
        assert_eq!(stops.len(), cuts.len());
        t.ops = new;
    }
    Ok((t, IslandCursor { stops }))
}

// ---------------------------------------------------------------------------
// Corpus block container & helpers
// ---------------------------------------------------------------------------

struct BlockData {
    records: Vec<u16>,
    counts: [u32; 256],
    injective: bool,
    n: usize,
    orig_ptr: u32,
    crc: u32,
    end: Option<u32>,
    is_runs: bool,
    // For blocks where `runs::takes_runs` is false (tiny non-run blocks), store raw L column too.
    col_l: Vec<u8>,
}

fn scan_blocks(data: &[u8], k: Kernels) -> Vec<BlockData> {
    let mut blocks = Vec::new();
    let mut pos = 0;
    let mut r = Runs::default();
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            match read_item(&mut br, level, syms).unwrap() {
                Item::Block(b) => {
                    let is_runs = runs::takes_runs(&b);
                    let (records, counts, n, col_l) = if is_runs {
                        let n = runs::front(&b, &mut r, k).unwrap();
                        (r.probe_records().to_vec(), *r.probe_counts(), n, Vec::new())
                    } else {
                        let mut l = Vec::new();
                        let mut c = [0u32; 256];
                        mibz2::mtf::mtf(&b, &mut l, &mut c, k).unwrap();
                        let n = l.len();
                        let mut recs = Vec::new();
                        let mut i = 0;
                        while i < n {
                            let a = l[i];
                            let mut j = i + 1;
                            while j < n && l[j] == a && j - i < 127 {
                                j += 1;
                            }
                            recs.push(((a as u16) << 8) | ((j - i) as u16));
                            i = j;
                        }
                        (recs, c, n, l)
                    };
                    let injective = Kernel::probe_records_injective(&records);
                    blocks.push(BlockData {
                        records,
                        counts,
                        injective,
                        n,
                        orig_ptr: b.orig_ptr,
                        crc: b.crc,
                        end: None,
                        is_runs,
                        col_l,
                    });
                    syms = b.syms;
                    syms.clear();
                }
                Item::End(stream_crc) => {
                    if let Some(last) = blocks.last_mut() {
                        last.end = Some(stream_crc);
                    }
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    blocks
}

#[inline(never)]
fn fold_u64(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

// ---------------------------------------------------------------------------
// Per-block worker state & unified block runners for all arms
// ---------------------------------------------------------------------------

struct WorkerState {
    kernel: Kernel,
    tour: TourDirectArena,
    seg: Segmented,
    rle_runs: Vec<(u32, u8, u8)>,
    stage: Vec<u8>,
    tmp: Vec<u8>,
    a2: [bool; 256],
    a4_scratch: DiagA4Scratch,
    coarse_walk: CoarseWalkArena,
    coarse_pieces: CoarsePieces,
}

impl Default for WorkerState {
    fn default() -> Self {
        Self {
            kernel: Kernel::default(),
            tour: TourDirectArena::default(),
            seg: Segmented::default(),
            rle_runs: Vec::new(),
            stage: Vec::new(),
            tmp: Vec::new(),
            a2: [false; 256],
            a4_scratch: DiagA4Scratch::default(),
            coarse_walk: CoarseWalkArena::default(),
            coarse_pieces: CoarsePieces::default(),
        }
    }
}

impl WorkerState {
    fn fallback_decode_block(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
    ) -> Result<u32, ErrorKind> {
        if !b.col_l.is_empty() {
            self.seg.invert(&b.col_l, &b.counts, b.orig_ptr, out);
        } else {
            // Reconstruct L from records for tiny/non-Open fallback blocks.
            let mut l = Vec::with_capacity(b.n);
            for &rec in &b.records {
                let a = (rec >> 8) as u8;
                let w = usize::from(rec & 0xFF);
                l.resize(l.len() + w, a);
            }
            self.seg.invert(&l, &b.counts, b.orig_ptr, out);
        }
        rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k)
    }

    /// Arm `Open-Shipped`: OpenCells(LIMIT=16) + lanes::walk + unrle_in_place (tiled CRC).
    fn run_open_shipped(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
    ) -> Result<u32, ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                false,
                out,
                &mut self.a2,
            ) {
                self.kernel
                    .probe_walk_shipped(b.n, stats.retained, mark, bits, out);
                return rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k);
            }
        }
        self.fallback_decode_block(b, k, out)
    }

    /// Arm `Open-Tour-Dense`: OpenCells(LIMIT=16) + Tour route + spell_dense + unrle_in_place.
    fn run_open_tour_dense(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
    ) -> Result<u32, ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                false,
                out,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                let ok = if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        self.tour.spell_dense(&order, inline, lens, spelling, b.n, out)
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !ok {
                    self.kernel.probe_walk_fallback(b.n, mark, bits, out);
                }
                return rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k);
            }
        }
        self.fallback_decode_block(b, k, out)
    }

    /// Arm `Open-Tour-Direct-Bulk` (`TILED_CRC = false`) / `Open-Tour-Direct-Tiled` (`TILED_CRC = true`).
    fn run_open_tour_direct<const TILED_CRC: bool>(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
        vstats: &mut VisitStats,
    ) -> Result<u32, ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                true,
                out,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        let _ = classify_dict_rle(
                            inline,
                            lens,
                            spelling,
                            &self.a2,
                            &mut self.tour.tagged_lens,
                        );
                        match self.tour.spell_direct::<TILED_CRC, false>(
                            &order,
                            inline,
                            &self.tour.tagged_lens,
                            spelling,
                            &self.a2,
                            b.n,
                            k,
                            out,
                            vstats,
                        )? {
                            Some(c) => {
                                return Ok(if TILED_CRC { c } else { crc::crc32(out, k) });
                            }
                            None => {}
                        }
                    }
                }
                self.kernel.probe_walk_fallback(b.n, mark, bits, out);
                return rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k);
            }
        }
        self.fallback_decode_block(b, k, out)
    }

    /// Arm `O-Island-8` (`limit = 8`) / `O-Island-16` (`limit = 16`): build exact `IslandTape` + `IslandCursor`.
    fn build_open_island(
        &mut self,
        b: &BlockData,
        limit: u32,
    ) -> Result<(IslandTape, IslandCursor), ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                limit,
                true,
                &mut self.tmp,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        let _ = classify_dict_rle(
                            inline,
                            lens,
                            spelling,
                            &self.a2,
                            &mut self.tour.tagged_lens,
                        );
                        // Borrow tagged_lens via local clone? No: split-borrow inside `build_island_from_open`!
                        // Copy tagged_lens (only ~1-4 KiB, L1-hot) or pass slice via temporary take.
                        let tagged = std::mem::take(&mut self.tour.tagged_lens);
                        let built = self.tour.build_island_from_open(
                            &order,
                            inline,
                            lens,
                            &tagged,
                            spelling,
                            &self.a2,
                            b.n,
                            b.crc,
                            8,
                        );
                        self.tour.tagged_lens = tagged;
                        if let Some((mut tape, cur)) = built? {
                            tape.end = b.end;
                            return Ok((tape, cur));
                        }
                    }
                }
            }
        }
        // Fallback for non-Open tiny blocks (< 0.01% of bytes): dense island build.
        let (mut tape, cur) =
            dense_build_island(&b.records, b.counts, b.n, b.orig_ptr as usize, b.crc)?;
        tape.end = b.end;
        Ok((tape, cur))
    }

    /// Rescue R1 (`Open-Tour-Direct-v2`): zero Pass-1 overhead, register-direct 1-byte literals,
    /// relaxed `prefix_run <= 2` quietness, and optional L2-hot 64 KiB tiled CRC-32.
    fn run_open_tour_direct_v2<const TILED_CRC: bool>(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
        vstats: &mut VisitStats,
    ) -> Result<u32, ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                false,
                out,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        let _ = classify_dict_rle_v2(
                            inline,
                            lens,
                            spelling,
                            &mut self.tour.tagged_lens,
                        );
                        if let Some(c) = self.tour.spell_direct_v2::<TILED_CRC, false>(
                            &order,
                            inline,
                            &self.tour.tagged_lens,
                            spelling,
                            b.n,
                            k,
                            out,
                            vstats,
                        )? {
                            return Ok(if TILED_CRC { c } else { crc::crc32(out, k) });
                        }
                    }
                }
                self.kernel.probe_walk_fallback(b.n, mark, bits, out);
                return rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k);
            }
        }
        self.fallback_decode_block(b, k, out)
    }

    /// Rescue R1 (`O-Island-v2`): zero-A2 register-direct `OpenToIsland` builder.
    fn build_open_island_v2(
        &mut self,
        b: &BlockData,
        limit: u32,
    ) -> Result<(IslandTape, IslandCursor), ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                limit,
                false,
                &mut self.tmp,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        let _ = classify_dict_rle_v2(
                            inline,
                            lens,
                            spelling,
                            &mut self.tour.tagged_lens,
                        );
                        let tagged = std::mem::take(&mut self.tour.tagged_lens);
                        let built = self.tour.build_island_v2(
                            &order,
                            inline,
                            lens,
                            &tagged,
                            spelling,
                            b.n,
                            b.crc,
                            8,
                        );
                        self.tour.tagged_lens = tagged;
                        if let Some((mut tape, cur)) = built? {
                            tape.end = b.end;
                            return Ok((tape, cur));
                        }
                    }
                }
            }
        }
        let (mut tape, cur) =
            dense_build_island(&b.records, b.counts, b.n, b.orig_ptr as usize, b.crc)?;
        tape.end = b.end;
        Ok((tape, cur))
    }

    /// Rescue R2 (`Open-Tour-Direct-v3`): single-pass diagonal-only `A_4`, single-branch
    /// `(tag | state_mask) < 128` direct emission (zero Pass-1 penalty, zero `w < 256` branch,
    /// zero `out[d-1]` load on fast path), optional L2-hot 64 KiB tiled CRC-32.
    fn run_open_tour_direct_v3<const TILED_CRC: bool>(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
        vstats: &mut VisitStats,
    ) -> Result<u32, ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                false,
                out,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = self.tour.route(edges, mark, bits, lens.len()) {
                        let (a4, cands, _) =
                            compute_a4_diag(&b.records, &b.counts, &mut self.a4_scratch);
                        if cands == 0 {
                            if self
                                .tour
                                .spell_dense(&order, inline, lens, spelling, b.n, out)
                            {
                                return Ok(crc::crc32(out, k));
                            }
                        } else {
                            let _ = classify_dict_rle_v3(
                                inline,
                                lens,
                                spelling,
                                &a4,
                                &mut self.tour.tagged_lens,
                            );
                            if let Some(c) = self.tour.spell_direct_v3::<TILED_CRC, false>(
                                &order,
                                inline,
                                &self.tour.tagged_lens,
                                spelling,
                                &a4,
                                b.n,
                                k,
                                out,
                                vstats,
                            )? {
                                return Ok(if TILED_CRC { c } else { crc::crc32(out, k) });
                            }
                        }
                    }
                }
                self.kernel.probe_walk_fallback(b.n, mark, bits, out);
                return rle::unrle_in_place(out, &mut self.rle_runs, &mut self.stage, k);
            }
        }
        self.fallback_decode_block(b, k, out)
    }

    /// Rescue R3 (`Open-Coarse-16-Deferred`): direct 4-lane emission into `<= 16` coarse
    /// reusable segment buffers + exact O(1)-seam-aware L2-hot AVX2 `unrle` + CRC-32.
    /// Zero chunk permutation, zero backward tail-shift, zero contiguous gather.
    fn run_open_coarse_16_into(
        &mut self,
        b: &BlockData,
        k: Kernels,
        pieces: &mut CoarsePieces,
    ) -> Result<(u32, CoarseRleStats), ErrorKind> {
        if b.is_runs {
            if let Some((stats, mark, bits)) = self.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                false,
                &mut self.tmp,
                &mut self.a2,
            ) {
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = self.kernel.probe_tables_mut(m);
                let ok = eligible
                    && self.coarse_walk.walk_into(
                        edges, spelling, inline, lens, b.n, mark, bits, pieces,
                    );
                if ok {
                    return unrle_coarse_pieces(pieces, &mut self.rle_runs, &mut self.stage, k);
                }
                self.kernel
                    .probe_walk_fallback(b.n, mark, bits, &mut self.tmp);
                let c = rle::unrle_in_place(&mut self.tmp, &mut self.rle_runs, &mut self.stage, k)?;
                pieces.set_single_from_slice(&self.tmp);
                return Ok((
                    c,
                    CoarseRleStats {
                        total_pieces: 1,
                        ..CoarseRleStats::default()
                    },
                ));
            }
        }
        let c = self.fallback_decode_block(b, k, &mut pieces.segs[0])?;
        pieces.order[0] = 0;
        pieces.num_segs = 1;
        pieces.skips[0] = 0;
        pieces.ends[0] = pieces.segs[0].len();
        Ok((
            c,
            CoarseRleStats {
                total_pieces: 1,
                ..CoarseRleStats::default()
            },
        ))
    }

    /// Rescue R3 control (`Open-Coarse-16-Gather`): same coarse emission + seam-aware RLE1/CRC,
    /// followed by gathering the `<= 16` expanded coarse pieces into contiguous `out`.
    fn run_open_coarse_16_gather(
        &mut self,
        b: &BlockData,
        k: Kernels,
        out: &mut Vec<u8>,
    ) -> Result<u32, ErrorKind> {
        let mut pieces = std::mem::take(&mut self.coarse_pieces);
        let res = self.run_open_coarse_16_into(b, k, &mut pieces);
        if res.is_ok() {
            pieces.gather_into(out);
        }
        self.coarse_pieces = pieces;
        res.map(|(c, _)| c)
    }
}

// ---------------------------------------------------------------------------
// Synthetic BWT generator & exhaustive edge-case / adversarial test suite
// ---------------------------------------------------------------------------

fn make_bwt_block(raw_pre_rle1: &[u8]) -> BlockData {
    let n = raw_pre_rle1.len();
    assert!(n > 0);
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = raw_pre_rle1[(a + k) % n];
            let cb = raw_pre_rle1[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let orig_ptr = rots.iter().position(|&r| r == 0).unwrap() as u32;
    let mut l = Vec::with_capacity(n);
    let mut counts = [0u32; 256];
    for &r in &rots {
        let ch = raw_pre_rle1[(r + n - 1) % n];
        l.push(ch);
        counts[ch as usize] += 1;
    }
    let mut records = Vec::new();
    let mut i = 0;
    while i < n {
        let a = l[i];
        let mut j = i + 1;
        while j < n && l[j] == a && j - i < 127 {
            j += 1;
        }
        records.push(((a as u16) << 8) | ((j - i) as u16));
        i = j;
    }
    let mut ref_expanded = Vec::new();
    let ref_crc = match rle::unrle_scalar(raw_pre_rle1, &mut ref_expanded, 0) {
        Ok(()) => crc::crc32(&ref_expanded, Kernels::detect()),
        Err(_) => 0,
    };
    let injective = Kernel::probe_records_injective(&records);
    BlockData {
        records,
        counts,
        injective,
        n,
        orig_ptr,
        crc: ref_crc,
        end: None,
        is_runs: true,
        col_l: l,
    }
}

fn run_edge_suite() {
    let k = Kernels::detect();
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();

    // 1. Overlapping aaaaa + aaaabbbb + counts 0, 1, 2, 255 + post-count reset aaaa<0>aaa.
    {
        let mut s = Vec::new();
        for rep in 0..180 {
            s.extend_from_slice(b"{\"type\":\"item\",\"id\":\"Q");
            s.extend_from_slice(format!("{rep:04}").as_bytes());
            s.extend_from_slice(b"\",\"v\":\"");
            if rep % 10 == 0 {
                s.extend_from_slice(b"aaaa\x00aaa"); // post-count reset!
            } else if rep % 10 == 1 {
                s.extend_from_slice(b"aaaaa"); // aaaa with count = 'a' (97)
            } else if rep % 10 == 2 {
                s.extend_from_slice(b"bbbb\x00cccc\x01dddd\x02eeee\xff");
            } else if rep % 10 == 3 {
                s.extend_from_slice(b"xxxx\x00yyyy\x00zzzz\x00");
            } else if rep % 10 == 4 {
                s.extend_from_slice(b"0000\x051111\x002222\x01");
            } else {
                s.extend_from_slice(b"normal_template_payload_string_xyz");
            }
            s.extend_from_slice(b"\"},\n");
        }
        cases.push(("rich_rle_overlaps_and_resets", s));
    }

    // 2. Multi-word 1-byte bridges & quartets straddling word boundaries + 64 KiB CRC tile seams.
    {
        let mut s = Vec::new();
        // Build ~140 KiB structured block with repeated templates (so OpenCells admits and uses Tour!)
        // and inject RLE1 quartets right at 65533..65540 (crossing 64 KiB CRC tile!).
        let mut rng = 0x1234_5678_9abc_def0u64;
        while s.len() < 140_000 {
            if s.len() >= 65_530 && s.len() <= 65_542 {
                s.extend_from_slice(b"ZZZZ\x40"); // crosses 65536!
                s.extend_from_slice(b"QQQQ\x00QQQ");
                continue;
            }
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            match (rng >> 56) % 8 {
                0..=4 => s.extend_from_slice(b"{\"claims\":{\"P31\":[{\"mainsnak\":{\"datavalue\":\"value\"}}]},"),
                5 => s.extend_from_slice(b"{\"id\":\"Q12345678\",\"labels\":{\"en\":\"item\"}},"),
                6 => {
                    // Single-byte bridges of '0' separated by rare context
                    s.extend_from_slice(b"\"n\":\"");
                    let d = b'0' + ((rng >> 48) as u8 % 4);
                    s.extend_from_slice(&[d, d, d, d, ((rng >> 40) as u8) % 6]);
                    s.extend_from_slice(b"\",");
                }
                _ => s.extend_from_slice(b"aaaa\x00bbbb\x01aaaa\x02"),
            }
        }
        cases.push(("crc_tile_64k_and_bridges", s));
    }

    // 3. Periodic blocks (including all-same-byte and short period with RLE1 across lap).
    {
        let mut s = Vec::new();
        for _ in 0..400 {
            s.extend_from_slice(b"abcabc1234");
        }
        cases.push(("periodic_abc1234", s));
    }
    {
        let mut s = vec![b'A'; 500]; // 100 runs of AAAA + 'A' (65)
        cases.push(("periodic_all_A_500", s.split_off(0)));
    }
    {
        let mut s = Vec::new();
        for _ in 0..300 {
            s.extend_from_slice(b"xxxx\x03yz");
        }
        cases.push(("periodic_rle_across_lap", s));
    }

    // 4. Unfinished RLE1 run at exact end of block (must return ErrorKind::RunUnfinished!).
    {
        let mut s = Vec::new();
        for rep in 0..250 {
            s.extend_from_slice(b"{\"k\":\"template_value_");
            s.extend_from_slice(format!("{rep:03}").as_bytes());
            s.extend_from_slice(b"\"},");
        }
        s.extend_from_slice(b"WWWW"); // unfinished quartet!
        cases.push(("unfinished_rle_at_end", s));
    }

    let mut ws = WorkerState::default();
    let mut vstats = VisitStats::default();
    let mut passed = 0usize;

    for (name, raw) in &cases {
        let mut ref_out = Vec::new();
        let ref_res = rle::unrle_scalar(raw, &mut ref_out, 0);
        let b = make_bwt_block(raw);

        // Verify A2 standalone vs A4 subset invariant.
        let (a2_ref, _) = compute_a2_from_records(&b.records, &b.counts);
        let (a4_ref, _) = compute_a4_from_records(&b.records, &b.counts, &a2_ref);
        for ch in 0..256 {
            assert!(
                !a4_ref[ch] || a2_ref[ch],
                "{name}: A4 not subset of A2 at byte {ch}"
            );
        }

        // Test all 7 arms!
        // 1. Open-Shipped
        let mut out_ship = Vec::new();
        let r_ship = ws.run_open_shipped(&b, k, &mut out_ship);
        assert_eq!(r_ship.is_ok(), ref_res.is_ok(), "{name}: Open-Shipped err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_ship, ref_out, "{name}: Open-Shipped bytes mismatch");
            assert_eq!(r_ship.unwrap(), b.crc, "{name}: Open-Shipped crc mismatch");
        } else {
            assert_eq!(r_ship.unwrap_err(), ErrorKind::RunUnfinished);
        }

        // 2. Open-Tour-Dense
        let mut out_td = Vec::new();
        let r_td = ws.run_open_tour_dense(&b, k, &mut out_td);
        assert_eq!(r_td.is_ok(), ref_res.is_ok(), "{name}: Open-Tour-Dense err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_td, ref_out, "{name}: Open-Tour-Dense bytes mismatch");
            assert_eq!(r_td.unwrap(), b.crc, "{name}: Open-Tour-Dense crc mismatch");
        } else {
            assert_eq!(r_td.unwrap_err(), ErrorKind::RunUnfinished);
        }

        // 3. Open-Tour-Direct-Bulk
        let mut out_db = Vec::new();
        let r_db = ws.run_open_tour_direct::<false>(&b, k, &mut out_db, &mut vstats);
        assert_eq!(r_db.is_ok(), ref_res.is_ok(), "{name}: Open-Tour-Direct-Bulk err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_db, ref_out, "{name}: Open-Tour-Direct-Bulk bytes mismatch");
            assert_eq!(r_db.unwrap(), b.crc, "{name}: Open-Tour-Direct-Bulk crc mismatch");
        } else {
            assert_eq!(r_db.unwrap_err(), ErrorKind::RunUnfinished);
        }

        // 4. Open-Tour-Direct-Tiled
        let mut out_dt = Vec::new();
        let r_dt = ws.run_open_tour_direct::<true>(&b, k, &mut out_dt, &mut vstats);
        assert_eq!(r_dt.is_ok(), ref_res.is_ok(), "{name}: Open-Tour-Direct-Tiled err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_dt, ref_out, "{name}: Open-Tour-Direct-Tiled bytes mismatch");
            assert_eq!(r_dt.unwrap(), b.crc, "{name}: Open-Tour-Direct-Tiled crc mismatch");
        } else {
            assert_eq!(r_dt.unwrap_err(), ErrorKind::RunUnfinished);
        }

        // 5. D-Island
        let r_di = dense_build_island(&b.records, b.counts, b.n, b.orig_ptr as usize, b.crc);
        assert_eq!(r_di.is_ok(), ref_res.is_ok(), "{name}: D-Island err mismatch");
        if let Ok((tape, cur)) = r_di {
            let mut out_di = Vec::new();
            cur.direct(&tape, &mut out_di);
            assert_eq!(out_di, ref_out, "{name}: D-Island bytes mismatch");
            assert_eq!(crc::crc32(&out_di, k), b.crc);
        }

        // 6. O-Island-8
        let r_oi8 = ws.build_open_island(&b, 8);
        assert_eq!(r_oi8.is_ok(), ref_res.is_ok(), "{name}: O-Island-8 err mismatch");
        if let Ok((tape, cur)) = r_oi8 {
            let mut out_oi8 = Vec::new();
            cur.direct(&tape, &mut out_oi8);
            assert_eq!(out_oi8, ref_out, "{name}: O-Island-8 bytes mismatch");
            assert_eq!(crc::crc32(&out_oi8, k), b.crc);
        }

        // 7. O-Island-16
        let r_oi16 = ws.build_open_island(&b, 16);
        assert_eq!(r_oi16.is_ok(), ref_res.is_ok(), "{name}: O-Island-16 err mismatch");
        if let Ok((tape, cur)) = r_oi16 {
            let mut out_oi16 = Vec::new();
            cur.direct(&tape, &mut out_oi16);
            assert_eq!(out_oi16, ref_out, "{name}: O-Island-16 bytes mismatch");
            assert_eq!(crc::crc32(&out_oi16, k), b.crc);
        }

        // 8. Rescue R1: Open-Tour-Direct-v2 (Bulk & Tiled) + O-Island-8/16-v2
        let mut out_v2b = Vec::new();
        let r_v2b = ws.run_open_tour_direct_v2::<false>(&b, k, &mut out_v2b, &mut vstats);
        assert_eq!(r_v2b.is_ok(), ref_res.is_ok(), "{name}: v2-Bulk err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_v2b, ref_out, "{name}: v2-Bulk bytes mismatch");
            assert_eq!(r_v2b.unwrap(), b.crc, "{name}: v2-Bulk crc mismatch");
        } else {
            assert_eq!(r_v2b.unwrap_err(), ErrorKind::RunUnfinished);
        }
        let mut out_v2t = Vec::new();
        let r_v2t = ws.run_open_tour_direct_v2::<true>(&b, k, &mut out_v2t, &mut vstats);
        assert_eq!(r_v2t.is_ok(), ref_res.is_ok(), "{name}: v2-Tiled err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_v2t, ref_out, "{name}: v2-Tiled bytes mismatch");
            assert_eq!(r_v2t.unwrap(), b.crc, "{name}: v2-Tiled crc mismatch");
        } else {
            assert_eq!(r_v2t.unwrap_err(), ErrorKind::RunUnfinished);
        }
        for lim in [8u32, 16u32] {
            let r_oi_v2 = ws.build_open_island_v2(&b, lim);
            assert_eq!(r_oi_v2.is_ok(), ref_res.is_ok(), "{name}: O-Island-{lim}-v2 err mismatch");
            if let Ok((tape, cur)) = r_oi_v2 {
                let mut out_oi = Vec::new();
                cur.direct(&tape, &mut out_oi);
                assert_eq!(out_oi, ref_out, "{name}: O-Island-{lim}-v2 bytes mismatch");
                assert_eq!(crc::crc32(&out_oi, k), b.crc);
            }
        }

        // 9. Rescue R2: compute_a4_diag exactness + Open-Tour-Direct-v3 (Bulk & Tiled)
        let (a4_diag, cands_diag, _) =
            compute_a4_diag(&b.records, &b.counts, &mut ws.a4_scratch);
        let (_, cands_ref) = compute_a4_from_records(&b.records, &b.counts, &a2_ref);
        assert_eq!(a4_diag, a4_ref, "{name}: compute_a4_diag mask mismatch");
        assert_eq!(cands_diag, cands_ref, "{name}: compute_a4_diag cand count mismatch");

        let mut out_v3b = Vec::new();
        let r_v3b = ws.run_open_tour_direct_v3::<false>(&b, k, &mut out_v3b, &mut vstats);
        assert_eq!(r_v3b.is_ok(), ref_res.is_ok(), "{name}: v3-Bulk err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_v3b, ref_out, "{name}: v3-Bulk bytes mismatch");
            assert_eq!(r_v3b.unwrap(), b.crc, "{name}: v3-Bulk crc mismatch");
        } else {
            assert_eq!(r_v3b.unwrap_err(), ErrorKind::RunUnfinished);
        }
        let mut out_v3t = Vec::new();
        let r_v3t = ws.run_open_tour_direct_v3::<true>(&b, k, &mut out_v3t, &mut vstats);
        assert_eq!(r_v3t.is_ok(), ref_res.is_ok(), "{name}: v3-Tiled err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_v3t, ref_out, "{name}: v3-Tiled bytes mismatch");
            assert_eq!(r_v3t.unwrap(), b.crc, "{name}: v3-Tiled crc mismatch");
        } else {
            assert_eq!(r_v3t.unwrap_err(), ErrorKind::RunUnfinished);
        }

        // 10. Rescue R3: Open-Coarse-16-Deferred (with PieceFold parity) & Open-Coarse-16-Gather
        let mut pieces = CoarsePieces::default();
        let r_c16 = ws.run_open_coarse_16_into(&b, k, &mut pieces);
        assert_eq!(r_c16.is_ok(), ref_res.is_ok(), "{name}: Coarse-16 err mismatch");
        if ref_res.is_ok() {
            let (c16_crc, _) = r_c16.unwrap();
            assert_eq!(c16_crc, b.crc, "{name}: Coarse-16 crc mismatch");
            assert_eq!(
                pieces.fold_into(0),
                fold_u64(0, &ref_out),
                "{name}: Coarse-16 PieceFold mismatch"
            );
            let mut out_g = Vec::new();
            pieces.gather_into(&mut out_g);
            assert_eq!(out_g, ref_out, "{name}: Coarse-16 gathered bytes mismatch");
        } else {
            assert_eq!(r_c16.unwrap_err(), ErrorKind::RunUnfinished);
        }
        let mut out_c16g = Vec::new();
        let r_c16g = ws.run_open_coarse_16_gather(&b, k, &mut out_c16g);
        assert_eq!(r_c16g.is_ok(), ref_res.is_ok(), "{name}: Coarse-16-Gather err mismatch");
        if ref_res.is_ok() {
            assert_eq!(out_c16g, ref_out, "{name}: Coarse-16-Gather bytes mismatch");
            assert_eq!(r_c16g.unwrap(), b.crc, "{name}: Coarse-16-Gather crc mismatch");
        } else {
            assert_eq!(r_c16g.unwrap_err(), ErrorKind::RunUnfinished);
        }

        passed += 1;
        println!(
            "EDGE PASS {:30} n={:6} ref_ok={} a2_syms={} a4_syms={}",
            name,
            b.n,
            ref_res.is_ok(),
            a2_ref.iter().filter(|&&x| x).count(),
            a4_ref.iter().filter(|&&x| x).count()
        );
    }

    // 5. Corrupted non-single-cycle column: verify all rescue arms fall back and match Open-Shipped!
    {
        let mut l = Vec::with_capacity(6000);
        for i in 0..3000 {
            l.push(b'a' + (i % 5) as u8);
            l.push(b'f' + (i % 5) as u8);
        }
        let mut counts = [0u32; 256];
        for &c in &l {
            counts[c as usize] += 1;
        }
        let mut records = Vec::new();
        let mut i = 0;
        while i < l.len() {
            let a = l[i];
            let mut j = i + 1;
            while j < l.len() && l[j] == a && j - i < 127 {
                j += 1;
            }
            records.push(((a as u16) << 8) | ((j - i) as u16));
            i = j;
        }
        let b = BlockData {
            injective: Kernel::probe_records_injective(&records),
            records,
            counts,
            n: l.len(),
            orig_ptr: 0,
            crc: 0,
            end: None,
            is_runs: true,
            col_l: l,
        };
        let mut out_ship = Vec::new();
        let r_ship = ws.run_open_shipped(&b, k, &mut out_ship);
        let mut out_dt = Vec::new();
        let r_dt = ws.run_open_tour_direct::<true>(&b, k, &mut out_dt, &mut vstats);
        let mut out_v3 = Vec::new();
        let r_v3 = ws.run_open_tour_direct_v3::<true>(&b, k, &mut out_v3, &mut vstats);
        let mut out_c16 = Vec::new();
        let r_c16 = ws.run_open_coarse_16_gather(&b, k, &mut out_c16);
        assert_eq!(r_ship, r_dt, "corrupt column status mismatch (v1)");
        assert_eq!(r_ship, r_v3, "corrupt column status mismatch (v3)");
        assert_eq!(r_ship, r_c16, "corrupt column status mismatch (Coarse-16)");
        if r_ship.is_ok() {
            assert_eq!(out_ship, out_dt, "corrupt column bytes mismatch (v1)");
            assert_eq!(out_ship, out_v3, "corrupt column bytes mismatch (v3)");
            assert_eq!(out_ship, out_c16, "corrupt column bytes mismatch (Coarse-16)");
        }
        passed += 1;
        println!("EDGE PASS {:30} n={:6} fallback_parity=OK", "corrupt_non_bwt_column", b.n);
    }

    // 6. Exhaustive forced cross-seam RLE1 & PieceFold adversarial suite for Rescue R3 (`unrle_coarse_pieces`):
    //    Tests EVERY 2-way and 3-way split (plus 1-byte bridge splits) of rich RLE1 streams
    //    containing `aaaa`, `aaaaa`, `aaaabbbb`, `aaaa\x00aaa`, count=0/1/2/255, and `RunUnfinished`.
    {
        let mut rich = Vec::new();
        rich.extend_from_slice(b"xy");
        rich.extend_from_slice(b"aaaa\x00aaa"); // post-count reset must NOT trigger
        rich.extend_from_slice(b"bbbbb"); // overlapping 5-byte run (`b` is count 98!)
        rich.extend_from_slice(b"cccc\x01dddd\x02"); // adjacent runs distance 4
        rich.extend_from_slice(b"eeee\x00ffff\xff"); // count=0 and count=255
        rich.extend_from_slice(b"gggg\x04gggg\x00"); // repeated same byte after count
        rich.extend_from_slice(b"z");

        let mut ref_out = rich.clone();
        let mut runs = Vec::new();
        let mut stage = Vec::new();
        let ref_crc = rle::unrle_in_place(&mut ref_out, &mut runs, &mut stage, k).unwrap();
        let ref_fold = fold_u64(0, &ref_out);

        let mut cases_checked = 0usize;
        let len = rich.len();
        let mut pieces = CoarsePieces::default();
        let mut gathered = Vec::new();

        // All 2-way and 3-way cuts across the entire rich stream.
        for c1 in 0..=len {
            for c2 in c1..=len {
                pieces.clear_for_block();
                pieces.segs[0].extend_from_slice(&rich[..c1]);
                pieces.segs[1].extend_from_slice(&rich[c1..c2]);
                pieces.segs[2].extend_from_slice(&rich[c2..]);
                pieces.order[0] = 0;
                pieces.order[1] = 1;
                pieces.order[2] = 2;
                pieces.num_segs = 3;
                for s in 0..3 {
                    pieces.ends[s] = pieces.segs[s].len();
                }
                let (got_crc, _) =
                    unrle_coarse_pieces(&mut pieces, &mut runs, &mut stage, k).unwrap();
                assert_eq!(got_crc, ref_crc, "seam 3-way crc mismatch at ({c1},{c2})");
                assert_eq!(
                    pieces.fold_into(0),
                    ref_fold,
                    "seam 3-way fold mismatch at ({c1},{c2})"
                );
                pieces.gather_into(&mut gathered);
                assert_eq!(gathered, ref_out, "seam 3-way bytes mismatch at ({c1},{c2})");
                cases_checked += 1;
            }
        }

        // 1-byte bridge test: `[a][a][a][a][count][a][a][a][b][b][b][b][0][c]` across 14 segments!
        let bridge = b"aaaa\x05aaabbbb\x00c";
        let mut b_ref = bridge.to_vec();
        let b_crc = rle::unrle_in_place(&mut b_ref, &mut runs, &mut stage, k).unwrap();
        pieces.clear_for_block();
        for (i, &ch) in bridge.iter().enumerate() {
            pieces.segs[i].push(ch);
            pieces.order[i] = i as u8;
            pieces.ends[i] = 1;
        }
        pieces.num_segs = bridge.len();
        let (got_crc, _) = unrle_coarse_pieces(&mut pieces, &mut runs, &mut stage, k).unwrap();
        assert_eq!(got_crc, b_crc);
        assert_eq!(pieces.fold_into(0), fold_u64(0, &b_ref));
        pieces.gather_into(&mut gathered);
        assert_eq!(gathered, b_ref);
        cases_checked += 1;

        // Unfinished RLE1 straddling seams at EVERY cut position in `"xyzaaaa"`.
        let unfin = b"xyzaaaa";
        for cut in 0..=unfin.len() {
            pieces.clear_for_block();
            pieces.segs[0].extend_from_slice(&unfin[..cut]);
            pieces.segs[1].extend_from_slice(&unfin[cut..]);
            pieces.order[0] = 0;
            pieces.order[1] = 1;
            pieces.num_segs = 2;
            pieces.ends[0] = cut;
            pieces.ends[1] = unfin.len() - cut;
            let res = unrle_coarse_pieces(&mut pieces, &mut runs, &mut stage, k);
            assert_eq!(
                res.unwrap_err(),
                ErrorKind::RunUnfinished,
                "seam unfinished mismatch at cut={cut}"
            );
            cases_checked += 1;
        }

        passed += 1;
        println!(
            "EDGE PASS {:30} splits={cases_checked} seam_exhaustive=OK",
            "coarse_seam_exhaustive"
        );
    }

    println!("ALL {passed}/{passed} SYNTHETIC EDGE CASES PASSED ACROSS ALL ARMS (ORIG + R1 + R2 + R3)");
}

// ---------------------------------------------------------------------------
// Part A: Exact 431-block structural & quartet-alphabet census
// ---------------------------------------------------------------------------

fn run_census(corpus_path: &str) {
    let k = Kernels::detect();
    let data = std::fs::read(corpus_path).expect("read corpus");
    let ref_all = mibz2::decode(&data).expect("mibz2::decode reference");
    assert_eq!(ref_all.len(), 209_700_196);
    let blocks = scan_blocks(&data, k);
    assert_eq!(blocks.len(), 431);

    let mut ws = WorkerState::default();
    let mut sum_a2_syms = 0usize;
    let mut sum_a4_syms = 0usize;
    let mut max_a2_syms = 0usize;
    let mut max_a4_syms = 0usize;
    let mut zero_a2_blocks = 0usize;
    let mut zero_a4_blocks = 0usize;
    let mut open_blocks_16 = 0usize;
    let mut open_blocks_8 = 0usize;
    let mut total_a4_cands = 0usize;

    let mut sum_v_all_16 = VisitStats::default();
    let mut sum_v_a2_16 = VisitStats::default();
    let mut sum_v_a4_16 = VisitStats::default();
    let mut sum_v_v2_16 = VisitStats::default();
    let mut sum_v_v3_16 = VisitStats::default();
    let mut sum_v_a2_8 = VisitStats::default();
    let mut total_diag_runs = 0usize;
    let mut total_records = 0usize;
    let mut coarse_total = CoarseRleStats::default();
    let mut coarse_max_pieces = 0usize;
    let mut coarse_pieces_buf = CoarsePieces::default();
    let mut coarse_gather_buf = Vec::new();
    let mut dict_bytes_16 = 0usize;
    let mut dict_codes_16 = 0usize;
    let mut dict_bytes_8 = 0usize;
    let mut dict_codes_8 = 0usize;

    // Programme size aggregates (x1 copy, all 431 blocks).
    let (mut di_pool, mut di_ops, mut di_stops) = (0usize, 0usize, 0usize);
    let (mut o8_pool, mut o8_ops, mut o8_stops) = (0usize, 0usize, 0usize);
    let (mut o16_pool, mut o16_ops, mut o16_stops) = (0usize, 0usize, 0usize);

    let mut ref_off = 0usize;
    let all_active = [true; 256];

    for (bi, b) in blocks.iter().enumerate() {
        total_records += b.records.len();
        let (a2_standalone, _) = compute_a2_from_records(&b.records, &b.counts);
        let (a4, cands) = compute_a4_from_records(&b.records, &b.counts, &a2_standalone);
        let (a4_diag, cands_diag, druns) =
            compute_a4_diag(&b.records, &b.counts, &mut ws.a4_scratch);
        assert_eq!(a4_diag, a4, "compute_a4_diag mask mismatch block {bi}");
        assert_eq!(cands_diag, cands, "compute_a4_diag cands mismatch block {bi}");
        total_diag_runs += druns;
        total_a4_cands += cands;

        let n_a2 = a2_standalone.iter().filter(|&&x| x).count();
        let n_a4 = a4.iter().filter(|&&x| x).count();
        sum_a2_syms += n_a2;
        sum_a4_syms += n_a4;
        max_a2_syms = max_a2_syms.max(n_a2);
        max_a4_syms = max_a4_syms.max(n_a4);
        if n_a2 == 0 {
            zero_a2_blocks += 1;
        }
        if n_a4 == 0 {
            zero_a4_blocks += 1;
        }

        // Verify D-Island on block `bi`.
        let (t_di, c_di) = dense_build_island(&b.records, b.counts, b.n, b.orig_ptr as usize, b.crc)
            .expect("D-Island");
        let mut out_di = Vec::new();
        c_di.direct(&t_di, &mut out_di);
        assert_eq!(
            out_di,
            &ref_all[ref_off..ref_off + out_di.len()],
            "D-Island mismatch block {bi}"
        );
        assert_eq!(crc::crc32(&out_di, k), b.crc);
        di_pool += t_di.pool.len();
        di_ops += t_di.ops.len();
        di_stops += c_di.stops.len();

        // Verify Rescue R3 (`Open-Coarse-16-Deferred`) on block `bi` (all 431 blocks!).
        let (c16_crc, c16_st) = ws
            .run_open_coarse_16_into(b, k, &mut coarse_pieces_buf)
            .expect("Coarse-16");
        assert_eq!(c16_crc, b.crc, "Coarse-16 crc mismatch block {bi}");
        assert_eq!(
            coarse_pieces_buf.fold_into(0),
            fold_u64(0, &out_di),
            "Coarse-16 PieceFold mismatch block {bi}"
        );
        coarse_pieces_buf.gather_into(&mut coarse_gather_buf);
        assert_eq!(coarse_gather_buf, out_di, "Coarse-16 bytes mismatch block {bi}");
        coarse_total.total_pieces += c16_st.total_pieces;
        coarse_total.seam_crossings += c16_st.seam_crossings;
        coarse_total.run_free_segs += c16_st.run_free_segs;
        coarse_total.shifted_segs += c16_st.shifted_segs;
        coarse_max_pieces = coarse_max_pieces.max(c16_st.total_pieces);

        // Verify O-Island-8 and O-Island-16 on block `bi`.
        let (t_o8, c_o8) = ws.build_open_island(b, 8).expect("O-Island-8");
        let mut out_o8 = Vec::new();
        c_o8.direct(&t_o8, &mut out_o8);
        assert_eq!(out_o8, out_di, "O-Island-8 mismatch block {bi}");
        assert_eq!(c_o8.stops.len(), c_di.stops.len(), "O-Island-8 stop count mismatch block {bi}");
        o8_pool += t_o8.pool.len();
        o8_ops += t_o8.ops.len();
        o8_stops += c_o8.stops.len();

        let (t_o16, c_o16) = ws.build_open_island(b, 16).expect("O-Island-16");
        let mut out_o16 = Vec::new();
        c_o16.direct(&t_o16, &mut out_o16);
        assert_eq!(out_o16, out_di, "O-Island-16 mismatch block {bi}");
        assert_eq!(
            c_o16.stops.len(),
            c_di.stops.len(),
            "O-Island-16 stop count mismatch block {bi}"
        );
        o16_pool += t_o16.pool.len();
        o16_ops += t_o16.ops.len();
        o16_stops += c_o16.stops.len();

        // Measure LIMIT=16 OpenCells + fused A2 parity + visit stats under A_all, A_2, A_4, v2, v3.
        let mut out_tmp = Vec::new();
        let mut a2_fused = [false; 256];
        if b.is_runs {
            if let Some((stats, mark, bits)) = ws.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                16,
                true,
                &mut out_tmp,
                &mut a2_fused,
            ) {
                open_blocks_16 += 1;
                assert_eq!(a2_fused, a2_standalone, "Fused Pass-1 A2 mismatch block {bi}");
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = ws.kernel.probe_tables_mut(m);
                assert!(eligible);
                let order = ws.tour.route(edges, mark, bits, lens.len()).expect("Tour route");

                // 1) A_all
                let _ = classify_dict_rle(inline, lens, spelling, &all_active, &mut ws.tour.tagged_lens);
                let mut o = Vec::new();
                let c = ws
                    .tour
                    .spell_direct::<true, true>(
                        &order,
                        inline,
                        &ws.tour.tagged_lens,
                        spelling,
                        &all_active,
                        b.n,
                        k,
                        &mut o,
                        &mut sum_v_all_16,
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(o, out_di);
                assert_eq!(c, b.crc);

                // 2) A_2
                let ds = classify_dict_rle(inline, lens, spelling, &a2_fused, &mut ws.tour.tagged_lens);
                dict_bytes_16 += ds.dict_bytes_scanned;
                dict_codes_16 += ds.total_codes;
                let c2 = ws
                    .tour
                    .spell_direct::<true, true>(
                        &order,
                        inline,
                        &ws.tour.tagged_lens,
                        spelling,
                        &a2_fused,
                        b.n,
                        k,
                        &mut o,
                        &mut sum_v_a2_16,
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(o, out_di);
                assert_eq!(c2, b.crc);

                // 3) A_4 (original strict boundary rule)
                let _ = classify_dict_rle(inline, lens, spelling, &a4, &mut ws.tour.tagged_lens);
                let c4 = ws
                    .tour
                    .spell_direct::<true, true>(
                        &order,
                        inline,
                        &ws.tour.tagged_lens,
                        spelling,
                        &a4,
                        b.n,
                        k,
                        &mut o,
                        &mut sum_v_a4_16,
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(o, out_di);
                assert_eq!(c4, b.crc);

                // 4) Rescue R1 (zero-A2 register-literal fast path v2)
                let _ = classify_dict_rle_v2(inline, lens, spelling, &mut ws.tour.tagged_lens);
                let cv2 = ws
                    .tour
                    .spell_direct_v2::<true, true>(
                        &order,
                        inline,
                        &ws.tour.tagged_lens,
                        spelling,
                        b.n,
                        k,
                        &mut o,
                        &mut sum_v_v2_16,
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(o, out_di);
                assert_eq!(cv2, b.crc);

                // 5) Rescue R2 (exact A_4 + relaxed boundary + single-branch v3)
                let _ =
                    classify_dict_rle_v3(inline, lens, spelling, &a4_diag, &mut ws.tour.tagged_lens);
                let cv3 = ws
                    .tour
                    .spell_direct_v3::<true, true>(
                        &order,
                        inline,
                        &ws.tour.tagged_lens,
                        spelling,
                        &a4_diag,
                        b.n,
                        k,
                        &mut o,
                        &mut sum_v_v3_16,
                    )
                    .unwrap()
                    .unwrap();
                assert_eq!(o, out_di);
                assert_eq!(cv3, b.crc);
            }

            // Also measure LIMIT=8 dictionary/visit stats under A_2.
            if let Some((stats, mark, bits)) = ws.kernel.probe_construct_untimed(
                &b.records,
                &b.counts,
                b.injective,
                b.n as u32,
                b.orig_ptr,
                8,
                true,
                &mut out_tmp,
                &mut a2_fused,
            ) {
                open_blocks_8 += 1;
                assert_eq!(a2_fused, a2_standalone, "Fused Pass-1 A2(lim=8) mismatch block {bi}");
                let m = stats.retained;
                let (edges, inline, lens, spelling, eligible) = ws.kernel.probe_tables_mut(m);
                if eligible {
                    if let Some(order) = ws.tour.route(edges, mark, bits, lens.len()) {
                        let ds8 =
                            classify_dict_rle(inline, lens, spelling, &a2_fused, &mut ws.tour.tagged_lens);
                        dict_bytes_8 += ds8.dict_bytes_scanned;
                        dict_codes_8 += ds8.total_codes;
                        let mut o = Vec::new();
                        let c8 = ws
                            .tour
                            .spell_direct::<true, true>(
                                &order,
                                inline,
                                &ws.tour.tagged_lens,
                                spelling,
                                &a2_fused,
                                b.n,
                                k,
                                &mut o,
                                &mut sum_v_a2_8,
                            )
                            .unwrap()
                            .unwrap();
                        assert_eq!(o, out_di);
                        assert_eq!(c8, b.crc);
                    }
                }
            }
        }

        ref_off += out_di.len();
    }
    assert_eq!(ref_off, ref_all.len());

    println!("=== CENSUS SUMMARY (431 pinned Wikidata blocks, 209,700,196 decoded B) ===");
    println!("open_blocks_16={open_blocks_16} open_blocks_8={open_blocks_8}");
    println!(
        "quartet_alphabet: mean_A2={:.2} max_A2={max_a2_syms} zero_A2_blocks={zero_a2_blocks}/431 | mean_A4={:.2} max_A4={max_a4_syms} zero_A4_blocks={zero_a4_blocks}/431 | total_A4_cands={total_a4_cands} | diag_runs={total_diag_runs}/{total_records} ({:.2}%) parity=431/431",
        sum_a2_syms as f64 / 431.0,
        sum_a4_syms as f64 / 431.0,
        100.0 * total_diag_runs as f64 / total_records as f64
    );
    let report_v = |label: &str, v: VisitStats| {
        let tot = v.fast_short_visits + v.fast_long_visits + v.slow_visits;
        let fast = v.fast_short_visits + v.fast_long_visits;
        println!(
            "visits[{label:10}]: total={tot} fast={fast} ({:.2}%: short={} long={}) slow={} ({:.2}%) slow_bytes={} ({:.2}% of 209.7M) counts={}",
            100.0 * fast as f64 / tot as f64,
            v.fast_short_visits,
            v.fast_long_visits,
            v.slow_visits,
            100.0 * v.slow_visits as f64 / tot as f64,
            v.slow_bytes,
            100.0 * v.slow_bytes as f64 / 209_706_557.0,
            v.rle_counts_applied
        );
    };
    report_v("L16_A_all", sum_v_all_16);
    report_v("L16_A2", sum_v_a2_16);
    report_v("L16_A4", sum_v_a4_16);
    report_v("L16_v2", sum_v_v2_16);
    report_v("L16_v3", sum_v_v3_16);
    report_v("L8_A2", sum_v_a2_8);
    println!(
        "coarse16_census: total_pieces={} (mean={:.2}/block, max={}) seam_crossings={} run_free_segs={} shifted_segs={} (all 431/431 byte+CRC+PieceFold=OK)",
        coarse_total.total_pieces,
        coarse_total.total_pieces as f64 / 431.0,
        coarse_max_pieces,
        coarse_total.seam_crossings,
        coarse_total.run_free_segs,
        coarse_total.shifted_segs
    );
    println!(
        "dict_scanned: L16={dict_bytes_16} B ({dict_codes_16} codes, {:.2}x smaller than 209.7M) | L8={dict_bytes_8} B ({dict_codes_8} codes)",
        209_706_557.0 / dict_bytes_16 as f64
    );
    let fmt_prog = |name: &str, pool: usize, ops: usize, stops: usize| {
        let logical_x1 = pool + 4 * ops + 8 * stops;
        println!(
            "prog[{name:11}]: pool={pool} B ops={ops} ({} B) stops={stops} ({} B) logical_x1={logical_x1} B ({:.2} MB) logical_x4={:.2} MB",
            4 * ops,
            8 * stops,
            logical_x1 as f64 / 1e6,
            4.0 * logical_x1 as f64 / 1e6
        );
    };
    fmt_prog("D-Island", di_pool, di_ops, di_stops);
    fmt_prog("O-Island-8", o8_pool, o8_ops, o8_stops);
    fmt_prog("O-Island-16", o16_pool, o16_ops, o16_stops);
}

// ---------------------------------------------------------------------------
// Part B: Shuffled Paired Benchmark Ledger (Post-MTF 1T, Full E2E 1T, Ordered Lending 2T x4)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Loan {
    out: Vec<u8>,
}

fn run_lending_supplied(
    items: &[(IslandTape, IslandCursor)],
    w: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> (usize, u64, Duration, u64) {
    let mut loans: Vec<Loan> = (0..(w * 2)).map(|_| Loan::default()).collect();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut wait = Duration::ZERO;
    let r_cpu0 = thread_cpu_ns();
    let mut worker_cpu_ns = 0u64;
    std::thread::scope(|s| {
        let mut channels = Vec::new();
        let mut handles = Vec::new();
        for (id, pair) in loans.chunks_exact_mut(2).enumerate() {
            let (give, take) = sync_channel::<Loan>(2);
            let (send, recv) = sync_channel::<(Loan, u32)>(2);
            for b in pair {
                give.send(std::mem::take(b)).unwrap();
            }
            channels.push((give, recv));
            let work = items.iter().skip(id).step_by(w);
            handles.push(s.spawn(move || {
                let c0 = thread_cpu_ns();
                for (tape, cur) in work {
                    let mut loan = take.recv().unwrap();
                    cur.direct(tape, &mut loan.out);
                    let c = crc::crc32(&loan.out, k);
                    assert_eq!(c, tape.crc);
                    send.send((loan, c)).unwrap();
                }
                let ret = [take.recv().unwrap(), take.recv().unwrap()];
                (ret, thread_cpu_ns().saturating_sub(c0))
            }));
        }
        for (i, (tape, _)) in items.iter().enumerate() {
            let (give, recv) = &channels[i % w];
            let t0 = Instant::now();
            let (loan, c) = recv.recv().unwrap();
            wait += t0.elapsed();
            combined = combined.rotate_left(1) ^ c;
            if let Some(end) = tape.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(&loan.out[..], &raw[p..p + loan.out.len()]);
            }
            total += loan.out.len();
            sum = fold_u64(sum, std::hint::black_box(&loan.out));
            give.send(loan).unwrap();
        }
        for (h, pair) in handles.into_iter().zip(loans.chunks_exact_mut(2)) {
            let ([x, y], wcpu) = h.join().unwrap();
            pair[0] = x;
            pair[1] = y;
            worker_cpu_ns += wcpu;
        }
    });
    let total_cpu_ns = worker_cpu_ns + thread_cpu_ns().saturating_sub(r_cpu0);
    assert_eq!(combined, 0);
    (total, sum, wait, total_cpu_ns)
}

#[derive(Clone, Copy)]
enum PaidMode {
    OpenShipped,
    OpenTourDense,
    OpenTourDirectV2Tiled,
    OpenTourDirectV3Tiled,
    OpenIsland16V2,
    OpenCoarse16Gather,
}

fn run_lending_paid(
    blocks: &[BlockData],
    copies: usize,
    mode: PaidMode,
    w: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> (usize, u64, Duration, u64) {
    let total_blocks = blocks.len() * copies;
    let mut loans: Vec<Loan> = (0..(w * 2)).map(|_| Loan::default()).collect();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut wait = Duration::ZERO;
    let r_cpu0 = thread_cpu_ns();
    let mut worker_cpu_ns = 0u64;
    std::thread::scope(|s| {
        let mut channels = Vec::new();
        let mut handles = Vec::new();
        for (id, pair) in loans.chunks_exact_mut(2).enumerate() {
            let (give, take) = sync_channel::<Loan>(2);
            let (send, recv) = sync_channel::<(Loan, u32)>(2);
            for b in pair {
                give.send(std::mem::take(b)).unwrap();
            }
            channels.push((give, recv));
            handles.push(s.spawn(move || {
                let c0 = thread_cpu_ns();
                let mut ws = WorkerState::default();
                let mut vstats = VisitStats::default();
                let mut idx = id;
                while idx < total_blocks {
                    let b = &blocks[idx % blocks.len()];
                    let mut loan = take.recv().unwrap();
                    let c = match mode {
                        PaidMode::OpenShipped => ws.run_open_shipped(b, k, &mut loan.out).unwrap(),
                        PaidMode::OpenTourDense => {
                            ws.run_open_tour_dense(b, k, &mut loan.out).unwrap()
                        }
                        PaidMode::OpenTourDirectV2Tiled => ws
                            .run_open_tour_direct_v2::<true>(b, k, &mut loan.out, &mut vstats)
                            .unwrap(),
                        PaidMode::OpenTourDirectV3Tiled => ws
                            .run_open_tour_direct_v3::<true>(b, k, &mut loan.out, &mut vstats)
                            .unwrap(),
                        PaidMode::OpenIsland16V2 => {
                            let (tape, cur) = ws.build_open_island_v2(b, 16).unwrap();
                            cur.direct(&tape, &mut loan.out);
                            crc::crc32(&loan.out, k)
                        }
                        PaidMode::OpenCoarse16Gather => {
                            ws.run_open_coarse_16_gather(b, k, &mut loan.out).unwrap()
                        }
                    };
                    assert_eq!(c, b.crc);
                    send.send((loan, c)).unwrap();
                    idx += w;
                }
                let ret = [take.recv().unwrap(), take.recv().unwrap()];
                (ret, thread_cpu_ns().saturating_sub(c0))
            }));
        }
        for i in 0..total_blocks {
            let b = &blocks[i % blocks.len()];
            let (give, recv) = &channels[i % w];
            let t0 = Instant::now();
            let (loan, c) = recv.recv().unwrap();
            wait += t0.elapsed();
            combined = combined.rotate_left(1) ^ c;
            if let Some(end) = b.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(&loan.out[..], &raw[p..p + loan.out.len()]);
            }
            total += loan.out.len();
            sum = fold_u64(sum, std::hint::black_box(&loan.out));
            give.send(loan).unwrap();
        }
        for (h, pair) in handles.into_iter().zip(loans.chunks_exact_mut(2)) {
            let ([x, y], wcpu) = h.join().unwrap();
            pair[0] = x;
            pair[1] = y;
            worker_cpu_ns += wcpu;
        }
    });
    let total_cpu_ns = worker_cpu_ns + thread_cpu_ns().saturating_sub(r_cpu0);
    assert_eq!(combined, 0);
    (total, sum, wait, total_cpu_ns)
}

/// Rescue R3 ordered-lending pipeline (`Open-Coarse-16-Deferred`): loans reusable `CoarsePieces`
/// (`<= 16` expanded coarse segments) directly to the ordered reader with zero contiguous gather.
fn run_lending_paid_coarse(
    blocks: &[BlockData],
    copies: usize,
    w: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> (usize, u64, Duration, u64) {
    let total_blocks = blocks.len() * copies;
    let mut loans: Vec<CoarsePieces> = (0..(w * 2)).map(|_| CoarsePieces::default()).collect();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut wait = Duration::ZERO;
    let r_cpu0 = thread_cpu_ns();
    let mut worker_cpu_ns = 0u64;
    let mut check_buf = Vec::new();
    std::thread::scope(|s| {
        let mut channels = Vec::new();
        let mut handles = Vec::new();
        for (id, pair) in loans.chunks_exact_mut(2).enumerate() {
            let (give, take) = sync_channel::<CoarsePieces>(2);
            let (send, recv) = sync_channel::<(CoarsePieces, u32)>(2);
            for b in pair {
                give.send(std::mem::take(b)).unwrap();
            }
            channels.push((give, recv));
            handles.push(s.spawn(move || {
                let c0 = thread_cpu_ns();
                let mut ws = WorkerState::default();
                let mut idx = id;
                while idx < total_blocks {
                    let b = &blocks[idx % blocks.len()];
                    let mut loan = take.recv().unwrap();
                    let (c, _) = ws.run_open_coarse_16_into(b, k, &mut loan).unwrap();
                    assert_eq!(c, b.crc);
                    send.send((loan, c)).unwrap();
                    idx += w;
                }
                let ret = [take.recv().unwrap(), take.recv().unwrap()];
                (ret, thread_cpu_ns().saturating_sub(c0))
            }));
        }
        for i in 0..total_blocks {
            let b = &blocks[i % blocks.len()];
            let (give, recv) = &channels[i % w];
            let t0 = Instant::now();
            let (loan, c) = recv.recv().unwrap();
            wait += t0.elapsed();
            combined = combined.rotate_left(1) ^ c;
            if let Some(end) = b.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if let Some(raw) = reference {
                loan.gather_into(&mut check_buf);
                let p = total % raw.len();
                assert_eq!(&check_buf[..], &raw[p..p + check_buf.len()]);
            }
            total += loan.total_bytes();
            sum = loan.fold_into(sum);
            give.send(loan).unwrap();
        }
        for (h, pair) in handles.into_iter().zip(loans.chunks_exact_mut(2)) {
            let ([x, y], wcpu) = h.join().unwrap();
            pair[0] = x;
            pair[1] = y;
            worker_cpu_ns += wcpu;
        }
    });
    let total_cpu_ns = worker_cpu_ns + thread_cpu_ns().saturating_sub(r_cpu0);
    assert_eq!(combined, 0);
    (total, sum, wait, total_cpu_ns)
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn run_bench(corpus_path: &str, rounds: usize) {
    let k = Kernels::detect();
    let data = std::fs::read(corpus_path).expect("read corpus");
    let ref_all = mibz2::decode(&data).expect("mibz2::decode");
    assert_eq!(ref_all.len(), 209_700_196);
    let blocks = scan_blocks(&data, k);
    assert_eq!(blocks.len(), 431);

    // 1. Measure full Huffman + MTF/RLE2 scan baseline (`rounds` passes, wall + thread CPU).
    let mut scan_mtf_wall = Vec::new();
    let mut scan_mtf_cpu = Vec::new();
    for _ in 0..rounds {
        let t0 = Instant::now();
        let c0 = thread_cpu_ns();
        let mut r = Runs::default();
        let mut pos = 0;
        let mut total_n = 0usize;
        while pos < data.len() {
            let level = u32::from(data[pos + 3] - b'0');
            let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
            let mut syms = Vec::new();
            loop {
                match read_item(&mut br, level, syms).unwrap() {
                    Item::Block(b) => {
                        if runs::takes_runs(&b) {
                            total_n += runs::front(&b, &mut r, k).unwrap();
                        } else {
                            let mut l = Vec::new();
                            let mut c = [0u32; 256];
                            mibz2::mtf::mtf(&b, &mut l, &mut c, k).unwrap();
                            total_n += l.len();
                        }
                        syms = b.syms;
                        syms.clear();
                    }
                    Item::End(_) => break,
                }
            }
            pos = br.bit_pos().div_ceil(8) as usize;
        }
        assert_eq!(total_n, 209_706_557);
        scan_mtf_wall.push(t0.elapsed().as_secs_f64() * 1000.0);
        scan_mtf_cpu.push((thread_cpu_ns() - c0) as f64 / 1e6);
    }
    println!(
        "STAGE_SCAN_MTF_1T_X1 cpu_med={:.2} ms [{:.2}, {:.2}] | wall_med={:.2} ms [{:.2}, {:.2}]",
        median_f64(&scan_mtf_cpu),
        scan_mtf_cpu.iter().cloned().fold(f64::INFINITY, f64::min),
        scan_mtf_cpu.iter().cloned().fold(0.0, f64::max),
        median_f64(&scan_mtf_wall),
        scan_mtf_wall.iter().cloned().fold(f64::INFINITY, f64::min),
        scan_mtf_wall.iter().cloned().fold(0.0, f64::max),
    );

    // 2. Stage-dissection pass (1T x1, thread CPU + wall) including D-Island anchor,
    //    O-Island-8/16 (v1 & v2), and full 233-Open-block substages including R2 (v3) & R3 (Coarse-16).
    let mut sup_di_x1 = Vec::with_capacity(blocks.len());
    let mut sup_o8_x1 = Vec::with_capacity(blocks.len());
    let mut sup_o16_x1 = Vec::with_capacity(blocks.len());
    {
        let mut ws = WorkerState::default();
        let mut out = Vec::new();
        let mut vstats = VisitStats::default();
        let (mut c_di_build, mut c_di_eval) = (0u64, 0u64);
        let (mut w_di_build, mut w_di_eval) = (Duration::ZERO, Duration::ZERO);
        for b in &blocks {
            let t0 = Instant::now();
            let u0 = thread_cpu_ns();
            let (mut tape, cur) =
                dense_build_island(&b.records, b.counts, b.n, b.orig_ptr as usize, b.crc).unwrap();
            tape.end = b.end;
            c_di_build += thread_cpu_ns() - u0;
            w_di_build += t0.elapsed();
            let t1 = Instant::now();
            let u1 = thread_cpu_ns();
            cur.direct(&tape, &mut out);
            assert_eq!(crc::crc32(&out, k), b.crc);
            c_di_eval += thread_cpu_ns() - u1;
            w_di_eval += t1.elapsed();
            sup_di_x1.push((tape, cur));
        }
        println!(
            "DIAG_1T_X1 arm=D-Island build_cpu={:.2}ms eval+crc_cpu={:.2}ms total_cpu={:.2}ms | build_wall={:.2}ms eval+crc_wall={:.2}ms",
            c_di_build as f64 / 1e6,
            c_di_eval as f64 / 1e6,
            (c_di_build + c_di_eval) as f64 / 1e6,
            w_di_build.as_secs_f64() * 1000.0,
            w_di_eval.as_secs_f64() * 1000.0,
        );

        for lim in [8u32, 16u32] {
            let (mut cb1, mut ce1) = (0u64, 0u64);
            for b in &blocks {
                let u0 = thread_cpu_ns();
                let (tape, cur) = ws.build_open_island(b, lim).unwrap();
                cb1 += thread_cpu_ns() - u0;
                let u1 = thread_cpu_ns();
                cur.direct(&tape, &mut out);
                assert_eq!(crc::crc32(&out, k), b.crc);
                ce1 += thread_cpu_ns() - u1;
            }
            println!(
                "DIAG_1T_X1 arm=O-Island-{lim}-v1 build_cpu={:.2}ms eval+crc_cpu={:.2}ms total_cpu={:.2}ms",
                cb1 as f64 / 1e6,
                ce1 as f64 / 1e6,
                (cb1 + ce1) as f64 / 1e6,
            );

            let (mut cb2, mut ce2) = (0u64, 0u64);
            for b in &blocks {
                let u0 = thread_cpu_ns();
                let (tape, cur) = ws.build_open_island_v2(b, lim).unwrap();
                cb2 += thread_cpu_ns() - u0;
                let u1 = thread_cpu_ns();
                cur.direct(&tape, &mut out);
                assert_eq!(crc::crc32(&out, k), b.crc);
                ce2 += thread_cpu_ns() - u1;
                if lim == 8 {
                    sup_o8_x1.push((tape, cur));
                } else {
                    sup_o16_x1.push((tape, cur));
                }
            }
            println!(
                "DIAG_1T_X1 arm=O-Island-{lim}-v2 build_cpu={:.2}ms eval+crc_cpu={:.2}ms total_cpu={:.2}ms",
                cb2 as f64 / 1e6,
                ce2 as f64 / 1e6,
                (cb2 + ce2) as f64 / 1e6,
            );
        }

        // Substage CPU breakdown on the 233 Open blocks.
        let mut s_con_plain = 0u64;
        let mut s_con_a2 = 0u64;
        let mut s_a4_diag = 0u64;
        let mut s_route = 0u64;
        let mut s_dict_v1 = 0u64;
        let mut s_dict_v2 = 0u64;
        let mut s_dict_v3 = 0u64;
        let mut s_lanes_ship = 0u64;
        let mut s_coarse_walk = 0u64;
        let mut s_coarse_rle = 0u64;
        let mut s_coarse_gather = 0u64;
        let mut s_spell_dense = 0u64;
        let mut s_unrle = 0u64;
        let mut s_v1_tiled = 0u64;
        let mut s_v2_tiled = 0u64;
        let mut s_v3_tiled = 0u64;
        let mut s_v3_bulk = 0u64;
        let mut s_bulk_crc = 0u64;
        let mut pieces = CoarsePieces::default();
        let mut peak_coarse_cap = 0usize;

        for b in &blocks {
            if !b.is_runs || !Kernel::probe_admits(b.records.len(), b.n, b.orig_ptr) {
                continue;
            }
            let u0 = thread_cpu_ns();
            let _ = ws
                .kernel
                .probe_construct_untimed(
                    &b.records, &b.counts, b.injective, b.n as u32, b.orig_ptr, 16, false,
                    &mut out, &mut ws.a2,
                )
                .unwrap();
            s_con_plain += thread_cpu_ns() - u0;

            let u1 = thread_cpu_ns();
            let (stats, mark, bits) = ws
                .kernel
                .probe_construct_untimed(
                    &b.records, &b.counts, b.injective, b.n as u32, b.orig_ptr, 16, true,
                    &mut out, &mut ws.a2,
                )
                .unwrap();
            s_con_a2 += thread_cpu_ns() - u1;

            let u_a4 = thread_cpu_ns();
            let (a4, _, _) = compute_a4_diag(&b.records, &b.counts, &mut ws.a4_scratch);
            s_a4_diag += thread_cpu_ns() - u_a4;

            // Shipped lanes::walk
            let u_ls = thread_cpu_ns();
            ws.kernel
                .probe_walk_shipped(b.n, stats.retained, mark, bits, &mut out);
            s_lanes_ship += thread_cpu_ns() - u_ls;

            // Rescue R3: coarse_walk_16 + unrle_coarse_pieces + gather
            {
                let (edges, inline, lens, spelling, eligible) =
                    ws.kernel.probe_tables_mut(stats.retained);
                assert!(eligible);
                let u_cw = thread_cpu_ns();
                assert!(ws.coarse_walk.walk_into(
                    edges, spelling, inline, lens, b.n, mark, bits, &mut pieces
                ));
                s_coarse_walk += thread_cpu_ns() - u_cw;
                let u_cr = thread_cpu_ns();
                let (cc, _) =
                    unrle_coarse_pieces(&mut pieces, &mut ws.rle_runs, &mut ws.stage, k).unwrap();
                s_coarse_rle += thread_cpu_ns() - u_cr;
                assert_eq!(cc, b.crc);
                peak_coarse_cap = peak_coarse_cap.max(pieces.capacity_bytes());
                let u_cg = thread_cpu_ns();
                pieces.gather_into(&mut out);
                s_coarse_gather += thread_cpu_ns() - u_cg;
            }

            let (edges, inline, lens, spelling, _) = ws.kernel.probe_tables_mut(stats.retained);
            let u2 = thread_cpu_ns();
            let order = ws.tour.route(edges, mark, bits, lens.len()).unwrap();
            s_route += thread_cpu_ns() - u2;

            let u3 = thread_cpu_ns();
            let _ = classify_dict_rle(inline, lens, spelling, &ws.a2, &mut ws.tour.tagged_lens);
            s_dict_v1 += thread_cpu_ns() - u3;

            let uv1 = thread_cpu_ns();
            let c_v1 = ws
                .tour
                .spell_direct::<true, false>(
                    &order, inline, &ws.tour.tagged_lens, spelling, &ws.a2, b.n, k, &mut out,
                    &mut vstats,
                )
                .unwrap()
                .unwrap();
            s_v1_tiled += thread_cpu_ns() - uv1;
            assert_eq!(c_v1, b.crc);

            let u3b = thread_cpu_ns();
            let _ = classify_dict_rle_v2(inline, lens, spelling, &mut ws.tour.tagged_lens);
            s_dict_v2 += thread_cpu_ns() - u3b;

            let uv2 = thread_cpu_ns();
            let c_v2t = ws
                .tour
                .spell_direct_v2::<true, false>(
                    &order, inline, &ws.tour.tagged_lens, spelling, b.n, k, &mut out, &mut vstats,
                )
                .unwrap()
                .unwrap();
            s_v2_tiled += thread_cpu_ns() - uv2;
            assert_eq!(c_v2t, b.crc);

            let u3c = thread_cpu_ns();
            let _ = classify_dict_rle_v3(inline, lens, spelling, &a4, &mut ws.tour.tagged_lens);
            s_dict_v3 += thread_cpu_ns() - u3c;

            let uv3t = thread_cpu_ns();
            let c_v3t = ws
                .tour
                .spell_direct_v3::<true, false>(
                    &order, inline, &ws.tour.tagged_lens, spelling, &a4, b.n, k, &mut out,
                    &mut vstats,
                )
                .unwrap()
                .unwrap();
            s_v3_tiled += thread_cpu_ns() - uv3t;
            assert_eq!(c_v3t, b.crc);

            let uv3b = thread_cpu_ns();
            let _ = ws
                .tour
                .spell_direct_v3::<false, false>(
                    &order, inline, &ws.tour.tagged_lens, spelling, &a4, b.n, k, &mut out,
                    &mut vstats,
                )
                .unwrap()
                .unwrap();
            s_v3_bulk += thread_cpu_ns() - uv3b;

            let u_crc = thread_cpu_ns();
            let c_bulk = crc::crc32(&out, k);
            s_bulk_crc += thread_cpu_ns() - u_crc;
            assert_eq!(c_bulk, b.crc);

            let u4 = thread_cpu_ns();
            assert!(ws.tour.spell_dense(&order, inline, lens, spelling, b.n, &mut out));
            s_spell_dense += thread_cpu_ns() - u4;

            let u5 = thread_cpu_ns();
            let c_dense =
                rle::unrle_in_place(&mut out, &mut ws.rle_runs, &mut ws.stage, k).unwrap();
            s_unrle += thread_cpu_ns() - u5;
            assert_eq!(c_dense, b.crc);
        }
        println!(
            "SUBSTAGE_OPEN_233_CPU_MS: con_plain={:.2} con_a2={:.2} a4_diag={:.2} route={:.2} dict_v1={:.2} dict_v2={:.2} dict_v3={:.2}",
            s_con_plain as f64 / 1e6,
            s_con_a2 as f64 / 1e6,
            s_a4_diag as f64 / 1e6,
            s_route as f64 / 1e6,
            s_dict_v1 as f64 / 1e6,
            s_dict_v2 as f64 / 1e6,
            s_dict_v3 as f64 / 1e6,
        );
        println!(
            "SUBSTAGE_EMIT_233_CPU_MS: lanes_ship={:.2} unrle_in_place+crc={:.2} | coarse16_walk={:.2} coarse16_unrle+crc={:.2} coarse16_gather={:.2} | spell_dense={:.2} | v1_tiled={:.2} v2_tiled={:.2} v3_tiled={:.2} v3_bulk={:.2} bulk_crc={:.2} | kernel_scratch={}B coarse_pieces_cap={}B coarse_slabs={}B",
            s_lanes_ship as f64 / 1e6,
            s_unrle as f64 / 1e6,
            s_coarse_walk as f64 / 1e6,
            s_coarse_rle as f64 / 1e6,
            s_coarse_gather as f64 / 1e6,
            s_spell_dense as f64 / 1e6,
            s_v1_tiled as f64 / 1e6,
            s_v2_tiled as f64 / 1e6,
            s_v3_tiled as f64 / 1e6,
            s_v3_bulk as f64 / 1e6,
            s_bulk_crc as f64 / 1e6,
            ws.kernel.probe_scratch_bytes(),
            peak_coarse_cap,
            ws.coarse_walk.scratch_bytes(),
        );
    }

    // 3. Shuffled paired 1T Post-MTF benchmark (11 arms x `rounds`, wall + exact thread CPU).
    let arm_names = [
        "O-Island-8-v2",            // 0
        "O-Island-16-v2",           // 1
        "Open-Shipped",             // 2
        "Open-Tour-Dense",          // 3
        "Open-Tour-Direct-v1-A2",   // 4
        "Open-Tour-Direct-v2-Bulk", // 5
        "Open-Tour-Direct-v2-Tiled",// 6
        "Open-Tour-Direct-v3-Bulk", // 7
        "Open-Tour-Direct-v3-Tiled",// 8
        "Open-Coarse-16-Deferred",  // 9
        "Open-Coarse-16-Gather",    // 10
    ];
    let mut ws = WorkerState::default();
    let mut out = Vec::new();
    let mut pieces = CoarsePieces::default();
    let mut vstats = VisitStats::default();

    let mut run_arm_1t = |arm_idx: usize, verify_ref: bool| -> (f64, f64) {
        let t0 = Instant::now();
        let c0 = thread_cpu_ns();
        let mut total = 0usize;
        let mut sum = 0u64;
        let mut combined = 0u32;
        for b in &blocks {
            if arm_idx == 9 {
                let (c, _) = ws.run_open_coarse_16_into(b, k, &mut pieces).unwrap();
                assert_eq!(c, b.crc);
                combined = combined.rotate_left(1) ^ c;
                if let Some(end) = b.end {
                    assert_eq!(combined, end);
                    combined = 0;
                }
                if verify_ref {
                    pieces.gather_into(&mut out);
                    assert_eq!(&out[..], &ref_all[total..total + out.len()]);
                }
                total += pieces.total_bytes();
                sum = pieces.fold_into(sum);
                continue;
            }
            let c = match arm_idx {
                0 => {
                    let (tape, cur) = ws.build_open_island_v2(b, 8).unwrap();
                    cur.direct(&tape, &mut out);
                    crc::crc32(&out, k)
                }
                1 => {
                    let (tape, cur) = ws.build_open_island_v2(b, 16).unwrap();
                    cur.direct(&tape, &mut out);
                    crc::crc32(&out, k)
                }
                2 => ws.run_open_shipped(b, k, &mut out).unwrap(),
                3 => ws.run_open_tour_dense(b, k, &mut out).unwrap(),
                4 => ws.run_open_tour_direct::<true>(b, k, &mut out, &mut vstats).unwrap(),
                5 => ws.run_open_tour_direct_v2::<false>(b, k, &mut out, &mut vstats).unwrap(),
                6 => ws.run_open_tour_direct_v2::<true>(b, k, &mut out, &mut vstats).unwrap(),
                7 => ws.run_open_tour_direct_v3::<false>(b, k, &mut out, &mut vstats).unwrap(),
                8 => ws.run_open_tour_direct_v3::<true>(b, k, &mut out, &mut vstats).unwrap(),
                10 => ws.run_open_coarse_16_gather(b, k, &mut out).unwrap(),
                _ => unreachable!(),
            };
            assert_eq!(c, b.crc);
            combined = combined.rotate_left(1) ^ c;
            if let Some(end) = b.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if verify_ref {
                assert_eq!(&out[..], &ref_all[total..total + out.len()]);
            }
            total += out.len();
            sum = fold_u64(sum, std::hint::black_box(&out));
        }
        assert_eq!(combined, 0);
        assert_eq!(total, 209_700_196);
        std::hint::black_box(sum);
        let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
        let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
        (cpu_ms, wall_ms)
    };

    for a in 0..arm_names.len() {
        let _ = run_arm_1t(a, true);
    }
    println!("WARMUP_1T_ALL_11_ARMS_BYTE_VERIFIED=OK");

    let mut samples_1t_cpu: Vec<Vec<f64>> = vec![Vec::new(); arm_names.len()];
    let mut samples_1t_wall: Vec<Vec<f64>> = vec![Vec::new(); arm_names.len()];
    let mut seed = 2026_1213_01u64;
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..arm_names.len()).collect();
        for i in (1..order.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((seed >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for &a in &order {
            let (cpu_ms, wall_ms) = run_arm_1t(a, false);
            samples_1t_cpu[a].push(cpu_ms);
            samples_1t_wall[a].push(wall_ms);
            println!(
                "RAW_1T round={} arm={} cpu_ms={:.3} wall_ms={:.3}",
                r + 1,
                arm_names[a],
                cpu_ms,
                wall_ms
            );
        }
    }
    println!("=== MEDIAN 1T POST-MTF (431 blocks, 209.7 MB, {rounds} shuffled rounds) ===");
    for (a, name) in arm_names.iter().enumerate() {
        let mc = median_f64(&samples_1t_cpu[a]);
        let mnc = samples_1t_cpu[a].iter().cloned().fold(f64::INFINITY, f64::min);
        let mxc = samples_1t_cpu[a].iter().cloned().fold(0.0, f64::max);
        let mw = median_f64(&samples_1t_wall[a]);
        println!(
            "MED_1T arm={name:26} cpu_med={mc:7.2} ms [{mnc:6.2}, {mxc:6.2}] | wall_med={mw:7.2} ms"
        );
    }

    let paired_1t = |num: usize, den: usize, label: &str| {
        let r_cpu: Vec<f64> = (0..rounds)
            .map(|r| samples_1t_cpu[num][r] / samples_1t_cpu[den][r])
            .collect();
        let r_wall: Vec<f64> = (0..rounds)
            .map(|r| samples_1t_wall[num][r] / samples_1t_wall[den][r])
            .collect();
        let mc = median_f64(&r_cpu);
        let wc = r_cpu.iter().filter(|&&x| x < 1.0).count();
        let mw = median_f64(&r_wall);
        let ww = r_wall.iter().filter(|&&x| x < 1.0).count();
        println!(
            "PAIRED_1T {label:48} cpu_ratio={mc:.4} ({wc}/{rounds}) | wall_ratio={mw:.4} ({ww}/{rounds})"
        );
    };
    paired_1t(6, 0, "Tour-Direct-v2-Tiled / O-Island-8-v2 (C2)");
    paired_1t(6, 1, "Tour-Direct-v2-Tiled / O-Island-16-v2 (C2)");
    paired_1t(6, 3, "Tour-Direct-v2-Tiled / Open-Tour-Dense (C3)");
    paired_1t(6, 2, "Tour-Direct-v2-Tiled / Open-Shipped (C3)");
    paired_1t(8, 3, "Tour-Direct-v3-Tiled / Open-Tour-Dense (R2)");
    paired_1t(7, 3, "Tour-Direct-v3-Bulk  / Open-Tour-Dense (R2)");
    paired_1t(8, 2, "Tour-Direct-v3-Tiled / Open-Shipped (R2)");
    paired_1t(8, 6, "Tour-Direct-v3-Tiled / Tour-Direct-v2-Tiled");
    paired_1t(9, 2, "Open-Coarse-16-Deferred / Open-Shipped (R3a)");
    paired_1t(9, 3, "Open-Coarse-16-Deferred / Open-Tour-Dense");
    paired_1t(9, 10, "Open-Coarse-16-Deferred / Coarse-16-Gather (R3b)");
    paired_1t(10, 2, "Open-Coarse-16-Gather / Open-Shipped");

    // 4. Shuffled paired 1T Full End-to-End (Huffman scan + MTF/RLE2 + Inverse + RLE1 + CRC + Fold).
    let e2e_names = [
        "E2E-Open-Shipped",              // 0
        "E2E-Open-Tour-Dense",           // 1
        "E2E-Open-Tour-Direct-v2-Tiled", // 2
        "E2E-Open-Tour-Direct-v3-Tiled", // 3
        "E2E-Open-Coarse-16-Deferred",   // 4
        "E2E-Open-Coarse-16-Gather",     // 5
    ];
    let mut run_e2e_1t = |arm_idx: usize, verify_ref: bool| -> (f64, f64) {
        let t0 = Instant::now();
        let c0 = thread_cpu_ns();
        let mut r_runs = Runs::default();
        let mut total = 0usize;
        let mut sum = 0u64;
        let mut combined = 0u32;
        let mut pos = 0usize;
        while pos < data.len() {
            let level = u32::from(data[pos + 3] - b'0');
            let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
            let mut syms = Vec::new();
            loop {
                match read_item(&mut br, level, syms).unwrap() {
                    Item::Block(b) => {
                        let is_runs = runs::takes_runs(&b);
                        if arm_idx == 4 {
                            // E2E-Open-Coarse-16-Deferred
                            let c = if is_runs {
                                let n = runs::front(&b, &mut r_runs, k).unwrap();
                                let recs = r_runs.probe_records();
                                let counts = r_runs.probe_counts();
                                let inj = Kernel::probe_records_injective(recs);
                                if let Some((stats, mark, bits)) = ws.kernel.probe_construct_untimed(
                                    recs, counts, inj, n as u32, b.orig_ptr, 16, false,
                                    &mut ws.tmp, &mut ws.a2,
                                ) {
                                    let (edges, inline, lens, spelling, eligible) =
                                        ws.kernel.probe_tables_mut(stats.retained);
                                    if eligible
                                        && ws.coarse_walk.walk_into(
                                            edges, spelling, inline, lens, n, mark, bits,
                                            &mut pieces,
                                        )
                                    {
                                        unrle_coarse_pieces(
                                            &mut pieces, &mut ws.rle_runs, &mut ws.stage, k,
                                        )
                                        .unwrap()
                                        .0
                                    } else {
                                        ws.kernel.probe_walk_fallback(n, mark, bits, &mut ws.tmp);
                                        let cc = rle::unrle_in_place(
                                            &mut ws.tmp, &mut ws.rle_runs, &mut ws.stage, k,
                                        )
                                        .unwrap();
                                        pieces.set_single_from_slice(&ws.tmp);
                                        cc
                                    }
                                } else {
                                    let mut l = Vec::with_capacity(n);
                                    for &rec in recs {
                                        l.resize(
                                            l.len() + usize::from(rec & 0xFF),
                                            (rec >> 8) as u8,
                                        );
                                    }
                                    ws.seg.invert(&l, counts, b.orig_ptr, &mut ws.tmp);
                                    let cc = rle::unrle_in_place(
                                        &mut ws.tmp, &mut ws.rle_runs, &mut ws.stage, k,
                                    )
                                    .unwrap();
                                    pieces.set_single_from_slice(&ws.tmp);
                                    cc
                                }
                            } else {
                                let mut l = Vec::new();
                                let mut cnt = [0u32; 256];
                                mibz2::mtf::mtf(&b, &mut l, &mut cnt, k).unwrap();
                                ws.seg.invert(&l, &cnt, b.orig_ptr, &mut ws.tmp);
                                let cc = rle::unrle_in_place(
                                    &mut ws.tmp, &mut ws.rle_runs, &mut ws.stage, k,
                                )
                                .unwrap();
                                pieces.set_single_from_slice(&ws.tmp);
                                cc
                            };
                            assert_eq!(c, b.crc);
                            combined = combined.rotate_left(1) ^ c;
                            if verify_ref {
                                pieces.gather_into(&mut out);
                                assert_eq!(&out[..], &ref_all[total..total + out.len()]);
                            }
                            total += pieces.total_bytes();
                            sum = pieces.fold_into(sum);
                            syms = b.syms;
                            syms.clear();
                            continue;
                        }
                        let c = if is_runs {
                            let n = runs::front(&b, &mut r_runs, k).unwrap();
                            let recs = r_runs.probe_records();
                            let counts = r_runs.probe_counts();
                            let inj = Kernel::probe_records_injective(recs);
                            if let Some((stats, mark, bits)) = ws.kernel.probe_construct_untimed(
                                recs, counts, inj, n as u32, b.orig_ptr, 16, false, &mut out,
                                &mut ws.a2,
                            ) {
                                match arm_idx {
                                    0 => {
                                        ws.kernel.probe_walk_shipped(
                                            n, stats.retained, mark, bits, &mut out,
                                        );
                                        rle::unrle_in_place(
                                            &mut out, &mut ws.rle_runs, &mut ws.stage, k,
                                        )
                                        .unwrap()
                                    }
                                    1 => {
                                        let (edges, inline, lens, spelling, eligible) =
                                            ws.kernel.probe_tables_mut(stats.retained);
                                        let ok = eligible
                                            && ws
                                                .tour
                                                .route(edges, mark, bits, lens.len())
                                                .map(|ord| {
                                                    ws.tour.spell_dense(
                                                        &ord, inline, lens, spelling, n, &mut out,
                                                    )
                                                })
                                                .unwrap_or(false);
                                        if !ok {
                                            ws.kernel.probe_walk_fallback(n, mark, bits, &mut out);
                                        }
                                        rle::unrle_in_place(
                                            &mut out, &mut ws.rle_runs, &mut ws.stage, k,
                                        )
                                        .unwrap()
                                    }
                                    2 => {
                                        let (edges, inline, lens, spelling, eligible) =
                                            ws.kernel.probe_tables_mut(stats.retained);
                                        let mut done_crc = None;
                                        if eligible {
                                            if let Some(ord) =
                                                ws.tour.route(edges, mark, bits, lens.len())
                                            {
                                                let _ = classify_dict_rle_v2(
                                                    inline, lens, spelling,
                                                    &mut ws.tour.tagged_lens,
                                                );
                                                done_crc = ws
                                                    .tour
                                                    .spell_direct_v2::<true, false>(
                                                        &ord, inline, &ws.tour.tagged_lens,
                                                        spelling, n, k, &mut out, &mut vstats,
                                                    )
                                                    .unwrap();
                                            }
                                        }
                                        match done_crc {
                                            Some(c) => c,
                                            None => {
                                                ws.kernel.probe_walk_fallback(
                                                    n, mark, bits, &mut out,
                                                );
                                                rle::unrle_in_place(
                                                    &mut out, &mut ws.rle_runs, &mut ws.stage, k,
                                                )
                                                .unwrap()
                                            }
                                        }
                                    }
                                    3 => {
                                        let (edges, inline, lens, spelling, eligible) =
                                            ws.kernel.probe_tables_mut(stats.retained);
                                        let mut done_crc = None;
                                        if eligible {
                                            if let Some(ord) =
                                                ws.tour.route(edges, mark, bits, lens.len())
                                            {
                                                let (a4, cands, _) = compute_a4_diag(
                                                    recs, counts, &mut ws.a4_scratch,
                                                );
                                                if cands == 0 {
                                                    if ws.tour.spell_dense(
                                                        &ord, inline, lens, spelling, n, &mut out,
                                                    ) {
                                                        done_crc = Some(crc::crc32(&out, k));
                                                    }
                                                } else {
                                                    let _ = classify_dict_rle_v3(
                                                        inline, lens, spelling, &a4,
                                                        &mut ws.tour.tagged_lens,
                                                    );
                                                    done_crc = ws
                                                        .tour
                                                        .spell_direct_v3::<true, false>(
                                                            &ord, inline, &ws.tour.tagged_lens,
                                                            spelling, &a4, n, k, &mut out,
                                                            &mut vstats,
                                                        )
                                                        .unwrap();
                                                }
                                            }
                                        }
                                        match done_crc {
                                            Some(c) => c,
                                            None => {
                                                ws.kernel.probe_walk_fallback(
                                                    n, mark, bits, &mut out,
                                                );
                                                rle::unrle_in_place(
                                                    &mut out, &mut ws.rle_runs, &mut ws.stage, k,
                                                )
                                                .unwrap()
                                            }
                                        }
                                    }
                                    5 => {
                                        let (edges, inline, lens, spelling, eligible) =
                                            ws.kernel.probe_tables_mut(stats.retained);
                                        if eligible
                                            && ws.coarse_walk.walk_into(
                                                edges, spelling, inline, lens, n, mark, bits,
                                                &mut pieces,
                                            )
                                        {
                                            let (cc, _) = unrle_coarse_pieces(
                                                &mut pieces, &mut ws.rle_runs, &mut ws.stage, k,
                                            )
                                            .unwrap();
                                            pieces.gather_into(&mut out);
                                            cc
                                        } else {
                                            ws.kernel.probe_walk_fallback(n, mark, bits, &mut out);
                                            rle::unrle_in_place(
                                                &mut out, &mut ws.rle_runs, &mut ws.stage, k,
                                            )
                                            .unwrap()
                                        }
                                    }
                                    _ => unreachable!(),
                                }
                            } else {
                                let mut l = Vec::with_capacity(n);
                                for &rec in recs {
                                    l.resize(l.len() + usize::from(rec & 0xFF), (rec >> 8) as u8);
                                }
                                ws.seg.invert(&l, counts, b.orig_ptr, &mut out);
                                rle::unrle_in_place(&mut out, &mut ws.rle_runs, &mut ws.stage, k)
                                    .unwrap()
                            }
                        } else {
                            let mut l = Vec::new();
                            let mut cnt = [0u32; 256];
                            mibz2::mtf::mtf(&b, &mut l, &mut cnt, k).unwrap();
                            ws.seg.invert(&l, &cnt, b.orig_ptr, &mut out);
                            rle::unrle_in_place(&mut out, &mut ws.rle_runs, &mut ws.stage, k)
                                .unwrap()
                        };
                        assert_eq!(c, b.crc);
                        combined = combined.rotate_left(1) ^ c;
                        if verify_ref {
                            assert_eq!(&out[..], &ref_all[total..total + out.len()]);
                        }
                        total += out.len();
                        sum = fold_u64(sum, std::hint::black_box(&out));
                        syms = b.syms;
                        syms.clear();
                    }
                    Item::End(stream_crc) => {
                        assert_eq!(combined, stream_crc);
                        combined = 0;
                        break;
                    }
                }
            }
            pos = br.bit_pos().div_ceil(8) as usize;
        }
        assert_eq!(total, 209_700_196);
        std::hint::black_box(sum);
        ((thread_cpu_ns() - c0) as f64 / 1e6, t0.elapsed().as_secs_f64() * 1000.0)
    };

    for a in 0..e2e_names.len() {
        let _ = run_e2e_1t(a, true);
    }
    println!("WARMUP_E2E_1T_ALL_6_ARMS_BYTE_VERIFIED=OK");
    let mut samples_e2e_cpu: Vec<Vec<f64>> = vec![Vec::new(); e2e_names.len()];
    let mut samples_e2e_wall: Vec<Vec<f64>> = vec![Vec::new(); e2e_names.len()];
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..e2e_names.len()).collect();
        for i in (1..order.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((seed >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for &a in &order {
            let (cpu_ms, wall_ms) = run_e2e_1t(a, false);
            samples_e2e_cpu[a].push(cpu_ms);
            samples_e2e_wall[a].push(wall_ms);
            println!(
                "RAW_E2E_1T round={} arm={} cpu_ms={:.3} wall_ms={:.3}",
                r + 1,
                e2e_names[a],
                cpu_ms,
                wall_ms
            );
        }
    }
    println!("=== MEDIAN 1T FULL END-TO-END (Huffman+MTF+Inverse+RLE1+CRC+Fold, {rounds} rounds) ===");
    for (a, name) in e2e_names.iter().enumerate() {
        let mc = median_f64(&samples_e2e_cpu[a]);
        let mnc = samples_e2e_cpu[a].iter().cloned().fold(f64::INFINITY, f64::min);
        let mxc = samples_e2e_cpu[a].iter().cloned().fold(0.0, f64::max);
        let mw = median_f64(&samples_e2e_wall[a]);
        println!(
            "MED_E2E_1T arm={name:30} cpu_med={mc:7.2} ms [{mnc:6.2}, {mxc:6.2}] | wall_med={mw:7.2} ms"
        );
    }
    let paired_e2e = |num: usize, den: usize, label: &str| {
        let rc: Vec<f64> = (0..rounds)
            .map(|r| samples_e2e_cpu[num][r] / samples_e2e_cpu[den][r])
            .collect();
        let rw: Vec<f64> = (0..rounds)
            .map(|r| samples_e2e_wall[num][r] / samples_e2e_wall[den][r])
            .collect();
        println!(
            "PAIRED_E2E_1T {label:46} cpu_ratio={:.4} ({}/{rounds}) | wall_ratio={:.4} ({}/{rounds})",
            median_f64(&rc),
            rc.iter().filter(|&&x| x < 1.0).count(),
            median_f64(&rw),
            rw.iter().filter(|&&x| x < 1.0).count(),
        );
    };
    paired_e2e(2, 1, "E2E-Tour-Direct-v2 / E2E-Tour-Dense (C3)");
    paired_e2e(3, 1, "E2E-Tour-Direct-v3 / E2E-Tour-Dense (R2)");
    paired_e2e(3, 0, "E2E-Tour-Direct-v3 / E2E-Open-Shipped (R2)");
    paired_e2e(4, 0, "E2E-Coarse-16-Deferred / E2E-Open-Shipped (R3a)");
    paired_e2e(4, 5, "E2E-Coarse-16-Deferred / Coarse-16-Gather (R3b)");
    paired_e2e(5, 0, "E2E-Coarse-16-Gather / E2E-Open-Shipped");

    // 5. Ordered-lending 2T x4 screen (1,724 blocks, 838,800,784 B, exact fold 2207528678264994632).
    let tile_x4 = |x1: Vec<(IslandTape, IslandCursor)>| -> Vec<(IslandTape, IslandCursor)> {
        let n1 = x1.len();
        let mut x4 = Vec::with_capacity(n1 * 4);
        for _ in 0..4 {
            x4.extend_from_slice(&x1);
        }
        x4
    };
    let sup_di = tile_x4(sup_di_x1);
    let sup_o8 = tile_x4(sup_o8_x1);
    let sup_o16 = tile_x4(sup_o16_x1);

    let lend_names = [
        "Supplied-D-Island",              // 0
        "Supplied-O-Island-8-v2",         // 1
        "Supplied-O-Island-16-v2",        // 2
        "Paid-O-Island-16-v2",            // 3
        "Paid-Open-Shipped",              // 4
        "Paid-Open-Tour-Dense",           // 5
        "Paid-Open-Tour-Direct-v2-Tiled", // 6
        "Paid-Open-Tour-Direct-v3-Tiled", // 7
        "Paid-Open-Coarse-16-Deferred",   // 8
        "Paid-Open-Coarse-16-Gather",     // 9
    ];
    let run_lend_arm = |a: usize, reference: Option<&[u8]>| -> (f64, f64, f64) {
        let t0 = Instant::now();
        let (tot, sum, wait, cpu_ns) = match a {
            0 => run_lending_supplied(&sup_di, 2, k, reference),
            1 => run_lending_supplied(&sup_o8, 2, k, reference),
            2 => run_lending_supplied(&sup_o16, 2, k, reference),
            3 => run_lending_paid(&blocks, 4, PaidMode::OpenIsland16V2, 2, k, reference),
            4 => run_lending_paid(&blocks, 4, PaidMode::OpenShipped, 2, k, reference),
            5 => run_lending_paid(&blocks, 4, PaidMode::OpenTourDense, 2, k, reference),
            6 => run_lending_paid(&blocks, 4, PaidMode::OpenTourDirectV2Tiled, 2, k, reference),
            7 => run_lending_paid(&blocks, 4, PaidMode::OpenTourDirectV3Tiled, 2, k, reference),
            8 => run_lending_paid_coarse(&blocks, 4, 2, k, reference),
            9 => run_lending_paid(&blocks, 4, PaidMode::OpenCoarse16Gather, 2, k, reference),
            _ => unreachable!(),
        };
        let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!((tot, sum), (838_800_784, 2_207_528_678_264_994_632));
        (cpu_ns as f64 / 1e6, wall_ms, wait.as_secs_f64() * 1000.0)
    };

    for a in 0..lend_names.len() {
        let _ = run_lend_arm(a, Some(&ref_all));
    }
    println!("WARMUP_2T_X4_ALL_10_ARMS_VERIFIED_FOLD_2207528678264994632=OK");

    let mut samples_2t_cpu: Vec<Vec<f64>> = vec![Vec::new(); lend_names.len()];
    let mut samples_2t_wall: Vec<Vec<f64>> = vec![Vec::new(); lend_names.len()];
    let mut waits_2t: Vec<Vec<f64>> = vec![Vec::new(); lend_names.len()];
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..lend_names.len()).collect();
        for i in (1..order.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((seed >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for &a in &order {
            let (cpu_ms, wall_ms, wms) = run_lend_arm(a, None);
            samples_2t_cpu[a].push(cpu_ms);
            samples_2t_wall[a].push(wall_ms);
            waits_2t[a].push(wms);
            println!(
                "RAW_2T_X4 round={} arm={} cpu_ms={:.3} wall_ms={:.3} wait_ms={:.3}",
                r + 1,
                lend_names[a],
                cpu_ms,
                wall_ms,
                wms
            );
        }
    }
    println!("=== MEDIAN 2T x4 ORDERED LENDING (1,724 blocks, 838.8 MB, {rounds} rounds) ===");
    for (a, name) in lend_names.iter().enumerate() {
        let mc = median_f64(&samples_2t_cpu[a]);
        let mw = median_f64(&samples_2t_wall[a]);
        let mnw = samples_2t_wall[a].iter().cloned().fold(f64::INFINITY, f64::min);
        let mxw = samples_2t_wall[a].iter().cloned().fold(0.0, f64::max);
        let wmed = median_f64(&waits_2t[a]);
        println!(
            "MED_2T_X4 arm={name:30} cpu_med={mc:8.2} ms | wall_med={mw:8.2} ms [{mnw:7.2}, {mxw:7.2}] recv_wait={wmed:6.2} ms"
        );
    }
    let paired_2t = |num: usize, den: usize, label: &str| {
        let rc: Vec<f64> = (0..rounds)
            .map(|r| samples_2t_cpu[num][r] / samples_2t_cpu[den][r])
            .collect();
        let rw: Vec<f64> = (0..rounds)
            .map(|r| samples_2t_wall[num][r] / samples_2t_wall[den][r])
            .collect();
        println!(
            "PAIRED_2T_X4 {label:50} cpu_ratio={:.4} ({}/{rounds}) | wall_ratio={:.4} ({}/{rounds})",
            median_f64(&rc),
            rc.iter().filter(|&&x| x < 1.0).count(),
            median_f64(&rw),
            rw.iter().filter(|&&x| x < 1.0).count(),
        );
    };
    paired_2t(1, 0, "Supplied-O-Island-8-v2 / Supplied-D-Island (C1)");
    paired_2t(2, 0, "Supplied-O-Island-16-v2 / Supplied-D-Island (C1)");
    paired_2t(6, 3, "Paid-Tour-Direct-v2 / Paid-O-Island-16-v2 (C2)");
    paired_2t(7, 5, "Paid-Tour-Direct-v3 / Paid-Open-Tour-Dense (R2)");
    paired_2t(8, 4, "Paid-Coarse-16-Deferred / Paid-Open-Shipped (R3a)");
    paired_2t(8, 9, "Paid-Coarse-16-Deferred / Coarse-16-Gather (R3b)");
    paired_2t(9, 4, "Paid-Coarse-16-Gather / Paid-Open-Shipped");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("edge") => run_edge_suite(),
        Some("census") => {
            let corpus = args.get(2).expect("usage: probe census <wikidata.bz2>");
            run_census(corpus);
        }
        Some("bench") => {
            let corpus = args.get(2).expect("usage: probe bench <wikidata.bz2> [rounds]");
            let rounds = args
                .get(3)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(7);
            run_bench(corpus, rounds);
        }
        _ => {
            eprintln!("usage: probe <edge | census <corpus> | bench <corpus> [rounds]>");
            std::process::exit(2);
        }
    }
}
