#![forbid(unsafe_code)]

//! Arm C: Static-Width Refining-Segment engine with a 2-level Segment-Block Summary (`ChunkOrder`).
//!
//! Groups up to `CAP` consecutive segments into flat chunks storing `(width, tag)`.
//! On fragmented suffixes (runs of already-split singletons), a phase skips up to `CAP` segments
//! in one chunk-width test and updates one chunk-level tag in O(1), avoiding both per-segment
//! reads and per-segment writes while preserving immutable `pref` galloping search inside
//! untouched multi-band segments and monotone bitset opposite-order lookup.

use crate::refining::NONE;
use crate::scalar::{BandSnapshot, GeometrySnapshot};
use crate::word_dag::{byte_word, marked_byte_word, DagStats, WordDag, WriterStats, EMPTY_TAG};

#[derive(Clone, Copy, Debug, Default)]
pub struct SummaryStats {
    pub scalar_cuts: u64,
    pub phases_total: u64,
    pub strict_phases: u64,
    pub tie_cuts: u64,
    pub marked_cuts: u64,
    pub unmarked_closures: u64,
    // Chunk-summary locator accounting
    pub chunk_hops_whole: u64,
    pub segs_skipped_in_whole_chunks: u64,
    pub bands_skipped_in_whole_chunks: u64,
    pub segs_scanned_in_stop_chunk: u64,
    pub gallop_searches: u64,
    pub gallop_probes: u64,
    pub chunk_splits: u64,
    pub chunk_merges: u64,
    pub chunk_tag_pushdowns: u64,
    pub bitset_lookups: u64,
    pub seg_splits: u64,
    pub chunks_created: u64,
    pub segs_created: u64,
    pub dag: DagStats,
    pub writer: WriterStats,
}

#[derive(Clone, Copy)]
struct Seg {
    lo: u32,
    hi: u32,
    width: u32,
    tag: u64,
    chunk: u32,
    pos: u8,
}

impl Seg {
    #[inline(always)]
    fn is_single(&self) -> bool {
        self.hi - self.lo == 1
    }
    #[inline(always)]
    fn count(&self) -> u32 {
        self.hi - self.lo
    }
}

#[derive(Clone, Copy)]
struct Chunk<const CAP: usize> {
    segs: [u32; CAP],
    len: u8,
    width: u32,
    band_count: u32,
    tag: u64,
    prev: u32,
    next: u32,
}

#[derive(Default)]
struct SplitIndex {
    bits: Vec<u64>,
    lvl1: Vec<u64>,
    seg_at: Vec<u32>,
}

impl SplitIndex {
    fn reset(&mut self, r: usize) {
        let nw = (r + 63) >> 6;
        let nl1 = (nw + 63) >> 6;
        self.bits.clear();
        self.bits.resize(nw, 0);
        self.lvl1.clear();
        self.lvl1.resize(nl1, 0);
        self.seg_at.clear();
        self.seg_at.resize(r, NONE);
    }

    #[inline(always)]
    fn set(&mut self, pos: u32, seg_id: u32) {
        let p = pos as usize;
        let w = p >> 6;
        self.bits[w] |= 1u64 << (p & 63);
        self.lvl1[w >> 6] |= 1u64 << (w & 63);
        self.seg_at[p] = seg_id;
    }

    #[inline(always)]
    fn find<const STATS: bool>(&self, pos: u32, st: &mut SummaryStats) -> u32 {
        if STATS {
            st.bitset_lookups += 1;
        }
        let p = pos as usize;
        let w = p >> 6;
        let mask = u64::MAX >> (63 - (p & 63));
        let cur = self.bits[w] & mask;
        let start = if cur != 0 {
            (w << 6) | (63 - cur.leading_zeros() as usize)
        } else {
            let lw = w >> 6;
            let lbit = w & 63;
            let lcur = if lbit > 0 {
                self.lvl1[lw] & ((1u64 << lbit) - 1)
            } else {
                0
            };
            let w2 = if lcur != 0 {
                (lw << 6) | (63 - lcur.leading_zeros() as usize)
            } else {
                let mut li = lw - 1;
                while self.lvl1[li] == 0 {
                    li -= 1;
                }
                (li << 6) | (63 - self.lvl1[li].leading_zeros() as usize)
            };
            (w2 << 6) | (63 - self.bits[w2].leading_zeros() as usize)
        };
        self.seg_at[start]
    }
}

#[inline(always)]
fn compose_tag<const LEFT: bool, const STATS: bool>(
    dag: &mut WordDag,
    outer: u64,
    inner: u64,
    st: &mut DagStats,
) -> u64 {
    if LEFT {
        dag.join_opt::<STATS>(outer, inner, st)
    } else {
        dag.join_opt::<STATS>(inner, outer, st)
    }
}

struct ChunkOrder<const LEFT: bool, const CAP: usize> {
    pref: Vec<u32>,
    segs: Vec<Seg>,
    chunks: Vec<Chunk<CAP>>,
    head_chunk: u32,
    tail_chunk: u32,
    split_idx: SplitIndex,
}

impl<const LEFT: bool, const CAP: usize> Default for ChunkOrder<LEFT, CAP> {
    fn default() -> Self {
        Self {
            pref: Vec::new(),
            segs: Vec::new(),
            chunks: Vec::new(),
            head_chunk: NONE,
            tail_chunk: NONE,
            split_idx: SplitIndex::default(),
        }
    }
}

