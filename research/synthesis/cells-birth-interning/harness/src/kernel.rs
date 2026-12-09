#![forbid(unsafe_code)]

//! Safe-Rust W16 Cells induction and writers for T91 (hash-consing canonical rule names at birth).
//! Mirrors `src/cells.rs` (`slots`, `induce_cells`, `write_cells`) and `src/cells_owned.rs`
//! (`write_owned`) identically, comparing:
//! - `Mode 0 (base)`: unchanged W16 Cells + unchanged one-scan writer (`w == later`, in-place cmds)
//! - `Mode 1 (intern_rules)`: global unmarked `len > 16` `(aw, bw)` interner + canonical one-scan
//! - `Mode 2 (intern_full)`: global arena (`2..=16`) + rule (`> 16`) interner + canonical one-scan
//! - `Mode 3 (intern_prev1)`: register-only consecutive `(aw, bw)` dedup (0 tables) + bitset writer
//! - `Mode 4 (intern_bw_local)`: register fast-path + deferred 512-slot (8 KiB L1D) direct-mapped
//!   `bw`-local pure-`(aw, bw)` interner (exploiting bottom-order contiguity + Lyndon uniqueness)
//!   + 1-bit L1D `seen`-bitset canonical one-scan writer (eliminating `pos` fill & child reads)
//! - `bigram_greedy`: 01:52Z amended optional arm (canonical first-occurrence token stream +
//!   no-threshold one-probe bigram-hash greedy)

pub const SMALL: u32 = 16;
pub const MARK: u32 = 1 << 31;
pub const RULE_BIT: u32 = 1 << 31;
pub const NIL: u32 = u32::MAX;
const SHIFT: usize = 1;

const BW_TAB_LEN: usize = 512;
const BW_TAB_MASK: usize = BW_TAB_LEN - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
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

/// 8-byte open-addressed entry: `(gen << 16 | tag16, payload_idx)`.
#[derive(Clone, Copy, Default)]
struct HashSlot {
    gen_tag: u32,
    val: u32,
}

/// 16-byte direct-mapped `bw`-local entry: maps `aw -> word` for the current bottom-front word `bw`.
/// Reset in O(1) by incrementing `bw_gen` whenever `bw` changes (deferred until `bw` repeats).
#[derive(Clone, Copy, Default)]
struct BwEntry {
    aw: u64,
    word: u32,
    gen: u32,
}

#[derive(Default)]
struct RuleInterner {
    slots: Vec<HashSlot>,
    mask: usize,
    gen: u16,
    count: usize,
    probes: u64,
    hits: u64,
    misses: u64,
}

impl RuleInterner {
    fn reset(&mut self, expected_cap: usize) {
        let want = expected_cap.next_power_of_two().max(1024);
        if self.slots.len() < want {
            self.slots.clear();
            self.slots.resize(want, HashSlot::default());
            self.mask = want - 1;
            self.gen = 1;
        } else {
            self.mask = self.slots.len() - 1;
            self.gen = self.gen.wrapping_add(1);
            if self.gen == 0 {
                self.slots.fill(HashSlot::default());
                self.gen = 1;
            }
        }
        self.count = 0;
        self.probes = 0;
        self.hits = 0;
        self.misses = 0;
    }

    #[inline(always)]
    fn hash_pair(a: u64, b: u64) -> u64 {
        let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 30;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }

    #[inline(always)]
    fn intern<const STATS: bool>(
        &mut self,
        a: u64,
        b: u64,
        rules: &mut [[u64; 2]],
        rules_len: &mut usize,
    ) -> (u32, bool) {
        if self.count * 2 >= self.slots.len() {
            self.grow(&rules[..*rules_len]);
        }
        let h = Self::hash_pair(a, b);
        let gen_hi = (self.gen as u32) << 16;
        let want = gen_hi | ((h >> 48) as u32);
        let mask = self.mask;
        let mut idx = (h as usize) & mask;
        loop {
            if STATS {
                self.probes += 1;
            }
            let slot = self.slots[idx];
            if (slot.gen_tag & 0xFFFF_0000) != gen_hi {
                let new_id = *rules_len as u32;
                rules[*rules_len] = [a, b];
                *rules_len += 1;
                self.slots[idx] = HashSlot {
                    gen_tag: want,
                    val: new_id,
                };
                self.count += 1;
                if STATS {
                    self.misses += 1;
                }
                return (new_id, false);
            }
            if slot.gen_tag == want {
                let r = rules[slot.val as usize];
                if r[0] == a && r[1] == b {
                    if STATS {
                        self.hits += 1;
                    }
                    return (slot.val, true);
                }
            }
            idx = (idx + 1) & mask;
        }
    }

    #[cold]
    fn grow(&mut self, rules: &[[u64; 2]]) {
        let new_cap = (self.slots.len() * 2).max(1024);
        self.slots.clear();
        self.slots.resize(new_cap, HashSlot::default());
        self.mask = new_cap - 1;
        self.gen = 1;
        let gen_hi = 1u32 << 16;
        let mask = self.mask;
        for (i, &[a, b]) in rules.iter().enumerate() {
            if ((a | b) as u32) & MARK != 0 {
                continue;
            }
            let h = Self::hash_pair(a, b);
            let want = gen_hi | ((h >> 48) as u32);
            let mut idx = (h as usize) & mask;
            while (self.slots[idx].gen_tag & 0xFFFF_0000) == gen_hi {
                idx = (idx + 1) & mask;
            }
            self.slots[idx] = HashSlot {
                gen_tag: want,
                val: i as u32,
            };
        }
    }
}

/// 8-byte open-addressed interner for unmarked short arena words (`2..=16` bytes).
#[derive(Default)]
struct ArenaInterner {
    slots: Vec<HashSlot>,
    mask: usize,
    gen: u16,
    count: usize,
    inserted: Vec<u32>,
    probes: u64,
    hits: u64,
    misses: u64,
}

impl ArenaInterner {
    fn reset(&mut self, expected_cap: usize) {
        let want = expected_cap.next_power_of_two().max(1024);
        if self.slots.len() < want {
            self.slots.clear();
            self.slots.resize(want, HashSlot::default());
            self.mask = want - 1;
            self.gen = 1;
        } else {
            self.mask = self.slots.len() - 1;
            self.gen = self.gen.wrapping_add(1);
            if self.gen == 0 {
                self.slots.fill(HashSlot::default());
                self.gen = 1;
            }
        }
        self.count = 0;
        self.inserted.clear();
        self.probes = 0;
        self.hits = 0;
        self.misses = 0;
    }

