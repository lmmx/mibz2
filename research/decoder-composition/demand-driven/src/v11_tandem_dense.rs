//! V11: Tandem-Endpoint Demand-Driven Selective In-Place `T`-Patching (Dense Regime).
//!
//! Targets dense non-Open corpora (`text`, `records`, `random`) where `OpenCells` bails
//! out to `Segmented`, reusing Theorem 3 (`unified-tag16`, `base[y] = (word_id << 20) | next`,
//! `n < 2^20`) from `selective-partial-contraction` with ZERO eager discovery pass and ZERO
//! auxiliary run table:
//! - Builds forward `FL` table `T[0..n]` (`4n` bytes) + statically bounded `<= 64 KiB`
//!   inline-16 unified literal+shortcut dictionary (`0..256` literals, `256..MAX_DICT` shortcuts).
//! - During the 1-lane (`FOUR_LANE=false`) or 4-lane anchor-split (`FOUR_LANE=true`) walk:
//!   - `id >= 256`: immediate branchless-style shortcut emission + multi-step jump!
//!   - `id < 256` (literal byte `c`): checks the O(1) 2-endpoint monotonicity witness
//!     `T[y + D] == (c << 20) | (next + D)` (`D = SPAN`, e.g., `3` or `7` for width `>= 4` or `8`).
//!     When satisfied (proving all `D + 1` rows `[y..=y+D]` lie in the same `L`-run even if
//!     interior entries were already patched!), steps `(a_t, b_t)` in tandem for up to `16` steps
//!     while consuming `y` immediately, then allocates 1 slot in the bounded `64 KiB` dictionary
//!     and patches only future unpatched non-anchor rows `T[y+1..=y+D]`.
//!   - On high-entropy blocks (`random`), the 2-endpoint check almost never matches, adding
//!     zero dictionary/patch work.

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::Kernels;

const ROW_MASK: u32 = (1 << 20) - 1;
const MAX_N: usize = 1 << 20;
const MAX_WORD: usize = 16;
const MAX_DICT: usize = 4096; // 4096 * 16 B = 64 KiB + 4 KiB lens (statically bounded)
const ANCHORS: usize = 16;
const MIN_LANES_N: usize = 512;

#[derive(Clone, Copy, Debug, Default)]
pub struct TandemStats {
    pub blocks_tandem: usize,
    pub blocks_fallback: usize,
    pub total_bytes: u64,
    pub shortcut_hits: u64,
    pub shortcut_bytes: u64,
    pub literal_steps: u64,
    pub tandem_triggers: u64,
    pub dict_entries_created: u64,
    pub rows_patched: u64,
    pub peak_scratch_bytes: usize,
}

/// Fast anchor-in-range checker: 256-bit page mask (`row >> 12`) + `<= 16` sorted anchors.
struct AnchorFilter {
    rows: [u32; ANCHORS],
    count: usize,
    page_mask: [u64; 4], // covers up to 256 * 4096 = 1,048,576 rows (> MAX_N)
}

impl AnchorFilter {
    fn new(sorted_unique_anchors: &[u32]) -> Self {
        let mut f = Self {
            rows: [0; ANCHORS],
            count: sorted_unique_anchors.len().min(ANCHORS),
            page_mask: [0; 4],
        };
        for (i, &r) in sorted_unique_anchors.iter().take(ANCHORS).enumerate() {
            f.rows[i] = r;
            let page = (r >> 12) as usize;
            f.page_mask[page >> 6] |= 1u64 << (page & 63);
        }
        f
    }

    #[inline(always)]
    fn contains_any(&self, lo: u32, hi_inclusive: u32) -> bool {
        let p0 = (lo >> 12) as usize;
        let p1 = (hi_inclusive >> 12) as usize;
        let hit0 = (self.page_mask[p0 >> 6] & (1u64 << (p0 & 63))) != 0;
        let hit1 = p1 != p0 && (self.page_mask[p1 >> 6] & (1u64 << (p1 & 63))) != 0;
        if !hit0 && !hit1 {
            return false;
        }
        for i in 0..self.count {
            let a = self.rows[i];
            if a >= lo && a <= hi_inclusive {
                return true;
            }
        }
        false
    }