impl<const LEFT: bool, const CAP: usize> ChunkOrder<LEFT, CAP> {
    fn reset_from_widths(&mut self, widths: &[u32], marked_pos: u32) -> u32 {
        let r = widths.len();
        self.pref.clear();
        self.pref.reserve(r + 1);
        let mut acc = 0u32;
        self.pref.push(0);
        for &w in widths {
            acc += w;
            self.pref.push(acc);
        }
        self.segs.clear();
        if self.segs.capacity() < r * 2 + 4 {
            self.segs.reserve(r * 2 + 4 - self.segs.len());
        }
        self.chunks.clear();
        if self.chunks.capacity() < r / 2 + 16 {
            self.chunks.reserve(r / 2 + 16 - self.chunks.len());
        }
        self.split_idx.reset(r);

        let mut init_segs = [0u32; CAP];
        let mut init_len = 0usize;

        let mut add_seg = |lo: u32, hi: u32| -> u32 {
            let sid = self.segs.len() as u32;
            let width = self.pref[hi as usize] - self.pref[lo as usize];
            self.segs.push(Seg {
                lo,
                hi,
                width,
                tag: EMPTY_TAG,
                chunk: 0,
                pos: init_len as u8,
            });
            self.split_idx.set(lo, sid);
            init_segs[init_len] = sid;
            init_len += 1;
            sid
        };

        if marked_pos > 0 {
            add_seg(0, marked_pos);
        }
        let marked_id = add_seg(marked_pos, marked_pos + 1);
        if marked_pos + 1 < r as u32 {
            add_seg(marked_pos + 1, r as u32);
        }

        self.chunks.push(Chunk {
            segs: init_segs,
            len: init_len as u8,
            width: acc,
            band_count: r as u32,
            tag: EMPTY_TAG,
            prev: NONE,
            next: NONE,
        });
        self.head_chunk = 0;
        self.tail_chunk = 0;
        marked_id
    }

    #[inline(always)]
    fn lam0(&self, idx: u32) -> u32 {
        self.pref[idx as usize + 1] - self.pref[idx as usize]
    }

    #[inline(always)]
    fn tail_seg(&self) -> u32 {
        let c = &self.chunks[self.tail_chunk as usize];
        c.segs[c.len as usize - 1]
    }

    #[inline(always)]
    fn tail_width(&self) -> u32 {
        let sid = self.tail_seg();
        let s = &self.segs[sid as usize];
        if s.is_single() {
            s.width
        } else {
            self.lam0(s.hi - 1)
        }
    }

    #[inline(always)]
    fn effective_tag<const STATS: bool>(
        &self,
        sid: u32,
        dag: &mut WordDag,
        st: &mut SummaryStats,
    ) -> u64 {
        let s = self.segs[sid as usize];
        let ctag = self.chunks[s.chunk as usize].tag;
        compose_tag::<LEFT, STATS>(dag, ctag, s.tag, &mut st.dag)
    }

    /// Push chunk `cid`'s tag down to all its segments (called only when clearing a single segment's tag in a multi-seg chunk).
    #[inline(always)]
    fn push_chunk_tag<const STATS: bool>(
        &mut self,
        cid: u32,
        dag: &mut WordDag,
        st: &mut SummaryStats,
    ) {
        let ctag = self.chunks[cid as usize].tag;
        if ctag == EMPTY_TAG {
            return;
        }
        if STATS {
            st.chunk_tag_pushdowns += 1;
        }
        self.chunks[cid as usize].tag = EMPTY_TAG;
        let len = self.chunks[cid as usize].len as usize;
        let mut cache_old = EMPTY_TAG;
        let mut cache_new = EMPTY_TAG;
        for i in 0..len {
            let sid = self.chunks[cid as usize].segs[i];
            let old = self.segs[sid as usize].tag;
            let nt = if old == EMPTY_TAG {
                ctag
            } else if old == cache_old {
                cache_new
            } else {
                let c = compose_tag::<LEFT, STATS>(dag, ctag, old, &mut st.dag);
                cache_old = old;
                cache_new = c;
                c
            };
            self.segs[sid as usize].tag = nt;
        }
    }

    /// Clear effective tag of singleton `sid` (after its resolved word is cached in `base_word`).
    #[inline(always)]
    fn clear_single_tag<const STATS: bool>(
        &mut self,
        sid: u32,
        dag: &mut WordDag,
        st: &mut SummaryStats,
    ) {
        let cid = self.segs[sid as usize].chunk;
        if self.chunks[cid as usize].tag != EMPTY_TAG {
            if self.chunks[cid as usize].len == 1 {
                self.chunks[cid as usize].tag = EMPTY_TAG;
            } else {
                self.push_chunk_tag::<STATS>(cid, dag, st);
            }
        }
        self.segs[sid as usize].tag = EMPTY_TAG;
    }

    /// Update width of singleton `sid` and maintain its chunk's width sum.
    #[inline(always)]
    fn set_single_width(&mut self, sid: u32, new_w: u32) {
        let s = &mut self.segs[sid as usize];
        let old_w = s.width;
        let cid = s.chunk;
        s.width = new_w;
        self.chunks[cid as usize].width = self.chunks[cid as usize].width - old_w + new_w;
    }

