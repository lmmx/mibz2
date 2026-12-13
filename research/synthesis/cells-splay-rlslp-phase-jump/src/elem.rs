#![forbid(unsafe_code)]

use std::time::Instant;

use crate::grammar::{Counters, Grammar, RunBlock, StateSnapshot, NONE};

/// Faithful elementary Cells slot-list engine matching `src/cells.rs::induce_cells`:
/// - `top_prev[t]`: backward link in top order (`NONE` before first)
/// - `bot_prev[b]`: backward link in bottom order (`NONE` before first)
/// - `bot_top[b]`: the top slot holding the band at bottom slot `b`
/// - `top_bot[t]`: the bottom slot of the band at top slot `t`
/// - `top_width[t]`, `top_word[t]`, `top_mark[t]`, `top_mark_off[t]`
///
/// Supports both full-speed induction (matching `src/cells.rs` counters) and
/// step-by-step replay for exact phase-boundary verification.
pub struct ElemCells {
    pub n: usize,
    pub d: usize,
    pub top_prev: Vec<u32>,
    pub top_width: Vec<u32>,
    pub top_word: Vec<u32>,
    pub top_bot: Vec<u32>,
    pub top_mark: Vec<bool>,
    pub top_mark_off: Vec<u64>,

    pub bot_prev: Vec<u32>,
    pub bot_top: Vec<u32>,

    pub grammar: Grammar,
    pub ctr: Counters,

    // Active register state matching `induce_cells`
    pub sa: u32,
    pub sb: u32,
    pub fresh: bool,
    pub na: u32,
    pub nb: u32,
    pub ra: u32,
    pub rb: u32,
    pub aw: u32,
    pub bw: u32,
    pub am: bool,
    pub bm: bool,
    pub a_off: u64,
    pub b_off: u64,
    pub bs: u32,
    pub ts: u32,
    pub fa: u32,
    pub fb: u32,

    pub done: bool,
    pub root_word: u32,
    pub root_mark_off: u64,
}

impl ElemCells {
    pub fn new(blk: &RunBlock) -> Self {
        let t0 = Instant::now();
        let d = blk.d();
        let mut ctr = Counters::default();
        let mut top_prev = vec![NONE; d];
        let mut top_width = vec![0u32; d];
        let mut top_word = vec![0u32; d];
        let mut top_bot = vec![NONE; d];
        let mut top_mark = vec![false; d];
        let top_mark_off = vec![0u64; d];
        let mut bot_prev = vec![NONE; d];
        let mut bot_top = vec![NONE; d];

        let bot_order = blk.initial_bottom_order();
        for t in 0..d {
            top_prev[t] = if t == 0 { NONE } else { (t - 1) as u32 };
            top_width[t] = blk.widths[t];
            top_word[t] = blk.bytes[t] as u32;
            top_mark[t] = t as u32 == blk.mark_band;
            ctr.init_width_reads += 1;
            ctr.init_slot_writes += 1;
        }
        for (b, &t) in bot_order.iter().enumerate() {
            bot_prev[b] = if b == 0 { NONE } else { (b - 1) as u32 };
            bot_top[b] = t;
            top_bot[t as usize] = b as u32;
            ctr.init_slot_writes += 1;
        }
        ctr.build_ns = t0.elapsed().as_nanos() as u64;

        Self {
            n: blk.n,
            d,
            top_prev,
            top_width,
            top_word,
            top_bot,
            top_mark,
            top_mark_off,
            bot_prev,
            bot_top,
            grammar: Grammar::with_capacity(d * 2),
            ctr,
            sa: (d - 1) as u32,
            sb: (d - 1) as u32,
            fresh: true,
            na: NONE,
            nb: NONE,
            ra: 0,
            rb: 0,
            aw: NONE,
            bw: NONE,
            am: false,
            bm: false,
            a_off: 0,
            b_off: 0,
            bs: NONE,
            ts: NONE,
            fa: NONE,
            fb: NONE,
            done: false,
            root_word: NONE,
            root_mark_off: 0,
        }
    }

