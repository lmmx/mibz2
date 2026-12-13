#![forbid(unsafe_code)]

//! Arm B: Tree-free Static-Width Refining-Segment one-turn winner-phase engine.
//!
//! Exploits the Static-Width Refining-Segment Invariant:
//! - Every band that has never won a strict cut, tied, or self-closed retains its initial width.
//! - Multi-band segments are contiguous intervals `[lo, hi)` of initial indices with exact width
//!   `pref[hi] - pref[lo]` on an immutable prefix-sum array; boundary lookup inside a multi-band
//!   segment uses O(log k) backward galloping search on `pref`.
//! - Opposite-order segment lookup uses a monotone 2-level split-point bitset (bits only set,
//!   never cleared; zero tree parent-pointer climbs).
//! - Whole-segment suffix splicing is O(1) in a doubly-linked segment list.
//! - Shared winner words attach once per spliced segment as two-sided tags (`left_tag` on bottom
//!   segments, `right_tag` on top segments); a band's word is resolved only when it wins, ties,
//!   participates in a marked cut, or self-closes—never when it loses.

use crate::scalar::{BandSnapshot, GeometrySnapshot};
use crate::word_dag::{
    byte_word, marked_byte_word, DagStats, WordDag, WriterStats, EMPTY_TAG,
};

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default)]
pub struct PhaseStats {
    pub scalar_cuts: u64,          // total elementary cuts executed (must equal Cells)
    pub phases_total: u64,         // strict phases (k >= 1) + ties + marked cuts
    pub strict_phases: u64,        // unmarked strict phases (k >= 1)
    pub multi_cut_phases: u64,     // unmarked strict phases with k >= 2
    pub long_phases_64: u64,       // unmarked strict phases with k >= 64
    pub tie_cuts: u64,
    pub marked_cuts: u64,
    pub unmarked_closures: u64,
    // Locator accounting
    pub seg_hops_total: u64,       // total segments examined in phase boundary walks
    pub seg_absorbed_whole: u64,   // whole segments absorbed in O(1)
    pub seg_absorbed_multi: u64,   // whole multi-band segments absorbed in O(1)
    pub seg_absorbed_single: u64,  // singleton segments absorbed
    pub bands_in_multi_whole: u64, // bands absorbed via whole multi-band segments (0 per-band reads!)
    pub bands_in_multi_split: u64, // bands absorbed via galloping split inside a multi-band segment
    pub bands_in_single: u64,      // bands absorbed as singletons
    pub gallop_searches: u64,      // number of galloping/binary boundary lookups
    pub gallop_probes: u64,        // number of `pref` reads inside galloping + binary search
    pub seg_splits: u64,           // total segment splits (isolation + boundary split)
    pub bitset_lookups: u64,       // total opposite-order bitset predecessor lookups
    pub bitset_l0_hits: u64,       // lookups resolved in a single L0 u64 word
    pub bitset_l1_fallbacks: u64,  // lookups requiring L1 summary scan
    pub phases_multi_seg: u64,     // strict phases touching > 1 segment
    pub max_segs_in_phase: u64,    // worst-case segment hops in a single phase
    pub segs_created: u64,         // total segment nodes allocated (top + bot)
    // Shared update / tag accounting
    pub winner_resolutions: u64,   // times a winner band's word was resolved (once per phase!)
    pub nonwinner_resolutions: u64,// tie + marked + final-closure resolutions
    pub tag_attaches_empty: u64,   // O(1) tag store onto EMPTY segment (0 rules)
    pub tag_compositions: u64,     // tag concat onto non-EMPTY segment (1 rule shared by segment)
    pub tag_compositions_multi: u64, // tag concat onto multi-band segment (true multi-band sharing!)
    pub bands_reabsorbed_multi: u64, // total bands inside multi-band segments getting a composed tag
    pub tag_cache_hits: u64,       // consecutive segments in same phase sharing same composed tag
    pub dag: DagStats,
    pub writer: WriterStats,
}