    #[inline(always)]
    fn hash_small(len: usize, bytes: &[u8; 16]) -> u64 {
        let lo = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let mut h = lo.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ hi.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (len as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 30;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }

    #[inline(always)]
    fn intern<const STATS: bool>(
        &mut self,
        len: usize,
        bytes: &[u8; 16],
        arena: &mut [u8],
        arena_len: &mut usize,
    ) -> (u32, bool) {
        if self.count * 2 >= self.slots.len() {
            self.grow(&arena[..*arena_len]);
        }
        let h = Self::hash_small(len, bytes);
        let gen_hi = (self.gen as u32) << 16;
        let want = gen_hi | ((h >> 48) as u32);
        let len_bits = ((len as u32 - 1) & 0xF) << 28;
        let mask = self.mask;
        let mut idx = (h as usize) & mask;
        loop {
            if STATS {
                self.probes += 1;
            }
            let slot = self.slots[idx];
            if (slot.gen_tag & 0xFFFF_0000) != gen_hi {
                let off = *arena_len as u32;
                arena[*arena_len..*arena_len + 16].copy_from_slice(bytes);
                *arena_len += len;
                let packed = len_bits | off;
                self.slots[idx] = HashSlot {
                    gen_tag: want,
                    val: packed,
                };
                self.inserted.push(packed);
                self.count += 1;
                if STATS {
                    self.misses += 1;
                }
                return (off, false);
            }
            if slot.gen_tag == want && (slot.val & 0xF000_0000) == len_bits {
                let off = (slot.val & 0x0FFF_FFFF) as usize;
                if arena[off..off + len] == bytes[..len] {
                    if STATS {
                        self.hits += 1;
                    }
                    return (off as u32, true);
                }
            }
            idx = (idx + 1) & mask;
        }
    }

    #[cold]
    fn grow(&mut self, arena: &[u8]) {
        let new_cap = (self.slots.len() * 2).max(1024);
        self.slots.clear();
        self.slots.resize(new_cap, HashSlot::default());
        self.mask = new_cap - 1;
        self.gen = 1;
        let gen_hi = 1u32 << 16;
        let mask = self.mask;
        for &packed in &self.inserted {
            let len = ((packed >> 28) as usize) + 1;
            let off = (packed & 0x0FFF_FFFF) as usize;
            let mut buf = [0u8; 16];
            buf[..len].copy_from_slice(&arena[off..off + len]);
            let h = Self::hash_small(len, &buf);
            let want = gen_hi | ((h >> 48) as u32);
            let mut idx = (h as usize) & mask;
            while (self.slots[idx].gen_tag & 0xFFFF_0000) == gen_hi {
                idx = (idx + 1) & mask;
            }
            self.slots[idx] = HashSlot {
                gen_tag: want,
                val: packed,
            };
        }
    }
}

/// Statistics collected during `induce` and `write` (when `STATS = true`).
#[derive(Clone, Copy, Debug, Default)]
pub struct RunStats {
    pub cells: u64,
    pub small_joins: u64,
    pub rule_joins_unmarked: u64,
    pub rule_joins_marked: u64,
    pub rules_stored: u64,
    pub arena_bytes: u64,
    pub arena_probes: u64,
    pub arena_hits: u64,
    pub rule_probes: u64,
    pub rule_hits: u64,
    pub reg_hits: u64,
    pub full_period: bool,
    pub live_rules: u64,
    pub arena_writes: u64,
    pub arena_write_bytes: u64,
    pub commands: u64,
    pub copy_bytes: u64,
}

/// Additional statistics for the 01:52Z optional no-threshold one-probe bigram-hash greedy arm.
#[derive(Clone, Copy, Debug, Default)]
pub struct BigramStats {
    pub tokens: u64,
    pub first_occ_copies: u64,
    pub coalesced_events: u64,
    pub greedy_events: u64,
    pub greedy_probes: u64,
    pub greedy_hits: u64,
    pub greedy_copy_bytes: u64,
}

/// Structural origin diagnostics for duplicate canonical rules (audit mode only).
#[derive(Clone, Copy, Debug, Default)]
pub struct OriginStats {
    pub total_rule_joins_unmarked: u64,
    pub unique_canonical_rules: u64,
    pub duplicate_rule_joins: u64,
    pub distinct_spelled_strings: u64,
    pub dup_left_was_hit: u64,
    pub dup_right_was_hit: u64,
    pub dup_both_were_hits: u64,
    pub dup_neither_was_hit: u64,
    pub dup_dist_le_4: u64,
    pub dup_dist_le_64: u64,
    pub dup_dist_le_1024: u64,
    pub dup_dist_gt_1024: u64,
    pub dup_same_aw_as_prev_step: u64,
    pub dup_same_bw_as_prev_step: u64,
}

pub struct CellsHarness {
    tops: Vec<TopSlot>,
    bots: Vec<BotSlot>,
    arena: Vec<u8>,
    arena_len: usize,
    rules: Vec<[u64; 2]>,
    rules_len: usize,
    pos: Vec<u32>,
    seen: Vec<u64>,
    cmds: Vec<(u64, u32)>,
    rule_interner: RuleInterner,
    arena_interner: ArenaInterner,
    bw_tab: [BwEntry; BW_TAB_LEN],
    bw_gen: u32,
    letters: usize,
    // Scratch for bigram greedy arm (reused across blocks).
    tok_id: Vec<u32>,
    tok_len: Vec<u32>,
    tok_off: Vec<u32>,
    tok_first: Vec<u32>,
    tok_word: Vec<u64>,
    bigram_tab: Vec<HashSlot>,
    bigram_gen: u16,
    dfs_stack: Vec<u64>,
}

impl Default for CellsHarness {
    fn default() -> Self {
        Self {
            tops: Vec::new(),
            bots: Vec::new(),
            arena: Vec::new(),
            arena_len: 0,
            rules: Vec::new(),
            rules_len: 0,
            pos: Vec::new(),
            seen: Vec::new(),
            cmds: Vec::new(),
            rule_interner: RuleInterner::default(),
            arena_interner: ArenaInterner::default(),
            bw_tab: [BwEntry::default(); BW_TAB_LEN],
            bw_gen: 1,
            letters: 0,
            tok_id: Vec::new(),
            tok_len: Vec::new(),
            tok_off: Vec::new(),
            tok_first: Vec::new(),
            tok_word: Vec::new(),
            bigram_tab: Vec::new(),
            bigram_gen: 1,
            dfs_stack: Vec::new(),
        }
    }
}

#[inline(always)]
fn hash_aw(aw: u64) -> usize {
    let h = aw.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h >> 55) ^ (h >> 32)) as usize & BW_TAB_MASK
}

#[inline(always)]
fn copy16_in_arena(arena: &mut [u8], dst: usize, src: usize) {
    let tmp: [u8; 16] = arena[src..src + 16].try_into().unwrap();
    arena[dst..dst + 16].copy_from_slice(&tmp);
}

impl CellsHarness {
    pub fn eager_budget(n: usize) -> usize {
        n / 25 * 4 + n % 25 * 4 / 25
    }

    pub fn lazy_budget(n: usize) -> usize {
        n / 25 * 8 + n % 25 * 8 / 25
    }

    pub fn eager_admits(recs: &[u16], n: usize) -> bool {
        recs.len() * 10 < n && recs.len() * 64 >= n
    }