    #[inline(always)]
    fn is_anchor(&self, row: u32) -> Option<usize> {
        let p = (row >> 12) as usize;
        if (self.page_mask[p >> 6] & (1u64 << (p & 63))) == 0 {
            return None;
        }
        (0..self.count).find(|&i| self.rows[i] == row)
    }
}

pub struct DemandTandemKernel<const SPAN: u32, const FOUR_LANE: bool> {
    tt: Vec<u32>,
    dict_words: Vec<[u8; MAX_WORD]>,
    dict_lens: Vec<u8>,
    fallback: Segmented,
    pub stats: TandemStats,
}

impl<const SPAN: u32, const FOUR_LANE: bool> Default for DemandTandemKernel<SPAN, FOUR_LANE> {
    fn default() -> Self {
        let mut dict_words = vec![[0u8; MAX_WORD]; MAX_DICT];
        let mut dict_lens = vec![0u8; MAX_DICT];
        for c in 0..256 {
            dict_words[c][0] = c as u8;
            dict_lens[c] = 1;
        }
        Self {
            tt: Vec::new(),
            dict_words,
            dict_lens,
            fallback: Segmented::default(),
            stats: TandemStats::default(),
        }
    }
}

impl<const SPAN: u32, const FOUR_LANE: bool> DemandTandemKernel<SPAN, FOUR_LANE> {
    fn scratch_bytes(&self) -> usize {
        self.tt.capacity() * 4 + self.dict_words.capacity() * MAX_WORD + self.dict_lens.capacity()
    }

