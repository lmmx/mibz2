//! V9: Pure Demand-Driven Forward FL Interval Exchange + Bounded Reuse-Gated Cache.
//!
//! Eliminates ALL eager `OutQ16`, `endpoint::induced`, `bands`, `spelling`, `inline16`,
//! `wire`, and `4n` `T`-table construction on Open-regime blocks. Builds ONLY the `r`
//! maximal forward `FL` intervals `[start_f, end_f) -> (delta, byte)` + coarse page
//! directory (`PAGE = 64`), then traces thick intervals on demand with exact two-sided
//! slack certification (`[y - lslack, y + rslack)`), consuming every byte immediately
//! (including direct streamed `RleCrcStream`) and retaining shortcuts in a statically
//! bounded L2-hot cache (`128 KiB`) ONLY when `width >= TAU && steps >= 2` (`U_1 = 0%`).

#![forbid(unsafe_code)]

use crate::rle_crc::RleCrcStream;
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;

const PAGE_SHIFT: u32 = 6;
const PAGE: usize = 1 << PAGE_SHIFT; // 64 rows per directory entry
const MAX_WORD: usize = 16;
const CACHE_SLOTS: usize = 4096; // 4096 * 32 B = 128 KiB statically bounded
const CACHE_MASK: usize = CACHE_SLOTS - 1;
const CACHE_BUCKET_SHIFT: u32 = 4; // 16 rows per cache bucket
const MAX_INSERT_SLOTS: usize = 4; // bound write amplification per cached interval
const ANCHORS: usize = 16;
const ANCHOR_BIT: u16 = 0x100;

#[derive(Clone, Copy, Debug, Default)]
pub struct DemandStats {
    pub blocks_demand: usize,
    pub blocks_fallback: usize,
    pub total_runs: u64,
    pub total_bytes: u64,
    pub cache_hits: u64,
    pub cache_hit_bytes: u64,
    pub cache_misses: u64,
    pub shortcuts_retained: u64,
    pub singletons_discarded: u64,
    pub steps_traced: u64,
    pub peak_scratch_bytes: usize,
}

#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct CacheEntry {
    start: u32,
    end: u32,
    delta: u32,
    len: u8,
    _pad: [u8; 3],
    word: [u8; MAX_WORD],
}

impl Default for CacheEntry {
    fn default() -> Self {
        Self {
            start: u32::MAX,
            end: 0,
            delta: 0,
            len: 0,
            _pad: [0; 3],
            word: [0; MAX_WORD],
        }
    }
}

/// Core forward FL interval table built in two linear passes over `records` (zero sorting,
/// zero OutQ16, zero eager band elimination).
#[derive(Default)]
pub struct FlIntervals {
    /// End of each interval in F-space (strictly increasing, last == n).
    pub end_f: Vec<u32>,
    /// Wrapping FL displacement `pos_l - start_f`.
    pub delta: Vec<u32>,
    /// Low 8 bits = byte `F[y]`; bit 8 = `ANCHOR_BIT`; bits 9..13 = anchor index `0..15`.
    pub sym_tag: Vec<u16>,
    /// Coarse page directory: `dir[y >> 6]` is the first interval with `end_f > (y & !63)`.
    pub dir: Vec<u32>,
    pub n: usize,
}

impl FlIntervals {
    pub fn scratch_bytes(&self) -> usize {
        self.end_f.capacity() * 4
            + self.delta.capacity() * 4
            + self.sym_tag.capacity() * 2
            + self.dir.capacity() * 4
    }

