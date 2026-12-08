//! V10: Forward-FL Selective Open Kernel with On-Demand Lazy Low-Reuse Fallback.
//!
//! Reformulates the Open first-return interval exchange in the forward `FL` direction
//! (zero `OutQ16`, zero word reversal) and adds a reuse gate `TAU`:
//! - `TAU = 1`: eager forward-FL Open control (materializes every first-return band);
//! - `TAU = 2` / `TAU = 4`: selective lazy Open — whenever a traced interval's width
//!   falls below `TAU` (e.g., width-1 singletons at `TAU = 2`), construction immediately
//!   aborts tracing and stores a 30-bit lazy sentinel `LAZY_BIT | (c << 20) | y0` in the
//!   exact same `edges[j]` word (zero extra memory, bit 31 still free for 4-lane anchors).
//!   During the 4-lane forward walk, hitting a lazy sentinel traces the compact L2-hot
//!   `tiles` on demand and emits bytes directly into the lane buffer.

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;

const LIMIT: u32 = 16;
const PAGE_SHIFT: u32 = 6;
const PAGE: usize = 1 << PAGE_SHIFT;
const TERMINAL: u16 = 256;
const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
const ANCHORS: usize = 16;
const TAG_BIT: u32 = 1 << 31;
const LAZY_BIT: u32 = 1 << 30;
const MIN_LANES_M: u32 = 256;

#[derive(Clone, Copy, Debug, Default)]
pub struct SelectiveOpenStats {
    pub blocks_open: usize,
    pub blocks_fallback: usize,
    pub total_m: u64,
    pub total_thick_strips: u64,
    pub eager_bands: u64,
    pub eager_rows: u64,
    pub lazy_rows: u64,
    pub lazy_trace_steps: u64,
    pub dict_words: u64,
    pub peak_scratch_bytes: usize,
}

#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    symbol: u16, // 0..=255 = thick F-strip byte, 256 = TERMINAL (retained F-gap)
}

#[derive(Clone, Copy)]
struct ThinRun {
    z: u32,   // starting retained rank in 0..m
    pos: u32, // starting L-row (image under FL of the thin F-run)
    w: u32,   // width (1..=LIMIT)
    c: u8,    // byte F[x] for this thin run
}

pub struct SelectiveOpenKernel<const TAU: u32> {
    tiles: Vec<Tile>,
    dir: Vec<u32>,
    thin_runs: Vec<ThinRun>,
    edges: Vec<u32>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    fallback: Segmented,
    pub stats: SelectiveOpenStats,
    pub force_all: bool,
}

impl<const TAU: u32> Default for SelectiveOpenKernel<TAU> {
    fn default() -> Self {
        Self {
            tiles: Vec::new(),
            dir: Vec::new(),
            thin_runs: Vec::new(),
            edges: Vec::new(),
            spelling: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
            fallback: Segmented::default(),
            stats: SelectiveOpenStats::default(),
            force_all: false,
        }
    }
}

impl<const TAU: u32> SelectiveOpenKernel<TAU> {
    fn scratch_bytes(&self) -> usize {
        self.tiles.capacity() * std::mem::size_of::<Tile>()
            + self.dir.capacity() * 4
            + self.thin_runs.capacity() * std::mem::size_of::<ThinRun>()
            + self.edges.capacity() * 4
            + self.spelling.capacity()
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
    }

    fn admits(records_len: usize, n: usize, orig_ptr: u32, force_all: bool) -> bool {
        if n == 0 || n > 900_000 || (orig_ptr as usize) >= n {
            return false;
        }
        if force_all {
            return true;
        }
        records_len * 64 >= n && records_len * 100 < n * 21
    }

