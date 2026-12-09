//! Exact T96 lookahead/alias/mark/terminal census and exhaustive smallest-witness finder.

use crate::{
    column_to_recs, copy16, rd32, rd64, rd_bottom, rd_other, wr32, wr64, wr_other, BPAD, BSLOT,
    BYTES, GAP, LEN_BITS, Lazy, MARK, ProbeKernel, ROW, Refusal, SLOT, SMALL, TAG,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default)]
pub struct EagerLookaheadCensus {
    pub letters: u64,
    pub cells: u64,
    pub ties: u64,
    pub top_wins: u64,
    pub bot_wins: u64,
    // Tie alias breakdown (exact partition of `ties`):
    pub tie_double_alias: u64,    // na == ts && nb == bs (0 missing loads -> self-match)
    pub tie_top_alias: u64,       // na == ts && nb != bs (missing rb': 2 dep loads)
    pub tie_top_alias_stale: u64, // subset where base[ts+4] != ra before tie write
    pub tie_bot_alias: u64,       // nb == bs && na != ts (missing ra': 1 load)
    pub tie_bot_alias_stale: u64, // subset where base[old_fa+4] != ra before tie write
    pub tie_no_alias: u64,        // na != ts && nb != bs (missing ra' & rb': 3 loads)
    // Strict top-winner breakdown (exact partition of `top_wins`):
    pub top_self_alias_k1: u64,   // s == bs0 at k = 1 (0 missing loads)
    pub top_self_alias_kge2: u64, // next_s == bs0 at k >= 2 (0 missing loads)
    pub top_no_alias: u64,        // s != bs0 (missing rb': 2 dep loads)
    pub top_exit_tie: u64,
    pub top_exit_flip_bot: u64,
    // Strict bottom-winner breakdown (exact partition of `bot_wins`):
    pub bot_self_alias_k1: u64,   // s == ts0 at k = 1 (0 missing loads)
    pub bot_self_alias_kge2: u64, // next_s == ts0 at k >= 2 (0 missing loads)
    pub bot_no_alias: u64,        // s != ts0 (missing ra': 1 load)
    pub bot_exit_tie: u64,
    pub bot_exit_flip_top: u64,
    // Marks & self-matches:
    pub mark_cuts_tie: u64,
    pub mark_cuts_top_loser: u64, // ra > rb with B marked (rb == 1)
    pub mark_cuts_bot_loser: u64, // rb > ra with A marked (ra == 1)
    pub mark_width_violations: u64,
    pub terminal_self_matches: u64,
    pub non_marked_self_matches: u64,
}

impl EagerLookaheadCensus {
    pub fn add(&mut self, o: &Self) {
        self.letters += o.letters;
        self.cells += o.cells;
        self.ties += o.ties;
        self.top_wins += o.top_wins;
        self.bot_wins += o.bot_wins;
        self.tie_double_alias += o.tie_double_alias;
        self.tie_top_alias += o.tie_top_alias;
        self.tie_top_alias_stale += o.tie_top_alias_stale;
        self.tie_bot_alias += o.tie_bot_alias;
        self.tie_bot_alias_stale += o.tie_bot_alias_stale;
        self.tie_no_alias += o.tie_no_alias;
        self.top_self_alias_k1 += o.top_self_alias_k1;
        self.top_self_alias_kge2 += o.top_self_alias_kge2;
        self.top_no_alias += o.top_no_alias;
        self.top_exit_tie += o.top_exit_tie;
        self.top_exit_flip_bot += o.top_exit_flip_bot;
        self.bot_self_alias_k1 += o.bot_self_alias_k1;
        self.bot_self_alias_kge2 += o.bot_self_alias_kge2;
        self.bot_no_alias += o.bot_no_alias;
        self.bot_exit_tie += o.bot_exit_tie;
        self.bot_exit_flip_top += o.bot_exit_flip_top;
        self.mark_cuts_tie += o.mark_cuts_tie;
        self.mark_cuts_top_loser += o.mark_cuts_top_loser;
        self.mark_cuts_bot_loser += o.mark_cuts_bot_loser;
        self.mark_width_violations += o.mark_width_violations;
        self.terminal_self_matches += o.terminal_self_matches;
        self.non_marked_self_matches += o.non_marked_self_matches;
    }