    /// Build forward FL intervals from arbitrary `ll: &[u8]` (used for exhaustive finite
    /// bijection tests and column-route blocks).
    pub fn build_from_column(&mut self, ll: &[u8], anchors: &[(u32, u8)]) {
        let n = ll.len();
        self.n = n;
        if n == 0 {
            self.end_f.clear();
            self.delta.clear();
            self.sym_tag.clear();
            self.dir.clear();
            return;
        }
        let mut counts = [0u32; 256];
        let mut run_counts = [0u32; 256];
        let mut i = 0;
        while i < n {
            let c = ll[i];
            let start = i;
            i += 1;
            while i < n && ll[i] == c {
                i += 1;
            }
            let w = (i - start) as u32;
            counts[usize::from(c)] += w;
            run_counts[usize::from(c)] += 1;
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
        self.end_f.resize(r, 0);
        self.delta.resize(r, 0);
        self.sym_tag.resize(r, 0);
        let mut f_cur = first;
        let mut r_cur = run_start;
        i = 0;
        while i < n {
            let c = ll[i];
            let pos = i as u32;
            i += 1;
            while i < n && ll[i] == c {
                i += 1;
            }
            let w = (i as u32) - pos;
            let ci = usize::from(c);
            let f0 = f_cur[ci];
            let f1 = f0 + w;
            f_cur[ci] = f1;
            let slot = r_cur[ci] as usize;
            r_cur[ci] += 1;
            self.end_f[slot] = f1;
            self.delta[slot] = pos.wrapping_sub(f0);
            self.sym_tag[slot] = u16::from(c);
        }
        if !anchors.is_empty() {
            self.split_anchors(anchors);
        }
        self.build_dir();
    }

    /// Build forward FL intervals directly from `Runs::records()` (`byte << 8 | len`).
    /// Returns `(ok, maximal_run_count)`.
    pub fn build_from_runs(
        &mut self,
        records: &[u16],
        n: usize,
        anchors: &[(u32, u8)],
    ) -> (bool, usize) {
        self.n = n;
        if n == 0 {
            self.end_f.clear();
            self.delta.clear();
            self.sym_tag.clear();
            self.dir.clear();
            return (true, 0);
        }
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
        if total as usize != n {
            return (false, 0);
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
        self.end_f.resize(r, 0);
        self.delta.resize(r, 0);
        self.sym_tag.resize(r, 0);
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
            let f1 = f0 + w;
            f_cur[ci] = f1;
            let slot = r_cur[ci] as usize;
            r_cur[ci] += 1;
            self.end_f[slot] = f1;
            self.delta[slot] = pos.wrapping_sub(f0);
            self.sym_tag[slot] = u16::from(c);
            pos += w;
        }
        if !anchors.is_empty() {
            self.split_anchors(anchors);
        }
        self.build_dir();
        (true, r)
    }

    /// Split intervals at sorted unique anchor positions `(row, anchor_id)` so every anchor
    /// occupies its own width-1 interval tagged with `ANCHOR_BIT | (anchor_id << 9)`.
    fn split_anchors(&mut self, sorted_anchors: &[(u32, u8)]) {
        let old_len = self.end_f.len();
        let extra = sorted_anchors.len() * 2;
        let mut new_end = Vec::with_capacity(old_len + extra);
        let mut new_delta = Vec::with_capacity(old_len + extra);
        let mut new_tag = Vec::with_capacity(old_len + extra);

        let mut ai = 0usize;
        let mut start = 0u32;
        for idx in 0..old_len {
            let end = self.end_f[idx];
            let d = self.delta[idx];
            let base_c = self.sym_tag[idx] & 0xFF;
            let mut cur = start;
            while ai < sorted_anchors.len() && sorted_anchors[ai].0 < end {
                let (arow, aid) = sorted_anchors[ai];
                ai += 1;
                if arow > cur {
                    new_end.push(arow);
                    new_delta.push(d);
                    new_tag.push(base_c);
                }
                new_end.push(arow + 1);
                new_delta.push(d);
                new_tag.push(base_c | ANCHOR_BIT | (u16::from(aid) << 9));
                cur = arow + 1;
            }
            if cur < end {
                new_end.push(end);
                new_delta.push(d);
                new_tag.push(base_c);
            }
            start = end;
        }
        self.end_f = new_end;
        self.delta = new_delta;
        self.sym_tag = new_tag;
    }

    fn build_dir(&mut self) {
        let pages = (self.n + PAGE - 1) >> PAGE_SHIFT;
        self.dir.clear();
        self.dir.reserve(pages);
        let mut idx = 0usize;
        for p in 0..pages {
            let x = (p << PAGE_SHIFT) as u32;
            while self.end_f[idx] <= x {
                idx += 1;
            }
            self.dir.push(idx as u32);
        }
    }

    /// Look up the interval index containing row `y` and return `(idx, start_f, end_f)`.
    #[inline(always)]
    pub fn lookup(&self, y: u32) -> (usize, u32, u32) {
        let mut idx = self.dir[(y >> PAGE_SHIFT) as usize] as usize;
        while y >= self.end_f[idx] {
            idx += 1;
        }
        let s = if idx == 0 { 0 } else { self.end_f[idx - 1] };
        (idx, s, self.end_f[idx])
    }
}

/// Pure demand-driven forward FL kernel (`TAU`: reuse threshold >= 2; `FOUR_LANE`: 4-lane MLP).
pub struct DemandFlKernel<const TAU: u32, const FOUR_LANE: bool> {
    pub intervals: FlIntervals,
    cache: Vec<CacheEntry>,
    fallback: Segmented,
    pub stats: DemandStats,
    /// If true, force demand path on all blocks (for testing / census).
    pub force_all: bool,
}

impl<const TAU: u32, const FOUR_LANE: bool> Default for DemandFlKernel<TAU, FOUR_LANE> {
    fn default() -> Self {
        Self {
            intervals: FlIntervals::default(),
            cache: vec![CacheEntry::default(); CACHE_SLOTS],
            fallback: Segmented::default(),
            stats: DemandStats::default(),
            force_all: false,
        }
    }
}

impl<const TAU: u32, const FOUR_LANE: bool> DemandFlKernel<TAU, FOUR_LANE> {
    fn reset_cache(&mut self) {
        for e in &mut self.cache {
            e.start = u32::MAX;
        }
    }

