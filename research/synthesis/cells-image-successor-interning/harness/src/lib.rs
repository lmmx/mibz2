#![forbid(unsafe_code)]

//! Standalone `#![forbid(unsafe_code)]` W16 Cells image-successor live-twin interning
//! and sharing-aware one-scan writer (`grothendieckian-synthesis--cells-image-successor-interning`).
//!
//! Five matched arms on identical W16 `Cells` right-end induction (with primary-row split & `MARK`):
//! - `Ctrl`: unmodified singly-linked W16 `Cells` + shipped `write_owned` (`w == later`)
//! - `IsShort`: doubly-linked bottom `succ`, zero-hash dedup of `<= 16 B` arena births + unchanged `write_owned`
//! - `IsFullPtr`: doubly-linked `succ`, zero-hash dedup of `<= 16 B` arena (byte eq) and `> 16 B` rules by pointer equality `(aw == s_aw && bw == s_bw)` + `write_owned_shared`
//! - `IsFullExact`: doubly-linked `succ`, zero-hash dedup of `<= 16 B` arena and `> 16 B` rules by short-content-verified `(eq_word(aw, s_aw) && eq_word(bw, s_bw))` + `write_owned_shared`
//! - `HashFull`: singly-linked `Cells` + flat open-addressed canonical hash-consing (all lengths) + `write_owned_shared`

pub const SMALL: u32 = 16;
pub const MARK: u32 = 1 << 31;
pub const SHIFT: usize = 1;
pub const NIL: u32 = u32::MAX;
pub const NONE: u32 = u32::MAX;
pub const RULE_BASE: u32 = 1 << 30;
const LEN_MASK: u64 = 0xFFFF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    Ctrl,
    IsShort,
    IsFullPtr,
    IsFullExact,
    HashFull,
    IsFullOpt,
    IsStreakShared,
}