    /// Split chunk `cid` at segment index `k` (`0 < k < len`), returning new right chunk `rc`.
    /// Zero tag pushdown: `rc` inherits `chunks[cid].tag` directly!
    #[inline(always)]
    fn split_chunk_at<const STATS: bool>(&mut self, cid: u32, k: usize, st: &mut SummaryStats) -> u32 {
        if STATS {
            st.chunk_splits += 1;
        }
        let len = self.chunks[cid as usize].len as usize;
        debug_assert!(k > 0 && k < len);
        let rc_len = len - k;
        let rc_id = self.chunks.len() as u32;
        let mut rc_segs = [0u32; CAP];
        let mut rc_width = 0u32;
        let mut rc_bands = 0u32;
        for j in 0..rc_len {
            let sid = self.chunks[cid as usize].segs[k + j];
            rc_segs[j] = sid;
            let s = &mut self.segs[sid as usize];
            s.chunk = rc_id;
            s.pos = j as u8;
            rc_width += s.width;
            rc_bands += s.count();
        }
        let old_next = self.chunks[cid as usize].next;
        let ctag = self.chunks[cid as usize].tag;
        self.chunks[cid as usize].len = k as u8;
        self.chunks[cid as usize].width -= rc_width;
        self.chunks[cid as usize].band_count -= rc_bands;
        self.chunks[cid as usize].next = rc_id;
        self.chunks.push(Chunk {
            segs: rc_segs,
            len: rc_len as u8,
            width: rc_width,
            band_count: rc_bands,
            tag: ctag,
            prev: cid,
            next: old_next,
        });
        if old_next != NONE {
            self.chunks[old_next as usize].prev = rc_id;
        } else {
            self.tail_chunk = rc_id;
        }
        rc_id
    }

    /// Ensure chunk holding `sid` has room for at least `need` additional segments (splitting at `CAP/2` if needed).
    #[inline(always)]
    fn ensure_room<const STATS: bool>(&mut self, sid: u32, need: usize, st: &mut SummaryStats) {
        let cid = self.segs[sid as usize].chunk;
        if self.chunks[cid as usize].len as usize + need > CAP {
            let mid = (self.chunks[cid as usize].len as usize) >> 1;
            self.split_chunk_at::<STATS>(cid, mid.max(1), st);
        }
    }

    /// Insert `new_sid` into chunk `cid` at index `insert_at` (chunk must have `len < CAP`).
    /// Does NOT change `cid.width` or `cid.band_count` (used when splitting an existing segment inside `cid`).
    #[inline(always)]
    fn insert_seg_in_chunk_same_mass(&mut self, cid: u32, insert_at: usize, new_sid: u32) {
        let len = self.chunks[cid as usize].len as usize;
        debug_assert!(len < CAP && insert_at <= len);
        for j in (insert_at..len).rev() {
            let moved = self.chunks[cid as usize].segs[j];
            self.chunks[cid as usize].segs[j + 1] = moved;
            self.segs[moved as usize].pos = (j + 1) as u8;
        }
        self.chunks[cid as usize].segs[insert_at] = new_sid;
        self.chunks[cid as usize].len = (len + 1) as u8;
        self.segs[new_sid as usize].chunk = cid;
        self.segs[new_sid as usize].pos = insert_at as u8;
    }

    #[inline(always)]
    fn isolate_tail<const STATS: bool>(&mut self, st: &mut SummaryStats) -> u32 {
        let sid = self.tail_seg();
        let s = self.segs[sid as usize];
        if s.hi - s.lo == 1 {
            return sid;
        }
        if STATS {
            st.seg_splits += 1;
        }
        self.ensure_room::<STATS>(sid, 1, st);
        let cid = self.segs[sid as usize].chunk;
        let pos = self.segs[sid as usize].pos as usize;
        let mid = s.hi - 1;
        let left_w = self.pref[mid as usize] - self.pref[s.lo as usize];
        let right_w = self.lam0(mid);
        self.segs[sid as usize].hi = mid;
        self.segs[sid as usize].width = left_w;
        let rid = self.segs.len() as u32;
        self.segs.push(Seg {
            lo: mid,
            hi: s.hi,
            width: right_w,
            tag: s.tag,
            chunk: cid,
            pos: (pos + 1) as u8,
        });
        self.split_idx.set(mid, rid);
        self.insert_seg_in_chunk_same_mass(cid, pos + 1, rid);
        rid
    }

    #[inline(always)]
    fn isolate<const STATS: bool>(&mut self, pos: u32, st: &mut SummaryStats) -> u32 {
        let sid = self.split_idx.find::<STATS>(pos, st);
        let s = self.segs[sid as usize];
        if s.hi - s.lo == 1 {
            return sid;
        }
        if pos == s.lo {
            if STATS {
                st.seg_splits += 1;
            }
            self.ensure_room::<STATS>(sid, 1, st);
            let cid = self.segs[sid as usize].chunk;
            let p_in_c = self.segs[sid as usize].pos as usize;
            let w0 = self.lam0(pos);
            let wr = self.pref[s.hi as usize] - self.pref[pos as usize + 1];
            self.segs[sid as usize].hi = pos + 1;
            self.segs[sid as usize].width = w0;
            let rid = self.segs.len() as u32;
            self.segs.push(Seg {
                lo: pos + 1,
                hi: s.hi,
                width: wr,
                tag: s.tag,
                chunk: cid,
                pos: (p_in_c + 1) as u8,
            });
            self.split_idx.set(pos + 1, rid);
            self.insert_seg_in_chunk_same_mass(cid, p_in_c + 1, rid);
            sid
        } else if pos + 1 == s.hi {
            if STATS {
                st.seg_splits += 1;
            }
            self.ensure_room::<STATS>(sid, 1, st);
            let cid = self.segs[sid as usize].chunk;
            let p_in_c = self.segs[sid as usize].pos as usize;
            let wl = self.pref[pos as usize] - self.pref[s.lo as usize];
            let wr = self.lam0(pos);
            self.segs[sid as usize].hi = pos;
            self.segs[sid as usize].width = wl;
            let rid = self.segs.len() as u32;
            self.segs.push(Seg {
                lo: pos,
                hi: s.hi,
                width: wr,
                tag: s.tag,
                chunk: cid,
                pos: (p_in_c + 1) as u8,
            });
            self.split_idx.set(pos, rid);
            self.insert_seg_in_chunk_same_mass(cid, p_in_c + 1, rid);
            rid
        } else {
            if STATS {
                st.seg_splits += 2;
            }
            self.ensure_room::<STATS>(sid, 2, st);
            let cid = self.segs[sid as usize].chunk;
            let p_in_c = self.segs[sid as usize].pos as usize;
            let wl = self.pref[pos as usize] - self.pref[s.lo as usize];
            let wm = self.lam0(pos);
            let wr = self.pref[s.hi as usize] - self.pref[pos as usize + 1];
            self.segs[sid as usize].hi = pos;
            self.segs[sid as usize].width = wl;
            let mid_id = self.segs.len() as u32;
            self.segs.push(Seg {
                lo: pos,
                hi: pos + 1,
                width: wm,
                tag: s.tag,
                chunk: cid,
                pos: (p_in_c + 1) as u8,
            });
            self.split_idx.set(pos, mid_id);
            let rid = self.segs.len() as u32;
            self.segs.push(Seg {
                lo: pos + 1,
                hi: s.hi,
                width: wr,
                tag: s.tag,
                chunk: cid,
                pos: (p_in_c + 2) as u8,
            });
            self.split_idx.set(pos + 1, rid);
            self.insert_seg_in_chunk_same_mass(cid, p_in_c + 1, mid_id);
            self.insert_seg_in_chunk_same_mass(cid, p_in_c + 2, rid);
            mid_id
        }
    }