    fn cache_scratch_bytes(&self) -> usize {
        self.cache.capacity() * std::mem::size_of::<CacheEntry>()
    }

    /// Demand-driven 1-lane walk emitting directly into `out`.
    pub fn walk_1lane(&mut self, orig_ptr: u32, out: &mut Vec<u8>) {
        let n = self.intervals.n;
        out.clear();
        out.reserve(n);
        if n == 0 {
            return;
        }
        self.reset_cache();
        let mut y = orig_ptr;
        let mut rem = n;
        let mut word = [0u8; MAX_WORD];

        while rem > 0 {
            let slot = ((y >> CACHE_BUCKET_SHIFT) as usize) & CACHE_MASK;
            let ce = self.cache[slot];
            if y >= ce.start && y < ce.end {
                let len = usize::from(ce.len);
                let take = len.min(rem);
                out.extend_from_slice(&ce.word[..take]);
                y = y.wrapping_add(ce.delta);
                rem -= take;
                self.stats.cache_hits += 1;
                self.stats.cache_hit_bytes += take as u64;
                continue;
            }

            self.stats.cache_misses += 1;
            let y0 = y;
            let (idx0, s0, e0) = self.intervals.lookup(y0);
            let b0 = (self.intervals.sym_tag[idx0] & 0xFF) as u8;
            let w0 = e0 - s0;
            y = y0.wrapping_add(self.intervals.delta[idx0]);
            self.stats.steps_traced += 1;

            if w0 < TAU || rem == 1 {
                out.push(b0);
                rem -= 1;
                self.stats.singletons_discarded += 1;
                continue;
            }

            // Trace forward while certified width >= TAU, consuming immediately.
            word[0] = b0;
            let mut lslack = y0 - s0;
            let mut rslack = e0 - y0;
            let mut k = 1usize;
            let max_k = MAX_WORD.min(rem);
            while k < max_k {
                let (idx, s, e) = self.intervals.lookup(y);
                let nl = lslack.min(y - s);
                let nr = rslack.min(e - y);
                if nl + nr < TAU {
                    if k >= 2 {
                        // Preserve certified width >= TAU for k >= 2 without over-splitting.
                        break;
                    }
                    // Even 2 steps drops below TAU: emit step 0 and step 1, retain nothing.
                    let b1 = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                    out.push(b0);
                    out.push(b1);
                    y = y.wrapping_add(self.intervals.delta[idx]);
                    rem -= 2;
                    self.stats.steps_traced += 1;
                    self.stats.singletons_discarded += 1;
                    k = 0;
                    break;
                }
                lslack = nl;
                rslack = nr;
                word[k] = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                y = y.wrapping_add(self.intervals.delta[idx]);
                k += 1;
                self.stats.steps_traced += 1;
            }

            if k == 0 {
                continue;
            }
            out.extend_from_slice(&word[..k]);
            rem -= k;

            if k >= 2 && lslack + rslack >= TAU {
                let a = y0 - lslack;
                let b = y0 + rslack;
                let entry = CacheEntry {
                    start: a,
                    end: b,
                    delta: y.wrapping_sub(y0),
                    len: k as u8,
                    _pad: [0; 3],
                    word,
                };
                let b_start = (a >> CACHE_BUCKET_SHIFT) as usize;
                let b_end = ((b - 1) >> CACHE_BUCKET_SHIFT) as usize;
                let span = (b_end - b_start + 1).min(MAX_INSERT_SLOTS);
                for off in 0..span {
                    self.cache[(b_start + off) & CACHE_MASK] = entry;
                }
                self.stats.shortcuts_retained += 1;
            } else {
                self.stats.singletons_discarded += 1;
            }
        }
        self.stats.total_bytes += n as u64;
    }