impl Arm {
    pub const ALL: [Arm; 7] = [
        Arm::Ctrl,
        Arm::IsShort,
        Arm::IsFullPtr,
        Arm::IsFullExact,
        Arm::HashFull,
        Arm::IsFullOpt,
        Arm::IsStreakShared,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Arm::Ctrl => "ctrl",
            Arm::IsShort => "is_short",
            Arm::IsFullPtr => "is_full_ptr",
            Arm::IsFullExact => "is_full_exact",
            Arm::HashFull => "hash_full",
            Arm::IsFullOpt => "is_full_opt",
            Arm::IsStreakShared => "is_streak_shared",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "ctrl" => Some(Arm::Ctrl),
            "is_short" => Some(Arm::IsShort),
            "is_full_ptr" => Some(Arm::IsFullPtr),
            "is_full_exact" => Some(Arm::IsFullExact),
            "hash_full" => Some(Arm::HashFull),
            "is_full_opt" => Some(Arm::IsFullOpt),
            "is_streak_shared" => Some(Arm::IsStreakShared),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct TopSlot {
    prev: u32,
    rem: u32,
    word: u64,
    other: u32,
}

#[derive(Clone, Copy, Default)]
struct BotSlot {
    prev: u32,
    top: u32,
}

#[derive(Clone, Copy, Default)]
struct BotSlotD {
    prev: u32,
    top: u32,
    succ: u32,
}

/// 16-byte power-of-two aligned bottom slot caching the letter's word length (`len | MARK?`)
/// so cross-phase successor checks filter length mismatches in 1 load without touching `tops`.
#[derive(Clone, Copy, Default)]
struct BotSlot16 {
    prev: u32,
    top: u32,
    succ: u32,
    len: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BlockStats {
    pub cells: u64,
    pub letters: u64,
    pub short_births: u64,
    pub long_births: u64,
    pub marked_births: u64,
    pub short_dedup: u64,
    pub long_dedup: u64,
    pub dedup_within_streak: u64,
    pub dedup_cross_phase: u64,
    pub dedup_via_mark_skip: u64,
    pub long_dedup_ptr_hit: u64,
    pub long_dedup_byte_fallback_hit: u64,
    pub hash_probes_short: u64,
    pub hash_probes_long: u64,
    pub arena_bytes_written: u64,
    pub rules_emitted: u64,
    pub elim_d0: u64,
    pub elim_d1: u64,
    pub elim_d2: u64,
    pub full_period: bool,
    pub writer_arena_dispatches: u64,
    pub writer_arena_bytes: u64,
    pub writer_commands: u64,
    pub writer_copy_bytes: u64,
    pub writer_double_cmd_parents: u64,
    pub max_live_slots: u64,
}

impl BlockStats {
    pub fn add_assign(&mut self, o: &BlockStats) {
        self.cells += o.cells;
        self.letters += o.letters;
        self.short_births += o.short_births;
        self.long_births += o.long_births;
        self.marked_births += o.marked_births;
        self.short_dedup += o.short_dedup;
        self.long_dedup += o.long_dedup;
        self.dedup_within_streak += o.dedup_within_streak;
        self.dedup_cross_phase += o.dedup_cross_phase;
        self.dedup_via_mark_skip += o.dedup_via_mark_skip;
        self.long_dedup_ptr_hit += o.long_dedup_ptr_hit;
        self.long_dedup_byte_fallback_hit += o.long_dedup_byte_fallback_hit;
        self.hash_probes_short += o.hash_probes_short;
        self.hash_probes_long += o.hash_probes_long;
        self.arena_bytes_written += o.arena_bytes_written;
        self.rules_emitted += o.rules_emitted;
        self.elim_d0 += o.elim_d0;
        self.elim_d1 += o.elim_d1;
        self.elim_d2 += o.elim_d2;
        self.writer_arena_dispatches += o.writer_arena_dispatches;
        self.writer_arena_bytes += o.writer_arena_bytes;
        self.writer_commands += o.writer_commands;
        self.writer_copy_bytes += o.writer_copy_bytes;
        self.writer_double_cmd_parents += o.writer_double_cmd_parents;
        self.max_live_slots = self.max_live_slots.max(o.max_live_slots);
    }
}

/// Flat open-addressed hash table for short (`<= 16 B`) canonical words.
/// Generation-tagged so per-block reset is O(1) unless generation wraps.
struct ShortHash {
    gen: u32,
    mask: usize,
    tags: Vec<u32>,
    keys_lo: Vec<u64>,
    keys_hi: Vec<u64>,
    vals: Vec<u64>,
}

impl ShortHash {
    fn new() -> Self {
        Self {
            gen: 0,
            mask: 0,
            tags: Vec::new(),
            keys_lo: Vec::new(),
            keys_hi: Vec::new(),
            vals: Vec::new(),
        }
    }

    fn reset(&mut self, expected: usize) {
        let need = (expected.max(64) * 2).next_power_of_two();
        if self.tags.len() < need {
            self.tags = vec![0; need];
            self.keys_lo = vec![0; need];
            self.keys_hi = vec![0; need];
            self.vals = vec![0; need];
            self.mask = need - 1;
            self.gen = 1;
        } else {
            self.gen = self.gen.wrapping_add(1);
            if self.gen == 0 {
                self.tags.fill(0);
                self.gen = 1;
            }
        }
    }

    #[inline(always)]
    fn lookup_or_insert<const COUNT: bool>(
        &mut self,
        lo: u64,
        hi: u64,
        len: u32,
        new_val: u64,
        probes: &mut u64,
    ) -> Option<u64> {
        let mut h = lo
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ hi.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (len as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 30;
        let mut idx = (h as usize) & self.mask;
        let g = self.gen;
        loop {
            if COUNT {
                *probes += 1;
            }
            if self.tags[idx] != g {
                self.tags[idx] = g;
                self.keys_lo[idx] = lo;
                self.keys_hi[idx] = hi;
                self.vals[idx] = new_val;
                return None;
            }
            if self.keys_lo[idx] == lo
                && self.keys_hi[idx] == hi
                && (self.vals[idx] as u32) == len
            {
                return Some(self.vals[idx]);
            }
            idx = (idx + 1) & self.mask;
        }
    }
}

/// Flat open-addressed hash table for long (`> 16 B`) canonical `(aw, bw)` pairs.
struct LongHash {
    gen: u32,
    mask: usize,
    tags: Vec<u32>,
    keys_a: Vec<u64>,
    keys_b: Vec<u64>,
    vals: Vec<u64>,
}

impl LongHash {
    fn new() -> Self {
        Self {
            gen: 0,
            mask: 0,
            tags: Vec::new(),
            keys_a: Vec::new(),
            keys_b: Vec::new(),
            vals: Vec::new(),
        }
    }

    fn reset(&mut self, expected: usize) {
        let need = (expected.max(64) * 2).next_power_of_two();
        if self.tags.len() < need {
            self.tags = vec![0; need];
            self.keys_a = vec![0; need];
            self.keys_b = vec![0; need];
            self.vals = vec![0; need];
            self.mask = need - 1;
            self.gen = 1;
        } else {
            self.gen = self.gen.wrapping_add(1);
            if self.gen == 0 {
                self.tags.fill(0);
                self.gen = 1;
            }
        }
    }

    #[inline(always)]
    fn lookup_or_insert<const COUNT: bool>(
        &mut self,
        a: u64,
        b: u64,
        new_val: u64,
        probes: &mut u64,
    ) -> Option<u64> {
        let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ b.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 30;
        let mut idx = (h as usize) & self.mask;
        let g = self.gen;
        loop {
            if COUNT {
                *probes += 1;
            }
            if self.tags[idx] != g {
                self.tags[idx] = g;
                self.keys_a[idx] = a;
                self.keys_b[idx] = b;
                self.vals[idx] = new_val;
                return None;
            }
            if self.keys_a[idx] == a && self.keys_b[idx] == b {
                return Some(self.vals[idx]);
            }
            idx = (idx + 1) & self.mask;
        }
    }
}

/// Reusable workspace across blocks so allocation overhead is excluded from hot loops.
pub struct Workspace {
    tops: Vec<TopSlot>,
    bots: Vec<BotSlot>,
    bots_d: Vec<BotSlotD>,
    bots_16: Vec<BotSlot16>,
    arena: Vec<u8>,
    rules: Vec<(u64, u64)>,
    pos: Vec<u32>,
    short_hash: ShortHash,
    long_hash: LongHash,
    letters: usize,
    arena_top: usize,
    rule_count: usize,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            tops: Vec::new(),
            bots: Vec::new(),
            bots_d: Vec::new(),
            bots_16: Vec::new(),
            arena: Vec::new(),
            rules: Vec::new(),
            pos: Vec::new(),
            short_hash: ShortHash::new(),
            long_hash: LongHash::new(),
            letters: 0,
            arena_top: 256,
            rule_count: 0,
        }
    }

    pub fn peak_arena_bytes(&self) -> usize {
        self.arena_top.saturating_sub(256)
    }

    pub fn rules_len(&self) -> usize {
        self.rule_count
    }

    /// Encode `ll` into `runs::front`-equivalent `u16` records (`byte << 8 | len`, `1..=127`).
    pub fn encode_records(ll: &[u8], recs: &mut Vec<u16>) {
        recs.clear();
        let mut i = 0;
        while i < ll.len() {
            let c = ll[i];
            let start = i;
            i += 1;
            while i < ll.len() && ll[i] == c {
                i += 1;
            }
            let mut rem = i - start;
            while rem > 127 {
                recs.push(((c as u16) << 8) | 127);
                rem -= 127;
            }
            recs.push(((c as u16) << 8) | (rem as u16));
        }
    }

    /// Census matching `src/cells.rs::slots` (no admission refusal: runs on any valid block).
    fn census(n: usize, recs: &[u16], p: u32) -> ([u32; 257], usize, usize, usize, usize, u32, u32) {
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
        (cnt, letters, ia, ib, cz, off, total)
    }

    fn prep_arena_and_rules(&mut self, budget: usize) {
        let arena_need = 256 + 16 + 16 * budget + 32;
        if self.arena.len() < arena_need {
            self.arena.resize(arena_need, 0);
        }
        for b in 0..256usize {
            self.arena[b] = b as u8;
        }
        self.arena_top = 256;
        if self.rules.len() < budget + 1 {
            self.rules.resize(budget + 1, (0, 0));
        }
        self.rule_count = 0;
    }

    #[inline(never)]
    pub fn slots_singly(&mut self, n: usize, recs: &[u16], p: u32, budget: usize) {
        let (mut cnt, letters, ia, ib, cz, off, total) = Self::census(n, recs, p);
        self.letters = letters;
        if self.tops.len() < letters {
            self.tops.resize(letters, TopSlot::default());
        }
        if self.bots.len() < letters {
            self.bots.resize(letters, BotSlot::default());
        }
        self.prep_arena_and_rules(budget);
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        debug_assert_eq!(letters, cnt[256] as usize);

        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;
        macro_rules! push_letter {
            ($lam:expr, $c:expr, $marked:expr) => {{
                let c = $c;
                let k = cnt[c] as usize;
                cnt[c] += 1;
                let len_field = if $marked { 1 | MARK } else { 1 };
                let lw = (len_field as u64) | ((c as u64) << 32);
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
                push_letter!(1u32, cz, true);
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

    #[inline(never)]
    pub fn slots_doubly(&mut self, n: usize, recs: &[u16], p: u32, budget: usize) {
        let (mut cnt, letters, ia, ib, cz, off, total) = Self::census(n, recs, p);
        self.letters = letters;
        if self.tops.len() < letters {
            self.tops.resize(letters, TopSlot::default());
        }
        if self.bots_d.len() < letters {
            self.bots_d.resize(letters, BotSlotD::default());
        }
        self.prep_arena_and_rules(budget);
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        debug_assert_eq!(letters, cnt[256] as usize);

        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;
        macro_rules! push_letter {
            ($lam:expr, $c:expr, $marked:expr) => {{
                let c = $c;
                let k = cnt[c] as usize;
                cnt[c] += 1;
                let len_field = if $marked { 1 | MARK } else { 1 };
                let lw = (len_field as u64) | ((c as u64) << 32);
                self.tops[t] = TopSlot {
                    prev: if t == 0 { NONE } else { (t - 1) as u32 },
                    rem: $lam,
                    word: lw,
                    other: k as u32,
                };
                self.bots_d[k] = BotSlotD {
                    prev: if k == 0 { NONE } else { (k - 1) as u32 },
                    top: t as u32,
                    succ: if k + 1 == letters { NONE } else { (k + 1) as u32 },
                };
                t += 1;
            }};
        }
        while i < nrec {
            if i == ia {
                if off > 0 {
                    push_letter!(off, cz, false);
                }
                push_letter!(1u32, cz, true);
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

    /// Arm 0: Unmodified W16 `Cells` induction (`src/cells.rs::induce_cells`).
    #[inline(never)]
    pub fn induce_ctrl<const COUNT: bool>(
        &mut self,
        budget: usize,
        stats: &mut BlockStats,
    ) -> (u32, u32) {
        let rr = self.letters;
        if COUNT {
            stats.letters = rr as u64;
            stats.max_live_slots = rr as u64;
        }
        let mut top = self.arena_top;
        let mut rc = 0usize;
        let mut cells = 0usize;

        let mut sa = (rr - 1) as u32;
        let mut sb = (rr - 1) as u32;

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
            let mut fa = sa;
            let mut fb = sb;

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_top = top;
                    self.rule_count = rc;
                    if COUNT {
                        stats.cells = cells as u64;
                        stats.arena_bytes_written = (top - 256) as u64;
                        stats.rules_emitted = rc as u64;
                    }
                    return ((aw >> 32) as u32, aw as u32);
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                assert!(cells < budget, "budget exceeded");
                cells += 1;
                let la = (aw & LEN_MASK) as u32;
                let lb = (bw & LEN_MASK) as u32;
                let len = la.wrapping_add(lb);
                let cw = if len <= SMALL {
                    if COUNT {
                        stats.short_births += 1;
                    }
                    let ao = (aw >> 32) as usize;
                    let bo = (bw >> 32) as usize;
                    let l1 = la as usize;
                    let l2 = lb as usize;
                    self.arena.copy_within(ao..ao + l1, top);
                    self.arena.copy_within(bo..bo + l2, top + l1);
                    let off = top as u32;
                    top += l1 + l2;
                    (len as u64) | ((off as u64) << 32)
                } else {
                    if COUNT {
                        if len & MARK != 0 {
                            stats.marked_births += 1;
                        } else {
                            stats.long_births += 1;
                        }
                    }
                    self.rules[rc] = (aw, bw);
                    let off = RULE_BASE + rc as u32;
                    rc += 1;
                    (len as u64) | ((off as u64) << 32)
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
                    let p = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = p;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    let bb = self.bots[s as usize];
                    nb = bb.prev;
                    ts = bb.top;
                    let tb = self.tops[ts as usize];
                    rb = tb.rem;
                    bw = tb.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    self.tops[fa as usize].prev = self.tops[ts as usize].prev;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s as usize];
                    na = ta.prev;
                    ra = ta.rem;
                    aw = ta.word;
                    bs = ta.other;
                }
            }
        }
    }

    #[inline(always)]
    fn short_eq_concat(arena: &[u8], aw: u64, bw: u64, sw: u64) -> bool {
        let la = (aw & LEN_MASK) as usize;
        let lb = (bw & LEN_MASK) as usize;
        let ao = (aw >> 32) as usize;
        let bo = (bw >> 32) as usize;
        let so = (sw >> 32) as usize;
        arena[ao..ao + la] == arena[so..so + la]
            && arena[bo..bo + lb] == arena[so + la..so + la + lb]
    }

    #[inline(always)]
    fn word_eq_exact(arena: &[u8], x: u64, y: u64) -> bool {
        if x == y {
            return true;
        }
        let lx = (x & LEN_MASK) as u32;
        if lx != (y & LEN_MASK) as u32 || lx > SMALL {
            return false;
        }
        let xo = (x >> 32) as usize;
        let yo = (y >> 32) as usize;
        let l = lx as usize;
        arena[xo..xo + l] == arena[yo..yo + l]
    }

    #[inline(always)]
    fn count_long_children(aw: u64, bw: u64) -> u8 {
        u8::from((aw >> 32) as u32 >= RULE_BASE) + u8::from((bw >> 32) as u32 >= RULE_BASE)
    }

    /// Unified doubly-linked image-successor induction parameterized by compile-time mode:
    /// - `MODE == 1`: `IsShort` (`<= 16 B` arena dedup only, unchanged `write_owned`)
    /// - `MODE == 2`: `IsFullPtr` (`<= 16 B` byte eq + `> 16 B` pointer-only `aw == s_aw && bw == s_bw`)
    /// - `MODE == 3`: `IsFullExact` (`<= 16 B` byte eq + `> 16 B` short-content-verified `word_eq_exact`)
    #[inline(never)]
    pub fn induce_succ<const MODE: u8, const COUNT: bool>(
        &mut self,
        budget: usize,
        stats: &mut BlockStats,
    ) -> (u32, u32) {
        let rr = self.letters;
        if COUNT {
            stats.letters = rr as u64;
            stats.max_live_slots = rr as u64;
        }
        let mut top = self.arena_top;
        let mut rc = 0usize;
        let mut cells = 0usize;

        let mut sa = (rr - 1) as u32;
        let mut sb = (rr - 1) as u32;

        'fresh: loop {
            let ta = self.tops[sa as usize];
            let mut na = ta.prev;
            let mut ra = ta.rem;
            let mut aw = ta.word;
            let mut bs = ta.other;

            let bb = self.bots_d[sb as usize];
            let mut nb = bb.prev;
            let mut ts = bb.top;
            let tb = self.tops[ts as usize];
            let mut rb = tb.rem;
            let mut bw = tb.word;
            let mut fa = sa;
            let mut fb = sb;
            let mut in_top_streak = false;

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_top = top;
                    self.rule_count = rc;
                    if COUNT {
                        stats.cells = cells as u64;
                        stats.arena_bytes_written = (top - 256) as u64;
                        stats.rules_emitted = rc as u64;
                    }
                    return ((aw >> 32) as u32, aw as u32);
                }
                // `sb` dies as the rightmost bottom slot; `nb` becomes rightmost.
                if nb != NONE {
                    self.bots_d[nb as usize].succ = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                assert!(cells < budget, "budget exceeded");
                cells += 1;
                let la = (aw & LEN_MASK) as u32;
                let lb = (bw & LEN_MASK) as u32;
                let len = la.wrapping_add(lb);

                // Find the unique live unmarked image-order successor of `bs`, skipping `sb` (the
                // bottom front, which is either dying or strictly shorter than `len`) and at most
                // one `MARK`-bearing letter (Proposition 1).
                let mut cand_sw = 0u64;
                let mut used_mark_skip = false;
                if (len & MARK) == 0 && (MODE >= 2 || len <= SMALL) {
                    let s1 = self.bots_d[bs as usize].succ;
                    if s1 != NONE && s1 != sb {
                        let w1 = self.tops[self.bots_d[s1 as usize].top as usize].word;
                        if (w1 as u32) & MARK == 0 {
                            cand_sw = w1;
                        } else {
                            let s2 = self.bots_d[s1 as usize].succ;
                            if s2 != NONE && s2 != sb {
                                let w2 = self.tops[self.bots_d[s2 as usize].top as usize].word;
                                debug_assert!((w2 as u32) & MARK == 0);
                                cand_sw = w2;
                                used_mark_skip = true;
                            }
                        }
                    }
                }

                let cw = if len <= SMALL {
                    if COUNT {
                        stats.short_births += 1;
                    }
                    if (cand_sw as u32) == len
                        && Self::short_eq_concat(&self.arena, aw, bw, cand_sw)
                    {
                        if COUNT {
                            stats.short_dedup += 1;
                            if in_top_streak {
                                stats.dedup_within_streak += 1;
                            } else {
                                stats.dedup_cross_phase += 1;
                            }
                            if used_mark_skip {
                                stats.dedup_via_mark_skip += 1;
                            }
                        }
                        cand_sw
                    } else {
                        let ao = (aw >> 32) as usize;
                        let bo = (bw >> 32) as usize;
                        let l1 = la as usize;
                        let l2 = lb as usize;
                        self.arena.copy_within(ao..ao + l1, top);
                        self.arena.copy_within(bo..bo + l2, top + l1);
                        let off = top as u32;
                        top += l1 + l2;
                        (len as u64) | ((off as u64) << 32)
                    }
                } else if len & MARK != 0 {
                    if COUNT {
                        stats.marked_births += 1;
                    }
                    self.rules[rc] = (aw, bw);
                    let off = RULE_BASE + rc as u32;
                    rc += 1;
                    (len as u64) | ((off as u64) << 32)
                } else {
                    if COUNT {
                        stats.long_births += 1;
                    }
                    let mut hit = false;
                    let mut ptr_hit = false;
                    if MODE >= 2 && (cand_sw as u32) == len {
                        let s_off = (cand_sw >> 32) as u32;
                        debug_assert!(s_off >= RULE_BASE);
                        let (sa_w, sb_w) = self.rules[(s_off - RULE_BASE) as usize];
                        if aw == sa_w && bw == sb_w {
                            hit = true;
                            ptr_hit = true;
                        } else if MODE == 3
                            && Self::word_eq_exact(&self.arena, aw, sa_w)
                            && Self::word_eq_exact(&self.arena, bw, sb_w)
                        {
                            hit = true;
                        }
                    }
                    if hit {
                        if COUNT {
                            stats.long_dedup += 1;
                            if ptr_hit {
                                stats.long_dedup_ptr_hit += 1;
                            } else {
                                stats.long_dedup_byte_fallback_hit += 1;
                            }
                            if in_top_streak {
                                stats.dedup_within_streak += 1;
                            } else {
                                stats.dedup_cross_phase += 1;
                            }
                            if used_mark_skip {
                                stats.dedup_via_mark_skip += 1;
                            }
                            match Self::count_long_children(aw, bw) {
                                0 => stats.elim_d0 += 1,
                                1 => stats.elim_d1 += 1,
                                _ => stats.elim_d2 += 1,
                            }
                        }
                        cand_sw
                    } else {
                        self.rules[rc] = (aw, bw);
                        let off = RULE_BASE + rc as u32;
                        rc += 1;
                        (len as u64) | ((off as u64) << 32)
                    }
                };

                if ra == rb {
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots_d[bs as usize].top = ts;
                    // `sb` dies; `nb` becomes the new rightmost active bottom slot.
                    self.bots_d[nb as usize].succ = NONE;
                    sa = na;
                    sb = nb;
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts as usize].rem = rb;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    // Remove dying `sb` (`== fb`) from right end FIRST (handles `bs == nb`).
                    self.bots_d[nb as usize].succ = NONE;
                    // Splice recycled `fb` immediately left of `bs`.
                    let p = self.bots_d[bs as usize].prev;
                    self.bots_d[fb as usize].prev = p;
                    self.bots_d[fb as usize].succ = bs;
                    self.bots_d[bs as usize].prev = fb;
                    self.bots_d[bs as usize].top = ts;
                    if p != NONE {
                        self.bots_d[p as usize].succ = fb;
                    }
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    sb = s;
                    let bb = self.bots_d[s as usize];
                    nb = bb.prev;
                    ts = bb.top;
                    let tb = self.tops[ts as usize];
                    rb = tb.rem;
                    bw = tb.word;
                    in_top_streak = true;
                } else {
                    self.bots_d[bs as usize].top = ts;
                    self.tops[fa as usize].prev = self.tops[ts as usize].prev;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s as usize];
                    na = ta.prev;
                    ra = ta.rem;
                    aw = ta.word;
                    bs = ta.other;
                    in_top_streak = false;
                }
            }
        }
    }

    #[inline(always)]
    fn pack_short_key(arena: &[u8], aw: u64, bw: u64) -> (u64, u64) {
        let la = (aw & LEN_MASK) as usize;
        let lb = (bw & LEN_MASK) as usize;
        let ao = (aw >> 32) as usize;
        let bo = (bw >> 32) as usize;
        let mut buf = [0u8; 16];
        buf[..la].copy_from_slice(&arena[ao..ao + la]);
        buf[la..la + lb].copy_from_slice(&arena[bo..bo + lb]);
        let lo = u64::from_le_bytes(buf[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(buf[8..16].try_into().unwrap());
        (lo, hi)
    }

    /// Arm 4: Singly-linked `Cells` + global flat open-addressed canonical hash-consing (all lengths).
    #[inline(never)]
    pub fn induce_hash_full<const COUNT: bool>(
        &mut self,
        budget: usize,
        stats: &mut BlockStats,
    ) -> (u32, u32) {
        let rr = self.letters;
        if COUNT {
            stats.letters = rr as u64;
            stats.max_live_slots = rr as u64;
        }
        // Size tables generously to keep load factor <= 0.5 without rehashing mid-block.
        self.short_hash.reset(budget.min(rr * 4).max(256));
        self.long_hash.reset(budget.min(rr * 3).max(256));

        let mut top = self.arena_top;
        let mut rc = 0usize;
        let mut cells = 0usize;

        let mut sa = (rr - 1) as u32;
        let mut sb = (rr - 1) as u32;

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
            let mut fa = sa;
            let mut fb = sb;

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_top = top;
                    self.rule_count = rc;
                    if COUNT {
                        stats.cells = cells as u64;
                        stats.arena_bytes_written = (top - 256) as u64;
                        stats.rules_emitted = rc as u64;
                    }
                    return ((aw >> 32) as u32, aw as u32);
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                assert!(cells < budget, "budget exceeded");
                cells += 1;
                let la = (aw & LEN_MASK) as u32;
                let lb = (bw & LEN_MASK) as u32;
                let len = la.wrapping_add(lb);

                let cw = if len <= SMALL {
                    if COUNT {
                        stats.short_births += 1;
                    }
                    let (lo, hi) = Self::pack_short_key(&self.arena, aw, bw);
                    let cand_val = (len as u64) | ((top as u64) << 32);
                    if let Some(existing) = self.short_hash.lookup_or_insert::<COUNT>(
                        lo,
                        hi,
                        len,
                        cand_val,
                        &mut stats.hash_probes_short,
                    ) {
                        if COUNT {
                            stats.short_dedup += 1;
                        }
                        existing
                    } else {
                        let ao = (aw >> 32) as usize;
                        let bo = (bw >> 32) as usize;
                        let l1 = la as usize;
                        let l2 = lb as usize;
                        self.arena.copy_within(ao..ao + l1, top);
                        self.arena.copy_within(bo..bo + l2, top + l1);
                        top += l1 + l2;
                        cand_val
                    }
                } else if len & MARK != 0 {
                    if COUNT {
                        stats.marked_births += 1;
                    }
                    self.rules[rc] = (aw, bw);
                    let off = RULE_BASE + rc as u32;
                    rc += 1;
                    (len as u64) | ((off as u64) << 32)
                } else {
                    if COUNT {
                        stats.long_births += 1;
                    }
                    let cand_off = RULE_BASE + rc as u32;
                    let cand_val = (len as u64) | ((cand_off as u64) << 32);
                    if let Some(existing) = self.long_hash.lookup_or_insert::<COUNT>(
                        aw,
                        bw,
                        cand_val,
                        &mut stats.hash_probes_long,
                    ) {
                        if COUNT {
                            stats.long_dedup += 1;
                            match Self::count_long_children(aw, bw) {
                                0 => stats.elim_d0 += 1,
                                1 => stats.elim_d1 += 1,
                                _ => stats.elim_d2 += 1,
                            }
                        }
                        existing
                    } else {
                        self.rules[rc] = (aw, bw);
                        rc += 1;
                        cand_val
                    }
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
                    let p = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = p;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    let bb = self.bots[s as usize];
                    nb = bb.prev;
                    ts = bb.top;
                    let tb = self.tops[ts as usize];
                    rb = tb.rem;
                    bw = tb.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    self.tops[fa as usize].prev = self.tops[ts as usize].prev;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s as usize];
                    na = ta.prev;
                    ra = ta.rem;
                    aw = ta.word;
                    bs = ta.other;
                }
            }
        }
    }

    /// First stage for 16-byte aligned `BotSlot16` (caching `len | MARK?`).
    #[inline(never)]
    pub fn slots_doubly16(&mut self, n: usize, recs: &[u16], p: u32, budget: usize) {
        let (mut cnt, letters, ia, ib, cz, off, total) = Self::census(n, recs, p);
        self.letters = letters;
        if self.tops.len() < letters {
            self.tops.resize(letters, TopSlot::default());
        }
        if self.bots_16.len() < letters {
            self.bots_16.resize(letters, BotSlot16::default());
        }
        self.prep_arena_and_rules(budget);
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        debug_assert_eq!(letters, cnt[256] as usize);

        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;
        macro_rules! push_letter {
            ($lam:expr, $c:expr, $marked:expr) => {{
                let c = $c;
                let k = cnt[c] as usize;
                cnt[c] += 1;
                let len_field = if $marked { 1 | MARK } else { 1 };
                let lw = (len_field as u64) | ((c as u64) << 32);
                self.tops[t] = TopSlot {
                    prev: if t == 0 { NONE } else { (t - 1) as u32 },
                    rem: $lam,
                    word: lw,
                    other: k as u32,
                };
                self.bots_16[k] = BotSlot16 {
                    prev: if k == 0 { NONE } else { (k - 1) as u32 },
                    top: t as u32,
                    succ: if k + 1 == letters { NONE } else { (k + 1) as u32 },
                    len: len_field,
                };
                t += 1;
            }};
        }
        while i < nrec {
            if i == ia {
                if off > 0 {
                    push_letter!(off, cz, false);
                }
                push_letter!(1u32, cz, true);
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

    /// Rescue R1 (`IsFullOpt`): 16-byte aligned `BotSlot16` caching `len | MARK?` + zero-memory
    /// top-wins streak fast path (`bw == prev_bw` hit, `len != prev_len` immediate miss).
    #[inline(never)]
    pub fn induce_succ_opt<const COUNT: bool>(
        &mut self,
        budget: usize,
        stats: &mut BlockStats,
    ) -> (u32, u32) {
        let rr = self.letters;
        if COUNT {
            stats.letters = rr as u64;
            stats.max_live_slots = rr as u64;
        }
        let mut top = self.arena_top;
        let mut rc = 0usize;
        let mut cells = 0usize;

        let mut sa = (rr - 1) as u32;
        let mut sb = (rr - 1) as u32;

        'fresh: loop {
            let ta = self.tops[sa as usize];
            let mut na = ta.prev;
            let mut ra = ta.rem;
            let mut aw = ta.word;
            let mut bs = ta.other;

            let bb = self.bots_16[sb as usize];
            let mut nb = bb.prev;
            let mut ts = bb.top;
            let tb = self.tops[ts as usize];
            let mut rb = tb.rem;
            let mut bw = tb.word;
            let mut fa = sa;
            let mut fb = sb;
            let mut in_top_streak = false;
            let mut prev_bw = 0u64;
            let mut prev_cw = 0u64;

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_top = top;
                    self.rule_count = rc;
                    if COUNT {
                        stats.cells = cells as u64;
                        stats.arena_bytes_written = (top - 256) as u64;
                        stats.rules_emitted = rc as u64;
                    }
                    return ((aw >> 32) as u32, aw as u32);
                }
                if nb != NONE {
                    self.bots_16[nb as usize].succ = NONE;
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                assert!(cells < budget, "budget exceeded");
                cells += 1;
                let la = (aw & LEN_MASK) as u32;
                let lb = (bw & LEN_MASK) as u32;
                let len = la.wrapping_add(lb);

                let cw = if (len & MARK) != 0 {
                    if COUNT {
                        stats.marked_births += 1;
                    }
                    self.rules[rc] = (aw, bw);
                    let off = RULE_BASE + rc as u32;
                    rc += 1;
                    (len as u64) | ((off as u64) << 32)
                } else if in_top_streak && bw == prev_bw {
                    // Zero-memory register hit: same top letter A, identical right child handle B.
                    if COUNT {
                        if len <= SMALL {
                            stats.short_births += 1;
                            stats.short_dedup += 1;
                        } else {
                            stats.long_births += 1;
                            stats.long_dedup += 1;
                            stats.long_dedup_ptr_hit += 1;
                            match Self::count_long_children(aw, bw) {
                                0 => stats.elim_d0 += 1,
                                1 => stats.elim_d1 += 1,
                                _ => stats.elim_d2 += 1,
                            }
                        }
                        stats.dedup_within_streak += 1;
                    }
                    prev_cw
                } else {
                    // Check whether we can short-circuit inside a top-wins streak without touching memory.
                    let mut cand_sw = 0u64;
                    let mut used_mark_skip = false;
                    let streak_known_miss = in_top_streak
                        && ((prev_cw as u32) & MARK == 0)
                        && ((prev_cw as u32) != len);
                    if !streak_known_miss {
                        let s1 = self.bots_16[bs as usize].succ;
                        if s1 != NONE && s1 != sb {
                            let b1 = self.bots_16[s1 as usize];
                            if b1.len == len {
                                cand_sw = self.tops[b1.top as usize].word;
                            } else if (b1.len & MARK) != 0 {
                                let s2 = b1.succ;
                                if s2 != NONE && s2 != sb {
                                    let b2 = self.bots_16[s2 as usize];
                                    if b2.len == len {
                                        cand_sw = self.tops[b2.top as usize].word;
                                        used_mark_skip = true;
                                    }
                                }
                            }
                        }
                    }

                    if len <= SMALL {
                        if COUNT {
                            stats.short_births += 1;
                        }
                        if cand_sw != 0 && Self::short_eq_concat(&self.arena, aw, bw, cand_sw) {
                            if COUNT {
                                stats.short_dedup += 1;
                                if in_top_streak {
                                    stats.dedup_within_streak += 1;
                                } else {
                                    stats.dedup_cross_phase += 1;
                                }
                                if used_mark_skip {
                                    stats.dedup_via_mark_skip += 1;
                                }
                            }
                            cand_sw
                        } else {
                            let ao = (aw >> 32) as usize;
                            let bo = (bw >> 32) as usize;
                            let l1 = la as usize;
                            let l2 = lb as usize;
                            self.arena.copy_within(ao..ao + l1, top);
                            self.arena.copy_within(bo..bo + l2, top + l1);
                            let off = top as u32;
                            top += l1 + l2;
                            (len as u64) | ((off as u64) << 32)
                        }
                    } else {
                        if COUNT {
                            stats.long_births += 1;
                        }
                        let mut hit = false;
                        if cand_sw != 0 {
                            let s_off = (cand_sw >> 32) as u32;
                            let (sa_w, sb_w) = self.rules[(s_off - RULE_BASE) as usize];
                            if aw == sa_w && bw == sb_w {
                                hit = true;
                            }
                        }
                        if hit {
                            if COUNT {
                                stats.long_dedup += 1;
                                stats.long_dedup_ptr_hit += 1;
                                if in_top_streak {
                                    stats.dedup_within_streak += 1;
                                } else {
                                    stats.dedup_cross_phase += 1;
                                }
                                if used_mark_skip {
                                    stats.dedup_via_mark_skip += 1;
                                }
                                match Self::count_long_children(aw, bw) {
                                    0 => stats.elim_d0 += 1,
                                    1 => stats.elim_d1 += 1,
                                    _ => stats.elim_d2 += 1,
                                }
                            }
                            cand_sw
                        } else {
                            self.rules[rc] = (aw, bw);
                            let off = RULE_BASE + rc as u32;
                            rc += 1;
                            (len as u64) | ((off as u64) << 32)
                        }
                    }
                };

                if ra == rb {
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots_16[bs as usize].top = ts;
                    self.bots_16[bs as usize].len = cw as u32;
                    self.bots_16[nb as usize].succ = NONE;
                    sa = na;
                    sb = nb;
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts as usize].rem = rb;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    self.bots_16[nb as usize].succ = NONE;
                    let p = self.bots_16[bs as usize].prev;
                    self.bots_16[fb as usize] = BotSlot16 {
                        prev: p,
                        top: 0,
                        succ: bs,
                        len: aw as u32,
                    };
                    self.bots_16[bs as usize].prev = fb;
                    self.bots_16[bs as usize].top = ts;
                    self.bots_16[bs as usize].len = cw as u32;
                    if p != NONE {
                        self.bots_16[p as usize].succ = fb;
                    }
                    prev_bw = bw;
                    prev_cw = cw;
                    in_top_streak = true;
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    sb = s;
                    let bb = self.bots_16[s as usize];
                    nb = bb.prev;
                    ts = bb.top;
                    let tb = self.tops[ts as usize];
                    rb = tb.rem;
                    bw = tb.word;
                } else {
                    self.bots_16[bs as usize].top = ts;
                    self.bots_16[bs as usize].len = cw as u32;
                    self.tops[fa as usize].prev = self.tops[ts as usize].prev;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    in_top_streak = false;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s as usize];
                    na = ta.prev;
                    ra = ta.rem;
                    aw = ta.word;
                    bs = ta.other;
                }
            }
        }
    }

