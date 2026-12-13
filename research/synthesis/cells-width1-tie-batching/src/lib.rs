#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone T95 probe for width-1 tie-streak batching on top of the unchanged #2946
//! `induce_lazy_splice` baseline (`grothendieckian-synthesis--cells-width1-tie-batching`,
//! pinned to master `24298cd7`).
//!
//! Zero edits to production `src/`, T96, packets, or `write_owned`.

const SLOT: usize = 20;
const BSLOT: usize = 8;
const PAD: usize = 4096;
const BPAD: usize = 128;
const MARK: u32 = 1 << 31;
const SHIFT: usize = 1;
const SMALL: u32 = 16;
const BYTES: u32 = 16;
const NIL: u32 = u32::MAX;
const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Default)]
struct Layout {
    tops: usize,
    bots: usize,
    arena: usize,
    rules: usize,
    ends: [usize; 4],
}

#[derive(Clone, Copy)]
struct Lazy {
    tby: usize,
    bend: usize,
    nt: [u32; 256],
    peak: usize,
}

impl Default for Lazy {
    fn default() -> Self {
        Self {
            tby: 0,
            bend: 0,
            nt: [0; 256],
            peak: 0,
        }
    }
}

/// Complete per-block / aggregate tie anatomy and settlement census in `induce_lazy`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TieCensus {
    pub letters: u64,
    pub cells: u64,
    pub ties_total: u64,
    pub ties_w1: u64,
    pub ties_fresh: u64,
    pub ties_fresh_w1: u64,
    pub ties_post_strict: u64,
    pub ties_post_strict_w1: u64,
    /// Tie width histogram: [w==1, w==2, w==3, w==4, 5..=8, w>=9]
    pub tie_width_hist: [u64; 6],

    /// Settlement split of `'fresh` width-1 ties (mutually exclusive, sum == `ties_fresh_w1`):
    pub w1_direct_both_slot: u64,
    pub w1_tag_both_slot: u64,
    pub w1_top_slot_bot_stream: u64,
    pub w1_top_stream_bot_slot: u64,
    pub w1_both_stream: u64,

    /// Same settlement split across ALL `'fresh` ties (any width):
    pub fresh_tie_direct_both_slot: u64,
    pub fresh_tie_tag_both_slot: u64,
    pub fresh_tie_one_stream: u64,
    pub fresh_tie_both_stream: u64,

    /// Closures and primary mark inside width-1 ties:
    pub closures_nonmark: u64,
    pub mark_in_w1_tie: u64,
    pub mark_closure_after_w1_tie: u64,
    pub w1_small_words: u64,
    pub w1_long_or_marked_rules: u64,

    /// All fresh width-1 tie streaks:
    pub w1_streaks: u64,
    pub w1_streak_hist: [u64; 6], // [1, 2, 3, 4..=7, 8..=15, >=16]
    pub all_clean_batches: u64,
    pub all_clean_batch_hist: [u64; 6],
    pub all_reentry_d1_top: u64,
    pub all_reentry_d1_bot: u64,
    pub all_reentry_d2_top: u64,
    pub all_reentry_d2_bot: u64,
    pub all_reentry_d3_top: u64,
    pub all_reentry_d3_bot: u64,
    pub all_reentry_d4_7_top: u64,
    pub all_reentry_d4_7_bot: u64,
    pub all_reentry_d8p_top: u64,
    pub all_reentry_d8p_bot: u64,
    /// Immediate successor reuse ($d = 1$) across ALL ties (exact match to `tie_anatomy.cpp`):
    pub imm_tie_reuse_top: u64,
    pub imm_tie_reuse_bot: u64,
    pub imm_tie_reuse_none: u64,

    /// Direct-settled (`na != 0 && nb != 0`) width-1 tie streaks & clean batches:
    pub settled_w1_streaks: u64,
    pub settled_w1_streak_hist: [u64; 6],
    pub settled_clean_batches: u64,
    pub settled_clean_batch_hist: [u64; 6],
    pub settled_reentry_d1_top: u64,
    pub settled_reentry_d1_bot: u64,
    pub settled_reentry_d2p_top: u64,
    pub settled_reentry_d2p_bot: u64,
}

impl TieCensus {
    pub fn add(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.ties_total += o.ties_total;
        self.ties_w1 += o.ties_w1;
        self.ties_fresh += o.ties_fresh;
        self.ties_fresh_w1 += o.ties_fresh_w1;
        self.ties_post_strict += o.ties_post_strict;
        self.ties_post_strict_w1 += o.ties_post_strict_w1;
        for i in 0..6 {
            self.tie_width_hist[i] += o.tie_width_hist[i];
            self.w1_streak_hist[i] += o.w1_streak_hist[i];
            self.all_clean_batch_hist[i] += o.all_clean_batch_hist[i];
            self.settled_w1_streak_hist[i] += o.settled_w1_streak_hist[i];
            self.settled_clean_batch_hist[i] += o.settled_clean_batch_hist[i];
        }
        self.w1_direct_both_slot += o.w1_direct_both_slot;
        self.w1_tag_both_slot += o.w1_tag_both_slot;
        self.w1_top_slot_bot_stream += o.w1_top_slot_bot_stream;
        self.w1_top_stream_bot_slot += o.w1_top_stream_bot_slot;
        self.w1_both_stream += o.w1_both_stream;
        self.fresh_tie_direct_both_slot += o.fresh_tie_direct_both_slot;
        self.fresh_tie_tag_both_slot += o.fresh_tie_tag_both_slot;
        self.fresh_tie_one_stream += o.fresh_tie_one_stream;
        self.fresh_tie_both_stream += o.fresh_tie_both_stream;
        self.closures_nonmark += o.closures_nonmark;
        self.mark_in_w1_tie += o.mark_in_w1_tie;
        self.mark_closure_after_w1_tie += o.mark_closure_after_w1_tie;
        self.w1_small_words += o.w1_small_words;
        self.w1_long_or_marked_rules += o.w1_long_or_marked_rules;
        self.w1_streaks += o.w1_streaks;
        self.all_clean_batches += o.all_clean_batches;
        self.all_reentry_d1_top += o.all_reentry_d1_top;
        self.all_reentry_d1_bot += o.all_reentry_d1_bot;
        self.all_reentry_d2_top += o.all_reentry_d2_top;
        self.all_reentry_d2_bot += o.all_reentry_d2_bot;
        self.all_reentry_d3_top += o.all_reentry_d3_top;
        self.all_reentry_d3_bot += o.all_reentry_d3_bot;
        self.all_reentry_d4_7_top += o.all_reentry_d4_7_top;
        self.all_reentry_d4_7_bot += o.all_reentry_d4_7_bot;
        self.all_reentry_d8p_top += o.all_reentry_d8p_top;
        self.all_reentry_d8p_bot += o.all_reentry_d8p_bot;
        self.imm_tie_reuse_top += o.imm_tie_reuse_top;
        self.imm_tie_reuse_bot += o.imm_tie_reuse_bot;
        self.imm_tie_reuse_none += o.imm_tie_reuse_none;
        self.settled_w1_streaks += o.settled_w1_streaks;
        self.settled_clean_batches += o.settled_clean_batches;
        self.settled_reentry_d1_top += o.settled_reentry_d1_top;
        self.settled_reentry_d1_bot += o.settled_reentry_d1_bot;
        self.settled_reentry_d2p_top += o.settled_reentry_d2p_top;
        self.settled_reentry_d2p_bot += o.settled_reentry_d2p_bot;
    }
}

#[inline(always)]
fn hist_bin(len: u64) -> usize {
    match len {
        1 => 0,
        2 => 1,
        3 => 2,
        4..=7 => 3,
        8..=15 => 4,
        _ => 5,
    }
}

#[inline(always)]
unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

#[inline(always)]
unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    // SAFETY: caller supplies an initialized in-bounds top slot.
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    // SAFETY: caller supplies an in-bounds top slot.
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    // SAFETY: caller supplies an initialized in-bounds bottom slot.
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: caller provides 16 initialized readable/writable bytes.
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}

#[inline(always)]
unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes in distinct allocations.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}

#[inline(always)]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes of output on each side.
    unsafe {
        core::ptr::copy(src, dst, len);
    }
}

/// Exact logical snapshot of the induction state at a `'fresh` boundary, independent of
/// physical slot addresses in the free pool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalBand {
    pub width: u32,
    pub word_desc: u64,
    pub marked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreshSnapshot {
    pub cells: usize,
    pub arena_len: usize,
    pub rule_len: usize,
    pub top_order: Vec<LogicalBand>,
    pub bot_order: Vec<LogicalBand>,
    pub top_to_bot: Vec<usize>,
}

#[derive(Default)]
pub struct ProbeKernel {
    buf: Vec<u8>,
    lay: Layout,
    rule_end: usize,
    arena_end: usize,
    letters: usize,
    lz: Lazy,
    pos: Vec<u32>,
}

