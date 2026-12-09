//! Faithful `#![forbid(unsafe_code)]` W16 Cells constructor & writer models
//! matching `src/cells.rs` and `src/cells_owned.rs` semantics, plus bottom-order
//! successor (`next_bottom`) live-twin recognition arms and exact census.

use std::collections::HashMap;

pub const SMALL: u32 = 16;
pub const MARK: u32 = 1 << 31;
pub const SHIFT: usize = 1;
pub const NONE: u32 = u32::MAX;
pub const NIL: u32 = u32::MAX;

/// A descriptor `u64` matches `src/cells.rs`:
/// low 32 bits = length (with bit 31 = MARK),
/// high 32 bits = offset:
/// - `< ARENA_TAG` (`0..arena.len()`): inline bytes in `arena` (single bytes at `0..256`)
/// - `>= RULE_TAG`: rule index `(off - RULE_TAG)` in `rules`
pub const RULE_TAG: u32 = 1 << 30;

#[inline(always)]
pub fn desc_len(w: u64) -> u32 {
    w as u32
}

#[inline(always)]
pub fn desc_raw_len(w: u64) -> u32 {
    (w as u32) & !MARK
}

#[inline(always)]
pub fn desc_off(w: u64) -> u32 {
    (w >> 32) as u32
}

#[inline(always)]
pub fn make_desc(len: u32, off: u32) -> u64 {
    (len as u64) | ((off as u64) << 32)
}

#[inline(always)]
pub fn is_rule(w: u64) -> bool {
    desc_off(w) >= RULE_TAG
}

#[inline(always)]
pub fn rule_idx(w: u64) -> usize {
    (desc_off(w) - RULE_TAG) as usize
}

/// Top slot matching `src/cells.rs`'s 20-byte `SLOT`:
/// `(prev_top, width, word_desc, bot_slot)`.
#[derive(Clone, Copy, Default)]
pub struct TopSlot {
    pub prev: u32,
    pub rem: u32,
    pub word: u64,
    pub other: u32,
}

/// Bottom slot matching `src/cells.rs`'s 8-byte `BSLOT`:
/// `(prev_bot, top_slot)`.
#[derive(Clone, Copy, Default)]
pub struct BotSlot {
    pub prev: u32,
    pub top: u32,
}

/// A parsed bzip2 block in `runs::front` record format (`byte << 8 | len`, `len in 1..=127`).
#[derive(Clone)]
pub struct BlockInput {
    pub id: usize,
    pub n: usize,
    pub p: u32,
    pub recs: Vec<u16>,
    pub admitted: bool,
}

/// Convert raw L-column bytes into `runs::front` records (`byte << 8 | len`, max 127 per record).
pub fn records_from_column(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let b = ll[i];
        let mut run = 1usize;
        while i + run < ll.len() && ll[i + run] == b && run < 127 {
            run += 1;
        }
        recs.push(((b as u16) << 8) | (run as u16));
        i += run;
    }
    recs
}

/// Direct LF walk reference inverter (byte-exact ground truth).
pub fn direct_lf_invert(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
    let n = ll.len();
    if n == 0 {
        return Vec::new();
    }
    let mut counts = [0u32; 256];
    for &b in ll {
        counts[b as usize] += 1;
    }
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        base[i] = acc;
        acc += counts[i];
    }
    let mut tt = vec![0u32; n];
    for (row, &b) in ll.iter().enumerate() {
        let pos = base[b as usize] as usize;
        base[b as usize] += 1;
        tt[pos] = ((row as u32) << 8) | (b as u32);
    }
    let mut out = vec![0u8; n];
    let mut idx = orig_ptr as usize;
    for slot in &mut out {
        let entry = tt[idx];
        *slot = (entry & 0xFF) as u8;
        idx = (entry >> 8) as usize;
    }
    out
}