    pub fn zero_load_transitions(&self) -> u64 {
        self.tie_double_alias
            + self.top_self_alias_k1
            + self.top_self_alias_kge2
            + self.bot_self_alias_k1
            + self.bot_self_alias_kge2
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LazyLookaheadCensus {
    pub cells: u64,
    pub fresh_entries: u64,
    pub fresh_top_slot: u64,
    pub fresh_top_stream_tag: u64,
    pub fresh_top_stream_raw: u64,
    pub fresh_bot_slot: u64,
    pub fresh_bot_stream_tag: u64,
    pub fresh_bot_stream_raw: u64,
    pub top_phase_next_stream: u64,
    pub top_phase_next_alias: u64,
    pub top_phase_next_slot: u64,
    pub bot_phase_next_stream: u64,
    pub bot_phase_next_alias: u64,
    pub bot_phase_next_slot: u64,
}

impl LazyLookaheadCensus {
    pub fn add(&mut self, o: &Self) {
        self.cells += o.cells;
        self.fresh_entries += o.fresh_entries;
        self.fresh_top_slot += o.fresh_top_slot;
        self.fresh_top_stream_tag += o.fresh_top_stream_tag;
        self.fresh_top_stream_raw += o.fresh_top_stream_raw;
        self.fresh_bot_slot += o.fresh_bot_slot;
        self.fresh_bot_stream_tag += o.fresh_bot_stream_tag;
        self.fresh_bot_stream_raw += o.fresh_bot_stream_raw;
        self.top_phase_next_stream += o.top_phase_next_stream;
        self.top_phase_next_alias += o.top_phase_next_alias;
        self.top_phase_next_slot += o.top_phase_next_slot;
        self.bot_phase_next_stream += o.bot_phase_next_stream;
        self.bot_phase_next_alias += o.bot_phase_next_alias;
        self.bot_phase_next_slot += o.bot_phase_next_slot;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepOutcome {
    SelfMatch,
    Tie,
    TopWin,
    BotWin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransitionClass {
    TieNoAlias,
    TieTopAlias,
    TieBotAlias,
    TieDoubleAlias,
    TopNoAlias,
    TopSelfAliasK1,
    TopSelfAliasKge2,
    BotNoAlias,
    BotSelfAliasK1,
    BotSelfAliasKge2,
}

#[derive(Clone, Debug)]
pub struct StepEvent {
    pub step: usize,
    pub class: TransitionClass,
    pub ra: u64,
    pub rb: u64,
    pub a_mark: bool,
    pub b_mark: bool,
    pub next_outcome: StepOutcome,
    pub next_ra: u64,
    pub next_rb: u64,
    pub stale_mem_width: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct SingleWitness {
    pub ll: Vec<u8>,
    pub p: u32,
    pub step: usize,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct DivergencePair {
    pub class: TransitionClass,
    pub n: usize,
    pub step: usize,
    pub ra: u64,
    pub rb: u64,
    pub a_mark: bool,
    pub b_mark: bool,
    pub ll1: Vec<u8>,
    pub p1: u32,
    pub next1: StepOutcome,
    pub next_ra1: u64,
    pub next_rb1: u64,
    pub ll2: Vec<u8>,
    pub p2: u32,
    pub next2: StepOutcome,
    pub next_ra2: u64,
    pub next_rb2: u64,
}

#[derive(Clone, Debug, Default)]
pub struct SmallestWitnesses {
    pub tie_no_alias_pair: Option<DivergencePair>,
    pub tie_top_alias_pair: Option<DivergencePair>,
    pub tie_bot_alias_pair: Option<DivergencePair>,
    pub top_no_alias_pair: Option<DivergencePair>,
    pub bot_no_alias_pair: Option<DivergencePair>,
    pub tie_double_alias_terminal: Option<SingleWitness>,
    pub top_self_alias_k1: Option<SingleWitness>,
    pub top_self_alias_kge2: Option<SingleWitness>,
    pub bot_self_alias_k1: Option<SingleWitness>,
    pub bot_self_alias_kge2: Option<SingleWitness>,
    pub tie_top_alias_stale: Option<SingleWitness>,
    pub tie_bot_alias_stale: Option<SingleWitness>,
    pub non_marked_self_match: Option<SingleWitness>,
    pub mark_width_violations: u64,
}

impl ProbeKernel {
    /// Instrumented eager splice transition census (exact partition of every cut and transition).
    #[inline(never)]
    pub fn census_lookahead_eager(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
        mut trace: Option<&mut Vec<StepEvent>>,
    ) -> Result<EagerLookaheadCensus, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let mut st = EagerLookaheadCensus {
            letters: rr as u64,
            ..Default::default()
        };
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same bounds and invariants as `induce_eager_splice_base`.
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
                ($a:expr, $b:expr) => {{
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
                    len | (word as u64) << 32
                }};
            }

            let record_event =
                |tr: &mut Option<&mut Vec<StepEvent>>, ev: StepEvent| {
                    if let Some(v) = tr.as_deref_mut() {
                        v.push(ev);
                    }
                };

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
                        st.terminal_self_matches += 1;
                        if ra != 1 {
                            st.mark_width_violations += 1;
                        }
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        st.cells = cells as u64;
                        return Ok(st);
                    }
                    st.non_marked_self_matches += 1;
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    let a_mark = (aw as u32 & MARK) != 0;
                    let b_mark = (bw as u32 & MARK) != 0;
                    if (a_mark && ra != 1) || (b_mark && rb != 1) {
                        st.mark_width_violations += 1;
                    }
                    if ra == rb {
                        st.ties += 1;
                        if a_mark || b_mark {
                            st.mark_cuts_tie += 1;
                        }
                        let top_al = na == ts;
                        let bot_al = nb == bs;
                        let pre_ts_w = rd32(base, ts + 4) as u64;
                        let pre_bs_top = rd32(bb, bs + 4) as usize;
                        let pre_bs_w = rd32(base, pre_bs_top + 4) as u64;
                        let class = match (top_al, bot_al) {
                            (true, true) => {
                                st.tie_double_alias += 1;
                                TransitionClass::TieDoubleAlias
                            }
                            (true, false) => {
                                st.tie_top_alias += 1;
                                if pre_ts_w != ra {
                                    st.tie_top_alias_stale += 1;
                                }
                                TransitionClass::TieTopAlias
                            }
                            (false, true) => {
                                st.tie_bot_alias += 1;
                                if pre_bs_w != ra {
                                    st.tie_bot_alias_stale += 1;
                                }
                                TransitionClass::TieBotAlias
                            }
                            (false, false) => {
                                st.tie_no_alias += 1;
                                TransitionClass::TieNoAlias
                            }
                        };
                        let step_num = cells + 1;
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);

                        if trace.is_some() {
                            let n_ra = rd32(base, na + 4) as u64;
                            let n_bs = rd_other(base, na);
                            let (_, n_ts) = rd_bottom(bb, nb);
                            let n_rb = rd32(base, n_ts + 4) as u64;
                            let next_outcome = if n_bs == nb {
                                StepOutcome::SelfMatch
                            } else if n_ra == n_rb {
                                StepOutcome::Tie
                            } else if n_ra > n_rb {
                                StepOutcome::TopWin
                            } else {
                                StepOutcome::BotWin
                            };
                            let stale = if top_al && !bot_al && pre_ts_w != ra {
                                Some(pre_ts_w)
                            } else if bot_al && !top_al && pre_bs_w != ra {
                                Some(pre_bs_w)
                            } else {
                                None
                            };
                            record_event(
                                &mut trace,
                                StepEvent {
                                    step: step_num,
                                    class,
                                    ra,
                                    rb,
                                    a_mark,
                                    b_mark,
                                    next_outcome,
                                    next_ra: n_ra,
                                    next_rb: n_rb,
                                    stale_mem_width: stale,
                                },
                            );
                        }
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        st.top_wins += 1;
                        if b_mark {
                            st.mark_cuts_top_loser += 1;
                        }
                        if a_mark {
                            st.mark_width_violations += 1;
                        }
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let step_num = cells + 1;
                        let ra_before = ra;
                        let rb_before = rb;
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            st.top_self_alias_k1 += 1;
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            if trace.is_some() {
                                let next_outcome = if ra == rb {
                                    StepOutcome::Tie
                                } else if ra > rb {
                                    StepOutcome::TopWin
                                } else {
                                    StepOutcome::BotWin
                                };
                                record_event(
                                    &mut trace,
                                    StepEvent {
                                        step: step_num,
                                        class: TransitionClass::TopSelfAliasK1,
                                        ra: ra_before,
                                        rb: rb_before,
                                        a_mark,
                                        b_mark,
                                        next_outcome,
                                        next_ra: ra,
                                        next_rb: rb,
                                        stale_mem_width: None,
                                    },
                                );
                            }
                            if ra == rb {
                                st.top_exit_tie += 1;
                            } else if ra < rb {
                                st.top_exit_flip_bot += 1;
                            }
                            continue;
                        }
                        st.top_no_alias += 1;
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if trace.is_some() {
                            let next_outcome = if ra == cur_rb {
                                StepOutcome::Tie
                            } else if ra > cur_rb {
                                StepOutcome::TopWin
                            } else {
                                StepOutcome::BotWin
                            };
                            record_event(
                                &mut trace,
                                StepEvent {
                                    step: step_num,
                                    class: TransitionClass::TopNoAlias,
                                    ra: ra_before,
                                    rb: rb_before,
                                    a_mark,
                                    b_mark,
                                    next_outcome,
                                    next_ra: ra,
                                    next_rb: cur_rb,
                                    stale_mem_width: None,
                                },
                            );
                        }
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            if ra == rb {
                                st.top_exit_tie += 1;
                            } else {
                                st.top_exit_flip_bot += 1;
                            }
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            st.top_wins += 1;
                            let cur_b_mark = (cur_bw as u32 & MARK) != 0;
                            if cur_b_mark {
                                st.mark_cuts_top_loser += 1;
                                if cur_rb != 1 {
                                    st.mark_width_violations += 1;
                                }
                            }
                            let step_i = cells + 1;
                            let ra_i = ra;
                            let rb_i = cur_rb;
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == bs0 {
                                st.top_self_alias_kge2 += 1;
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                if trace.is_some() {
                                    let next_outcome = if ra == rb {
                                        StepOutcome::Tie
                                    } else if ra > rb {
                                        StepOutcome::TopWin
                                    } else {
                                        StepOutcome::BotWin
                                    };
                                    record_event(
                                        &mut trace,
                                        StepEvent {
                                            step: step_i,
                                            class: TransitionClass::TopSelfAliasKge2,
                                            ra: ra_i,
                                            rb: rb_i,
                                            a_mark,
                                            b_mark: cur_b_mark,
                                            next_outcome,
                                            next_ra: ra,
                                            next_rb: rb,
                                            stale_mem_width: None,
                                        },
                                    );
                                }
                                if ra == rb {
                                    st.top_exit_tie += 1;
                                } else if ra < rb {
                                    st.top_exit_flip_bot += 1;
                                }
                                break;
                            }
                            st.top_no_alias += 1;
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if trace.is_some() {
                                let next_outcome = if ra == next_rb {
                                    StepOutcome::Tie
                                } else if ra > next_rb {
                                    StepOutcome::TopWin
                                } else {
                                    StepOutcome::BotWin
                                };
                                record_event(
                                    &mut trace,
                                    StepEvent {
                                        step: step_i,
                                        class: TransitionClass::TopNoAlias,
                                        ra: ra_i,
                                        rb: rb_i,
                                        a_mark,
                                        b_mark: cur_b_mark,
                                        next_outcome,
                                        next_ra: ra,
                                        next_rb,
                                        stale_mem_width: None,
                                    },
                                );
                            }
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                if ra == rb {
                                    st.top_exit_tie += 1;
                                } else {
                                    st.top_exit_flip_bot += 1;
                                }
                                break;
                            }
                        }
                    } else {
                        st.bot_wins += 1;
                        if a_mark {
                            st.mark_cuts_bot_loser += 1;
                        }
                        if b_mark {
                            st.mark_width_violations += 1;
                        }
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let step_num = cells + 1;
                        let ra_before = ra;
                        let rb_before = rb;
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == ts0 {
                            st.bot_self_alias_k1 += 1;
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            if trace.is_some() {
                                let next_outcome = if ra == rb {
                                    StepOutcome::Tie
                                } else if ra > rb {
                                    StepOutcome::TopWin
                                } else {
                                    StepOutcome::BotWin
                                };
                                record_event(
                                    &mut trace,
                                    StepEvent {
                                        step: step_num,
                                        class: TransitionClass::BotSelfAliasK1,
                                        ra: ra_before,
                                        rb: rb_before,
                                        a_mark,
                                        b_mark,
                                        next_outcome,
                                        next_ra: ra,
                                        next_rb: rb,
                                        stale_mem_width: None,
                                    },
                                );
                            }
                            if rb == ra {
                                st.bot_exit_tie += 1;
                            } else if rb < ra {
                                st.bot_exit_flip_top += 1;
                            }
                            continue;
                        }
                        st.bot_no_alias += 1;
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if trace.is_some() {
                            let next_outcome = if cur_ra == rb {
                                StepOutcome::Tie
                            } else if cur_ra > rb {
                                StepOutcome::TopWin
                            } else {
                                StepOutcome::BotWin
                            };
                            record_event(
                                &mut trace,
                                StepEvent {
                                    step: step_num,
                                    class: TransitionClass::BotNoAlias,
                                    ra: ra_before,
                                    rb: rb_before,
                                    a_mark,
                                    b_mark,
                                    next_outcome,
                                    next_ra: cur_ra,
                                    next_rb: rb,
                                    stale_mem_width: None,
                                },
                            );
                        }
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            if rb == ra {
                                st.bot_exit_tie += 1;
                            } else {
                                st.bot_exit_flip_top += 1;
                            }
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            st.bot_wins += 1;
                            let cur_a_mark = (cur_aw as u32 & MARK) != 0;
                            if cur_a_mark {
                                st.mark_cuts_bot_loser += 1;
                                if cur_ra != 1 {
                                    st.mark_width_violations += 1;
                                }
                            }
                            let step_i = cells + 1;
                            let ra_i = cur_ra;
                            let rb_i = rb;
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == ts0 {
                                st.bot_self_alias_kge2 += 1;
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                if trace.is_some() {
                                    let next_outcome = if ra == rb {
                                        StepOutcome::Tie
                                    } else if ra > rb {
                                        StepOutcome::TopWin
                                    } else {
                                        StepOutcome::BotWin
                                    };
                                    record_event(
                                        &mut trace,
                                        StepEvent {
                                            step: step_i,
                                            class: TransitionClass::BotSelfAliasKge2,
                                            ra: ra_i,
                                            rb: rb_i,
                                            a_mark: cur_a_mark,
                                            b_mark,
                                            next_outcome,
                                            next_ra: ra,
                                            next_rb: rb,
                                            stale_mem_width: None,
                                        },
                                    );
                                }
                                if rb == ra {
                                    st.bot_exit_tie += 1;
                                } else if rb < ra {
                                    st.bot_exit_flip_top += 1;
                                }
                                break;
                            }
                            st.bot_no_alias += 1;
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if trace.is_some() {
                                let next_outcome = if next_ra == rb {
                                    StepOutcome::Tie
                                } else if next_ra > rb {
                                    StepOutcome::TopWin
                                } else {
                                    StepOutcome::BotWin
                                };
                                record_event(
                                    &mut trace,
                                    StepEvent {
                                        step: step_i,
                                        class: TransitionClass::BotNoAlias,
                                        ra: ra_i,
                                        rb: rb_i,
                                        a_mark: cur_a_mark,
                                        b_mark,
                                        next_outcome,
                                        next_ra,
                                        next_rb: rb,
                                        stale_mem_width: None,
                                    },
                                );
                            }
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                if rb == ra {
                                    st.bot_exit_tie += 1;
                                } else {
                                    st.bot_exit_flip_top += 1;
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Instrumented lazy splice stream/tag/slot transition census.
    #[inline(never)]
    pub fn census_lookahead_lazy(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<LazyLookaheadCensus, Refusal> {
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
        let mut st = LazyLookaheadCensus::default();
        // SAFETY: Same bounds and pool invariants as `induce_lazy_splice_base`.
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
                ($s:expr, $settle:literal, $fresh_count:literal) => {{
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
                            if $fresh_count {
                                st.fresh_top_stream_tag += 1;
                            }
                            s = (e ^ TAG) as usize;
                        } else {
                            if $fresh_count {
                                st.fresh_top_stream_raw += 1;
                            }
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
                    } else if $fresh_count {
                        st.fresh_top_slot += 1;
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
                ($s:expr, $settle:literal, $fresh_count:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            if $fresh_count {
                                st.fresh_bot_stream_tag += 1;
                            }
                            s = (e ^ TAG) as usize;
                        } else {
                            if $fresh_count {
                                st.fresh_bot_stream_raw += 1;
                            }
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
                    } else if $fresh_count {
                        st.fresh_bot_slot += 1;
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
                st.fresh_entries += 1;
                read_top!(na, false, true);
                read_bottom!(nb, false, true);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        st.cells = (budget - left) as u64;
                        return Ok(st);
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
                    } else if ra > rb {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 {
                            st.top_phase_next_stream += 1;
                        } else if s == bs0 {
                            st.top_phase_next_alias += 1;
                        } else {
                            st.top_phase_next_slot += 1;
                        }
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom!(s, true, false);
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 {
                                st.top_phase_next_stream += 1;
                            } else if next_s == bs0 {
                                st.top_phase_next_alias += 1;
                            } else {
                                st.top_phase_next_slot += 1;
                            }
                            if next_s == 0 || next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                read_bottom!(next_s, true, false);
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
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == 0 {
                            st.bot_phase_next_stream += 1;
                        } else if s == ts0 {
                            st.bot_phase_next_alias += 1;
                        } else {
                            st.bot_phase_next_slot += 1;
                        }
                        if s == 0 || s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            read_top!(s, true, false);
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 {
                                st.bot_phase_next_stream += 1;
                            } else if next_s == ts0 {
                                st.bot_phase_next_alias += 1;
                            } else {
                                st.bot_phase_next_slot += 1;
                            }
                            if next_s == 0 || next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                read_top!(next_s, true, false);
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
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Exhaustive search over binary columns `n = 2..=12` (every primary `p in 0..n`) to find
/// exact smallest-`n` witnesses for every missing-load divergence class, zero-load alias class,
/// stale-before-write tie alias, and non-marked self-match.
pub fn find_smallest_witnesses() -> SmallestWitnesses {
    let mut res = SmallestWitnesses::default();
    let mut kern = ProbeKernel::default();
    let mut out = Vec::new();
    let mut trace = Vec::new();

    for n in 2..=12usize {
        // Group step events by `(class, step, ra, rb, a_mark, b_mark)` within this `n`
        // to find exact same-loaded-state divergence pairs of minimum `n`.
        type Key = (TransitionClass, usize, u64, u64, bool, bool);
        let mut seen: HashMap<Key, (Vec<u8>, u32, StepEvent)> = HashMap::new();

        for bits in 0..(1usize << n) {
            let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
            let recs = column_to_recs(&ll);
            for p in 0..n as u32 {
                trace.clear();
                kern.slots(n, &recs, p, n, &mut out).unwrap();
                let st = kern
                    .census_lookahead_eager(n, &mut out, Some(&mut trace))
                    .unwrap();
                res.mark_width_violations += st.mark_width_violations;

                if res.non_marked_self_match.is_none() && st.non_marked_self_matches > 0 {
                    res.non_marked_self_match = Some(SingleWitness {
                        ll: ll.clone(),
                        p,
                        step: 0,
                        detail: format!(
                            "non_marked_self_matches={}, cells={}",
                            st.non_marked_self_matches, st.cells
                        ),
                    });
                }

                for ev in &trace {
                    match ev.class {
                        TransitionClass::TieDoubleAlias => {
                            if res.tie_double_alias_terminal.is_none()
                                && (ev.a_mark || ev.b_mark)
                                && ev.next_outcome == StepOutcome::SelfMatch
                            {
                                res.tie_double_alias_terminal = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: ra={} rb={} a_mark={} b_mark={} -> terminal SelfMatch",
                                        ev.step, ev.ra, ev.rb, ev.a_mark, ev.b_mark
                                    ),
                                });
                            }
                        }
                        TransitionClass::TopSelfAliasK1 => {
                            if res.top_self_alias_k1.is_none() {
                                res.top_self_alias_k1 = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: ra={} > rb={} s==bs0 -> next ({}, {}) {:?}",
                                        ev.step, ev.ra, ev.rb, ev.next_ra, ev.next_rb, ev.next_outcome
                                    ),
                                });
                            }
                        }
                        TransitionClass::TopSelfAliasKge2 => {
                            if res.top_self_alias_kge2.is_none() {
                                res.top_self_alias_kge2 = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: ra={} > rb={} next_s==bs0 -> next ({}, {}) {:?}",
                                        ev.step, ev.ra, ev.rb, ev.next_ra, ev.next_rb, ev.next_outcome
                                    ),
                                });
                            }
                        }
                        TransitionClass::BotSelfAliasK1 => {
                            if res.bot_self_alias_k1.is_none() {
                                res.bot_self_alias_k1 = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: ra={} < rb={} s==ts0 -> next ({}, {}) {:?}",
                                        ev.step, ev.ra, ev.rb, ev.next_ra, ev.next_rb, ev.next_outcome
                                    ),
                                });
                            }
                        }
                        TransitionClass::BotSelfAliasKge2 => {
                            if res.bot_self_alias_kge2.is_none() {
                                res.bot_self_alias_kge2 = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: ra={} < rb={} next_s==ts0 -> next ({}, {}) {:?}",
                                        ev.step, ev.ra, ev.rb, ev.next_ra, ev.next_rb, ev.next_outcome
                                    ),
                                });
                            }
                        }
                        TransitionClass::TieTopAlias
                            if res.tie_top_alias_stale.is_none() =>
                        {
                            if let Some(w_mem) = ev.stale_mem_width {
                                res.tie_top_alias_stale = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: tie ra=rb={} with na==ts, stale base[ts+4]={} before tie write",
                                        ev.step, ev.ra, w_mem
                                    ),
                                });
                            }
                        }
                        TransitionClass::TieBotAlias
                            if res.tie_bot_alias_stale.is_none() =>
                        {
                            if let Some(w_mem) = ev.stale_mem_width {
                                res.tie_bot_alias_stale = Some(SingleWitness {
                                    ll: ll.clone(),
                                    p,
                                    step: ev.step,
                                    detail: format!(
                                        "step {}: tie ra=rb={} with nb==bs, stale pre-write base[bb[bs+4]+4]={} before tie write",
                                        ev.step, ev.ra, w_mem
                                    ),
                                });
                            }
                        }
                        _ => {}
                    }

                    // Check missing-load divergence pairs (same loaded state, different next outcome):
                    let slot = match ev.class {
                        TransitionClass::TieNoAlias => &mut res.tie_no_alias_pair,
                        TransitionClass::TieTopAlias => &mut res.tie_top_alias_pair,
                        TransitionClass::TieBotAlias => &mut res.tie_bot_alias_pair,
                        TransitionClass::TopNoAlias => &mut res.top_no_alias_pair,
                        TransitionClass::BotNoAlias => &mut res.bot_no_alias_pair,
                        _ => continue,
                    };
                    if slot.is_some() {
                        continue;
                    }
                    let key: Key = (ev.class, ev.step, ev.ra, ev.rb, ev.a_mark, ev.b_mark);
                    if let Some((prev_ll, prev_p, prev_ev)) = seen.get(&key) {
                        if prev_ev.next_outcome != ev.next_outcome
                            && prev_ev.next_outcome != StepOutcome::SelfMatch
                            && ev.next_outcome != StepOutcome::SelfMatch
                        {
                            *slot = Some(DivergencePair {
                                class: ev.class,
                                n,
                                step: ev.step,
                                ra: ev.ra,
                                rb: ev.rb,
                                a_mark: ev.a_mark,
                                b_mark: ev.b_mark,
                                ll1: prev_ll.clone(),
                                p1: *prev_p,
                                next1: prev_ev.next_outcome,
                                next_ra1: prev_ev.next_ra,
                                next_rb1: prev_ev.next_rb,
                                ll2: ll.clone(),
                                p2: p,
                                next2: ev.next_outcome,
                                next_ra2: ev.next_ra,
                                next_rb2: ev.next_rb,
                            });
                        }
                    } else if ev.next_outcome != StepOutcome::SelfMatch {
                        seen.insert(key, (ll.clone(), p, ev.clone()));
                    }
                }
            }
        }

        if res.tie_no_alias_pair.is_some()
            && res.tie_top_alias_pair.is_some()
            && res.tie_bot_alias_pair.is_some()
            && res.top_no_alias_pair.is_some()
            && res.bot_no_alias_pair.is_some()
            && res.tie_double_alias_terminal.is_some()
            && res.top_self_alias_k1.is_some()
            && res.top_self_alias_kge2.is_some()
            && res.bot_self_alias_k1.is_some()
            && res.bot_self_alias_kge2.is_some()
            && res.tie_top_alias_stale.is_some()
            && res.tie_bot_alias_stale.is_some()
            && res.non_marked_self_match.is_some()
        {
            break;
        }
    }

    res
}