    /// Demand-driven 1-lane walk streaming 4 KiB L1d slabs directly into `RleCrcStream`,
    /// eliminating the `900 KiB` intermediate pre-RLE1 block buffer completely.
    pub fn walk_1lane_stream_rle_crc(
        &mut self,
        orig_ptr: u32,
        rle_stream: &mut RleCrcStream,
        decoded_out: &mut Vec<u8>,
    ) -> Result<u32, mibz2::ErrorKind> {
        const SLAB: usize = 4096;
        let n = self.intervals.n;
        if n == 0 {
            return rle_stream.finish_crc();
        }
        self.reset_cache();
        let mut slab = [0u8; SLAB];
        let mut off = 0usize;
        let mut y = orig_ptr;
        let mut rem = n;
        let mut word = [0u8; MAX_WORD];

        while rem > 0 {
            if off > SLAB - MAX_WORD {
                rle_stream.push(&slab[..off], decoded_out);
                off = 0;
            }
            let slot = ((y >> CACHE_BUCKET_SHIFT) as usize) & CACHE_MASK;
            let ce = self.cache[slot];
            if y >= ce.start && y < ce.end {
                let len = usize::from(ce.len);
                let take = len.min(rem);
                slab[off..off + take].copy_from_slice(&ce.word[..take]);
                off += take;
                y = y.wrapping_add(ce.delta);
                rem -= take;
                self.stats.cache_hits += 1;
                self.stats.cache_hit_bytes += take as u64;
                continue;
            }

            self.stats.cache_misses += 1;
            let y0 = y;
            let (idx0, s0, e0) = self.intervals.lookup(y0);
            let b0 = (self.intervals.sym_tag[idx0] & 0xFF) as u8;
            let w0 = e0 - s0;
            y = y0.wrapping_add(self.intervals.delta[idx0]);
            self.stats.steps_traced += 1;

            if w0 < TAU || rem == 1 {
                slab[off] = b0;
                off += 1;
                rem -= 1;
                self.stats.singletons_discarded += 1;
                continue;
            }

            word[0] = b0;
            let mut lslack = y0 - s0;
            let mut rslack = e0 - y0;
            let mut k = 1usize;
            let max_k = MAX_WORD.min(rem);
            while k < max_k {
                let (idx, s, e) = self.intervals.lookup(y);
                let nl = lslack.min(y - s);
                let nr = rslack.min(e - y);
                if nl + nr < TAU {
                    if k >= 2 {
                        break;
                    }
                    let b1 = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                    slab[off] = b0;
                    slab[off + 1] = b1;
                    off += 2;
                    y = y.wrapping_add(self.intervals.delta[idx]);
                    rem -= 2;
                    self.stats.steps_traced += 1;
                    self.stats.singletons_discarded += 1;
                    k = 0;
                    break;
                }
                lslack = nl;
                rslack = nr;
                word[k] = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                y = y.wrapping_add(self.intervals.delta[idx]);
                k += 1;
                self.stats.steps_traced += 1;
            }

            if k == 0 {
                continue;
            }
            slab[off..off + k].copy_from_slice(&word[..k]);
            off += k;
            rem -= k;

            if k >= 2 && lslack + rslack >= TAU {
                let a = y0 - lslack;
                let b = y0 + rslack;
                let entry = CacheEntry {
                    start: a,
                    end: b,
                    delta: y.wrapping_sub(y0),
                    len: k as u8,
                    _pad: [0; 3],
                    word,
                };
                let b_start = (a >> CACHE_BUCKET_SHIFT) as usize;
                let b_end = ((b - 1) >> CACHE_BUCKET_SHIFT) as usize;
                let span = (b_end - b_start + 1).min(MAX_INSERT_SLOTS);
                for d in 0..span {
                    self.cache[(b_start + d) & CACHE_MASK] = entry;
                }
                self.stats.shortcuts_retained += 1;
            } else {
                self.stats.singletons_discarded += 1;
            }
        }
        if off > 0 {
            rle_stream.push(&slab[..off], decoded_out);
        }
        self.stats.total_bytes += n as u64;
        rle_stream.finish_crc()
    }