#[derive(Clone, Copy)]
struct Seg {
    lo: u32,
    hi: u32,
    width: u32,
    prev: u32,
    next: u32,
    tag: u64,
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

/// Monotone 2-level split-point bitset mapping any live initial index `pos` to its containing `SegId`.
/// Bits are only ever set (at initial starts and split points), never cleared.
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
    fn find<const STATS: bool>(&self, pos: u32, st: &mut PhaseStats) -> u32 {
        if STATS {
            st.bitset_lookups += 1;
        }
        let p = pos as usize;
        let w = p >> 6;
        let mask = u64::MAX >> (63 - (p & 63));
        let cur = self.bits[w] & mask;
        let start = if cur != 0 {
            if STATS {
                st.bitset_l0_hits += 1;
            }
            (w << 6) | (63 - cur.leading_zeros() as usize)
        } else {
            if STATS {
                st.bitset_l1_fallbacks += 1;
            }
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

#[derive(Default)]
struct OrderSide {
    pref: Vec<u32>,
    segs: Vec<Seg>,
    head: u32,
    tail: u32,
    split_idx: SplitIndex,
}

impl OrderSide {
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
        self.split_idx.reset(r);
        self.head = NONE;
        self.tail = NONE;

        let mut push_seg = |lo: u32, hi: u32| -> u32 {
            let id = self.segs.len() as u32;
            let width = self.pref[hi as usize] - self.pref[lo as usize];
            let prev = self.tail;
            self.segs.push(Seg {
                lo,
                hi,
                width,
                prev,
                next: NONE,
                tag: EMPTY_TAG,
            });
            if prev != NONE {
                self.segs[prev as usize].next = id;
            } else {
                self.head = id;
            }
            self.tail = id;
            self.split_idx.set(lo, id);
            id
        };

        if marked_pos > 0 {
            push_seg(0, marked_pos);
        }
        let marked_id = push_seg(marked_pos, marked_pos + 1);
        if marked_pos + 1 < r as u32 {
            push_seg(marked_pos + 1, r as u32);
        }
        marked_id
    }

    #[inline(always)]
    fn lam0(&self, idx: u32) -> u32 {
        self.pref[idx as usize + 1] - self.pref[idx as usize]
    }

    #[inline(always)]
    fn tail_width(&self) -> u32 {
        let s = &self.segs[self.tail as usize];
        if s.is_single() {
            s.width
        } else {
            self.lam0(s.hi - 1)
        }
    }

    #[inline(always)]
    fn push_seg_after(&mut self, after: u32, lo: u32, hi: u32, tag: u64) -> u32 {
        let id = self.segs.len() as u32;
        let width = self.pref[hi as usize] - self.pref[lo as usize];
        let old_next = self.segs[after as usize].next;
        self.segs.push(Seg {
            lo,
            hi,
            width,
            prev: after,
            next: old_next,
            tag,
        });
        self.segs[after as usize].next = id;
        if old_next != NONE {
            self.segs[old_next as usize].prev = id;
        } else {
            self.tail = id;
        }
        self.split_idx.set(lo, id);
        id
    }

    /// Isolate rightmost element `hi - 1` of `self.tail` as a singleton without bitset lookup.
    #[inline(always)]
    fn isolate_tail<const STATS: bool>(&mut self, st: &mut PhaseStats) -> u32 {
        let tid = self.tail;
        let s = self.segs[tid as usize];
        if s.hi - s.lo == 1 {
            return tid;
        }
        if STATS {
            st.seg_splits += 1;
        }
        let mid = s.hi - 1;
        self.segs[tid as usize].hi = mid;
        self.segs[tid as usize].width = self.pref[mid as usize] - self.pref[s.lo as usize];
        self.push_seg_after(tid, mid, s.hi, s.tag)
    }

    /// Isolate `pos` into its own singleton segment, returning its `SegId`.
    #[inline(always)]
    fn isolate<const STATS: bool>(&mut self, pos: u32, st: &mut PhaseStats) -> u32 {
        let id = self.split_idx.find::<STATS>(pos, st);
        let s = self.segs[id as usize];
        if s.hi - s.lo == 1 {
            return id;
        }
        if pos == s.lo {
            if STATS {
                st.seg_splits += 1;
            }
            self.segs[id as usize].hi = pos + 1;
            self.segs[id as usize].width = self.lam0(pos);
            self.push_seg_after(id, pos + 1, s.hi, s.tag);
            id
        } else if pos + 1 == s.hi {
            if STATS {
                st.seg_splits += 1;
            }
            self.segs[id as usize].hi = pos;
            self.segs[id as usize].width = self.pref[pos as usize] - self.pref[s.lo as usize];
            self.push_seg_after(id, pos, s.hi, s.tag)
        } else {
            if STATS {
                st.seg_splits += 2;
            }
            self.segs[id as usize].hi = pos;
            self.segs[id as usize].width = self.pref[pos as usize] - self.pref[s.lo as usize];
            let mid_id = self.push_seg_after(id, pos, pos + 1, s.tag);
            self.push_seg_after(mid_id, pos + 1, s.hi, s.tag);
            mid_id
        }
    }

    /// Split multi-band segment `id = [lo, hi)` at `split` (`lo < split < hi`), returning `[split, hi)`.
    #[inline(always)]
    fn split_suffix<const STATS: bool>(&mut self, id: u32, split: u32, st: &mut PhaseStats) -> u32 {
        if STATS {
            st.seg_splits += 1;
        }
        let s = self.segs[id as usize];
        debug_assert!(s.lo < split && split < s.hi);
        self.segs[id as usize].hi = split;
        self.segs[id as usize].width = self.pref[split as usize] - self.pref[s.lo as usize];
        self.push_seg_after(id, split, s.hi, s.tag)
    }

    /// Remove the rightmost single element from `self.tail`.
    #[inline(always)]
    fn pop_tail_single(&mut self) {
        let tid = self.tail;
        let s = self.segs[tid as usize];
        if s.hi - s.lo == 1 {
            let prev = s.prev;
            self.tail = prev;
            if prev != NONE {
                self.segs[prev as usize].next = NONE;
            } else {
                self.head = NONE;
            }
        } else {
            let new_hi = s.hi - 1;
            self.segs[tid as usize].hi = new_hi;
            self.segs[tid as usize].width = self.pref[new_hi as usize] - self.pref[s.lo as usize];
            self.split_idx.set(new_hi, NONE);
        }
    }

    /// Splice contiguous tail chain `[first ..= last]` (`last == self.tail`) immediately after `anchor`.
    #[inline(always)]
    fn splice_suffix_after(&mut self, first: u32, last: u32, anchor: u32) {
        debug_assert_eq!(last, self.tail);
        let before = self.segs[first as usize].prev;
        if before == anchor {
            // Full-rotation boundary: suffix already sits immediately after `anchor`.
            return;
        }
        debug_assert_ne!(before, NONE);
        self.segs[before as usize].next = NONE;
        self.tail = before;

        let after = self.segs[anchor as usize].next;
        debug_assert_ne!(after, NONE);
        self.segs[anchor as usize].next = first;
        self.segs[first as usize].prev = anchor;
        self.segs[last as usize].next = after;
        self.segs[after as usize].prev = last;
    }

    /// Backward galloping + binary search inside `[lo, hi)` for smallest `split` in `(lo, hi)`
    /// such that `pref[hi] - pref[split] < rem` (equivalently `pref[split] > pref[hi] - rem`).
    /// Precondition: `pref[hi] - pref[lo] >= rem` and `pref[hi] - pref[hi - 1] < rem`.
    #[inline(always)]
    fn gallop_split<const STATS: bool>(&self, lo: u32, hi: u32, rem: u32, st: &mut PhaseStats) -> u32 {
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
}

#[derive(Default)]
pub struct RefiningEngine {
    top: OrderSide,
    bot: OrderSide,
    t_to_b: Vec<u32>,
    b_to_t: Vec<u32>,
    base_word: Vec<u64>,
    pub dag: WordDag,
    marked_t: u32,
    marked_st: u32,
    marked_sb: u32,
    n: usize,
    // Reusable scratch for init
    tmp_top_w: Vec<u32>,
    tmp_bot_w: Vec<u32>,
    tmp_bytes: Vec<u8>,
}

impl RefiningEngine {
    /// Initialise from run records `recs` (`n` rows, primary row `p`), matching `Cells::slots`.
    pub fn init(&mut self, recs: &[u16], n: usize, p: u32) {
        self.n = n;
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
        self.tmp_bytes.clear();
        self.tmp_bytes.reserve(r);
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
                    self.tmp_bytes.push(cz as u8);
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
                    self.tmp_bytes.push(cz as u8);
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
                    self.tmp_bytes.push(cz as u8);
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
            self.tmp_bytes.push(c as u8);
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
    fn resolve_word<const STATS: bool>(&mut self, t: u32, st_id: u32, sb_id: u32, st: &mut PhaseStats) -> u64 {
        let ltag = self.bot.segs[sb_id as usize].tag;
        let rtag = self.top.segs[st_id as usize].tag;
        let base = self.base_word[t as usize];
        let lb = self.dag.join_opt::<STATS>(ltag, base, &mut st.dag);
        self.dag.join_opt::<STATS>(lb, rtag, &mut st.dag)
    }

    /// Execute one phase (either an unmarked closure, a tie, a marked cut, or a full one-turn strict phase).
    /// Returns `Ok(steps_taken)` if induction continues, or `Err(root_word)` when the marked band closes.
    #[inline(always)]
    pub fn step_phase<const STATS: bool>(&mut self, st: &mut PhaseStats) -> Result<usize, u64> {
        let t_a = self.top.segs[self.top.tail as usize].hi - 1;
        let b_b = self.bot.segs[self.bot.tail as usize].hi - 1;
        let t_b = self.b_to_t[b_b as usize];

        // 1. Self-closure
        if t_a == t_b {
            if t_a == self.marked_t {
                if STATS {
                    st.nonwinner_resolutions += 1;
                }
                let root = self.resolve_word::<STATS>(t_a, self.top.tail, self.bot.tail, st);
                return Err(root);
            }
            if STATS {
                st.unmarked_closures += 1;
            }
            self.top.pop_tail_single();
            self.bot.pop_tail_single();
            return Ok(1); // 1 scalar action (closure)
        }

        let ra = self.top.tail_width();
        let rb = self.bot.tail_width();

        // 2. Tie (`ra == rb`, marked or unmarked)
        if ra == rb {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.tie_cuts += 1;
                st.nonwinner_resolutions += 2;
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
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.top.segs[st_b as usize].width = ra;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].width = ra;
            if t_a == self.marked_t || t_b == self.marked_t {
                self.marked_t = t_b;
                self.marked_st = st_b;
                self.marked_sb = sb_a;
            }
            return Ok(1);
        }

        // 3. Marked strict cut (either A or B is marked -> width 1, so the unmarked side strictly wins)
        if t_a == self.marked_t {
            // A is marked (ra == 1 < rb), B wins
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
                st.nonwinner_resolutions += 2;
            }
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top.isolate::<STATS>(t_b, st);
            let st_a = self.marked_st;
            let sb_a = self.marked_sb;

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.base_word[t_a as usize] = cw;
            self.top.segs[st_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;
            // Cache resolved winner word on B too
            self.base_word[t_b as usize] = w_b;
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_b as usize].tag = EMPTY_TAG;

            self.top.splice_suffix_after(st_a, st_a, st_b);
            let new_rb = rb - 1;
            self.bot.segs[sb_b as usize].width = new_rb;
            self.top.segs[st_b as usize].width = new_rb;
            return Ok(1);
        }
        if t_b == self.marked_t {
            // B is marked (rb == 1 < ra), A wins
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
                st.nonwinner_resolutions += 2;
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
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_b as usize].tag = EMPTY_TAG;
            // Cache resolved winner word on A too
            self.base_word[t_a as usize] = w_a;
            self.top.segs[st_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;

            self.bot.splice_suffix_after(sb_b, sb_b, sb_a);
            let new_ra = ra - 1;
            self.top.segs[st_a as usize].width = new_ra;
            self.bot.segs[sb_a as usize].width = new_ra;
            return Ok(1);
        }

        // 4. Unmarked strict one-turn winner phase!
        if ra > rb {
            // Top winner A absorbs a contiguous suffix of Bottom segments.
            let st_a = self.top.isolate_tail::<STATS>(st);
            let b_a = self.t_to_b[t_a as usize];
            let sb_a = self.bot.isolate::<STATS>(b_a, st);
            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            self.base_word[t_a as usize] = w_a;
            self.top.segs[st_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;
            if STATS {
                st.winner_resolutions += 1;
                st.phases_total += 1;
                st.strict_phases += 1;
            }

            let mut rem = ra;
            let mut cur = self.bot.tail;
            let mut first_eaten = NONE;
            let mut last_eaten = cur;
            let mut cuts_in_phase = 0usize;
            let mut segs_touched = 0u64;
            let mut cache_old_tag = EMPTY_TAG;
            let mut cache_new_tag = EMPTY_TAG;

            while cur != NONE {
                if cur == sb_a || cur == self.marked_sb {
                    break;
                }
                let s = self.bot.segs[cur as usize];
                if s.width < rem {
                    rem -= s.width;
                    let cnt = s.count();
                    cuts_in_phase += cnt as usize;
                    segs_touched += 1;
                    if STATS {
                        st.seg_hops_total += 1;
                        st.seg_absorbed_whole += 1;
                        if cnt > 1 {
                            st.seg_absorbed_multi += 1;
                            st.bands_in_multi_whole += cnt as u64;
                        } else {
                            st.seg_absorbed_single += 1;
                            st.bands_in_single += 1;
                        }
                    }
                    // Prepend w_a onto s.tag
                    let new_tag = if s.tag == EMPTY_TAG {
                        if STATS {
                            st.tag_attaches_empty += 1;
                        }
                        w_a
                    } else if s.tag == cache_old_tag {
                        if STATS {
                            st.tag_cache_hits += 1;
                        }
                        cache_new_tag
                    } else {
                        let nt = self.dag.join::<STATS>(w_a, s.tag, &mut st.dag);
                        cache_old_tag = s.tag;
                        cache_new_tag = nt;
                        if STATS {
                            st.tag_compositions += 1;
                            if cnt > 1 {
                                st.tag_compositions_multi += 1;
                                st.bands_reabsorbed_multi += cnt as u64;
                            }
                        }
                        nt
                    };
                    self.bot.segs[cur as usize].tag = new_tag;
                    first_eaten = cur;
                    cur = s.prev;
                } else {
                    if s.is_single() || self.bot.lam0(s.hi - 1) >= rem {
                        break;
                    }
                    let split = self.bot.gallop_split::<STATS>(s.lo, s.hi, rem, st);
                    let suf_id = self.bot.split_suffix::<STATS>(cur, split, st);
                    let suf = self.bot.segs[suf_id as usize];
                    rem -= suf.width;
                    let cnt = suf.count();
                    cuts_in_phase += cnt as usize;
                    segs_touched += 1;
                    if STATS {
                        st.seg_hops_total += 1;
                        st.bands_in_multi_split += cnt as u64;
                    }
                    let new_tag = if suf.tag == EMPTY_TAG {
                        if STATS {
                            st.tag_attaches_empty += 1;
                        }
                        w_a
                    } else if suf.tag == cache_old_tag {
                        if STATS {
                            st.tag_cache_hits += 1;
                        }
                        cache_new_tag
                    } else {
                        let nt = self.dag.join::<STATS>(w_a, suf.tag, &mut st.dag);
                        if STATS {
                            st.tag_compositions += 1;
                            if cnt > 1 {
                                st.tag_compositions_multi += 1;
                                st.bands_reabsorbed_multi += cnt as u64;
                            }
                        }
                        nt
                    };
                    self.bot.segs[suf_id as usize].tag = new_tag;
                    if first_eaten == NONE {
                        last_eaten = suf_id;
                    }
                    first_eaten = suf_id;
                    break;
                }
            }

            debug_assert_ne!(first_eaten, NONE);
            self.bot.splice_suffix_after(first_eaten, last_eaten, sb_a);
            self.top.segs[st_a as usize].width = rem;
            self.bot.segs[sb_a as usize].width = rem;
            if STATS {
                st.scalar_cuts += cuts_in_phase as u64;
                if cuts_in_phase >= 2 {
                    st.multi_cut_phases += 1;
                }
                if cuts_in_phase >= 64 {
                    st.long_phases_64 += 1;
                }
                if segs_touched > 1 {
                    st.phases_multi_seg += 1;
                }
                if segs_touched > st.max_segs_in_phase {
                    st.max_segs_in_phase = segs_touched;
                }
            }
            Ok(cuts_in_phase)
        } else {
            // Bottom winner B absorbs a contiguous suffix of Top segments.
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top.isolate::<STATS>(t_b, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            self.base_word[t_b as usize] = w_b;
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_b as usize].tag = EMPTY_TAG;
            if STATS {
                st.winner_resolutions += 1;
                st.phases_total += 1;
                st.strict_phases += 1;
            }

            let mut rem = rb;
            let mut cur = self.top.tail;
            let mut first_eaten = NONE;
            let mut last_eaten = cur;
            let mut cuts_in_phase = 0usize;
            let mut segs_touched = 0u64;
            let mut cache_old_tag = EMPTY_TAG;
            let mut cache_new_tag = EMPTY_TAG;

            while cur != NONE {
                if cur == st_b || cur == self.marked_st {
                    break;
                }
                let s = self.top.segs[cur as usize];
                if s.width < rem {
                    rem -= s.width;
                    let cnt = s.count();
                    cuts_in_phase += cnt as usize;
                    segs_touched += 1;
                    if STATS {
                        st.seg_hops_total += 1;
                        st.seg_absorbed_whole += 1;
                        if cnt > 1 {
                            st.seg_absorbed_multi += 1;
                            st.bands_in_multi_whole += cnt as u64;
                        } else {
                            st.seg_absorbed_single += 1;
                            st.bands_in_single += 1;
                        }
                    }
                    // Append w_b onto s.tag
                    let new_tag = if s.tag == EMPTY_TAG {
                        if STATS {
                            st.tag_attaches_empty += 1;
                        }
                        w_b
                    } else if s.tag == cache_old_tag {
                        if STATS {
                            st.tag_cache_hits += 1;
                        }
                        cache_new_tag
                    } else {
                        let nt = self.dag.join::<STATS>(s.tag, w_b, &mut st.dag);
                        cache_old_tag = s.tag;
                        cache_new_tag = nt;
                        if STATS {
                            st.tag_compositions += 1;
                            if cnt > 1 {
                                st.tag_compositions_multi += 1;
                                st.bands_reabsorbed_multi += cnt as u64;
                            }
                        }
                        nt
                    };
                    self.top.segs[cur as usize].tag = new_tag;
                    first_eaten = cur;
                    cur = s.prev;
                } else {
                    if s.is_single() || self.top.lam0(s.hi - 1) >= rem {
                        break;
                    }
                    let split = self.top.gallop_split::<STATS>(s.lo, s.hi, rem, st);
                    let suf_id = self.top.split_suffix::<STATS>(cur, split, st);
                    let suf = self.top.segs[suf_id as usize];
                    rem -= suf.width;
                    let cnt = suf.count();
                    cuts_in_phase += cnt as usize;
                    segs_touched += 1;
                    if STATS {
                        st.seg_hops_total += 1;
                        st.bands_in_multi_split += cnt as u64;
                    }
                    let new_tag = if suf.tag == EMPTY_TAG {
                        if STATS {
                            st.tag_attaches_empty += 1;
                        }
                        w_b
                    } else if suf.tag == cache_old_tag {
                        if STATS {
                            st.tag_cache_hits += 1;
                        }
                        cache_new_tag
                    } else {
                        let nt = self.dag.join::<STATS>(suf.tag, w_b, &mut st.dag);
                        if STATS {
                            st.tag_compositions += 1;
                            if cnt > 1 {
                                st.tag_compositions_multi += 1;
                                st.bands_reabsorbed_multi += cnt as u64;
                            }
                        }
                        nt
                    };
                    self.top.segs[suf_id as usize].tag = new_tag;
                    if first_eaten == NONE {
                        last_eaten = suf_id;
                    }
                    first_eaten = suf_id;
                    break;
                }
            }

            debug_assert_ne!(first_eaten, NONE);
            self.top.splice_suffix_after(first_eaten, last_eaten, st_b);
            self.bot.segs[sb_b as usize].width = rem;
            self.top.segs[st_b as usize].width = rem;
            if STATS {
                st.scalar_cuts += cuts_in_phase as u64;
                if cuts_in_phase >= 2 {
                    st.multi_cut_phases += 1;
                }
                if cuts_in_phase >= 64 {
                    st.long_phases_64 += 1;
                }
                if segs_touched > 1 {
                    st.phases_multi_seg += 1;
                }
                if segs_touched > st.max_segs_in_phase {
                    st.max_segs_in_phase = segs_touched;
                }
            }
            Ok(cuts_in_phase)
        }
    }

    #[inline(never)]
    pub fn induce<const STATS: bool>(&mut self, st: &mut PhaseStats) -> u64 {
        loop {
            match self.step_phase::<STATS>(st) {
                Ok(_) => {}
                Err(root) => {
                    if STATS {
                        st.segs_created += (self.top.segs.len() + self.bot.segs.len()) as u64;
                    }
                    return root;
                }
            }
        }
    }

    /// Snapshot full current band order, widths, marks, and decoded spellings (for exact step-by-step geometry check).
    pub fn snapshot(&self) -> GeometrySnapshot {
        let mut dummy = PhaseStats::default();
        let mut top_out = Vec::new();
        let mut cur = self.top.head;
        while cur != NONE {
            let s = self.top.segs[cur as usize];
            for t in s.lo..s.hi {
                let b = self.t_to_b[t as usize];
                let sb_id = self.bot.split_idx.find::<false>(b, &mut dummy);
                let ltag = self.bot.segs[sb_id as usize].tag;
                let rtag = s.tag;
                let base = self.base_word[t as usize];
                let mut w = Vec::new();
                self.dag.expand_word(ltag, &mut w);
                self.dag.expand_word(base, &mut w);
                self.dag.expand_word(rtag, &mut w);
                let width = if s.is_single() { s.width } else { self.top.lam0(t) };
                top_out.push(BandSnapshot {
                    width,
                    marked: t == self.marked_t,
                    word: w,
                });
            }
            cur = s.next;
        }
        let mut bot_out = Vec::new();
        let mut cur = self.bot.head;
        while cur != NONE {
            let s = self.bot.segs[cur as usize];
            for b in s.lo..s.hi {
                let t = self.b_to_t[b as usize];
                let st_id = self.top.split_idx.find::<false>(t, &mut dummy);
                let ltag = s.tag;
                let rtag = self.top.segs[st_id as usize].tag;
                let base = self.base_word[t as usize];
                let mut w = Vec::new();
                self.dag.expand_word(ltag, &mut w);
                self.dag.expand_word(base, &mut w);
                self.dag.expand_word(rtag, &mut w);
                let width = if s.is_single() { s.width } else { self.bot.lam0(b) };
                bot_out.push(BandSnapshot {
                    width,
                    marked: t == self.marked_t,
                    word: w,
                });
            }
            cur = s.next;
        }
        GeometrySnapshot {
            top: top_out,
            bot: bot_out,
        }
    }

    pub fn top_len_hint(&self) -> u64 {
        self.base_word.len() as u64
    }

    pub fn peak_bytes(&self) -> usize {
        self.top.pref.capacity() * 4
            + self.bot.pref.capacity() * 4
            + (self.top.segs.capacity() + self.bot.segs.capacity()) * std::mem::size_of::<Seg>()
            + (self.top.split_idx.bits.capacity() + self.bot.split_idx.bits.capacity()) * 8
            + (self.top.split_idx.lvl1.capacity() + self.bot.split_idx.lvl1.capacity()) * 8
            + (self.top.split_idx.seg_at.capacity() + self.bot.split_idx.seg_at.capacity()) * 4
            + (self.t_to_b.capacity() + self.b_to_t.capacity()) * 4
            + self.base_word.capacity() * 8
            + self.dag.arena.capacity()
            + self.dag.rules.capacity() * 16
    }
}