/// Reconstruct the L-column from `runs::front` records.
pub fn column_from_records(recs: &[u16], n: usize) -> Vec<u8> {
    let mut ll = Vec::with_capacity(n);
    for &rec in recs {
        let b = (rec >> 8) as u8;
        let len = (rec & 0xFF) as usize;
        ll.resize(ll.len() + len, b);
    }
    assert_eq!(ll.len(), n);
    ll
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InduceResult {
    pub word: u64,
    pub cells: usize,
    pub rules_created: usize,
    #[allow(dead_code)]
    pub arena_bytes: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WriterStats {
    pub used_owned: bool,
    pub rules_total: usize,
    pub arena_dispatches: usize,
    pub deferred_copies: usize,
    pub sourced_bytes: usize,
    pub double_cmd_parents: usize,
}

/// Reusable workspace for the faithful W16 Cells constructors and writers.
pub struct CellsWorkspace {
    pub tops: Vec<TopSlot>,
    pub bots: Vec<BotSlot>,
    /// Separate `b_next` array so Arm A (baseline) never allocates/touches it.
    pub b_next: Vec<u32>,
    /// Byte arena: `0..256` holds single bytes, followed by `16` bytes of slack,
    /// followed by inline `2..=16`-byte words (plus 16-byte tail slack for slice ops).
    pub arena: Vec<u8>,
    pub arena_top: usize,
    /// Rule records: `(left_desc, right_desc)`.
    pub rules: Vec<(u64, u64)>,
    /// Writer position table.
    pub pos: Vec<u32>,
    pub letters: usize,
}

impl Default for CellsWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl CellsWorkspace {
    pub fn new() -> Self {
        Self {
            tops: Vec::new(),
            bots: Vec::new(),
            b_next: Vec::new(),
            arena: Vec::new(),
            arena_top: 272,
            rules: Vec::new(),
            pos: Vec::new(),
            letters: 0,
        }
    }

    /// Production `src/cells.rs::slots` exact semantics (merges adjacent same-byte
    /// records and splits the primary row `p` into up to 3 letters).
    /// When `with_next` is true, also initializes `b_next[k] = k + 1` (`NONE` at `rr - 1`).
    pub fn slots(&mut self, n: usize, recs: &[u16], p: u32, with_next: bool) {
        assert!(n > 0 && (p as usize) < n);
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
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
            row += len;
        }
        assert_eq!(row as usize, n);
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
        cnt[cz + 1] += u32::from(off > 0) + u32::from(total - off > 1);
        let letters: usize = cnt.iter().map(|&v| v as usize).sum();
        self.letters = letters;

        self.tops.resize(letters, TopSlot::default());
        self.bots.resize(letters, BotSlot::default());
        if with_next {
            self.b_next.resize(letters, NONE);
            for (k, slot) in self.b_next.iter_mut().enumerate() {
                *slot = if k + 1 < letters {
                    (k + 1) as u32
                } else {
                    NONE
                };
            }
        }

        // Reserve arena & rules generously to avoid reallocation inside timed induction.
        let need_arena = 272 + 16 * (n.min(recs.len() * 8 + 64)) + 64;
        if self.arena.len() < need_arena {
            self.arena.resize(need_arena, 0);
        }
        for b in 0..256 {
            self.arena[b] = b as u8;
        }
        self.arena_top = 272;
        self.rules.clear();
        let need_rules = recs.len().saturating_mul(2) + 64;
        if self.rules.capacity() < need_rules {
            self.rules.reserve(need_rules - self.rules.capacity());
        }

        // Prefix sums for bottom order.
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;

        macro_rules! push_letter {
            ($lam:expr, $c:expr, $marked:expr) => {{
                let c = $c;
                let k = cnt[c] as usize;
                cnt[c] += 1;
                let len = if $marked { 1 | MARK } else { 1 };
                let lw = make_desc(len, c as u32);
                self.tops[t] = TopSlot {
                    prev: if t == 0 { NONE } else { (t - 1) as u32 },
                    rem: $lam,
                    word: lw,
                    other: k as u32,
                };
                self.bots[k] = BotSlot {
                    prev: if k == 0 { NONE } else { (k - 1) as u32 },
                    top: t as u32,
                };
                t += 1;
            }};
        }

        while i < nrec {
            if i == ia {
                if off > 0 {
                    push_letter!(off, cz, false);
                }
                push_letter!(1, cz, true);
                if total - off > 1 {
                    push_letter!(total - off - 1, cz, false);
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
            push_letter!(lam, c, false);
        }
        debug_assert_eq!(t, letters);
    }

    #[inline(always)]
    fn ensure_arena(&mut self, need: usize) {
        if self.arena_top + need + 32 > self.arena.len() {
            let new_len = (self.arena.len() * 2).max(self.arena_top + need + 64);
            self.arena.resize(new_len, 0);
        }
    }

    /// Arm A: Unmodified W16 `induce_cells` baseline (no `b_next`, no reuse checks).
    #[inline(never)]
    pub fn induce_baseline(&mut self) -> InduceResult {
        let rr = self.letters;
        let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
        let mut cells = 0usize;

        'fresh: loop {
            let ta = self.tops[sa as usize];
            let mut na = ta.prev;
            let mut ra = ta.rem;
            let mut aw = ta.word;
            let mut bs = ta.other;

            let bb = self.bots[sb as usize];
            let mut nb = bb.prev;
            let mut ts = bb.top;
            let tb = self.tops[ts as usize];
            let mut rb = tb.rem;
            let mut bw = tb.word;
            let (mut fa, mut fb) = (sa, sb);

            if bs == sb {
                if desc_len(aw) & MARK != 0 {
                    return InduceResult {
                        word: aw,
                        cells,
                        rules_created: self.rules.len(),
                        arena_bytes: self.arena_top - 272,
                    };
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                cells += 1;
                let (la, lb) = (desc_len(aw), desc_len(bw));
                let len = (la as u64) + (lb as u64);
                let small = len <= SMALL as u64;
                let cw = if small {
                    let len_u = len as usize;
                    let la_u = la as usize;
                    let lb_u = lb as usize;
                    self.ensure_arena(len_u);
                    let top = self.arena_top;
                    let ao = desc_off(aw) as usize;
                    let bo = desc_off(bw) as usize;
                    self.arena.copy_within(ao..ao + la_u, top);
                    self.arena.copy_within(bo..bo + lb_u, top + la_u);
                    self.arena_top = top + len_u;
                    make_desc(len as u32, top as u32)
                } else {
                    let idx = self.rules.len() as u32;
                    self.rules.push((aw, bw));
                    make_desc(len as u32, RULE_TAG + idx)
                };

                if ra == rb {
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots[bs as usize].top = ts;
                    sa = na;
                    sb = nb;
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts as usize].rem = rb;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    let prev_bs = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = prev_bs;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    bs = fb;
                    ra -= rb;

                    let s = nb;
                    fb = s;
                    let bslot = self.bots[s as usize];
                    nb = bslot.prev;
                    ts = bslot.top;
                    let tslot = self.tops[ts as usize];
                    rb = tslot.rem;
                    bw = tslot.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    let prev_ts = self.tops[ts as usize].prev;
                    self.tops[fa as usize].prev = prev_ts;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    let tslot = self.tops[s as usize];
                    na = tslot.prev;
                    ra = tslot.rem;
                    aw = tslot.word;
                    bs = tslot.other;
                }
            }
        }
    }

    /// Arm B: Bottom-order successor reuse for inline `<= 16 B` arena words ONLY.
    /// Keeps `> 16 B` rules fresh so unmodified `write_owned` runs unchanged.
    #[inline(never)]
    pub fn induce_inline_succ(&mut self) -> InduceResult {
        let rr = self.letters;
        let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
        let mut cells = 0usize;

        'fresh: loop {
            let ta = self.tops[sa as usize];
            let mut na = ta.prev;
            let mut ra = ta.rem;
            let mut aw = ta.word;
            let mut bs = ta.other;

            let bb = self.bots[sb as usize];
            let mut nb = bb.prev;
            let mut ts = bb.top;
            let tb = self.tops[ts as usize];
            let mut rb = tb.rem;
            let mut bw = tb.word;
            let (mut fa, mut fb) = (sa, sb);

            if bs == sb {
                if desc_len(aw) & MARK != 0 {
                    return InduceResult {
                        word: aw,
                        cells,
                        rules_created: self.rules.len(),
                        arena_bytes: self.arena_top - 272,
                    };
                }
                if nb != NONE {
                    self.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                cells += 1;
                let (la, lb) = (desc_len(aw), desc_len(bw));
                let len = (la as u64) + (lb as u64);
                let small = len <= SMALL as u64;
                let cw = if small {
                    let len_u = len as usize;
                    let la_u = la as usize;
                    let lb_u = lb as usize;
                    let ao = desc_off(aw) as usize;
                    let bo = desc_off(bw) as usize;

                    let mut reused = 0u64;
                    let succ = self.b_next[bs as usize];
                    if succ != NONE && succ != fb {
                        let s_ts = self.bots[succ as usize].top;
                        let sw = self.tops[s_ts as usize].word;
                        if desc_len(sw) == len as u32 {
                            let so = desc_off(sw) as usize;
                            if self.arena[so..so + la_u] == self.arena[ao..ao + la_u]
                                && self.arena[so + la_u..so + len_u] == self.arena[bo..bo + lb_u]
                            {
                                reused = sw;
                            }
                        }
                    }

                    if reused != 0 {
                        reused
                    } else {
                        self.ensure_arena(len_u);
                        let top = self.arena_top;
                        self.arena.copy_within(ao..ao + la_u, top);
                        self.arena.copy_within(bo..bo + lb_u, top + la_u);
                        self.arena_top = top + len_u;
                        make_desc(len as u32, top as u32)
                    }
                } else {
                    let idx = self.rules.len() as u32;
                    self.rules.push((aw, bw));
                    make_desc(len as u32, RULE_TAG + idx)
                };

                if ra == rb {
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots[bs as usize].top = ts;
                    if nb != NONE {
                        self.b_next[nb as usize] = NONE;
                    }
                    sa = na;
                    sb = nb;
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts as usize].rem = rb;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    // Detach fb from right end first (handles bs == nb cleanly).
                    self.b_next[nb as usize] = NONE;
                    let prev_bs = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = prev_bs;
                    self.b_next[fb as usize] = bs;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    if prev_bs != NONE {
                        self.b_next[prev_bs as usize] = fb;
                    }
                    bs = fb;
                    ra -= rb;

                    let s = nb;
                    fb = s;
                    let bslot = self.bots[s as usize];
                    nb = bslot.prev;
                    ts = bslot.top;
                    let tslot = self.tops[ts as usize];
                    rb = tslot.rem;
                    bw = tslot.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    let prev_ts = self.tops[ts as usize].prev;
                    self.tops[fa as usize].prev = prev_ts;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    let tslot = self.tops[s as usize];
                    na = tslot.prev;
                    ra = tslot.rem;
                    aw = tslot.word;
                    bs = tslot.other;
                }
            }
        }
    }

    /// Arm C (and C+ when `SKIP_MARK == true`, and D when `INLINE_SHARE == false`):
    /// Inductive bottom-order successor reuse with ZERO hash table.
    /// - When `INLINE_SHARE` is true, `<= 16 B` arena words are canonicalised by byte compare
    ///   against `S = b_next[bs]`, which feeds canonical physical handles into `> 16 B` joins
    ///   so `> 16 B` checks are just `(sa, sb) == (aw, bw)`.
    /// - When `INLINE_SHARE` is false (Arm D), only `> 16 B` joins check `(sa, sb) == (aw, bw)`
    ///   with fresh `<= 16 B` arena offsets.
    #[inline(never)]
    pub fn induce_succ_generic<const INLINE_SHARE: bool, const SKIP_MARK: bool>(
        &mut self,
        check_dlist: bool,
    ) -> InduceResult {
        let rr = self.letters;
        let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);
        let mut cells = 0usize;

        'fresh: loop {
            if check_dlist {
                self.assert_bottom_dlist(sb);
            }
            let ta = self.tops[sa as usize];
            let mut na = ta.prev;
            let mut ra = ta.rem;
            let mut aw = ta.word;
            let mut bs = ta.other;

            let bb = self.bots[sb as usize];
            let mut nb = bb.prev;
            let mut ts = bb.top;
            let tb = self.tops[ts as usize];
            let mut rb = tb.rem;
            let mut bw = tb.word;
            let (mut fa, mut fb) = (sa, sb);

            if bs == sb {
                if desc_len(aw) & MARK != 0 {
                    return InduceResult {
                        word: aw,
                        cells,
                        rules_created: self.rules.len(),
                        arena_bytes: self.arena_top - 272,
                    };
                }
                if nb != NONE {
                    self.b_next[nb as usize] = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                if check_dlist {
                    self.assert_bottom_dlist(fb);
                }
                cells += 1;
                let (la, lb) = (desc_len(aw), desc_len(bw));
                let len = (la as u64) + (lb as u64);
                let marked = ((la | lb) & MARK) != 0;
                let small = len <= SMALL as u64;

                let cw = if small {
                    let len_u = len as usize;
                    let la_u = la as usize;
                    let lb_u = lb as usize;
                    let ao = desc_off(aw) as usize;
                    let bo = desc_off(bw) as usize;
                    let mut reused = 0u64;

                    if INLINE_SHARE {
                        let mut succ = self.b_next[bs as usize];
                        if succ != NONE && succ != fb {
                            let s_ts = self.bots[succ as usize].top;
                            let mut sw = self.tops[s_ts as usize].word;
                            if SKIP_MARK && (desc_len(sw) & MARK) != 0 {
                                succ = self.b_next[succ as usize];
                                if succ != NONE && succ != fb {
                                    let s2_ts = self.bots[succ as usize].top;
                                    sw = self.tops[s2_ts as usize].word;
                                } else {
                                    sw = 0;
                                }
                            }
                            if sw != 0 && desc_len(sw) == len as u32 {
                                let so = desc_off(sw) as usize;
                                if self.arena[so..so + la_u] == self.arena[ao..ao + la_u]
                                    && self.arena[so + la_u..so + len_u]
                                        == self.arena[bo..bo + lb_u]
                                {
                                    reused = sw;
                                }
                            }
                        }
                    }

                    if reused != 0 {
                        reused
                    } else {
                        self.ensure_arena(len_u);
                        let top = self.arena_top;
                        self.arena.copy_within(ao..ao + la_u, top);
                        self.arena.copy_within(bo..bo + lb_u, top + la_u);
                        self.arena_top = top + len_u;
                        make_desc(len as u32, top as u32)
                    }
                } else {
                    let mut reused = 0u64;
                    if !marked {
                        let mut succ = self.b_next[bs as usize];
                        if succ != NONE && succ != fb {
                            let s_ts = self.bots[succ as usize].top;
                            let mut sw = self.tops[s_ts as usize].word;
                            if SKIP_MARK && (desc_len(sw) & MARK) != 0 {
                                succ = self.b_next[succ as usize];
                                if succ != NONE && succ != fb {
                                    let s2_ts = self.bots[succ as usize].top;
                                    sw = self.tops[s2_ts as usize].word;
                                } else {
                                    sw = 0;
                                }
                            }
                            if sw != 0 && desc_len(sw) == len as u32 {
                                let (r_a, r_b) = self.rules[rule_idx(sw)];
                                if r_a == aw && r_b == bw {
                                    reused = sw;
                                }
                            }
                        }
                    }
                    if reused != 0 {
                        reused
                    } else {
                        let idx = self.rules.len() as u32;
                        self.rules.push((aw, bw));
                        make_desc(len as u32, RULE_TAG + idx)
                    }
                };

                if ra == rb {
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots[bs as usize].top = ts;
                    if nb != NONE {
                        self.b_next[nb as usize] = NONE;
                    }
                    sa = na;
                    sb = nb;
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts as usize].rem = rb;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.b_next[nb as usize] = NONE;
                    let prev_bs = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = prev_bs;
                    self.b_next[fb as usize] = bs;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    if prev_bs != NONE {
                        self.b_next[prev_bs as usize] = fb;
                    }
                    bs = fb;
                    ra -= rb;

                    let s = nb;
                    fb = s;
                    let bslot = self.bots[s as usize];
                    nb = bslot.prev;
                    ts = bslot.top;
                    let tslot = self.tops[ts as usize];
                    rb = tslot.rem;
                    bw = tslot.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    let prev_ts = self.tops[ts as usize].prev;
                    self.tops[fa as usize].prev = prev_ts;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;

                    let s = na;
                    fa = s;
                    let tslot = self.tops[s as usize];
                    na = tslot.prev;
                    ra = tslot.rem;
                    aw = tslot.word;
                    bs = tslot.other;
                }
            }
        }
    }

    /// Assert full doubly-linked consistency of the live bottom list ending at `rightmost`.
    fn assert_bottom_dlist(&self, rightmost: u32) {
        assert_eq!(self.b_next[rightmost as usize], NONE);
        let mut cur = rightmost;
        let mut steps = 0usize;
        while cur != NONE {
            steps += 1;
            assert!(steps <= self.letters, "cycle in bottom list");
            let prev = self.bots[cur as usize].prev;
            if prev != NONE {
                assert_eq!(self.b_next[prev as usize], cur, "broken b_next link");
            }
            cur = prev;
        }
    }

    /// Unmodified `src/cells_owned.rs::write_owned` (for Arm A & Arm B).
    /// Falls back to `write_cells` on non-full-period blocks.
    #[inline(never)]
    pub fn write_owned(&mut self, word: u64, n: usize, out: &mut Vec<u8>) -> WriterStats {
        let p = desc_raw_len(word) as usize;
        let nr = self.rules.len();
        if p != n || nr == 0 || !is_rule(word) || rule_idx(word) != nr - 1 {
            return self.write_cells_fallback(word, n, out);
        }
        out.resize(n, 0);
        self.pos.resize(nr, NIL);
        self.pos.fill(NIL);

        let start = self.find_start(word, p);
        self.pos[nr - 1] = ((p - start) % p) as u32;

        // Scratch command list stored in-place over already-read rule slots (`tail..nr`),
        // matching `src/cells_owned.rs::owned_scan`.
        let mut tail = nr;
        let (mut na, mut nb) = (u64::MAX, u64::MAX);
        let mut arena_dispatches = 0usize;
        let mut sourced_bytes = 0usize;

        for j in (0..nr).rev() {
            let (a, b) = self.rules[j];
            let q = self.pos[j];
            if (q as usize) < p {
                let mut right = q + desc_raw_len(a);
                if (right as usize) >= p {
                    right -= p as u32;
                }
                for (w, later, d) in [(a, na, q), (b, nb, right)] {
                    if !is_rule(w) {
                        let off = desc_off(w) as usize;
                        let len = desc_raw_len(w) as usize;
                        let du = d as usize;
                        out[du..du + len].copy_from_slice(&self.arena[off..off + len]);
                        arena_dispatches += 1;
                    } else if w == later {
                        if tail > j {
                            tail -= 1;
                            self.rules[tail] = (w, d as u64);
                        }
                    } else {
                        self.pos[rule_idx(w)] = d;
                    }
                }
            }
            na = a;
            nb = b;
        }

        let deferred_copies = nr - tail;
        for i in tail..nr {
            let (w, d_u64) = self.rules[i];
            let d = d_u64 as usize;
            let f = self.pos[rule_idx(w)] as usize;
            let l = desc_len(w) as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                out.copy_within(f..f + l, d);
                sourced_bytes += l;
            }
        }

        WriterStats {
            used_owned: true,
            rules_total: nr,
            arena_dispatches,
            deferred_copies,
            sourced_bytes,
            double_cmd_parents: 0,
        }
    }

    /// Sharing-aware first-claim reverse-scan writer (for Arm C, C+, D).
    /// Matches ChatGPT 02:12Z `canonical_owner_scan_check.py`: first reverse reference
    /// claims `pos[r]`; any subsequent reference (`pos[r] != NIL`) enqueues a copy
    /// command in-place over `rules[tail..nr]`. Falls back to `write_cells` on
    /// non-full-period blocks.
    #[inline(never)]
    pub fn write_owned_shared(&mut self, word: u64, n: usize, out: &mut Vec<u8>) -> WriterStats {
        let p = desc_raw_len(word) as usize;
        let nr = self.rules.len();
        if p != n || nr == 0 || !is_rule(word) || rule_idx(word) != nr - 1 {
            return self.write_cells_fallback(word, n, out);
        }
        out.resize(n, 0);
        self.pos.resize(nr, NIL);
        self.pos.fill(NIL);

        let start = self.find_start(word, p);
        self.pos[nr - 1] = ((p - start) % p) as u32;

        let mut tail = nr;
        let mut arena_dispatches = 0usize;
        let mut sourced_bytes = 0usize;
        let mut double_cmd_parents = 0usize;

        for j in (0..nr).rev() {
            let (a, b) = self.rules[j];
            let q = self.pos[j];
            if (q as usize) < p {
                let mut right = q + desc_raw_len(a);
                if (right as usize) >= p {
                    right -= p as u32;
                }
                let mut saved_here = 0usize;
                for (w, d) in [(a, q), (b, right)] {
                    if !is_rule(w) {
                        let off = desc_off(w) as usize;
                        let len = desc_raw_len(w) as usize;
                        let du = d as usize;
                        out[du..du + len].copy_from_slice(&self.arena[off..off + len]);
                        arena_dispatches += 1;
                    } else {
                        let ri = rule_idx(w);
                        if self.pos[ri] != NIL {
                            assert!(tail > j, "command buffer collision at rule {j}");
                            tail -= 1;
                            self.rules[tail] = (w, d as u64);
                            saved_here += 1;
                        } else {
                            self.pos[ri] = d;
                        }
                    }
                }
                if saved_here == 2 {
                    double_cmd_parents += 1;
                }
            }
        }

        let deferred_copies = nr - tail;
        for i in tail..nr {
            let (w, d_u64) = self.rules[i];
            let d = d_u64 as usize;
            let f = self.pos[rule_idx(w)] as usize;
            let l = desc_len(w) as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                out.copy_within(f..f + l, d);
                sourced_bytes += l;
            }
        }

        WriterStats {
            used_owned: true,
            rules_total: nr,
            arena_dispatches,
            deferred_copies,
            sourced_bytes,
            double_cmd_parents,
        }
    }

    fn find_start(&self, word: u64, p: usize) -> usize {
        let mut w = word;
        let mut j = 0usize;
        while is_rule(w) {
            let (a, b) = self.rules[rule_idx(w)];
            if desc_len(a) & MARK != 0 {
                w = a;
            } else {
                j += desc_len(a) as usize;
                w = b;
            }
        }
        (j + SHIFT) % p
    }

    /// General DAG writer fallback for periodic / short-cycle blocks (`p < n` or `word != last`).
    pub fn write_cells_fallback(&mut self, word: u64, n: usize, out: &mut Vec<u8>) -> WriterStats {
        let p = desc_raw_len(word) as usize;
        out.resize(n, 0);
        if p == 0 {
            return WriterStats::default();
        }
        let start = self.find_start(word, p);
        let q_root = (p - start) % p;

        let mut cycle = vec![0u8; p];
        let mut stack = vec![(word, q_root)];
        let mut arena_dispatches = 0usize;
        while let Some((w, q)) = stack.pop() {
            if !is_rule(w) {
                let off = desc_off(w) as usize;
                let len = desc_raw_len(w) as usize;
                for k in 0..len {
                    cycle[(q + k) % p] = self.arena[off + k];
                }
                arena_dispatches += 1;
            } else {
                let (a, b) = self.rules[rule_idx(w)];
                let right = (q + desc_raw_len(a) as usize) % p;
                stack.push((b, right));
                stack.push((a, q));
            }
        }

        // Tile cycle across `out[0..n]`.
        let mut written = 0usize;
        while written < n {
            let take = (n - written).min(p);
            out[written..written + take].copy_from_slice(&cycle[..take]);
            written += take;
        }

        WriterStats {
            used_owned: false,
            rules_total: self.rules.len(),
            arena_dispatches,
            deferred_copies: 0,
            sourced_bytes: 0,
            double_cmd_parents: 0,
        }
    }
}