    /// Build sorted unique anchor list `(row, anchor_id)` with `anchor_id == 0` at `orig_ptr`.
    pub fn make_anchors(n: usize, orig_ptr: u32) -> Vec<(u32, u8)> {
        if n < 256 {
            return Vec::new();
        }
        let step = (n / ANCHORS) as u32;
        let mut anchors = Vec::with_capacity(ANCHORS);
        for k in 0..ANCHORS {
            let row = ((orig_ptr as usize + k * step as usize) % n) as u32;
            anchors.push((row, k as u8));
        }
        anchors.sort_unstable_by_key(|&(r, _)| r);
        anchors.dedup_by_key(|x| x.0);
        // Reassign contiguous anchor IDs with orig_ptr guaranteed to be ID 0.
        let mut id_map = Vec::with_capacity(anchors.len());
        let mut next_id = 1u8;
        for &(row, _) in &anchors {
            if row == orig_ptr {
                id_map.push((row, 0u8));
            } else {
                id_map.push((row, next_id));
                next_id += 1;
            }
        }
        id_map
    }

    /// Demand-driven 4-lane anchor-split walk (`V9b`).
    /// Because every anchor was split into a width-1 singleton interval (`ANCHOR_BIT`),
    /// no cached shortcut (`width >= TAU >= 2`) can ever cross an anchor!
    pub fn walk_4lane(&mut self, orig_ptr: u32, anchors: &[(u32, u8)], out: &mut Vec<u8>) {
        let n = self.intervals.n;
        if anchors.len() < 4 || n < 256 {
            self.walk_1lane(orig_ptr, out);
            return;
        }
        self.reset_cache();
        let num_a = anchors.len();
        let mut anchor_row = [0u32; ANCHORS];
        for &(row, aid) in anchors {
            anchor_row[usize::from(aid)] = row;
        }

        let mut seg_bufs: Vec<Vec<u8>> = (0..num_a)
            .map(|_| Vec::with_capacity(n / num_a + 1024))
            .collect();
        let mut seg_end_anchor = [u8::MAX; ANCHORS];
        let mut seg_done = [false; ANCHORS];

        // Active 4 lanes: `(seg_id, cur_y, active)`
        let mut lane_seg = [0usize; 4];
        let mut lane_y = [0u32; 4];
        let mut lane_active = [false; 4];
        let mut next_seg = 0usize;
        let mut total_emitted = 0usize;
        let mut active_count = 0usize;
        let mut bad = false;

        // Seed up to 4 initial lanes, taking the mandatory first anchor step.
        for li in 0..4 {
            while next_seg < num_a {
                let s = next_seg;
                next_seg += 1;
                let y0 = anchor_row[s];
                let (idx, _, _) = self.intervals.lookup(y0);
                let b0 = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                seg_bufs[s].push(b0);
                total_emitted += 1;
                let y1 = y0.wrapping_add(self.intervals.delta[idx]);
                self.stats.steps_traced += 1;
                // Check if immediately landed on another anchor.
                let (idx1, _, _) = self.intervals.lookup(y1);
                let tag1 = self.intervals.sym_tag[idx1];
                if (tag1 & ANCHOR_BIT) != 0 {
                    seg_end_anchor[s] = (tag1 >> 9) as u8;
                    seg_done[s] = true;
                    continue;
                }
                lane_seg[li] = s;
                lane_y[li] = y1;
                lane_active[li] = true;
                active_count += 1;
                break;
            }
        }

        let mut word = [0u8; MAX_WORD];
        while active_count > 0 && !bad {
            // Interleaved 4-lane step: first try cache lookup for all active lanes in batch
            // to expose cache-line MLP across the 4 lanes.
            let mut slots = [0usize; 4];
            let mut entries = [CacheEntry::default(); 4];
            for li in 0..4 {
                if lane_active[li] {
                    let s = ((lane_y[li] >> CACHE_BUCKET_SHIFT) as usize) & CACHE_MASK;
                    slots[li] = s;
                    entries[li] = self.cache[s];
                }
            }

            for li in 0..4 {
                if !lane_active[li] {
                    continue;
                }
                let seg = lane_seg[li];
                let mut y = lane_y[li];
                let ce = entries[li];
                if y >= ce.start && y < ce.end {
                    let len = usize::from(ce.len);
                    seg_bufs[seg].extend_from_slice(&ce.word[..len]);
                    y = y.wrapping_add(ce.delta);
                    total_emitted += len;
                    self.stats.cache_hits += 1;
                    self.stats.cache_hit_bytes += len as u64;
                } else {
                    self.stats.cache_misses += 1;
                    let y0 = y;
                    let (idx0, s0, e0) = self.intervals.lookup(y0);
                    let tag0 = self.intervals.sym_tag[idx0];
                    if (tag0 & ANCHOR_BIT) != 0 {
                        seg_end_anchor[seg] = (tag0 >> 9) as u8;
                        seg_done[seg] = true;
                        lane_active[li] = false;
                        active_count -= 1;
                        // Refill lane below
                        y = y0;
                    } else {
                        let b0 = (tag0 & 0xFF) as u8;
                        let w0 = e0 - s0;
                        y = y0.wrapping_add(self.intervals.delta[idx0]);
                        self.stats.steps_traced += 1;

                        if w0 < TAU {
                            seg_bufs[seg].push(b0);
                            total_emitted += 1;
                            self.stats.singletons_discarded += 1;
                        } else {
                            word[0] = b0;
                            let mut lslack = y0 - s0;
                            let mut rslack = e0 - y0;
                            let mut k = 1usize;
                            while k < MAX_WORD {
                                let (idx, s, e) = self.intervals.lookup(y);
                                let tag = self.intervals.sym_tag[idx];
                                if (tag & ANCHOR_BIT) != 0 {
                                    // Never cross an anchor!
                                    break;
                                }
                                let nl = lslack.min(y - s);
                                let nr = rslack.min(e - y);
                                if nl + nr < TAU {
                                    if k >= 2 {
                                        break;
                                    }
                                    let b1 = (tag & 0xFF) as u8;
                                    seg_bufs[seg].push(b0);
                                    seg_bufs[seg].push(b1);
                                    y = y.wrapping_add(self.intervals.delta[idx]);
                                    total_emitted += 2;
                                    self.stats.steps_traced += 1;
                                    self.stats.singletons_discarded += 1;
                                    k = 0;
                                    break;
                                }
                                lslack = nl;
                                rslack = nr;
                                word[k] = (tag & 0xFF) as u8;
                                y = y.wrapping_add(self.intervals.delta[idx]);
                                k += 1;
                                self.stats.steps_traced += 1;
                            }
                            if k > 0 {
                                seg_bufs[seg].extend_from_slice(&word[..k]);
                                total_emitted += k;
                                if k >= 2 && lslack + rslack >= TAU {
                                    let a = y0 - lslack;
                                    let b = y0 + rslack;
                                    let entry = CacheEntry {
                                        start: a,
                                        end: b,
                                        delta: y.wrapping_sub(y0),
                                        len: k as u8,
                                        _pad: [0; 3],
                                        word,
                                    };
                                    let b_start = (a >> CACHE_BUCKET_SHIFT) as usize;
                                    let b_end = ((b - 1) >> CACHE_BUCKET_SHIFT) as usize;
                                    let span = (b_end - b_start + 1).min(MAX_INSERT_SLOTS);
                                    for d in 0..span {
                                        self.cache[(b_start + d) & CACHE_MASK] = entry;
                                    }
                                    self.stats.shortcuts_retained += 1;
                                } else {
                                    self.stats.singletons_discarded += 1;
                                }
                            }
                        }
                    }
                }

                if total_emitted > n {
                    bad = true;
                    break;
                }

                if lane_active[li] {
                    // Check if `y` landed on an anchor (exact segment terminator).
                    let (idx_chk, _, _) = self.intervals.lookup(y);
                    let tag_chk = self.intervals.sym_tag[idx_chk];
                    if (tag_chk & ANCHOR_BIT) != 0 {
                        seg_end_anchor[seg] = (tag_chk >> 9) as u8;
                        seg_done[seg] = true;
                        lane_active[li] = false;
                        active_count -= 1;
                    } else {
                        lane_y[li] = y;
                    }
                }

                // Refill finished lane if more segments remain.
                if !lane_active[li] {
                    while next_seg < num_a {
                        let s = next_seg;
                        next_seg += 1;
                        let y0 = anchor_row[s];
                        let (idx, _, _) = self.intervals.lookup(y0);
                        let b0 = (self.intervals.sym_tag[idx] & 0xFF) as u8;
                        seg_bufs[s].push(b0);
                        total_emitted += 1;
                        let y1 = y0.wrapping_add(self.intervals.delta[idx]);
                        self.stats.steps_traced += 1;
                        let (idx1, _, _) = self.intervals.lookup(y1);
                        let tag1 = self.intervals.sym_tag[idx1];
                        if (tag1 & ANCHOR_BIT) != 0 {
                            seg_end_anchor[s] = (tag1 >> 9) as u8;
                            seg_done[s] = true;
                            continue;
                        }
                        lane_seg[li] = s;
                        lane_y[li] = y1;
                        lane_active[li] = true;
                        active_count += 1;
                        break;
                    }
                }
            }
        }

        if bad {
            self.walk_1lane(orig_ptr, out);
            return;
        }

        // Stitch the marked cycle starting at anchor 0 (`orig_ptr`).
        out.clear();
        out.reserve(n);
        let mut cur = 0usize;
        let mut visited_segs = 0usize;
        loop {
            if visited_segs > num_a || !seg_done[cur] {
                self.walk_1lane(orig_ptr, out);
                return;
            }
            let buf = &seg_bufs[cur];
            let rem = n.saturating_sub(out.len());
            let take = buf.len().min(rem);
            out.extend_from_slice(&buf[..take]);
            visited_segs += 1;
            let nxt = seg_end_anchor[cur] as usize;
            if nxt == 0 || out.len() == n {
                break;
            }
            cur = nxt;
        }
        // Periodic cycle (`cycle_len < n`): repeat the marked cycle cleanly to `n`.
        let cycle_len = out.len();
        if cycle_len == 0 {
            self.walk_1lane(orig_ptr, out);
            return;
        }
        while out.len() < n {
            let take = cycle_len.min(n - out.len());
            out.extend_from_within(..take);
        }
        self.stats.total_bytes += n as u64;
    }