    #[inline(always)]
    fn pop_tail_single(&mut self) {
        let cid = self.tail_chunk;
        let last_i = self.chunks[cid as usize].len as usize - 1;
        let sid = self.chunks[cid as usize].segs[last_i];
        let s = self.segs[sid as usize];
        if s.hi - s.lo == 1 {
            self.chunks[cid as usize].width -= s.width;
            self.chunks[cid as usize].band_count -= 1;
            self.chunks[cid as usize].len -= 1;
            if self.chunks[cid as usize].len == 0 {
                let prev = self.chunks[cid as usize].prev;
                self.tail_chunk = prev;
                if prev != NONE {
                    self.chunks[prev as usize].next = NONE;
                } else {
                    self.head_chunk = NONE;
                }
            }
        } else {
            let new_hi = s.hi - 1;
            let dw = self.lam0(new_hi);
            self.segs[sid as usize].hi = new_hi;
            self.segs[sid as usize].width -= dw;
            self.chunks[cid as usize].width -= dw;
            self.chunks[cid as usize].band_count -= 1;
            self.split_idx.set(new_hi, NONE);
        }
    }

    #[inline(always)]
    fn gallop_split<const STATS: bool>(
        &self,
        lo: u32,
        hi: u32,
        rem: u32,
        st: &mut SummaryStats,
    ) -> u32 {
        if STATS {
            st.gallop_searches += 1;
        }
        let target = self.pref[hi as usize] - rem;
        let mut right = hi - 1;
        let mut step = 1u32;
        let mut left = right.saturating_sub(step).max(lo);
        loop {
            if STATS {
                st.gallop_probes += 1;
            }
            if left == lo || self.pref[left as usize] <= target {
                break;
            }
            right = left;
            step <<= 1;
            left = right.saturating_sub(step).max(lo);
        }
        while left + 1 < right {
            let mid = left + ((right - left) >> 1);
            if STATS {
                st.gallop_probes += 1;
            }
            if self.pref[mid as usize] > target {
                right = mid;
            } else {
                left = mid;
            }
        }
        right
    }

    /// Try to merge `c1` and `c2 = chunks[c1].next` if both are small and carry identical tags (zero pushdown).
    #[inline(always)]
    fn try_merge_next<const STATS: bool>(&mut self, c1: u32, st: &mut SummaryStats) {
        if c1 == NONE {
            return;
        }
        let c2 = self.chunks[c1 as usize].next;
        if c2 == NONE {
            return;
        }
        let l1 = self.chunks[c1 as usize].len as usize;
        let l2 = self.chunks[c2 as usize].len as usize;
        if l1 + l2 <= (CAP >> 1) && self.chunks[c1 as usize].tag == self.chunks[c2 as usize].tag {
            if STATS {
                st.chunk_merges += 1;
            }
            for j in 0..l2 {
                let sid = self.chunks[c2 as usize].segs[j];
                self.chunks[c1 as usize].segs[l1 + j] = sid;
                self.segs[sid as usize].chunk = c1;
                self.segs[sid as usize].pos = (l1 + j) as u8;
            }
            self.chunks[c1 as usize].len = (l1 + l2) as u8;
            self.chunks[c1 as usize].width += self.chunks[c2 as usize].width;
            self.chunks[c1 as usize].band_count += self.chunks[c2 as usize].band_count;
            let after = self.chunks[c2 as usize].next;
            self.chunks[c1 as usize].next = after;
            if after != NONE {
                self.chunks[after as usize].prev = c1;
            } else {
                self.tail_chunk = c1;
            }
        }
    }