/// Shared inner strict-phase splice body (identical across all arms; unchanged from #2946).
macro_rules! lazy_strict_phase_branches {
    ($base:ident, $bb:ident, $ra:ident, $rb:ident, $aw:ident, $bw:ident, $bs:ident, $ts:ident, $fa:ident, $fb:ident, $na:ident, $nb:ident, $make_word:ident, $read_top:ident, $read_bottom:ident) => {
        if $ra > $rb {
            let bs0 = $bs;
            let fb1 = $fb;
            let p_bs = rd32($bb, bs0);
            let cw1 = $make_word!($aw, $bw);
            wr32($base, $ts + 4, $rb as u32);
            wr64($base, $ts + 8, cw1);
            wr_other($base, $ts, bs0);
            $ra -= $rb;

            let s = $nb;
            if s == 0 || s == bs0 {
                wr32($bb, fb1, p_bs);
                wr64($bb, bs0, fb1 as u64 | ($ts as u64) << 32);
                $bs = fb1;
                $read_bottom!(s, true);
                continue;
            }
            let (mut cur_nb, mut cur_ts) = rd_bottom($bb, s);
            let mut cur_rb = rd32($base, cur_ts + 4) as u64;
            let mut cur_bw = rd64($base, cur_ts + 8);
            if $ra <= cur_rb {
                wr32($bb, fb1, p_bs);
                wr64($bb, bs0, fb1 as u64 | ($ts as u64) << 32);
                $bs = fb1;
                $fb = s;
                $nb = cur_nb;
                $ts = cur_ts;
                $rb = cur_rb;
                $bw = cur_bw;
                continue;
            }
            wr64($bb, bs0, s as u64 | ($ts as u64) << 32);
            wr32($bb, fb1, p_bs);
            let mut cur_fb = s;
            loop {
                let cw = $make_word!($aw, cur_bw);
                wr64($base, cur_ts + 8, cw);
                $ra -= cur_rb;
                let next_s = cur_nb;
                if next_s == 0 || next_s == bs0 {
                    wr32($bb, cur_fb, fb1 as u32);
                    $bs = fb1;
                    $read_bottom!(next_s, true);
                    break;
                }
                let (next_nb, next_ts) = rd_bottom($bb, next_s);
                let next_rb = rd32($base, next_ts + 4) as u64;
                let next_bw = rd64($base, next_ts + 8);
                if $ra > next_rb {
                    cur_fb = next_s;
                    cur_nb = next_nb;
                    cur_ts = next_ts;
                    cur_rb = next_rb;
                    cur_bw = next_bw;
                } else {
                    wr32($bb, cur_fb, fb1 as u32);
                    $bs = fb1;
                    $fb = next_s;
                    $nb = next_nb;
                    $ts = next_ts;
                    $rb = next_rb;
                    $bw = next_bw;
                    break;
                }
            }
        } else {
            let ts0 = $ts;
            let fa1 = $fa;
            let q_ts = rd32($base, ts0);
            let cw1 = $make_word!($aw, $bw);
            wr32($bb, $bs + 4, ts0 as u32);
            wr32($base, ts0 + 4, $ra as u32);
            wr64($base, ts0 + 8, cw1);
            wr_other($base, ts0, $bs);
            $rb -= $ra;

            let s = $na;
            if s == 0 || s == ts0 {
                wr32($base, fa1, q_ts);
                wr32($base, ts0, fa1 as u32);
                $ts = fa1;
                $read_top!(s, true);
                continue;
            }
            let mut cur_na = rd32($base, s) as usize;
            let mut cur_ra = rd32($base, s + 4) as u64;
            let mut cur_aw = rd64($base, s + 8);
            if $rb <= cur_ra {
                wr32($base, fa1, q_ts);
                wr32($base, ts0, fa1 as u32);
                $ts = fa1;
                $fa = s;
                $na = cur_na;
                $ra = cur_ra;
                $aw = cur_aw;
                $bs = rd_other($base, s);
                continue;
            }
            wr32($base, ts0, s as u32);
            wr32($base, fa1, q_ts);
            let mut cur_fa = s;
            loop {
                let cw = $make_word!(cur_aw, $bw);
                wr64($base, cur_fa + 8, cw);
                $rb -= cur_ra;
                let next_s = cur_na;
                if next_s == 0 || next_s == ts0 {
                    wr32($base, cur_fa, fa1 as u32);
                    $ts = fa1;
                    $read_top!(next_s, true);
                    break;
                }
                let next_na = rd32($base, next_s) as usize;
                let next_ra = rd32($base, next_s + 4) as u64;
                let next_aw = rd64($base, next_s + 8);
                if $rb > next_ra {
                    cur_fa = next_s;
                    cur_na = next_na;
                    cur_ra = next_ra;
                    cur_aw = next_aw;
                } else {
                    wr32($base, cur_fa, fa1 as u32);
                    $ts = fa1;
                    $fa = next_s;
                    $na = next_na;
                    $ra = next_ra;
                    $aw = next_aw;
                    $bs = rd_other($base, next_s);
                    break;
                }
            }
        }
    };
}

impl ProbeKernel {
    pub fn rule_bytes(&self) -> &[u8] {
        &self.buf[self.lay.rules..self.rule_end]
    }

    pub fn arena_bytes(&self) -> &[u8] {
        let start = self.lay.arena + BYTES as usize + 256 + 16;
        &self.buf[start..self.arena_end]
    }

    pub fn letters(&self) -> usize {
        self.letters
    }

    pub fn lazy_peak(&self) -> usize {
        self.lz.peak
    }

