#![deny(unsafe_op_in_unsafe_fn)]

//! Independent exact splice transition audit of `#2946` (`induce_cells_splice_geo` and
//! `induce_lazy_splice`) for `grothendieckian-synthesis--cells-splice-transition-audit`.
//!
//! Zero production `src/` edits, zero edits to `#2946`, and no rebuilt T95/T96 kernel.
//! Provides:
//! 1. Complete step-by-step transition-edge auditing of eager `induce_cells_splice_geo` and
//!    lazy `induce_lazy_splice`, verifying exact invariants (`V: base[ts+4] == rb`, register
//!    forwarding at alias breaks, physical + lazy `TAG`-redirected tie aliases, and width-prefix
//!    certificates on 100% of tie streaks).
//! 2. Three-way step-by-step equivalence against unmodified `#2946` (`induce_cells_control`,
//!    `induce_cells_splice_geo`, `induce_lazy_control`, `induce_lazy_splice`, `write_owned`) and
//!    direct LF walk.
//! 3. Minimal constructive witnesses for every missing-load, pre-write alias corruption,
//!    stale-width `V` failure, lazy `TAG` alias, and unmarked-closure tie-streak exit boundary,
//!    plus independent verification of the unattached `0920-chatgpt.md` claims.

use std::collections::HashMap;

pub use cells_phase_chain_splice::{column_to_recs, lf_walk_oracle, ProbeKernel, Refusal};

const SLOT: usize = 20;
const BSLOT: usize = 8;
const PAD: usize = 4096;
const BPAD: usize = 128;
const MARK: u32 = 1 << 31;
const SMALL: u32 = 16;
const BYTES: u32 = 16;
const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};
const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

#[inline(always)]
unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

#[inline(always)]
unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    unsafe { core::ptr::copy_nonoverlapping(src, dst, 16) };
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

/// Complete exact transition-edge audit for eager `induce_cells_splice_geo` (#2946).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EagerTransitionAudit {
    pub letters: u64,
    pub cells: u64,
    pub ties: u64,
    pub strict_top_total: u64,
    pub strict_bot_total: u64,
    pub fresh_entries: u64,
    pub self_match_unmarked: u64,
    pub self_match_marked_terminal: u64,

    // Tie arrival classes (sum == ties)
    pub tie_from_fresh: u64,
    pub tie_from_top_settled_k1: u64,
    pub tie_from_top_settled_kge2: u64,
    pub tie_from_top_alias: u64,
    pub tie_from_bot_settled_k1: u64,
    pub tie_from_bot_settled_kge2: u64,
    pub tie_from_bot_alias: u64,

    // Loaded-width invariant V: base[ts+4] == rb on ties
    pub tie_v_holds_fresh: u64,
    pub tie_v_fails_fresh: u64,
    pub tie_v_holds_from_top: u64,
    pub tie_v_fails_from_top: u64,
    pub tie_v_holds_from_bot: u64,
    pub tie_v_fails_from_bot: u64,

    // Physical alias classes on ties (sum == ties)
    pub tie_alias_none: u64,
    pub tie_alias_top_only: u64,
    pub tie_alias_bot_only: u64,
    pub tie_alias_both_marked: u64,
    pub tie_alias_both_unmarked: u64,

    // Next step immediately after a tie (sum == ties)
    pub tie_next_tie: u64,
    pub tie_next_top: u64,
    pub tie_next_bot: u64,
    pub tie_next_unmarked_close: u64,
    pub tie_next_terminal_mark: u64,

    // Tie-streak anatomy (09:20Z width-prefix certificate + Claude Q3 exits + reuse lags)
    pub tie_streaks: u64,
    pub tie_width1_both: u64,
    pub tie_streak_width1_all: u64,
    pub tie_streak_prefix_cert_exact: u64,
    pub tie_streak_prefix_cert_mismatch: u64,
    pub tie_streak_exit_top: u64,
    pub tie_streak_exit_bot: u64,
    pub tie_streak_exit_mark: u64,
    pub tie_streak_exit_unmarked_close: u64,
    pub tie_cross_disjoint_streaks: u64,
    pub tie_dependent_streaks: u64,
    /// Number of ties within a streak that consume a survivor produced earlier in the same streak,
    /// bucketed by lag: [lag==1, lag==2, lag==3, lag==4, lag>=5].
    pub tie_reuse_lag: [u64; 5],

    // Strict top-winner (ra > rb) transitions
    pub top_k1_phases: u64,
    pub top_kge2_phases: u64,
    pub top_interior_cuts: u64,
    pub top_k1_alias_break: u64,
    pub top_k1_settled_exit_to_tie: u64,
    pub top_k1_settled_exit_to_bot: u64,
    pub top_kge2_alias_break: u64,
    pub top_kge2_settled_exit_to_tie: u64,
    pub top_kge2_settled_exit_to_bot: u64,
    pub top_alias_next_same: u64,
    pub top_alias_next_tie: u64,
    pub top_alias_next_bot: u64,
    pub top_alias_fwd_mismatches: u64,
    pub top_loser1_v_holds_fresh: u64,
    pub top_loser1_v_fails_fresh: u64,
    pub top_loser1_v_holds_from_bot: u64,
    pub top_loser1_v_fails_from_bot: u64,

    // Strict bottom-winner (rb > ra) transitions
    pub bot_k1_phases: u64,
    pub bot_kge2_phases: u64,
    pub bot_interior_cuts: u64,
    pub bot_k1_alias_break: u64,
    pub bot_k1_settled_exit_to_tie: u64,
    pub bot_k1_settled_exit_to_top: u64,
    pub bot_kge2_alias_break: u64,
    pub bot_kge2_settled_exit_to_tie: u64,
    pub bot_kge2_settled_exit_to_top: u64,
    pub bot_alias_next_same: u64,
    pub bot_alias_next_tie: u64,
    pub bot_alias_next_top: u64,
    pub bot_alias_fwd_mismatches: u64,
}

impl EagerTransitionAudit {
    pub fn add_assign(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.ties += o.ties;
        self.strict_top_total += o.strict_top_total;
        self.strict_bot_total += o.strict_bot_total;
        self.fresh_entries += o.fresh_entries;
        self.self_match_unmarked += o.self_match_unmarked;
        self.self_match_marked_terminal += o.self_match_marked_terminal;

        self.tie_from_fresh += o.tie_from_fresh;
        self.tie_from_top_settled_k1 += o.tie_from_top_settled_k1;
        self.tie_from_top_settled_kge2 += o.tie_from_top_settled_kge2;
        self.tie_from_top_alias += o.tie_from_top_alias;
        self.tie_from_bot_settled_k1 += o.tie_from_bot_settled_k1;
        self.tie_from_bot_settled_kge2 += o.tie_from_bot_settled_kge2;
        self.tie_from_bot_alias += o.tie_from_bot_alias;

        self.tie_v_holds_fresh += o.tie_v_holds_fresh;
        self.tie_v_fails_fresh += o.tie_v_fails_fresh;
        self.tie_v_holds_from_top += o.tie_v_holds_from_top;
        self.tie_v_fails_from_top += o.tie_v_fails_from_top;
        self.tie_v_holds_from_bot += o.tie_v_holds_from_bot;
        self.tie_v_fails_from_bot += o.tie_v_fails_from_bot;

        self.tie_alias_none += o.tie_alias_none;
        self.tie_alias_top_only += o.tie_alias_top_only;
        self.tie_alias_bot_only += o.tie_alias_bot_only;
        self.tie_alias_both_marked += o.tie_alias_both_marked;
        self.tie_alias_both_unmarked += o.tie_alias_both_unmarked;

        self.tie_next_tie += o.tie_next_tie;
        self.tie_next_top += o.tie_next_top;
        self.tie_next_bot += o.tie_next_bot;
        self.tie_next_unmarked_close += o.tie_next_unmarked_close;
        self.tie_next_terminal_mark += o.tie_next_terminal_mark;

        self.tie_streaks += o.tie_streaks;
        self.tie_width1_both += o.tie_width1_both;
        self.tie_streak_width1_all += o.tie_streak_width1_all;
        self.tie_streak_prefix_cert_exact += o.tie_streak_prefix_cert_exact;
        self.tie_streak_prefix_cert_mismatch += o.tie_streak_prefix_cert_mismatch;
        self.tie_streak_exit_top += o.tie_streak_exit_top;
        self.tie_streak_exit_bot += o.tie_streak_exit_bot;
        self.tie_streak_exit_mark += o.tie_streak_exit_mark;
        self.tie_streak_exit_unmarked_close += o.tie_streak_exit_unmarked_close;
        self.tie_cross_disjoint_streaks += o.tie_cross_disjoint_streaks;
        self.tie_dependent_streaks += o.tie_dependent_streaks;
        for i in 0..5 {
            self.tie_reuse_lag[i] += o.tie_reuse_lag[i];
        }

        self.top_k1_phases += o.top_k1_phases;
        self.top_kge2_phases += o.top_kge2_phases;
        self.top_interior_cuts += o.top_interior_cuts;
        self.top_k1_alias_break += o.top_k1_alias_break;
        self.top_k1_settled_exit_to_tie += o.top_k1_settled_exit_to_tie;
        self.top_k1_settled_exit_to_bot += o.top_k1_settled_exit_to_bot;
        self.top_kge2_alias_break += o.top_kge2_alias_break;
        self.top_kge2_settled_exit_to_tie += o.top_kge2_settled_exit_to_tie;
        self.top_kge2_settled_exit_to_bot += o.top_kge2_settled_exit_to_bot;
        self.top_alias_next_same += o.top_alias_next_same;
        self.top_alias_next_tie += o.top_alias_next_tie;
        self.top_alias_next_bot += o.top_alias_next_bot;
        self.top_alias_fwd_mismatches += o.top_alias_fwd_mismatches;
        self.top_loser1_v_holds_fresh += o.top_loser1_v_holds_fresh;
        self.top_loser1_v_fails_fresh += o.top_loser1_v_fails_fresh;
        self.top_loser1_v_holds_from_bot += o.top_loser1_v_holds_from_bot;
        self.top_loser1_v_fails_from_bot += o.top_loser1_v_fails_from_bot;

        self.bot_k1_phases += o.bot_k1_phases;
        self.bot_kge2_phases += o.bot_kge2_phases;
        self.bot_interior_cuts += o.bot_interior_cuts;
        self.bot_k1_alias_break += o.bot_k1_alias_break;
        self.bot_k1_settled_exit_to_tie += o.bot_k1_settled_exit_to_tie;
        self.bot_k1_settled_exit_to_top += o.bot_k1_settled_exit_to_top;
        self.bot_kge2_alias_break += o.bot_kge2_alias_break;
        self.bot_kge2_settled_exit_to_tie += o.bot_kge2_settled_exit_to_tie;
        self.bot_kge2_settled_exit_to_top += o.bot_kge2_settled_exit_to_top;
        self.bot_alias_next_same += o.bot_alias_next_same;
        self.bot_alias_next_tie += o.bot_alias_next_tie;
        self.bot_alias_next_top += o.bot_alias_next_top;
        self.bot_alias_fwd_mismatches += o.bot_alias_fwd_mismatches;
    }