    /// Splice contiguous tail chunk chain `[first_c ..= last_c]` (`last_c == self.tail_chunk`)
    /// immediately after `anchor_seg`.
    #[inline(always)]
    fn splice_chunks_after_seg<const STATS: bool>(
        &mut self,
        first_c: u32,
        last_c: u32,
        anchor_seg: u32,
        st: &mut SummaryStats,
    ) {
        debug_assert_eq!(last_c, self.tail_chunk);
        let anchor_c = self.segs[anchor_seg as usize].chunk;
        let anchor_pos = self.segs[anchor_seg as usize].pos as usize;
        if anchor_pos + 1 < self.chunks[anchor_c as usize].len as usize {
            self.split_chunk_at::<STATS>(anchor_c, anchor_pos + 1, st);
        }
        let before = self.chunks[first_c as usize].prev;
        if before == anchor_c {
            // Full-rotation boundary: suffix already sits immediately after `anchor_c`.
            return;
        }
        debug_assert_ne!(before, NONE);
        self.chunks[before as usize].next = NONE;
        self.tail_chunk = before;

        let after = self.chunks[anchor_c as usize].next;
        debug_assert_ne!(after, NONE);
        self.chunks[anchor_c as usize].next = first_c;
        self.chunks[first_c as usize].prev = anchor_c;
        self.chunks[last_c as usize].next = after;
        self.chunks[after as usize].prev = last_c;

        // Cheap tag-equal coalescing at splice boundaries (merge right-to-left so a merged
        // chunk ID is never touched again when first_c == last_c).
        self.try_merge_next::<STATS>(last_c, st);
        self.try_merge_next::<STATS>(anchor_c, st);
        let tp = self.chunks[self.tail_chunk as usize].prev;
        self.try_merge_next::<STATS>(tp, st);
    }

    /// Move a single marked tail segment `msid` to immediately after `anchor_seg`.
    #[inline(always)]
    fn splice_marked_tail_after<const STATS: bool>(
        &mut self,
        msid: u32,
        anchor_seg: u32,
        st: &mut SummaryStats,
    ) {
        let mc = self.segs[msid as usize].chunk;
        debug_assert_eq!(mc, self.tail_chunk);
        let len = self.chunks[mc as usize].len as usize;
        let part_c = if len > 1 {
            self.split_chunk_at::<STATS>(mc, len - 1, st)
        } else {
            mc
        };
        self.splice_chunks_after_seg::<STATS>(part_c, part_c, anchor_seg, st);
    }

    /// Locate stopping boundary from tail, apply `w_win` to all absorbed chunks in O(chunks),
    /// splice immediately after `anchor_seg`, and return `(new_rem, cuts_in_phase)`.
    #[inline(always)]
    fn run_one_turn_phase<const STATS: bool>(
        &mut self,
        mut rem: u32,
        anchor_seg: u32,
        marked_seg: u32,
        w_win: u64,
        dag: &mut WordDag,
        st: &mut SummaryStats,
    ) -> (u32, usize) {
        let anchor_c = self.segs[anchor_seg as usize].chunk;
        let marked_c = self.segs[marked_seg as usize].chunk;

        let mut cur_c = self.tail_chunk;
        let mut first_c = NONE;
        let mut last_c = cur_c;
        let mut cuts = 0usize;
        let mut cache_old = EMPTY_TAG;
        let mut cache_new = EMPTY_TAG;

        while cur_c != NONE {
            let c = self.chunks[cur_c as usize];
            if cur_c != anchor_c && cur_c != marked_c && c.width < rem {
                // Whole-chunk O(1) skip: zero per-segment reads and zero per-segment writes!
                rem -= c.width;
                cuts += c.band_count as usize;
                if STATS {
                    st.chunk_hops_whole += 1;
                    st.segs_skipped_in_whole_chunks += c.len as u64;
                    st.bands_skipped_in_whole_chunks += c.band_count as u64;
                }
                let nt = if c.tag == EMPTY_TAG {
                    w_win
                } else if c.tag == cache_old {
                    cache_new
                } else {
                    let j = compose_tag::<LEFT, STATS>(dag, w_win, c.tag, &mut st.dag);
                    cache_old = c.tag;
                    cache_new = j;
                    j
                };
                self.chunks[cur_c as usize].tag = nt;
                first_c = cur_c;
                cur_c = c.prev;
            } else {
                // Stopping chunk: scan up to CAP segments backward.
                let len = c.len as usize;
                let mut k = len; // start index of fully absorbed whole segments inside `cur_c`
                let mut split_info: Option<(usize, u32, u32)> = None; // (seg_idx, sid, split_pos)
                for i in (0..len).rev() {
                    let sid = self.chunks[cur_c as usize].segs[i];
                    if sid == anchor_seg || sid == marked_seg {
                        break;
                    }
                    if STATS {
                        st.segs_scanned_in_stop_chunk += 1;
                    }
                    let s = self.segs[sid as usize];
                    if s.width < rem {
                        rem -= s.width;
                        cuts += s.count() as usize;
                        k = i;
                    } else {
                        if !s.is_single() && self.lam0(s.hi - 1) < rem {
                            let sp = self.gallop_split::<STATS>(s.lo, s.hi, rem, st);
                            split_info = Some((i, sid, sp));
                        }
                        break;
                    }
                }

                if let Some((i, sid, sp)) = split_info {
                    if STATS {
                        st.seg_splits += 1;
                    }
                    let s = self.segs[sid as usize];
                    let suf_w = self.pref[s.hi as usize] - self.pref[sp as usize];
                    let suf_cnt = s.hi - sp;
                    rem -= suf_w;
                    cuts += suf_cnt as usize;

                    // Shrink `sid` in place inside `cur_c`
                    self.segs[sid as usize].hi = sp;
                    self.segs[sid as usize].width -= suf_w;
                    self.chunks[cur_c as usize].width -= suf_w;
                    self.chunks[cur_c as usize].band_count -= suf_cnt;

                    let suf_id = self.segs.len() as u32;
                    self.segs.push(Seg {
                        lo: sp,
                        hi: s.hi,
                        width: suf_w,
                        tag: s.tag,
                        chunk: NONE,
                        pos: 0,
                    });
                    self.split_idx.set(sp, suf_id);

                    let part_c = if i + 1 < len {
                        // Split `cur_c` at `i + 1` -> `rc` (len <= CAP - 1), prepend `suf_id` at 0.
                        let rc = self.split_chunk_at::<STATS>(cur_c, i + 1, st);
                        let rc_len = self.chunks[rc as usize].len as usize;
                        for j in (0..rc_len).rev() {
                            let moved = self.chunks[rc as usize].segs[j];
                            self.chunks[rc as usize].segs[j + 1] = moved;
                            self.segs[moved as usize].pos = (j + 1) as u8;
                        }
                        self.chunks[rc as usize].segs[0] = suf_id;
                        self.chunks[rc as usize].len = (rc_len + 1) as u8;
                        self.chunks[rc as usize].width += suf_w;
                        self.chunks[rc as usize].band_count += suf_cnt;
                        self.segs[suf_id as usize].chunk = rc;
                        self.segs[suf_id as usize].pos = 0;
                        rc
                    } else {
                        // Create a 1-seg chunk `[suf_id]` right after `cur_c` inheriting `cur_c.tag`.
                        if STATS {
                            st.chunk_splits += 1;
                        }
                        let rc = self.chunks.len() as u32;
                        let mut segs_arr = [0u32; CAP];
                        segs_arr[0] = suf_id;
                        let old_next = self.chunks[cur_c as usize].next;
                        let ctag = self.chunks[cur_c as usize].tag;
                        self.chunks[cur_c as usize].next = rc;
                        self.chunks.push(Chunk {
                            segs: segs_arr,
                            len: 1,
                            width: suf_w,
                            band_count: suf_cnt,
                            tag: ctag,
                            prev: cur_c,
                            next: old_next,
                        });
                        if old_next != NONE {
                            self.chunks[old_next as usize].prev = rc;
                        } else {
                            self.tail_chunk = rc;
                        }
                        self.segs[suf_id as usize].chunk = rc;
                        self.segs[suf_id as usize].pos = 0;
                        rc
                    };

                    let pt = self.chunks[part_c as usize].tag;
                    let nt = compose_tag::<LEFT, STATS>(dag, w_win, pt, &mut st.dag);
                    self.chunks[part_c as usize].tag = nt;
                    if first_c == NONE {
                        last_c = part_c;
                    }
                    first_c = part_c;
                } else if k < len {
                    let part_c = if k == 0 {
                        cur_c
                    } else {
                        self.split_chunk_at::<STATS>(cur_c, k, st)
                    };
                    let pt = self.chunks[part_c as usize].tag;
                    let nt = compose_tag::<LEFT, STATS>(dag, w_win, pt, &mut st.dag);
                    self.chunks[part_c as usize].tag = nt;
                    if first_c == NONE {
                        last_c = part_c;
                    }
                    first_c = part_c;
                }
                break;
            }
        }

        debug_assert_ne!(first_c, NONE);
        self.splice_chunks_after_seg::<STATS>(first_c, last_c, anchor_seg, st);
        (rem, cuts)
    }
}