    /// Build forward-FL thick/thin partition from arbitrary column `ll` (for tests).
    pub fn build_and_walk_column(&mut self, ll: &[u8], orig_ptr: u32, out: &mut Vec<u8>) {
        let n = ll.len();
        if n == 0 {
            out.clear();
            return;
        }
        // Pack maximal runs as `(c, w)` records (splitting at 127 like `Runs`).
        let mut recs = Vec::new();
        let mut i = 0;
        while i < n {
            let c = ll[i];
            let start = i;
            i += 1;
            while i < n && ll[i] == c {
                i += 1;
            }
            let mut rem = i - start;
            while rem > 0 {
                let take = rem.min(127);
                recs.push((u16::from(c) << 8) | (take as u16));
                rem -= take;
            }
        }
        let ok = self.build_and_walk_runs(&recs, n, orig_ptr, out);
        assert!(ok, "column run build failed");
    }

    /// Build forward-FL selective Open representation from `records` and walk into `out`.
    pub fn build_and_walk_runs(
        &mut self,
        records: &[u16],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let n32 = n as u32;
        // Pass 1: count rows per byte and maximal runs per byte.
        let mut counts = [0u32; 256];
        let mut run_counts = [0u32; 256];
        let mut i = 0;
        let rlen = records.len();
        let mut total = 0u32;
        while i < rlen {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 0xFF);
            i += 1;
            while i < rlen && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 0xFF);
                i += 1;
            }
            counts[usize::from(c)] += w;
            run_counts[usize::from(c)] += 1;
            total += w;
        }
        if total != n32 {
            return false;
        }

        let mut first = [0u32; 256];
        let mut run_start = [0u32; 256];
        let mut f_cum = 0u32;
        let mut r_cum = 0u32;
        for c in 0..256 {
            first[c] = f_cum;
            f_cum += counts[c];
            run_start[c] = r_cum;
            r_cum += run_counts[c];
        }
        let r = r_cum as usize;

        // Pass 2: place maximal runs directly in F-order: `(f_start, pos_l, w, c)`.
        let mut f_runs = vec![(0u32, 0u32, 0u32, 0u8); r];
        let mut f_cur = first;
        let mut r_cur = run_start;
        let mut pos = 0u32;
        i = 0;
        while i < rlen {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 0xFF);
            i += 1;
            while i < rlen && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 0xFF);
                i += 1;
            }
            let ci = usize::from(c);
            let f0 = f_cur[ci];
            f_cur[ci] = f0 + w;
            let slot = r_cur[ci] as usize;
            r_cur[ci] += 1;
            f_runs[slot] = (f0, pos, w, c);
            pos += w;
        }

        // Pass 3 (linear in F-order): split thick strips around `orig_ptr`, build `tiles`
        // (thick strips + merged retained TERMINAL gaps) and `thin_runs` with exact
        // retained ranks `0..m`! Zero OutQ16 needed!
        self.tiles.clear();
        self.thin_runs.clear();
        let mut m = 0u32;
        let mut mark = 0u32;
        let mut thick_cnt = 0u64;
        let mut gap_start = 0u32;
        let mut gap_z = 0u32;
        let mut in_gap = false;

        let push_thin = |f0: u32,
                         l0: u32,
                         w: u32,
                         c: u8,
                         m: &mut u32,
                         mark: &mut u32,
                         gap_start: &mut u32,
                         gap_z: &mut u32,
                         in_gap: &mut bool,
                         thin_runs: &mut Vec<ThinRun>| {
            if !*in_gap {
                *gap_start = f0;
                *gap_z = *m;
                *in_gap = true;
            }
            if orig_ptr >= f0 && orig_ptr < f0 + w {
                *mark = *m + (orig_ptr - f0);
            }
            thin_runs.push(ThinRun {
                z: *m,
                pos: l0,
                w,
                c,
            });
            *m += w;
        };

        let flush_gap =
            |end_f: u32, gap_start: u32, gap_z: u32, in_gap: &mut bool, tiles: &mut Vec<Tile>| {
                if *in_gap {
                    tiles.push(Tile {
                        end: end_f,
                        delta: gap_z.wrapping_sub(gap_start),
                        symbol: TERMINAL,
                    });
                    *in_gap = false;
                }
            };

        for &(f0, l0, w, c) in &f_runs {
            if w <= LIMIT {
                push_thin(
                    f0,
                    l0,
                    w,
                    c,
                    &mut m,
                    &mut mark,
                    &mut gap_start,
                    &mut gap_z,
                    &mut in_gap,
                    &mut self.thin_runs,
                );
            } else if orig_ptr >= f0 && orig_ptr < f0 + w {
                // Split thick F-strip around marked row `orig_ptr`.
                let left_w = orig_ptr - f0;
                if left_w > 0 {
                    flush_gap(f0, gap_start, gap_z, &mut in_gap, &mut self.tiles);
                    self.tiles.push(Tile {
                        end: orig_ptr,
                        delta: l0.wrapping_sub(f0),
                        symbol: u16::from(c),
                    });
                    thick_cnt += 1;
                }
                push_thin(
                    orig_ptr,
                    l0 + left_w,
                    1,
                    c,
                    &mut m,
                    &mut mark,
                    &mut gap_start,
                    &mut gap_z,
                    &mut in_gap,
                    &mut self.thin_runs,
                );
                let right_f = orig_ptr + 1;
                let right_w = (f0 + w) - right_f;
                if right_w > 0 {
                    flush_gap(right_f, gap_start, gap_z, &mut in_gap, &mut self.tiles);
                    self.tiles.push(Tile {
                        end: f0 + w,
                        delta: (l0 + left_w + 1).wrapping_sub(right_f),
                        symbol: u16::from(c),
                    });
                    thick_cnt += 1;
                }
            } else {
                flush_gap(f0, gap_start, gap_z, &mut in_gap, &mut self.tiles);
                self.tiles.push(Tile {
                    end: f0 + w,
                    delta: l0.wrapping_sub(f0),
                    symbol: u16::from(c),
                });
                thick_cnt += 1;
            }
        }
        flush_gap(n32, gap_start, gap_z, &mut in_gap, &mut self.tiles);
        assert!(m > 0);

        // Enforce dense cap unless forced (matching `OpenCells` Cap::dense so dense blocks
        // fall back cleanly to `Segmented`).
        if !self.force_all && (m as u64) * 100 > (n as u64) * 27 && records.len() * 10 >= n {
            return false;
        }

        // Build coarse page directory over `self.tiles`.
        let pages = (n + PAGE - 1) >> PAGE_SHIFT;
        self.dir.clear();
        self.dir.reserve(pages);
        let mut ti = 0usize;
        for p in 0..pages {
            let x = (p << PAGE_SHIFT) as u32;
            while self.tiles[ti].end <= x {
                ti += 1;
            }
            self.dir.push(ti as u32);
        }

        // Prepare inline16/lens dictionary (0..256 = 1-byte literals) and `edges[0..m]`.
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let max_code = ((1u32 << (30 - bits)) - 1) as usize; // bits 30=LAZY, 31=TAG
        self.spelling.clear();
        self.inline16.clear();
        self.lens.clear();
        self.inline16.resize(256, [0u8; INLINE]);
        self.lens.resize(256, 1);
        for c in 0..256 {
            self.inline16[c][0] = c as u8;
        }
        self.edges.resize(m as usize, 0);

        // Pass 4: forward-FL band construction with reuse gate `TAU`.
        // Whenever an interval's width falls below `TAU` (or dictionary codes hit `max_code`),
        // immediately emit `LAZY_BIT | (c << 20) | x0` into `edges[z..z+w]` with ZERO tracing!
        let mut word_buf = Vec::with_capacity(64);
        let mut eager_bands = 0u64;
        let mut eager_rows = 0u64;
        let mut lazy_rows = 0u64;

        for ti_idx in 0..self.thin_runs.len() {
            let tr = self.thin_runs[ti_idx];
            let mut x0 = tr.pos;
            let end = tr.pos + tr.w;
            let mut z = tr.z;
            let c = tr.c;
            while x0 < end {
                let mut width = end - x0;
                // Check first tile before deciding eager vs lazy!
                let mut q0 = self.dir[(x0 >> PAGE_SHIFT) as usize] as usize;
                while x0 >= self.tiles[q0].end {
                    q0 += 1;
                }
                let t0 = self.tiles[q0];
                width = width.min(t0.end - x0);
                if t0.symbol == TERMINAL {
                    // Direct 0-thick-step edge: literal byte `c` -> retained rank!
                    let exit = x0.wrapping_add(t0.delta);
                    let pack = u32::from(c) << bits;
                    for k in 0..width {
                        self.edges[(z + k) as usize] = pack | (exit + k);
                    }
                    eager_bands += 1;
                    eager_rows += u64::from(width);
                    x0 += width;
                    z += width;
                    continue;
                }

                // Thick strip entered: apply reuse gate `TAU` BEFORE tracing!
                if (TAU > 1 && width < TAU) || self.lens.len() >= max_code {
                    let lazy_base = LAZY_BIT | (u32::from(c) << 20);
                    for k in 0..width {
                        self.edges[(z + k) as usize] = lazy_base | (x0 + k);
                    }
                    lazy_rows += u64::from(width);
                    x0 += width;
                    z += width;
                    continue;
                }

                // Eagerly trace forward through thick F-tiles while width >= TAU!
                word_buf.clear();
                word_buf.push(c);
                word_buf.push(t0.symbol as u8);
                let mut x = x0.wrapping_add(t0.delta);
                let mut went_lazy = false;
                let exit = loop {
                    let mut q = self.dir[(x >> PAGE_SHIFT) as usize] as usize;
                    while x >= self.tiles[q].end {
                        q += 1;
                    }
                    let t = self.tiles[q];
                    width = width.min(t.end - x);
                    if t.symbol == TERMINAL {
                        if TAU > 1 && width < TAU {
                            went_lazy = true;
                            break 0;
                        }
                        break x.wrapping_add(t.delta);
                    }
                    if TAU > 1 && width < TAU {
                        went_lazy = true;
                        break 0;
                    }
                    word_buf.push(t.symbol as u8);
                    x = x.wrapping_add(t.delta);
                };

                if went_lazy || self.lens.len() >= max_code {
                    let lazy_base = LAZY_BIT | (u32::from(c) << 20);
                    for k in 0..width {
                        self.edges[(z + k) as usize] = lazy_base | (x0 + k);
                    }
                    lazy_rows += u64::from(width);
                    x0 += width;
                    z += width;
                    continue;
                }

                // Materialize word once for all `width >= TAU` rows!
                let code = self.lens.len() as u32;
                let wlen = word_buf.len();
                let mut slot = [0u8; INLINE];
                if wlen <= INLINE {
                    slot[..wlen].copy_from_slice(&word_buf);
                    self.inline16.push(slot);
                    self.lens.push(wlen as u8);
                } else {
                    let sp_start = self.spelling.len() as u32;
                    self.spelling.extend_from_slice(&word_buf);
                    slot[0..4].copy_from_slice(&sp_start.to_le_bytes());
                    slot[4..8].copy_from_slice(&(wlen as u32).to_le_bytes());
                    self.inline16.push(slot);
                    self.lens.push(LONG);
                }
                let pack = code << bits;
                for k in 0..width {
                    self.edges[(z + k) as usize] = pack | (exit + k);
                }
                eager_bands += 1;
                eager_rows += u64::from(width);
                x0 += width;
                z += width;
            }
        }

        self.stats.blocks_open += 1;
        self.stats.total_m += u64::from(m);
        self.stats.total_thick_strips += thick_cnt;
        self.stats.eager_bands += eager_bands;
        self.stats.eager_rows += eager_rows;
        self.stats.lazy_rows += lazy_rows;
        self.stats.dict_words += (self.lens.len() - 256) as u64;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(self.scratch_bytes());

        // Walk (4-lane anchor-split when m >= MIN_LANES_M, else 1-lane).
        if m >= MIN_LANES_M {
            self.walk_4lane(m, mark, bits, n, out);
        } else {
            self.walk_1lane(m, mark, bits, n, out);
        }
        true
    }

    #[inline(always)]
    fn emit_edge(
        &self,
        edge: u32,
        bits: u32,
        mask: u32,
        buf: &mut Vec<u8>,
        lazy_steps: &mut u64,
    ) -> u32 {
        if (edge & LAZY_BIT) == 0 {
            let code = (edge >> bits) as usize;
            let next_j = edge & mask;
            let len = self.lens[code];
            if len != LONG {
                buf.extend_from_slice(&self.inline16[code][..usize::from(len)]);
            } else {
                let s = u32::from_le_bytes(self.inline16[code][0..4].try_into().unwrap()) as usize;
                let l = u32::from_le_bytes(self.inline16[code][4..8].try_into().unwrap()) as usize;
                buf.extend_from_slice(&self.spelling[s..s + l]);
            }
            next_j
        } else {
            // On-demand lazy trace through compact L2-hot `tiles`!
            let c = ((edge >> 20) & 0xFF) as u8;
            let mut x = edge & 0xF_FFFF;
            buf.push(c);
            loop {
                let mut q = self.dir[(x >> PAGE_SHIFT) as usize] as usize;
                while x >= self.tiles[q].end {
                    q += 1;
                }
                let t = self.tiles[q];
                *lazy_steps += 1;
                if t.symbol == TERMINAL {
                    return x.wrapping_add(t.delta);
                }
                buf.push(t.symbol as u8);
                x = x.wrapping_add(t.delta);
            }
        }
    }

    fn walk_1lane(&mut self, m: u32, mark: u32, bits: u32, n: usize, out: &mut Vec<u8>) {
        let mask = (1u32 << bits) - 1;
        out.clear();
        out.reserve(n);
        let mut j = mark;
        let mut steps = 0u32;
        let mut lazy_steps = 0u64;
        while out.len() < n && steps < m {
            let edge = self.edges[j as usize] & !TAG_BIT;
            j = self.emit_edge(edge, bits, mask, out, &mut lazy_steps);
            steps += 1;
            if j == mark {
                break;
            }
        }
        self.stats.lazy_trace_steps += lazy_steps;
        if out.len() > n {
            out.truncate(n);
        } else if !out.is_empty() && out.len() < n {
            let cyc = out.len();
            while out.len() < n {
                let take = cyc.min(n - out.len());
                out.extend_from_within(..take);
            }
        }
    }

    fn walk_4lane(&mut self, m: u32, mark: u32, bits: u32, n: usize, out: &mut Vec<u8>) {
        let mask = (1u32 << bits) - 1;
        let mut anchors = [0u32; ANCHORS];
        let step = m / (ANCHORS as u32);
        for (k, slot) in anchors.iter_mut().enumerate() {
            let a = (mark + (k as u32) * step) % m;
            *slot = a;
            self.edges[a as usize] |= TAG_BIT;
        }

        let mut seg_bufs: Vec<Vec<u8>> = (0..ANCHORS)
            .map(|_| Vec::with_capacity(n / ANCHORS + 1024))
            .collect();
        let mut seg_end = [u32::MAX; ANCHORS];

        let mut lane_seg = [0usize; 4];
        let mut lane_j = [0u32; 4];
        let mut lane_active = [false; 4];
        let mut next_seg = 0usize;
        let mut active = 0usize;
        let mut total_steps = 0usize;
        let mut total_bytes = 0usize;
        let mut lazy_steps = 0u64;
        let mut bad = false;

        // Seed initial 4 lanes from anchors[0..4].
        for li in 0..4 {
            while next_seg < ANCHORS {
                let s = next_seg;
                next_seg += 1;
                let a = anchors[s];
                let edge = self.edges[a as usize] & !TAG_BIT;
                let prev_len = seg_bufs[s].len();
                let nj = self.emit_edge(edge, bits, mask, &mut seg_bufs[s], &mut lazy_steps);
                total_steps += 1;
                total_bytes += seg_bufs[s].len() - prev_len;
                if (self.edges[nj as usize] & TAG_BIT) != 0 {
                    seg_end[s] = nj;
                    continue;
                }
                lane_seg[li] = s;
                lane_j[li] = nj;
                lane_active[li] = true;
                active += 1;
                break;
            }
        }

        while active > 0 && !bad {
            // Load 4 edges together for L2/L3 MLP!
            let mut edges4 = [0u32; 4];
            for li in 0..4 {
                if lane_active[li] {
                    edges4[li] = self.edges[lane_j[li] as usize];
                }
            }
            for li in 0..4 {
                if !lane_active[li] {
                    continue;
                }
                let s = lane_seg[li];
                let edge = edges4[li] & !TAG_BIT;
                let prev_len = seg_bufs[s].len();
                let nj = self.emit_edge(edge, bits, mask, &mut seg_bufs[s], &mut lazy_steps);
                total_steps += 1;
                total_bytes += seg_bufs[s].len() - prev_len;
                if total_steps > m as usize || total_bytes > n {
                    bad = true;
                    break;
                }
                if (self.edges[nj as usize] & TAG_BIT) != 0 {
                    seg_end[s] = nj;
                    lane_active[li] = false;
                    active -= 1;
                    while next_seg < ANCHORS {
                        let ns = next_seg;
                        next_seg += 1;
                        let a = anchors[ns];
                        let e0 = self.edges[a as usize] & !TAG_BIT;
                        let p0 = seg_bufs[ns].len();
                        let nj0 =
                            self.emit_edge(e0, bits, mask, &mut seg_bufs[ns], &mut lazy_steps);
                        total_steps += 1;
                        total_bytes += seg_bufs[ns].len() - p0;
                        if total_steps > m as usize || total_bytes > n {
                            bad = true;
                            break;
                        }
                        if (self.edges[nj0 as usize] & TAG_BIT) != 0 {
                            seg_end[ns] = nj0;
                            continue;
                        }
                        lane_seg[li] = ns;
                        lane_j[li] = nj0;
                        lane_active[li] = true;
                        active += 1;
                        break;
                    }
                } else {
                    lane_j[li] = nj;
                }
            }
        }

        // Clear anchor tags before stitching or fallback.
        for &a in &anchors {
            self.edges[a as usize] &= !TAG_BIT;
        }
        self.stats.lazy_trace_steps += lazy_steps;

        if bad {
            self.walk_1lane(m, mark, bits, n, out);
            return;
        }

        // Stitch marked cycle starting at anchor 0 (`mark`).
        out.clear();
        out.reserve(n);
        let mut cur_seg = 0usize;
        let mut visited = 0usize;
        loop {
            if visited > ANCHORS {
                self.walk_1lane(m, mark, bits, n, out);
                return;
            }
            let buf = &seg_bufs[cur_seg];
            let rem = n.saturating_sub(out.len());
            let take = buf.len().min(rem);
            out.extend_from_slice(&buf[..take]);
            visited += 1;
            let end_row = seg_end[cur_seg];
            if end_row == mark || out.len() == n {
                break;
            }
            match anchors.iter().position(|&a| a == end_row) {
                Some(idx) => cur_seg = idx,
                None => {
                    self.walk_1lane(m, mark, bits, n, out);
                    return;
                }
            }
        }
        if out.is_empty() {
            self.walk_1lane(m, mark, bits, n, out);
            return;
        }
        let cyc = out.len();
        while out.len() < n {
            let take = cyc.min(n - out.len());
            out.extend_from_within(..take);
        }
    }
}

impl<const TAU: u32> InverseBwt for SelectiveOpenKernel<TAU> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        if self.force_all && !ll.is_empty() && ll.len() <= 900_000 {
            self.build_and_walk_column(ll, orig_ptr, out);
            return;
        }
        self.stats.blocks_fallback += 1;
        self.fallback.invert(ll, counts, orig_ptr, out);
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        let recs = r.records();
        if Self::admits(recs.len(), n, orig_ptr, self.force_all)
            && self.build_and_walk_runs(recs, n, orig_ptr, out)
        {
            return true;
        }
        self.stats.blocks_fallback += 1;
        self.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}
