#![forbid(unsafe_code)]

//! Arm B2 (`RefiningFast`): Cache-friendly, zero-alloc-tie Static-Width Refining-Segment engine.
//!
//! Same tree-free Static-Width Refining-Segment algorithm as Arm B (`refining.rs`), with four
//! exact systems refinements targeting the bottlenecks revealed by Arm B's census:
//! 1. Zero-alloc tail ties: read `tail.tag` directly and `pop_tail_single()` without isolating
//!    dying tail bands (`t_a`, `b_b`) on the 15.14 M ties (55.2% of all cuts).
//! 2. Opposite-order singleton caching (`other: u32`) packed into `Seg`'s 4 free padding bytes
//!    (`size_of::<Seg>() == 32` unchanged), eliminating `split_idx.find` + `t_to_b`/`b_to_t`
//!    whenever a singleton's partner is already isolated.
//! 3. Dead `SegId` free-list recycling (`free_head`) keeping `segs` pool compact in L2 cache.
//! 4. Single-pass `init` writing `pref` directly and skipping unreferenced `seg_at` zero-fill.

use crate::refining::{PhaseStats, NONE};
use crate::scalar::{BandSnapshot, GeometrySnapshot};
use crate::word_dag::{byte_word, marked_byte_word, WordDag, EMPTY_TAG};

#[derive(Clone, Copy)]
struct Seg {
    lo: u32,
    hi: u32,
    width: u32,
    prev: u32,
    next: u32,
    other: u32, // opposite-order SegId when BOTH sides are isolated singletons, else NONE
    tag: u64,
}

const _: () = assert!(std::mem::size_of::<Seg>() == 32);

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
        if self.bits.len() < nw {
            self.bits.resize(nw, 0);
        }
        self.bits[..nw].fill(0);
        if self.lvl1.len() < nl1 {
            self.lvl1.resize(nl1, 0);
        }
        self.lvl1[..nl1].fill(0);
        // `seg_at[pos]` is only ever read when `bits[pos]` was explicitly set for this block.
        if self.seg_at.len() < r {
            self.seg_at.resize(r, NONE);
        }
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
    free_head: u32,
    peak_live: usize,
    live_count: usize,
    split_idx: SplitIndex,
}

impl OrderSide {
    #[inline(always)]
    fn alloc_seg(&mut self, seg: Seg) -> u32 {
        self.live_count += 1;
        if self.live_count > self.peak_live {
            self.peak_live = self.live_count;
        }
        if self.free_head != NONE {
            let id = self.free_head;
            self.free_head = self.segs[id as usize].next;
            self.segs[id as usize] = seg;
            id
        } else {
            let id = self.segs.len() as u32;
            self.segs.push(seg);
            id
        }
    }

    #[inline(always)]
    fn free_seg(&mut self, id: u32) {
        self.live_count -= 1;
        self.segs[id as usize].next = self.free_head;
        self.free_head = id;
    }