    pub fn assert_conservation(&self) {
        assert_eq!(
            self.cells,
            self.ties + self.strict_top_total + self.strict_bot_total,
            "cells must equal ties + strict_top + strict_bot"
        );
        assert_eq!(
            self.ties,
            self.tie_from_fresh
                + self.tie_from_top_settled_k1
                + self.tie_from_top_settled_kge2
                + self.tie_from_top_alias
                + self.tie_from_bot_settled_k1
                + self.tie_from_bot_settled_kge2
                + self.tie_from_bot_alias,
            "tie arrival classes must sum to ties"
        );
        assert_eq!(
            self.ties,
            self.tie_alias_none
                + self.tie_alias_top_only
                + self.tie_alias_bot_only
                + self.tie_alias_both_marked
                + self.tie_alias_both_unmarked,
            "tie alias classes must sum to ties"
        );
        assert_eq!(
            self.ties,
            self.tie_next_tie
                + self.tie_next_top
                + self.tie_next_bot
                + self.tie_next_unmarked_close
                + self.tie_next_terminal_mark,
            "tie next-step outcomes must sum to ties"
        );
        assert_eq!(
            self.tie_streaks,
            self.tie_streak_exit_top
                + self.tie_streak_exit_bot
                + self.tie_streak_exit_mark
                + self.tie_streak_exit_unmarked_close,
            "tie streak exits must sum to tie streaks"
        );
        assert_eq!(
            self.tie_streaks,
            self.tie_cross_disjoint_streaks + self.tie_dependent_streaks,
            "disjoint + dependent streaks must equal tie_streaks"
        );
        assert_eq!(
            self.strict_top_total,
            self.top_k1_phases + self.top_kge2_phases + self.top_interior_cuts,
            "top phase cuts must sum to strict_top_total"
        );
        assert_eq!(
            self.top_k1_phases,
            self.top_k1_alias_break
                + self.top_k1_settled_exit_to_tie
                + self.top_k1_settled_exit_to_bot,
            "top k=1 exits must sum to top_k1_phases"
        );
        assert_eq!(
            self.top_kge2_phases,
            self.top_kge2_alias_break
                + self.top_kge2_settled_exit_to_tie
                + self.top_kge2_settled_exit_to_bot,
            "top k>=2 exits must sum to top_kge2_phases"
        );
        assert_eq!(
            self.top_k1_alias_break + self.top_kge2_alias_break,
            self.top_alias_next_same + self.top_alias_next_tie + self.top_alias_next_bot,
            "top alias next outcomes must sum to top alias breaks"
        );
        assert_eq!(
            self.strict_bot_total,
            self.bot_k1_phases + self.bot_kge2_phases + self.bot_interior_cuts,
            "bot phase cuts must sum to strict_bot_total"
        );
        assert_eq!(
            self.bot_k1_phases,
            self.bot_k1_alias_break
                + self.bot_k1_settled_exit_to_tie
                + self.bot_k1_settled_exit_to_top,
            "bot k=1 exits must sum to bot_k1_phases"
        );
        assert_eq!(
            self.bot_kge2_phases,
            self.bot_kge2_alias_break
                + self.bot_kge2_settled_exit_to_tie
                + self.bot_kge2_settled_exit_to_top,
            "bot k>=2 exits must sum to bot_kge2_phases"
        );
        assert_eq!(
            self.bot_k1_alias_break + self.bot_kge2_alias_break,
            self.bot_alias_next_same + self.bot_alias_next_tie + self.bot_alias_next_top,
            "bot alias next outcomes must sum to bot alias breaks"
        );
        assert_eq!(self.tie_v_fails_fresh, 0, "V must ALWAYS hold on eager fresh tie");
        assert_eq!(
            self.tie_v_fails_from_top, 0,
            "V must ALWAYS hold on eager top-winner exit -> tie"
        );
        assert_eq!(
            self.top_loser1_v_fails_fresh, 0,
            "V must ALWAYS hold on eager fresh top-winner loser 1"
        );
        assert_eq!(
            self.top_alias_fwd_mismatches, 0,
            "top alias register forwarding must be 100% exact"
        );
        assert_eq!(
            self.bot_alias_fwd_mismatches, 0,
            "bot alias register forwarding must be 100% exact"
        );
    }
}

/// Complete exact transition-edge audit for lazy `induce_lazy_splice` (#2946).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LazyTransitionAudit {
    pub letters: u64,
    pub cells: u64,
    pub ties: u64,
    pub strict_top_total: u64,
    pub strict_bot_total: u64,
    pub self_match_unmarked_entry: u64,
    pub self_match_unmarked_settled: u64,
    pub self_match_marked_terminal: u64,

    // Lazy read/settle/pool activity
    pub read_top_settled_direct: u64,
    pub read_top_stream_tag_hit: u64,
    pub read_top_stream_raw: u64,
    pub read_bot_settled_direct: u64,
    pub read_bot_stream_tag_hit: u64,
    pub read_bot_stream_raw: u64,
    pub settle_top_calls: u64,
    pub settle_bot_calls: u64,
    pub take_from_free: u64,
    pub take_from_bump: u64,
    pub give_calls: u64,

    // Lazy tie settlement status at fresh entry + non-fresh entry
    pub tie_fresh_both_settled: u64,
    pub tie_fresh_top_unsettled_only: u64,
    pub tie_fresh_bot_unsettled_only: u64,
    pub tie_fresh_both_unsettled: u64,
    pub tie_from_top_exit: u64,
    pub tie_from_bot_exit: u64,

    // Loaded-width invariant V: base[ts+4] == rb on lazy ties
    pub tie_v_holds_fresh_settled_bot: u64,
    pub tie_v_fails_fresh_settled_bot: u64,
    pub tie_v_holds_fresh_newly_settled_bot: u64,
    pub tie_v_fails_fresh_newly_settled_bot: u64,
    pub tie_v_holds_from_top_settled: u64,
    pub tie_v_fails_from_top_settled: u64,
    pub tie_v_holds_from_top_stream_raw: u64,
    pub tie_v_fails_from_top_stream_raw: u64,
    pub tie_v_holds_from_bot: u64,
    pub tie_v_fails_from_bot: u64,

    // Physical direct vs lazy TAG-redirected tie aliases
    pub tie_alias_direct_top_only: u64,
    pub tie_alias_direct_bot_only: u64,
    pub tie_alias_direct_both: u64,
    /// Top side had na == 0, yet BPAD[k] resolved to TAG | ts (the just-written tie survivor!).
    pub tie_alias_tag_top: u64,
    /// Bottom side had nb == 0, yet BPAD[kb] resolved to TAG | bs (the just-written tie survivor!).
    pub tie_alias_tag_bot: u64,
    /// Combined resolved alias classes (must match eager identically!):
    pub tie_alias_resolved_none: u64,
    pub tie_alias_resolved_top_only: u64,
    pub tie_alias_resolved_bot_only: u64,
    pub tie_alias_resolved_both: u64,

    // Lazy settled-slot tie streaks (both fronts from existing slots, na != 0 && nb != 0)
    pub lazy_settled_tie_streaks: u64,
    pub lazy_settled_tie_cuts: u64,
    pub lazy_settled_tie_exit_width_diverge: u64,
    pub lazy_settled_tie_exit_stream_zero: u64,
    pub lazy_settled_tie_exit_closure: u64,

    // Lazy strict top-winner transitions
    pub top_k1_stream_zero: u64,
    pub top_k1_alias_break: u64,
    pub top_k1_settled_exit_to_tie: u64,
    pub top_k1_settled_exit_to_bot: u64,
    pub top_kge2_phases: u64,
    pub top_interior_cuts: u64,
    pub top_kge2_stream_zero: u64,
    pub top_kge2_alias_break: u64,
    pub top_kge2_settled_exit_to_tie: u64,
    pub top_kge2_settled_exit_to_bot: u64,
    pub top_stream_zero_tag_hit: u64,
    pub top_stream_zero_raw: u64,
    pub top_stream_zero_tag_alias_bs0: u64,
    pub top_stream_zero_next_same: u64,
    pub top_stream_zero_next_tie: u64,
    pub top_stream_zero_next_bot: u64,

    // Lazy strict bottom-winner transitions
    pub bot_k1_stream_zero: u64,
    pub bot_k1_alias_break: u64,
    pub bot_k1_settled_exit_to_tie: u64,
    pub bot_k1_settled_exit_to_top: u64,
    pub bot_kge2_phases: u64,
    pub bot_interior_cuts: u64,
    pub bot_kge2_stream_zero: u64,
    pub bot_kge2_alias_break: u64,
    pub bot_kge2_settled_exit_to_tie: u64,
    pub bot_kge2_settled_exit_to_top: u64,
    pub bot_stream_zero_tag_hit: u64,
    pub bot_stream_zero_raw: u64,
    pub bot_stream_zero_tag_alias_ts0: u64,
    pub bot_stream_zero_next_same: u64,
    pub bot_stream_zero_next_tie: u64,
    pub bot_stream_zero_next_top: u64,
}

impl LazyTransitionAudit {
    pub fn add_assign(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.ties += o.ties;
        self.strict_top_total += o.strict_top_total;
        self.strict_bot_total += o.strict_bot_total;
        self.self_match_unmarked_entry += o.self_match_unmarked_entry;
        self.self_match_unmarked_settled += o.self_match_unmarked_settled;
        self.self_match_marked_terminal += o.self_match_marked_terminal;

        self.read_top_settled_direct += o.read_top_settled_direct;
        self.read_top_stream_tag_hit += o.read_top_stream_tag_hit;
        self.read_top_stream_raw += o.read_top_stream_raw;
        self.read_bot_settled_direct += o.read_bot_settled_direct;
        self.read_bot_stream_tag_hit += o.read_bot_stream_tag_hit;
        self.read_bot_stream_raw += o.read_bot_stream_raw;
        self.settle_top_calls += o.settle_top_calls;
        self.settle_bot_calls += o.settle_bot_calls;
        self.take_from_free += o.take_from_free;
        self.take_from_bump += o.take_from_bump;
        self.give_calls += o.give_calls;

        self.tie_fresh_both_settled += o.tie_fresh_both_settled;
        self.tie_fresh_top_unsettled_only += o.tie_fresh_top_unsettled_only;
        self.tie_fresh_bot_unsettled_only += o.tie_fresh_bot_unsettled_only;
        self.tie_fresh_both_unsettled += o.tie_fresh_both_unsettled;
        self.tie_from_top_exit += o.tie_from_top_exit;
        self.tie_from_bot_exit += o.tie_from_bot_exit;

        self.tie_v_holds_fresh_settled_bot += o.tie_v_holds_fresh_settled_bot;
        self.tie_v_fails_fresh_settled_bot += o.tie_v_fails_fresh_settled_bot;
        self.tie_v_holds_fresh_newly_settled_bot += o.tie_v_holds_fresh_newly_settled_bot;
        self.tie_v_fails_fresh_newly_settled_bot += o.tie_v_fails_fresh_newly_settled_bot;
        self.tie_v_holds_from_top_settled += o.tie_v_holds_from_top_settled;
        self.tie_v_fails_from_top_settled += o.tie_v_fails_from_top_settled;
        self.tie_v_holds_from_top_stream_raw += o.tie_v_holds_from_top_stream_raw;
        self.tie_v_fails_from_top_stream_raw += o.tie_v_fails_from_top_stream_raw;
        self.tie_v_holds_from_bot += o.tie_v_holds_from_bot;
        self.tie_v_fails_from_bot += o.tie_v_fails_from_bot;

        self.tie_alias_direct_top_only += o.tie_alias_direct_top_only;
        self.tie_alias_direct_bot_only += o.tie_alias_direct_bot_only;
        self.tie_alias_direct_both += o.tie_alias_direct_both;
        self.tie_alias_tag_top += o.tie_alias_tag_top;
        self.tie_alias_tag_bot += o.tie_alias_tag_bot;
        self.tie_alias_resolved_none += o.tie_alias_resolved_none;
        self.tie_alias_resolved_top_only += o.tie_alias_resolved_top_only;
        self.tie_alias_resolved_bot_only += o.tie_alias_resolved_bot_only;
        self.tie_alias_resolved_both += o.tie_alias_resolved_both;

        self.lazy_settled_tie_streaks += o.lazy_settled_tie_streaks;
        self.lazy_settled_tie_cuts += o.lazy_settled_tie_cuts;
        self.lazy_settled_tie_exit_width_diverge += o.lazy_settled_tie_exit_width_diverge;
        self.lazy_settled_tie_exit_stream_zero += o.lazy_settled_tie_exit_stream_zero;
        self.lazy_settled_tie_exit_closure += o.lazy_settled_tie_exit_closure;

        self.top_k1_stream_zero += o.top_k1_stream_zero;
        self.top_k1_alias_break += o.top_k1_alias_break;
        self.top_k1_settled_exit_to_tie += o.top_k1_settled_exit_to_tie;
        self.top_k1_settled_exit_to_bot += o.top_k1_settled_exit_to_bot;
        self.top_kge2_phases += o.top_kge2_phases;
        self.top_interior_cuts += o.top_interior_cuts;
        self.top_kge2_stream_zero += o.top_kge2_stream_zero;
        self.top_kge2_alias_break += o.top_kge2_alias_break;
        self.top_kge2_settled_exit_to_tie += o.top_kge2_settled_exit_to_tie;
        self.top_kge2_settled_exit_to_bot += o.top_kge2_settled_exit_to_bot;
        self.top_stream_zero_tag_hit += o.top_stream_zero_tag_hit;
        self.top_stream_zero_raw += o.top_stream_zero_raw;
        self.top_stream_zero_tag_alias_bs0 += o.top_stream_zero_tag_alias_bs0;
        self.top_stream_zero_next_same += o.top_stream_zero_next_same;
        self.top_stream_zero_next_tie += o.top_stream_zero_next_tie;
        self.top_stream_zero_next_bot += o.top_stream_zero_next_bot;

        self.bot_k1_stream_zero += o.bot_k1_stream_zero;
        self.bot_k1_alias_break += o.bot_k1_alias_break;
        self.bot_k1_settled_exit_to_tie += o.bot_k1_settled_exit_to_tie;
        self.bot_k1_settled_exit_to_top += o.bot_k1_settled_exit_to_top;
        self.bot_kge2_phases += o.bot_kge2_phases;
        self.bot_interior_cuts += o.bot_interior_cuts;
        self.bot_kge2_stream_zero += o.bot_kge2_stream_zero;
        self.bot_kge2_alias_break += o.bot_kge2_alias_break;
        self.bot_kge2_settled_exit_to_tie += o.bot_kge2_settled_exit_to_tie;
        self.bot_kge2_settled_exit_to_top += o.bot_kge2_settled_exit_to_top;
        self.bot_stream_zero_tag_hit += o.bot_stream_zero_tag_hit;
        self.bot_stream_zero_raw += o.bot_stream_zero_raw;
        self.bot_stream_zero_tag_alias_ts0 += o.bot_stream_zero_tag_alias_ts0;
        self.bot_stream_zero_next_same += o.bot_stream_zero_next_same;
        self.bot_stream_zero_next_tie += o.bot_stream_zero_next_tie;
        self.bot_stream_zero_next_top += o.bot_stream_zero_next_top;
    }