    #[inline]
    fn load_fresh(&mut self) {
        let sa = self.sa as usize;
        let sb = self.sb as usize;
        self.na = self.top_prev[sa];
        self.ra = self.top_width[sa];
        self.aw = self.top_word[sa];
        self.am = self.top_mark[sa];
        self.a_off = self.top_mark_off[sa];
        self.bs = self.top_bot[sa];

        self.nb = self.bot_prev[sb];
        self.ts = self.bot_top[sb];
        let ts = self.ts as usize;
        self.rb = self.top_width[ts];
        self.bw = self.top_word[ts];
        self.bm = self.top_mark[ts];
        self.b_off = self.top_mark_off[ts];

        self.fa = self.sa;
        self.fb = self.sb;
        self.ctr.search_width_reads += 2;
        self.ctr.induce_width_reads += 2;
        self.fresh = false;
    }

    /// Execute one elementary event (either a self-closure, a tie, or a strict cut).
    /// Returns `true` if a cut/tie occurred, `false` if self-closure (either finished or dropped cycle).
    pub fn step_one(&mut self) -> bool {
        if self.done {
            return false;
        }
        if self.fresh {
            self.load_fresh();
            if self.bs == self.sb {
                self.ctr.self_closures += 1;
                if self.am {
                    self.done = true;
                    self.root_word = self.aw;
                    self.root_mark_off = self.a_off;
                    return false;
                }
                self.sa = self.na;
                self.sb = self.nb;
                self.fresh = true;
                return false;
            }
        }

        // Perform one elementary cut (A = top front, B = bot front).
        self.ctr.elem_cuts += 1;
        let m = self.am || self.bm;
        let off = if self.am {
            self.a_off
        } else if self.bm {
            self.grammar.len(self.aw) + self.b_off
        } else {
            0
        };
        let cw = self.grammar.concat(self.aw, self.bw, m, &mut self.ctr);

        if self.ra == self.rb {
            self.ctr.ties += 1;
            let ts = self.ts as usize;
            let bs = self.bs as usize;
            self.top_width[ts] = self.ra;
            self.top_word[ts] = cw;
            self.top_mark[ts] = m;
            self.top_mark_off[ts] = off;
            self.top_bot[ts] = self.bs;
            self.bot_top[bs] = self.ts;
            self.ctr.induce_slot_writes += 2;
            self.sa = self.na;
            self.sb = self.nb;
            self.fresh = true;
        } else if self.ra > self.rb {
            let ts = self.ts as usize;
            let bs = self.bs as usize;
            let fb = self.fb as usize;
            self.top_width[ts] = self.rb;
            self.top_word[ts] = cw;
            self.top_mark[ts] = m;
            self.top_mark_off[ts] = off;
            self.top_bot[ts] = self.bs;

            self.bot_prev[fb] = self.bot_prev[bs];
            self.bot_prev[bs] = self.fb;
            self.bot_top[bs] = self.ts;
            self.ctr.induce_slot_writes += 3;

            self.bs = self.fb;
            self.ra -= self.rb;
            let s = self.nb;
            self.fb = s;
            let su = s as usize;
            self.nb = self.bot_prev[su];
            self.ts = self.bot_top[su];
            let tsu = self.ts as usize;
            self.rb = self.top_width[tsu];
            self.bw = self.top_word[tsu];
            self.bm = self.top_mark[tsu];
            self.b_off = self.top_mark_off[tsu];
            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
        } else {
            let ts = self.ts as usize;
            let bs = self.bs as usize;
            let fa = self.fa as usize;
            self.bot_top[bs] = self.ts;
            self.top_prev[fa] = self.top_prev[ts];
            self.top_prev[ts] = self.fa;
            self.top_width[ts] = self.ra;
            self.top_word[ts] = cw;
            self.top_mark[ts] = m;
            self.top_mark_off[ts] = off;
            self.top_bot[ts] = self.bs;
            self.ctr.induce_slot_writes += 3;

            self.ts = self.fa;
            self.rb -= self.ra;
            let s = self.na;
            self.fa = s;
            let su = s as usize;
            self.na = self.top_prev[su];
            self.ra = self.top_width[su];
            self.aw = self.top_word[su];
            self.am = self.top_mark[su];
            self.a_off = self.top_mark_off[su];
            self.bs = self.top_bot[su];
            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
        }
        true
    }