    /// Verbatim `slots_lazy` from `src/cells_lazy.rs` / #2946.
    #[inline(never)]
    pub fn slots_lazy(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << LEN_BITS || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        let mut empty = false;
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            empty |= len == 0 || len > 127;
            row = row.checked_add(len).ok_or(Refusal::Invalid)?;
        }
        if row as usize != n || empty {
            return Err(Refusal::Invalid);
        }
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();
        let cap = letters * SLOT;
        let tops = PAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        let tby = BPAD + 4 * letters;
        let streams = tby + letters;
        let bots = streams + GAP;
        let bend = bots + letters * BSLOT;
        if allocation >= 1 << 31 || bend + GAP >= 1 << 31 {
            return Err(Refusal::Invalid);
        }
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, streams, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend + GAP {
            out.resize(bend + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let bb = out.as_mut_ptr();
        let mut t = 0usize;
        // SAFETY: Identical to `src/cells_lazy.rs`.
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr, $row:expr) => {{
                    let (lam, c): (u32, usize) = ($lam, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = k as u32 + 1;
                    wr32(bb, BPAD + 4 * k, lam | (c as u32) << LEN_BITS | $row);
                    *bb.add(tby + t) = c as u8;
                    t += 1;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz, 0);
                    }
                    letter!(1u32, cz, ROW);
                    if total - off > 1 {
                        letter!(total - off - 1, cz, 0);
                    }
                    i = ib;
                    continue;
                }
                let rec = *recs.get_unchecked(i);
                let c = (rec >> 8) as usize;
                let mut lam = (rec & 0xFF) as u32;
                i += 1;
                while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                    lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                    i += 1;
                }
                letter!(lam, c, 0);
            }
        }
        let mut nt = [0u32; 256];
        for (c, last) in nt.iter_mut().enumerate() {
            *last = cnt[c].wrapping_sub(1);
        }
        self.lz = Lazy {
            tby,
            bend,
            nt,
            peak: 0,
        };
        Ok(())
    }

    /// Snapshot the exact logical state (both live band orders + bijection) at a `'fresh` boundary.
    #[allow(clippy::too_many_arguments)]
    unsafe fn snapshot_fresh(
        &self,
        base: *const u8,
        bb: *const u8,
        first1: u64,
        tby: usize,
        mut nt: [u32; 256],
        mut ti: usize,
        mut kb: usize,
        mut na: usize,
        mut nb: usize,
        cells: usize,
        top: usize,
        rp: usize,
    ) -> FreshSnapshot {
        const ENTRY: usize = 1 << 31;
        let mut top_keys = Vec::new();
        let mut top_order = Vec::new();
        // SAFETY: read-only traversal over valid live slots and unread streams.
        unsafe {
            loop {
                let mut s = na;
                let (key, width, desc);
                if s == 0 {
                    if ti == 0 {
                        break;
                    }
                    ti -= 1;
                    let c = *bb.add(tby + ti) as usize;
                    let k = *nt.get_unchecked(c) as usize;
                    *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                    let e = rd32(bb, BPAD + 4 * k);
                    if e & TAG != 0 {
                        s = (e ^ TAG) as usize;
                        na = rd32(base, s) as usize;
                        width = rd32(base, s + 4);
                        desc = rd64(base, s + 8);
                        key = rd_other(base, s);
                    } else {
                        na = 0;
                        width = e & ((1 << LEN_BITS) - 1);
                        desc = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        key = ENTRY | k;
                    }
                } else {
                    na = rd32(base, s) as usize;
                    width = rd32(base, s + 4);
                    desc = rd64(base, s + 8);
                    key = rd_other(base, s);
                }
                top_keys.push(key);
                top_order.push(LogicalBand {
                    width,
                    word_desc: desc,
                    marked: (desc as u32 & MARK) != 0,
                });
            }

            let mut bot_keys = Vec::new();
            let mut bot_order = Vec::new();
            loop {
                let mut s = nb;
                let (key, width, desc);
                if s == 0 {
                    if kb == 0 {
                        break;
                    }
                    kb -= 1;
                    let e = rd32(bb, BPAD + 4 * kb);
                    if e & TAG != 0 {
                        s = (e ^ TAG) as usize;
                        let (next_nb, ts) = rd_bottom(bb, s);
                        nb = next_nb;
                        width = rd32(base, ts + 4);
                        desc = rd64(base, ts + 8);
                        key = s;
                    } else {
                        nb = 0;
                        width = e & ((1 << LEN_BITS) - 1);
                        let c = (e >> LEN_BITS & 255) as u64;
                        desc = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                        key = ENTRY | kb;
                    }
                } else {
                    let (next_nb, ts) = rd_bottom(bb, s);
                    nb = next_nb;
                    width = rd32(base, ts + 4);
                    desc = rd64(base, ts + 8);
                    key = s;
                }
                bot_keys.push(key);
                bot_order.push(LogicalBand {
                    width,
                    word_desc: desc,
                    marked: (desc as u32 & MARK) != 0,
                });
            }

            let mut top_to_bot = Vec::with_capacity(top_keys.len());
            for &tk in &top_keys {
                let pos = bot_keys
                    .iter()
                    .position(|&bk| bk == tk)
                    .expect("bijection broken in snapshot_fresh");
                top_to_bot.push(pos);
            }

            FreshSnapshot {
                cells,
                arena_len: top - (self.lay.arena + BYTES as usize + 256 + 16),
                rule_len: rp - self.lay.rules,
                top_order,
                bot_order,
                top_to_bot,
            }
        }
    }

    /// Arm 0: Verbatim unchanged `#2946` `induce_lazy_splice` baseline.
    #[inline(never)]
    pub fn induce_lazy_splice(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_impl::<false>(budget, out, None)
    }

    pub fn induce_lazy_splice_traced(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_splice_impl::<true>(budget, out, Some(snaps))
    }

    #[inline(always)]
    fn induce_lazy_splice_impl<const TRACE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut snaps: Option<&mut Vec<FreshSnapshot>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Verbatim #2946 `induce_lazy_splice`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                if TRACE {
                    if let Some(ref mut v) = snaps {
                        v.push(self.snapshot_fresh(
                            base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top, rp,
                        ));
                    }
                }
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    }
                    lazy_strict_phase_branches!(
                        base, bb, ra, rb, aw, bw, bs, ts, fa, fb, na, nb, make_word, read_top,
                        read_bottom
                    );
                }
            }
        }
    }

    /// Arm 1 (`tie_scalar`, cheaper control): simple scalar tie-only loop at `'fresh`
    /// with unchanged settlement and exact `lz.peak` parity. Eliminates 3-way dispatch on
    /// `'fresh` ties and omits redundant `wr32(base, ts + 4, 1)` on direct-settled width-1 ties.
    #[inline(never)]
    pub fn induce_lazy_tie_scalar(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_scalar_impl::<false>(budget, out, None)
    }

    pub fn induce_lazy_tie_scalar_traced(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_scalar_impl::<true>(budget, out, Some(snaps))
    }

    #[inline(always)]
    fn induce_lazy_tie_scalar_impl<const TRACE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut snaps: Option<&mut Vec<FreshSnapshot>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same invariants as `induce_lazy_splice`; settled `ts` already has `ts+4 == rb == 1`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                if TRACE {
                    if let Some(ref mut v) = snaps {
                        v.push(self.snapshot_fresh(
                            base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top, rp,
                        ));
                    }
                }
                // Simple scalar tie-only loop: stay directly in `'fresh` while `ra == rb`
                // without entering the 3-way dispatch loop; fast settled path omits `ts + 4`.
                let mut loaded = false;
                while na != 0 && nb != 0 {
                    let s_a = na;
                    let s_b = nb;
                    na = rd32(base, s_a) as usize;
                    ra = rd32(base, s_a + 4) as u64;
                    aw = rd64(base, s_a + 8);
                    bs = rd_other(base, s_a);
                    fa = s_a;
                    (nb, ts) = rd_bottom(bb, s_b);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = s_b;
                    if bs == fb {
                        if aw as u32 & MARK != 0 {
                            if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                return Err(Refusal::Invalid);
                            }
                            self.arena_end = top;
                            self.rule_end = rp;
                            self.lz.peak = (tnew - lay.tops) / SLOT;
                            return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                        }
                        give!(fa, fb);
                        if TRACE {
                            if let Some(ref mut v) = snaps {
                                v.push(self.snapshot_fresh(
                                    base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top,
                                    rp,
                                ));
                            }
                        }
                        continue;
                    }
                    if (ra | rb) == 1 {
                        let cw = make_word!(aw, bw);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        if TRACE {
                            if let Some(ref mut v) = snaps {
                                v.push(self.snapshot_fresh(
                                    base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top,
                                    rp,
                                ));
                            }
                        }
                        continue;
                    }
                    loaded = true;
                    break;
                }
                if !loaded {
                    read_top!(na, false);
                    read_bottom!(nb, false);
                    if bs == fb {
                        if aw as u32 & MARK != 0 {
                            if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                return Err(Refusal::Invalid);
                            }
                            self.arena_end = top;
                            self.rule_end = rp;
                            self.lz.peak = (tnew - lay.tops) / SLOT;
                            return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                        }
                        if bs & ENTRY == 0 {
                            give!(fa, fb);
                        }
                        continue 'fresh;
                    }
                    settle_top!();
                    settle_bottom!();
                }
                if ra == rb {
                    let cw = make_word!(aw, bw);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    give!(fa, fb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    }
                    lazy_strict_phase_branches!(
                        base, bb, ra, rb, aw, bw, bs, ts, fa, fb, na, nb, make_word, read_top,
                        read_bottom
                    );
                }
            }
        }
    }

    /// Arm 2 (`tie_scalar_relink`): simple scalar tie-only loop at `'fresh` that tests `ra == rb`
    /// BEFORE `settle_top!`/`settle_bottom!`, applying Case A/B/C/D direct in-place relinking:
    /// - Case A (both stream): 1 `take!()` + 0 `give!()` + 6 stores (vs 2 `take!()` + 1 `give!()` + 10 stores)
    /// - Case B (top settled, bot stream): reuse `fa` as `ts`, 0 `take!()` + 0 `give!()` + 3 stores (vs 8)
    /// - Case C (top stream, bot settled): reuse `fb` as `bs`, 0 `take!()` + 0 `give!()` + 3 stores (vs 8)
    /// - Case D (both settled): omit redundant `ts+4` store, 5 stores (vs 6)
    #[inline(never)]
    pub fn induce_lazy_tie_scalar_relink(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_scalar_relink_impl::<false>(budget, out, None)
    }

    pub fn induce_lazy_tie_scalar_relink_traced(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_scalar_relink_impl::<true>(budget, out, Some(snaps))
    }

    #[inline(always)]
    fn induce_lazy_tie_scalar_relink_impl<const TRACE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut snaps: Option<&mut Vec<FreshSnapshot>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Identical region bounds to `induce_lazy_splice`. Case A/B/C/D preserve the
        // exact live-band bijection and `BPAD` tag invariants while never increasing peak slots.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                if TRACE {
                    if let Some(ref mut v) = snaps {
                        v.push(self.snapshot_fresh(
                            base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top, rp,
                        ));
                    }
                }
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if ra != rb {
                    settle_top!();
                    settle_bottom!();
                }
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        if bs & ENTRY == 0 {
                            if fb & ENTRY == 0 {
                                // Case D (settled `'fresh` tie OR post-strict tie): write `ts+4`
                                // because a post-strict `rb > ra` loser-1 slot can hold stale width.
                                wr32(base, ts + 4, ra as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                wr32(bb, bs + 4, ts as u32);
                                give!(fa, fb);
                            } else {
                                // Case B (`'fresh` only: top settled `(fa, bs)`, bot stream `kb`).
                                let kb_idx = fb ^ ENTRY;
                                wr32(base, fa, 0);
                                wr64(base, fa + 8, cw);
                                wr32(bb, BPAD + 4 * kb_idx, TAG | fa as u32);
                            }
                        } else if fb & ENTRY == 0 {
                            // Case C (`'fresh` only: top stream `kt`, bot settled `(ts, fb)`).
                            let kt_idx = bs ^ ENTRY;
                            wr32(bb, fb, 0);
                            wr64(base, ts + 8, cw);
                            wr32(bb, BPAD + 4 * kt_idx, TAG | fb as u32);
                        } else {
                            // Case A (`'fresh` only: both stream-born -> 1 `take!()`, 0 `give!()`).
                            let kt_idx = bs ^ ENTRY;
                            let kb_idx = fb ^ ENTRY;
                            let (nts, nbs) = take!();
                            wr64(bb, nbs, (nts as u64) << 32);
                            wr32(bb, BPAD + 4 * kt_idx, TAG | nbs as u32);
                            wr32(bb, BPAD + 4 * kb_idx, TAG | nts as u32);
                            wr64(base, nts, ra << 32);
                            wr64(base, nts + 8, cw);
                            wr_other(base, nts, nbs);
                        }
                        continue 'fresh;
                    }
                    lazy_strict_phase_branches!(
                        base, bb, ra, rb, aw, bw, bs, ts, fa, fb, na, nb, make_word, read_top,
                        read_bottom
                    );
                }
            }
        }
    }

    /// Arm 3 (`tie_batch_settled`, $K = 4$): guarded tie-streak batching over direct-settled
    /// (`na != 0 && nb != 0`) width-1 ties with exact disjointness guard
    /// `bs_j != fb_j && ∀ i < j: fa_j != ts_i && fb_j != bs_i`, 1 budget check per batch,
    /// omitted `ts + 4` stores, and O(1) bulk free-list splice (`m - 1` fewer `free` `prev` stores).
    #[inline(never)]
    pub fn induce_lazy_tie_batch_settled(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_batch_settled_impl::<false>(budget, out, None)
    }

    pub fn induce_lazy_tie_batch_settled_traced(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_batch_settled_impl::<true>(budget, out, Some(snaps))
    }

    #[inline(always)]
    fn induce_lazy_tie_batch_settled_impl<const TRACE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut snaps: Option<&mut Vec<FreshSnapshot>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        const K: usize = 4;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Disjointness `{fa_0..m} ∩ {ts_0..m} == ∅` guarantees zero RAW/WAR/WAW slot
        // hazards during the batch and preserves `base[fa_i].prev == fa_{i+1}` for bulk free splice.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word_unchecked {
                ($a:expr, $b:expr) => {{
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    make_word_unchecked!($a, $b)
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                if TRACE {
                    if let Some(ref mut v) = snaps {
                        v.push(self.snapshot_fresh(
                            base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top, rp,
                        ));
                    }
                }
                if na != 0 && nb != 0 {
                    let mut fa_arr = [0usize; K];
                    let mut fb_arr = [0usize; K];
                    let mut bs_arr = [0usize; K];
                    let mut ts_arr = [0usize; K];
                    let mut aw_arr = [0u64; K];
                    let mut bw_arr = [0u64; K];
                    let mut m = 0usize;
                    let mut cur_na = na;
                    let mut cur_nb = nb;
                    while m < K && cur_na != 0 && cur_nb != 0 {
                        let s_a = cur_na;
                        let s_b = cur_nb;
                        let next_na = rd32(base, s_a) as usize;
                        let r_a = rd32(base, s_a + 4) as u64;
                        let w_a = rd64(base, s_a + 8);
                        let b_s = rd_other(base, s_a);
                        let (next_nb, t_s) = rd_bottom(bb, s_b);
                        let r_b = rd32(base, t_s + 4) as u64;
                        let w_b = rd64(base, t_s + 8);
                        if b_s == s_b || (r_a | r_b) != 1 {
                            break;
                        }
                        let mut hazard = false;
                        let mut i = 0;
                        while i < m {
                            if s_a == ts_arr[i] || s_b == bs_arr[i] {
                                hazard = true;
                                break;
                            }
                            i += 1;
                        }
                        if hazard {
                            break;
                        }
                        fa_arr[m] = s_a;
                        fb_arr[m] = s_b;
                        bs_arr[m] = b_s;
                        ts_arr[m] = t_s;
                        aw_arr[m] = w_a;
                        bw_arr[m] = w_b;
                        cur_na = next_na;
                        cur_nb = next_nb;
                        m += 1;
                    }
                    if m > 0 {
                        if left < m {
                            return Err(Refusal::Budget);
                        }
                        left -= m;
                        let mut i = 0;
                        while i < m {
                            let cw = make_word_unchecked!(aw_arr[i], bw_arr[i]);
                            let t_s = ts_arr[i];
                            let b_s = bs_arr[i];
                            wr64(base, t_s + 8, cw);
                            wr_other(base, t_s, b_s);
                            wr32(bb, b_s + 4, t_s as u32);
                            wr32(base, fa_arr[i] + 4, fb_arr[i] as u32);
                            i += 1;
                        }
                        // Bulk free-list splice: `base[fa_arr[i]]` already links to `fa_arr[i+1]`.
                        wr32(base, fa_arr[m - 1], free as u32);
                        free = fa_arr[0];
                        na = cur_na;
                        nb = cur_nb;
                        continue 'fresh;
                    }
                }
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    }
                    lazy_strict_phase_branches!(
                        base, bb, ra, rb, aw, bw, bs, ts, fa, fb, na, nb, make_word, read_top,
                        read_bottom
                    );
                }
            }
        }
    }

    /// Arm 4 (`tie_batch_all`, $K = 4$): guarded width-1 tie-streak batching across ALL `'fresh`
    /// settlement regimes (direct-settled, tag-settled, one-stream, both-stream) using the unified
    /// canonical-key disjointness condition `{key_a_i} ∩ {key_b_j} == ∅`, exact stream/slot rewind
    /// on hazard/closure/width-change, single budget check per batch, and Case A/B/C/D minimal
    /// slot relinking.
    #[inline(never)]
    pub fn induce_lazy_tie_batch_all(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_batch_all_impl::<false>(budget, out, None)
    }

    pub fn induce_lazy_tie_batch_all_traced(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        snaps: &mut Vec<FreshSnapshot>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_tie_batch_all_impl::<true>(budget, out, Some(snaps))
    }

    #[inline(always)]
    fn induce_lazy_tie_batch_all_impl<const TRACE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut snaps: Option<&mut Vec<FreshSnapshot>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        const K: usize = 4;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Unified canonical-key disjointness `{key_a} ∩ {key_b} == ∅` guarantees zero
        // closures and zero survivor re-entries across settled slots AND raw stream entries;
        // exact cursor rewind ensures any stopping step is re-read after committing `0..m`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word_unchecked {
                ($a:expr, $b:expr) => {{
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    make_word_unchecked!($a, $b)
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                if TRACE {
                    if let Some(ref mut v) = snaps {
                        v.push(self.snapshot_fresh(
                            base, bb, first1, tby, nt, ti, kb, na, nb, budget - left, top, rp,
                        ));
                    }
                }
                let mut fa_arr = [0usize; K];
                let mut ts_arr = [0usize; K];
                let mut key_a_arr = [0usize; K];
                let mut key_b_arr = [0usize; K];
                let mut aw_arr = [0u64; K];
                let mut bw_arr = [0u64; K];
                let mut m = 0usize;
                while m < K {
                    let prev_na = na;
                    let prev_nb = nb;
                    let mut top_c = 0usize;
                    // Read top (no settle)
                    let mut s_a = prev_na;
                    if s_a == 0 {
                        if ti == 0 {
                            if m == 0 {
                                return Err(Refusal::Invalid);
                            }
                            break;
                        }
                        ti -= 1;
                        top_c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(top_c) as usize;
                        *nt.get_unchecked_mut(top_c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s_a = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((top_c as u64) << 32) + (((e & ROW) as u64) << 1);
                            bs = ENTRY | k;
                            fa = 0;
                        }
                    }
                    if s_a != 0 {
                        na = rd32(base, s_a) as usize;
                        ra = rd32(base, s_a + 4) as u64;
                        aw = rd64(base, s_a + 8);
                        bs = rd_other(base, s_a);
                        fa = s_a;
                    }
                    // Read bottom (no settle)
                    let mut s_b = prev_nb;
                    if s_b == 0 {
                        if kb == 0 {
                            if prev_na == 0 {
                                *nt.get_unchecked_mut(top_c) =
                                    (*nt.get_unchecked(top_c)).wrapping_add(1);
                                ti += 1;
                            }
                            na = prev_na;
                            if m == 0 {
                                return Err(Refusal::Invalid);
                            }
                            break;
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s_b = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            fb = ENTRY | kb;
                            ts = 0;
                        }
                    }
                    if s_b != 0 {
                        (nb, ts) = rd_bottom(bb, s_b);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s_b;
                    }
                    // Check closure, width-1, and unified canonical-key disjointness:
                    let mut stop = bs == fb || (ra | rb) != 1;
                    if !stop {
                        let mut i = 0;
                        while i < m {
                            if bs == key_b_arr[i] || fb == key_a_arr[i] {
                                stop = true;
                                break;
                            }
                            i += 1;
                        }
                    }
                    if stop {
                        if m == 0 {
                            // Step 0 stopped: handle closure / non-w1 tie / strict cut directly!
                            if bs == fb {
                                if aw as u32 & MARK != 0 {
                                    if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                                        return Err(Refusal::Invalid);
                                    }
                                    self.arena_end = top;
                                    self.rule_end = rp;
                                    self.lz.peak = (tnew - lay.tops) / SLOT;
                                    return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                                }
                                if bs & ENTRY == 0 {
                                    give!(fa, fb);
                                }
                                continue 'fresh;
                            }
                            if ra == rb {
                                let cw = make_word!(aw, bw);
                                if (bs | fb) & ENTRY == 0 {
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                } else if bs & ENTRY == 0 {
                                    let kb_idx = fb ^ ENTRY;
                                    wr32(base, fa, 0);
                                    wr64(base, fa + 8, cw);
                                    wr32(bb, BPAD + 4 * kb_idx, TAG | fa as u32);
                                } else if fb & ENTRY == 0 {
                                    let kt_idx = bs ^ ENTRY;
                                    wr32(bb, fb, 0);
                                    wr64(base, ts + 8, cw);
                                    wr32(bb, BPAD + 4 * kt_idx, TAG | fb as u32);
                                } else {
                                    let kt_idx = bs ^ ENTRY;
                                    let kb_idx = fb ^ ENTRY;
                                    let (nts, nbs) = take!();
                                    wr64(bb, nbs, (nts as u64) << 32);
                                    wr32(bb, BPAD + 4 * kt_idx, TAG | nbs as u32);
                                    wr32(bb, BPAD + 4 * kb_idx, TAG | nts as u32);
                                    wr64(base, nts, ra << 32);
                                    wr64(base, nts + 8, cw);
                                    wr_other(base, nts, nbs);
                                }
                                continue 'fresh;
                            }
                            settle_top!();
                            settle_bottom!();
                            loop {
                                if ra == rb {
                                    let cw = make_word!(aw, bw);
                                    wr32(base, ts + 4, ra as u32);
                                    wr64(base, ts + 8, cw);
                                    wr_other(base, ts, bs);
                                    wr32(bb, bs + 4, ts as u32);
                                    give!(fa, fb);
                                    continue 'fresh;
                                }
                                lazy_strict_phase_branches!(
                                    base, bb, ra, rb, aw, bw, bs, ts, fa, fb, na, nb, make_word,
                                    read_top, read_bottom
                                );
                            }
                        } else {
                            // Exact cursor rewind of step `m` so it is re-read cleanly after `0..m`.
                            if prev_na == 0 {
                                *nt.get_unchecked_mut(top_c) =
                                    (*nt.get_unchecked(top_c)).wrapping_add(1);
                                ti += 1;
                            }
                            na = prev_na;
                            if prev_nb == 0 {
                                kb += 1;
                            }
                            nb = prev_nb;
                            break;
                        }
                    }
                    fa_arr[m] = fa;
                    ts_arr[m] = ts;
                    key_a_arr[m] = bs;
                    key_b_arr[m] = fb;
                    aw_arr[m] = aw;
                    bw_arr[m] = bw;
                    m += 1;
                }
                // Commit verified hazard-free batch `0..m` in exact scalar order:
                if left < m {
                    return Err(Refusal::Budget);
                }
                left -= m;
                let mut i = 0;
                while i < m {
                    let cw = make_word_unchecked!(aw_arr[i], bw_arr[i]);
                    let k_a = key_a_arr[i];
                    let k_b = key_b_arr[i];
                    if (k_a | k_b) & ENTRY == 0 {
                        let t_s = ts_arr[i];
                        wr64(base, t_s + 8, cw);
                        wr_other(base, t_s, k_a);
                        wr32(bb, k_a + 4, t_s as u32);
                        give!(fa_arr[i], k_b);
                    } else if k_a & ENTRY == 0 {
                        let f_a = fa_arr[i];
                        let kb_idx = k_b ^ ENTRY;
                        wr32(base, f_a, 0);
                        wr64(base, f_a + 8, cw);
                        wr32(bb, BPAD + 4 * kb_idx, TAG | f_a as u32);
                    } else if k_b & ENTRY == 0 {
                        let t_s = ts_arr[i];
                        let kt_idx = k_a ^ ENTRY;
                        wr32(bb, k_b, 0);
                        wr64(base, t_s + 8, cw);
                        wr32(bb, BPAD + 4 * kt_idx, TAG | k_b as u32);
                    } else {
                        let kt_idx = k_a ^ ENTRY;
                        let kb_idx = k_b ^ ENTRY;
                        let (nts, nbs) = take!();
                        wr64(bb, nbs, (nts as u64) << 32);
                        wr32(bb, BPAD + 4 * kt_idx, TAG | nbs as u32);
                        wr32(bb, BPAD + 4 * kb_idx, TAG | nts as u32);
                        wr64(base, nts, 1u64 << 32);
                        wr64(base, nts + 8, cw);
                        wr_other(base, nts, nbs);
                    }
                    i += 1;
                }
            }
        }
    }

    /// Exact tie-streak, settlement, and re-entry census on `induce_lazy`.
    #[inline(never)]
    pub fn census_ties(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<TieCensus, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let mut st = TieCensus {
            letters: rr as u64,
            ..TieCensus::default()
        };
        let mut w1_streak_len = 0u64;
        let mut settled_w1_streak_len = 0u64;
        let mut all_clean: Vec<(usize, usize)> = Vec::new();
        let mut settled_clean: Vec<(usize, usize)> = Vec::new();
        let mut prev_was_tie = false;
        let mut prev_tie_ts = 0usize;
        let mut prev_tie_bs = 0usize;
        let mut prev_was_w1_tie = false;

        let flush_w1 =
            |st: &mut TieCensus, w1_streak_len: &mut u64, all_clean: &mut Vec<(usize, usize)>| {
                if *w1_streak_len > 0 {
                    st.w1_streaks += 1;
                    st.w1_streak_hist[hist_bin(*w1_streak_len)] += 1;
                    *w1_streak_len = 0;
                }
                if !all_clean.is_empty() {
                    st.all_clean_batches += 1;
                    st.all_clean_batch_hist[hist_bin(all_clean.len() as u64)] += 1;
                    all_clean.clear();
                }
            };
        let flush_settled = |st: &mut TieCensus,
                             settled_w1_streak_len: &mut u64,
                             settled_clean: &mut Vec<(usize, usize)>| {
            if *settled_w1_streak_len > 0 {
                st.settled_w1_streaks += 1;
                st.settled_w1_streak_hist[hist_bin(*settled_w1_streak_len)] += 1;
                *settled_w1_streak_len = 0;
            }
            if !settled_clean.is_empty() {
                st.settled_clean_batches += 1;
                st.settled_clean_batch_hist[hist_bin(settled_clean.len() as u64)] += 1;
                settled_clean.clear();
            }
        };

        // SAFETY: Identical memory safety to `induce_lazy_splice`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }

            'fresh: loop {
                let direct_both = na != 0 && nb != 0;
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if prev_was_w1_tie {
                            st.mark_closure_after_w1_tie += 1;
                        }
                        flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                        flush_settled(&mut st, &mut settled_w1_streak_len, &mut settled_clean);
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.cells = (budget - left) as u64;
                        return Ok(st);
                    }
                    st.closures_nonmark += 1;
                    flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                    flush_settled(&mut st, &mut settled_w1_streak_len, &mut settled_clean);
                    prev_was_tie = false;
                    prev_was_w1_tie = false;
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                let top_stream = (bs & ENTRY) != 0;
                let bot_stream = (fb & ENTRY) != 0;
                if prev_was_tie {
                    if !top_stream && fa == prev_tie_ts {
                        st.imm_tie_reuse_top += 1;
                    } else if !bot_stream && fb == prev_tie_bs {
                        st.imm_tie_reuse_bot += 1;
                    } else {
                        st.imm_tie_reuse_none += 1;
                    }
                }
                let fa_pre = if top_stream { 0 } else { fa };
                let fb_pre = if bot_stream { 0 } else { fb };

                settle_top!();
                settle_bottom!();
                let mut at_fresh = true;
                loop {
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add((bw >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;

                    if ra == rb {
                        st.ties_total += 1;
                        let wbin = match ra {
                            1 => 0,
                            2 => 1,
                            3 => 2,
                            4 => 3,
                            5..=8 => 4,
                            _ => 5,
                        };
                        st.tie_width_hist[wbin] += 1;
                        if ra == 1 {
                            st.ties_w1 += 1;
                            if small {
                                st.w1_small_words += 1;
                            } else {
                                st.w1_long_or_marked_rules += 1;
                            }
                            if ((aw as u32 | bw as u32) & MARK) != 0 {
                                st.mark_in_w1_tie += 1;
                            }
                        }
                        if at_fresh {
                            st.ties_fresh += 1;
                            match (direct_both, top_stream, bot_stream) {
                                (true, false, false) => st.fresh_tie_direct_both_slot += 1,
                                (false, false, false) => st.fresh_tie_tag_both_slot += 1,
                                (_, true, true) => st.fresh_tie_both_stream += 1,
                                _ => st.fresh_tie_one_stream += 1,
                            }
                            if ra == 1 {
                                st.ties_fresh_w1 += 1;
                                match (direct_both, top_stream, bot_stream) {
                                    (true, false, false) => st.w1_direct_both_slot += 1,
                                    (false, false, false) => st.w1_tag_both_slot += 1,
                                    (_, false, true) => st.w1_top_slot_bot_stream += 1,
                                    (_, true, false) => st.w1_top_stream_bot_slot += 1,
                                    (_, true, true) => st.w1_both_stream += 1,
                                }
                                w1_streak_len += 1;
                                let mut hit: Option<(bool, usize)> = None;
                                for (idx, &(sts, sbs)) in all_clean.iter().enumerate().rev() {
                                    let d = all_clean.len() - idx;
                                    if fa_pre != 0 && fa_pre == sts {
                                        hit = Some((true, d));
                                        break;
                                    }
                                    if fb_pre != 0 && fb_pre == sbs {
                                        hit = Some((false, d));
                                        break;
                                    }
                                }
                                if let Some((is_top, d)) = hit {
                                    match (is_top, d) {
                                        (true, 1) => st.all_reentry_d1_top += 1,
                                        (false, 1) => st.all_reentry_d1_bot += 1,
                                        (true, 2) => st.all_reentry_d2_top += 1,
                                        (false, 2) => st.all_reentry_d2_bot += 1,
                                        (true, 3) => st.all_reentry_d3_top += 1,
                                        (false, 3) => st.all_reentry_d3_bot += 1,
                                        (true, 4..=7) => st.all_reentry_d4_7_top += 1,
                                        (false, 4..=7) => st.all_reentry_d4_7_bot += 1,
                                        (true, _) => st.all_reentry_d8p_top += 1,
                                        (false, _) => st.all_reentry_d8p_bot += 1,
                                    }
                                    st.all_clean_batches += 1;
                                    st.all_clean_batch_hist[hist_bin(all_clean.len() as u64)] += 1;
                                    all_clean.clear();
                                }
                                all_clean.push((ts, bs));

                                if direct_both {
                                    settled_w1_streak_len += 1;
                                    let mut shit: Option<(bool, usize)> = None;
                                    for (idx, &(sts, sbs)) in settled_clean.iter().enumerate().rev()
                                    {
                                        let d = settled_clean.len() - idx;
                                        if fa_pre == sts {
                                            shit = Some((true, d));
                                            break;
                                        }
                                        if fb_pre == sbs {
                                            shit = Some((false, d));
                                            break;
                                        }
                                    }
                                    if let Some((is_top, d)) = shit {
                                        match (is_top, d) {
                                            (true, 1) => st.settled_reentry_d1_top += 1,
                                            (false, 1) => st.settled_reentry_d1_bot += 1,
                                            (true, _) => st.settled_reentry_d2p_top += 1,
                                            (false, _) => st.settled_reentry_d2p_bot += 1,
                                        }
                                        st.settled_clean_batches += 1;
                                        st.settled_clean_batch_hist
                                            [hist_bin(settled_clean.len() as u64)] += 1;
                                        settled_clean.clear();
                                    }
                                    settled_clean.push((ts, bs));
                                } else {
                                    flush_settled(
                                        &mut st,
                                        &mut settled_w1_streak_len,
                                        &mut settled_clean,
                                    );
                                }
                                prev_was_w1_tie = true;
                            } else {
                                flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                                flush_settled(
                                    &mut st,
                                    &mut settled_w1_streak_len,
                                    &mut settled_clean,
                                );
                                prev_was_w1_tie = false;
                            }
                        } else {
                            st.ties_post_strict += 1;
                            if ra == 1 {
                                st.ties_post_strict_w1 += 1;
                            }
                            flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                            flush_settled(&mut st, &mut settled_w1_streak_len, &mut settled_clean);
                            prev_was_w1_tie = false;
                        }
                        prev_was_tie = true;
                        prev_tie_ts = ts;
                        prev_tie_bs = bs;

                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                        flush_settled(&mut st, &mut settled_w1_streak_len, &mut settled_clean);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb, true);
                        at_fresh = false;
                    } else {
                        flush_w1(&mut st, &mut w1_streak_len, &mut all_clean);
                        flush_settled(&mut st, &mut settled_w1_streak_len, &mut settled_clean);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        read_top!(na, true);
                        at_fresh = false;
                    }
                }
            }
        }
    }

    /// Verbatim one-scan writer (`src/cells_owned.rs`), with `write_cells` fallback on short cycles.
    #[inline(never)]
    pub fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells(word, len, n, out);
        }
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells_owned.rs`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            *pos.add(nr - 1) = ((p - start) % p) as u32;
            let mut tail = nr;
            let (mut na, mut nb) = (u64::MAX, u64::MAX);
            for idx in (0..nr).rev() {
                let at = ro + 16 * idx;
                let (a, b) = (rd64(base, at), rd64(base, at + 8));
                let q = *pos.add(idx);
                if q < p as u32 {
                    let mut right = q + (a as u32 & !MARK);
                    if right >= p as u32 {
                        right -= p as u32;
                    }
                    for (cw, later, d) in [(a, na, q), (b, nb, right)] {
                        let r = (cw >> 32) as usize;
                        if r < ro {
                            copy_small(
                                dst.add(d as usize),
                                base.add(r),
                                (cw as u32 & !MARK) as usize,
                            );
                        } else if cw == later {
                            if tail > idx {
                                tail -= 1;
                                wr64(base, ro + 16 * tail, cw);
                                wr64(base, ro + 16 * tail + 8, d as u64);
                            }
                        } else {
                            *pos.add((r - ro) / 16) = d;
                        }
                    }
                }
                (na, nb) = (a, b);
            }
            for i in tail..nr {
                let at = ro + 16 * i;
                let (cw, d) = (rd64(base, at), rd64(base, at + 8) as usize);
                let f = *pos.add(((cw >> 32) as usize - ro) / 16) as usize;
                let l = cw as u32 as usize;
                if f <= p && l <= p - f && d <= p && l <= p - d {
                    copy_long(dst.add(d), dst.add(f), l);
                }
            }
        }
        out.truncate(n);
    }

    fn positions_table(&mut self, nr: usize) -> *mut u32 {
        let base = self.buf.as_mut_ptr();
        // SAFETY: Identical to `src/cells_owned.rs`.
        unsafe {
            let skip = base.add(self.lay.tops).align_offset(4);
            let in_tops = skip < 4 && skip + 4 * nr <= self.lay.ends[0] - self.lay.tops;
            if in_tops {
                let pos = base.add(self.lay.tops + skip) as *mut u32;
                core::ptr::write_bytes(pos, 0xFF, nr);
                pos
            } else {
                if self.pos.capacity() < nr {
                    self.pos = Vec::new();
                    self.pos = vec![NIL; nr];
                } else {
                    self.pos.resize(nr, NIL);
                    self.pos.fill(NIL);
                }
                self.pos.as_mut_ptr()
            }
        }
    }

    /// Verbatim fallback writer (`write_cells` from `src/cells.rs`).
    #[inline(never)]
    pub fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(p + 32, 0);
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells.rs::write_cells`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx <= SMALL as usize {
                    copy_small(dst.add(d), base.add((plain >> 32) as usize), lx);
                } else {
                    let slot = pos.add(((plain >> 32) as usize - ro) / 16);
                    if (d as u32) < *slot {
                        *slot = d as u32;
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
            if word as usize >= ro {
                *dst.add((j + p - start) % p) = *base.add(w);
            } else {
                *dst.add((p - start) % p) = *base.add(word as usize);
            }
            for idx in (0..nr).rev() {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let la = a as u32;
                if la > SMALL {
                    let slot = pos.add(((a >> 32) as usize - ro) / 16);
                    if q < *slot {
                        *slot = q;
                    }
                }
                if b as u32 > SMALL {
                    let slot = pos.add(((b >> 32) as usize - ro) / 16);
                    if q + la < *slot {
                        *slot = q + la;
                    }
                }
            }
            for idx in 0..nr {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let d = dst.add(q as usize);
                let (ll, rr) = (a as u32 as usize, b as u32 as usize);
                if ll <= SMALL as usize {
                    copy_small(d, base.add((a >> 32) as usize), ll);
                } else {
                    let f = *pos.add(((a >> 32) as usize - ro) / 16);
                    if f != q {
                        copy_long(d, dst.add(f as usize), ll);
                    }
                }
                let d = d.add(ll);
                if rr <= SMALL as usize {
                    copy_small(d, base.add((b >> 32) as usize), rr);
                } else {
                    let f = *pos.add(((b >> 32) as usize - ro) / 16);
                    if f != q + ll as u32 {
                        copy_long(d, dst.add(f as usize), rr);
                    }
                }
            }
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx > SMALL as usize {
                    let f = *pos.add(((plain >> 32) as usize - ro) / 16) as usize;
                    if f != d {
                        copy_long(dst.add(d), dst.add(f), lx);
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
        }
        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(..more, have);
            have += more;
        }
        out.truncate(n);
    }
}