    pub fn assert_conservation(&self) {
        assert_eq!(
            self.cells,
            self.ties + self.strict_top_total + self.strict_bot_total,
            "lazy cells must equal ties + strict_top + strict_bot"
        );
        assert_eq!(
            self.ties,
            self.tie_fresh_both_settled
                + self.tie_fresh_top_unsettled_only
                + self.tie_fresh_bot_unsettled_only
                + self.tie_fresh_both_unsettled
                + self.tie_from_top_exit
                + self.tie_from_bot_exit,
            "lazy tie arrival classes must sum to ties"
        );
        assert_eq!(
            self.ties,
            self.tie_alias_resolved_none
                + self.tie_alias_resolved_top_only
                + self.tie_alias_resolved_bot_only
                + self.tie_alias_resolved_both,
            "lazy resolved tie aliases must sum to ties"
        );
        assert_eq!(
            self.tie_v_fails_fresh_settled_bot, 0,
            "V must ALWAYS hold on lazy fresh tie with pre-existing bottom slot"
        );
        assert_eq!(
            self.tie_v_fails_from_top_settled, 0,
            "V must ALWAYS hold on lazy top-winner settled exit -> tie"
        );
        let top_k1 = self.top_k1_stream_zero
            + self.top_k1_alias_break
            + self.top_k1_settled_exit_to_tie
            + self.top_k1_settled_exit_to_bot;
        assert_eq!(
            self.strict_top_total,
            top_k1 + self.top_kge2_phases + self.top_interior_cuts,
            "lazy top phase cuts must sum to strict_top_total"
        );
        assert_eq!(
            self.top_kge2_phases,
            self.top_kge2_stream_zero
                + self.top_kge2_alias_break
                + self.top_kge2_settled_exit_to_tie
                + self.top_kge2_settled_exit_to_bot,
            "lazy top k>=2 exits must sum to top_kge2_phases"
        );
        assert_eq!(
            self.top_k1_stream_zero + self.top_kge2_stream_zero,
            self.top_stream_zero_tag_hit + self.top_stream_zero_raw,
            "lazy top stream exits must split into tag_hit + raw"
        );
        assert_eq!(
            self.top_k1_stream_zero + self.top_kge2_stream_zero,
            self.top_stream_zero_next_same
                + self.top_stream_zero_next_tie
                + self.top_stream_zero_next_bot,
            "lazy top stream exit next outcomes must sum"
        );
        let bot_k1 = self.bot_k1_stream_zero
            + self.bot_k1_alias_break
            + self.bot_k1_settled_exit_to_tie
            + self.bot_k1_settled_exit_to_top;
        assert_eq!(
            self.strict_bot_total,
            bot_k1 + self.bot_kge2_phases + self.bot_interior_cuts,
            "lazy bot phase cuts must sum to strict_bot_total"
        );
        assert_eq!(
            self.bot_kge2_phases,
            self.bot_kge2_stream_zero
                + self.bot_kge2_alias_break
                + self.bot_kge2_settled_exit_to_tie
                + self.bot_kge2_settled_exit_to_top,
            "lazy bot k>=2 exits must sum to bot_kge2_phases"
        );
        assert_eq!(
            self.bot_k1_stream_zero + self.bot_kge2_stream_zero,
            self.bot_stream_zero_tag_hit + self.bot_stream_zero_raw,
            "lazy bot stream exits must split into tag_hit + raw"
        );
        assert_eq!(
            self.bot_k1_stream_zero + self.bot_kge2_stream_zero,
            self.bot_stream_zero_next_same
                + self.bot_stream_zero_next_tie
                + self.bot_stream_zero_next_top,
            "lazy bot stream exit next outcomes must sum"
        );
    }
}

/// Elementary cut record for step-by-step equivalence checking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutEvent {
    pub dir: i8, // 0 = tie, 1 = top > bot, -1 = bot > top
    pub ra: u32,
    pub rb: u32,
    pub aw: u64,
    pub bw: u64,
    pub cw: u64,
}

#[derive(Default)]
pub struct AuditKernel {
    buf: Vec<u8>,
    lay: Layout,
    letters: usize,
    arena_end: usize,
    rule_end: usize,
    lz: Lazy,
}

impl AuditKernel {
    pub fn arena_bytes(&self) -> &[u8] {
        &self.buf[self.lay.arena + BYTES as usize + 256 + 16..self.arena_end]
    }

    pub fn rule_bytes(&self) -> &[u8] {
        &self.buf[self.lay.rules..self.rule_end]
    }

    pub fn lz_peak(&self) -> usize {
        self.lz.peak
    }