pub struct SummaryEngine<const CAP: usize> {
    top: ChunkOrder<false, CAP>,
    bot: ChunkOrder<true, CAP>,
    t_to_b: Vec<u32>,
    b_to_t: Vec<u32>,
    base_word: Vec<u64>,
    pub dag: WordDag,
    marked_t: u32,
    marked_st: u32,
    marked_sb: u32,
    tmp_top_w: Vec<u32>,
    tmp_bot_w: Vec<u32>,
}

impl<const CAP: usize> Default for SummaryEngine<CAP> {
    fn default() -> Self {
        Self {
            top: ChunkOrder::default(),
            bot: ChunkOrder::default(),
            t_to_b: Vec::new(),
            b_to_t: Vec::new(),
            base_word: Vec::new(),
            dag: WordDag::default(),
            marked_t: 0,
            marked_st: 0,
            marked_sb: 0,
            tmp_top_w: Vec::new(),
            tmp_bot_w: Vec::new(),
        }
    }
}

impl<const CAP: usize> SummaryEngine<CAP> {
    pub fn init(&mut self, recs: &[u16], n: usize, p: u32) {
        let mut cnt = [0u32; 257];
        let mut prev = 256usize;
        let mut row = 0u32;
        let mut start = 0u32;
        let mut at = 0usize;
        let mut at_start = 0u32;
        for (i, &rec) in recs.iter().enumerate() {
            let c = (rec >> 8) as usize;
            let len = (rec & 0xFF) as u32;
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                at = i;
                at_start = start;
            }
            row += len;
        }
        debug_assert_eq!(row as usize, n);
        let cz = (recs[at] >> 8) as usize;
        let mut ia = at;
        let mut ib = at + 1;
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += u32::from(off > 0) + u32::from(total - off > 1);
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let r = cnt[256] as usize;

        self.tmp_top_w.clear();
        self.tmp_top_w.reserve(r);
        self.tmp_bot_w.clear();
        self.tmp_bot_w.resize(r, 0);
        self.t_to_b.clear();
        self.t_to_b.resize(r, 0);
        self.b_to_t.clear();
        self.b_to_t.resize(r, 0);
        self.base_word.clear();
        self.base_word.reserve(r);

        let mut marked_t = 0u32;
        let mut marked_b = 0u32;