    /// Rescue R2 (`IsStreakShared`): singly-linked 8-byte `BotSlot` (zero `succ` list!), pure
    /// register-only within-streak deduplication (`in_top_streak && bw == prev_bw && unmarked`)
    /// for BOTH `<= 16 B` arena words AND `> 16 B` rules, paired with `write_owned_shared`.
    #[inline(never)]
    pub fn induce_streak_shared<const COUNT: bool>(
        &mut self,
        budget: usize,
        stats: &mut BlockStats,
    ) -> (u32, u32) {
        let rr = self.letters;
        if COUNT {
            stats.letters = rr as u64;
            stats.max_live_slots = rr as u64;
        }
        let mut top = self.arena_top;
        let mut rc = 0usize;
        let mut cells = 0usize;

        let mut sa = (rr - 1) as u32;
        let mut sb = (rr - 1) as u32;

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
            let mut fa = sa;
            let mut fb = sb;
            // Sentinel `prev_bw = u64::MAX` guarantees mismatch when not in a top-wins streak
            // (eliminating a separate `in_top_streak` boolean branch!).
            let mut prev_bw = u64::MAX;
            let mut prev_cw = 0u64;

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_top = top;
                    self.rule_count = rc;
                    if COUNT {
                        stats.cells = cells as u64;
                        stats.arena_bytes_written = (top - 256) as u64;
                        stats.rules_emitted = rc as u64;
                    }
                    return ((aw >> 32) as u32, aw as u32);
                }
                sa = na;
                sb = nb;
                continue 'fresh;
            }

            loop {
                assert!(cells < budget, "budget exceeded");
                cells += 1;
                let la = (aw & LEN_MASK) as u32;
                let lb = (bw & LEN_MASK) as u32;
                let len = la.wrapping_add(lb);

                let cw = if bw == prev_bw && (len & MARK) == 0 {
                    if COUNT {
                        if len <= SMALL {
                            stats.short_births += 1;
                            stats.short_dedup += 1;
                        } else {
                            stats.long_births += 1;
                            stats.long_dedup += 1;
                            stats.long_dedup_ptr_hit += 1;
                            match Self::count_long_children(aw, bw) {
                                0 => stats.elim_d0 += 1,
                                1 => stats.elim_d1 += 1,
                                _ => stats.elim_d2 += 1,
                            }
                        }
                        stats.dedup_within_streak += 1;
                    }
                    prev_cw
                } else if len <= SMALL {
                    if COUNT {
                        stats.short_births += 1;
                    }
                    let ao = (aw >> 32) as usize;
                    let bo = (bw >> 32) as usize;
                    let l1 = la as usize;
                    let l2 = lb as usize;
                    self.arena.copy_within(ao..ao + l1, top);
                    self.arena.copy_within(bo..bo + l2, top + l1);
                    let off = top as u32;
                    top += l1 + l2;
                    (len as u64) | ((off as u64) << 32)
                } else {
                    if COUNT {
                        if len & MARK != 0 {
                            stats.marked_births += 1;
                        } else {
                            stats.long_births += 1;
                        }
                    }
                    self.rules[rc] = (aw, bw);
                    let off = RULE_BASE + rc as u32;
                    rc += 1;
                    (len as u64) | ((off as u64) << 32)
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
                    let p = self.bots[bs as usize].prev;
                    self.bots[fb as usize].prev = p;
                    self.bots[bs as usize].prev = fb;
                    self.bots[bs as usize].top = ts;
                    prev_bw = bw;
                    prev_cw = cw;
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    let bb = self.bots[s as usize];
                    nb = bb.prev;
                    ts = bb.top;
                    let tb = self.tops[ts as usize];
                    rb = tb.rem;
                    bw = tb.word;
                } else {
                    self.bots[bs as usize].top = ts;
                    self.tops[fa as usize].prev = self.tops[ts as usize].prev;
                    self.tops[ts as usize].prev = fa;
                    self.tops[ts as usize].rem = ra;
                    self.tops[ts as usize].word = cw;
                    self.tops[ts as usize].other = bs;
                    prev_bw = u64::MAX;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s as usize];
                    na = ta.prev;
                    ra = ta.rem;
                    aw = ta.word;
                    bs = ta.other;
                }
            }
        }
    }

    /// Shipped one-scan writer (`src/cells_owned.rs::write_owned`, `w == later` ownership rule).
    #[inline(never)]
    pub fn write_owned<const COUNT: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        stats: &mut BlockStats,
    ) {
        let p = (len & !MARK) as usize;
        let nr = self.rule_count;
        if p != n || nr == 0 || word != RULE_BASE + (nr - 1) as u32 {
            if COUNT {
                stats.full_period = false;
            }
            self.write_cells(word, len, n, out);
            return;
        }
        if COUNT {
            stats.full_period = true;
        }
        out.resize(n, 0);
        if self.pos.len() < nr {
            self.pos.resize(nr, NIL);
        }
        self.pos[..nr].fill(NIL);

        // Find primary row's offset in the root word.
        let (mut w, mut j) = (word, 0usize);
        while w >= RULE_BASE {
            let (a, b) = self.rules[(w - RULE_BASE) as usize];
            if (a as u32) & MARK != 0 {
                w = (a >> 32) as u32;
            } else {
                j += (a as u32) as usize;
                w = (b >> 32) as u32;
            }
        }
        let start = (j + SHIFT) % p;
        self.pos[nr - 1] = ((p - start) % p) as u32;

        let tail = Self::owned_scan_shipped::<COUNT>(
            &self.arena,
            &mut self.rules[..nr],
            &mut self.pos[..nr],
            &mut out[..p],
            p as u32,
            stats,
        );
        Self::owned_copies::<COUNT>(
            &self.rules[..nr],
            &self.pos[..nr],
            &mut out[..p],
            tail,
            stats,
        );
    }

    /// Sharing-aware one-scan writer (`pos[ci] != NIL` ownership rule; Proposition 2).
    #[inline(never)]
    pub fn write_owned_shared<const COUNT: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        stats: &mut BlockStats,
    ) {
        let p = (len & !MARK) as usize;
        let nr = self.rule_count;
        if p != n || nr == 0 || word != RULE_BASE + (nr - 1) as u32 {
            if COUNT {
                stats.full_period = false;
            }
            self.write_cells(word, len, n, out);
            return;
        }
        if COUNT {
            stats.full_period = true;
        }
        out.resize(n, 0);
        if self.pos.len() < nr {
            self.pos.resize(nr, NIL);
        }
        self.pos[..nr].fill(NIL);

        let (mut w, mut j) = (word, 0usize);
        while w >= RULE_BASE {
            let (a, b) = self.rules[(w - RULE_BASE) as usize];
            if (a as u32) & MARK != 0 {
                w = (a >> 32) as u32;
            } else {
                j += (a as u32) as usize;
                w = (b >> 32) as u32;
            }
        }
        let start = (j + SHIFT) % p;
        self.pos[nr - 1] = ((p - start) % p) as u32;

        let tail = Self::owned_scan_shared::<COUNT>(
            &self.arena,
            &mut self.rules[..nr],
            &mut self.pos[..nr],
            &mut out[..p],
            p as u32,
            stats,
        );
        Self::owned_copies::<COUNT>(
            &self.rules[..nr],
            &self.pos[..nr],
            &mut out[..p],
            tail,
            stats,
        );
    }

    #[inline(never)]
    fn owned_scan_shipped<const COUNT: bool>(
        arena: &[u8],
        rules: &mut [(u64, u64)],
        pos: &mut [u32],
        out: &mut [u8],
        p: u32,
        stats: &mut BlockStats,
    ) -> usize {
        let nr = rules.len();
        let mut tail = nr;
        let (mut na, mut nb) = (u64::MAX, u64::MAX);
        for j in (0..nr).rev() {
            let (a, b) = rules[j];
            let q = pos[j];
            if q < p {
                let mut right = q + ((a as u32) & !MARK);
                if right >= p {
                    right -= p;
                }
                let mut saved_here = 0u32;
                for (w, later, d) in [(a, na, q), (b, nb, right)] {
                    let r = (w >> 32) as u32;
                    if r < RULE_BASE {
                        let l = ((w as u32) & !MARK) as usize;
                        let du = d as usize;
                        let ru = r as usize;
                        out[du..du + l].copy_from_slice(&arena[ru..ru + l]);
                        if COUNT {
                            stats.writer_arena_dispatches += 1;
                            stats.writer_arena_bytes += l as u64;
                        }
                    } else if w == later {
                        if tail > j {
                            tail -= 1;
                            rules[tail] = (w, d as u64);
                            saved_here += 1;
                        }
                    } else {
                        pos[(r - RULE_BASE) as usize] = d;
                    }
                }
                if COUNT && saved_here == 2 {
                    stats.writer_double_cmd_parents += 1;
                }
            }
            (na, nb) = (a, b);
        }
        if COUNT {
            stats.writer_commands = (nr - tail) as u64;
        }
        tail
    }

    #[inline(never)]
    fn owned_scan_shared<const COUNT: bool>(
        arena: &[u8],
        rules: &mut [(u64, u64)],
        pos: &mut [u32],
        out: &mut [u8],
        p: u32,
        stats: &mut BlockStats,
    ) -> usize {
        let nr = rules.len();
        let mut tail = nr;
        let mut assigned = 1usize;
        let mut arena_slots = 0usize;
        for j in (0..nr).rev() {
            let (a, b) = rules[j];
            let q = pos[j];
            if q < p {
                let mut right = q + ((a as u32) & !MARK);
                if right >= p {
                    right -= p;
                }
                let mut saved_here = 0u32;
                for (w, d) in [(a, q), (b, right)] {
                    let r = (w >> 32) as u32;
                    if r < RULE_BASE {
                        let l = ((w as u32) & !MARK) as usize;
                        let du = d as usize;
                        let ru = r as usize;
                        out[du..du + l].copy_from_slice(&arena[ru..ru + l]);
                        if COUNT {
                            arena_slots += 1;
                            stats.writer_arena_dispatches += 1;
                            stats.writer_arena_bytes += l as u64;
                        }
                    } else {
                        let ci = (r - RULE_BASE) as usize;
                        if pos[ci] != NIL {
                            if COUNT {
                                assert!(tail > j, "in-place command buffer overflow at j={j}");
                            }
                            if tail > j {
                                tail -= 1;
                                rules[tail] = (w, d as u64);
                                saved_here += 1;
                            }
                        } else {
                            pos[ci] = d;
                            if COUNT {
                                assigned += 1;
                            }
                        }
                    }
                }
                if COUNT {
                    let scanned = nr - j;
                    let frontier = assigned - scanned;
                    assert_eq!(nr - tail, scanned + 1 - frontier - arena_slots);
                    assert!(tail >= j && (j == 0 || frontier >= 1));
                    if saved_here == 2 {
                        stats.writer_double_cmd_parents += 1;
                    }
                }
            }
        }
        if COUNT {
            stats.writer_commands = (nr - tail) as u64;
        }
        tail
    }

    #[inline(never)]
    fn owned_copies<const COUNT: bool>(
        rules: &[(u64, u64)],
        pos: &[u32],
        out: &mut [u8],
        tail: usize,
        stats: &mut BlockStats,
    ) {
        let p = out.len();
        for &(w, d_u64) in &rules[tail..] {
            let d = d_u64 as usize;
            let ci = ((w >> 32) as u32 - RULE_BASE) as usize;
            let f = pos[ci] as usize;
            let l = (w as u32) as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                if COUNT {
                    assert!(
                        f + l <= d || d + l <= f,
                        "overlapping copy_within: src={f}..{} dst={d}..{}",
                        f + l,
                        d + l
                    );
                    stats.writer_copy_bytes += l as u64;
                }
                out.copy_within(f..f + l, d);
            }
        }
    }

    /// Fallback writer for non-full-period blocks (`src/cells.rs::write_cells`).
    #[inline(never)]
    pub fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(n, 0);
        let nr = self.rule_count;
        if self.pos.len() < nr {
            self.pos.resize(nr, NIL);
        }
        self.pos[..nr].fill(NIL);
        let (mut w, mut j) = (word, 0usize);
        while w >= RULE_BASE {
            let (a, b) = self.rules[(w - RULE_BASE) as usize];
            if (a as u32) & MARK != 0 {
                w = (a >> 32) as u32;
            } else {
                j += (a as u32) as usize;
                w = (b >> 32) as u32;
            }
        }
        let start = (j + SHIFT) % p;

        let (mut w, mut q) = (word, 0usize);
        while w >= RULE_BASE {
            let (a, b) = self.rules[(w - RULE_BASE) as usize];
            let la = ((a as u32) & !MARK) as usize;
            let (plain, at, next) = if (a as u32) & MARK != 0 {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            let lx = (plain as u32) as usize;
            let pr = (plain >> 32) as u32;
            if pr < RULE_BASE {
                let ru = pr as usize;
                out[d..d + lx].copy_from_slice(&self.arena[ru..ru + lx]);
            } else {
                let idx = (pr - RULE_BASE) as usize;
                self.pos[idx] = self.pos[idx].min(d as u32);
            }
            if (a as u32) & MARK == 0 {
                q += la;
            }
            w = (next >> 32) as u32;
        }
        out[(q + p - start) % p] = self.arena[w as usize];

        for j in (0..nr).rev() {
            let q = self.pos[j];
            if q == NIL {
                continue;
            }
            let (a, b) = self.rules[j];
            let ar = (a >> 32) as u32;
            if ar >= RULE_BASE {
                let idx = (ar - RULE_BASE) as usize;
                self.pos[idx] = self.pos[idx].min(q);
            }
            let br = (b >> 32) as u32;
            if br >= RULE_BASE {
                let idx = (br - RULE_BASE) as usize;
                self.pos[idx] = self.pos[idx].min(q + (a as u32));
            }
        }

        for j in 0..nr {
            let q = self.pos[j];
            if q == NIL {
                continue;
            }
            let (a, b) = self.rules[j];
            let (ll, rr) = ((a as u32) as usize, (b as u32) as usize);
            let qu = q as usize;
            let ar = (a >> 32) as u32;
            if ar < RULE_BASE {
                let ru = ar as usize;
                out[qu..qu + ll].copy_from_slice(&self.arena[ru..ru + ll]);
            } else {
                let f = self.pos[(ar - RULE_BASE) as usize] as usize;
                if f != qu {
                    out.copy_within(f..f + ll, qu);
                }
            }
            let d2 = qu + ll;
            let br = (b >> 32) as u32;
            if br < RULE_BASE {
                let ru = br as usize;
                out[d2..d2 + rr].copy_from_slice(&self.arena[ru..ru + rr]);
            } else {
                let f = self.pos[(br - RULE_BASE) as usize] as usize;
                if f != d2 {
                    out.copy_within(f..f + rr, d2);
                }
            }
        }

        let (mut w, mut q) = (word, 0usize);
        while w >= RULE_BASE {
            let (a, b) = self.rules[(w - RULE_BASE) as usize];
            let la = ((a as u32) & !MARK) as usize;
            let (plain, at, next) = if (a as u32) & MARK != 0 {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            let lx = (plain as u32) as usize;
            let pr = (plain >> 32) as u32;
            if pr >= RULE_BASE {
                let f = self.pos[(pr - RULE_BASE) as usize] as usize;
                if f != d {
                    out.copy_within(f..f + lx, d);
                }
            }
            if (a as u32) & MARK == 0 {
                q += la;
            }
            w = (next >> 32) as u32;
        }

        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(..more, have);
            have += more;
        }
        out.truncate(n);
    }

    /// Run one arm end-to-end (`slots` + `induce` + `write`).
    pub fn run_arm<const COUNT: bool>(
        &mut self,
        arm: Arm,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> BlockStats {
        let mut stats = BlockStats::default();
        match arm {
            Arm::Ctrl => {
                self.slots_singly(n, recs, p, budget);
                let (w, l) = self.induce_ctrl::<COUNT>(budget, &mut stats);
                self.write_owned::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::IsShort => {
                self.slots_doubly(n, recs, p, budget);
                let (w, l) = self.induce_succ::<1, COUNT>(budget, &mut stats);
                self.write_owned::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::IsFullPtr => {
                self.slots_doubly(n, recs, p, budget);
                let (w, l) = self.induce_succ::<2, COUNT>(budget, &mut stats);
                self.write_owned_shared::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::IsFullExact => {
                self.slots_doubly(n, recs, p, budget);
                let (w, l) = self.induce_succ::<3, COUNT>(budget, &mut stats);
                self.write_owned_shared::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::HashFull => {
                self.slots_singly(n, recs, p, budget);
                let (w, l) = self.induce_hash_full::<COUNT>(budget, &mut stats);
                self.write_owned_shared::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::IsFullOpt => {
                self.slots_doubly16(n, recs, p, budget);
                let (w, l) = self.induce_succ_opt::<COUNT>(budget, &mut stats);
                self.write_owned_shared::<COUNT>(w, l, n, out, &mut stats);
            }
            Arm::IsStreakShared => {
                self.slots_singly(n, recs, p, budget);
                let (w, l) = self.induce_streak_shared::<COUNT>(budget, &mut stats);
                self.write_owned_shared::<COUNT>(w, l, n, out, &mut stats);
            }
        }
        stats
    }

    /// Split construction vs writer timing for an arm on one block.
    pub fn run_arm_split(
        &mut self,
        arm: Arm,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> (std::time::Duration, std::time::Duration) {
        let mut dummy = BlockStats::default();
        let t0 = std::time::Instant::now();
        let (w, l) = match arm {
            Arm::Ctrl => {
                self.slots_singly(n, recs, p, budget);
                self.induce_ctrl::<false>(budget, &mut dummy)
            }
            Arm::IsShort => {
                self.slots_doubly(n, recs, p, budget);
                self.induce_succ::<1, false>(budget, &mut dummy)
            }
            Arm::IsFullPtr => {
                self.slots_doubly(n, recs, p, budget);
                self.induce_succ::<2, false>(budget, &mut dummy)
            }
            Arm::IsFullExact => {
                self.slots_doubly(n, recs, p, budget);
                self.induce_succ::<3, false>(budget, &mut dummy)
            }
            Arm::HashFull => {
                self.slots_singly(n, recs, p, budget);
                self.induce_hash_full::<false>(budget, &mut dummy)
            }
            Arm::IsFullOpt => {
                self.slots_doubly16(n, recs, p, budget);
                self.induce_succ_opt::<false>(budget, &mut dummy)
            }
            Arm::IsStreakShared => {
                self.slots_singly(n, recs, p, budget);
                self.induce_streak_shared::<false>(budget, &mut dummy)
            }
        };
        let t1 = std::time::Instant::now();
        match arm {
            Arm::Ctrl | Arm::IsShort => self.write_owned::<false>(w, l, n, out, &mut dummy),
            Arm::IsFullPtr
            | Arm::IsFullExact
            | Arm::HashFull
            | Arm::IsFullOpt
            | Arm::IsStreakShared => {
                self.write_owned_shared::<false>(w, l, n, out, &mut dummy)
            }
        }
        let t2 = std::time::Instant::now();
        (t1 - t0, t2 - t1)
    }

    /// Direct LF oracle for arbitrary BWT column `ll` and primary index `p`.
    pub fn lf_oracle(ll: &[u8], p: u32) -> Vec<u8> {
        let n = ll.len();
        let mut cnt = [0usize; 256];
        for &b in ll {
            cnt[b as usize] += 1;
        }
        let mut base = [0usize; 256];
        let mut sum = 0usize;
        for b in 0..256 {
            base[b] = sum;
            sum += cnt[b];
        }
        let mut tt = vec![0usize; n];
        for (i, &b) in ll.iter().enumerate() {
            let pos = base[b as usize];
            base[b as usize] = pos + 1;
            tt[pos] = i;
        }
        let mut out = vec![0u8; n];
        let mut row = tt[p as usize];
        for slot in &mut out {
            *slot = ll[row];
            row = tt[row];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_primitive_bwt_column(ll: &[u8]) -> bool {
        let n = ll.len();
        if n < 2 {
            return false;
        }
        let mut cnt = [0usize; 256];
        for &b in ll {
            cnt[b as usize] += 1;
        }
        let mut base = [0usize; 256];
        let mut sum = 0usize;
        for b in 0..256 {
            base[b] = sum;
            sum += cnt[b];
        }
        let mut tt = vec![0usize; n];
        for (i, &b) in ll.iter().enumerate() {
            let pos = base[b as usize];
            base[b as usize] = pos + 1;
            tt[pos] = i;
        }
        let mut row = tt[0];
        let mut steps = 1;
        while row != 0 {
            row = tt[row];
            steps += 1;
            if steps > n {
                return false;
            }
        }
        steps == n
    }

    fn bwt_of_word(t: &[u8]) -> (Vec<u8>, u32) {
        let n = t.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = t[(a + k) % n];
                let cb = t[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut ll = Vec::with_capacity(n);
        let mut p = 0u32;
        for (rank, &start) in rots.iter().enumerate() {
            if start == 0 {
                p = rank as u32;
            }
            ll.push(t[(start + n - 1) % n]);
        }
        (ll, p)
    }

    fn verify_all_arms(ws: &mut Workspace, ll: &[u8], p: u32, mark_skips: &mut u64) {
        let n = ll.len();
        let expected = Workspace::lf_oracle(ll, p);
        let mut recs = Vec::new();
        Workspace::encode_records(ll, &mut recs);
        let budget = n * 4 + 32;
        let mut out = vec![0xEE; n];

        let ctrl_stats = ws.run_arm::<true>(Arm::Ctrl, n, &recs, p, budget, &mut out);
        assert_eq!(out, expected, "ctrl mismatch on ll={ll:?} p={p}");

        for arm in [
            Arm::IsShort,
            Arm::IsFullPtr,
            Arm::IsFullExact,
            Arm::HashFull,
            Arm::IsFullOpt,
            Arm::IsStreakShared,
        ] {
            out.fill(0xEE);
            let st = ws.run_arm::<true>(arm, n, &recs, p, budget, &mut out);
            assert_eq!(out, expected, "{} mismatch on ll={ll:?} p={p}", arm.name());
            if arm == Arm::IsFullExact {
                *mark_skips += st.dedup_via_mark_skip;
            }
            if ctrl_stats.full_period
                && matches!(
                    arm,
                    Arm::IsFullPtr
                        | Arm::IsFullExact
                        | Arm::HashFull
                        | Arm::IsFullOpt
                        | Arm::IsStreakShared
                )
            {
                assert!(st.full_period);
                let delta_cmd = st.writer_commands as i64 - ctrl_stats.writer_commands as i64;
                let expected_delta = st.elim_d0 as i64 - st.elim_d2 as i64;
                assert_eq!(
                    delta_cmd, expected_delta,
                    "Delta_cmd != D0 - D2 for {} on ll={ll:?} p={p}: got {delta_cmd}, expected {expected_delta}",
                    arm.name()
                );
            }
        }
    }

    #[test]
    fn e0_exhaustive_binary_to_12() {
        let mut ws = Workspace::new();
        let mut cases = 0u64;
        let mut mark_skips = 0u64;
        for n in 2..=12usize {
            let mut ll = vec![0u8; n];
            for mask in 0..(1u32 << n) {
                for (i, slot) in ll.iter_mut().enumerate() {
                    *slot = ((mask >> i) & 1) as u8;
                }
                if !is_primitive_bwt_column(&ll) {
                    continue;
                }
                for p in 0..n as u32 {
                    verify_all_arms(&mut ws, &ll, p, &mut mark_skips);
                    cases += 1;
                }
            }
        }
        assert!(cases > 5000, "expected thousands of primitive binary cases, got {cases}");
        assert!(mark_skips > 0, "expected MARK-skip live-twin events to occur in exhaustive binary test");
        eprintln!("e0_exhaustive_binary_to_12: {cases} cases passed, mark_skips={mark_skips}");
    }

    #[test]
    fn e0_exhaustive_ternary_to_7() {
        let mut ws = Workspace::new();
        let mut cases = 0u64;
        let mut mark_skips = 0u64;
        for n in 2..=7usize {
            let total = 3usize.pow(n as u32);
            let mut ll = vec![0u8; n];
            for mut code in 0..total {
                for slot in &mut ll {
                    *slot = (code % 3) as u8;
                    code /= 3;
                }
                if !is_primitive_bwt_column(&ll) {
                    continue;
                }
                for p in 0..n as u32 {
                    verify_all_arms(&mut ws, &ll, p, &mut mark_skips);
                    cases += 1;
                }
            }
        }
        assert!(cases > 3000);
        eprintln!("e0_exhaustive_ternary_to_7: {cases} cases passed, mark_skips={mark_skips}");
    }

    #[test]
    fn e0_random_1000_blocks_and_long_witnesses() {
        let mut ws = Workspace::new();
        let mut rng: u64 = 0x5EED_C311_D00D_F00D;
        let mut next_u64 = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rng
        };
        let mut mark_skips = 0u64;
        let mut checked = 0u64;
        while checked < 1000 {
            let n = 4 + (next_u64() as usize % 61);
            let alpha = 2 + (next_u64() as usize % 15);
            let mut t = vec![0u8; n];
            for slot in &mut t {
                *slot = (next_u64() as usize % alpha) as u8;
            }
            let (ll, p) = bwt_of_word(&t);
            verify_all_arms(&mut ws, &ll, p, &mut mark_skips);
            checked += 1;
        }
        // Long (>16B) shared-rule witness blocks where `write_owned` would fail on shared rules
        // and `write_owned_shared` must succeed with exact `Delta_cmd == D0 - D2`.
        for m in [3usize, 8, 24, 64] {
            let mut t = Vec::new();
            for _ in 0..2 {
                for _ in 0..m {
                    t.extend_from_slice(b"abcdefghijklmnopq");
                }
                t.push(b'1');
            }
            t.push(b'z');
            let (ll, p) = bwt_of_word(&t);
            verify_all_arms(&mut ws, &ll, p, &mut mark_skips);
        }
        eprintln!("e0_random_1000_blocks_and_long_witnesses: {checked} random + 4 long passed, mark_skips={mark_skips}");
    }

    #[test]
    fn e0_proposition2_random_3000_reachable_dags() {
        let mut rng: u64 = 0xD465_1234_5678_9ABC;
        let mut next_u64 = || {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rng
        };
        let arena: Vec<u8> = (0u8..=255).collect();
        let mut double_parents = 0u64;
        for _ in 0..3000 {
            let num_raw = 2 + (next_u64() as usize % 22);
            let mut raw: Vec<(u64, u64)> = Vec::with_capacity(num_raw);
            let mut choices: Vec<u64> = vec![
                1 | ((b'a' as u64) << 32),
                1 | ((b'b' as u64) << 32),
                1 | ((b'c' as u64) << 32),
            ];
            let mut lengths: Vec<u32> = Vec::with_capacity(num_raw);
            for _ in 0..num_raw {
                let a = choices[next_u64() as usize % choices.len()];
                let b = choices[next_u64() as usize % choices.len()];
                let len = (a as u32) + (b as u32);
                let idx = raw.len() as u32;
                raw.push((a, b));
                lengths.push(len);
                choices.push((len as u64) | (((RULE_BASE + idx) as u64) << 32));
            }
            // Restrict to nodes reachable from root
            let mut reached = vec![false; num_raw];
            let mut stack = vec![num_raw - 1];
            while let Some(u) = stack.pop() {
                if reached[u] {
                    continue;
                }
                reached[u] = true;
                let (a, b) = raw[u];
                for c in [a, b] {
                    let r = (c >> 32) as u32;
                    if r >= RULE_BASE {
                        stack.push((r - RULE_BASE) as usize);
                    }
                }
            }
            let mut remap = vec![NIL; num_raw];
            let mut rules: Vec<(u64, u64)> = Vec::new();
            let mut words: Vec<Vec<u8>> = Vec::new();
            for j in 0..num_raw {
                if !reached[j] {
                    continue;
                }
                let (a, b) = raw[j];
                let map_c = |c: u64| -> (u64, Vec<u8>) {
                    let r = (c >> 32) as u32;
                    if r < RULE_BASE {
                        (c, vec![arena[r as usize]])
                    } else {
                        let nj = remap[(r - RULE_BASE) as usize];
                        let w = words[nj as usize].clone();
                        ((w.len() as u64) | (((RULE_BASE + nj) as u64) << 32), w)
                    }
                };
                let (na, mut wa) = map_c(a);
                let (nb, wb) = map_c(b);
                wa.extend_from_slice(&wb);
                remap[j] = rules.len() as u32;
                rules.push((na, nb));
                words.push(wa);
            }
            let expected = words.last().unwrap().clone();
            let n = expected.len();
            let nr = rules.len();
            let mut pos = vec![NIL; nr];
            pos[nr - 1] = 0;
            let mut out = vec![0xEE; n];
            let mut st = BlockStats::default();
            let tail = Workspace::owned_scan_shared::<true>(
                &arena,
                &mut rules,
                &mut pos,
                &mut out,
                n as u32,
                &mut st,
            );
            Workspace::owned_copies::<true>(&rules, &pos, &mut out, tail, &mut st);
            assert_eq!(out, expected);
            double_parents += st.writer_double_cmd_parents;
        }
        assert!(double_parents > 0);
        eprintln!("e0_proposition2_random_3000_reachable_dags: 3000 passed, double_cmd_parents={double_parents}");
    }
}