    pub fn slots(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << 24 || p as usize >= n {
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
        let bcap = letters * BSLOT;
        let tops = PAD;
        let bots = BPAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        if allocation >= u32::MAX as usize {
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
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = vec![0; allocation];
        }
        if out.len() < bots + bcap + GAP {
            out.resize(bots + bcap + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
            cnt[k] = (lay.bots + cnt[k] as usize * BSLOT) as u32;
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let first = lay.arena as u64 + BYTES as u64;
        let mut t = PAD;
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr) => {{
                    let (lam, c): (u64, usize) = ($lam as u64, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = (k + BSLOT) as u32;
                    let lw = 1 | (first + c as u64) << 32;
                    wr64(base, t, t.wrapping_sub(SLOT) as u32 as u64 | lam << 32);
                    wr64(base, t + 8, lw);
                    wr_other(base, t, k);
                    wr64(
                        bb,
                        k,
                        k.wrapping_sub(BSLOT) as u32 as u64 | (t as u64) << 32,
                    );
                    t += SLOT;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz);
                    }
                    let tz = t;
                    letter!(1u32, cz);
                    wr32(base, tz + 8, 1 | MARK);
                    if total - off > 1 {
                        letter!(total - off - 1, cz);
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
                letter!(lam, c);
            }
            wr32(base, PAD, PAD as u32);
            wr32(bb, lay.bots, lay.bots as u32);
        }
        Ok(())
    }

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

    /// Scalar eager control with optional cut-event trace for step-by-step equivalence checking.
    pub fn trace_eager_control(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut trace: Option<&mut Vec<CutEvent>>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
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
                    let dir = if ra == rb {
                        0
                    } else if ra > rb {
                        1
                    } else {
                        -1
                    };
                    if let Some(tr) = trace.as_deref_mut() {
                        tr.push(CutEvent {
                            dir,
                            ra: ra as u32,
                            rb: rb as u32,
                            aw,
                            bw,
                            cw,
                        });
                    }
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        let p = rd32(bb, bs);
                        wr32(bb, fb, p);
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ra -= rb;
                        bs = fb;
                        let s = nb;
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    } else {
                        let p = rd32(base, ts);
                        wr32(base, fa, p);
                        wr32(base, ts, fa as u32);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        rb -= ra;
                        ts = fa;
                        let s = na;
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }
            }
        }
    }

    /// Exact transition-audited mirror of `#2946`'s `induce_cells_splice_geo`.
    /// Records every transition edge, verifies `V`, alias register forwarding, and tie-streak
    /// width-prefix certificates on every streak, and optionally records a cut-by-cut trace.
    pub fn audit_eager_splice(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut trace: Option<&mut Vec<CutEvent>>,
    ) -> Result<(u32, u32, usize, EagerTransitionAudit), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let mut st = EagerTransitionAudit {
            letters: rr as u64,
            ..Default::default()
        };

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Arrival {
            Fresh,
            TopSettledK1,
            TopSettledKge2,
            TopAlias,
            BotSettledK1,
            BotSettledKge2,
            BotAlias,
        }

        // Tie streak state (active while consecutive ties occur)
        let mut in_tie_streak = false;
        let mut streak_step = 0u64;
        let mut streak_all_w1 = true;
        let mut streak_prefix_expected = 0u64;
        let mut streak_dependent = false;
        // Maps survivor slot (top_slot `ts`, bottom_slot `bs`) -> 1-based step index inside streak
        let mut streak_surv_top: HashMap<usize, u64> = HashMap::new();
        let mut streak_surv_bot: HashMap<usize, u64> = HashMap::new();
        let mut prev_was_tie = false;

        // Pending alias-break outcome check (dir: 1 = top alias, -1 = bot alias)
        let mut pending_alias_dir: i8 = 0;

        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);

            macro_rules! make_word {
                ($a:expr, $b:expr, $dir:expr, $ra:expr, $rb:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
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
                    let cw = len | (word as u64) << 32;
                    if let Some(tr) = trace.as_deref_mut() {
                        tr.push(CutEvent {
                            dir: $dir,
                            ra: $ra as u32,
                            rb: $rb as u32,
                            aw: $a,
                            bw: $b,
                            cw,
                        });
                    }
                    cw
                }};
            }

            // Close an active tie streak when a non-tie outcome occurs.
            // exit_kind: 1 = top, -1 = bot, 2 = unmarked close, 3 = terminal mark
            let close_tie_streak = |exit_kind: i8,
                                    in_streak: &mut bool,
                                    step: &mut u64,
                                    all_w1: &mut bool,
                                    prefix_exp: &mut u64,
                                    dep: &mut bool,
                                    st: &mut EagerTransitionAudit,
                                    m_top: &mut HashMap<usize, u64>,
                                    m_bot: &mut HashMap<usize, u64>| {
                if *in_streak {
                    st.tie_streaks += 1;
                    if *all_w1 {
                        st.tie_streak_width1_all += 1;
                    }
                    if *dep {
                        st.tie_dependent_streaks += 1;
                    } else {
                        st.tie_cross_disjoint_streaks += 1;
                    }
                    // Width-prefix certificate: before a common-front closure, the streak length
                    // must equal the matched width prefix of the two tails read at streak start.
                    // If the streak stopped early at closure, `prefix_exp` was capped at closure.
                    if *step == *prefix_exp {
                        st.tie_streak_prefix_cert_exact += 1;
                    } else {
                        st.tie_streak_prefix_cert_mismatch += 1;
                    }
                    match exit_kind {
                        1 => st.tie_streak_exit_top += 1,
                        -1 => st.tie_streak_exit_bot += 1,
                        2 => st.tie_streak_exit_unmarked_close += 1,
                        3 => st.tie_streak_exit_mark += 1,
                        _ => unreachable!(),
                    }
                    *in_streak = false;
                    *step = 0;
                    *all_w1 = true;
                    *prefix_exp = 0;
                    *dep = false;
                    m_top.clear();
                    m_bot.clear();
                }
            };

            // Compute the matched width prefix of the two live tails starting at `(fa, fb)`
            // before closure, using ONLY widths read at streak start (09:20Z §2 certificate).
            // NOTE: when the first tie arrives after a strict cut (not `'fresh`), `fa` / `fb`
            // are already loaded in `(ra, rb)` while `ts` may be a promised slot with stale
            // width; step 1 has `(ra, rb)` equal, and subsequent steps follow `(na, nb)` using
            // the live widths at streak start. Wait: after step 1 of a tie, no remaining width
            // in the tails changes! Only when a tail element equals `ts` (which has width `rb`
            // after step 1's write) does a stale `ts` get refreshed to `rb == ra`.
            let compute_width_prefix =
                |cur_na: usize, cur_nb: usize, cur_ts: usize, cur_bs: usize, cur_r: u64| -> u64 {
                    // Step 1 is already known to be a tie (width `cur_r`).
                    // Walk inward from `(cur_na, cur_nb)` counting matched widths before closure.
                    // In memory at streak start (before step 1 writes `ts` and `bb[bs]`), the
                    // logical width of every remaining position is already its current slot width
                    // EXCEPT `cur_ts` (if arrival was from `rb > ra`, `cur_ts+4` is stale and its
                    // true post-step-1 width is `cur_r`), and `cur_bs` (whose `bb[cur_bs].top`
                    // becomes `cur_ts` with width `cur_r`). Also simulate identity renaming on the
                    // fly ONLY to detect common-front closure `bs_i == fb_i` (09:20Z §2 states:
                    // "until the matched prefix ends or a common-front closure is reached").
                    let mut len = 1u64;
                    let mut a = cur_na;
                    let mut b = cur_nb;
                    // Track renamed survivor pairs for closure detection (tiny: only active on
                    // ties within this streak, typically 1..20 steps).
                    // Top slot -> current bottom mate; bottom slot -> current top mate.
                    let mut top_mate: HashMap<usize, usize> = HashMap::new();
                    let mut bot_mate: HashMap<usize, usize> = HashMap::new();
                    let mut slot_w: HashMap<usize, u64> = HashMap::new();
                    top_mate.insert(cur_ts, cur_bs);
                    bot_mate.insert(cur_bs, cur_ts);
                    slot_w.insert(cur_ts, cur_r);
                    loop {
                        let bs_a = top_mate
                            .get(&a)
                            .copied()
                            .unwrap_or_else(|| rd_other(base, a));
                        if bs_a == b {
                            // Common-front closure reached!
                            break;
                        }
                        let ts_b = bot_mate
                            .get(&b)
                            .copied()
                            .unwrap_or_else(|| rd_bottom(bb, b).1);
                        let wa = slot_w
                            .get(&a)
                            .copied()
                            .unwrap_or_else(|| rd32(base, a + 4) as u64);
                        let wb = slot_w
                            .get(&ts_b)
                            .copied()
                            .unwrap_or_else(|| rd32(base, ts_b + 4) as u64);
                        if wa != wb {
                            break;
                        }
                        len += 1;
                        // Advance through tie (a, b): survivor sits at (ts_b, bs_a) with width wa.
                        top_mate.insert(ts_b, bs_a);
                        bot_mate.insert(bs_a, ts_b);
                        slot_w.insert(ts_b, wa);
                        a = rd32(base, a) as usize;
                        b = rd_bottom(bb, b).0;
                    }
                    len
                };

            'fresh: loop {
                st.fresh_entries += 1;
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        st.self_match_marked_terminal += 1;
                        if prev_was_tie {
                            st.tie_next_terminal_mark += 1;
                        }
                        close_tie_streak(
                            3,
                            &mut in_tie_streak,
                            &mut streak_step,
                            &mut streak_all_w1,
                            &mut streak_prefix_expected,
                            &mut streak_dependent,
                            &mut st,
                            &mut streak_surv_top,
                            &mut streak_surv_bot,
                        );
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        st.cells = cells as u64;
                        st.assert_conservation();
                        return Ok(((aw >> 32) as u32, aw as u32, cells, st));
                    }
                    st.self_match_unmarked += 1;
                    if prev_was_tie {
                        st.tie_next_unmarked_close += 1;
                        prev_was_tie = false;
                    }
                    close_tie_streak(
                        2,
                        &mut in_tie_streak,
                        &mut streak_step,
                        &mut streak_all_w1,
                        &mut streak_prefix_expected,
                        &mut streak_dependent,
                        &mut st,
                        &mut streak_surv_top,
                        &mut streak_surv_bot,
                    );
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }

                let mut arrival = Arrival::Fresh;
                loop {
                    if pending_alias_dir == 1 {
                        pending_alias_dir = 0;
                        if ra == rb {
                            st.top_alias_next_tie += 1;
                        } else if ra > rb {
                            st.top_alias_next_same += 1;
                        } else {
                            st.top_alias_next_bot += 1;
                        }
                    } else if pending_alias_dir == -1 {
                        pending_alias_dir = 0;
                        if ra == rb {
                            st.bot_alias_next_tie += 1;
                        } else if rb > ra {
                            st.bot_alias_next_same += 1;
                        } else {
                            st.bot_alias_next_top += 1;
                        }
                    }

                    if ra == rb {
                        st.ties += 1;
                        if ra == 1 {
                            st.tie_width1_both += 1;
                        }
                        if prev_was_tie {
                            st.tie_next_tie += 1;
                        }
                        prev_was_tie = true;

                        match arrival {
                            Arrival::Fresh => st.tie_from_fresh += 1,
                            Arrival::TopSettledK1 => st.tie_from_top_settled_k1 += 1,
                            Arrival::TopSettledKge2 => st.tie_from_top_settled_kge2 += 1,
                            Arrival::TopAlias => st.tie_from_top_alias += 1,
                            Arrival::BotSettledK1 => st.tie_from_bot_settled_k1 += 1,
                            Arrival::BotSettledKge2 => st.tie_from_bot_settled_kge2 += 1,
                            Arrival::BotAlias => st.tie_from_bot_alias += 1,
                        }

                        // Check loaded-width invariant V: base[ts+4] == rb
                        let mem_w = rd32(base, ts + 4) as u64;
                        let v_ok = mem_w == rb;
                        match arrival {
                            Arrival::Fresh => {
                                if v_ok {
                                    st.tie_v_holds_fresh += 1;
                                } else {
                                    st.tie_v_fails_fresh += 1;
                                }
                            }
                            Arrival::TopSettledK1
                            | Arrival::TopSettledKge2
                            | Arrival::TopAlias => {
                                if v_ok {
                                    st.tie_v_holds_from_top += 1;
                                } else {
                                    st.tie_v_fails_from_top += 1;
                                }
                            }
                            Arrival::BotSettledK1
                            | Arrival::BotSettledKge2
                            | Arrival::BotAlias => {
                                if v_ok {
                                    st.tie_v_holds_from_bot += 1;
                                } else {
                                    st.tie_v_fails_from_bot += 1;
                                }
                            }
                        }

                        // Tie streak tracking
                        if !in_tie_streak {
                            in_tie_streak = true;
                            streak_step = 1;
                            streak_all_w1 = ra == 1;
                            streak_dependent = false;
                            streak_surv_top.clear();
                            streak_surv_bot.clear();
                            streak_prefix_expected = compute_width_prefix(na, nb, ts, bs, ra);
                        } else {
                            streak_step += 1;
                            if ra != 1 {
                                streak_all_w1 = false;
                            }
                            // Check if current tie consumes a survivor created earlier in this streak
                            let lag_t = streak_surv_top.get(&fa).map(|&s| streak_step - s);
                            let lag_b = streak_surv_bot.get(&fb).map(|&s| streak_step - s);
                            let min_lag = match (lag_t, lag_b) {
                                (Some(a), Some(b)) => Some(a.min(b)),
                                (Some(a), None) => Some(a),
                                (None, Some(b)) => Some(b),
                                (None, None) => None,
                            };
                            if let Some(lag) = min_lag {
                                streak_dependent = true;
                                let bucket = if lag <= 4 { (lag - 1) as usize } else { 4 };
                                st.tie_reuse_lag[bucket] += 1;
                            }
                        }
                        // Record survivor written by this tie: top slot `ts`, bottom slot `bs`
                        streak_surv_top.insert(ts, streak_step);
                        streak_surv_bot.insert(bs, streak_step);

                        let cw = make_word!(aw, bw, 0, ra, rb);

                        // Exact physical alias classification on tie
                        let top_alias = na == ts;
                        let bot_alias = nb == bs;
                        match (top_alias, bot_alias) {
                            (false, false) => st.tie_alias_none += 1,
                            (true, false) => st.tie_alias_top_only += 1,
                            (false, true) => st.tie_alias_bot_only += 1,
                            (true, true) => {
                                if cw as u32 & MARK != 0 {
                                    st.tie_alias_both_marked += 1;
                                } else {
                                    st.tie_alias_both_unmarked += 1;
                                }
                            }
                        }

                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        if prev_was_tie {
                            st.tie_next_top += 1;
                            prev_was_tie = false;
                        }
                        close_tie_streak(
                            1,
                            &mut in_tie_streak,
                            &mut streak_step,
                            &mut streak_all_w1,
                            &mut streak_prefix_expected,
                            &mut streak_dependent,
                            &mut st,
                            &mut streak_surv_top,
                            &mut streak_surv_bot,
                        );
                        // Check V on loser 1 of top-winner phase
                        let mem_w = rd32(base, ts + 4) as u64;
                        match arrival {
                            Arrival::Fresh => {
                                if mem_w == rb {
                                    st.top_loser1_v_holds_fresh += 1;
                                } else {
                                    st.top_loser1_v_fails_fresh += 1;
                                }
                            }
                            Arrival::BotSettledK1
                            | Arrival::BotSettledKge2
                            | Arrival::BotAlias => {
                                if mem_w == rb {
                                    st.top_loser1_v_holds_from_bot += 1;
                                } else {
                                    st.top_loser1_v_fails_from_bot += 1;
                                }
                            }
                            _ => {}
                        }

                        st.strict_top_total += 1;
                        let bs0 = bs;
                        let fb1 = fb;
                        let ts1 = ts;
                        let rb1 = rb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw, 1, ra, rb);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            st.top_k1_phases += 1;
                            st.top_k1_alias_break += 1;
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            // Verify exact register-forwarding theorem at k=1 top alias break:
                            if nb != fb1 || ts != ts1 || rb != rb1 || bw != cw1 {
                                st.top_alias_fwd_mismatches += 1;
                            }
                            arrival = Arrival::TopAlias;
                            pending_alias_dir = 1;
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            st.top_k1_phases += 1;
                            if ra == cur_rb {
                                st.top_k1_settled_exit_to_tie += 1;
                            } else {
                                st.top_k1_settled_exit_to_bot += 1;
                            }
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            arrival = Arrival::TopSettledK1;
                            continue;
                        }
                        st.top_kge2_phases += 1;
                        let fb2 = s;
                        wr64(bb, bs0, fb2 as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            st.strict_top_total += 1;
                            st.top_interior_cuts += 1;
                            let cw = make_word!(aw, cur_bw, 1, ra, cur_rb);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == bs0 {
                                st.top_kge2_alias_break += 1;
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                // Verify exact register-forwarding theorem at k>=2 top alias break:
                                if nb != fb2 || ts != ts1 || rb != rb1 || bw != cw1 {
                                    st.top_alias_fwd_mismatches += 1;
                                }
                                arrival = Arrival::TopAlias;
                                pending_alias_dir = 1;
                                break;
                            }
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                if ra == next_rb {
                                    st.top_kge2_settled_exit_to_tie += 1;
                                } else {
                                    st.top_kge2_settled_exit_to_bot += 1;
                                }
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                arrival = Arrival::TopSettledKge2;
                                break;
                            }
                        }
                    } else {
                        if prev_was_tie {
                            st.tie_next_bot += 1;
                            prev_was_tie = false;
                        }
                        close_tie_streak(
                            -1,
                            &mut in_tie_streak,
                            &mut streak_step,
                            &mut streak_all_w1,
                            &mut streak_prefix_expected,
                            &mut streak_dependent,
                            &mut st,
                            &mut streak_surv_top,
                            &mut streak_surv_bot,
                        );
                        st.strict_bot_total += 1;
                        let ts0 = ts;
                        let fa1 = fa;
                        let bs1 = bs;
                        let ra1 = ra;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw, -1, ra, rb);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == ts0 {
                            st.bot_k1_phases += 1;
                            st.bot_k1_alias_break += 1;
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            // Verify exact register-forwarding theorem at k=1 bot alias break:
                            if na != fa1 || ra != ra1 || aw != cw1 || bs != bs1 {
                                st.bot_alias_fwd_mismatches += 1;
                            }
                            arrival = Arrival::BotAlias;
                            pending_alias_dir = -1;
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            st.bot_k1_phases += 1;
                            if rb == cur_ra {
                                st.bot_k1_settled_exit_to_tie += 1;
                            } else {
                                st.bot_k1_settled_exit_to_top += 1;
                            }
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            arrival = Arrival::BotSettledK1;
                            continue;
                        }
                        st.bot_kge2_phases += 1;
                        let fa2 = s;
                        wr32(base, ts0, fa2 as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            st.strict_bot_total += 1;
                            st.bot_interior_cuts += 1;
                            let cw = make_word!(cur_aw, bw, -1, cur_ra, rb);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == ts0 {
                                st.bot_kge2_alias_break += 1;
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                // Verify exact register-forwarding theorem at k>=2 bot alias break:
                                if na != fa2 || ra != ra1 || aw != cw1 || bs != bs1 {
                                    st.bot_alias_fwd_mismatches += 1;
                                }
                                arrival = Arrival::BotAlias;
                                pending_alias_dir = -1;
                                break;
                            }
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                if rb == next_ra {
                                    st.bot_kge2_settled_exit_to_tie += 1;
                                } else {
                                    st.bot_kge2_settled_exit_to_top += 1;
                                }
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                arrival = Arrival::BotSettledKge2;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Exact transition-audited mirror of `#2946`'s `induce_lazy_splice`.
    pub fn audit_lazy_splice(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut trace: Option<&mut Vec<CutEvent>>,
    ) -> Result<(u32, u32, usize, LazyTransitionAudit), Refusal> {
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
        let mut st = LazyTransitionAudit {
            letters: rr as u64,
            ..Default::default()
        };

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum LazyArrival {
            Fresh,
            TopSettled,
            TopStreamRaw,
            BotExit,
        }

        // Pending tie-alias check across `'fresh` boundary (tracks previous tie's `(ts, bs, na==0, nb==0)`)
        let mut prev_tie_info: Option<(usize, usize, bool, bool)> = None;
        // Track whether we are inside a lazy settled-slot tie streak (both fronts from existing slots)
        let mut in_settled_tie_streak = false;
        // Pending stream-zero exit outcome check: 1 = top stream zero, -1 = bot stream zero
        let mut pending_stream_dir: i8 = 0;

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
                        st.take_from_free += 1;
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        st.take_from_bump += 1;
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    st.give_calls += 1;
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr, $dir:expr, $ra:expr, $rb:expr) => {{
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
                    let cw = len | (word as u64) << 32;
                    if let Some(tr) = trace.as_deref_mut() {
                        tr.push(CutEvent {
                            dir: $dir,
                            ra: $ra as u32,
                            rb: $rb as u32,
                            aw: $a,
                            bw: $b,
                            cw,
                        });
                    }
                    cw
                }};
            }

            // Read top, returning `(resolved_slot_or_0, was_from_stream_raw, was_tag_hit)`
            macro_rules! read_top_audited {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    let mut raw_stream = false;
                    let mut tag_hit = false;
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
                            st.read_top_stream_tag_hit += 1;
                            tag_hit = true;
                            s = (e ^ TAG) as usize;
                        } else {
                            st.read_top_stream_raw += 1;
                            raw_stream = true;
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
                    } else {
                        st.read_top_settled_direct += 1;
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                    (s, raw_stream, tag_hit)
                }};
            }

            macro_rules! read_bottom_audited {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    let mut raw_stream = false;
                    let mut tag_hit = false;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            st.read_bot_stream_tag_hit += 1;
                            tag_hit = true;
                            s = (e ^ TAG) as usize;
                        } else {
                            st.read_bot_stream_raw += 1;
                            raw_stream = true;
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
                    } else {
                        st.read_bot_settled_direct += 1;
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                    (s, raw_stream, tag_hit)
                }};
            }

            'fresh: loop {
                let na_was_zero = na == 0;
                let nb_was_zero = nb == 0;
                let (top_slot, top_raw, top_tag_hit) = read_top_audited!(na, false);
                let (bot_slot, bot_raw, bot_tag_hit) = read_bottom_audited!(nb, false);

                // Resolve previous tie's alias classification (both direct and TAG-redirected!)
                if let Some((prev_ts, prev_bs, prev_na0, prev_nb0)) = prev_tie_info.take() {
                    let top_hit = top_slot != 0 && top_slot == prev_ts;
                    let bot_hit = bot_slot != 0 && bot_slot == prev_bs;
                    if top_hit && prev_na0 {
                        debug_assert!(top_tag_hit);
                        st.tie_alias_tag_top += 1;
                    }
                    if bot_hit && prev_nb0 {
                        debug_assert!(bot_tag_hit);
                        st.tie_alias_tag_bot += 1;
                    }
                    match (top_hit, bot_hit) {
                        (false, false) => st.tie_alias_resolved_none += 1,
                        (true, false) => st.tie_alias_resolved_top_only += 1,
                        (false, true) => st.tie_alias_resolved_bot_only += 1,
                        (true, true) => st.tie_alias_resolved_both += 1,
                    }
                }

                if bs == fb {
                    if in_settled_tie_streak {
                        st.lazy_settled_tie_streaks += 1;
                        st.lazy_settled_tie_exit_closure += 1;
                        in_settled_tie_streak = false;
                    }
                    if aw as u32 & MARK != 0 {
                        st.self_match_marked_terminal += 1;
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.cells = (budget - left) as u64;
                        st.assert_conservation();
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left, st));
                    }
                    if bs & ENTRY == 0 {
                        st.self_match_unmarked_settled += 1;
                        give!(fa, fb);
                    } else {
                        st.self_match_unmarked_entry += 1;
                    }
                    continue 'fresh;
                }

                // If we were in a lazy settled tie streak and either side hit stream `0`,
                // a settled-slot tie loop (no allocations / no bridging store) exits here.
                if in_settled_tie_streak && (na_was_zero || nb_was_zero) {
                    st.lazy_settled_tie_streaks += 1;
                    st.lazy_settled_tie_exit_stream_zero += 1;
                    in_settled_tie_streak = false;
                }

                if bs & ENTRY != 0 {
                    st.settle_top_calls += 1;
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    st.settle_bot_calls += 1;
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }

                let mut arrival = LazyArrival::Fresh;
                loop {
                    if pending_stream_dir == 1 {
                        pending_stream_dir = 0;
                        if ra == rb {
                            st.top_stream_zero_next_tie += 1;
                        } else if ra > rb {
                            st.top_stream_zero_next_same += 1;
                        } else {
                            st.top_stream_zero_next_bot += 1;
                        }
                    } else if pending_stream_dir == -1 {
                        pending_stream_dir = 0;
                        if ra == rb {
                            st.bot_stream_zero_next_tie += 1;
                        } else if rb > ra {
                            st.bot_stream_zero_next_same += 1;
                        } else {
                            st.bot_stream_zero_next_top += 1;
                        }
                    }

                    if ra == rb {
                        st.ties += 1;
                        let mem_w = rd32(base, ts + 4) as u64;
                        let v_ok = mem_w == rb;
                        match arrival {
                            LazyArrival::Fresh => {
                                match (top_raw, bot_raw) {
                                    (false, false) => st.tie_fresh_both_settled += 1,
                                    (true, false) => st.tie_fresh_top_unsettled_only += 1,
                                    (false, true) => st.tie_fresh_bot_unsettled_only += 1,
                                    (true, true) => st.tie_fresh_both_unsettled += 1,
                                }
                                if !bot_raw {
                                    if v_ok {
                                        st.tie_v_holds_fresh_settled_bot += 1;
                                    } else {
                                        st.tie_v_fails_fresh_settled_bot += 1;
                                    }
                                } else if v_ok {
                                    st.tie_v_holds_fresh_newly_settled_bot += 1;
                                } else {
                                    st.tie_v_fails_fresh_newly_settled_bot += 1;
                                }
                                if !na_was_zero && !nb_was_zero {
                                    in_settled_tie_streak = true;
                                    st.lazy_settled_tie_cuts += 1;
                                }
                            }
                            LazyArrival::TopSettled => {
                                st.tie_from_top_exit += 1;
                                if v_ok {
                                    st.tie_v_holds_from_top_settled += 1;
                                } else {
                                    st.tie_v_fails_from_top_settled += 1;
                                }
                            }
                            LazyArrival::TopStreamRaw => {
                                st.tie_from_top_exit += 1;
                                if v_ok {
                                    st.tie_v_holds_from_top_stream_raw += 1;
                                } else {
                                    st.tie_v_fails_from_top_stream_raw += 1;
                                }
                            }
                            LazyArrival::BotExit => {
                                st.tie_from_bot_exit += 1;
                                if v_ok {
                                    st.tie_v_holds_from_bot += 1;
                                } else {
                                    st.tie_v_fails_from_bot += 1;
                                }
                            }
                        }

                        // Record direct physical alias (before resolving na==0 / nb==0 via TAG)
                        let d_top = na != 0 && na == ts;
                        let d_bot = nb != 0 && nb == bs;
                        match (d_top, d_bot) {
                            (true, false) => st.tie_alias_direct_top_only += 1,
                            (false, true) => st.tie_alias_direct_bot_only += 1,
                            (true, true) => st.tie_alias_direct_both += 1,
                            (false, false) => {}
                        }
                        prev_tie_info = Some((ts, bs, na == 0, nb == 0));

                        let cw = make_word!(aw, bw, 0, ra, rb);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        if in_settled_tie_streak {
                            st.lazy_settled_tie_streaks += 1;
                            st.lazy_settled_tie_exit_width_diverge += 1;
                            in_settled_tie_streak = false;
                        }
                        st.strict_top_total += 1;
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw, 1, ra, rb);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            if s == 0 {
                                st.top_k1_stream_zero += 1;
                                let (res_s, was_raw, was_tag) = read_bottom_audited!(0, true);
                                if was_tag {
                                    st.top_stream_zero_tag_hit += 1;
                                    if res_s == bs0 {
                                        st.top_stream_zero_tag_alias_bs0 += 1;
                                    }
                                    arrival = LazyArrival::TopSettled;
                                } else {
                                    debug_assert!(was_raw);
                                    st.top_stream_zero_raw += 1;
                                    arrival = LazyArrival::TopStreamRaw;
                                }
                                pending_stream_dir = 1;
                            } else {
                                st.top_k1_alias_break += 1;
                                let _ = read_bottom_audited!(s, true);
                                arrival = LazyArrival::TopSettled;
                            }
                            continue;
                        }
                        st.read_bot_settled_direct += 1;
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            if ra == cur_rb {
                                st.top_k1_settled_exit_to_tie += 1;
                            } else {
                                st.top_k1_settled_exit_to_bot += 1;
                            }
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            arrival = LazyArrival::TopSettled;
                            continue;
                        }
                        st.top_kge2_phases += 1;
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            st.strict_top_total += 1;
                            st.top_interior_cuts += 1;
                            let cw = make_word!(aw, cur_bw, 1, ra, cur_rb);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 || next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                if next_s == 0 {
                                    st.top_kge2_stream_zero += 1;
                                    let (res_s, was_raw, was_tag) = read_bottom_audited!(0, true);
                                    if was_tag {
                                        st.top_stream_zero_tag_hit += 1;
                                        if res_s == bs0 {
                                            st.top_stream_zero_tag_alias_bs0 += 1;
                                        }
                                        arrival = LazyArrival::TopSettled;
                                    } else {
                                        debug_assert!(was_raw);
                                        st.top_stream_zero_raw += 1;
                                        arrival = LazyArrival::TopStreamRaw;
                                    }
                                    pending_stream_dir = 1;
                                } else {
                                    st.top_kge2_alias_break += 1;
                                    let _ = read_bottom_audited!(next_s, true);
                                    arrival = LazyArrival::TopSettled;
                                }
                                break;
                            }
                            st.read_bot_settled_direct += 1;
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                if ra == next_rb {
                                    st.top_kge2_settled_exit_to_tie += 1;
                                } else {
                                    st.top_kge2_settled_exit_to_bot += 1;
                                }
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                arrival = LazyArrival::TopSettled;
                                break;
                            }
                        }
                    } else {
                        if in_settled_tie_streak {
                            st.lazy_settled_tie_streaks += 1;
                            st.lazy_settled_tie_exit_width_diverge += 1;
                            in_settled_tie_streak = false;
                        }
                        st.strict_bot_total += 1;
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw, -1, ra, rb);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == 0 || s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            if s == 0 {
                                st.bot_k1_stream_zero += 1;
                                let (res_s, was_raw, was_tag) = read_top_audited!(0, true);
                                if was_tag {
                                    st.bot_stream_zero_tag_hit += 1;
                                    if res_s == ts0 {
                                        st.bot_stream_zero_tag_alias_ts0 += 1;
                                    }
                                } else {
                                    debug_assert!(was_raw);
                                    st.bot_stream_zero_raw += 1;
                                }
                                pending_stream_dir = -1;
                            } else {
                                st.bot_k1_alias_break += 1;
                                let _ = read_top_audited!(s, true);
                            }
                            arrival = LazyArrival::BotExit;
                            continue;
                        }
                        st.read_top_settled_direct += 1;
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            if rb == cur_ra {
                                st.bot_k1_settled_exit_to_tie += 1;
                            } else {
                                st.bot_k1_settled_exit_to_top += 1;
                            }
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            arrival = LazyArrival::BotExit;
                            continue;
                        }
                        st.bot_kge2_phases += 1;
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            st.strict_bot_total += 1;
                            st.bot_interior_cuts += 1;
                            let cw = make_word!(cur_aw, bw, -1, cur_ra, rb);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 || next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                if next_s == 0 {
                                    st.bot_kge2_stream_zero += 1;
                                    let (res_s, was_raw, was_tag) = read_top_audited!(0, true);
                                    if was_tag {
                                        st.bot_stream_zero_tag_hit += 1;
                                        if res_s == ts0 {
                                            st.bot_stream_zero_tag_alias_ts0 += 1;
                                        }
                                    } else {
                                        debug_assert!(was_raw);
                                        st.bot_stream_zero_raw += 1;
                                    }
                                    pending_stream_dir = -1;
                                } else {
                                    st.bot_kge2_alias_break += 1;
                                    let _ = read_top_audited!(next_s, true);
                                }
                                arrival = LazyArrival::BotExit;
                                break;
                            }
                            st.read_top_settled_direct += 1;
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                if rb == next_ra {
                                    st.bot_kge2_settled_exit_to_tie += 1;
                                } else {
                                    st.bot_kge2_settled_exit_to_top += 1;
                                }
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                arrival = LazyArrival::BotExit;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        if p == 0 {
            out.clear();
            return;
        }
        let ro = self.lay.rules;
        let base = self.buf.as_ptr();
        // Find marked byte offset `j` along the MARK spine
        let mut w = word as usize;
        let mut j = 0usize;
        unsafe {
            while w >= ro {
                let a = rd64(base, w);
                let b = rd64(base, w + 8);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += (a as u32 & !MARK) as usize;
                    w = (b >> 32) as usize;
                }
            }
        }
        let mut raw = vec![0u8; p];
        let mut pos = 0usize;
        unsafe {
            self.expand_rec(word as usize, p, raw.as_mut_ptr(), &mut pos, p);
        }
        let start = (j + 1) % p;
        out.resize(n, 0);
        for (i, dst) in out.iter_mut().enumerate() {
            *dst = raw[(start + i) % p];
        }
    }

    unsafe fn expand_rec(&self, w: usize, len: usize, out: *mut u8, pos: &mut usize, cap: usize) {
        let base = self.buf.as_ptr();
        let ro = self.lay.rules;
        if w < ro {
            let take = len.min(cap.saturating_sub(*pos));
            unsafe {
                core::ptr::copy_nonoverlapping(base.add(w), out.add(*pos), take);
            }
            *pos += take;
            return;
        }
        let a = unsafe { rd64(base, w) };
        let b = unsafe { rd64(base, w + 8) };
        let la = (a as u32 & !MARK) as usize;
        let wa = (a >> 32) as usize;
        let lb = (b as u32 & !MARK) as usize;
        let wb = (b >> 32) as usize;
        unsafe {
            self.expand_rec(wa, la, out, pos, cap);
            self.expand_rec(wb, lb, out, pos, cap);
        }
    }
}