/// Complete constructor work & duplicate census counters for one block (or aggregated).
#[derive(Clone, Debug, Default)]
pub struct CensusStats {
    pub blocks: u64,
    pub rows: u64,
    pub letters: u64,
    pub cells_total: u64,
    pub cells_marked: u64,
    pub cells_small: u64,
    pub cells_long_unmarked: u64,
    // Step kinds
    pub steps_top_wins: u64,   // ra > rb
    pub steps_equal: u64,      // ra == rb
    pub steps_bot_wins: u64,   // ra < rb
    pub cycle_closes: u64,

    // Oracle full canonical duplicates (unmarked)
    pub oracle_dup_small: u64,
    pub oracle_dup_long: u64,
    pub oracle_dup_small_bytes: u64,
    // Breakdown of oracle duplicates by location of live twin at birth
    pub dup_step_before_small: u64,
    pub dup_step_before_long: u64,
    pub dup_nonconsec_succ_small: u64,
    pub dup_nonconsec_succ_long: u64,
    pub dup_marked_barrier_small: u64, // S is marked and next(S) is unmarked twin
    pub dup_marked_barrier_long: u64,
    pub dup_dead_twin_small: u64,      // no live unmarked twin anywhere
    pub dup_dead_twin_long: u64,
    pub dup_other_live_small: u64,     // sanity check: should ALWAYS be 0!
    pub dup_other_live_long: u64,      // sanity check: should ALWAYS be 0!