    fn init_with_pref(&mut self, r: usize, marked_pos: u32) -> u32 {
        self.segs.clear();
        self.head = NONE;
        self.tail = NONE;
        self.free_head = NONE;
        self.peak_live = 0;
        self.live_count = 0;
        self.split_idx.reset(r);

        let mut push_init = |lo: u32, hi: u32| -> u32 {
            let width = self.pref[hi as usize] - self.pref[lo as usize];
            let prev = self.tail;
            let id = self.alloc_seg(Seg {
                lo,
                hi,
                width,
                prev,
                next: NONE,
                other: NONE,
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
            push_init(0, marked_pos);
        }
        let marked_id = push_init(marked_pos, marked_pos + 1);
        if marked_pos + 1 < r as u32 {
            push_init(marked_pos + 1, r as u32);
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
        let width = self.pref[hi as usize] - self.pref[lo as usize];
        let old_next = self.segs[after as usize].next;
        let id = self.alloc_seg(Seg {
            lo,
            hi,
            width,
            prev: after,
            next: old_next,
            other: NONE,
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
            self.segs[id as usize].other = NONE;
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

    /// Pop rightmost single element from `self.tail`, recycling the `SegId` if `tail` was a singleton.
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
            self.free_seg(tid);
        } else {
            let new_hi = s.hi - 1;
            self.segs[tid as usize].hi = new_hi;
            self.segs[tid as usize].width = self.pref[new_hi as usize] - self.pref[s.lo as usize];
            self.split_idx.set(new_hi, NONE);
        }
    }

    #[inline(always)]
    fn splice_suffix_after(&mut self, first: u32, last: u32, anchor: u32) {
        debug_assert_eq!(last, self.tail);
        let before = self.segs[first as usize].prev;
        if before == anchor {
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

    #[inline(always)]
    fn gallop_split<const STATS: bool>(
        &self,
        lo: u32,
        hi: u32,
        rem: u32,
        st: &mut PhaseStats,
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
}

#[derive(Default)]
pub struct RefiningFastEngine {
    top: OrderSide,
    bot: OrderSide,
    t_to_b: Vec<u32>,
    b_to_t: Vec<u32>,
    base_word: Vec<u64>,
    pub dag: WordDag,
    marked_t: u32,
    marked_st: u32,
    marked_sb: u32,
    tmp_bot_w: Vec<u32>,
}

impl RefiningFastEngine {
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

        self.top.pref.clear();
        self.top.pref.reserve(r + 1);
        self.top.pref.push(0);
        if self.tmp_bot_w.len() < r {
            self.tmp_bot_w.resize(r, 0);
        }
        if self.t_to_b.len() < r {
            self.t_to_b.resize(r, 0);
        }
        if self.b_to_t.len() < r {
            self.b_to_t.resize(r, 0);
        }
        self.base_word.clear();
        self.base_word.reserve(r);

        let mut marked_t = 0u32;
        let mut marked_b = 0u32;
        let mut acc_t = 0u32;

        let nrec = recs.len();
        let mut i = 0;
        let mut t = 0u32;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    acc_t += off;
                    self.top.pref.push(acc_t);
                    self.tmp_bot_w[b as usize] = off;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(byte_word(cz as u8));
                    t += 1;
                }
                {
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    acc_t += 1;
                    self.top.pref.push(acc_t);
                    self.tmp_bot_w[b as usize] = 1;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(marked_byte_word(cz as u8));
                    marked_t = t;
                    marked_b = b;
                    t += 1;
                }
                if total - off > 1 {
                    let rem_w = total - off - 1;
                    let b = cnt[cz];
                    cnt[cz] += 1;
                    acc_t += rem_w;
                    self.top.pref.push(acc_t);
                    self.tmp_bot_w[b as usize] = rem_w;
                    self.t_to_b[t as usize] = b;
                    self.b_to_t[b as usize] = t;
                    self.base_word.push(byte_word(cz as u8));
                    t += 1;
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
            let b = cnt[c];
            cnt[c] += 1;
            acc_t += lam;
            self.top.pref.push(acc_t);
            self.tmp_bot_w[b as usize] = lam;
            self.t_to_b[t as usize] = b;
            self.b_to_t[b as usize] = t;
            self.base_word.push(byte_word(c as u8));
            t += 1;
        }

        self.bot.pref.clear();
        self.bot.pref.reserve(r + 1);
        let mut acc_b = 0u32;
        self.bot.pref.push(0);
        for &w in &self.tmp_bot_w[..r] {
            acc_b += w;
            self.bot.pref.push(acc_b);
        }

        self.marked_t = marked_t;
        self.marked_st = self.top.init_with_pref(r, marked_t);
        self.marked_sb = self.bot.init_with_pref(r, marked_b);
        self.top.segs[self.marked_st as usize].other = self.marked_sb;
        self.bot.segs[self.marked_sb as usize].other = self.marked_st;
        self.dag.reset(r * 12, r * 2);
    }

    #[inline(always)]
    fn resolve_word<const STATS: bool>(
        &mut self,
        t: u32,
        st_id: u32,
        sb_id: u32,
        st: &mut PhaseStats,
    ) -> u64 {
        let ltag = self.bot.segs[sb_id as usize].tag;
        let rtag = self.top.segs[st_id as usize].tag;
        let base = self.base_word[t as usize];
        let lb = self.dag.join_opt::<STATS>(ltag, base, &mut st.dag);
        self.dag.join_opt::<STATS>(lb, rtag, &mut st.dag)
    }

    /// Obtain partner bottom singleton `sb_a` for top band `t_a` sitting in `top.segs[st_a]`,
    /// using cached `other` when available to skip `split_idx.find`!
    #[inline(always)]
    fn bot_partner_of<const STATS: bool>(
        &mut self,
        t_a: u32,
        st_a: u32,
        st: &mut PhaseStats,
    ) -> u32 {
        let cached = self.top.segs[st_a as usize].other;
        if cached != NONE {
            return cached;
        }
        let b_a = self.t_to_b[t_a as usize];
        let sb_a = self.bot.isolate::<STATS>(b_a, st);
        if self.top.segs[st_a as usize].is_single() {
            self.top.segs[st_a as usize].other = sb_a;
            self.bot.segs[sb_a as usize].other = st_a;
        }
        sb_a
    }

    /// Obtain partner top singleton `st_b` for bottom band `t_b` sitting in `bot.segs[sb_b]`,
    /// using cached `other` when available to skip `split_idx.find`!
    #[inline(always)]
    fn top_partner_of<const STATS: bool>(
        &mut self,
        t_b: u32,
        sb_b: u32,
        st: &mut PhaseStats,
    ) -> u32 {
        let cached = self.bot.segs[sb_b as usize].other;
        if cached != NONE {
            return cached;
        }
        let st_b = self.top.isolate::<STATS>(t_b, st);
        if self.bot.segs[sb_b as usize].is_single() {
            self.bot.segs[sb_b as usize].other = st_b;
            self.top.segs[st_b as usize].other = sb_b;
        }
        st_b
    }

    #[inline(always)]
    pub fn step_phase<const STATS: bool>(&mut self, st: &mut PhaseStats) -> Result<usize, u64> {
        let top_tail = self.top.tail;
        let bot_tail = self.bot.tail;
        let t_a = self.top.segs[top_tail as usize].hi - 1;
        let b_b = self.bot.segs[bot_tail as usize].hi - 1;
        let t_b = self.b_to_t[b_b as usize];

        if t_a == t_b {
            if t_a == self.marked_t {
                if STATS {
                    st.nonwinner_resolutions += 1;
                }
                let root = self.resolve_word::<STATS>(t_a, top_tail, bot_tail, st);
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

        // Tie (`ra == rb`): ZERO tail isolation! Read tail tags directly and pop dying bands.
        if ra == rb {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.tie_cuts += 1;
                st.nonwinner_resolutions += 2;
            }
            // Locate partner singletons `sb_a` (in Bot) and `st_b` (in Top), using `other` cache if set!
            let sb_a = {
                let c = self.top.segs[top_tail as usize].other;
                if c != NONE {
                    c
                } else {
                    let b_a = self.t_to_b[t_a as usize];
                    self.bot.isolate::<STATS>(b_a, st)
                }
            };
            let st_b = {
                let c = self.bot.segs[bot_tail as usize].other;
                if c != NONE {
                    c
                } else {
                    self.top.isolate::<STATS>(t_b, st)
                }
            };
            let b_a = self.bot.segs[sb_a as usize].lo;

            let w_a = self.resolve_word::<STATS>(t_a, top_tail, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, bot_tail, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            // Pop dying tail elements (no isolate_tail allocation!)
            self.top.pop_tail_single();
            self.bot.pop_tail_single();

            // Pair surviving singletons (st_b <-> sb_a) and cache `other` on BOTH!
            self.t_to_b[t_b as usize] = b_a;
            self.b_to_t[b_a as usize] = t_b;
            self.base_word[t_b as usize] = cw;
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.top.segs[st_b as usize].width = ra;
            self.top.segs[st_b as usize].other = sb_a;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].width = ra;
            self.bot.segs[sb_a as usize].other = st_b;
            if t_a == self.marked_t || t_b == self.marked_t {
                self.marked_t = t_b;
                self.marked_st = st_b;
                self.marked_sb = sb_a;
            }
            return Ok(1);
        }

        // Marked strict cuts
        if t_a == self.marked_t {
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
                st.nonwinner_resolutions += 2;
            }
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top_partner_of::<STATS>(t_b, sb_b, st);
            let st_a = self.marked_st;
            let sb_a = self.marked_sb;

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.base_word[t_a as usize] = cw;
            self.top.segs[st_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;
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
            if STATS {
                st.scalar_cuts += 1;
                st.phases_total += 1;
                st.marked_cuts += 1;
                st.nonwinner_resolutions += 2;
            }
            let st_a = self.top.isolate_tail::<STATS>(st);
            let sb_a = self.bot_partner_of::<STATS>(t_a, st_a, st);
            let st_b = self.marked_st;
            let sb_b = self.marked_sb;

            let w_a = self.resolve_word::<STATS>(t_a, st_a, sb_a, st);
            let w_b = self.resolve_word::<STATS>(t_b, st_b, sb_b, st);
            let cw = self.dag.join::<STATS>(w_a, w_b, &mut st.dag);

            self.base_word[t_b as usize] = cw;
            self.top.segs[st_b as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_b as usize].tag = EMPTY_TAG;
            self.base_word[t_a as usize] = w_a;
            self.top.segs[st_a as usize].tag = EMPTY_TAG;
            self.bot.segs[sb_a as usize].tag = EMPTY_TAG;

            self.bot.splice_suffix_after(sb_b, sb_b, sb_a);
            let new_ra = ra - 1;
            self.top.segs[st_a as usize].width = new_ra;
            self.bot.segs[sb_a as usize].width = new_ra;
            return Ok(1);
        }

        // Unmarked strict one-turn winner phase
        if ra > rb {
            let st_a = self.top.isolate_tail::<STATS>(st);
            let sb_a = self.bot_partner_of::<STATS>(t_a, st_a, st);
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
            let sb_b = self.bot.isolate_tail::<STATS>(st);
            let st_b = self.top_partner_of::<STATS>(t_b, sb_b, st);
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

    pub fn peak_live_segs(&self) -> (usize, usize) {
        (self.top.peak_live, self.bot.peak_live)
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