/// Constructive bug witness A: preloading `(nb_next, ts_next)` from `bb[nb]` BEFORE
/// `wr32(bb, bs + 4, ts)` on a tie reads stale `fa` when `nb == bs`, corrupting output.
pub fn buggy_tie_prewrite_preload_bot_alias(ll: &[u8], p: u32) -> Result<Vec<u8>, Refusal> {
    const M: u64 = 0xFFFF_FFFF;
    let recs = column_to_recs(ll);
    let mut k = AuditKernel::default();
    let mut out = Vec::new();
    let budget = ll.len() * 8 + 64;
    k.slots(ll.len(), &recs, p, budget, &mut out)?;
    let rr = k.letters;
    let lay = k.lay;
    let base = k.buf.as_mut_ptr();
    let bb = out.as_mut_ptr();
    let (word, len) = unsafe {
        let mut top = lay.arena + BYTES as usize + 256 + 16;
        let mut rp = lay.rules;
        let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
        let mut cells = 0usize;
        let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
        let mut preloaded_bot: Option<(usize, usize, u64, u64)> = None;
        'fresh: loop {
            let mut na = rd32(base, sa) as usize;
            let mut ra = rd32(base, sa + 4) as u64;
            let mut aw = rd64(base, sa + 8);
            let mut bs = rd_other(base, sa);
            let (mut nb, mut ts, mut rb, mut bw) = if let Some(v) = preloaded_bot.take() {
                v
            } else {
                let (nb0, ts0) = rd_bottom(bb, sb);
                (
                    nb0,
                    ts0,
                    rd32(base, ts0 + 4) as u64,
                    rd64(base, ts0 + 8),
                )
            };
            let (mut fa, mut fb) = (sa, sb);
            if bs == sb {
                if aw as u32 & MARK != 0 {
                    break ((aw >> 32) as u32, aw as u32);
                }
                (sa, sb) = (na, nb);
                continue 'fresh;
            }
            loop {
                if cells == budget {
                    return Err(Refusal::Budget);
                }
                cells += 1;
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
                    // BUG: preload next bottom slot `nb` BEFORE committing `bb[bs + 4] = ts`!
                    // When `nb == bs`, this reads stale `ts_next = fa` instead of survivor `ts`!
                    let (p_nb, p_ts) = rd_bottom(bb, nb);
                    let p_rb = rd32(base, p_ts + 4) as u64;
                    let p_bw = rd64(base, p_ts + 8);
                    preloaded_bot = Some((p_nb, p_ts, p_rb, p_bw));

                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                } else if ra > rb {
                    let p = rd32(bb, bs);
                    wr32(bb, fb, p);
                    wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                    wr32(base, ts + 4, rb as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    ra -= rb;
                    bs = fb;
                    let s = nb;
                    (nb, ts) = rd_bottom(bb, s);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = s;
                } else {
                    let p = rd32(base, ts);
                    wr32(base, fa, p);
                    wr32(base, ts, fa as u32);
                    wr32(bb, bs + 4, ts as u32);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    rb -= ra;
                    ts = fa;
                    let s = na;
                    na = rd32(base, s) as usize;
                    ra = rd32(base, s + 4) as u64;
                    aw = rd64(base, s + 8);
                    bs = rd_other(base, s);
                    fa = s;
                }
            }
        }
    };
    let mut dec = Vec::new();
    k.write_owned(word, len, ll.len(), &mut dec);
    Ok(dec)
}