        let nrec = recs.len();
        let mut i = 0;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    let t = self.tmp_top_w.len() as u32;
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    self.tmp_top_w.push(off);
                    self.tmp_bot_w[b as usize] = off;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(byte_word(cz as u8));
                }
                {
                    let t = self.tmp_top_w.len() as u32;
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    self.tmp_top_w.push(1);
                    self.tmp_bot_w[b as usize] = 1;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(marked_byte_word(cz as u8));
                    marked_t = t;
                    marked_b = b;
                }
                if total - off > 1 {
                    let rem_w = total - off - 1;
                    let t = self.tmp_top_w.len() as u32;
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    self.tmp_top_w.push(rem_w);
                    self.tmp_bot_w[b as usize] = rem_w;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(byte_word(cz as u8));
                }
                i = ib;
                continue;
            }
            let rec = recs[i];
            let c = (rec >> 8) as usize;
            let mut lam = (rec & 0xFF) as u32;
            i += 1;
            while i < nrec && (recs[i] >> 8) as usize == c {
                lam += (recs[i] & 0xFF) as u32;
                i += 1;
            }
            let t = self.tmp_top_w.len() as u32;
            let b = cnt[c];
            cnt[c] += 1;
            self.tmp_top_w.push(lam);
            self.tmp_bot_w[b as usize] = lam;
            self.t_to_b[t as usize] = b;
            self.b_to_t[b as usize] = t;
            self.base_word.push(byte_word(c as u8));
        }

        self.marked_t = marked_t;
        self.marked_st = self.top.reset_from_widths(&self.tmp_top_w, marked_t);
        self.marked_sb = self.bot.reset_from_widths(&self.tmp_bot_w, marked_b);
        self.dag.reset(r * 16, r * 2);
    }

    #[inline(always)]
    fn resolve_word<const STATS: bool>(
        &mut self,
        t: u32,
        st_id: u32,
        sb_id: u32,
        st: &mut SummaryStats,
    ) -> u64 {
        let ltag = self.bot.effective_tag::<STATS>(sb_id, &mut self.dag, st);
        let rtag = self.top.effective_tag::<STATS>(st_id, &mut self.dag, st);
        let base = self.base_word[t as usize];
        let lb = self.dag.join_opt::<STATS>(ltag, base, &mut st.dag);
        self.dag.join_opt::<STATS>(lb, rtag, &mut st.dag)
    }

    #[inline(always)]
    pub fn step_phase<const STATS: bool>(&mut self, st: &mut SummaryStats) -> Result<usize, u64> {
        let top_tail_sid = self.top.tail_seg();
        let bot_tail_sid = self.bot.tail_seg();
        let t_a = self.top.segs[top_tail_sid as usize].hi - 1;
        let b_b = self.bot.segs[bot_tail_sid as usize].hi - 1;
        let t_b = self.b_to_t[b_b as usize];

        if t_a == t_b {
            if t_a == self.marked_t {
                let root = self.resolve_word::<STATS>(t_a, top_tail_sid, bot_tail_sid, st);
                return Err(root);
            }
            if STATS {
                st.unmarked_closures += 1;
            }
            self.top.pop_tail_single();
            self.bot.pop_tail_single();
            return Ok(1);
        }

        let ra = self.top.tail_width();
        let rb = self.bot.tail_width();

        if ra == rb {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.tie_cuts += 1;
            }
            let st_a = self.top.isolate_tail::<STATS>(st);
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let b_a = self.t_to_b[t_a as usize];
            let sb_a = self.bot.isolate::<STATS>(b_a, st);
            let st_b = self.top.isolate::<STATS>(t_b, st);

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.top.pop_tail_single();
            self.bot.pop_tail_single();

            self.t_to_b[t_b as usize] = b_a;
            self.b_to_t[b_a as usize] = t_b;
            self.base_word[t_b as usize] = cw;
            self.top.clear_single_tag::<STATS>(st_b, &mut self.dag, st);
            self.top.set_single_width(st_b, ra);
            self.bot.clear_single_tag::<STATS>(sb_a, &mut self.dag, st);
            self.bot.set_single_width(sb_a, ra);
            if t_a == self.marked_t || t_b == self.marked_t {
                self.marked_t = t_b;
                self.marked_st = st_b;
                self.marked_sb = sb_a;
            }
            return Ok(1);
        }

        if t_a == self.marked_t {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
            }
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top.isolate::<STATS>(t_b, st);
            let st_a = self.marked_st;
            let sb_a = self.marked_sb;

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.base_word[t_a as usize] = cw;
            self.top.clear_single_tag::<STATS>(st_a, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_a, &mut self.dag, st);
            self.base_word[t_b as usize] = w_b;
            self.top.clear_single_tag::<STATS>(st_b, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_b, &mut self.dag, st);

            self.top.splice_marked_tail_after::<STATS>(st_a, st_b, st);
            let new_rb = rb - 1;
            self.bot.set_single_width(sb_b, new_rb);
            self.top.set_single_width(st_b, new_rb);
            return Ok(1);
        }

        if t_b == self.marked_t {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
            }
            let st_a = self.top.isolate_tail::<STATS>(st);
            let b_a = self.t_to_b[t_a as usize];
            let sb_a = self.bot.isolate::<STATS>(b_a, st);
            let st_b = self.marked_st;
            let sb_b = self.marked_sb;

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.base_word[t_b as usize] = cw;
            self.top.clear_single_tag::<STATS>(st_b, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_b, &mut self.dag, st);
            self.base_word[t_a as usize] = w_a;
            self.top.clear_single_tag::<STATS>(st_a, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_a, &mut self.dag, st);

            self.bot.splice_marked_tail_after::<STATS>(sb_b, sb_a, st);
            let new_ra = ra - 1;
            self.top.set_single_width(st_a, new_ra);
            self.bot.set_single_width(sb_a, new_ra);
            return Ok(1);
        }

        if ra > rb {
            let st_a = self.top.isolate_tail::<STATS>(st);
            let b_a = self.t_to_b[t_a as usize];
            let sb_a = self.bot.isolate::<STATS>(b_a, st);
            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            self.base_word[t_a as usize] = w_a;
            self.top.clear_single_tag::<STATS>(st_a, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_a, &mut self.dag, st);

            let (rem, cuts) = self.bot.run_one_turn_phase::<STATS>(
                ra,
                sb_a,
                self.marked_sb,
                w_a,
                &mut self.dag,
                st,
            );
            self.top.set_single_width(st_a, rem);
            self.bot.set_single_width(sb_a, rem);
            if STATS {
                st.scalar_cuts += cuts as u64;
                st.phases_total += 1;
                st.strict_phases += 1;
            }
            Ok(cuts)
        } else {
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top.isolate::<STATS>(t_b, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            self.base_word[t_b as usize] = w_b;
            self.top.clear_single_tag::<STATS>(st_b, &mut self.dag, st);
            self.bot.clear_single_tag::<STATS>(sb_b, &mut self.dag, st);

            let (rem, cuts) = self.top.run_one_turn_phase::<STATS>(
                rb,
                st_b,
                self.marked_st,
                w_b,
                &mut self.dag,
                st,
            );
            self.bot.set_single_width(sb_b, rem);
            self.top.set_single_width(st_b, rem);
            if STATS {
                st.scalar_cuts += cuts as u64;
                st.phases_total += 1;
                st.strict_phases += 1;
            }
            Ok(cuts)
        }
    }

    #[inline(never)]
    pub fn induce<const STATS: bool>(&mut self, st: &mut SummaryStats) -> u64 {
        loop {
            match self.step_phase::<STATS>(st) {
                Ok(_) => {}
                Err(root) => {
                    if STATS {
                        st.chunks_created += (self.top.chunks.len() + self.bot.chunks.len()) as u64;
                        st.segs_created += (self.top.segs.len() + self.bot.segs.len()) as u64;
                    }
                    return root;
                }
            }
        }
    }

    pub fn snapshot(&self) -> GeometrySnapshot {
        let mut dummy = SummaryStats::default();
        let mut top_out = Vec::new();
        let mut cid = self.top.head_chunk;
        while cid != NONE {
            let c = self.top.chunks[cid as usize];
            for i in 0..c.len as usize {
                let s = self.top.segs[c.segs[i] as usize];
                for t in s.lo..s.hi {
                    let b = self.t_to_b[t as usize];
                    let sb_id = self.bot.split_idx.find::<false>(b, &mut dummy);
                    let sb = self.bot.segs[sb_id as usize];
                    let bc_tag = self.bot.chunks[sb.chunk as usize].tag;
                    let mut w = Vec::new();
                    self.dag.expand_word(bc_tag, &mut w);
                    self.dag.expand_word(sb.tag, &mut w);
                    self.dag.expand_word(self.base_word[t as usize], &mut w);
                    self.dag.expand_word(s.tag, &mut w);
                    self.dag.expand_word(c.tag, &mut w);
                    let width = if s.is_single() { s.width } else { self.top.lam0(t) };
                    top_out.push(BandSnapshot {
                        width,
                        marked: t == self.marked_t,
                        word: w,
                    });
                }
            }
            cid = c.next;
        }
        let mut bot_out = Vec::new();
        let mut cid = self.bot.head_chunk;
        while cid != NONE {
            let c = self.bot.chunks[cid as usize];
            for i in 0..c.len as usize {
                let s = self.bot.segs[c.segs[i] as usize];
                for b in s.lo..s.hi {
                    let t = self.b_to_t[b as usize];
                    let st_id = self.top.split_idx.find::<false>(t, &mut dummy);
                    let st_s = self.top.segs[st_id as usize];
                    let tc_tag = self.top.chunks[st_s.chunk as usize].tag;
                    let mut w = Vec::new();
                    self.dag.expand_word(c.tag, &mut w);
                    self.dag.expand_word(s.tag, &mut w);
                    self.dag.expand_word(self.base_word[t as usize], &mut w);
                    self.dag.expand_word(st_s.tag, &mut w);
                    self.dag.expand_word(tc_tag, &mut w);
                    let width = if s.is_single() { s.width } else { self.bot.lam0(b) };
                    bot_out.push(BandSnapshot {
                        width,
                        marked: t == self.marked_t,
                        word: w,
                    });
                }
            }
            cid = c.next;
        }
        GeometrySnapshot {
            top: top_out,
            bot: bot_out,
        }
    }

    pub fn peak_bytes(&self) -> usize {
        self.top.pref.capacity() * 4
            + self.bot.pref.capacity() * 4
            + (self.top.segs.capacity() + self.bot.segs.capacity()) * std::mem::size_of::<Seg>()
            + (self.top.chunks.capacity() + self.bot.chunks.capacity())
                * std::mem::size_of::<Chunk<CAP>>()
            + (self.top.split_idx.bits.capacity() + self.bot.split_idx.bits.capacity()) * 8
            + (self.top.split_idx.lvl1.capacity() + self.bot.split_idx.lvl1.capacity()) * 8
            + (self.top.split_idx.seg_at.capacity() + self.bot.split_idx.seg_at.capacity()) * 4
            + (self.t_to_b.capacity() + self.b_to_t.capacity()) * 4
            + self.base_word.capacity() * 8
            + self.dag.arena.capacity()
            + self.dag.rules.capacity() * 16
    }
}