pub fn column_to_recs(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        let mut rem = j - i;
        while rem > 0 {
            let chunk = rem.min(127);
            recs.push(((c as u16) << 8) | chunk as u16);
            rem -= chunk;
        }
        i = j;
    }
    recs
}

pub fn lf_walk_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let n = ll.len();
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        base[c] = sum;
        sum += counts[c];
    }
    let mut lf = vec![0u32; n];
    for (i, &c) in ll.iter().enumerate() {
        let idx = base[c as usize] as usize;
        base[c as usize] += 1;
        lf[idx] = i as u32;
    }
    let mut out = Vec::with_capacity(n);
    let mut row = lf[p as usize] as usize;
    for _ in 0..n {
        out.push(ll[row]);
        row = lf[row] as usize;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check that every snapshot produced by an arm matches the exact baseline `'fresh` snapshot
    /// at the same cell count `cells` (so batched arms match at every batch exit, and scalar arms
    /// match at every single `'fresh` step).
    fn assert_snapshots_match(base_snaps: &[FreshSnapshot], arm_snaps: &[FreshSnapshot], tag: &str) {
        assert!(!arm_snaps.is_empty(), "{tag}: empty snapshots");
        assert_eq!(
            arm_snaps[0], base_snaps[0],
            "{tag}: initial snapshot mismatch"
        );
        let mut bi = 0usize;
        for s in arm_snaps {
            while bi < base_snaps.len()
                && (base_snaps[bi].cells < s.cells
                    || (base_snaps[bi].cells == s.cells
                        && base_snaps[bi].top_order.len() > s.top_order.len()))
            {
                bi += 1;
            }
            assert!(
                bi < base_snaps.len()
                    && base_snaps[bi].cells == s.cells
                    && base_snaps[bi].top_order.len() == s.top_order.len(),
                "{tag}: no baseline snapshot at cells={} live={}",
                s.cells,
                s.top_order.len()
            );
            assert_eq!(
                s, &base_snaps[bi],
                "{tag}: intermediate logical state mismatch at cells={}",
                s.cells
            );
            bi += 1;
        }
        assert_eq!(
            arm_snaps.last().unwrap(),
            base_snaps.last().unwrap(),
            "{tag}: final snapshot mismatch"
        );
    }

    fn verify_all_arms_with_state(ll: &[u8], p: u32, check_state: bool) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        let mut k0 = ProbeKernel::default();
        let mut out0: Vec<u8> = want.iter().map(|b| !b).collect();
        k0.slots_lazy(n, &recs, p, n, &mut out0).unwrap();
        let mut base_snaps = Vec::new();
        let (w0, l0, c0) = if check_state {
            k0.induce_lazy_splice_traced(n, &mut out0, &mut base_snaps)
                .unwrap()
        } else {
            k0.induce_lazy_splice(n, &mut out0).unwrap()
        };
        let rules0 = k0.rule_bytes().to_vec();
        let arena0 = k0.arena_bytes().to_vec();
        let peak0 = k0.lazy_peak();
        k0.write_owned(w0, l0, n, &mut out0);
        assert_eq!(out0, want, "baseline failed on {ll:?} p={p}");

        // Arm 1: tie_scalar (exact peak, exact snapshots at every step, bit-exact rules+arena)
        {
            let mut k = ProbeKernel::default();
            let mut out: Vec<u8> = want.iter().map(|b| !b).collect();
            k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
            let mut snaps = Vec::new();
            let (w, l, c) = if check_state {
                k.induce_lazy_tie_scalar_traced(n, &mut out, &mut snaps)
                    .unwrap()
            } else {
                k.induce_lazy_tie_scalar(n, &mut out).unwrap()
            };
            assert_eq!((w, l, c), (w0, l0, c0), "tie_scalar header {ll:?} p={p}");
            assert_eq!(k.lazy_peak(), peak0, "tie_scalar peak {ll:?} p={p}");
            assert_eq!(k.rule_bytes(), rules0.as_slice(), "tie_scalar rules {ll:?} p={p}");
            assert_eq!(k.arena_bytes(), arena0.as_slice(), "tie_scalar arena {ll:?} p={p}");
            if check_state {
                assert_eq!(snaps, base_snaps, "tie_scalar exact step snapshots {ll:?} p={p}");
            }
            k.write_owned(w, l, n, &mut out);
            assert_eq!(out, want, "tie_scalar output {ll:?} p={p}");
        }

        // Arm 2: tie_scalar_relink (peak <= peak0, exact snapshots at every step, bit-exact rules+arena)
        {
            let mut k = ProbeKernel::default();
            let mut out: Vec<u8> = want.iter().map(|b| !b).collect();
            k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
            let mut snaps = Vec::new();
            let (w, l, c) = if check_state {
                k.induce_lazy_tie_scalar_relink_traced(n, &mut out, &mut snaps)
                    .unwrap()
            } else {
                k.induce_lazy_tie_scalar_relink(n, &mut out).unwrap()
            };
            assert_eq!((w, l, c), (w0, l0, c0), "tie_scalar_relink header {ll:?} p={p}");
            assert!(k.lazy_peak() <= peak0, "tie_scalar_relink peak {ll:?} p={p}");
            assert_eq!(k.rule_bytes(), rules0.as_slice(), "tie_scalar_relink rules {ll:?} p={p}");
            assert_eq!(k.arena_bytes(), arena0.as_slice(), "tie_scalar_relink arena {ll:?} p={p}");
            if check_state {
                assert_eq!(snaps, base_snaps, "tie_scalar_relink exact step snapshots {ll:?} p={p}");
            }
            k.write_owned(w, l, n, &mut out);
            assert_eq!(out, want, "tie_scalar_relink output {ll:?} p={p}");
        }

        // Arm 3: tie_batch_settled (exact peak, exact snapshots at batch exits, bit-exact rules+arena)
        {
            let mut k = ProbeKernel::default();
            let mut out: Vec<u8> = want.iter().map(|b| !b).collect();
            k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
            let mut snaps = Vec::new();
            let (w, l, c) = if check_state {
                k.induce_lazy_tie_batch_settled_traced(n, &mut out, &mut snaps)
                    .unwrap()
            } else {
                k.induce_lazy_tie_batch_settled(n, &mut out).unwrap()
            };
            assert_eq!((w, l, c), (w0, l0, c0), "tie_batch_settled header {ll:?} p={p}");
            assert_eq!(k.lazy_peak(), peak0, "tie_batch_settled peak {ll:?} p={p}");
            assert_eq!(k.rule_bytes(), rules0.as_slice(), "tie_batch_settled rules {ll:?} p={p}");
            assert_eq!(k.arena_bytes(), arena0.as_slice(), "tie_batch_settled arena {ll:?} p={p}");
            if check_state {
                assert_snapshots_match(&base_snaps, &snaps, "tie_batch_settled");
            }
            k.write_owned(w, l, n, &mut out);
            assert_eq!(out, want, "tie_batch_settled output {ll:?} p={p}");
        }

        // Arm 4: tie_batch_all (peak <= peak0, exact snapshots at batch exits, bit-exact rules+arena)
        {
            let mut k = ProbeKernel::default();
            let mut out: Vec<u8> = want.iter().map(|b| !b).collect();
            k.slots_lazy(n, &recs, p, n, &mut out).unwrap();
            let mut snaps = Vec::new();
            let (w, l, c) = if check_state {
                k.induce_lazy_tie_batch_all_traced(n, &mut out, &mut snaps)
                    .unwrap()
            } else {
                k.induce_lazy_tie_batch_all(n, &mut out).unwrap()
            };
            assert_eq!((w, l, c), (w0, l0, c0), "tie_batch_all header {ll:?} p={p}");
            assert!(k.lazy_peak() <= peak0, "tie_batch_all peak {ll:?} p={p}");
            assert_eq!(k.rule_bytes(), rules0.as_slice(), "tie_batch_all rules {ll:?} p={p}");
            assert_eq!(k.arena_bytes(), arena0.as_slice(), "tie_batch_all arena {ll:?} p={p}");
            if check_state {
                assert_snapshots_match(&base_snaps, &snaps, "tie_batch_all");
            }
            k.write_owned(w, l, n, &mut out);
            assert_eq!(out, want, "tie_batch_all output {ll:?} p={p}");
        }
    }

    #[test]
    fn exhaustive_binary_through_10_exact_state_and_output() {
        let mut cases = 0usize;
        for n in 1..=10 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    // Check full intermediate snapshots through n <= 8 (and output+rules+arena through 10).
                    verify_all_arms_with_state(&ll, p, n <= 8);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18434);
    }

    #[test]
    fn exhaustive_ternary_through_7_exact_state_and_output() {
        let mut cases = 0usize;
        for n in 1..=7 {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                for p in 0..n as u32 {
                    verify_all_arms_with_state(&ll, p, n <= 6);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 21324);
    }

    /// Deliberately weaker tie-batcher that checks ONLY `d = 0` closure (if `ONLY_D1 == false`)
    /// or `d = 0` + immediate `d = 1` reuse (if `ONLY_D1 == true`), omitting `d >= 2` delayed
    /// re-entry checks, to prove our minimal witnesses constructively.
    unsafe fn induce_weaker_tie_batch<const ONLY_D1: bool>(
        k: &mut ProbeKernel,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        const K: usize = 4;
        let rr = k.letters;
        let lay = k.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = k.lz;
        let tend = lay.ends[0];
        let base = k.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Test-only weaker batcher on small valid columns.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word_unchecked {
                ($a:expr, $b:expr) => {{
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            'fresh: loop {
                let mut fa_arr = [0usize; K];
                let mut ts_arr = [0usize; K];
                let mut key_a_arr = [0usize; K];
                let mut key_b_arr = [0usize; K];
                let mut aw_arr = [0u64; K];
                let mut bw_arr = [0u64; K];
                let mut m = 0usize;
                while m < K {
                    let prev_na = na;
                    let prev_nb = nb;
                    let mut top_c = 0usize;
                    let mut s_a = prev_na;
                    if s_a == 0 {
                        if ti == 0 {
                            if m == 0 {
                                return Err(Refusal::Invalid);
                            }
                            break;
                        }
                        ti -= 1;
                        top_c = *bb.add(tby + ti) as usize;
                        let kk = *nt.get_unchecked(top_c) as usize;
                        *nt.get_unchecked_mut(top_c) = (kk as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * kk);
                        if e & TAG != 0 {
                            s_a = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((top_c as u64) << 32) + (((e & ROW) as u64) << 1);
                            bs = ENTRY | kk;
                            fa = 0;
                        }
                    }
                    if s_a != 0 {
                        na = rd32(base, s_a) as usize;
                        ra = rd32(base, s_a + 4) as u64;
                        aw = rd64(base, s_a + 8);
                        bs = rd_other(base, s_a);
                        fa = s_a;
                    }
                    let mut s_b = prev_nb;
                    if s_b == 0 {
                        if kb == 0 {
                            if prev_na == 0 {
                                *nt.get_unchecked_mut(top_c) =
                                    (*nt.get_unchecked(top_c)).wrapping_add(1);
                                ti += 1;
                            }
                            na = prev_na;
                            if m == 0 {
                                return Err(Refusal::Invalid);
                            }
                            break;
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s_b = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            fb = ENTRY | kb;
                            ts = 0;
                        }
                    }
                    if s_b != 0 {
                        (nb, ts) = rd_bottom(bb, s_b);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s_b;
                    }
                    // WEAK GUARD: checks only d=0 (closure), or d=0 + d=1 (immediate successor)!
                    let mut stop = bs == fb || (ra | rb) != 1;
                    if !stop
                        && ONLY_D1
                        && m > 0
                        && (bs == key_b_arr[m - 1] || fb == key_a_arr[m - 1])
                    {
                        stop = true;
                    }
                    if stop {
                        if m == 0 {
                            if bs == fb {
                                if aw as u32 & MARK != 0 {
                                    k.arena_end = top;
                                    k.rule_end = rp;
                                    return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                                }
                                if bs & ENTRY == 0 {
                                    give!(fa, fb);
                                }
                                continue 'fresh;
                            }
                            return Err(Refusal::Invalid);
                        } else {
                            if prev_na == 0 {
                                *nt.get_unchecked_mut(top_c) =
                                    (*nt.get_unchecked(top_c)).wrapping_add(1);
                                ti += 1;
                            }
                            na = prev_na;
                            if prev_nb == 0 {
                                kb += 1;
                            }
                            nb = prev_nb;
                            break;
                        }
                    }
                    fa_arr[m] = fa;
                    ts_arr[m] = ts;
                    key_a_arr[m] = bs;
                    key_b_arr[m] = fb;
                    aw_arr[m] = aw;
                    bw_arr[m] = bw;
                    m += 1;
                }
                if left < m {
                    return Err(Refusal::Budget);
                }
                left -= m;
                let mut i = 0;
                while i < m {
                    let cw = make_word_unchecked!(aw_arr[i], bw_arr[i]);
                    let k_a = key_a_arr[i];
                    let k_b = key_b_arr[i];
                    if (k_a | k_b) & ENTRY == 0 {
                        let t_s = ts_arr[i];
                        wr64(base, t_s + 8, cw);
                        wr_other(base, t_s, k_a);
                        wr32(bb, k_a + 4, t_s as u32);
                        give!(fa_arr[i], k_b);
                    } else if k_a & ENTRY == 0 {
                        let f_a = fa_arr[i];
                        wr32(base, f_a, 0);
                        wr64(base, f_a + 8, cw);
                        wr32(bb, BPAD + 4 * (k_b ^ ENTRY), TAG | f_a as u32);
                    } else if k_b & ENTRY == 0 {
                        let t_s = ts_arr[i];
                        wr32(bb, k_b, 0);
                        wr64(base, t_s + 8, cw);
                        wr32(bb, BPAD + 4 * (k_a ^ ENTRY), TAG | k_b as u32);
                    } else {
                        let (nts, nbs) = take!();
                        wr64(bb, nbs, (nts as u64) << 32);
                        wr32(bb, BPAD + 4 * (k_a ^ ENTRY), TAG | nbs as u32);
                        wr32(bb, BPAD + 4 * (k_b ^ ENTRY), TAG | nts as u32);
                        wr64(base, nts, 1u64 << 32);
                        wr64(base, nts + 8, cw);
                        wr_other(base, nts, nbs);
                    }
                    i += 1;
                }
            }
        }
    }

    #[test]
    fn constructive_counterexamples_d1_and_delayed_d2_reentry() {
        // 1. Smallest d=1 immediate survivor re-entry witnesses (n = 3):
        //    - Bottom re-entry: [1, 0, 0], p = 1 (step 0 creates S0 at (t0, b1); step 1 hits fb_1 == b1 == bs_0)
        //    - Top re-entry:    [1, 1, 0], p = 0 (step 0 creates S0 at (t1, b0); step 1 hits fa_1 == t1 == ts_0)
        for (label, ll, p) in [
            ("d=1 bottom", vec![1u8, 0, 0], 1u32),
            ("d=1 top", vec![1u8, 1, 0], 0u32),
        ] {
            let recs = column_to_recs(&ll);
            let want = lf_walk_oracle(&ll, p);
            let mut k = ProbeKernel::default();
            let mut out = Vec::new();
            k.slots_lazy(ll.len(), &recs, p, ll.len(), &mut out).unwrap();
            // Unguarded batcher (ONLY_D1 = false) MUST fail!
            // SAFETY: `slots_lazy` initialized all regions.
            let res = unsafe { induce_weaker_tie_batch::<false>(&mut k, ll.len(), &mut out) };
            let failed = match res {
                Err(_) => true,
                Ok((w, l, _)) => {
                    k.write_owned(w, l, ll.len(), &mut out);
                    out != want
                }
            };
            assert!(failed, "unguarded batcher must fail on {label} witness {ll:?} p={p}");
            // Exact guarded arms MUST pass!
            verify_all_arms_with_state(&ll, p, true);
        }

        // 2. Smallest single-cycle STRICT d=2 delayed survivor re-entry witnesses (ZERO d=1 reuse at steps 1 AND 2!):
        //    - Ternary n = 5 bottom d=2-only: [1, 2, 0, 0, 0], p = 3
        //    - Ternary n = 5 top    d=2-only: [2, 2, 2, 0, 1], p = 1
        //    - Binary  n = 6 bottom d=2-only: [1, 0, 1, 0, 0, 0], p = 4
        //    - Binary  n = 6 top    d=2-only: [1, 1, 1, 0, 1, 0], p = 1
        //    On EVERY ONE of these, a sliding d=1-only guard PASSES steps 0, 1, 2 into one batch
        //    and CORRUPTS the output (proving Claude's 0.6% d=1 check is NOT sufficient for batches)!
        for (label, ll, p) in [
            ("ternary d=2-only bottom (n=5)", vec![1u8, 2, 0, 0, 0], 3u32),
            ("ternary d=2-only top (n=5)", vec![2u8, 2, 2, 0, 1], 1u32),
            ("binary d=2-only bottom (n=6)", vec![1u8, 0, 1, 0, 0, 0], 4u32),
            ("binary d=2-only top (n=6)", vec![1u8, 1, 1, 0, 1, 0], 1u32),
        ] {
            let recs = column_to_recs(&ll);
            let want = lf_walk_oracle(&ll, p);
            let mut k = ProbeKernel::default();
            let mut out = Vec::new();
            k.slots_lazy(ll.len(), &recs, p, ll.len(), &mut out).unwrap();
            // d=1-only guarded batcher (ONLY_D1 = true) MUST fail!
            // SAFETY: `slots_lazy` initialized all regions.
            let res = unsafe { induce_weaker_tie_batch::<true>(&mut k, ll.len(), &mut out) };
            let failed = match res {
                Err(_) => true,
                Ok((w, l, _)) => {
                    k.write_owned(w, l, ll.len(), &mut out);
                    out != want
                }
            };
            assert!(failed, "d=1-only batcher must fail on {label} witness {ll:?} p={p}");
            // Exact full-disjointness guarded arms MUST pass with exact intermediate state!
            verify_all_arms_with_state(&ll, p, true);
        }
    }
}