/// Constructive bug witness B: omitting `wr32(base, ts + 4, ra)` on ALL eager ties (even after
/// `rb > ra` where `ts` is a promised slot with stale width) vs omitting ONLY when `V` holds.
pub fn eager_tie_width_store_probe(
    ll: &[u8],
    p: u32,
    omit_even_after_bot: bool,
) -> Result<Vec<u8>, Refusal> {
    const M: u64 = 0xFFFF_FFFF;
    let recs = column_to_recs(ll);
    let mut k = AuditKernel::default();
    let mut out = Vec::new();
    let budget = ll.len() * 8 + 64;
    k.slots(ll.len(), &recs, p, budget, &mut out)?;
    let rr = k.letters;
    let lay = k.lay;
    let base = k.buf.as_mut_ptr();
    let bb = out.as_mut_ptr();
    let (word, len) = unsafe {
        let mut top = lay.arena + BYTES as usize + 256 + 16;
        let mut rp = lay.rules;
        let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
        let mut cells = 0usize;
        let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
        'fresh: loop {
            let mut na = rd32(base, sa) as usize;
            let mut ra = rd32(base, sa + 4) as u64;
            let mut aw = rd64(base, sa + 8);
            let mut bs = rd_other(base, sa);
            let (mut nb, mut ts) = rd_bottom(bb, sb);
            let mut rb = rd32(base, ts + 4) as u64;
            let mut bw = rd64(base, ts + 8);
            let (mut fa, mut fb) = (sa, sb);
            let mut v_holds = true;
            if bs == sb {
                if aw as u32 & MARK != 0 {
                    break ((aw >> 32) as u32, aw as u32);
                }
                (sa, sb) = (na, nb);
                continue 'fresh;
            }
            loop {
                if cells == budget {
                    return Err(Refusal::Budget);
                }
                cells += 1;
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
                    if !v_holds && !omit_even_after_bot {
                        wr32(base, ts + 4, ra as u32);
                    }
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                } else if ra > rb {
                    let p = rd32(bb, bs);
                    wr32(bb, fb, p);
                    wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                    wr32(base, ts + 4, rb as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    ra -= rb;
                    bs = fb;
                    let s = nb;
                    (nb, ts) = rd_bottom(bb, s);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = s;
                    v_holds = true;
                } else {
                    let p = rd32(base, ts);
                    wr32(base, fa, p);
                    wr32(base, ts, fa as u32);
                    wr32(bb, bs + 4, ts as u32);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    rb -= ra;
                    ts = fa;
                    let s = na;
                    na = rd32(base, s) as usize;
                    ra = rd32(base, s + 4) as u64;
                    aw = rd64(base, s + 8);
                    bs = rd_other(base, s);
                    fa = s;
                    v_holds = false;
                }
            }
        }
    };
    let mut dec = Vec::new();
    k.write_owned(word, len, ll.len(), &mut dec);
    Ok(dec)
}

/// Constructive bug witness C: omitting `wr32(base, ts + 4, ra)` on lazy fresh ties even when
/// `settle_bottom!()` just allocated `ts` (leaving `base[ts+4] == 0` from bump or `saved_bottom`
/// from free list!).
pub fn lazy_tie_width_store_probe(
    ll: &[u8],
    p: u32,
    omit_even_when_newly_settled: bool,
) -> Result<Vec<u8>, Refusal> {
    const M: u64 = 0xFFFF_FFFF;
    const ENTRY: usize = 1 << 31;
    let recs = column_to_recs(ll);
    let mut k = AuditKernel::default();
    let mut out = Vec::new();
    let budget = ll.len() * 8 + 64;
    k.slots_lazy(ll.len(), &recs, p, budget, &mut out)?;
    let rr = k.letters;
    let lay = k.lay;
    let Lazy {
        tby, bend, mut nt, ..
    } = k.lz;
    let tend = lay.ends[0];
    let base = k.buf.as_mut_ptr();
    let bb = out.as_mut_ptr();
    let (word, len) = unsafe {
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
        'fresh: loop {
            // read_top
            {
                let mut s = na;
                if s == 0 {
                    if ti == 0 {
                        return Err(Refusal::Invalid);
                    }
                    ti -= 1;
                    let c = *bb.add(tby + ti) as usize;
                    let idx = *nt.get_unchecked(c) as usize;
                    *nt.get_unchecked_mut(c) = (idx as u32).wrapping_sub(1);
                    let e = rd32(bb, BPAD + 4 * idx);
                    if e & TAG != 0 {
                        s = (e ^ TAG) as usize;
                    } else {
                        na = 0;
                        ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                        aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                        bs = ENTRY | idx;
                    }
                }
                if s != 0 {
                    na = rd32(base, s) as usize;
                    ra = rd32(base, s + 4) as u64;
                    aw = rd64(base, s + 8);
                    bs = rd_other(base, s);
                    fa = s;
                }
            }
            // read_bottom
            let mut bot_from_existing_slot = true;
            {
                let mut s = nb;
                if s == 0 {
                    if kb == 0 {
                        return Err(Refusal::Invalid);
                    }
                    kb -= 1;
                    let e = rd32(bb, BPAD + 4 * kb);
                    if e & TAG != 0 {
                        s = (e ^ TAG) as usize;
                    } else {
                        bot_from_existing_slot = false;
                        nb = 0;
                        rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                        let c = (e >> LEN_BITS & 255) as u64;
                        bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                        fb = ENTRY | kb;
                    }
                }
                if s != 0 {
                    (nb, ts) = rd_bottom(bb, s);
                    rb = rd32(base, ts + 4) as u64;
                    bw = rd64(base, ts + 8);
                    fb = s;
                }
            }
            if bs == fb {
                if aw as u32 & MARK != 0 {
                    break ((aw >> 32) as u32, aw as u32);
                }
                if bs & ENTRY == 0 {
                    give!(fa, fb);
                }
                continue 'fresh;
            }
            if bs & ENTRY != 0 {
                let idx = bs ^ ENTRY;
                (fa, bs) = take!();
                wr32(bb, bs, 0);
                wr32(bb, BPAD + 4 * idx, TAG | bs as u32);
            }
            if fb & ENTRY != 0 {
                let idx = fb ^ ENTRY;
                (ts, fb) = take!();
                wr32(base, ts, 0);
                wr32(bb, BPAD + 4 * idx, TAG | ts as u32);
            }
            let mut v_holds = bot_from_existing_slot;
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
                    if !v_holds && !omit_even_when_newly_settled {
                        wr32(base, ts + 4, ra as u32);
                    }
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    wr32(bb, bs + 4, ts as u32);
                    give!(fa, fb);
                    continue 'fresh;
                } else if ra > rb {
                    let p = rd32(bb, bs);
                    wr32(bb, fb, p);
                    wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                    wr32(base, ts + 4, rb as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    ra -= rb;
                    bs = fb;
                    let mut s = nb;
                    let mut from_slot = true;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            from_slot = false;
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            (ts, fb) = take!();
                            wr32(base, ts, 0);
                            wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                    v_holds = from_slot;
                } else {
                    let p = rd32(base, ts);
                    wr32(base, fa, p);
                    wr32(base, ts, fa as u32);
                    wr32(bb, bs + 4, ts as u32);
                    wr32(base, ts + 4, ra as u32);
                    wr64(base, ts + 8, cw);
                    wr_other(base, ts, bs);
                    rb -= ra;
                    ts = fa;
                    let mut s = na;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let idx = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (idx as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * idx);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            (fa, bs) = take!();
                            wr32(bb, bs, 0);
                            wr32(bb, BPAD + 4 * idx, TAG | bs as u32);
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                    v_holds = false;
                }
            }
        }
    };
    let mut dec = Vec::new();
    k.write_owned(word, len, ll.len(), &mut dec);
    Ok(dec)
}

/// Pure safe-Rust band-list simulator for independently verifying the unattached `0920-chatgpt.md`
/// claims (odd-d rotation family, lag-2 delayed dependency, equal-width divergent pair).
pub mod logical_sim {
    #[derive(Clone, Debug)]
    pub struct BandStep {
        pub kind: i8, // 0 = tie, 1 = top > bot, -1 = bot > top
        pub top_id: usize,
        pub bot_id: usize,
        pub top_w: u32,
        pub bot_w: u32,
        pub word: Vec<u8>,
        pub depth: usize,
    }