    // Length-filter accuracy at immediate unmarked successor S = b_next[bs]
    pub succ_unmarked_checked_small: u64,
    pub succ_unmarked_checked_long: u64,
    pub len_filter_pass_small: u64,
    pub len_filter_tp_small: u64,
    pub len_filter_fp_small: u64,
    pub len_filter_pass_long: u64,
    pub len_filter_tp_long: u64,
    pub len_filter_fp_long: u64,
    // Stricter weak-filter false positives at successor S (even knowing S = b_next[bs])
    pub len_split_fp_long: u64,        // len(S)==len && len(S.a)==la && len(S.b)==lb yet word!=
    pub len_ends_fp_small: u64,        // len(S)==len && first & last bytes match yet word!=
    pub len_ends_fp_long: u64,

    // Arm B (inline-only <=16B successor reuse)
    pub arm_b_hits_small: u64,
    pub arm_b_arena_bytes_saved: u64,

    // Arm C (inductive inline+long successor reuse, zero hash table)
    pub arm_c_hits_small: u64,
    pub arm_c_hits_long: u64,
    pub arm_c_arena_bytes_saved: u64,
    pub arm_c_cascade_miss_long: u64, // true twin at S, but raw (S.a,S.b)!=(aw,bw) due to prior miss

    // Arm C+ (inductive + 1-step marked-barrier skip)
    pub arm_cplus_hits_small: u64,
    pub arm_cplus_hits_long: u64,