    fn admits(records_len: usize, n: usize, force_all: bool) -> bool {
        if n == 0 || n > 900_000 {
            return false;
        }
        if force_all {
            return true;
        }
        // Admits sparse/Open-like blocks where run count is well below n.
        records_len * 4 < n && records_len * 64 >= n
    }
}

impl<const TAU: u32, const FOUR_LANE: bool> InverseBwt for DemandFlKernel<TAU, FOUR_LANE> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        if self.force_all && !ll.is_empty() && ll.len() <= 900_000 {
            let anchors = if FOUR_LANE {
                Self::make_anchors(ll.len(), orig_ptr)
            } else {
                Vec::new()
            };
            self.intervals.build_from_column(ll, &anchors);
            self.stats.blocks_demand += 1;
            self.stats.total_runs += self.intervals.end_f.len() as u64;
            let scratch = self.intervals.scratch_bytes() + self.cache_scratch_bytes();
            self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
            if FOUR_LANE && !anchors.is_empty() {
                self.walk_4lane(orig_ptr, &anchors, out);
            } else {
                self.walk_1lane(orig_ptr, out);
            }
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
        if !Self::admits(recs.len(), n, self.force_all) {
            self.stats.blocks_fallback += 1;
            return self.fallback.invert_runs(r, n, orig_ptr, out, k);
        }
        let anchors = if FOUR_LANE {
            Self::make_anchors(n, orig_ptr)
        } else {
            Vec::new()
        };
        let (ok, r_cnt) = self.intervals.build_from_runs(recs, n, &anchors);
        if !ok {
            return false;
        }
        self.stats.blocks_demand += 1;
        self.stats.total_runs += r_cnt as u64;
        let scratch = self.intervals.scratch_bytes() + self.cache_scratch_bytes();
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(scratch);
        if FOUR_LANE && !anchors.is_empty() {
            self.walk_4lane(orig_ptr, &anchors, out);
        } else {
            self.walk_1lane(orig_ptr, out);
        }
        true
    }
}