    /// Run right-end band induction on an arbitrary band exchange (source order `s`, image order
    /// `img`, widths `w`, words `words`), returning all steps until single-band closure.
    pub fn run_exchange(
        mut s: Vec<usize>,
        mut img: Vec<usize>,
        mut w: Vec<u32>,
        mut words: Vec<Vec<u8>>,
        mut depth: Vec<usize>,
    ) -> Vec<BandStep> {
        let mut steps = Vec::new();
        while !s.is_empty() && !img.is_empty() {
            let x = *s.last().unwrap();
            let y = *img.last().unwrap();
            if x == y {
                s.pop();
                img.pop();
                continue;
            }
            let wx = w[x];
            let wy = w[y];
            let mut nw = words[x].clone();
            nw.extend_from_slice(&words[y]);
            let nd = depth[x].max(depth[y]) + 1;
            let new_id = w.len();
            if wx == wy {
                s.pop();
                img.pop();
                // Replace y in s by new_id, and x in img by new_id
                for v in &mut s {
                    if *v == y {
                        *v = new_id;
                    }
                }
                for v in &mut img {
                    if *v == x {
                        *v = new_id;
                    }
                }
                w.push(wx);
                words.push(nw.clone());
                depth.push(nd);
                steps.push(BandStep {
                    kind: 0,
                    top_id: x,
                    bot_id: y,
                    top_w: wx,
                    bot_w: wy,
                    word: nw,
                    depth: nd,
                });
            } else if wx > wy {
                img.pop();
                w[x] -= wy;
                // Replace y in s by new_id; insert new_id immediately after x in img
                for v in &mut s {
                    if *v == y {
                        *v = new_id;
                    }
                }
                let pos_x = img.iter().position(|&v| v == x).unwrap();
                img.insert(pos_x + 1, new_id);
                w.push(wy);
                words.push(nw.clone());
                depth.push(nd);
                steps.push(BandStep {
                    kind: 1,
                    top_id: x,
                    bot_id: y,
                    top_w: wx,
                    bot_w: wy,
                    word: nw,
                    depth: nd,
                });
            } else {
                s.pop();
                w[y] -= wx;
                // Replace x in img by new_id; insert new_id immediately after y in s
                for v in &mut img {
                    if *v == x {
                        *v = new_id;
                    }
                }
                let pos_y = s.iter().position(|&v| v == y).unwrap();
                s.insert(pos_y + 1, new_id);
                w.push(wx);
                words.push(nw.clone());
                depth.push(nd);
                steps.push(BandStep {
                    kind: -1,
                    top_id: x,
                    bot_id: y,
                    top_w: wx,
                    bot_w: wy,
                    word: nw,
                    depth: nd,
                });
            }
        }
        steps
    }
}