    // Arm D (long-only raw (S.a,S.b)==(aw,bw) WITHOUT <=16B canonicalisation)
    pub arm_d_hits_long: u64,

    // Operation-count ledger (constructor work avoided vs recognition/maintenance added)
    pub bnext_writes_total: u64,        // 3 on ra>rb (or 2 if prev==NONE), 1 on ra==rb, 1 on close
    pub bnext_writes_ra_gt_rb: u64,
    pub bnext_writes_ra_eq_rb: u64,
    pub bnext_writes_close: u64,
    pub writer_base_rules: u64,
    pub writer_base_arena_disp: u64,
    pub writer_base_copies: u64,
    pub writer_base_sourced_bytes: u64,
    pub writer_arm_c_rules: u64,
    pub writer_arm_c_arena_disp: u64,
    pub writer_arm_c_copies: u64,
    pub writer_arm_c_sourced_bytes: u64,
    pub writer_arm_c_double_cmd: u64,
}

impl CensusStats {
    pub fn add_assign(&mut self, o: &Self) {
        self.blocks += o.blocks;
        self.rows += o.rows;
        self.letters += o.letters;
        self.cells_total += o.cells_total;
        self.cells_marked += o.cells_marked;
        self.cells_small += o.cells_small;
        self.cells_long_unmarked += o.cells_long_unmarked;
        self.steps_top_wins += o.steps_top_wins;
        self.steps_equal += o.steps_equal;
        self.steps_bot_wins += o.steps_bot_wins;
        self.cycle_closes += o.cycle_closes;

        self.oracle_dup_small += o.oracle_dup_small;
        self.oracle_dup_long += o.oracle_dup_long;
        self.oracle_dup_small_bytes += o.oracle_dup_small_bytes;
        self.dup_step_before_small += o.dup_step_before_small;
        self.dup_step_before_long += o.dup_step_before_long;
        self.dup_nonconsec_succ_small += o.dup_nonconsec_succ_small;
        self.dup_nonconsec_succ_long += o.dup_nonconsec_succ_long;
        self.dup_marked_barrier_small += o.dup_marked_barrier_small;
        self.dup_marked_barrier_long += o.dup_marked_barrier_long;
        self.dup_dead_twin_small += o.dup_dead_twin_small;
        self.dup_dead_twin_long += o.dup_dead_twin_long;
        self.dup_other_live_small += o.dup_other_live_small;
        self.dup_other_live_long += o.dup_other_live_long;

        self.succ_unmarked_checked_small += o.succ_unmarked_checked_small;
        self.succ_unmarked_checked_long += o.succ_unmarked_checked_long;
        self.len_filter_pass_small += o.len_filter_pass_small;
        self.len_filter_tp_small += o.len_filter_tp_small;
        self.len_filter_fp_small += o.len_filter_fp_small;
        self.len_filter_pass_long += o.len_filter_pass_long;
        self.len_filter_tp_long += o.len_filter_tp_long;
        self.len_filter_fp_long += o.len_filter_fp_long;
        self.len_split_fp_long += o.len_split_fp_long;
        self.len_ends_fp_small += o.len_ends_fp_small;
        self.len_ends_fp_long += o.len_ends_fp_long;

        self.arm_b_hits_small += o.arm_b_hits_small;
        self.arm_b_arena_bytes_saved += o.arm_b_arena_bytes_saved;
        self.arm_c_hits_small += o.arm_c_hits_small;
        self.arm_c_hits_long += o.arm_c_hits_long;
        self.arm_c_arena_bytes_saved += o.arm_c_arena_bytes_saved;
        self.arm_c_cascade_miss_long += o.arm_c_cascade_miss_long;
        self.arm_cplus_hits_small += o.arm_cplus_hits_small;
        self.arm_cplus_hits_long += o.arm_cplus_hits_long;
        self.arm_d_hits_long += o.arm_d_hits_long;

        self.bnext_writes_total += o.bnext_writes_total;
        self.bnext_writes_ra_gt_rb += o.bnext_writes_ra_gt_rb;
        self.bnext_writes_ra_eq_rb += o.bnext_writes_ra_eq_rb;
        self.bnext_writes_close += o.bnext_writes_close;
        self.writer_base_rules += o.writer_base_rules;
        self.writer_base_arena_disp += o.writer_base_arena_disp;
        self.writer_base_copies += o.writer_base_copies;
        self.writer_base_sourced_bytes += o.writer_base_sourced_bytes;
        self.writer_arm_c_rules += o.writer_arm_c_rules;
        self.writer_arm_c_arena_disp += o.writer_arm_c_arena_disp;
        self.writer_arm_c_copies += o.writer_arm_c_copies;
        self.writer_arm_c_sourced_bytes += o.writer_arm_c_sourced_bytes;
        self.writer_arm_c_double_cmd += o.writer_arm_c_double_cmd;
    }
}