/// Direct block-level helper for `v9a_demand_fl_stream` (eliminates pre-RLE1 `900 KiB` buffer).
pub fn decode_runs_stream_rle_crc<const TAU: u32>(
    kernel: &mut DemandFlKernel<TAU, false>,
    r: &Runs,
    n: usize,
    orig_ptr: u32,
    rle_stream: &mut RleCrcStream,
    decoded_out: &mut Vec<u8>,
    k: Kernels,
) -> Option<Result<u32, mibz2::ErrorKind>> {
    let recs = r.records();
    if !DemandFlKernel::<TAU, false>::admits(recs.len(), n, kernel.force_all) {
        return None;
    }
    let (ok, r_cnt) = kernel.intervals.build_from_runs(recs, n, &[]);
    if !ok {
        return None;
    }
    kernel.stats.blocks_demand += 1;
    kernel.stats.total_runs += r_cnt as u64;
    let scratch = kernel.intervals.scratch_bytes() + kernel.cache_scratch_bytes();
    kernel.stats.peak_scratch_bytes = kernel.stats.peak_scratch_bytes.max(scratch);
    rle_stream.reset(k);
    decoded_out.clear();
    let crc = kernel.walk_1lane_stream_rle_crc(orig_ptr, rle_stream, decoded_out);
    Some(crc)
}