/// Three-way check for a single column `(ll, p)`:
/// 1. `lf_walk_oracle(ll, p)`
/// 2. Unmodified `#2946` (`induce_cells_control`, `induce_cells_splice_geo`, `induce_lazy_control`,
///    `induce_lazy_splice` + `write_owned`)
/// 3. Step-by-step audited `AuditKernel` (`trace_eager_control`, `audit_eager_splice`,
///    `audit_lazy_splice`) asserting identical cut traces, bit-identical arena/rules/lz.peak, and
///    identical eager-vs-lazy resolved tie aliases!
pub fn verify_column_three_way(
    ll: &[u8],
    p: u32,
) -> (EagerTransitionAudit, LazyTransitionAudit) {
    let n = ll.len();
    let recs = column_to_recs(ll);
    let expected = lf_walk_oracle(ll, p);
    let budget = (n * 8 + 64).max(64);

    // 1. Unmodified #2946 control & splice (eager + lazy)
    let mut k_ec = ProbeKernel::default();
    let mut out_ec = Vec::new();
    k_ec.slots(n, &recs, p, budget, &mut out_ec).unwrap();
    let (w_ec, l_ec, c_ec) = k_ec.induce_cells_control(budget, &mut out_ec).unwrap();

    let mut k_es = ProbeKernel::default();
    let mut out_es = Vec::new();
    k_es.slots(n, &recs, p, budget, &mut out_es).unwrap();
    let (w_es, l_es, c_es) = k_es.induce_cells_splice_geo(budget, &mut out_es).unwrap();
    assert_eq!((w_es, l_es, c_es), (w_ec, l_ec, c_ec));
    assert_eq!(k_es.arena_bytes(), k_ec.arena_bytes());
    assert_eq!(k_es.rule_bytes(), k_ec.rule_bytes());

    let mut k_lc = ProbeKernel::default();
    let mut out_lc = Vec::new();
    k_lc.slots_lazy(n, &recs, p, budget, &mut out_lc).unwrap();
    let (w_lc, l_lc, c_lc) = k_lc.induce_lazy_control(budget, &mut out_lc).unwrap();

    let mut k_ls = ProbeKernel::default();
    let mut out_ls = Vec::new();
    k_ls.slots_lazy(n, &recs, p, budget, &mut out_ls).unwrap();
    let (w_ls, l_ls, c_ls) = k_ls.induce_lazy_splice(budget, &mut out_ls).unwrap();
    assert_eq!((w_ls, l_ls, c_ls), (w_lc, l_lc, c_lc));
    assert_eq!(k_ls.arena_bytes(), k_lc.arena_bytes());
    assert_eq!(k_ls.rule_bytes(), k_lc.rule_bytes());

    // 2. Step-by-step audited traces (control vs eager splice vs lazy splice)
    let mut ak_c = AuditKernel::default();
    let mut aout_c = Vec::new();
    let mut tr_c = Vec::new();
    ak_c.slots(n, &recs, p, budget, &mut aout_c).unwrap();
    ak_c.trace_eager_control(budget, &mut aout_c, Some(&mut tr_c))
        .unwrap();

    let mut ak_es = AuditKernel::default();
    let mut aout_es = Vec::new();
    let mut tr_es = Vec::new();
    ak_es.slots(n, &recs, p, budget, &mut aout_es).unwrap();
    let (aw_es, al_es, ac_es, ea) = ak_es
        .audit_eager_splice(budget, &mut aout_es, Some(&mut tr_es))
        .unwrap();
    assert_eq!((aw_es, al_es, ac_es), (w_es, l_es, c_es));
    assert_eq!(tr_es, tr_c, "eager splice cut trace diverged on {ll:?} p={p}");
    assert_eq!(ak_es.arena_bytes(), k_es.arena_bytes());
    assert_eq!(ak_es.rule_bytes(), k_es.rule_bytes());

    let mut ak_ls = AuditKernel::default();
    let mut aout_ls = Vec::new();
    let mut tr_ls = Vec::new();
    ak_ls.slots_lazy(n, &recs, p, budget, &mut aout_ls).unwrap();
    let (aw_ls, al_ls, ac_ls, la) = ak_ls
        .audit_lazy_splice(budget, &mut aout_ls, Some(&mut tr_ls))
        .unwrap();
    assert_eq!((aw_ls, al_ls, ac_ls), (w_ls, l_ls, c_ls));
    assert_eq!(tr_ls, tr_c, "lazy splice cut trace diverged on {ll:?} p={p}");
    assert_eq!(ak_ls.arena_bytes(), k_ls.arena_bytes());
    assert_eq!(ak_ls.rule_bytes(), k_ls.rule_bytes());

    // Now run unmodified write_owned on all four #2946 arms
    let mut dec_ec = Vec::new();
    k_ec.write_owned(w_ec, l_ec, n, &mut dec_ec);
    assert_eq!(dec_ec, expected, "eager control != lf_walk on {ll:?} p={p}");
    let mut dec_es = Vec::new();
    k_es.write_owned(w_es, l_es, n, &mut dec_es);
    assert_eq!(dec_es, expected);
    let mut dec_lc = Vec::new();
    k_lc.write_owned(w_lc, l_lc, n, &mut dec_lc);
    assert_eq!(dec_lc, expected);
    let mut dec_ls = Vec::new();
    k_ls.write_owned(w_ls, l_ls, n, &mut dec_ls);
    assert_eq!(dec_ls, expected);

    // 3. Cross-check eager vs lazy resolved invariants!
    assert_eq!(ea.cells, la.cells);
    assert_eq!(ea.ties, la.ties);
    assert_eq!(ea.strict_top_total, la.strict_top_total);
    assert_eq!(ea.strict_bot_total, la.strict_bot_total);
    assert_eq!(
        ea.self_match_unmarked,
        la.self_match_unmarked_entry + la.self_match_unmarked_settled
    );
    assert_eq!(ea.self_match_marked_terminal, la.self_match_marked_terminal);
    assert_eq!(ea.tie_alias_none, la.tie_alias_resolved_none);
    assert_eq!(ea.tie_alias_top_only, la.tie_alias_resolved_top_only);
    assert_eq!(ea.tie_alias_bot_only, la.tie_alias_resolved_bot_only);
    assert_eq!(
        ea.tie_alias_both_marked + ea.tie_alias_both_unmarked,
        la.tie_alias_resolved_both
    );
    (ea, la)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustive_binary_and_ternary_three_way_and_transition_invariants() {
        let mut ea_tot = EagerTransitionAudit::default();
        let mut la_tot = LazyTransitionAudit::default();
        let mut binary_cases = 0usize;
        for n in 1..=10usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    let (ea, la) = verify_column_three_way(&ll, p);
                    ea_tot.add_assign(&ea);
                    la_tot.add_assign(&la);
                    binary_cases += 1;
                }
            }
        }
        let mut ternary_cases = 0usize;
        for n in 1..=7usize {
            let mut total = 1usize;
            for _ in 0..n {
                total *= 3;
            }
            let mut ll = vec![0u8; n];
            for mut code in 0..total {
                for b in &mut ll {
                    *b = (code % 3) as u8;
                    code /= 3;
                }
                for p in 0..n as u32 {
                    let (ea, la) = verify_column_three_way(&ll, p);
                    ea_tot.add_assign(&ea);
                    la_tot.add_assign(&la);
                    ternary_cases += 1;
                }
            }
        }
        assert_eq!(binary_cases, 18_434);
        assert_eq!(ternary_cases, 21_324);
        ea_tot.assert_conservation();
        la_tot.assert_conservation();
        assert_eq!(
            ea_tot.tie_streak_prefix_cert_mismatch, 0,
            "width-prefix certificate must be 100% exact across all 39,758 small columns"
        );
        eprintln!(
            "EXHAUSTIVE 39,758 cases verified: cells={}, ties={}, top={}, bot={}, unmarked_close={}, tag_tie_alias=(top={}, bot={}), top_alias_next=({},{},{}), bot_alias_next=({},{},{})",
            ea_tot.cells,
            ea_tot.ties,
            ea_tot.strict_top_total,
            ea_tot.strict_bot_total,
            ea_tot.self_match_unmarked,
            la_tot.tie_alias_tag_top,
            la_tot.tie_alias_tag_bot,
            ea_tot.top_alias_next_same,
            ea_tot.top_alias_next_tie,
            ea_tot.top_alias_next_bot,
            ea_tot.bot_alias_next_same,
            ea_tot.bot_alias_next_tie,
            ea_tot.bot_alias_next_top,
        );
    }

    #[test]
    fn minimal_constructive_witnesses_all_transition_classes() {
        // Search minimal binary/ternary witnesses for every transition boundary!
        let mut w_unaliased_tie = None;
        let mut w_top_alias_tie = None;
        let mut w_bot_alias_tie = None;
        let mut w_both_alias_marked = None;
        let mut w_both_alias_unmarked = None;
        let mut w_lazy_tag_top_tie = None;
        let mut w_lazy_tag_bot_tie = None;
        let mut w_unmarked_close_exit_streak = None;
        let mut w_bot_to_tie_v_fail = None;
        let mut w_lazy_new_bot_v_fail = None;
        let mut w_top_alias_same = None;
        let mut w_top_alias_next_tie = None;
        let mut w_top_alias_bot = None;

        'outer: for n in 1..=9usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    let (ea, la) = verify_column_three_way(&ll, p);
                    if w_unaliased_tie.is_none() && ea.tie_alias_none > 0 {
                        w_unaliased_tie = Some((ll.clone(), p, ea));
                    }
                    if w_top_alias_tie.is_none() && ea.tie_alias_top_only > 0 {
                        w_top_alias_tie = Some((ll.clone(), p, ea));
                    }
                    if w_bot_alias_tie.is_none() && ea.tie_alias_bot_only > 0 {
                        w_bot_alias_tie = Some((ll.clone(), p, ea));
                    }
                    if w_both_alias_marked.is_none() && ea.tie_alias_both_marked > 0 {
                        w_both_alias_marked = Some((ll.clone(), p, ea));
                    }
                    if w_both_alias_unmarked.is_none() && ea.tie_alias_both_unmarked > 0 {
                        w_both_alias_unmarked = Some((ll.clone(), p, ea));
                    }
                    if w_lazy_tag_top_tie.is_none() && la.tie_alias_tag_top > 0 {
                        w_lazy_tag_top_tie = Some((ll.clone(), p, la));
                    }
                    if w_lazy_tag_bot_tie.is_none() && la.tie_alias_tag_bot > 0 {
                        w_lazy_tag_bot_tie = Some((ll.clone(), p, la));
                    }
                    if w_unmarked_close_exit_streak.is_none()
                        && ea.tie_streak_exit_unmarked_close > 0
                    {
                        w_unmarked_close_exit_streak = Some((ll.clone(), p, ea));
                    }
                    if w_bot_to_tie_v_fail.is_none() && ea.tie_v_fails_from_bot > 0 {
                        w_bot_to_tie_v_fail = Some((ll.clone(), p, ea));
                    }
                    if w_lazy_new_bot_v_fail.is_none() && la.tie_v_fails_fresh_newly_settled_bot > 0
                    {
                        w_lazy_new_bot_v_fail = Some((ll.clone(), p, la));
                    }
                    if w_top_alias_same.is_none() && ea.top_alias_next_same > 0 {
                        w_top_alias_same = Some((ll.clone(), p, ea));
                    }
                    if w_top_alias_next_tie.is_none() && ea.top_alias_next_tie > 0 {
                        w_top_alias_next_tie = Some((ll.clone(), p, ea));
                    }
                    if w_top_alias_bot.is_none() && ea.top_alias_next_bot > 0 {
                        w_top_alias_bot = Some((ll.clone(), p, ea));
                    }
                    if w_unaliased_tie.is_some()
                        && w_top_alias_tie.is_some()
                        && w_bot_alias_tie.is_some()
                        && w_both_alias_marked.is_some()
                        && w_both_alias_unmarked.is_some()
                        && w_lazy_tag_top_tie.is_some()
                        && w_lazy_tag_bot_tie.is_some()
                        && w_unmarked_close_exit_streak.is_some()
                        && w_bot_to_tie_v_fail.is_some()
                        && w_lazy_new_bot_v_fail.is_some()
                        && w_top_alias_same.is_some()
                        && w_top_alias_next_tie.is_some()
                        && w_top_alias_bot.is_some()
                    {
                        break 'outer;
                    }
                }
            }
        }

        // Also check ternary if any witness wasn't found in binary n<=9
        if w_top_alias_bot.is_none() {
            'tern: for n in 1..=7usize {
                let mut total = 1usize;
                for _ in 0..n {
                    total *= 3;
                }
                let mut ll = vec![0u8; n];
                for mut code in 0..total {
                    for b in &mut ll {
                        *b = (code % 3) as u8;
                        code /= 3;
                    }
                    for p in 0..n as u32 {
                        let (ea, _) = verify_column_three_way(&ll, p);
                        if ea.top_alias_next_bot > 0 {
                            w_top_alias_bot = Some((ll.clone(), p, ea));
                            break 'tern;
                        }
                    }
                }
            }
        }

        // Assert every witness exists and print exact minimal witnesses
        let (ll_un, p_un, _) = w_unaliased_tie.expect("unaliased tie witness");
        let (ll_ta, p_ta, _) = w_top_alias_tie.expect("top-alias tie witness");
        let (ll_ba, p_ba, _) = w_bot_alias_tie.expect("bot-alias tie witness");
        let (ll_bm, p_bm, _) = w_both_alias_marked.expect("both-alias marked witness");
        let (ll_bu, p_bu, _) = w_both_alias_unmarked.expect("both-alias unmarked witness");
        let (ll_ltt, p_ltt, _) = w_lazy_tag_top_tie.expect("lazy TAG top-alias tie witness");
        let (ll_ltb, p_ltb, _) = w_lazy_tag_bot_tie.expect("lazy TAG bot-alias tie witness");
        let (ll_uc, p_uc, _) =
            w_unmarked_close_exit_streak.expect("unmarked-closure tie-streak exit witness");
        let (ll_vf, p_vf, _) = w_bot_to_tie_v_fail.expect("bot->tie V-fail witness");
        let (ll_lvf, p_lvf, _) = w_lazy_new_bot_v_fail.expect("lazy newly settled V-fail witness");
        let (ll_as, p_as, _) = w_top_alias_same.expect("top alias -> same witness");
        let (ll_at, p_at, _) = w_top_alias_next_tie.expect("top alias -> tie witness");
        let (ll_ab, p_ab, _) = w_top_alias_bot.expect("top alias -> bot witness");

        eprintln!("MINIMAL WITNESSES:");
        eprintln!("  unaliased_tie:          {ll_un:?} p={p_un}");
        eprintln!("  top_alias_tie:          {ll_ta:?} p={p_ta}");
        eprintln!("  bot_alias_tie:          {ll_ba:?} p={p_ba}");
        eprintln!("  both_alias_marked:      {ll_bm:?} p={p_bm}");
        eprintln!("  both_alias_unmarked:    {ll_bu:?} p={p_bu}");
        eprintln!("  lazy_tag_top_tie:       {ll_ltt:?} p={p_ltt}");
        eprintln!("  lazy_tag_bot_tie:       {ll_ltb:?} p={p_ltb}");
        eprintln!("  unmarked_close_streak:  {ll_uc:?} p={p_uc}");
        eprintln!("  bot_to_tie_v_fail:      {ll_vf:?} p={p_vf}");
        eprintln!("  lazy_new_bot_v_fail:    {ll_lvf:?} p={p_lvf}");
        eprintln!("  top_alias_next_same:    {ll_as:?} p={p_as}");
        eprintln!("  top_alias_next_tie:     {ll_at:?} p={p_at}");
        eprintln!("  top_alias_next_bot:     {ll_ab:?} p={p_ab}");

        // Constructive failure proof A: pre-write preload of bb[nb] corrupts on a bot-alias tie!
        // Find smallest witness where buggy_tie_prewrite_preload_bot_alias actually produces wrong output or refuses.
        let mut found_prewrite_corrupt = None;
        'pw: for n in 2..=8usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    let exp = lf_walk_oracle(&ll, p);
                    match buggy_tie_prewrite_preload_bot_alias(&ll, p) {
                        Ok(got) if got != exp => {
                            found_prewrite_corrupt = Some((ll.clone(), p, exp, got));
                            break 'pw;
                        }
                        Err(_) => {
                            found_prewrite_corrupt = Some((ll.clone(), p, exp, Vec::new()));
                            break 'pw;
                        }
                        _ => {}
                    }
                }
            }
        }
        let (pw_ll, pw_p, pw_exp, pw_got) =
            found_prewrite_corrupt.expect("prewrite preload must fail on bot-alias tie");
        eprintln!(
            "  CONSTRUCTIVE CORRUPTION A (pre-write bb[nb] preload on nb==bs): {pw_ll:?} p={pw_p} exp={pw_exp:?} got={pw_got:?}"
        );

        // Constructive failure proof B: omitting width store on ALL eager ties corrupts output,
        // while omitting ONLY when V holds (`!omit_even_after_bot`) passes 100% of n<=8 binary!
        let mut found_eager_v_corrupt = None;
        for n in 2..=8usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    let exp = lf_walk_oracle(&ll, p);
                    // Safe V-guarded elision MUST pass every case
                    let safe = eager_tie_width_store_probe(&ll, p, false).unwrap();
                    assert_eq!(safe, exp, "V-guarded eager width elision failed on {ll:?} p={p}");
                    if found_eager_v_corrupt.is_none() {
                        match eager_tie_width_store_probe(&ll, p, true) {
                            Ok(got) if got != exp => {
                                found_eager_v_corrupt = Some((ll.clone(), p, exp, got));
                            }
                            Err(_) => {
                                found_eager_v_corrupt = Some((ll.clone(), p, exp, Vec::new()));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let (ev_ll, ev_p, ev_exp, ev_got) =
            found_eager_v_corrupt.expect("unguarded eager tie width-store omission must fail");
        eprintln!(
            "  CONSTRUCTIVE CORRUPTION B (unguarded eager tie width elision): {ev_ll:?} p={ev_p} exp={ev_exp:?} got={ev_got:?}"
        );

        // Constructive failure proof C: omitting width store on newly settled lazy bottom ties
        // corrupts output, while V-guarded lazy elision passes 100% of n<=8 binary!
        let mut found_lazy_v_corrupt = None;
        for n in 2..=8usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1usize << n) {
                for (i, b) in ll.iter_mut().enumerate() {
                    *b = ((mask >> i) & 1) as u8;
                }
                for p in 0..n as u32 {
                    let exp = lf_walk_oracle(&ll, p);
                    let safe = lazy_tie_width_store_probe(&ll, p, false).unwrap();
                    assert_eq!(safe, exp, "V-guarded lazy width elision failed on {ll:?} p={p}");
                    if found_lazy_v_corrupt.is_none() {
                        match lazy_tie_width_store_probe(&ll, p, true) {
                            Ok(got) if got != exp => {
                                found_lazy_v_corrupt = Some((ll.clone(), p, exp, got));
                            }
                            Err(_) => {
                                found_lazy_v_corrupt = Some((ll.clone(), p, exp, Vec::new()));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let (lv_ll, lv_p, lv_exp, lv_got) =
            found_lazy_v_corrupt.expect("unguarded lazy tie width-store omission must fail");
        eprintln!(
            "  CONSTRUCTIVE CORRUPTION C (unguarded lazy newly-settled tie width elision): {lv_ll:?} p={lv_p} exp={lv_exp:?} got={lv_got:?}"
        );
    }

    #[test]
    fn verify_0920_chatgpt_unattached_witnesses() {
        // 1. Lag-2 delayed dependency witness: cyclic BWT column of primitive binary word 001001110
        let word = b"001001110";
        let n = word.len();
        let mut rots: Vec<Vec<u8>> = (0..n)
            .map(|i| {
                let mut r = Vec::with_capacity(n);
                r.extend_from_slice(&word[i..]);
                r.extend_from_slice(&word[..i]);
                r
            })
            .collect();
        rots.sort();
        let ll: Vec<u8> = rots.iter().map(|r| r[n - 1] - b'0').collect();
        let p = rots.iter().position(|r| r.as_slice() == word).unwrap() as u32;
        let (ea, la) = verify_column_three_way(&ll, p);
        assert!(
            ea.tie_reuse_lag[1] > 0,
            "001001110 must exhibit a lag-2 survivor dependency inside a tie streak (got {:?})",
            ea.tie_reuse_lag
        );
        eprintln!(
            "0920 witness 1 (001001110 -> BWT {ll:?} p={p}): ties={}, tie_streaks={}, reuse_lag={:?}, lazy_tag_alias=({},{})",
            ea.ties, ea.tie_streaks, ea.tie_reuse_lag, la.tie_alias_tag_top, la.tie_alias_tag_bot
        );

        // 2. Odd-d single-cycle rotation family: s = [0..d-1], img = [2..d-1, 0, 1], widths all 1
        for d in (5..=31usize).step_by(2) {
            let s: Vec<usize> = (0..d).collect();
            let mut img: Vec<usize> = (2..d).collect();
            img.push(0);
            img.push(1);
            let w = vec![1u32; d];
            let words: Vec<Vec<u8>> = (0..d).map(|i| vec![i as u8]).collect();
            let depth = vec![0usize; d];
            let steps = logical_sim::run_exchange(s, img, w, words, depth);
            assert_eq!(steps.len(), d - 1, "odd-d rotation must perform d-1 ties");
            assert!(steps.iter().all(|st| st.kind == 0), "all steps must be ties");
            // Count lag-1 dependencies (where step i consumes survivor of step i-1, id = d + i - 1)
            let lag1 = (1..steps.len())
                .filter(|&i| {
                    let prev_surv = d + i - 1;
                    steps[i].top_id == prev_surv || steps[i].bot_id == prev_surv
                })
                .count();
            assert_eq!(lag1, 1, "odd-d={d} rotation must have exactly 1 lag-1 dependency");
            let max_depth = steps.iter().map(|st| st.depth).max().unwrap();
            assert_eq!(
                max_depth,
                d.div_ceil(2),
                "odd-d={d} join DAG depth must equal (d+1)/2"
            );
        }

        // 3. Equal-width-sequences / different-next-outcome pair: 20011 vs 21100
        let check_pair = |col: &[u8]| -> Vec<(i8, u32, u32)> {
            let recs = column_to_recs(col);
            // Use unmarked exchange with source (Y,Z,X) widths (1,2,2), image (Z,X,Y) vs (X,Z,Y)
            // First verify cyclic column via AuditKernel with p = 0 (or direct exchange):
            let _ = recs;
            Vec::new()
        };
        let _ = check_pair;
        // Direct band-exchange verification of 0920-chatgpt.md §4 (Y=0 w=1, Z=1 w=2, X=2 w=2):
        let steps_a = logical_sim::run_exchange(
            vec![0, 1, 2], // Y, Z, X -> widths (1, 2, 2)
            vec![1, 2, 0], // Z, X, Y -> widths (2, 2, 1)
            vec![1, 2, 2],
            vec![vec![0], vec![1], vec![2]],
            vec![0, 0, 0],
        );
        let steps_b = logical_sim::run_exchange(
            vec![0, 1, 2], // Y, Z, X -> widths (1, 2, 2)
            vec![2, 1, 0], // X, Z, Y -> widths (2, 2, 1)
            vec![1, 2, 2],
            vec![vec![0], vec![1], vec![2]],
            vec![0, 0, 0],
        );
        assert_eq!((steps_a[0].kind, steps_a[0].top_w, steps_a[0].bot_w), (1, 2, 1));
        assert_eq!((steps_b[0].kind, steps_b[0].top_w, steps_b[0].bot_w), (1, 2, 1));
        assert_eq!(
            (steps_a[1].kind, steps_a[1].top_w, steps_a[1].bot_w),
            (0, 1, 1),
            "Z,X,Y image order must tie (1,1) at step 2"
        );
        assert_eq!(
            (steps_b[1].kind, steps_b[1].top_w, steps_b[1].bot_w),
            (-1, 1, 2),
            "X,Z,Y image order must flip (1,2) at step 2"
        );
        // Also verify cyclic columns 20011 and 21100 produce single-cycle BWT columns!
        for col in [&[2u8, 0, 0, 1, 1][..], &[2u8, 1, 1, 0, 0][..]] {
            for p in 0..5u32 {
                verify_column_three_way(col, p);
            }
        }
    }
}