/// Run the full lockstep oracle + Arm B + Arm C + Arm C+ + Arm D census on one block.
/// Uses exact canonical IDs (single bytes = `0..256`, every distinct byte string gets a
/// unique canonical ID via `(canon_a, canon_b)` for unmarked joins — verified by Lyndon
/// standard factorisation — and also tracks first/last byte + exact short bytes for filters).
pub fn census_block(block: &BlockInput) -> CensusStats {
    let mut ws = CellsWorkspace::new();
    ws.slots(block.n, &block.recs, block.p, true);
    let rr = ws.letters;

    // Parallel per-top-slot metadata for exact canonical oracle and all arms simultaneously:
    // - `canon[ts]`: canonical unmarked byte-string ID (`u32`), even if the band is marked!
    //   (So we can detect when a marked band carries the same byte string as an unmarked twin!)
    // - `first_b[ts]`, `last_b[ts]`: exact first and last byte of the band's word.
    // - `word_b[ts]`: physical descriptor under Arm B (inline-only successor reuse).
    // - `word_c[ts]`: physical descriptor under Arm C (inductive inline+long successor reuse).
    // - `word_cp[ts]`: physical descriptor under Arm C+ (inductive + 1-step marked skip).
    // - `word_d[ts]`: physical descriptor under Arm D (long-only raw successor without inline share).
    let mut canon = vec![0u32; rr];
    let mut first_b = vec![0u8; rr];
    let mut last_b = vec![0u8; rr];
    let mut word_b = vec![0u64; rr];
    let mut word_c = vec![0u64; rr];
    let mut word_cp = vec![0u64; rr];
    let mut word_d = vec![0u64; rr];
    let mut left_len_slot = vec![0u32; rr];
    let mut right_len_slot = vec![0u32; rr];

    // Live count of unmarked bands carrying each canonical ID, plus whether an unmarked
    // band with that canonical ID was previously born (marked bands are always private).
    let mut live_unmarked: HashMap<u32, u32> = HashMap::with_capacity(rr * 2);
    let mut seen_unmarked: std::collections::HashSet<u32> =
        std::collections::HashSet::with_capacity(rr * 2);
    // Exact canonical ID map:
    // - For `<= 16 B`: exact byte sequence `[u8; 16]` + len -> canon_id
    // - For `> 16 B`: `(canon_a, canon_b)` -> canon_id (checked exact on Lyndon right-end trees)
    let mut small_canon_map: HashMap<(u8, [u8; 16]), u32> = HashMap::with_capacity(rr * 2);
    let mut long_canon_map: HashMap<(u32, u32), u32> = HashMap::with_capacity(rr * 2);
    let mut next_canon_id: u32 = 256;

    // Exact short-byte storage per top slot (valid when raw_len <= 16)
    let mut small_bytes = vec![[0u8; 16]; rr];

    for t in 0..rr {
        let w = ws.tops[t].word;
        let b = desc_off(w) as u8;
        canon[t] = b as u32;
        first_b[t] = b;
        last_b[t] = b;
        word_b[t] = w;
        word_c[t] = w;
        word_cp[t] = w;
        word_d[t] = w;
        small_bytes[t][0] = b;
        if (desc_len(w) & MARK) == 0 {
            *live_unmarked.entry(b as u32).or_insert(0) += 1;
            seen_unmarked.insert(b as u32);
        }
    }

    // Separate rule tables & arena counters for Arms B, C, C+, D
    let mut arena_b = ws.arena.clone();
    let mut top_b = 272usize;
    let mut rules_b_len = 0u32;

    let mut arena_c = ws.arena.clone();
    let mut top_c = 272usize;
    let mut rules_c: Vec<(u64, u64)> = Vec::with_capacity(rr);

    let mut arena_cp = ws.arena.clone();
    let mut top_cp = 272usize;
    let mut rules_cp: Vec<(u64, u64)> = Vec::with_capacity(rr);

    let mut top_d = 272usize;
    let mut rules_d: Vec<(u64, u64)> = Vec::with_capacity(rr);

    let mut st = CensusStats {
        blocks: 1,
        rows: block.n as u64,
        letters: rr as u64,
        ..CensusStats::default()
    };

    let (mut sa, mut sb) = ((rr - 1) as u32, (rr - 1) as u32);

    'fresh: loop {
        let ta = ws.tops[sa as usize];
        let mut na = ta.prev;
        let mut ra = ta.rem;
        let mut aw = ta.word;
        let mut bs = ta.other;
        let mut ca = canon[sa as usize];
        let mut fa_b = first_b[sa as usize];
        let mut sba = small_bytes[sa as usize];
        let mut aw_b = word_b[sa as usize];
        let mut aw_c = word_c[sa as usize];
        let mut aw_cp = word_cp[sa as usize];
        let mut aw_d = word_d[sa as usize];

        let bb = ws.bots[sb as usize];
        let mut nb = bb.prev;
        let mut ts = bb.top;
        let tb = ws.tops[ts as usize];
        let mut rb = tb.rem;
        let mut bw = tb.word;
        let mut cb = canon[ts as usize];
        let mut lb_b = last_b[ts as usize];
        let mut sbb = small_bytes[ts as usize];
        let mut bw_b = word_b[ts as usize];
        let mut bw_c = word_c[ts as usize];
        let mut bw_cp = word_cp[ts as usize];
        let mut bw_d = word_d[ts as usize];
        let (mut fa, mut fb) = (sa, sb);
        let mut in_top_wins_streak = false;
        let mut prev_cell_bs: u32 = NONE;

        if bs == sb {
            st.cycle_closes += 1;
            if (desc_len(aw) & MARK) == 0 {
                if let Some(c) = live_unmarked.get_mut(&ca) {
                    *c -= 1;
                }
            }
            if desc_len(aw) & MARK != 0 {
                break 'fresh;
            }
            if nb != NONE {
                ws.b_next[nb as usize] = NONE;
                st.bnext_writes_close += 1;
                st.bnext_writes_total += 1;
            }
            sa = na;
            sb = nb;
            continue 'fresh;
        }

        loop {
            st.cells_total += 1;
            let (la, lb) = (desc_len(aw), desc_len(bw));
            let marked = ((la | lb) & MARK) != 0;
            let la_raw = la & !MARK;
            let lb_raw = lb & !MARK;
            let raw_len = la_raw + lb_raw;
            let small = !marked && raw_len <= SMALL;

            // Compute exact canonical ID for `W(A) || W(B)`.
            let mut sb_new = [0u8; 16];
            let c_new = if raw_len <= SMALL {
                let la_u = la_raw as usize;
                let lb_u = lb_raw as usize;
                sb_new[..la_u].copy_from_slice(&sba[..la_u]);
                sb_new[la_u..la_u + lb_u].copy_from_slice(&sbb[..lb_u]);
                if let Some(&id) = small_canon_map.get(&(raw_len as u8, sb_new)) {
                    id
                } else {
                    let id = next_canon_id;
                    next_canon_id += 1;
                    small_canon_map.insert((raw_len as u8, sb_new), id);
                    id
                }
            } else if let Some(&id) = long_canon_map.get(&(ca, cb)) {
                id
            } else {
                let id = next_canon_id;
                next_canon_id += 1;
                long_canon_map.insert((ca, cb), id);
                id
            };
            let seen_before = if !marked {
                !seen_unmarked.insert(c_new)
            } else {
                false
            };

            let c_first = fa_b;
            let c_last = lb_b;

            // Inspect successor S = ws.b_next[bs] BEFORE mutating slots.
            let succ = ws.b_next[bs as usize];
            let succ_valid = succ != NONE && succ != fb;

            if marked {
                st.cells_marked += 1;
            } else if small {
                st.cells_small += 1;
                if seen_before {
                    st.oracle_dup_small += 1;
                    st.oracle_dup_small_bytes += raw_len as u64;
                }
            } else {
                st.cells_long_unmarked += 1;
                if seen_before {
                    st.oracle_dup_long += 1;
                }
            }

            // Classify duplicate location & length-filter accuracy on unmarked joins.
            if !marked {
                let mut succ_is_unmarked_twin = false;
                let mut marked_barrier_twin = false;

                if succ_valid {
                    let s_ts = ws.bots[succ as usize].top as usize;
                    let sw_base = ws.tops[s_ts].word;
                    let sw_marked = (desc_len(sw_base) & MARK) != 0;
                    if !sw_marked {
                        if small {
                            st.succ_unmarked_checked_small += 1;
                        } else {
                            st.succ_unmarked_checked_long += 1;
                        }
                        if desc_len(sw_base) == raw_len {
                            let is_true = canon[s_ts] == c_new;
                            if small {
                                st.len_filter_pass_small += 1;
                                if is_true {
                                    st.len_filter_tp_small += 1;
                                    succ_is_unmarked_twin = true;
                                } else {
                                    st.len_filter_fp_small += 1;
                                    if first_b[s_ts] == c_first && last_b[s_ts] == c_last {
                                        st.len_ends_fp_small += 1;
                                    }
                                }
                            } else {
                                st.len_filter_pass_long += 1;
                                if is_true {
                                    st.len_filter_tp_long += 1;
                                    succ_is_unmarked_twin = true;
                                } else {
                                    st.len_filter_fp_long += 1;
                                    if left_len_slot[s_ts] == la_raw
                                        && right_len_slot[s_ts] == lb_raw
                                    {
                                        st.len_split_fp_long += 1;
                                    }
                                    if first_b[s_ts] == c_first && last_b[s_ts] == c_last {
                                        st.len_ends_fp_long += 1;
                                    }
                                }
                            }
                        }
                    } else {
                        // S is MARKED! Check if S' = next_bottom(S) is an unmarked twin!
                        let s2 = ws.b_next[succ as usize];
                        if s2 != NONE && s2 != fb {
                            let s2_ts = ws.bots[s2 as usize].top as usize;
                            let s2w = ws.tops[s2_ts].word;
                            if (desc_len(s2w) & MARK) == 0 && canon[s2_ts] == c_new {
                                marked_barrier_twin = true;
                            }
                        }
                    }
                }

                if seen_before {
                    if succ_is_unmarked_twin {
                        let is_step_before = in_top_wins_streak && succ == prev_cell_bs;
                        if small {
                            if is_step_before {
                                st.dup_step_before_small += 1;
                            } else {
                                st.dup_nonconsec_succ_small += 1;
                            }
                        } else if is_step_before {
                            st.dup_step_before_long += 1;
                        } else {
                            st.dup_nonconsec_succ_long += 1;
                        }
                    } else if marked_barrier_twin {
                        if small {
                            st.dup_marked_barrier_small += 1;
                        } else {
                            st.dup_marked_barrier_long += 1;
                        }
                    } else {
                        let live_cnt = live_unmarked.get(&c_new).copied().unwrap_or(0);
                        // Wait: note that if `c_new` was `ca` or `cb` it's impossible since
                        // raw_len = la + lb > max(la, lb).
                        if live_cnt == 0 {
                            if small {
                                st.dup_dead_twin_small += 1;
                            } else {
                                st.dup_dead_twin_long += 1;
                            }
                        } else if small {
                            st.dup_other_live_small += 1;
                        } else {
                            st.dup_other_live_long += 1;
                        }
                    }
                }
            }

            // Advance Baseline descriptor (`ws`)
            let cw_base = if small {
                let len_u = raw_len as usize;
                let la_u = la_raw as usize;
                let lb_u = lb_raw as usize;
                ws.ensure_arena(len_u);
                let top = ws.arena_top;
                let ao = desc_off(aw) as usize;
                let bo = desc_off(bw) as usize;
                ws.arena.copy_within(ao..ao + la_u, top);
                ws.arena.copy_within(bo..bo + lb_u, top + la_u);
                ws.arena_top = top + len_u;
                make_desc(raw_len, top as u32)
            } else {
                let idx = ws.rules.len() as u32;
                ws.rules.push((aw, bw));
                let len_with_mark = if marked { raw_len | MARK } else { raw_len };
                make_desc(len_with_mark, RULE_TAG + idx)
            };

            // Advance Arm B (inline-only <=16B successor reuse)
            let cw_b = if small {
                let len_u = raw_len as usize;
                let la_u = la_raw as usize;
                let lb_u = lb_raw as usize;
                let ao = desc_off(aw_b) as usize;
                let bo = desc_off(bw_b) as usize;
                let mut hit = 0u64;
                if succ_valid {
                    let s_ts = ws.bots[succ as usize].top as usize;
                    let sw = word_b[s_ts];
                    if desc_len(sw) == raw_len {
                        let so = desc_off(sw) as usize;
                        if arena_b[so..so + la_u] == arena_b[ao..ao + la_u]
                            && arena_b[so + la_u..so + len_u] == arena_b[bo..bo + lb_u]
                        {
                            hit = sw;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_b_hits_small += 1;
                    st.arm_b_arena_bytes_saved += raw_len as u64;
                    hit
                } else {
                    if top_b + len_u + 32 > arena_b.len() {
                        arena_b.resize((arena_b.len() * 2).max(top_b + len_u + 64), 0);
                    }
                    arena_b.copy_within(ao..ao + la_u, top_b);
                    arena_b.copy_within(bo..bo + lb_u, top_b + la_u);
                    let off = top_b as u32;
                    top_b += len_u;
                    make_desc(raw_len, off)
                }
            } else {
                let idx = rules_b_len;
                rules_b_len += 1;
                let len_with_mark = if marked { raw_len | MARK } else { raw_len };
                make_desc(len_with_mark, RULE_TAG + idx)
            };

            // Advance Arm C (inductive inline+long successor reuse, zero hash table)
            let cw_c = if small {
                let len_u = raw_len as usize;
                let la_u = la_raw as usize;
                let lb_u = lb_raw as usize;
                let ao = desc_off(aw_c) as usize;
                let bo = desc_off(bw_c) as usize;
                let mut hit = 0u64;
                if succ_valid {
                    let s_ts = ws.bots[succ as usize].top as usize;
                    let sw = word_c[s_ts];
                    if desc_len(sw) == raw_len {
                        let so = desc_off(sw) as usize;
                        if arena_c[so..so + la_u] == arena_c[ao..ao + la_u]
                            && arena_c[so + la_u..so + len_u] == arena_c[bo..bo + lb_u]
                        {
                            hit = sw;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_c_hits_small += 1;
                    st.arm_c_arena_bytes_saved += raw_len as u64;
                    hit
                } else {
                    if top_c + len_u + 32 > arena_c.len() {
                        arena_c.resize((arena_c.len() * 2).max(top_c + len_u + 64), 0);
                    }
                    arena_c.copy_within(ao..ao + la_u, top_c);
                    arena_c.copy_within(bo..bo + lb_u, top_c + la_u);
                    let off = top_c as u32;
                    top_c += len_u;
                    make_desc(raw_len, off)
                }
            } else {
                let mut hit = 0u64;
                if !marked && succ_valid {
                    let s_ts = ws.bots[succ as usize].top as usize;
                    let sw = word_c[s_ts];
                    if desc_len(sw) == raw_len {
                        let (r_a, r_b) = rules_c[rule_idx(sw)];
                        if r_a == aw_c && r_b == bw_c {
                            hit = sw;
                        } else if canon[s_ts] == c_new {
                            st.arm_c_cascade_miss_long += 1;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_c_hits_long += 1;
                    hit
                } else {
                    let idx = rules_c.len() as u32;
                    rules_c.push((aw_c, bw_c));
                    let len_with_mark = if marked { raw_len | MARK } else { raw_len };
                    make_desc(len_with_mark, RULE_TAG + idx)
                }
            };

            // Advance Arm C+ (inductive + 1-step marked-barrier skip)
            let cw_cp = if small {
                let len_u = raw_len as usize;
                let la_u = la_raw as usize;
                let lb_u = lb_raw as usize;
                let ao = desc_off(aw_cp) as usize;
                let bo = desc_off(bw_cp) as usize;
                let mut hit = 0u64;
                if succ_valid {
                    let mut s_slot = succ;
                    let mut s_ts = ws.bots[s_slot as usize].top as usize;
                    let mut sw = word_cp[s_ts];
                    if (desc_len(sw) & MARK) != 0 {
                        s_slot = ws.b_next[s_slot as usize];
                        if s_slot != NONE && s_slot != fb {
                            s_ts = ws.bots[s_slot as usize].top as usize;
                            sw = word_cp[s_ts];
                        } else {
                            sw = 0;
                        }
                    }
                    if sw != 0 && desc_len(sw) == raw_len {
                        let so = desc_off(sw) as usize;
                        if arena_cp[so..so + la_u] == arena_cp[ao..ao + la_u]
                            && arena_cp[so + la_u..so + len_u] == arena_cp[bo..bo + lb_u]
                        {
                            hit = sw;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_cplus_hits_small += 1;
                    hit
                } else {
                    if top_cp + len_u + 32 > arena_cp.len() {
                        arena_cp.resize((arena_cp.len() * 2).max(top_cp + len_u + 64), 0);
                    }
                    arena_cp.copy_within(ao..ao + la_u, top_cp);
                    arena_cp.copy_within(bo..bo + lb_u, top_cp + la_u);
                    let off = top_cp as u32;
                    top_cp += len_u;
                    make_desc(raw_len, off)
                }
            } else {
                let mut hit = 0u64;
                if !marked && succ_valid {
                    let mut s_slot = succ;
                    let mut s_ts = ws.bots[s_slot as usize].top as usize;
                    let mut sw = word_cp[s_ts];
                    if (desc_len(sw) & MARK) != 0 {
                        s_slot = ws.b_next[s_slot as usize];
                        if s_slot != NONE && s_slot != fb {
                            s_ts = ws.bots[s_slot as usize].top as usize;
                            sw = word_cp[s_ts];
                        } else {
                            sw = 0;
                        }
                    }
                    if sw != 0 && desc_len(sw) == raw_len {
                        let (r_a, r_b) = rules_cp[rule_idx(sw)];
                        if r_a == aw_cp && r_b == bw_cp {
                            hit = sw;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_cplus_hits_long += 1;
                    hit
                } else {
                    let idx = rules_cp.len() as u32;
                    rules_cp.push((aw_cp, bw_cp));
                    let len_with_mark = if marked { raw_len | MARK } else { raw_len };
                    make_desc(len_with_mark, RULE_TAG + idx)
                }
            };

            // Advance Arm D (long-only raw `(S.a, S.b) == (aw, bw)` without `<=16B` sharing)
            let cw_d = if small {
                let off = top_d as u32;
                top_d += raw_len as usize;
                make_desc(raw_len, off)
            } else {
                let mut hit = 0u64;
                if !marked && succ_valid {
                    let s_ts = ws.bots[succ as usize].top as usize;
                    let sw = word_d[s_ts];
                    if desc_len(sw) == raw_len {
                        let (r_a, r_b) = rules_d[rule_idx(sw)];
                        if r_a == aw_d && r_b == bw_d {
                            hit = sw;
                        }
                    }
                }
                if hit != 0 {
                    st.arm_d_hits_long += 1;
                    hit
                } else {
                    let idx = rules_d.len() as u32;
                    rules_d.push((aw_d, bw_d));
                    let len_with_mark = if marked { raw_len | MARK } else { raw_len };
                    make_desc(len_with_mark, RULE_TAG + idx)
                }
            };

            // Update live unmarked counts before slot mutation:
            // New cell `C` becomes live (if unmarked).
            if !marked {
                *live_unmarked.entry(c_new).or_insert(0) += 1;
            }
            // Write metadata to `ts`.
            canon[ts as usize] = c_new;
            first_b[ts as usize] = c_first;
            last_b[ts as usize] = c_last;
            small_bytes[ts as usize] = sb_new;
            word_b[ts as usize] = cw_b;
            word_c[ts as usize] = cw_c;
            word_cp[ts as usize] = cw_cp;
            word_d[ts as usize] = cw_d;
            left_len_slot[ts as usize] = la_raw;
            right_len_slot[ts as usize] = lb_raw;

            if ra == rb {
                st.steps_equal += 1;
                // Both A and B die.
                if (la & MARK) == 0 {
                    *live_unmarked.get_mut(&ca).unwrap() -= 1;
                }
                if (lb & MARK) == 0 {
                    *live_unmarked.get_mut(&cb).unwrap() -= 1;
                }
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw_base;
                ws.tops[ts as usize].other = bs;
                ws.bots[bs as usize].top = ts;
                if nb != NONE {
                    ws.b_next[nb as usize] = NONE;
                    st.bnext_writes_ra_eq_rb += 1;
                    st.bnext_writes_total += 1;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            } else if ra > rb {
                st.steps_top_wins += 1;
                // B dies; A survives.
                if (lb & MARK) == 0 {
                    *live_unmarked.get_mut(&cb).unwrap() -= 1;
                }
                ws.tops[ts as usize].rem = rb;
                ws.tops[ts as usize].word = cw_base;
                ws.tops[ts as usize].other = bs;
                ws.b_next[nb as usize] = NONE;
                let prev_bs = ws.bots[bs as usize].prev;
                ws.bots[fb as usize].prev = prev_bs;
                ws.b_next[fb as usize] = bs;
                ws.bots[bs as usize].prev = fb;
                ws.bots[bs as usize].top = ts;
                let mut w_cnt = 2u64;
                if prev_bs != NONE {
                    ws.b_next[prev_bs as usize] = fb;
                    w_cnt += 1;
                }
                st.bnext_writes_ra_gt_rb += w_cnt;
                st.bnext_writes_total += w_cnt;

                prev_cell_bs = bs;
                in_top_wins_streak = true;
                bs = fb;
                ra -= rb;

                let s = nb;
                fb = s;
                let bslot = ws.bots[s as usize];
                nb = bslot.prev;
                ts = bslot.top;
                let tslot = ws.tops[ts as usize];
                rb = tslot.rem;
                bw = tslot.word;
                cb = canon[ts as usize];
                lb_b = last_b[ts as usize];
                sbb = small_bytes[ts as usize];
                bw_b = word_b[ts as usize];
                bw_c = word_c[ts as usize];
                bw_cp = word_cp[ts as usize];
                bw_d = word_d[ts as usize];
            } else {
                st.steps_bot_wins += 1;
                // A dies; B survives.
                if (la & MARK) == 0 {
                    *live_unmarked.get_mut(&ca).unwrap() -= 1;
                }
                ws.bots[bs as usize].top = ts;
                let prev_ts = ws.tops[ts as usize].prev;
                ws.tops[fa as usize].prev = prev_ts;
                ws.tops[ts as usize].prev = fa;
                ws.tops[ts as usize].rem = ra;
                ws.tops[ts as usize].word = cw_base;
                ws.tops[ts as usize].other = bs;
                ts = fa;
                rb -= ra;

                in_top_wins_streak = false;
                prev_cell_bs = NONE;

                let s = na;
                fa = s;
                let tslot = ws.tops[s as usize];
                na = tslot.prev;
                ra = tslot.rem;
                aw = tslot.word;
                bs = tslot.other;
                ca = canon[s as usize];
                fa_b = first_b[s as usize];
                sba = small_bytes[s as usize];
                aw_b = word_b[s as usize];
                aw_c = word_c[s as usize];
                aw_cp = word_cp[s as usize];
                aw_d = word_d[s as usize];
            }
        }
    }

    // Writer stats comparison: Arm A baseline vs Arm C sharing-aware writer
    let mut out_a = Vec::new();
    let mut ws_a = CellsWorkspace::new();
    ws_a.slots(block.n, &block.recs, block.p, false);
    let res_a = ws_a.induce_baseline();
    let w_a = ws_a.write_owned(res_a.word, block.n, &mut out_a);
    st.writer_base_rules = w_a.rules_total as u64;
    st.writer_base_arena_disp = w_a.arena_dispatches as u64;
    st.writer_base_copies = w_a.deferred_copies as u64;
    st.writer_base_sourced_bytes = w_a.sourced_bytes as u64;

    let mut out_c = Vec::new();
    let mut ws_c = CellsWorkspace::new();
    ws_c.slots(block.n, &block.recs, block.p, true);
    let res_c = ws_c.induce_succ_generic::<true, false>(false);
    let w_c = ws_c.write_owned_shared(res_c.word, block.n, &mut out_c);
    assert_eq!(out_a, out_c, "Arm C output mismatch on block {}", block.id);
    st.writer_arm_c_rules = w_c.rules_total as u64;
    st.writer_arm_c_arena_disp = w_c.arena_dispatches as u64;
    st.writer_arm_c_copies = w_c.deferred_copies as u64;
    st.writer_arm_c_sourced_bytes = w_c.sourced_bytes as u64;
    st.writer_arm_c_double_cmd = w_c.double_cmd_parents as u64;

    st
}