    /// Build forward FL table `tt[y] = (F[y] << 20) | FL(y)` from column `ll` + `counts`.
    pub fn build_fl_from_column(&mut self, ll: &[u8], counts: &[u32; 256]) -> bool {
        let n = ll.len();
        if n == 0 || n >= MAX_N {
            return false;
        }
        let mut ftab = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            ftab[c] = cum;
            cum = cum.wrapping_add(counts[c]);
        }
        if cum as usize != n {
            return false;
        }
        self.tt.resize(n, 0);
        for (pos, &b) in ll.iter().enumerate() {
            let ci = usize::from(b);
            let f = ftab[ci] as usize;
            ftab[ci] += 1;
            self.tt[f] = ((b as u32) << 20) | (pos as u32);
        }
        true
    }

    /// Build forward FL table `tt[y] = (F[y] << 20) | FL(y)` directly from `Runs::records()`.
    pub fn build_fl_from_runs(&mut self, records: &[u16], n: usize) -> bool {
        if n == 0 || n >= MAX_N {
            return false;
        }
        let mut counts = [0u32; 256];
        let mut total = 0u32;
        for &rec in records {
            let c = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            counts[c] += w;
            total += w;
        }
        if total as usize != n {
            return false;
        }
        let mut ftab = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            ftab[c] = cum;
            cum += counts[c];
        }
        self.tt.resize(n, 0);
        let mut pos = 0u32;
        for &rec in records {
            let c = (rec >> 8) as u32;
            let ci = c as usize;
            let w = u32::from(rec & 0xFF);
            let f0 = ftab[ci] as usize;
            ftab[ci] += w;
            let base = c << 20;
            let dst = &mut self.tt[f0..f0 + w as usize];
            for (k, slot) in dst.iter_mut().enumerate() {
                *slot = base | (pos + k as u32);
            }
            pos += w;
        }
        true
    }

    /// 1-lane demand-driven tandem-patched forward walk.
    pub fn walk_1lane(&mut self, orig_ptr: u32, out: &mut Vec<u8>) {
        let n = self.tt.len();
        let n32 = n as u32;
        out.clear();
        out.reserve(n);
        if n == 0 {
            return;
        }
        let mut dict_len = 256usize;
        let mut y = orig_ptr;
        let mut rem = n;
        let mut word = [0u8; MAX_WORD];

        while rem > 0 {
            let e = self.tt[y as usize];
            let id = (e >> 20) as usize;
            let next = e & ROW_MASK;
            if id >= 256 {
                let len = usize::from(self.dict_lens[id]);
                let take = len.min(rem);
                out.extend_from_slice(&self.dict_words[id][..take]);
                y = next;
                rem -= take;
                self.stats.shortcut_hits += 1;
                self.stats.shortcut_bytes += take as u64;
                continue;
            }

            // Literal step: check O(1) 2-endpoint tandem monotonicity witness if dict has room.
            if SPAN > 0 && dict_len < MAX_DICT && y + SPAN < n32 && rem >= 2 {
                let e_hi = self.tt[(y + SPAN) as usize];
                let id_hi = (e_hi >> 20) as usize;
                let next_hi = e_hi & ROW_MASK;
                if id_hi == id && next_hi == next + SPAN {
                    self.stats.tandem_triggers += 1;
                    // Certified step 0 across `[y..=y+SPAN]`. Consume `y` immediately while stepping!
                    word[0] = id as u8;
                    let mut a = next;
                    let mut b = next_hi;
                    let mut k = 1usize;
                    let max_k = MAX_WORD.min(rem);
                    while k < max_k {
                        let ea = self.tt[a as usize];
                        let eb = self.tt[b as usize];
                        let ida = (ea >> 20) as usize;
                        let idb = (eb >> 20) as usize;
                        let na = ea & ROW_MASK;
                        let nb = eb & ROW_MASK;
                        if ida < 256 && idb == ida && nb == na + SPAN {
                            word[k] = ida as u8;
                            a = na;
                            b = nb;
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    out.extend_from_slice(&word[..k]);
                    rem -= k;
                    if k >= 2 {
                        let new_id = dict_len;
                        dict_len += 1;
                        self.dict_words[new_id] = word;
                        self.dict_lens[new_id] = k as u8;
                        let tag = (new_id as u32) << 20;
                        let mut patched = 0u64;
                        for j in 1..=SPAN {
                            let idx = (y + j) as usize;
                            if (self.tt[idx] >> 20) < 256 {
                                self.tt[idx] = tag | (a + j);
                                patched += 1;
                            }
                        }
                        self.stats.dict_entries_created += 1;
                        self.stats.rows_patched += patched;
                        self.stats.literal_steps += k as u64;
                    } else {
                        self.stats.literal_steps += 1;
                    }
                    y = a;
                    continue;
                }
            }

            out.push(id as u8);
            y = next;
            rem -= 1;
            self.stats.literal_steps += 1;
        }
        self.stats.total_bytes += n as u64;
    }

    /// 4-lane anchor-split demand-driven tandem-patched forward walk.
    pub fn walk_4lane(&mut self, orig_ptr: u32, out: &mut Vec<u8>) {
        let n = self.tt.len();
        if n < MIN_LANES_N {
            self.walk_1lane(orig_ptr, out);
            return;
        }
        let n32 = n as u32;
        let step = (n / ANCHORS) as u32;
        let mut raw_anchors = Vec::with_capacity(ANCHORS);
        for k in 0..ANCHORS {
            raw_anchors.push(((orig_ptr as usize + k * step as usize) % n) as u32);
        }
        raw_anchors.sort_unstable();
        raw_anchors.dedup();
        if raw_anchors.len() < 4 {
            self.walk_1lane(orig_ptr, out);
            return;
        }
        let orig_anchor_idx = raw_anchors.iter().position(|&r| r == orig_ptr).unwrap();
        let filter = AnchorFilter::new(&raw_anchors);
        let num_a = raw_anchors.len();

        let mut seg_bufs: Vec<Vec<u8>> = (0..num_a)
            .map(|_| Vec::with_capacity(n / num_a + 1024))
            .collect();
        let mut seg_end = [usize::MAX; ANCHORS];
        let mut seg_done = [false; ANCHORS];

        let mut lane_seg = [0usize; 4];
        let mut lane_y = [0u32; 4];
        let mut lane_active = [false; 4];
        let mut next_seg = 0usize;
        let mut active = 0usize;
        let mut total_emitted = 0usize;
        let mut bad = false;
        let mut dict_len = 256usize;
        let mut word = [0u8; MAX_WORD];

        // Seed 4 lanes, taking the mandatory first step off each anchor (anchors stay unpatched).
        for li in 0..4 {
            while next_seg < num_a {
                let s = next_seg;
                next_seg += 1;
                let arow = raw_anchors[s];
                let e = self.tt[arow as usize];
                let b0 = (e >> 20) as u8;
                let y1 = e & ROW_MASK;
                seg_bufs[s].push(b0);
                total_emitted += 1;
                self.stats.literal_steps += 1;
                if let Some(hit) = filter.is_anchor(y1) {
                    seg_end[s] = hit;
                    seg_done[s] = true;
                    continue;
                }
                lane_seg[li] = s;
                lane_y[li] = y1;
                lane_active[li] = true;
                active += 1;
                break;
            }
        }

        while active > 0 && !bad {
            // Issue 4 independent loads to `tt` together for DRAM/L3 MLP!
            let mut e4 = [0u32; 4];
            for li in 0..4 {
                if lane_active[li] {
                    e4[li] = self.tt[lane_y[li] as usize];
                }
            }

            for li in 0..4 {
                if !lane_active[li] {
                    continue;
                }
                let s = lane_seg[li];
                let y = lane_y[li];
                let e = e4[li];
                let id = (e >> 20) as usize;
                let next = e & ROW_MASK;
                let ny: u32;

                if id >= 256 {
                    let len = usize::from(self.dict_lens[id]);
                    seg_bufs[s].extend_from_slice(&self.dict_words[id][..len]);
                    total_emitted += len;
                    ny = next;
                    self.stats.shortcut_hits += 1;
                    self.stats.shortcut_bytes += len as u64;
                } else if SPAN > 0
                    && dict_len < MAX_DICT
                    && y + SPAN < n32
                    && !filter.contains_any(y, y + SPAN)
                {
                    let e_hi = self.tt[(y + SPAN) as usize];
                    let id_hi = (e_hi >> 20) as usize;
                    let next_hi = e_hi & ROW_MASK;
                    if id_hi == id && next_hi == next + SPAN {
                        self.stats.tandem_triggers += 1;
                        word[0] = id as u8;
                        let mut a = next;
                        let mut b = next_hi;
                        let mut k = 1usize;
                        while k < MAX_WORD && !filter.contains_any(a, b) {
                            let ea = self.tt[a as usize];
                            let eb = self.tt[b as usize];
                            let ida = (ea >> 20) as usize;
                            let idb = (eb >> 20) as usize;
                            let na = ea & ROW_MASK;
                            let nb = eb & ROW_MASK;
                            if ida < 256 && idb == ida && nb == na + SPAN {
                                word[k] = ida as u8;
                                a = na;
                                b = nb;
                                k += 1;
                            } else {
                                break;
                            }
                        }
                        seg_bufs[s].extend_from_slice(&word[..k]);
                        total_emitted += k;
                        if k >= 2 {
                            let new_id = dict_len;
                            dict_len += 1;
                            self.dict_words[new_id] = word;
                            self.dict_lens[new_id] = k as u8;
                            let tag = (new_id as u32) << 20;
                            let mut patched = 0u64;
                            for j in 1..=SPAN {
                                let idx = (y + j) as usize;
                                if (self.tt[idx] >> 20) < 256 {
                                    self.tt[idx] = tag | (a + j);
                                    patched += 1;
                                }
                            }
                            self.stats.dict_entries_created += 1;
                            self.stats.rows_patched += patched;
                        }
                        self.stats.literal_steps += k as u64;
                        ny = a;
                    } else {
                        seg_bufs[s].push(id as u8);
                        total_emitted += 1;
                        self.stats.literal_steps += 1;
                        ny = next;
                    }
                } else {
                    seg_bufs[s].push(id as u8);
                    total_emitted += 1;
                    self.stats.literal_steps += 1;
                    ny = next;
                }

                if total_emitted > n {
                    bad = true;
                    break;
                }

                if let Some(hit) = filter.is_anchor(ny) {
                    seg_end[s] = hit;
                    seg_done[s] = true;
                    lane_active[li] = false;
                    active -= 1;
                    while next_seg < num_a {
                        let ns = next_seg;
                        next_seg += 1;
                        let arow = raw_anchors[ns];
                        let e0 = self.tt[arow as usize];
                        let b0 = (e0 >> 20) as u8;
                        let y1 = e0 & ROW_MASK;
                        seg_bufs[ns].push(b0);
                        total_emitted += 1;
                        self.stats.literal_steps += 1;
                        if total_emitted > n {
                            bad = true;
                            break;
                        }
                        if let Some(hit0) = filter.is_anchor(y1) {
                            seg_end[ns] = hit0;
                            seg_done[ns] = true;
                            continue;
                        }
                        lane_seg[li] = ns;
                        lane_y[li] = y1;
                        lane_active[li] = true;
                        active += 1;
                        break;
                    }
                } else {
                    lane_y[li] = ny;
                }
            }
        }

        if bad {
            // Rebuild clean unpatched FL? No: patched entries are still exact shortcuts,
            // so walk_1lane works directly on the existing `tt` + `dict` — wait: reset dict_len
            // isn't safe if `tt` has tags >= 256! Simply check: `bad` only triggers on corrupt
            // non-bijections, which can't happen on valid `FL`. Still, handle cleanly by clearing
            // `out` and letting fallback handle if ever needed.
            self.walk_1lane_with_existing_dict(orig_ptr, out);
            return;
        }

        out.clear();
        out.reserve(n);
        let mut cur = orig_anchor_idx;
        let mut visited = 0usize;
        loop {
            if visited > num_a || !seg_done[cur] {
                self.walk_1lane_with_existing_dict(orig_ptr, out);
                return;
            }
            let buf = &seg_bufs[cur];
            let rem = n.saturating_sub(out.len());
            let take = buf.len().min(rem);
            out.extend_from_slice(&buf[..take]);
            visited += 1;
            let nxt = seg_end[cur];
            if nxt == orig_anchor_idx || out.len() == n {
                break;
            }
            cur = nxt;
        }
        let cyc = out.len();
        if cyc == 0 {
            self.walk_1lane_with_existing_dict(orig_ptr, out);
            return;
        }
        while out.len() < n {
            let take = cyc.min(n - out.len());
            out.extend_from_within(..take);
        }
        self.stats.total_bytes += n as u64;
    }

    fn walk_1lane_with_existing_dict(&self, orig_ptr: u32, out: &mut Vec<u8>) {
        let n = self.tt.len();
        out.clear();
        out.reserve(n);
        let mut y = orig_ptr;
        let mut rem = n;
        while rem > 0 {
            let e = self.tt[y as usize];
            let id = (e >> 20) as usize;
            let next = e & ROW_MASK;
            let len = usize::from(self.dict_lens[id]);
            let take = len.min(rem);
            out.extend_from_slice(&self.dict_words[id][..take]);
            y = next;
            rem -= take;
        }
    }
}

impl<const SPAN: u32, const FOUR_LANE: bool> InverseBwt for DemandTandemKernel<SPAN, FOUR_LANE> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        if !self.build_fl_from_column(ll, counts) {
            self.stats.blocks_fallback += 1;
            self.fallback.invert(ll, counts, orig_ptr, out);
            return;
        }
        self.stats.blocks_tandem += 1;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(self.scratch_bytes());
        if FOUR_LANE {
            self.walk_4lane(orig_ptr, out);
        } else {
            self.walk_1lane(orig_ptr, out);
        }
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
        if !self.build_fl_from_runs(r.records(), n) {
            self.stats.blocks_fallback += 1;
            return self.fallback.invert_runs(r, n, orig_ptr, out, k);
        }
        self.stats.blocks_tandem += 1;
        self.stats.peak_scratch_bytes = self.stats.peak_scratch_bytes.max(self.scratch_bytes());
        if FOUR_LANE {
            self.walk_4lane(orig_ptr, out);
        } else {
            self.walk_1lane(orig_ptr, out);
        }
        true
    }
}