    pub fn lazy_admits(recs: &[u16], n: usize) -> bool {
        recs.len() * 20 < n * 3 && recs.len() * 64 >= n
    }

    /// Exact port of `src/cells.rs::Kernel::slots`.
    #[inline(never)]
    pub fn slots(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << 24 || p as usize >= n || budget > n || recs.len() > n {
            return Err(Refusal::Invalid);
        }
        if !forced && recs.len() * 10 >= n {
            return Err(Refusal::Density);
        }
        if !forced && recs.len() * 64 < n {
            return Err(Refusal::Sparse);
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
        cnt[cz + 1] += u32::from(off > 0) + u32::from(total - off > 1);
        let letters: usize = cnt.iter().map(|&v| v as usize).sum();
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        self.letters = letters;
        self.tops.resize(letters, TopSlot::default());
        self.bots.resize(letters, BotSlot::default());
        let arena_need = 256 + 16 + 16 * budget + 32;
        if self.arena.len() < arena_need {
            self.arena.resize(arena_need, 0);
            for b in 0..=255u8 {
                self.arena[b as usize] = b;
            }
        }
        self.arena_len = 256 + 16;
        if self.rules.len() < budget + 1 {
            self.rules.resize(budget + 1, [0, 0]);
        }
        self.rules_len = 0;

        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut t = 0usize;
        let nrec = recs.len();
        let mut i = 0usize;
        while i < nrec {
            if i == ia {
                if off > 0 {
                    let k = cnt[cz] as usize;
                    cnt[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1) as u32,
                        rem: off,
                        word: 1 | ((cz as u64) << 32),
                        other: k as u32,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1) as u32,
                        top: t as u32,
                    };
                    t += 1;
                }
                {
                    let k = cnt[cz] as usize;
                    cnt[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1) as u32,
                        rem: 1,
                        word: (1 | MARK) as u64 | ((cz as u64) << 32),
                        other: k as u32,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1) as u32,
                        top: t as u32,
                    };
                    t += 1;
                }
                if total - off > 1 {
                    let k = cnt[cz] as usize;
                    cnt[cz] += 1;
                    self.tops[t] = TopSlot {
                        prev: t.saturating_sub(1) as u32,
                        rem: total - off - 1,
                        word: 1 | ((cz as u64) << 32),
                        other: k as u32,
                    };
                    self.bots[k] = BotSlot {
                        prev: k.saturating_sub(1) as u32,
                        top: t as u32,
                    };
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
            let k = cnt[c] as usize;
            cnt[c] += 1;
            self.tops[t] = TopSlot {
                prev: t.saturating_sub(1) as u32,
                rem: lam,
                word: 1 | ((c as u64) << 32),
                other: k as u32,
            };
            self.bots[k] = BotSlot {
                prev: k.saturating_sub(1) as u32,
                top: t as u32,
            };
            t += 1;
        }
        debug_assert_eq!(t, letters);
        Ok(())
    }

    /// W16 Cells induction, parameterized by `MODE`:
    /// - 0: Base (unchanged)
    /// - 1: InternRules (global rule-only `(aw, bw)`)
    /// - 2: InternFull (global arena `(len, bytes)` + global rule `(aw, bw)`)
    /// - 3: InternPrev1 (register-only consecutive `(aw, bw)` dedup, 0 tables)
    /// - 4: InternBwLocal (register fast-path + deferred 512-slot L1D direct-mapped `bw`-local
    ///   pure-`(aw, bw)` interner for BOTH `<= 16` and `> 16` unmarked joins)
    #[inline(never)]
    pub fn induce<const MODE: u8, const STATS: bool>(
        &mut self,
        budget: usize,
        stats: &mut RunStats,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        if rr == 0 {
            return Err(Refusal::Invalid);
        }
        if MODE == 1 || MODE == 2 {
            self.rule_interner.reset(rr.next_power_of_two());
        }
        if MODE == 2 {
            self.arena_interner.reset((rr * 2).next_power_of_two());
        }
        let mut top = self.arena_len;
        let mut nr = self.rules_len;
        let mut prev_aw = u64::MAX;
        let mut prev_bw = u64::MAX;
        let mut prev_word = 0u32;
        let mut bw_tab_active = false;
        let mut bw_gen = self.bw_gen;

        let mut cells = 0usize;
        let (mut sa, mut sb) = (rr - 1, rr - 1);
        let (mut na, mut nb): (usize, usize);
        let (mut ra, mut rb): (u64, u64);
        let (mut aw, mut bw): (u64, u64);
        let (mut bs, mut ts): (usize, usize);
        let (mut fa, mut fb): (usize, usize);

        'fresh: loop {
            let ta = self.tops[sa];
            na = ta.prev as usize;
            ra = ta.rem as u64;
            aw = ta.word;
            bs = ta.other as usize;
            let bot = self.bots[sb];
            nb = bot.prev as usize;
            ts = bot.top as usize;
            let tb = self.tops[ts];
            rb = tb.rem as u64;
            bw = tb.word;
            (fa, fb) = (sa, sb);

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_len = top;
                    self.rules_len = nr;
                    self.bw_gen = bw_gen;
                    if STATS {
                        stats.cells = cells as u64;
                        stats.rules_stored = nr as u64;
                        stats.arena_bytes = (top - 16) as u64;
                        if MODE == 1 || MODE == 2 {
                            stats.rule_probes = self.rule_interner.probes;
                            stats.rule_hits = self.rule_interner.hits;
                        }
                        if MODE == 2 {
                            stats.arena_probes = self.arena_interner.probes;
                            stats.arena_hits = self.arena_interner.hits;
                        }
                    }
                    return Ok(((aw >> 32) as u32, aw as u32, cells));
                }
                (sa, sb) = (na, nb);
                continue 'fresh;
            }

            loop {
                if cells == budget {
                    self.arena_len = top;
                    self.rules_len = nr;
                    self.bw_gen = bw_gen;
                    return Err(Refusal::Budget);
                }
                cells += 1;
                let (la, lb) = (aw & M, bw & M);
                let len = la + lb;
                let small = len <= SMALL as u64;
                let word: u32 = if MODE == 3 {
                    if (len as u32 & MARK) == 0 && bw == prev_bw && aw == prev_aw {
                        if STATS {
                            stats.reg_hits += 1;
                            if small {
                                stats.small_joins += 1;
                                stats.arena_hits += 1;
                            } else {
                                stats.rule_joins_unmarked += 1;
                                stats.rule_hits += 1;
                            }
                        }
                        prev_word
                    } else {
                        let w = if small {
                            if STATS {
                                stats.small_joins += 1;
                            }
                            let off = top as u32;
                            copy16_in_arena(&mut self.arena, top, (aw >> 32) as usize);
                            copy16_in_arena(
                                &mut self.arena,
                                top + la.min(16) as usize,
                                (bw >> 32) as usize,
                            );
                            top += len as usize;
                            off
                        } else {
                            if STATS {
                                if (len as u32 & MARK) != 0 {
                                    stats.rule_joins_marked += 1;
                                } else {
                                    stats.rule_joins_unmarked += 1;
                                }
                            }
                            let id = nr as u32;
                            self.rules[nr] = [aw, bw];
                            nr += 1;
                            RULE_BIT | id
                        };
                        if (len as u32 & MARK) == 0 {
                            prev_aw = aw;
                            prev_bw = bw;
                            prev_word = w;
                        }
                        w
                    }
                } else if MODE == 4 {
                    if (len as u32 & MARK) != 0 {
                        if STATS {
                            stats.rule_joins_marked += 1;
                        }
                        let id = nr as u32;
                        self.rules[nr] = [aw, bw];
                        nr += 1;
                        RULE_BIT | id
                    } else if bw == prev_bw {
                        if aw == prev_aw {
                            if STATS {
                                stats.reg_hits += 1;
                                if small {
                                    stats.small_joins += 1;
                                    stats.arena_hits += 1;
                                } else {
                                    stats.rule_joins_unmarked += 1;
                                    stats.rule_hits += 1;
                                }
                            }
                            prev_word
                        } else {
                            if !bw_tab_active {
                                bw_gen = bw_gen.wrapping_add(1);
                                if bw_gen == 0 {
                                    self.bw_tab.fill(BwEntry::default());
                                    bw_gen = 1;
                                }
                                let pslot = hash_aw(prev_aw);
                                self.bw_tab[pslot] = BwEntry {
                                    aw: prev_aw,
                                    word: prev_word,
                                    gen: bw_gen,
                                };
                                bw_tab_active = true;
                            }
                            let slot_idx = hash_aw(aw);
                            let entry = self.bw_tab[slot_idx];
                            if STATS {
                                if small {
                                    stats.small_joins += 1;
                                    stats.arena_probes += 1;
                                } else {
                                    stats.rule_joins_unmarked += 1;
                                    stats.rule_probes += 1;
                                }
                            }
                            let w = if entry.gen == bw_gen && entry.aw == aw {
                                if STATS {
                                    if small {
                                        stats.arena_hits += 1;
                                    } else {
                                        stats.rule_hits += 1;
                                    }
                                }
                                entry.word
                            } else {
                                let new_w = if small {
                                    let off = top as u32;
                                    copy16_in_arena(&mut self.arena, top, (aw >> 32) as usize);
                                    copy16_in_arena(
                                        &mut self.arena,
                                        top + la.min(16) as usize,
                                        (bw >> 32) as usize,
                                    );
                                    top += len as usize;
                                    off
                                } else {
                                    let id = nr as u32;
                                    self.rules[nr] = [aw, bw];
                                    nr += 1;
                                    RULE_BIT | id
                                };
                                self.bw_tab[slot_idx] = BwEntry {
                                    aw,
                                    word: new_w,
                                    gen: bw_gen,
                                };
                                new_w
                            };
                            prev_aw = aw;
                            prev_word = w;
                            w
                        }
                    } else {
                        let new_w = if small {
                            if STATS {
                                stats.small_joins += 1;
                            }
                            let off = top as u32;
                            copy16_in_arena(&mut self.arena, top, (aw >> 32) as usize);
                            copy16_in_arena(
                                &mut self.arena,
                                top + la.min(16) as usize,
                                (bw >> 32) as usize,
                            );
                            top += len as usize;
                            off
                        } else {
                            if STATS {
                                stats.rule_joins_unmarked += 1;
                            }
                            let id = nr as u32;
                            self.rules[nr] = [aw, bw];
                            nr += 1;
                            RULE_BIT | id
                        };
                        prev_aw = aw;
                        prev_bw = bw;
                        prev_word = new_w;
                        bw_tab_active = false;
                        new_w
                    }
                } else if small {
                    if STATS {
                        stats.small_joins += 1;
                    }
                    if MODE == 2 {
                        let ao = (aw >> 32) as usize;
                        let bo = (bw >> 32) as usize;
                        let la_u = la as usize;
                        let lb_u = lb as usize;
                        let mut tmp = [0u8; 16];
                        tmp[..la_u].copy_from_slice(&self.arena[ao..ao + la_u]);
                        tmp[la_u..la_u + lb_u].copy_from_slice(&self.arena[bo..bo + lb_u]);
                        let (off, _hit) = self.arena_interner.intern::<STATS>(
                            la_u + lb_u,
                            &tmp,
                            &mut self.arena,
                            &mut top,
                        );
                        off
                    } else {
                        let off = top as u32;
                        copy16_in_arena(&mut self.arena, top, (aw >> 32) as usize);
                        copy16_in_arena(
                            &mut self.arena,
                            top + la.min(16) as usize,
                            (bw >> 32) as usize,
                        );
                        top += len as usize;
                        off
                    }
                } else if (MODE == 1 || MODE == 2) && (len as u32 & MARK) == 0 {
                    if STATS {
                        stats.rule_joins_unmarked += 1;
                    }
                    let (id, _hit) =
                        self.rule_interner
                            .intern::<STATS>(aw, bw, &mut self.rules, &mut nr);
                    RULE_BIT | id
                } else {
                    if STATS {
                        if (len as u32 & MARK) != 0 {
                            stats.rule_joins_marked += 1;
                        } else {
                            stats.rule_joins_unmarked += 1;
                        }
                    }
                    let id = nr as u32;
                    self.rules[nr] = [aw, bw];
                    nr += 1;
                    RULE_BIT | id
                };

                let cw = len | ((word as u64) << 32);
                if ra == rb {
                    self.tops[ts].rem = ra as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    self.bots[bs].top = ts as u32;
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts].rem = rb as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    self.bots[fb].prev = self.bots[bs].prev;
                    self.bots[bs] = BotSlot {
                        prev: fb as u32,
                        top: ts as u32,
                    };
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    let bot = self.bots[s];
                    nb = bot.prev as usize;
                    ts = bot.top as usize;
                    let tb = self.tops[ts];
                    rb = tb.rem as u64;
                    bw = tb.word;
                } else {
                    self.bots[bs].top = ts as u32;
                    self.tops[fa].prev = self.tops[ts].prev;
                    self.tops[ts].prev = fa as u32;
                    self.tops[ts].rem = ra as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s];
                    na = ta.prev as usize;
                    ra = ta.rem as u64;
                    aw = ta.word;
                    bs = ta.other as usize;
                }
            }
        }
    }

    /// Audit-only full-canonical induction that records the structural origin of duplicate rules
    /// AND checks whether distinct canonical `(aw, bw)` rules ever spell identical byte strings.
    pub fn audit_origin(&mut self, budget: usize) -> Result<(u32, u32, OriginStats), Refusal> {
        use std::collections::{HashMap, HashSet};
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        if rr == 0 {
            return Err(Refusal::Invalid);
        }
        self.rule_interner.reset(rr.next_power_of_two());
        self.arena_interner.reset((rr * 2).next_power_of_two());

        let mut top = self.arena_len;
        let mut nr = self.rules_len;
        let mut word_was_hit: HashMap<u64, bool> = HashMap::new();
        let mut rule_birth_step: Vec<usize> = Vec::new();
        let mut orig = OriginStats::default();
        let mut prev_aw = u64::MAX;
        let mut prev_bw = u64::MAX;

        let mut cells = 0usize;
        let (mut sa, mut sb) = (rr - 1, rr - 1);
        let (mut na, mut nb): (usize, usize);
        let (mut ra, mut rb): (u64, u64);
        let (mut aw, mut bw): (u64, u64);
        let (mut bs, mut ts): (usize, usize);
        let (mut fa, mut fb): (usize, usize);

        let (root_w, root_l) = 'fresh: loop {
            let ta = self.tops[sa];
            na = ta.prev as usize;
            ra = ta.rem as u64;
            aw = ta.word;
            bs = ta.other as usize;
            let bot = self.bots[sb];
            nb = bot.prev as usize;
            ts = bot.top as usize;
            let tb = self.tops[ts];
            rb = tb.rem as u64;
            bw = tb.word;
            (fa, fb) = (sa, sb);

            if bs == sb {
                if (aw as u32) & MARK != 0 {
                    self.arena_len = top;
                    self.rules_len = nr;
                    break 'fresh ((aw >> 32) as u32, aw as u32);
                }
                (sa, sb) = (na, nb);
                continue 'fresh;
            }

            loop {
                if cells == budget {
                    self.arena_len = top;
                    self.rules_len = nr;
                    return Err(Refusal::Budget);
                }
                cells += 1;
                let (la, lb) = (aw & M, bw & M);
                let len = la + lb;
                let small = len <= SMALL as u64;
                let (word, hit) = if small {
                    let ao = (aw >> 32) as usize;
                    let bo = (bw >> 32) as usize;
                    let la_u = la as usize;
                    let lb_u = lb as usize;
                    let mut tmp = [0u8; 16];
                    tmp[..la_u].copy_from_slice(&self.arena[ao..ao + la_u]);
                    tmp[la_u..la_u + lb_u].copy_from_slice(&self.arena[bo..bo + lb_u]);
                    self.arena_interner
                        .intern::<true>(la_u + lb_u, &tmp, &mut self.arena, &mut top)
                } else if (len as u32 & MARK) == 0 {
                    orig.total_rule_joins_unmarked += 1;
                    let (id, hit) =
                        self.rule_interner
                            .intern::<true>(aw, bw, &mut self.rules, &mut nr);
                    if !hit {
                        orig.unique_canonical_rules += 1;
                        debug_assert_eq!(id as usize, rule_birth_step.len());
                        rule_birth_step.push(cells);
                    } else {
                        orig.duplicate_rule_joins += 1;
                        let lh = word_was_hit.get(&aw).copied().unwrap_or(false);
                        let rh = word_was_hit.get(&bw).copied().unwrap_or(false);
                        if lh {
                            orig.dup_left_was_hit += 1;
                        }
                        if rh {
                            orig.dup_right_was_hit += 1;
                        }
                        if lh && rh {
                            orig.dup_both_were_hits += 1;
                        }
                        if !lh && !rh {
                            orig.dup_neither_was_hit += 1;
                        }
                        let dist = cells - rule_birth_step[id as usize];
                        if dist <= 4 {
                            orig.dup_dist_le_4 += 1;
                        } else if dist <= 64 {
                            orig.dup_dist_le_64 += 1;
                        } else if dist <= 1024 {
                            orig.dup_dist_le_1024 += 1;
                        } else {
                            orig.dup_dist_gt_1024 += 1;
                        }
                        if aw == prev_aw {
                            orig.dup_same_aw_as_prev_step += 1;
                        }
                        if bw == prev_bw {
                            orig.dup_same_bw_as_prev_step += 1;
                        }
                    }
                    (RULE_BIT | id, hit)
                } else {
                    let id = nr as u32;
                    self.rules[nr] = [aw, bw];
                    nr += 1;
                    rule_birth_step.push(cells);
                    (RULE_BIT | id, false)
                };

                prev_aw = aw;
                prev_bw = bw;
                let cw = len | ((word as u64) << 32);
                word_was_hit.insert(cw, hit);

                if ra == rb {
                    self.tops[ts].rem = ra as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    self.bots[bs].top = ts as u32;
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                } else if ra > rb {
                    self.tops[ts].rem = rb as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    self.bots[fb].prev = self.bots[bs].prev;
                    self.bots[bs] = BotSlot {
                        prev: fb as u32,
                        top: ts as u32,
                    };
                    bs = fb;
                    ra -= rb;
                    let s = nb;
                    fb = s;
                    let bot = self.bots[s];
                    nb = bot.prev as usize;
                    ts = bot.top as usize;
                    let tb = self.tops[ts];
                    rb = tb.rem as u64;
                    bw = tb.word;
                } else {
                    self.bots[bs].top = ts as u32;
                    self.tops[fa].prev = self.tops[ts].prev;
                    self.tops[ts].prev = fa as u32;
                    self.tops[ts].rem = ra as u32;
                    self.tops[ts].word = cw;
                    self.tops[ts].other = bs as u32;
                    ts = fa;
                    rb -= ra;
                    let s = na;
                    fa = s;
                    let ta = self.tops[s];
                    na = ta.prev as usize;
                    ra = ta.rem as u64;
                    aw = ta.word;
                    bs = ta.other as usize;
                }
            }
        };

        let mut h1 = vec![0u64; nr];
        let mut h2 = vec![0u64; nr];
        const B1: u64 = 0x1000_0000_01B3;
        const B2: u64 = 0x9E37_79B9_7F4A_7C15;
        let max_len = (root_l & !MARK) as usize;
        let mut pow1 = vec![1u64; max_len + 1];
        let mut pow2 = vec![1u64; max_len + 1];
        for i in 1..=max_len {
            pow1[i] = pow1[i - 1].wrapping_mul(B1);
            pow2[i] = pow2[i - 1].wrapping_mul(B2);
        }
        let hash_word = |w: u64, h1: &[u64], h2: &[u64], arena: &[u8]| -> (u64, u64, usize) {
            let l = (w as u32 & !MARK) as usize;
            let hi = (w >> 32) as u32;
            if hi & RULE_BIT == 0 {
                let off = hi as usize;
                let mut x1 = 0u64;
                let mut x2 = 0u64;
                for &b in &arena[off..off + l] {
                    x1 = x1.wrapping_mul(B1).wrapping_add(b as u64 + 1);
                    x2 = x2.wrapping_mul(B2).wrapping_add(b as u64 + 7);
                }
                (x1, x2, l)
            } else {
                let id = (hi & !RULE_BIT) as usize;
                (h1[id], h2[id], l)
            }
        };
        let mut seen_strings: HashSet<(u32, u64, u64)> = HashSet::new();
        for i in 0..nr {
            let [a, b] = self.rules[i];
            let (a1, a2, la) = hash_word(a, &h1, &h2, &self.arena);
            let (b1, b2, lb) = hash_word(b, &h1, &h2, &self.arena);
            let l = la + lb;
            let c1 = a1.wrapping_mul(pow1[lb]).wrapping_add(b1);
            let c2 = a2.wrapping_mul(pow2[lb]).wrapping_add(b2);
            h1[i] = c1;
            h2[i] = c2;
            if ((a | b) as u32 & MARK) == 0 {
                seen_strings.insert((l as u32, c1, c2));
            }
        }
        orig.distinct_spelled_strings = seen_strings.len() as u64;
        Ok((root_w, root_l, orig))
    }

    /// Unchanged one-scan writer (`src/cells_owned.rs::write_owned`) for `Mode 0 (base)`.
    /// Returns `(scan_ns, copy_ns)`.
    #[inline(never)]
    pub fn write_owned_base<const STATS: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        stats: &mut RunStats,
    ) -> (u64, u64) {
        let p = (len & !MARK) as usize;
        let nr = self.rules_len;
        if p != n || nr == 0 || word != (RULE_BIT | (nr as u32 - 1)) {
            if STATS {
                stats.full_period = false;
            }
            let t0 = std::time::Instant::now();
            self.write_cells_fallback(word, len, n, out);
            return (t0.elapsed().as_nanos() as u64, 0);
        }
        if STATS {
            stats.full_period = true;
        }
        let t0 = std::time::Instant::now();
        out.resize(n, 0);
        self.pos.clear();
        self.pos.resize(nr, NIL);
        let start = self.find_start(word, p);
        self.pos[nr - 1] = ((p - start) % p) as u32;

        let p32 = p as u32;
        let mut tail = nr;
        let (mut na, mut nb) = (u64::MAX, u64::MAX);
        for j in (0..nr).rev() {
            let [a, b] = self.rules[j];
            let q = self.pos[j];
            if q < p32 {
                if STATS {
                    stats.live_rules += 1;
                }
                let mut right = q + (a as u32 & !MARK);
                if right >= p32 {
                    right -= p32;
                }
                for (w, later, d) in [(a, na, q), (b, nb, right)] {
                    let hi = (w >> 32) as u32;
                    if hi & RULE_BIT == 0 {
                        let l = (w as u32 & !MARK) as usize;
                        let off = hi as usize;
                        let du = d as usize;
                        out[du..du + l].copy_from_slice(&self.arena[off..off + l]);
                        if STATS {
                            stats.arena_writes += 1;
                            stats.arena_write_bytes += l as u64;
                        }
                    } else if w == later {
                        if tail > j {
                            tail -= 1;
                            self.rules[tail] = [w, d as u64];
                        }
                    } else {
                        self.pos[(hi & !RULE_BIT) as usize] = d;
                    }
                }
            }
            (na, nb) = (a, b);
        }
        let t1 = std::time::Instant::now();
        if STATS {
            stats.commands = (nr - tail) as u64;
        }
        for i in tail..nr {
            let [w, d64] = self.rules[i];
            let idx = (((w >> 32) as u32) & !RULE_BIT) as usize;
            let f = self.pos[idx] as usize;
            let l = w as u32 as usize;
            let d = d64 as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                out.copy_within(f..f + l, d);
                if STATS {
                    stats.copy_bytes += l as u64;
                }
            }
        }
        let t2 = std::time::Instant::now();
        ((t1 - t0).as_nanos() as u64, (t2 - t1).as_nanos() as u64)
    }

    /// Canonical one-scan writer (direct `pos[idx] == NIL` version, used for `intern_rules`/`intern_full` baseline comparison).
    #[inline(never)]
    pub fn write_owned_canon<const STATS: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        stats: &mut RunStats,
    ) -> (u64, u64) {
        let p = (len & !MARK) as usize;
        let nr = self.rules_len;
        if p != n || nr == 0 || word != (RULE_BIT | (nr as u32 - 1)) {
            if STATS {
                stats.full_period = false;
            }
            let t0 = std::time::Instant::now();
            self.write_cells_fallback(word, len, n, out);
            return (t0.elapsed().as_nanos() as u64, 0);
        }
        if STATS {
            stats.full_period = true;
        }
        let t0 = std::time::Instant::now();
        out.resize(n, 0);
        self.pos.clear();
        self.pos.resize(nr, NIL);
        self.cmds.clear();
        let start = self.find_start(word, p);
        self.pos[nr - 1] = ((p - start) % p) as u32;

        let p32 = p as u32;
        for j in (0..nr).rev() {
            let q = self.pos[j];
            if q < p32 {
                if STATS {
                    stats.live_rules += 1;
                }
                let [a, b] = self.rules[j];
                let mut right = q + (a as u32 & !MARK);
                if right >= p32 {
                    right -= p32;
                }
                for (w, d) in [(a, q), (b, right)] {
                    let hi = (w >> 32) as u32;
                    if hi & RULE_BIT == 0 {
                        let l = (w as u32 & !MARK) as usize;
                        let off = hi as usize;
                        let du = d as usize;
                        out[du..du + l].copy_from_slice(&self.arena[off..off + l]);
                        if STATS {
                            stats.arena_writes += 1;
                            stats.arena_write_bytes += l as u64;
                        }
                    } else {
                        let idx = (hi & !RULE_BIT) as usize;
                        if self.pos[idx] == NIL {
                            self.pos[idx] = d;
                        } else {
                            self.cmds.push((w, d));
                        }
                    }
                }
            }
        }
        let t1 = std::time::Instant::now();
        if STATS {
            stats.commands = self.cmds.len() as u64;
        }
        for &(w, d32) in self.cmds.iter().rev() {
            let idx = (((w >> 32) as u32) & !RULE_BIT) as usize;
            let f = self.pos[idx] as usize;
            let l = w as u32 as usize;
            let d = d32 as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                out.copy_within(f..f + l, d);
                if STATS {
                    stats.copy_bytes += l as u64;
                }
            }
        }
        let t2 = std::time::Instant::now();
        ((t1 - t0).as_nanos() as u64, (t2 - t1).as_nanos() as u64)
    }

    /// L1D 1-bit `seen`-bitset canonical one-scan writer:
    /// - Zeroes only `(nr + 63)/64` u64s (~2.7 KiB, 48x smaller than `pos.fill(NIL)`).
    /// - Checks `seen` bitset (L1D resident) instead of reading `pos[idx]` (L2) on every child!
    /// - Store-only on `pos[idx]` during scan (never reads `pos[child]`!).
    #[inline(never)]
    pub fn write_owned_canon_bitset<const STATS: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        stats: &mut RunStats,
    ) -> (u64, u64) {
        let p = (len & !MARK) as usize;
        let nr = self.rules_len;
        if p != n || nr == 0 || word != (RULE_BIT | (nr as u32 - 1)) {
            if STATS {
                stats.full_period = false;
            }
            let t0 = std::time::Instant::now();
            self.write_cells_fallback(word, len, n, out);
            return (t0.elapsed().as_nanos() as u64, 0);
        }
        if STATS {
            stats.full_period = true;
        }
        let t0 = std::time::Instant::now();
        out.resize(n, 0);
        if self.pos.len() < nr {
            self.pos.resize(nr, 0);
        }
        let words = nr.div_ceil(64);
        self.seen.clear();
        self.seen.resize(words, 0);
        self.cmds.clear();

        let start = self.find_start(word, p);
        let root = nr - 1;
        self.pos[root] = ((p - start) % p) as u32;
        self.seen[root >> 6] |= 1u64 << (root & 63);

        let p32 = p as u32;
        for j in (0..nr).rev() {
            if (self.seen[j >> 6] >> (j & 63)) & 1 == 0 {
                continue;
            }
            let q = self.pos[j];
            if q < p32 {
                if STATS {
                    stats.live_rules += 1;
                }
                let [a, b] = self.rules[j];
                let mut right = q + (a as u32 & !MARK);
                if right >= p32 {
                    right -= p32;
                }
                for (w, d) in [(a, q), (b, right)] {
                    let hi = (w >> 32) as u32;
                    if hi & RULE_BIT == 0 {
                        let l = (w as u32 & !MARK) as usize;
                        let off = hi as usize;
                        let du = d as usize;
                        out[du..du + l].copy_from_slice(&self.arena[off..off + l]);
                        if STATS {
                            stats.arena_writes += 1;
                            stats.arena_write_bytes += l as u64;
                        }
                    } else {
                        let idx = (hi & !RULE_BIT) as usize;
                        let bit = 1u64 << (idx & 63);
                        let word_ref = &mut self.seen[idx >> 6];
                        if (*word_ref & bit) == 0 {
                            *word_ref |= bit;
                            self.pos[idx] = d;
                        } else {
                            self.cmds.push((w, d));
                        }
                    }
                }
            }
        }
        let t1 = std::time::Instant::now();
        if STATS {
            stats.commands = self.cmds.len() as u64;
        }
        for &(w, d32) in self.cmds.iter().rev() {
            let idx = (((w >> 32) as u32) & !RULE_BIT) as usize;
            let f = self.pos[idx] as usize;
            let l = w as u32 as usize;
            let d = d32 as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                out.copy_within(f..f + l, d);
                if STATS {
                    stats.copy_bytes += l as u64;
                }
            }
        }
        let t2 = std::time::Instant::now();
        ((t1 - t0).as_nanos() as u64, (t2 - t1).as_nanos() as u64)
    }

    /// 01:52Z amended optional arm: canonical first-occurrence token stream + no-threshold
    /// one-probe bigram-hash greedy.
    #[inline(never)]
    pub fn write_bigram_greedy<const STATS: bool>(
        &mut self,
        word: u32,
        len: u32,
        n: usize,
        out: &mut Vec<u8>,
        bstats: &mut BigramStats,
    ) -> (u64, u64) {
        let p = (len & !MARK) as usize;
        let nr = self.rules_len;
        if p != n || nr == 0 || word != (RULE_BIT | (nr as u32 - 1)) {
            let t0 = std::time::Instant::now();
            self.write_cells_fallback(word, len, n, out);
            return (t0.elapsed().as_nanos() as u64, 0);
        }
        let t0 = std::time::Instant::now();
        out.resize(n, 0);
        let mut post_mark: Vec<u64> = Vec::with_capacity(64);
        let mut pre_mark: Vec<u64> = Vec::with_capacity(64);
        let mut w = word;
        let mark_byte_w: u64;
        loop {
            if w & RULE_BIT == 0 {
                mark_byte_w = 1u64 | ((w as u64) << 32);
                break;
            }
            let [a, b] = self.rules[(w & !RULE_BIT) as usize];
            if (a as u32) & MARK != 0 {
                post_mark.push(b);
                w = (a >> 32) as u32;
            } else {
                pre_mark.push(a);
                w = (b >> 32) as u32;
            }
        }

        self.pos.clear();
        self.pos.resize(nr, NIL);
        self.tok_id.clear();
        self.tok_len.clear();
        self.tok_off.clear();
        self.tok_first.clear();
        self.tok_word.clear();
        self.dfs_stack.clear();

        self.dfs_stack.push(mark_byte_w);
        for &x in pre_mark.iter().rev() {
            self.dfs_stack.push(x);
        }
        for &x in post_mark.iter() {
            self.dfs_stack.push(x);
        }

        let mut cursor = 0u32;
        while let Some(cur) = self.dfs_stack.pop() {
            let hi = (cur >> 32) as u32;
            let l = (cur as u32) & !MARK;
            if hi & RULE_BIT == 0 {
                self.tok_id.push(hi);
                self.tok_len.push(l);
                self.tok_off.push(cursor);
                self.tok_first.push(NIL);
                self.tok_word.push(cur);
                cursor += l;
            } else {
                let idx = (hi & !RULE_BIT) as usize;
                let fp = self.pos[idx];
                if fp != NIL {
                    self.tok_id.push(hi);
                    self.tok_len.push(l);
                    self.tok_off.push(cursor);
                    self.tok_first.push(fp);
                    self.tok_word.push(cur);
                    cursor += l;
                    if STATS {
                        bstats.first_occ_copies += 1;
                    }
                } else {
                    self.pos[idx] = cursor;
                    let [a, b] = self.rules[idx];
                    self.dfs_stack.push(b);
                    self.dfs_stack.push(a);
                }
            }
        }
        debug_assert_eq!(cursor as usize, p);
        self.tok_off.push(cursor);
        let t1 = std::time::Instant::now();

        let nt = self.tok_id.len();
        if STATS {
            bstats.tokens = nt as u64;
            let mut ce = 0u64;
            let mut prev_disp: Option<u32> = None;
            for i in 0..nt {
                let fp = self.tok_first[i];
                let disp = if fp == NIL {
                    None
                } else {
                    Some(self.tok_off[i] - fp)
                };
                if i == 0 || disp.is_none() || disp != prev_disp {
                    ce += 1;
                }
                prev_disp = disp;
            }
            bstats.coalesced_events = ce;
        }

        let tab_cap = (nt * 2).next_power_of_two().max(1024);
        if self.bigram_tab.len() < tab_cap {
            self.bigram_tab.clear();
            self.bigram_tab.resize(tab_cap, HashSlot::default());
            self.bigram_gen = 1;
        } else {
            self.bigram_gen = self.bigram_gen.wrapping_add(1);
            if self.bigram_gen == 0 {
                self.bigram_tab.fill(HashSlot::default());
                self.bigram_gen = 1;
            }
        }
        let mask = self.bigram_tab.len() - 1;
        let gen_hi = (self.bigram_gen as u32) << 16;

        let hash_bg = |t0: u32, t1: u32| -> usize {
            let k = (t0 as u64) | ((t1 as u64) << 32);
            let h = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            ((h ^ (h >> 32)) as usize) & mask
        };

        let mut i = 0usize;
        while i < nt {
            let mut take = 0usize;
            let mut src_j = 0usize;
            if i + 1 < nt {
                let h = hash_bg(self.tok_id[i], self.tok_id[i + 1]);
                let slot = self.bigram_tab[h];
                if STATS {
                    bstats.greedy_probes += 1;
                }
                if (slot.gen_tag & 0xFFFF_0000) == gen_hi {
                    let j = slot.val as usize;
                    if j + 1 < i
                        && self.tok_id[j] == self.tok_id[i]
                        && self.tok_id[j + 1] == self.tok_id[i + 1]
                        && self.tok_off[j + 2] <= self.tok_off[i]
                    {
                        let mut m = 2usize;
                        let dst_start = self.tok_off[i];
                        while i + m < nt
                            && self.tok_id[j + m] == self.tok_id[i + m]
                            && self.tok_off[j + m + 1] <= dst_start
                        {
                            m += 1;
                        }
                        take = m;
                        src_j = j;
                    }
                }
            }
            if take >= 2 {
                let src_off = self.tok_off[src_j] as usize;
                let dst_off = self.tok_off[i] as usize;
                let copy_len = (self.tok_off[i + take] - self.tok_off[i]) as usize;
                out.copy_within(src_off..src_off + copy_len, dst_off);
                if STATS {
                    bstats.greedy_hits += 1;
                    bstats.greedy_events += 1;
                    bstats.greedy_copy_bytes += copy_len as u64;
                }
                for q in i..i + take - 1 {
                    let h = hash_bg(self.tok_id[q], self.tok_id[q + 1]);
                    self.bigram_tab[h] = HashSlot {
                        gen_tag: gen_hi,
                        val: q as u32,
                    };
                }
                i += take;
            } else {
                let fp = self.tok_first[i];
                let dst_off = self.tok_off[i] as usize;
                if fp == NIL {
                    let w = self.tok_word[i];
                    let off = (w >> 32) as usize;
                    let l = self.tok_len[i] as usize;
                    out[dst_off..dst_off + l].copy_from_slice(&self.arena[off..off + l]);
                    if i + 1 < nt {
                        let h = hash_bg(self.tok_id[i], self.tok_id[i + 1]);
                        self.bigram_tab[h] = HashSlot {
                            gen_tag: gen_hi,
                            val: i as u32,
                        };
                    }
                    if STATS {
                        bstats.greedy_events += 1;
                    }
                    i += 1;
                } else {
                    let disp = self.tok_off[i] - fp;
                    let mut end = i + 1;
                    while end < nt
                        && self.tok_first[end] != NIL
                        && self.tok_off[end] - self.tok_first[end] == disp
                        && self.tok_off[end + 1] - self.tok_off[i] <= disp
                    {
                        end += 1;
                    }
                    let copy_len = (self.tok_off[end] - self.tok_off[i]) as usize;
                    let src_off = fp as usize;
                    out.copy_within(src_off..src_off + copy_len, dst_off);
                    for q in i..end {
                        if q + 1 < nt {
                            let h = hash_bg(self.tok_id[q], self.tok_id[q + 1]);
                            self.bigram_tab[h] = HashSlot {
                                gen_tag: gen_hi,
                                val: q as u32,
                            };
                        }
                    }
                    if STATS {
                        bstats.greedy_events += 1;
                    }
                    i = end;
                }
            }
        }
        let t2 = std::time::Instant::now();
        ((t1 - t0).as_nanos() as u64, (t2 - t1).as_nanos() as u64)
    }

    #[inline(always)]
    fn find_start(&self, word: u32, p: usize) -> usize {
        let mut w = word;
        let mut j = 0usize;
        while w & RULE_BIT != 0 {
            let [a, b] = self.rules[(w & !RULE_BIT) as usize];
            if (a as u32) & MARK != 0 {
                w = (a >> 32) as u32;
            } else {
                j += a as u32 as usize;
                w = (b >> 32) as u32;
            }
        }
        (j + SHIFT) % p
    }

    /// Fallback writer (`src/cells.rs::write_cells`) for short-cycle blocks (`p < n`).
    fn write_cells_fallback(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(n, 0);
        let nr = self.rules_len;
        self.pos.clear();
        self.pos.resize(nr, NIL);
        let start = self.find_start(word, p);

        let (mut w, mut q) = (word, 0usize);
        while w & RULE_BIT != 0 {
            let [a, b] = self.rules[(w & !RULE_BIT) as usize];
            let la = (a as u32 & !MARK) as usize;
            let (plain, at, next) = if (a as u32) & MARK != 0 {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            let hi = (plain >> 32) as u32;
            if hi & RULE_BIT == 0 {
                let lx = (plain as u32 & !MARK) as usize;
                let off = hi as usize;
                out[d..d + lx].copy_from_slice(&self.arena[off..off + lx]);
            } else {
                let idx = (hi & !RULE_BIT) as usize;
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
            let [a, b] = self.rules[j];
            let ahi = (a >> 32) as u32;
            if ahi & RULE_BIT != 0 {
                let idx = (ahi & !RULE_BIT) as usize;
                self.pos[idx] = self.pos[idx].min(q);
            }
            let bhi = (b >> 32) as u32;
            if bhi & RULE_BIT != 0 {
                let idx = (bhi & !RULE_BIT) as usize;
                self.pos[idx] = self.pos[idx].min(q + (a as u32));
            }
        }

        for j in 0..nr {
            let q = self.pos[j];
            if q == NIL {
                continue;
            }
            let [a, b] = self.rules[j];
            let ll = a as u32 as usize;
            let rr = b as u32 as usize;
            let qu = q as usize;
            let ahi = (a >> 32) as u32;
            if ahi & RULE_BIT == 0 {
                let off = ahi as usize;
                out[qu..qu + ll].copy_from_slice(&self.arena[off..off + ll]);
            } else {
                let f = self.pos[(ahi & !RULE_BIT) as usize] as usize;
                if f != qu {
                    out.copy_within(f..f + ll, qu);
                }
            }
            let du = qu + ll;
            let bhi = (b >> 32) as u32;
            if bhi & RULE_BIT == 0 {
                let off = bhi as usize;
                out[du..du + rr].copy_from_slice(&self.arena[off..off + rr]);
            } else {
                let f = self.pos[(bhi & !RULE_BIT) as usize] as usize;
                if f != du {
                    out.copy_within(f..f + rr, du);
                }
            }
        }

        let (mut w, mut q) = (word, 0usize);
        while w & RULE_BIT != 0 {
            let [a, b] = self.rules[(w & !RULE_BIT) as usize];
            let la = (a as u32 & !MARK) as usize;
            let (plain, at, next) = if (a as u32) & MARK != 0 {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            let hi = (plain >> 32) as u32;
            if hi & RULE_BIT != 0 {
                let lx = plain as u32 as usize;
                let f = self.pos[(hi & !RULE_BIT) as usize] as usize;
                if f != d {
                    out.copy_within(f..f + lx, d);
                }
            }
            if (a as u32) & MARK == 0 {
                q += la;
            }
            w = (next >> 32) as u32;
        }

        let mut filled = p;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}