    /// Run to completion and decode the output block.
    pub fn run_all(&mut self, out: &mut Vec<u8>) {
        let t0 = Instant::now();
        while !self.done {
            self.step_one();
        }
        self.ctr.induce_ns = t0.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        self.grammar.write_block(
            self.root_word,
            self.root_mark_off,
            self.n,
            out,
            &mut self.ctr,
        );
        self.ctr.write_ns = t1.elapsed().as_nanos() as u64;
    }

    /// Materialize the exact live geometry and expanded words (canonicalized by position in top
    /// order so we can compare against any other representation without depending on internal slot IDs).
    pub fn snapshot(&self) -> StateSnapshot {
        assert!(!self.done);
        // Walk live top chain backwards from front to left, then reverse.
        // Note: if !self.fresh, the active front slots `fa` (top) and `fb` (bot) hold live
        // register values `(ra, aw, am, a_off, bs)` and `(rb, bw, bm, b_off, ts)`!
        // Specifically:
        // - In top order: front is `fa`, prev is `na`, and `ts` holds B (whose width/word are in rb/bw/bm/b_off)
        //   while `fa` holds A (whose width/word are in ra/aw/am/a_off, and bottom slot is `bs`).
        // - In bot order: front is `fb` (pointing to `ts`), prev is `nb`, and `bs` holds A (pointing to `fa`).
        let mut top_slots = Vec::new();
        let mut cur = if self.fresh { self.sa } else { self.fa };
        let mut first = true;
        while cur != NONE {
            top_slots.push(cur);
            cur = if first && !self.fresh {
                first = false;
                self.na
            } else {
                self.top_prev[cur as usize]
            };
        }
        top_slots.reverse();

        let mut bot_slots = Vec::new();
        let mut cur = if self.fresh { self.sb } else { self.fb };
        let mut first = true;
        while cur != NONE {
            bot_slots.push(cur);
            cur = if first && !self.fresh {
                first = false;
                self.nb
            } else {
                self.bot_prev[cur as usize]
            };
        }
        bot_slots.reverse();

        assert_eq!(top_slots.len(), bot_slots.len());
        let k = top_slots.len();

        // Map top slot -> canonical rank 0..k
        let mut rank_of_top = vec![NONE; self.d];
        for (idx, &t) in top_slots.iter().enumerate() {
            rank_of_top[t as usize] = idx as u32;
        }

        let mut bot_order = Vec::with_capacity(k);
        for &b in &bot_slots {
            let t = if !self.fresh && b == self.bs {
                self.fa
            } else if !self.fresh && b == self.fb {
                self.ts
            } else {
                self.bot_top[b as usize]
            };
            let r = rank_of_top[t as usize];
            assert!(r != NONE, "bottom slot {b} -> top slot {t} not live");
            bot_order.push(r);
        }

        let mut widths = Vec::with_capacity(k);
        let mut words = Vec::with_capacity(k);
        let mut mark_top_pos = None;
        let mut mark_offset = 0;

        for (idx, &t) in top_slots.iter().enumerate() {
            let (w, wid, m, off) = if !self.fresh && t == self.fa {
                (self.ra, self.aw, self.am, self.a_off)
            } else if !self.fresh && t == self.ts {
                (self.rb, self.bw, self.bm, self.b_off)
            } else {
                let tu = t as usize;
                (
                    self.top_width[tu],
                    self.top_word[tu],
                    self.top_mark[tu],
                    self.top_mark_off[tu],
                )
            };
            widths.push(w);
            let mut buf = Vec::new();
            self.grammar.expand_word(wid, &mut buf);
            words.push(buf);
            if m {
                assert!(mark_top_pos.is_none());
                mark_top_pos = Some(idx);
                mark_offset = off;
            }
        }

        StateSnapshot {
            top_order: (0..k as u32).collect(),
            bot_order,
            widths,
            words,
            mark_top_pos,
            mark_offset,
        }
    }
}
